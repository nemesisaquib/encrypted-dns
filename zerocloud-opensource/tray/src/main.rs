#![windows_subsystem = "windows"]

//! ZeroCloudTray — Lightweight Win32 tray status controller + local SOCKS5 router
//! (`127.0.0.1:19080`) for always-on 3-hop privacy in normal Chrome/Brave/Firefox
//! windows while keeping Antigravity IDE, games, and system traffic 100% direct.

use std::fs;
use std::io::{self, Read, Write};
use std::mem::{size_of, zeroed};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    COLORREF, ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT,
    WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateBitmap, CreateCompatibleBitmap, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, CreatePen, CreateSolidBrush, DeleteDC, DeleteObject,
    DrawTextW, EndPaint, FillRect, GetSysColor, InvalidateRect, RoundRect, SelectObject,
    SetBkMode, SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLIP_DEFAULT_PRECIS,
    COLOR_WINDOWTEXT, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS,
    DT_LEFT, DT_SINGLELINE, DT_VCENTER, FW_BOLD, FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD, HBRUSH,
    HDC, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_MANAGER_CONNECT,
    SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_STATUS,
};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, FindWindowW, GetClientRect,
    GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, KillTimer,
    LoadCursorW, PeekMessageW, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SetCursor, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, SystemParametersInfoW, TrackPopupMenu, TranslateMessage,
    CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, HCURSOR, HICON, HTCLIENT, HWND_TOPMOST,
    ICONINFO, IDC_ARROW, IDC_HAND, IsWindowVisible, MF_CHECKED, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, MSG, PM_NOREMOVE, SM_CXSMICON, SPI_GETWORKAREA, SWP_SHOWWINDOW, SW_HIDE,
    SW_SHOW, TPM_BOTTOMALIGN, TPM_RIGHTALIGN, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CLOSE,
    WM_COMMAND, WM_CREATE, WM_DESTROY, WM_DPICHANGED, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_NCCREATE, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_SETTINGCHANGE, WM_SYSCOLORCHANGE,
    WM_THEMECHANGED, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_APP_TRAY: u32 = WM_APP + 10;
const WM_APP_SHOW_FLYOUT: u32 = WM_APP + 11;
const WM_APP_STATUS_UPDATED: u32 = WM_APP + 12;

const TRAY_ID: u32 = 1;
const TIMER_POLL_ID: usize = 1;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const ROUTER_ADDR: &str = "127.0.0.1:19080";
const TOR_SOCKS_ADDR: &str = "127.0.0.1:19050";

const CMD_OPEN: usize = 1001;
const CMD_TOGGLE_TUNNEL: usize = 1002;
const CMD_AUTOSTART: usize = 1003;
const CMD_EXIT: usize = 1004;

const FLYOUT_WIDTH: i32 = 376;
const FLYOUT_HEIGHT: i32 = 308;

// Win32 COLORREF is 0x00BBGGRR
const COL_BG: COLORREF = COLORREF(0x001B1918);
const COL_CARD: COLORREF = COLORREF(0x00262422);
const COL_BORDER: COLORREF = COLORREF(0x00383533);
const COL_TEXT: COLORREF = COLORREF(0x00F6F4F2);
const COL_MUTED: COLORREF = COLORREF(0x00A6A09A);
const COL_GREEN_BG: COLORREF = COLORREF(0x00294C27);
const COL_GREEN_FG: COLORREF = COLORREF(0x007CE279);
const COL_BLUE_BG: COLORREF = COLORREF(0x005B3C1F);
const COL_BLUE_FG: COLORREF = COLORREF(0x00F8B968);
const COL_AMBER_BG: COLORREF = COLORREF(0x0020415B);
const COL_AMBER_FG: COLORREF = COLORREF(0x0062B6F5);
const COL_RED_BG: COLORREF = COLORREF(0x002A265B);
const COL_RED_FG: COLORREF = COLORREF(0x007B7BFF);
const COL_PILL: COLORREF = COLORREF(0x00322F2C);
const COL_BTN_PRIMARY: COLORREF = COLORREF(0x00E67E22);
const COL_BTN_DANGER: COLORREF = COLORREF(0x003A3533);
const COL_PILL_ACTIVE: COLORREF = COLORREF(0x00604628);

#[derive(Clone, Debug, PartialEq, Eq)]
struct PrivacyStatus {
    tunnel_enabled: bool,
    tor_ready: bool,
    dns_encrypted: bool,
    tor_exit_ip: Option<String>,
    ip_fetching: bool,
}

impl PrivacyStatus {
    fn visual_mode(&self) -> ShieldMode {
        if self.tunnel_enabled {
            if self.tor_ready {
                ShieldMode::TunnelConnected
            } else {
                ShieldMode::TunnelConnecting
            }
        } else if self.dns_encrypted {
            ShieldMode::DirectDnsOnly
        } else {
            ShieldMode::Warning
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShieldMode {
    TunnelConnected,
    TunnelConnecting,
    DirectDnsOnly,
    Warning,
}

#[derive(Clone, Copy, Debug)]
enum HitAction {
    ToggleTunnel,
    RefreshNow,
    ToggleAutostart,
}

struct AppState {
    hwnd: HWND,
    tray_icon: HICON,
    arrow_cursor: HCURSOR,
    hand_cursor: HCURSOR,
    status: Arc<Mutex<PrivacyStatus>>,
    tunnel_flag: Arc<AtomicBool>,
    tor_child: Mutex<Option<Child>>,
    last_mode: ShieldMode,
    autostart: bool,
    hits: Vec<(RECT, HitAction)>,
    taskbar_created_msg: u32,
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _mutex = CreateMutexW(None, false, w!("Local\\ZeroCloudPrivacyTraySingleInstance"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
            if let Ok(existing) = FindWindowW(w!("ZeroCloudTrayWindow"), None) {
                if !existing.0.is_null() {
                    let _ = PostMessageW(existing, WM_APP_SHOW_FLYOUT, WPARAM(0), LPARAM(0));
                }
            }
            return;
        }
        run_ui();
    }
}

unsafe fn run_ui() {
    let hinstance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
    let class_name = w!("ZeroCloudTrayWindow");
    let arrow_cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
    let hand_cursor = LoadCursorW(None, IDC_HAND).unwrap_or_default();

    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance,
        hCursor: arrow_cursor,
        lpszClassName: class_name,
        ..zeroed()
    };
    RegisterClassW(&wc);

    let saved_enabled = load_tunnel_preference();
    let tunnel_flag = Arc::new(AtomicBool::new(saved_enabled));

    start_socks_router(Arc::clone(&tunnel_flag));

    let initial_tor = saved_enabled && is_tor_socks_open();
    let initial = PrivacyStatus {
        tunnel_enabled: saved_enabled,
        tor_ready: initial_tor,
        dns_encrypted: is_dnscrypt_running(),
        tor_exit_ip: None,
        ip_fetching: false,
    };
    let initial_mode = initial.visual_mode();
    let tray_icon = create_shield_icon(tray_icon_size(), initial_mode);
    let shared_status = Arc::new(Mutex::new(initial));

    let state = Box::new(AppState {
        hwnd: HWND::default(),
        tray_icon,
        arrow_cursor,
        hand_cursor,
        status: Arc::clone(&shared_status),
        tunnel_flag,
        tor_child: Mutex::new(None),
        last_mode: initial_mode,
        autostart: is_autostart_enabled(),
        hits: Vec::new(),
        taskbar_created_msg: RegisterWindowMessageW(w!("TaskbarCreated")),
    });
    let ptr = Box::into_raw(state);

    let Ok(hwnd) = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        class_name,
        w!("ZeroCloud"),
        WS_POPUP,
        -2000,
        -2000,
        FLYOUT_WIDTH,
        FLYOUT_HEIGHT,
        None,
        None,
        hinstance,
        Some(ptr as *const _),
    ) else {
        let _ = Box::from_raw(ptr);
        return;
    };

    let dark: i32 = 1;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark as *const i32 as *const _,
        size_of::<i32>() as u32,
    );
    let corner: i32 = DWMWCP_ROUND.0;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const i32 as *const _,
        size_of::<i32>() as u32,
    );

    if saved_enabled {
        ensure_tor_running(&*ptr);
    }

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).into() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        let ptr = cs.lpCreateParams as *mut AppState;
        if !ptr.is_null() {
            (*ptr).hwnd = hwnd;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    if msg == state.taskbar_created_msg && state.taskbar_created_msg != 0 {
        add_or_update_tray(hwnd, state, true);
        return LRESULT(0);
    }

    match msg {
        WM_CREATE => {
            add_or_update_tray(hwnd, state, true);
            SetTimer(hwnd, TIMER_POLL_ID, 2000, None);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_POLL_ID {
                poll_privacy_status(hwnd, state);
            }
            LRESULT(0)
        }
        WM_APP_STATUS_UPDATED => {
            refresh_tray_visual(hwnd, state);
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_APP_TRAY => {
            let ev = (lparam.0 as u32) & 0xFFFF;
            if ev == WM_LBUTTONUP {
                if IsWindowVisible(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                } else {
                    poll_privacy_status(hwnd, state);
                    show_flyout(hwnd);
                }
            } else if ev == WM_RBUTTONUP {
                show_context_menu(hwnd, state);
            }
            LRESULT(0)
        }
        WM_APP_SHOW_FLYOUT => {
            poll_privacy_status(hwnd, state);
            show_flyout(hwnd);
            LRESULT(0)
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE | WM_DPICHANGED => {
            rebuild_tray_icon(hwnd, state);
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match wparam.0 & 0xFFFF {
                CMD_OPEN => {
                    poll_privacy_status(hwnd, state);
                    show_flyout(hwnd);
                }
                CMD_TOGGLE_TUNNEL => toggle_browser_tunnel(hwnd, state),
                CMD_AUTOSTART => {
                    state.autostart = toggle_autostart(!state.autostart);
                    let _ = InvalidateRect(hwnd, None, false);
                }
                CMD_EXIT => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let mut pt = POINT::default();
                let over_btn = if GetCursorPos(&mut pt).is_ok() {
                    let mut wr = RECT::default();
                    let _ = GetWindowRect(hwnd, &mut wr);
                    let cp = POINT {
                        x: pt.x - wr.left,
                        y: pt.y - wr.top,
                    };
                    state.hits.iter().any(|(r, _)| pt_in_rect(r, cp))
                } else {
                    false
                };
                let cur = if over_btn && !state.hand_cursor.0.is_null() {
                    state.hand_cursor
                } else {
                    state.arrow_cursor
                };
                if !cur.0.is_null() {
                    let _ = SetCursor(cur);
                }
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            let pt = POINT {
                x: (lparam.0 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            if let Some((_, act)) = state.hits.iter().find(|(r, _)| pt_in_rect(r, pt)).copied() {
                match act {
                    HitAction::ToggleTunnel => toggle_browser_tunnel(hwnd, state),
                    HitAction::RefreshNow => {
                        if let Ok(mut s) = state.status.lock() {
                            s.tor_exit_ip = None;
                        }
                        poll_privacy_status(hwnd, state);
                    }
                    HitAction::ToggleAutostart => {
                        state.autostart = toggle_autostart(!state.autostart);
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            paint_flyout(hwnd, state);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wparam.0 == VK_ESCAPE.0 as usize {
                let _ = ShowWindow(hwnd, SW_HIDE);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CLOSE => {
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(hwnd, TIMER_POLL_ID);
            stop_tor_process(state);
            remove_tray(hwnd);
            if !state.tray_icon.0.is_null() {
                let _ = DestroyIcon(state.tray_icon);
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn app_root_dir() -> Option<PathBuf> {
    std::env::var("LOCALAPPDATA")
        .ok()
        .map(|p| PathBuf::from(p).join("ZeroCloudBrowser"))
}

fn settings_file_path() -> Option<PathBuf> {
    app_root_dir().map(|r| r.join("tunnel-enabled.txt"))
}

fn load_tunnel_preference() -> bool {
    let Some(path) = settings_file_path() else {
        return true;
    };
    match fs::read_to_string(path) {
        Ok(s) => s.trim() != "0",
        Err(_) => true,
    }
}

fn save_tunnel_preference(enabled: bool) {
    if let Some(path) = settings_file_path() {
        let _ = fs::write(path, if enabled { "1" } else { "0" });
    }
}

fn ensure_tor_running(state: &AppState) {
    if is_tor_socks_open() {
        return;
    }
    let Some(root) = app_root_dir() else {
        return;
    };
    let tor_exe = root.join("tor").join("tor.exe");
    let torrc = root.join("torrc");
    if !tor_exe.exists() || !torrc.exists() {
        return;
    }
    if let Ok(mut guard) = state.tor_child.lock() {
        if let Some(child) = guard.as_mut() {
            if child.try_wait().ok().flatten().is_none() {
                return;
            }
        }
        if let Ok(child) = Command::new(&tor_exe)
            .args(["-f", &torrc.to_string_lossy()])
            .current_dir(&root)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        {
            *guard = Some(child);
        }
    }
}

fn stop_tor_process(state: &AppState) {
    if let Ok(mut guard) = state.tor_child.lock() {
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

unsafe fn toggle_browser_tunnel(hwnd: HWND, state: &mut AppState) {
    let next = !state.tunnel_flag.load(Ordering::Relaxed);
    state.tunnel_flag.store(next, Ordering::Relaxed);
    save_tunnel_preference(next);

    if next {
        ensure_tor_running(state);
    } else {
        stop_tor_process(state);
    }

    if let Ok(mut s) = state.status.lock() {
        s.tunnel_enabled = next;
        s.tor_ready = next && is_tor_socks_open();
        s.tor_exit_ip = None;
        s.ip_fetching = false;
    }
    poll_privacy_status(hwnd, state);
}

fn poll_privacy_status(hwnd: HWND, state: &mut AppState) {
    let enabled = state.tunnel_flag.load(Ordering::Relaxed);
    if enabled {
        ensure_tor_running(state);
    }
    let tor_ok = enabled && is_tor_socks_ready(state);
    let dns_ok = is_dnscrypt_running();

    let need_ip = {
        let Ok(mut s) = state.status.lock() else {
            return;
        };
        s.tunnel_enabled = enabled;
        s.tor_ready = tor_ok;
        s.dns_encrypted = dns_ok;
        if !enabled || !tor_ok {
            s.tor_exit_ip = None;
            s.ip_fetching = false;
            false
        } else {
            s.tor_exit_ip.is_none() && !s.ip_fetching
        }
    };

    if need_ip {
        trigger_tor_exit_ip_lookup(hwnd, &state.status);
    }

    unsafe {
        refresh_tray_visual(hwnd, state);
        if IsWindowVisible(hwnd).as_bool() {
            let _ = InvalidateRect(hwnd, None, false);
        }
    }
}

fn is_tor_socks_ready(_state: &AppState) -> bool {
    if !is_tor_socks_open() {
        return false;
    }
    if let Some(root) = app_root_dir() {
        let log_path = root.join("tor.log");
        if let Ok(txt) = fs::read_to_string(log_path) {
            return txt.contains("Bootstrapped 100%");
        }
    }
    true
}

/// Starts the lightweight local SOCKS5 router on `127.0.0.1:19080`.
/// - When `tunnel_enabled` is true: forwards cleanly into Tor (`127.0.0.1:19050`).
/// - When `tunnel_enabled` is false: handles RFC 1928 SOCKS5 CONNECT directly (0ms switch, no UAC).
fn start_socks_router(tunnel_enabled: Arc<AtomicBool>) {
    thread::spawn(move || {
        let Ok(listener) = TcpListener::bind(ROUTER_ADDR) else {
            return;
        };
        for stream in listener.incoming().flatten() {
            let flag = Arc::clone(&tunnel_enabled);
            thread::spawn(move || {
                let _ = handle_socks_client(stream, &flag);
            });
        }
    });
}

fn handle_socks_client(mut client: TcpStream, tunnel_enabled: &AtomicBool) -> io::Result<()> {
    let _ = client.set_nodelay(true);
    if tunnel_enabled.load(Ordering::Relaxed) {
        let deadline = Instant::now() + Duration::from_secs(12);
        let upstream = loop {
            match TcpStream::connect_timeout(
                &TOR_SOCKS_ADDR.parse::<SocketAddr>().unwrap(),
                Duration::from_millis(400),
            ) {
                Ok(s) => break s,
                Err(_) if Instant::now() < deadline && tunnel_enabled.load(Ordering::Relaxed) => {
                    thread::sleep(Duration::from_millis(250));
                }
                Err(e) => return Err(e),
            }
        };
        return relay_bidirectional(client, upstream);
    }

    let mut head = [0u8; 2];
    client.read_exact(&mut head)?;
    if head[0] != 0x05 {
        return Ok(());
    }
    let mut methods = vec![0u8; head[1] as usize];
    client.read_exact(&mut methods)?;
    client.write_all(&[0x05, 0x00])?;

    let mut req = [0u8; 4];
    client.read_exact(&mut req)?;
    if req[0] != 0x05 || req[1] != 0x01 {
        let _ = client.write_all(&[0x05, 0x07, 0x00, 0x01, 0, 0, 0, 0, 0, 0]);
        return Ok(());
    }

    let target = parse_socks5_target(&mut client, req[3])?;
    let upstream = match connect_target_direct(&target) {
        Ok(s) => s,
        Err(_) => {
            let _ = client.write_all(&[0x05, 0x05, 0x00, 0x01, 0, 0, 0, 0, 0, 0]);
            return Ok(());
        }
    };
    client.write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0])?;
    relay_bidirectional(client, upstream)
}

#[derive(Debug, PartialEq, Eq)]
enum SocksTarget {
    Addr(SocketAddr),
    Domain(String, u16),
}

fn parse_socks5_target<R: Read>(reader: &mut R, atyp: u8) -> io::Result<SocksTarget> {
    match atyp {
        0x01 => {
            let mut buf = [0u8; 6];
            reader.read_exact(&mut buf)?;
            let ip = std::net::Ipv4Addr::new(buf[0], buf[1], buf[2], buf[3]);
            let port = u16::from_be_bytes([buf[4], buf[5]]);
            Ok(SocksTarget::Addr(SocketAddr::from((ip, port))))
        }
        0x03 => {
            let mut len = [0u8; 1];
            reader.read_exact(&mut len)?;
            let mut dom = vec![0u8; len[0] as usize];
            reader.read_exact(&mut dom)?;
            let mut pbuf = [0u8; 2];
            reader.read_exact(&mut pbuf)?;
            let host = String::from_utf8_lossy(&dom).to_string();
            let port = u16::from_be_bytes(pbuf);
            Ok(SocksTarget::Domain(host, port))
        }
        0x04 => {
            let mut buf = [0u8; 18];
            reader.read_exact(&mut buf)?;
            let mut ip_bytes = [0u8; 16];
            ip_bytes.copy_from_slice(&buf[..16]);
            let ip = std::net::Ipv6Addr::from(ip_bytes);
            let port = u16::from_be_bytes([buf[16], buf[17]]);
            Ok(SocksTarget::Addr(SocketAddr::from((ip, port))))
        }
        _ => Err(io::Error::new(io::ErrorKind::InvalidData, "unsupported atyp")),
    }
}

fn connect_target_direct(target: &SocksTarget) -> io::Result<TcpStream> {
    match target {
        SocksTarget::Addr(sa) => TcpStream::connect_timeout(sa, Duration::from_secs(10)),
        SocksTarget::Domain(host, port) => {
            let addrs: Vec<SocketAddr> = (host.as_str(), *port).to_socket_addrs()?.collect();
            let mut last_err = io::Error::new(io::ErrorKind::NotFound, "no address");
            for sa in addrs {
                match TcpStream::connect_timeout(&sa, Duration::from_secs(10)) {
                    Ok(s) => return Ok(s),
                    Err(e) => last_err = e,
                }
            }
            Err(last_err)
        }
    }
}

fn relay_bidirectional(mut a: TcpStream, mut b: TcpStream) -> io::Result<()> {
    let _ = a.set_nodelay(true);
    let _ = b.set_nodelay(true);
    let mut a_read = a.try_clone()?;
    let mut b_write = b.try_clone()?;
    let t = thread::spawn(move || {
        let _ = io::copy(&mut a_read, &mut b_write);
        let _ = b_write.shutdown(Shutdown::Write);
    });
    let _ = io::copy(&mut b, &mut a);
    let _ = a.shutdown(Shutdown::Write);
    let _ = t.join();
    Ok(())
}

fn trigger_tor_exit_ip_lookup(hwnd: HWND, shared: &Arc<Mutex<PrivacyStatus>>) {
    if let Ok(mut s) = shared.lock() {
        if s.ip_fetching {
            return;
        }
        s.ip_fetching = true;
    }
    let st = Arc::clone(shared);
    let hwnd_raw = hwnd.0 as isize;

    thread::spawn(move || {
        let out = Command::new("curl.exe")
            .args([
                "-s",
                "--max-time",
                "10",
                "--socks5-hostname",
                TOR_SOCKS_ADDR,
                "https://check.torproject.org/api/ip",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        let found_ip = out
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| extract_tor_ip(&String::from_utf8_lossy(&o.stdout)));

        if let Ok(mut s) = st.lock() {
            s.ip_fetching = false;
            if s.tunnel_enabled && s.tor_ready {
                s.tor_exit_ip = found_ip;
            }
        }
        unsafe {
            let _ = PostMessageW(
                HWND(hwnd_raw as *mut _),
                WM_APP_STATUS_UPDATED,
                WPARAM(0),
                LPARAM(0),
            );
        }
    });
}

fn extract_tor_ip(json: &str) -> Option<String> {
    if !json.contains("\"IsTor\":true") {
        return None;
    }
    let key = "\"IP\":\"";
    let start = json.find(key)? + key.len();
    let end = json[start..].find('"')?;
    let ip = json[start..start + end].trim();
    if ip.is_empty() {
        None
    } else {
        Some(ip.to_string())
    }
}

fn is_dnscrypt_running() -> bool {
    unsafe {
        let Ok(scm) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT) else {
            return false;
        };
        let Ok(svc) = OpenServiceW(scm, w!("dnscrypt-proxy"), SERVICE_QUERY_STATUS) else {
            let _ = CloseServiceHandle(scm);
            return false;
        };
        let mut status = SERVICE_STATUS::default();
        let ok = QueryServiceStatus(svc, &mut status).is_ok()
            && status.dwCurrentState == SERVICE_RUNNING;
        let _ = CloseServiceHandle(svc);
        let _ = CloseServiceHandle(scm);
        ok
    }
}

fn is_tor_socks_open() -> bool {
    let addr: SocketAddr = TOR_SOCKS_ADDR.parse().unwrap();
    TcpStream::connect_timeout(&addr, Duration::from_millis(60)).is_ok()
}

unsafe fn show_flyout(hwnd: HWND) {
    let mut wa = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    let _ = SystemParametersInfoW(
        SPI_GETWORKAREA,
        0,
        Some(&mut wa as *mut RECT as *mut _),
        Default::default(),
    );
    let x = (wa.right - FLYOUT_WIDTH - 12).max(wa.left + 8);
    let y = (wa.bottom - FLYOUT_HEIGHT - 12).max(wa.top + 8);
    let _ = SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        x,
        y,
        FLYOUT_WIDTH,
        FLYOUT_HEIGHT,
        SWP_SHOWWINDOW,
    );
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    let _ = InvalidateRect(hwnd, None, false);
}

unsafe fn show_context_menu(hwnd: HWND, state: &AppState) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    let enabled = state.tunnel_flag.load(Ordering::Relaxed);
    let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN, w!("Open ZeroCloud Status"));
    let _ = AppendMenuW(
        menu,
        MF_STRING | if enabled { MF_CHECKED } else { MF_UNCHECKED },
        CMD_TOGGLE_TUNNEL,
        w!("Browser 3-Hop Tunnel (Brave / Chrome / Firefox)"),
    );
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    let auto_flag = if state.autostart { MF_CHECKED } else { MF_UNCHECKED };
    let _ = AppendMenuW(menu, MF_STRING | auto_flag, CMD_AUTOSTART, w!("Start with Windows"));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT, w!("Exit ZeroCloud Tray"));

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenu(menu, TPM_RIGHTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, None);
    let _ = DestroyMenu(menu);
}

unsafe fn refresh_tray_visual(hwnd: HWND, state: &mut AppState) {
    let mode = state
        .status
        .lock()
        .map(|s| s.visual_mode())
        .unwrap_or(ShieldMode::Warning);
    if mode != state.last_mode {
        state.last_mode = mode;
        rebuild_tray_icon(hwnd, state);
    } else {
        add_or_update_tray(hwnd, state, false);
    }
}

unsafe fn rebuild_tray_icon(hwnd: HWND, state: &mut AppState) {
    let mode = state
        .status
        .lock()
        .map(|s| s.visual_mode())
        .unwrap_or(ShieldMode::Warning);
    let new_icon = create_shield_icon(tray_icon_size(), mode);
    if new_icon.0.is_null() {
        return;
    }
    let old = state.tray_icon;
    state.tray_icon = new_icon;
    add_or_update_tray(hwnd, state, false);
    if !old.0.is_null() {
        let _ = DestroyIcon(old);
    }
}

unsafe fn add_or_update_tray(hwnd: HWND, state: &AppState, is_add: bool) {
    let st = state.status.lock().map(|g| g.clone()).unwrap_or(PrivacyStatus {
        tunnel_enabled: true,
        tor_ready: false,
        dns_encrypted: false,
        tor_exit_ip: None,
        ip_fetching: false,
    });
    let tip_str = match st.visual_mode() {
        ShieldMode::TunnelConnected => match &st.tor_exit_ip {
            Some(ip) => format!("ZeroCloud: Browsers Protected ({ip})"),
            None => "ZeroCloud: Normal Browsers Protected (3-Hop)".to_string(),
        },
        ShieldMode::TunnelConnecting => "ZeroCloud: Connecting 3-Hop Browser Tunnel...".to_string(),
        ShieldMode::DirectDnsOnly => "ZeroCloud: Browser Tunnel OFF (Encrypted DNS ON)".to_string(),
        ShieldMode::Warning => "ZeroCloud: Check DNS / Tunnel Status".to_string(),
    };

    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_APP_TRAY;
    nid.hIcon = state.tray_icon;
    let tip: Vec<u16> = tip_str.encode_utf16().collect();
    let len = tip.len().min(nid.szTip.len() - 1);
    nid.szTip[..len].copy_from_slice(&tip[..len]);

    if is_add {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    } else if !Shell_NotifyIconW(NIM_MODIFY, &nid).as_bool() {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

unsafe fn remove_tray(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_ID;
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn paint_flyout(hwnd: HWND, state: &mut AppState) {
    let mut ps = PAINTSTRUCT::default();
    let hdc_win = BeginPaint(hwnd, &mut ps);
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let w = (rc.right - rc.left).max(1);
    let h = (rc.bottom - rc.top).max(1);

    let hdc = CreateCompatibleDC(hdc_win);
    let hbm = CreateCompatibleBitmap(hdc_win, w, h);
    let old_bm = SelectObject(hdc, hbm);
    SetBkMode(hdc, TRANSPARENT);

    let bg = CreateSolidBrush(COL_BG);
    FillRect(hdc, &rc, bg);
    let _ = DeleteObject(bg);

    let f_title = make_font(-16, FW_SEMIBOLD.0 as i32);
    let f_card = make_font(-13, FW_SEMIBOLD.0 as i32);
    let f_sub = make_font(-12, FW_NORMAL.0 as i32);
    let f_small = make_font(-11, FW_MEDIUM.0 as i32);
    let f_btn = make_font(-13, FW_BOLD.0 as i32);

    state.hits.clear();

    let st = state.status.lock().map(|g| g.clone()).unwrap_or(PrivacyStatus {
        tunnel_enabled: true,
        tor_ready: false,
        dns_encrypted: false,
        tor_exit_ip: None,
        ip_fetching: false,
    });

    SelectObject(hdc, f_title);
    draw_text(
        hdc,
        "ZeroCloud Privacy",
        RECT { left: 16, top: 12, right: 240, bottom: 34 },
        COL_TEXT,
        DT_LEFT.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
    );
    SelectObject(hdc, f_small);
    draw_text(
        hdc,
        "All Normal Browsers Private • Antigravity Direct",
        RECT { left: 16, top: 34, right: 320, bottom: 50 },
        COL_MUTED,
        DT_LEFT.0 | DT_SINGLELINE.0,
    );

    let refresh_r = RECT { left: w - 44, top: 14, right: w - 16, bottom: 38 };
    fill_round_rect(hdc, refresh_r, 10, COL_PILL, Some(COL_BORDER));
    draw_text(hdc, "↻", refresh_r, COL_TEXT, DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0);
    state.hits.push((refresh_r, HitAction::RefreshNow));

    let (row1_sub, row1_badge, row1_bg, row1_fg) = if st.tunnel_enabled {
        if st.tor_ready {
            let sub = match &st.tor_exit_ip {
                Some(ip) => format!("Hidden Exit IP: {ip} (Wi-Fi Blind)"),
                None if st.ip_fetching => "Verifying 3-hop exit IP...".to_string(),
                None => "3-hop tunnel active on 127.0.0.1:19080".to_string(),
            };
            (sub, "CONNECTED", COL_BLUE_BG, COL_BLUE_FG)
        } else {
            (
                "Bootstrapping 3-hop Tor circuit...".to_string(),
                "CONNECTING",
                COL_AMBER_BG,
                COL_AMBER_FG,
            )
        }
    } else {
        (
            "Tunnel paused (normal browsers direct)".to_string(),
            "PAUSED",
            COL_PILL,
            COL_MUTED,
        )
    };
    draw_status_row(
        hdc,
        f_card,
        f_sub,
        f_small,
        RECT { left: 14, top: 58, right: w - 14, bottom: 112 },
        "Normal Browsers (Brave / Chrome / Firefox)",
        &row1_sub,
        row1_badge,
        row1_bg,
        row1_fg,
    );

    draw_status_row(
        hdc,
        f_card,
        f_sub,
        f_small,
        RECT { left: 14, top: 120, right: w - 14, bottom: 174 },
        "System Apps & Antigravity IDE",
        if st.dns_encrypted {
            "Direct IP (No Logout) • Quad9 Anonymized DNS"
        } else {
            "Direct IP • dnscrypt-proxy service stopped"
        },
        if st.dns_encrypted { "PROTECTED" } else { "DIRECT" },
        if st.dns_encrypted { COL_GREEN_BG } else { COL_RED_BG },
        if st.dns_encrypted { COL_GREEN_FG } else { COL_RED_FG },
    );

    SelectObject(hdc, f_small);
    draw_text(
        hdc,
        "Any normal Brave/Chrome/Firefox tab hides sites from Wi-Fi.",
        RECT { left: 16, top: 182, right: w - 16, bottom: 200 },
        COL_MUTED,
        DT_LEFT.0 | DT_VCENTER.0 | DT_SINGLELINE.0 | DT_END_ELLIPSIS.0,
    );

    let btn_r = RECT { left: 14, top: 208, right: w - 14, bottom: 248 };
    fill_round_rect(
        hdc,
        btn_r,
        12,
        if st.tunnel_enabled { COL_BTN_DANGER } else { COL_BTN_PRIMARY },
        Some(if st.tunnel_enabled { COL_BORDER } else { COL_BTN_PRIMARY }),
    );
    SelectObject(hdc, f_btn);
    draw_text(
        hdc,
        if st.tunnel_enabled {
            "Pause Browser Tunnel (Switch Direct)"
        } else {
            "Turn Browser Tunnel ON (3-Hop Privacy)"
        },
        btn_r,
        COL_TEXT,
        DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
    );
    state.hits.push((btn_r, HitAction::ToggleTunnel));

    let ram_label = match current_ram_mb() {
        Some(mb) => format!("ZeroCloud Router • {:.1} MB RAM", mb),
        None => "ZeroCloud Router".to_string(),
    };
    SelectObject(hdc, f_small);
    draw_text(
        hdc,
        &ram_label,
        RECT { left: 16, top: h - 42, right: w - 142, bottom: h - 10 },
        COL_MUTED,
        DT_LEFT.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
    );

    let auto_r = RECT { left: w - 134, top: h - 40, right: w - 14, bottom: h - 12 };
    fill_round_rect(
        hdc,
        auto_r,
        10,
        if state.autostart { COL_PILL_ACTIVE } else { COL_PILL },
        Some(if state.autostart { COL_BTN_PRIMARY } else { COL_BORDER }),
    );
    draw_text(
        hdc,
        if state.autostart { "Auto-Start: ON" } else { "Auto-Start: OFF" },
        auto_r,
        if state.autostart { COL_TEXT } else { COL_MUTED },
        DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0,
    );
    state.hits.push((auto_r, HitAction::ToggleAutostart));

    let _ = BitBlt(hdc_win, 0, 0, w, h, hdc, 0, 0, SRCCOPY);

    let _ = DeleteObject(f_title);
    let _ = DeleteObject(f_card);
    let _ = DeleteObject(f_sub);
    let _ = DeleteObject(f_small);
    let _ = DeleteObject(f_btn);
    SelectObject(hdc, old_bm);
    let _ = DeleteObject(hbm);
    let _ = DeleteDC(hdc);
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn draw_status_row(
    hdc: HDC,
    f_card: windows::Win32::Graphics::Gdi::HFONT,
    f_sub: windows::Win32::Graphics::Gdi::HFONT,
    f_small: windows::Win32::Graphics::Gdi::HFONT,
    r: RECT,
    title: &str,
    subtitle: &str,
    badge: &str,
    badge_bg: COLORREF,
    badge_fg: COLORREF,
) {
    fill_round_rect(hdc, r, 12, COL_CARD, Some(COL_BORDER));
    SelectObject(hdc, f_card);
    draw_text(
        hdc,
        title,
        RECT { left: r.left + 12, top: r.top + 8, right: r.right - 102, bottom: r.top + 28 },
        COL_TEXT,
        DT_LEFT.0 | DT_VCENTER.0 | DT_SINGLELINE.0 | DT_END_ELLIPSIS.0,
    );
    SelectObject(hdc, f_sub);
    draw_text(
        hdc,
        subtitle,
        RECT { left: r.left + 12, top: r.top + 28, right: r.right - 12, bottom: r.top + 48 },
        COL_MUTED,
        DT_LEFT.0 | DT_VCENTER.0 | DT_SINGLELINE.0 | DT_END_ELLIPSIS.0,
    );

    let badge_r = RECT { left: r.right - 96, top: r.top + 9, right: r.right - 10, bottom: r.top + 27 };
    fill_round_rect(hdc, badge_r, 8, badge_bg, None);
    SelectObject(hdc, f_small);
    draw_text(hdc, badge, badge_r, badge_fg, DT_CENTER.0 | DT_VCENTER.0 | DT_SINGLELINE.0);
}

unsafe fn make_font(height: i32, weight: i32) -> windows::Win32::Graphics::Gdi::HFONT {
    CreateFontW(
        height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        OUT_DEFAULT_PRECIS.0 as u32,
        CLIP_DEFAULT_PRECIS.0 as u32,
        5,
        DEFAULT_PITCH.0 as u32,
        w!("Segoe UI"),
    )
}

unsafe fn fill_round_rect(hdc: HDC, r: RECT, radius: i32, fill: COLORREF, border: Option<COLORREF>) {
    let brush: HBRUSH = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border.unwrap_or(fill));
    let old_b = SelectObject(hdc, brush);
    let old_p = SelectObject(hdc, pen);
    let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    let _ = DeleteObject(brush);
    let _ = DeleteObject(pen);
}

unsafe fn draw_text(hdc: HDC, text: &str, mut rect: RECT, color: COLORREF, flags: u32) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    SetTextColor(hdc, color);
    let _ = DrawTextW(
        hdc,
        &mut wide,
        &mut rect,
        windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT(
            flags | windows::Win32::Graphics::Gdi::DT_NOPREFIX.0,
        ),
    );
}

fn pt_in_rect(r: &RECT, p: POINT) -> bool {
    p.x >= r.left && p.x <= r.right && p.y >= r.top && p.y <= r.bottom
}

fn tray_icon_size() -> i32 {
    unsafe { GetSystemMetrics(SM_CXSMICON).clamp(16, 64) }
}

fn query_hkcu_dword(subkey: &str, val_name: &str) -> Option<u32> {
    let k: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let v: Vec<u16> = val_name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let mut data = 0u32;
        let mut len = size_of::<u32>() as u32;
        let mut ty = REG_VALUE_TYPE::default();
        let res = RegQueryValueExW(
            hkey,
            PCWSTR(v.as_ptr()),
            None,
            Some(&mut ty),
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut len),
        );
        let _ = RegCloseKey(hkey);
        if res.is_ok() && ty == REG_DWORD {
            Some(data)
        } else {
            None
        }
    }
}

fn detect_tray_fg_rgb() -> (u8, u8, u8) {
    if let Some(flags) = query_hkcu_dword("Control Panel\\Accessibility\\HighContrast", "Flags") {
        if (flags & 1) != 0 {
            let c = unsafe { GetSysColor(COLOR_WINDOWTEXT) };
            return ((c & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, ((c >> 16) & 0xFF) as u8);
        }
    }
    let light = query_hkcu_dword(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        "SystemUsesLightTheme",
    )
    .unwrap_or(0)
        != 0;
    if light { (17, 17, 17) } else { (255, 255, 255) }
}

fn render_shield_pixels(size: i32, mode: ShieldMode, fg: (u8, u8, u8)) -> Vec<u32> {
    let s = size.max(16) as f32;
    let mut px = vec![0u32; (size * size) as usize];
    let (accent, stroke_rgb) = match mode {
        ShieldMode::TunnelConnected => ((56u8, 189u8, 248u8), (56u8, 189u8, 248u8)),
        ShieldMode::TunnelConnecting => ((245u8, 182u8, 66u8), fg),
        ShieldMode::DirectDnsOnly => ((74u8, 222u8, 128u8), fg),
        ShieldMode::Warning => ((248u8, 113u8, 113u8), (248u8, 113u8, 113u8)),
    };
    let half_w = (0.5 * (s * 0.11).max(1.5)) / s;
    let aa = 0.7 / s;

    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / s;
            let v = (y as f32 + 0.5) / s;

            let sx = (u - 0.5).abs();
            let top_y = 0.14;
            let mid_y = 0.52;
            let bot_y = 0.88;
            let max_w = if v <= mid_y {
                0.34
            } else {
                0.34 * (1.0 - ((v - mid_y) / (bot_y - mid_y)).clamp(0.0, 1.0))
            };

            let d_outer = if v < top_y {
                (top_y - v).hypot((sx - 0.34).max(0.0))
            } else if v > bot_y {
                (v - bot_y).hypot(sx)
            } else {
                (sx - max_w).abs().min((v - top_y).abs().max((sx - 0.34).max(0.0)))
            } - half_w;

            let d_dot = ((u - 0.5).hypot(v - 0.48)) - 0.14;
            let a_ring = ((0.5 * aa - d_outer) / aa).clamp(0.0, 1.0);
            let a_dot = ((0.5 * aa - d_dot) / aa).clamp(0.0, 1.0);

            let (r, g, b, a_f) = if a_dot >= a_ring && a_dot > 0.0 {
                (accent.0, accent.1, accent.2, a_dot)
            } else {
                (stroke_rgb.0, stroke_rgb.1, stroke_rgb.2, a_ring)
            };
            let a = (a_f * 255.0).round() as u32;
            if a > 0 {
                let pr = (r as u32 * a + 127) / 255;
                let pg = (g as u32 * a + 127) / 255;
                let pb = (b as u32 * a + 127) / 255;
                px[(y * size + x) as usize] = (a << 24) | (pr << 16) | (pg << 8) | pb;
            }
        }
    }
    px
}

unsafe fn create_shield_icon(size: i32, mode: ShieldMode) -> HICON {
    let mut bmi: BITMAPINFO = zeroed();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = size;
    bmi.bmiHeader.biHeight = -size;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB.0;

    let mut pixels_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
    let Ok(hbm_color) =
        CreateDIBSection(HDC::default(), &bmi, DIB_RGB_COLORS, &mut pixels_ptr, None, 0)
    else {
        return HICON::default();
    };
    let mask_stride = ((size + 15) / 16) * 2;
    let zero_mask = vec![0u8; (mask_stride * size) as usize];
    let hbm_mask = CreateBitmap(size, size, 1, 1, Some(zero_mask.as_ptr() as *const _));

    if !pixels_ptr.is_null() {
        let fg = detect_tray_fg_rgb();
        let rendered = render_shield_pixels(size, mode, fg);
        let dst = std::slice::from_raw_parts_mut(pixels_ptr as *mut u32, rendered.len());
        dst.copy_from_slice(&rendered);
    }

    let ii = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    let icon = CreateIconIndirect(&ii).unwrap_or_default();
    let _ = DeleteObject(hbm_color);
    let _ = DeleteObject(hbm_mask);
    icon
}

fn current_ram_mb() -> Option<f64> {
    unsafe {
        let mut pmc = PROCESS_MEMORY_COUNTERS_EX {
            cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..zeroed()
        };
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS,
            pmc.cb,
        )
        .ok()?;
        Some(pmc.PrivateUsage as f64 / (1024.0 * 1024.0))
    }
}

fn run_key_w() -> Vec<u16> {
    "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0"
        .encode_utf16()
        .collect()
}

fn run_val_w() -> Vec<u16> {
    "ZeroCloudTray\0".encode_utf16().collect()
}

fn is_autostart_enabled() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(run_key_w().as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let ok = RegQueryValueExW(hkey, PCWSTR(run_val_w().as_ptr()), None, None, None, None).is_ok();
        let _ = RegCloseKey(hkey);
        ok
    }
}

fn toggle_autostart(enable: bool) -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(run_key_w().as_ptr()), 0, KEY_WRITE, &mut hkey).is_err() {
            return false;
        }
        let ok = if enable {
            if let Ok(exe) = std::env::current_exe() {
                let cmd: Vec<u16> = format!("\"{}\"\0", exe.display()).encode_utf16().collect();
                let bytes = std::slice::from_raw_parts(cmd.as_ptr() as *const u8, cmd.len() * 2);
                RegSetValueExW(hkey, PCWSTR(run_val_w().as_ptr()), 0, REG_SZ, Some(bytes)).is_ok()
            } else {
                false
            }
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(run_val_w().as_ptr()));
            false
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn parses_tor_exit_ip_only_when_istor_true() {
        assert_eq!(
            extract_tor_ip(r#"{"IsTor":true,"IP":"185.220.101.15"}"#),
            Some("185.220.101.15".to_string())
        );
        assert_eq!(
            extract_tor_ip(r#"{"IsTor":false,"IP":"122.161.168.238"}"#),
            None
        );
    }

    #[test]
    fn parses_socks5_domain_and_ipv4_targets() {
        let mut dom = Cursor::new(vec![11, b'e', b'x', b'a', b'm', b'p', b'l', b'e', b'.', b'c', b'o', b'm', 0x01, 0xBB]);
        assert_eq!(
            parse_socks5_target(&mut dom, 0x03).unwrap(),
            SocksTarget::Domain("example.com".to_string(), 443)
        );
        let mut v4 = Cursor::new(vec![1, 2, 3, 4, 0x00, 0x50]);
        assert_eq!(
            parse_socks5_target(&mut v4, 0x01).unwrap(),
            SocksTarget::Addr("1.2.3.4:80".parse().unwrap())
        );
    }

    #[test]
    fn shield_renders_distinct_modes_with_transparent_corners() {
        for size in [16, 24, 32] {
            let a = render_shield_pixels(size, ShieldMode::DirectDnsOnly, (255, 255, 255));
            let b = render_shield_pixels(size, ShieldMode::TunnelConnected, (255, 255, 255));
            assert_eq!(a[0] >> 24, 0);
            assert_ne!(a, b);
            assert!(a.iter().filter(|&&p| (p >> 24) >= 200).count() > size as usize);
        }
    }
}
