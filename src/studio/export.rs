//! The drawing as another file.

use super::*;
use crate::design::ToastTone;
use keys::Do;
use moon_draw::compose::{self, Opts};
use moon_draw::tile::straight;

impl StudioView {
    /// Asks where, then writes it there.
    pub(super) fn export(&mut self, d: Do, window: &mut Window, cx: &mut Context<Self>) {
        let ext = match d { Do::ExportJpg => "jpg", Do::ExportPdf => "pdf", Do::ExportOra => "ora", _ => "png" };
        let base: String = self.title.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c }).collect();
        let n = self.pages.len();
        let name = if n > 1 && matches!(ext, "png" | "jpg") { format!("{base} {}.{ext}", self.at + 1) } else { format!("{base}.{ext}") };
        let picked = crate::devtools::take_pick().and_then(|p| p.into_iter().next());
        let dir = dirs::picture_dir().or_else(dirs::home_dir).unwrap_or_default();
        let rx = picked.is_none().then(|| cx.prompt_for_new_path(&dir, Some(&name)));
        self.sm().finish();
        self.settle_scenes();
        let (doc, file) = (self.s().doc.clone(), self.file());
        cx.spawn_in(window, async move |me, cx| {
            let Some(path) = (match rx { Some(rx) => rx.await.ok().and_then(Result::ok).flatten(), None => picked }) else { return };
            let to = path.clone();
            let done = cx.background_executor().spawn(async move {
                let bytes = match d { Do::ExportJpg => jpg(&doc)?, Do::ExportOra => ora::write(&file)?, Do::ExportPdf => pdf::write(&file)?, _ => png(&doc)? };
                std::fs::write(&to, bytes)
            }).await;
            let _ = me.update(cx, |me, cx| match done {
                Ok(()) => me.toast(ToastTone::Success, format!("{} {}", tr("已导出：", "Exported:"), path.file_name().unwrap_or_default().to_string_lossy()), cx),
                Err(e) => me.toast(ToastTone::Error, format!("{}: {e}", tr("无法导出", "It couldn't be exported")), cx),
            });
        }).detach();
    }
}

fn png(doc: &Doc) -> std::io::Result<Vec<u8>> { ora::png_of(doc.w as u32, doc.h as u32, &compose::region(doc, &doc.rect(), Opts { paper: true, drafts: false })) }
/// Clear places are white in it: it has none.
pub fn jpg(doc: &Doc) -> std::io::Result<Vec<u8>> {
    let mut doc = doc.clone();
    doc.paper.get_or_insert([255; 3]);
    let raw: Vec<u8> = compose::region(&doc, &doc.rect(), Opts { paper: true, drafts: false }).into_iter().flat_map(|p| { let p = straight(p); [p[0], p[1], p[2]] }).collect();
    jpg_of(doc.w as u32, doc.h as u32, &raw)
}
pub fn jpg_of(w: u32, h: u32, rgb: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 93).encode(rgb, w, h, image::ExtendedColorType::Rgb8).map_err(std::io::Error::other)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn a_clear_drawing_is_white_as_a_jpg() {
        let doc = Doc { paper: None, ..Doc::new(64, 40) };
        let p = refs::decode(&jpg(&doc).unwrap()).unwrap();
        assert_eq!((p.w, p.h, p.px[0]), (64, 40, [255; 4]));
        assert_eq!(refs::decode(&png(&doc).unwrap()).unwrap().px[0], [0; 4]);
    }
}
