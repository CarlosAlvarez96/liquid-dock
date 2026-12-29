//! Textos del dock. Cada idioma es un JSON de `idiomas/`, incluido en el ejecutable.
use std::{
    collections::HashMap,
    fmt::Display,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};
use windows::Win32::Globalization::GetUserDefaultUILanguage;

/// Usar el idioma de Windows.
pub const AUTO: &str = "auto";

/// El primero es el que se usa si no hay traducción para el idioma de Windows.
const FILES: [(&str, &str); 6] = [
    ("en", include_str!("../idiomas/en.json")),
    ("es", include_str!("../idiomas/es.json")),
    ("pt", include_str!("../idiomas/pt.json")),
    ("fr", include_str!("../idiomas/fr.json")),
    ("de", include_str!("../idiomas/de.json")),
    ("it", include_str!("../idiomas/it.json")),
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

fn texts() -> &'static [HashMap<String, String>] {
    static T: OnceLock<Vec<HashMap<String, String>>> = OnceLock::new();
    T.get_or_init(|| FILES.iter().map(|f| serde_json::from_str(f.1).unwrap_or_default()).collect())
}

/// Identificador y nombre de cada idioma, escrito en ese idioma.
pub fn all() -> impl Iterator<Item = (&'static str, &'static str)> + Clone {
    FILES.iter().zip(texts()).map(|(f, t)| (f.0, t.get("name").map_or(f.0, String::as_str)))
}

fn of_windows(id: u16) -> &'static str {
    match id & 0x3ff {
        // Español, catalán, euskera y gallego.
        0x0a | 0x03 | 0x2d | 0x56 => "es",
        0x16 => "pt",
        0x0c => "fr",
        0x07 => "de",
        0x10 => "it",
        _ => "en",
    }
}

/// Cambia el idioma: uno de `all()` o `AUTO`. En la demostración manda `--idioma`.
pub fn set(language: &str) {
    let args: Vec<String> = std::env::args().collect();
    let forced = args.iter().position(|a| a == "--idioma").and_then(|i| args.get(i + 1));
    let wanted = forced.map_or(language, String::as_str);
    let find = |id: &str| FILES.iter().position(|f| f.0 == id);
    let i = find(wanted).or_else(|| find(of_windows(unsafe { GetUserDefaultUILanguage() }))).unwrap_or(0);
    CURRENT.store(i, Ordering::Relaxed);
}

pub fn is(id: &str) -> bool {
    FILES[CURRENT.load(Ordering::Relaxed)].0 == id
}

pub fn tr(key: &str) -> &'static str {
    let t = texts();
    let i = CURRENT.load(Ordering::Relaxed);
    t[i].get(key).or_else(|| t[0].get(key)).map_or("", String::as_str)
}

pub fn fill(key: &str, values: &[&dyn Display]) -> String {
    values.iter().enumerate().fold(tr(key).to_string(), |s, (i, v)| s.replace(&format!("{{{i}}}"), &v.to_string()))
}

/// `t!("clave")` es el texto; `t!("clave", a, b)` pone los valores en `{0}` y `{1}`.
macro_rules! t {
    ($k:expr) => { crate::idiomas::tr($k) };
    ($k:expr, $($v:expr),+) => { crate::idiomas::fill($k, &[$(&$v),+]) };
}
pub(crate) use t;

pub fn percent(p: f64) -> String {
    t!("percent", format!("{p:.0}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn todos_los_idiomas_tienen_los_mismos_textos() {
        let holes = |s: &str| (0..3).map(|i| s.matches(&format!("{{{i}}}")).count()).collect::<Vec<_>>();
        for (f, t) in FILES.iter().zip(texts()) {
            assert!(!t.is_empty(), "{} no se entiende", f.0);
            assert_eq!(t.keys().collect::<BTreeSet<_>>(), texts()[0].keys().collect::<BTreeSet<_>>(), "{}", f.0);
            for (k, v) in t {
                assert!(!v.trim().is_empty(), "{} {k} vacío", f.0);
                assert_eq!(holes(v), holes(&texts()[0][k]), "{} {k}", f.0);
            }
            assert_eq!(t["days"].split(' ').count(), 7, "{}", f.0);
            assert_eq!(t["months"].split(' ').count(), 12, "{}", f.0);
        }
    }

    #[test]
    fn el_codigo_solo_pide_textos_que_existen_y_no_sobra_ninguno() {
        let code = [include_str!("app.rs"), include_str!("app/draw.rs"), include_str!("app/menus.rs"), include_str!("app/panels.rs"), include_str!("app/popup.rs"), include_str!("app/preview.rs"),
            include_str!("claude.rs"), include_str!("feeds.rs")].concat();
        let known = &texts()[0];
        for piece in code.split("t!(\"").skip(1) {
            let key = piece.split('"').next().unwrap();
            // `format!("` y otras macros acaban igual; las claves no llevan espacios ni llaves.
            if key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && !key.is_empty() {
                assert!(known.contains_key(key), "falta {key}");
            }
        }
        for t in crate::glass::THEMES {
            assert!(known.contains_key(&format!("theme_{}", t.id)));
        }
        for l in crate::glass::LEVELS {
            assert!(known.contains_key(&format!("glass_{}", l.0)));
        }
        let own = ["name", "decimal", "percent"];
        let unused: Vec<_> = known.keys().filter(|k| {
            !own.contains(&k.as_str()) && !k.starts_with("theme_") && !k.starts_with("glass_") && !k.starts_with("start_")
                && !code.contains(&format!("\"{k}\""))
        }).collect();
        assert!(unused.is_empty(), "sin usar: {unused:?}");
    }

    #[test]
    fn el_idioma_de_windows() {
        assert_eq!(["es", "pt", "de", "en", "en"], [0x0c0a, 0x0416, 0x0807, 0x0409, 0x0411].map(of_windows));
    }
}
