// Measures the PC. Runs on its own thread, so the window never waits for it.
use crate::{late, win::*};
use std::{collections::{HashMap, HashSet}, ptr::null_mut, sync::Arc};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind { App, Background, Windows }

#[derive(Clone)]
pub struct Proc {
    pub pid: u32, pub start: i64, pub name: String, pub title: Arc<str>, pub path: Arc<str>, pub kind: Kind,
    pub cpu: f32, pub mem: u64, pub io: f64, pub gpu: f32, pub threads: u32,
}
#[derive(Clone, Default)]
pub struct Meter { pub name: String, pub detail: String, pub load: f32, pub a: f64, pub b: f64 }
#[derive(Clone, Default)]
pub struct Snapshot {
    pub procs: Vec<Proc>, pub cpu: f32, pub cores: Vec<f32>, pub cpu_name: String,
    pub threads: u32, pub handles: u32, pub up: u64,
    pub mem_used: u64, pub mem_total: u64, pub commit: u64, pub commit_limit: u64, pub cached: u64, pub paged: u64, pub nonpaged: u64,
    pub disks: Vec<Meter>, pub nets: Vec<Meter>, pub gpus: Vec<Meter>,
}

struct Seen { start: i64, time: i64, io: u64, title: Arc<str>, path: Arc<str>, windows: bool }

pub struct Sampler {
    buf: Vec<u64>, seen: HashMap<u32, Seen>, titles: HashMap<String, Arc<str>>, services: HashMap<u32, String>,
    clock: std::time::Instant, first: bool, idle: (i64, i64), cores: Vec<(i64, i64)>, cpu_name: String, windir: String,
    disks: Vec<(H, String, DISK_PERFORMANCE)>, nets: HashMap<u64, (u64, u64)>, gpu: Option<Gpu>, rounds: u32,
}

fn at<T: Copy>(b: &[u8], o: usize) -> T {
    assert!(o + size_of::<T>() <= b.len());
    unsafe { b.as_ptr().add(o).cast::<T>().read_unaligned() }
}

/// The full path of a program, or nothing for the few that Windows does not tell.
fn path_of(pid: u32) -> String {
    unsafe {
        let h = OpenProcess(0x1000, 0, pid);
        if h == 0 { return String::new(); }
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n);
        CloseHandle(h);
        if ok != 0 { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }
    }
}

/// The product's own description of a program, such as "Google Chrome" for chrome.exe.
fn description(path: &str) -> Option<String> {
    unsafe {
        let size = late!("version.dll", GetFileVersionInfoSizeW(*const u16, *mut u32) -> u32)?;
        let info = late!("version.dll", GetFileVersionInfoW(*const u16, u32, u32, *mut u8) -> i32)?;
        let query = late!("version.dll", VerQueryValueW(*const u8, *const u16, *mut *const u16, *mut u32) -> i32)?;
        let (p, mut z) = (wide(path), 0);
        let n = size(p.as_ptr(), &mut z);
        if n == 0 { return None; }
        let mut b = vec![0u8; n as usize];
        if info(p.as_ptr(), 0, n, b.as_mut_ptr()) == 0 { return None; }
        let (mut v, mut l) = (std::ptr::null(), 0);
        if query(b.as_ptr(), wide("\\VarFileInfo\\Translation").as_ptr(), &mut v, &mut l) == 0 || l < 4 { return None; }
        let key = format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", *v, *v.add(1));
        if query(b.as_ptr(), wide(&key).as_ptr(), &mut v, &mut l) == 0 || l == 0 { return None; }
        let s = narrow(std::slice::from_raw_parts(v, l as usize)).trim().to_string();
        (!s.is_empty()).then_some(s)
    }
}

/// Which processes own a window the user can see.
fn with_windows() -> HashSet<u32> {
    unsafe extern "system" fn child(h: H, l: isize) -> i32 {
        let (set, host) = &mut *(l as *mut (HashSet<u32>, u32));
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if pid != *host { set.insert(pid); }
        1
    }
    unsafe extern "system" fn top(h: H, l: isize) -> i32 {
        let pair = &mut *(l as *mut (HashSet<u32>, u32));
        let mut cloaked = 0u32;
        if let Some(f) = late!("dwmapi.dll", DwmGetWindowAttribute(H, u32, *mut u32, u32) -> i32) { f(h, 14, &mut cloaked, 4); }
        if IsWindowVisible(h) == 0 || cloaked != 0 || GetWindow(h, 4) != 0 || GetWindowLongPtrW(h, -20) & 0x80 != 0 || GetWindowTextLengthW(h) == 0 { return 1; }
        let mut c = [0u16; 64];
        GetClassNameW(h, c.as_mut_ptr(), 64);
        let class = narrow(&c);
        if class == "Progman" { return 1; }
        GetWindowThreadProcessId(h, &mut pair.1);
        // Store apps draw inside a window that belongs to Windows; the app itself owns a child of it.
        if class == "ApplicationFrameWindow" { EnumChildWindows(h, child, l); } else { let p = pair.1; pair.0.insert(p); }
        1
    }
    let mut found = (HashSet::new(), 0u32);
    unsafe { EnumWindows(top, &mut found as *mut _ as isize); }
    found.0
}

fn services() -> HashMap<u32, String> {
    let mut out: HashMap<u32, String> = HashMap::new();
    unsafe {
        let m = OpenSCManagerW(std::ptr::null(), std::ptr::null(), 4);
        if m == 0 { return out; }
        let (mut need, mut n, mut res) = (0, 0, 0);
        EnumServicesStatusExW(m, 0, 0x30, 1, null_mut(), 0, &mut need, &mut n, &mut res, std::ptr::null());
        let mut b = vec![0u64; need as usize / 8 + 1024];
        res = 0;
        if EnumServicesStatusExW(m, 0, 0x30, 1, b.as_mut_ptr().cast(), b.len() as u32 * 8, &mut need, &mut n, &mut res, std::ptr::null()) != 0 {
            for s in std::slice::from_raw_parts(b.as_ptr().cast::<SERVICE_PROCESS>(), n as usize) {
                let e = out.entry(s.pid).or_default();
                if !e.is_empty() { e.push_str(", "); }
                e.push_str(&from_ptr(s.display));
            }
        }
        CloseServiceHandle(m);
    }
    out
}

fn disk_name(n: usize) -> String {
    let mut letters = String::new();
    for c in b'A'..=b'Z' {
        unsafe {
            let h = CreateFileW(wide(&format!("\\\\.\\{}:", c as char)).as_ptr(), 0, 3, null_mut(), 3, 0, 0);
            if h == -1 { continue; }
            let (mut o, mut got) = ([0u32; 3], 0);
            let ok = DeviceIoControl(h, 0x2D1080, null_mut(), 0, o.as_mut_ptr().cast(), 12, &mut got, null_mut());
            CloseHandle(h);
            if ok != 0 && o[0] == 7 && o[1] as usize == n { letters += &format!(" {}:", c as char); }
        }
    }
    format!("Disk {n}{}", if letters.is_empty() { String::new() } else { format!(" ({})", letters.trim()) })
}

impl Sampler {
    pub fn new() -> Self {
        let cpu = Key::open(HKLM, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", false).and_then(|k| k.text("ProcessorNameString")).unwrap_or_default();
        let windir = Key::open(HKLM, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", false).and_then(|k| k.text("SystemRoot")).unwrap_or("C:\\Windows".into());
        let mut disks = vec![];
        for n in 0..16 {
            // Access 0 is enough to read the counters and needs no administrator rights.
            let h = unsafe { CreateFileW(wide(&format!("\\\\.\\PhysicalDrive{n}")).as_ptr(), 0, 3, null_mut(), 3, 0, 0) };
            if h != -1 { disks.push((h, disk_name(n), DISK_PERFORMANCE::default())); }
        }
        Sampler { buf: vec![0; 1 << 16], seen: HashMap::new(), titles: HashMap::new(), services: HashMap::new(), clock: std::time::Instant::now(), first: true,
            idle: (0, 0), cores: vec![], cpu_name: cpu.trim().into(), windir: windir.to_lowercase() + "\\", disks, nets: HashMap::new(), gpu: None, rounds: 0 }
    }

    fn query(&mut self, class: u32) -> &[u8] {
        for _ in 0..8 {
            let mut need = 0;
            // The processor list is refused unless the size is a whole number of its 48-byte records.
            let size = self.buf.len() as u32 * 8 / 48 * 48;
            let r = unsafe { NtQuerySystemInformation(class, self.buf.as_mut_ptr().cast(), size, &mut need) };
            if r == 0 { return unsafe { std::slice::from_raw_parts(self.buf.as_ptr().cast(), need as usize) }; }
            if r != 0xC000_0004u32 as i32 { return &[]; }
            self.buf.resize(self.buf.len().max(need as usize / 8) + 8192, 0);
        }
        &[]
    }

    pub fn take(&mut self) -> Snapshot {
        let mut s = Snapshot { cpu_name: self.cpu_name.clone(), ..Default::default() };
        // Graphics counters take a moment to load, so the first list appears without them.
        if self.rounds == 1 { self.gpu = Gpu::new(); }
        self.rounds = self.rounds.saturating_add(1);
        let gpu = self.gpu.as_mut().map(|g| g.take()).unwrap_or_default();
        s.gpus = gpu.1;
        let span = self.clock.elapsed().as_secs_f64().max(0.001);
        self.clock = std::time::Instant::now();

        self.cpu(&mut s);
        self.processes(&mut s, span, &gpu.0);
        self.memory(&mut s);
        self.disks(&mut s, span);
        self.network(&mut s, span);
        s.up = unsafe { GetTickCount64() } / 1000;
        self.first = false;
        s
    }

    fn cpu(&mut self, s: &mut Snapshot) {
        let (mut i, mut k, mut u) = (0, 0, 0);
        unsafe { GetSystemTimes(&mut i, &mut k, &mut u); }
        let all = k + u; // kernel time includes idle time
        s.cpu = busy(i - self.idle.0, all - self.idle.1);
        self.idle = (i, all);
        let b = self.query(8).to_vec();
        let now: Vec<(i64, i64)> = b.chunks_exact(48).map(|c| (at::<i64>(c, 0), at::<i64>(c, 8) + at::<i64>(c, 16))).collect();
        s.cores = now.iter().enumerate().map(|(n, c)| { let o = self.cores.get(n).copied().unwrap_or(*c); busy(c.0 - o.0, c.1 - o.1) }).collect();
        self.cores = now;
        if self.first { s.cpu = 0.0; }
    }

    fn processes(&mut self, s: &mut Snapshot, span: f64, gpu: &HashMap<u32, f32>) {
        let cpus = s.cores.len().max(1) as f64;
        let list = self.query(5).to_vec();
        let base = self.buf.as_ptr() as usize;
        let windows = with_windows();
        let (mut o, mut alive) = (0, HashSet::new());
        while o + 256 <= list.len() {
            let b = &list[o..];
            let (next, pid): (u32, u32) = (at(b, 0), at::<u64>(b, 80) as u32);
            let (start, time, io): (i64, i64, u64) = (at(b, 32), at::<i64>(b, 40) + at::<i64>(b, 48), at::<u64>(b, 232) + at::<u64>(b, 240));
            let (len, ptr): (u16, usize) = (at(b, 56), at(b, 64));
            s.threads += at::<u32>(b, 4);
            s.handles += at::<u32>(b, 96);
            // The name points into the buffer Windows filled; read it from the copy.
            let from = ptr.wrapping_sub(base);
            let name = if ptr != 0 && from + len as usize <= list.len() { bytes_text(&list[from..from + len as usize]) } else { "System".into() };
            o = if next == 0 { list.len() } else { o + next as usize };
            if pid == 0 { continue; } // idle time, not a program
            alive.insert(pid);
            let known = self.seen.get(&pid).filter(|p| p.start == start).map(|p| (p.time, p.io, p.title.clone(), p.path.clone(), p.windows));
            let new = known.is_none();
            let (t0, io0, title, path, inside) = known.unwrap_or_else(|| self.meet(pid, &name, time, io));
            let kind = if windows.contains(&pid) { Kind::App } else if inside { Kind::Windows } else { Kind::Background };
            let cpu = if new { 0.0 } else { ((time - t0) as f64 / 1e5 / span / cpus).clamp(0.0, 100.0) as f32 };
            s.procs.push(Proc { pid, start, name, title: title.clone(), path: path.clone(), kind, cpu, mem: at(b, 8),
                io: if new { 0.0 } else { io.saturating_sub(io0) as f64 / span }, gpu: gpu.get(&pid).copied().unwrap_or(0.0), threads: at(b, 4) });
            self.seen.insert(pid, Seen { start, time, io, title, path, windows: inside });
        }
        self.seen.retain(|p, _| alive.contains(p));
    }

    /// What never changes about a process, looked up once when it first appears.
    fn meet(&mut self, pid: u32, name: &str, time: i64, io: u64) -> (i64, u64, Arc<str>, Arc<str>, bool) {
        let path = path_of(pid);
        let title: Arc<str> = if name.eq_ignore_ascii_case("svchost.exe") {
            if !self.services.contains_key(&pid) { self.services = services(); }
            format!("Service: {}", self.services.get(&pid).map_or("Windows", |s| s)).into()
        } else if path.is_empty() { name.trim_end_matches(".exe").into() } else {
            self.titles.entry(path.clone()).or_insert_with(|| description(&path).unwrap_or_else(|| name.trim_end_matches(".exe").to_string()).into()).clone()
        };
        let inside = path.is_empty() || path.to_lowercase().starts_with(&self.windir);
        (time, io, title, path.into(), inside)
    }

    fn memory(&mut self, s: &mut Snapshot) {
        let mut m = MEMORYSTATUSEX { len: 64, ..Default::default() };
        let mut p = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
        unsafe { GlobalMemoryStatusEx(&mut m); K32GetPerformanceInfo(&mut p, p.cb); }
        let page = p.page as u64;
        s.mem_total = m.total;
        s.mem_used = m.total - m.avail;
        s.commit = p.commit as u64 * page;
        s.commit_limit = p.commit_limit as u64 * page;
        s.cached = p.cache as u64 * page;
        s.paged = p.paged as u64 * page;
        s.nonpaged = p.nonpaged as u64 * page;
    }

    fn disks(&mut self, s: &mut Snapshot, span: f64) {
        for (h, name, old) in &mut self.disks {
            let (mut d, mut n) = (DISK_PERFORMANCE::default(), 0);
            if unsafe { DeviceIoControl(*h, 0x70020, null_mut(), 0, (&mut d as *mut DISK_PERFORMANCE).cast(), size_of::<DISK_PERFORMANCE>() as u32, &mut n, null_mut()) } == 0 { continue; }
            let mut m = Meter { name: name.clone(), ..Default::default() };
            if old.now != 0 && d.now > old.now {
                m.load = busy(d.idle - old.idle, d.now - old.now);
                m.a = (d.read - old.read).max(0) as f64 / span;
                m.b = (d.written - old.written).max(0) as f64 / span;
            }
            *old = d;
            s.disks.push(m);
        }
    }

    fn network(&mut self, s: &mut Snapshot, span: f64) {
        unsafe {
            let (Some(get), Some(free)) = (late!("iphlpapi.dll", GetIfTable2(*mut *const u8) -> i32), late!("iphlpapi.dll", FreeMibTable(*const u8) -> ())) else { return };
            let mut t: *const u8 = std::ptr::null();
            if get(&mut t) != 0 { return; }
            const ROW: usize = 1352; // MIB_IF_ROW2
            let n = t.cast::<u32>().read() as usize;
            let rows = std::slice::from_raw_parts(t.add(8), n * ROW);
            for r in rows.chunks_exact(ROW) {
                let luid: u64 = at(r, 0);
                let text = |o: usize| bytes_text(&r[o..o + 514]);
                let (kind, state, flags): (u32, u32, u8) = (at(r, 1128), at(r, 1156), r[1152]);
                // Real adapters that are connected: hardware bit set, no filter layers, no loopback.
                if state != 1 || flags & 1 == 0 || flags & 2 != 0 || kind == 24 { continue; }
                let now: (u64, u64) = (at(r, 1208), at(r, 1280));
                let old = self.nets.insert(luid, now).unwrap_or(now);
                s.nets.push(Meter { name: text(28), detail: text(542), load: 0.0,
                    a: now.0.saturating_sub(old.0) as f64 / span, b: now.1.saturating_sub(old.1) as f64 / span });
            }
            free(t);
        }
    }
}

pub fn busy(idle: i64, all: i64) -> f32 { if all <= 0 { 0.0 } else { (100.0 - idle as f64 * 100.0 / all as f64).clamp(0.0, 100.0) as f32 } }

/// Graphics use, from the same Windows counters the original Task Manager reads.
struct Gpu { query: H, load: H, memory: H, cards: Vec<(u64, String, u64)> }

#[repr(C)] struct Item { name: *const u16, status: u32, value: f64 }

impl Gpu {
    fn new() -> Option<Gpu> {
        unsafe {
            let open = late!("pdh.dll", PdhOpenQueryW(*const u16, usize, *mut H) -> i32)?;
            let add = late!("pdh.dll", PdhAddEnglishCounterW(H, *const u16, usize, *mut H) -> i32)?;
            let collect = late!("pdh.dll", PdhCollectQueryData(H) -> i32)?;
            let mut g = Gpu { query: 0, load: 0, memory: 0, cards: cards() };
            if open(std::ptr::null(), 0, &mut g.query) != 0 { return None; }
            if add(g.query, wide(r"\GPU Engine(*)\Utilization Percentage").as_ptr(), 0, &mut g.load) != 0 { return None; }
            add(g.query, wide(r"\GPU Adapter Memory(*)\Dedicated Usage").as_ptr(), 0, &mut g.memory);
            collect(g.query);
            Some(g)
        }
    }
    fn read(&self, counter: H, mut f: impl FnMut(String, f64)) {
        unsafe {
            let Some(get) = late!("pdh.dll", PdhGetFormattedCounterArrayW(H, u32, *mut u32, *mut u32, *mut Item) -> i32) else { return };
            let (mut bytes, mut n) = (0, 0);
            get(counter, 0x200 | 0x8000, &mut bytes, &mut n, null_mut());
            if bytes == 0 { return; }
            let mut b = vec![0u64; bytes as usize / 8 + 1];
            if get(counter, 0x200 | 0x8000, &mut bytes, &mut n, b.as_mut_ptr().cast()) != 0 { return; }
            for i in std::slice::from_raw_parts(b.as_ptr().cast::<Item>(), n as usize) { if i.status <= 1 { f(from_ptr(i.name), i.value); } }
        }
    }
    fn take(&mut self) -> (HashMap<u32, f32>, Vec<Meter>) {
        unsafe { if let Some(collect) = late!("pdh.dll", PdhCollectQueryData(H) -> i32) { collect(self.query); } }
        let (mut by_pid, mut by_engine, mut used) = (HashMap::new(), HashMap::new(), HashMap::new());
        self.read(self.load, |name, v| if let Some((pid, luid, engine)) = engine(&name) {
            *by_pid.entry((pid, luid, engine)).or_insert(0.0) += v;
            *by_engine.entry((luid, engine)).or_insert(0.0) += v;
        });
        self.read(self.memory, |name, v| if let Some(l) = luid(&name) { *used.entry(l).or_insert(0.0) += v; });
        // A card or a process is as busy as its busiest engine.
        let mut procs: HashMap<u32, f32> = HashMap::new();
        for ((pid, ..), v) in by_pid { let e = procs.entry(pid).or_default(); *e = e.max(v as f32).min(100.0); }
        let meters = self.cards.iter().enumerate().map(|(n, (l, name, size))| Meter {
            name: format!("GPU {n}"), detail: name.clone(),
            load: by_engine.iter().filter(|(k, _)| k.0 == *l).map(|(_, v)| *v as f32).fold(0.0, f32::max).min(100.0),
            a: used.get(l).copied().unwrap_or(0.0), b: *size as f64,
        }).collect();
        (procs, meters)
    }
}

/// "pid_1234_luid_0x00000000_0x0000D1C5_phys_0_eng_3_engtype_3D" -> process, card, engine
pub fn engine(name: &str) -> Option<(u32, u64, u32)> {
    let p: Vec<&str> = name.split('_').collect();
    let after = |k: &str| p.iter().position(|x| *x == k).and_then(|i| p.get(i + 1)).and_then(|v| v.parse().ok());
    Some((after("pid")?, luid(name)?, after("eng")?))
}
pub fn luid(name: &str) -> Option<u64> {
    let mut p = name.split('_').skip_while(|x| *x != "luid").skip(1).map(|x| u64::from_str_radix(x.trim_start_matches("0x"), 16));
    Some(p.next()?.ok()? << 32 | p.next()?.ok()?)
}

/// Graphics cards with their names and own memory.
fn cards() -> Vec<(u64, String, u64)> {
    let mut out: Vec<(u64, String, u64)> = vec![];
    unsafe {
        type Method<A, B> = unsafe extern "system" fn(*mut *const usize, A, B) -> i32;
        let Some(create) = late!("dxgi.dll", CreateDXGIFactory1(*const [u8; 16], *mut *mut *const usize) -> i32) else { return out };
        const FACTORY1: [u8; 16] = [0x78, 0xae, 0x0a, 0x77, 0x6f, 0xf2, 0xba, 0x4d, 0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87];
        let mut f = null_mut();
        if create(&FACTORY1, &mut f) != 0 { return out; }
        for i in 0..16u32 {
            let mut a: *mut *const usize = null_mut();
            if std::mem::transmute::<usize, Method<u32, *mut *mut *const usize>>(*(*f).add(12))(f, i, &mut a) != 0 { break; }
            let mut d = [0u64; 39]; // DXGI_ADAPTER_DESC1, 312 bytes
            std::mem::transmute::<usize, unsafe extern "system" fn(*mut *const usize, *mut u64) -> i32>(*(*a).add(10))(a, d.as_mut_ptr());
            let b = std::slice::from_raw_parts(d.as_ptr().cast::<u8>(), 312);
            let (luid, flags): (u64, u32) = (at(b, 296), at(b, 304));
            if flags & 2 == 0 && !out.iter().any(|c| c.0 == luid) { out.push((luid, bytes_text(&b[..256]), at(b, 272))); }
            std::mem::transmute::<usize, unsafe extern "system" fn(*mut *const usize) -> u32>(*(*a).add(2))(a);
        }
        std::mem::transmute::<usize, unsafe extern "system" fn(*mut *const usize) -> u32>(*(*f).add(2))(f);
    }
    out
}

/// Ends a process, but only the exact one that was shown: Windows reuses process numbers.
pub fn end(pid: u32, start: i64) -> Result<(), String> {
    unsafe {
        let h = OpenProcess(0x1001, 0, pid);
        if h == 0 { return Err(match GetLastError() { 5 => "Windows did not allow it. Restart Task Desk as administrator and try again.", _ => "It has already closed." }.into()); }
        let (mut c, mut z, mut critical) = (0, 0, 0);
        let (mut z2, mut z3) = (0, 0);
        GetProcessTimes(h, &mut c, &mut z, &mut z2, &mut z3);
        IsProcessCritical(h, &mut critical);
        let r = if c != start { Err("It has already closed.".into()) }
            else if critical != 0 { Err("Windows needs this process. Ending it would crash the PC.".into()) }
            else if TerminateProcess(h, 1) == 0 { Err(if GetLastError() == 5 { "Windows did not allow it. Restart Task Desk as administrator and try again." } else { "It did not close." }.into()) }
            else { Ok(()) };
        CloseHandle(h);
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reads_gpu_counter_names() {
        assert_eq!(engine("pid_1234_luid_0x00000000_0x0000D1C5_phys_0_eng_3_engtype_3D"), Some((1234, 0xD1C5, 3)));
        assert_eq!(luid("luid_0x00000001_0x00000002_phys_0"), Some(0x1_0000_0002));
        assert_eq!(engine("nonsense"), None);
    }
    #[test] fn sees_this_pc_and_ends_only_the_right_process() {
        let mut child = std::process::Command::new(r"C:\Windows\System32\ping.exe").args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut s = Sampler::new();
        s.take();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let now = s.take();
        assert!(now.procs.len() > 20 && !now.cores.is_empty() && now.mem_used < now.mem_total && now.cpu <= 100.0);
        let p = now.procs.iter().find(|p| p.pid == child.id()).expect("the new process is listed");
        assert_eq!(p.name.to_lowercase(), "ping.exe");
        assert!(p.path.to_lowercase().ends_with(r"\ping.exe"));
        assert!(end(p.pid, p.start + 1).is_err(), "a reused number must never be ended");
        assert!(child.try_wait().unwrap().is_none());
        end(p.pid, p.start).unwrap();
        assert!(!child.wait().unwrap().success());
    }
}
