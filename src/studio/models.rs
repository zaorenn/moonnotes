//! The shelf of 3D things: models brought in once and kept, with their pose and expression;
//! mannequins, objects and ready poses. All of them are chosen by their picture and dragged onto
//! the canvas. And Blender: its files opened directly, followed while they change there.

use super::pose_tab::Shot;
use super::room::Base;
use super::*;
use crate::design::{self, ToastTone, color};
use moon_draw::three::pose::Pose;
use moon_draw::three::ready::{self, READY};
use moon_draw::three::props::{self, PROPS};
use moon_draw::three::{doll, Figure, Kept, Scene, SceneJson, Source, pack};
use std::collections::BTreeMap;
use std::path::Path;

/// Something of the shelf in the hand, on its way to the canvas.
#[derive(Clone, Debug, PartialEq)]
pub enum Bring { Kept(String), Shot(Shot) }
pub struct BringGhost(pub Option<Arc<RenderImage>>);
impl Render for BringGhost { fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { div().w(px(84.)).h(px(108.)).rounded(px(12.)).bg(design::alpha(color::popover(), 0.92)).border_1().border_color(color::primary()).shadow(design::shadow::popover()).children(self.0.clone().map(|i| img(ImageSource::Render(i)).size_full().object_fit(ObjectFit::Contain))) } }

/// One kept: its file's name, what it is called, its picture.
#[derive(Clone)]
struct Item { id: String, name: String, image: Option<Arc<RenderImage>> }
#[derive(Default)]
pub struct Models { items: Vec<Item>, read: bool, tab: usize, /** Blender files that are followed: which figure of which layer, and the file as it was read. */ links: Vec<Link>, busy: bool, watch: Option<Task<()>> }
struct Link { path: PathBuf, layer: Id, figure: u32, seen: Option<std::time::SystemTime> }

const CARD: (usize, usize) = (100, 128);

fn shelf() -> PathBuf { crate::store::Store::settings_dir().join("models") }

#[derive(serde::Serialize, serde::Deserialize)]
struct Entry { name: String, time: u64, scene: SceneJson }

/// Writes a scene to the shelf; models are kept once, however many entries show them.
fn put(dir: &Path, id: &str, name: &str, s: &Scene) -> Result<(), String> {
    let say = |e: std::io::Error| e.to_string();
    let mut parts = BTreeMap::new();
    let scene = s.json(&mut parts);
    std::fs::create_dir_all(dir.join("parts")).map_err(say)?;
    for (n, b) in parts { let p = dir.join("parts").join(Path::new(&n).file_name().unwrap_or_default()); if std::fs::metadata(&p).map_or(true, |m| m.len() != b.len() as u64) { fdl_core::store::write_whole(&p, &b).map_err(|e| e.to_string())?; } }
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (w, h) = (CARD.0 * 2, CARD.1 * 2);
    let mut shown = s.clone();
    (shown.style.grid, shown.style.floor, shown.at) = (false, false, None);
    shown.frame(None, CARD.0 as f32 / CARD.1 as f32);
    std::fs::write(dir.join(format!("{id}.png")), ora::png_of(w as u32, h as u32, &shown.draw(w, h, 2)).map_err(say)?).map_err(say)?;
    fdl_core::store::write_whole(&dir.join(format!("{id}.json")), &serde_json::to_vec(&Entry { name: name.into(), time, scene }).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
fn get(dir: &Path, id: &str) -> Result<(String, Scene), String> {
    let e: Entry = serde_json::from_slice(&std::fs::read(dir.join(format!("{id}.json"))).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let s = Scene::from_json(e.scene, &|n| std::fs::read(dir.join("parts").join(Path::new(n).file_name().unwrap_or_default()))).map_err(|e| e.to_string())?;
    Ok((e.name, s))
}
fn drop_kept(dir: &Path, id: &str) {
    for e in ["json", "png"] { let _ = std::fs::remove_file(dir.join(format!("{id}.{e}"))); }
    // a model no other entry shows goes too; while one of them can't be read, nobody knows which those are
    let Ok(list) = std::fs::read_dir(dir) else { return };
    let Ok(left) = list.map(|f| f.map(|f| f.path())).filter(|p| p.as_ref().map_or(true, |p| p.extension().is_some_and(|e| e == "json"))).map(|p| std::fs::read_to_string(p?)).collect::<std::io::Result<String>>() else { return };
    for f in std::fs::read_dir(dir.join("parts")).into_iter().flatten().flatten() { if !left.contains(&*f.file_name().to_string_lossy()) { let _ = std::fs::remove_file(f.path()); } }
}

impl StudioView {
    fn read_shelf(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.shelf3.read, true) { return }
        cx.spawn(async move |me, cx| {
            let got = cx.background_executor().spawn(async move {
                let mut v: Vec<(u64, String, String, Option<(usize, usize, Vec<[u8; 4]>)>)> = std::fs::read_dir(shelf()).into_iter().flatten().flatten().filter_map(|f| {
                    let p = f.path();
                    if p.extension()? != "json" { return None }
                    #[derive(serde::Deserialize)] struct Head { name: String, time: u64 }
                    let h: Head = serde_json::from_slice(&std::fs::read(&p).ok()?).ok()?;
                    let im = std::fs::read(p.with_extension("png")).ok().and_then(|b| ora::png_read(&b).ok()).map(|(w, h, px)| (w as usize, h as usize, px));
                    Some((h.time, p.file_stem()?.to_string_lossy().into_owned(), h.name, im))
                }).collect();
                v.sort_by_key(|x| std::cmp::Reverse(x.0));
                v
            }).await;
            let _ = me.update(cx, |me, cx| { me.shelf3.items = got.into_iter().map(|(_, id, name, im)| Item { id, name, image: im.and_then(|(w, h, px)| screen::image_of(w, h, &px)) }).collect(); me.show(cx); });
        }).detach();
    }
    /// The figures given stay on the shelf from now on.
    pub(super) fn keep_model(&mut self, name: String, s: Scene, told: bool, cx: &mut Context<Self>) {
        let id = uuid::Uuid::new_v4().simple().to_string();
        cx.spawn(async move |me, cx| {
            let done = cx.background_executor().spawn(async move { put(&shelf(), &id, &name, &s) }).await;
            let _ = me.update(cx, |me, cx| { match done { Ok(()) => if told { me.toast(ToastTone::Success, tr("It is on the shelf now, with its pose"), cx) }, Err(e) => me.toast(ToastTone::Error, format!("{}: {e}", tr("It couldn't be kept")), cx) } me.shelf3.read = false; me.read_shelf(cx); });
        }).detach();
    }
    /// The figure on hand as it stands (or the whole scene) as a preset.
    fn keep_figure(&mut self, cx: &mut Context<Self>) {
        let Some((_, s)) = self.scene() else { return };
        let mut one = (*s).clone();
        let mut name = s.figures.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(" + ");
        if let Some(f) = self.figure(&s) { one.figures = vec![f.clone()]; name = f.name.clone(); }
        self.keep_model(name, one, true, cx);
    }

    pub(super) fn models(&mut self, h: f32, cx: &mut Context<Self>) -> Div {
        self.read_shelf(cx);
        let tabs = [("", tr("Mine@@models")), ("", tr("Poses@@shelf")), ("", tr("Mannequins")), ("", tr("Things"))];
        let at = self.shelf3.tab;
        let some = self.scene().is_some();
        let head = div().flex_none().p(px(12.)).pb(px(8.)).flex().flex_col().gap(px(8.)).border_b_1().border_color(color::border()).child(self.back_row(tr("Models and poses"), Base::Actions, cx)
                .child(self.mini("mod-blend", "studio/blender", tr("From Blender…"), false).on_click(cx.listener(|me, _, window, cx| me.ask_blend(window, cx)))).child(self.mini("mod-in", "import", tr("A model from a file…"), false).on_click(cx.listener(|me, _, window, cx| { let here = me.scene().is_some(); me.ask_model(here, window, cx) }))))
            .child(self.choose("mod-tab", &tabs, at, cx, |me, i, _| me.shelf3.tab = i));
        let mut g = div().flex().flex_wrap().gap(px(6.));
        match at {
            0 => {
                for it in self.shelf3.items.clone() {
                    let (a, b, c) = (it.id.clone(), it.id.clone(), it.image.clone());
                    g = g.child(div().id(SharedString::from(format!("mod-{}", it.id))).relative().group("mod").w(px(114.)).rounded(px(11.)).p(px(4.)).flex().flex_col().items_center().gap(px(2.)).cursor_control().bg(design::alpha(color::foreground(), 0.04)).hover(|s| s.bg(design::alpha(color::primary(), 0.18)))
                        .child(div().w(px(CARD.0 as f32)).h(px(CARD.1 as f32)).children(it.image.clone().map(|i| img(ImageSource::Render(i)).size_full().object_fit(ObjectFit::Contain)))).child(div().max_w(px(106.)).truncate().text_size(px(11.)).child(it.name.clone()))
                        .child(div().absolute().top(px(3.)).right(px(3.)).invisible().group_hover("mod", |s| s.visible()).child(self.mini(SharedString::from(format!("mod-bin-{}", it.id)), "bin", tr("Take it off the shelf"), false).size(px(22.)).bg(color::popover()).on_click(cx.listener(move |me, _, _, cx| { cx.stop_propagation(); let id = b.clone(); me.shelf3.items.retain(|i| i.id != id); cx.background_executor().spawn(async move { drop_kept(&shelf(), &id) }).detach(); me.show(cx); }))))
                        .on_drag(Bring::Kept(it.id.clone()), move |_, _, _, cx| { let c = c.clone(); cx.new(|_| BringGhost(c)) })
                        .on_click(cx.listener(move |me, _, _, cx| { me.base = None; me.bring(Bring::Kept(a.clone()), None, cx); })));
                }
                if self.shelf3.items.is_empty() { g = g.child(div().p(px(8.)).text_size(px(12.)).line_height(px(18.)).text_color(color::muted_foreground()).child(tr("Every model you bring in stays here. Pose one and keep it with its pose, too."))); }
            }
            1 => {
                let mine: Vec<String> = self.prefs.poses.iter().map(|p| p.name.clone()).collect();
                for n in mine { let b = Bring::Shot(Shot::Mine(n.clone())); g = g.child(self.card(Shot::Mine(n.clone()), &n, 74., cx).on_click(cx.listener(move |me, _, _, cx| me.bring(b.clone(), None, cx)))); }
                for (i, r) in READY.iter().enumerate() { g = g.child(self.card(Shot::Ready(i), names::ready(*r), 74., cx).on_click(cx.listener(move |me, _, _, cx| me.bring(Bring::Shot(Shot::Ready(i)), None, cx)))); }
            }
            2 => for (i, (_, name)) in pose_tab::dolls().into_iter().enumerate() { g = g.child(self.card(Shot::Doll(i), name, 74., cx).on_click(cx.listener(move |me, _, _, cx| { me.base = None; me.bring(Bring::Shot(Shot::Doll(i)), None, cx) }))); },
            _ => for (i, p) in PROPS.iter().enumerate() { g = g.child(self.card(Shot::Prop(i), names::prop(*p), 74., cx).on_click(cx.listener(move |me, _, _, cx| { me.base = None; me.bring(Bring::Shot(Shot::Prop(i)), None, cx) }))); },
        }
        let foot = div().flex_none().p(px(10.)).flex().items_center().gap(px(8.)).border_t_1().border_color(color::border()).child(div().flex_1().min_w_0().text_size(px(11.5)).text_color(color::muted_foreground()).child(tr("Drag one onto the canvas; a pose onto the figure that takes it.")))
            .when(some, |d| d.child(design::Button::primary("mod-keep").sized(design::ButtonSize::Sm).icon("star").label(tr("Keep this one")).on_click(cx.listener(|me, _, _, cx| { me.shelf3.tab = 0; me.keep_figure(cx) }))));
        div().h(px(h)).flex().flex_col().child(head).child(div().id("mod-list").flex_1().min_h_0().overflow_y_scroll().p(px(10.)).child(g)).child(foot)
    }

    /// Something from the shelf onto the canvas, `at` a canvas point (none: where it fits).
    pub(super) fn bring(&mut self, b: Bring, at: Option<(f32, f32)>, cx: &mut Context<Self>) {
        if !self.ready() || self.read_only { return }
        match b {
            Bring::Kept(id) => {
                self.posing.loading += 1;
                cx.spawn(async move |me, cx| {
                    let got = cx.background_executor().spawn(async move { get(&shelf(), &id) }).await;
                    let _ = me.update(cx, |me, cx| { me.posing.loading -= 1; match got { Ok((name, s)) => me.set_up(name, s, at, cx), Err(e) => me.toast(ToastTone::Error, format!("{}: {e}", tr("The 3D model can't be opened")), cx) } me.show(cx); });
                }).detach();
            }
            Bring::Shot(Shot::Doll(i)) => { let (b, _) = pose_tab::dolls()[i]; self.set_up(tr("Mannequin").into(), Scene::new(b, tr("Mannequin").into()), at, cx) }
            Bring::Shot(Shot::Prop(i)) => { let mut s = Scene::default(); let name: String = names::prop(PROPS[i]).into(); s.add(Source::Prop(PROPS[i]), Arc::new(Kept::new(props::make(PROPS[i]))), name.clone()); s.frame(None, 1.); self.set_up(name, s, at, cx) }
            Bring::Shot(k) => {
                // onto the figure it was let go over; on nothing, a mannequin takes it
                if let (Some(p), Some((_, s))) = (at, self.scene()) && let Some((f, _)) = s.hit(p.0, p.1, self.s().doc.w as f32, self.s().doc.h as f32) && s.get(f).is_some_and(|f| f.is_figure()) { (self.posing.figure, self.posing.bone) = (Some(f), None); }
                let there = self.scene().is_some_and(|(_, s)| self.figure(&s).is_some_and(|f| f.is_figure()));
                if !there { self.set_up(tr("Mannequin").into(), Scene::new(doll::Build::man(), tr("Mannequin").into()), at, cx); }
                match k {
                    Shot::Ready(i) => self.pose_pull(true, cx, |f, p| *p = ready::pose(&f.body(), READY[i])),
                    Shot::Mine(n) => if let Some(p) = self.prefs.poses.iter().find(|p| p.name == n).cloned() { self.pose_wear(&p.roles(), p.shift, cx) },
                    _ => {}
                }
            }
        }
        self.show(cx);
    }
    /// The figures of `s` into the scene that is open, or as a layer of their own.
    fn set_up(&mut self, name: String, mut s: Scene, at: Option<(f32, f32)>, cx: &mut Context<Self>) {
        let (w, h) = (self.s().doc.w as f32, self.s().doc.h as f32);
        if let Some((_, open)) = self.scene() {
            // where the pointer's ray meets the ground
            let place = at.and_then(|p| { let (o, d) = open.eye(w, h).ray(p.0, p.1); (d.y < -0.02 && o.y > 0.).then(|| o + d * (o.y / -d.y).min(60.)) });
            let mut last = None;
            let base = s.figures.first().map(|f| f.at);
            self.scene_pull(true, cx, |to| for f in s.figures.drain(..) {
                let id = to.figures.iter().map(|f| f.id).max().unwrap_or(0) + 1;
                let beside = to.reach(None).map_or(0., |r| r.1.x) + 0.45;
                let mut f = Figure { id, ..f };
                match (place, base) { (Some(p), Some(b)) => { f.at.x = p.x + f.at.x - b.x; f.at.z = p.z + f.at.z - b.z; } _ => f.at.x = if to.figures.is_empty() { 0. } else { beside } }
                last = Some(id);
                to.figures.push(f);
            });
            (self.posing.figure, self.posing.bone) = (last, None);
            return
        }
        s.frame(None, (w / h).min(1.6));
        s.at = at.map(|p| (p.0, p.1, h));
        self.add_layer(Kind::Scene(Arc::new(s)), name, cx, |l| l.draft = true);
        self.show(cx);
    }

    // ------------------------------------------------------------ Blender

    pub(super) fn ask_blend(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = crate::devtools::take_pick();
        let rx = picked.is_none().then(|| cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr("Open").into()), extensions: Some(vec!["blend".into()]) }));
        cx.spawn_in(window, async move |me, cx| {
            let paths = match rx { Some(rx) => rx.await.ok().and_then(Result::ok).flatten(), None => picked };
            for p in paths.unwrap_or_default() { let _ = me.update(cx, |me, cx| me.take_blend(p, None, cx)); }
        }).detach();
    }
    /// A .blend as a model, read by the user's own Blender; `into`: the figure it replaces.
    pub(super) fn take_blend(&mut self, path: PathBuf, into: Option<(Id, u32)>, cx: &mut Context<Self>) {
        let Some(tool) = blender() else { self.toast(ToastTone::Info, tr("Blender isn't on this computer: a .blend is read with it. A model saved from it as GLB or FBX opens without."), cx); return };
        if self.shelf3.busy { return }
        self.shelf3.busy = true;
        self.posing.loading += 1;
        self.show(cx);
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let seen = changed(&path);
        let p = path.clone();
        cx.spawn(async move |me, cx| {
            let got = cx.background_executor().spawn(async move { read_blend(&tool, &p).map(|m| Arc::new(Kept::new(m))) }).await;
            let _ = me.update(cx, |me, cx| {
                (me.shelf3.busy, me.posing.loading) = (false, me.posing.loading - 1);
                match got {
                    Ok(k) => match into {
                        Some((layer, figure)) => { for l in &mut me.shelf3.links { if l.path == path { l.seen = seen; } } me.swap_model(layer, figure, k, cx); }
                        None => {
                            let here = me.scene().is_some();
                            let mut one = Scene::default();
                            one.add(Source::File(String::new()), k.clone(), stem.clone());
                            me.keep_model(stem.clone(), one, false, cx);
                            me.add_figure(Source::File(String::new()), k, stem, here, cx);
                            if let Some((layer, s)) = me.scene() && let Some(f) = s.figures.last() { me.shelf3.links.push(Link { path, layer, figure: f.id, seen }); me.follow_blender(cx); me.toast(ToastTone::Success, tr("It follows the file: save in Blender and it changes here"), cx); }
                        }
                    },
                    Err(e) => me.toast(ToastTone::Error, format!("{}: {e}", tr("Blender couldn't hand the model over")), cx),
                }
                me.show(cx);
            });
        }).detach();
    }
    /// Another state of the same model: it stays where it stands, in its pose when its bones are the same.
    fn swap_model(&mut self, layer: Id, figure: u32, k: Arc<Kept>, cx: &mut Context<Self>) {
        self.edit(cx, |s| s.change("pose", |s| {
            let Some(l) = s.doc.edit(layer) else { return false };
            let Kind::Scene(scene) = &mut l.kind else { return false };
            let Some(f) = Arc::make_mut(scene).get_mut(figure) else { return false };
            let same = f.kept.model.bones.len() == k.model.bones.len() && f.kept.model.bones.iter().zip(&k.model.bones).all(|(a, b)| a.name == b.name);
            if !same { f.pose = Pose { turns: k.model.rest(), ..Pose::default() }; f.face.clear(); }
            f.kept = k;
            true
        }));
        self.show(cx);
    }
    /// Looks now and then whether a followed file changed.
    pub(super) fn follow_blender(&mut self, cx: &mut Context<Self>) {
        if self.shelf3.watch.is_some() || self.shelf3.links.is_empty() { return }
        self.shelf3.watch = Some(cx.spawn(async move |me, cx| loop {
            cx.background_executor().timer(Duration::from_millis(900)).await;
            let go = me.update(cx, |me, cx| {
                me.shelf3.links.retain(|l| me.pages.iter().any(|p| matches!(p.doc.get(l.layer).map(|x| &x.kind), Some(Kind::Scene(s)) if s.get(l.figure).is_some())));
                if me.gesture.is_none() && !me.shelf3.busy && let Some(l) = me.shelf3.links.iter().find(|l| { let now = changed(&l.path); now.is_some() && now != l.seen && now.is_some_and(|t| t.elapsed().is_ok_and(|e| e > Duration::from_millis(400))) }) { let (p, to) = (l.path.clone(), (l.layer, l.figure)); me.take_blend(p, Some(to), cx); }
                !me.shelf3.links.is_empty()
            });
            if !matches!(go, Ok(true)) { let _ = me.update(cx, |me, _| me.shelf3.watch = None); return }
        }));
    }
}

fn changed(p: &Path) -> Option<std::time::SystemTime> { std::fs::metadata(p).ok()?.modified().ok() }

/// The newest Blender there is here.
fn blender() -> Option<PathBuf> {
    static FOUND: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);
    let mut f = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    if f.as_ref().is_some_and(|p| p.is_file()) { return f.clone() }
    let exe = if cfg!(windows) { "blender.exe" } else { "blender" };
    let mut there: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).map(|d| d.join(exe)).collect()).unwrap_or_default();
    #[cfg(windows)]
    {
        let programs = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].into_iter().filter_map(std::env::var_os).map(PathBuf::from).chain(('C'..='H').map(|d| PathBuf::from(format!("{d}:\\Program Files"))));
        for p in programs {
            let mut v: Vec<PathBuf> = [p.join("Blender Foundation"), p.join("Programs").join("Blender Foundation")].iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path().join(exe))).collect();
            // 5.1 before 4.2
            v.sort(); v.reverse();
            there.extend(v);
            there.push(p.join("Steam").join("steamapps").join("common").join("Blender").join(exe));
        }
        for d in 'C'..='H' { there.push(PathBuf::from(format!("{d}:\\SteamLibrary\\steamapps\\common\\Blender\\{exe}"))); }
    }
    #[cfg(target_os = "macos")]
    there.push("/Applications/Blender.app/Contents/MacOS/Blender".into());
    *f = there.into_iter().find(|p| p.is_file());
    f.clone()
}
/// Told to Blender: everything that would be rendered, with its bones and shape keys, as a GLB.
const EXPORT: &str = "import bpy,sys\np=sys.argv[sys.argv.index('--')+1]\nbpy.ops.export_scene.gltf(filepath=p,export_format='GLB',use_renderable=True,export_apply=False,export_animations=False,export_yup=True)\n";
fn read_blend(tool: &Path, path: &Path) -> Result<moon_draw::three::model::Model, String> {
    let dir = std::env::temp_dir().join(format!("moonnotes-blend-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (script, out) = (dir.join("export.py"), dir.join("out.glb"));
    let done = (|| {
        std::fs::write(&script, EXPORT).map_err(|e| e.to_string())?;
        // the file's own scripts are not run
        let r = anim::quiet(tool).arg("--background").arg("--factory-startup").arg("--disable-autoexec").arg(path).arg("--python").arg(&script).arg("--").arg(&out).output().map_err(|e| e.to_string())?;
        let bytes = std::fs::read(&out).map_err(|_| String::from_utf8_lossy(&r.stderr).lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("Blender").chars().take(160).collect::<String>())?;
        match pack::open("out.glb", bytes, &|_| None)? { pack::Got::One(m) => Ok(*m), _ => Err("glb".into()) }
    })();
    let _ = std::fs::remove_dir_all(&dir);
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn a_figure_comes_back_from_the_shelf_as_it_stood() {
        let dir = std::env::temp_dir().join(format!("moonnotes-shelf-{}", std::process::id()));
        let mut s = Scene::new(doll::Build::woman(), "A".into());
        let f = &mut s.figures[0];
        f.pose = ready::pose(&f.body(), READY[7]);
        f.at.x = 0.4;
        let mut m = Scene::default();
        m.add(Source::File(String::new()), Arc::new(Kept::new(props::make(PROPS[4]))), "B".into());
        put(&dir, "one", "Dancer", &s).unwrap();
        put(&dir, "two", "Thing", &m).unwrap();
        let (name, t) = get(&dir, "one").unwrap();
        assert_eq!((name.as_str(), t.figures[0].at.x), ("Dancer", 0.4));
        assert!(t.figures[0].pose.turns.iter().zip(&s.figures[0].pose.turns).all(|(a, b)| (a.x - b.x).abs() < 1e-3 && (a.w - b.w).abs() < 1e-3));
        assert!(dir.join("one.png").is_file() && get(&dir, "two").unwrap().1.figures.len() == 1);
        assert_eq!(std::fs::read_dir(dir.join("parts")).unwrap().count(), 1);
        // one that can't be read keeps everything
        std::fs::write(dir.join("x.json"), [0xff, 0xfe]).unwrap();
        drop_kept(&dir, "two");
        assert_eq!(std::fs::read_dir(dir.join("parts")).unwrap().count(), 1);
        std::fs::remove_file(dir.join("x.json")).unwrap();
        drop_kept(&dir, "two");
        assert_eq!(std::fs::read_dir(dir.join("parts")).unwrap().count(), 0);
        assert!(get(&dir, "one").is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
