//! Bandeja del sistema. Los programas envían sus iconos a la primera ventana "Shell_TrayWnd";
//! ponemos una delante de la del Explorador, tomamos nota y le reenviamos todo.
use crate::taskbar::real_tray;
use crate::windows_list::{icon_pixels, window_pid, Pixels};
use std::cell::RefCell;
use std::ffi::c_void;
use windows::core::{w, GUID};
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone)]
pub struct TrayIcon {
    pub hwnd: isize,
    pub uid: u32,
    guid: Option<GUID>,
    callback: u32,
    version: u32,
    pub tip: String,
    pub pixels: Option<Pixels>,
    hidden: bool,
}

#[derive(Default)]
struct Store {
    icons: Vec<TrayIcon>,
    changed: bool,
    host: isize,
    /// Dónde decir que está el icono cuando la app lo pregunta.
    anchor: RECT,
}

thread_local!(static STORE: RefCell<Store> = RefCell::new(Store::default()));

#[repr(C)]
#[derive(Clone, Copy)]
struct Nid32 {
    size: u32,
    hwnd: u32,
    uid: u32,
    flags: u32,
    callback: u32,
    icon: u32,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid: GUID,
    balloon: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct TrayData {
    magic: u32,
    message: u32,
    nid: Nid32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct IconId {
    magic: u32,
    message: u32,
    size: u32,
    pad: u32,
    hwnd: u32,
    uid: u32,
    guid: GUID,
}

fn read<T: Copy>(cds: &COPYDATASTRUCT) -> T {
    // La estructura puede llegar más corta en programas antiguos: el resto queda a cero.
    unsafe {
        let mut v = std::mem::zeroed::<T>();
        let n = (cds.cbData as usize).min(size_of::<T>());
        std::ptr::copy_nonoverlapping(cds.lpData as *const u8, &mut v as *mut T as *mut u8, n);
        v
    }
}

fn wide(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}

/// Devuelve true si el mensaje era válido para nosotros.
fn on_notify(d: &TrayData) -> bool {
    let n = &d.nid;
    let hwnd = n.hwnd as i32 as isize;
    let guid = (n.flags & 0x20 != 0).then_some(n.guid);
    let alive = unsafe { IsWindow(Some(HWND(hwnd as *mut c_void))).as_bool() };
    STORE.with_borrow_mut(|s| {
        let pos = s.icons.iter().position(|i| match (guid, i.guid) {
            (Some(a), Some(b)) => a == b,
            _ => i.hwnd == hwnd && i.uid == n.uid,
        });
        match d.message {
            0 | 1 => {
                let new = pos.is_none();
                if new && !alive {
                    return false;
                }
                let idx = pos.unwrap_or_else(|| {
                    s.icons.push(TrayIcon {
                        hwnd,
                        uid: n.uid,
                        guid,
                        callback: 0,
                        version: 0,
                        tip: String::new(),
                        pixels: None,
                        hidden: false,
                    });
                    s.icons.len() - 1
                });
                let i = &mut s.icons[idx];
                i.hwnd = hwnd;
                i.uid = n.uid;
                if n.flags & 1 != 0 {
                    i.callback = n.callback;
                }
                if n.flags & 2 != 0 {
                    i.pixels = icon_pixels(HICON(n.icon as i32 as isize as *mut c_void), 32);
                }
                if n.flags & 4 != 0 {
                    i.tip = wide(&n.tip);
                }
                if n.flags & 8 != 0 && n.state_mask & 1 != 0 {
                    i.hidden = n.state & 1 != 0;
                }
                s.changed = true;
                true
            }
            2 => {
                if let Some(p) = pos {
                    s.icons.remove(p);
                    s.changed = true;
                }
                pos.is_some()
            }
            4 => {
                if let Some(p) = pos {
                    s.icons[p].version = n.version;
                }
                pos.is_some()
            }
            _ => false,
        }
    })
}

#[repr(C)]
#[derive(Clone, Copy)]
struct BarData {
    size: u32,
    hwnd: u32,
    callback: u32,
    edge: u32,
    rc: RECT,
    lparam: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct BarMsg {
    data: BarData,
    message: u32,
    pad: u32,
    shared: u64,
    pid: u32,
    pad2: u32,
}

/// Reserva de espacio en pantalla. No basta con reenviarla: la memoria de respuesta va dirigida a
/// nuestro proceso. Se repite la petición ante el Explorador y se copia el resultado.
fn on_appbar(m: BarMsg) -> LRESULT {
    use windows::Win32::UI::Shell::*;
    let host = HWND(STORE.with_borrow(|s| s.host) as *mut c_void);
    let mut d = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: HWND(m.data.hwnd as i32 as isize as *mut c_void),
        uCallbackMessage: m.data.callback,
        uEdge: m.data.edge,
        rc: m.data.rc,
        lParam: LPARAM(m.data.lparam as isize),
    };
    unsafe {
        let f = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        // Apartarse un instante para que la petición llegue a la barra auténtica.
        let _ = SetWindowPos(host, Some(HWND_BOTTOM), 0, 0, 0, 0, f);
        let direct = FindWindowW(w!("Shell_TrayWnd"), None).is_ok_and(|t| t != host);
        let r = if direct { SHAppBarMessage(m.message, &mut d) } else { 0 };
        let _ = SetWindowPos(host, Some(HWND_TOPMOST), 0, 0, 0, 0, f);
        if direct && m.shared != 0 {
            let p = SHLockShared(HANDLE(m.shared as *mut c_void), m.pid) as *mut BarData;
            if !p.is_null() {
                (*p).edge = d.uEdge;
                (*p).rc = d.rc;
                (*p).lparam = d.lParam.0 as i64;
                let _ = SHUnlockShared(p as *const c_void);
            }
        }
        LRESULT(r as isize)
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let forward = |timeout: u32| {
        let mut r = 0usize;
        if let Some(t) = real_tray() {
            SendMessageTimeoutW(t, msg, w, l, SMTO_ABORTIFHUNG, timeout, Some(&mut r));
        }
        LRESULT(r as isize)
    };
    match msg {
        WM_COPYDATA if l.0 != 0 => {
            let cds = &*(l.0 as *const COPYDATASTRUCT);
            if cds.dwData == 1 && !cds.lpData.is_null() {
                let ours = on_notify(&read::<TrayData>(cds));
                let r = forward(2000);
                return if ours { LRESULT(1) } else { r };
            }
            if cds.dwData == 3 && !cds.lpData.is_null() {
                let id: IconId = read(cds);
                let hit = STORE.with_borrow(|s| {
                    s.icons
                        .iter()
                        .any(|i| i.guid == Some(id.guid) || (i.hwnd == id.hwnd as i32 as isize && i.uid == id.uid))
                        .then_some(s.anchor)
                });
                if let Some(r) = hit {
                    let (x, y) = if id.message == 1 { (r.left, r.top) } else { (r.right, r.bottom) };
                    return LRESULT(((y as u32) << 16 | (x as u32 & 0xffff)) as i32 as isize);
                }
            }
            if cds.dwData == 0 && cds.cbData as usize == size_of::<BarMsg>() && !cds.lpData.is_null() {
                return on_appbar(read(cds));
            }
            forward(2000)
        }
        WM_ACTIVATEAPP | WM_COMMAND => forward(500),
        m if m >= WM_USER => forward(500),
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

pub fn start() {
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        for (name, p) in [(w!("Shell_TrayWnd"), true), (w!("TrayNotifyWnd"), false)] {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(if p { proc } else { DefWindowProcW_ }),
                hInstance: inst,
                lpszClassName: name,
                ..Default::default()
            });
        }
        let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let Ok(hw) = CreateWindowExW(ex, w!("Shell_TrayWnd"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)
        else {
            return;
        };
        let _ = CreateWindowExW(
            WINDOW_EX_STYLE(0), w!("TrayNotifyWnd"), None, WS_CHILD, 0, 0, 0, 0, Some(hw), None, Some(inst), None,
        );
        let _ = ChangeWindowMessageFilterEx(hw, WM_COPYDATA, MSGFLT_ALLOW, None);
        STORE.with_borrow_mut(|s| s.host = hw.0 as isize);
        keep_first();
        announce();
    }
}

#[allow(non_snake_case)]
unsafe extern "system" fn DefWindowProcW_(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}

/// Pide a los programas que vuelvan a registrar sus iconos.
pub fn announce() {
    unsafe {
        let m = RegisterWindowMessageW(w!("TaskbarCreated"));
        let _ = SendNotifyMessageW(HWND_BROADCAST, m, WPARAM(0), LPARAM(0));
    }
}

/// Nuestra ventana debe seguir por delante de la del Explorador.
pub fn keep_first() {
    let host = STORE.with_borrow(|s| s.host);
    if host == 0 {
        return;
    }
    unsafe {
        let hw = HWND(host as *mut c_void);
        if FindWindowW(w!("Shell_TrayWnd"), None).is_ok_and(|f| f != hw) {
            let _ = SetWindowPos(hw, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

pub fn stop() {
    let host = STORE.with_borrow_mut(|s| std::mem::take(&mut s.host));
    if host != 0 {
        unsafe {
            let _ = DestroyWindow(HWND(host as *mut c_void));
        }
    }
}

pub fn set_anchor(r: RECT) {
    STORE.with_borrow_mut(|s| s.anchor = r);
}

pub fn take_changed() -> bool {
    STORE.with_borrow_mut(|s| std::mem::take(&mut s.changed))
}

/// Volumen, red y batería de Windows: el dock ya los muestra por su cuenta.
fn is_system(i: &TrayIcon) -> bool {
    i.guid.is_some_and(|g| (0x7820ae73..=0x7820ae75).contains(&g.data1))
}

pub fn icons() -> Vec<TrayIcon> {
    STORE.with_borrow_mut(|s| {
        s.icons.retain(|i| unsafe { IsWindow(Some(HWND(i.hwnd as *mut c_void))).as_bool() });
        s.icons.iter().filter(|i| !i.hidden && i.pixels.is_some() && !is_system(i)).cloned().collect()
    })
}

#[derive(Clone, Copy, PartialEq)]
pub enum Click {
    Left,
    Right,
    Double,
}

pub fn click(i: &TrayIcon, c: Click, x: i32, y: i32) {
    if i.callback == 0 {
        return;
    }
    let hw = HWND(i.hwnd as *mut c_void);
    let send = |ev: u32| unsafe {
        let (w, l) = if i.version >= 4 {
            ((y as u32 as usize & 0xffff) << 16 | (x as u32 as usize & 0xffff), (i.uid << 16 | ev & 0xffff) as i32 as isize)
        } else {
            (i.uid as usize, ev as isize)
        };
        let _ = SendNotifyMessageW(hw, i.callback, WPARAM(w), LPARAM(l));
    };
    unsafe {
        // Sin esto, el menú de la app no se cerraría al pulsar fuera.
        let _ = AllowSetForegroundWindow(window_pid(hw));
    }
    match c {
        Click::Left => {
            send(WM_LBUTTONDOWN);
            send(WM_LBUTTONUP);
            if i.version >= 3 {
                send(WM_USER); // NIN_SELECT
            }
        }
        Click::Double => {
            send(WM_LBUTTONDBLCLK);
            send(WM_LBUTTONUP);
        }
        Click::Right => {
            send(WM_RBUTTONDOWN);
            send(WM_RBUTTONUP);
            if i.version >= 3 {
                send(WM_CONTEXTMENU);
            }
        }
    }
}
