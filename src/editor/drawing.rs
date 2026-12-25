//! A standalone drawing (an `.ora` file): the studio (`crate::studio`) fills the note pane, as a
//! Board file's board does. The studio reads and writes the file itself; the page behind it holds
//! only the drawing's picture, shown while an older version is looked at.

use super::view::{Editor, EditorEvent};
use crate::studio::{StudioEvent, StudioView};
use gpui::*;
use std::path::Path;

pub struct DrawingUi { view: Entity<StudioView>, _sub: Subscription }

impl Editor {
    /// The page is one file shown whole in its own view, with no text of its own: a Board, a Database, a drawing.
    pub fn whole_file(&self) -> bool { self.board_file || self.table_file || self.drawing_file.is_some() }

    /// The studio over the pane, made when it is first shown. None while an older version is looked at.
    pub(super) fn drawing_el(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let path = self.drawing_file.clone().filter(|_| !self.preview)?;
        if self.drawing.is_none() {
            let title = crate::model::display_title(&self.core.doc.title.text);
            let (locked, focused) = (self.locked, self.focus.is_focused(window));
            let view = cx.new(|cx| StudioView::new(path, title, locked, window, cx));
            let sub = cx.subscribe_in(&view, window, |me, _, ev: &StudioEvent, window, cx| match ev {
                StudioEvent::Close => cx.emit(EditorEvent::Leave),
                StudioEvent::Saved => { if let Some(p) = me.drawing_file.clone() { super::image::redrawn(&p, cx); } cx.emit(EditorEvent::DrawingSaved); }
                StudioEvent::History => {
                    let ws = window.root::<crate::app::Workspace>().flatten();
                    window.defer(cx, move |window, cx| { if let Some(ws) = ws { ws.update(cx, |ws, cx| if let Some(id) = ws.current.clone() { ws.open_history(&id, window, cx) }); } });
                }
                // the window's toast, once this editor is no longer being updated
                StudioEvent::Toast(tone, msg) => {
                    let (ws, tone, msg) = (window.root::<crate::app::Workspace>().flatten(), *tone, msg.clone());
                    cx.defer(move |cx| { if let Some(ws) = ws { ws.update(cx, |ws, cx| ws.show_toast_kind(tone, &msg, cx)); } });
                }
            });
            if focused { view.update(cx, |v, cx| v.focus(window, cx)); }
            self.drawing = Some(DrawingUi { view, _sub: sub });
        }
        let view = self.drawing.as_ref()?.view.clone();
        // the page's keys are the studio's (a tab clicked again, a dialog closed)
        if self.focus.is_focused(window) { view.update(cx, |v, cx| v.focus(window, cx)); }
        Some(view.into_any_element())
    }
    pub(super) fn lock_drawing(&self, on: bool, cx: &mut Context<Self>) { if let Some(d) = &self.drawing { d.view.update(cx, |v, cx| v.set_read_only(on, cx)); } }
    pub fn drawing_view(&self) -> Option<Entity<StudioView>> { self.drawing.as_ref().map(|d| d.view.clone()) }
    /// What is not written yet goes to the file now (the page is being left).
    pub fn flush_drawing(&self, cx: &mut Context<Self>) {
        let Some(d) = self.drawing.as_ref().filter(|d| d.view.read(cx).unsaved()) else { return };
        d.view.update(cx, |v, _| { v.flush(); });
        if let Some(p) = &self.drawing_file { super::image::redrawn(p, cx); }
    }
    /// The file changed under it (another program, a version put back).
    pub fn drawing_changed(&self, cx: &mut Context<Self>) { if let Some(d) = &self.drawing { d.view.update(cx, |v, cx| v.look_at_disk(cx)); } }
    /// The file's name follows the page's title.
    pub fn drawing_file_at(&mut self, path: &Path, title: &str, cx: &mut Context<Self>) {
        if self.drawing_file.as_deref().is_none_or(|p| p == path) { return }
        self.drawing_file = Some(path.to_path_buf());
        if let Some(d) = &self.drawing { d.view.update(cx, |v, cx| { v.moved(path.to_path_buf()); v.set_title(title.to_string(), cx); }); }
    }
}
