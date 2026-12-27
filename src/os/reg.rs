//! The registry, a value at a time.
use windows::core::{Result, HSTRING, PCWSTR, PWSTR};
use windows::Win32::System::Registry::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Root {
    User,
    Machine,
}
impl Root {
    fn key(self) -> HKEY {
        match self {
            Root::User => HKEY_CURRENT_USER,
            Root::Machine => HKEY_LOCAL_MACHINE,
        }
    }
}
fn read(root: Root, path: &str, name: &str, kind: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    // Somebody else may make it longer between the two questions; a few more rounds settle that.
    for _ in 0..4 {
        let mut size = 0;
        unsafe { RegGetValueW(root.key(), &path, &name, kind, None, None, Some(&mut size)) }.ok().ok()?;
        let mut b = vec![0u8; size as usize];
        if unsafe { RegGetValueW(root.key(), &path, &name, kind, None, Some(b.as_mut_ptr() as _), Some(&mut size)) }.is_ok() {
            b.truncate(size as usize);
            return Some(b);
        }
    }
    None
}
pub fn number(root: Root, path: &str, name: &str) -> Option<u32> {
    let b = read(root, path, name, RRF_RT_REG_DWORD)?;
    Some(u32::from_le_bytes(b.try_into().ok()?))
}
/// A whole number of 64 bits.
pub fn long(root: Root, path: &str, name: &str) -> Option<u64> {
    let b = read(root, path, name, RRF_RT_REG_QWORD)?;
    Some(u64::from_le_bytes(b.try_into().ok()?))
}
/// The names of the keys under this one.
pub fn keys(root: Root, path: &str) -> Vec<String> {
    let mut key = HKEY::default();
    if unsafe { RegOpenKeyExW(root.key(), &HSTRING::from(path), None, KEY_READ, &mut key) }.is_err() {
        return vec![];
    }
    let mut all = vec![];
    // No name of a key is longer than 255; a path in one is written with # for the backslashes and is not either.
    let mut name = [0u16; 256];
    for n in 0.. {
        let mut len = name.len() as u32;
        if unsafe { RegEnumKeyExW(key, n, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None) }.is_err() {
            break;
        }
        all.push(String::from_utf16_lossy(&name[..len as usize]));
    }
    let _ = unsafe { RegCloseKey(key) };
    all
}
pub fn bytes(root: Root, path: &str, name: &str) -> Option<Vec<u8>> {
    read(root, path, name, RRF_RT_REG_BINARY)
}
/// Names of variables in it are replaced by what they stand for.
pub fn text(root: Root, path: &str, name: &str) -> Option<String> {
    let b = read(root, path, name, RRF_RT_REG_SZ)?;
    let wide: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some(super::text(&wide))
}
fn write(path: &str, name: &str, kind: REG_VALUE_TYPE, b: &[u8]) -> Result<()> {
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(path), &HSTRING::from(name), kind.0, Some(b.as_ptr() as _), b.len() as u32) }.ok()
}
/// Only ever for the user who is signed in.
pub fn set_number(path: &str, name: &str, v: u32) -> Result<()> {
    write(path, name, REG_DWORD, &v.to_le_bytes())
}
pub fn set_text(path: &str, name: &str, v: &str) -> Result<()> {
    let b: Vec<u8> = v.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    write(path, name, REG_SZ, &b)
}
pub fn set_bytes(path: &str, name: &str, v: &[u8]) -> Result<()> {
    write(path, name, REG_BINARY, v)
}
/// Is there such a key?
pub fn exists(path: &str) -> bool {
    let mut key = HKEY::default();
    let open = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(path), None, KEY_QUERY_VALUE, &mut key) }.is_ok();
    if open {
        let _ = unsafe { RegCloseKey(key) };
    }
    open
}
/// Take a key away with all that is in it.
pub fn remove_tree(path: &str) {
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(path)) };
}
/// Take a key away if there is nothing in it, neither a value nor another key.
pub fn remove_empty(path: &str) {
    let path = HSTRING::from(path);
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &path, None, KEY_QUERY_VALUE, &mut key).is_err() {
            return;
        }
        let (mut keys, mut values) = (0, 0);
        let told = RegQueryInfoKeyW(key, None, None, None, Some(&mut keys), None, None, Some(&mut values), None, None, None, None);
        let _ = RegCloseKey(key);
        if told.is_ok() && keys == 0 && values == 0 {
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &path);
        }
    }
}
/// Take one value away. That there was none is fine as well.
pub fn remove(path: &str, name: &str) {
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &path, PCWSTR(name.as_ptr())) };
}
