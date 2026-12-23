//! Redes wifi: solo se consultan con el panel abierto, porque Windows lo cuenta como uso de la ubicación.
//! Aquí solo se conecta a redes guardadas; las contraseñas nuevas se escriben en el panel de Windows.
use crate::{bluetooth, publish, Shared};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, HANDLE};
use windows::Win32::NetworkManagement::WiFi::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Network {
    pub name: String,
    /// De 0 a 4.
    pub bars: u8,
    pub secure: bool,
    pub connected: bool,
    /// Perfil guardado en Windows; vacío si no lo hay.
    pub profile: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct State {
    pub present: bool,
    pub on: bool,
    /// Windows no deja ver las redes sin el permiso de ubicación.
    pub denied: bool,
    pub networks: Vec<Network>,
    pub busy: Option<String>,
    pub failed: Option<String>,
}

pub enum Command {
    /// El panel se ha abierto o cerrado.
    Watch(bool),
    Connect(String),
    Power(bool),
}

struct Client(HANDLE);

impl Client {
    fn open() -> Option<Self> {
        let (mut v, mut h) = (0, HANDLE::default());
        (unsafe { WlanOpenHandle(2, None, &mut v, &mut h) } == 0).then_some(Self(h))
    }

    fn adapters(&self) -> Vec<GUID> {
        unsafe {
            let mut l = std::ptr::null_mut();
            if WlanEnumInterfaces(self.0, None, &mut l) != 0 || l.is_null() {
                return vec![];
            }
            let all = std::slice::from_raw_parts((*l).InterfaceInfo.as_ptr(), (*l).dwNumberOfItems as usize);
            let v = all.iter().map(|i| i.InterfaceGuid).collect();
            WlanFreeMemory(l as *const _);
            v
        }
    }

    fn scan(&self) {
        for a in self.adapters() {
            unsafe { WlanScan(self.0, &a, None, None, None) };
        }
    }

    /// Err si Windows no da permiso.
    fn networks(&self) -> Result<Vec<Network>, ()> {
        let mut v: Vec<Network> = vec![];
        for a in self.adapters() {
            unsafe {
                let mut l = std::ptr::null_mut();
                match WlanGetAvailableNetworkList(self.0, &a, 0, None, &mut l) {
                    0 if !l.is_null() => {}
                    e if e == ERROR_ACCESS_DENIED.0 => return Err(()),
                    _ => continue,
                }
                let all = std::slice::from_raw_parts((*l).Network.as_ptr(), (*l).dwNumberOfItems as usize);
                for n in all {
                    let len = (n.dot11Ssid.uSSIDLength as usize).min(32);
                    let name = String::from_utf8_lossy(&n.dot11Ssid.ucSSID[..len]).to_string();
                    let end = n.strProfileName.iter().position(|c| *c == 0).unwrap_or(0);
                    let new = Network {
                        name,
                        bars: (n.wlanSignalQuality.min(100) as u8 + 24) / 25,
                        secure: n.bSecurityEnabled.as_bool(),
                        connected: n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                        profile: String::from_utf16_lossy(&n.strProfileName[..end]),
                    };
                    merge(&mut v, new);
                }
                WlanFreeMemory(l as *const _);
            }
        }
        // Primero la actual y las guardadas; después, por señal.
        v.sort_by(|a, b| {
            let key = |n: &Network| (!n.connected, n.profile.is_empty(), 4 - n.bars);
            key(a).cmp(&key(b)).then_with(|| a.name.cmp(&b.name))
        });
        Ok(v)
    }

    fn connect(&self, profile: &str) -> bool {
        let name = HSTRING::from(profile);
        let p = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: wlan_connection_mode_profile,
            strProfile: PCWSTR(name.as_ptr()),
            dot11BssType: dot11_BSS_type_any,
            ..Default::default()
        };
        self.adapters().iter().any(|a| unsafe { WlanConnect(self.0, a, &p, None) } == 0)
    }
}

/// La misma red llega repetida, con y sin perfil: queda una con lo mejor de cada una.
fn merge(v: &mut Vec<Network>, n: Network) {
    if n.name.is_empty() {
        return;
    }
    match v.iter_mut().find(|o| o.name == n.name) {
        Some(o) => {
            o.bars = o.bars.max(n.bars);
            o.connected |= n.connected;
            if o.profile.is_empty() {
                o.profile = n.profile;
            }
        }
        None => v.push(n),
    }
}

pub fn run(s: Shared, commands: Receiver<Command>, hwnd: isize) {
    let client = Client::open();
    let find = || bluetooth::radio(RadioKind::WiFi);
    let mut radio: Option<Radio> = find();
    let mut now = State::default();
    let mut watching = false;
    let mut scanned: Option<Instant> = None;
    let mut busy: Option<(String, Instant)> = None;
    let mut failed: Option<Instant> = None;
    loop {
        if watching && radio.is_none() {
            radio = find();
        }
        now.present = radio.is_some() && client.is_some();
        now.on = radio.as_ref().is_some_and(|r| r.State().is_ok_and(|s| s == RadioState::On));
        if let Some(c) = client.as_ref().filter(|_| watching || busy.is_some()) {
            if now.on && scanned.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
                c.scan();
                scanned = Some(Instant::now());
            }
            let list = if now.on { c.networks() } else { Ok(vec![]) };
            now.denied = list.is_err();
            now.networks = list.unwrap_or_default();
        }
        if let Some((name, at)) = &busy {
            let done = now.networks.iter().any(|n| n.connected && n.name == *name);
            if done || !now.on || at.elapsed() > Duration::from_secs(15) {
                if !done {
                    (now.failed, failed) = (Some(name.clone()), Some(Instant::now()));
                }
                busy = None;
            }
        }
        if failed.is_some_and(|t| t.elapsed() > Duration::from_secs(8)) {
            (now.failed, failed) = (None, None);
        }
        now.busy = busy.as_ref().map(|b| b.0.clone());
        let copy = now.clone();
        publish(&s, hwnd, |d| d.wifi = copy);
        let wait = match (busy.is_some(), watching) {
            (true, _) => 400,
            (_, true) => 1000,
            _ => 3_600_000,
        };
        match commands.recv_timeout(Duration::from_millis(wait)) {
            Ok(Command::Watch(on)) => {
                (watching, scanned) = (on, None);
            }
            Ok(Command::Connect(name)) => {
                let profile = now.networks.iter().find(|n| n.name == name).map(|n| n.profile.clone());
                (now.failed, failed) = (None, None);
                if client.as_ref().zip(profile).is_some_and(|(c, p)| c.connect(&p)) {
                    // Un momento, para no dar por buena la conexión anterior.
                    std::thread::sleep(Duration::from_millis(300));
                    busy = Some((name, Instant::now()));
                } else {
                    (now.failed, failed) = (Some(name), Some(Instant::now()));
                }
            }
            Ok(Command::Power(on)) => {
                if let Some(r) = &radio {
                    let _ = bluetooth::set_power(r, on);
                }
                scanned = None;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Enciende el wifi: `cargo test encender -- --ignored`.
    #[test]
    #[ignore]
    fn encender() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let r = bluetooth::radio(RadioKind::WiFi).unwrap();
        bluetooth::set_power(&r, true).unwrap();
        assert_eq!(r.State().unwrap(), RadioState::On);
    }

    #[test]
    fn una_fila_por_red() {
        let net = |name: &str, bars, connected, profile: &str| Network {
            name: name.into(), bars, secure: true, connected, profile: profile.into(),
        };
        let mut v = vec![];
        for n in [net("Casa", 2, false, ""), net("", 4, false, ""), net("Casa", 4, true, "Casa"), net("Bar", 1, false, "")] {
            merge(&mut v, n);
        }
        assert_eq!(v, [net("Casa", 4, true, "Casa"), net("Bar", 1, false, "")]);
    }
}
