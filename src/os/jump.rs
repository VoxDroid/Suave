//! The files an app had open lately, as Windows keeps them for the list on its taskbar button. Asked only the documented way; what a
//! program writes into that list itself, its tasks, cannot be read back by any documented way, so it is not shown.
use super::{open, owned, text};
use windows::core::{w, Interface, Result, HSTRING, PCWSTR};
use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER};
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Jump {
    pub name: String,
    /// The file or address, or the program of a link.
    pub target: String,
    /// Only a link has any.
    pub arguments: String,
}

fn link(l: &IShellLinkW) -> Jump {
    let (mut path, mut arguments, mut about) = ([0u16; 1024], [0u16; 1024], [0u16; 260]);
    unsafe {
        let _ = l.GetPath(&mut path, std::ptr::null_mut(), 0);
        let _ = l.GetArguments(&mut arguments);
        let _ = l.GetDescription(&mut about);
    }
    let title = l.cast::<IPropertyStore>().and_then(|s| unsafe { s.GetValue(&PKEY_Title) }).map(|v| if v.is_empty() { String::new() } else { v.to_string() });
    let target = text(&path);
    let name = title.ok().filter(|t| !t.is_empty()).unwrap_or_else(|| if about[0] != 0 { text(&about) } else { super::stem(&target) });
    Jump { name, target, arguments: text(&arguments) }
}
fn item(i: &IShellItem) -> Jump {
    let label = |kind| unsafe { i.GetDisplayName(kind) }.map(owned).unwrap_or_default();
    let target = Some(label(SIGDN_FILESYSPATH)).filter(|p| !p.is_empty()).unwrap_or_else(|| label(SIGDN_URL));
    Jump { name: label(SIGDN_NORMALDISPLAY), target, arguments: String::new() }
}
fn asked(app: &str, most: u32) -> Result<Vec<Jump>> {
    unsafe {
        let lists: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
        lists.SetAppID(&HSTRING::from(app))?;
        let all: IObjectArray = lists.GetList(ADLT_RECENT, most)?;
        let mut found = vec![];
        for n in 0..all.GetCount()?.min(most) {
            if let Ok(i) = all.GetAt::<IShellItem>(n) {
                found.push(item(&i));
            } else if let Ok(l) = all.GetAt::<IShellLinkW>(n) {
                found.push(link(&l));
            }
        }
        found.retain(|j| !j.name.is_empty() && !j.target.is_empty());
        Ok(found)
    }
}
/// The newest first. Reads from the disk: never on the thread that draws.
pub fn recent(app: &str, most: u32) -> Vec<Jump> {
    asked(app, most).unwrap_or_default()
}

fn run(program: &str, arguments: &str) {
    super::apps::refresh_variables();
    unsafe { ShellExecuteW(None, None, &HSTRING::from(program), &HSTRING::from(arguments), PCWSTR::null(), SW_SHOWNORMAL) };
}
/// Open it with the app it was taken from: by its program, or as Windows hands a file to an app from the Store.
pub fn start(app: &str, exe: Option<&str>, jump: &Jump) {
    super::window::allow();
    if !jump.arguments.is_empty() {
        return run(&jump.target, &jump.arguments);
    }
    if let Some(exe) = exe {
        // No name of a file has a quotation mark in it, so this cannot become more than one word.
        return run(exe, &format!("\"{}\"", jump.target.replace('"', "")));
    }
    let handed = || -> Result<()> {
        unsafe {
            let file: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(jump.target.as_str()), None)?;
            let files: IShellItemArray = SHCreateShellItemArrayFromShellItem(&file)?;
            let to: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?;
            to.ActivateForFile(&HSTRING::from(app), &files, w!("open"))?;
            Ok(())
        }
    };
    if handed().is_err() {
        open(&jump.target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asking_about_nobody_is_no_harm() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        assert_eq!(recent("Suave.Nobody.Has.This.Id", 6), []);
        assert_eq!(recent("", 6), []);
    }
}
