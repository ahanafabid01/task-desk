// Programs that start with Windows, and the same on/off switch the original Task Manager uses.
use crate::win::*;
use std::path::PathBuf;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\";

#[derive(Clone)]
pub struct Entry { pub name: String, pub command: String, pub on: bool, pub all_users: bool, list: &'static str }

/// An even first byte means on, an odd one means off. No record means on.
pub fn is_on(record: Option<&[u8]>) -> bool { record.and_then(|r| r.first()).is_none_or(|b| b & 1 == 0) }

fn root(all: bool) -> H { if all { HKLM } else { HKCU } }

pub fn list() -> Vec<Entry> {
    let mut out = vec![];
    for (all, path, list) in [(false, RUN, "Run"), (true, RUN, "Run"), (true, RUN32, "Run32")] {
        let Some(k) = Key::open(root(all), path, false) else { continue };
        for name in k.names() {
            let command = k.text(&name).unwrap_or_default();
            if !name.is_empty() && !command.is_empty() { out.push(entry(name, command, all, list)); }
        }
    }
    for all in [false, true] {
        let shell = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders";
        let Some(dir) = Key::open(root(all), shell, false).and_then(|k| k.text(if all { "Common Startup" } else { "Startup" })) else { continue };
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if !name.eq_ignore_ascii_case("desktop.ini") { out.push(entry(name, f.path().display().to_string(), all, "StartupFolder")); }
        }
    }
    out.sort_by_key(|e| e.name.to_lowercase());
    out
}

fn entry(name: String, command: String, all_users: bool, list: &'static str) -> Entry {
    let record = Key::open(root(all_users), &format!("{APPROVED}{list}"), false).and_then(|k| k.raw(&name));
    Entry { on: is_on(record.as_ref().map(|r| &r.1[..])), name, command, all_users, list }
}

pub fn switch(e: &Entry, on: bool) -> bool { switch_at(root(e.all_users), &format!("{APPROVED}{}", e.list), &e.name, on) }

fn switch_at(root: H, path: &str, name: &str, on: bool) -> bool {
    let mut r = [0u8; 12];
    r[0] = if on { 2 } else { 3 };
    if !on {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64 / 100) + 116_444_736_000_000_000;
        r[4..].copy_from_slice(&t.to_le_bytes());
    }
    Key::create(root, path).is_some_and(|k| k.set(name, 3, &r))
}

/// The program inside a command line such as `"C:\App\app.exe" --quiet`.
pub fn program(command: &str) -> PathBuf {
    let c = command.trim();
    if let Some(rest) = c.strip_prefix('"') { return rest.split('"').next().unwrap_or("").into(); }
    let end = c.to_lowercase().find(".exe").map_or(c.len(), |i| i + 4);
    c.get(..end).unwrap_or(c).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reads_program_from_command() {
        assert_eq!(program(r#""C:\My App\a.exe" --tray"#), PathBuf::from(r"C:\My App\a.exe"));
        assert_eq!(program(r"C:\My App\a.EXE /x"), PathBuf::from(r"C:\My App\a.EXE"));
        assert_eq!(program(r"C:\a.lnk"), PathBuf::from(r"C:\a.lnk"));
    }
    #[test] fn switches_off_and_on() {
        let p = r"Software\TaskDeskSelfTest\Approved";
        let state = || Key::open(HKCU, p, false).and_then(|k| k.raw("x")).map(|r| r.1);
        assert!(is_on(None));
        assert!(switch_at(HKCU, p, "x", false)); assert!(!is_on(state().as_deref())); assert_eq!(state().unwrap().len(), 12);
        assert!(switch_at(HKCU, p, "x", true)); assert!(is_on(state().as_deref()));
        unsafe { RegDeleteKeyExW(HKCU, wide(p).as_ptr(), VIEW64, 0); RegDeleteKeyExW(HKCU, wide(r"Software\TaskDeskSelfTest").as_ptr(), VIEW64, 0); }
    }
}
