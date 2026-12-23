//! A pen's pressure and tilt, and fingers on a touch screen. GPUI hands a pen on as a mouse:
//! no pressure, points left out between frames, and the first moment of a stroke held back
//! while the system waits to see whether it is a press-and-hold. So the window's messages are
//! looked at before GPUI sees them (`watch`): over a drawing canvas (`Area`) a pen's and a
//! finger's are kept here, whole, for the canvas to `take`; everywhere else they go on as ever
//! and only the pressure is noted (`pressure`, for the Board's pen). A tablet whose driver has
//! Windows Ink turned off moves the mouse instead: its pressure is asked of the driver
//! (`wintab`), and the mouse's messages over a canvas are taken for the pen's.

/// Who tells how hard a pen presses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source { #[default] Nobody, System, Driver }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase { Down, Move, Up, Cancel }

/// One reading of a pen or a finger, in device pixels from the window's corner.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub id: u32,
    pub pen: bool,
    pub phase: Phase,
    pub x: f32,
    pub y: f32,
    /// Pressure 0–1; a finger's is 1.
    pub p: f32,
    /// How far the pen leans (0 upright, 1 flat) and where to (radians).
    pub lean: f32,
    pub dir: f32,
    pub eraser: bool,
    pub barrel: bool,
    /// Seconds.
    pub t: f64,
}

/// Where a canvas is in its window, and what lies over it (device pixels: left, top, right, bottom).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Area { pub rect: [i32; 4], pub holes: Vec<[i32; 4]> }
impl Area {
    #[cfg_attr(not(windows), allow(dead_code))]
    fn has(&self, x: i32, y: i32) -> bool {
        let inside = |r: &[i32; 4]| x >= r[0] && y >= r[1] && x < r[2] && y < r[3];
        inside(&self.rect) && !self.holes.iter().any(inside)
    }
}

/// Lean and direction from the two tilts Windows gives (degrees from upright, right and towards the user).
#[cfg_attr(not(windows), allow(dead_code))]
fn leaning(tx: f32, ty: f32) -> (f32, f32) {
    let (a, b) = (tx.clamp(-89., 89.).to_radians().tan(), ty.clamp(-89., 89.).to_radians().tan());
    (a.hypot(b).atan() / std::f32::consts::FRAC_PI_2, if a == 0. && b == 0. { 0. } else { b.atan2(a) })
}

#[cfg(windows)]
mod sys {
    use super::super::wintab::{Reading, Tablet};
    use super::{Area, Phase, Source, Touch, leaning};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
    use windows::Win32::UI::Input::Pointer::{GetPointerDeviceRects, GetPointerPenInfo, GetPointerPenInfoHistory, GetPointerTouchInfoHistory, GetPointerType, POINTER_INFO, POINTER_PEN_INFO, POINTER_TOUCH_INFO};
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{POINTER_INPUT_TYPE, PT_PEN, PT_TOUCH, WM_ACTIVATE, WM_CAPTURECHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCDESTROY, WM_POINTERCAPTURECHANGED, WM_POINTERDOWN, WM_POINTERUP, WM_POINTERUPDATE};

    /// Asks whether a press may be held for a right click, a flick … here.
    const WM_TABLET_QUERYSYSTEMGESTURESTATUS: u32 = 0x02CC;
    /// No press-and-hold, no ring, no flicks: a stroke starts with the touch.
    const NO_GESTURES: isize = 0x1 | 0x8 | 0x10 | 0x100 | 0x1_0000;
    const PEN_ERASING: u32 = 0x2 | 0x4;
    const PEN_BARREL: u32 = 0x1;
    const ID: usize = 0x4D4F_4F4E;

    struct Canvas { owner: u64, area: Area, wake: Rc<dyn Fn()>, queue: Vec<Touch>, held: Vec<u32> }
    #[derive(Default)]
    struct State {
        canvases: HashMap<isize, Vec<Canvas>>, watched: Vec<isize>, pressure: Option<f32>, tick: f64, source: Source,
        /// The driver's own word, until a pen of the system's shows itself; whether it was asked for already; when it last said something.
        tablet: Option<Tablet>, asked: bool, heard: f64,
    }
    /// The driver's pen among the system's: no pointer has this number.
    const DRIVER: u32 = u32::MAX;
    thread_local! { static STATE: RefCell<State> = RefCell::default(); }

    fn hwnd(w: &gpui::Window) -> Option<HWND> {
        match HasWindowHandle::window_handle(w).ok()?.as_raw() { RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut _)), _ => None }
    }

    pub fn watch(w: &gpui::Window) {
        let Some(h) = hwnd(w) else { return };
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            if s.watched.contains(&(h.0 as isize)) { return }
            if s.tick == 0. {
                let mut f = 0i64;
                unsafe { let _ = windows::Win32::System::Performance::QueryPerformanceFrequency(&mut f); }
                s.tick = 1. / f.max(1) as f64;
            }
            if unsafe { SetWindowSubclass(h, Some(proc), ID, 0) }.as_bool() { s.watched.push(h.0 as isize); }
        });
    }
    pub fn place(w: &gpui::Window, owner: u64, area: Area, wake: Rc<dyn Fn()>) {
        watch(w);
        let Some(h) = hwnd(w) else { return };
        ask(h);
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            for (k, v) in s.canvases.iter_mut() { if *k != h.0 as isize { v.retain(|c| c.owner != owner); } }
            let v = s.canvases.entry(h.0 as isize).or_default();
            match v.iter_mut().find(|c| c.owner == owner) { Some(c) => c.area = area, None => v.push(Canvas { owner, area, wake, queue: vec![], held: vec![] }) }
        });
    }
    pub fn source() -> Source { STATE.with(|s| s.borrow().source) }

    fn now() -> f64 {
        let mut n = 0i64;
        unsafe { let _ = windows::Win32::System::Performance::QueryPerformanceCounter(&mut n); }
        n as f64 * STATE.with(|s| s.borrow().tick)
    }
    /// Asks for the driver, once. The state is never held over a call into it: it may send this window a message.
    fn ask(h: HWND) {
        let first = STATE.with(|s| { let mut s = s.borrow_mut(); !std::mem::replace(&mut s.asked, true) && s.source != Source::System });
        if first && let Some(t) = Tablet::open(h) { STATE.with(|s| s.borrow_mut().tablet = Some(t)); }
    }
    fn poll() -> Vec<Reading> {
        let Some(mut t) = STATE.with(|s| s.borrow_mut().tablet.take()) else { return vec![] };
        let v = t.poll();
        let n = now();
        STATE.with(|s| { let mut s = s.borrow_mut(); if !v.is_empty() { s.heard = n; } s.tablet = Some(t); });
        v
    }
    /// The mouse in a tablet's hand is a pen. Whether a canvas took it.
    fn driven(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> bool {
        let v = poll();
        let n = now();
        let mut org = POINT::default();
        unsafe { let _ = ScreenToClient(h, &mut org); }
        let mut wake = None;
        // Some(true): the pen came down on a canvas, Some(false): it left it
        let (eaten, hold) = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let last = v.last().copied().or(s.tablet.as_ref().and_then(|t| t.last()));
            let fresh = n - s.heard < 0.15;
            let down = msg == WM_LBUTTONDOWN || (msg == WM_MOUSEMOVE && w.0 & 1 != 0);
            if s.tablet.is_some() { s.pressure = last.filter(|_| fresh && down).map(|r| r.p); }
            if s.pressure.is_some_and(|p| p > 0.) { s.source = Source::Driver; }
            let Some(all) = s.canvases.get_mut(&(h.0 as isize)) else { return (false, None) };
            let (x, y) = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
            let c = match msg {
                WM_LBUTTONDOWN if fresh => all.iter_mut().rev().find(|c| c.area.has(x, y)),
                WM_LBUTTONDOWN => None,
                _ => all.iter_mut().find(|c| c.held.contains(&DRIVER)),
            };
            let Some(c) = c else { return (false, None) };
            let touch = |r: &Reading, phase: Phase| Touch { id: DRIVER, pen: true, phase, x: r.x + org.x as f32, y: r.y + org.y as f32, p: r.p, lean: r.lean, dir: r.dir, eraser: r.eraser, barrel: false, t: n - r.ago as f64 / 1000. };
            let here = |phase: Phase| Touch { x: x as f32 + 0.5, y: y as f32 + 0.5, t: n, ..last.map_or(Touch { id: DRIVER, pen: true, phase, x: 0., y: 0., p: 0., lean: 0., dir: 0., eraser: false, barrel: false, t: n }, |r| touch(&r, phase)) };
            let (new, hold): (Vec<Touch>, Option<bool>) = match msg {
                WM_LBUTTONDOWN => { c.held.retain(|i| *i != DRIVER); c.held.push(DRIVER); (vec![here(Phase::Down)], Some(true)) }
                WM_MOUSEMOVE if w.0 & 1 != 0 => (if v.is_empty() { vec![here(Phase::Move)] } else { v.iter().map(|r| touch(r, Phase::Move)).collect() }, None),
                // let go of where this window didn't see it
                _ => { c.held.retain(|i| *i != DRIVER); (vec![if msg == WM_LBUTTONUP { here(Phase::Up) } else { Touch { phase: Phase::Cancel, ..here(Phase::Cancel) } }], Some(false)) }
            };
            if c.queue.is_empty() { wake = Some(c.wake.clone()); }
            c.queue.extend(new);
            (msg != WM_CAPTURECHANGED, hold)
        });
        if let Some(f) = wake { f(); }
        match hold { Some(true) => unsafe { SetCapture(h); }, Some(false) if msg != WM_CAPTURECHANGED => unsafe { let _ = ReleaseCapture(); }, _ => {} }
        eaten
    }

    pub fn leave(owner: u64) { let _ = STATE.try_with(|s| for v in s.borrow_mut().canvases.values_mut() { v.retain(|c| c.owner != owner); }); }
    pub fn take(owner: u64) -> Vec<Touch> { STATE.with(|s| s.borrow_mut().canvases.values_mut().flatten().find(|c| c.owner == owner).map(|c| std::mem::take(&mut c.queue)).unwrap_or_default()) }
    pub fn pressure() -> Option<f32> { STATE.with(|s| s.borrow().pressure) }

    /// The place in the window, finer than a pixel where the digitizer says it finer.
    fn place_of(h: HWND, i: &POINTER_INFO) -> (f32, f32) {
        let mut o = POINT { x: 0, y: 0 };
        unsafe { let _ = ScreenToClient(h, &mut o); }
        let (mut d, mut s) = (RECT::default(), RECT::default());
        let (hx, hy) = (i.ptHimetricLocationRaw.x, i.ptHimetricLocationRaw.y);
        let px = (i.ptPixelLocationRaw.x, i.ptPixelLocationRaw.y);
        let (mut x, mut y) = (px.0 as f32 + 0.5, px.1 as f32 + 0.5);
        if unsafe { GetPointerDeviceRects(i.sourceDevice, &mut d, &mut s) }.is_ok() && d.right > d.left && d.bottom > d.top {
            let fx = s.left as f64 + (hx - d.left) as f64 * (s.right - s.left) as f64 / (d.right - d.left) as f64;
            let fy = s.top as f64 + (hy - d.top) as f64 * (s.bottom - s.top) as f64 / (d.bottom - d.top) as f64;
            // a driver whose two places disagree is taken at its pixels
            if (fx - x as f64).abs() < 3. && (fy - y as f64).abs() < 3. { (x, y) = (fx as f32, fy as f32); }
        }
        (x + o.x as f32, y + o.y as f32)
    }

    fn read(h: HWND, id: u32, kind: POINTER_INPUT_TYPE, phase: Phase, tick: f64) -> Vec<Touch> {
        let time = |i: &POINTER_INFO| if i.PerformanceCount != 0 { i.PerformanceCount as f64 * tick } else { i.dwTime as f64 / 1000. };
        let mut n = 0u32;
        let mut out = vec![];
        if kind == PT_PEN {
            unsafe { let _ = GetPointerPenInfoHistory(id, &mut n, None); }
            let mut v = vec![POINTER_PEN_INFO::default(); n.clamp(1, 512) as usize];
            n = v.len() as u32;
            if unsafe { GetPointerPenInfoHistory(id, &mut n, Some(v.as_mut_ptr())) }.is_err() { return out }
            // the newest is first
            for p in v.iter().take(n as usize).rev() {
                let (x, y) = place_of(h, &p.pointerInfo);
                let (lean, dir) = leaning(p.tiltX as f32, p.tiltY as f32);
                // a pen that has no pressure to tell presses halfway
                let force = if p.penMask & 1 != 0 { p.pressure as f32 / 1024. } else { 0.5 };
                out.push(Touch { id, pen: true, phase: Phase::Move, x, y, p: force, lean, dir, eraser: p.penFlags & PEN_ERASING != 0, barrel: p.penFlags & PEN_BARREL != 0, t: time(&p.pointerInfo) });
            }
        } else {
            unsafe { let _ = GetPointerTouchInfoHistory(id, &mut n, None); }
            let mut v = vec![POINTER_TOUCH_INFO::default(); n.clamp(1, 512) as usize];
            n = v.len() as u32;
            if unsafe { GetPointerTouchInfoHistory(id, &mut n, Some(v.as_mut_ptr())) }.is_err() { return out }
            for p in v.iter().take(n as usize).rev() {
                let (x, y) = place_of(h, &p.pointerInfo);
                out.push(Touch { id, pen: false, phase: Phase::Move, x, y, p: 1., lean: 0., dir: 0., eraser: false, barrel: false, t: time(&p.pointerInfo) });
            }
        }
        if let Some(l) = out.last_mut() && phase != Phase::Move { l.phase = phase; }
        // a press brings no history worth drawing: where it was in the air
        if phase == Phase::Down { let l = out.pop(); out.clear(); out.extend(l); }
        out
    }

    unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
        let next = || unsafe { DefSubclassProc(h, msg, w, l) };
        let at = |l: LPARAM| { let mut p = POINT { x: (l.0 & 0xffff) as i16 as i32, y: (l.0 >> 16 & 0xffff) as i16 as i32 }; unsafe { let _ = ScreenToClient(h, &mut p); } p };
        match msg {
            WM_TABLET_QUERYSYSTEMGESTURESTATUS => {
                let p = at(l);
                let ours = STATE.with(|s| s.borrow().canvases.get(&(h.0 as isize)).is_some_and(|v| v.iter().any(|c| c.area.has(p.x, p.y))));
                if ours { return LRESULT(NO_GESTURES) }
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CAPTURECHANGED => {
                if msg == WM_LBUTTONDOWN { ask(h); }
                if STATE.with(|s| s.borrow().tablet.is_some()) && driven(h, msg, w, l) { return LRESULT(0) }
            }
            WM_ACTIVATE if w.0 & 0xffff != 0 => {
                let t = STATE.with(|s| s.borrow_mut().tablet.take());
                if let Some(t) = t { t.raise(); STATE.with(|s| s.borrow_mut().tablet = Some(t)); }
            }
            WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP | WM_POINTERCAPTURECHANGED => {
                let id = (w.0 & 0xffff) as u32;
                let mut kind = POINTER_INPUT_TYPE::default();
                if unsafe { GetPointerType(id, &mut kind) }.is_err() || (kind != PT_PEN && kind != PT_TOUCH) { return next() }
                let p = at(l);
                let mut wake = None;
                let mut done = None;
                let eaten = STATE.with(|s| {
                    let mut s = s.borrow_mut();
                    let tick = s.tick;
                    if kind == PT_PEN {
                        // the system tells it all: the driver isn't needed
                        s.source = Source::System;
                        done = s.tablet.take();
                        let mut i = POINTER_PEN_INFO::default();
                        let touching = matches!(msg, WM_POINTERDOWN | WM_POINTERUPDATE) && w.0 >> 16 & 0x4 != 0;
                        s.pressure = (touching && unsafe { GetPointerPenInfo(id, &mut i) }.is_ok() && i.penMask & 1 != 0).then_some(i.pressure as f32 / 1024.);
                    }
                    let Some(v) = s.canvases.get_mut(&(h.0 as isize)) else { return false };
                    let c = match msg {
                        WM_POINTERDOWN => v.iter_mut().rev().find(|c| c.area.has(p.x, p.y)),
                        _ => v.iter_mut().find(|c| c.held.contains(&id)),
                    };
                    let Some(c) = c else { return false };
                    let phase = match msg { WM_POINTERDOWN => Phase::Down, WM_POINTERUPDATE => Phase::Move, WM_POINTERUP => Phase::Up, _ => Phase::Cancel };
                    if phase == Phase::Down { c.held.push(id); }
                    let mut new = if phase == Phase::Cancel { vec![Touch { id, pen: kind == PT_PEN, phase, x: p.x as f32, y: p.y as f32, p: 0., lean: 0., dir: 0., eraser: false, barrel: false, t: 0. }] } else { read(h, id, kind, phase, tick) };
                    if matches!(phase, Phase::Up | Phase::Cancel) {
                        c.held.retain(|i| *i != id);
                        // never left hanging
                        if new.is_empty() { new.push(Touch { id, pen: kind == PT_PEN, phase: Phase::Cancel, x: p.x as f32, y: p.y as f32, p: 0., lean: 0., dir: 0., eraser: false, barrel: false, t: 0. }); }
                    }
                    if c.queue.is_empty() && !new.is_empty() { wake = Some(c.wake.clone()); }
                    c.queue.extend(new);
                    true
                });
                if let Some(t) = done { t.shut(); }
                if let Some(f) = wake { f(); }
                if eaten { return LRESULT(0) }
            }
            WM_NCDESTROY => {
                let gone = STATE.with(|s| {
                    let mut s = s.borrow_mut();
                    s.watched.retain(|x| *x != h.0 as isize);
                    s.canvases.remove(&(h.0 as isize));
                    // the next window with a canvas asks again
                    if s.tablet.as_ref().is_some_and(|t| t.window == h.0 as isize) { s.asked = false; s.tablet.take() } else { None }
                });
                if let Some(t) = gone { t.shut(); }
                unsafe { let _ = RemoveWindowSubclass(h, Some(proc), ID); }
            }
            _ => {}
        }
        next()
    }
}

#[cfg(not(windows))]
mod sys {
    use super::{Area, Source, Touch};
    pub fn source() -> Source { Source::Nobody }
    pub fn watch(_: &gpui::Window) {}
    pub fn place(_: &gpui::Window, _: u64, _: Area, _: std::rc::Rc<dyn Fn()>) {}
    pub fn leave(_: u64) {}
    pub fn take(_: u64) -> Vec<Touch> { vec![] }
    pub fn pressure() -> Option<f32> { None }
}

/// A pen's pressure in this window is noted from now on.
pub fn watch(w: &gpui::Window) { sys::watch(w) }
/// Canvas `owner` is at `area` now; `wake` runs when a pen or finger first does something there.
pub fn place(w: &gpui::Window, owner: u64, area: Area, wake: std::rc::Rc<dyn Fn()>) { sys::place(w, owner, area, wake) }
pub fn leave(owner: u64) { sys::leave(owner) }
/// What they did there since.
pub fn take(owner: u64) -> Vec<Touch> { sys::take(owner) }
/// How hard the pen touching the window presses (None: none does, or it can't tell).
pub fn pressure() -> Option<f32> { sys::pressure() }
/// Who told of a pen so far.
pub fn source() -> Source { sys::source() }

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn a_pen_leans_where_it_is_tilted() {
        assert_eq!(leaning(0., 0.), (0., 0.));
        let (l, d) = leaning(45., 0.);
        assert!((l - 0.5).abs() < 1e-3 && d.abs() < 1e-3);
        let (l, d) = leaning(0., -60.);
        assert!((l - 60. / 90.).abs() < 1e-3 && (d + std::f32::consts::FRAC_PI_2).abs() < 1e-3);
        assert!(leaning(90., 90.).0 < 1.);
    }
    #[test]
    fn what_lies_over_the_canvas_is_not_the_canvas() {
        let a = Area { rect: [0, 0, 100, 100], holes: vec![[10, 10, 20, 20]] };
        assert!(a.has(5, 5) && a.has(20, 20) && !a.has(10, 10) && !a.has(100, 5));
    }
}
