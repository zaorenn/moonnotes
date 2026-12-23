//! Bundled first-launch library; existing libraries are never reseeded.
use fdl_core::vfs::PathExt as _;
use std::path::Path;
use fdl_core::vfs as fs;

// The bundle is core's (`moonnotes guide import` brings it too).
use fdl_core::guides::files;
#[cfg(test)]
use fdl_core::guides::FILES;

/// Any entry but the lock file means an existing library, even if all
/// documents were deleted (`.moonnotes/` keeps its index); a pending directory is
/// a first launch to finish. Other hidden files (`.DS_Store`) are not a library.
pub(crate) fn seeded(root: &Path) -> std::io::Result<bool> {
    if root.join(".guides-pending").fs_exists() { return Ok(false); }
    let moonnotes = root.join(crate::store::INTERNAL);
    let internal = moonnotes.fs_is_dir() && fs::read_dir(&moonnotes)?.any(|e| e.map_or(true, |e| e.file_name() != ".lock"));
    Ok(internal || fs::read_dir(root)?.any(|e| e.map_or(true, |e| { let n = e.file_name().to_string_lossy().into_owned(); !n.starts_with('.') || n == crate::store::ASSETS })))
}

/// Whether `root` holds the guides as this build seeds them and nothing else: every file
/// outside `.moonnotes/` is one of the bundle's byte for byte as `seed` writes it
/// on this system, and `.moonnotes/trash` holds nothing. A guide deleted doesn't count against it, a
/// file added or edited does; so do the app's own caches not (`.assets/thumbs/`, `.DS_Store`).
/// `.moonnotes/`'s records are the guides' order and pins, not anything written.
pub(crate) fn pristine(root: &Path) -> bool {
    let bundle: std::collections::HashMap<&str, std::borrow::Cow<'static, [u8]>> = import_files().into_iter().collect();
    fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, std::path::PathBuf)>) -> std::io::Result<()> {
        for e in fs::read_dir(dir)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            if r == crate::store::INTERNAL || r == ".assets/thumbs" || matches!(name.as_str(), ".DS_Store" | "Thumbs.db" | "desktop.ini") { continue }
            if e.path().fs_is_dir() { walk(&e.path(), &r, out)? } else { out.push((r, e.path())) }
        }
        Ok(())
    }
    let trash = root.join(crate::store::INTERNAL).join("trash");
    if trash.fs_is_dir() && fs::read_dir(&trash).map_or(true, |mut d| d.next().is_some()) { return false }
    let mut found = vec![];
    if walk(root, "", &mut found).is_err() || found.is_empty() { return false }
    found.iter().all(|(rel, path)| bundle.get(rel.as_str()).is_some_and(|v| fs::read(path).is_ok_and(|b| **v == *b)))
}

/// Puts the folder `pristine` found (or one the cloud's copy holds all of, `cloud::twins`) out of
/// the way, where it can be had back, for a cloud folder of its name to come in its place: the
/// Trash on the Mac, elsewhere the app's own `removed/<date> <time> <name>` beside its settings (on
/// a phone the Files app doesn't reach it, nor another app). An error leaves it where it was.
/// `MOONNOTES_REMOVED_DIR` (test runs) names another folder to put it in, the Trash left alone.
pub(crate) fn put_away(root: &Path) -> std::io::Result<()> {
    // A watch's handle on it would stop the move on Windows (`disk_watch::let_go`).
    crate::disk_watch::let_go(root);
    let moved = put_away_now(root);
    crate::disk_watch::look_again();
    moved
}

fn put_away_now(root: &Path) -> std::io::Result<()> {
    #[cfg(not(target_family = "wasm"))]
    if let Some(dir) = std::env::var_os("MOONNOTES_REMOVED_DIR").filter(|d| !d.is_empty()) { return move_into(root, Path::new(&dir)) }
    #[cfg(target_os = "macos")]
    {
        use objc::runtime::{BOOL, NO, Object};
        use objc::{class, msg_send, sel, sel_impl};
        let path = root.to_string_lossy().into_owned();
        let ok: BOOL = unsafe {
            let ns: *mut Object = msg_send![class!(NSString), alloc];
            let ns: *mut Object = msg_send![ns, initWithBytes:path.as_ptr() length:path.len() encoding:4usize];
            let url: *mut Object = msg_send![class!(NSURL), fileURLWithPath:ns];
            let fm: *mut Object = msg_send![class!(NSFileManager), defaultManager];
            let ok: BOOL = msg_send![fm, trashItemAtURL:url resultingItemURL:std::ptr::null_mut::<*mut Object>() error:std::ptr::null_mut::<*mut Object>()];
            let _: () = msg_send![ns, release];
            ok
        };
        if ok == NO || root.fs_exists() { return Err(std::io::Error::other("not moved to the Trash")) }
        Ok(())
    }
    #[cfg(not(any(target_os = "macos", target_family = "wasm")))]
    { move_into(root, &fdl_core::app_dirs::data_local().unwrap_or_else(fs::temp_dir).join("moonnotes").join("removed")) }
    #[cfg(target_family = "wasm")]
    { let _ = root; Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "no Trash to put it in")) }
}

/// `root` moved into `dir` as `<date> <time> <name>`.
#[cfg(not(target_family = "wasm"))]
fn move_into(root: &Path, dir: &Path) -> std::io::Result<()> {
    let (y, mo, d, h, mi) = fdl_core::time::civil(fdl_core::time::now());
    let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    fs::create_dir_all(dir)?;
    let to = (1..).map(|n| dir.join(if n == 1 { format!("{y:04}-{mo:02}-{d:02} {h:02}{mi:02} {name}") } else { format!("{y:04}-{mo:02}-{d:02} {h:02}{mi:02} {name} ({n})") })).find(|p| !p.exists()).unwrap();
    fs::rename(root, to)
}

/// The device folder build.py writes the guides' metadata under (its
/// `DEVICE`); seeding makes it this computer's.
const BUNDLED_DEVICE: &str = "guides";

/// A guide document (not an asset or the index).
fn is_doc(name: &str) -> bool { !name.starts_with('.') && name.ends_with(".xml") }
/// A page of the guides: a document, the Markdown example, the Board or the Database.
#[cfg(test)]
fn is_page(name: &str) -> bool { !name.starts_with('.') && fdl_core::store::DocKind::of_name(name).is_some() }

/// Mac-only passages of the guides and what Windows reads instead; key
/// combinations go through `shortcuts::windows_keys` afterwards.
const WINDOWS_TEXT: &[(&str, &str)] = &[
    ("every document is a file on your Mac", "every document is a file on your computer"),
    ("Back up the whole folder with Time Machine or copy it to another Mac.", "Back up the whole folder with your backup tool or copy it to another computer."),
    ("On macOS, <code>⌘ ⌃ ⇧ 4</code> captures a selection to the clipboard.", "<code>Win+Shift+S</code> captures a selection to the clipboard."),
    ("Drag an image from Finder into the document.", "Drag an image from File Explorer into the document."),
    ("In the Finder, use Open With › MoonNotes:", "In File Explorer, use Open with › MoonNotes:"),
    ("show the file in the Finder,", "show the file in File Explorer,"),
    ("what you see in the Finder is what the sidebar shows.", "what you see in File Explorer is what the sidebar shows."),
    ("you put into the folder in the Finder show up", "you put into the folder in File Explorer show up"),
    ("a file in its app and a folder in the Finder;", "a file in its app and a folder in File Explorer;"),
    ("a project banner from your Mac.", "a project banner from your computer."),
    ("<h2>Move to another Mac</h2><ol><li>Quit MoonNotes on the old Mac with", "<h2>Move to another computer</h2><ol><li>Quit MoonNotes on the old computer with"),
    ("Copy the complete documents folder into Documents on the new Mac.", "Copy the complete documents folder into Documents on the new computer."),
    ("Press a new combination containing Command, Control or Option.", "Press a new combination containing Ctrl or Alt."),
    ("Hold <code>⌥</code> while clicking the arrow to do the same for every folder inside.", "Hold <code>Alt</code> while clicking the arrow to do the same for every folder inside."),
    // ⌃⌘D is Ctrl+Shift+D there (Ctrl+Alt reads as AltGr, #290)
    ("<code>⌃ ⌘ D</code>", "<code>Ctrl+Shift+D</code>"),
    ("<code>⌃ ⌘ T</code>", "<code>Alt+Shift+T</code>"),
    // Focus Mode is Ctrl+Shift+Enter off the Mac (focus.rs: Ctrl+. is the input method's)
    ("<code>⌘ .</code>", "<code>Ctrl+Shift+Enter</code>"),
    // Enclosing Folder is Alt+↑ off the Mac, in a document too (Ctrl+↑ stays the editor's)
    ("Press <code>⌘ ↑</code> (Go › Enclosing Folder) to go up to the folder a document is in, or from a folder page to the folder above it, as in the Finder; while you type in a document, <code>⌘ ↑</code> moves to its start instead.",
     "Press <code>Alt+↑</code> (Go › Enclosing Folder) to go up to the folder a document is in, or from a folder page to the folder above it, as in File Explorer."),
    ("<code>⌘ ↑</code></p></td><td><p>Enclosing folder", "<code>Alt+↑</code></p></td><td><p>Enclosing folder"),
    // The system-wide quick-note shortcut exists on macOS only.
    ("<p>A global shortcut can open a small note window while you are using another app. Write the thought down, then close the window; it is saved with your documents.</p><ul><li>The global shortcut is on from the start: <code>⌥ Space</code>. If another app already uses it, choose another combination in Settings › Shortcuts, such as <code>⌥ ⇧ Space</code>, or clear it there to turn it off. Registration failures are shown in settings.</li>",
     "<p>A note window is a small window of its own for writing a thought down. Close it when you are done; the note is saved with your documents.</p><ul>"),
];

/// A guide document as the Windows build seeds it: Ctrl / Alt keys, no Mac-only steps.
pub fn for_windows(xml: &str) -> String {
    let text = WINDOWS_TEXT.iter().fold(xml.to_string(), |s, (mac, win)| s.replace(mac, win));
    crate::shortcuts::windows_keys(&text)
}

/// What Linux reads where `for_windows` names Windows itself: its keys are the
/// same (Ctrl, Alt), its file manager and screenshot keys are the desktop's own.
const LINUX_TEXT: &[(&str, &str)] = &[
    ("<code>Win+Shift+S</code> captures a selection to the clipboard.", "Your desktop's screenshot tool can capture a selection to the clipboard."),
    ("In File Explorer", "In the file manager"), ("File Explorer", "the file manager"),
    // Vim Edit mode's Switch input method automatically isn't offered on Linux (settings.rs).
    ("<li>If you type with an input method, turn on Switch input method automatically below it: outside Insert mode the keyboard switches to English input, and back when you insert.</li>", ""),
];

/// A guide document as the Linux build seeds it: `for_windows`, Windows' names made general.
pub fn for_linux(xml: &str) -> String { LINUX_TEXT.iter().fold(for_windows(xml), |s, (win, linux)| s.replace(win, linux)) }

/// A guide document for this system: the bundle's Mac text on the Mac (and the
/// web demo, framed as a Mac), Ctrl / Alt keys on Windows and Linux.
fn for_system(xml: &str) -> Option<String> {
    if cfg!(target_os = "windows") { Some(for_windows(xml)) } else if cfg!(target_os = "linux") { Some(for_linux(xml)) } else { None }
}

/// The guides for Import latest Getting started (`Store::import_guides`): the documents as `seed` writes them on this system.
pub fn import_files() -> Vec<(&'static str, std::borrow::Cow<'static, [u8]>)> {
    files().into_iter().map(|(n, b)| match std::str::from_utf8(b).ok().filter(|_| is_doc(n)).and_then(for_system) {
        Some(xml) => (n, std::borrow::Cow::Owned(xml.into_bytes())),
        None => (n, std::borrow::Cow::Borrowed(b)),
    }).collect()
}

/// The guides into a new library at `root`.
pub fn initialize(root: &Path) -> anyhow::Result<()> { seed(root) }

fn seed(root: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(root)?;
    if seeded(root)? { return Ok(()); }
    // Copies of the app may share a library: two started together on a new
    // one seed it in turn. Released when `lock` drops.
    let moonnotes = root.join(crate::store::INTERNAL);
    fs::create_dir_all(&moonnotes)?;
    let lock = fs::OpenOptions::new().create(true).truncate(false).write(true).open(moonnotes.join(".lock"))?;
    lock.lock()?;
    if seeded(root)? { return Ok(()); }
    let pending = root.join(".guides-pending");
    fs::create_dir_all(&pending)?;
    // Stage complete files before publishing. The pending directory lets a
    // failed first launch resume without mistaking it for an existing library.
    for (name, bytes) in files() {
        let path = pending.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        match std::str::from_utf8(bytes).ok().filter(|_| is_doc(name)).and_then(for_system) {
            Some(xml) => fs::write(path, xml)?,
            None => fs::write(path, bytes)?,
        }
    }
    // The bundle is in the current format (build.py), its metadata one
    // device's: this computer's now, as opening an older one would have made
    // it, so the first opening has nothing to upgrade. The library gets its own id.
    let meta = pending.join(crate::store::INTERNAL).join("meta");
    let me = crate::store::device();
    // A first launch resumed: staged again, under the bundle's name.
    if meta.join(&me.id).fs_exists() { fs::remove_dir_all(meta.join(&me.id))?; }
    fs::rename(meta.join(BUNDLED_DEVICE), meta.join(&me.id))?;
    fs::write(meta.join(&me.id).join("device.json"), serde_json::to_vec_pretty(&me)?)?;
    let format = pending.join(crate::store::INTERNAL).join("format.json");
    let mut marker: serde_json::Value = serde_json::from_slice(&fs::read(&format)?)?;
    marker["id"] = uuid::Uuid::new_v4().to_string().into();
    fs::write(&format, serde_json::to_vec_pretty(&marker)?)?;
    // Published top level first, `.moonnotes/` (the metadata, then the format)
    // last: an interrupted launch is still pending, never a library missing its notes.
    let mut names: Vec<_> = fs::read_dir(&pending)?.collect::<Result<Vec<_>, _>>()?.into_iter().map(|e| e.file_name()).collect();
    names.sort_by_key(|n| *n == *crate::store::INTERNAL);
    for name in names {
        if name == *crate::store::INTERNAL {
            let mut inner: Vec<_> = fs::read_dir(pending.join(&name))?.collect::<Result<Vec<_>, _>>()?.into_iter().map(|e| e.file_name()).collect();
            inner.sort_by_key(|n| n == "format.json");
            for n in inner {
                let dest = moonnotes.join(&n);
                if !dest.fs_exists() { fs::rename(pending.join(&name).join(&n), dest)?; }
            }
            continue;
        }
        let dest = root.join(&name);
        if !dest.fs_exists() { fs::rename(pending.join(&name), dest)?; }
    }
    fs::remove_dir_all(pending)?;
    FRESH.lock().unwrap_or_else(|e| e.into_inner()).push(root.to_path_buf());
    Ok(())
}

/// Libraries the guides just went into, until a window has unfolded their folders (`fresh`).
static FRESH: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());

/// The libraries seeded since the last look, taken: a first launch shows the guides' folders
/// open (the maintainer's call, 2026-12-12: more to see on the first look), once; after that they
/// are folded and unfolded as any folder, and nothing else opens by itself.
pub(crate) fn fresh() -> Vec<std::path::PathBuf> {
    let mut f = FRESH.lock().unwrap_or_else(|e| e.into_inner());
    if f.is_empty() { return vec![] }
    std::mem::take(&mut *f)
}

/// A seeded library no window had listed yet goes back, for the next look.
pub(crate) fn keep_fresh(root: std::path::PathBuf) { FRESH.lock().unwrap_or_else(|e| e.into_inner()).push(root) }

#[cfg(test)]
mod tests {
    use fdl_core::vfs::PathExt as _;
    /// Guides go only into an empty folder: an existing library, even one whose
    /// documents were all deleted, is never refilled or overwritten.
    /// The guide documents under `root`, folders included.
    fn docs(root: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut out = vec![];
        for e in fdl_core::vfs::read_dir(root).unwrap() {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            if name.starts_with('.') { continue; }
            if p.fs_is_dir() { out.extend(docs(&p)); } else if super::is_doc(&name) { out.push(p); }
        }
        out
    }

    /// Only the guides as seeded, byte for byte, may give their folder to a cloud folder of its
    /// name: a word changed or a file added keeps it (the cloud folder takes a new name).
    #[test]
    fn only_the_guides_as_seeded_are_pristine() {
        {
            let root = fdl_core::vfs::TestDir::new("qmd-pristine");
            super::initialize(&root).unwrap();
            assert!(super::pristine(&root), "seeded");
            // The app's caches don't count.
            fdl_core::vfs::create_dir_all(root.join(".assets/thumbs/ab")).unwrap();
            fdl_core::vfs::write(root.join(".assets/thumbs/ab/x.png"), b"thumb").unwrap();
            fdl_core::vfs::write(root.join(".DS_Store"), b"finder").unwrap();
            assert!(super::pristine(&root), "caches");
            // A word changed in one guide.
            let doc = docs(&root)[0].clone();
            let was = fdl_core::vfs::read_to_string(&doc).unwrap();
            let at = was.find("</title>").unwrap();
            fdl_core::vfs::write(&doc, format!("{}x{}", &was[..at], &was[at..])).unwrap();
            assert!(!super::pristine(&root), "edited");
            fdl_core::vfs::write(&doc, &was).unwrap();
            assert!(super::pristine(&root));
            // A file of the user's.
            fdl_core::vfs::write(root.join("my notes.md"), "mine").unwrap();
            assert!(!super::pristine(&root), "added");
            fdl_core::vfs::remove_file(root.join("my notes.md")).unwrap();
            // A page the user wrote and deleted.
            fdl_core::vfs::create_dir_all(root.join(".moonnotes/trash/x")).unwrap();
            assert!(!super::pristine(&root), "trash");
            fdl_core::vfs::remove_dir_all(&root).unwrap();
        }
        let empty = fdl_core::vfs::TestDir::new("qmd-pristine");
        fdl_core::vfs::create_dir_all(&empty).unwrap();
        assert!(!super::pristine(&empty), "an empty folder isn't the guides");
        fdl_core::vfs::remove_dir_all(&empty).unwrap();
    }

    #[test]
    fn existing_library_is_never_reseeded() {
        let root = fdl_core::vfs::TestDir::new("qmd-guides");
        super::initialize(&root).unwrap();
        let all = docs(&root);
        let first = all[0].clone();
        fdl_core::vfs::write(&first, "<title>mine</title>").unwrap();
        super::initialize(&root).unwrap();
        assert_eq!(fdl_core::vfs::read_to_string(&first).unwrap(), "<title>mine</title>");
        // Every note and folder deleted: `.moonnotes/` still says it is a library.
        for e in fdl_core::vfs::read_dir(&root).unwrap() {
            let p = e.unwrap().path();
            if p.file_name().unwrap().to_string_lossy().starts_with('.') { continue; }
            if p.fs_is_dir() { fdl_core::vfs::remove_dir_all(p).unwrap(); } else { fdl_core::vfs::remove_file(p).unwrap(); }
        }
        super::initialize(&root).unwrap();
        assert_eq!(docs(&root).len(), 0);
        fdl_core::vfs::remove_dir_all(&root).unwrap();
    }

    /// build.py packs the guides in the format the store writes, their
    /// metadata as one device's shards: a new library has nothing to upgrade.
    #[test]
    fn guides_are_in_the_current_format() {
        {
            let files = super::FILES;
            let (_, marker) = files.iter().find(|(n, _)| *n == ".moonnotes/format.json").unwrap();
            let marker: serde_json::Value = serde_json::from_slice(marker).unwrap();
            assert_eq!(marker["format"], fdl_core::store::FORMAT, "rebuild the guides with shared-mock/guides/build.py");
            assert!(marker.get("id").is_none(), "each library gets its own id when seeded");
            let meta: Vec<&str> = files.iter().map(|(n, _)| *n).filter(|n| n.starts_with(".moonnotes/") && *n != ".moonnotes/format.json").collect();
            assert!(meta.iter().all(|n| n.starts_with(&format!(".moonnotes/meta/{}/", super::BUNDLED_DEVICE))), "{meta:?}");
            assert!(meta.len() > 1);
        }
    }

    /// The seeded library opens as it is, nothing upgraded or written again
    /// in its metadata: every guide listed in its folder, in build.py's order,
    /// links resolved to the documents, names following the store's rules.
    #[test]
    fn seeded_library_opens_with_its_folders_and_links() {
        let root = fdl_core::vfs::TestDir::new("qmd-guides-open");
        super::seed(&root).unwrap();
        let moonnotes = root.join(crate::store::INTERNAL);
        let me = crate::store::device().id;
        assert_eq!(fdl_core::vfs::read_dir(moonnotes.join("meta")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect::<Vec<_>>(), std::slice::from_ref(&me));
        let shared = || (tree(&moonnotes.join("meta")), fdl_core::vfs::read(moonnotes.join("format.json")).unwrap());
        let before = shared();
        let mut store = crate::store::Store::open_at(root.to_path_buf()).unwrap();
        let list = store.list();
        assert!(store.warnings.is_empty(), "{:?}", store.warnings);
        // This computer's caches (`.moonnotes/local/`) aside.
        assert!(shared() == before, "opening the seeded library rewrote its metadata");
        assert_eq!(store.devices().iter().map(|d| d.device.id.clone()).collect::<Vec<_>>(), [me]);
        // The top level in build.py's TOP order: the first guide, then its folders.
        let top: Vec<_> = { let mut v: Vec<_> = list.iter().filter(|e| e.meta.parent.is_none()).collect(); v.sort_by_key(|e| e.meta.top_order); v.into_iter().map(|e| e.title.clone()).collect() };
        assert_eq!(top[0], "Welcome to MoonNotes", "{top:?}");
        let docs: Vec<_> = list.iter().filter(|e| e.meta.folder.is_none()).collect();
        assert_eq!(docs.len(), super::files().iter().filter(|(n, _)| super::is_page(n)).count());
        // The examples beside the guides are files of their own kinds.
        use fdl_core::store::DocKind;
        assert!(docs.iter().any(|e| e.meta.markdown) && docs.iter().any(|e| e.meta.kind == DocKind::Board) && docs.iter().any(|e| e.meta.kind == DocKind::Table));
        assert!(list.iter().filter(|e| e.meta.folder.is_some()).count() >= 2);
        assert!(docs.iter().any(|e| e.meta.parent.is_some()));
        let ids: std::collections::HashSet<&str> = list.iter().map(|e| e.id.as_str()).collect();
        let links: Vec<_> = docs.iter().flat_map(|e| e.links.iter()).collect();
        assert!(!links.is_empty());
        for l in links { assert!(ids.contains(l.target.as_str()), "unresolved link {}", l.target); }
        // So are the Database's Note cells (the guide index's): each one a guide.
        use fdl_core::table::{field, FieldType, Value};
        let mut notes = 0;
        for e in docs.iter().filter(|e| e.meta.kind == DocKind::Table) {
            let base = fdl_core::table::sqlite::load(&store.file_path(&e.id).unwrap()).unwrap();
            for t in &base.tables { for f in t.fields.iter().filter(|f| f.ty == FieldType::Note) { for r in &t.records {
                let Value::Text(href) = r.get(f.id) else { continue };
                let rel = field::note_rel(&e.meta.rel, href);
                assert!(docs.iter().any(|d| Some(&d.meta.rel) == rel.as_ref() && d.meta.kind == DocKind::Doc), "{}: {href} is no guide", e.meta.rel);
                notes += 1;
            } } }
        }
        assert!(notes >= 10, "{notes} 笔记 cells");
        for e in docs.iter().filter(|e| !e.meta.named_by_file()) {
            let name = store.file_path(&e.id).unwrap().file_stem().unwrap().to_string_lossy().into_owned();
            assert_eq!(name, crate::store::file_name_for(&e.title), "build.py names {} differently", e.title);
        }
        assert!(!root.join("docs").fs_exists() && !root.join("index.json").fs_exists());
        // The folder's history starts in the background (its baseline): done before the folder goes.
        fdl_core::objects::settle(&root);
        fdl_core::vfs::remove_dir_all(&root).unwrap();
    }

    /// Every file under `dir` with its contents.
    fn tree(dir: &std::path::Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
        let mut out = std::collections::BTreeMap::new();
        for e in fdl_core::vfs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.fs_is_dir() { out.extend(tree(&p)); } else if p.file_name().unwrap() != ".lock" { out.insert(p.clone(), fdl_core::vfs::read(&p).unwrap()); }
        }
        out
    }

    /// Every Mac-only passage still exists, and the Windows guides keep no Mac
    /// key.
    #[test]
    fn windows_guides_use_windows_keys() {
        {
            let table = super::WINDOWS_TEXT;
            let files = super::files();
            let docs: Vec<&str> = files.iter().filter(|(n, _)| super::is_doc(n)).map(|(_, b)| std::str::from_utf8(b).unwrap()).collect();
            for (mac, _) in table { assert!(docs.iter().any(|d| d.contains(mac)), "stale WINDOWS_TEXT entry: {mac}"); }
            let all: String = docs.iter().map(|d| super::for_windows(d)).collect();
            assert!(all.contains("<code>Ctrl+B</code>") && all.contains("<code>Ctrl+Alt+1</code>") && all.contains("<code>Ctrl+Shift+C</code>"));
            let mac = |l: &&str| l.contains(['⌘', '⌥', '⇧', '⌃']);
            assert!(!all.lines().any(|l| mac(&l)), "{}", all.lines().find(mac).unwrap_or_default());
            for finder in ["Finder"] { assert!(!all.contains(finder), "{}", all.lines().find(|l| l.contains(finder)).unwrap_or_default()); }
            // Linux: the same keys, no Windows names.
            for (win, _) in super::LINUX_TEXT{ assert!(all.contains(win), "stale LINUX_TEXT entry: {win}"); }
            let linux: String = docs.iter().map(|d| super::for_linux(d)).collect();
            assert!(!linux.lines().any(|l| mac(&l)) && linux.contains("<code>Ctrl+B</code>"));
            for windows in ["File Explorer", "Win+"] { assert!(!linux.contains(windows), "{}", linux.lines().find(|l| l.contains(windows)).unwrap_or_default()); }
        }
    }

    /// Copies launched together on a new library: one seeds it, none fails.
    #[test]
    fn simultaneous_first_launches() {
        let root = fdl_core::vfs::TestDir::new("fdl-guides");
        let runs: Vec<_> = (0..4).map(|_| { let root = root.to_path_buf(); std::thread::spawn(move || super::initialize(&root)) }).collect();
        for r in runs { r.join().unwrap().unwrap(); }
        let count = super::FILES.iter().filter(|(n, _)| super::is_doc(n)).count();
        assert!(count > 0);
        assert_eq!(docs(&root).len(), count);
        assert!(!root.join(".guides-pending").fs_exists());
        // A library with content is never reseeded.
        for p in docs(&root) { fdl_core::vfs::remove_file(p).unwrap(); }
        super::initialize(&root).unwrap();
        assert_eq!(docs(&root).len(), 0);
        let _ = fdl_core::vfs::remove_dir_all(&root);
    }
}
