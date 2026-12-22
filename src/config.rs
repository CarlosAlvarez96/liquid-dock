//! Configuración del usuario en %APPDATA%\Vitral\config.json.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    /// Apps fijadas: ruta de un .exe o AUMID de una app empaquetada.
    pub pins: Vec<String>,
    /// Tamaño general, sobre la escala de pantalla de Windows (1 = 100 %).
    pub size: f32,
    /// "azul", "loseta" o "puntos".
    pub start_icon: String,
    pub icon_size: f32,
    pub zoom: f32,
    /// Opacidad del tinte oscuro del cristal (0 = totalmente transparente).
    pub tint: f32,
    pub hide_taskbar: bool,
    /// Widgets tras las apps, en orden: "spotify", "youtube", "whatsapp", "steam".
    pub widgets: Vec<String>,
    /// Orden de apps y widgets, tal como se dejaron al arrastrarlos.
    pub order: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self { pins: vec![], size: 0.9, start_icon: "azul".into(), icon_size: 39.0, zoom: 1.55, tint: 0.22, hide_taskbar: true, widgets: ["spotify", "youtube", "whatsapp", "steam"].map(String::from).to_vec(), order: vec![] }
    }
}

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Vitral");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn modified() -> Option<std::time::SystemTime> {
    std::fs::metadata(path()).and_then(|m| m.modified()).ok()
}

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default())
}

impl Config {
    /// None si no existe o no se entiende.
    pub fn read() -> Option<Self> {
        let s = std::fs::read_to_string(path()).ok()?;
        let mut c: Config = serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()?;
        c.size = c.size.clamp(0.5, 2.0);
        c.icon_size = c.icon_size.clamp(24.0, 96.0);
        c.zoom = c.zoom.clamp(1.0, 2.5);
        c.tint = c.tint.clamp(0.0, 1.0);
        Some(c)
    }

    /// Devuelve la configuración y si es la primera ejecución.
    pub fn load() -> (Self, bool) {
        if !path().exists() {
            return (Self::default(), true);
        }
        let c = Self::read().unwrap_or_else(|| {
            // No perder un archivo que el usuario editó mal.
            let _ = std::fs::copy(path(), data_dir().join("config.invalid.json"));
            Self::default()
        });
        (c, false)
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path(), s);
        }
    }

    pub fn is_pinned(&self, key: &str) -> bool {
        self.pins.iter().any(|p| p.eq_ignore_ascii_case(key))
    }
}
