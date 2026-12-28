//! Auriculares y altavoces Bluetooth emparejados: estado, conectar y desconectar.
//! Solo los de sonido: ratones, teclados y mandos se conectan ellos al encenderse.
use crate::{publish, Shared};
use std::ffi::c_void;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use windows::core::{Interface, Result, GUID, HSTRING, PWSTR};
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Win32::Devices::Bluetooth::*;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_ContainerId;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::*;
use windows::Win32::System::Com::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Device {
    pub address: u64,
    pub name: String,
    pub connected: bool,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct State {
    /// Hay adaptador en el equipo.
    pub present: bool,
    pub on: bool,
    pub devices: Vec<Device>,
    /// Dispositivo que se está conectando (true) o desconectando (false).
    pub busy: Option<(u64, bool)>,
    /// Último intento fallido.
    pub failed: Option<u64>,
}

pub enum Command {
    Connect(u64, bool),
    Power(bool),
}

pub fn radio(kind: RadioKind) -> Option<Radio> {
    let all = Radio::GetRadiosAsync().ok()?.join().ok()?;
    all.into_iter().find(|r| r.Kind().is_ok_and(|k| k == kind))
}

pub fn devices() -> Vec<Device> {
    // Recorrer las salidas de sonido es lo que cuesta: solo si hay algo enlazado.
    let all = std::cell::OnceCell::new();
    let heard = |a: u64| of(a, all.get_or_init(|| known_ends())).iter().any(|e| e.active);
    let search = BLUETOOTH_DEVICE_SEARCH_PARAMS {
        dwSize: size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
        fReturnAuthenticated: true.into(),
        fReturnRemembered: true.into(),
        fReturnConnected: true.into(),
        ..Default::default()
    };
    let mut i = BLUETOOTH_DEVICE_INFO { dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..Default::default() };
    let mut v = vec![];
    unsafe {
        let Ok(find) = BluetoothFindFirstDevice(&search, &mut i) else { return v };
        loop {
            // Clase principal 4: audio y vídeo.
            if i.fAuthenticated.as_bool() && (i.ulClassofDevice >> 8) & 0x1f == 4 {
                let n = i.szName.iter().position(|c| *c == 0).unwrap_or(i.szName.len());
                let address = i.Address.Anonymous.ullLong;
                v.push(Device {
                    address,
                    name: String::from_utf16_lossy(&i.szName[..n]),
                    // El enlace se abre antes que el sonido y tarda más en cerrarse: cuenta cuando ya se puede oír.
                    connected: i.fConnected.as_bool() && heard(address),
                });
            }
            if BluetoothFindNextDevice(find, &mut i).is_err() {
                break;
            }
        }
        let _ = BluetoothFindDeviceClose(find);
    }
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

unsafe fn text(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as *const c_void));
    s
}

/// Una entrada o salida de sonido de Windows.
#[derive(Clone)]
struct End {
    container: Option<GUID>,
    filter: String,
    active: bool,
    /// Identificador, si es una salida.
    output: Option<String>,
}

/// Las mismas de la última vez si Windows sigue teniendo las mismas y en el mismo estado.
fn known_ends() -> Vec<End> {
    type Known = (Vec<(String, u32)>, Vec<End>);
    thread_local!(static LAST: std::cell::RefCell<Known> = const { std::cell::RefCell::new((vec![], vec![])) });
    let now = || -> Result<Vec<(String, u32)>> {
        unsafe {
            let all = crate::system::enumerator()?.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0))?;
            (0..all.GetCount()?).map(|i| all.Item(i).and_then(|d| Ok((text(d.GetId()?), d.GetState()?.0)))).collect()
        }
    };
    let Ok(now) = now() else { return ends().unwrap_or_default() };
    LAST.with_borrow_mut(|l| {
        if l.0 != now {
            // Si falla, se vuelve a intentar en la siguiente vuelta.
            *l = ends().map_or_else(|_| Default::default(), |e| (now, e));
        }
        l.1.clone()
    })
}

fn ends() -> Result<Vec<End>> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = e.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0))?;
        let read = |d: IMMDevice| -> Result<End> {
            let v = d.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_ContainerId)?;
            let raw = &v.Anonymous.Anonymous;
            let id = raw.Anonymous.puuid;
            let container = (raw.vt == windows::Win32::System::Variant::VT_CLSID && !id.is_null()).then(|| *id);
            let t: IDeviceTopology = d.Activate(CLSCTX_ALL, None)?;
            let part: IPart = t.GetConnector(0)?.GetConnectedTo()?.cast()?;
            let filter = text(part.GetTopologyObject()?.GetDeviceId()?);
            let output = (d.cast::<IMMEndpoint>()?.GetDataFlow()? == eRender).then(|| text(d.GetId().unwrap_or(PWSTR::null())));
            Ok(End { container, filter, active: d.GetState()? == DEVICE_STATE_ACTIVE, output })
        };
        Ok((0..all.GetCount()?).filter_map(|i| read(all.Item(i).ok()?).ok()).collect())
    }
}

/// Las de un dispositivo. Solo la de música lleva la dirección; la de llamadas se reconoce por ser del mismo aparato.
fn of(address: u64, ends: &[End]) -> Vec<&End> {
    let mac = format!("{address:012x}");
    let mine = |x: &End| x.filter.to_lowercase().contains(&mac);
    let container = ends.iter().find(|x| mine(x)).and_then(|x| x.container);
    let same = |x: &End| x.container.is_some() && x.container == container && x.filter.to_lowercase().contains("bth");
    ends.iter().filter(|x| mine(x) || same(x)).collect()
}

/// Controles de sonido (música y llamadas) de un dispositivo, esté conectado o no.
fn controls(address: u64) -> Result<Vec<IKsControl>> {
    let ends = ends()?;
    let mut ids: Vec<&String> = of(address, &ends).into_iter().map(|x| &x.filter).collect();
    ids.sort();
    ids.dedup();
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        Ok(ids.into_iter().filter_map(|i| e.GetDevice(&HSTRING::from(i)).ok()?.Activate(CLSCTX_ALL, None).ok()).collect())
    }
}

/// Lleva el sonido al dispositivo: Windows no lo hace si antes se eligió otra salida a mano.
fn use_output(address: u64) {
    let ends = ends().unwrap_or_default();
    let mut mine = of(address, &ends);
    // La de música, que es la que lleva la dirección, antes que la de llamadas.
    mine.sort_by_key(|e| !e.filter.to_lowercase().contains(&format!("{address:012x}")));
    if let Some(id) = mine.into_iter().filter(|e| e.active).find_map(|e| e.output.as_ref()) {
        crate::system::set_output(id);
    }
}

fn set_connected(address: u64, on: bool) -> bool {
    let what = if on { KSPROPERTY_ONESHOT_RECONNECT } else { KSPROPERTY_ONESHOT_DISCONNECT };
    let mut p = KSIDENTIFIER::default();
    p.Anonymous.Anonymous = KSIDENTIFIER_0_0 { Set: KSPROPSETID_BtAudio, Id: what.0 as u32, Flags: KSPROPERTY_TYPE_GET };
    let mut sent = false;
    for c in controls(address).unwrap_or_default() {
        let mut n = 0;
        sent |= unsafe { c.KsProperty(&p, size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut n) }.is_ok();
    }
    sent
}

pub fn set_power(radio: &Radio, on: bool) -> Result<()> {
    if Radio::RequestAccessAsync()?.join()? == RadioAccessStatus::Allowed {
        radio.SetStateAsync(if on { RadioState::On } else { RadioState::Off })?.join()?;
    }
    Ok(())
}

/// Vigila los dispositivos y atiende las órdenes del dock.
pub fn run(s: Shared, commands: Receiver<Command>, hwnd: isize) {
    let find = || radio(RadioKind::Bluetooth);
    let mut radio = find();
    let mut searched = Instant::now();
    let mut busy: Option<(u64, bool, Instant)> = None;
    let mut failed: Option<(u64, Instant)> = None;
    loop {
        if radio.is_none() && searched.elapsed() > Duration::from_secs(30) {
            (radio, searched) = (find(), Instant::now());
        }
        let on = radio.as_ref().is_some_and(|r| r.State().is_ok_and(|s| s == RadioState::On));
        let devices = if on { devices() } else { vec![] };
        if let Some((a, want, at)) = busy {
            let done = devices.iter().any(|d| d.address == a && d.connected == want);
            if done && want {
                use_output(a);
            }
            if done || !on || at.elapsed() > Duration::from_secs(15) {
                failed = (!done && on).then(|| (a, Instant::now()));
                busy = None;
            }
        }
        failed = failed.filter(|f| f.1.elapsed() < Duration::from_secs(10));
        let now = State {
            present: radio.is_some(), on, devices, busy: busy.map(|b| (b.0, b.1)), failed: failed.map(|f| f.0),
        };
        publish(&s, hwnd, |d| d.bluetooth = now);
        let wait = if busy.is_some() { 100 } else { 3000 };
        match commands.recv_timeout(Duration::from_millis(wait)) {
            Ok(Command::Connect(a, want)) => {
                // Se avisa antes de pedirlo: la orden puede tardar unos segundos en volver.
                publish(&s, hwnd, |d| (d.bluetooth.busy, d.bluetooth.failed) = (Some((a, want)), None));
                failed = None;
                if set_connected(a, want) {
                    busy = Some((a, want, Instant::now()));
                } else {
                    failed = Some((a, Instant::now()));
                }
            }
            Ok(Command::Power(want)) => {
                if let Some(r) = &radio {
                    let _ = set_power(r, want);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Solo lee: `cargo test bluetooth -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn leer() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let t = Instant::now();
        let r = radio(RadioKind::Bluetooth);
        println!("radio {:?} en {:?}", r.map(|r| r.State().map(|s| s == RadioState::On)), t.elapsed());
        let t = Instant::now();
        let all = devices();
        println!("{} dispositivos en {:?}", all.len(), t.elapsed());
        for d in all {
            let t = Instant::now();
            let c = controls(d.address).map(|c| c.len());
            println!("{} | conectado {} | controles {c:?} en {:?}", d.name, d.connected, t.elapsed());
        }
    }

    /// Desconecta y conecta el primero, y mide cada parte hasta que el sonido cambia.
    #[test]
    #[ignore]
    fn medir() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let default = || e.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| d.GetId()).map(|p| text(p)).unwrap_or_default();
            let a = devices()[0].address;
            let linked = || devices().iter().any(|d| d.address == a && d.connected);
            let before = default();
            println!("conectado {}", linked());
            for round in 0..2 {
                set_connected(a, false);
                std::thread::sleep(Duration::from_secs(5));
                let other = default();
                println!("ronda {round}: conectado {} y salida distinta {}", linked(), other != before);
                let t = Instant::now();
                std::thread::spawn(move || {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                    let c = controls(a).unwrap();
                    println!("  controles listos {:?}", t.elapsed());
                    for c in c {
                        let mut p = KSIDENTIFIER::default();
                        p.Anonymous.Anonymous = KSIDENTIFIER_0_0 { Set: KSPROPSETID_BtAudio, Id: 0, Flags: KSPROPERTY_TYPE_GET };
                        let r = c.KsProperty(&p, size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut 0);
                        println!("  orden devuelta {:?} {:?}", t.elapsed(), r.is_ok());
                    }
                });
                let (mut l, mut d) = (false, false);
                while t.elapsed() < Duration::from_secs(15) && !(l && d) {
                    if !l && linked() { l = true; println!("  enlazado {:?}", t.elapsed()); }
                    if !d && default() != other { d = true; println!("  sonido cambiado {:?}", t.elapsed()); }
                    std::thread::sleep(Duration::from_millis(20));
                }
                std::thread::sleep(Duration::from_secs(3));
            }
        }
    }
}
