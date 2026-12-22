//! Red y volumen.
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

fn endpoint() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        e.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)
    }
}

pub fn volume() -> Volume {
    let read = || -> windows::core::Result<Volume> {
        let e = endpoint()?;
        unsafe { Ok(Volume { level: e.GetMasterVolumeLevelScalar()?, muted: e.GetMute()?.as_bool(), present: true }) }
    };
    read().unwrap_or_default()
}

pub fn change_volume(delta: f32) -> Volume {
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

pub fn toggle_mute() -> Volume {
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
