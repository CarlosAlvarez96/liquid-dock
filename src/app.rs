//! Contenido del dock, disposición, animación e interacción.
use crate::claude::{self, Limit, Session, Snapshot};
use crate::config::Config;
use crate::panel::{self, Act, Body, Item as Row};
use crate::{bluetooth, fit, glass, update, wifi};
use crate::feeds::{Command, Game, Installed, Message, Track, WHATSAPP};
use crate::gfx::*;
use crate::idiomas::{percent, t};
use crate::system::{self, Battery, Net, Volume};
use crate::tray::{self, Click, TrayIcon};
use crate::windows_list::{self as wl, h, Pixels, Win};
use crate::{taskbar, Shared};
use chrono::{Datelike, Local};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::{ContainerVisual, InsetClip, SpriteVisual};
use windows_numerics::{Vector2, Vector3};

const DOCK_H: f32 = 66.0;
const MARGIN: f32 = 7.0;
const PAD: f32 = 11.0;
const GAP: f32 = 8.0;
const STAGE_H: f32 = 1000.0;
const GAME_W: f32 = 33.0;
const GAME_H: f32 = 49.0;
const MEDIA_W: f32 = 226.0;
const USAGE_W: f32 = 76.0;
const SESSION_W: f32 = 42.0;
/// Margen con el borde de la pantalla cuando el dock va justo.
const SIDE: f32 = 6.0;
const TUBE: Rgba = [0.95, 0.16, 0.18, 1.0];

#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// Clic fuera del dock y de sus paneles.
    Outside,
    Move(isize, i32, i32),
    Leave(isize),
    /// Se arrastran archivos de otra ventana por encima del dock.
    Files(bool),
    LeftDown(isize),
    LeftUp(isize, i32, i32),
    Double(isize, i32, i32),
    RightUp(isize, i32, i32),
    MiddleUp(isize),
    Wheel(isize, i32),
    Tick,
    WindowsChanged,
    WorkerData,
    DisplayChanged,
    ExplorerRestarted,
    CaptureLost,
    Quit,
}

#[derive(Clone, PartialEq, Debug)]
enum Kind {
    Start,
    App(String),
    /// Botón «+N»: las apps que no caben.
    More,
    Spotify,
    YouTube,
    WhatsApp,
    Game(String),
    Trash,
    Sep,
    Session,
    Usage,
    Tray,
    Net,
    Bluetooth,
    Vol,
    Battery,
    Prefs,
    Clock,
}

/// Elemento que se está arrastrando. Los juegos de Steam se mueven juntos.
struct Drag {
    id: String,
    /// Distancia del cursor al borde izquierdo de lo arrastrado.
    grab: f32,
}

struct Item {
    kind: Kind,
    /// Ancho actual; se anima hacia `target`.
    width: f32,
    target: f32,
    /// Alto si se comporta como icono (zoom, punto); 0 si es un panel.
    icon: f32,
    sig: String,
    layer: ContainerVisual,
    glow: SpriteVisual,
    face: SpriteVisual,
    dot: SpriteVisual,
    dot_sig: u8,
    clipped: bool,
    appear: f32,
    dying: bool,
    hover: f32,
    bounce: Option<Instant>,
    /// Posición en el dock antes de cambiar de orden, para deslizarse a la nueva.
    from: Option<f32>,
    shift: f32,
    home: f32,
    /// Separación adicional con el siguiente.
    gap: f32,
    /// Rectángulo actual en píxeles del escenario.
    rect: (f32, f32, f32, f32),
}

#[derive(Clone, Copy, PartialEq)]
enum PopKind {
    Tray,
    Usage,
    Volume,
    Bluetooth,
    Wifi,
    Prefs,
    Sessions,
    Menu,
}

type Pick = Box<dyn FnOnce(&mut App, u32) -> Result<()>>;

struct Popup {
    kind: PopKind,
    glass: Glass,
    face: SpriteVisual,
    size: (f32, f32),
    icons: Vec<TrayIcon>,
    anchor: Kind,
    /// Último sitio del icono sobre el que se abrió.
    at: (f32, f32),
    _watch: Option<crate::ClickWatch>,
    rows: Vec<Body>,
    pick: Option<Pick>,
    /// Lo que se ha bajado, si no cabe entero.
    scroll: f32,
    /// Barra que se está arrastrando.
    sliding: Option<Act>,
    hot: Option<Act>,
    /// Alto visible mientras se despliega.
    tall: f32,
    clip: InsetClip,
    show: f32,
    closing: bool,
    /// El botón del ratón se pulsó aquí, y no en el panel que hubiera antes.
    down: bool,
}

pub struct App {
    cfg: Config,
    gfx: Gfx,
    shared: Shared,
    stage: HWND,
    input: HWND,
    pop_input: HWND,
    mon: RECT,
    /// Escala elegida: la de la pantalla por la del usuario.
    base: f32,
    /// La anterior, reducida si no cabe todo.
    scale: f32,
    /// Tamaño que se ve respecto a `scale` mientras cambia; 1 en reposo.
    grow: f32,
    /// Apps que no caben, en su orden.
    extra: Vec<String>,
    /// Apps abiertas, por orden de apertura.
    known: Vec<String>,
    /// Cuándo se usó cada app por última vez, en turnos.
    used: HashMap<String, u64>,
    turn: u64,
    /// Solo con --demo: ancho de pantalla y número de apps inventadas.
    sim: (Option<f32>, usize),
    dock: Glass,
    items: Vec<Item>,
    tip: SpriteVisual,
    tip_for: Option<Kind>,
    tip_text: String,
    tip_w: f32,
    pop: Option<Popup>,
    wins: Vec<Win>,
    active: isize,
    claude: Snapshot,
    net: Net,
    /// Último panel de Windows visto abierto, y si lo estaba al pulsar el botón del ratón.
    panel: Option<(wl::Panel, Instant)>,
    panel_down: Option<wl::Panel>,
    bt: bluetooth::State,
    radio: std::sync::mpsc::Sender<bluetooth::Command>,
    trash: i64,
    update: update::State,
    files: bool,
    wifi: wifi::State,
    wlan: std::sync::mpsc::Sender<wifi::Command>,
    /// Apartado desplegado del panel abierto.
    fold: Option<&'static str>,
    /// Nombre e icono de las apps del mezclador.
    icons: HashMap<String, (String, Option<Pixels>)>,
    vol: Volume,
    battery: Option<Battery>,
    installed: Installed,
    mouse: Option<(f32, f32)>,
    mx: f32,
    zoom: f32,
    pressed: Option<Kind>,
    press_x: f32,
    drag: Option<Drag>,
    dock_rect: (f32, f32, f32, f32),
    input_rect: RECT,
    /// Espacio de la pantalla que ya se le ha pedido a Windows.
    reserved: Option<(RECT, i32)>,
    last: Instant,
    animating: bool,
    hidden: bool,
    explorer: isize,
    /// Ventana que nos tapó, para seguir ocultos si el foco pasa a otro monitor.
    covering: isize,
    playing: Option<Track>,
    messages: Vec<Message>,
    games: Vec<Game>,
    commands: std::sync::mpsc::Sender<Command>,
    /// Carrusel de WhatsApp: posición actual y destino, en mensajes.
    slide: f32,
    slide_to: f32,
    slide_at: Instant,
    reading: bool,
    cfg_time: Option<std::time::SystemTime>,
}

/// Dibuja un icono centrado en un hueco de `big`, con el mismo peso visual que los demás.
fn even_image(p: &crate::gfx::Painter, i: &Pixels, big: f32) {
    let f = (big / i.w as f32).min(big / i.h as f32);
    let (x, y, w, h) = wl::visible(i).unwrap_or((0.0, 0.0, 1.0, 1.0));
    // Proporciones respecto al hueco: un icono que no es cuadrado ya llega encogido.
    let (iw, ih) = (i.w as f32 * f, i.h as f32 * f);
    let e = wl::even(w * iw / big, h * ih / big);
    let (iw, ih) = (iw * e, ih * e);
    p.image(i, big / 2.0 - (x + w / 2.0) * iw, big / 2.0 - (y + h / 2.0) * ih, iw, ih)
}

/// Separación adicional tras cada elemento: los iconos respiran más.
fn extra_gap(k: &Kind) -> f32 {
    match k {
        Kind::App(_) | Kind::More | Kind::Start | Kind::Spotify | Kind::YouTube | Kind::WhatsApp | Kind::Trash | Kind::Game(_) => 6.0,
        Kind::Sep => 5.0,
        _ => 0.0,
    }
}

/// Nombre con el que se guarda la posición de un elemento; None si es fijo.
fn order_id(k: &Kind) -> Option<&str> {
    match k {
        Kind::App(k) => Some(k),
        Kind::Spotify => Some("spotify"),
        Kind::YouTube => Some("youtube"),
        Kind::WhatsApp => Some("whatsapp"),
        Kind::Game(_) => Some("steam"),
        Kind::Trash => Some("papelera"),
        _ => None,
    }
}

fn approach(v: &mut f32, target: f32, dt: f32, speed: f32) -> bool {
    *v += (target - *v) * (1.0 - (-speed * dt).exp());
    if (*v - target).abs() < 0.002 {
        *v = target;
        return false;
    }
    true
}

/// `--demo --ancho 1500 --apps 20`: para probar qué pasa cuando no cabe todo.
fn simulated() -> (Option<f32>, usize) {
    let a: Vec<String> = std::env::args().collect();
    if !a.iter().any(|x| x == "--demo") {
        return (None, 0);
    }
    let after = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1));
    (after("--ancho").and_then(|v| v.parse().ok()), after("--apps").and_then(|v| v.parse().ok()).unwrap_or(0))
}

fn invented_apps(n: usize) -> impl Iterator<Item = Win> {
    const EXES: [&str; 24] = [
        "notepad", "charmap", "cleanmgr", "dfrgui", "msinfo32", "osk", "magnify", "mstsc", "perfmon", "resmon", "taskmgr",
        "control", "mmc", "cmd", "dxdiag", "msconfig", "narrator", "colorcpl", "fsquirt", "rstrui", "eudcedit", "iexpress",
        "psr", "sndvol",
    ];
    (0..n).map(|i| {
        let copy = if i < EXES.len() { String::new() } else { format!("{i}") };
        let key = format!("C:\\Windows\\System32\\{}{copy}.exe", EXES[i % EXES.len()]);
        Win { hwnd: -(i as isize) - 1, title: format!("Ventana {i}"), key, pid: 0 }
    })
}

fn wifi_glyph(bars: u8) -> &'static str {
    ["\u{E871}", "\u{E872}", "\u{E873}", "\u{E874}", "\u{E701}"][bars.min(4) as usize]
}

fn volume_glyph(v: &Volume) -> &'static str {
    match v.level {
        _ if v.muted || !v.present => "\u{E74F}",
        l if l < 0.01 => "\u{E992}",
        l if l < 0.34 => "\u{E993}",
        l if l < 0.67 => "\u{E994}",
        _ => "\u{E995}",
    }
}

fn limit_color(p: f64) -> Rgba {
    match p {
        p if p >= 90.0 => RED,
        p if p >= 70.0 => AMBER,
        _ => CORAL,
    }
}

fn resets(l: &Limit) -> String {
    let m = (l.resets_at - Local::now().timestamp()).max(0) / 60;
    match m {
        0..=59 => t!("resets_min", m),
        60..=1439 => t!("resets_hours", m / 60, m % 60),
        _ => t!("resets_days", m / 1440, m % 1440 / 60),
    }
}

fn monitor() -> (RECT, f32) {
    unsafe {
        let m = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut i);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        (i.rcMonitor, x as f32 / 96.0)
    }
}

/// Cuatro cuadrados centrados; tamaños relativos a `big`.
fn panes(p: &Painter, big: f32, side: f32, gap: f32, radius: f32, c: [Rgba; 4]) {
    let (q, g) = (big * side, big * gap);
    let o = (big - 2.0 * q - g) / 2.0;
    for (i, c) in c.into_iter().enumerate() {
        let (x, y) = ((i % 2) as f32, (i / 2) as f32);
        p.rounded(o + x * (q + g), o + y * (q + g), q, q, big * radius, c);
    }
}

const SIZE: &str = "size";
const THEME: &str = "theme";
const GLASS: &str = "glass";
const START_ICON: &str = "start_icon";
const WIDGET_LIST: &str = "widgets";
const LANGUAGE: &str = "language";
const MIXER: &str = "mixer";
/// Apagados de serie: se activan en el engranaje.
const OPTIONAL: [&str; 1] = ["papelera"];
const WIDGETS: [(&str, &str); 7] = [
    ("claude", "Claude Code"), ("spotify", "Spotify"), ("youtube", "YouTube"), ("whatsapp", "WhatsApp"), ("steam", "Steam"),
    ("bluetooth", "Bluetooth"), ("papelera", ""),
];
const SIZES: [u32; 6] = [60, 70, 80, 90, 100, 120];
const START_ICONS: [&str; 3] = ["azul", "loseta", "puntos"];

/// Pide a la vez los iconos que saldrán al abrirse; de uno en uno se nota.
pub fn preload(cfg: &Config) {
    let size = (cfg.icon_size * cfg.zoom * monitor().1 * cfg.size).ceil() as i32;
    let mut keys = cfg.pins.clone();
    keys.extend([crate::feeds::spotify(), WHATSAPP.into()]);
    keys.extend(wl::list().into_iter().map(|w| w.key));
    wl::preload_icons(keys, size);
}

impl App {
    pub fn new(cfg: Config, shared: Shared, commands: std::sync::mpsc::Sender<Command>, radio: std::sync::mpsc::Sender<bluetooth::Command>, wlan: std::sync::mpsc::Sender<wifi::Command>, stage: HWND, input: HWND, pop_input: HWND) -> Result<Self> {
        let (mon, dpi) = monitor();
        let scale = dpi * cfg.size;
        let gfx = Gfx::new(stage)?;
        let theme = glass::theme(&cfg.theme);
        gfx.set_light(theme.light);
        let dock = Glass::new(&gfx, &gfx.root, 20.0 * scale, scale, theme, cfg.tint)?;
        let tip = gfx.sprite(&gfx.root)?;
        tip.SetOpacity(0.0)?;
        let (battery, installed) = {
            let d = crate::lock(&shared);
            (d.battery, d.installed)
        };
        let mut a = Self {
            battery,
            installed,
            cfg, gfx, shared, stage, input, pop_input, mon, scale, dock, tip,
            base: scale,
            grow: 1.0,
            extra: vec![],
            known: vec![],
            used: HashMap::new(),
            turn: 0,
            sim: simulated(),
            items: vec![],
            tip_for: None,
            tip_text: String::new(),
            tip_w: 0.0,
            pop: None,
            wins: vec![],
            active: 0,
            claude: Snapshot::default(),
            net: Net::None,
            panel: None,
            panel_down: None,
            bt: Default::default(),
            radio,
            wifi: Default::default(),
            wlan,
            fold: None,
            icons: HashMap::new(),
            vol: system::volume(),
            mouse: None,
            mx: 0.0,
            zoom: 0.0,
            trash: 0,
            update: Default::default(),
            files: false,
            pressed: None,
            press_x: 0.0,
            drag: None,
            dock_rect: (0.0, 0.0, 0.0, 0.0),
            input_rect: RECT::default(),
            reserved: None,
            last: Instant::now(),
            animating: true,
            hidden: false,
            explorer: taskbar::real_tray().map_or(0, |t| t.0 as isize),
            covering: 0,
            playing: None,
            messages: vec![],
            games: vec![],
            commands,
            slide: 0.0,
            slide_to: 0.0,
            slide_at: Instant::now(),
            reading: false,
            cfg_time: crate::config::modified(),
        };
        a.share_pins();
        let w = input.0 as isize;
        taskbar::later(move || taskbar::register_appbar(h(w)));
        a.place_stage();
        a.refresh_windows()?;
        a.step()?;
        unsafe {
            let _ = ShowWindow(stage, SW_SHOWNA);
            let _ = ShowWindow(input, SW_SHOWNA);
        }
        Ok(a)
    }

    pub fn animating(&self) -> bool {
        self.animating && !self.hidden
    }

    /// Los paneles encogen la mitad que el dock, para que su texto siga siendo legible.
    fn panel_scale(&self) -> f32 {
        self.base / self.cfg.size * (1.0 + self.cfg.size) / 2.0
    }

    fn wake(&mut self) {
        if !self.animating {
            self.last = Instant::now();
            self.animating = true;
        }
    }

    fn place_stage(&mut self) {
        let hgt = (STAGE_H * self.base) as i32;
        let m = self.mon;
        unsafe {
            let _ = SetWindowPos(
                self.stage, Some(HWND_TOPMOST), m.left, m.bottom - hgt, m.right - m.left, hgt, SWP_NOACTIVATE,
            );
        }
        if self.cfg.hide_taskbar {
            let (w, tall) = (self.input.0 as isize, ((DOCK_H + 2.0 * MARGIN) * self.base) as i32);
            // Windows recoloca todas las ventanas cada vez que se le pide.
            if self.reserved.replace((m, tall)) != Some((m, tall)) {
                taskbar::later(move || taskbar::reserve(h(w), m, tall));
            }
        }
    }

    /// Pone el dock y su panel por encima de todo.
    fn raise(&self) {
        let f = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        for w in [self.stage, self.input, self.pop_input] {
            unsafe {
                let _ = SetWindowPos(w, Some(HWND_TOPMOST), 0, 0, 0, 0, f);
            }
        }
    }

    /// Windows a veces baja el dock detrás de ventanas normales sin quitarle la marca de «siempre visible».
    /// Los menús y avisos de otros programas sí pueden ir por encima.
    fn keep_above(&self) {
        if !self.hidden && [self.stage, self.input].into_iter().any(wl::buried) {
            self.raise();
        }
    }

    // ---------------------------------------------------------------- contenido

    fn desired(&self) -> Vec<(Kind, f32, String)> {
        crate::WATCH_TRASH.store(self.shown("papelera"), std::sync::atomic::Ordering::Relaxed);
        let icon = self.cfg.icon_size;
        let mut v = vec![];
        if self.shown("claude") {
        // Sin ninguna abierta queda solo la mascota, que da paso a las guardadas.
        let s = self.live_session();
        let sig = s.map(|s| format!("{}|{}|{:?}", s.title, s.busy, s.pid));
        v.push((Kind::Session, if s.is_some() { 184.0 } else { SESSION_W }, sig.unwrap_or_default()));
        let c = &self.claude;
        v.push((
            Kind::Usage,
            168.0,
            format!("{}|{}|{:?}|{:?}", c.today.fresh(), c.week.fresh(), c.five_hour, c.seven_day),
        ));
        v.push((Kind::Sep, 1.0, String::new()));
        }
        v.push((Kind::Start, icon, self.cfg.start_icon.clone()));
        let mut keys: Vec<String> = self.cfg.pins.clone();
        // Después de las fijadas, las abiertas.
        for k in &self.known {
            if !keys.iter().any(|p| p.eq_ignore_ascii_case(k)) {
                keys.push(k.clone());
            }
        }
        let mut middle: Vec<(Kind, f32, String)> = vec![];
        for k in keys {
            if self.has_widget(&k) {
                continue;
            }
            if self.cfg.is_pinned(&k) || self.wins.iter().any(|w| w.key.eq_ignore_ascii_case(&k)) {
                middle.push((Kind::App(k), icon, String::new()));
            }
        }
        middle.extend(self.widgets());
        // Lo nuevo no tiene posición guardada: las apps van tras la última app y los widgets, al final.
        let place = |k: &Kind| {
            let id = order_id(k).unwrap_or_default();
            self.cfg.order.iter().position(|o| o.eq_ignore_ascii_case(id))
        };
        let last_app = self.cfg.order.iter().rposition(|o| wl::is_path(o) || o.contains('!') || o.contains("_crx_"));
        middle.sort_by_key(|(k, ..)| match (place(k), k) {
            (Some(p), _) => (p, 0),
            (None, Kind::App(_)) => (last_app.unwrap_or(0), 1),
            _ => (usize::MAX, 0),
        });
        v.extend(middle);
        v.push((Kind::Sep, 1.0, String::new()));
        v.push((Kind::Tray, 28.0, format!("{}", self.pop.as_ref().is_some_and(|p| p.kind == PopKind::Tray && !p.closing))));
        v.push((Kind::Net, 30.0, format!("{:?}", self.net)));
        if self.shown("bluetooth") {
            // Mientras conecta, la firma cambia en cada tic para animar los puntos.
            let phase = self.bt.busy.map(|_| Local::now().timestamp_millis() / 250 % 3);
            v.push((Kind::Bluetooth, 30.0, format!("{:?}|{phase:?}", self.bt)));
        }
        v.push((Kind::Vol, 30.0, format!("{:?}", self.vol)));
        if let Some(b) = self.battery {
            v.push((Kind::Battery, 30.0, format!("{b:?}")));
        }
        v.push((Kind::Prefs, 30.0, String::new()));
        v.push((Kind::Clock, 82.0, Local::now().format("%d%H%M").to_string()));
        v
    }

    /// Ancho disponible, en píxeles.
    fn room(&self) -> f32 {
        let full = (self.mon.right - self.mon.left) as f32;
        self.sim.0.map_or(full, |w| w.min(full))
    }

    /// Si no cabe todo: recoge los widgets, después encoge y, por último, esconde apps tras un «+N».
    fn fit_items(&mut self, want: &mut Vec<(Kind, f32, String)>) {
        let icon = self.cfg.icon_size;
        let cells: Vec<fit::Cell> = want
            .iter()
            .map(|(k, w, _)| {
                let (level, compact) = match k {
                    Kind::Usage => (1, USAGE_W),
                    Kind::WhatsApp => (2, icon),
                    Kind::Spotify => (3, icon),
                    Kind::Session => (4, SESSION_W),
                    _ => (0, 0.0),
                };
                fit::Cell { width: *w, gap: GAP + extra_gap(k), compact, level }
            })
            .collect();
        // Primero las no fijadas y, entre ellas, las que llevan más sin usarse. Nunca la activa ni la que se arrastra.
        let active = self.wins.iter().find(|w| w.hwnd == self.active).map(|w| w.key.as_str()).unwrap_or_default();
        let dragged = self.drag.as_ref().map(|d| d.id.as_str()).unwrap_or_default();
        let mut evict: Vec<(bool, u64, std::cmp::Reverse<usize>)> = want
            .iter()
            .enumerate()
            .filter_map(|(i, (k, ..))| match k {
                Kind::App(k) if !k.eq_ignore_ascii_case(active) && k != dragged => {
                    Some((self.cfg.is_pinned(k), self.used.get(&k.to_lowercase()).copied().unwrap_or(0), std::cmp::Reverse(i)))
                }
                _ => None,
            })
            .collect();
        evict.sort();
        let evict: Vec<usize> = evict.into_iter().map(|e| e.2 .0).collect();
        // Lo que crece el dock con el zoom: el ancho de la campana por el aumento.
        let growth = 2.4 * (icon + GAP) * (self.cfg.zoom - 1.0);
        let room = self.room() / self.base - 2.0 * (PAD + SIDE) - growth;
        let plan = fit::plan(room, &cells, &evict, icon + GAP + extra_gap(&Kind::More));

        let unread = self.messages.len();
        for ((k, w, sig), c) in want.iter_mut().zip(&cells) {
            if c.level > 0 && c.level <= plan.level && *w > c.compact {
                *w = c.compact;
                match k {
                    Kind::WhatsApp => *sig = format!("icono|{unread}"),
                    Kind::Spotify => *sig = "icono".into(),
                    _ => *sig = format!("recogido|{sig}"),
                }
            }
        }
        self.extra.clear();
        let last = want.iter().rposition(|(k, ..)| matches!(k, Kind::App(_)));
        if let (Some(last), false) = (last, plan.hide.is_empty()) {
            let n = plan.hide.len();
            want.insert(last + 1, (Kind::More, icon, n.to_string()));
            let mut i = 0;
            let extra = &mut self.extra;
            want.retain(|(k, ..)| {
                i += 1;
                match k {
                    Kind::App(k) if plan.hide.contains(&(i - 1)) => {
                        extra.push(k.clone());
                        false
                    }
                    _ => true,
                }
            });
        }
        let scale = self.base * plan.scale;
        if (scale - self.scale).abs() > 0.0001 {
            // Se vuelve a dibujar a su tamaño final y se anima desde el que se veía.
            self.grow = if self.items.is_empty() { 1.0 } else { self.scale * self.grow / scale };
            self.scale = scale;
            for i in &mut self.items {
                (i.sig, i.dot_sig) = ("\0".into(), 255);
            }
        }
    }

    fn sync_items(&mut self) -> Result<()> {
        let mut want = self.desired();
        self.fit_items(&mut want);
        let mut old: Vec<Option<Item>> = std::mem::take(&mut self.items).into_iter().map(Some).collect();
        let mut out: Vec<Item> = vec![];
        let first = old.is_empty();
        for (kind, width, sig) in want {
            let hit = old.iter().position(|o| o.as_ref().is_some_and(|o| o.kind == kind));
            let mut it = match hit {
                Some(p) => {
                    // Los que desaparecen conservan su sitio mientras se encogen.
                    let at = old[..p].iter().rposition(|o| o.is_none()).map_or(0, |i| i + 1);
                    for o in &mut old[at..p] {
                        let gone = o.as_ref().is_some_and(|o| matches!(o.kind, Kind::App(_) | Kind::More | Kind::Game(_)) && !self.wanted(&o.kind));
                        if gone {
                            let mut d = o.take().unwrap();
                            d.dying = true;
                            out.push(d);
                        }
                    }
                    old[p].take().unwrap()
                }
                None => {
                    let layer = self.gfx.compositor.CreateContainerVisual()?;
                    self.dock.visual.Children()?.InsertAtTop(&layer)?;
                    let glow = self.gfx.sprite(&layer)?;
                    glow.SetOpacity(0.0)?;
                    let face = self.gfx.sprite(&layer)?;
                    let dot = self.gfx.sprite(&layer)?;
                    Item {
                        kind, width, target: width, icon: 0.0, layer, glow, face, dot,
                        sig: "\0".into(),
                        dot_sig: 255,
                        clipped: false,
                        appear: if first { 1.0 } else { 0.0 },
                        dying: false,
                        hover: 0.0,
                        bounce: None,
                        from: None,
                        shift: 0.0,
                        home: 0.0,
                        gap: 0.0,
                        rect: (0.0, 0.0, 0.0, 0.0),
                    }
                }
            };
            it.dying = false;
            it.target = width;
            it.icon = self.icon_height(&it.kind, width);
            if it.sig != sig {
                it.sig = sig;
                self.draw_item(&it)?;
            }
            out.push(it);
        }
        for mut d in old.into_iter().flatten() {
            d.dying = true;
            out.push(d);
        }
        for i in &mut out {
            let exe = crate::feeds::spotify();
            let key = match &i.kind {
                Kind::App(k) => Some(k.as_str()),
                Kind::Spotify => Some(exe.as_str()),
                Kind::WhatsApp => Some(WHATSAPP),
                _ => None,
            };
            if let Some(k) = key {
                let mine = |w: &&Win| w.key.eq_ignore_ascii_case(k);
                let n = self.wins.iter().filter(mine).count();
                let act = self.wins.iter().filter(mine).any(|w| w.hwnd == self.active);
                let sig = if n == 0 || i.icon == 0.0 { 0 } else if act { 2 } else { 1 };
                if i.dot_sig != sig {
                    i.dot_sig = sig;
                    let w = [0.0, 4.0, 14.0][sig as usize];
                    self.gfx.paint(&i.dot, 14.0, 4.0, self.scale, |p| {
                        if w > 0.0 {
                            p.rounded((14.0 - w) / 2.0, 0.0, w, 4.0, 2.0, if sig == 2 { WHITE } else { DIM });
                        }
                    })?;
                }
            }
        }
        for n in 0..out.len() {
            let block = matches!((&out[n].kind, out.get(n + 1).map(|i| &i.kind)), (Kind::Game(_), Some(Kind::Game(_))));
            out[n].gap = if block { -1.0 } else { extra_gap(&out[n].kind) };
        }
        self.items = out;
        self.wake();
        Ok(())
    }

    fn wanted(&self, k: &Kind) -> bool {
        match k {
            Kind::App(k) => {
                (self.cfg.is_pinned(k) || self.wins.iter().any(|w| w.key.eq_ignore_ascii_case(k))) && !self.extra.contains(k)
            }
            Kind::More => !self.extra.is_empty(),
            Kind::Game(g) => self.games.iter().any(|x| x.id == *g),
            _ => true,
        }
    }

    fn draw_app_icon(&self, it: &Item, key: &str, badge: usize) -> Result<()> {
        let big = self.cfg.icon_size * self.cfg.zoom;
        let size = (big * self.scale).ceil() as i32;
        let odd = wl::is_path(key) && !key.to_lowercase().ends_with(".exe");
        let own = self.wins.iter().find(|w| odd && w.key.eq_ignore_ascii_case(key));
        let px = own.and_then(|w| wl::window_icon(wl::h(w.hwnd), size)).or_else(|| wl::ready_icon(key, size));
        self.gfx.paint(&it.face, big, big, self.scale, |p| {
            match &px {
                Some(i) => {
                    even_image(p, i, big)
                }
                None => {
                    p.rounded(big * 0.055, big * 0.055, big * 0.89, big * 0.89, big * 0.2, FAINT);
                    let l: String = wl::app_name(key).chars().take(1).collect();
                    p.text(&l.to_uppercase(), 0.0, 0.0, big, big, big * 0.5, true, Align::Center, WHITE);
                }
            }
            if badge > 0 {
                let d = big * 0.42;
                p.rounded(big - d, 0.0, d, d, d / 2.0, RED);
                let t = if badge > 9 { "9+".into() } else { badge.to_string() };
                p.text(&t, big - d, 0.0, d, d, d * 0.62, true, Align::Center, [1.0; 4]);
            }
        })
    }

    fn widgets(&self) -> Vec<(Kind, f32, String)> {
        let icon = self.cfg.icon_size;
        let spotify = || match &self.playing {
            Some(t) => {
                let art = t.art.as_ref().map(|a| std::sync::Arc::as_ptr(&a.0) as usize);
                let bar = (t.progress() * 150.0) as i32;
                (Kind::Spotify, MEDIA_W, format!("{}|{}|{}|{art:?}|{bar}", t.title, t.artist, t.playing))
            }
            None => (Kind::Spotify, icon, "icono".into()),
        };
        let mut v = vec![];
        for (w, _) in WIDGETS.iter().filter(|w| self.shown(w.0)) {
            match *w {
                "spotify" => v.push(spotify()),
                "youtube" => v.push((Kind::YouTube, icon, String::new())),
                "whatsapp" if self.messages.is_empty() => v.push((Kind::WhatsApp, icon, "icono".into())),
                "whatsapp" => {
                    let ids: Vec<_> = self.messages.iter().map(|m| (m.id, claude::ago(m.at))).collect();
                    v.push((Kind::WhatsApp, 196.0, format!("{ids:?}")))
                }
                "steam" => v.extend(
                    self.games.iter().map(|g| (Kind::Game(g.id.clone()), GAME_W, format!("{}", g.art.is_some()))),
                ),
                "papelera" => v.push((Kind::Trash, icon, format!("{}", self.trash > 0))),
                _ => {}
            }
        }
        v.dedup_by(|a, b| a.0 == b.0);
        v
    }

    fn has_app(&self, widget: &str) -> bool {
        match widget {
            "claude" => self.installed.claude,
            "spotify" => self.installed.spotify,
            "whatsapp" => self.installed.whatsapp,
            "steam" => self.installed.steam,
            "bluetooth" => self.bt.present,
            _ => true,
        }
    }

    /// Un widget sale si su app está instalada y el usuario no lo ha quitado.
    fn shown(&self, widget: &str) -> bool {
        if OPTIONAL.contains(&widget) {
            return self.cfg.extras.iter().any(|e| e == widget);
        }
        self.has_app(widget) && !self.cfg.hidden.iter().any(|h| h == widget)
    }

    /// Las apps que ya tienen widget no se repiten entre los iconos.
    fn has_widget(&self, key: &str) -> bool {
        (self.shown("spotify") && key.eq_ignore_ascii_case(&crate::feeds::spotify()))
            || (self.shown("whatsapp") && key.eq_ignore_ascii_case(WHATSAPP))
    }

    fn icon_height(&self, k: &Kind, width: f32) -> f32 {
        match k {
            Kind::App(_) | Kind::More | Kind::Start | Kind::YouTube | Kind::Trash => self.cfg.icon_size,
            Kind::Game(_) => GAME_H,
            Kind::Spotify | Kind::WhatsApp if width == self.cfg.icon_size => self.cfg.icon_size,
            _ => 0.0,
        }
    }

    /// Posición del ratón dentro de un elemento, en unidades sin escala.
    fn local_x(&self, k: &Kind) -> f32 {
        let r = self.items.iter().find(|i| i.kind == *k).map_or(0.0, |i| i.rect.0);
        self.mouse.map_or(0.0, |m| (m.0 - r) / self.scale)
    }

    fn open_or_focus(&mut self, k: Kind, key: &str) {
        match self.wins.iter().find(|w| w.key.eq_ignore_ascii_case(key)) {
            Some(w) if w.hwnd == self.active && unsafe { !IsIconic(h(w.hwnd)).as_bool() } => wl::minimize(h(w.hwnd)),
            Some(w) => wl::activate(h(w.hwnd)),
            None => {
                wl::launch(key);
                self.bounce(k);
            }
        }
    }

    fn bounce(&mut self, k: Kind) {
        if let Some(i) = self.items.iter_mut().find(|i| i.kind == k) {
            i.bounce = Some(Instant::now());
        }
        self.wake();
    }

    fn click_spotify(&mut self) {
        let x = self.local_x(&Kind::Spotify);
        if self.playing.is_some() && x > MEDIA_W - 56.0 {
            let _ = self.commands.send(if x > MEDIA_W - 28.0 { Command::Next } else { Command::Toggle });
            return;
        }
        self.open_or_focus(Kind::Spotify, &crate::feeds::spotify());
    }

    /// Va a la ventana que ya tiene YouTube delante, o lo abre en el navegador.
    fn click_youtube(&mut self) {
        if let Some(w) = self.wins.iter().find(|w| w.title.contains("YouTube")) {
            return wl::activate(h(w.hwnd));
        }
        wl::open("https://www.youtube.com/");
        self.bounce(Kind::YouTube);
    }

    fn redraw(&self, k: &Kind) -> Result<()> {
        self.items.iter().find(|i| i.kind == *k).map_or(Ok(()), |i| self.draw_item(i))
    }

    fn step_slide(&mut self, hover: Option<usize>, dt: f32) -> Result<bool> {
        if self.messages.is_empty() {
            return Ok(false);
        }
        if self.items.iter().any(|i| i.kind == Kind::WhatsApp && i.icon > 0.0) {
            // Recogido no hay carrusel que mover; el mensaje se lee en la etiqueta.
            self.reading = hover.is_some_and(|i| self.items[i].kind == Kind::WhatsApp);
            self.slide = self.slide_to;
            return Ok(false);
        }
        let reading = hover.is_some_and(|i| self.items[i].kind == Kind::WhatsApp);
        let moving = self.slide != self.slide_to;
        let busy = moving && approach(&mut self.slide, self.slide_to, dt, 14.0);
        if moving || reading != self.reading {
            self.reading = reading;
            self.redraw(&Kind::WhatsApp)?;
        }
        Ok(busy)
    }

    fn draw_item(
&self, it: &Item) -> Result<()> {
        let s = self.scale;
        let (w, hh) = (it.target, DOCK_H);
        if it.icon == 0.0 && it.kind != Kind::Sep {
            self.gfx.paint(&it.glow, w + 8.0, hh - 12.0, s, |p| {
                p.rounded(0.0, 0.0, w + 8.0, hh - 12.0, 12.0, [1.0, 1.0, 1.0, 0.13])
            })?;
        }
        match &it.kind {
            Kind::App(k) => self.draw_app_icon(it, k, 0),
            Kind::More => {
                let big = self.cfg.icon_size * self.cfg.zoom;
                self.gfx.paint(&it.face, big, big, s, |p| {
                    let m = big * 0.07;
                    p.rounded(m, m, big - 2.0 * m, big - 2.0 * m, big * 0.22, [1.0, 1.0, 1.0, 0.17]);
                    p.text(&format!("+{}", it.sig), 0.0, 0.0, big, big, big * 0.36, true, Align::Center, WHITE);
                })
            }
            Kind::Game(id) => {
                let g = self.games.iter().find(|g| g.id == *id);
                let (gw, gh) = (GAME_W * self.cfg.zoom, GAME_H * self.cfg.zoom);
                self.gfx.paint(&it.face, gw, gh, s, |p| {
                    p.rounded(0.0, 0.0, gw, gh, 7.0 * self.cfg.zoom, FAINT);
                    match g.and_then(|g| g.art.as_ref()) {
                        Some(a) => p.image_rounded(&a.0, 0.0, 0.0, gw, gh, 6.0 * self.cfg.zoom),
                        None => {
                            let n: String = g.map(|g| g.name.chars().take(1).collect()).unwrap_or_default();
                            p.text(&n, 0.0, 0.0, gw, gh, gw * 0.6, true, Align::Center, WHITE);
                        }
                    }
                })
            }
            Kind::Spotify if it.icon > 0.0 => self.draw_app_icon(it, &crate::feeds::spotify(), 0),
            Kind::Trash => {
                let big = self.cfg.icon_size * self.cfg.zoom;
                let px = wl::trash_icon(self.trash > 0, (big * s).ceil() as i32);
                self.gfx.paint(&it.face, big, big, s, |p| match &px {
                    Some(i) => even_image(p, i, big),
                    None => p.glyph("\u{E74D}", 0.0, 0.0, big, big, big * 0.7, WHITE),
                })
            }
            Kind::YouTube => {
                let big = self.cfg.icon_size * self.cfg.zoom;
                self.gfx.paint(&it.face, big, big, s, |p| {
                    p.rounded(0.0, big * 0.14, big, big * 0.72, big * 0.2, TUBE);
                    p.play(big * 0.5, big * 0.5, big * 0.27, [1.0; 4]);
                })
            }
            Kind::Spotify => {
                let Some(t) = &self.playing else { return Ok(()) };
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    match &t.art {
                        Some(a) => p.image_rounded(&a.0, 2.0, 12.0, 42.0, 42.0, 8.0),
                        None => {
                            p.rounded(2.0, 12.0, 42.0, 42.0, 8.0, GREEN);
                            p.play(23.0, 33.0, 15.0, [1.0; 4]);
                        }
                    }
                    let tw = w - 52.0 - 58.0;
                    p.text(&t.title, 52.0, 10.0, tw, 19.0, 12.5, true, Align::Left, WHITE);
                    p.text(&t.artist, 52.0, 27.0, tw, 17.0, 11.5, false, Align::Left, DIM);
                    p.bar(52.0, 49.0, tw, 3.5, t.progress(), GREEN);
                    p.glyph(if t.playing { "\u{E769}" } else { "\u{E768}" }, w - 54.0, 0.0, 26.0, hh, 16.0, WHITE);
                    p.glyph("\u{E893}", w - 27.0, 0.0, 26.0, hh, 14.0, WHITE);
                })
            }
            Kind::WhatsApp if it.icon > 0.0 => self.draw_app_icon(it, WHATSAPP, self.messages.len()),
            Kind::WhatsApp => {
                let n = self.messages.len();
                let icon = wl::app_icon(WHATSAPP, (36.0 * s).ceil() as i32);
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    if let Some(i) = &icon {
                        p.image(i, 2.0, 15.0, 36.0, 36.0);
                    }
                    if n == 0 {
                        return;
                    }
                    let at = self.slide.floor();
                    for k in 0..2 {
                        let m = &self.messages[(at as i64 + k).rem_euclid(n as i64) as usize];
                        let y = (at + k as f32 - self.slide) * hh;
                        if y >= hh {
                            break;
                        }
                        p.text(&m.from, 46.0, y + 14.0, w - 78.0, 20.0, 12.5, true, Align::Left, WHITE);
                        let t = if self.reading { m.text.clone() } else { t!("new_message", claude::ago(m.at)) };
                        p.text(&t, 46.0, y + 33.0, w - 50.0, 18.0, 11.5, false, Align::Left, DIM);
                    }
                    if n > 1 {
                        let i = (self.slide_to as i64).rem_euclid(n as i64) + 1;
                        p.text(&format!("{i}/{n}"), w - 34.0, 14.0, 30.0, 20.0, 10.5, false, Align::Right, DIM);
                    }
                })
            }
            Kind::Start => {
                let big = self.cfg.icon_size * self.cfg.zoom;
                self.gfx.paint(&it.face, big, big, s, |p| match self.cfg.start_icon.as_str() {
                    // Los cuatro paneles sobre una loseta translúcida.
                    "loseta" => {
                        let m = big * 0.06;
                        p.rounded(m, m, big - 2.0 * m, big - 2.0 * m, big * 0.21, [1.0, 1.0, 1.0, 0.17]);
                        panes(p, big, 0.17, 0.05, 0.04, [WHITE; 4]);
                    }
                    // Cuadrícula de puntos, tipo lanzador.
                    "puntos" => {
                        let (d, g) = (big * 0.17, big * 0.09);
                        let o = (big - 3.0 * d - 2.0 * g) / 2.0;
                        for i in 0..9 {
                            let (x, y) = ((i % 3) as f32, (i / 3) as f32);
                            p.rounded(o + x * (d + g), o + y * (d + g), d, d, d / 2.0, WHITE);
                        }
                    }
                    // Azul, sin fondo, como en la barra de Windows 11.
                    _ => panes(
                        p, big, 0.378, 0.047, 0.047,
                        [[0.45, 0.85, 1.0, 1.0], [0.27, 0.74, 0.98, 1.0], [0.25, 0.71, 0.97, 1.0], [0.05, 0.53, 0.88, 1.0]],
                    ),
                })
            }
            Kind::Sep => self.gfx.paint(&it.face, 1.0, hh, s, |p| {
                p.rounded(0.0, 15.0, 1.0, hh - 30.0, 0.5, [1.0, 1.0, 1.0, 0.24])
            }),
            Kind::Session => {
                let l = self.live_session();
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    p.mascot(21.0, hh / 2.0, 36.0, s);
                    if w <= SESSION_W {
                        if let Some(c) = l.map(|l| if l.busy { AMBER } else { GREEN }) {
                            p.rounded(17.0, 55.0, 8.0, 4.0, 2.0, c);
                        }
                        return;
                    }
                    let Some(l) = l else { return };
                    p.text(&l.title, 47.0, 14.0, w - 49.0, 20.0, 12.5, true, Align::Left, WHITE);
                    let (c, t) = match (l.pid, l.busy) {
                        (Some(_), true) => (AMBER, t!("working").to_string()),
                        (Some(_), false) => (GREEN, t!("waiting").to_string()),
                        _ => ([1.0, 1.0, 1.0, 0.4], claude::ago(l.modified)),
                    };
                    p.rounded(47.0, 40.0, 6.0, 6.0, 3.0, c);
                    p.text(&t, 58.0, 33.0, w - 60.0, 20.0, 11.5, false, Align::Left, DIM);
                })
            }
            Kind::Usage => {
                let c = &self.claude;
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    let t = t!("today_value", claude::human(c.today.fresh()));
                    let k = t!("week_value", claude::human(c.week.fresh()));
                    if w <= USAGE_W {
                        let pc = |l: Option<Limit>| l.map(|l| (percent(l.percent), limit_color(l.percent)));
                        let human = |n| (claude::human(n), WHITE);
                        let none = c.five_hour.is_none() && c.seven_day.is_none();
                        let rows = if none {
                            [(t!("today"), human(c.today.fresh())), (t!("days_7"), human(c.week.fresh()))]
                        } else {
                            [(t!("hours_5"), pc(c.five_hour).unwrap_or(("–".into(), DIM))), (t!("days_7"), pc(c.seven_day).unwrap_or(("–".into(), DIM)))]
                        };
                        for (y, (n, (t, k))) in [15.0, 33.0].into_iter().zip(rows) {
                            p.text(n, 4.0, y, 28.0, 18.0, 11.0, false, Align::Left, DIM);
                            p.text(&t, 28.0, y, w - 32.0, 18.0, 12.0, true, Align::Right, k);
                        }
                        return;
                    }
                    if c.five_hour.is_none() && c.seven_day.is_none() {
                        p.text(t!("claude_tokens"), 4.0, 13.0, w - 8.0, 18.0, 11.0, false, Align::Left, DIM);
                        p.text(&t, 4.0, 32.0, 80.0, 20.0, 12.5, true, Align::Left, WHITE);
                        p.text(&k, 78.0, 32.0, w - 82.0, 20.0, 12.5, true, Align::Right, WHITE);
                        return;
                    }
                    p.text(&t, 4.0, 8.0, 80.0, 17.0, 11.5, true, Align::Left, WHITE);
                    p.text(&k, 78.0, 8.0, w - 82.0, 17.0, 11.5, false, Align::Right, DIM);
                    for (y, n, l) in [(25.0, t!("hours_5"), c.five_hour), (41.0, t!("days_7"), c.seven_day)] {
                        p.text(n, 4.0, y, 24.0, 16.0, 10.5, false, Align::Left, DIM);
                        let f = l.map_or(0.0, |l| l.percent);
                        p.bar(29.0, y + 5.5, w - 72.0, 5.0, f as f32 / 100.0, limit_color(f));
                        let t = l.map_or("–".into(), |l| percent(l.percent));
                        p.text(&t, w - 40.0, y, 36.0, 16.0, 10.5, true, Align::Right, WHITE);
                    }
                })
            }
            Kind::Tray => {
                let open = it.sig == "true";
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    p.glyph(if open { "\u{E70D}" } else { "\u{E70E}" }, 0.0, 0.0, w, hh, 13.0, WHITE)
                })
            }
            Kind::Net => {
                let (g, ghost) = match &self.net {
                    Net::None => ("\u{F384}", false),
                    Net::Wired(_) => ("\u{E839}", false),
                    Net::Wifi(_, b) => (wifi_glyph(*b), true),
                };
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    if ghost {
                        p.glyph("\u{E701}", 0.0, 0.0, w, hh, 18.0, [1.0, 1.0, 1.0, 0.25]);
                    }
                    p.glyph(g, 0.0, 0.0, w, hh, 18.0, WHITE)
                })
            }
            Kind::Bluetooth => {
                let b = &self.bt;
                let on = b.devices.iter().any(|d| d.connected);
                let c = match b.failed {
                    Some(_) => RED,
                    _ if on || b.busy.is_some() => WHITE,
                    _ if b.on => [1.0, 1.0, 1.0, 0.6],
                    _ => [1.0, 1.0, 1.0, 0.25],
                };
                let phase = b.busy.map(|_| Local::now().timestamp_millis() / 250 % 3);
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    p.glyph("\u{E702}", 0.0, 0.0, w, hh, 18.0, c);
                    let y = hh / 2.0 + 14.0;
                    if let Some(n) = phase {
                        for i in 0..3 {
                            let a = if i == n { 1.0 } else { 0.35 };
                            p.rounded(w / 2.0 - 7.5 + 6.0 * i as f32, y, 3.0, 3.0, 1.5, [BLUE[0], BLUE[1], BLUE[2], a]);
                        }
                    } else if on {
                        p.rounded(w / 2.0 - 4.0, y, 8.0, 3.0, 1.5, BLUE);
                    }
                })
            }
            Kind::Vol => {
                let v = self.vol;
                self.gfx.paint(&it.face, w, hh, s, |p| p.glyph(volume_glyph(&v), 0.0, 0.0, w, hh, 18.0, WHITE))
            }
            Kind::Battery => {
                let Some(b) = self.battery else { return Ok(()) };
                let level = (b.percent as u32 + 5) / 10;
                let code = match (b.charging, level) {
                    (false, 10) => 0xE83F,
                    (false, l) => 0xE850 + l,
                    (true, 10) => 0xEA93,
                    (true, 9) => 0xE83E,
                    (true, l) => 0xE85A + l,
                };
                let g = char::from_u32(code).unwrap_or_default().to_string();
                let c = if !b.charging && b.percent <= 15 { RED } else { WHITE };
                self.gfx.paint(&it.face, w, hh, s, |p| p.glyph(&g, 0.0, 0.0, w, hh, 19.0, c))
            }
            Kind::Prefs => {
                self.gfx.paint(&it.face, w, hh, s, |p| p.gear(w / 2.0, hh / 2.0, [1.0, 1.0, 1.0, 0.8]))
            }
            Kind::Clock => {
                let n = Local::now();
                let day = t!("days").split(' ').nth(n.weekday().num_days_from_monday() as usize).unwrap_or("");
                let month = t!("months").split(' ').nth(n.month0() as usize).unwrap_or("");
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    p.text(&n.format("%H:%M").to_string(), 0.0, 13.0, w, 22.0, 15.0, true, Align::Center, WHITE);
                    p.text(&t!("date", day, n.day(), month), 0.0, 33.0, w, 18.0, 11.5, false, Align::Center, DIM);
                })
            }
        }
    }

    fn refresh_windows(&mut self) -> Result<()> {
        self.wins = wl::list();
        // Una app fijada puede actualizarse con el dock abierto.
        if self.cfg.settle() {
            self.cfg.save();
            self.cfg_time = crate::config::modified();
        }
        self.wins.extend(invented_apps(self.sim.1));
        let fg = unsafe { GetForegroundWindow() };
        if fg != self.input && fg != self.pop_input {
            self.active = fg.0 as isize;
        }
        let (wins, known, used) = (&self.wins, &mut self.known, &mut self.used);
        known.retain(|k| wins.iter().any(|w| w.key.eq_ignore_ascii_case(k)));
        used.retain(|k, _| wins.iter().any(|w| w.key.eq_ignore_ascii_case(k)));
        // La lista viene de delante hacia atrás: las del fondo son las menos recientes.
        for w in wins.iter().rev() {
            if !known.iter().any(|k| k.eq_ignore_ascii_case(&w.key)) {
                known.push(w.key.clone());
            }
            used.entry(w.key.to_lowercase()).or_insert_with(|| {
                self.turn += 1;
                self.turn
            });
        }
        if let Some(w) = wins.iter().find(|w| w.hwnd == self.active) {
            self.turn += 1;
            used.insert(w.key.to_lowercase(), self.turn);
        }
        self.sync_items()
    }

    // ---------------------------------------------------------------- animación

    pub fn step(&mut self) -> Result<()> {
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        let scaling = self.grow != 1.0;
        let mut busy = approach(&mut self.grow, 1.0, dt, 14.0);
        let s = self.scale * self.grow;

        let hover = self.hovered();
        let on_icon = hover.is_some_and(|i| self.items[i].icon > 0.0);
        busy |= approach(&mut self.zoom, if on_icon { 1.0 } else { 0.0 }, dt, 16.0);
        if let Some((x, _)) = self.mouse {
            if self.zoom < 0.05 {
                self.mx = x;
            }
            busy |= approach(&mut self.mx, x, dt, 40.0);
        }

        // 1. Disposición en reposo.
        let ease = |a: f32| a * a * (3.0 - 2.0 * a);
        let mut cells = vec![];
        for i in &mut self.items {
            busy |= approach(&mut i.appear, if i.dying { 0.0 } else { 1.0 }, dt, 14.0);
            busy |= approach(&mut i.width, i.target, dt, 14.0);
            let extra = i.gap;
            cells.push((i.width * s * ease(i.appear), (GAP + extra) * s * ease(i.appear)));
        }
        self.items.retain(|i| {
            let keep = !i.dying || i.appear > 0.0;
            if !keep {
                let _ = self.dock.visual.Children().and_then(|c| c.Remove(&i.layer));
            }
            keep
        });
        cells.truncate(self.items.len().max(cells.len()));
        if cells.len() != self.items.len() {
            cells = self
                .items
                .iter()
                .map(|i| {
                    let e = i.gap;
                    (i.width * s * ease(i.appear), (GAP + e) * s * ease(i.appear))
                })
                .collect();
        }
        let sum: f32 = cells.iter().map(|c| c.0 + c.1).sum::<f32>() - GAP * s;
        let full = (self.mon.right - self.mon.left) as f32;
        let left = (full - sum) / 2.0;

        // 2. Aumento bajo el cursor, sin que se mueva el punto que se está señalando.
        let reach = 2.4 * (self.cfg.icon_size + GAP) * s;
        let (mut b, mut n) = (left, left);
        let mut at = None;
        let mut widths = vec![];
        for (i, (w, g)) in self.items.iter().zip(&cells) {
            let d = ((self.mx - (b + w / 2.0)) / reach).abs();
            let f = if i.icon > 0.0 && d < 1.0 {
                (d * std::f32::consts::FRAC_PI_2).cos().powi(2)
            } else {
                0.0
            };
            let k = 1.0 + (self.cfg.zoom - 1.0) * f * self.zoom;
            let cell = w + g;
            if at.is_none() && self.mx < b + cell {
                at = Some(n + ((self.mx - b) / cell.max(0.01)).max(0.0) * (w * k + g));
            }
            widths.push((w * k, k));
            b += cell;
            n += w * k + g;
        }
        let grown = n - left - GAP * s;
        let shift = if self.zoom > 0.0 { self.mx.clamp(left, left + sum) - at.unwrap_or(n - GAP * s) } else { 0.0 };

        // 3. Colocar.
        let mut trash = None;
        let dock_h = DOCK_H * s;
        // Más pequeño, queda centrado en el espacio que ya tenía reservado.
        let top = (STAGE_H - MARGIN - DOCK_H / 2.0) * self.base - dock_h / 2.0;
        let (wide, side) = (grown + 2.0 * PAD * s, SIDE * self.base / 2.0);
        let edge = (full - self.room()) / 2.0 + side;
        let mut dx = left + shift - PAD * s;
        if wide <= full - 2.0 * edge {
            dx = dx.clamp(edge, full - edge - wide);
        }
        self.dock_rect = (dx, top, grown + 2.0 * PAD * s, dock_h);
        self.dock.place(dx.round(), top.round(), self.dock_rect.2.round(), dock_h.round())?;
        let mut x = PAD * s;
        let mut overflow = 0f32;
        let mut drag_from: Option<f32> = None;
        for (idx, i) in self.items.iter_mut().enumerate() {
            let (w, k) = widths[idx];
            let is_icon = i.icon > 0.0;
            busy |= approach(&mut i.hover, if hover == Some(idx) { 1.0 } else { 0.0 }, dt, 18.0);
            let (y, hh) = if is_icon {
                let size = i.icon * s * k;
                let mut y = dock_h - (DOCK_H - i.icon) / 2.0 * s - size;
                if let Some(t) = i.bounce {
                    let t = t.elapsed().as_secs_f32() / 0.9;
                    if t < 1.0 {
                        y -= (t * std::f32::consts::TAU).sin().abs() * 14.0 * s * (1.0 - t);
                        busy = true;
                    } else {
                        i.bounce = None;
                    }
                }
                (if i.dot_sig == 255 { y } else { y - 1.5 * s }, size)
            } else {
                (0.0, dock_h)
            };
            // Deslizarse desde el sitio anterior, o seguir al ratón si se está arrastrando.
            i.home = x;
            if let Some(f) = i.from.take() {
                i.shift = f - x;
            }
            busy |= approach(&mut i.shift, 0.0, dt, 16.0);
            let (mut x_now, mut y) = (x + i.shift, y);
            if let (Some(d), Some((mx, _))) = (&self.drag, self.mouse) {
                if order_id(&i.kind) == Some(&d.id) {
                    let first = *drag_from.get_or_insert(x);
                    x_now = mx - dx - d.grab + (x - first);
                    i.shift = x_now - x;
                    if is_icon {
                        y -= 7.0 * s;
                    }
                }
            }
            overflow = overflow.max(-y);
            i.rect = (dx + x, top + y, w, hh);
            if i.kind == Kind::Trash && !i.dying {
                let l = self.mon.left + i.rect.0 as i32;
                trash = Some((l, l + w as i32));
            }
            i.layer.SetOffset(Vector3 { X: x_now, Y: y, Z: 0.0 })?;
            i.layer.SetOpacity(i.appear)?;
            if scaling {
                // Lo dibujado al tamaño final se estira hasta que termina la animación.
                i.dot.SetSize(Vector2 { X: (14.0 * s).ceil(), Y: (4.0 * s).ceil() })?;
                if !is_icon {
                    i.face.SetSize(Vector2 { X: (i.target * s).ceil(), Y: dock_h.ceil() })?;
                    i.glow.SetSize(Vector2 { X: ((i.target + 8.0) * s).ceil(), Y: ((DOCK_H - 12.0) * s).ceil() })?;
                }
            }
            // Mientras se despliega o recoge, el contenido se descubre sin deformarse.
            let resizing = (i.width - i.target).abs() > 0.5;
            if resizing {
                let c = self.gfx.compositor.CreateRectangleClip()?;
                c.SetTop(-200.0 * s)?;
                c.SetBottom(200.0 * s)?;
                c.SetRight(w)?;
                i.layer.SetClip(&c)?;
                i.clipped = true;
            } else if i.clipped {
                i.layer.SetClip(None)?;
                i.clipped = false;
            }
            if is_icon {
                i.glow.SetOpacity(0.0)?;
                let fw = if resizing { i.target * s * k } else { w };
                i.face.SetSize(Vector2 { X: fw, Y: hh * ease(i.appear) })?;
                i.dot.SetOffset(Vector3 { X: (w - 14.0 * s) / 2.0, Y: hh + 3.0 * s, Z: 0.0 })?;
            } else {
                i.layer.SetOffset(Vector3 { X: x_now.round(), Y: 0.0, Z: 0.0 })?;
                i.glow.SetOffset(Vector3 { X: -4.0 * s, Y: 6.0 * s, Z: 0.0 })?;
                i.glow.SetOpacity(i.hover)?;
            }
            x += w + cells[idx].1;
        }
        crate::drop::set_trash(trash);

        busy |= self.step_slide(hover, dt)?;
        busy |= self.step_tip(hover)?;
        busy |= self.step_popup(dt)?;

        // 4. Zona que recibe el ratón: el dock y, al aumentar, lo que sobresale.
        let up = if self.zoom > 0.0 { overflow.max(0.0) } else { 0.0 };
        let r = self.to_screen(dx, top - up, self.dock_rect.2, dock_h + up);
        if r != self.input_rect {
            self.input_rect = r;
            unsafe {
                let f = SWP_NOACTIVATE | SWP_NOZORDER;
                let _ = SetWindowPos(self.input, None, r.left, r.top, r.right - r.left, r.bottom - r.top, f);
            }
        }
        self.animating = busy;
        Ok(())
    }

    fn to_screen(&self, x: f32, y: f32, w: f32, hh: f32) -> RECT {
        let oy = self.mon.bottom - (STAGE_H * self.base) as i32;
        let (l, t) = (self.mon.left + x.round() as i32, oy + y.round() as i32);
        RECT { left: l, top: t, right: l + w.round() as i32, bottom: t + hh.round() as i32 }
    }

    fn hovered(&self) -> Option<usize> {
        if self.drag.is_some() {
            return None;
        }
        let (x, y) = self.mouse?;
        self.items.iter().position(|i| {
            let g = (GAP + i.gap) * self.scale / 2.0;
            let r = i.rect;
            i.kind != Kind::Sep && !i.dying && x >= r.0 - g && x < r.0 + r.2 + g && (y >= r.1 || y >= self.dock_rect.1)
        })
    }

    fn tip_label(&self, k: &Kind) -> String {
        match k {
            Kind::Start => t!("start").into(),
            Kind::App(k) => wl::app_name(k),
            Kind::More => match self.extra.len() {
                1 => t!("more_one").into(),
                n => t!("more_many", n),
            },
            Kind::Session => self.live_session().map_or(t!("sessions").into(), |s| t!("go_to", s.title)),
            Kind::YouTube => "YouTube".into(),
            Kind::Trash => match self.trash {
                0 => t!("trash_empty").into(),
                1 => t!("trash_one").into(),
                n => t!("trash_many", n),
            },
            Kind::Spotify => match &self.playing {
                Some(t) if t.artist.is_empty() => t.title.clone(),
                Some(t) => format!("{} — {}", t.title, t.artist),
                None => "Spotify".into(),
            },
            Kind::WhatsApp => match self.messages.len() {
                0 => "WhatsApp".into(),
                n => self.messages[(self.slide_to as i64).rem_euclid(n as i64) as usize].text.clone(),
            },
            Kind::Game(g) => {
                self.games.iter().find(|x| x.id == *g).map_or(String::new(), |g| t!("play_game", g.name))
            }
            Kind::Usage => t!("usage_title").into(),
            Kind::Tray => t!("hidden_icons").into(),
            Kind::Net => match &self.net {
                Net::None => t!("no_internet").into(),
                Net::Wired(n) => t!("wired", n),
                Net::Wifi(n, _) => format!("Wi-Fi: {n}"),
            },
            Kind::Bluetooth => self.bluetooth_tip(),
            Kind::Vol if !self.vol.present => t!("no_audio").into(),
            Kind::Vol if self.vol.muted => t!("muted").into(),
            Kind::Vol => t!("volume_tip", percent(self.vol.level as f64 * 100.0)),
            Kind::Battery => self.battery.map_or(String::new(), |b| {
                t!(if b.charging { "battery_plugged" } else { "battery_tip" }, percent(b.percent as f64))
            }),
            Kind::Prefs => t!("prefs_tip").into(),
            _ => t!("clock_tip").into(),
        }
    }

    fn step_tip(&mut self, hover: Option<usize>) -> Result<bool> {
        let Some(i) = hover.filter(|_| self.pop.is_none()) else {
            self.tip_for = None;
            self.tip.SetOpacity(0.0)?;
            return Ok(false);
        };
        let kind = self.items[i].kind.clone();
        if self.tip_for.as_ref() != Some(&kind) || matches!(kind, Kind::Vol | Kind::WhatsApp | Kind::Spotify | Kind::Trash) {
            let t = self.tip_label(&kind);
            if t != self.tip_text {
                self.tip_w = (self.gfx.text_width(&t, 12.5, false) + 24.0).min(420.0);
                let w = self.tip_w;
                let back = if glass::theme(&self.cfg.theme).light { [0.97, 0.98, 1.0, 0.95] } else { [0.10, 0.11, 0.14, 0.92] };
                self.gfx.paint(&self.tip, w, 28.0, self.panel_scale(), |p| {
                    p.rounded(0.0, 0.0, w, 28.0, 9.0, back);
                    p.text(&t, 12.0, 0.0, w - 23.0, 27.0, 12.5, false, Align::Left, WHITE);
                })?;
                self.tip_text = t;
            }
            self.tip_for = Some(kind);
        }
        let s = self.panel_scale();
        let r = self.items[i].rect;
        let full = (self.mon.right - self.mon.left) as f32;
        let x = (r.0 + (r.2 - self.tip_w * s) / 2.0).clamp(6.0, full - self.tip_w * s - 6.0);
        let y = r.1.min(self.dock_rect.1) - 38.0 * s;
        self.tip.SetOffset(Vector3 { X: x.round(), Y: y.round(), Z: 0.0 })?;
        self.tip.SetOpacity(1.0)?;
        Ok(false)
    }

    // ---------------------------------------------------------------- paneles

    fn toggle_popup(&mut self, kind: PopKind) -> Result<()> {
        if self.pop.as_ref().is_some_and(|p| p.kind == kind && !p.closing) {
            self.close_popup();
            return Ok(());
        }
        let anchor = match kind {
            PopKind::Tray => Kind::Tray,
            PopKind::Usage => Kind::Usage,
            PopKind::Volume => Kind::Vol,
            PopKind::Bluetooth => Kind::Bluetooth,
            PopKind::Wifi => Kind::Net,
            PopKind::Sessions => Kind::Session,
            _ => Kind::Prefs,
        };
        self.fold = None;
        self.open_popup(kind, anchor, vec![], None)
    }

    fn open_popup(&mut self, kind: PopKind, anchor: Kind, rows: Vec<Body>, pick: Option<Pick>) -> Result<()> {
        wl::close_panel();
        self.drop_popup();
        let glass = Glass::new(&self.gfx, &self.gfx.root, 18.0 * self.panel_scale(), self.panel_scale(), glass::theme(&self.cfg.theme), (self.cfg.tint + glass::LIFT).min(1.0))?;
        glass.visual.SetOpacity(0.0)?;
        let face = self.gfx.sprite(&glass.visual)?;
        let clip = self.gfx.compositor.CreateInsetClip()?;
        face.SetClip(&clip)?;
        if kind == PopKind::Wifi {
            let _ = self.wlan.send(wifi::Command::Watch(true));
        }
        self.pop = Some(Popup {
            kind, glass, face, anchor, at: (0.0, 0.0), _watch: crate::ClickWatch::start(), pick, scroll: 0.0, size: (0.0, 0.0), icons: vec![], rows, sliding: None, tall: 0.0, clip, hot: None, show: 0.0, closing: false, down: false,
        });
        self.raise();
        self.draw_popup()?;
        self.sync_items()
    }

    fn close_popup(&mut self) {
        if let Some(p) = &mut self.pop {
            if p.kind == PopKind::Wifi && !p.closing {
                let _ = self.wlan.send(wifi::Command::Watch(false));
            }
            p.closing = true;
            unsafe {
                let _ = ShowWindow(self.pop_input, SW_HIDE);
            }
            self.wake();
            let _ = self.sync_items();
        }
    }

    fn drop_popup(&mut self) {
        if let Some(p) = self.pop.take() {
            if p.kind == PopKind::Wifi && !p.closing {
                let _ = self.wlan.send(wifi::Command::Watch(false));
            }
            let _ = self.gfx.root.Children().and_then(|c| c.Remove(&p.glass.visual));
            unsafe {
                let _ = ShowWindow(self.pop_input, SW_HIDE);
            }
        }
    }

    fn draw_popup(&mut self) -> Result<()> {
        let s = self.panel_scale();
        let Some(kind) = self.pop.as_ref().map(|p| p.kind) else { return Ok(()) };
        let rows = self.rows(kind);
        let room = self.room_above();
        let Some(p) = &mut self.pop else { return Ok(()) };
        match kind {
            PopKind::Tray => {
                p.icons = tray::icons();
                let n = p.icons.len();
                let cols = n.clamp(1, 6);
                let rows = n.div_ceil(6).max(1);
                p.size = if n == 0 { (210.0, 56.0) } else { (cols as f32 * 42.0 + 16.0, rows as f32 * 42.0 + 16.0) };
                let (icons, hot, size) = (&p.icons, &p.hot, p.size);
                self.gfx.paint(&p.face, size.0, size.1, s, |d| {
                    if icons.is_empty() {
                        d.text(t!("no_hidden_icons"), 0.0, 0.0, size.0, size.1, 12.5, false, Align::Center, DIM);
                    }
                    for (i, t) in icons.iter().enumerate() {
                        let (x, y) = (8.0 + (i % 6) as f32 * 42.0, 8.0 + (i / 6) as f32 * 42.0);
                        if *hot == Some(Act::Tray(i)) {
                            d.rounded(x + 1.0, y + 1.0, 40.0, 40.0, 10.0, FAINT);
                        }
                        if let Some(px) = &t.pixels {
                            d.image(px, x + 11.0, y + 11.0, 20.0, 20.0);
                        }
                    }
                })?;
            }
            PopKind::Menu => {
                // Ancho según el texto más largo.
                let wide = p.rows.iter().map(|r| match r {
                    Body::Item(i) => {
                        let extra = if i.icon.is_some() { 28.0 } else { 0.0 } + if i.detail.is_empty() { 0.0 } else { 74.0 };
                        self.gfx.text_width(&i.text, 12.5, i.current) + 52.0 + extra
                    }
                    _ => 0.0,
                });
                p.size = (wide.fold(170.0, f32::max).min(panel::W).ceil(), panel::height(&p.rows));
                let (rows, hot, icons, wide) = (&p.rows, p.hot.as_ref(), &self.icons, p.size.0);
                self.gfx.paint(&p.face, p.size.0, p.size.1, s, |d| panel::draw(d, rows, wide, hot, icons))?;
            }
            PopKind::Volume | PopKind::Bluetooth | PopKind::Wifi | PopKind::Prefs | PopKind::Sessions => {
                p.rows = rows;
                p.size = (panel::W, panel::height(&p.rows));
                let (rows, hot, icons) = (&p.rows, p.hot.as_ref(), &self.icons);
                self.gfx.paint(&p.face, p.size.0, p.size.1, s, |d| panel::draw(d, rows, panel::W, hot, icons))?;
            }
            PopKind::Usage => {
                p.size = (330.0, 268.0);
                let c = &self.claude;
                self.gfx.paint(&p.face, 330.0, 268.0, s, |d| {
                    d.text(t!("usage_title"), 18.0, 12.0, 294.0, 24.0, 14.0, true, Align::Left, WHITE);
                    let mut y = 42.0;
                    for (n, l) in [(t!("limit_5h"), c.five_hour), (t!("limit_week"), c.seven_day)] {
                        d.text(n, 18.0, y, 150.0, 18.0, 12.0, false, Align::Left, WHITE);
                        let t = l.as_ref().map_or(t!("no_data").into(), |l| percent(l.percent));
                        d.text(&t, 212.0, y, 100.0, 18.0, 12.0, true, Align::Right, WHITE);
                        let f = l.map_or(0.0, |l| l.percent);
                        d.bar(18.0, y + 20.0, 294.0, 6.0, f as f32 / 100.0, limit_color(f));
                        let t = l.as_ref().map_or(t!("updates_hint").into(), resets);
                        d.text(&t, 18.0, y + 28.0, 294.0, 16.0, 10.5, false, Align::Left, DIM);
                        y += 52.0;
                    }
                    d.rounded(18.0, 152.0, 294.0, 1.0, 0.5, FAINT);
                    d.text(t!("tokens"), 18.0, 158.0, 120.0, 18.0, 11.0, false, Align::Left, DIM);
                    d.text(t!("today"), 150.0, 158.0, 76.0, 18.0, 11.0, false, Align::Right, DIM);
                    d.text(t!("week"), 236.0, 158.0, 76.0, 18.0, 11.0, false, Align::Right, DIM);
                    let rows = [
                        (t!("input"), c.today.input, c.week.input),
                        (t!("output"), c.today.output, c.week.output),
                        (t!("cache_write"), c.today.cache_write, c.week.cache_write),
                        (t!("cache_read"), c.today.cache_read, c.week.cache_read),
                    ];
                    let mut y = 177.0;
                    for (i, (n, a, b)) in rows.into_iter().enumerate() {
                        let k = if i == 3 { DIM } else { WHITE };
                        d.text(n, 18.0, y, 140.0, 19.0, 12.0, false, Align::Left, k);
                        d.text(&claude::human(a), 150.0, y, 76.0, 19.0, 12.0, true, Align::Right, k);
                        d.text(&claude::human(b), 236.0, y, 76.0, 19.0, 12.0, true, Align::Right, k);
                        y += 20.0;
                    }
                })?;
            }
        }
        p.scroll = p.scroll.clamp(0.0, (p.size.1 - room).max(0.0));
        self.wake();
        Ok(())
    }

    /// Alto disponible sobre el dock, en las unidades de los paneles.
    fn room_above(&self) -> f32 {
        let hidden = (STAGE_H * self.base - (self.mon.bottom - self.mon.top) as f32).max(0.0);
        (self.dock_rect.1 - hidden) / self.panel_scale() - 24.0
    }

    fn step_popup(&mut self, dt: f32) -> Result<bool> {
        let (s, room) = (self.panel_scale(), self.room_above());
        let Some(p) = &mut self.pop else { return Ok(false) };
        let busy = approach(&mut p.show, if p.closing { 0.0 } else { 1.0 }, dt, 20.0);
        if p.closing && !busy {
            self.drop_popup();
            return Ok(true);
        }
        if let Some(i) = self.items.iter().find(|i| i.kind == p.anchor) {
            p.at = (i.rect.0, i.rect.2);
        }
        let r = p.at;
        let goal = p.size.1.min(room);
        // Al abrirse sale entero; después, los cambios de alto se animan.
        let growing = if p.tall == 0.0 || p.closing {
            p.tall = if p.tall == 0.0 { goal } else { p.tall };
            false
        } else {
            let mut left = p.tall - goal;
            let moving = approach(&mut left, 0.0, dt, 22.0) && left.abs() > 0.3;
            p.tall = goal + if moving { left } else { 0.0 };
            moving
        };
        let busy = busy || growing;
        let top = (p.scroll * s).round();
        p.clip.SetTopInset(top)?;
        p.clip.SetBottomInset(((p.size.1 - p.tall) * s - top).max(0.0))?;
        p.face.SetOffset(Vector3 { X: 0.0, Y: -top, Z: 0.0 })?;
        let (w, hh) = ((p.size.0 * s).ceil(), (p.tall * s).ceil());
        let full = (self.mon.right - self.mon.left) as f32;
        let x = (r.0 + (r.1 - w) / 2.0).clamp(8.0, full - w - 8.0).round();
        let y = (self.dock_rect.1 - 10.0 * s - hh + (1.0 - p.show) * 12.0 * s).round();
        p.glass.place(x, y, w, hh)?;
        p.glass.visual.SetOpacity(p.show)?;
        let closing = p.closing;
        if !closing {
            let r = self.to_screen(x, y, w, hh);
            tray::set_anchor(r);
            unsafe {
                let f = SWP_NOACTIVATE | SWP_SHOWWINDOW;
                let _ = SetWindowPos(self.pop_input, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, f);
            }
        }
        Ok(busy)
    }

    fn popup_hit(&self, x: i32, y: i32) -> Option<Act> {
        let p = self.pop.as_ref().filter(|p| !p.closing)?;
        let s = self.panel_scale();
        match p.kind {
            PopKind::Tray => {}
            PopKind::Usage => return None,
            _ => return panel::hit(&p.rows, p.size.0, x as f32 / s, y as f32 / s + p.scroll),
        }
        let (x, y) = (x as f32 / s - 8.0, y as f32 / s - 8.0);
        if x < 0.0 || y < 0.0 || x >= 252.0 {
            return None;
        }
        let i = (y / 42.0) as usize * 6 + (x / 42.0) as usize;
        (i < p.icons.len()).then_some(Act::Tray(i))
    }

    // ---------------------------------------------------------------- eventos

    /// Devuelve false para salir.
    pub fn handle(&mut self, e: Event) -> Result<bool> {
        let input = self.input.0 as isize;
        match e {
            Event::Move(w, ..) if w == input => {
                self.track_mouse();
                self.drag_move()?;
                self.wake();
            }
            Event::Move(_, x, _) if self.sliding() => self.slide(x)?,
            Event::Move(_, x, y) => {
                let hit = self.popup_hit(x, y);
                if let Some(p) = &mut self.pop {
                    if p.hot != hit {
                        p.hot = hit;
                        self.draw_popup()?;
                    }
                }
            }
            Event::Files(on) => {
                self.files = on;
                if on {
                    self.track_mouse();
                } else {
                    self.mouse = None;
                }
                self.wake();
            }
            Event::Leave(w) if w == input && self.files => {}
            Event::Leave(w) if w == input && self.pressed.is_some() && self.left_down() => {}
            Event::Leave(w) if w == input => {
                self.mouse = None;
                self.pressed = None;
                self.wake();
            }
            Event::Leave(_) if self.sliding() => {}
            Event::Leave(_) => {
                if let Some(p) = &mut self.pop {
                    if p.hot.take().is_some() {
                        self.draw_popup()?;
                    }
                }
            }
            Event::LeftDown(w) if w != input => {
                if let Some(p) = &mut self.pop {
                    p.down = true;
                }
                if let Some(p) = self.pop.as_mut().filter(|p| matches!(p.hot, Some(Act::Volume | Act::AppVolume(_)))) {
                    p.sliding = p.hot.clone();
                    let mut pt = POINT::default();
                    let mut r = RECT::default();
                    unsafe {
                        let _ = GetCursorPos(&mut pt);
                        let _ = GetWindowRect(self.pop_input, &mut r);
                    }
                    self.slide(pt.x - r.left)?;
                }
            }
            Event::LeftDown(_) => {
                // Al pulsar fuera de su panel, Windows lo cierra: hay que saber si estaba abierto justo antes.
                self.see_panel();
                self.panel_down = self.panel.filter(|p| p.1.elapsed() < Duration::from_millis(450)).map(|p| p.0);
                self.track_mouse();
                self.pressed = self.hovered().map(|i| self.items[i].kind.clone());
                self.press_x = self.mouse.map_or(0.0, |m| m.0);
            }
            Event::LeftUp(w, ..) if w == input && self.drag.is_some() => self.drop_drag(),
            Event::CaptureLost => {
                if let Some(p) = &mut self.pop {
                    p.sliding = None;
                }
                if self.drag.is_some() {
                    self.drop_drag();
                }
            }
            Event::LeftUp(w, ..) if w == input => {
                self.check_outside();
                let k = self.hovered().map(|i| self.items[i].kind.clone());
                if k.is_some() && k == self.pressed.take() {
                    return self.click(k.unwrap());
                }
            }
            Event::LeftUp(..) if !self.pop.as_mut().is_some_and(|p| std::mem::take(&mut p.down)) => {}
            Event::LeftUp(_, x, y) if self.pop.as_ref().is_some_and(|p| p.kind != PopKind::Tray) => return self.panel_click(x, y),
            Event::LeftUp(_, x, y) => self.tray_click(x, y, Click::Left),
            Event::Double(w, x, y) if w != input => self.tray_click(x, y, Click::Double),
            Event::RightUp(w, x, y) if w != input => self.tray_click(x, y, Click::Right),
            Event::RightUp(..) => {
                let k = self.hovered().map(|i| self.items[i].kind.clone());
                self.context_menu(k)?;
            }
            Event::MiddleUp(w) if w == input => match self.hovered().map(|i| self.items[i].kind.clone()) {
                Some(Kind::App(k)) => self.start_app(&k),
                // Con un solo aparato no hay que abrir el panel.
                Some(Kind::Bluetooth) => match self.bt.devices.as_slice() {
                    [d] if self.bt.on => self.connect(d.address, !d.connected),
                    _ => self.toggle_popup(PopKind::Bluetooth)?,
                },
                Some(Kind::Vol) => {
                    self.set_volume(system::toggle_mute())?;
                }
                _ => {}
            },
            Event::Wheel(w, d) if w == input => {
                let k = self.hovered().map(|i| self.items[i].kind.clone());
                if k == Some(Kind::WhatsApp) && self.messages.len() > 1 {
                    self.slide_to -= (d as f32 / 120.0).round();
                    self.wake();
                }
                if k == Some(Kind::Vol) {
                    self.set_volume(system::change_volume(d as f32 / 120.0 * 0.02))?;
                }
            }
            Event::Wheel(_, d) => {
                let room = self.room_above();
                match &mut self.pop {
                    Some(p) if p.size.1 > room => {
                        p.scroll = (p.scroll - d as f32 / 120.0 * 48.0).clamp(0.0, p.size.1 - room);
                        self.wake();
                    }
                    Some(p) if p.kind == PopKind::Volume => {
                        self.set_volume(system::change_volume(d as f32 / 120.0 * 0.02))?;
                    }
                    _ => {}
                }
            }
            Event::Outside => self.close_popup(),
            Event::Tick => self.tick()?,
            Event::WindowsChanged => {
                self.keep_above();
                self.refresh_windows()?
            }
            Event::WorkerData => {
                let d = crate::lock(&self.shared).clone();
                (self.claude, self.net, self.vol) = (d.claude, d.net, d.vol);
                (self.playing, self.games, self.bt) = (d.playing, d.games, d.bluetooth);
                (self.battery, self.installed, self.wifi, self.trash) = (d.battery, d.installed, d.wifi, d.trash);
                self.update = d.update;
                if d.messages != self.messages {
                    self.messages = d.messages;
                    (self.slide, self.slide_to, self.slide_at) = (0.0, 0.0, Instant::now());
                }
                self.sync_items()?;
                if self.pop.as_ref().is_some_and(|p| p.kind != PopKind::Tray && !p.closing && p.sliding.is_none()) {
                    self.draw_popup()?;
                }
            }
            Event::DisplayChanged => {
                let (m, s) = monitor();
                let s = s * self.cfg.size;
                if (m, s) != (self.mon, self.base) {
                    self.relayout(m, s)?;
                } else if self.cfg.hide_taskbar {
                    self.reserved = None;
                    self.place_stage();
                }
            }
            Event::ExplorerRestarted => {
                // Nuestro propio aviso también llega aquí: solo cuenta si la barra es otra.
                let now = taskbar::real_tray().map_or(0, |t| t.0 as isize);
                if now != self.explorer && now != 0 {
                    self.explorer = now;
                    if self.cfg.hide_taskbar {
                        let w = self.input.0 as isize;
                        taskbar::later(move || {
                            taskbar::register_appbar(h(w));
                            taskbar::hide();
                        });
                        self.reserved = None;
                        self.place_stage();
                    }
                }
            }
            Event::Quit => return Ok(false),
            _ => {}
        }
        Ok(true)
    }

    fn left_down(&self) -> bool {
        unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 }
    }

    /// Se pregunta la posición real: la ventana de entrada cambia de sitio durante las animaciones.
    fn track_mouse(&mut self) {
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) }.is_ok() {
            let oy = self.mon.bottom - (STAGE_H * self.base) as i32;
            self.mouse = Some(((p.x - self.mon.left) as f32, (p.y - oy) as f32));
        }
    }

    fn drag_move(&mut self) -> Result<()> {
        let Some((mx, _)) = self.mouse else { return Ok(()) };
        if self.drag.is_none() {
            let far = (mx - self.press_x).abs() > 7.0 * self.scale;
            let Some(id) = self.pressed.as_ref().filter(|_| far).and_then(order_id).map(String::from) else {
                return Ok(());
            };
            // El zoom se retira al arrastrar: el punto de agarre se pasa al tamaño normal.
            let mut block = self.items.iter().filter(|i| order_id(&i.kind) == Some(&id));
            let Some(first) = block.next() else { return Ok(()) };
            let end = block.last().unwrap_or(first).rect;
            let wide = end.0 + end.2 - first.rect.0;
            let part = ((self.press_x - first.rect.0) / wide.max(1.0)).clamp(0.0, 1.0);
            let n = self.items.iter().filter(|i| order_id(&i.kind) == Some(&id)).count() as f32;
            let base = (first.width * n + (n - 1.0) * (GAP + first.gap)) * self.scale;
            for i in self.items.iter().filter(|i| order_id(&i.kind) == Some(&id)) {
                let c = self.dock.visual.Children()?;
                c.Remove(&i.layer)?;
                c.InsertAtTop(&i.layer)?;
            }
            self.drag = Some(Drag { id, grab: part * base });
        }
        let Some(d) = &self.drag else { return Ok(()) };
        // Centro de cada bloque según su sitio, no según la animación.
        let dx = self.dock_rect.0;
        let mut blocks: Vec<(String, f32, f32)> = vec![];
        for i in self.items.iter().filter(|i| !i.dying) {
            let Some(id) = order_id(&i.kind) else { continue };
            let (a, b) = (dx + i.home, dx + i.home + i.width * self.scale);
            match blocks.last_mut().filter(|l| l.0 == id) {
                Some(l) => l.2 = b,
                None => blocks.push((id.to_string(), a, b)),
            }
        }
        let Some(at) = blocks.iter().position(|b| b.0 == d.id) else { return Ok(()) };
        let me = blocks.remove(at);
        let center = mx - d.grab + (me.2 - me.1) / 2.0;
        let to = blocks.iter().filter(|b| (b.1 + b.2) / 2.0 < center).count();
        if to != at {
            blocks.insert(to, me);
            for i in &mut self.items {
                i.from = Some(i.home + i.shift);
            }
            let mut before: Vec<String> = self.desired().iter().filter_map(|(k, ..)| order_id(k).map(String::from)).collect();
            before.dedup();
            self.cfg.order = fit::merge(&before, blocks.into_iter().map(|b| b.0).collect());
            self.sync_items()?;
        }
        Ok(())
    }

    fn drop_drag(&mut self) {
        self.drag = None;
        self.pressed = None;
        // El orden de las fijadas se guarda también en su lista.
        let order = self.cfg.order.clone();
        let at = |p: &String| order.iter().position(|o| o.eq_ignore_ascii_case(p)).unwrap_or(usize::MAX);
        self.cfg.pins.sort_by_key(at);
        self.cfg.save();
        self.cfg_time = crate::config::modified();
        self.check_outside();
    }

    /// Con el botón pulsado se ignora la salida del ratón; al soltar hay que comprobarla.
    fn sliding(&self) -> bool {
        self.pop.as_ref().is_some_and(|p| p.sliding.is_some())
    }

    /// Muestra un cambio de volumen hecho aquí, sin esperar a la próxima lectura.
    fn set_volume(&mut self, v: Volume) -> Result<()> {
        self.vol = v;
        crate::lock(&self.shared).vol = v;
        self.sync_items()?;
        if self.pop.as_ref().is_some_and(|p| p.kind == PopKind::Volume && !p.closing) {
            self.draw_popup()?;
        }
        Ok(())
    }

    fn slide(&mut self, x: i32) -> Result<()> {
        let x = x as f32 / self.panel_scale();
        let Some((a, level)) = self.pop.as_ref().and_then(|p| {
            let a = p.sliding.clone()?;
            Some((a.clone(), panel::level(&p.rows, &a, x)?))
        }) else {
            return Ok(());
        };
        match a {
            Act::AppVolume(k) => {
                system::set_app(&k, Some(level), false);
                self.draw_popup()
            }
            _ => self.set_volume(system::set_volume(level)),
        }
    }

    /// Contenido de un panel; vacío en los que se dibujan aparte.
    fn rows(&mut self, kind: PopKind) -> Vec<Body> {
        match kind {
            PopKind::Volume => self.volume_rows(),
            PopKind::Bluetooth => self.bluetooth_rows(),
            PopKind::Wifi => self.wifi_rows(),
            PopKind::Prefs => self.prefs_rows(),
            PopKind::Sessions => self.session_rows(),
            _ => vec![],
        }
    }

    fn volume_rows(&mut self) -> Vec<Body> {
        let v = self.vol;
        let value = match v {
            _ if !v.present => t!("no_output").into(),
            _ if v.muted => t!("muted_short").into(),
            _ => percent(v.level as f64 * 100.0),
        };
        let mut r = vec![
            Body::Title { text: t!("volume").into(), value, power: None },
            Body::Slider {
                app: None, glyph: volume_glyph(&v), mute: Act::Mute, volume: Act::Volume,
                level: if v.present { v.level } else { 0.0 }, muted: v.muted,
            },
            Body::Line,
            Body::Label(t!("sound_output").into()),
        ];
        r.extend(system::outputs().into_iter().map(|o| {
            Body::Item(Row { act: Some(Act::Output(o.id)), text: o.name, current: o.current, ..Default::default() })
        }));
        r.push(Body::Line);
        r.push(Body::Fold { act: Act::Fold(MIXER), text: t!(MIXER).into(), value: String::new(), open: self.fold == Some(MIXER) });
        if self.fold != Some(MIXER) {
            return r;
        }
        let mut apps = system::apps();
        for a in &apps {
            self.know_app(&a.key);
        }
        let name = |k: &str| self.icons.get(k).map_or(String::new(), |i| i.0.clone());
        apps.sort_by_key(|a| (a.key == system::SYSTEM_SOUNDS, name(&a.key).to_lowercase()));
        r.extend(apps.into_iter().map(|a| Body::Slider {
            app: Some((a.key.clone(), name(&a.key))),
            glyph: if a.muted { "\u{E74F}" } else { "\u{E767}" },
            mute: Act::AppMute(a.key.clone()),
            volume: Act::AppVolume(a.key),
            level: a.level,
            muted: a.muted,
        }));
        r
    }

    fn bluetooth_rows(&self) -> Vec<Body> {
        let b = &self.bt;
        let mut r = vec![Body::Title { text: "Bluetooth".into(), value: String::new(), power: Some((Act::BtPower, b.on)) }];
        for d in &b.devices {
            let detail = match b.busy {
                Some((a, on)) if a == d.address => if on { t!("connecting") } else { t!("disconnecting") },
                _ if b.failed == Some(d.address) => t!("no_answer"),
                _ if d.connected => t!("connected"),
                _ => "",
            };
            r.push(Body::Item(Row {
                act: Some(Act::Bt(d.address)), text: d.name.clone(), detail: detail.into(), current: d.connected,
                failed: b.failed == Some(d.address), glyph: "\u{E7F6}", ..Default::default()
            }));
        }
        if b.devices.is_empty() {
            let t = if b.on { t!("no_devices") } else { t!("off") };
            r.push(Body::Item(Row { text: t.into(), ..Default::default() }));
        }
        r.push(Body::Line);
        r.push(Body::Item(Row { act: Some(Act::BtMore), text: t!("add_device").into(), ..Default::default() }));
        r
    }

    fn wifi_rows(&self) -> Vec<Body> {
        let w = &self.wifi;
        let note = |t: &str| Body::Item(Row { text: t.into(), ..Default::default() });
        let link = |a, t: &str| Body::Item(Row { act: Some(a), text: t.into(), ..Default::default() });
        let mut r = vec![match w.present {
            true => Body::Title { text: "Wi-Fi".into(), value: String::new(), power: Some((Act::WifiPower, w.on)) },
            false => Body::Title { text: t!("network").into(), value: String::new(), power: None },
        }];
        if let Net::Wired(n) = &self.net {
            r.push(Body::Item(Row {
                text: n.clone(), detail: t!("by_cable").into(), current: true, glyph: "\u{E839}", ..Default::default()
            }));
        }
        for n in w.networks.iter().take(7) {
            let failed = w.failed.as_ref() == Some(&n.name);
            let detail = match () {
                _ if w.busy.as_ref() == Some(&n.name) => t!("connecting"),
                _ if failed => t!("cant_connect"),
                _ if !n.connected && !n.profile.is_empty() => t!("saved"),
                _ => "",
            };
            r.push(Body::Item(Row {
                act: (!n.connected).then(|| Act::Wifi(n.name.clone())), text: n.name.clone(), detail: detail.into(),
                current: n.connected, failed, glyph: wifi_glyph(n.bars), ghost: "\u{E701}", locked: n.secure, ..Default::default()
            }));
        }
        match () {
            _ if !w.present => r.extend((self.net == Net::None).then(|| note(t!("offline")))),
            _ if !w.on => r.push(note(t!("off"))),
            _ if w.denied => {
                r.push(note(t!("location_needed")));
                r.push(link(Act::WifiAllow, t!("allow")));
            }
            _ if w.networks.is_empty() => r.push(note(t!("searching"))),
            _ => {}
        }
        r.push(Body::Line);
        r.push(if w.present && w.on { link(Act::WifiMore, t!("more_networks")) } else { link(Act::NetMore, t!("network_settings")) });
        r
    }

    fn panel_click(&mut self, x: i32, y: i32) -> Result<bool> {
        if self.sliding() {
            if let Some(p) = &mut self.pop {
                p.sliding = None;
            }
            return Ok(true);
        }
        let leave = |a: &mut Self, target: &str| {
            a.close_popup();
            wl::open(target);
        };
        match self.popup_hit(x, y) {
            Some(Act::Session(id)) => {
                self.close_popup();
                if let Some(s) = self.claude.sessions.iter().find(|s| s.id == id) {
                    self.open_session(s);
                }
            }
            Some(Act::PinSession(id)) => {
                let list = &mut self.cfg.pinned_sessions;
                match list.iter().position(|p| *p == id) {
                    Some(i) => drop(list.remove(i)),
                    None => list.push(id),
                }
                self.cfg.save();
                self.share_pins();
                self.draw_popup()?;
            }
            Some(Act::NewSession) => {
                self.close_popup();
                claude::start();
            }
            Some(Act::Mute) => self.set_volume(system::toggle_mute())?,
            Some(Act::Output(id)) => {
                if !system::set_output(&id) {
                    leave(self, "ms-settings:sound");
                }
                self.set_volume(system::volume())?;
            }
            Some(Act::Fold(f)) => {
                self.fold = if self.fold == Some(f) { None } else { Some(f) };
                self.draw_popup()?;
            }
            Some(Act::Pick(c)) => {
                let pick = self.pop.as_mut().and_then(|p| p.pick.take());
                self.close_popup();
                if let Some(f) = pick {
                    f(self, c)?;
                }
            }
            Some(Act::Size(s)) => {
                self.cfg.size = s as f32 / 100.0;
                self.restyle(SIZE)?;
            }
            Some(Act::Theme(t)) => {
                self.cfg.theme = t.into();
                self.restyle(THEME)?;
            }
            Some(Act::Level(i)) => {
                self.cfg.tint = glass::LEVELS[i].1;
                self.restyle(GLASS)?;
            }
            Some(Act::Language(l)) => {
                self.cfg.language = l.into();
                crate::idiomas::set(l);
                self.icons.remove(system::SYSTEM_SOUNDS);
                self.restyle(LANGUAGE)?;
            }
            Some(Act::StartIcon(i)) => {
                self.cfg.start_icon = i.into();
                self.cfg.save();
                self.sync_items()?;
                self.draw_popup()?;
            }
            Some(Act::Widget(w)) => {
                self.toggle_widget(w)?;
                self.draw_popup()?;
            }
            Some(Act::Autostart) => {
                crate::set_autostart(!crate::autostart());
                self.draw_popup()?;
            }
            Some(Act::Update) => update::advance(&self.shared, self.input.0 as isize),
            Some(Act::EditConfig) => {
                self.close_popup();
                self.cfg.save();
                let _ = std::process::Command::new("notepad.exe").arg(crate::config::data_dir().join("config.json")).spawn();
            }
            Some(Act::Quit) => return Ok(false),
            Some(Act::AppMute(k)) => {
                if let Some(a) = system::apps().into_iter().find(|a| a.key == k) {
                    system::set_app(&k, None, !a.muted);
                }
                self.draw_popup()?;
            }
            Some(Act::BtPower) => drop(self.radio.send(bluetooth::Command::Power(!self.bt.on))),
            Some(Act::Bt(a)) => {
                let on = self.bt.devices.iter().any(|d| d.address == a && d.connected);
                self.connect(a, !on);
            }
            Some(Act::BtMore) => leave(self, "ms-settings:bluetooth"),
            Some(Act::WifiPower) => drop(self.wlan.send(wifi::Command::Power(!self.wifi.on))),
            Some(Act::Wifi(name)) => {
                let saved = self.wifi.networks.iter().any(|n| n.name == name && !n.profile.is_empty());
                if saved && self.wifi.busy.is_none() {
                    let _ = self.wlan.send(wifi::Command::Connect(name));
                } else if !saved {
                    // La contraseña se escribe en Windows.
                    leave(self, "ms-availablenetworks:");
                }
            }
            Some(Act::WifiMore) => leave(self, "ms-availablenetworks:"),
            Some(Act::WifiAllow) => leave(self, "ms-settings:privacy-location"),
            Some(Act::NetMore) => leave(self, "ms-settings:network"),
            _ => {}
        }
        Ok(true)
    }

    /// Anota si hay un panel de Windows abierto; nunca conviven con los nuestros.
    fn see_panel(&mut self) {
        if let Some(p) = wl::panel() {
            self.panel = Some((p, Instant::now()));
            if self.pop.as_ref().is_some_and(|p| !p.closing && p.show > 0.9) {
                self.close_popup();
            }
        }
    }

    fn check_outside(&mut self) {
        self.track_mouse();
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let r = self.input_rect;
        if p.x < r.left || p.x >= r.right || p.y < r.top || p.y >= r.bottom {
            self.mouse = None;
        }
        self.wake();
    }

    fn relayout(&mut self, mon: RECT, scale: f32) -> Result<()> {
        self.drop_popup();
        let _ = self.gfx.root.Children()?.RemoveAll();
        self.items.clear();
        (self.mon, self.base, self.scale, self.grow) = (mon, scale, scale, 1.0);
        let theme = glass::theme(&self.cfg.theme);
        self.gfx.set_light(theme.light);
        self.dock = Glass::new(&self.gfx, &self.gfx.root, 20.0 * scale, scale, theme, self.cfg.tint)?;
        self.tip = self.gfx.sprite(&self.gfx.root)?;
        self.tip.SetOpacity(0.0)?;
        self.tip_text.clear();
        self.tip_for = None;
        self.place_stage();
        self.sync_items()
    }

    fn tick(&mut self) -> Result<()> {
        let fs = self.fullscreen();
        if !fs {
            self.covering = 0;
        }
        if fs != self.hidden {
            self.hidden = fs;
            if fs {
                self.mouse = None;
                self.drop_popup();
            }
            unsafe {
                for w in [self.stage, self.input] {
                    let _ = ShowWindow(w, if fs { SW_HIDE } else { SW_SHOWNA });
                    if !fs {
                        let f = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                        let _ = SetWindowPos(w, Some(HWND_TOPMOST), 0, 0, 0, 0, f);
                    }
                }
            }
            self.wake();
        }
        if self.cfg.hide_taskbar {
            taskbar::enforce_hidden();
        }
        tray::keep_first();
        if self.hidden {
            return Ok(());
        }
        self.keep_above();
        self.see_panel();
        if self.pop.as_ref().is_some_and(|p| p.kind == PopKind::Volume && !p.closing && p.sliding.is_none()) {
            // Salidas y apps que aparecen o cambian con el panel abierto.
            let rows = self.volume_rows();
            if self.pop.as_ref().is_some_and(|p| p.rows != rows) {
                self.draw_popup()?;
            }
        }
        self.reload_config()?;
        if self.bt.busy.is_some() {
            self.sync_items()?;
        }
        if tray::take_changed() && self.pop.as_ref().is_some_and(|p| p.kind == PopKind::Tray && !p.closing) {
            self.draw_popup()?;
        }
        let now = Local::now().format("%d%H%M").to_string();
        if self.messages.len() > 1 && !self.reading && self.slide_at.elapsed() > Duration::from_secs(5) {
            self.slide_at = Instant::now();
            self.slide_to += 1.0;
            self.wake();
        }
        let old = |i: &Item| self.widgets().iter().any(|w| w.0 == i.kind && w.2 != i.sig);
        if self.items.iter().any(|i| i.kind == Kind::Clock && i.sig != now || i.kind == Kind::Spotify && i.icon == 0.0 && old(i)) {
            self.sync_items()?;
        }
        Ok(())
    }

    /// Aplica al momento lo que se cambie en config.json.
    fn reload_config(&mut self) -> Result<()> {
        let t = crate::config::modified();
        if t == self.cfg_time {
            return Ok(());
        }
        self.cfg_time = t;
        let Some(mut c) = Config::read() else { return Ok(()) };
        c.hide_taskbar = self.cfg.hide_taskbar;
        if c != self.cfg {
            self.cfg = c;
            self.share_pins();
            crate::idiomas::set(&self.cfg.language);
            self.icons.remove(system::SYSTEM_SOUNDS);
            let (m, dpi) = monitor();
            self.relayout(m, dpi * self.cfg.size)?;
        }
        Ok(())
    }

    /// ¿Hay un juego o un vídeo a pantalla completa en el monitor del dock?
    fn fullscreen(&mut self) -> bool {
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_invalid() || [self.stage, self.input, self.pop_input].contains(&fg) {
                return self.hidden && !fg.is_invalid();
            }
            if self.covers(fg) {
                self.covering = fg.0 as isize;
                return true;
            }
            let m = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            let here = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            m != here && self.covering != 0 && self.covers(h(self.covering))
        }
    }

    fn covers(&self, w: HWND) -> bool {
        unsafe {
            let mut r = RECT::default();
            if GetWindowRect(w, &mut r).is_err()
                || !IsWindowVisible(w).as_bool()
                || IsIconic(w).as_bool()
                || wl::is_cloaked(w)
            {
                return false;
            }
            let m = self.mon;
            if r.left > m.left || r.top > m.top || r.right < m.right || r.bottom < m.bottom {
                return false;
            }
        }
        // El escritorio y los paneles de Windows también cubren la pantalla.
        !matches!(
            wl::class_name(w).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow"
                | "MultitaskingViewFrame" | "ForegroundStaging" | "TaskSwitcherWnd"
        )
    }

    fn click(&mut self, k: Kind) -> Result<bool> {
        let again = self.menu_at(&k);
        if !matches!(k, Kind::Session | Kind::Tray | Kind::Usage | Kind::Vol | Kind::Net | Kind::Bluetooth | Kind::Prefs) && self.pop.is_some() {
            self.close_popup();
        }
        // El botón que abrió un panel de Windows también lo cierra.
        if let Some(p) = self.panel_down.take() {
            wl::close_panel();
            self.panel = None;
            let own = match k {
                Kind::Clock => wl::Panel::Notifications,
                _ => wl::Panel::Start,
            };
            if p == own && matches!(k, Kind::Clock | Kind::Start) {
                return Ok(true);
            }
        }
        match k {
            Kind::Start => wl::chord(&[VK_LWIN]),
            Kind::App(k) => {
                let wins: Vec<Win> = self.wins.iter().filter(|w| w.key.eq_ignore_ascii_case(&k)).cloned().collect();
                match wins.as_slice() {
                    [] => self.start_app(&k),
                    [w] if w.hwnd == self.active && unsafe { !IsIconic(h(w.hwnd)).as_bool() } => wl::minimize(h(w.hwnd)),
                    [w] => wl::activate(h(w.hwnd)),
                    _ if again => {}
                    many => {
                        let wins: Vec<isize> = many.iter().map(|w| w.hwnd).collect();
                        let rows = self.window_rows(&k);
                        self.menu(Kind::App(k), rows, move |_, c| {
                            if let Some(w) = wins.get(c as usize - 100) {
                                wl::activate(h(*w));
                            }
                            Ok(())
                        })?;
                    }
                }
            }
            Kind::More if again => {}
            Kind::More => self.more_menu()?,
            Kind::Spotify => self.click_spotify(),
            Kind::YouTube => self.click_youtube(),
            Kind::Trash => {
                wl::open(wl::TRASH);
                self.bounce(Kind::Trash);
            }
            Kind::WhatsApp => self.open_or_focus(Kind::WhatsApp, WHATSAPP),
            Kind::Game(id) => {
                wl::open(&format!("steam://rungameid/{id}"));
                self.bounce(Kind::Game(id));
            }
            Kind::Session => match self.live_session().cloned() {
                Some(s) => {
                    self.close_popup();
                    self.open_session(&s);
                }
                None => self.toggle_popup(PopKind::Sessions)?,
            },
            Kind::Usage => self.toggle_popup(PopKind::Usage)?,
            Kind::Tray => self.toggle_popup(PopKind::Tray)?,
            Kind::Net => self.toggle_popup(PopKind::Wifi)?,
            Kind::Bluetooth => self.toggle_popup(PopKind::Bluetooth)?,
            Kind::Vol => self.toggle_popup(PopKind::Volume)?,
            Kind::Clock => wl::chord(&[VK_LWIN, VK_N]),
            Kind::Battery => wl::open("ms-settings:powersleep"),
            Kind::Prefs => self.toggle_popup(PopKind::Prefs)?,
            Kind::Sep => {}
        }
        Ok(true)
    }

    fn connect(&self, address: u64, on: bool) {
        if self.bt.busy.is_none() {
            let _ = self.radio.send(bluetooth::Command::Connect(address, on));
        }
    }

    fn bluetooth_tip(&self) -> String {
        let b = &self.bt;
        let name = |a: u64| b.devices.iter().find(|d| d.address == a).map_or(t!("the_device"), |d| &d.name);
        if let Some((a, on)) = b.busy {
            return t!(if on { "bt_connecting" } else { "bt_disconnecting" }, name(a));
        }
        if let Some(a) = b.failed {
            return t!("bt_failed", name(a));
        }
        let on: Vec<&str> = b.devices.iter().filter(|d| d.connected).map(|d| d.name.as_str()).collect();
        match b.devices.as_slice() {
            _ if !b.on => t!("bt_off").into(),
            _ if !on.is_empty() => on.join(", "),
            [] => "Bluetooth".into(),
            [d] => t!("bt_connect", d.name),
            _ => t!("bt_none").into(),
        }
    }

    fn start_app(&mut self, key: &str) {
        wl::launch(key);
        if let Some(i) = self.items.iter_mut().find(|i| i.kind == Kind::App(key.to_string())) {
            i.bounce = Some(Instant::now());
        }
        self.wake();
    }

    fn open_session(&self, s: &Session) {
        // Si ya está abierta, ir a su ventana en vez de abrirla dos veces.
        match s.pid.and_then(|p| wl::host_window(p, &self.wins)) {
            Some(w) => {
                wl::activate(w);
                wl::show_terminal_tab(s.title.clone());
            }
            None => claude::resume(s),
        }
    }

    /// Dice a quien lee las sesiones cuáles hay que listar siempre.
    fn share_pins(&self) {
        if let Ok(mut p) = claude::PINNED.lock() {
            p.clone_from(&self.cfg.pinned_sessions);
        }
    }

    fn tray_click(&mut self, x: i32, y: i32, c: Click) {
        let Some(Act::Tray(i)) = self.popup_hit(x, y) else { return };
        let Some(t) = self.pop.as_ref().and_then(|p| p.icons.get(i).cloned()) else { return };
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        tray::click(&t, c, p.x, p.y);
        if c != Click::Right {
            self.close_popup();
        }
    }

    // ---------------------------------------------------------------- menús

    /// Menú de cristal sobre `anchor`. `pick` recibe el número de la fila pulsada (`Act::Pick`).
    fn menu(&mut self, anchor: Kind, rows: Vec<Body>, pick: impl FnOnce(&mut App, u32) -> Result<()> + 'static) -> Result<()> {
        self.open_popup(PopKind::Menu, anchor, rows, Some(Box::new(pick)))
    }

    fn menu_at(&self, k: &Kind) -> bool {
        self.pop.as_ref().is_some_and(|p| p.kind == PopKind::Menu && !p.closing && p.anchor == *k)
    }

    /// Las apps que no caben: una fila por ventana, o la app si no tiene ninguna.
    fn more_menu(&mut self) -> Result<()> {
        let mut rows = vec![];
        let mut what: Vec<(String, Option<isize>)> = vec![];
        for k in self.extra.clone() {
            self.know_app(&k);
            let name = self.icons.get(&k).map_or(String::new(), |i| i.0.clone());
            let wins: Vec<&Win> = self.wins.iter().filter(|w| w.key.eq_ignore_ascii_case(&k)).collect();
            let mut add = |text: String, w: Option<isize>| {
                let act = Some(Act::Pick(what.len() as u32));
                rows.push(Body::Item(Row { act, text, icon: Some(k.clone()), ..Default::default() }));
                what.push((k.clone(), w));
            };
            match wins.as_slice() {
                [] => add(name, None),
                [w] => add(name, Some(w.hwnd)),
                many => many.iter().for_each(|w| add(w.title.clone(), Some(w.hwnd))),
            }
        }
        self.menu(Kind::More, rows, move |_, c| {
            match what.get(c as usize) {
                Some((_, Some(w))) => wl::activate(h(*w)),
                Some((k, None)) => wl::launch(k),
                None => {}
            }
            Ok(())
        })
    }

    /// Guarda el nombre y el icono de una app para dibujarlos en los paneles.
    fn know_app(&mut self, key: &str) {
        self.icons.entry(key.to_string()).or_insert_with(|| match key {
            system::SYSTEM_SOUNDS => (t!("system_sounds").into(), None),
            k => (wl::app_name(k), wl::app_icon(k, 48)),
        });
    }

    fn context_menu(&mut self, k: Option<Kind>) -> Result<()> {
        let Some(k) = k else { return Ok(()) };
        if self.menu_at(&k) || (k == Kind::Prefs && self.pop.as_ref().is_some_and(|p| p.kind == PopKind::Prefs && !p.closing)) {
            self.close_popup();
            return Ok(());
        }
        let row = |id: u32, t: &str| Body::Item(Row { act: Some(Act::Pick(id)), text: t.into(), ..Default::default() });
        let remove = || row(9, t!("remove"));
        match k.clone() {
            Kind::App(key) => {
                let wins: Vec<isize> =
                    self.wins.iter().filter(|w| w.key.eq_ignore_ascii_case(&key)).map(|w| w.hwnd).collect();
                let mut rows = self.window_rows(&key);
                if !rows.is_empty() {
                    rows.push(Body::Line);
                }
                let pinned = self.cfg.is_pinned(&key);
                rows.push(row(1, if wins.is_empty() { t!("open") } else { t!("new_window") }));
                rows.push(row(2, if pinned { t!("unpin") } else { t!("pin") }));
                if !wins.is_empty() {
                    rows.push(row(3, if wins.len() > 1 { t!("close_all") } else { t!("close") }));
                }
                self.menu(k, rows, move |a, c| {
                    match c {
                        1 => a.start_app(&key),
                        2 => {
                            if pinned {
                                a.cfg.pins.retain(|p| !p.eq_ignore_ascii_case(&key));
                            } else {
                                a.cfg.pins.push(key);
                            }
                            a.cfg.save();
                            a.sync_items()?;
                        }
                        3 => wins.iter().for_each(|w| wl::close(h(*w))),
                        _ => {
                            if let Some(w) = wins.get(c as usize - 100) {
                                wl::activate(h(*w));
                            }
                        }
                    }
                    Ok(())
                })
            }
            Kind::More => self.more_menu(),
            Kind::Session => self.toggle_popup(PopKind::Sessions),
            Kind::Game(id) => {
                let rows = vec![row(1, t!("play")), row(2, t!("library")), row(3, &t!("open_app", "Steam")), Body::Line, remove()];
                self.menu(k, rows, move |a, c| {
                    match c {
                        1 => wl::open(&format!("steam://rungameid/{id}")),
                        2 => wl::open(&format!("steam://nav/games/details/{id}")),
                        3 => wl::open("steam://open/games"),
                        _ => a.toggle_widget("steam")?,
                    }
                    Ok(())
                })
            }
            Kind::Start => {
                self.close_popup();
                wl::chord(&[VK_LWIN, VK_X]);
                Ok(())
            }
            Kind::Spotify => {
                let mut rows = vec![];
                if let Some(t) = &self.playing {
                    rows.push(row(1, if t.playing { t!("pause") } else { t!("resume_play") }));
                    rows.push(row(2, t!("next")));
                    rows.push(Body::Line);
                }
                rows.push(row(3, &t!("open_app", "Spotify")));
                rows.push(remove());
                self.menu(k, rows, |a, c| {
                    match c {
                        1 => drop(a.commands.send(Command::Toggle)),
                        2 => drop(a.commands.send(Command::Next)),
                        3 => a.open_or_focus(Kind::Spotify, &crate::feeds::spotify()),
                        _ => a.toggle_widget("spotify")?,
                    }
                    Ok(())
                })
            }
            Kind::YouTube => {
                let rows = vec![row(1, &t!("open_app", "YouTube")), row(2, t!("subscriptions")), row(3, t!("watch_later")), Body::Line, remove()];
                self.menu(k, rows, |a, c| {
                    match c {
                        1 => a.click_youtube(),
                        2 => wl::open("https://www.youtube.com/feed/subscriptions"),
                        3 => wl::open("https://www.youtube.com/playlist?list=WL"),
                        _ => a.toggle_widget("youtube")?,
                    }
                    Ok(())
                })
            }
            Kind::Trash => {
                let mut rows = vec![row(1, t!("open_trash"))];
                if self.trash > 0 {
                    rows.push(row(2, t!("empty_trash")));
                }
                rows.extend([Body::Line, remove()]);
                self.menu(k, rows, |a, c| {
                    match c {
                        1 => wl::open(wl::TRASH),
                        2 => wl::empty_trash(),
                        _ => a.toggle_widget("papelera")?,
                    }
                    Ok(())
                })
            }
            Kind::WhatsApp => self.menu(k, vec![row(1, &t!("open_app", "WhatsApp")), remove()], |a, c| {
                match c {
                    1 => a.open_or_focus(Kind::WhatsApp, WHATSAPP),
                    _ => a.toggle_widget("whatsapp")?,
                }
                Ok(())
            }),
            Kind::Bluetooth => self.menu(k, vec![row(1, t!("bt_settings")), remove()], |a, c| {
                match c {
                    1 => wl::open("ms-settings:bluetooth"),
                    _ => a.toggle_widget("bluetooth")?,
                }
                Ok(())
            }),
            Kind::Vol => {
                let mute = if self.vol.muted { t!("unmute") } else { t!("mute") };
                self.menu(k, vec![row(1, mute), row(2, t!("sound_settings"))], |a, c| match c {
                    1 => a.set_volume(system::toggle_mute()),
                    _ => {
                        wl::open("ms-settings:sound");
                        Ok(())
                    }
                })
            }
            Kind::Net => self.settings_menu(k, t!("network_settings"), "ms-settings:network"),
            Kind::Clock => self.settings_menu(k, t!("date_settings"), "ms-settings:dateandtime"),
            Kind::Battery => self.settings_menu(k, t!("power_settings"), "ms-settings:powersleep"),
            Kind::Prefs => self.toggle_popup(PopKind::Prefs),
            _ => Ok(()),
        }
    }

    fn settings_menu(&mut self, k: Kind, text: &str, target: &'static str) -> Result<()> {
        let row = Body::Item(Row { act: Some(Act::Pick(1)), text: text.into(), ..Default::default() });
        self.menu(k, vec![row], move |_, _| {
            wl::open(target);
            Ok(())
        })
    }

    /// Una fila por ventana de la app, con números desde 100.
    fn window_rows(&self, key: &str) -> Vec<Body> {
        let wins = self.wins.iter().filter(|w| w.key.eq_ignore_ascii_case(key)).enumerate();
        wins.map(|(i, w)| {
            let act = Some(Act::Pick(100 + i as u32));
            Body::Item(Row { act, text: w.title.clone(), current: w.hwnd == self.active, ..Default::default() })
        })
        .collect()
    }

    fn toggle_widget(&mut self, id: &str) -> Result<()> {
        // En unos se guarda que se han quitado; en los opcionales, que se han puesto.
        let list = if OPTIONAL.contains(&id) { &mut self.cfg.extras } else { &mut self.cfg.hidden };
        if list.iter().any(|w| w == id) {
            list.retain(|w| w != id);
        } else {
            list.push(id.into());
        }
        self.cfg.save();
        self.sync_items()
    }

    /// Guarda y rehace el dock con el aspecto nuevo, sin perder el apartado abierto.
    fn restyle(&mut self, fold: &'static str) -> Result<()> {
        self.cfg.save();
        let (m, dpi) = monitor();
        self.relayout(m, dpi * self.cfg.size)?;
        self.toggle_popup(PopKind::Prefs)?;
        self.fold = Some(fold);
        self.draw_popup()
    }

    /// La sesión de Claude abierta que se usó la última.
    fn live_session(&self) -> Option<&Session> {
        self.claude.sessions.iter().find(|s| s.pid.is_some())
    }

    fn session_rows(&self) -> Vec<Body> {
        let mut list: Vec<&Session> = self.claude.sessions.iter().collect();
        let pinned = |s: &Session| self.cfg.pinned_sessions.contains(&s.id);
        list.sort_by_key(|s| !pinned(s));
        let mut r = vec![Body::Title { text: t!("sessions").into(), value: String::new(), power: None }];
        if list.is_empty() {
            r.push(Body::Item(Row { text: t!("no_sessions").into(), ..Default::default() }));
        }
        r.extend(list.into_iter().map(|s| Body::Item(Row {
            act: Some(Act::Session(s.id.clone())), text: s.title.clone(), current: s.pid.is_some(),
            detail: if s.pid.is_some() { t!("session_open").into() } else { claude::ago(s.modified) },
            pin: Some((Act::PinSession(s.id.clone()), pinned(s))), ..Default::default()
        })));
        r.push(Body::Line);
        r.push(Body::Item(Row { act: Some(Act::NewSession), text: t!("new_session").into(), ..Default::default() }));
        r
    }

    fn prefs_rows(&self) -> Vec<Body> {
        let fold = |t: &'static str, value: String| Body::Fold { act: Act::Fold(t), text: t!(t).into(), value, open: self.fold == Some(t) };
        let option = |act, text: String, current| Body::Item(Row { act: Some(act), text, current, inset: true, ..Default::default() });
        let size = (self.cfg.size * 100.0).round() as u32;
        let mut r = vec![
            Body::Title { text: "Liquid Dock".into(), value: env!("CARGO_PKG_VERSION").into(), power: None },
            fold(SIZE, percent(size as f64)),
        ];
        if self.fold == Some(SIZE) {
            r.extend(SIZES.map(|s| option(Act::Size(s), percent(s as f64), s == size)));
        }
        let theme = glass::theme(&self.cfg.theme);
        r.push(fold(THEME, t!(&format!("theme_{}", theme.id)).into()));
        if self.fold == Some(THEME) {
            r.extend(glass::THEMES.iter().map(|t| Body::Item(Row {
                act: Some(Act::Theme(t.id)), text: t!(&format!("theme_{}", t.id)).into(), current: t.id == theme.id, inset: true,
                swatch: Some((t.from, t.to)), ..Default::default()
            })));
        }
        let level = glass::level(self.cfg.tint);
        r.push(fold(GLASS, level.map_or(t!("custom").into(), |i| t!(&format!("glass_{}", glass::LEVELS[i].0)).into())));
        if self.fold == Some(GLASS) {
            r.extend(glass::LEVELS.iter().enumerate().map(|(i, l)| option(Act::Level(i), t!(&format!("glass_{}", l.0)).into(), level == Some(i))));
        }
        let icon = START_ICONS.iter().find(|i| **i == self.cfg.start_icon).map_or("", |i| t!(&format!("start_{i}")));
        r.push(fold(START_ICON, icon.into()));
        if self.fold == Some(START_ICON) {
            r.extend(START_ICONS.map(|id| option(Act::StartIcon(id), t!(&format!("start_{id}")).into(), id == self.cfg.start_icon)));
        }
        r.push(fold(WIDGET_LIST, String::new()));
        if self.fold == Some(WIDGET_LIST) {
            r.extend(WIDGETS.map(|(id, name)| (id, if name.is_empty() { t!("trash") } else { name })).map(|(id, name)| match self.has_app(id) {
                true => Body::Switch { act: Act::Widget(id), text: name.into(), on: self.shown(id), inset: true },
                false => {
                    let detail = if id == "bluetooth" { t!("no_adapter") } else { t!("not_installed") };
                    Body::Item(Row { text: name.into(), detail: detail.into(), inset: true, ..Default::default() })
                }
            }));
        }
        let languages = [(crate::idiomas::AUTO, t!("auto"))].into_iter().chain(crate::idiomas::all());
        let chosen = languages.clone().find(|l| l.0 == self.cfg.language).map_or(t!("auto"), |l| l.1);
        r.push(fold(LANGUAGE, chosen.into()));
        if self.fold == Some(LANGUAGE) {
            r.extend(languages.map(|(id, name)| option(Act::Language(id), name.into(), name == chosen)));
        }
        r.push(Body::Line);
        r.push(Body::Switch { act: Act::Autostart, text: t!("autostart").into(), on: crate::autostart(), inset: false });
        let (text, detail) = match &self.update {
            update::State::Found(r) => (t!("update_to", r.version), ""),
            s => (t!("update_search").into(), match s {
                update::State::Searching => t!("update_searching"),
                update::State::Latest => t!("update_latest"),
                update::State::Downloading => t!("update_downloading"),
                update::State::Installing => t!("update_installing"),
                update::State::Failed => t!("update_failed"),
                _ => "",
            }),
        };
        r.push(Body::Item(Row {
            act: Some(Act::Update), text, detail: detail.into(), failed: self.update == update::State::Failed,
            current: matches!(self.update, update::State::Found(_)), ..Default::default()
        }));
        for (act, text) in [(Act::EditConfig, t!("edit_config")), (Act::Quit, t!("quit"))] {
            r.push(Body::Item(Row { act: Some(act), text: text.into(), ..Default::default() }));
        }
        r
    }

    pub fn shutdown(&mut self) {
        tray::stop();
        taskbar::finish();
        taskbar::unregister_appbar(self.input);
        taskbar::restore();
        std::thread::sleep(Duration::from_millis(50));
    }
}
