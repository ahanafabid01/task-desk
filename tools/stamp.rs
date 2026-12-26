// Adds the icon, manifest and version details to the finished exe: stamp <exe> <manifest> <ico> <version>
// Rust alone has no resource compiler, and Windows can do this itself.
#[link(name = "kernel32")]
extern "system" {
    fn BeginUpdateResourceW(f: *const u16, delete: i32) -> isize;
    fn UpdateResourceW(h: isize, kind: *const u16, name: *const u16, lang: u16, data: *const u8, n: u32) -> i32;
    fn EndUpdateResourceW(h: isize, discard: i32) -> i32;
}
fn block(key: &str, kind: u16, value: &[u8], count: u16, children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0u8; 6];
    let pad = |b: &mut Vec<u8>| while b.len() % 4 != 0 { b.push(0) };
    b.extend(key.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    pad(&mut b);
    b.extend(value);
    for c in children { pad(&mut b); b.extend(c); }
    let n = b.len() as u16;
    b[0..2].copy_from_slice(&n.to_le_bytes()); b[2..4].copy_from_slice(&count.to_le_bytes()); b[4..6].copy_from_slice(&kind.to_le_bytes());
    b
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (manifest, ico) = (std::fs::read(&a[2]).unwrap(), std::fs::read(&a[3]).unwrap());
    let v: Vec<u16> = a[4].split('.').map(|n| n.parse().unwrap()).chain([0, 0, 0, 0]).take(4).collect();
    let u = |o: usize| u16::from_le_bytes([ico[o], ico[o + 1]]) as usize;
    let d = |o: usize| u32::from_le_bytes(ico[o..o + 4].try_into().unwrap()) as usize;

    let mut fixed: Vec<u8> = vec![];
    let (hi, lo) = ((v[0] as u32) << 16 | v[1] as u32, (v[2] as u32) << 16 | v[3] as u32);
    for n in [0xFEEF04BDu32, 0x10000, hi, lo, hi, lo, 0x3F, 0, 0x40004, 1, 0, 0, 0] { fixed.extend(n.to_le_bytes()); }
    let text = |k: &str, s: &str| { let w: Vec<u8> = s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect(); block(k, 1, &w, w.len() as u16 / 2, &[]) };
    let strings = block("040904b0", 1, &[], 0, &[text("FileDescription", "Task Desk"), text("ProductName", "Task Desk"), text("FileVersion", &a[4]), text("ProductVersion", &a[4]), text("OriginalFilename", "TaskDesk.exe")]);
    let version = block("VS_VERSION_INFO", 0, &fixed, 52, &[block("StringFileInfo", 1, &[], 0, &[strings]), block("VarFileInfo", 1, &[], 0, &[block("Translation", 0, &[9, 4, 0xB0, 4], 4, &[])])]);

    let path: Vec<u16> = a[1].encode_utf16().chain([0]).collect();
    unsafe {
        let h = BeginUpdateResourceW(path.as_ptr(), 0);
        assert!(h != 0, "cannot open {}", a[1]);
        let put = |kind: usize, id: usize, b: &[u8]| assert!(UpdateResourceW(h, kind as *const u16, id as *const u16, 1033, b.as_ptr(), b.len() as u32) != 0);
        let mut group = ico[..6].to_vec();
        for i in 0..u(4) {
            let e = 6 + i * 16;
            put(3, i + 1, &ico[d(e + 12)..d(e + 12) + d(e + 8)]);
            group.extend(&ico[e..e + 12]);
            group.extend((i as u16 + 1).to_le_bytes());
        }
        put(14, 1, &group);
        put(24, 1, &manifest);
        put(16, 1, &version);
        assert!(EndUpdateResourceW(h, 0) != 0);
    }
}
