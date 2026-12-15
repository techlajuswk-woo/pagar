use std::path::{Path, PathBuf};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, MAX_PATH, WPARAM};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_SZ,
    REG_OPTION_NON_VOLATILE,
};
use windows::Win32::UI::Shell::{
    DragFinish, DragQueryFileW, SHGetFileInfoW, SHGetImageList, ShellExecuteW,
    HDROP, SHFILEINFOW, SHGFI_DISPLAYNAME, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SMALLICON, SHGFI_SYSICONINDEX,
    SHGFI_TYPENAME, SHIL_EXTRALARGE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, IsWindowVisible, ShowWindow, SW_HIDE, SW_SHOW, SW_SHOWNORMAL,
};

use crate::wide::{from_wide, wide};

pub fn file_icon(path: &str, large: bool) -> Option<windows::Win32::UI::WindowsAndMessaging::HICON> {
    unsafe {
        let w = wide(path);
        let mut info: SHFILEINFOW = std::mem::zeroed();
        let flags = SHGFI_ICON | if large { SHGFI_LARGEICON } else { SHGFI_SMALLICON };
        let n = SHGetFileInfoW(
            PCWSTR(w.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            flags,
        );
        if n == 0 || info.hIcon.is_invalid() {
            None
        } else {
            Some(info.hIcon)
        }
    }
}

pub fn desktop_icon(path: &str) -> Option<windows::Win32::UI::WindowsAndMessaging::HICON> {
    unsafe {
        let w = wide(path);
        let mut info: SHFILEINFOW = std::mem::zeroed();
        let n = SHGetFileInfoW(
            PCWSTR(w.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX,
        );
        if n != 0 {
            if let Ok(list) = SHGetImageList::<windows::Win32::UI::Controls::IImageList>(SHIL_EXTRALARGE as i32) {
                if let Ok(icon) = list.GetIcon(info.iIcon, 1) {
                    if !icon.is_invalid() {
                        return Some(icon);
                    }
                }
            }
        }
        file_icon(path, true)
    }
}

pub fn file_type_name(path: &str) -> String {
    unsafe {
        let w = wide(path);
        let mut info: SHFILEINFOW = std::mem::zeroed();
        let n = SHGetFileInfoW(
            PCWSTR(w.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_TYPENAME | SHGFI_DISPLAYNAME,
        );
        if n == 0 {
            return ext_label(Path::new(path));
        }
        let t = from_wide(&info.szTypeName);
        if t.is_empty() {
            ext_label(Path::new(path))
        } else {
            t
        }
    }
}

pub fn ext_label(path: &Path) -> String {
    if path.is_dir() {
        return "Folder".into();
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "" => "File".into(),
        "lnk" => "Shortcut".into(),
        "url" => "Shortcut".into(),
        other => other.to_ascii_uppercase(),
    }
}

pub fn display_name(path: &str) -> String {
    unsafe {
        let w = wide(path);
        let mut info: SHFILEINFOW = std::mem::zeroed();
        let n = SHGetFileInfoW(
            PCWSTR(w.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_DISPLAYNAME,
        );
        if n == 0 {
            return label_for(Path::new(path));
        }
        let name = from_wide(&info.szDisplayName);
        if name.is_empty() {
            label_for(Path::new(path))
        } else {
            name
        }
    }
}

pub fn label_for(path: &Path) -> String {
    path.file_stem()
        .or_else(|| path.file_name())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

pub fn open_path(path: &str) {
    let w = wide(path);
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR(wide("open").as_ptr()),
            PCWSTR(w.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

pub fn reveal_path(path: &str) {
    let arg = format!("/select,\"{path}\"");
    let arg_w = wide(&arg);
    let explorer = wide("explorer.exe");
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR(wide("open").as_ptr()),
            PCWSTR(explorer.as_ptr()),
            PCWSTR(arg_w.as_ptr()),
            None,
            SW_SHOWNORMAL,
        );
    }
}

pub fn dropped_paths(hdrop: HDROP) -> Vec<PathBuf> {
    unsafe {
        let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, None);
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            let mut buf = vec![0u16; MAX_PATH as usize + 8];
            let n = DragQueryFileW(hdrop, i, Some(&mut buf));
            if n > 0 {
                out.push(PathBuf::from(from_wide(&buf)));
            }
        }
        DragFinish(hdrop);
        out
    }
}

pub fn desktop_icons_hidden() -> bool {
    unsafe {
        let sub = wide(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced");
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            Some(0),
            KEY_READ,
            &mut key,
        )
        .is_err()
        {
            return false;
        }
        let name = wide("HideIcons");
        let mut kind = REG_DWORD;
        let mut data = [0u8; 4];
        let mut size = 4u32;
        let ok = RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            Some(data.as_mut_ptr()),
            Some(&mut size),
        );
        let _ = RegCloseKey(key);
        ok.is_ok() && u32::from_le_bytes(data) != 0
    }
}

fn desktop_icon_list() -> HWND {
    use windows::Win32::Foundation::TRUE;
    unsafe {
        let mut list = HWND::default();
        unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
            let shell = FindWindowExW(
                Some(hwnd),
                None,
                PCWSTR(wide("SHELLDLL_DefView").as_ptr()),
                None,
            )
            .unwrap_or_default();
            if !shell.0.is_null() {
                let view = FindWindowExW(
                    Some(shell),
                    None,
                    PCWSTR(wide("SysListView32").as_ptr()),
                    None,
                )
                .unwrap_or_default();
                if !view.0.is_null() {
                    *(lparam.0 as *mut HWND) = view;
                }
            }
            TRUE
        }
        let _ = EnumWindows(Some(each), LPARAM(&mut list as *mut HWND as isize));
        list
    }
}

pub fn set_desktop_icons_hidden(hidden: bool) {
    unsafe {
        let list = desktop_icon_list();
        if !list.0.is_null() && IsWindowVisible(list).as_bool() == hidden {
            let _ = ShowWindow(list, if hidden { SW_HIDE } else { SW_SHOW });
        }
        if desktop_icons_hidden() == hidden {
            return;
        }
        let sub = wide(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced");
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut key,
        )
        .is_err()
        {
            return;
        }
        let name = wide("HideIcons");
        let data = u32::from(hidden).to_le_bytes();
        let _ = RegSetValueExW(key, PCWSTR(name.as_ptr()), Some(0), REG_DWORD, Some(&data));
        let _ = RegCloseKey(key);
    }
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Pagar";

pub fn autostart_enabled() -> bool {
    read_run_value().is_some()
}

pub fn set_autostart(exe: &Path, enable: bool) {
    unsafe {
        let sub = wide(RUN_KEY);
        let mut key = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .is_err()
        {
            return;
        }
        let name = wide(RUN_VALUE);
        if enable {
            let val = wide(&exe.display().to_string());
            let bytes = std::slice::from_raw_parts(val.as_ptr() as *const u8, val.len() * 2);
            let _ = RegSetValueExW(key, PCWSTR(name.as_ptr()), Some(0), REG_SZ, Some(bytes));
        } else {
            let _ = RegDeleteValueW(key, PCWSTR(name.as_ptr()));
        }
        let _ = RegCloseKey(key);
    }
}

fn read_run_value() -> Option<String> {
    unsafe {
        let sub = wide(RUN_KEY);
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(sub.as_ptr()), Some(0), KEY_READ, &mut key).is_err() {
            return None;
        }
        let name = wide(RUN_VALUE);
        let mut kind = REG_SZ;
        let mut data = vec![0u8; 1024];
        let mut size = data.len() as u32;
        let result = RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            Some(data.as_mut_ptr()),
            Some(&mut size),
        );
        let _ = RegCloseKey(key);
        if result.is_err() {
            return None;
        }
        let u16s = std::slice::from_raw_parts(data.as_ptr() as *const u16, (size as usize / 2).saturating_sub(0));
        Some(from_wide(u16s))
    }
}

pub fn install_dir() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join("Pagar")
}

pub fn create_start_menu_shortcut(exe: &Path) {
    let start = PathBuf::from(std::env::var("APPDATA").unwrap_or_default())
        .join(r"Microsoft\Windows\Start Menu\Programs\Pagar.lnk");
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $s.TargetPath='{}'; $s.WorkingDirectory='{}'; $s.Description='Pagar desktop groups'; $s.Save()",
        start.display().to_string().replace('\'', "''"),
        exe.display().to_string().replace('\'', "''"),
        exe.parent().unwrap_or(Path::new(".")).display().to_string().replace('\'', "''"),
    );
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .spawn();
}

pub fn work_area() -> windows::Win32::Foundation::RECT {
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};
    unsafe {
        let mut rect = windows::Win32::Foundation::RECT::default();
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut _ as *mut _),
            Default::default(),
        );
        if rect.right <= rect.left {
            rect.right = 1280;
            rect.bottom = 800;
        }
        rect
    }
}

pub fn find_desktop_parent() -> HWND {
    use windows::Win32::Foundation::TRUE;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowExW, FindWindowW, SendMessageTimeoutW, SMTO_NORMAL,
    };
    unsafe {
        let progman = FindWindowW(PCWSTR(wide("Progman").as_ptr()), None).unwrap_or_default();
        if progman.0.is_null() {
            return HWND::default();
        }
        let mut result: usize = 0;
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0),
            LPARAM(0),
            SMTO_NORMAL,
            1000,
            Some(&mut result),
        );
        let mut worker = HWND::default();
        unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
            let shell = FindWindowExW(
                Some(hwnd),
                None,
                PCWSTR(wide("SHELLDLL_DefView").as_ptr()),
                None,
            )
            .unwrap_or_default();
            if !shell.0.is_null() {
                *(lparam.0 as *mut HWND) = hwnd;
            }
            TRUE
        }
        let _ = EnumWindows(Some(each), LPARAM(&mut worker as *mut HWND as isize));
        if worker.0.is_null() {
            progman
        } else {
            worker
        }
    }
}

pub fn capture_wallpaper(state: &mut crate::model::AppState) {
    if !state.original_wallpaper.is_empty() {
        return;
    }
    unsafe {
        let sub = wide(r"Control Panel\Desktop");
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(sub.as_ptr()), Some(0), KEY_READ, &mut key).is_err() {
            return;
        }
        let name = wide("Wallpaper");
        let mut kind = REG_SZ;
        let mut data = vec![0u8; 1024];
        let mut size = data.len() as u32;
        let result = RegQueryValueExW(key, PCWSTR(name.as_ptr()), None, Some(&mut kind), Some(data.as_mut_ptr()), Some(&mut size));
        let _ = RegCloseKey(key);
        if result.is_ok() {
            let words = std::slice::from_raw_parts(data.as_ptr() as *const u16, (size as usize / 2).max(1));
            let path = from_wide(words);
            if !path.is_empty() {
                state.original_wallpaper = path;
            }
        }
    }
}

pub fn apply_page_wallpaper(page: usize, original: &str) {
    if page == 0 {
        if !original.is_empty() {
            set_wallpaper(original);
        }
        return;
    }
    let path = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let file = PathBuf::from(path).join("Pagar").join(format!("screen-{page}.bmp"));
    let _ = std::fs::create_dir_all(file.parent().unwrap());
    let colors = [0x14161Cu32, 0x1B2430, 0x1A2824, 0x241C28, 0x2A2418];
    let color = colors[(page - 1) % colors.len()];
    if write_solid_bmp(&file, color) {
        set_wallpaper(&file.display().to_string());
    }
}

pub fn set_wallpaper(path: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER};
    let wide_path = wide(path);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide_path.as_ptr() as *mut _),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        );
    }
}

fn write_solid_bmp(path: &std::path::Path, rgb: u32) -> bool {
    let (w, h) = (32u32, 32u32);
    let row = (w * 3 + 3) & !3;
    let pixels = row * h;
    let mut data = Vec::with_capacity(54 + pixels as usize);
    data.extend_from_slice(b"BM");
    data.extend_from_slice(&(54 + pixels).to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&54u32.to_le_bytes());
    data.extend_from_slice(&40u32.to_le_bytes());
    data.extend_from_slice(&(w as i32).to_le_bytes());
    data.extend_from_slice(&(h as i32).to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&24u16.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&pixels.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    let b = (rgb >> 16) as u8;
    let g = (rgb >> 8) as u8;
    let r = rgb as u8;
    let mut row_bytes = vec![0u8; row as usize];
    for x in 0..w as usize {
        row_bytes[x * 3] = b;
        row_bytes[x * 3 + 1] = g;
        row_bytes[x * 3 + 2] = r;
    }
    for _ in 0..h {
        data.extend_from_slice(&row_bytes);
    }
    std::fs::write(path, data).is_ok()
}
