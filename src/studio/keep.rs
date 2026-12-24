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
}

impl StudioView {
    pub(super) fn read(&mut self, cx: &mut Context<Self>) {
        let path = self.path.clone();
        cx.spawn(async move |me, cx| {
            let got = cx.background_executor().spawn(async move {
                let m = mark(&path);
                std::fs::read(&path).and_then(|b| ora::read(&b)).map(|f| (f, m)).map_err(|e| e.to_string())
            }).await;
            let _ = me.update(cx, |me, cx| { match got { Ok((f, m)) => { me.take_file(f, cx); me.saver.disk = m; } Err(e) => me.state = State::Failed(e) } me.show(cx); });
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
        self.opened(cx);
    }
    /// Goes up with every change.
    fn rev(&self) -> u64 { self.pages.iter().map(|p| p.version).sum::<u64>() + self.saver.extra }
    pub fn unsaved(&self) -> bool { self.ready() && self.rev() != self.saver.saved }
    pub(super) fn file(&self) -> ora::File {
        ora::File { pages: self.pages.iter().map(|p| p.doc.clone()).collect(), active: self.pages.iter().map(|p| p.active).collect(), at: self.at, pdf: self.pdf.clone(), references: self.refs.iter().map(|r| r.kept()).collect(), film: self.anim.film.clone() }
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
        cx.spawn(async move |me, cx| {
            let done = cx.background_executor().spawn(async move {
                // held to the end: a `flush` meanwhile comes after, never before
                let mut k = kept.lock().unwrap_or_else(|e| e.into_inner());
                put(&path, &ora::write_kept(&file, &mut k)?)?;
                Ok::<_, std::io::Error>(mark(&path))
            }).await;
            let _ = me.update(cx, |me, cx| {
                me.saver.writing = false;
                match done {
                    Ok(m) => { (me.saver.saved, me.saver.disk, me.saver.failed) = (at, m, false); cx.emit(StudioEvent::Saved); me.save_soon(1500, cx); }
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
        let ok = ora::write_kept(&self.file(), &mut kept).and_then(|b| put(&self.path, &b)).is_ok();
        if ok { (self.saver.saved, self.saver.disk) = (at, mark(&self.path)); }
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

/// Written beside and put in its place: the old file or the new one, never half of one.
fn put(path: &Path, bytes: &[u8]) -> std::io::Result<()> { fdl_core::store::write_whole(path, bytes).map_err(|e| std::io::Error::other(e.to_string())) }

/// Over the canvas while there is none.
pub fn status(me: &StudioView) -> Option<AnyElement> {
    let text = match &me.state { State::Ready => return None, State::Reading => tr("Opening the drawing…").to_string(), State::Failed(e) => format!("{}\n{e}", tr("This drawing can't be opened")) };
    Some(div().absolute().inset_0().bg(design::color::background()).flex().items_center().justify_center().text_color(color::muted_foreground()).text_center().child(text).into_any_element())
}
