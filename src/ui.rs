use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen, CreateRectRgn, CreateRoundRectRgn,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, FillRect, GetDC, GetPixel, GetTextExtentPoint32W,
    InvalidateRect, LineTo, MoveToEx, ReleaseDC, SelectObject, SetBkMode, SetTextColor, SetWindowRgn,
    BeginPaint, EndPaint, AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DIB_RGB_COLORS,
    DEFAULT_PITCH, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE,
    DT_VCENTER, DT_WORDBREAK, FW_NORMAL, FW_SEMIBOLD, HDC, HFONT, ANTIALIASED_QUALITY, OUT_DEFAULT_PRECIS, PS_SOLID,
    TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_DELETE,
    VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::Shell::{
    IFileOpenDialog, SHGetFileInfoW, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
    FOS_PICKFOLDERS, FileOpenDialog, SIGDN_FILESYSPATH, HDROP,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetAncestor, GetClassNameW, GetClientRect, GetCursorPos, GetMessageW,
    GetParent, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, LoadCursorW,
    MessageBoxW, PostMessageW, PostQuitMessage, SendMessageW, SetForegroundWindow,
    SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow, TrackPopupMenu,
    UpdateLayeredWindow, ULW_ALPHA,
    RegisterClassExW, TranslateMessage, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL, GA_ROOT,
    GWLP_USERDATA, HICON, HMENU, IDC_ARROW, IDC_HAND, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE,
    IDC_SIZEWE, LWA_ALPHA, LWA_COLORKEY, MB_ICONINFORMATION, MB_OK, MB_OKCANCEL, MB_YESNO, MF_CHECKED,
    MF_SEPARATOR, MF_STRING, MSG, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE,
    SW_SHOW, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_CHAR, WM_CLOSE, WM_COMMAND,
    WM_DESTROY, WM_DPICHANGED, WM_DROPFILES, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONUP,
    WM_SETCURSOR, WM_SIZE, WM_WINDOWPOSCHANGING, WNDCLASSEXW, WINDOWPOS, WINDOW_STYLE, WS_BORDER,
    WS_CAPTION, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    WS_SYSMENU, WS_VISIBLE, MESSAGEBOX_STYLE, DI_NORMAL, DrawIconEx,
};

use crate::model::{collect_desktop, desktop_entries, norm, save_state, AppState, Fence, LooseIcon, Tab, ViewMode};
use crate::shell::{
    display_name, dropped_paths, ext_label, file_icon, desktop_icon, file_type_name, label_for, open_path, reveal_path,
};
use crate::wide::{from_wide, wide};

pub const WM_TRAY: u32 = 0x8001;
pub const WM_PEEK: u32 = 0x8002;
pub const WM_HIDE_TOGGLE: u32 = 0x8003;
pub const WM_DESKTOP_DBL: u32 = 0x8004;
pub const WM_DRAW_DOWN: u32 = 0x8010;
pub const WM_DRAW_MOVE: u32 = 0x8011;
pub const WM_DRAW_UP: u32 = 0x8012;
pub const WM_OFFER_NO: u32 = 0x8013;
pub const WM_CARRY: u32 = 0x8014;

const LOOSE_ICON: i32 = 48;
const LOOSE_W: i32 = 96;
const LOOSE_H: i32 = 132;

pub static DRAW_ARMED: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub static DRAW_X0: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub static DRAW_Y0: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub static DRAW_X1: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub static DRAW_Y1: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub static DRAW_POSTED: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub static DRAW_SWIPE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub static DRAW_WATCH: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static DRAW_REJECT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static CARRY_INDEX: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static CARRY_CUT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static REPARK: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static CARRY_DIR: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static CARRY_X: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static CARRY_Y: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static CARRY_PATH: Mutex<Option<(String, String)>> = Mutex::new(None);
pub const WM_COLLECT: u32 = 0x8005;

const CMD_OPEN: usize = 101;
const CMD_REVEAL: usize = 102;
const CMD_REMOVE: usize = 103;
const CMD_ADD: usize = 104;
const CMD_PORTAL: usize = 105;
const CMD_NEW_TAB: usize = 106;
const CMD_RENAME: usize = 107;
const CMD_VIEW: usize = 108;
const CMD_ROLL: usize = 109;
const CMD_COLOR: usize = 110;
const CMD_DELETE: usize = 111;
const CMD_ALPHA: usize = 112;

const COLORS: [u32; 6] = [0x171717, 0x1B2838, 0x1E2A22, 0x2C241C, 0x2A1E2A, 0x1A2330];

pub struct Drag {
    pub id: u64,
    pub kind: DragKind,
    pub ox: i32,
    pub oy: i32,
    pub rect: RECT,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DragKind {
    Move,
    Resize(u8),
    /// Press on the title bar. Becomes a move after the pointer travels, otherwise a click.
    Pending(Option<usize>),
    /// Press on an icon inside a group. A sideways drag carries it to another desktop.
    Item(usize),
}

#[derive(Clone)]
pub struct Layout {
    pub header: i32,
    pub tabs: Vec<RECT>,
    pub add: RECT,
    pub chevron: RECT,
    pub search: RECT,
    pub items: Vec<RECT>,
    pub content_top: i32,
}

unsafe impl Send for App {}
unsafe impl Sync for App {}

pub struct App {
    pub state: AppState,
    pub hwnds: HashMap<u64, HWND>,
    pub msg: HWND,
    pub large: HashMap<String, HICON>,
    pub small: HashMap<String, HICON>,
    pub parent: HWND,
    pub visible: bool,
    pub peek: bool,
    pub hover: Option<(u64, usize)>,
    pub drag: Option<Drag>,
    pub search_focus: Option<u64>,
    pub hinst: HINSTANCE,
    pub layout: HashMap<u64, Layout>,
    pub font: HFONT,
    pub font_bold: HFONT,
    pub welcomed: bool,
    pub loose: Vec<(HWND, i32, i32, String, String)>,
}

pub static APP: Mutex<Option<App>> = Mutex::new(None);

struct Row {
    path: PathBuf,
    name: String,
    dir: bool,
    modified: String,
    kind: String,
}

pub fn message_box(text: &str, title: &str, flags: MESSAGEBOX_STYLE) -> i32 {
    let t = wide(text);
    let h = wide(title);
    unsafe { MessageBoxW(None, PCWSTR(t.as_ptr()), PCWSTR(h.as_ptr()), flags).0 }
}

fn rgb(c: u32) -> COLORREF {
    let r = c & 0xff;
    let g = (c >> 8) & 0xff;
    let b = (c >> 16) & 0xff;
    COLORREF(r | (g << 8) | (b << 16))
}

fn mix(color: u32, toward: u32, amount: u32) -> u32 {
    let ch = |s: u32, t: u32| s + ((t as i32 - s as i32) * amount as i32 / 100) as u32;
    let r = ch(color & 255, toward & 255);
    let g = ch((color >> 8) & 255, (toward >> 8) & 255);
    let b = ch((color >> 16) & 255, (toward >> 16) & 255);
    r | (g << 8) | (b << 16)
}

pub fn register_classes(hinst: HINSTANCE) {
    unsafe {
        let class = Box::leak(Box::new(wide("PagarFence")));
        let msg = Box::leak(Box::new(wide("PagarMsg")));
        let prompt = Box::leak(Box::new(wide("PagarPrompt")));
        let mut wc: WNDCLASSEXW = std::mem::zeroed();
        wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc.style = CS_DBLCLKS;
        wc.lpfnWndProc = Some(fence_proc);
        wc.hInstance = hinst;
        wc.hCursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        wc.hIcon = load_app_icon(hinst);
        wc.lpszClassName = PCWSTR(class.as_ptr());
        let _ = RegisterClassExW(&wc);
        wc.lpfnWndProc = Some(msg_proc);
        wc.lpszClassName = PCWSTR(msg.as_ptr());
        wc.style = Default::default();
        let _ = RegisterClassExW(&wc);
        wc.lpfnWndProc = Some(prompt_proc);
        wc.lpszClassName = PCWSTR(prompt.as_ptr());
        wc.hbrBackground = windows::Win32::Graphics::Gdi::GetSysColorBrush(windows::Win32::Graphics::Gdi::COLOR_WINDOW);
        let _ = RegisterClassExW(&wc);
        let rubber = Box::leak(Box::new(wide("PagarRubber")));
        wc.lpfnWndProc = Some(rubber_proc);
        wc.lpszClassName = PCWSTR(rubber.as_ptr());
        wc.hbrBackground = windows::Win32::Graphics::Gdi::HBRUSH::default();
        wc.style = CS_HREDRAW | CS_VREDRAW;
        let _ = RegisterClassExW(&wc);
        let ask = Box::leak(Box::new(wide("PagarAsk")));
        wc.lpfnWndProc = Some(ask_proc);
        wc.lpszClassName = PCWSTR(ask.as_ptr());
        let _ = RegisterClassExW(&wc);
        let page = Box::leak(Box::new(wide("PagarPage")));
        wc.lpfnWndProc = Some(page_proc);
        wc.lpszClassName = PCWSTR(page.as_ptr());
        let _ = RegisterClassExW(&wc);
        let icon = Box::leak(Box::new(wide("PagarIcon")));
        wc.lpfnWndProc = Some(icon_proc);
        wc.lpszClassName = PCWSTR(icon.as_ptr());
        wc.style = CS_DBLCLKS;
        let _ = RegisterClassExW(&wc);
    }
}

pub fn ensure_font() -> (HFONT, HFONT) {
    unsafe {
        let face = wide("Segoe UI");
        let a = CreateFontW(
            -15, 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY,
            DEFAULT_PITCH.0 as u32, PCWSTR(face.as_ptr()),
        );
        let b = CreateFontW(
            -13, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY,
            DEFAULT_PITCH.0 as u32, PCWSTR(face.as_ptr()),
        );
        (a, b)
    }
}

pub fn create_fence_window(app: &mut App, id: u64) {
    let Some(fence) = app.state.fences.iter().find(|f| f.id == id) else { return };
    let class = wide("PagarFence");
    let title = wide("Pagar");
    let style = WS_POPUP | WS_VISIBLE | WS_CLIPSIBLINGS;
    let ex = WS_EX_TOOLWINDOW;
    let (x, y, w, h) = (fence.x, fence.y, fence.w, fence.h);
    let host = app.parent;
    unsafe {
        let hwnd = CreateWindowExW(
            ex,
            PCWSTR(class.as_ptr()),
            PCWSTR(title.as_ptr()),
            style,
            x,
            y,
            w,
            h,
            None,
            None,
            Some(app.hinst),
            None,
        )
        .unwrap_or_default();
        if hwnd.0.is_null() {
            return;
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, id as isize);
        apply_region(hwnd, w, h);
        attach_to_desktop(hwnd, host, x, y, w, h);
        let _ = windows::Win32::UI::Shell::DragAcceptFiles(hwnd, true);
        if !app.visible {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        app.hwnds.insert(id, hwnd);
    }
}

fn attach_to_desktop(hwnd: HWND, _host: HWND, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        drop_topmost(hwnd);
        let bridge = desktop_bridge();
        let gwl = windows::Win32::UI::WindowsAndMessaging::GWL_STYLE;
        let style = windows::Win32::UI::WindowsAndMessaging::GetWindowLongW(hwnd, gwl);
        if !bridge.0.is_null() {
            let new_style = (style & !(WS_POPUP.0 as i32)) | (WS_CHILD.0 as i32) | (WS_VISIBLE.0 as i32) | (WS_CLIPSIBLINGS.0 as i32);
            let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowLongW(hwnd, gwl, new_style);
            let _ = windows::Win32::UI::WindowsAndMessaging::SetParent(hwnd, Some(bridge));
        } else {
            let _ = windows::Win32::UI::WindowsAndMessaging::SetParent(hwnd, None);
            let new_style = (style & !(WS_CHILD.0 as i32)) | (WS_POPUP.0 as i32) | (WS_VISIBLE.0 as i32);
            let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowLongW(hwnd, gwl, new_style);
        }
        place_screen(hwnd, x, y, w, h, true);
        let _ = ShowWindow(hwnd, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNA);
    }
}

pub fn keep_visible() {
    if REPARK.load(std::sync::atomic::Ordering::Relaxed) > 0 {
        REPARK.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
        park_offpage_icons();
    }
    let snapshot = {
        let guard = APP.lock().unwrap();
        let Some(app) = guard.as_ref() else { return };
        if !app.visible || app.drag.is_some() || app.peek {
            return;
        }
        let host = app.parent;
        let mut windows: Vec<(HWND, i32, i32, i32, i32)> = app
            .state
            .fences
            .iter()
            .filter_map(|f| {
                let hwnd = *app.hwnds.get(&f.id)?;
                let h = if f.collapsed { 42 } else { f.h };
                Some((hwnd, f.x, f.y, f.w, h))
            })
            .collect();
        for (hwnd, x, y, _, _) in &app.loose {
            windows.push((*hwnd, *x, *y, LOOSE_W, LOOSE_H));
        }
        (host, windows)
    };
    let (host, windows) = snapshot;
    for (hwnd, x, y, w, h) in windows {
        unsafe {
            let parent = windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
            let bridge = desktop_bridge();
            let hidden = !windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd).as_bool()
                || windows::Win32::UI::WindowsAndMessaging::IsIconic(hwnd).as_bool();
            let wrong_parent = if bridge.0.is_null() { !parent.0.is_null() } else { parent != bridge };
            if wrong_parent || hidden || window_is_topmost(hwnd) || desktop_covers(hwnd) {
                attach_to_desktop(hwnd, host, x, y, w, h);
            }
        }
    }
    let page = PAGER_PAGE.load(std::sync::atomic::Ordering::Relaxed).max(1) as usize - 1;
    let count = PAGER_COUNT.load(std::sync::atomic::Ordering::Relaxed).max(0) as usize;
    if count > 1 {
        let pager = HWND(PAGER.load(std::sync::atomic::Ordering::Relaxed) as *mut _);
        if !pager.0.is_null()
            && unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(pager)).as_bool() }
            && (window_is_topmost(pager) || desktop_covers(pager))
        {
            show_pager(page, count);
        }
    }
}

fn desktop_covers(hwnd: HWND) -> bool {
    unsafe {
        let mut rc = RECT::default();
        if windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut rc).is_err() {
            return false;
        }
        let pt = POINT {
            x: rc.left + (rc.right - rc.left) / 2,
            y: rc.top + (rc.bottom - rc.top) / 2,
        };
        let hit = windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(pt);
        if hit.0.is_null() || hit == hwnd {
            return false;
        }
        let root = windows::Win32::UI::WindowsAndMessaging::GetAncestor(hit, windows::Win32::UI::WindowsAndMessaging::GA_ROOT);
        let mut buf = [0u16; 64];
        let n = windows::Win32::UI::WindowsAndMessaging::GetClassNameW(root, &mut buf);
        if n <= 0 {
            return false;
        }
        let name = String::from_utf16_lossy(&buf[..n as usize]);
        if is_desktop_name(&name) {
            return true;
        }
        let n = windows::Win32::UI::WindowsAndMessaging::GetClassNameW(hit, &mut buf);
        if n <= 0 {
            return false;
        }
        is_desktop_name(&String::from_utf16_lossy(&buf[..n as usize]))
    }
}

fn drop_topmost(hwnd: HWND) {
    if !window_is_topmost(hwnd) {
        return;
    }
    unsafe {
        let flags = SWP_NOACTIVATE | SWP_NOSIZE | windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE;
        let _ = SetWindowPos(hwnd, Some(windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST), 0, 0, 0, 0, flags);
    }
}

fn desktop_bridge() -> HWND {
    use windows::Win32::Foundation::TRUE;
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowRect};
    unsafe {
        unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
            let slot = &mut *(lparam.0 as *mut (HWND, i32));
            let mut buf = [0u16; 80];
            let n = GetClassNameW(hwnd, &mut buf);
            if n > 0 {
                let name = String::from_utf16_lossy(&buf[..n as usize]);
                if name == "Microsoft.UI.Content.DesktopChildSiteBridge" {
                    let mut rc = RECT::default();
                    let _ = GetWindowRect(hwnd, &mut rc);
                    let area = (rc.right - rc.left).saturating_mul(rc.bottom - rc.top);
                    if area > slot.1 {
                        slot.0 = hwnd;
                        slot.1 = area;
                    }
                }
            }
            TRUE
        }
        let mut slot = (HWND::default(), 0i32);
        let _ = EnumWindows(Some(each), LPARAM(&mut slot as *mut _ as isize));
        slot.0
    }
}

fn window_is_topmost(hwnd: HWND) -> bool {
    unsafe {
        let ex = windows::Win32::UI::WindowsAndMessaging::GetWindowLongW(hwnd, windows::Win32::UI::WindowsAndMessaging::GWL_EXSTYLE);
        ex & (WS_EX_TOPMOST.0 as i32) != 0
    }
}

fn is_desktop_name(name: &str) -> bool {
    matches!(
        name,
        "Progman" | "WorkerW" | "SysListView32" | "SHELLDLL_DefView" | "Microsoft.UI.Content.DesktopChildSiteBridge"
    )
}

fn place_screen(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, show: bool) {
    unsafe {
        let parent = windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
        let (px, py) = if parent.0.is_null() {
            (x, y)
        } else {
            let mut pt = POINT { x, y };
            let _ = windows::Win32::Graphics::Gdi::ScreenToClient(parent, &mut pt);
            (pt.x, pt.y)
        };
        let mut flags = SWP_NOACTIVATE | windows::Win32::UI::WindowsAndMessaging::SWP_NOREDRAW;
        if show {
            flags |= SWP_SHOWWINDOW | windows::Win32::UI::WindowsAndMessaging::SWP_FRAMECHANGED;
        } else {
            flags |= SWP_NOZORDER;
        }
        // HWND_TOP stays under the desktop icon layer. A topmost bump, then
        // dropping topmost, leaves the group above the icons and under other apps.
        let after = if show {
            windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST
        } else {
            windows::Win32::UI::WindowsAndMessaging::HWND_TOP
        };
        let _ = SetWindowPos(hwnd, Some(after), px, py, w, h, flags);
        if show {
            let _ = SetWindowPos(
                hwnd,
                Some(windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE | windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE,
            );
        }
    }
}

fn keep_on_desktop(hwnd: HWND, lparam: LPARAM) {
    let Ok(guard) = APP.try_lock() else { return };
    let keep = guard.as_ref().map(|a| a.visible).unwrap_or(true);
    let saved = guard.as_ref().and_then(|a| {
        let id = fence_id(hwnd);
        a.state.fences.iter().find(|f| f.id == id).map(|f| (f.x, f.y))
    });
    drop(guard);
    if !keep {
        return;
    }
    unsafe {
        let pos = &mut *(lparam.0 as *mut WINDOWPOS);
        let flags = pos.flags.0;
        let hide_bit = windows::Win32::UI::WindowsAndMessaging::SWP_HIDEWINDOW.0;
        let nomove = windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE.0;
        let parked = pos.x <= -30000 || pos.y <= -30000;
        if flags & hide_bit != 0 || parked {
            pos.flags = windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS(flags & !hide_bit);
            if parked {
                if let Some((x, y)) = saved {
                    pos.x = x;
                    pos.y = y;
                    pos.flags = windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS(pos.flags.0 & !nomove);
                }
            }
        }
    }
}

fn screen_origin() -> POINT {
    let mut pt = POINT::default();
    unsafe { let _ = GetCursorPos(&mut pt); }
    pt
}

fn apply_region(hwnd: HWND, w: i32, h: i32) {
    unsafe {
        let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, 18, 18);
        let _ = SetWindowRgn(hwnd, Some(rgn), true);
    }
}

pub fn sync_all(app: &mut App) {
    let ids: Vec<u64> = app.state.fences.iter().map(|f| f.id).collect();
    for id in ids {
        if !app.hwnds.contains_key(&id) {
            create_fence_window(app, id);
        }
    }
}

fn fence_id(hwnd: HWND) -> u64 {
    unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as u64 }
}

fn rows(tab: &Tab) -> Vec<Row> {
    let mut paths: Vec<PathBuf> = if let Some(folder) = &tab.portal {
        match std::fs::read_dir(folder) {
            Ok(rd) => rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .map(|n| !n.to_string_lossy().starts_with('.'))
                        .unwrap_or(false)
                })
                .take(400)
                .collect(),
            Err(_) => Vec::new(),
        }
    } else {
        tab.items.iter().map(PathBuf::from).collect()
    };
    if !tab.query.is_empty() {
        let q = tab.query.to_lowercase();
        paths.retain(|p| {
            label_for(p).to_lowercase().contains(&q)
                || p.to_string_lossy().to_lowercase().contains(&q)
        });
    }
    paths.sort_by(|a, b| {
        b.is_dir()
            .cmp(&a.is_dir())
            .then_with(|| label_for(a).to_lowercase().cmp(&label_for(b).to_lowercase()))
    });
    let detailed = tab.view == ViewMode::List || tab.portal.is_some();
    paths
        .into_iter()
        .map(|p| Row {
            name: label_for(&p),
            dir: p.is_dir(),
            modified: if detailed { modified_stamp(&p) } else { String::new() },
            kind: if !detailed {
                String::new()
            } else if tab.portal.is_some() {
                file_type_name(&p.to_string_lossy())
            } else {
                ext_label(&p)
            },
            path: p,
        })
        .collect()
}

fn modified_stamp(path: &Path) -> String {
    use windows::Win32::System::Time::GetTimeZoneInformation;
    let Ok(meta) = std::fs::metadata(path) else { return String::new() };
    let Ok(modified) = meta.modified() else { return String::new() };
    let secs = modified
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let bias = unsafe {
        let mut info = std::mem::zeroed();
        let _ = GetTimeZoneInformation(&mut info);
        info.Bias as i64
    };
    let local = secs - bias * 60;
    if local < 0 {
        return String::new();
    }
    let days = local.div_euclid(86400);
    let rem = local.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}")
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m as u32, d as u32)
}

unsafe extern "system" fn fence_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_WINDOWPOSCHANGING => {
            keep_on_desktop(hwnd, lparam);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        0x0112 => {
            // WM_SYSCOMMAND. Refuse minimize from Show desktop.
            if wparam.0 & 0xFFF0 == 0xF020 {
                let keep = APP.try_lock().ok().and_then(|g| g.as_ref().map(|a| a.visible)).unwrap_or(true);
                if keep {
                    return LRESULT(0);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_SIZE => {
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            apply_region(hwnd, rc.right, rc.bottom);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            on_down(hwnd, lparam_point(lparam), false);
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            on_down(hwnd, lparam_point(lparam), true);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            on_up(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            on_move(hwnd, lparam_point(lparam));
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let mut app = APP.lock().unwrap();
            if let Some(app) = app.as_mut() {
                let id = fence_id(hwnd);
                if app.hover.map(|h| h.0) == Some(id) {
                    app.hover = None;
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            let mut app = APP.lock().unwrap();
            if let Some(app) = app.as_mut() {
                let id = fence_id(hwnd);
                if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
                    f.scroll = (f.scroll - delta / 2).max(0);
                }
            }
            drop(app);
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            on_right_click(hwnd, lparam_point(lparam));
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if set_cursor(hwnd) {
                LRESULT(1)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_DROPFILES => {
            let paths = dropped_paths(HDROP(wparam.0 as *mut _));
            add_paths(hwnd, paths);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            on_key(hwnd, wparam.0 as u16);
            LRESULT(0)
        }
        WM_CHAR => {
            on_char(hwnd, wparam.0 as u16);
            LRESULT(0)
        }
        WM_COMMAND => {
            run_command(hwnd, wparam.0 & 0xffff);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn lparam_point(lparam: LPARAM) -> POINT {
    POINT {
        x: (lparam.0 as i16) as i32,
        y: ((lparam.0 >> 16) as i16) as i32,
    }
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let mem = CreateCompatibleDC(Some(hdc));
        let bmp = CreateCompatibleBitmap(hdc, rc.right.max(1), rc.bottom.max(1));
        let old = SelectObject(mem, bmp.into());
        {
            let mut app = APP.lock().unwrap();
            if let Some(app) = app.as_mut() {
                draw_fence(app, hwnd, mem, rc);
            }
        }
        let _ = windows::Win32::Graphics::Gdi::BitBlt(hdc, 0, 0, rc.right, rc.bottom, Some(mem), 0, 0, windows::Win32::Graphics::Gdi::SRCCOPY);
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        let _ = EndPaint(hwnd, &ps);
    }
}

fn draw_fence(app: &mut App, hwnd: HWND, hdc: HDC, rc: RECT) {
    let id = fence_id(hwnd);
    let Some(fence) = app.state.fences.iter().find(|f| f.id == id).cloned() else { return };
    let privacy = app.state.privacy;
    let hover_item = app.hover.filter(|h| h.0 == id).map(|h| h.1);
    unsafe {
        let brush = CreateSolidBrush(rgb(fence.color));
        FillRect(hdc, &rc, brush);
        let _ = DeleteObject(brush.into());
        let header_brush = CreateSolidBrush(rgb(mix(fence.color, 0xFFFFFF, 8)));
        let mut header = RECT { left: 0, top: 0, right: rc.right, bottom: 42 };
        FillRect(hdc, &header, header_brush);
        let _ = DeleteObject(header_brush.into());
        let pen = CreatePen(PS_SOLID, 1, rgb(mix(fence.color, 0xFFFFFF, 18)));
        let old_pen = SelectObject(hdc, pen.into());
        let _ = MoveToEx(hdc, 10, 41, None);
        let _ = LineTo(hdc, rc.right - 10, 41);
        SelectObject(hdc, old_pen);
        let _ = DeleteObject(pen.into());
    }
    let mut layout = Layout {
        header: 42,
        tabs: Vec::new(),
        add: RECT::default(),
        chevron: RECT::default(),
        search: RECT::default(),
        items: Vec::new(),
        content_top: 50,
    };
    let font_bold = app.font_bold;
    let font = app.font;
    unsafe {
        SetBkMode(hdc, TRANSPARENT);
        SelectObject(hdc, font_bold.into());
        SetTextColor(hdc, rgb(0xF2F2F2));
    }
    let mut x = 14;
    let active = fence.active_tab.min(fence.tabs.len().saturating_sub(1));
    for (i, tab) in fence.tabs.iter().enumerate() {
        let label = wide(&tab.title);
        let mut size = windows::Win32::Foundation::SIZE::default();
        unsafe {
            let _ = GetTextExtentPoint32W(hdc, &label[..label.len().saturating_sub(1)], &mut size);
        }
        let tw = (size.cx + 18).clamp(36, 140);
        let rect = RECT { left: x, top: 8, right: x + tw, bottom: 34 };
        if i == active {
            unsafe {
                let b = CreateSolidBrush(rgb(mix(fence.color, 0xFFFFFF, 16)));
                FillRect(hdc, &rect, b);
                let _ = DeleteObject(b.into());
            }
        }
        let mut tr = rect;
        unsafe {
            if i == active {
                SetTextColor(hdc, rgb(0xFFFFFF));
            } else {
                SetTextColor(hdc, rgb(0xC6C6C6));
            }
            let mut buf = label.clone();
            let _ = DrawTextW(hdc, &mut buf, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        }
        layout.tabs.push(rect);
        x += tw + 4;
    }
    let add = RECT { left: x, top: 8, right: x + 26, bottom: 34 };
    unsafe {
        SetTextColor(hdc, rgb(0xD0D0D0));
        let mut buf = wide("+");
        let mut r = add;
        let _ = DrawTextW(hdc, &mut buf, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }
    layout.add = add;
    let chev = RECT { left: rc.right - 32, top: 8, right: rc.right - 8, bottom: 34 };
    unsafe {
        let mut buf = wide(if fence.collapsed { "▾" } else { "▴" });
        let mut r = chev;
        let _ = DrawTextW(hdc, &mut buf, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }
    layout.chevron = chev;
    if fence.collapsed {
        app.layout.insert(id, layout);
        return;
    }
    let tab = fence.tabs.get(active).cloned();
    let Some(tab) = tab else {
        app.layout.insert(id, layout);
        return;
    };
    let mut top = 50;
    if tab.view == ViewMode::List || tab.portal.is_some() {
        let search = RECT { left: 12, top: 50, right: rc.right - 12, bottom: 76 };
        unsafe {
            let b = CreateSolidBrush(rgb(mix(fence.color, 0x000000, 25)));
            FillRect(hdc, &search, b);
            let _ = DeleteObject(b.into());
            SelectObject(hdc, font.into());
            let shown = if tab.query.is_empty() { "Search".to_string() } else { tab.query.clone() };
            SetTextColor(hdc, rgb(if tab.query.is_empty() { 0x8E8E8E } else { 0xFFFFFF }));
            let mut buf = wide(&format!("  {shown}"));
            let mut r = search;
            let _ = DrawTextW(hdc, &mut buf, &mut r, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
        }
        layout.search = search;
        top = 86;
        unsafe {
            SelectObject(hdc, font.into());
            SetTextColor(hdc, rgb(0x9A9A9A));
            let mut name_r = RECT { left: 40, top, right: rc.right - 200, bottom: top + 22 };
            let mut date_r = RECT { left: rc.right - 196, top, right: rc.right - 78, bottom: top + 22 };
            let mut type_r = RECT { left: rc.right - 76, top, right: rc.right - 10, bottom: top + 22 };
            let mut a = wide("Name");
            let mut b = wide("Date modified");
            let mut c = wide("Type");
            let _ = DrawTextW(hdc, &mut a, &mut name_r, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            let _ = DrawTextW(hdc, &mut b, &mut date_r, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            let _ = DrawTextW(hdc, &mut c, &mut type_r, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        }
        top += 24;
    }
    layout.content_top = top;
    let list = rows(&tab);
    let scroll = fence.scroll;
    if tab.view == ViewMode::Icons && tab.portal.is_none() {
        let cell_w = 86;
        let cell_h = 78;
        let cols = ((rc.right - 16) / cell_w).max(1);
        unsafe { SelectObject(hdc, font.into()); }
        for (i, row) in list.iter().enumerate() {
            let col = (i as i32) % cols;
            let r = (i as i32) / cols;
            let left = 10 + col * cell_w;
            let top_i = top + r * cell_h - scroll;
            let rect = RECT { left, top: top_i, right: left + cell_w - 6, bottom: top_i + cell_h - 4 };
            layout.items.push(rect);
            if rect.bottom < top - 4 || rect.top > rc.bottom {
                continue;
            }
            if fence.selected == Some(i) || hover_item == Some(i) {
                unsafe {
                    let b = CreateSolidBrush(rgb(mix(fence.color, 0x4DA3FF, if fence.selected == Some(i) { 28 } else { 14 })));
                    FillRect(hdc, &rect, b);
                    let _ = DeleteObject(b.into());
                }
            }
            let icon = icon_for(app, &row.path, true);
            if let Some(icon) = icon {
                unsafe {
                    let _ = DrawIconEx(hdc, rect.left + (rect.right - rect.left) / 2 - 16, rect.top + 6, icon, 32, 32, 0, None, DI_NORMAL);
                }
            }
            if !privacy {
                unsafe {
                    SetTextColor(hdc, rgb(0xF0F0F0));
                    let mut lr = RECT { left: rect.left + 2, top: rect.top + 40, right: rect.right - 2, bottom: rect.bottom - 2 };
                    let mut buf = wide(&row.name);
                    let _ = DrawTextW(hdc, &mut buf, &mut lr, DT_CENTER | DT_WORDBREAK | DT_NOPREFIX | DT_END_ELLIPSIS);
                }
            }
        }
    } else {
        let row_h = 28;
        unsafe { SelectObject(hdc, font.into()); }
        for (i, row) in list.iter().enumerate() {
            let top_i = top + i as i32 * row_h - scroll;
            let rect = RECT { left: 8, top: top_i, right: rc.right - 8, bottom: top_i + row_h };
            layout.items.push(rect);
            if rect.bottom < top || rect.top > rc.bottom {
                continue;
            }
            if fence.selected == Some(i) || hover_item == Some(i) {
                unsafe {
                    let b = CreateSolidBrush(rgb(mix(fence.color, 0xFFFFFF, 10)));
                    FillRect(hdc, &rect, b);
                    let _ = DeleteObject(b.into());
                }
            }
            let icon = icon_for(app, &row.path, false);
            if let Some(icon) = icon {
                unsafe {
                    let _ = DrawIconEx(hdc, rect.left + 4, rect.top + 6, icon, 16, 16, 0, None, DI_NORMAL);
                }
            }
            if !privacy {
                unsafe {
                    SetTextColor(hdc, rgb(0xF4F4F4));
                    let mut name_r = RECT { left: rect.left + 28, top: rect.top, right: rc.right - 200, bottom: rect.bottom };
                    let mut date_r = RECT { left: rc.right - 196, top: rect.top, right: rc.right - 78, bottom: rect.bottom };
                    let mut type_r = RECT { left: rc.right - 76, top: rect.top, right: rc.right - 12, bottom: rect.bottom };
                    let mut a = wide(&row.name);
                    let mut b = wide(&row.modified);
                    let mut c = wide(&row.kind);
                    let _ = DrawTextW(hdc, &mut a, &mut name_r, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
                    SetTextColor(hdc, rgb(0xB5B5B5));
                    let _ = DrawTextW(hdc, &mut b, &mut date_r, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
                    let _ = DrawTextW(hdc, &mut c, &mut type_r, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
                }
            }
        }
    }
    app.layout.insert(id, layout);
}

fn icon_for(app: &mut App, path: &Path, large: bool) -> Option<HICON> {
    let key = path.to_string_lossy().to_string();
    let map = if large { &mut app.large } else { &mut app.small };
    if let Some(icon) = map.get(&key) {
        return Some(*icon);
    }
    let icon = file_icon(&key, large)?;
    if map.len() > 400 {
        let drop_keys: Vec<String> = map.keys().take(80).cloned().collect();
        for k in drop_keys {
            if let Some(old) = map.remove(&k) {
                unsafe { let _ = DestroyIcon(old); }
            }
        }
    }
    map.insert(key, icon);
    Some(icon)
}

fn pt_in(r: &RECT, p: POINT) -> bool {
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
}

fn resize_edges(p: POINT, w: i32, h: i32) -> u8 {
    let m = 7;
    let mut e = 0u8;
    if p.x <= m {
        e |= 1;
    }
    if p.y <= m {
        e |= 2;
    }
    if p.x >= w - m {
        e |= 4;
    }
    if p.y >= h - m {
        e |= 8;
    }
    e
}

fn on_down(hwnd: HWND, p: POINT, dbl: bool) {
    enum After {
        Stay,
        Add,
        Rename,
        Open(String),
    }
    let after = (|| {
    let mut guard = APP.lock().unwrap();
    let Some(app) = guard.as_mut() else { return After::Stay };
    let id = fence_id(hwnd);
    let mut rc = RECT::default();
    unsafe { let _ = GetClientRect(hwnd, &mut rc); }
    let edges = if dbl { 0 } else { resize_edges(p, rc.right, rc.bottom) };
    let layout = app.layout.get(&id).cloned();
    if edges != 0 {
        if let Some(f) = app.state.fences.iter().find(|f| f.id == id) {
            let cursor = screen_origin();
            app.drag = Some(Drag {
                id,
                kind: DragKind::Resize(edges),
                ox: cursor.x,
                oy: cursor.y,
                rect: RECT { left: f.x, top: f.y, right: f.x + f.w, bottom: f.y + f.h },
            });
            unsafe { let _ = SetCapture(hwnd); }
        }
        return After::Stay;
    }
    let Some(layout) = layout else { return After::Stay };
    if pt_in(&layout.chevron, p) {
        if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
            f.collapsed = !f.collapsed;
            let h = if f.collapsed { 42 } else { f.h.max(160) };
            if !f.collapsed && f.h < 160 {
                f.h = 220;
            }
            let (x, y, w) = (f.x, f.y, f.w);
            let collapsed_h = if f.collapsed { 42 } else { f.h };
            drop(h);
            unsafe {
                place_screen(hwnd, x, y, w, collapsed_h, true);
            }
            save_state(&app.state);
        }
        unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
        return After::Stay;
    }
    if pt_in(&layout.add, p) {
        return After::Add;
    }
    for (i, rect) in layout.tabs.iter().enumerate() {
        if pt_in(rect, p) {
            if dbl {
                if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
                    f.active_tab = i;
                    f.selected = None;
                    f.scroll = 0;
                    save_state(&app.state);
                }
                return After::Rename;
            }
            if let Some(f) = app.state.fences.iter().find(|f| f.id == id) {
                let cursor = screen_origin();
                app.drag = Some(Drag {
                    id,
                    kind: DragKind::Pending(Some(i)),
                    ox: cursor.x,
                    oy: cursor.y,
                    rect: RECT { left: f.x, top: f.y, right: f.x + f.w, bottom: f.y + f.h },
                });
                unsafe { let _ = SetCapture(hwnd); }
            }
            return After::Stay;
        }
    }
    if layout.search.right > layout.search.left && pt_in(&layout.search, p) {
        app.search_focus = Some(id);
        unsafe {
            let _ = SetCapture(hwnd);
            let _ = ReleaseCapture();
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(hwnd));
        }
        unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
        return After::Stay;
    }
    if p.y < layout.header {
        if dbl {
            if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
                f.collapsed = !f.collapsed;
                let h = if f.collapsed { 42 } else { f.h.max(180) };
                let (x, y, w) = (f.x, f.y, f.w);
                save_state(&app.state);
                place_screen(hwnd, x, y, w, h, true);
            }
            return After::Stay;
        }
        if let Some(f) = app.state.fences.iter().find(|f| f.id == id) {
            let cursor = screen_origin();
            app.drag = Some(Drag {
                id,
                kind: DragKind::Pending(None),
                ox: cursor.x,
                oy: cursor.y,
                rect: RECT { left: f.x, top: f.y, right: f.x + f.w, bottom: f.y + f.h },
            });
            unsafe { let _ = SetCapture(hwnd); }
        }
        return After::Stay;
    }
    let hit = layout.items.iter().position(|r| pt_in(r, p));
    if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
        f.selected = hit;
        if !dbl {
            if let Some(i) = hit {
                let cursor = screen_origin();
                app.drag = Some(Drag {
                    id,
                    kind: DragKind::Item(i),
                    ox: cursor.x,
                    oy: cursor.y,
                    rect: RECT { left: f.x, top: f.y, right: f.x + f.w, bottom: f.y + f.h },
                });
                unsafe { let _ = SetCapture(hwnd); }
            }
        }
        if dbl {
            if let Some(i) = hit {
                let tab_index = f.active_tab;
                let tab = f.tabs.get(tab_index).cloned();
                if let Some(tab) = tab {
                    if let Some(row) = rows(&tab).get(i) {
                        return After::Open(row.path.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    app.search_focus = None;
    unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
    After::Stay
    })();
    match after {
        After::Add => add_tab(hwnd),
        After::Rename => rename_tab(hwnd),
        After::Open(path) => open_path(&path),
        After::Stay => {}
    }
}

fn on_move(hwnd: HWND, _p: POINT) {
    {
        let mut app = APP.lock().unwrap();
        let Some(app) = app.as_mut() else { return };
        let id = fence_id(hwnd);
        if let Some(drag) = app.drag.as_ref() {
            if drag.id == id {
                let kind = drag.kind;
                let (ox, oy) = (drag.ox, drag.oy);
                let rect = drag.rect;
                let cursor = screen_origin();
                let dx = cursor.x - ox;
                let dy = cursor.y - oy;
                let kind = match kind {
                    DragKind::Item(_) => {
                        if is_icon_carry(dx, dy) {
                            show_carry_banner(carry_direction_for(app.state.page as i32, dx));
                        } else if DRAW_SWIPE.swap(0, std::sync::atomic::Ordering::Relaxed) != 0 {
                            hide_rubber();
                        }
                        return;
                    }
                    DragKind::Pending(_) if dx.abs() < 4 && dy.abs() < 4 => return,
                    DragKind::Pending(_) => {
                        if let Some(drag) = app.drag.as_mut() {
                            drag.kind = DragKind::Move;
                        }
                        DragKind::Move
                    }
                    DragKind::Move => DragKind::Move,
                    DragKind::Resize(edges) => DragKind::Resize(edges),
                };
                if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
                    match kind {
                        DragKind::Pending(_) | DragKind::Item(_) => return,
                        DragKind::Move => {
                            f.x = rect.left + dx;
                            f.y = rect.top + dy;
                            let (x, y, w, h) = (f.x, f.y, f.w, f.h);
                            place_screen(hwnd, x, y, w, h, false);
                        }
                        DragKind::Resize(edges) => {
                            let mut x = rect.left;
                            let mut y = rect.top;
                            let mut w = rect.right - rect.left;
                            let mut h = rect.bottom - rect.top;
                            if edges & 1 != 0 {
                                x += dx;
                                w -= dx;
                            }
                            if edges & 2 != 0 {
                                y += dy;
                                h -= dy;
                            }
                            if edges & 4 != 0 {
                                w = rect.right - rect.left + dx;
                            }
                            if edges & 8 != 0 {
                                h = rect.bottom - rect.top + dy;
                            }
                            w = w.max(220);
                            h = h.max(if f.collapsed { 42 } else { 120 });
                            f.x = x;
                            f.y = y;
                            f.w = w;
                            f.h = h;
                            place_screen(hwnd, x, y, w, h, false);
                            unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
                        }
                    }
                }
                return;
            }
        }
    }
}

fn on_up(hwnd: HWND) {
    let carry = {
        let mut app = APP.lock().unwrap();
        let Some(app) = app.as_mut() else { return };
        let Some(drag) = app.drag.take() else { return };
        if drag.id != fence_id(hwnd) {
            return;
        }
        let carry = if let DragKind::Pending(Some(tab)) = drag.kind {
            if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == drag.id) {
                f.active_tab = tab;
                f.selected = None;
                f.scroll = 0;
            }
            app.search_focus = None;
            save_state(&app.state);
            None
        } else if let DragKind::Item(index) = drag.kind {
            let cursor = screen_origin();
            let dx = cursor.x - drag.ox;
            let dy = cursor.y - drag.oy;
            let _swipe = DRAW_SWIPE.swap(0, std::sync::atomic::Ordering::Relaxed);
            hide_rubber();
            if is_icon_carry(dx, dy) {
                let dir = carry_direction_for(app.state.page as i32, dx);
                pull_item(app, drag.id, index).map(|(path, label)| {
                    save_state(&app.state);
                    (path, label, cursor.x, cursor.y, dir)
                })
            } else {
                None
            }
        } else {
            if !matches!(drag.kind, DragKind::Pending(None)) {
                save_state(&app.state);
            }
            None
        };
        unsafe { let _ = ReleaseCapture(); }
        unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
        carry
    };
    if let Some((path, label, x, y, dir)) = carry {
        queue_carry(path, label, x, y, dir);
    }
}

fn set_cursor(hwnd: HWND) -> bool {
    let mut p = POINT::default();
    unsafe { let _ = GetCursorPos(&mut p); let _ = windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut p); }
    let mut rc = RECT::default();
    unsafe { let _ = GetClientRect(hwnd, &mut rc); }
    let e = resize_edges(p, rc.right, rc.bottom);
    let id = match e {
        1 | 4 => IDC_SIZEWE,
        2 | 8 => IDC_SIZENS,
        5 | 10 => IDC_SIZENESW,
        6 | 9 => IDC_SIZENWSE,
        _ => return false,
    };
    unsafe {
        let c = LoadCursorW(None, id).unwrap_or_default();
        windows::Win32::UI::WindowsAndMessaging::SetCursor(Some(c));
    }
    true
}

fn on_right_click(hwnd: HWND, p: POINT) {
    let (has_item, list_mode) = {
        let app = APP.lock().unwrap();
        let Some(app) = app.as_ref() else { return };
        let id = fence_id(hwnd);
        let hit = app.layout.get(&id).and_then(|l| l.items.iter().position(|r| pt_in(r, p)));
        if let Some(f) = app.state.fences.iter().find(|f| f.id == id) {
            let list = f.tabs.get(f.active_tab).map(|t| t.view == ViewMode::List || t.portal.is_some()).unwrap_or(false);
            (hit.is_some(), list)
        } else {
            (false, false)
        }
    };
    {
        let mut app = APP.lock().unwrap();
        if let Some(app) = app.as_mut() {
            let id = fence_id(hwnd);
            if let Some(i) = app.layout.get(&id).and_then(|l| l.tabs.iter().position(|r| pt_in(r, p))) {
                if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
                    f.active_tab = i;
                    f.selected = None;
                    f.scroll = 0;
                }
            } else if let Some(hit) = app.layout.get(&id).and_then(|l| l.items.iter().position(|r| pt_in(r, p))) {
                if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
                    f.selected = Some(hit);
                }
            }
        }
    }
    unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
    unsafe {
        let menu = CreatePopupMenu().unwrap_or_default();
        if has_item {
            let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN, PCWSTR(wide("Open").as_ptr()));
            let _ = AppendMenuW(menu, MF_STRING, CMD_REVEAL, PCWSTR(wide("Show in folder").as_ptr()));
            let _ = AppendMenuW(menu, MF_STRING, CMD_REMOVE, PCWSTR(wide("Remove from group").as_ptr()));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        }
        let _ = AppendMenuW(menu, MF_STRING, CMD_ADD, PCWSTR(wide("Add files…").as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, CMD_PORTAL, PCWSTR(wide("Show a folder here…").as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, CMD_NEW_TAB, PCWSTR(wide("New tab").as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, CMD_RENAME, PCWSTR(wide("Rename tab").as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, CMD_VIEW, PCWSTR(wide(if list_mode { "Icon view" } else { "List view" }).as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, CMD_ROLL, PCWSTR(wide("Roll up / down").as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, CMD_COLOR, PCWSTR(wide("Change color").as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, CMD_ALPHA, PCWSTR(wide("Cycle transparency").as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, CMD_DELETE, PCWSTR(wide("Delete group").as_ptr()));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        let cmd = picked.0 as usize;
        if cmd != 0 {
            run_command(hwnd, cmd);
        }
    }
}

fn run_command(hwnd: HWND, cmd: usize) {
    match cmd {
        CMD_OPEN => open_selected(hwnd),
        CMD_REVEAL => reveal_selected(hwnd),
        CMD_REMOVE => remove_selected(hwnd),
        CMD_ADD => add_files_dialog(hwnd),
        CMD_PORTAL => pick_portal(hwnd),
        CMD_NEW_TAB => add_tab(hwnd),
        CMD_RENAME => rename_tab(hwnd),
        CMD_VIEW => toggle_view(hwnd),
        CMD_ROLL => toggle_roll(hwnd),
        CMD_COLOR => cycle_color(hwnd),
        CMD_ALPHA => cycle_alpha(hwnd),
        CMD_DELETE => delete_fence(hwnd),
        _ => {}
    }
}

fn selected_path(hwnd: HWND) -> Option<String> {
    let app = APP.lock().unwrap();
    let app = app.as_ref()?;
    let id = fence_id(hwnd);
    let f = app.state.fences.iter().find(|f| f.id == id)?;
    let i = f.selected?;
    let tab = f.tabs.get(f.active_tab)?;
    rows(tab).get(i).map(|r| r.path.to_string_lossy().to_string())
}

fn open_selected(hwnd: HWND) {
    if let Some(path) = selected_path(hwnd) {
        open_path(&path);
    }
}

fn reveal_selected(hwnd: HWND) {
    if let Some(path) = selected_path(hwnd) {
        reveal_path(&path);
    }
}

fn remove_selected(hwnd: HWND) {
    let path = selected_path(hwnd);
    let mut app = APP.lock().unwrap();
    let Some(app) = app.as_mut() else { return };
    let id = fence_id(hwnd);
    let Some(path) = path else { return };
    if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
        if let Some(tab) = f.tabs.get_mut(f.active_tab) {
            if tab.portal.is_some() {
                return;
            }
            tab.items.retain(|p| crate::model::norm(p) != crate::model::norm(&path));
            f.selected = None;
        }
    }
    save_state(&app.state);
    unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
}

fn add_paths(hwnd: HWND, paths: Vec<PathBuf>) {
    let mut app = APP.lock().unwrap();
    let Some(app) = app.as_mut() else { return };
    let id = fence_id(hwnd);
    if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
        if let Some(tab) = f.tabs.get_mut(f.active_tab) {
            if tab.portal.is_some() {
                tab.portal = None;
                tab.view = ViewMode::Icons;
            }
            for p in paths {
                let s = p.to_string_lossy().to_string();
                if !tab.items.iter().any(|e| crate::model::norm(e) == crate::model::norm(&s)) {
                    tab.items.push(s);
                }
            }
        }
    }
    save_state(&app.state);
    unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
}

fn add_files_dialog(hwnd: HWND) {
    let paths = pick_files(hwnd);
    if !paths.is_empty() {
        add_paths(hwnd, paths);
    }
}

fn pick_files(owner: HWND) -> Vec<PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog = match CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) {
            Ok(d) => d,
            Err(_) => return Vec::new(),
        };
        let _ = dialog.SetOptions(FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM);
        let _ = dialog.SetTitle(PCWSTR(wide("Add files to this group").as_ptr()));
        if dialog.Show(Some(owner)).is_err() {
            return Vec::new();
        }
        let items = match dialog.GetResults() {
            Ok(i) => i,
            Err(_) => return Vec::new(),
        };
        let mut out = Vec::new();
        let count = items.GetCount().unwrap_or(0);
        for i in 0..count {
            if let Ok(item) = items.GetItemAt(i) {
                if let Ok(name) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                    let s = read_pwstr(name);
                    CoTaskMemFree(Some(name.0 as *const _));
                    if !s.is_empty() {
                        out.push(PathBuf::from(s));
                    }
                }
            }
        }
        out
    }
}

fn pick_portal(hwnd: HWND) {
    let folder = pick_folder(hwnd);
    let Some(folder) = folder else { return };
    let mut app = APP.lock().unwrap();
    let Some(app) = app.as_mut() else { return };
    let id = fence_id(hwnd);
    if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
        if let Some(tab) = f.tabs.get_mut(f.active_tab) {
            if tab.title == "New tab" || tab.title == "Other" {
                if let Some(name) = folder.file_name() {
                    tab.title = name.to_string_lossy().to_string();
                }
            }
            tab.portal = Some(folder.to_string_lossy().to_string());
            tab.view = ViewMode::List;
            tab.items.clear();
            f.scroll = 0;
        }
    }
    save_state(&app.state);
    unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
}

fn pick_folder(owner: HWND) -> Option<PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        dialog.SetTitle(PCWSTR(wide("Folder to show on the desktop").as_ptr())).ok()?;
        dialog.Show(Some(owner)).ok()?;
        let item = dialog.GetResult().ok()?;
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = read_pwstr(name);
        CoTaskMemFree(Some(name.0 as *const _));
        if s.is_empty() { None } else { Some(PathBuf::from(s)) }
    }
}

fn read_pwstr(p: PWSTR) -> String {
    unsafe {
        if p.0.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        while *p.0.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p.0, len))
    }
}

fn add_tab(hwnd: HWND) {
    let name = prompt(hwnd, "New tab", "New tab").unwrap_or_else(|| "New tab".into());
    if name.trim().is_empty() {
        return;
    }
    let mut app = APP.lock().unwrap();
    let Some(app) = app.as_mut() else { return };
    let id = fence_id(hwnd);
    if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
        f.tabs.push(Tab::new(name.trim()));
        f.active_tab = f.tabs.len() - 1;
        save_state(&app.state);
    }
    unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
}

fn rename_tab(hwnd: HWND) {
    let current = {
        let app = APP.lock().unwrap();
        let app = app.as_ref();
        let Some(app) = app else { return };
        let id = fence_id(hwnd);
        app.state.fences.iter().find(|f| f.id == id).and_then(|f| f.tabs.get(f.active_tab).map(|t| t.title.clone())).unwrap_or_default()
    };
    let Some(name) = prompt(hwnd, "Rename tab", &current) else { return };
    if name.trim().is_empty() {
        return;
    }
    let mut app = APP.lock().unwrap();
    let Some(app) = app.as_mut() else { return };
    let id = fence_id(hwnd);
    if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
        if let Some(tab) = f.tabs.get_mut(f.active_tab) {
            tab.title = name.trim().to_string();
        }
    }
    save_state(&app.state);
    unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
}

fn toggle_view(hwnd: HWND) {
    let mut app = APP.lock().unwrap();
    let Some(app) = app.as_mut() else { return };
    let id = fence_id(hwnd);
    if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
        if let Some(tab) = f.tabs.get_mut(f.active_tab) {
            tab.view = if tab.view == ViewMode::Icons { ViewMode::List } else { ViewMode::Icons };
        }
        f.scroll = 0;
    }
    save_state(&app.state);
    unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
}

fn toggle_roll(hwnd: HWND) {
    let mut app = APP.lock().unwrap();
    let Some(app) = app.as_mut() else { return };
    let id = fence_id(hwnd);
    if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
        f.collapsed = !f.collapsed;
        let h = if f.collapsed { 42 } else { f.h.max(180) };
        let (x, y, w) = (f.x, f.y, f.w);
        save_state(&app.state);
        place_screen(hwnd, x, y, w, h, true);
    }
}

fn cycle_color(hwnd: HWND) {
    let mut app = APP.lock().unwrap();
    let Some(app) = app.as_mut() else { return };
    let id = fence_id(hwnd);
    if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
        let idx = COLORS.iter().position(|c| *c == f.color).unwrap_or(0);
        f.color = COLORS[(idx + 1) % COLORS.len()];
    }
    save_state(&app.state);
    unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
}

fn cycle_alpha(hwnd: HWND) {
    let mut app = APP.lock().unwrap();
    let Some(app) = app.as_mut() else { return };
    let id = fence_id(hwnd);
    if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
        f.alpha = match f.alpha {
            232 => 200,
            200 => 255,
            _ => 232,
        };
        unsafe { let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), f.alpha, LWA_ALPHA); }
    }
    save_state(&app.state);
}

fn delete_fence(hwnd: HWND) {
    if message_box("Delete this group? Files stay where they are.", "Pagar", MB_OKCANCEL | MB_ICONINFORMATION) != 1 {
        return;
    }
    let mut app = APP.lock().unwrap();
    let Some(app) = app.as_mut() else { return };
    let id = fence_id(hwnd);
    app.state.fences.retain(|f| f.id != id);
    app.hwnds.remove(&id);
    app.layout.remove(&id);
    save_state(&app.state);
    drop(app);
    unsafe { let _ = DestroyWindow(hwnd); }
}

fn on_key(hwnd: HWND, key: u16) {
    if key == VK_RETURN.0 as u16 {
        open_selected(hwnd);
    } else if key == VK_DELETE.0 as u16 {
        let searching = APP.lock().unwrap().as_ref().and_then(|a| a.search_focus);
        if searching != Some(fence_id(hwnd)) {
            remove_selected(hwnd);
        }
    } else if key == VK_ESCAPE.0 as u16 {
        let mut app = APP.lock().unwrap();
        if let Some(app) = app.as_mut() {
            let id = fence_id(hwnd);
            app.search_focus = None;
            if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
                if let Some(tab) = f.tabs.get_mut(f.active_tab) {
                    tab.query.clear();
                }
            }
            save_state(&app.state);
        }
        unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
    } else if key == VK_BACK.0 as u16 {
        edit_query(hwnd, None);
    }
}

fn on_char(hwnd: HWND, ch: u16) {
    if ch < 32 {
        return;
    }
    if let Some(c) = char::from_u32(ch as u32) {
        edit_query(hwnd, Some(c));
    }
}

fn edit_query(hwnd: HWND, ch: Option<char>) {
    let mut app = APP.lock().unwrap();
    let Some(app) = app.as_mut() else { return };
    let id = fence_id(hwnd);
    let focused = app.search_focus == Some(id) || ch.is_some();
    if !focused && ch.is_some() {
        app.search_focus = Some(id);
    }
    if let Some(f) = app.state.fences.iter_mut().find(|f| f.id == id) {
        if let Some(tab) = f.tabs.get_mut(f.active_tab) {
            match ch {
                None => { tab.query.pop(); }
                Some(c) => tab.query.push(c),
            }
            f.scroll = 0;
        }
    }
    save_state(&app.state);
    unsafe { let _ = InvalidateRect(Some(hwnd), None, false); }
}

struct PromptOut {
    text: String,
    done: bool,
    ok: bool,
}

static PROMPT: Mutex<PromptOut> = Mutex::new(PromptOut { text: String::new(), done: false, ok: false });

fn prompt_origin(owner: HWND) -> (i32, i32) {
    let mut rc = RECT::default();
    let ok = unsafe { GetWindowRect(owner, &mut rc).is_ok() };
    if !ok {
        return (80, 80);
    }
    let w = 380;
    let x = rc.left + (rc.right - rc.left - w) / 2;
    let y = rc.top + 52;
    (x.max(8), y.max(8))
}

fn close_prompt(hwnd: HWND, ok: bool) {
    let mut g = PROMPT.lock().unwrap();
    if g.done {
        return;
    }
    if ok {
        let edit = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(hwnd), 1).unwrap_or_default() };
        let mut buf = [0u16; 260];
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(edit, &mut buf); }
        g.text = from_wide(&buf);
        g.ok = true;
    } else {
        g.ok = false;
    }
    g.done = true;
    drop(g);
    unsafe { let _ = DestroyWindow(hwnd); }
}

fn prompt(owner: HWND, title: &str, initial: &str) -> Option<String> {
    unsafe {
        let _ = ReleaseCapture();
        let class_name = wide("PagarPrompt");
        let caption = wide(title);
        let edit_class = wide("EDIT");
        let button_class = wide("BUTTON");
        let initial_w = wide(initial);
        let ok_label = wide("OK");
        let cancel_label = wide("Cancel");
        {
            let mut g = PROMPT.lock().unwrap();
            g.text = initial.to_string();
            g.done = false;
            g.ok = false;
        }
        let (x, y) = prompt_origin(owner);
        let hinst = GetModuleHandleW(None).unwrap_or_default().into();
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(caption.as_ptr()),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            x,
            y,
            380,
            168,
            Some(owner),
            None,
            Some(hinst),
            None,
        ).unwrap_or_default();
        if hwnd.0.is_null() {
            return None;
        }
        let edit = CreateWindowExW(
            Default::default(),
            PCWSTR(edit_class.as_ptr()),
            PCWSTR(initial_w.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            16, 16, 340, 28,
            Some(hwnd),
            Some(HMENU(1isize as *mut _)),
            Some(hinst),
            None,
        ).unwrap_or_default();
        let _ = CreateWindowExW(
            Default::default(),
            PCWSTR(button_class.as_ptr()),
            PCWSTR(ok_label.as_ptr()),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(1),
            200, 64, 70, 28,
            Some(hwnd),
            Some(HMENU(2isize as *mut _)),
            Some(hinst),
            None,
        );
        let _ = CreateWindowExW(
            Default::default(),
            PCWSTR(button_class.as_ptr()),
            PCWSTR(cancel_label.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            278, 64, 80, 28,
            Some(hwnd),
            Some(HMENU(3isize as *mut _)),
            Some(hinst),
            None,
        );
        let _ = SetForegroundWindow(hwnd);
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(edit));
        let _ = SendMessageW(edit, 0x00B1, Some(WPARAM(0)), Some(LPARAM(-1)));
        let _ = InvalidateRect(Some(hwnd), None, false);
        let mut msg = MSG::default();
        while !PROMPT.lock().unwrap().done {
            let r = GetMessageW(&mut msg, None, 0, 0);
            if r.0 < 0 {
                break;
            }
            if r.0 == 0 {
                PostQuitMessage(0);
                break;
            }
            if msg.message == WM_KEYDOWN && (msg.wParam.0 == VK_RETURN.0 as usize || msg.wParam.0 == VK_ESCAPE.0 as usize) {
                close_prompt(hwnd, msg.wParam.0 == VK_RETURN.0 as usize);
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let g = PROMPT.lock().unwrap();
        if g.ok { Some(g.text.clone()) } else { None }
    }
}

unsafe extern "system" fn prompt_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = wparam.0 & 0xffff;
            let note = wparam.0 >> 16;
            if id == 2 && note == 0 {
                close_prompt(hwnd, true);
                return LRESULT(0);
            }
            if id == 3 {
                close_prompt(hwnd, false);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CLOSE => {
            close_prompt(hwnd, false);
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn new_fence(app: &mut App) {
    let mut pt = POINT::default();
    unsafe { let _ = GetCursorPos(&mut pt); }
    let area = crate::shell::work_area();
    let w = 320;
    let h = 220;
    let x = (pt.x - 48).clamp(area.left + 12, (area.right - w - 12).max(area.left + 12));
    let y = (pt.y - 36).clamp(area.top + 12, (area.bottom - h - 12).max(area.top + 12));
    new_fence_at(app, x, y, w, h);
}

pub fn new_fence_at(app: &mut App, x: i32, y: i32, w: i32, h: i32) {
    let id = app.state.next_id;
    app.state.next_id += 1;
    app.state.fences.push(Fence {
        id,
        x,
        y,
        w: w.max(180),
        h: h.max(120),
        collapsed: false,
        alpha: 232,
        color: 0x171717,
        active_tab: 0,
        tabs: vec![Tab::new("New fence")],
        selected: None,
        scroll: 0,
    });
    save_state(&app.state);
    create_fence_window(app, id);
}

static RUBBER: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

fn rubber_hwnd(hinst: HINSTANCE) -> HWND {
    let existing = HWND(RUBBER.load(std::sync::atomic::Ordering::Relaxed) as *mut _);
    if !existing.0.is_null() && unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(existing)).as_bool() } {
        return existing;
    }
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TOPMOST | windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0x08000000),
            PCWSTR(wide("PagarRubber").as_ptr()),
            PCWSTR(wide("Create fence here").as_ptr()),
            WS_POPUP,
            0,
            0,
            10,
            10,
            None,
            None,
            Some(hinst),
            None,
        )
        .unwrap_or_default()
    };
    RUBBER.store(hwnd.0 as isize, std::sync::atomic::Ordering::Relaxed);
    if !hwnd.0.is_null() {
        unsafe { let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 235, LWA_ALPHA); }
    }
    hwnd
}

fn place_rubber(x: i32, y: i32, w: i32, h: i32) {
    let hinst = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default().into() };
    let hwnd = rubber_hwnd(hinst);
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST),
            x,
            y,
            w.max(1),
            h.max(1),
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = InvalidateRect(Some(hwnd), None, true);
    }
}

fn hide_rubber() {
    let hwnd = HWND(RUBBER.load(std::sync::atomic::Ordering::Relaxed) as *mut _);
    if !hwnd.0.is_null() {
        unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
    }
}

pub fn desktop_down(x: i32, y: i32) {
    dismiss_offer();
    CARRY_CUT.store(0, std::sync::atomic::Ordering::Relaxed);
    let index = desktop_icon_index(x, y);
    if index >= 0 {
        CARRY_INDEX.store(index, std::sync::atomic::Ordering::Relaxed);
        DRAW_ARMED.store(0, std::sync::atomic::Ordering::Relaxed);
        DRAW_REJECT.store(0, std::sync::atomic::Ordering::Relaxed);
        remember_carry(index);
        return;
    }
    CARRY_INDEX.store(-1, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut slot) = CARRY_PATH.lock() {
        *slot = None;
    }
    if !empty_desktop_at(x, y) {
        DRAW_ARMED.store(0, std::sync::atomic::Ordering::Relaxed);
        DRAW_REJECT.store(1, std::sync::atomic::Ordering::Relaxed);
        return;
    }
    DRAW_REJECT.store(0, std::sync::atomic::Ordering::Relaxed);
    DRAW_ARMED.store(1, std::sync::atomic::Ordering::Relaxed);
}

fn release_explorer_drag() {
    if CARRY_CUT.swap(1, std::sync::atomic::Ordering::Relaxed) != 0 {
        return;
    }
    let list = desktop_list();
    if !list.0.is_null() {
        unsafe { let _ = PostMessageW(Some(list), WM_LBUTTONUP, WPARAM(0), LPARAM(0)); }
    }
}

pub fn desktop_move() {
    DRAW_POSTED.store(0, std::sync::atomic::Ordering::Relaxed);
    let carry = CARRY_INDEX.load(std::sync::atomic::Ordering::Relaxed) >= 0;
    if DRAW_ARMED.load(std::sync::atomic::Ordering::Relaxed) != 1 && !carry {
        return;
    }
    let x0 = DRAW_X0.load(std::sync::atomic::Ordering::Relaxed);
    let y0 = DRAW_Y0.load(std::sync::atomic::Ordering::Relaxed);
    let x1 = DRAW_X1.load(std::sync::atomic::Ordering::Relaxed);
    let y1 = DRAW_Y1.load(std::sync::atomic::Ordering::Relaxed);
    let dx = x1 - x0;
    let dy = y1 - y0;
    let (l, t, r, b) = norm_rect(x0, y0, x1, y1);
    if carry {
        if is_icon_carry(dx, dy) {
            dismiss_offer();
            show_carry_banner(carry_direction(dx));
        } else if DRAW_SWIPE.swap(0, std::sync::atomic::Ordering::Relaxed) != 0 {
            hide_rubber();
        }
        return;
    }
    if is_desktop_swipe(dx, dy, r - l, b - t) {
        dismiss_offer();
        release_explorer_drag();
        if DRAW_SWIPE.load(std::sync::atomic::Ordering::Relaxed) == 0 {
            DRAW_SWIPE.store(if dx < 0 { 1 } else { -1 }, std::sync::atomic::Ordering::Relaxed);
            hide_rubber();
        }
        slide_fences(dx);
        let width = unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN) };
        place_rubber(width / 2 - 150, 28, 300, 46);
        return;
    }
    if DRAW_SWIPE.swap(0, std::sync::atomic::Ordering::Relaxed) != 0 {
        slide_fences(0);
    }
    if carry || r - l < 8 || b - t < 8 {
        return;
    }
    release_explorer_drag();
    place_rubber(l, t, r - l, b - t);
}

pub fn desktop_up() {
    DRAW_ARMED.store(0, std::sync::atomic::Ordering::Relaxed);
    let carry = CARRY_INDEX.swap(-1, std::sync::atomic::Ordering::Relaxed);
    let rejected = DRAW_REJECT.swap(0, std::sync::atomic::Ordering::Relaxed) == 1;
    let swipe = DRAW_SWIPE.swap(0, std::sync::atomic::Ordering::Relaxed);
    if rejected {
        if swipe != 0 {
            slide_fences(0);
        }
        hide_rubber();
        return;
    }
    let x0 = DRAW_X0.load(std::sync::atomic::Ordering::Relaxed);
    let y0 = DRAW_Y0.load(std::sync::atomic::Ordering::Relaxed);
    let x1 = DRAW_X1.load(std::sync::atomic::Ordering::Relaxed);
    let y1 = DRAW_Y1.load(std::sync::atomic::Ordering::Relaxed);
    let dx = x1 - x0;
    let dy = y1 - y0;
    let (l, t, r, b) = norm_rect(x0, y0, x1, y1);
    let wide = r - l;
    let tall = b - t;
    if carry >= 0 {
        let _ = swipe;
        hide_rubber();
        dismiss_offer();
        if is_icon_carry(dx, dy) {
            carry_desktop_icon(carry, x1, y1, carry_direction(dx));
        } else if let Ok(mut slot) = CARRY_PATH.lock() {
            *slot = None;
        }
        return;
    }
    if swipe != 0 || is_desktop_swipe(dx, dy, wide, tall) {
        slide_fences(0);
        hide_rubber();
        dismiss_offer();
        if is_desktop_swipe(dx, dy, wide, tall) {
            let dir = if dx < 0 { 1 } else { -1 };
            if carry >= 0 {
                carry_desktop_icon(carry, x1, y1, dir);
            } else {
                turn_page(dir);
            }
        }
        return;
    }
    hide_rubber();
    if carry >= 0 {
        return;
    }
    if wide < 80 || tall < 64 {
        return;
    }
    offer_create(l, t, wide, tall);
}

fn is_desktop_swipe(dx: i32, dy: i32, w: i32, h: i32) -> bool {
    dx.abs() >= 180 && dx.abs() > dy.abs().saturating_mul(2) && h.saturating_mul(2) < w.max(1)
}

fn is_icon_carry(dx: i32, dy: i32) -> bool {
    dx.abs() >= 180 && dx.abs() >= dy.abs()
}

fn carry_direction_for(page: i32, dx: i32) -> i32 {
    let dir = if dx < 0 { 1 } else { -1 };
    if page + dir < 0 { 1 } else { dir }
}

fn carry_direction(dx: i32) -> i32 {
    let page = {
        let guard = APP.lock().unwrap();
        guard.as_ref().map(|app| app.state.page).unwrap_or(0) as i32
    };
    carry_direction_for(page, dx)
}

fn show_carry_banner(dir: i32) {
    if DRAW_SWIPE.load(std::sync::atomic::Ordering::Relaxed) == dir {
        return;
    }
    DRAW_SWIPE.store(dir, std::sync::atomic::Ordering::Relaxed);
    hide_rubber();
    let width = unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN) };
    place_rubber(width / 2 - 150, 28, 300, 46);
}

fn slide_fences(dx: i32) {
    let guard = APP.lock().unwrap();
    let Some(app) = guard.as_ref() else { return };
    for fence in &app.state.fences {
        let Some(hwnd) = app.hwnds.get(&fence.id).copied() else { continue };
        let h = if fence.collapsed { 42 } else { fence.h };
        place_screen(hwnd, fence.x + dx, fence.y, fence.w, h, false);
    }
}

fn turn_page(dir: i32) {
    change_page(dir, false);
}

fn change_page(dir: i32, create: bool) {
    let page;
    let old = {
        let mut guard = APP.lock().unwrap();
        let Some(app) = guard.as_mut() else { return };
        app.state.align_pages();
        let pruned = app.state.prune_empty_pages();
        if app.state.pages.is_empty() {
            app.state.pages.push(app.state.fences.clone());
        }
        while app.state.pages.len() <= app.state.page {
            app.state.pages.push(Vec::new());
        }
        app.state.align_pages();
        if pruned && app.state.page < app.state.pages.len() {
            app.state.fences = app.state.pages[app.state.page].clone();
        }
        app.state.pages[app.state.page] = app.state.fences.clone();
        let mut next = app.state.page as i32 + dir;
        let mut switching = next >= 0;
        if !switching {
            next = app.state.page as i32;
        }
        let mut next = next as usize;
        if switching && next == app.state.pages.len() {
            if create {
                app.state.pages.push(Vec::new());
                app.state.page_icons.push(Vec::new());
            } else {
                switching = false;
                next = app.state.page;
            }
        }
        if switching && (next >= app.state.pages.len() || next == app.state.page) {
            switching = false;
            next = app.state.page;
        }
        if !switching && !pruned {
            return;
        }
        if switching {
            app.state.page = next;
            app.state.fences = app.state.pages[next].clone();
        }
        page = app.state.page;
        save_state(&app.state);
        app.hwnds.drain().map(|(_, hwnd)| hwnd).collect::<Vec<_>>()
    };
    for hwnd in old {
        unsafe { let _ = DestroyWindow(hwnd); }
    }
    let hide_icons;
    let pages;
    {
        let mut guard = APP.lock().unwrap();
        let Some(app) = guard.as_mut() else { return };
        hide_icons = page > 0 || app.state.hide_desktop_icons;
        pages = app.state.pages.len();
        sync_all(app);
    }
    crate::shell::set_desktop_icons_hidden(hide_icons);
    show_pager(page, pages);
    refresh_loose();
}

static OFFER_ON: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static OFFER_X: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static OFFER_Y: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static OFFER_W: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static OFFER_H: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static ASK: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static PAGER: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static PAGER_PAGE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);
static PAGER_COUNT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);

fn offer_create(x: i32, y: i32, w: i32, h: i32) {
    OFFER_X.store(x, std::sync::atomic::Ordering::Relaxed);
    OFFER_Y.store(y, std::sync::atomic::Ordering::Relaxed);
    OFFER_W.store(w, std::sync::atomic::Ordering::Relaxed);
    OFFER_H.store(h, std::sync::atomic::Ordering::Relaxed);
    OFFER_ON.store(1, std::sync::atomic::Ordering::Relaxed);
    place_rubber(x, y, w, h);
    let bw = 168;
    let bh = 36;
    let bx = x + (w - bw) / 2;
    let by = y + h - bh / 2;
    place_ask(bx, by, bw, bh);
}

pub fn dismiss_offer() {
    if OFFER_ON.swap(0, std::sync::atomic::Ordering::Relaxed) != 1 {
        hide_ask();
        return;
    }
    hide_rubber();
    hide_ask();
}

fn confirm_offer() {
    if OFFER_ON.swap(0, std::sync::atomic::Ordering::Relaxed) != 1 {
        return;
    }
    let x = OFFER_X.load(std::sync::atomic::Ordering::Relaxed);
    let y = OFFER_Y.load(std::sync::atomic::Ordering::Relaxed);
    let w = OFFER_W.load(std::sync::atomic::Ordering::Relaxed);
    let h = OFFER_H.load(std::sync::atomic::Ordering::Relaxed);
    hide_rubber();
    hide_ask();
    let mut guard = APP.lock().unwrap();
    if let Some(app) = guard.as_mut() {
        new_fence_at(app, x, y, w, h);
    }
}

fn place_ask(x: i32, y: i32, w: i32, h: i32) {
    let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default().into() };
    let hwnd = ask_hwnd(hinst);
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST),
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = InvalidateRect(Some(hwnd), None, true);
    }
}

fn ask_hwnd(hinst: HINSTANCE) -> HWND {
    let existing = HWND(ASK.load(std::sync::atomic::Ordering::Relaxed) as *mut _);
    if !existing.0.is_null() && unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(existing)).as_bool() } {
        return existing;
    }
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TOPMOST,
            PCWSTR(wide("PagarAsk").as_ptr()),
            PCWSTR(wide("Create group").as_ptr()),
            WS_POPUP,
            0,
            0,
            10,
            10,
            None,
            None,
            Some(hinst),
            None,
        )
        .unwrap_or_default()
    };
    ASK.store(hwnd.0 as isize, std::sync::atomic::Ordering::Relaxed);
    if !hwnd.0.is_null() {
        unsafe { let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 245, LWA_ALPHA); }
    }
    hwnd
}

fn hide_ask() {
    let hwnd = HWND(ASK.load(std::sync::atomic::Ordering::Relaxed) as *mut _);
    if !hwnd.0.is_null() {
        unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
    }
}

pub fn refresh_pager() {
    let (page, count) = {
        let guard = APP.lock().unwrap();
        match guard.as_ref() {
            Some(app) => (app.state.page, app.state.pages.len().max(1)),
            None => return,
        }
    };
    show_pager(page, count);
}

fn show_pager(page: usize, count: usize) {
    PAGER_PAGE.store(page as i32 + 1, std::sync::atomic::Ordering::Relaxed);
    PAGER_COUNT.store(count as i32, std::sync::atomic::Ordering::Relaxed);
    let hwnd = pager_hwnd();
    if hwnd.0.is_null() {
        return;
    }
    if count <= 1 {
        unsafe { let _ = ShowWindow(hwnd, SW_HIDE); }
        return;
    }
    let area = crate::shell::work_area();
    let w = 220;
    let h = 36;
    let x = area.left + (area.right - area.left - w) / 2;
    let y = area.top + 16;
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST),
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = SetWindowPos(
            hwnd,
            Some(windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOSIZE | windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE,
        );
        let _ = InvalidateRect(Some(hwnd), None, true);
    }
}

fn pager_hwnd() -> HWND {
    let existing = HWND(PAGER.load(std::sync::atomic::Ordering::Relaxed) as *mut _);
    if !existing.0.is_null() && unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(existing)).as_bool() } {
        return existing;
    }
    let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default().into() };
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0x08000000),
            PCWSTR(wide("PagarPage").as_ptr()),
            PCWSTR(wide("Desktop").as_ptr()),
            WS_POPUP,
            0,
            0,
            10,
            10,
            None,
            None,
            Some(hinst),
            None,
        )
        .unwrap_or_default()
    };
    PAGER.store(hwnd.0 as isize, std::sync::atomic::Ordering::Relaxed);
    if !hwnd.0.is_null() {
        unsafe { let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 230, LWA_ALPHA); }
    }
    hwnd
}

fn paint_chip(hwnd: HWND, label: &str) {
    unsafe {
        let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let brush = CreateSolidBrush(rgb(0x1B1E27));
        FillRect(hdc, &rc, brush);
        let _ = DeleteObject(brush.into());
        let pen = CreatePen(PS_SOLID, 1, rgb(0x4DA3FF));
        let old = SelectObject(hdc, pen.into());
        let _ = MoveToEx(hdc, 0, 0, None);
        let _ = LineTo(hdc, rc.right - 1, 0);
        let _ = LineTo(hdc, rc.right - 1, rc.bottom - 1);
        let _ = LineTo(hdc, 0, rc.bottom - 1);
        let _ = LineTo(hdc, 0, 0);
        SelectObject(hdc, old);
        let _ = DeleteObject(pen.into());
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, rgb(0xFFFFFF));
        let mut text = wide(label);
        let _ = DrawTextW(hdc, &mut text, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        let _ = EndPaint(hwnd, &ps);
    }
}

static ASK_DOWN: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

unsafe extern "system" fn ask_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_PAINT {
        paint_chip(hwnd, "Create group");
        return LRESULT(0);
    }
    if msg == WM_LBUTTONDOWN {
        ASK_DOWN.store(1, std::sync::atomic::Ordering::Relaxed);
        return LRESULT(0);
    }
    if msg == WM_LBUTTONUP {
        if ASK_DOWN.swap(0, std::sync::atomic::Ordering::Relaxed) == 1 {
            confirm_offer();
        }
        return LRESULT(0);
    }
    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn page_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_PAINT {
        let page = PAGER_PAGE.load(std::sync::atomic::Ordering::Relaxed);
        let count = PAGER_COUNT.load(std::sync::atomic::Ordering::Relaxed).max(1);
        paint_chip(hwnd, &format!("Desktop {page} of {count}"));
        return LRESULT(0);
    }
    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn norm_rect(x0: i32, y0: i32, x1: i32, y1: i32) -> (i32, i32, i32, i32) {
    (x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1))
}

pub fn over_desktop(x: i32, y: i32) -> bool {
    let hwnd = unsafe { windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(POINT { x, y }) };
    if hwnd.0.is_null() {
        return false;
    }
    let root_name = class_name(unsafe { GetAncestor(hwnd, GA_ROOT) });
    if root_name.starts_with("Pagar")
        || root_name == "Shell_TrayWnd"
        || root_name == "Shell_SecondaryTrayWnd"
        || root_name == "CabinetWClass"
        || root_name == "ExploreWClass"
    {
        return false;
    }
    if root_name == "Progman" || root_name == "WorkerW" {
        return true;
    }
    let mut cur = hwnd;
    for _ in 0..8 {
        if cur.0.is_null() {
            break;
        }
        let name = class_name(cur);
        if name == "Progman" || name == "WorkerW" || name == "SHELLDLL_DefView" {
            return true;
        }
        let parent = unsafe { GetParent(cur).unwrap_or_default() };
        if parent.0.is_null() || parent == cur {
            break;
        }
        cur = parent;
    }
    false
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    if n <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

fn empty_desktop_at(x: i32, y: i32) -> bool {
    if !over_desktop(x, y) {
        return false;
    }
    let list = desktop_list();
    if list.0.is_null()
        || !unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(list) }.as_bool()
    {
        return true;
    }
    match desktop_icon_at(list, x, y) {
        Some(item) if item >= 0 => false,
        _ => true,
    }
}

fn desktop_icon_index(x: i32, y: i32) -> i32 {
    let list = desktop_list();
    if list.0.is_null()
        || !unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(list) }.as_bool()
    {
        return -1;
    }
    if let Some(item) = desktop_icon_at(list, x, y).filter(|item| *item >= 0) {
        return item;
    }
    icon_from_bounds(list, x, y).unwrap_or(-1)
}

fn icon_from_bounds(list: HWND, x: i32, y: i32) -> Option<i32> {
    unsafe {
        let mut pt = POINT { x, y };
        let _ = windows::Win32::Graphics::Gdi::ScreenToClient(list, &mut pt);
        let mut pid = 0u32;
        if GetWindowThreadProcessId(list, Some(&mut pid)) == 0 || pid == 0 {
            return None;
        }
        let access = PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE;
        let proc_handle = OpenProcess(access, false, pid).ok()?;
        let remote = VirtualAllocEx(proc_handle.0, std::ptr::null_mut(), 16, 0x1000 | 0x2000, 0x04);
        if remote.is_null() {
            let _ = CloseHandle(proc_handle);
            return None;
        }
        let count = SendMessageW(list, 0x1004, None, None).0.min(2000);
        let mut found = None;
        for i in 0..count {
            let zero = [0u8; 16];
            let mut written = 0usize;
            if WriteProcessMemory(proc_handle.0, remote, zero.as_ptr() as *const _, 16, &mut written) == 0 {
                break;
            }
            let _ = SendMessageW(list, 0x100E, Some(WPARAM(i as usize)), Some(LPARAM(remote as isize)));
            let mut rect = [0u8; 16];
            let mut read = 0usize;
            if ReadProcessMemory(proc_handle.0, remote, rect.as_mut_ptr() as *mut _, 16, &mut read) == 0 {
                continue;
            }
            let left = i32::from_le_bytes(rect[0..4].try_into().unwrap());
            let top = i32::from_le_bytes(rect[4..8].try_into().unwrap());
            let right = i32::from_le_bytes(rect[8..12].try_into().unwrap());
            let bottom = i32::from_le_bytes(rect[12..16].try_into().unwrap());
            if pt.x >= left - 4 && pt.x < right + 4 && pt.y >= top - 4 && pt.y < bottom + 4 {
                found = Some(i as i32);
                break;
            }
        }
        let _ = VirtualFreeEx(proc_handle.0, remote, 0, 0x8000);
        let _ = CloseHandle(proc_handle);
        found
    }
}

#[repr(C)]
struct LvHit {
    x: i32,
    y: i32,
    flags: u32,
    item: i32,
    sub: i32,
    group: i32,
}

#[link(name = "kernel32")]
extern "system" {
    fn VirtualAllocEx(process: *mut core::ffi::c_void, addr: *mut core::ffi::c_void, size: usize, typ: u32, protect: u32) -> *mut core::ffi::c_void;
    fn VirtualFreeEx(process: *mut core::ffi::c_void, addr: *mut core::ffi::c_void, size: usize, typ: u32) -> i32;
    fn ReadProcessMemory(process: *mut core::ffi::c_void, addr: *const core::ffi::c_void, buf: *mut core::ffi::c_void, size: usize, read: *mut usize) -> i32;
    fn WriteProcessMemory(process: *mut core::ffi::c_void, addr: *mut core::ffi::c_void, buf: *const core::ffi::c_void, size: usize, written: *mut usize) -> i32;
}

fn desktop_icon_at(list: HWND, x: i32, y: i32) -> Option<i32> {
    unsafe {
        let mut pt = POINT { x, y };
        let _ = windows::Win32::Graphics::Gdi::ScreenToClient(list, &mut pt);
        let mut pid = 0u32;
        if GetWindowThreadProcessId(list, Some(&mut pid)) == 0 || pid == 0 {
            return None;
        }
        let access = PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE;
        let proc_handle = OpenProcess(access, false, pid).ok()?;
        let size = std::mem::size_of::<LvHit>();
        let remote = VirtualAllocEx(proc_handle.0, std::ptr::null_mut(), size, 0x1000 | 0x2000, 0x04);
        if remote.is_null() {
            let _ = CloseHandle(proc_handle);
            return None;
        }
        let local = LvHit { x: pt.x, y: pt.y, flags: 0, item: -2, sub: 0, group: 0 };
        let mut written = 0usize;
        let wrote = WriteProcessMemory(proc_handle.0, remote, &local as *const LvHit as *const _, size, &mut written);
        let mut back = LvHit { x: 0, y: 0, flags: 0, item: -2, sub: 0, group: 0 };
        if wrote != 0 {
            let _ = SendMessageW(list, 0x1012, Some(WPARAM(0)), Some(LPARAM(remote as isize)));
            let mut read = 0usize;
            let _ = ReadProcessMemory(proc_handle.0, remote, &mut back as *mut LvHit as *mut _, size, &mut read);
        }
        let _ = VirtualFreeEx(proc_handle.0, remote, 0, 0x8000);
        let _ = CloseHandle(proc_handle);
        if wrote == 0 || back.item == -2 {
            None
        } else {
            Some(back.item)
        }
    }
}

fn desktop_list() -> HWND {
    unsafe {
        let prog = windows::Win32::UI::WindowsAndMessaging::FindWindowW(PCWSTR(wide("Progman").as_ptr()), None).unwrap_or_default();
        let def = windows::Win32::UI::WindowsAndMessaging::FindWindowExW(Some(prog), None, PCWSTR(wide("SHELLDLL_DefView").as_ptr()), None).unwrap_or_default();
        let list = windows::Win32::UI::WindowsAndMessaging::FindWindowExW(Some(def), None, PCWSTR(wide("SysListView32").as_ptr()), None).unwrap_or_default();
        if !list.0.is_null() {
            return list;
        }
        let worker = crate::shell::find_desktop_parent();
        let def = windows::Win32::UI::WindowsAndMessaging::FindWindowExW(Some(worker), None, PCWSTR(wide("SHELLDLL_DefView").as_ptr()), None).unwrap_or_default();
        windows::Win32::UI::WindowsAndMessaging::FindWindowExW(Some(def), None, PCWSTR(wide("SysListView32").as_ptr()), None).unwrap_or_default()
    }
}

fn list_item_text(list: HWND, index: i32) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        if GetWindowThreadProcessId(list, Some(&mut pid)) == 0 || pid == 0 {
            return None;
        }
        let access = PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE;
        let proc_handle = OpenProcess(access, false, pid).ok()?;
        let item_size = 88usize;
        let chars = 260usize;
        let remote = VirtualAllocEx(proc_handle.0, std::ptr::null_mut(), item_size + chars * 2, 0x1000 | 0x2000, 0x04);
        if remote.is_null() {
            let _ = CloseHandle(proc_handle);
            return None;
        }
        let text_addr = remote.add(item_size);
        let mut local = [0u8; 88];
        local[24..32].copy_from_slice(&(text_addr as u64).to_le_bytes());
        local[32..36].copy_from_slice(&260i32.to_le_bytes());
        let mut written = 0usize;
        let wrote = WriteProcessMemory(proc_handle.0, remote, local.as_ptr() as *const _, item_size, &mut written);
        let mut name = None;
        if wrote != 0 {
            let n = SendMessageW(list, 0x1073, Some(WPARAM(index as usize)), Some(LPARAM(remote as isize)));
            if n.0 > 0 {
                let mut buf = vec![0u16; chars];
                let mut read = 0usize;
                let _ = ReadProcessMemory(proc_handle.0, text_addr, buf.as_mut_ptr() as *mut _, chars * 2, &mut read);
                name = Some(from_wide(&buf));
            }
        }
        let _ = VirtualFreeEx(proc_handle.0, remote, 0, 0x8000);
        let _ = CloseHandle(proc_handle);
        name.filter(|text| !text.is_empty())
    }
}

fn move_list_item(list: HWND, index: i32, x: i32, y: i32) {
    unsafe {
        let mut pid = 0u32;
        if GetWindowThreadProcessId(list, Some(&mut pid)) != 0 && pid != 0 {
            let access = PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE;
            if let Ok(proc_handle) = OpenProcess(access, false, pid) {
                let remote = VirtualAllocEx(proc_handle.0, std::ptr::null_mut(), 8, 0x1000 | 0x2000, 0x04);
                if !remote.is_null() {
                    let point = [x.to_le_bytes(), y.to_le_bytes()].concat();
                    let mut written = 0usize;
                    if WriteProcessMemory(proc_handle.0, remote, point.as_ptr() as *const _, 8, &mut written) != 0 {
                        let _ = SendMessageW(list, 0x1031, Some(WPARAM(index as usize)), Some(LPARAM(remote as isize)));
                    }
                    let _ = VirtualFreeEx(proc_handle.0, remote, 0, 0x8000);
                }
                let _ = CloseHandle(proc_handle);
            }
        }
        let packed = (x as u16 as u32) | ((y as u16 as u32) << 16);
        let _ = SendMessageW(list, 0x100F, Some(WPARAM(index as usize)), Some(LPARAM(packed as isize)));
    }
}

fn find_list_label(list: HWND, label: &str) -> Option<i32> {
    if list.0.is_null() || label.is_empty() {
        return None;
    }
    let count = unsafe { SendMessageW(list, 0x1004, None, None).0 };
    for i in 0..count {
        if list_item_text(list, i as i32).is_some_and(|text| text.eq_ignore_ascii_case(label)) {
            return Some(i as i32);
        }
    }
    None
}

fn desktop_path_for_label(label: &str) -> Option<String> {
    let want = label.trim();
    if want.is_empty() {
        return None;
    }
    for path in desktop_entries() {
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if stem.eq_ignore_ascii_case(want) || name.eq_ignore_ascii_case(want) {
            return Some(path.to_string_lossy().to_string());
        }
    }
    for path in desktop_entries() {
        let text = path.to_string_lossy().to_string();
        if display_name(&text).eq_ignore_ascii_case(want) {
            return Some(text);
        }
    }
    None
}

fn carry_desktop_icon(index: i32, x: i32, y: i32, dir: i32) {
    let blocked = {
        let guard = APP.lock().unwrap();
        guard.as_ref().is_some_and(|app| app.state.page as i32 + dir < 0)
    };
    if blocked {
        if let Ok(mut slot) = CARRY_PATH.lock() {
            *slot = None;
        }
        return;
    }
    let remembered = CARRY_PATH.lock().ok().and_then(|mut slot| slot.take());
    let pair = if remembered.is_some() {
        remembered
    } else {
        let list = desktop_list();
        let label = if list.0.is_null() { None } else { list_item_text(list, index) };
        let path = label.as_deref().and_then(desktop_path_for_label);
        match (path, label) {
            (Some(path), Some(label)) => Some((path, label)),
            _ => None,
        }
    };
    let Some((path, label)) = pair else { return };
    change_page(dir, true);
    land_loose(path, label, x - 40, y - 8);
}

fn remember_carry(index: i32) {
    let list = desktop_list();
    let label = if list.0.is_null() { None } else { list_item_text(list, index) };
    let path = label.as_deref().and_then(desktop_path_for_label);
    if let Ok(mut slot) = CARRY_PATH.lock() {
        *slot = match (path, label) {
            (Some(path), Some(label)) => Some((path, label)),
            _ => None,
        };
    }
}

fn queue_carry(path: String, label: String, x: i32, y: i32, dir: i32) {
    let msg = {
        let guard = APP.lock().unwrap();
        guard.as_ref().map(|app| app.msg)
    };
    if let Ok(mut slot) = CARRY_PATH.lock() {
        *slot = Some((path, label));
    }
    CARRY_X.store(x, std::sync::atomic::Ordering::Relaxed);
    CARRY_Y.store(y, std::sync::atomic::Ordering::Relaxed);
    CARRY_DIR.store(dir, std::sync::atomic::Ordering::Relaxed);
    if let Some(msg) = msg {
        unsafe { let _ = PostMessageW(Some(msg), WM_CARRY, WPARAM(0), LPARAM(0)); }
    }
}

fn pull_item(app: &mut App, fence_id: u64, index: usize) -> Option<(String, String)> {
    let fence = app.state.fences.iter_mut().find(|f| f.id == fence_id)?;
    let path = {
        let tab = fence.tabs.get(fence.active_tab)?;
        rows(tab).get(index)?.path.to_string_lossy().to_string()
    };
    let tab = fence.tabs.get_mut(fence.active_tab)?;
    if tab.portal.is_none() {
        let needle = norm(&path);
        tab.items.retain(|item| norm(item) != needle);
    }
    fence.selected = None;
    let label = display_name(&path);
    Some((path, label))
}

fn strip_path(state: &mut AppState, path: &str) {
    let needle = norm(path);
    let clear = |fences: &mut [Fence]| {
        for fence in fences {
            for tab in &mut fence.tabs {
                tab.items.retain(|item| norm(item) != needle);
            }
        }
    };
    clear(&mut state.fences);
    for page in &mut state.pages {
        clear(page);
    }
    for page in &mut state.page_icons {
        page.retain(|icon| norm(&icon.path) != needle);
    }
}

fn land_loose(path: String, label: String, x: i32, y: i32) {
    let (page, x, y) = {
        let mut guard = APP.lock().unwrap();
        let Some(app) = guard.as_mut() else { return };
        app.state.align_pages();
        strip_path(&mut app.state, &path);
        let page = app.state.page;
        let area = crate::shell::work_area();
        let x = x.clamp(area.left + 8, area.right - LOOSE_W - 8);
        let y = y.clamp(area.top + 8, area.bottom - LOOSE_H - 8);
        if page > 0 {
            app.state.page_icons[page].push(LooseIcon { path, label: label.clone(), x, y });
        }
        save_state(&app.state);
        (page, x, y)
    };
    refresh_loose();
    let list = desktop_list();
    if let Some(index) = find_list_label(list, &label) {
        if page == 0 {
            move_list_item(list, index, x, y);
        } else {
            move_list_item(list, index, -30000, -30000);
        }
    }
    if page > 0 {
        REPARK.store(5, std::sync::atomic::Ordering::Relaxed);
    }
    {
        let mut guard = APP.lock().unwrap();
        if let Some(app) = guard.as_mut() {
            if app.state.prune_empty_pages() {
                if app.state.page < app.state.pages.len() {
                    app.state.fences = app.state.pages[app.state.page].clone();
                }
                save_state(&app.state);
            }
        }
    }
    refresh_pager();
}

fn park_offpage_icons() {
    let labels = {
        let guard = APP.lock().unwrap();
        let Some(app) = guard.as_ref() else { return };
        app.state
            .page_icons
            .iter()
            .skip(1)
            .flatten()
            .map(|icon| icon.label.clone())
            .collect::<Vec<_>>()
    };
    let list = desktop_list();
    for label in labels {
        if let Some(index) = find_list_label(list, &label) {
            move_list_item(list, index, -30000, -30000);
        }
    }
}

pub fn refresh_loose() {
    let labels = {
        let mut guard = APP.lock().unwrap();
        let Some(app) = guard.as_mut() else { return };
        app.state.align_pages();
        let page = app.state.page;
        let wanted = if page == 0 {
            Vec::new()
        } else {
            app.state.page_icons.get(page).cloned().unwrap_or_default()
        };
        let mut keep = Vec::new();
        for (hwnd, _, _, path, label) in app.loose.drain(..) {
            if let Some(icon) = wanted.iter().find(|icon| norm(&icon.path) == norm(&path)) {
                place_screen(hwnd, icon.x, icon.y, LOOSE_W, LOOSE_H, app.visible);
                keep.push((hwnd, icon.x, icon.y, path, label));
            } else {
                unsafe { let _ = DestroyWindow(hwnd); }
            }
        }
        for icon in &wanted {
            if keep.iter().any(|win| norm(&win.3) == norm(&icon.path)) {
                continue;
            }
            let hwnd = create_loose_window(app, icon.x, icon.y, &icon.path, &icon.label, app.font);
            if !hwnd.0.is_null() {
                keep.push((hwnd, icon.x, icon.y, icon.path.clone(), icon.label.clone()));
            }
        }
        if !app.visible {
            for (hwnd, _, _, _, _) in &keep {
                unsafe { let _ = ShowWindow(*hwnd, SW_HIDE); }
            }
        }
        app.loose = keep;
        let mut labels = Vec::new();
        for (index, icons) in app.state.page_icons.iter().enumerate() {
            if index == 0 {
                continue;
            }
            for icon in icons {
                labels.push(icon.label.clone());
            }
        }
        labels
    };
    let list = desktop_list();
    for label in labels {
        if let Some(index) = find_list_label(list, &label) {
            move_list_item(list, index, -30000, -30000);
        }
    }
}

fn create_loose_window(app: &App, x: i32, y: i32, path: &str, label: &str, font: HFONT) -> HWND {
    let class = wide("PagarIcon");
    let title = wide("Pagar");
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0x08000000),
            PCWSTR(class.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            x,
            y,
            LOOSE_W,
            LOOSE_H,
            None,
            None,
            Some(app.hinst),
            None,
        )
        .unwrap_or_default();
        if hwnd.0.is_null() {
            return hwnd;
        }
        place_screen(hwnd, x, y, LOOSE_W, LOOSE_H, app.visible);
        blit_loose(hwnd, path, label, font);
        let rgn = CreateRectRgn(0, 0, LOOSE_W, LOOSE_H);
        let _ = SetWindowRgn(hwnd, Some(rgn), false);
        hwnd
    }
}

fn blit_loose(hwnd: HWND, path: &str, label: &str, _font: HFONT) {
    let w = LOOSE_W;
    let h = LOOSE_H;
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let Some((bmp, bits)) = loose_dib(mem, w, h) else {
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            return;
        };
        let old = SelectObject(mem, bmp.into());
        std::ptr::write_bytes(bits, 0, (w * h) as usize);
        if let Some(icon) = desktop_icon(path) {
            let ix = (w - LOOSE_ICON) / 2;
            paint_icon(bits, w, icon, ix, 4, LOOSE_ICON);
            let _ = DestroyIcon(icon);
        }
        paint_label(mem, bits, hwnd, w, h, label);
        let pixels = std::slice::from_raw_parts_mut(bits, (w * h) as usize);
        for px in pixels.iter_mut() {
            if *px >> 24 == 0 {
                *px = 0x0100_0000;
            }
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let origin = {
            let mut wr = RECT::default();
            let _ = GetWindowRect(hwnd, &mut wr);
            POINT { x: wr.left, y: wr.top }
        };
        let size = SIZE { cx: w, cy: h };
        let src = POINT { x: 0, y: 0 };
        let _ = UpdateLayeredWindow(hwnd, Some(screen), Some(&origin), Some(&size), Some(mem), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
    }
}

fn loose_dib(mem: HDC, w: i32, h: i32) -> Option<(windows::Win32::Graphics::Gdi::HBITMAP, *mut u32)> {
    unsafe {
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        info.bmiHeader.biCompression = BI_RGB.0;
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(mem), &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap_or_default();
        if bmp.0.is_null() || bits.is_null() {
            None
        } else {
            Some((bmp, bits as *mut u32))
        }
    }
}

fn paint_icon(dst: *mut u32, dst_w: i32, icon: windows::Win32::UI::WindowsAndMessaging::HICON, x: i32, y: i32, size: i32) {
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let Some((bmp, bits)) = loose_dib(mem, size, size) else {
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            return;
        };
        let old = SelectObject(mem, bmp.into());
        let count = (size * size) as usize;
        let black = {
            std::ptr::write_bytes(bits, 0, count);
            let _ = DrawIconEx(mem, 0, 0, icon, size, size, 0, None, DI_NORMAL);
            std::slice::from_raw_parts(bits, count).to_vec()
        };
        let white = {
            for px in std::slice::from_raw_parts_mut(bits, count) {
                *px = 0x00FF_FFFF;
            }
            let _ = DrawIconEx(mem, 0, 0, icon, size, size, 0, None, DI_NORMAL);
            std::slice::from_raw_parts(bits, count).to_vec()
        };
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        let dest = std::slice::from_raw_parts_mut(dst, (dst_w * LOOSE_H) as usize);
        let has_alpha = black.iter().any(|px| px >> 24 > 16);
        for row in 0..size {
            for col in 0..size {
                let i = (row * size + col) as usize;
                let b = black[i];
                let wh = white[i];
                let diff = |shift: u32| {
                    let bv = (b >> shift) & 0xFF;
                    let wv = (wh >> shift) & 0xFF;
                    wv.saturating_sub(bv).min(255)
                };
                let hole = diff(0).max(diff(8)).max(diff(16));
                let alpha = 255 - hole;
                if alpha == 0 {
                    continue;
                }
                let dx = x + col;
                let dy = y + row;
                if dx < 0 || dy < 0 || dx >= dst_w || dy >= LOOSE_H {
                    continue;
                }
                let at = (dy * dst_w + dx) as usize;
                if has_alpha {
                    let alpha = (b >> 24) & 0xFF;
                    if alpha < 16 {
                        continue;
                    }
                    let sr = ((b >> 16) & 0xFF) * alpha / 255;
                    let sg = ((b >> 8) & 0xFF) * alpha / 255;
                    let sb = (b & 0xFF) * alpha / 255;
                    over(&mut dest[at], sr, sg, sb, alpha);
                    continue;
                }
                let sr = ((b >> 16) & 0xFF).min(alpha);
                let sg = ((b >> 8) & 0xFF).min(alpha);
                let sb = (b & 0xFF).min(alpha);
                over(&mut dest[at], sr, sg, sb, alpha);
            }
        }
    }
}

fn paint_label(mem: HDC, dst: *mut u32, hwnd: HWND, w: i32, h: i32, label: &str) {
    unsafe {
        let light = backdrop_is_light(hwnd);
        let face = wide("Segoe UI");
        let font = CreateFontW(
            -15, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY,
            DEFAULT_PITCH.0 as u32, PCWSTR(face.as_ptr()),
        );
        let Some((bmp, bits)) = loose_dib(mem, w, h) else { return };
        let old_bmp = SelectObject(mem, bmp.into());
        let old_font = SelectObject(mem, font.into());
        SetBkMode(mem, TRANSPARENT);
        SetTextColor(mem, rgb(0xFFFFFF));
        let count = (w * h) as usize;
        std::ptr::write_bytes(bits, 0, count);
        let mut rect = RECT { left: 6, top: LOOSE_ICON + 6, right: w - 6, bottom: h - 4 };
        let mut text = wide(label);
        let _ = DrawTextW(mem, &mut text, &mut rect, DT_CENTER | DT_WORDBREAK | DT_NOPREFIX | DT_END_ELLIPSIS);
        let ink = std::slice::from_raw_parts(bits, count).to_vec();
        SelectObject(mem, old_font);
        SelectObject(mem, old_bmp);
        let _ = DeleteObject(font.into());
        let _ = DeleteObject(bmp.into());
        let (tr, tg, tb, sr, sg, sb) = if light {
            (0x1a, 0x1a, 0x1a, 0xff, 0xff, 0xff)
        } else {
            (0xff, 0xff, 0xff, 0x00, 0x00, 0x00)
        };
        let dest = std::slice::from_raw_parts_mut(dst, count);
        for (at, px) in ink.iter().enumerate() {
            let ta = ((*px >> 16) & 0xFF).max((*px >> 8) & 0xFF).max(*px & 0xFF);
            if ta < 28 {
                continue;
            }
            let ta = (ta * 2).min(255);
            if !light {
                let sa = ta / 4;
                if sa > 0 && at >= (w as usize) + 1 {
                    let shadow_at = at - (w as usize) - 1;
                    over(&mut dest[shadow_at], sr * sa / 255, sg * sa / 255, sb * sa / 255, sa);
                }
            }
            over(&mut dest[at], tr * ta / 255, tg * ta / 255, tb * ta / 255, ta);
        }
    }
}

fn backdrop_is_light(hwnd: HWND) -> bool {
    unsafe {
        let screen = GetDC(None);
        let mut wr = RECT::default();
        let _ = GetWindowRect(hwnd, &mut wr);
        let x = ((wr.left + wr.right) / 2).clamp(0, 4000);
        let y = (wr.top - 12).max(0);
        let color = GetPixel(screen, x, y);
        ReleaseDC(None, screen);
        if color.0 == 0xFFFF_FFFF {
            return true;
        }
        let r = color.0 & 0xFF;
        let g = (color.0 >> 8) & 0xFF;
        let b = (color.0 >> 16) & 0xFF;
        r * 3 + g * 6 + b > 180 * 10
    }
}

fn over(px: &mut u32, sr: u32, sg: u32, sb: u32, sa: u32) {
    let inv = 255 - sa;
    let db = (*px & 0xFF) * inv / 255 + sb;
    let dg = ((*px >> 8) & 0xFF) * inv / 255 + sg;
    let dr = ((*px >> 16) & 0xFF) * inv / 255 + sr;
    let da = ((*px >> 24) & 0xFF) * inv / 255 + sa;
    *px = (da.min(255) << 24) | (dr.min(255) << 16) | (dg.min(255) << 8) | db.min(255);
}

static ICON_DRAG: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static ICON_OX: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static ICON_OY: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static ICON_MX: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static ICON_MY: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

unsafe extern "system" fn icon_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == 0x0084 {
        return LRESULT(1);
    }
    // WS_EX_NOACTIVATE makes DefWindowProc eat the click. Decline activation
    // without eating it, so double-click and drag still arrive.
    if msg == 0x0021 {
        return LRESULT(3);
    }
    if msg == WM_LBUTTONDBLCLK {
        let path = {
            let guard = APP.lock().unwrap();
            guard.as_ref().and_then(|app| app.loose.iter().find(|win| win.0 == hwnd).map(|win| win.3.clone()))
        };
        if let Some(path) = path {
            open_path(&path);
        }
        return LRESULT(0);
    }
    if msg == WM_LBUTTONDOWN {
        let cursor = screen_origin();
        let origin = {
            let guard = APP.lock().unwrap();
            guard.as_ref().and_then(|app| app.loose.iter().find(|win| win.0 == hwnd).map(|win| (win.1, win.2)))
        };
        if let Some((x, y)) = origin {
            ICON_DRAG.store(hwnd.0 as isize, std::sync::atomic::Ordering::Relaxed);
            ICON_OX.store(x, std::sync::atomic::Ordering::Relaxed);
            ICON_OY.store(y, std::sync::atomic::Ordering::Relaxed);
            ICON_MX.store(cursor.x, std::sync::atomic::Ordering::Relaxed);
            ICON_MY.store(cursor.y, std::sync::atomic::Ordering::Relaxed);
            let _ = SetCapture(hwnd);
        }
        return LRESULT(0);
    }
    if msg == WM_MOUSEMOVE && ICON_DRAG.load(std::sync::atomic::Ordering::Relaxed) == hwnd.0 as isize {
        let cursor = screen_origin();
        let dx = cursor.x - ICON_MX.load(std::sync::atomic::Ordering::Relaxed);
        let dy = cursor.y - ICON_MY.load(std::sync::atomic::Ordering::Relaxed);
        let x = ICON_OX.load(std::sync::atomic::Ordering::Relaxed) + dx;
        let y = ICON_OY.load(std::sync::atomic::Ordering::Relaxed) + dy;
        place_screen(hwnd, x, y, LOOSE_W, LOOSE_H, true);
        if is_icon_carry(dx, dy) {
            show_carry_banner(carry_direction(dx));
        } else if DRAW_SWIPE.swap(0, std::sync::atomic::Ordering::Relaxed) != 0 {
            hide_rubber();
        }
        return LRESULT(0);
    }
    if msg == WM_LBUTTONUP && ICON_DRAG.swap(0, std::sync::atomic::Ordering::Relaxed) == hwnd.0 as isize {
        let _ = ReleaseCapture();
        let cursor = screen_origin();
        let dx = cursor.x - ICON_MX.load(std::sync::atomic::Ordering::Relaxed);
        let dy = cursor.y - ICON_MY.load(std::sync::atomic::Ordering::Relaxed);
        let _swipe = DRAW_SWIPE.swap(0, std::sync::atomic::Ordering::Relaxed);
        hide_rubber();
        let x = ICON_OX.load(std::sync::atomic::Ordering::Relaxed) + dx;
        let y = ICON_OY.load(std::sync::atomic::Ordering::Relaxed) + dy;
        if is_icon_carry(dx, dy) {
            let dir = carry_direction(dx);
            let carried = {
                let guard = APP.lock().unwrap();
                guard.as_ref().and_then(|app| {
                    let win = app.loose.iter().find(|win| win.0 == hwnd)?;
                    Some((win.3.clone(), win.4.clone(), dir))
                })
            };
            if let Some((path, label, dir)) = carried {
                queue_carry(path, label, x, cursor.y, dir);
            }
        } else {
            let mut guard = APP.lock().unwrap();
            if let Some(app) = guard.as_mut() {
                if let Some(win) = app.loose.iter_mut().find(|win| win.0 == hwnd) {
                    win.1 = x;
                    win.2 = y;
                    let path = win.3.clone();
                    if let Some(icon) = app.state.page_icons.get_mut(app.state.page).and_then(|icons| icons.iter_mut().find(|icon| norm(&icon.path) == norm(&path))) {
                        icon.x = x;
                        icon.y = y;
                    }
                }
                save_state(&app.state);
            }
        }
        return LRESULT(0);
    }
    if msg == WM_PAINT {
        let (path, label, font) = {
            let guard = APP.lock().unwrap();
            guard
                .as_ref()
                .and_then(|app| app.loose.iter().find(|win| win.0 == hwnd).map(|win| (win.3.clone(), win.4.clone(), app.font)))
                .unwrap_or_default()
        };
        let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
        let _hdc = BeginPaint(hwnd, &mut ps);
        let _ = EndPaint(hwnd, &ps);
        if !path.is_empty() {
            blit_loose(hwnd, &path, &label, font);
        }
        return LRESULT(0);
    }
    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn rubber_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_PAINT {
        let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let brush = CreateSolidBrush(rgb(0x1B1E27));
        FillRect(hdc, &rc, brush);
        let _ = DeleteObject(brush.into());
        let pen = CreatePen(PS_SOLID, 2, rgb(0x4DA3FF));
        let old = SelectObject(hdc, pen.into());
        let _ = MoveToEx(hdc, 1, 1, None);
        let _ = LineTo(hdc, rc.right - 1, 1);
        let _ = LineTo(hdc, rc.right - 1, rc.bottom - 1);
        let _ = LineTo(hdc, 1, rc.bottom - 1);
        let _ = LineTo(hdc, 1, 1);
        SelectObject(hdc, old);
        let _ = DeleteObject(pen.into());
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, rgb(0xFFFFFF));
        let swipe = DRAW_SWIPE.load(std::sync::atomic::Ordering::Relaxed);
        let label = if swipe < 0 {
            "Previous desktop"
        } else if swipe > 0 {
            "Next desktop"
        } else if OFFER_ON.load(std::sync::atomic::Ordering::Relaxed) == 1 {
            "Create this group?"
        } else {
            ""
        };
        let mut text = wide(label);
        let _ = DrawTextW(hdc, &mut text, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        let _ = EndPaint(hwnd, &ps);
        return LRESULT(0);
    }
    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn toggle_visible(app: &mut App) {
    app.visible = !app.visible;
    let cmd = if app.visible { SW_SHOW } else { SW_HIDE };
    for hwnd in app.hwnds.values() {
        unsafe { let _ = ShowWindow(*hwnd, cmd); }
    }
    for (hwnd, _, _, _, _) in &app.loose {
        unsafe { let _ = ShowWindow(*hwnd, cmd); }
    }
}

pub fn set_peek(app: &mut App, on: bool) {
    use windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST;
    app.peek = on;
    for hwnd in app.hwnds.values().copied().collect::<Vec<_>>() {
        unsafe {
            if on {
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE);
            }
        }
    }
}

pub unsafe extern "system" fn msg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            if lparam.0 as u32 == WM_RBUTTONUP || lparam.0 as u32 == 0x007B {
                tray_menu(hwnd);
            } else if lparam.0 as u32 == WM_LBUTTONDBLCLK {
                let mut app = APP.lock().unwrap();
                if let Some(app) = app.as_mut() {
                    if !app.visible {
                        toggle_visible(app);
                    }
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            tray_command(wparam.0 & 0xffff);
            LRESULT(0)
        }
        275 => {
            keep_visible();
            LRESULT(0)
        }
        WM_DRAW_DOWN => {
            desktop_down(DRAW_X0.load(std::sync::atomic::Ordering::Relaxed), DRAW_Y0.load(std::sync::atomic::Ordering::Relaxed));
            LRESULT(0)
        }
        WM_DRAW_MOVE => {
            desktop_move();
            LRESULT(0)
        }
        WM_DRAW_UP => {
            desktop_up();
            LRESULT(0)
        }
        WM_OFFER_NO => {
            dismiss_offer();
            LRESULT(0)
        }
        WM_CARRY => {
            let taken = CARRY_PATH.lock().ok().and_then(|mut slot| slot.take());
            let dir = CARRY_DIR.load(std::sync::atomic::Ordering::Relaxed);
            let x = CARRY_X.load(std::sync::atomic::Ordering::Relaxed);
            let y = CARRY_Y.load(std::sync::atomic::Ordering::Relaxed);
            if let Some((path, label)) = taken {
                change_page(dir, true);
                land_loose(path, label, x, y);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn tray_menu(hwnd: HWND) {
    use crate::shell::{autostart_enabled, desktop_icons_hidden};
    let (visible, privacy) = {
        let app = APP.lock().unwrap();
        let app = app.as_ref();
        (
            app.map(|a| a.visible).unwrap_or(true),
            app.map(|a| a.state.privacy).unwrap_or(false),
        )
    };
    unsafe {
        let menu = CreatePopupMenu().unwrap_or_default();
        let _ = AppendMenuW(menu, MF_STRING, 1, PCWSTR(wide("New group").as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, 2, PCWSTR(wide("Collect desktop icons").as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, 3, PCWSTR(wide(if visible { "Hide groups" } else { "Show groups" }).as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, 4, PCWSTR(wide("Peek above windows").as_ptr()));
        let mut hide_flags = MF_STRING;
        if desktop_icons_hidden() {
            hide_flags |= MF_CHECKED;
        }
        let _ = AppendMenuW(menu, hide_flags, 5, PCWSTR(wide("Hide loose desktop icons").as_ptr()));
        let mut pflags = MF_STRING;
        if privacy {
            pflags |= MF_CHECKED;
        }
        let _ = AppendMenuW(menu, pflags, 6, PCWSTR(wide("Privacy mode").as_ptr()));
        let mut aflags = MF_STRING;
        if autostart_enabled() {
            aflags |= MF_CHECKED;
        }
        let _ = AppendMenuW(menu, aflags, 7, PCWSTR(wide("Start with Windows").as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, 8, PCWSTR(wide("Uninstall").as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, 9, PCWSTR(wide("Exit").as_ptr()));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(Some(hwnd), 0, WPARAM(0), LPARAM(0));
        let cmd = picked.0 as usize;
        if cmd != 0 {
            tray_command(cmd);
        }
    }
}

fn tray_command(cmd: usize) {
    match cmd {
        1 => {
            let mut app = APP.lock().unwrap();
            if let Some(app) = app.as_mut() {
                new_fence(app);
            }
        }
        2 => {
            let (n, hwnds) = {
                let mut guard = APP.lock().unwrap();
                let Some(app) = guard.as_mut() else { return };
                let n = collect_desktop(&mut app.state);
                save_state(&app.state);
                let hwnds: Vec<HWND> = app.hwnds.values().copied().collect();
                (n, hwnds)
            };
            for h in hwnds {
                unsafe { let _ = InvalidateRect(Some(h), None, false); }
            }
            message_box(&format!("Added {n} desktop item(s) into groups."), "Pagar", MB_OK | MB_ICONINFORMATION);
        }
        3 => {
            let mut app = APP.lock().unwrap();
            if let Some(app) = app.as_mut() {
                toggle_visible(app);
            }
        }
        4 => {
            let mut app = APP.lock().unwrap();
            if let Some(app) = app.as_mut() {
                let on = !app.peek;
                set_peek(app, on);
            }
        }
        5 => {
            let mut app = APP.lock().unwrap();
            if let Some(app) = app.as_mut() {
                let hidden = !crate::shell::desktop_icons_hidden();
                crate::shell::set_desktop_icons_hidden(hidden);
                app.state.hide_desktop_icons = hidden;
                save_state(&app.state);
            }
        }
        6 => {
            let mut app = APP.lock().unwrap();
            if let Some(app) = app.as_mut() {
                app.state.privacy = !app.state.privacy;
                save_state(&app.state);
                let hwnds: Vec<HWND> = app.hwnds.values().copied().collect();
                drop(app);
                for h in hwnds {
                    unsafe { let _ = InvalidateRect(Some(h), None, false); }
                }
            }
        }
        7 => {
            let exe = std::env::current_exe().unwrap_or_default();
            let enable = !crate::shell::autostart_enabled();
            crate::shell::set_autostart(&exe, enable);
        }
        8 => {
            if message_box("Remove Pagar from this PC? Desktop icons will be shown again.", "Pagar", MB_YESNO | MB_ICONINFORMATION) == 6 {
                crate::uninstall_and_exit();
            }
        }
        9 => unsafe { PostQuitMessage(0) },
        _ => {}
    }
}

pub fn make_tray_icon() -> HICON {
    let hinst = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default().into() };
    let icon = load_app_icon(hinst);
    if icon.is_invalid() {
        SHFILEINFO_APP()
    } else {
        icon
    }
}

fn load_app_icon(hinst: HINSTANCE) -> HICON {
    unsafe {
        let handle = windows::Win32::UI::WindowsAndMessaging::LoadImageW(
            Some(hinst),
            PCWSTR(1usize as *const u16),
            windows::Win32::UI::WindowsAndMessaging::IMAGE_ICON,
            32,
            32,
            windows::Win32::UI::WindowsAndMessaging::IMAGE_FLAGS(0),
        );
        match handle {
            Ok(h) => HICON(h.0),
            Err(_) => HICON::default(),
        }
    }
}

fn SHFILEINFO_APP() -> HICON {
    unsafe {
        let mut info = windows::Win32::UI::Shell::SHFILEINFOW::default();
        let path = wide("shell32.dll");
        let _ = SHGetFileInfoW(
            PCWSTR(path.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL,
            Some(&mut info),
            std::mem::size_of::<windows::Win32::UI::Shell::SHFILEINFOW>() as u32,
            windows::Win32::UI::Shell::SHGFI_ICON | windows::Win32::UI::Shell::SHGFI_USEFILEATTRIBUTES | windows::Win32::UI::Shell::SHGFI_LARGEICON,
        );
        if info.hIcon.is_invalid() {
            windows::Win32::UI::WindowsAndMessaging::LoadIconW(None, windows::Win32::UI::WindowsAndMessaging::IDI_APPLICATION).unwrap_or_default()
        } else {
            info.hIcon
        }
    }
}

pub fn add_tray(hwnd: HWND, icon: HICON) {
    use windows::Win32::UI::Shell::{Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NOTIFYICONDATAW};
    unsafe {
        let mut data: NOTIFYICONDATAW = std::mem::zeroed();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = icon;
        let tip = wide("Pagar — desktop groups");
        let n = tip.len().min(data.szTip.len());
        data.szTip[..n].copy_from_slice(&tip[..n]);
        let _ = Shell_NotifyIconW(NIM_ADD, &data);
    }
}

pub fn remove_tray(hwnd: HWND) {
    use windows::Win32::UI::Shell::{Shell_NotifyIconW, NIM_DELETE, NOTIFYICONDATAW};
    unsafe {
        let mut data: NOTIFYICONDATAW = std::mem::zeroed();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = 1;
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
    }
}

pub fn redraw_all() {
    let app = APP.lock().unwrap();
    if let Some(app) = app.as_ref() {
        for h in app.hwnds.values() {
            unsafe { let _ = InvalidateRect(Some(*h), None, false); }
        }
    }
}

#[allow(dead_code)]
fn _unused_destroy(icon: HICON) {
    unsafe { DestroyIcon(icon).ok(); }
}

#[allow(dead_code)]
const _KEEP: (u32, u32) = (WM_DPICHANGED, WM_MOUSELEAVE);
