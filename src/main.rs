#![windows_subsystem = "windows"]
//! Liquid Dock: dock de cristal para Windows 11.
mod app;
mod bluetooth;
mod claude;
mod config;
mod drop;
mod feeds;
mod fit;
mod gfx;
mod glass;
mod idiomas;
mod panel;
mod system;
mod taskbar;
mod tray;
mod update;
mod wifi;
mod windows_list;

use app::{App, Event};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Default, PartialEq)]
pub struct Data {
    pub playing: Option<feeds::Track>,
    pub messages: Vec<feeds::Message>,
    pub games: Vec<feeds::Game>,
    pub claude: claude::Snapshot,
    pub net: system::Net,
    pub vol: system::Volume,
    pub bluetooth: bluetooth::State,
    pub wifi: wifi::State,
    pub battery: Option<system::Battery>,
    pub installed: feeds::Installed,
    /// Elementos en la papelera; solo se cuentan si su widget está activado.
    pub trash: i64,
    pub update: update::State,
}

pub static WATCH_TRASH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub type Shared = Arc<Mutex<Data>>;

const WM_WORKER: u32 = WM_APP + 1;
const WM_TASKBAR_READY: u32 = WM_APP + 2;
const TIMER_TICK: usize = 1;
const TIMER_WINDOWS: usize = 2;
/// Código de salida con el que el vigilante vuelve a arrancar el dock.
const EXIT_RESTART: u32 = 75;

thread_local! {
    static QUEUE: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    static INPUT_WND: RefCell<isize> = const { RefCell::new(0) };
}

fn push(e: Event) {
    QUEUE.with_borrow_mut(|q| {
        // Del movimiento del ratón solo interesa el último.
        if let (Event::Move(a, ..), Some(Event::Move(b, ..))) = (e, q.back()) {
            if a == *b {
                q.pop_back();
            }
        }
        q.push_back(e)
    });
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let id = hwnd.0 as isize;
    let (x, y) = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    match msg {
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut t);
            push(Event::Move(id, x, y));
        }
        WM_MOUSELEAVE => push(Event::Leave(id)),
        WM_LBUTTONDOWN => {
            // Para seguir recibiendo el ratón si se arrastra fuera del dock.
            SetCapture(hwnd);
            push(Event::LeftDown(id));
        }
        WM_LBUTTONDBLCLK => {
            push(Event::LeftDown(id));
            push(Event::Double(id, x, y));
        }
        WM_LBUTTONUP => {
            push(Event::LeftUp(id, x, y));
            let _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED => push(Event::CaptureLost),
        WM_RBUTTONUP => push(Event::RightUp(id, x, y)),
        WM_MBUTTONUP => push(Event::MiddleUp(id)),
        WM_MOUSEWHEEL => push(Event::Wheel(id, (wp.0 >> 16) as i16 as i32)),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => {
            if let Ok(c) = LoadCursorW(None, IDC_ARROW) {
                SetCursor(Some(c));
            }
            return LRESULT(1);
        }
        WM_TIMER if wp.0 == TIMER_TICK => push(Event::Tick),
        WM_TIMER if wp.0 == TIMER_WINDOWS => {
            let _ = KillTimer(Some(hwnd), TIMER_WINDOWS);
            push(Event::WindowsChanged);
        }
        WM_TASKBAR_READY => tray::start(),
        WM_WORKER => push(Event::WorkerData),
        WM_DISPLAYCHANGE | WM_DPICHANGED => push(Event::DisplayChanged),
        WM_CLOSE => push(Event::Quit),
        // Al cerrar sesión no queda tiempo para la salida normal.
        WM_ENDSESSION if wp.0 != 0 => taskbar::restore(),
        m if m == RegisterWindowMessageW(w!("TaskbarCreated")) => push(Event::ExplorerRestarted),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

/// Avisa de los clics fuera del dock. Solo existe mientras hay un panel abierto.
pub struct ClickWatch(HHOOK);

impl ClickWatch {
    pub fn start() -> Option<Self> {
        unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), None, 0).ok().map(Self) }
    }
}

impl Drop for ClickWatch {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWindowsHookEx(self.0);
        }
    }
}

unsafe extern "system" fn on_mouse(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && matches!(wp.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        let at = (*(lp.0 as *const MSLLHOOKSTRUCT)).pt;
        if windows_list::class_name(WindowFromPoint(at)) != "LiquidDockInput" {
            push(Event::Outside);
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

unsafe extern "system" fn on_win_event(_: HWINEVENTHOOK, ev: u32, hwnd: HWND, obj: i32, child: i32, _: u32, _: u32) {
    if obj != 0 || child != 0 || hwnd.is_invalid() {
        return;
    }
    if ev != EVENT_OBJECT_DESTROY && GetAncestor(hwnd, GA_ROOT) != hwnd {
        return;
    }
    let w = INPUT_WND.with_borrow(|w| *w);
    // Agrupar ráfagas: se refresca una vez, poco después del primer aviso.
    if w != 0 && !WINDOWS_PENDING.replace(true) {
        SetTimer(Some(HWND(w as *mut c_void)), TIMER_WINDOWS, 60, None);
    }
}
thread_local!(static WINDOWS_PENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

fn window(name: PCWSTR, ex: WINDOW_EX_STYLE) -> Result<HWND> {
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let ex = ex | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        CreateWindowExW(ex, name, w!("LiquidDock"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst), None)
    }
}

/// Si un hilo falló con los datos en la mano, los demás siguen con lo que haya.
pub fn lock(s: &Shared) -> std::sync::MutexGuard<'_, Data> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

/// Cambia su parte de los datos y avisa al dock solo si algo es distinto.
fn publish(shared: &Shared, hwnd: isize, f: impl FnOnce(&mut Data)) {
    let mut s = lock(shared);
    let mut d = s.clone();
    f(&mut d);
    if *s != d {
        *s = d;
        drop(s);
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut c_void)), WM_WORKER, WPARAM(0), LPARAM(0));
        }
    }
}

fn workers(shared: Shared, commands: Receiver<feeds::Command>, radio: Receiver<bluetooth::Command>, wifi: Receiver<wifi::Command>, hwnd: isize) {
    // Con nombre, para ver cuánto gasta cada uno.
    let spawn = |name: &str, f: Box<dyn FnOnce(Shared) + Send>| {
        let s = shared.clone();
        let _ = std::thread::Builder::new().name(name.into()).spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            f(s)
        });
    };
    spawn("sondeos", Box::new(move |s| {
        let mut reader = claude::Reader::default();
        let mut steam = feeds::Steam::default();
        let mut trash = windows_list::Trash::default();
        for n in 0u32.. {
            let vol = system::volume();
            publish(&s, hwnd, |d| d.vol = vol);
            if n % 4 == 0 && WATCH_TRASH.load(std::sync::atomic::Ordering::Relaxed) {
                let t = trash.poll();
                publish(&s, hwnd, |d| d.trash = t);
            }
            if n % 8 == 0 {
                let (net, c, b) = (system::network(), reader.poll(), system::battery());
                publish(&s, hwnd, |d| (d.net, d.claude, d.battery) = (net, c, b));
            }
            if n == 20 && lock(&s).update == update::State::Idle {
                update::clean();
            }
            if n % 40 == 0 {
                let g = steam.recent();
                let i = feeds::installed();
                publish(&s, hwnd, |d| (d.games, d.installed) = (g, i));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }));
    spawn("bluetooth", Box::new(move |s| bluetooth::run(s, radio, hwnd)));
    spawn("wifi", Box::new(move |s| wifi::run(s, wifi, hwnd)));
    spawn("musica", Box::new(move |s| feeds::media_loop(commands, |p| publish(&s, hwnd, |d| d.playing = p))));
    spawn("whatsapp", Box::new(move |s| {
        let mut inbox = feeds::Inbox::default();
        loop {
            let there = lock(&s).installed.whatsapp;
            let m = if there { inbox.poll() } else { vec![] };
            publish(&s, hwnd, |d| d.messages = m);
            std::thread::sleep(Duration::from_secs(2));
        }
    }));
}

fn exe() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
}

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

pub fn autostart() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, w!("LiquidDock"), RRF_RT_REG_SZ, None, None, None).is_ok() }
}

pub fn set_autostart(on: bool) {
    unsafe {
        if on {
            let v: Vec<u16> = format!("\"{}\"", exe()).encode_utf16().chain([0]).collect();
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER, RUN, w!("LiquidDock"), REG_SZ.0, Some(v.as_ptr() as *const c_void), v.len() as u32 * 2,
            );
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("LiquidDock"));
        }
    }
}

/// Proceso aparte que devuelve la barra de Windows si el dock muere de cualquier forma.
fn guard(pid: u32) {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            taskbar::restore();
            return;
        };
        let started = Instant::now();
        WaitForSingleObject(p, INFINITE);
        let mut code = 0;
        let _ = GetExitCodeProcess(p, &mut code);
        let _ = CloseHandle(p);
        taskbar::restore();
        // 1 es que lo han cerrado desde el Administrador de tareas. Si falla nada más abrirse, no se insiste.
        let crashed = !matches!(code, 0 | 1) && started.elapsed() > Duration::from_secs(30);
        if code == EXIT_RESTART || crashed {
            let _ = std::process::Command::new(exe()).spawn();
        }
    }
}

fn run() -> Result<()> {
    unsafe {
        let _mutex = CreateMutexW(None, true, w!("Local\\LiquidDock"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        })?;

        let (mut cfg, first) = config::Config::load();
        idiomas::set(&cfg.language);
        // Lo que tarda se va adelantando mientras se prepara la ventana.
        let installed = std::thread::spawn(|| {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            feeds::installed()
        });
        if first {
            cfg.pins = windows_list::taskbar_pins();
        }
        if cfg.settle() || first {
            cfg.save();
        }
        app::preload(&cfg);
        if std::env::args().any(|a| a == "--keep-taskbar") {
            cfg.hide_taskbar = false;
        }

        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            hInstance: inst,
            lpszClassName: w!("LiquidDockInput"),
            ..Default::default()
        });
        unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            DefWindowProcW(h, m, w, l)
        }
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(plain),
            hInstance: inst,
            lpszClassName: w!("LiquidDockStage"),
            ..Default::default()
        });
        // El escenario solo se ve; el ratón lo atraviesa y lo reciben dos ventanas invisibles.
        let stage = window(w!("LiquidDockStage"), WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT)?;
        let on: windows::core::BOOL = true.into();
        DwmSetWindowAttribute(stage, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as *const c_void, 4)?;
        let input = window(w!("LiquidDockInput"), WS_EX_LAYERED)?;
        let pop = window(w!("LiquidDockInput"), WS_EX_LAYERED)?;
        for w in [input, pop] {
            SetLayeredWindowAttributes(w, COLORREF(0), 1, LWA_ALPHA)?;
        }
        INPUT_WND.with_borrow_mut(|w| *w = input.0 as isize);
        // Si falla, el dock funciona igual; solo no se podrán soltar archivos.
        let _ = drop::register(input);

        let (show, shown) = channel();
        if cfg.hide_taskbar {
            use std::os::windows::process::CommandExt;
            std::process::Command::new(exe())
                .args(["--guard", &std::process::id().to_string()])
                .creation_flags(0x0800_0000)
                .spawn()
                .map_err(|e| windows::core::Error::new(E_FAIL, e.to_string()))?;
            taskbar::cover();
            // Mientras lo hace, el Explorador no contesta a nada más: que espere a que el dock se vea.
            taskbar::later(move || {
                if shown.recv().is_ok() {
                    taskbar::hide();
                }
            });
        }

        let shared = Shared::default();
        {
            let mut s = lock(&shared);
            (s.installed, s.battery) = (installed.join().unwrap_or_default(), system::battery());
        }
        let ((tx, rx), (radio_tx, radio_rx), (wifi_tx, wifi_rx)) = (channel(), channel(), channel());
        let mut app = App::new(cfg, shared.clone(), tx, radio_tx, wifi_tx, stage, input, pop)?;
        let _ = show.send(());
        // La bandeja necesita que la barra de Windows ya esté apartada.
        let done = input.0 as isize;
        taskbar::later(move || {
            let _ = PostMessageW(Some(HWND(done as *mut c_void)), WM_TASKBAR_READY, WPARAM(0), LPARAM(0));
        });
        if std::env::args().any(|a| a == "--demo") {
            // Con --sin-apps se ve como en un portátil sin ninguna de las apps de los widgets.
            let bare = std::env::args().any(|a| a == "--sin-apps");
            publish(&shared, input.0 as isize, |d| {
                *d = feeds::demo();
                if bare {
                    d.installed = Default::default();
                    d.bluetooth = Default::default();
                    d.battery = Some(system::Battery { percent: 12, charging: false });
                }
            });
            // Los dispositivos inventados también se conectan, con una espera parecida a la real.
            let hwnd = input.0 as isize;
            std::thread::spawn(move || {
                for c in radio_rx {
                    if let bluetooth::Command::Connect(a, on) = c {
                        publish(&shared, hwnd, |d| d.bluetooth.busy = Some((a, on)));
                        std::thread::sleep(std::time::Duration::from_millis(1100));
                        publish(&shared, hwnd, |d| {
                            d.bluetooth.busy = None;
                            d.bluetooth.devices.iter_mut().filter(|x| x.address == a).for_each(|x| x.connected = on);
                        });
                    }
                }
            });
        } else {
            workers(shared, rx, radio_rx, wifi_rx, input.0 as isize);
        }
        for (a, b) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ] {
            SetWinEventHook(a, b, None, Some(on_win_event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        SetTimer(Some(input), TIMER_TICK, 250, None);

        let mut started = Instant::now();
        let mut errors = 0;
        'main: loop {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            let mut check = |r: Result<bool>| match r {
                Ok(go) => go,
                Err(e) => {
                    log(&format!("{e:?}"));
                    if started.elapsed() > Duration::from_secs(60) {
                        (started, errors) = (Instant::now(), 0);
                    }
                    errors += 1;
                    if errors > 5 {
                        // Probablemente se perdió la GPU (p. ej. driver actualizado): empezar de cero.
                        taskbar::restore();
                        std::process::exit(EXIT_RESTART as i32);
                    }
                    true
                }
            };
            while let Some(e) = QUEUE.with_borrow_mut(|q| q.pop_front()) {
                if matches!(e, Event::WindowsChanged) {
                    WINDOWS_PENDING.set(false);
                }
                if !check(app.handle(e)) {
                    break 'main;
                }
            }
            if app.animating() {
                check(app.step().map(|_| true));
                let _ = DwmFlush();
            } else {
                MsgWaitForMultipleObjectsEx(None, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
        app.shutdown();
        Ok(())
    }
}

fn log(s: &str) {
    use std::io::Write;
    let p = config::data_dir().join("liquid-dock.log");
    let big = std::fs::metadata(&p).is_ok_and(|m| m.len() > 1_000_000);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(!big).write(true).truncate(big).open(p) {
        let _ = writeln!(f, "{} {s}", chrono::Local::now().format("%F %T"));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = args.get(1).map(String::as_str);
    if arg == Some("--statusline") {
        return claude::statusline();
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    match arg {
        Some("--guard") => guard(args.get(2).and_then(|p| p.parse().ok()).unwrap_or(0)),
        Some("--restore") => taskbar::restore(),
        Some("--quit") => unsafe {
            if let Ok(w) = FindWindowW(w!("LiquidDockInput"), None) {
                let _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        },
        _ => {
            std::panic::set_hook(Box::new(|i| log(&i.to_string())));
            if let Err(e) = run() {
                log(&format!("no se pudo iniciar: {e:?}"));
                taskbar::restore();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::WindowsProgramming::QueryProcessCycleTime;

    /// Lo que cuesta cada sondeo, solo leyendo: `cargo test --profile fast coste -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn coste() {
        let cycles = || unsafe {
            let mut c = 0;
            let _ = QueryProcessCycleTime(GetCurrentProcess(), &mut c);
            c
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let (t, c) = (Instant::now(), cycles());
        while t.elapsed() < Duration::from_millis(300) {}
        let per_ms = (cycles() - c) as f64 / t.elapsed().as_secs_f64() / 1000.0;
        // Cada cuántos milisegundos se hace.
        let measure = |name: &str, every: f64, f: &mut dyn FnMut()| {
            f();
            let c = cycles();
            (0..20).for_each(|_| f());
            let ms = (cycles() - c) as f64 / per_ms / 20.0;
            println!("{name:<12} {ms:>7.2} ms  cada {every:>6} ms  {:>5.2} %", ms / every * 100.0);
        };
        let mut reader = claude::Reader::default();
        let mut steam = feeds::Steam::default();
        let (mut trash, mut inbox) = (windows_list::Trash::default(), feeds::Inbox::default());
        measure("volumen", 500.0, &mut || { system::volume(); });
        measure("papelera", 2000.0, &mut || { trash.poll(); });
        measure("red", 4000.0, &mut || drop(system::network()));
        measure("claude", 4000.0, &mut || drop(reader.poll()));
        measure("steam", 20000.0, &mut || drop(steam.recent()));
        measure("instaladas", 20000.0, &mut || { feeds::installed(); });
        measure("bluetooth", 3000.0, &mut || drop(bluetooth::devices()));
        measure("whatsapp", 2000.0, &mut || drop(inbox.poll()));
        measure("ventanas", 1000.0, &mut || drop(windows_list::list()));
        measure("ajustes", 250.0, &mut || { config::modified(); });
        measure("tapado", 250.0, &mut || { windows_list::buried(unsafe { GetForegroundWindow() }); });
        measure("barra", 250.0, &mut || { taskbar::real_tray(); });
    }
}
