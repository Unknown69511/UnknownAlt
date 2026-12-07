//! Windows Jump List tasks. They only navigate to a known screen and never launch or close Roblox.
use std::mem::ManuallyDrop;
use std::sync::Mutex;

use tauri::{AppHandle, Emitter};
use windows::core::{HSTRING, Interface, Result, w};
use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0, PropVariantClear};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, SHStrDupW, ShellLink};

const TASKS: [(&str, &str, &str); 4] = [
    ("--open-home", "dashboard", "Home"),
    ("--open-play", "launch", "Play"),
    ("--open-main", "mainAccount", "Main Account"),
    ("--open-settings", "settings", "Settings"),
];
static PAGE: Mutex<Option<&'static str>> = Mutex::new(None);

pub fn open(app: &AppHandle, args: impl Iterator<Item = String>) {
    if let Some(page) = args.filter_map(|arg| TASKS.iter().find(|(flag, _, _)| *flag == arg).map(|(_, page, _)| *page)).next() {
        *PAGE.lock().unwrap_or_else(|error| error.into_inner()) = Some(page);
        let _ = app.emit("app://open-link", ());
    }
}

#[tauri::command]
pub fn take_shortcut_page() -> Option<&'static str> {
    PAGE.lock().unwrap_or_else(|error| error.into_inner()).take()
}

pub fn register() {
    let _ = std::thread::Builder::new().name("taskbar-shortcuts".into()).spawn(|| {
        if let Err(error) = register_tasks() {
            log::debug!("Could not register the Windows taskbar shortcuts: {}", error.message());
        }
    });
}

fn register_tasks() -> Result<()> {
    // One worker owns the COM apartment. Only static actions and the installed executable are used.
    let exe = HSTRING::from(std::env::current_exe()?.as_os_str());
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let result = update_list(&exe);
        CoUninitialize();
        result
    }
}

unsafe fn update_list(exe: &HSTRING) -> Result<()> {
    unsafe {
        let list: ICustomDestinationList = CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
        list.SetAppID(w!("com.unknownalt.desktop"))?;
        let mut slots = 0;
        let _: IObjectArray = list.BeginList(&mut slots)?;
        let result = (|| {
            let links: IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
            for (flag, _, title) in TASKS {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                link.SetPath(exe)?;
                link.SetArguments(&HSTRING::from(flag))?;
                link.SetIconLocation(exe, 0)?;
                let store: IPropertyStore = link.cast()?;
                let mut title = PROPVARIANT {
                    Anonymous: PROPVARIANT_0 {
                        Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                            vt: VT_LPWSTR,
                            Anonymous: PROPVARIANT_0_0_0 { pwszVal: SHStrDupW(&HSTRING::from(title))? },
                            ..Default::default()
                        }),
                    },
                };
                let saved = store.SetValue(&PKEY_Title, &title).and_then(|()| store.Commit());
                let _ = PropVariantClear(&mut title);
                saved?;
                links.AddObject(&link)?;
            }
            list.AddUserTasks(&links.cast::<IObjectArray>()?)?;
            list.CommitList()
        })();
        if result.is_err() { let _ = list.AbortList(); }
        result
    }
}
