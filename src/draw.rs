// Colours, fonts and smooth shapes.
use crate::{late, win::*};
use std::ptr::null_mut;

#[derive(Clone, Copy)]
pub struct Theme { pub dark: bool, pub back: u32, pub card: u32, pub hover: u32, pub line: u32, pub ink: u32, pub dim: u32, pub accent: u32 }

pub fn mix(a: u32, b: u32, k: f32) -> u32 {
    let f = |s: u32| { let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32); ((x + (y - x) * k.clamp(0.0, 1.0)).round() as u32) << s };
    f(0) | f(8) | f(16)
}
fn light(c: u32) -> f32 {
    let f = |s: u32| { let v = (c >> s & 255) as f32 / 255.0; if v <= 0.04 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    0.2126 * f(0) + 0.7152 * f(8) + 0.0722 * f(16)
}
pub fn contrast(a: u32, b: u32) -> f32 { let (x, y) = (light(a), light(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) }

impl Theme {
    pub fn now() -> Theme {
        let dark = Key::open(HKCU, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", false).and_then(|k| k.number("AppsUseLightTheme")) == Some(0);
        let accent = Key::open(HKCU, r"Software\Microsoft\Windows\DWM", false).and_then(|k| k.number("AccentColor")).unwrap_or(0xD47800) & 0xFFFFFF;
        Theme::new(dark, accent)
    }
    pub fn new(dark: bool, accent: u32) -> Theme {
        let mut t = if dark { Theme { dark, back: 0x1C1C1C, card: 0x292929, hover: 0x333333, line: 0x3A3A3A, ink: 0xF5F5F5, dim: 0xA8A8A8, accent } }
            else { Theme { dark, back: 0xF7F7F7, card: 0xFFFFFF, hover: 0xECECEC, line: 0xDDDDDD, ink: 0x1B1B1B, dim: 0x5F5F5F, accent } };
        while contrast(t.accent, t.back) < 4.5 { t.accent = mix(t.accent, t.ink, 0.1); }
        t
    }
}

fn argb(c: u32, a: u32) -> u32 { a << 24 | (c & 255) << 16 | c & 0xFF00 | c >> 16 & 255 }

#[repr(C)] #[derive(Clone, Copy)] pub struct P(pub f32, pub f32);

/// Smooth shapes through GDI+, which is part of Windows.
pub struct Gfx(usize);
impl Gfx {
    pub fn on(dc: H) -> Gfx {
        unsafe {
            static START: std::sync::Once = std::sync::Once::new();
            START.call_once(|| if let Some(f) = late!("gdiplus.dll", GdiplusStartup(*mut usize, *const [u64; 3], Ptr) -> i32) { let mut t = 0; f(&mut t, &[1, 0, 0], null_mut()); });
            let mut g = 0;
            if let (Some(f), Some(s)) = (late!("gdiplus.dll", GdipCreateFromHDC(H, *mut usize) -> i32), late!("gdiplus.dll", GdipSetSmoothingMode(usize, i32) -> i32)) { f(dc, &mut g); s(g, 4); }
            Gfx(g)
        }
    }
    pub fn round(&self, r: RECT, rad: f32, c: u32, a: u32) {
        unsafe {
            let (Some(new), Some(arc), Some(close), Some(del)) = (late!("gdiplus.dll", GdipCreatePath(i32, *mut usize) -> i32), late!("gdiplus.dll", GdipAddPathArc(usize, f32, f32, f32, f32, f32, f32) -> i32),
                late!("gdiplus.dll", GdipClosePathFigure(usize) -> i32), late!("gdiplus.dll", GdipDeletePath(usize) -> i32)) else { return };
            let Some(fill) = late!("gdiplus.dll", GdipFillPath(usize, usize, usize) -> i32) else { return };
            let (x, y, w, h) = (r.l as f32, r.t as f32, (r.r - r.l) as f32 - 0.5, (r.b - r.t) as f32 - 0.5);
            let d = (rad * 2.0).min(w).min(h);
            if d <= 0.0 { return; }
            let mut p = 0;
            new(0, &mut p);
            arc(p, x, y, d, d, 180.0, 90.0); arc(p, x + w - d, y, d, d, 270.0, 90.0); arc(p, x + w - d, y + h - d, d, d, 0.0, 90.0); arc(p, x, y + h - d, d, d, 90.0, 90.0);
            close(p);
            self.brush(argb(c, a), |b| { fill(self.0, b, p); });
            del(p);
        }
    }
    pub fn area(&self, pts: &[P], c: u32, a: u32) {
        unsafe { if let Some(f) = late!("gdiplus.dll", GdipFillPolygon(usize, usize, *const P, i32, i32) -> i32) { self.brush(argb(c, a), |b| { f(self.0, b, pts.as_ptr(), pts.len() as i32, 0); }); } }
    }
    pub fn lines(&self, pts: &[P], c: u32, a: u32, w: f32) {
        unsafe {
            let (Some(new), Some(draw), Some(del)) = (late!("gdiplus.dll", GdipCreatePen1(u32, f32, i32, *mut usize) -> i32), late!("gdiplus.dll", GdipDrawLines(usize, usize, *const P, i32) -> i32), late!("gdiplus.dll", GdipDeletePen(usize) -> i32)) else { return };
            let mut p = 0;
            new(argb(c, a), w, 2, &mut p);
            draw(self.0, p, pts.as_ptr(), pts.len() as i32);
            del(p);
        }
    }
    unsafe fn brush(&self, c: u32, f: impl FnOnce(usize)) {
        let (Some(new), Some(del)) = (late!("gdiplus.dll", GdipCreateSolidFill(u32, *mut usize) -> i32), late!("gdiplus.dll", GdipDeleteBrush(usize) -> i32)) else { return };
        let mut b = 0;
        new(c, &mut b);
        f(b);
        del(b);
    }
}
impl Drop for Gfx { fn drop(&mut self) { unsafe { if let Some(f) = late!("gdiplus.dll", GdipDeleteGraphics(usize) -> i32) { f(self.0); } } } }

pub fn fill(dc: H, r: &RECT, c: u32) { unsafe { let b = CreateSolidBrush(c); FillRect(dc, r, b); DeleteObject(b); } }

pub const LEFT: u32 = 0; pub const CENTER: u32 = 1; pub const RIGHT: u32 = 2;
pub fn text(dc: H, s: &str, mut r: RECT, font: H, c: u32, align: u32) {
    let w: Vec<u16> = s.encode_utf16().collect();
    if w.is_empty() { return; }
    unsafe { SelectObject(dc, font); SetBkMode(dc, 1); SetTextColor(dc, c); DrawTextW(dc, w.as_ptr(), w.len() as i32, &mut r, align | 0x4 | 0x20 | 0x800 | 0x8000); }
}

/// Paints without flicker: everything goes to a bitmap first.
pub fn buffered(dc: H, r: RECT, f: impl FnOnce(H)) {
    unsafe {
        let (w, h) = (r.r - r.l, r.b - r.t);
        let m = CreateCompatibleDC(dc);
        let b = CreateCompatibleBitmap(dc, w, h);
        let old = SelectObject(m, b);
        f(m);
        BitBlt(dc, r.l, r.t, w, h, m, 0, 0, 0xCC0020);
        SelectObject(m, old); DeleteObject(b); DeleteDC(m);
    }
}

pub fn size(b: f64) -> String {
    for (u, n) in [("TB", 1u64 << 40), ("GB", 1 << 30), ("MB", 1 << 20)] { if b >= n as f64 { let v = b / n as f64; return if v < 100.0 { format!("{v:.1} {u}") } else { format!("{v:.0} {u}") }; } }
    format!("{:.0} KB", b / 1024.0)
}
pub fn rate(b: f64) -> String { if b < 1.0 { "0 KB/s".into() } else if b < 1048576.0 { format!("{:.0} KB/s", (b / 1024.0).ceil()) } else { size(b) + "/s" } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn sizes_read_well() {
        assert_eq!(size(0.0), "0 KB"); assert_eq!(size(5.5 * 1048576.0), "5.5 MB"); assert_eq!(size(250.0 * 1048576.0), "250 MB"); assert_eq!(rate(10.0), "1 KB/s");
    }
    #[test] fn every_accent_is_readable() {
        for dark in [false, true] { for a in [0x000000, 0xFFFFFF, 0x808080, 0x0000FF, 0xFF0000, 0x00FFFF, 0xD47800] {
            let t = Theme::new(dark, a); assert!(contrast(t.accent, t.back) >= 4.5 && contrast(t.dim, t.card) >= 4.5 && contrast(t.ink, t.hover) >= 7.0);
        } }
    }
}
