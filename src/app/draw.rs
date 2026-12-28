//! Dibujo de cada elemento del dock.
use super::*;

impl App {
    pub(super) fn draw_app_icon(&self, it: &Item, key: &str, badge: usize) -> Result<()> {
        let big = self.cfg.icon_size * self.cfg.zoom;
        let size = (big * self.scale).ceil() as i32;
        let odd = wl::is_path(key) && !key.to_lowercase().ends_with(".exe");
        let own = self.wins.iter().find(|w| odd && w.key.eq_ignore_ascii_case(key));
        let px = own.and_then(|w| wl::window_icon(wl::h(w.hwnd), size)).or_else(|| wl::ready_icon(key, size));
        self.gfx.paint(&it.face, big, big, self.scale, |p| {
            match &px {
                Some(i) => {
                    even_image(p, i, big)
                }
                None => {
                    p.rounded(big * 0.055, big * 0.055, big * 0.89, big * 0.89, big * 0.2, FAINT);
                    let l: String = wl::app_name(key).chars().take(1).collect();
                    p.text(&l.to_uppercase(), 0.0, 0.0, big, big, big * 0.5, true, Align::Center, WHITE);
                }
            }
            if badge > 0 {
                let d = big * 0.42;
                p.rounded(big - d, 0.0, d, d, d / 2.0, RED);
                let t = if badge > 9 { "9+".into() } else { badge.to_string() };
                p.text(&t, big - d, 0.0, d, d, d * 0.62, true, Align::Center, [1.0; 4]);
            }
        })
    }

    pub(super) fn draw_item(&self, it: &Item) -> Result<()> {
        let s = self.scale;
        let (w, hh) = (it.target, DOCK_H);
        if it.icon == 0.0 && it.kind != Kind::Sep {
            self.gfx.paint(&it.glow, w + 8.0, hh - 12.0, s, |p| {
                p.rounded(0.0, 0.0, w + 8.0, hh - 12.0, 12.0, [1.0, 1.0, 1.0, 0.13])
            })?;
        }
        match &it.kind {
            Kind::App(k) => self.draw_app_icon(it, k, 0),
            Kind::More => {
                let big = self.cfg.icon_size * self.cfg.zoom;
                self.gfx.paint(&it.face, big, big, s, |p| {
                    let m = big * 0.07;
                    p.rounded(m, m, big - 2.0 * m, big - 2.0 * m, big * 0.22, [1.0, 1.0, 1.0, 0.17]);
                    p.text(&format!("+{}", it.sig), 0.0, 0.0, big, big, big * 0.36, true, Align::Center, WHITE);
                })
            }
            Kind::Game(id) => {
                let g = self.games.iter().find(|g| g.id == *id);
                let (gw, gh) = (GAME_W * self.cfg.zoom, GAME_H * self.cfg.zoom);
                self.gfx.paint(&it.face, gw, gh, s, |p| {
                    p.rounded(0.0, 0.0, gw, gh, 7.0 * self.cfg.zoom, FAINT);
                    match g.and_then(|g| g.art.as_ref()) {
                        Some(a) => p.image_rounded(&a.0, 0.0, 0.0, gw, gh, 6.0 * self.cfg.zoom),
                        None => {
                            let n: String = g.map(|g| g.name.chars().take(1).collect()).unwrap_or_default();
                            p.text(&n, 0.0, 0.0, gw, gh, gw * 0.6, true, Align::Center, WHITE);
                        }
                    }
                })
            }
            Kind::Spotify if it.icon > 0.0 => self.draw_app_icon(it, &crate::feeds::spotify(), 0),
            Kind::Trash => {
                let big = self.cfg.icon_size * self.cfg.zoom;
                let px = wl::trash_icon(self.trash > 0, (big * s).ceil() as i32);
                self.gfx.paint(&it.face, big, big, s, |p| match &px {
                    Some(i) => even_image(p, i, big),
                    None => p.glyph("\u{E74D}", 0.0, 0.0, big, big, big * 0.7, WHITE),
                })
            }
            Kind::YouTube => {
                let big = self.cfg.icon_size * self.cfg.zoom;
                self.gfx.paint(&it.face, big, big, s, |p| {
                    p.rounded(0.0, big * 0.14, big, big * 0.72, big * 0.2, TUBE);
                    p.play(big * 0.5, big * 0.5, big * 0.27, [1.0; 4]);
                })
            }
            Kind::Spotify => {
                let Some(t) = &self.playing else { return Ok(()) };
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    match &t.art {
                        Some(a) => p.image_rounded(&a.0, 2.0, 12.0, 42.0, 42.0, 8.0),
                        None => {
                            p.rounded(2.0, 12.0, 42.0, 42.0, 8.0, GREEN);
                            p.play(23.0, 33.0, 15.0, [1.0; 4]);
                        }
                    }
                    let tw = w - 52.0 - 58.0;
                    p.text(&t.title, 52.0, 10.0, tw, 19.0, 12.5, true, Align::Left, WHITE);
                    p.text(&t.artist, 52.0, 27.0, tw, 17.0, 11.5, false, Align::Left, DIM);
                    p.bar(52.0, 49.0, tw, 3.5, t.progress(), GREEN);
                    p.glyph(if t.playing { "\u{E769}" } else { "\u{E768}" }, w - 54.0, 0.0, 26.0, hh, 16.0, WHITE);
                    p.glyph("\u{E893}", w - 27.0, 0.0, 26.0, hh, 14.0, WHITE);
                })
            }
            Kind::WhatsApp if it.icon > 0.0 => self.draw_app_icon(it, WHATSAPP, self.messages.len()),
            Kind::WhatsApp => {
                let n = self.messages.len();
                let icon = wl::app_icon(WHATSAPP, (36.0 * s).ceil() as i32);
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    if let Some(i) = &icon {
                        p.image(i, 2.0, 15.0, 36.0, 36.0);
                    }
                    if n == 0 {
                        return;
                    }
                    let at = self.slide.floor();
                    for k in 0..2 {
                        let m = &self.messages[(at as i64 + k).rem_euclid(n as i64) as usize];
                        let y = (at + k as f32 - self.slide) * hh;
                        if y >= hh {
                            break;
                        }
                        p.text(&m.from, 46.0, y + 14.0, w - 78.0, 20.0, 12.5, true, Align::Left, WHITE);
                        let t = if self.reading { m.text.clone() } else { t!("new_message", claude::ago(m.at)) };
                        p.text(&t, 46.0, y + 33.0, w - 50.0, 18.0, 11.5, false, Align::Left, DIM);
                    }
                    if n > 1 {
                        let i = (self.slide_to as i64).rem_euclid(n as i64) + 1;
                        p.text(&format!("{i}/{n}"), w - 34.0, 14.0, 30.0, 20.0, 10.5, false, Align::Right, DIM);
                    }
                })
            }
            Kind::Start => {
                let big = self.cfg.icon_size * self.cfg.zoom;
                self.gfx.paint(&it.face, big, big, s, |p| match self.cfg.start_icon.as_str() {
                    // Los cuatro paneles sobre una loseta translúcida.
                    "loseta" => {
                        let m = big * 0.06;
                        p.rounded(m, m, big - 2.0 * m, big - 2.0 * m, big * 0.21, [1.0, 1.0, 1.0, 0.17]);
                        panes(p, big, 0.17, 0.05, 0.04, [WHITE; 4]);
                    }
                    // Cuadrícula de puntos, tipo lanzador.
                    "puntos" => {
                        let (d, g) = (big * 0.17, big * 0.09);
                        let o = (big - 3.0 * d - 2.0 * g) / 2.0;
                        for i in 0..9 {
                            let (x, y) = ((i % 3) as f32, (i / 3) as f32);
                            p.rounded(o + x * (d + g), o + y * (d + g), d, d, d / 2.0, WHITE);
                        }
                    }
                    // Azul, sin fondo, como en la barra de Windows 11.
                    _ => panes(
                        p, big, 0.378, 0.047, 0.047,
                        [[0.45, 0.85, 1.0, 1.0], [0.27, 0.74, 0.98, 1.0], [0.25, 0.71, 0.97, 1.0], [0.05, 0.53, 0.88, 1.0]],
                    ),
                })
            }
            Kind::Sep => self.gfx.paint(&it.face, 1.0, hh, s, |p| {
                p.rounded(0.0, 15.0, 1.0, hh - 30.0, 0.5, [1.0, 1.0, 1.0, 0.24])
            }),
            Kind::Session => {
                let l = self.live_session();
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    p.mascot(21.0, hh / 2.0, 36.0, s);
                    if w <= SESSION_W {
                        if let Some(c) = l.map(|l| if l.busy { AMBER } else { GREEN }) {
                            p.rounded(17.0, 55.0, 8.0, 4.0, 2.0, c);
                        }
                        return;
                    }
                    let Some(l) = l else { return };
                    p.text(&l.title, 47.0, 14.0, w - 49.0, 20.0, 12.5, true, Align::Left, WHITE);
                    let (c, t) = match (l.pid, l.busy) {
                        (Some(_), true) => (AMBER, t!("working").to_string()),
                        (Some(_), false) => (GREEN, t!("waiting").to_string()),
                        _ => ([1.0, 1.0, 1.0, 0.4], claude::ago(l.modified)),
                    };
                    p.rounded(47.0, 40.0, 6.0, 6.0, 3.0, c);
                    p.text(&t, 58.0, 33.0, w - 60.0, 20.0, 11.5, false, Align::Left, DIM);
                })
            }
            Kind::Usage => {
                let c = &self.claude;
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    let t = t!("today_value", claude::human(c.today.fresh()));
                    let k = t!("week_value", claude::human(c.week.fresh()));
                    if w <= USAGE_W {
                        let pc = |l: Option<Limit>| l.map(|l| (percent(l.percent), limit_color(l.percent)));
                        let human = |n| (claude::human(n), WHITE);
                        let none = c.five_hour.is_none() && c.seven_day.is_none();
                        let rows = if none {
                            [(t!("today"), human(c.today.fresh())), (t!("days_7"), human(c.week.fresh()))]
                        } else {
                            [(t!("hours_5"), pc(c.five_hour).unwrap_or(("–".into(), DIM))), (t!("days_7"), pc(c.seven_day).unwrap_or(("–".into(), DIM)))]
                        };
                        for (y, (n, (t, k))) in [15.0, 33.0].into_iter().zip(rows) {
                            p.text(n, 4.0, y, 28.0, 18.0, 11.0, false, Align::Left, DIM);
                            p.text(&t, 28.0, y, w - 32.0, 18.0, 12.0, true, Align::Right, k);
                        }
                        return;
                    }
                    if c.five_hour.is_none() && c.seven_day.is_none() {
                        p.text(t!("claude_tokens"), 4.0, 13.0, w - 8.0, 18.0, 11.0, false, Align::Left, DIM);
                        p.text(&t, 4.0, 32.0, 80.0, 20.0, 12.5, true, Align::Left, WHITE);
                        p.text(&k, 78.0, 32.0, w - 82.0, 20.0, 12.5, true, Align::Right, WHITE);
                        return;
                    }
                    p.text(&t, 4.0, 8.0, 80.0, 17.0, 11.5, true, Align::Left, WHITE);
                    p.text(&k, 78.0, 8.0, w - 82.0, 17.0, 11.5, false, Align::Right, DIM);
                    for (y, n, l) in [(25.0, t!("hours_5"), c.five_hour), (41.0, t!("days_7"), c.seven_day)] {
                        p.text(n, 4.0, y, 24.0, 16.0, 10.5, false, Align::Left, DIM);
                        let f = l.map_or(0.0, |l| l.percent);
                        p.bar(29.0, y + 5.5, w - 72.0, 5.0, f as f32 / 100.0, limit_color(f));
                        let t = l.map_or("–".into(), |l| percent(l.percent));
                        p.text(&t, w - 40.0, y, 36.0, 16.0, 10.5, true, Align::Right, WHITE);
                    }
                })
            }
            Kind::Tray => {
                let open = it.sig == "true";
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    p.glyph(if open { "\u{E70D}" } else { "\u{E70E}" }, 0.0, 0.0, w, hh, 13.0, WHITE)
                })
            }
            Kind::Net => {
                let (g, ghost) = match &self.net {
                    Net::None => ("\u{F384}", false),
                    Net::Wired(_) => ("\u{E839}", false),
                    Net::Wifi(_, b) => (wifi_glyph(*b), true),
                };
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    if ghost {
                        p.glyph("\u{E701}", 0.0, 0.0, w, hh, 18.0, [1.0, 1.0, 1.0, 0.25]);
                    }
                    p.glyph(g, 0.0, 0.0, w, hh, 18.0, WHITE)
                })
            }
            Kind::Bluetooth => {
                let b = &self.bt;
                let on = b.devices.iter().any(|d| d.connected);
                let c = match b.failed {
                    Some(_) => RED,
                    _ if on || b.busy.is_some() => WHITE,
                    _ if b.on => [1.0, 1.0, 1.0, 0.6],
                    _ => [1.0, 1.0, 1.0, 0.25],
                };
                let phase = b.busy.map(|_| Local::now().timestamp_millis() / 250 % 3);
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    p.glyph("\u{E702}", 0.0, 0.0, w, hh, 18.0, c);
                    let y = hh / 2.0 + 14.0;
                    if let Some(n) = phase {
                        for i in 0..3 {
                            let a = if i == n { 1.0 } else { 0.35 };
                            p.rounded(w / 2.0 - 7.5 + 6.0 * i as f32, y, 3.0, 3.0, 1.5, [BLUE[0], BLUE[1], BLUE[2], a]);
                        }
                    } else if on {
                        p.rounded(w / 2.0 - 4.0, y, 8.0, 3.0, 1.5, BLUE);
                    }
                })
            }
            Kind::Vol => {
                let v = self.vol;
                self.gfx.paint(&it.face, w, hh, s, |p| p.glyph(volume_glyph(&v), 0.0, 0.0, w, hh, 18.0, WHITE))
            }
            Kind::Battery => {
                let Some(b) = self.battery else { return Ok(()) };
                let level = (b.percent as u32 + 5) / 10;
                let code = match (b.charging, level) {
                    (false, 10) => 0xE83F,
                    (false, l) => 0xE850 + l,
                    (true, 10) => 0xEA93,
                    (true, 9) => 0xE83E,
                    (true, l) => 0xE85A + l,
                };
                let g = char::from_u32(code).unwrap_or_default().to_string();
                let c = if !b.charging && b.percent <= 15 { RED } else { WHITE };
                self.gfx.paint(&it.face, w, hh, s, |p| p.glyph(&g, 0.0, 0.0, w, hh, 19.0, c))
            }
            Kind::Prefs => {
                self.gfx.paint(&it.face, w, hh, s, |p| p.gear(w / 2.0, hh / 2.0, [1.0, 1.0, 1.0, 0.8]))
            }
            Kind::Clock => {
                let n = Local::now();
                let day = t!("days").split(' ').nth(n.weekday().num_days_from_monday() as usize).unwrap_or("");
                let month = t!("months").split(' ').nth(n.month0() as usize).unwrap_or("");
                self.gfx.paint(&it.face, w, hh, s, |p| {
                    p.text(&n.format("%H:%M").to_string(), 0.0, 13.0, w, 22.0, 15.0, true, Align::Center, WHITE);
                    p.text(&t!("date", day, n.day(), month), 0.0, 33.0, w, 18.0, 11.5, false, Align::Center, DIM);
                })
            }
        }
    }
}
