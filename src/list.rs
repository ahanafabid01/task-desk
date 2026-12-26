// The process list: groups processes of the same app, sorts, filters and draws them. Also draws the startup list.
use crate::{app, draw::*, late, px, sample::{Kind, Proc}, win::*};
use std::{cmp::Ordering, collections::{HashMap, HashSet}, ptr::null, sync::Arc};

pub const COLUMNS: [(&str, i32); 7] = [("Name", 330), ("PID", 72), ("CPU", 84), ("Memory", 104), ("Read and write", 128), ("GPU", 78), ("Threads", 82)];

pub struct Group { key: String, title: Arc<str>, path: Arc<str>, kind: Kind, cpu: f32, mem: u64, io: f64, gpu: f32, threads: u32, pub members: Vec<usize> }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Row { Head(Kind, usize), Group(usize), Child(usize, usize) }
type Key = (String, Option<(u32, i64)>);

pub struct List { pub sort: usize, pub down: bool, pub find: String, groups: Vec<Group>, rows: Vec<Row>, open: HashSet<String>, sel: Option<Key>, busy: bool }

const SERVICES: &str = "Windows services";

/// Processes of the same program become one line, like the tabs of a browser.
pub fn group(procs: &[Proc], find: &str) -> Vec<Group> {
    let (mut out, mut at): (Vec<Group>, HashMap<String, usize>) = (vec![], HashMap::new());
    for (i, p) in procs.iter().enumerate() {
        let service = p.name.eq_ignore_ascii_case("svchost.exe");
        let shown = if service { SERVICES } else { &p.title };
        if !find.is_empty() && ![shown, &p.title, &p.name].iter().any(|s| s.to_lowercase().contains(find)) && !p.pid.to_string().starts_with(find) { continue; }
        let key = if p.path.is_empty() || service { p.name.to_lowercase() } else { p.path.to_lowercase() };
        let n = *at.entry(key.clone()).or_insert_with(|| {
            out.push(Group { key, title: if service { SERVICES.into() } else { p.title.clone() }, path: p.path.clone(), kind: p.kind, cpu: 0.0, mem: 0, io: 0.0, gpu: 0.0, threads: 0, members: vec![] });
            out.len() - 1
        });
        let g = &mut out[n];
        g.kind = g.kind.min(p.kind); // one visible window makes the whole group an app
        g.cpu += p.cpu; g.mem += p.mem; g.io += p.io; g.gpu = (g.gpu + p.gpu).min(100.0); g.threads += p.threads;
        g.members.push(i);
    }
    out
}

impl List {
    pub fn new(sort: usize, down: bool) -> List { List { sort: sort.min(6), down, find: String::new(), groups: vec![], rows: vec![], open: HashSet::new(), sel: None, busy: false } }

    fn arrange(&mut self, procs: &[Proc]) {
        let (sort, down) = (self.sort, self.down);
        self.groups = group(procs, &self.find);
        let dir = |o: Ordering| if down { o.reverse() } else { o };
        let by = |a: (&str, u32, f32, u64, f64, f32, u32), b: (&str, u32, f32, u64, f64, f32, u32)| {
            let o = match sort { 1 => a.1.cmp(&b.1), 2 => a.2.total_cmp(&b.2), 3 => a.3.cmp(&b.3), 4 => a.4.total_cmp(&b.4), 5 => a.5.total_cmp(&b.5), 6 => a.6.cmp(&b.6), _ => a.0.to_lowercase().cmp(&b.0.to_lowercase()) };
            // Equal values keep a steady order, so idle programs do not jump around.
            dir(o).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())).then(a.1.cmp(&b.1))
        };
        let facts = |p: &Proc| (p.pid, p.cpu, p.mem, p.io, p.gpu, p.threads);
        for g in &mut self.groups {
            g.members.sort_by(|&x, &y| { let (p, q) = (&procs[x], &procs[y]); let (a, b) = (facts(p), facts(q)); by((&p.title, a.0, a.1, a.2, a.3, a.4, a.5), (&q.title, b.0, b.1, b.2, b.3, b.4, b.5)) });
        }
        let first = |g: &Group| g.members.iter().map(|&i| procs[i].pid).min().unwrap_or(0);
        self.groups.sort_by(|a, b| {
            let o = by((&a.title, first(a), a.cpu, a.mem, a.io, a.gpu, a.threads), (&b.title, first(b), b.cpu, b.mem, b.io, b.gpu, b.threads));
            if sort == 0 { a.kind.cmp(&b.kind).then(o) } else { o }
        });
        self.rows.clear();
        let mut last = None;
        for (i, g) in self.groups.iter().enumerate() {
            if sort == 0 && last != Some(g.kind) { last = Some(g.kind); self.rows.push(Row::Head(g.kind, self.groups.iter().filter(|x| x.kind == g.kind).count())); }
            self.rows.push(Row::Group(i));
            if g.members.len() > 1 && self.open.contains(&g.key) { self.rows.extend((0..g.members.len()).map(|m| Row::Child(i, m))); }
        }
    }

    fn key(&self, r: Row, procs: &[Proc]) -> Option<Key> {
        match r { Row::Head(..) => None, Row::Group(g) => Some((self.groups[g].key.clone(), None)), Row::Child(g, m) => { let g = &self.groups[g]; let p = procs.get(g.members[m])?; Some((g.key.clone(), Some((p.pid, p.start)))) } }
    }

    pub fn refresh(&mut self) {
        let (h, procs) = (app().procs, &app().snap.procs);
        self.arrange(procs);
        let want = self.sel.clone().and_then(|s| self.rows.iter().position(|r| self.key(*r, procs).as_ref() == Some(&s)));
        if want.is_none() { self.sel = None; }
        self.busy = true;
        unsafe {
            SendMessageW(h, 0x102F, self.rows.len(), 3);
            let now = usize::try_from(SendMessageW(h, 0x100C, usize::MAX, 2)).ok();
            if now != want { state(h, usize::MAX, 0); if let Some(i) = want { state(h, i, 3); } }
            InvalidateRect(h, null(), 0);
        }
        self.busy = false;
        self.head();
    }

    /// Totals in the column titles.
    fn head(&self) {
        let s = &app().snap;
        let gpu = s.gpus.iter().map(|g| g.load).fold(0.0, f32::max);
        let t = ["Name".into(), "PID".into(), format!("CPU  {:.0}%", s.cpu), format!("Memory  {}%", s.mem_used * 100 / s.mem_total.max(1)), "Read and write".into(), format!("GPU  {gpu:.0}%"), "Threads".into()];
        for (i, t) in t.iter().enumerate() { column(app().procs, i, t, None); }
    }

    pub fn select_first(&mut self) {
        let h = app().procs;
        if let Some(i) = self.rows.iter().position(|r| !matches!(r, Row::Head(..))) { unsafe { state(h, usize::MAX, 0); state(h, i, 3); SendMessageW(h, 0x1013, i, 0); } }
    }

    fn current(&self) -> Option<Row> { self.rows.iter().copied().find(|r| self.sel.is_some() && self.key(*r, &app().snap.procs) == self.sel) }

    /// Opens or closes the selected group.
    pub fn toggle(&mut self, open: Option<bool>) {
        let Some(Row::Group(g) | Row::Child(g, _)) = self.current() else { return };
        let g = &self.groups[g];
        if g.members.len() < 2 { return; }
        let key = g.key.clone();
        if open.unwrap_or(!self.open.contains(&key)) { self.open.insert(key); } else { self.open.remove(&key); self.sel = Some((key, None)); }
        self.refresh();
    }

    /// Name, kind and the exact processes behind the selected line.
    pub fn selected(&self) -> Option<(String, Kind, Vec<(u32, i64)>)> {
        let procs = &app().snap.procs;
        match self.current()? {
            Row::Group(g) => { let g = &self.groups[g]; Some((g.title.to_string(), g.kind, g.members.iter().map(|&i| (procs[i].pid, procs[i].start)).collect())) }
            Row::Child(g, m) => { let p = &procs[self.groups[g].members[m]]; Some((p.title.to_string(), p.kind, vec![(p.pid, p.start)])) }
            Row::Head(..) => None,
        }
    }
    pub fn path(&self) -> Option<String> { let (_, _, t) = self.selected()?; app().snap.procs.iter().find(|p| p.pid == t[0].0).map(|p| p.path.to_string()) }

    fn cells(&self, r: Row) -> [String; 7] {
        let procs = &app().snap.procs;
        let line = |name: String, pid: String, cpu: f32, mem: u64, io: f64, gpu: f32, threads: u32| [name, pid, format!("{cpu:.1}%"), size(mem as f64), rate(io), format!("{gpu:.0}%"), threads.to_string()];
        match r {
            Row::Head(k, n) => { let mut c: [String; 7] = Default::default(); c[0] = format!("{} ({n})", match k { Kind::App => "Apps", Kind::Background => "Background", Kind::Windows => "Windows" }); c }
            Row::Group(g) => {
                let g = &self.groups[g];
                let one = g.members.len() == 1;
                line(if one { g.title.to_string() } else { format!("{} ({})", g.title, g.members.len()) }, if one { procs[g.members[0]].pid.to_string() } else { String::new() }, g.cpu, g.mem, g.io, g.gpu, g.threads)
            }
            Row::Child(g, m) => { let p = &procs[self.groups[g].members[m]]; line(p.title.to_string(), p.pid.to_string(), p.cpu, p.mem, p.io, p.gpu, p.threads) }
        }
    }

    pub fn draw(&self, d: &DRAWITEMSTRUCT) {
        let (a, Some(&row)) = (app(), self.rows.get(d.item as usize)) else { return };
        let (t, procs) = (a.theme, &a.snap.procs);
        let cells = self.cells(row);
        let on = unsafe { SendMessageW(d.hwnd, 0x102C, d.item as usize, 2) } != 0;
        let child = matches!(row, Row::Child(..));
        let back = if on { mix(t.back, t.accent, 0.28) } else { t.back };
        fill(d.dc, &d.rc, back);
        let mut x = d.rc.l;
        if let Row::Head(..) = row {
            text(d.dc, &cells[0], RECT { l: x + px(20), t: d.rc.t + px(4), ..d.rc }, a.bold, t.accent, LEFT);
            return;
        }
        // How warm each number is: share of the PC, on a scale where small loads still show.
        let (cpu, mem, io, gpu, path) = match row {
            Row::Group(g) => { let g = &self.groups[g]; (g.cpu, g.mem, g.io, g.gpu, g.path.clone()) }
            Row::Child(g, m) => { let p = &procs[self.groups[g].members[m]]; (p.cpu, p.mem, p.io, p.gpu, p.path.clone()) }
            _ => return,
        };
        let heat = [0.0, 0.0, cpu as f64 / 100.0, mem as f64 / a.snap.mem_total.max(1) as f64 * 2.0, io / 2e8, gpu as f64 / 100.0, 0.0];
        for (i, s) in cells.iter().enumerate() {
            let w = width(d.hwnd, i);
            let mut c = RECT { l: x, t: d.rc.t, r: x + w, b: d.rc.b };
            x += w;
            if i == 0 {
                if let Row::Group(g) = row { if self.groups[g].members.len() > 1 {
                    arrow(d.dc, c.l + px(14), (c.t + c.b) / 2, self.open.contains(&self.groups[g].key), t.dim);
                } }
                c.l += px(if child { 46 } else { 24 });
                let icon = crate::ICONS.lock().unwrap().as_ref().and_then(|m| m.get(&path).copied()).unwrap_or(0);
                if icon != 0 { unsafe { DrawIconEx(d.dc, c.l, (c.t + c.b - px(16)) / 2, icon, px(16), px(16), 0, 0, 3); } }
                c.l += px(26);
                text(d.dc, s, c, a.font, t.ink, LEFT);
            } else {
                if heat[i] > 0.0005 && !on { fill(d.dc, &RECT { l: c.l + 1, ..c }, mix(back, t.accent, (heat[i].sqrt() * 0.55 + 0.03).min(0.5) as f32)); }
                c.r -= px(12);
                let idle = matches!(s.as_str(), "0.0%" | "0%" | "0 KB/s");
                text(d.dc, s, c, a.font, if on || !(idle || i == 1 || i == 6) { t.ink } else { t.dim }, RIGHT);
            }
        }
        if on && a_focus(d.hwnd) { edge(d.dc, d.rc, t.accent); }
    }
}

fn a_focus(h: H) -> bool { unsafe { GetFocus() == h } }
fn edge(dc: H, r: RECT, c: u32) { fill(dc, &RECT { r: r.l + px(3), ..r }, c); }
fn arrow(dc: H, x: i32, y: i32, open: bool, c: u32) {
    let (x, y, u) = (x as f32, y as f32, px(4) as f32);
    let p = if open { [P(x - u, y - u / 2.0), P(x, y + u / 2.0), P(x + u, y - u / 2.0)] } else { [P(x - u / 2.0, y - u), P(x + u / 2.0, y), P(x - u / 2.0, y + u)] };
    Gfx::on(dc).lines(&p, c, 255, px(1) as f32 * 1.3);
}

pub fn draw_startup(d: &DRAWITEMSTRUCT) {
    let a = app();
    let Some(e) = a.startup.get(d.item as usize) else { return };
    let t = a.theme;
    let on = unsafe { SendMessageW(d.hwnd, 0x102C, d.item as usize, 2) } != 0;
    fill(d.dc, &d.rc, if on { mix(t.back, t.accent, 0.28) } else { t.back });
    let mut x = d.rc.l;
    for (i, s) in startup_cells(e).iter().enumerate() {
        let w = width(d.hwnd, i);
        text(d.dc, s, RECT { l: x + px(if i == 0 { 24 } else { 12 }), t: d.rc.t, r: x + w - px(8), b: d.rc.b }, a.font, if on || i == 0 || i == 1 && e.on { t.ink } else { t.dim }, LEFT);
        x += w;
    }
    if on && a_focus(d.hwnd) { edge(d.dc, d.rc, t.accent); }
}
fn startup_cells(e: &crate::startup::Entry) -> [String; 4] {
    [e.name.trim_end_matches(".lnk").to_string(), if e.on { "On" } else { "Off" }.into(), if e.all_users { "All users" } else { "You" }.into(), e.command.clone()]
}

unsafe fn state(h: H, i: usize, s: u32) {
    let mut v: LVITEM = std::mem::zeroed();
    (v.state, v.state_mask) = (s, 3);
    SendMessageW(h, 0x102B, i, &v as *const LVITEM as isize);
}
fn width(h: H, i: usize) -> i32 { unsafe { SendMessageW(h, 0x101D, i, 0) as i32 } }

fn column(h: H, i: usize, name: &str, w: Option<i32>) {
    unsafe {
        let head = SendMessageW(h, 0x101F, 0, 0);
        let mut old = [0u16; 64];
        let mut q: HDITEM = std::mem::zeroed();
        (q.mask, q.text, q.text_max) = (2, old.as_mut_ptr(), 64);
        SendMessageW(head, 0x120B, i, &mut q as *mut HDITEM as isize);
        if w.is_none() && narrow(&old) == name { return; }
        let mut n = wide(name);
        let mut c: LVCOLUMN = std::mem::zeroed();
        (c.mask, c.text) = (4, n.as_mut_ptr());
        if let Some(w) = w { c.mask |= 2; c.cx = w; SendMessageW(h, 0x1061, i, &c as *const LVCOLUMN as isize); } else { SendMessageW(h, 0x1060, i, &c as *const LVCOLUMN as isize); }
    }
}

pub unsafe fn create(parent: H, id: usize, cols: &[(&str, i32)]) -> H {
    let h = CreateWindowExW(0, wide("SysListView32").as_ptr(), wide(if id == crate::PROCS { "Processes" } else { "Startup apps" }).as_ptr(), 0x4001_140D, 0, 0, 0, 0, parent, id as H, GetModuleHandleW(null()), std::ptr::null_mut());
    SendMessageW(h, 0x1036, 0, 0x10020);
    for (i, c) in cols.iter().enumerate() { column(h, i, c.0, Some(px(c.1))); }
    for (w, f) in [(h, list_proc as *const () as isize), (SendMessageW(h, 0x101F, 0, 0), head_proc as *const () as isize)] { SetWindowLongPtrW(w, -21, SetWindowLongPtrW(w, -4, f)); }
    h
}

/// Row height and column widths for the current screen scale. The first column takes the space that is left.
pub unsafe fn scale(h: H, widths: &[i32]) {
    let mut p = WINDOWPOS { hwnd: h, after: 0, x: 0, y: 0, cx: 0, cy: 0, flags: 0x17 };
    SendMessageW(h, 0x47, 0, &mut p as *mut WINDOWPOS as isize); // asks for the row height again
    for (i, w) in widths.iter().enumerate() { SendMessageW(h, 0x101E, i, px(*w) as isize); }
    fit(h);
}
unsafe fn fit(h: H) {
    let mut r = RECT::default();
    GetClientRect(h, &mut r);
    if r.r == 0 { return; }
    let (stretch, n) = if h == app().starts { (3, 4) } else { (0, 7) };
    let rest: i32 = (0..n).filter(|i| *i != stretch).map(|i| width(h, i)).sum();
    SendMessageW(h, 0x101E, stretch, (r.r - rest).max(px(200)) as isize);
}

pub unsafe fn colours(h: H, t: &Theme) {
    if let Some(f) = late_ordinal("uxtheme.dll", 133) { std::mem::transmute::<Ptr, unsafe extern "system" fn(H, i32) -> i32>(f)(h, t.dark as i32); }
    if let Some(f) = late!("uxtheme.dll", SetWindowTheme(H, *const u16, *const u16) -> i32) { f(h, wide(if t.dark { "DarkMode_Explorer" } else { "Explorer" }).as_ptr(), null()); }
    SendMessageW(h, 0x1001, 0, t.back as isize);
    SendMessageW(h, 0x1026, 0, t.back as isize);
    SendMessageW(h, 0x1024, 0, t.ink as isize);
}

/// Draws the column titles, which Windows itself would paint black on dark.
unsafe extern "system" fn list_proc(h: H, m: u32, w: usize, l: isize) -> isize {
    if m == 5 { let r = CallWindowProcW(GetWindowLongPtrW(h, -21), h, m, w, l); fit(h); return r; }
    if m == 0x4E && (*(l as *const NMHDR)).code == -12 {
        let (d, a) = (&*(l as *const NMCUSTOMDRAW), app());
        let t = a.theme;
        if d.stage == 1 { let mut r = RECT::default(); GetClientRect(d.hdr.from, &mut r); fill(d.dc, &r, t.back); return 0x20 | 0x10; }
        if d.stage == 0x10001 {
            let mut b = [0u16; 64];
            let mut q: HDITEM = std::mem::zeroed();
            (q.mask, q.text, q.text_max) = (2, b.as_mut_ptr(), 64);
            SendMessageW(d.hdr.from, 0x120B, d.item, &mut q as *mut HDITEM as isize);
            let procs = h == a.procs;
            let sorted = procs && a.list.sort == d.item;
            let name = narrow(&b) + if sorted { if a.list.down { "  ↓" } else { "  ↑" } } else { "" };
            fill(d.dc, &d.rc, if d.state & 1 != 0 { t.hover } else { t.back });
            let right = procs && d.item > 0;
            text(d.dc, &name, RECT { l: d.rc.l + px(if d.item == 0 { 24 } else { 12 }), r: d.rc.r - px(if right { 12 } else { 4 }), ..d.rc }, a.small, if sorted { t.ink } else { t.dim }, if right { RIGHT } else { LEFT });
            fill(d.dc, &RECT { t: d.rc.b - 1, ..d.rc }, t.line);
            return 4;
        }
        if d.stage == 2 { return 0; }
    }
    CallWindowProcW(GetWindowLongPtrW(h, -21), h, m, w, l)
}
unsafe extern "system" fn head_proc(h: H, m: u32, w: usize, l: isize) -> isize {
    let r = CallWindowProcW(GetWindowLongPtrW(h, -21), h, m, w, l);
    if m == 0x1205 { // the header asks how tall it should be
        #[repr(C)] struct Layout { rc: *mut RECT, pos: *mut WINDOWPOS }
        let q = &*(l as *const Layout);
        (*q.pos).cy = px(32);
        (*q.rc).t = px(32);
    }
    r
}

pub unsafe fn notify(l: isize) -> isize {
    let (n, a) = (&*(l as *const NMHDR), app());
    let procs = n.id == crate::PROCS;
    if n.id != crate::PROCS && n.id != crate::STARTS { return 0; }
    match n.code {
        -12 => { // Windows draws column lines below the last row; cover them
            let d = &*(l as *const NMCUSTOMDRAW);
            if d.stage == 1 { return 0x10; }
            if d.stage == 2 {
                let mut r = RECT::default();
                GetClientRect(n.from, &mut r);
                let count = SendMessageW(n.from, 0x1004, 0, 0);
                let mut last = RECT::default();
                r.t = if count > 0 && SendMessageW(n.from, 0x100E, count as usize - 1, &mut last as *mut RECT as isize) != 0 { last.b } else { px(32) };
                if r.t < r.b { fill(d.dc, &r, a.theme.back); }
                if procs && count == 0 && !a.list.find.is_empty() { text(d.dc, "Nothing running matches your search.", RECT { l: px(24), t: px(44), r: r.r, b: px(74) }, a.font, a.theme.dim, LEFT); }
            }
        }
        -177 => { // the text of a cell, also what screen readers get
            let i = &mut (*(l as *mut NMLVDISPINFO)).item;
            if i.mask & 1 != 0 && i.text_max > 0 {
                let (row, col) = (i.item as usize, i.sub as usize);
                let s = if procs { a.list.rows.get(row).map(|r| a.list.cells(*r)[col.min(6)].clone()) } else { a.startup.get(row).map(|e| startup_cells(e)[col.min(3)].clone()) }.unwrap_or_default();
                let w: Vec<u16> = s.encode_utf16().take(i.text_max as usize - 1).chain([0]).collect();
                i.text.copy_from_nonoverlapping(w.as_ptr(), w.len());
            }
        }
        -101 if procs && !a.list.busy => {
            let c = &*(l as *const NMLISTVIEW);
            if c.changed & 8 != 0 && c.new & 2 != 0 { a.list.sel = a.list.rows.get(c.item as usize).and_then(|r| a.list.key(*r, &a.snap.procs)); }
            else if c.item == -1 || c.old & 2 != 0 { a.list.sel = None; }
            crate::act_label();
            InvalidateRect(a.procs, null(), 0);
        }
        -101 => { crate::act_label(); InvalidateRect(a.starts, null(), 0); }
        -108 if procs => {
            let c = (*(l as *const NMLISTVIEW)).sub as usize;
            if a.list.sort == c { a.list.down = !a.list.down; } else { a.list.sort = c; a.list.down = c > 1; }
            a.list.refresh();
            InvalidateRect(SendMessageW(a.procs, 0x101F, 0, 0), null(), 0);
        }
        -2 if procs => { let c = &*(l as *const NMLISTVIEW); if c.item >= 0 && c.pt.x < px(26) { a.list.toggle(None); } }
        -3 if procs => a.list.toggle(None),
        _ => {}
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(pid: u32, title: &str, path: &str, kind: Kind, cpu: f32, mem: u64) -> Proc { Proc { pid, start: pid as i64, name: title.into(), title: title.into(), path: path.into(), kind, cpu, mem, io: 0.0, gpu: 0.0, threads: 1 } }
    #[test] fn groups_sorts_and_filters() {
        let all = [p(1, "Web", r"C:\web.exe", Kind::Background, 1.0, 10), p(2, "Web", r"C:\WEB.exe", Kind::App, 2.0, 20), p(3, "Alpha", r"C:\a.exe", Kind::Background, 9.0, 5), p(4, "Zed", "", Kind::Windows, 0.0, 1)];
        let mut l = List::new(0, false);
        l.arrange(&all);
        assert_eq!(l.rows, [Row::Head(Kind::App, 1), Row::Group(0), Row::Head(Kind::Background, 1), Row::Group(1), Row::Head(Kind::Windows, 1), Row::Group(2)]);
        assert_eq!((l.groups[0].cpu, l.groups[0].mem, l.groups[0].members.len()), (3.0, 30, 2));
        l.open.insert(r"c:\web.exe".into()); l.sort = 2; l.down = true;
        l.arrange(&all);
        assert_eq!(l.rows, [Row::Group(0), Row::Group(1), Row::Child(1, 0), Row::Child(1, 1), Row::Group(2)]);
        assert_eq!(&*l.groups[0].title, "Alpha");
        l.find = "4".into(); l.arrange(&all);
        assert_eq!(&*l.groups[0].title, "Zed"); assert_eq!(l.groups.len(), 1);
        // What is on screen can be found, and a PID while it is still being typed.
        let mut service = p(5120, "Host Process", "", Kind::Windows, 0.0, 1);
        service.name = "svchost.exe".into();
        for (find, hits) in [("windows serv", 1), ("svchost", 1), ("51", 1), ("12", 0)] { assert_eq!(group(&[service.clone()], find).len(), hits, "{find}"); }
    }
}
