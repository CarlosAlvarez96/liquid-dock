//! Paneles del dock: filas que se dibujan y responden igual en todos.
use crate::windows_list::Pixels;
use crate::gfx::{Align, Painter, BLUE, DIM, FAINT, ROSE, WHITE};
use std::collections::HashMap;

pub const W: f32 = 310.0;
const PAD: f32 = 8.0;

/// Lo que se puede pulsar.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Tray(usize),
    Mute,
    Volume,
    Output(String),
    /// Despliega o recoge un apartado.
    Fold(&'static str),
    /// Fila de un menú.
    Pick(u32),
    Size(u32),
    Theme(&'static str),
    Level(usize),
    StartIcon(&'static str),
    Language(&'static str),
    Widget(&'static str),
    Autostart,
    Update,
    EditConfig,
    Quit,
    AppMute(String),
    AppVolume(String),
    BtPower,
    Bt(u64),
    BtMore,
    WifiPower,
    Wifi(String),
    WifiMore,
    WifiAllow,
    NetMore,
    Session(String),
    PinSession(String),
    NewSession,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    Title { text: String, value: String, power: Option<(Act, bool)> },
    /// Volumen general, o el de una app si lleva nombre; `icon` es entonces la app.
    Slider { app: Option<(String, String)>, glyph: &'static str, mute: Act, volume: Act, level: f32, muted: bool },
    Label(String),
    Item(Item),
    Fold { act: Act, text: String, value: String, open: bool },
    Switch { act: Act, text: String, on: bool, inset: bool },
    Line,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Item {
    pub act: Option<Act>,
    pub text: String,
    /// A la derecha, en pequeño.
    pub detail: String,
    /// Marca azul: el que está en uso.
    pub current: bool,
    pub failed: bool,
    pub glyph: &'static str,
    /// Icono tenue debajo del otro, para la señal del wifi.
    pub ghost: &'static str,
    /// App cuyo icono se dibuja delante.
    pub icon: Option<String>,
    /// Dentro de un apartado desplegado.
    pub inset: bool,
    /// Muestra de dos colores, para los temas.
    pub swatch: Option<([f32; 3], [f32; 3])>,
    pub locked: bool,
    /// Alfiler a la derecha, y si está puesto.
    pub pin: Option<(Act, bool)>,
}

impl Body {
    fn height(&self) -> f32 {
        match self {
            Body::Title { .. } => 32.0,
            Body::Slider { app: None, .. } => 40.0,
            Body::Slider { .. } => 34.0,
            Body::Label(_) => 22.0,
            Body::Item(_) | Body::Fold { .. } | Body::Switch { .. } => 32.0,
            Body::Line => 11.0,
        }
    }

    /// Inicio y largo de la barra.
    fn bar(&self) -> (f32, f32) {
        match self {
            Body::Slider { app: Some(_), .. } => (158.0, 130.0),
            _ => (56.0, 232.0),
        }
    }
}

pub fn height(rows: &[Body]) -> f32 {
    rows.iter().map(Body::height).sum::<f32>() + 2.0 * PAD
}

pub fn hit(rows: &[Body], wide: f32, x: f32, y: f32) -> Option<Act> {
    if !(PAD..wide - PAD).contains(&x) {
        return None;
    }
    let mut top = PAD;
    for r in rows {
        let h = r.height();
        if y >= top && y < top + h {
            return match r {
                Body::Title { power: Some((a, _)), .. } if x > wide - 66.0 => Some(a.clone()),
                Body::Slider { mute, .. } if x < 46.0 => Some(mute.clone()),
                Body::Slider { volume, .. } if x > r.bar().0 - 10.0 => Some(volume.clone()),
                Body::Item(Item { pin: Some((a, _)), .. }) if x > wide - 42.0 => Some(a.clone()),
                Body::Item(i) => i.act.clone(),
                Body::Fold { act, .. } | Body::Switch { act, .. } => Some(act.clone()),
                _ => None,
            };
        }
        top += h;
    }
    None
}

/// Nivel que corresponde a `x` en la barra de `a`, en pasos del 1 %.
pub fn level(rows: &[Body], a: &Act, x: f32) -> Option<f32> {
    let r = rows.iter().find(|r| matches!(r, Body::Slider { volume, .. } if volume == a))?;
    let (left, w) = r.bar();
    Some((((x - left) / w).clamp(0.0, 1.0) * 100.0).round() / 100.0)
}

fn switch(p: &Painter, x: f32, middle: f32, on: bool, lit: bool) {
    let c = if on { BLUE } else { [1.0, 1.0, 1.0, if lit { 0.3 } else { 0.2 }] };
    p.rounded(x, middle - 10.0, 36.0, 20.0, 10.0, c);
    p.rounded(if on { x + 19.0 } else { x + 3.0 }, middle - 7.0, 14.0, 14.0, 7.0, [1.0; 4]);
}

pub fn draw(p: &Painter, rows: &[Body], wide: f32, hot: Option<&Act>, icons: &HashMap<String, (String, Option<Pixels>)>) {
    let mut y = PAD;
    for r in rows {
        let h = r.height();
        let lit = |a: &Act| hot == Some(a);
        match r {
            Body::Title { text, value, power } => {
                p.text(text, 18.0, y, 160.0, h, 14.0, true, Align::Left, WHITE);
                p.text(value, wide - 138.0, y, 120.0, h, 13.0, true, Align::Right, WHITE);
                if let Some((a, on)) = power {
                    switch(p, wide - 54.0, y + h / 2.0, *on, lit(a));
                }
            }
            Body::Slider { app, glyph, mute, volume, level, muted } => {
                let m = y + h / 2.0;
                if lit(mute) {
                    p.rounded(13.0, m - 15.0, 30.0, 30.0, 8.0, FAINT);
                }
                match app.as_ref().map(|(key, _)| icons.get(key)) {
                    Some(Some((_, Some(i)))) if !muted => p.image(i, 18.0, m - 10.0, 20.0, 20.0),
                    _ => p.glyph(glyph, 13.0, m - 15.0, 30.0, 30.0, 16.0, if *muted { DIM } else { WHITE }),
                }
                if let Some((_, name)) = app {
                    p.text(name, 50.0, y, 96.0, h, 12.5, false, Align::Left, if *muted { DIM } else { WHITE });
                }
                let (x, w) = r.bar();
                p.bar(x, m - 2.5, w, 5.0, *level, if *muted { DIM } else { BLUE });
                let k = if lit(volume) { 1.5 } else { 0.0 } + if app.is_some() { 6.0 } else { 7.5 };
                p.rounded(x + w * level - k, m - k, 2.0 * k, 2.0 * k, k, WHITE);
            }
            Body::Label(t) => p.text(t, 18.0, y, wide - 36.0, h, 11.0, false, Align::Left, DIM),
            Body::Item(i) => {
                let on_pin = i.pin.as_ref().is_some_and(|(a, _)| lit(a));
                if on_pin || i.act.as_ref().is_some_and(lit) {
                    p.rounded(PAD, y + 1.0, wide - 2.0 * PAD, h - 2.0, 8.0, FAINT);
                }
                if i.current {
                    p.rounded(if i.inset { 27.0 } else { 11.0 }, y + h / 2.0 - 7.0, 3.0, 14.0, 1.5, BLUE);
                }
                let mut x = if i.inset { 38.0 } else { 22.0 };
                if let Some(Some((_, Some(px)))) = i.icon.as_ref().map(|k| icons.get(k)) {
                    p.image(px, 20.0, y + h / 2.0 - 10.0, 20.0, 20.0);
                }
                if i.icon.is_some() {
                    x = 50.0;
                }
                if !i.glyph.is_empty() {
                    p.glyph(i.ghost, 18.0, y, 24.0, h, 15.0, [1.0, 1.0, 1.0, 0.25]);
                    p.glyph(i.glyph, 18.0, y, 24.0, h, 15.0, WHITE);
                    x = 50.0;
                }
                if let Some(pair) = i.swatch {
                    // Con borde, para que se distinga sobre un cristal del mismo color.
                    let m = y + h / 2.0;
                    p.rounded(x - 1.0, m - 8.0, 28.0, 16.0, 8.0, [1.0, 1.0, 1.0, 0.5]);
                    for (k, [r, g, b]) in [pair.0, pair.1].into_iter().enumerate() {
                        p.rounded(x + 12.0 * k as f32, m - 7.0, 14.0, 14.0, 7.0, [r, g, b, 1.0]);
                    }
                    p.rounded(x + 7.0, m - 7.0, 7.0, 14.0, 0.0, [pair.0[0], pair.0[1], pair.0[2], 1.0]);
                    p.rounded(x + 13.0, m - 7.0, 6.0, 14.0, 0.0, [pair.1[0], pair.1[1], pair.1[2], 1.0]);
                    x += 38.0;
                }
                let mut right = wide - 20.0;
                if i.locked {
                    right -= 14.0;
                    p.glyph("\u{E72E}", right, y, 14.0, h, 11.0, DIM);
                    right -= 8.0;
                }
                if let Some((_, on)) = i.pin {
                    right -= 14.0;
                    let c = if on { BLUE } else if on_pin { WHITE } else { [1.0, 1.0, 1.0, 0.35] };
                    p.glyph(if on { "\u{E841}" } else { "\u{E718}" }, right - 3.0, y, 20.0, h, 12.0, c);
                    right -= 10.0;
                }
                // Con margen: en las palabras cortas el ancho medio se queda corto.
                let room = if i.detail.is_empty() { 0.0 } else { i.detail.chars().count() as f32 * 6.4 + 8.0 };
                let c = if i.failed { ROSE } else { DIM };
                p.text(&i.detail, right - room, y, room, h, 11.0, false, Align::Right, c);
                let c = if i.act.is_some() || i.current { WHITE } else { DIM };
                p.text(&i.text, x, y, right - room - 6.0 - x, h, 12.5, i.current, Align::Left, c);
            }
            Body::Switch { act, text, on, inset } => {
                if lit(act) {
                    p.rounded(PAD, y + 1.0, wide - 2.0 * PAD, h - 2.0, 8.0, FAINT);
                }
                p.text(text, if *inset { 38.0 } else { 22.0 }, y, 200.0, h, 12.5, false, Align::Left, WHITE);
                switch(p, wide - 54.0, y + h / 2.0, *on, false);
            }
            Body::Fold { act, text, value, open } => {
                if lit(act) {
                    p.rounded(PAD, y + 1.0, wide - 2.0 * PAD, h - 2.0, 8.0, FAINT);
                }
                p.text(text, 22.0, y, 200.0, h, 12.5, false, Align::Left, WHITE);
                p.text(value, wide - 166.0, y, 120.0, h, 12.0, false, Align::Right, DIM);
                p.glyph(if *open { "\u{E70E}" } else { "\u{E70D}" }, wide - 40.0, y, 20.0, h, 10.0, DIM);
            }
            Body::Line => p.rounded(18.0, y + 5.0, wide - 36.0, 1.0, 0.5, FAINT),
        }
        y += h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_fila_responde_donde_se_dibuja() {
        let item = |a| Body::Item(Item { act: Some(a), ..Default::default() });
        let slider = |app| Body::Slider { app, glyph: "", mute: Act::Mute, volume: Act::Volume, level: 0.5, muted: false };
        let rows = [
            Body::Title { text: "".into(), value: "".into(), power: Some((Act::BtPower, true)) },
            slider(None),
            Body::Line,
            item(Act::Bt(1)),
            item(Act::Bt(2)),
        ];
        assert_eq!(height(&rows), 163.0);
        assert_eq!(hit(&rows, W, 290.0, 20.0), Some(Act::BtPower));
        assert_eq!(hit(&rows, W, 60.0, 20.0), None);
        assert_eq!(hit(&rows, W, 28.0, 60.0), Some(Act::Mute));
        assert_eq!(hit(&rows, W, 172.0, 60.0), Some(Act::Volume));
        assert_eq!(hit(&rows, W, 100.0, 92.0 + 1.0), Some(Act::Bt(1)));
        assert_eq!(hit(&rows, W, 100.0, 124.0), Some(Act::Bt(2)));
        assert_eq!(hit(&rows, W, 100.0, 156.0), None);
        assert_eq!(hit(&rows, W, 3.0, 100.0), None);
        let pinned = [Body::Item(Item { act: Some(Act::Bt(1)), pin: Some((Act::Bt(2), true)), ..Default::default() })];
        assert_eq!(hit(&pinned, W, 100.0, 20.0), Some(Act::Bt(1)));
        assert_eq!(hit(&pinned, W, 285.0, 20.0), Some(Act::Bt(2)));
        assert_eq!(level(&rows, &Act::Volume, 172.0), Some(0.5));
        assert_eq!(level(&rows, &Act::Volume, -50.0), Some(0.0));
        assert_eq!(level(&[slider(Some(("".into(), "".into())))], &Act::Volume, 900.0), Some(1.0));
    }
}
