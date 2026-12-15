#![windows_subsystem = "windows"]

mod model;
mod shell;
mod ui;
mod wide;

use std::path::Path;
use std::sync::atomic::{AtomicI32, AtomicIsize, AtomicU32, Ordering};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetDoubleClickTime, RegisterHotKey, MOD_CONTROL, MOD_SHIFT, MOD_WIN, VK_SPACE,
};
use windows::Win32::UI::Shell::{Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW, GetClassNameW,
    GetMessageW, PostMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, WindowFromPoint, HHOOK, MSG, MSLLHOOKSTRUCT, SW_SHOW, WH_MOUSE_LL,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WS_EX_TOOLWINDOW, WS_POPUP, WM_HOTKEY,
};

use crate::model::{collect_desktop, config_path, load_state, save_state};
use crate::shell::{
    create_start_menu_shortcut, find_desktop_parent, install_dir, set_autostart,
    set_desktop_icons_hidden, work_area,
};
use crate::ui::{
    add_tray, make_tray_icon, message_box, redraw_all, register_classes, remove_tray, set_peek,
    over_desktop, sync_all, toggle_visible, App, APP, DRAW_ARMED, DRAW_POSTED, DRAW_SWIPE, DRAW_WATCH,
    DRAW_X0, DRAW_X1, DRAW_Y0, DRAW_Y1, WM_DESKTOP_DBL, WM_DRAW_DOWN, WM_DRAW_MOVE, WM_DRAW_UP,
    WM_OFFER_NO, WM_PEEK, WM_TRAY,
};
use crate::wide::wide;
use windows::Win32::System::SystemInformation::GetTickCount;

static MSG_HWND: AtomicIsize = AtomicIsize::new(0);
static LAST_CLICK: AtomicU32 = AtomicU32::new(0);
static CLICK_X: AtomicI32 = AtomicI32::new(0);
static CLICK_Y: AtomicI32 = AtomicI32::new(0);
static BTN_DOWN: AtomicI32 = AtomicI32::new(0);
static HOOK: AtomicIsize = AtomicIsize::new(0);

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--uninstall") {
        uninstall_and_exit();
    }
    if !args.iter().any(|a| a == "--portable") {
        if relocate_into_install_dir() {
            return;
        }
    }
    if !claim_single_instance() {
        return;
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default().into() };
    register_classes(hinst);
    let area = work_area();
    let mut state = load_state(area.right, area.top);
    shell::capture_wallpaper(&mut state);
    if !state.original_wallpaper.is_empty() {
        shell::set_wallpaper(&state.original_wallpaper);
    }
    let added = collect_desktop(&mut state);
    if added > 0 {
        save_state(&state);
    }
    if state.page > 0 || state.hide_desktop_icons {
        set_desktop_icons_hidden(true);
    }
    let parent = find_desktop_parent();
    let (font_bold, font) = ui::ensure_font();
    let welcomed = state.welcomed;
    state.welcomed = true;
    save_state(&state);
    let msg = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            PCWSTR(wide("PagarMsg").as_ptr()),
            PCWSTR(wide("Pagar").as_ptr()),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinst),
            None,
        )
        .unwrap_or_default()
    };
    MSG_HWND.store(msg.0 as isize, Ordering::Relaxed);
    {
        let mut slot = APP.lock().unwrap();
        *slot = Some(App {
            state,
            hwnds: Default::default(),
            msg,
            large: Default::default(),
            small: Default::default(),
            parent,
            visible: true,
            peek: false,
            hover: None,
            drag: None,
            search_focus: None,
            hinst,
            layout: Default::default(),
            font,
            font_bold,
            welcomed,
            loose: Vec::new(),
        });
    }
    {
        let mut app = APP.lock().unwrap();
        if let Some(app) = app.as_mut() {
            sync_all(app);
        }
    }
    ui::refresh_loose();
    ui::refresh_pager();
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(Some(msg), 1, 200, None);
    }
    let icon = make_tray_icon();
    add_tray(msg, icon);
    unsafe {
        let _ = RegisterHotKey(Some(msg), 1, MOD_WIN | MOD_SHIFT, VK_SPACE.0 as u32);
        let _ = RegisterHotKey(Some(msg), 2, MOD_CONTROL | MOD_SHIFT, 0x44);
        if let Ok(hook) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), Some(hinst), 0) {
            HOOK.store(hook.0 as isize, Ordering::Relaxed);
        }
    }
    if !welcomed {
        message_box(
            "Pagar is running in the tray.\n\nDesktop shortcuts were grouped into Folders, Apps, and Files. Downloads stays live.\n\nDrag a group by its tab bar, drop files onto it, and right-click for more.\n\nWin+Shift+Space peeks groups above other windows. Double-click empty desktop to hide or show them.\n\nTurn on \"Hide loose desktop icons\" in the tray menu when you only want the groups.",
            "Pagar",
            windows::Win32::UI::WindowsAndMessaging::MB_OK
                | windows::Win32::UI::WindowsAndMessaging::MB_ICONINFORMATION,
        );
    }
    unsafe {
        let mut event = MSG::default();
        while GetMessageW(&mut event, None, 0, 0).0 > 0 {
            if event.message == WM_HOTKEY {
                if event.wParam.0 == 1 {
                    let mut app = APP.lock().unwrap();
                    if let Some(app) = app.as_mut() {
                        let on = !app.peek;
                        set_peek(app, on);
                    }
                } else if event.wParam.0 == 2 {
                    let mut app = APP.lock().unwrap();
                    if let Some(app) = app.as_mut() {
                        toggle_visible(app);
                    }
                }
            } else if event.message == WM_DESKTOP_DBL {
                let dx = DRAW_X1.load(Ordering::Relaxed) - DRAW_X0.load(Ordering::Relaxed);
                let dy = DRAW_Y1.load(Ordering::Relaxed) - DRAW_Y0.load(Ordering::Relaxed);
                if dx.abs() < 6 && dy.abs() < 6 {
                    on_desktop_double_click();
                }
            }
            let _ = TranslateMessage(&event);
            DispatchMessageW(&event);
        }
        remove_tray(msg);
        let hook = HHOOK(HOOK.load(Ordering::Relaxed) as *mut _);
        if !hook.is_invalid() {
            let _ = UnhookWindowsHookEx(hook);
        }
    }
}

fn on_desktop_double_click() {
    let x = CLICK_X.load(Ordering::Relaxed);
    let y = CLICK_Y.load(Ordering::Relaxed);
    let hwnd = unsafe { WindowFromPoint(POINT { x, y }) };
    if hwnd.0.is_null() {
        return;
    }
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    let name = String::from_utf16_lossy(&buf[..n as usize]);
    if name == "PagarFence" || name == "PagarPrompt" || name == "PagarMsg" || name == "PagarIcon" {
        return;
    }
    let desktop = matches!(
        name.as_str(),
        "Progman" | "WorkerW" | "SysListView32" | "SHELLDLL_DefView" | "FolderView"
    );
    if !desktop {
        return;
    }
    let mut app = APP.lock().unwrap();
    if let Some(app) = app.as_mut() {
        toggle_visible(app);
    }
}

unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        let hwnd = HWND(MSG_HWND.load(Ordering::Relaxed) as *mut _);
        if wparam.0 == WM_LBUTTONDOWN as usize {
            let under = WindowFromPoint(POINT { x: info.pt.x, y: info.pt.y });
            let mut class_buf = [0u16; 64];
            let class_n = GetClassNameW(under, &mut class_buf);
            let class_name = if class_n > 0 {
                String::from_utf16_lossy(&class_buf[..class_n as usize])
            } else {
                String::new()
            };
            if class_name == "PagarAsk" || class_name == "PagarPage" || class_name == "PagarIcon" {
                BTN_DOWN.store(1, Ordering::Relaxed);
                DRAW_WATCH.store(0, Ordering::Relaxed);
                return CallNextHookEx(None, code, wparam, lparam);
            }
            if class_name == "PagarRubber" {
                BTN_DOWN.store(1, Ordering::Relaxed);
                DRAW_WATCH.store(0, Ordering::Relaxed);
                if !hwnd.0.is_null() {
                    let _ = PostMessageW(Some(hwnd), WM_OFFER_NO, WPARAM(0), LPARAM(0));
                }
                return CallNextHookEx(None, code, wparam, lparam);
            }
            let now = GetTickCount();
            let prev = LAST_CLICK.swap(now, Ordering::Relaxed);
            BTN_DOWN.store(1, Ordering::Relaxed);
            CLICK_X.store(info.pt.x, Ordering::Relaxed);
            CLICK_Y.store(info.pt.y, Ordering::Relaxed);
            DRAW_X0.store(info.pt.x, Ordering::Relaxed);
            DRAW_Y0.store(info.pt.y, Ordering::Relaxed);
            DRAW_X1.store(info.pt.x, Ordering::Relaxed);
            DRAW_Y1.store(info.pt.y, Ordering::Relaxed);
            DRAW_SWIPE.store(0, Ordering::Relaxed);
            DRAW_ARMED.store(0, Ordering::Relaxed);
            let watch = over_desktop(info.pt.x, info.pt.y);
            DRAW_WATCH.store(if watch { 1 } else { 0 }, Ordering::Relaxed);
            if !hwnd.0.is_null() {
                if watch {
                    let _ = PostMessageW(Some(hwnd), WM_DRAW_DOWN, WPARAM(0), LPARAM(0));
                }
                if now.wrapping_sub(prev) <= GetDoubleClickTime() {
                    let _ = PostMessageW(Some(hwnd), WM_DESKTOP_DBL, WPARAM(0), LPARAM(0));
                }
            }
        } else if wparam.0 == WM_MOUSEMOVE as usize && DRAW_WATCH.load(Ordering::Relaxed) == 1 {
            // GetAsyncKeyState lags inside this hook and reads 0 for the button that is
            // still down, which cancelled the gesture before mouse-up. Trust our own down/up.
            if BTN_DOWN.load(Ordering::Relaxed) != 1 {
                DRAW_WATCH.store(0, Ordering::Relaxed);
                DRAW_ARMED.store(0, Ordering::Relaxed);
                return CallNextHookEx(None, code, wparam, lparam);
            }
            DRAW_X1.store(info.pt.x, Ordering::Relaxed);
            DRAW_Y1.store(info.pt.y, Ordering::Relaxed);
            if !hwnd.0.is_null() && DRAW_POSTED.swap(1, Ordering::Relaxed) == 0 {
                let _ = PostMessageW(Some(hwnd), WM_DRAW_MOVE, WPARAM(0), LPARAM(0));
            }
        } else if wparam.0 == WM_LBUTTONUP as usize {
            BTN_DOWN.store(0, Ordering::Relaxed);
            if DRAW_WATCH.swap(0, Ordering::Relaxed) == 1 {
                DRAW_X1.store(info.pt.x, Ordering::Relaxed);
                DRAW_Y1.store(info.pt.y, Ordering::Relaxed);
                if !hwnd.0.is_null() {
                    let _ = PostMessageW(Some(hwnd), WM_DRAW_UP, WPARAM(0), LPARAM(0));
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

fn claim_single_instance() -> bool {
    unsafe {
        let name = wide("Local\\Pagar.SingleInstance");
        let handle = CreateMutexW(None, true, PCWSTR(name.as_ptr())).unwrap_or_default();
        if handle.is_invalid() {
            return true;
        }
        if windows::Win32::Foundation::GetLastError().0 == 183 {
            if let Ok(existing) = FindWindowW(PCWSTR(wide("PagarMsg").as_ptr()), None) {
                let _ = PostMessageW(Some(existing), WM_TRAY, WPARAM(0), LPARAM(WM_LBUTTONDBLCLK as isize));
                let _ = ShowWindow_existing(existing);
            }
            let _ = handle;
            return false;
        }
        std::mem::forget(handle);
        true
    }
}

fn ShowWindow_existing(hwnd: HWND) {
    unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(hwnd, SW_SHOW); }
}

fn relocate_into_install_dir() -> bool {
    let Ok(current) = std::env::current_exe() else { return false };
    let dest = install_dir().join("pagar.exe");
    if paths_equal(&current, &dest) {
        return false;
    }
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if std::fs::copy(&current, &dest).is_err() {
        return false;
    }
    set_autostart(&dest, true);
    create_start_menu_shortcut(&dest);
    let _ = std::process::Command::new(&dest).spawn();
    true
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    let na = std::fs::canonicalize(a).unwrap_or_else(|_| a.to_path_buf());
    let nb = std::fs::canonicalize(b).unwrap_or_else(|_| b.to_path_buf());
    na == nb
}

pub fn uninstall_and_exit() -> ! {
    set_autostart(Path::new(""), false);
    set_desktop_icons_hidden(false);
    if let Ok(text) = std::fs::read_to_string(config_path()) {
        if let Ok(state) = serde_json::from_str::<crate::model::AppState>(&text) {
            if !state.original_wallpaper.is_empty() {
                shell::set_wallpaper(&state.original_wallpaper);
            }
        }
    }
    let shortcut = std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default())
        .join(r"Microsoft\Windows\Start Menu\Programs\Pagar.lnk");
    let _ = std::fs::remove_file(shortcut);
    let _ = std::fs::remove_file(config_path());
    let dir = install_dir();
    let cmd = format!(
        "timeout /t 2 /nobreak >nul & rmdir /s /q \"{}\"",
        dir.display()
    );
    let _ = std::process::Command::new("cmd").args(["/C", &cmd]).spawn();
    std::process::exit(0);
}

fn _keep() {
    let _ = GetCurrentProcessId;
    let _ = (NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, Shell_NotifyIconW);
    let _ = (WM_PEEK, DefWindowProcW, UnhookWindowsHookEx, HHOOK::default());
}
