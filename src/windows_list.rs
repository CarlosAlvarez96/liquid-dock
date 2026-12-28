//! Ventanas abiertas, identidad de las apps, iconos y lanzamiento.
use std::ffi::c_void;
use windows::core::{Interface, BOOL, HSTRING, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_FileDescription};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IBindCtx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub hwnd: isize,
    pub key: String,
    pub title: String,
    pub pid: u32,
}

pub fn h(v: isize) -> HWND {
    HWND(v as *mut c_void)
}

/// Mapa de bits BGRA premultiplicado.
#[derive(Clone)]
pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

pub fn class_name(hwnd: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut b) };
    String::from_utf16_lossy(&b[..n as usize])
}

pub fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

pub fn process_alive(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut code = 0;
        let ok = GetExitCodeProcess(p, &mut code).is_ok() && code == 259;
        let _ = CloseHandle(p);
        ok
    }
}

fn window_aumid(hwnd: HWND) -> Option<String> {
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
        let v = store.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let s = v.to_string();
        (!s.is_empty()).then_some(s)
    }
}

fn process_identity(pid: u32) -> (Option<String>, Option<String>) {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return (None, None) };
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let aumid = (GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr()))) == ERROR_SUCCESS && n > 1)
            .then(|| String::from_utf16_lossy(&b[..n as usize - 1]));
        let mut n = b.len() as u32;
        let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n)
            .is_ok()
            .then(|| String::from_utf16_lossy(&b[..n as usize]));
        let _ = CloseHandle(p);
        (aumid, exe)
    }
}

/// Las apps empaquetadas y las webs instaladas se identifican por AUMID; el resto, por su .exe.
fn app_key(hwnd: HWND, pid: u32) -> Option<String> {
    let w = window_aumid(hwnd);
    if let Some(a) = w.filter(|a| a.contains('!') || a.contains("_crx_")) {
        return Some(a);
    }
    let (aumid, exe) = process_identity(pid);
    aumid.or(exe).map(|k| lasting(&k))
}

/// Algunas apps (Claude, Discord…) se instalan en `app-VERSIÓN` y cambian de carpeta al actualizarse.
/// Devuelve la ruta que no cambia: su lanzador o, si no tiene, el programa de la versión más nueva.
pub fn lasting(key: &str) -> String {
    let find = || {
        let exe = std::path::Path::new(key);
        let name = exe.file_name()?;
        version(exe.parent()?)?;
        let home = exe.parent()?.parent()?;
        if !home.join("Update.exe").is_file() {
            return None;
        }
        let starter = home.join(name);
        if starter.is_file() {
            return Some(starter);
        }
        let all = std::fs::read_dir(home).ok()?.flatten().map(|e| e.path());
        all.filter(|d| d.join(name).is_file()).filter_map(|d| Some((version(&d)?, d))).max().map(|(_, d)| d.join(name))
    };
    find().map_or(key.into(), |p| p.to_string_lossy().into_owned())
}

/// De `app-1.20.3`, [1, 20, 3].
fn version(dir: &std::path::Path) -> Option<Vec<u64>> {
    let v = dir.file_name()?.to_str()?.strip_prefix("app-")?;
    v.split(['.', '-']).map(|n| n.parse().ok()).collect()
}

pub fn is_cloaked(hwnd: HWND) -> bool {
    let mut c = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut c as *mut _ as *mut c_void, 4);
    }
    c != 0
}

pub fn title(hwnd: HWND) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetWindowTextW(hwnd, &mut b) };
    String::from_utf16_lossy(&b[..n as usize])
}

/// Ventanas que saldrían en la barra de tareas, de delante hacia atrás.
pub fn list() -> Vec<Win> {
    unsafe extern "system" fn cb(hwnd: HWND, l: LPARAM) -> BOOL {
        (*(l.0 as *mut Vec<HWND>)).push(hwnd);
        true.into()
    }
    let mut all: Vec<HWND> = vec![];
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut all as *mut _ as isize));
    }
    let me = std::process::id();
    all.into_iter()
        .filter_map(|w| unsafe {
            if !IsWindowVisible(w).as_bool() {
                return None;
            }
            let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
            let app = ex & WS_EX_APPWINDOW.0 != 0;
            let owned = GetWindow(w, GW_OWNER).is_ok_and(|o| !o.is_invalid());
            if !app && (owned || ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0) {
                return None;
            }
            let t = title(w);
            if t.is_empty() || is_cloaked(w) {
                return None;
            }
            if matches!(class_name(w).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow") {
                return None;
            }
            let pid = window_pid(w);
            if pid == me {
                return None;
            }
            Some(Win { hwnd: w.0 as isize, key: app_key(w, pid)?, title: t, pid })
        })
        .collect()
}

pub fn is_path(key: &str) -> bool {
    key.contains(":\\") || key.starts_with("\\\\")
}

fn shell_item(key: &str) -> Option<IShellItem2> {
    let p = if is_path(key) { key.to_string() } else { format!("shell:AppsFolder\\{key}") };
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(p), None::<&IBindCtx>).ok() }
}

pub fn app_exists(aumid: &str) -> bool {
    shell_item(aumid).is_some()
}

unsafe fn take(p: PWSTR) -> Option<String> {
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const c_void));
    s.filter(|s| !s.trim().is_empty())
}

pub fn app_name(key: &str) -> String {
    unsafe {
        if let Some(i) = shell_item(key) {
            if is_path(key) {
                if let Some(s) = i.GetString(&PKEY_FileDescription).ok().and_then(|p| take(p)) {
                    return s;
                }
            }
            if let Some(s) = i.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(|p| take(p)) {
                return s.trim_end_matches(".exe").to_string();
            }
        }
    }
    key.rsplit('\\').next().unwrap_or(key).trim_end_matches(".exe").to_string()
}

pub fn app_icon(key: &str, size: i32) -> Option<Pixels> {
    unsafe {
        let f: IShellItemImageFactory = shell_item(key)?.cast().ok()?;
        let bmp = f.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY | SIIGBF_RESIZETOFIT).ok()?;
        let p = bitmap_pixels(bmp);
        let _ = DeleteObject(bmp.into());
        p
    }
}

type Loading = std::thread::JoinHandle<Option<Pixels>>;
static LOADING: std::sync::Mutex<Vec<(String, i32, Loading)>> = std::sync::Mutex::new(vec![]);

/// Empieza a cargar iconos, cada uno en su hilo. Los recoge `ready_icon`.
pub fn preload_icons(mut keys: Vec<String>, size: i32) {
    use windows::Win32::System::Com::COINIT_APARTMENTTHREADED;
    keys.sort_by_key(|k| k.to_lowercase());
    keys.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    let Ok(mut l) = LOADING.lock() else { return };
    for k in keys.into_iter().take(24) {
        let key = k.clone();
        l.push((k, size, std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            app_icon(&key, size)
        })));
    }
}

pub fn ready_icon(key: &str, size: i32) -> Option<Pixels> {
    let found = LOADING.lock().ok().and_then(|mut l| {
        let i = l.iter().position(|(k, s, _)| *s == size && k.eq_ignore_ascii_case(key))?;
        Some(l.swap_remove(i).2)
    });
    found.and_then(|t| t.join().ok().flatten()).or_else(|| app_icon(key, size))
}

pub const TRASH: &str = "shell:RecycleBinFolder";

/// Papelera de Windows, vacía o con papeles.
pub fn trash_icon(full: bool, size: i32) -> Option<Pixels> {
    unsafe {
        let dll = HSTRING::from(format!("{}\\System32\\imageres.dll", std::env::var("SystemRoot").unwrap_or_default()));
        let mut icon = HICON::default();
        // En la palabra baja va el tamaño del icono grande, el único que se pide.
        SHDefExtractIconW(&dll, if full { -54 } else { -55 }, 0, Some(&mut icon), None, size as u32).ok().ok()?;
        if icon.is_invalid() {
            return None;
        }
        icon_pixels(icon, size)
    }
}

/// Elementos que hay en la papelera, entre todos los discos.
pub fn trash_count() -> i64 {
    let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = SHQueryRecycleBinW(None, &mut i);
    }
    i.i64NumItems
}

/// Contar la papelera cuesta mucho y mirar la fecha de sus carpetas, casi nada: solo se cuenta si cambian.
#[derive(Default)]
pub struct Trash {
    seen: Vec<(std::path::PathBuf, std::time::SystemTime)>,
    counted: Option<std::time::Instant>,
    count: i64,
}

impl Trash {
    pub fn poll(&mut self) -> i64 {
        // Se mira antes de contar: lo que cambie mientras tanto se verá en la siguiente vuelta.
        let now = trash_folders();
        // De vez en cuando se cuenta igualmente, por si algún disco no lleva bien las fechas.
        if self.seen != now || self.counted.is_none_or(|t| t.elapsed().as_secs() >= 60) {
            (self.seen, self.counted, self.count) = (now, Some(std::time::Instant::now()), trash_count());
        }
        self.count
    }
}

/// Las carpetas de la papelera de cada disco interno, con su última modificación.
fn trash_folders() -> Vec<(std::path::PathBuf, std::time::SystemTime)> {
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| format!("{}:\\", (b'A' + i) as char))
        // 3: disco fijo.
        .filter(|d| unsafe { GetDriveTypeW(&HSTRING::from(d)) } == 3)
        .filter_map(|d| std::fs::read_dir(format!("{d}$Recycle.Bin")).ok())
        .flat_map(|r| r.flatten())
        // La fecha se pide a la propia carpeta: la del listado puede ir atrasada.
        .filter_map(|e| Some((e.path(), std::fs::metadata(e.path()).ok()?.modified().ok()?)))
        .collect()
}

/// Windows pide confirmación antes de borrar nada.
pub fn empty_trash() {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    std::thread::spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SHEmptyRecycleBinW(None, None, 0);
        CoUninitialize();
    });
}

/// Icono que la propia ventana anuncia; el del archivo es genérico si no es un .exe (p. ej. instaladores).
pub fn window_icon(hwnd: HWND, size: i32) -> Option<Pixels> {
    unsafe {
        let mut r = 0usize;
        SendMessageTimeoutW(hwnd, WM_GETICON, WPARAM(ICON_BIG as usize), LPARAM(0), SMTO_ABORTIFHUNG, 100, Some(&mut r));
        if r == 0 {
            r = GetClassLongPtrW(hwnd, GCLP_HICON);
        }
        if r == 0 { None } else { icon_pixels(HICON(r as *mut c_void), size) }
    }
}

fn header(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    }
}

unsafe fn bitmap_pixels(bmp: HBITMAP) -> Option<Pixels> {
    let mut b = BITMAP::default();
    if GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut c_void)) == 0 {
        return None;
    }
    let (w, hh) = (b.bmWidth, b.bmHeight.abs());
    let mut data = vec![0u8; (w * hh * 4) as usize];
    let mut bi = header(w, hh);
    let dc = GetDC(None);
    let n = GetDIBits(dc, bmp, 0, hh as u32, Some(data.as_mut_ptr() as *mut c_void), &mut bi, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if n == 0 {
        return None;
    }
    if data.chunks_exact(4).all(|p| p[3] == 0) {
        data.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    } else if data.chunks_exact(4).any(|p| p[..3].iter().any(|c| *c > p[3])) {
        for p in data.chunks_exact_mut(4) {
            for i in 0..3 {
                p[i] = (p[i] as u32 * p[3] as u32 / 255) as u8;
            }
        }
    }
    Some(Pixels { w: w as u32, h: hh as u32, data })
}

/// Dibuja un HICON sobre negro y sobre blanco para deducir su transparencia, tenga canal alfa o no.
pub fn icon_pixels(icon: HICON, size: i32) -> Option<Pixels> {
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        ReleaseDC(None, screen);
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(dc), &header(size, size), DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let old = SelectObject(dc, bmp.into());
        let n = (size * size * 4) as usize;
        let draw = |bg: u8| {
            std::ptr::write_bytes(bits as *mut u8, bg, n);
            let ok = DrawIconEx(dc, 0, 0, icon, size, size, 0, None, DI_NORMAL).is_ok();
            let _ = GdiFlush();
            ok.then(|| std::slice::from_raw_parts(bits as *const u8, n).to_vec())
        };
        let r = draw(0).zip(draw(255));
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        let (mut b, w) = r?;
        for (p, q) in b.chunks_exact_mut(4).zip(w.chunks_exact(4)) {
            let a = (0..3).map(|i| 255 - q[i].saturating_sub(p[i])).max().unwrap_or(0);
            p[3] = a;
            for c in &mut p[..3] {
                *c = (*c).min(a);
            }
        }
        Some(Pixels { w: size as u32, h: size as u32, data: b })
    }
}

pub fn launch(key: &str) {
    if is_path(key) {
        open(key);
    } else {
        open(&format!("shell:AppsFolder\\{key}"));
    }
}

pub fn open(target: &str) {
    let dir = HSTRING::from(crate::config::home().as_os_str());
    unsafe {
        ShellExecuteW(None, windows::core::w!("open"), &HSTRING::from(target), None, &dir, SW_SHOWNORMAL);
    }
}

pub fn activate(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        }
        if !SetForegroundWindow(hwnd).as_bool() {
            SwitchToThisWindow(hwnd, true);
        }
    }
}

pub fn minimize(hwnd: HWND) {
    unsafe {
        let _ = ShowWindowAsync(hwnd, SW_MINIMIZE);
    }
}

pub fn close(hwnd: HWND) {
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
    }
}

/// Busca la ventana que contiene un proceso de consola subiendo por sus procesos padre.
fn parents() -> std::collections::HashMap<u32, u32> {
    let mut parents = std::collections::HashMap::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return parents };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            parents.insert(e.th32ProcessID, e.th32ParentProcessID);
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    parents
}

/// App a la que pertenece un proceso que suena. WebView2 suena desde un proceso propio: cuenta la app que lo abrió.
pub fn sound_key(mut pid: u32) -> Option<String> {
    let mut up = None;
    for _ in 0..6 {
        let (aumid, exe) = process_identity(pid);
        let key = aumid.or(exe)?;
        if !key.to_lowercase().ends_with("\\msedgewebview2.exe") {
            return Some(key);
        }
        pid = *up.get_or_insert_with(parents).get(&pid)?;
    }
    None
}

pub fn host_window(mut pid: u32, wins: &[Win]) -> Option<HWND> {
    let parents = parents();
    for _ in 0..8 {
        if let Some(w) = wins.iter().find(|w| w.pid == pid) {
            // Si se lanzó desde el Explorador no hay terminal que enfocar.
            return (!w.key.to_lowercase().ends_with("\\explorer.exe")).then(|| h(w.hwnd));
        }
        pid = *parents.get(&pid)?;
    }
    None
}

/// Va a la pestaña de Windows Terminal que lleva ese título; todas las ventanas son del mismo proceso.
pub fn show_terminal_tab(title: String) {
    use windows::Win32::UI::Accessibility::*;
    let find = move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let class = ui.CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from("CASCADIA_HOSTING_WINDOW_CLASS"))?;
        let tab = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_TabItemControlTypeId.0))?;
        let windows = ui.GetRootElement()?.FindAll(TreeScope_Children, &class)?;
        for i in 0..windows.Length()? {
            let w = windows.GetElement(i)?;
            let tabs = w.FindAll(TreeScope_Descendants, &tab)?;
            for j in 0..tabs.Length()? {
                let t = tabs.GetElement(j)?;
                // Claude Code pone delante un símbolo con su estado.
                let name = t.CurrentName()?.to_string();
                if name == title || name.split_once(' ').is_some_and(|n| n.1 == title) {
                    t.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)?.Select()?;
                    activate(w.CurrentNativeWindowHandle()?);
                    return Ok(());
                }
            }
        }
        windows::core::Result::Ok(())
    };
    std::thread::spawn(find);
}

/// Pulsa una combinación de teclas (p. ej. Win+N).
/// Panel de Windows que está abierto. No salen al enumerar ventanas, pero al abrirse quedan en primer plano.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Panel {
    Quick,
    Notifications,
    Start,
}

pub fn panel() -> Option<Panel> {
    let w = unsafe { GetForegroundWindow() };
    match class_name(w).as_str() {
        "ControlCenterWindow" => Some(Panel::Quick),
        "Windows.UI.Core.CoreWindow" => {
            let exe = process_identity(window_pid(w)).1?.to_lowercase();
            match exe.rsplit('\\').next()? {
                "shellexperiencehost.exe" => Some(Panel::Notifications),
                "startmenuexperiencehost.exe" | "searchhost.exe" => Some(Panel::Start),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Cierra el panel de Windows abierto y espera a que se vaya. Escape solo se envía si lo recibe el panel.
pub fn close_panel() {
    if panel().is_none() {
        return;
    }
    chord(&[VK_ESCAPE]);
    for _ in 0..30 {
        if panel().is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

pub fn chord(keys: &[VIRTUAL_KEY]) {
    let key = |k: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: k,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                ..Default::default()
            },
        },
    };
    let seq: Vec<INPUT> =
        keys.iter().map(|k| key(*k, false)).chain(keys.iter().rev().map(|k| key(*k, true))).collect();
    unsafe {
        SendInput(&seq, size_of::<INPUT>() as i32);
    }
}

/// Apps ancladas en la barra de tareas, para la primera ejecución.
pub fn taskbar_pins() -> Vec<String> {
    let dir = std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default())
        .join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar");
    let windir = std::env::var("WINDIR").unwrap_or("C:\\Windows".into());
    let mut out = vec![format!("{windir}\\explorer.exe")];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if let Some(t) = link_target(&e.path()).map(|t| lasting(&t)) {
            if std::path::Path::new(&t).is_file() && !out.iter().any(|o| o.eq_ignore_ascii_case(&t)) {
                out.push(t);
            }
        }
    }
    out
}

fn link_target(p: &std::path::Path) -> Option<String> {
    use windows::Win32::System::Com::*;
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(p.as_os_str()), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        let n = b.iter().position(|c| *c == 0)?;
        (n > 0).then(|| String::from_utf16_lossy(&b[..n]))
    }
}

/// Parte visible de un icono, sin el margen transparente: (x, y, ancho, alto), de 0 a 1.
pub fn visible(p: &Pixels) -> Option<(f32, f32, f32, f32)> {
    let (mut l, mut t, mut r, mut b) = (p.w, p.h, 0, 0);
    for y in 0..p.h {
        for x in 0..p.w {
            // Las sombras suaves no cuentan.
            if p.data[((y * p.w + x) * 4 + 3) as usize] > 60 {
                (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
            }
        }
    }
    let (w, h) = (p.w as f32, p.h as f32);
    (r > l && b > t).then(|| (l as f32 / w, t as f32 / h, (r - l) as f32 / w, (b - t) as f32 / h))
}

/// Aumento con el que un icono pesa a la vista lo mismo que los demás, según su parte visible.
pub fn even(w: f32, h: f32) -> f32 {
    // Igual media de ancho y alto, sin salirse del hueco ni sobresalir de la fila.
    (0.89 / (w * h).sqrt()).min(1.0 / w).min(0.93 / h).min(1.4)
}

/// ¿Tiene por encima alguna ventana normal? Solo pasa si Windows la ha sacado de su sitio.
pub fn buried(w: HWND) -> bool {
    unsafe {
        let mut at = GetWindow(w, GW_HWNDPREV);
        // Con límite, por si el orden cambia mientras se recorre.
        for _ in 0..2000 {
            let Ok(p) = at else { return false };
            let normal = GetWindowLongPtrW(p, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0;
            if normal && IsWindowVisible(p).as_bool() && !is_cloaked(p) {
                return true;
            }
            at = GetWindow(p, GW_HWNDPREV);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iconos_parejos() {
        // Medidas reales: Chrome, Terminal, Bloc de notas, Explorador, Configuración y uno con mucho margen.
        for (w, h) in [(1.0, 1.0), (1.0, 0.76), (0.76, 1.0), (1.0, 0.88), (1.0, 0.95), (0.5, 0.5)] {
            let f = even(w, h);
            assert!(w * f <= 1.001 && h * f <= 0.931, "{w} x {h}");
            assert!(h * f >= 0.69, "{w} x {h} queda en {}", h * f);
        }
        assert!((0.95 * even(1.0, 0.95)) / (0.76 * even(1.0, 0.76)) < 1.15);
    }

    #[test]
    fn una_app_es_la_misma_al_actualizarse() {
        let home = std::env::temp_dir().join(format!("liquid-dock-{}", std::process::id()));
        let file = |p: &str| {
            let f = home.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, "").unwrap();
            f.to_string_lossy().into_owned()
        };
        let (old, new) = (file("app-9.1.0\\a.exe"), file("app-10.0.2\\a.exe"));
        // Sin Update.exe no es de las que se instalan así.
        assert_eq!(lasting(&old), old);
        file("Update.exe");
        assert_eq!((lasting(&old), lasting(&new)), (new.clone(), new.clone()));
        let starter = file("a.exe");
        assert_eq!([&old, &new, &starter].map(|k| lasting(k)), [&starter; 3].map(String::clone));
        // La versión borrada también se reconoce.
        assert_eq!(lasting(&old.replace("9.1.0", "8.0.0")), starter);
        assert_eq!(lasting("Una.App!Id"), "Una.App!Id");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn margen_transparente() {
        let mut p = Pixels { w: 10, h: 10, data: vec![0; 400] };
        for (x, y) in [(2, 3), (7, 8)] {
            p.data[(y * 10 + x) * 4 + 3] = 255;
        }
        p.data[3] = 20;
        let v = visible(&p).unwrap();
        for (a, b) in [(v.0, 0.2), (v.1, 0.3), (v.2, 0.6), (v.3, 0.6)] {
            assert!((a - b).abs() < 0.001, "{v:?}");
        }
        assert!(visible(&Pixels { w: 2, h: 2, data: vec![0; 16] }).is_none());
    }

    #[test]
    #[ignore]
    fn medir_iconos() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        }
        let mut keys: Vec<String> = taskbar_pins().into_iter().chain(list().into_iter().map(|w| w.key)).collect();
        keys.extend(["windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel".into(), crate::feeds::spotify(), crate::feeds::WHATSAPP.into()]);
        keys.sort();
        keys.dedup();
        for k in keys {
            if let Some(p) = app_icon(&k, 82) {
                let v = visible(&p).unwrap_or_default();
                println!("{:<34} {:.2} x {:.2}  media {:.2}  centro {:.2},{:.2}", app_name(&k).chars().take(32).collect::<String>(), v.2, v.3, (v.2 * v.3).sqrt(), v.0 + v.2 / 2.0, v.1 + v.3 / 2.0);
            }
        }
    }
}
