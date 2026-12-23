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
    Theme { id: "oceano", name: "Océano", from: [0.02, 0.16, 0.42], to: [0.0, 0.30, 0.36], extra: 0.34, light: false },
    Theme { id: "aurora", name: "Aurora", from: [0.32, 0.10, 0.52], to: [0.0, 0.29, 0.32], extra: 0.34, light: false },
    Theme { id: "atardecer", name: "Atardecer", from: [0.42, 0.06, 0.38], to: [0.50, 0.15, 0.03], extra: 0.34, light: false },
    Theme { id: "bosque", name: "Bosque", from: [0.02, 0.24, 0.16], to: [0.11, 0.26, 0.06], extra: 0.34, light: false },
];

/// Brillo blanco del cristal arriba, a media altura y abajo. Más, y el texto claro deja de leerse.
pub const SHINE: [f32; 3] = [0.12, 0.04, 0.02];
/// Lo que se suma a la opacidad en los paneles, que llevan más texto que la barra.
pub const LIFT: f32 = 0.4;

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
    fn el_texto_se_lee() {
        use crate::gfx::{DIM, WHITE};
        let light = |c: [f32; 3]| {
            let l = |v: f32| if v <= 0.04 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            0.2126 * l(c[0]) + 0.7152 * l(c[1]) + 0.0722 * l(c[2])
        };
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] * t + b[i] * (1.0 - t));
        let mut bad = vec![];
        for t in &THEMES {
            for tint in [LEVELS[1].1, LEVELS[2].1] {
                for (place, lift) in [("barra", 0.0), ("panel", LIFT)] {
                    // Principal y secundario, en el peor punto: el extremo más claro, con el brillo de arriba y un gris detrás.
                    for (text, min) in [(WHITE[3], 4.5), (DIM[3], if lift > 0.0 { 4.5 } else { 3.5 })] {
                        let ink = if t.light { [0.08, 0.09, 0.12] } else { [1.0; 3] };
                        let k = [t.from, t.to].iter().flat_map(|c| [SHINE[0], SHINE[2]].map(|s| {
                            let glass = mix([1.0; 3], mix(*c, [0.45; 3], (tint + t.extra + lift).min(1.0)), s);
                            let (a, b) = (light(mix(ink, glass, text)), light(glass));
                            (a.max(b) + 0.05) / (a.min(b) + 0.05)
                        })).fold(99.0, f32::min);
                        println!("{} {tint} {place} {text}: {k:.1}", t.name);
                        if k < min {
                            bad.push(format!("{} {tint} {place} {text}: {k:.1}", t.name));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
