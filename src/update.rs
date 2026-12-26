//! Buscar, descargar e instalar una versión nueva. Solo se conecta cuando se pulsa el botón.
use crate::{config::data_dir, publish, Shared};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::core::{Error, Result, HSTRING};
use windows::Foundation::Uri;
use windows_future::AsyncStatus;
use windows::Storage::Streams::DataReader;
use windows::Web::Http::Filters::{HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCacheWriteBehavior};
use windows::Web::Http::HttpClient;
use windows::Win32::Foundation::{E_ABORT, E_FAIL};
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

const LATEST: &str = "https://api.github.com/repos/CarlosAlvarez96/liquid-dock/releases/latest";
/// Lo que se instala solo puede venir de aquí.
const DOWNLOADS: &str = "https://github.com/CarlosAlvarez96/liquid-dock/releases/download/";
const INSTALLER: &str = "Instalar-Liquid-Dock.exe";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    url: String,
    sha256: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Idle,
    Searching,
    Latest,
    Found(Release),
    Downloading,
    Installing,
    Failed,
}

fn numbers(v: &str) -> Option<[u32; 3]> {
    let mut n = v.trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let r = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(r)
}

/// La versión publicada, si es posterior a `mine`. Error si la respuesta no es la esperada.
fn newer(json: &[u8], mine: &str) -> std::result::Result<Option<Release>, &'static str> {
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|_| "respuesta ilegible")?;
    let version = v["tag_name"].as_str().ok_or("sin versión")?.trim_start_matches('v').to_string();
    if numbers(&version).ok_or("versión rara")? <= numbers(mine).ok_or("versión propia rara")? {
        return Ok(None);
    }
    let files = v["assets"].as_array().ok_or("sin archivos")?;
    let f = files.iter().find(|f| f["name"] == INSTALLER).ok_or("sin instalador")?;
    let url = f["browser_download_url"].as_str().filter(|u| u.starts_with(DOWNLOADS)).ok_or("dirección ajena")?;
    let sha256 = f["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|d| d.len() == 64).ok_or("sin huella")?;
    Ok(Some(Release { version, url: url.into(), sha256: sha256.to_lowercase() }))
}

/// Espera a una tarea de Windows, pero no para siempre.
macro_rules! wait {
    ($op:expr, $end:expr) => {{
        let op = $op;
        while op.Status()? == AsyncStatus::Started {
            if Instant::now() > $end {
                let _ = op.Cancel();
                return Err(Error::new(E_ABORT, "sin respuesta"));
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        op.GetResults()?
    }};
}

fn get(url: &str, seconds: u64) -> Result<Vec<u8>> {
    let end = Instant::now() + Duration::from_secs(seconds);
    let filter = HttpBaseProtocolFilter::new()?;
    filter.CacheControl()?.SetReadBehavior(HttpCacheReadBehavior::NoCache)?;
    filter.CacheControl()?.SetWriteBehavior(HttpCacheWriteBehavior::NoCache)?;
    filter.SetAllowUI(false)?;
    let client = HttpClient::Create(&filter)?;
    // GitHub rechaza las peticiones sin nombre de programa.
    client.DefaultRequestHeaders()?.UserAgent()?.TryParseAdd(&HSTRING::from("LiquidDock"))?;
    let answer = wait!(client.GetAsync(&Uri::CreateUri(&HSTRING::from(url))?)?, end);
    answer.EnsureSuccessStatusCode()?;
    let b = wait!(answer.Content()?.ReadAsBufferAsync()?, end);
    let mut bytes = vec![0; b.Length()? as usize];
    DataReader::FromBuffer(&b)?.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

fn sha256(data: &[u8]) -> String {
    let mut out = [0u8; 32];
    let ok = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) }.is_ok();
    if ok { out.iter().map(|b| format!("{b:02x}")).collect() } else { String::new() }
}

fn folder() -> PathBuf {
    data_dir().join("update")
}

/// Borra el instalador que quedó de la última actualización.
pub fn clean() {
    let _ = std::fs::remove_file(folder().join(INSTALLER));
    let _ = std::fs::remove_dir(folder());
}

fn install(r: &Release, installing: impl FnOnce()) -> Result<()> {
    let fail = |m: &str| Error::new(E_FAIL, m);
    let data = get(&r.url, 300)?;
    if sha256(&data) != r.sha256 {
        return Err(fail("la descarga no coincide con la publicada"));
    }
    std::fs::create_dir_all(folder()).map_err(|e| fail(&e.to_string()))?;
    let file = folder().join(INSTALLER);
    std::fs::write(&file, data).map_err(|e| fail(&e.to_string()))?;
    installing();
    // El instalador cierra el dock, así que aquí solo se sigue si algo ha ido mal.
    let end = std::process::Command::new(file)
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
        .creation_flags(0x0800_0000)
        .status()
        .map_err(|e| fail(&e.to_string()))?;
    Err(fail(&format!("el instalador ha terminado con {end}")))
}

/// Da el siguiente paso: buscar o, si ya hay una versión nueva, instalarla.
pub fn advance(shared: &Shared, hwnd: isize) {
    let now = crate::lock(shared).update.clone();
    let next = match now {
        State::Searching | State::Downloading | State::Installing => return,
        State::Found(_) => State::Downloading,
        _ => State::Searching,
    };
    publish(shared, hwnd, |d| d.update = next);
    let shared = shared.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let set = |s: State| publish(&shared, hwnd, |d| d.update = s);
        let fail = |e: String| {
            crate::log(&format!("actualización: {e}"));
            set(State::Failed)
        };
        if let State::Found(r) = now {
            if let Err(e) = install(&r, || set(State::Installing)) {
                fail(format!("{e:?}"));
            }
            return;
        }
        match get(LATEST, 20).map(|j| newer(&j, env!("CARGO_PKG_VERSION"))) {
            Ok(Ok(Some(r))) => set(State::Found(r)),
            Ok(Ok(None)) => set(State::Latest),
            Ok(Err(e)) => fail(e.into()),
            Err(e) => fail(format!("{e:?}")),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, url: &str, digest: &str) -> Vec<u8> {
        serde_json::json!({ "tag_name": tag, "assets": [
            { "name": "otro.zip" },
            { "name": INSTALLER, "browser_download_url": url, "digest": digest },
        ]}).to_string().into_bytes()
    }

    #[test]
    fn solo_ofrece_versiones_posteriores() {
        let (url, sum) = (format!("{DOWNLOADS}v0.14.0/{INSTALLER}"), format!("sha256:{}", "A".repeat(64)));
        let found = |tag, mine| newer(&answer(tag, &url, &sum), mine).unwrap().map(|r| r.version);
        assert_eq!(found("v0.14.0", "0.13.1").as_deref(), Some("0.14.0"));
        assert_eq!(found("v0.10.0", "0.9.9").as_deref(), Some("0.10.0"));
        assert_eq!(found("v0.14.0", "0.14.0"), None);
        assert_eq!(found("v0.13.9", "0.14.0"), None);
    }

    #[test]
    fn no_se_fia_de_respuestas_raras() {
        let (url, sum) = (format!("{DOWNLOADS}v9.0.0/{INSTALLER}"), format!("sha256:{}", "a".repeat(64)));
        assert!(newer(b"<html>", "0.1.0").is_err());
        assert!(newer(b"{}", "0.1.0").is_err());
        assert!(newer(br#"{"tag_name":"v9.0.0","assets":[]}"#, "0.1.0").is_err());
        assert!(newer(&answer("v9", &url, &sum), "0.1.0").is_err());
        assert!(newer(&answer("v9.0.0", "https://example.com/a.exe", &sum), "0.1.0").is_err());
        assert!(newer(&answer("v9.0.0", &url, "sha256:1"), "0.1.0").is_err());
    }

    /// Se conecta a GitHub: `cargo test update -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn conexion() {
        assert!(get("https://no-existe.invalid/", 20).is_err());
        assert!(get(&format!("{LATEST}-no"), 20).is_err());
        assert!(newer(&get(LATEST, 20).unwrap(), "0.0.1").unwrap().is_some());
    }

    #[test]
    fn huella() {
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
