//! Red y volumen.
use windows::core::Interface;
use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Net {
    #[default]
    None,
    Wired(String),
    Wifi(String, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Volume {
    pub level: f32,
    pub muted: bool,
    pub present: bool,
}

pub fn network() -> Net {
    let read = || -> windows::core::Result<Net> {
        let p = NetworkInformation::GetInternetConnectionProfile()?;
        if p.GetNetworkConnectivityLevel()? == NetworkConnectivityLevel::None {
            return Ok(Net::None);
        }
        let name = p.ProfileName()?.to_string();
        if p.IsWlanConnectionProfile()? {
            let bars = p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(4);
            return Ok(Net::Wifi(name, bars));
        }
        Ok(Net::Wired(name))
    };
    read().unwrap_or_default()
}

/// Uno por hilo, porque se usa varias veces por segundo.
pub fn enumerator() -> windows::core::Result<IMMDeviceEnumerator> {
    thread_local!(static ONE: std::cell::OnceCell<IMMDeviceEnumerator> = const { std::cell::OnceCell::new() });
    ONE.with(|o| match o.get() {
        Some(e) => Ok(e.clone()),
        None => {
            let e: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
            Ok(o.get_or_init(|| e).clone())
        }
    })
}

fn endpoint() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        enumerator()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)
    }
}

/// Con `--demo` el sonido es inventado: ni se ven los dispositivos y apps reales ni se toca su volumen.
struct Fake {
    vol: Volume,
    apps: Vec<AppSound>,
    outputs: Vec<Output>,
}

fn fake() -> Option<std::sync::MutexGuard<'static, Fake>> {
    static FAKE: std::sync::OnceLock<Option<std::sync::Mutex<Fake>>> = std::sync::OnceLock::new();
    let f = FAKE.get_or_init(|| {
        std::env::args().any(|a| a == "--demo").then(|| {
            let app = |key: String, level| AppSound { key, level, muted: false };
            let out = |name: &str, current| Output { id: name.into(), name: name.into(), current };
            std::sync::Mutex::new(Fake {
                vol: Volume { level: 0.6, muted: false, present: true },
                apps: vec![app(crate::feeds::spotify(), 0.8), app(crate::feeds::WHATSAPP.into(), 0.45), app(SYSTEM_SOUNDS.into(), 0.3)],
                outputs: vec![out(crate::feeds::invented("Altavoces", "Speakers"), false), out(crate::feeds::invented("Auriculares", "Headphones"), true)],
            })
        })
    });
    f.as_ref().and_then(|m| m.lock().ok())
}

pub fn volume() -> Volume {
    if let Some(f) = fake() {
        return f.vol;
    }
    let read = || -> windows::core::Result<Volume> {
        let e = endpoint()?;
        unsafe { Ok(Volume { level: e.GetMasterVolumeLevelScalar()?, muted: e.GetMute()?.as_bool(), present: true }) }
    };
    read().unwrap_or_default()
}

pub fn change_volume(delta: f32) -> Volume {
    if let Some(mut f) = fake() {
        f.vol = Volume { level: (f.vol.level + delta).clamp(0.0, 1.0), muted: f.vol.muted && delta <= 0.0, present: true };
        return f.vol;
    }
    if let Ok(e) = endpoint() {
        unsafe {
            let v = e.GetMasterVolumeLevelScalar().unwrap_or(0.0);
            let _ = e.SetMasterVolumeLevelScalar((v + delta).clamp(0.0, 1.0), std::ptr::null());
            if delta > 0.0 {
                let _ = e.SetMute(false, std::ptr::null());
            }
        }
    }
    volume()
}

pub fn set_volume(level: f32) -> Volume {
    if let Some(mut f) = fake() {
        f.vol = Volume { level: level.clamp(0.0, 1.0), muted: false, present: true };
        return f.vol;
    }
    if let Ok(e) = endpoint() {
        unsafe {
            let _ = e.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null());
            let _ = e.SetMute(false, std::ptr::null());
        }
    }
    volume()
}

/// Clave de los sonidos del propio Windows en el mezclador.
pub const SYSTEM_SOUNDS: &str = "windows";

#[derive(Clone, Debug, PartialEq)]
pub struct AppSound {
    pub key: String,
    pub level: f32,
    pub muted: bool,
}

/// Recorre las sesiones de sonido abiertas, con la app a la que pertenecen.
fn sessions(mut f: impl FnMut(String, &ISimpleAudioVolume)) -> windows::core::Result<()> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..all.GetCount()? {
            let Ok(m) = all.Item(i)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
            let list = m.GetSessionEnumerator()?;
            for j in 0..list.GetCount()? {
                let Ok(c) = list.GetSession(j).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
                if c.GetState()? == AudioSessionStateExpired {
                    continue;
                }
                let key = if c.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK {
                    Some(SYSTEM_SOUNDS.to_string())
                } else {
                    c.GetProcessId().ok().and_then(crate::windows_list::sound_key)
                };
                if let (Some(k), Ok(v)) = (key, c.cast::<ISimpleAudioVolume>()) {
                    f(k, &v);
                }
            }
        }
        Ok(())
    }
}

/// Apps con el sonido abierto, una vez cada una aunque usen varias sesiones.
pub fn apps() -> Vec<AppSound> {
    if let Some(f) = fake() {
        return f.apps.clone();
    }
    let mut v: Vec<AppSound> = vec![];
    let _ = sessions(|key, s| unsafe {
        if !v.iter().any(|a| a.key.eq_ignore_ascii_case(&key)) {
            let muted = s.GetMute().is_ok_and(|m| m.as_bool());
            v.push(AppSound { key, level: s.GetMasterVolume().unwrap_or(1.0), muted });
        }
    });
    v
}

pub fn set_app(key: &str, level: Option<f32>, muted: bool) {
    if let Some(mut f) = fake() {
        if let Some(a) = f.apps.iter_mut().find(|a| a.key == key) {
            (a.level, a.muted) = (level.unwrap_or(a.level), muted);
        }
        return;
    }
    let _ = sessions(|k, s| unsafe {
        if k.eq_ignore_ascii_case(key) {
            if let Some(l) = level {
                let _ = s.SetMasterVolume(l, std::ptr::null());
            }
            let _ = s.SetMute(muted, std::ptr::null());
        }
    });
}

/// Salida de sonido disponible.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub current: bool,
}

pub fn outputs() -> Vec<Output> {
    if let Some(f) = fake() {
        return f.outputs.clone();
    }
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    let id = |d: &IMMDevice| unsafe {
        let p = d.GetId()?;
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        windows::core::Result::Ok(s)
    };
    let read = || -> windows::core::Result<Vec<Output>> {
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let now = e.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| id(&d)).unwrap_or_default();
            let all = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            let mut v = vec![];
            for i in 0..all.GetCount()? {
                let d = all.Item(i)?;
                let name = d.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?;
                let id = id(&d)?;
                v.push(Output { current: id == now, id, name: windows::core::BSTR::try_from(&name)?.to_string() });
            }
            v.sort_by(|a, b| a.name.cmp(&b.name));
            Ok(v)
        }
    };
    read().unwrap_or_default()
}

/// Interfaz sin documentar que usa el propio panel de sonido; solo interesa el undécimo método.
#[windows::core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: windows::core::IUnknown {
    fn m0(&self) -> windows::core::HRESULT;
    fn m1(&self) -> windows::core::HRESULT;
    fn m2(&self) -> windows::core::HRESULT;
    fn m3(&self) -> windows::core::HRESULT;
    fn m4(&self) -> windows::core::HRESULT;
    fn m5(&self) -> windows::core::HRESULT;
    fn m6(&self) -> windows::core::HRESULT;
    fn m7(&self) -> windows::core::HRESULT;
    fn m8(&self) -> windows::core::HRESULT;
    fn m9(&self) -> windows::core::HRESULT;
    fn set_default(&self, id: windows::core::PCWSTR, role: i32) -> windows::core::HRESULT;
}

pub fn set_output(id: &str) -> bool {
    if let Some(mut f) = fake() {
        f.outputs.iter_mut().for_each(|o| o.current = o.id == id);
        return true;
    }
    let client = windows::core::GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    let id = windows::core::HSTRING::from(id);
    unsafe {
        let Ok(p) = CoCreateInstance::<_, IPolicyConfig>(&client, None, CLSCTX_ALL) else { return false };
        // Consola, multimedia y comunicaciones, como al elegirla en Windows.
        (0..3).all(|role| p.set_default(windows::core::PCWSTR(id.as_ptr()), role).is_ok())
    }
}

pub fn toggle_mute() -> Volume {
    if let Some(mut f) = fake() {
        f.vol.muted = !f.vol.muted;
        return f.vol;
    }
    if let Ok(e) = endpoint() {
        unsafe {
            let m = e.GetMute().map(|m| m.as_bool()).unwrap_or(false);
            let _ = e.SetMute(!m, std::ptr::null());
        }
    }
    volume()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

/// None en equipos sin batería.
pub fn battery() -> Option<Battery> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    // 128: no hay batería; 255: estado desconocido.
    if s.BatteryFlag & 128 != 0 || s.BatteryLifePercent > 100 {
        return None;
    }
    Some(Battery { percent: s.BatteryLifePercent, charging: s.ACLineStatus == 1 })
}
