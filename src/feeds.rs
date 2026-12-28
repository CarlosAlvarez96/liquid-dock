//! Lo que alimenta los widgets: qué suena, notificaciones de WhatsApp y juegos de Steam.
//! Todo sale de Windows y del disco; no se usa ninguna cuenta ni contraseña.
use crate::windows_list::Pixels;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::Duration;
use windows::core::{Interface, Result, HSTRING};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};

use std::sync::atomic::{AtomicBool, Ordering};

pub const WHATSAPP: &str = "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App";

const SPOTIFY_STORE: &str = "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify";

fn spotify_exe() -> String {
    format!("{}\\Spotify\\Spotify.exe", std::env::var("APPDATA").unwrap_or_default())
}

/// Identificador de Spotify, sea la versión de su web o la de la Store.
pub fn spotify() -> String {
    let exe = spotify_exe();
    if Path::new(&exe).exists() { exe } else { SPOTIFY_STORE.into() }
}

/// Qué apps con widget hay en este equipo.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Installed {
    pub claude: bool,
    pub spotify: bool,
    pub whatsapp: bool,
    pub steam: bool,
}

pub fn installed() -> Installed {
    use crate::windows_list::app_exists;
    Installed {
        claude: crate::claude::installed(),
        spotify: Path::new(&spotify_exe()).exists() || app_exists(SPOTIFY_STORE),
        whatsapp: app_exists(WHATSAPP),
        steam: steam_dir().is_some_and(|d| d.join("steam.exe").exists()),
    }
}

/// Imagen compartida entre hilos; dos son iguales si son la misma.
#[derive(Clone)]
pub struct Art(pub Arc<Pixels>);
impl PartialEq for Art {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

/// Decodifica una imagen recortándola para llenar w × h.
pub fn decode(bytes: &[u8], w: u32, h: u32) -> Result<Art> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(bytes)?;
        let frame = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut iw, mut ih) = (0, 0);
        frame.GetSize(&mut iw, &mut ih)?;
        let k = (iw as f32 / w as f32).min(ih as f32 / h as f32);
        let (cw, ch) = (((w as f32 * k) as u32).clamp(1, iw), ((h as f32 * k) as u32).clamp(1, ih));
        let clip = f.CreateBitmapClipper()?;
        let r = WICRect { X: ((iw - cw) / 2) as i32, Y: ((ih - ch) / 2) as i32, Width: cw as i32, Height: ch as i32 };
        clip.Initialize(&frame, &r)?;
        let scale = f.CreateBitmapScaler()?;
        scale.Initialize(&clip, w, h, WICBitmapInterpolationModeFant)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&scale, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut data = vec![0u8; (w * h * 4) as usize];
        c.cast::<IWICBitmapSource>()?.CopyPixels(std::ptr::null(), w * 4, &mut data)?;
        Ok(Art(Arc::new(Pixels { w, h, data })))
    }
}

// -------------------------------------------------------------------- reproducción

#[derive(Clone)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub art: Option<Art>,
    pub playing: bool,
    /// En reproducción, instante (ms) en que habría empezado; en pausa, posición (ms).
    clock: i64,
    duration: i64,
}

impl PartialEq for Track {
    fn eq(&self, o: &Self) -> bool {
        (self.playing, self.duration, &self.title, &self.artist, &self.art)
            == (o.playing, o.duration, &o.title, &o.artist, &o.art)
            && (self.clock - o.clock).abs() < 1500
    }
}

impl Track {
    pub fn progress(&self) -> f32 {
        if self.duration <= 0 {
            return 0.0;
        }
        let pos = if self.playing { chrono::Utc::now().timestamp_millis() - self.clock } else { self.clock };
        (pos as f32 / self.duration as f32).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy)]
pub enum Command {
    Toggle,
    Next,
}

fn is_spotify(s: &Session) -> bool {
    s.SourceAppUserModelId().is_ok_and(|i| i.to_string().to_lowercase().contains("spotify"))
}

fn is_playing(s: &Session) -> bool {
    s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).is_ok_and(|p| p == Status::Playing)
}

type Cache = Vec<(String, Option<Art>)>;

fn read_track(s: &Session, cache: &mut Cache) -> Result<Track> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let title = p.Title()?.to_string();
    let artist = p.Artist().map(|a| a.to_string()).unwrap_or_default();
    let key = format!("{title}\n{artist}");
    let art = match cache.iter().find(|c| c.0 == key && c.1.is_some()) {
        Some(c) => c.1.clone(),
        None => {
            // La carátula puede tardar algo más que el título: si falta, se reintenta.
            let load = || -> Result<Art> {
                let st = p.Thumbnail()?.OpenReadAsync()?.join()?;
                let n = st.Size()? as u32;
                let r = DataReader::CreateDataReader(&st)?;
                r.LoadAsync(n)?.join()?;
                let mut b = vec![0u8; n as usize];
                r.ReadBytes(&mut b)?;
                decode(&b, 128, 128)
            };
            let a = load().ok();
            cache.retain(|c| c.0 != key);
            cache.push((key, a.clone()));
            if cache.len() > 8 {
                cache.remove(0);
            }
            a
        }
    };
    let playing = is_playing(s);
    let (mut clock, mut duration) = (0, 0);
    if let Ok(t) = s.GetTimelineProperties() {
        let pos = t.Position()?.Duration / 10_000;
        duration = (t.EndTime()?.Duration - t.StartTime()?.Duration) / 10_000;
        // De 1601 a 1970.
        let at = t.LastUpdatedTime()?.UniversalTime / 10_000 - 11_644_473_600_000;
        clock = if playing { at - pos } else { pos };
    }
    Ok(Track { title, artist, art, playing, clock, duration })
}

pub fn media_loop(rx: Receiver<Command>, publish: impl Fn(Option<Track>)) {
    let mut manager = None;
    let mut cache = Cache::new();
    loop {
        if manager.is_none() {
            manager = Manager::RequestAsync().and_then(|o| o.join()).ok();
        }
        let session: Option<Session> = manager
            .as_ref()
            .and_then(|m: &Manager| m.GetSessions().ok())
            .and_then(|v| v.into_iter().find(is_spotify));
        let track = session.as_ref().and_then(|s| read_track(s, &mut cache).ok());
        publish(track.filter(|t| !t.title.is_empty()));
        match rx.recv_timeout(Duration::from_millis(1000)) {
            Ok(c) => {
                let r = session.map(|s| match c {
                    Command::Toggle => s.TryTogglePlayPauseAsync(),
                    Command::Next => s.TrySkipNextAsync(),
                });
                if let Some(Ok(o)) = r {
                    let _ = o.join();
                }
                std::thread::sleep(Duration::from_millis(150));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(_) => return,
        }
    }
}

// -------------------------------------------------------------------- WhatsApp

#[derive(Clone, PartialEq)]
pub struct Message {
    pub id: u32,
    pub from: String,
    pub text: String,
    pub at: i64,
}

/// Lo ya leído de cada notificación pendiente, por su número y su hora; `None` si no es de WhatsApp.
type Seen = std::collections::HashMap<(u32, i64), Option<Message>>;

/// Pedir la lista a Windows cuesta mucho y solo avisa de los cambios a las apps empaquetadas.
/// Se mira cuándo cambió su archivo de notificaciones, sin abrirlo, y solo entonces se pide.
#[derive(Default)]
pub struct Inbox {
    seen: Seen,
    changed: Option<std::time::SystemTime>,
    asked: Option<std::time::Instant>,
    list: Vec<Message>,
}

impl Inbox {
    pub fn poll(&mut self) -> Vec<Message> {
        let file = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
            .join("Microsoft\\Windows\\Notifications\\wpndatabase.db-wal");
        // Se mira antes de pedirla: lo que llegue mientras tanto se verá en la siguiente vuelta.
        let changed = std::fs::metadata(file).and_then(|m| m.modified()).ok();
        // Ese archivo no está documentado: si algún día deja de cambiar, los mensajes solo tardan algo más.
        let wait = Duration::from_secs(if changed.is_some() { 10 } else { 2 });
        if changed != self.changed || self.asked.is_none_or(|t| t.elapsed() >= wait) {
            (self.changed, self.asked) = (changed, Some(std::time::Instant::now()));
            self.list = messages(&mut self.seen).unwrap_or_default();
        }
        self.list.clone()
    }
}

/// Notificaciones de WhatsApp pendientes, la más nueva primero. Solo en memoria, nunca a disco.
fn messages(seen: &mut Seen) -> Result<Vec<Message>> {
    let l = UserNotificationListener::Current()?;
    let mut access = l.GetAccessStatus()?;
    // Se pide una sola vez por arranque, aunque se cierre la pregunta sin contestar.
    static ASKED: AtomicBool = AtomicBool::new(false);
    if access == UserNotificationListenerAccessStatus::Unspecified && !ASKED.swap(true, Ordering::Relaxed) {
        access = l.RequestAccessAsync()?.join()?;
    }
    if access != UserNotificationListenerAccessStatus::Allowed {
        return Ok(vec![]);
    }
    let generic = KnownNotificationBindings::ToastGeneric()?;
    let mut now = Seen::new();
    for n in l.GetNotificationsAsync(NotificationKinds::Toast)?.join()? {
        let (Ok(id), Ok(created)) = (n.Id(), n.CreationTime()) else { continue };
        let key = (id, created.UniversalTime);
        // Leer una notificación es lo que cuesta: cada una, una sola vez.
        if let Some(m) = seen.remove(&key) {
            now.insert(key, m);
            continue;
        }
        let read = || -> Result<Option<Message>> {
            if !n.AppInfo()?.AppUserModelId()?.to_string().eq_ignore_ascii_case(WHATSAPP) {
                return Ok(None);
            }
            let mut t = vec![];
            for e in n.Notification()?.Visual()?.GetBinding(&generic)?.GetTextElements()? {
                t.push(e.Text()?.to_string().replace(['\r', '\n'], " "));
            }
            let from = if t.is_empty() { "WhatsApp".into() } else { t.remove(0) };
            let at = created.UniversalTime / 10_000_000 - 11_644_473_600;
            Ok(Some(Message { id, from, text: t.join(" "), at }))
        };
        if let Ok(m) = read() {
            now.insert(key, m);
        }
    }
    let mut out: Vec<Message> = now.values().flatten().cloned().collect();
    *seen = now;
    out.sort_by(|a, b| (b.at, b.id).cmp(&(a.at, a.id)));
    out.truncate(10);
    Ok(out)
}

// -------------------------------------------------------------------- Steam

#[derive(Clone, PartialEq)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub art: Option<Art>,
}

#[derive(Default)]
pub struct Steam {
    arts: Vec<(String, Option<Art>)>,
}

/// Lee `"clave"  "valor"` de una línea de los archivos de Steam.
fn pair(line: &str) -> Option<(&str, &str)> {
    let mut p = line.trim().split('"');
    p.next()?;
    let k = p.next()?;
    p.next()?;
    Some((k, p.next()?))
}

fn steam_dir() -> Option<PathBuf> {
    use windows::Win32::System::Registry::*;
    let mut b = [0u16; 512];
    let mut n = 1024u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER, &HSTRING::from("Software\\Valve\\Steam"), &HSTRING::from("SteamPath"), RRF_RT_REG_SZ,
            None, Some(b.as_mut_ptr() as *mut _), Some(&mut n),
        )
    };
    r.is_ok().then(|| PathBuf::from(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])))
}

fn find_art(dir: &Path, name: &str) -> Option<PathBuf> {
    let entries: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
    entries
        .iter()
        .find(|p| p.file_name().is_some_and(|f| f == name))
        .cloned()
        .or_else(|| entries.iter().filter(|p| p.is_dir()).find_map(|p| find_art(p, name)))
}

impl Steam {
    /// Los tres últimos juegos jugados que siguen instalados.
    pub fn recent(&mut self) -> Vec<Game> {
        let Some(root) = steam_dir() else { return vec![] };
        let mut libs = vec![root.clone()];
        for l in std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default().lines() {
            if let Some(("path", v)) = pair(l) {
                let p = PathBuf::from(v.replace("\\\\", "\\"));
                if !libs.iter().any(|x| x.to_string_lossy().replace('/', "\\").eq_ignore_ascii_case(&p.to_string_lossy())) {
                    libs.push(p);
                }
            }
        }
        let mut games: Vec<(i64, String, String)> = vec![];
        for f in libs.iter().filter_map(|l| std::fs::read_dir(l.join("steamapps")).ok()).flatten().flatten() {
            if f.path().extension().is_none_or(|e| e != "acf") {
                continue;
            }
            let (mut id, mut name, mut last) = (String::new(), String::new(), 0);
            for l in std::fs::read_to_string(f.path()).unwrap_or_default().lines() {
                match pair(l) {
                    Some(("appid", v)) => id = v.into(),
                    Some(("name", v)) => name = v.into(),
                    Some(("LastPlayed", v)) => last = v.parse().unwrap_or(0),
                    _ => {}
                }
            }
            games.push((last, id, name));
        }
        // El historial de la cuenta es más completo que el de cada juego.
        for u in std::fs::read_dir(root.join("userdata")).into_iter().flatten().flatten() {
            let mut cur = None;
            for l in std::fs::read_to_string(u.path().join("config/localconfig.vdf")).unwrap_or_default().lines() {
                let t = l.trim();
                if let Some(id) = t.strip_prefix('"').and_then(|t| t.strip_suffix('"')).filter(|t| !t.contains('"')) {
                    if let Some(i) = games.iter().position(|g| g.1 == id) {
                        cur = Some(i);
                    }
                } else if let (Some(("LastPlayed", v)), Some(i)) = (pair(l), cur) {
                    games[i].0 = games[i].0.max(v.parse().unwrap_or(0));
                }
            }
        }
        games.retain(|g| g.0 > 0);
        games.sort_by(|a, b| b.0.cmp(&a.0));
        games.truncate(3);
        games
            .into_iter()
            .map(|(_, id, name)| {
                let art = match self.arts.iter().find(|a| a.0 == id && a.1.is_some()) {
                    Some(a) => a.1.clone(),
                    None => {
                        let dir = root.join("appcache/librarycache").join(&id);
                        let a = ["library_600x900.jpg", "library_capsule.jpg"]
                            .iter()
                            .find_map(|n| find_art(&dir, n))
                            .and_then(|p| std::fs::read(p).ok())
                            .and_then(|b| decode(&b, 160, 240).ok());
                        self.arts.retain(|x| x.0 != id);
                        self.arts.push((id.clone(), a.clone()));
                        a
                    }
                };
                Game { id, name, art }
            })
            .collect()
    }
}

// -------------------------------------------------------------------- demostración

/// Datos inventados de la demostración: en español o, para los demás idiomas, en inglés.
pub fn invented(es: &'static str, en: &'static str) -> &'static str {
    if crate::idiomas::is("es") { es } else { en }
}

/// Datos inventados para `liquid-dock --demo`: capturas sin nada personal, salvo los juegos.
pub fn demo() -> crate::Data {
    use crate::claude::{Limit, Session, Snapshot, Tokens};
    let now = chrono::Utc::now().timestamp();
    let mut data = vec![];
    for y in 0..128u32 {
        for x in 0..128u32 {
            let sun = (x as i32 - 64).pow(2) + (y as i32 - 58).pow(2) < 900 && y % 10 < 8;
            let (r, g, b) = if sun { (255, 190, 120) } else { (70 + y, 40 + x / 4, 160 - y / 2) };
            data.extend([b as u8, g as u8, r as u8, 255]);
        }
    }
    let say = invented;
    // Con --sin-sesion se ve como cuando no hay ninguna de Claude abierta.
    let open = !std::env::args().any(|a| a == "--sin-sesion");
    let message = |id, from: &str, text: &str| Message { id, from: from.into(), text: text.into(), at: now - 60 };
    crate::Data {
        update: Default::default(),
        wifi: crate::wifi::State {
            present: true,
            on: true,
            networks: [(say("Mi red", "My network"), 4, true, true, say("Mi red", "My network")), (say("Oficina", "Office"), 3, true, false, say("Oficina", "Office")), (say("Vecinos 5G", "Neighbors 5G"), 2, true, false, ""), (say("Cafetería", "Café"), 1, false, false, "")]
                .map(|(name, bars, secure, connected, profile)| crate::wifi::Network {
                    name: name.into(), bars, secure, connected, profile: profile.into(),
                })
                .to_vec(),
            ..Default::default()
        },
        bluetooth: crate::bluetooth::State {
            present: true,
            on: true,
            devices: vec![
                crate::bluetooth::Device { address: 1, name: say("Auriculares", "Headphones").into(), connected: true },
                crate::bluetooth::Device { address: 2, name: say("Altavoz del salón", "Living room speaker").into(), connected: false },
            ],
            ..Default::default()
        },
        playing: Some(Track {
            title: say("Luces de neón", "Neon Lights").into(),
            artist: say("Los Inventados", "The Made-Ups").into(),
            art: Some(Art(Arc::new(Pixels { w: 128, h: 128, data }))),
            playing: true,
            clock: (now - 95) * 1000,
            duration: 214_000,
        }),
        messages: vec![message(2, "Ana", say("¿Quedamos a las ocho?", "Dinner at eight?")), message(1, say("Equipo", "Team"), say("Luis: ¡ya está subido!", "Luis: it's live!"))],
        games: Steam::default().recent(),
        claude: Snapshot {
            sessions: [
                ("demo", say("Rediseñar la web", "Redesign the website"), 0),
                ("demo2", say("Exportar informes a PDF", "Export reports to PDF"), 3 * 3600),
                ("demo3", say("Corregir el inicio de sesión", "Fix the sign-in page"), 26 * 3600),
                ("demo4", say("Plan de viaje a Lisboa", "Lisbon trip plan"), 9 * 86400),
            ].into_iter().enumerate().map(|(i, (id, title, old))| Session {
                id: id.into(),
                title: title.into(),
                cwd: "C:\\".into(),
                modified: now - old,
                pid: (i == 0 && open).then(std::process::id),
                busy: i == 0 && open,
            }).collect(),
            today: Tokens { input: 4_000, output: 212_000, cache_write: 604_000, cache_read: 5_200_000 },
            week: Tokens { input: 13_000, output: 1_142_000, cache_write: 3_004_000, cache_read: 24_200_000 },
            five_hour: Some(Limit { percent: 37.0, resets_at: now + 7_800 }),
            seven_day: Some(Limit { percent: 58.0, resets_at: now + 260_000 }),
        },
        net: crate::system::Net::Wifi(say("Mi red", "My network").into(), 4),
        battery: Some(crate::system::Battery { percent: 76, charging: false }),
        installed: Installed { claude: true, spotify: true, whatsapp: true, steam: true },
        vol: crate::system::Volume { level: 0.6, muted: false, present: true },
        trash: 3,
    }
}
