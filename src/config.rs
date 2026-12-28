//! Configuración del usuario en %APPDATA%\LiquidDock\config.json.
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
    /// Opacidad del tinte del cristal (0 = totalmente transparente).
    pub tint: f32,
    /// Color del cristal: uno de `glass::THEMES`.
    pub theme: String,
    /// "auto" (el de Windows) o uno de los de `idiomas/`.
    pub language: String,
    pub hide_taskbar: bool,
    /// Widgets que el usuario ha quitado: "claude", "spotify", "youtube", "whatsapp" o "steam".
    pub hidden: Vec<String>,
    /// Widgets que vienen apagados y el usuario ha activado: "papelera".
    pub extras: Vec<String>,
    /// Sesiones de Claude fijadas, por su identificador: salen las primeras y no caducan en la lista.
    pub pinned_sessions: Vec<String>,
    /// Hasta la 0.2 se guardaban los visibles; solo se lee para convertirlo.
    #[serde(skip_serializing)]
    widgets: Option<Vec<String>>,
    /// Orden de apps y widgets, tal como se dejaron al arrastrarlos.
    pub order: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self { pins: vec![], size: 0.9, start_icon: "azul".into(), icon_size: 39.0, zoom: 1.55, tint: 0.22, theme: "original".into(), language: crate::idiomas::AUTO.into(), hide_taskbar: true, hidden: vec![], extras: vec![], pinned_sessions: vec![], widgets: None, order: vec![] }
    }
}

/// La carpeta se crea una vez: los ajustes se miran varias veces por segundo.
pub fn data_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("LiquidDock");
        let _ = std::fs::create_dir_all(&d);
        d
    })
    .clone()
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
        if let Some(shown) = c.widgets.take() {
            c.hidden = ["spotify", "youtube", "whatsapp", "steam"]
                .into_iter()
                .filter(|w| !shown.iter().any(|s| s == w))
                .map(String::from)
                .collect();
        }
        Some(c)
    }

    /// Devuelve la configuración y si es la primera ejecución.
    pub fn load() -> (Self, bool) {
        // Hasta la 0.3 la aplicación se llamaba Vitral.
        let old = data_dir().with_file_name("Vitral");
        if !path().exists() && old.join("config.json").exists() {
            let _ = std::fs::copy(old.join("limits.json"), data_dir().join("limits.json"));
            if std::fs::copy(old.join("config.json"), path()).is_ok() {
                let _ = std::fs::remove_dir_all(old);
            }
        }
        let asked = Self::asked_language();
        if !path().exists() {
            let language = asked.map_or(crate::idiomas::AUTO.into(), |a| a.0);
            return (Self { language, ..Self::default() }, true);
        }
        let mut c = Self::read().unwrap_or_else(|| {
            // No perder un archivo que el usuario editó mal.
            let _ = std::fs::copy(path(), data_dir().join("config.invalid.json"));
            Self::default()
        });
        if let Some((l, _)) = asked.filter(|a| !a.1 || c.language == crate::idiomas::AUTO) {
            c.language = l;
            c.save();
        }
        (c, false)
    }

    /// El idioma que se eligió en el instalador, que lo deja en `language.txt` para una sola vez.
    /// Con "keep" no pisa el que se haya elegido después en el engranaje.
    fn asked_language() -> Option<(String, bool)> {
        let file = data_dir().join("language.txt");
        let s = std::fs::read_to_string(&file).ok()?;
        let _ = std::fs::remove_file(file);
        let mut words = s.trim_start_matches('\u{feff}').split_whitespace();
        let l = words.next().filter(|l| crate::idiomas::all().any(|a| a.0 == *l))?;
        Some((l.into(), words.next() == Some("keep")))
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            // De una vez: si se corta a medias, queda el archivo anterior.
            let new = data_dir().join("config.json.new");
            if std::fs::write(&new, s).is_ok() {
                let _ = std::fs::rename(new, path());
            }
        }
    }

    /// Cambia las rutas que dependen de la versión de la app por las que no cambian. Dice si había alguna.
    pub fn settle(&mut self) -> bool {
        let mut changed = false;
        for list in [&mut self.pins, &mut self.order] {
            let mut new: Vec<String> = vec![];
            for k in list.iter().map(|k| crate::windows_list::lasting(k)) {
                if !new.iter().any(|n| n.eq_ignore_ascii_case(&k)) {
                    new.push(k);
                }
            }
            changed |= *list != new;
            *list = new;
        }
        changed
    }

    pub fn is_pinned(&self, key: &str) -> bool {
        self.pins.iter().any(|p| p.eq_ignore_ascii_case(key))
    }
}
