//! Oculta la barra de Windows, la restaura y reserva el espacio del dock.
use crate::config::data_dir;
use crate::windows_list::window_pid;
use std::path::PathBuf;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const APPBAR_MSG: u32 = WM_APP + 10;

/// Existe mientras la barra está oculta; guarda su estado original.
fn state_file() -> PathBuf {
    data_dir().join("taskbar.state")
}

/// La barra principal del Explorador (no la ventana homónima de nuestra bandeja).
pub fn real_tray() -> Option<HWND> {
    let me = std::process::id();
    let mut prev = None;
    loop {
        let hw = unsafe { FindWindowExW(None, prev, w!("Shell_TrayWnd"), None) }.ok()?;
        if window_pid(hw) != me {
            return Some(hw);
        }
        prev = Some(hw);
    }
}

fn bars() -> Vec<HWND> {
    let mut v: Vec<HWND> = real_tray().into_iter().collect();
    let mut prev = None;
    while let Ok(hw) = unsafe { FindWindowExW(None, prev, w!("Shell_SecondaryTrayWnd"), None) } {
        v.push(hw);
        prev = Some(hw);
    }
    v
}

fn abd(hwnd: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() }
}

fn set_state(state: u32) {
    if let Some(t) = real_tray() {
        let mut d = abd(t);
        d.lParam = LPARAM(state as isize);
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
    }
}

pub fn hide() {
    if !state_file().exists() {
        let s = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd(HWND::default())) } as u32;
        // Sin copia del estado no se toca nada: no sabríamos deshacerlo.
        if std::fs::write(state_file(), s.to_string()).is_err() {
            return;
        }
    }
    set_state(ABS_AUTOHIDE);
    enforce_hidden();
}

pub fn enforce_hidden() {
    for b in bars() {
        unsafe {
            if IsWindowVisible(b).as_bool() {
                let _ = ShowWindow(b, SW_HIDE);
            }
        }
    }
}

pub fn restore() {
    let Ok(s) = std::fs::read_to_string(state_file()) else { return };
    set_state(s.trim().parse().unwrap_or(ABS_ALWAYSONTOP));
    for b in bars() {
        unsafe {
            let _ = ShowWindow(b, SW_SHOWNA);
        }
    }
    let _ = std::fs::remove_file(state_file());
}

pub fn register_appbar(hwnd: HWND) {
    let mut d = abd(hwnd);
    d.uCallbackMessage = APPBAR_MSG;
    unsafe { SHAppBarMessage(ABM_NEW, &mut d) };
}

pub fn reserve(hwnd: HWND, monitor: RECT, height: i32) {
    let mut d = abd(hwnd);
    d.uEdge = ABE_BOTTOM;
    d.rc = RECT { top: monitor.bottom - height, ..monitor };
    unsafe {
        SHAppBarMessage(ABM_QUERYPOS, &mut d);
        d.rc.top = d.rc.bottom - height;
        SHAppBarMessage(ABM_SETPOS, &mut d);
    }
}

pub fn unregister_appbar(hwnd: HWND) {
    unsafe { SHAppBarMessage(ABM_REMOVE, &mut abd(hwnd)) };
}
