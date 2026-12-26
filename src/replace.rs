// Makes Windows open Task Desk wherever it would open its own Task Manager, and undoes it.
//
// Windows starts the program named in "Debugger" instead of taskmgr.exe. taskmgr.exe is allowed to become administrator
// without asking, and so is whatever stands in for it. The program that is registered must therefore be in Program Files,
// where only an administrator can change it: the installer puts it there. Never register a copy from anywhere else.
use crate::win::*;
use std::path::{Path, PathBuf};

const HOOK: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe";

fn program_files() -> Option<PathBuf> {
    // From the registry: environment variables can be changed without being an administrator.
    Key::open(HKLM, r"SOFTWARE\Microsoft\Windows\CurrentVersion", false)?.text("ProgramFilesDir").map(PathBuf::from)
}

#[derive(Debug, PartialEq)]
pub enum State { Off, On, Other(String) }

pub fn state() -> State { program_files().map_or(State::Off, |p| state_at(HKLM, HOOK, &p)) }
pub fn turn_on() -> Result<(), String> { on_at(HKLM, HOOK, &program_files().ok_or("Program Files was not found.")?, &std::env::current_exe().map_err(|e| e.to_string())?) }
pub fn turn_off() -> Result<(), String> { off_at(HKLM, HOOK, &program_files().ok_or("Program Files was not found.")?) }
/// Closes Windows Task Manager if it is open: it would otherwise stay until the user closes it, perhaps hidden next to the clock.
/// Needs the administrator rights that turning the switch on needs too. False if it is still there after two seconds.
pub fn close_windows_one() -> bool { close_all("TaskManagerWindow") }
fn close_all(class: &str) -> bool {
    let class = wide(class);
    for _ in 0..40 {
        let h = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
        if h == 0 { return true; }
        unsafe { PostMessageW(h, 0x10, 0, 0); }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    false
}

/// Whether this copy may take Task Manager's place.
pub fn installed() -> bool { matches!((program_files(), std::env::current_exe()), (Some(p), Ok(me)) if ours(&p, &me)) }

/// An installed Task Desk: TaskDesk.exe in a folder inside Program Files.
fn ours(files: &Path, exe: &Path) -> bool {
    let (f, e) = (files.display().to_string().to_lowercase() + "\\", exe.display().to_string().to_lowercase());
    e.starts_with(&f) && e.ends_with("\\taskdesk.exe") && !e.contains("\\..\\")
}

fn state_at(root: H, hook: &str, files: &Path) -> State {
    match Key::open(root, hook, false).and_then(|k| k.text("Debugger")) {
        None => State::Off,
        Some(d) if d.trim().is_empty() => State::Off,
        Some(d) if ours(files, Path::new(d.trim_matches('"'))) => State::On,
        Some(d) => State::Other(d),
    }
}

fn on_at(root: H, hook: &str, files: &Path, me: &Path) -> Result<(), String> {
    if let State::Other(d) = state_at(root, hook, files) { return Err(format!("Another program already replaces Task Manager:\n{d}\n\nTurn it off there first.")); }
    if !ours(files, me) { return Err("Install Task Desk with TaskDeskSetup.exe first.".into()); }
    if Key::create(root, hook).is_some_and(|k| k.set_text("Debugger", &format!("\"{}\"", me.display()))) { Ok(()) } else { Err("Windows did not allow the change.".into()) }
}

fn off_at(root: H, hook: &str, files: &Path) -> Result<(), String> {
    if state_at(root, hook, files) != State::On { return Ok(()); }
    if !Key::open(root, hook, true).is_some_and(|k| k.delete("Debugger")) { return Err("Windows did not allow the change.".into()); }
    if Key::open(root, hook, false).is_some_and(|k| k.is_empty()) { unsafe { RegDeleteKeyExW(root, wide(hook).as_ptr(), VIEW64, 0); } }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn closes_an_open_window() {
        const CLASS: &str = "TaskDeskCloseTest";
        assert!(close_all(CLASS));
        let (tx, rx) = std::sync::mpsc::channel();
        let t = std::thread::spawn(move || unsafe {
            unsafe extern "system" fn proc(h: H, m: u32, w: usize, l: isize) -> isize { if m == 2 { PostQuitMessage(0); } DefWindowProcW(h, m, w, l) }
            let name = wide(CLASS);
            let c = WNDCLASS { style: 0, wndproc: proc, cls: 0, wnd: 0, inst: 0, icon: 0, cursor: 0, back: 0, menu: std::ptr::null(), name: name.as_ptr() };
            RegisterClassW(&c);
            // Never shown, like Task Manager when it is hidden next to the clock.
            let h = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), 0, 0, 0, 9, 9, 0, 0, 0, std::ptr::null_mut());
            tx.send(h).unwrap();
            let mut m = std::mem::zeroed();
            while GetMessageW(&mut m, 0, 0, 0) > 0 { DispatchMessageW(&m); }
        });
        assert!(rx.recv().unwrap() != 0);
        assert!(close_all(CLASS));
        t.join().unwrap();
    }
    #[test] fn on_and_off_leave_nothing_behind() {
        let (hook, files, me) = (r"Software\TaskDeskReplaceTest\taskmgr.exe", Path::new(r"C:\Program Files"), Path::new(r"C:\Program Files\Task Desk\TaskDesk.exe"));
        assert_eq!(state_at(HKCU, hook, files), State::Off);
        on_at(HKCU, hook, files, me).unwrap();
        assert_eq!(state_at(HKCU, hook, files), State::On);
        assert_eq!(Key::open(HKCU, hook, false).unwrap().text("Debugger").unwrap(), "\"C:\\Program Files\\Task Desk\\TaskDesk.exe\"");
        off_at(HKCU, hook, files).unwrap();
        assert_eq!(state_at(HKCU, hook, files), State::Off);
        assert!(Key::open(HKCU, hook, false).is_none());
        // A copy that anyone could change is never registered.
        for bad in [r"C:\Users\me\TaskDesk.exe", r"C:\Program Files (x86)\Task Desk\TaskDesk.exe", r"C:\Program Files\..\Users\TaskDesk.exe", r"C:\Program Files\Task Desk\other.exe"] {
            assert!(on_at(HKCU, hook, files, Path::new(bad)).is_err(), "{bad}");
        }
        assert!(Key::open(HKCU, hook, false).is_none());
        // Someone else's replacement is never touched.
        Key::create(HKCU, hook).unwrap().set_text("Debugger", "\"C:\\other.exe\"");
        assert!(on_at(HKCU, hook, files, me).is_err());
        off_at(HKCU, hook, files).unwrap();
        assert_eq!(state_at(HKCU, hook, files), State::Other("\"C:\\other.exe\"".into()));
        unsafe { RegDeleteKeyExW(HKCU, wide(hook).as_ptr(), VIEW64, 0); RegDeleteKeyExW(HKCU, wide(r"Software\TaskDeskReplaceTest").as_ptr(), VIEW64, 0); }
    }
}
