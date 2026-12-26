// The parts of the Windows API this app uses, declared by hand so there is nothing to download.
#![allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms)]
use std::ffi::c_void;

pub type H = isize; // any handle
pub type Ptr = *mut c_void;
pub type WNDPROC = unsafe extern "system" fn(H, u32, usize, isize) -> isize;

#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct RECT { pub l: i32, pub t: i32, pub r: i32, pub b: i32 }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct POINT { pub x: i32, pub y: i32 }
#[repr(C)] pub struct WNDCLASS { pub style: u32, pub wndproc: WNDPROC, pub cls: i32, pub wnd: i32, pub inst: H, pub icon: H, pub cursor: H, pub back: H, pub menu: *const u16, pub name: *const u16 }
#[repr(C)] #[derive(Default)] pub struct MSG { pub hwnd: H, pub msg: u32, pub w: usize, pub l: isize, pub time: u32, pub pt: POINT, pub private: u32 }
#[repr(C)] pub struct PAINTSTRUCT { pub dc: H, pub erase: i32, pub rc: RECT, pub restore: i32, pub inc: i32, pub res: [u8; 32] }
#[repr(C)] #[derive(Clone, Copy)] pub struct NMHDR { pub from: H, pub id: usize, pub code: i32 }
#[repr(C)] pub struct LVITEM { pub mask: u32, pub item: i32, pub sub: i32, pub state: u32, pub state_mask: u32, pub text: *mut u16, pub text_max: i32, pub image: i32, pub param: isize, pub indent: i32, pub group: i32, pub cols: u32, pub pcols: Ptr, pub pfmt: Ptr, pub igroup: i32 }
#[repr(C)] pub struct NMLVDISPINFO { pub hdr: NMHDR, pub item: LVITEM }
#[repr(C)] pub struct NMLISTVIEW { pub hdr: NMHDR, pub item: i32, pub sub: i32, pub new: u32, pub old: u32, pub changed: u32, pub pt: POINT, pub param: isize }
#[repr(C)] pub struct NMCUSTOMDRAW { pub hdr: NMHDR, pub stage: u32, pub dc: H, pub rc: RECT, pub item: usize, pub state: u32, pub param: isize }
#[repr(C)] pub struct LVCOLUMN { pub mask: u32, pub fmt: i32, pub cx: i32, pub text: *mut u16, pub text_max: i32, pub sub: i32, pub image: i32, pub order: i32, pub min: i32, pub def: i32, pub ideal: i32 }
#[repr(C)] pub struct HDITEM { pub mask: u32, pub cxy: i32, pub text: *mut u16, pub bm: H, pub text_max: i32, pub fmt: i32, pub param: isize, pub image: i32, pub order: i32, pub kind: u32, pub filter: Ptr, pub state: u32 }
#[repr(C)] pub struct DRAWITEMSTRUCT { pub kind: u32, pub id: u32, pub item: u32, pub action: u32, pub state: u32, pub hwnd: H, pub dc: H, pub rc: RECT, pub data: usize }
#[repr(C)] pub struct MEASUREITEMSTRUCT { pub kind: u32, pub id: u32, pub item: u32, pub w: u32, pub h: u32, pub data: usize }
#[repr(C)] pub struct MINMAXINFO { pub res: POINT, pub max: POINT, pub pos: POINT, pub min_track: POINT, pub max_track: POINT }
#[repr(C)] #[derive(Default)] pub struct WINDOWPOS { pub hwnd: H, pub after: H, pub x: i32, pub y: i32, pub cx: i32, pub cy: i32, pub flags: u32 }
#[repr(C)] #[derive(Default)] pub struct WINDOWPLACEMENT { pub len: u32, pub flags: u32, pub show: u32, pub min: POINT, pub max: POINT, pub rc: RECT }
#[repr(C)] pub struct SHFILEINFO { pub icon: H, pub index: i32, pub attr: u32, pub name: [u16; 260], pub kind: [u16; 80] }
#[repr(C)] pub struct SHELLEXECUTEINFO { pub size: u32, pub mask: u32, pub hwnd: H, pub verb: *const u16, pub file: *const u16, pub params: *const u16, pub dir: *const u16, pub show: i32, pub inst: H, pub idlist: Ptr, pub class: *const u16, pub key: H, pub hotkey: u32, pub icon: H, pub process: H }
#[repr(C)] #[derive(Default)] pub struct MEMORYSTATUSEX { pub len: u32, pub load: u32, pub total: u64, pub avail: u64, pub total_page: u64, pub avail_page: u64, pub total_virtual: u64, pub avail_virtual: u64, pub ext: u64 }
#[repr(C)] #[derive(Default)] pub struct PERFORMANCE_INFORMATION { pub cb: u32, pub commit: usize, pub commit_limit: usize, pub commit_peak: usize, pub total: usize, pub avail: usize, pub cache: usize, pub kernel: usize, pub paged: usize, pub nonpaged: usize, pub page: usize, pub handles: u32, pub processes: u32, pub threads: u32 }
#[repr(C)] #[derive(Default)] pub struct DISK_PERFORMANCE { pub read: i64, pub written: i64, pub read_time: i64, pub write_time: i64, pub idle: i64, pub reads: u32, pub writes: u32, pub queue: u32, pub splits: u32, pub now: i64, pub number: u32, pub name: [u16; 8] }
#[repr(C)] pub struct SERVICE_PROCESS { pub name: *const u16, pub display: *const u16, pub kind: u32, pub state: u32, pub accepted: u32, pub exit: u32, pub exit2: u32, pub check: u32, pub hint: u32, pub pid: u32, pub flags: u32 }

macro_rules! dll { ($lib:literal { $($f:item)* }) => { #[link(name = $lib)] extern "system" { $($f)* } } }

dll!("kernel32" {
    pub fn GetModuleHandleW(n: *const u16) -> H;
    pub fn LoadLibraryExW(n: *const u16, f: H, flags: u32) -> H;
    pub fn GetProcAddress(m: H, n: *const u8) -> Ptr;
    pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> H;
    pub fn CloseHandle(h: H) -> i32;
    pub fn TerminateProcess(h: H, code: u32) -> i32;
    pub fn IsProcessCritical(h: H, critical: *mut i32) -> i32;
    pub fn GetProcessTimes(h: H, c: *mut i64, e: *mut i64, k: *mut i64, u: *mut i64) -> i32;
    pub fn QueryFullProcessImageNameW(h: H, flags: u32, buf: *mut u16, len: *mut u32) -> i32;
    pub fn GlobalMemoryStatusEx(m: *mut MEMORYSTATUSEX) -> i32;
    pub fn K32GetPerformanceInfo(p: *mut PERFORMANCE_INFORMATION, cb: u32) -> i32;
    pub fn GetSystemTimes(i: *mut i64, k: *mut i64, u: *mut i64) -> i32;
    pub fn GetTickCount64() -> u64;
    pub fn CreateFileW(n: *const u16, access: u32, share: u32, sec: Ptr, disp: u32, flags: u32, t: H) -> H;
    pub fn DeviceIoControl(h: H, code: u32, i: Ptr, il: u32, o: Ptr, ol: u32, n: *mut u32, ov: Ptr) -> i32;
    pub fn GetCurrentProcess() -> H;
    pub fn SetPriorityClass(h: H, c: u32) -> i32;
    pub fn GetLastError() -> u32;
    pub fn GlobalAlloc(flags: u32, n: usize) -> H;
    pub fn GlobalLock(h: H) -> Ptr;
    pub fn GlobalUnlock(h: H) -> i32;
});
dll!("ntdll" { pub fn NtQuerySystemInformation(class: u32, buf: Ptr, len: u32, need: *mut u32) -> i32; });
dll!("user32" {
    pub fn RegisterClassW(c: *const WNDCLASS) -> u16;
    pub fn CreateWindowExW(ex: u32, c: *const u16, n: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: H, menu: H, inst: H, p: Ptr) -> H;
    pub fn DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize;
    pub fn CallWindowProcW(p: isize, h: H, m: u32, w: usize, l: isize) -> isize;
    pub fn SetWindowLongPtrW(h: H, i: i32, v: isize) -> isize;
    pub fn GetWindowLongPtrW(h: H, i: i32) -> isize;
    pub fn GetMessageW(m: *mut MSG, h: H, a: u32, b: u32) -> i32;
    pub fn TranslateMessage(m: *const MSG) -> i32;
    pub fn DispatchMessageW(m: *const MSG) -> isize;
    pub fn IsDialogMessageW(h: H, m: *mut MSG) -> i32;
    pub fn PostMessageW(h: H, m: u32, w: usize, l: isize) -> i32;
    pub fn SendMessageW(h: H, m: u32, w: usize, l: isize) -> isize;
    pub fn PostQuitMessage(c: i32);
    pub fn DestroyWindow(h: H) -> i32;
    pub fn ShowWindow(h: H, c: i32) -> i32;
    pub fn ShowWindowAsync(h: H, c: i32) -> i32;
    pub fn SetForegroundWindow(h: H) -> i32;
    pub fn FindWindowW(c: *const u16, n: *const u16) -> H;
    pub fn IsHungAppWindow(h: H) -> i32;
    pub fn IsIconic(h: H) -> i32;
    pub fn IsZoomed(h: H) -> i32;
    pub fn IsWindowVisible(h: H) -> i32;
    pub fn GetClientRect(h: H, r: *mut RECT) -> i32;
    pub fn GetWindowRect(h: H, r: *mut RECT) -> i32;
    pub fn SetWindowPos(h: H, after: H, x: i32, y: i32, w: i32, hh: i32, flags: u32) -> i32;
    pub fn MoveWindow(h: H, x: i32, y: i32, w: i32, hh: i32, paint: i32) -> i32;
    pub fn GetWindowPlacement(h: H, p: *mut WINDOWPLACEMENT) -> i32;
    pub fn SetWindowPlacement(h: H, p: *const WINDOWPLACEMENT) -> i32;
    pub fn InvalidateRect(h: H, r: *const RECT, erase: i32) -> i32;
    pub fn BeginPaint(h: H, p: *mut PAINTSTRUCT) -> H;
    pub fn EndPaint(h: H, p: *const PAINTSTRUCT) -> i32;
    pub fn FillRect(dc: H, r: *const RECT, b: H) -> i32;
    pub fn DrawTextW(dc: H, s: *const u16, n: i32, r: *mut RECT, f: u32) -> i32;
    pub fn SetWindowTextW(h: H, s: *const u16) -> i32;
    pub fn GetWindowTextW(h: H, s: *mut u16, n: i32) -> i32;
    pub fn GetWindowTextLengthW(h: H) -> i32;
    pub fn GetDpiForWindow(h: H) -> u32;
    pub fn GetDpiForSystem() -> u32;
    pub fn LoadCursorW(i: H, n: usize) -> H;
    pub fn LoadIconW(i: H, n: usize) -> H;
    pub fn SetFocus(h: H) -> H;
    pub fn GetFocus() -> H;
    pub fn GetKeyState(k: i32) -> i16;
    pub fn GetCursorPos(p: *mut POINT) -> i32;
    pub fn ClientToScreen(h: H, p: *mut POINT) -> i32;
    pub fn CreatePopupMenu() -> H;
    pub fn AppendMenuW(m: H, f: u32, id: usize, s: *const u16) -> i32;
    pub fn TrackPopupMenu(m: H, f: u32, x: i32, y: i32, r: i32, h: H, rc: *const RECT) -> i32;
    pub fn DestroyMenu(m: H) -> i32;
    pub fn MessageBoxW(h: H, t: *const u16, c: *const u16, f: u32) -> i32;
    pub fn EnumWindows(f: unsafe extern "system" fn(H, isize) -> i32, l: isize) -> i32;
    pub fn EnumChildWindows(p: H, f: unsafe extern "system" fn(H, isize) -> i32, l: isize) -> i32;
    pub fn GetWindowThreadProcessId(h: H, pid: *mut u32) -> u32;
    pub fn GetWindow(h: H, c: u32) -> H;
    pub fn GetClassNameW(h: H, s: *mut u16, n: i32) -> i32;
    pub fn OpenClipboard(h: H) -> i32;
    pub fn EmptyClipboard() -> i32;
    pub fn SetClipboardData(f: u32, h: H) -> H;
    pub fn CloseClipboard() -> i32;
    pub fn SetTimer(h: H, id: usize, ms: u32, f: Ptr) -> usize;
    pub fn DrawIconEx(dc: H, x: i32, y: i32, i: H, w: i32, h: i32, s: u32, b: H, f: u32) -> i32;
    pub fn MonitorFromRect(r: *const RECT, f: u32) -> H;
});
dll!("gdi32" {
    pub fn CreateFontW(h: i32, w: i32, e: i32, o: i32, wt: i32, i: u32, u: u32, s: u32, cs: u32, op: u32, cp: u32, q: u32, pf: u32, n: *const u16) -> H;
    pub fn CreateSolidBrush(c: u32) -> H;
    pub fn SelectObject(dc: H, o: H) -> H;
    pub fn DeleteObject(o: H) -> i32;
    pub fn SetTextColor(dc: H, c: u32) -> u32;
    pub fn SetBkColor(dc: H, c: u32) -> u32;
    pub fn SetBkMode(dc: H, m: i32) -> i32;
    pub fn CreateCompatibleDC(dc: H) -> H;
    pub fn CreateCompatibleBitmap(dc: H, w: i32, h: i32) -> H;
    pub fn BitBlt(d: H, x: i32, y: i32, w: i32, h: i32, s: H, sx: i32, sy: i32, op: u32) -> i32;
    pub fn DeleteDC(dc: H) -> i32;
});
dll!("comctl32" { pub fn InitCommonControlsEx(p: *const [u32; 2]) -> i32; });
dll!("shell32" {
    pub fn SHGetFileInfoW(p: *const u16, attr: u32, i: *mut SHFILEINFO, n: u32, f: u32) -> isize;
    pub fn ShellExecuteExW(i: *mut SHELLEXECUTEINFO) -> i32;
    pub fn IsUserAnAdmin() -> i32;
});
dll!("ole32" { pub fn CoInitializeEx(r: Ptr, f: u32) -> i32; });
dll!("advapi32" {
    pub fn RegOpenKeyExW(k: H, s: *const u16, o: u32, sam: u32, r: *mut H) -> i32;
    pub fn RegCreateKeyExW(k: H, s: *const u16, r: u32, c: *const u16, o: u32, sam: u32, sec: Ptr, out: *mut H, d: *mut u32) -> i32;
    pub fn RegCloseKey(k: H) -> i32;
    pub fn RegEnumValueW(k: H, i: u32, n: *mut u16, nl: *mut u32, r: *mut u32, t: *mut u32, d: *mut u8, dl: *mut u32) -> i32;
    pub fn RegQueryValueExW(k: H, n: *const u16, r: *mut u32, t: *mut u32, d: *mut u8, dl: *mut u32) -> i32;
    pub fn RegSetValueExW(k: H, n: *const u16, r: u32, t: u32, d: *const u8, dl: u32) -> i32;
    pub fn RegDeleteValueW(k: H, n: *const u16) -> i32;
    pub fn RegDeleteKeyExW(k: H, s: *const u16, sam: u32, r: u32) -> i32;
    pub fn RegQueryInfoKeyW(k: H, c: *mut u16, cl: *mut u32, r: *mut u32, sk: *mut u32, a: *mut u32, b: *mut u32, v: *mut u32, d: *mut u32, e: *mut u32, f: *mut u32, g: *mut i64) -> i32;
    pub fn OpenSCManagerW(m: *const u16, d: *const u16, a: u32) -> H;
    pub fn CloseServiceHandle(h: H) -> i32;
    pub fn EnumServicesStatusExW(h: H, l: u32, t: u32, s: u32, b: *mut u8, n: u32, need: *mut u32, ret: *mut u32, res: *mut u32, g: *const u16) -> i32;
});

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub fn narrow(s: &[u16]) -> String { String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())]) }
pub unsafe fn from_ptr(p: *const u16) -> String {
    if p.is_null() { return String::new(); }
    let n = (0..).take_while(|&i| *p.add(i) != 0).count();
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}

/// A function from a system DLL that is loaded only when needed, always from System32.
pub fn late(dll: &str, name: &str) -> Option<Ptr> {
    unsafe {
        let m = LoadLibraryExW(wide(dll).as_ptr(), 0, 0x800);
        let p = GetProcAddress(m, format!("{name}\0").as_ptr());
        (m != 0 && !p.is_null()).then_some(p)
    }
}
pub fn late_ordinal(dll: &str, n: usize) -> Option<Ptr> {
    unsafe {
        let m = LoadLibraryExW(wide(dll).as_ptr(), 0, 0x800);
        let p = GetProcAddress(m, n as *const u8);
        (m != 0 && !p.is_null()).then_some(p)
    }
}
#[macro_export] macro_rules! late {
    ($dll:literal, $name:ident ( $($a:ty),* ) -> $r:ty) => {{
        static F: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
        F.get_or_init(|| $crate::win::late($dll, stringify!($name)).map(|p| p as usize))
            .map(|p| std::mem::transmute::<usize, unsafe extern "system" fn($($a),*) -> $r>(p))
    }};
}

pub const HKCU: H = 0x8000_0001u32 as i32 as isize;
pub const HKLM: H = 0x8000_0002u32 as i32 as isize;
pub const VIEW64: u32 = 0x100;

/// An open registry key that closes itself.
pub struct Key(pub H);
impl Drop for Key { fn drop(&mut self) { unsafe { RegCloseKey(self.0); } } }
impl Key {
    pub fn open(root: H, path: &str, write: bool) -> Option<Key> {
        let mut k = 0;
        (unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, VIEW64 | if write { 0x2001F } else { 0x20019 }, &mut k) } == 0).then_some(Key(k))
    }
    pub fn create(root: H, path: &str) -> Option<Key> {
        let mut k = 0;
        (unsafe { RegCreateKeyExW(root, wide(path).as_ptr(), 0, std::ptr::null(), 0, VIEW64 | 0x2001F, std::ptr::null_mut(), &mut k, std::ptr::null_mut()) } == 0).then_some(Key(k))
    }
    pub fn raw(&self, name: &str) -> Option<(u32, Vec<u8>)> {
        let (n, mut t, mut len) = (wide(name), 0, 0);
        unsafe {
            if RegQueryValueExW(self.0, n.as_ptr(), std::ptr::null_mut(), &mut t, std::ptr::null_mut(), &mut len) != 0 { return None; }
            let mut d = vec![0u8; len as usize + 2];
            len = d.len() as u32;
            if RegQueryValueExW(self.0, n.as_ptr(), std::ptr::null_mut(), &mut t, d.as_mut_ptr(), &mut len) != 0 { return None; }
            d.truncate(len as usize);
            Some((t, d))
        }
    }
    pub fn text(&self, name: &str) -> Option<String> { self.raw(name).filter(|v| v.0 == 1 || v.0 == 2).map(|v| bytes_text(&v.1)) }
    pub fn number(&self, name: &str) -> Option<u32> { self.raw(name).filter(|v| v.0 == 4 && v.1.len() == 4).map(|v| u32::from_le_bytes(v.1.try_into().unwrap())) }
    pub fn set(&self, name: &str, kind: u32, data: &[u8]) -> bool { unsafe { RegSetValueExW(self.0, wide(name).as_ptr(), 0, kind, data.as_ptr(), data.len() as u32) == 0 } }
    pub fn set_text(&self, name: &str, v: &str) -> bool { self.set(name, 1, &wide(v).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<_>>()) }
    pub fn set_number(&self, name: &str, v: u32) -> bool { self.set(name, 4, &v.to_le_bytes()) }
    pub fn delete(&self, name: &str) -> bool { unsafe { RegDeleteValueW(self.0, wide(name).as_ptr()) == 0 } }
    pub fn names(&self) -> Vec<String> {
        let mut out = vec![];
        for i in 0.. {
            let (mut n, mut l) = ([0u16; 16384], 16384);
            if unsafe { RegEnumValueW(self.0, i, n.as_mut_ptr(), &mut l, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) } != 0 { break; }
            out.push(String::from_utf16_lossy(&n[..l as usize]));
        }
        out
    }
    /// No values and no subkeys left.
    pub fn is_empty(&self) -> bool {
        let (mut subs, mut vals) = (1, 1);
        let z = std::ptr::null_mut::<u32>();
        unsafe { RegQueryInfoKeyW(self.0, std::ptr::null_mut(), z, z, &mut subs, z, z, &mut vals, z, z, z, std::ptr::null_mut()) == 0 && subs == 0 && vals == 0 }
    }
}
pub fn bytes_text(b: &[u8]) -> String { narrow(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) }
