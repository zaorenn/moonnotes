//! Models as they are given out: a zip, a zip in a zip, with their textures and the maker's terms
//! beside them, their names written in whatever letters the maker's computer had.

use super::model::{self, Model};
use crate::zip;
use encoding_rs::{GBK, SHIFT_JIS, UTF_8};

struct File { /// As it is shown, and every way its name can be read, small letters, `/` between folders.
    path: String, names: Vec<String>, zip: usize, inner: String }
#[derive(Default)]
pub struct Pack { zips: Vec<Vec<u8>>, files: Vec<File>, locked: bool }

pub const KINDS: [&str; 8] = ["pmx", "pmd", "vrm", "glb", "gltf", "fbx", "obj", "zip"];
fn ext(n: &str) -> String { n.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map_or(String::new(), |e| e.1.to_lowercase()) }
fn is_model(n: &str) -> bool { KINDS[..7].contains(&ext(n).as_str()) }
/// Is a file likely to say who made a model and what may be done with it?
pub fn is_note(n: &str) -> bool { let l = n.replace('\\', "/").to_lowercase(); let name = l.rsplit('/').next().unwrap_or(&l); ext(name) == "txt" && ["readme", "read me", "license", "licence", "terms", "说明", "說明", "使用", "规", "規", "りどみ", "読んで", "利用"].iter().any(|k| name.contains(k)) }
/// A text in whichever of the usual letters it was written.
pub fn text(b: &[u8]) -> String {
    if let Some((e, _)) = encoding_rs::Encoding::for_bom(b) { return e.decode(b).0.into_owned() }
    let (jp, cn) = (SHIFT_JIS.decode_without_bom_handling(b), GBK.decode_without_bom_handling(b));
    let t = if let Some(t) = UTF_8.decode_without_bom_handling_and_without_replacement(b) { t } else if !jp.1 && (cn.1 || jp.0.chars().filter(|c| ('\u{3040}'..'\u{3100}').contains(c)).count() * 12 > jp.0.chars().count()) { jp.0 } else { cn.0 };
    t.replace("\r\n", "\n")
}
/// Written the one way names are looked for.
fn plain(n: &str) -> String {
    let mut v: Vec<&str> = vec![];
    let n = n.replace('\\', "/").to_lowercase();
    for p in n.split('/') { match p { "" | "." => {} ".." => { v.pop(); } p => v.push(p) } }
    v.join("/")
}

impl Pack {
    pub fn open(bytes: Vec<u8>) -> Result<Pack, String> {
        let mut p = Pack::default();
        p.add(bytes, "", 0)?;
        if !p.files.iter().any(|f| is_model(&f.path)) { return Err(if p.locked { "the zip has a password: take the files out of it first" } else { "there is no 3D model in the zip" }.into()) }
        Ok(p)
    }
    fn add(&mut self, bytes: Vec<u8>, under: &str, deep: usize) -> Result<(), String> {
        let list: Vec<(String, Vec<u8>, bool)> = { let r = zip::Reader::new(&bytes).map_err(|e| e.to_string())?; self.locked |= r.locked(); r.raw().map(|(n, b, u)| (n.to_string(), b.to_vec(), u)).collect() };
        let at = self.zips.len();
        self.zips.push(bytes);
        for (inner, raw, unicode) in list {
            if inner.ends_with('/') || self.files.len() > 20_000 { continue }
            let mut names = vec![text(&raw)];
            if !unicode { for e in [UTF_8, GBK, SHIFT_JIS] { let (t, bad) = e.decode_without_bom_handling(&raw); if !bad && !names.contains(&t.to_string()) { names.push(t.into_owned()); } } }
            if ext(&names[0]) == "zip" && deep < 3 {
                if let Ok(b) = zip::Reader::new(&self.zips[at]).and_then(|r| r.get(&inner)) { let folder = names[0].rsplit_once('.').map_or("", |n| n.0).to_string(); let _ = self.add(b, &format!("{under}{folder}/"), deep + 1); }
                continue;
            }
            let path = format!("{under}{}", names[0].replace('\\', "/"));
            self.files.push(File { path, names: names.iter().map(|n| plain(&format!("{under}{n}"))).collect(), zip: at, inner });
        }
        Ok(())
    }
    fn get(&self, f: &File) -> Option<Vec<u8>> { zip::Reader::new(&self.zips[f.zip]).ok()?.get(&f.inner).ok() }
    /// The models in it, by their paths.
    pub fn models(&self) -> Vec<&str> { let mut v: Vec<&str> = self.files.iter().map(|f| f.path.as_str()).filter(|n| is_model(n)).collect(); v.sort_unstable(); v }
    pub fn read(&self, path: &str) -> Result<Model, String> {
        let f = self.files.iter().find(|f| f.path == path).ok_or("there is no such model in the zip")?;
        let bytes = self.get(f).ok_or("the zip is broken or has a password")?;
        // looked for from where the model lies, in each way that place can be read; else by its name alone
        let dirs: Vec<&str> = f.names.iter().map(|n| n.rsplit_once('/').map_or("", |d| d.0)).collect();
        let beside = |n: &str| -> Option<Vec<u8>> {
            let hit = dirs.iter().find_map(|d| { let want = plain(&format!("{d}/{n}")); self.files.iter().find(|f| f.names.contains(&want)) });
            let name = plain(n);
            let name = name.rsplit('/').next()?;
            hit.or_else(|| self.files.iter().filter(|g| g.zip == f.zip).find(|f| f.names.iter().any(|m| m.rsplit('/').next() == Some(name)))).and_then(|f| self.get(f))
        };
        let mut m = model::open(path, &bytes, &beside)?;
        // the maker's note nearest to it
        let near = |g: &File| dirs.first().map_or(0, |d| { let (a, b) = (g.names[0].rsplit_once('/').map_or("", |d| d.0), *d); if a == b { 1000 } else { a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count() } });
        if let Some(n) = self.files.iter().filter(|f| is_note(&f.path)).max_by_key(|f| near(f)).and_then(|f| self.get(f)) { m.noted(&text(&n)); }
        Ok(m)
    }
}

/// From a file on the disk, its neighbours by `beside`; a zip gives the models it holds when there are several.
pub enum Got { One(Box<Model>), Many(Pack) }
pub fn open(name: &str, bytes: Vec<u8>, beside: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Got, String> {
    if !bytes.starts_with(b"PK") { return model::open(name, &bytes, beside).map(|m| Got::One(Box::new(m))) }
    let p = Pack::open(bytes)?;
    if let [one] = p.models()[..] { let one = one.to_string(); return p.read(&one).map(|m| Got::One(Box::new(m))) }
    Ok(Got::Many(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_zip_in_a_zip_with_foreign_names() {
        let mut a = zip::Writer::default();
        a.add("人形/人形.pmx", &super::super::pmx::sample(), true);
        a.add("人形/TEX/肌.png", b"no picture", false);
        a.add("人形/使用说明.txt", &GBK.encode("禁止二次配布").0, false);
        let inner = a.end().unwrap();
        let mut b = zip::Writer::default();
        b.add("ilk.zip", &inner, false);
        b.add("box.obj", b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n", true);
        let bytes = b.end().unwrap();
        let Ok(Got::Many(p)) = open("a.zip", bytes, &|_| None) else { panic!("two models") };
        assert_eq!(p.models(), ["box.obj", "ilk/人形/人形.pmx"]);
        let m = p.read("ilk/人形/人形.pmx").unwrap();
        assert!(m.rig.is_some() && m.about.contains("禁止二次配布") && m.about.contains("作者"), "{}", m.about);
        // names in the letters of a Chinese or Japanese computer, no mark that they are
        for (e, n) in [(GBK, "漂泊者/纹理.txt"), (SHIFT_JIS, "ミク/テクスチャ.txt")] { assert_eq!(text(&e.encode(n).0), n); }
        assert!(open("a.zip", zip::Writer::default().end().unwrap(), &|_| None).is_err());
        assert_eq!(plain("a\\.\\b/../C.png"), "a/c.png");
    }
}
