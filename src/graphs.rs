// The Performance page: one tile per part of the PC and a large graph of the last minute.
use crate::{app, draw::*, px, sample::Snapshot, win::*};
use std::{collections::{HashMap, VecDeque}, ptr::null};

const POINTS: usize = 60;
#[derive(Default)] pub struct Graphs { all: Vec<Track>, past: HashMap<String, VecDeque<f64>>, pub pick: usize }
struct Track { name: String, detail: String, value: String, now: f64, percent: bool, facts: Vec<(&'static str, String)> }

impl Graphs {
    pub fn add(&mut self, s: &Snapshot) {
        let mut all = vec![];
        let up = format!("{}:{:02}:{:02}:{:02}", s.up / 86400, s.up / 3600 % 24, s.up / 60 % 60, s.up % 60);
        all.push(Track { name: "CPU".into(), detail: s.cpu_name.clone(), value: format!("{:.0}%", s.cpu), now: s.cpu as f64, percent: true, facts: vec![
            ("In use", format!("{:.0}%", s.cpu)), ("Processes", s.procs.len().to_string()), ("Threads", s.threads.to_string()), ("Handles", s.handles.to_string()), ("Logical processors", s.cores.len().to_string()), ("Time since start", up)] });
        let used = s.mem_used as f64 * 100.0 / s.mem_total.max(1) as f64;
        all.push(Track { name: "Memory".into(), detail: size(s.mem_total as f64), value: format!("{used:.0}%"), now: used, percent: true, facts: vec![
            ("In use", size(s.mem_used as f64)), ("Available", size((s.mem_total - s.mem_used) as f64)), ("Cached", size(s.cached as f64)), ("Committed", format!("{} of {}", size(s.commit as f64), size(s.commit_limit as f64))), ("Paged pool", size(s.paged as f64)), ("Non-paged pool", size(s.nonpaged as f64))] });
        for d in &s.disks { all.push(Track { name: d.name.clone(), detail: "Active time".into(), value: format!("{:.0}%", d.load), now: d.load as f64, percent: true, facts: vec![("Active", format!("{:.0}%", d.load)), ("Read", rate(d.a)), ("Write", rate(d.b))] }); }
        for n in &s.nets { all.push(Track { name: n.name.clone(), detail: n.detail.clone(), value: rate(n.a + n.b), now: n.a + n.b, percent: false, facts: vec![("Receive", rate(n.a)), ("Send", rate(n.b))] }); }
        for g in &s.gpus { all.push(Track { name: g.name.clone(), detail: g.detail.clone(), value: format!("{:.0}%", g.load), now: g.load as f64, percent: true, facts: vec![("In use", format!("{:.0}%", g.load)), ("Own memory in use", size(g.a)), ("Own memory", size(g.b))] }); }
        for t in &all { let p = self.past.entry(t.name.clone()).or_default(); p.push_back(t.now); if p.len() > POINTS { p.pop_front(); } }
        self.past.retain(|k, _| all.iter().any(|t| t.name == *k));
        // Keeps the chosen tile when a cable or drive is plugged in.
        let name = self.all.get(self.pick).map(|t| t.name.clone());
        self.pick = name.and_then(|n| all.iter().position(|t| t.name == n)).unwrap_or(0);
        self.all = all;
    }
    fn top(&self, t: &Track) -> f64 { if t.percent { 100.0 } else { scale_for(self.past[&t.name].iter().copied().fold(0.0, f64::max)) } }
}

/// A round number a little above the highest value, so a network graph has a scale that reads well.
pub fn scale_for(max: f64) -> f64 {
    let mut s = 102400.0;
    while s < max { s *= if (s / 102400.0f64).log10().fract().abs() < 0.01 { 5.0 } else { 2.0 }; }
    s
}

fn tile(i: usize) -> RECT { let (y, h) = (px(8) + i as i32 * px(68), px(62)); RECT { l: px(12), t: y, r: px(232), b: y + h } }

fn plot(g: &Gfx, r: RECT, v: &VecDeque<f64>, top: f64, c: u32, w: f32) {
    if v.len() < 2 { return; }
    let (x0, x1, y0, y1) = (r.l as f32, r.r as f32, r.t as f32, r.b as f32);
    let step = (x1 - x0) / (POINTS - 1) as f32;
    let mut p: Vec<P> = v.iter().rev().enumerate().map(|(i, v)| P(x1 - i as f32 * step, y1 - (y1 - y0) * (v / top).clamp(0.0, 1.0) as f32)).collect();
    g.lines(&p, c, 255, w);
    let last = p[p.len() - 1].0;
    p.extend([P(last, y1), P(x1, y1)]);
    g.area(&p, c, 38);
}

fn paint(dc: H, r: RECT) {
    let (a, q) = (app(), &app().tracks);
    let t = a.theme;
    fill(dc, &r, t.back);
    for (i, k) in q.all.iter().enumerate() {
        let b = tile(i);
        let on = i == q.pick;
        {
            let g = Gfx::on(dc);
            g.round(b, px(8) as f32, if on { t.hover } else { t.back }, 255);
            if on { g.round(RECT { l: b.l, t: b.t + px(20), r: b.l + px(3), b: b.b - px(20) }, px(2) as f32, t.accent, 255); }
            plot(&g, RECT { l: b.l + px(140), t: b.t + px(14), r: b.r - px(12), b: b.b - px(14) }, &q.past[&k.name], q.top(k), if on { t.accent } else { t.dim }, px(1) as f32 * 1.2);
        }
        text(dc, &k.name, RECT { l: b.l + px(14), t: b.t + px(9), r: b.l + px(134), b: b.t + px(32) }, a.font, t.ink, LEFT);
        text(dc, &k.value, RECT { l: b.l + px(14), t: b.t + px(31), r: b.l + px(134), b: b.b - px(9) }, a.small, t.dim, LEFT);
    }
    let Some(k) = q.all.get(q.pick) else { text(dc, "Measuring", r, a.font, t.dim, CENTER); return };
    let (l, right) = (px(256), r.r - px(20));
    text(dc, &k.name, RECT { l, t: px(4), r: (l + right) / 2, b: px(44) }, a.big, t.ink, LEFT);
    text(dc, &k.detail, RECT { l: (l + right) / 2 - px(60), t: px(10), r: right, b: px(44) }, a.font, t.dim, RIGHT);
    let cores = if q.pick == 0 { px(64) } else { 0 };
    let rows = (k.facts.len() as i32 + 2) / 3;
    let g0 = RECT { l, t: px(76), r: right, b: (r.b - px(56) * rows - px(28) - cores).max(px(140)) };
    let top = q.top(k);
    text(dc, &if k.percent { "100%".into() } else { rate(top) }, RECT { l, t: px(52), r: right, b: px(72) }, a.small, t.dim, RIGHT);
    text(dc, "Last 60 seconds", RECT { l, t: px(52), r: right, b: px(72) }, a.small, t.dim, LEFT);
    {
        let g = Gfx::on(dc);
        g.round(g0, px(8) as f32, t.card, 255);
        for i in 1..4 { let y = (g0.t + (g0.b - g0.t) * i / 4) as f32; g.lines(&[P(g0.l as f32, y), P(g0.r as f32, y)], t.line, 160, 1.0); }
        plot(&g, RECT { t: g0.t + px(4), ..g0 }, &q.past[&k.name], top, t.accent, px(2) as f32);
        // One bar for each logical processor.
        let n = a.snap.cores.len() as i32;
        if cores > 0 && n > 0 {
            let (y0, y1, w) = (g0.b + px(16), g0.b + px(52), right - l);
            for (i, c) in a.snap.cores.iter().enumerate() {
                let (x0, x1) = (l + w * i as i32 / n, l + w * (i as i32 + 1) / n - px(4));
                g.round(RECT { l: x0, t: y0, r: x1, b: y1 }, px(3) as f32, t.card, 255);
                let h = ((y1 - y0) as f32 * c / 100.0) as i32;
                if h > 1 { g.round(RECT { l: x0, t: y1 - h, r: x1, b: y1 }, px(3) as f32, t.accent, 255); }
            }
        }
    }
    let w = (right - l) / 3;
    for (i, (name, v)) in k.facts.iter().enumerate() {
        let (x, y) = (l + i as i32 % 3 * w, g0.b + cores + px(16) + i as i32 / 3 * px(56));
        text(dc, name, RECT { l: x, t: y, r: x + w - px(8), b: y + px(18) }, a.small, t.dim, LEFT);
        text(dc, v, RECT { l: x, t: y + px(18), r: x + w - px(8), b: y + px(44) }, a.bold, t.ink, LEFT);
    }
}

fn choose(h: H, i: usize) {
    let q = &mut app().tracks;
    if i >= q.all.len() { return; }
    q.pick = i;
    // The window's name carries the reading for screen readers.
    let k = &q.all[i];
    unsafe { SetWindowTextW(h, wide(&format!("Performance, {} {}", k.name, k.value)).as_ptr()); InvalidateRect(h, null(), 0); }
}

pub unsafe extern "system" fn proc(h: H, m: u32, w: usize, l: isize) -> isize {
    match m {
        0x14 => 1,
        0xF => {
            let mut p: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut p);
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            buffered(dc, r, |dc| paint(dc, r));
            EndPaint(h, &p);
            0
        }
        0x201 => {
            SetFocus(h);
            let (x, y) = (l as i16 as i32, (l >> 16) as i16 as i32);
            if let Some(i) = (0..app().tracks.all.len()).find(|i| { let t = tile(*i); x >= t.l && x < t.r && y >= t.t && y < t.b }) { choose(h, i); }
            0
        }
        0x87 => 1, // wants the arrow keys
        0x100 => { let p = app().tracks.pick; match w { 0x26 | 0x25 if p > 0 => choose(h, p - 1), 0x28 | 0x27 => choose(h, p + 1), _ => {} } 0 }
        5 => { InvalidateRect(h, null(), 0); 0 }
        _ => DefWindowProcW(h, m, w, l),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn scale_grows_in_round_steps() {
        assert_eq!(scale_for(0.0), 102400.0); assert_eq!(scale_for(150000.0), 512000.0); assert_eq!(scale_for(600000.0), 1024000.0); assert_eq!(scale_for(2e6), 5120000.0);
    }
}
