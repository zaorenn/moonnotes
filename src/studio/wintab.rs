//! A tablet's own way of telling pressure (Wintab, `wintab32.dll`), for drivers that hand a pen
//! on as a plain mouse because Windows Ink is turned off in them. Loaded only where such a driver
//! is; `pen` asks it only until a pen of the system's own shows itself.

use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
use windows::core::{s, w};

/// `LOGCONTEXTA` of the Wintab 1.4 specification.
#[repr(C)]
#[derive(Clone, Copy)]
struct Context {
    name: [u8; 40],
    options: u32, status: u32, locks: u32, msg_base: u32, device: u32, rate: u32, data: u32, mode: u32, move_mask: u32, down_mask: u32, up_mask: u32,
    in_org: [i32; 3], in_ext: [i32; 3], out_org: [i32; 3], out_ext: [i32; 3], sens: [u32; 3],
    sys_mode: i32, sys_org: [i32; 2], sys_ext: [i32; 2], sys_sens: [u32; 2],
}
/// What is asked for, in the order the bits of `DATA` stand.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Packet { status: u32, time: u32, x: i32, y: i32, pressure: u32, azimuth: i32, altitude: i32, twist: i32 }
const DATA: u32 = 0x0002 | 0x0004 | 0x0080 | 0x0100 | 0x0400 | 0x1000;
const SYSTEM_CONTEXT: u32 = 4;
const DEVICES: u32 = 100;
const PRESSURE: u32 = 15;
const ORIENTATION: u32 = 17;
const CXO_SYSTEM: u32 = 1;
const INVERTED: u32 = 0x10;

type Info = unsafe extern "system" fn(u32, u32, *mut core::ffi::c_void) -> u32;
type Open = unsafe extern "system" fn(HWND, *mut Context, i32) -> isize;
type Close = unsafe extern "system" fn(isize) -> i32;
type Packets = unsafe extern "system" fn(isize, i32, *mut core::ffi::c_void) -> i32;
type QueueSize = unsafe extern "system" fn(isize, i32) -> i32;
type Overlap = unsafe extern "system" fn(isize, i32) -> i32;

/// A pen as the driver tells it; the place in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading { pub x: f32, pub y: f32, pub p: f32, pub lean: f32, pub dir: f32, pub eraser: bool, /** Milliseconds before the last one. */ pub ago: f32 }

pub struct Tablet { ctx: isize, pub window: isize, close: Close, packets: Packets, overlap: Overlap, most: f32, upright: f32, to: Place, last: Option<Reading> }
/// How far the tablet's numbers go, and the part of the screens it stands for.
#[derive(Clone, Copy, Debug)]
struct Place { ext: [f32; 2], org: [f32; 2], size: [f32; 2] }

fn told(p: &Packet, to: &Place, most: f32, upright: f32, end: u32) -> Reading {
    // a pen without tilt says 0, one that stands says the most
    let lean = if upright > 0. && p.altitude != 0 { (1. - p.altitude.unsigned_abs() as f32 / upright).clamp(0., 1.) } else { 0. };
    Reading {
        x: to.org[0] + p.x as f32 / to.ext[0] * to.size[0], y: to.org[1] + p.y as f32 / to.ext[1] * to.size[1],
        p: (p.pressure as f32 / most).clamp(0., 1.), lean,
        // clockwise from the top, in tenths of a degree
        dir: if lean > 0. { (p.azimuth as f32 / 10. - 90.).to_radians() } else { 0. },
        eraser: p.status & INVERTED != 0, ago: end.wrapping_sub(p.time).min(200) as f32,
    }
}

impl Tablet {
    pub fn open(window: HWND) -> Option<Tablet> {
        unsafe {
            let lib = LoadLibraryExW(w!("wintab32.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            macro_rules! f { ($t:ty, $n:literal) => { std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(GetProcAddress(lib, s!($n))?) } }
            let (info, open, close, packets, queue, overlap) = (f!(Info, "WTInfoA"), f!(Open, "WTOpenA"), f!(Close, "WTClose"), f!(Packets, "WTPacketsGet"), f!(QueueSize, "WTQueueSizeSet"), f!(Overlap, "WTOverlap"));
            // no driver running, no tablet
            if info(0, 0, std::ptr::null_mut()) == 0 { return None }
            let mut c: Context = std::mem::zeroed();
            if info(SYSTEM_CONTEXT, 0, (&raw mut c).cast()) == 0 { return None }
            let (mut force, mut turn) = ([0i32; 4], [0i32; 12]);
            if info(DEVICES, PRESSURE, force.as_mut_ptr().cast()) == 0 || force[1] <= 0 { return None }
            info(DEVICES, ORIENTATION, turn.as_mut_ptr().cast());
            c.options |= CXO_SYSTEM;
            (c.data, c.mode, c.move_mask) = (DATA, 0, DATA);
            // as fine as the tablet itself, counted from the top
            let e = [c.in_ext[0].abs().max(1), c.in_ext[1].abs().max(1)];
            (c.out_org, c.out_ext) = ([0; 3], [e[0], -e[1], c.out_ext[2]]);
            let ctx = open(window, &raw mut c, 1);
            if ctx == 0 { return None }
            // some drivers can only keep a few
            for n in [128, 64, 32, 16] { if queue(ctx, n) != 0 { break } }
            let to = Place { ext: e.map(|v| v as f32), org: c.sys_org.map(|v| v as f32), size: c.sys_ext.map(|v| v.abs() as f32) };
            Some(Tablet { ctx, window: window.0 as isize, close, packets, overlap, most: force[1] as f32, upright: turn[5].abs() as f32, to, last: None })
        }
    }
    /// What the pen did since the last time, the newest last, at the pointer's own place where the two disagree.
    pub fn poll(&mut self) -> Vec<Reading> {
        let mut buf = [Packet::default(); 128];
        let n = unsafe { (self.packets)(self.ctx, buf.len() as i32, buf.as_mut_ptr().cast()) }.clamp(0, 128) as usize;
        if n == 0 { return vec![] }
        let end = buf[n - 1].time;
        let mut v: Vec<Reading> = buf[..n].iter().map(|p| told(p, &self.to, self.most, self.upright, end)).collect();
        let mut at = POINT::default();
        if unsafe { GetCursorPos(&mut at) }.is_ok() { settle(&mut v, (at.x as f32 + 0.5, at.y as f32 + 0.5)); }
        self.last = v.last().copied();
        v
    }
    pub fn last(&self) -> Option<Reading> { self.last }
    /// Over the contexts of other programs again.
    pub fn raise(&self) { unsafe { (self.overlap)(self.ctx, 1); } }
    pub fn shut(self) { unsafe { (self.close)(self.ctx); } }
}
/// A driver that maps the tablet its own way is taken at the pointer.
fn settle(v: &mut Vec<Reading>, at: (f32, f32)) {
    let Some(l) = v.last().copied() else { return };
    if (l.x - at.0).abs() < 4. && (l.y - at.1).abs() < 4. { return }
    v.clear();
    v.push(Reading { x: at.0, y: at.1, ..l });
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn it_is_laid_out_as_the_drivers_have_it() {
        assert_eq!((size_of::<Context>(), size_of::<Packet>()), (172, 32));
    }
    #[test]
    fn a_packet_is_a_place_a_force_and_a_lean() {
        let to = Place { ext: [1000., 500.], org: [2560., 0.], size: [1920., 1080.] };
        let r = told(&Packet { x: 500, y: 250, pressure: 4096, azimuth: 900, altitude: 450, status: INVERTED, time: 90, ..Default::default() }, &to, 8192., 900., 100);
        assert_eq!((r.x, r.y, r.p, r.lean, r.eraser, r.ago), (3520., 540., 0.5, 0.5, true, 10.));
        assert!(r.dir.abs() < 1e-6);
        assert_eq!(told(&Packet::default(), &to, 8192., 900., 0).lean, 0.);
    }
    #[test]
    fn where_the_two_disagree_the_pointer_is_right() {
        let r = |x: f32| Reading { x, y: 10., p: 0.4, lean: 0., dir: 0., eraser: false, ago: 0. };
        let mut v = vec![r(10.), r(12.)];
        settle(&mut v, (13., 10.));
        assert_eq!(v.len(), 2);
        settle(&mut v, (300., 40.));
        assert_eq!(v, vec![Reading { x: 300., y: 40., ..r(0.) }]);
    }
    /// Whatever driver is here, asking it does no harm.
    #[test]
    fn a_driver_is_opened_and_shut() {
        let Some(mut t) = Tablet::open(HWND::default()) else { return };
        t.poll();
        t.raise();
        t.shut();
    }
}
