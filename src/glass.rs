//! Pincel que muestra lo que hay detrás de la ventana, desenfocado por el compositor de Windows.
use windows::core::Result;
use windows::UI::Composition::{CompositionBrush, Compositor};
use windows::core::Interface;

pub fn backdrop(c: &Compositor) -> Result<CompositionBrush> {
    c.CreateHostBackdropBrush()?.cast()
}

/// Color del cristal. El tinte va de `from` a `to`, de izquierda a derecha.
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub from: [f32; 3],
    pub to: [f32; 3],
    /// Opacidad que se suma a la elegida: los colores vivos necesitan algo más para verse.
    pub extra: f32,
    /// Cristal claro, con el texto oscuro.
    pub light: bool,
}

pub const THEMES: [Theme; 6] = [
    Theme { id: "original", name: "Original", from: [0.06, 0.07, 0.10], to: [0.06, 0.07, 0.10], extra: 0.0, light: false },
    Theme { id: "claro", name: "Claro", from: [0.97, 0.98, 1.0], to: [0.97, 0.98, 1.0], extra: 0.36, light: true },
    Theme { id: "oceano", name: "Océano", from: [0.02, 0.16, 0.42], to: [0.0, 0.40, 0.46], extra: 0.34, light: false },
    Theme { id: "aurora", name: "Aurora", from: [0.32, 0.10, 0.52], to: [0.0, 0.38, 0.40], extra: 0.34, light: false },
    Theme { id: "atardecer", name: "Atardecer", from: [0.42, 0.06, 0.38], to: [0.68, 0.22, 0.05], extra: 0.34, light: false },
    Theme { id: "bosque", name: "Bosque", from: [0.02, 0.24, 0.16], to: [0.14, 0.32, 0.08], extra: 0.34, light: false },
];

/// Opacidad del tinte en cada nivel de cristal.
pub const LEVELS: [(&str, f32); 3] = [("Transparente", 0.06), ("Normal", 0.22), ("Opaco", 0.5)];

pub fn theme(id: &str) -> &'static Theme {
    THEMES.iter().find(|t| t.id == id).unwrap_or(&THEMES[0])
}

pub fn level(tint: f32) -> Option<usize> {
    LEVELS.iter().position(|l| (l.1 - tint).abs() < 0.005)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_de_siempre_es_el_de_serie() {
        let c = crate::config::Config::default();
        assert_eq!(theme(&c.theme).id, "original");
        assert_eq!(theme("no existe").id, "original");
        assert_eq!(level(c.tint).map(|i| LEVELS[i].0), Some("Normal"));
        assert_eq!(level(0.3), None);
    }

    #[test]
    fn el_texto_se_lee_con_cualquier_fondo() {
        // Contraste entre el texto y el tinte sobre el peor fondo posible, ya con el cristal normal y el opaco.
        let light = |c: [f32; 3]| {
            let l = |v: f32| if v <= 0.04 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            0.2126 * l(c[0]) + 0.7152 * l(c[1]) + 0.0722 * l(c[2])
        };
        for t in &THEMES {
            for tint in [LEVELS[1].1, LEVELS[2].1] {
                let a = (tint + t.extra).min(1.0);
                // El desenfoque rara vez da un fondo del todo contrario: un gris medio.
                let back = 0.45;
                for c in [t.from, t.to] {
                    let glass = light(c.map(|v| v * a + back * (1.0 - a)));
                    let text = light(if t.light { [0.08, 0.09, 0.12] } else { [1.0; 3] });
                    let k = (glass.max(text) + 0.05) / (glass.min(text) + 0.05);
                    assert!(k >= 4.5, "{} con {tint}: {k:.1}", t.name);
                }
            }
        }
    }
}
