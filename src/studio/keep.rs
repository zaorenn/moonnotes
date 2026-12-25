//! The drawing's file: read when it opens, written by itself a moment after the last change
//! (in the background, only what changed packed again), read again when another program changed it.

use super::*;
use crate::design::{self, ToastTone, color};
use std::path::Path;
use std::sync::Mutex;

pub enum State { Reading, Ready, Failed(String) }

type Mark = Option<(std::time::SystemTime, u64)>;
fn mark(p: &Path) -> Mark { let m = std::fs::metadata(p).ok()?; Some((m.modified().ok()?, m.len())) }

#[derive(Default)]
pub struct Saver {
    kept: Arc<Mutex<ora::Kept>>,
    /// Changes no page counts (a page put in, a reference moved).
    pub extra: u64,
    /// `StudioView::rev` when it was last written.
    saved: u64,
    /// The file as this view left it.
    disk: Mark,
    timer: Option<Task<()>>,
    writing: bool,
    /// The last write failed: said once.
    failed: bool,
    /// The bytes of `disk`, summed up.
    sum: u64,
    /// Pictures in it could not be read: the file as it was is kept.
    hurt: bool,
}

impl StudioView {
    pub(super) fn read(&mut self, cx: &mut Context<Self>) {
        let path = self.path.clone();
        cx.spawn(async move |me, cx| {
            let got = cx.background_executor().spawn(async move {
                let m = mark(&path);
                let b = std::fs::read(&path).map_err(|e| e.to_string())?;
                let f = moon_draw::safely(|| ora::read(&b).map_err(|e| e.to_string()))?;
                Ok::<_, String>((f, m, sum(&b), found_again(&rescued(&path), &path)))
            }).await;
            let _ = me.update(cx, |me, cx| { match got { Ok((f, m, s, back)) => {
                let hurt = f.hurt > 0;
                me.take_file(f, cx);
                (me.saver.disk, me.saver.sum, me.saver.hurt) = (m, s, hurt);
                if hurt { me.toast(ToastTone::Error, tr("Some pictures in this drawing are damaged and are left out. The file as it was is kept beside it"), cx); }
                if let Some(n) = back { me.toast(ToastTone::Info, format!("{} {n}", tr("What could not be saved last time is beside it:")), cx); }
            } Err(e) => me.state = State::Failed(e) } me.show(cx); });
        }).detach();
    }
    fn take_file(&mut self, f: ora::File, cx: &mut Context<Self>) {
        self.pages = f.pages.into_iter().enumerate().map(|(i, d)| { let mut s = Studio::new(d); if let Some(a) = f.active.get(i).filter(|a| s.doc.get(**a).is_some()) { s.active = *a; } s }).collect();
        if self.pages.is_empty() { self.pages.push(Studio::new(Doc::new(1600, 1200))); }
        self.at = f.at.min(self.pages.len() - 1);
        self.pdf = f.pdf;
        self.anim.took(f.film);
        self.refs = f.references.into_iter().map(refs::RefView::new).collect();
        self.scenes_known();
        self.composer.clear();
        (self.baking, self.baked) = (None, None);
        self.screen.forget();
        self.fitted = false;
        self.state = State::Ready;
        self.saver.saved = self.rev();
        self.anim.bin.clear();
        self.opened(cx);
    }
    /// Goes up with every change.
    pub(super) fn rev(&self) -> u64 { self.pages.iter().map(|p| p.version).sum::<u64>() + self.saver.extra }
    pub fn unsaved(&self) -> bool { self.ready() && self.rev() != self.saver.saved }
    pub(super) fn file(&self) -> ora::File {
        ora::File { pages: self.pages.iter().map(|p| p.doc.clone()).collect(), active: self.pages.iter().map(|p| p.active).collect(), at: self.at, pdf: self.pdf.clone(), references: self.refs.iter().map(|r| r.kept()).collect(), film: self.anim.film.clone(), hurt: 0 }
    }
    /// Written `ms` from now, later when something changes again before.
    pub(super) fn save_soon(&mut self, ms: u64, cx: &mut Context<Self>) {
        if self.read_only || !self.unsaved() { return }
        self.saver.timer = Some(cx.spawn(async move |me, cx| {
            cx.background_executor().timer(Duration::from_millis(ms)).await;
            let _ = me.update(cx, |me, cx| me.save(cx));
        }));
    }
    fn save(&mut self, cx: &mut Context<Self>) {
        self.keep_prefs();
        if !self.unsaved() { return }
        // not in the middle of a stroke, nor two at once
        if self.saver.writing || self.s().drawing() || matches!(self.gesture, Some(Gesture::Pose(_))) || self.scenes_pending() { self.save_soon(500, cx); return }
        self.saver.writing = true;
        let (file, at, path, kept) = (self.file(), self.rev(), self.path.clone(), self.saver.kept.clone());
        let (disk, was, hurt, first) = (self.saver.disk, self.saver.sum, self.saver.hurt, !self.saver.failed);
        cx.spawn(async move |me, cx| {
            let done = cx.background_executor().spawn(async move {
                // held to the end: a `flush` meanwhile comes after, never before
                let mut k = kept.lock().unwrap_or_else(|e| e.into_inner());
                let b = ora::write_kept(&file, &mut k)?;
                let other = set_aside(&path, disk, was, hurt).and_then(|o| put(&path, &b).map(|()| o));
                // the work is somewhere at least
                if other.is_err() && first { rescue(&path, &b); }
                let other = other?;
                let _ = std::fs::remove_file(rescued(&path));
                Ok::<_, std::io::Error>((mark(&path), sum(&b), other))
            }).await;
            let _ = me.update(cx, |me, cx| {
                me.saver.writing = false;
                match done {
                    Ok((m, s, other)) => { (me.saver.saved, me.saver.disk, me.saver.sum, me.saver.hurt, me.saver.failed) = (at, m, s, false, false); if let Some(n) = other.filter(|_| !hurt) { me.toast(ToastTone::Info, format!("{} {n}", tr("Another program changed this drawing meanwhile. Its version is kept beside it:")), cx); } cx.emit(StudioEvent::Saved); me.save_soon(1500, cx); }
                    Err(e) => { if !std::mem::replace(&mut me.saver.failed, true) { me.toast(ToastTone::Error, format!("{}: {e}", tr("The drawing wasn't saved")), cx); } me.save_soon(5000, cx); }
                }
                cx.notify();
            });
        }).detach();
    }
    /// At once and to the end (the view or the app is closing).
    pub fn flush(&mut self) -> bool {
        self.keep_prefs();
        if self.read_only || !self.ready() { return true }
        for p in &mut self.pages { p.finish(); }
        self.settle_scenes();
        if !self.unsaved() { return true }
        let at = self.rev();
        let kept = self.saver.kept.clone();
        // waits for one being written
        let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
        // (one written while this waited is what is on the disk now)
        let made = ora::write_kept(&self.file(), &mut kept);
        let Ok(b) = made else { return false };
        let disk = if self.saver.writing { mark(&self.path) } else { self.saver.disk };
        let ok = set_aside(&self.path, disk, self.saver.sum, self.saver.hurt && !self.saver.writing).and_then(|_| put(&self.path, &b)).is_ok();
        if ok { (self.saver.saved, self.saver.disk, self.saver.sum, self.saver.hurt) = (at, mark(&self.path), sum(&b), false); let _ = std::fs::remove_file(rescued(&self.path)); }
        // nobody is there to be told: it is offered the next time the drawing opens
        else { log::error!("a drawing could not be saved"); rescue(&self.path, &b); }
        ok
    }
    /// Another program wrote the file, and nothing here waits to be written: it is read again.
    pub fn look_at_disk(&mut self, cx: &mut Context<Self>) {
        if !self.ready() || self.unsaved() || self.saver.writing || self.gesture.is_some() { return }
        let now = mark(&self.path);
        if now.is_some() && now != self.saver.disk { self.read(cx); }
    }
    /// The file has a new name.
    pub fn moved(&mut self, to: PathBuf) { self.path = to; }
}

fn sum(b: &[u8]) -> u64 { use std::hash::Hasher; let mut h = rustc_hash::FxHasher::default(); h.write(b); h.finish() }
/// A name beside `path` that nothing has.
fn beside(path: &Path, why: &str) -> PathBuf {
    let (stem, ext) = (path.file_stem().unwrap_or_default().to_string_lossy(), path.extension().unwrap_or_default().to_string_lossy());
    (1..).map(|n| path.with_file_name(if n == 1 { format!("{stem} ({why}).{ext}") } else { format!("{stem} ({why} {n}).{ext}") })).find(|p| !p.exists()).unwrap_or_default()
}
/// What this view did not write, or could not read whole, is copied beside before it is written over. The copy's name.
fn set_aside(path: &Path, disk: Mark, was: u64, hurt: bool) -> std::io::Result<Option<String>> {
    let now = mark(path);
    if now.is_none() || (now == disk && !hurt) { return Ok(None) }
    let b = std::fs::read(path)?;
    if sum(&b) == was && !hurt { return Ok(None) }
    let to = beside(path, if hurt { tr("damaged") } else { tr("other version") });
    put(&to, &b)?;
    Ok(to.file_name().map(|n| n.to_string_lossy().into_owned()))
}
/// Where a drawing waits that could not be written in its place: in the app's own folder, by the place it belongs to.
fn rescued(path: &Path) -> PathBuf { crate::store::Store::settings_dir().join("rescued").join(format!("{:016x}.ora", sum(path.to_string_lossy().as_bytes()))) }
fn rescue(path: &Path, bytes: &[u8]) {
    let to = rescued(path);
    let _ = to.parent().map(std::fs::create_dir_all);
    if let Err(e) = put(&to, bytes) { log::error!("nor in the app's folder: {e}"); }
}
/// One that waited goes beside its drawing.
fn found_again(from: &Path, path: &Path) -> Option<String> {
    let b = std::fs::read(from).ok()?;
    let to = beside(path, tr("rescued"));
    put(&to, &b).ok()?;
    let _ = std::fs::remove_file(from);
    Some(to.file_name()?.to_string_lossy().into_owned())
}

/// Written beside and put in its place: the old file or the new one, never half of one.
fn put(path: &Path, bytes: &[u8]) -> std::io::Result<()> { fdl_core::store::write_whole(path, bytes).map_err(|e| std::io::Error::other(e.to_string())) }

/// Over the canvas while there is none.
pub fn status(me: &StudioView) -> Option<AnyElement> {
    let text = match &me.state { State::Ready => return None, State::Reading => tr("Opening the drawing…").to_string(), State::Failed(e) => format!("{}\n{e}", tr("This drawing can't be opened")) };
    Some(div().absolute().inset_0().bg(design::color::background()).flex().items_center().justify_center().text_color(color::muted_foreground()).text_center().child(text).into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn nothing_of_another_program_is_written_over() {
        let dir = std::env::temp_dir().join(format!("moonnotes-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.ora");
        assert_eq!(set_aside(&p, None, 0, false).unwrap(), None, "there is none yet");
        std::fs::write(&p, "ours").unwrap();
        let (m, s) = (mark(&p), sum(b"ours"));
        assert_eq!(set_aside(&p, m, s, false).unwrap(), None);
        // only touched
        assert_eq!(set_aside(&p, None, s, false).unwrap(), None);
        std::fs::write(&p, "theirs, longer").unwrap();
        for n in 0..2 {
            let name = set_aside(&p, m, s, false).unwrap().unwrap();
            assert_eq!(std::fs::read(dir.join(&name)).unwrap(), b"theirs, longer", "{n}");
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);
        // one that waited comes back beside its drawing, once
        let w = dir.join("waits");
        std::fs::write(&w, "saved").unwrap();
        let name = found_again(&w, &p).unwrap();
        assert!(std::fs::read(dir.join(name)).unwrap() == b"saved" && found_again(&w, &p).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
