#![windows_subsystem = "windows"]
// Task Desk: a task manager for Windows. This file is the window; measuring is in sample.rs, drawing in draw.rs.
mod draw; mod graphs; mod list; mod replace; mod sample; mod startup; mod win;

use draw::*;
use sample::{Kind, Sampler, Snapshot};
use std::{collections::HashMap, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, Arc, Mutex, OnceLock}, thread::Thread, time::Duration};
use win::*;

const SETTINGS: &str = r"Software\TaskDesk";
const PAGES: [(&str, u16); 4] = [("Processes", 0xE9D5), ("Performance", 0xE9D9), ("Startup apps", 0xE7B5), ("Settings", 0xE713)];
const NAV: usize = 10; const SEARCH: usize = 20; const ACT: usize = 21; const NEW: usize = 22; const PROCS: usize = 30; const STARTS: usize = 31; const GRAPHS: usize = 40; const OPT: usize = 50;
const WM_SNAPSHOT: u32 = 0x8001; const WM_ICONS: u32 = 0x8002;

pub struct App {
    pub h: H, pub theme: Theme, pub dpi: i32, pub page: usize, pub snap: Snapshot,
    pub search: H, pub procs: H, pub starts: H, pub graphs: H, act: H, new: H, nav: [H; 4], opts: [H; 3],
    pub font: H, pub bold: H, pub title: H, pub big: H, pub small: H, glyph: H, card: H,
    pub list: list::List, pub startup: Vec<startup::Entry>, pub tracks: graphs::Graphs, on_top: bool, keys: bool, hot: H, last: H,
}

static APP: AtomicIsize = AtomicIsize::new(0);
/// The one window's state. Only the window's own thread calls this.
#[allow(clippy::mut_from_ref)]
pub fn app() -> &'static mut App { unsafe { &mut *(APP.load(Relaxed) as *mut App) } }

static LATEST: Mutex<Option<Snapshot>> = Mutex::new(None);
pub static ICONS: Mutex<Option<HashMap<Arc<str>, H>>> = Mutex::new(None);
static SHOWN: AtomicBool = AtomicBool::new(true);
static WORKER: OnceLock<Thread> = OnceLock::new();

pub fn px(v: i32) -> i32 { v * app().dpi / 96 }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).map(|a| a.to_lowercase()).collect();
    let has = |a: &str| args.iter().any(|x| x == a);
    unsafe {
        if let Some(f) = late!("user32.dll", SetProcessDpiAwarenessContext(isize) -> i32) { f(-4); }
        if has("--replace") || has("--restore") {
            let r = if has("--replace") { replace::turn_on() } else { replace::turn_off() };
            if let Err(e) = &r { say(0, e); }
            // If it does not close, the switch still works from the next time on.
            if r.is_ok() && has("--replace") { replace::close_windows_one(); }
            std::process::exit(r.is_err() as i32);
        }
        // Stay usable while the PC is struggling: that is when people open this.
        SetPriorityClass(GetCurrentProcess(), 0x80);
        if !has("--new") && show_existing() { return; }
        let page = if has("/startup") { Some(2) } else { args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).filter(|p| *p < 4) };
        run(page);
    }
}

/// Brings an already open window forward. If it hangs or does not react, a new one opens instead.
unsafe fn show_existing() -> bool {
    let h = FindWindowW(wide("TaskDesk").as_ptr(), null());
    if h == 0 || IsHungAppWindow(h) != 0 { return false; }
    if IsIconic(h) != 0 { ShowWindowAsync(h, 9); }
    SetForegroundWindow(h);
    std::thread::sleep(Duration::from_millis(250));
    IsIconic(h) == 0
}

pub fn say(h: H, t: &str) { unsafe { MessageBoxW(h, wide(t).as_ptr(), wide("Task Desk").as_ptr(), 0x30); } }
fn ask(h: H, t: &str) -> bool { unsafe { MessageBoxW(h, wide(t).as_ptr(), wide("Task Desk").as_ptr(), 0x134) == 6 } }

unsafe fn run(page: Option<usize>) {
    CoInitializeEx(null_mut(), 2);
    InitCommonControlsEx(&[8, 0x1]);
    let theme = Theme::now();
    if let Some(f) = late_ordinal("uxtheme.dll", 135) { std::mem::transmute::<Ptr, unsafe extern "system" fn(i32) -> i32>(f)(1); }
    let inst = GetModuleHandleW(null());
    let mut c = WNDCLASS { style: 0, wndproc: proc, cls: 0, wnd: 0, inst, icon: LoadIconW(inst, 1), cursor: LoadCursorW(0, 32512), back: 0, menu: null(), name: wide("TaskDesk").leak().as_ptr() };
    RegisterClassW(&c);
    (c.wndproc, c.name) = (graphs::proc, wide("TaskDeskGraphs").leak().as_ptr());
    RegisterClassW(&c);

    let set = Key::open(HKCU, SETTINGS, false);
    let num = |n: &str| set.as_ref().and_then(|k| k.number(n));
    let a = Box::leak(Box::new(App {
        h: 0, theme, dpi: GetDpiForSystem() as i32, page: page.or(num("Page").map(|p| p as usize)).filter(|p| *p < 4).unwrap_or(0), snap: Snapshot::default(),
        search: 0, procs: 0, starts: 0, graphs: 0, act: 0, new: 0, nav: [0; 4], opts: [0; 3], font: 0, bold: 0, title: 0, big: 0, small: 0, glyph: 0, card: 0,
        list: list::List::new(num("Sort").unwrap_or(0) as usize, num("Down").unwrap_or(0) != 0), startup: vec![], tracks: Default::default(), on_top: num("OnTop") == Some(1), keys: false, hot: 0, last: 0,
    }));
    APP.store(a as *mut App as isize, Relaxed);
    let h = CreateWindowExW(0, wide("TaskDesk").as_ptr(), wide("Task Desk").as_ptr(), 0x02CF_0000, -0x8000_0000, 0, px(1040), px(700), 0, 0, inst, null_mut());
    if h == 0 { say(0, "The window could not be opened."); return; }

    // Back where it was, as long as that place is still on a screen.
    let mut p = WINDOWPLACEMENT { len: 44, ..Default::default() };
    let mut show = 1;
    if let Some(v) = set.as_ref().and_then(|k| k.raw("Window")).filter(|v| v.1.len() == 20) {
        let n: Vec<i32> = v.1.chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect();
        let r = RECT { l: n[0], t: n[1], r: n[2], b: n[3] };
        if r.r - r.l >= 300 && r.b - r.t >= 200 && MonitorFromRect(&r, 0) != 0 { p.rc = r; p.show = 0; SetWindowPlacement(h, &p); if n[4] == 3 { show = 3; } }
    }
    drop(set);
    top(a.on_top);
    open_page(a.page);
    ShowWindow(h, show);
    SetForegroundWindow(h);
    let _ = WORKER.set(std::thread::spawn(move || measure(h)).thread().clone());

    let mut m = MSG::default();
    while GetMessageW(&mut m, 0, 0, 0) > 0 {
        if m.msg == 0x100 && shortcut(m.w as i32) { continue; }
        if IsDialogMessageW(h, &mut m) != 0 { continue; }
        TranslateMessage(&m);
        DispatchMessageW(&m);
    }
}

/// The measuring thread: once a second while the window can be seen, not at all while it is minimised.
fn measure(h: H) {
    unsafe { CoInitializeEx(null_mut(), 2); }
    let mut s = Sampler::new();
    let mut quick = 2;
    loop {
        if SHOWN.load(Relaxed) {
            let snap = s.take();
            let paths: Vec<Arc<str>> = snap.procs.iter().map(|p| p.path.clone()).filter(|p| !p.is_empty()).collect();
            *LATEST.lock().unwrap() = Some(snap);
            unsafe { PostMessageW(h, WM_SNAPSHOT, 0, 0); }
            let mut fresh = false;
            for p in paths {
                if ICONS.lock().unwrap().get_or_insert_with(HashMap::new).contains_key(&p) { continue; }
                let mut i: SHFILEINFO = unsafe { std::mem::zeroed() };
                unsafe { SHGetFileInfoW(wide(&p).as_ptr(), 0, &mut i, size_of::<SHFILEINFO>() as u32, 0x101); }
                ICONS.lock().unwrap().as_mut().unwrap().insert(p, i.icon);
                fresh = true;
            }
            if fresh { unsafe { PostMessageW(h, WM_ICONS, 0, 0); } }
        }
        std::thread::park_timeout(Duration::from_millis(if quick > 0 { quick -= 1; 400 } else { 1000 }));
    }
}
fn measure_now() { if let Some(t) = WORKER.get() { t.unpark(); } }

unsafe fn shortcut(k: i32) -> bool {
    let a = app();
    let ctrl = GetKeyState(0x11) < 0;
    if !a.keys && matches!(k, 9 | 0x25..=0x28) { a.keys = true; InvalidateRect(a.h, null(), 0); }
    match k {
        0x46 if ctrl => { if a.page != 0 { open_page(0); } SetFocus(a.search); SendMessageW(a.search, 0xB1, 0, -1); }
        0x4E if ctrl => run_new(),
        0x31..=0x34 if ctrl => open_page(k as usize - 0x31),
        0x74 => { if a.page == 2 { load_startup(); } measure_now(); }
        0x1B if GetFocus() == a.search => { SetWindowTextW(a.search, wide("").as_ptr()); SetFocus(a.procs); }
        8 if ctrl && GetFocus() == a.search => erase_word(a.search),
        0x0D | 0x28 if GetFocus() == a.search => { SetFocus(a.procs); a.list.select_first(); }
        0x2E if GetFocus() == a.procs => end_task(),
        0x0D if GetFocus() == a.procs => a.list.toggle(None),
        0x25 | 0x27 if GetFocus() == a.procs => a.list.toggle(Some(k == 0x27)),
        _ => return false,
    }
    true
}

/// Ctrl+Backspace. A plain text box would add an invisible character instead.
unsafe fn erase_word(h: H) {
    let (mut b, mut from, mut to) = ([0u16; 128], 0u32, 0u32);
    let n = GetWindowTextW(h, b.as_mut_ptr(), 128) as usize;
    SendMessageW(h, 0xB0, &mut from as *mut u32 as usize, &mut to as *mut u32 as isize);
    if from == to { SendMessageW(h, 0xB1, word_start(&b[..n], to as usize), to as isize); }
    SendMessageW(h, 0xC2, 1, wide("").as_ptr() as isize);
}
fn word_start(t: &[u16], end: usize) -> usize {
    let mut i = end.min(t.len());
    while i > 0 && t[i - 1] == 32 { i -= 1; }
    while i > 0 && t[i - 1] != 32 { i -= 1; }
    i
}

unsafe fn control(class: &str, name: &str, style: u32, id: usize) -> H {
    CreateWindowExW(0, wide(class).as_ptr(), wide(name).as_ptr(), 0x4000_0000 | style, 0, 0, 0, 0, app().h, id as H, GetModuleHandleW(null()), null_mut())
}

unsafe fn create(h: H) {
    let a = app();
    a.h = h;
    a.dpi = GetDpiForWindow(h) as i32;
    for (i, p) in PAGES.iter().enumerate() { a.nav[i] = control("BUTTON", p.0, 0x5001_000B, NAV + i); }
    a.search = control("EDIT", "", 0x4001_0080, SEARCH);
    SendMessageW(a.search, 0x1501, 1, wide("Search by name or PID").as_ptr() as isize);
    SendMessageW(a.search, 0xC5, 100, 0); // the longest text
    a.act = control("BUTTON", "End task", 0x4001_000B, ACT);
    a.new = control("BUTTON", "Run new task", 0x4001_000B, NEW);
    a.procs = list::create(h, PROCS, &list::COLUMNS);
    a.starts = list::create(h, STARTS, &[("Name", 300), ("Status", 100), ("For", 120), ("Command", 440)]);
    a.graphs = control("TaskDeskGraphs", "Performance", 0x4001_0000, GRAPHS);
    for i in 0..3 { a.opts[i] = control("BUTTON", "", 0x4001_000B, OPT + i); }
    fonts();
    colours();
}

unsafe fn fonts() {
    let a = app();
    for f in [a.font, a.bold, a.title, a.big, a.small, a.glyph] { if f != 0 { DeleteObject(f); } }
    let new = |size: i32, weight: i32, face: &str| CreateFontW(-px(size), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide(face).as_ptr());
    a.font = new(13, 400, "Segoe UI"); a.bold = new(13, 600, "Segoe UI"); a.title = new(20, 600, "Segoe UI"); a.big = new(28, 400, "Segoe UI"); a.small = new(12, 400, "Segoe UI");
    // Windows 11 has the first icon font, Windows 10 the second.
    let win11 = std::path::Path::new(r"C:\Windows\Fonts\SegoeIcons.ttf").exists();
    a.glyph = new(16, 400, if win11 { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" });
    for c in [a.search, a.procs, a.starts] { SendMessageW(c, 0x30, a.font as usize, 1); }
    list::scale(a.procs, &list::COLUMNS.map(|c| c.1));
    list::scale(a.starts, &[300, 100, 120, 440]);
}

unsafe fn colours() {
    let a = app();
    a.theme = Theme::now();
    let t = a.theme;
    if a.card != 0 { DeleteObject(a.card); }
    a.card = CreateSolidBrush(t.card);
    if let Some(f) = late!("dwmapi.dll", DwmSetWindowAttribute(H, u32, *const u32, u32) -> i32) { f(a.h, 20, &(t.dark as u32), 4); f(a.h, 35, &t.back, 4); f(a.h, 36, &t.ink, 4); }
    for l in [a.procs, a.starts] { list::colours(l, &t); }
    let look = wide(if t.dark { "DarkMode_CFD" } else { "CFD" });
    if let Some(f) = late!("uxtheme.dll", SetWindowTheme(H, *const u16, *const u16) -> i32) { f(a.search, look.as_ptr(), null()); }
    InvalidateRect(a.h, null(), 1);
}

unsafe fn layout() {
    let a = app();
    let mut r = RECT::default();
    GetClientRect(a.h, &mut r);
    let (nav, pad) = (px(196), px(20));
    let mv = |h, x, y, w: i32, hh: i32| { MoveWindow(h, x, y, w.max(0), hh.max(0), 1); };
    for (i, n) in a.nav.iter().enumerate() { let y = if i == 3 { r.b - px(52) } else { px(12) + i as i32 * px(40) }; mv(*n, px(8), y, nav - px(16), px(36)); }
    let right = r.r - pad;
    mv(a.new, right - px(118), px(14), px(118), px(34));
    mv(a.act, right - px(118) - px(8) - px(100), px(14), px(100), px(34));
    let sw = (right - px(260) - nav - px(150)).min(px(280));
    mv(a.search, nav + px(150) + px(12), px(22), sw - px(24), px(19));
    for l in [a.procs, a.starts, a.graphs] { mv(l, nav, px(62), r.r - nav, r.b - px(62)); }
    for (i, o) in a.opts.iter().enumerate() { mv(*o, nav + pad, px(66) + i as i32 * px(84), (right - nav - pad).min(px(760)), px(76)); }
    InvalidateRect(a.h, null(), 0);
}

fn searching() -> RECT {
    let mut r = RECT::default();
    unsafe { GetWindowRect(app().search, &mut r); let mut o = POINT::default(); ClientToScreen(app().h, &mut o); }
    let mut o = POINT::default();
    unsafe { ClientToScreen(app().h, &mut o); }
    RECT { l: r.l - o.x - px(12), t: px(14), r: r.r - o.x + px(12), b: px(48) }
}

/// Whether a point of the window is on the search box, of which the text box is only the middle.
fn on_search(p: POINT) -> bool { let r = searching(); app().page == 0 && p.x >= r.l && p.x < r.r && p.y >= r.t && p.y < r.b }

unsafe fn open_page(p: usize) {
    let a = app();
    a.page = p;
    for (h, on) in [(a.search, p == 0), (a.procs, p == 0), (a.graphs, p == 1), (a.starts, p == 2), (a.act, p == 0 || p == 2), (a.new, p < 3), (a.opts[0], p == 3), (a.opts[1], p == 3), (a.opts[2], p == 3)] { ShowWindow(h, if on { 5 } else { 0 }); }
    if p == 2 { load_startup(); }
    options();
    act_label();
    SetFocus([a.procs, a.graphs, a.starts, a.opts[0]][p]);
    InvalidateRect(a.h, null(), 0);
}

unsafe fn load_startup() {
    let a = app();
    a.startup = startup::list();
    SendMessageW(a.starts, 0x102F, a.startup.len(), 2);
    InvalidateRect(a.starts, null(), 0);
}

fn set_name(h: H, s: &str) {
    unsafe {
        let mut b = [0u16; 512];
        GetWindowTextW(h, b.as_mut_ptr(), 512);
        if narrow(&b) != s { SetWindowTextW(h, wide(s).as_ptr()); InvalidateRect(h, null(), 0); }
    }
}

/// The settings rows. The name says everything, so a screen reader reads the state too.
fn options() {
    let a = app();
    if a.page != 3 { return; }
    let rep = match replace::state() { replace::State::On => "On".to_string(), replace::State::Off => "Off".into(), replace::State::Other(d) => format!("Used by {d}") };
    set_name(a.opts[0], &format!("Use instead of Windows Task Manager\nCtrl+Shift+Esc and every other way to Task Manager opens Task Desk. Asks for administrator rights\n{rep}"));
    set_name(a.opts[1], &format!("Keep on top\nThe window stays above other windows\n{}", if a.on_top { "On" } else { "Off" }));
    let admin = unsafe { IsUserAnAdmin() != 0 };
    set_name(a.opts[2], &format!("Run as administrator\n{}\n{}", if admin { "Everything you start from here also runs as administrator" } else { "Needed to end programs that run as administrator" }, if admin { "Active" } else { "Restart" }));
}

pub fn act_label() {
    let a = app();
    let (name, on) = match a.page {
        2 => { let e = selected_startup().and_then(|i| a.startup.get(i)); (if e.is_some_and(|e| !e.on) { "Turn on" } else { "Turn off" }, e.is_some()) }
        _ => ("End task", a.list.selected().is_some()),
    };
    set_name(a.act, name);
    unsafe { if let Some(f) = late!("user32.dll", EnableWindow(H, i32) -> i32) { f(a.act, on as i32); } }
}
fn selected_startup() -> Option<usize> { usize::try_from(unsafe { SendMessageW(app().starts, 0x100C, usize::MAX, 2) }).ok() }

unsafe fn top(on: bool) { SetWindowPos(app().h, if on { -1 } else { -2 }, 0, 0, 0, 0, 0x13); }

fn end_task() {
    let a = app();
    let Some((name, kind, targets)) = a.list.selected() else { return };
    if kind == Kind::Windows && !ask(a.h, &format!("{name} is part of Windows. Ending it can make the PC unstable or sign you out, and unsaved work can be lost.\n\nEnd it anyway?")) { return; }
    let errors: Vec<String> = targets.iter().filter_map(|t| sample::end(t.0, t.1).err()).collect();
    // Closing one process often closes the rest of the same app, so "already closed" is fine for a group.
    if let Some(e) = errors.iter().find(|e| targets.len() == 1 || !e.contains("already")) { say(a.h, &format!("{name}\n\n{e}")); }
    measure_now();
}

fn switch_startup() {
    let a = app();
    let Some(e) = selected_startup().and_then(|i| a.startup.get(i)) else { return };
    if startup::switch(e, !e.on) { unsafe { load_startup(); } act_label(); }
    else { say(a.h, "This app starts for all users, so changing it needs administrator rights.\n\nChoose Settings > Run as administrator, then try again."); }
}

/// The Run box that is part of Windows. It also works while Explorer is not running.
fn run_new() {
    unsafe {
        if let Some(f) = late_ordinal("shell32.dll", 61) {
            std::mem::transmute::<Ptr, unsafe extern "system" fn(H, H, *const u16, *const u16, *const u16, u32)>(f)(app().h, 0, null(), wide("Run new task").as_ptr(), null(), 0);
        }
    }
}

pub unsafe fn shell(verb: &str, file: &str, params: &str) -> bool {
    let (v, f, p) = (wide(verb), wide(file), wide(params));
    let mut i: SHELLEXECUTEINFO = std::mem::zeroed();
    (i.size, i.mask, i.hwnd, i.verb, i.file, i.params, i.show) = (size_of::<SHELLEXECUTEINFO>() as u32, if verb == "properties" { 0xC } else { 0 }, app().h, v.as_ptr(), f.as_ptr(), p.as_ptr(), 1);
    ShellExecuteExW(&mut i) != 0
}
/// The full path: a bare name could pick up a stray file, which matters when running as administrator.
fn explorer() -> String { Key::open(HKLM, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", false).and_then(|k| k.text("SystemRoot")).unwrap_or("C:\\Windows".into()) + "\\explorer.exe" }
fn me() -> String { std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default() }

unsafe fn option(i: usize) {
    let a = app();
    match i {
        0 => match replace::state() {
            replace::State::Off if !replace::installed() => say(a.h, "This copy of Task Desk is not installed.\n\nRun TaskDeskSetup.exe, then turn this on in the installed Task Desk."),
            replace::State::Off => { shell("runas", &me(), "--replace"); }
            replace::State::On => { shell("runas", &me(), "--restore"); }
            replace::State::Other(d) => say(a.h, &format!("Another program already replaces Task Manager:\n{d}\n\nTurn it off there first.")),
        },
        1 => { a.on_top = !a.on_top; top(a.on_top); save(); }
        _ => if IsUserAnAdmin() == 0 && shell("runas", &me(), &format!("--new --page {}", 0)) { DestroyWindow(a.h); },
    }
    options();
}

fn save() {
    let a = app();
    let Some(k) = Key::create(HKCU, SETTINGS) else { return };
    let mut p = WINDOWPLACEMENT { len: 44, ..Default::default() };
    unsafe { GetWindowPlacement(a.h, &mut p); }
    let w = [p.rc.l, p.rc.t, p.rc.r, p.rc.b, if unsafe { IsZoomed(a.h) } != 0 { 3 } else { 1 }];
    k.set("Window", 3, &w.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>());
    for (n, v) in [("Page", a.page as u32), ("OnTop", a.on_top as u32), ("Sort", a.list.sort as u32), ("Down", a.list.down as u32)] { k.set_number(n, v); }
}

pub fn copy(s: &str) {
    unsafe {
        let w = wide(s);
        if OpenClipboard(app().h) == 0 { return; }
        EmptyClipboard();
        let m = GlobalAlloc(2, w.len() * 2);
        let p = GlobalLock(m).cast::<u16>();
        if !p.is_null() { p.copy_from_nonoverlapping(w.as_ptr(), w.len()); GlobalUnlock(m); SetClipboardData(13, m); }
        CloseClipboard();
    }
}

unsafe fn menu(from: H, mut at: POINT) {
    let a = app();
    let path = if from == a.procs { a.list.path() } else { selected_startup().and_then(|i| a.startup.get(i)).map(|e| startup::program(&e.command).display().to_string()) };
    if from == a.procs && a.list.selected().is_none() || from == a.starts && path.is_none() { return; }
    if at.x == -1 { let mut r = RECT::default(); GetWindowRect(from, &mut r); at = POINT { x: r.l + px(60), y: r.t + px(60) }; }
    let path = path.filter(|p| !p.is_empty());
    let m = CreatePopupMenu();
    let add = |id: usize, t: &str, on: bool| { AppendMenuW(m, if on { 0 } else { 1 }, id, wide(t).as_ptr()); };
    let mut b = [0u16; 32];
    GetWindowTextW(a.act, b.as_mut_ptr(), 32);
    add(1, &narrow(&b), true);
    AppendMenuW(m, 0x800, 0, null());
    add(2, "Open file location", path.is_some()); add(3, "Copy path", path.is_some()); add(4, "Properties", path.is_some());
    let pick = TrackPopupMenu(m, 0x182, at.x, at.y, 0, a.h, null());
    DestroyMenu(m);
    let p = path.unwrap_or_default();
    match pick {
        1 => { SendMessageW(a.h, 0x111, ACT, a.act); }
        2 => { shell("open", &explorer(), &format!("/select,\"{p}\"")); }
        3 => copy(&p),
        4 => { shell("properties", &p, ""); }
        _ => {}
    }
}

fn icon(dc: H, code: u16, r: RECT, c: u32) { text(dc, &String::from_utf16_lossy(&[code]), r, app().glyph, c, CENTER); }

unsafe fn button(d: &DRAWITEMSTRUCT) {
    let a = app();
    let (t, id) = (a.theme, d.id as usize);
    let (down, off, focus) = (d.state & 1 != 0, d.state & 4 != 0, d.state & 0x10 != 0 && a.keys);
    let (w, h) = (d.rc.r, d.rc.b);
    let hot = a.hot == d.hwnd;
    let mut b = [0u16; 512];
    GetWindowTextW(d.hwnd, b.as_mut_ptr(), 512);
    let name = narrow(&b);
    buffered(d.dc, d.rc, |dc| {
        fill(dc, &d.rc, t.back);
        let nav = (NAV..NAV + 4).contains(&id);
        let on = nav && id - NAV == a.page;
        let face = if nav && !on && !hot { t.back } else if down { t.line } else if hot || on { t.hover } else { t.card };
        {
            let g = Gfx::on(dc);
            if !nav { g.round(d.rc, px(6) as f32, t.line, 255); }
            let i = if nav { 0 } else { 1 };
            if focus { g.round(d.rc, px(6) as f32, t.accent, 255); }
            let i = if focus { px(2) } else { i };
            g.round(RECT { l: i, t: i, r: w - i, b: h - i }, px(6) as f32 - i as f32 / 2.0, face, 255);
            if on { g.round(RECT { l: px(2), t: h / 2 - px(8), r: px(5), b: h / 2 + px(8) }, px(2) as f32, t.accent, 255); }
        }
        if nav {
            icon(dc, PAGES[id - NAV].1, RECT { l: px(12), t: 0, r: px(32), b: h }, if on { t.ink } else { t.dim });
            text(dc, &name, RECT { l: px(42), t: 0, r: w, b: h }, a.font, t.ink, LEFT);
        } else if id >= OPT {
            let mut l = name.split('\n');
            let (title, about, state) = (l.next().unwrap_or(""), l.next().unwrap_or(""), l.next().unwrap_or(""));
            let right = w - px(16);
            text(dc, title, RECT { l: px(16), t: px(14), r: right - px(130), b: px(38) }, a.bold, t.ink, LEFT);
            text(dc, about, RECT { l: px(16), t: px(38), r: right - px(100), b: px(62) }, a.small, t.dim, LEFT);
            if state == "On" || state == "Off" {
                let on = state == "On";
                let s = RECT { l: right - px(40), t: h / 2 - px(10), r: right, b: h / 2 + px(10) };
                text(dc, state, RECT { l: s.l - px(60), t: 0, r: s.l - px(10), b: h }, a.font, t.ink, RIGHT);
                let g = Gfx::on(dc);
                g.round(s, px(10) as f32, if on { t.accent } else { t.dim }, 255);
                if !on { g.round(RECT { l: s.l + 1, t: s.t + 1, r: s.r - 1, b: s.b - 1 }, px(9) as f32, t.card, 255); }
                let x = if on { s.r - px(16) } else { s.l + px(4) };
                g.round(RECT { l: x, t: s.t + px(4), r: x + px(12), b: s.b - px(4) }, px(6) as f32, if on { t.back } else { t.dim }, 255);
            } else { text(dc, state, RECT { l: right - px(300), t: 0, r: right, b: h }, a.font, t.accent, RIGHT); }
        } else { text(dc, &name, d.rc, a.font, if off { mix(t.card, t.dim, 0.6) } else { t.ink }, CENTER); }
    });
}

unsafe extern "system" fn proc(h: H, m: u32, w: usize, l: isize) -> isize {
    if m == 1 { create(h); return 0; }
    if app().h != h { return DefWindowProcW(h, m, w, l); }
    let a = app();
    match m {
        WM_SNAPSHOT => {
            if let Some(s) = LATEST.lock().unwrap().take() { a.snap = s; }
            a.tracks.add(&a.snap);
            if a.page == 0 { a.list.refresh(); act_label(); }
            if a.page == 1 { InvalidateRect(a.graphs, null(), 0); }
            options();
            0
        }
        WM_ICONS => { InvalidateRect(a.procs, null(), 0); 0 }
        5 => { let was = SHOWN.swap(w != 1, Relaxed); if w != 1 { layout(); if !was { measure_now(); } } 0 }
        0x24 => { let i = &mut *(l as *mut MINMAXINFO); i.min_track = POINT { x: px(780), y: px(480) }; 0 }
        0x14 => 1,
        0xF => {
            let mut p: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut p);
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            buffered(dc, r, |dc| {
                fill(dc, &r, a.theme.back);
                text(dc, PAGES[a.page].0, RECT { l: px(216), t: px(12), r: r.r, b: px(50) }, a.title, a.theme.ink, LEFT);
                if a.page == 0 {
                    let (s, focus) = (searching(), GetFocus() == a.search);
                    let g = Gfx::on(dc);
                    g.round(s, px(6) as f32, if focus { a.theme.accent } else { a.theme.line }, 255);
                    g.round(RECT { l: s.l + 1, t: s.t + 1, r: s.r - 1, b: s.b - if focus { 2 } else { 1 } }, px(5) as f32, a.theme.card, 255);
                }
            });
            EndPaint(h, &p);
            0
        }
        0x133 | 0x138 => { SetTextColor(w as H, a.theme.ink); SetBkColor(w as H, a.theme.card); a.card }
        0x2B => {
            let d = &*(l as *const DRAWITEMSTRUCT);
            if d.kind == 4 { button(d); } else if d.id as usize == PROCS { a.list.draw(d); } else { list::draw_startup(d); }
            1
        }
        0x2C => { (*(l as *mut MEASUREITEMSTRUCT)).h = px(30) as u32; 1 }
        0x4E => list::notify(l),
        0x111 => {
            match w & 0xFFFF {
                i @ 10..=13 => open_page(i - NAV),
                SEARCH if w >> 16 == 0x300 => { let mut b = [0u16; 128]; GetWindowTextW(a.search, b.as_mut_ptr(), 128); a.list.find = narrow(&b).trim().to_lowercase(); a.list.refresh(); act_label(); }
                SEARCH if matches!(w >> 16, 0x100 | 0x200) => { InvalidateRect(h, &searching(), 0); }
                ACT => if a.page == 2 { switch_startup() } else { end_task() },
                NEW => run_new(),
                i @ 50..=52 => option(i - OPT),
                _ => {}
            }
            0
        }
        0x7B => { menu(w as H, POINT { x: l as i16 as i32, y: (l >> 16) as i16 as i32 }); 0 }
        0x201 => { if on_search(POINT { x: l as i16 as i32, y: (l >> 16) as i16 as i32 }) { SetFocus(a.search); } 0 }
        0x20 => {
            let (mut p, mut o) = (POINT::default(), POINT::default());
            GetCursorPos(&mut p); ClientToScreen(h, &mut o);
            if w as H == h && l & 0xFFFF == 1 && on_search(POINT { x: p.x - o.x, y: p.y - o.y }) {
                if let Some(f) = late!("user32.dll", SetCursor(H) -> H) { f(LoadCursorW(0, 32513)); }
                return 1;
            }
            // Highlights the button under the mouse.
            let over = w as H;
            let hot = if a.nav.contains(&over) || a.opts.contains(&over) || over == a.act || over == a.new { over } else { 0 };
            if hot != a.hot { for b in [a.hot, hot] { if b != 0 { InvalidateRect(b, null(), 0); } } a.hot = hot; if hot != 0 { SetTimer(h, 1, 100, null_mut()); } }
            DefWindowProcW(h, m, w, l)
        }
        0x113 => {
            let (mut p, mut r) = (POINT::default(), RECT::default());
            GetCursorPos(&mut p); GetWindowRect(a.hot, &mut r);
            if a.hot == 0 || p.x < r.l || p.x >= r.r || p.y < r.t || p.y >= r.b { let old = a.hot; a.hot = 0; InvalidateRect(old, null(), 0); if let Some(f) = late!("user32.dll", KillTimer(H, usize) -> i32) { f(h, 1); } }
            0
        }
        // Coming back from another window, the cursor is where it was.
        6 => { if w & 0xFFFF == 0 { a.last = GetFocus(); } DefWindowProcW(h, m, w, l) }
        7 => { SetFocus(if a.last != 0 && a.last != h && IsWindowVisible(a.last) != 0 { a.last } else { [a.procs, a.graphs, a.starts, a.opts[0]][a.page] }); 0 }
        0x1A => { colours(); 0 }
        0x2E0 => { a.dpi = (w & 0xFFFF) as i32; fonts(); let r = &*(l as *const RECT); SetWindowPos(h, 0, r.l, r.t, r.r - r.l, r.b - r.t, 0x14); layout(); 0 }
        2 => { save(); PostQuitMessage(0); 0 }
        _ => DefWindowProcW(h, m, w, l),
    }
}

#[cfg(test)]
mod tests {
    #[test] fn ctrl_backspace_takes_one_word() {
        let t: Vec<u16> = "brave browser  ".encode_utf16().collect();
        assert_eq!([15, 13, 8, 6, 3, 0].map(|e| super::word_start(&t, e)), [6, 6, 6, 0, 0, 0]);
    }
}
