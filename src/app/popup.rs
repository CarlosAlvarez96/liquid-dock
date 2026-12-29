//! Paneles: abrir, cerrar, dibujar y animar.
use super::*;

impl App {
    pub(super) fn toggle_popup(&mut self, kind: PopKind) -> Result<()> {
        if self.pop.as_ref().is_some_and(|p| p.kind == kind && !p.closing) {
            self.close_popup();
            return Ok(());
        }
        let anchor = match kind {
            PopKind::Tray => Kind::Tray,
            PopKind::Usage => Kind::Usage,
            PopKind::Volume => Kind::Vol,
            PopKind::Bluetooth => Kind::Bluetooth,
            PopKind::Wifi => Kind::Net,
            PopKind::Sessions => Kind::Session,
            _ => Kind::Prefs,
        };
        self.fold = None;
        self.open_popup(kind, anchor, vec![], None)
    }

    pub(super) fn open_popup(&mut self, kind: PopKind, anchor: Kind, rows: Vec<Body>, pick: Option<Pick>) -> Result<()> {
        wl::close_panel();
        self.drop_popup();
        let glass = Glass::new(&self.gfx, &self.gfx.root, 18.0 * self.panel_scale(), self.panel_scale(), glass::theme(&self.cfg.theme), (self.cfg.tint + glass::LIFT).min(1.0))?;
        glass.visual.SetOpacity(0.0)?;
        let face = self.gfx.sprite(&glass.visual)?;
        let clip = self.gfx.compositor.CreateInsetClip()?;
        face.SetClip(&clip)?;
        if kind == PopKind::Wifi {
            let _ = self.wlan.send(wifi::Command::Watch(true));
        }
        self.pop = Some(Popup {
            kind, glass, face, anchor, at: (0.0, 0.0), _watch: crate::ClickWatch::start(), pick, scroll: 0.0, size: (0.0, 0.0), icons: vec![], rows, sliding: None, cards: vec![], grid: (1, 1.0), tall: 0.0, clip, hot: None, show: 0.0, closing: false, down: false,
        });
        self.raise();
        self.draw_popup()?;
        self.sync_items()
    }

    pub(super) fn close_popup(&mut self) {
        if let Some(p) = &mut self.pop {
            if p.kind == PopKind::Wifi && !p.closing {
                let _ = self.wlan.send(wifi::Command::Watch(false));
            }
            p.closing = true;
            unsafe {
                let _ = ShowWindow(self.pop_input, SW_HIDE);
            }
            self.wake();
            let _ = self.sync_items();
        }
    }

    pub(super) fn drop_popup(&mut self) {
        if let Some(p) = self.pop.take() {
            if p.kind == PopKind::Wifi && !p.closing {
                let _ = self.wlan.send(wifi::Command::Watch(false));
            }
            let _ = self.gfx.root.Children().and_then(|c| c.Remove(&p.glass.visual));
            unsafe {
                let _ = ShowWindow(self.pop_input, SW_HIDE);
            }
        }
    }

    pub(super) fn draw_popup(&mut self) -> Result<()> {
        let s = self.panel_scale();
        let Some(kind) = self.pop.as_ref().map(|p| p.kind) else { return Ok(()) };
        if kind == PopKind::Windows {
            self.draw_preview()?;
            self.wake();
            return Ok(());
        }
        let rows = self.rows(kind);
        let room = self.room_above();
        let Some(p) = &mut self.pop else { return Ok(()) };
        match kind {
            PopKind::Windows => {}
            PopKind::Tray => {
                p.icons = tray::icons();
                let n = p.icons.len();
                let cols = n.clamp(1, 6);
                let rows = n.div_ceil(6).max(1);
                p.size = if n == 0 { (210.0, 56.0) } else { (cols as f32 * 42.0 + 16.0, rows as f32 * 42.0 + 16.0) };
                let (icons, hot, size) = (&p.icons, &p.hot, p.size);
                self.gfx.paint(&p.face, size.0, size.1, s, |d| {
                    if icons.is_empty() {
                        d.text(t!("no_hidden_icons"), 0.0, 0.0, size.0, size.1, 12.5, false, Align::Center, DIM);
                    }
                    for (i, t) in icons.iter().enumerate() {
                        let (x, y) = (8.0 + (i % 6) as f32 * 42.0, 8.0 + (i / 6) as f32 * 42.0);
                        if *hot == Some(Act::Tray(i)) {
                            d.rounded(x + 1.0, y + 1.0, 40.0, 40.0, 10.0, FAINT);
                        }
                        if let Some(px) = &t.pixels {
                            d.image(px, x + 11.0, y + 11.0, 20.0, 20.0);
                        }
                    }
                })?;
            }
            PopKind::Menu => {
                // Ancho según el texto más largo.
                let wide = p.rows.iter().map(|r| match r {
                    Body::Item(i) => {
                        let extra = if i.icon.is_some() { 28.0 } else { 0.0 } + if i.detail.is_empty() { 0.0 } else { 74.0 };
                        self.gfx.text_width(&i.text, 12.5, i.current) + 52.0 + extra
                    }
                    _ => 0.0,
                });
                p.size = (wide.fold(170.0, f32::max).min(panel::W).ceil(), panel::height(&p.rows));
                let (rows, hot, icons, wide) = (&p.rows, p.hot.as_ref(), &self.icons, p.size.0);
                self.gfx.paint(&p.face, p.size.0, p.size.1, s, |d| panel::draw(d, rows, wide, hot, icons))?;
            }
            PopKind::Volume | PopKind::Bluetooth | PopKind::Wifi | PopKind::Prefs | PopKind::Sessions => {
                p.rows = rows;
                p.size = (panel::W, panel::height(&p.rows));
                let (rows, hot, icons) = (&p.rows, p.hot.as_ref(), &self.icons);
                self.gfx.paint(&p.face, p.size.0, p.size.1, s, |d| panel::draw(d, rows, panel::W, hot, icons))?;
            }
            PopKind::Usage => {
                p.size = (330.0, 268.0);
                let c = &self.claude;
                self.gfx.paint(&p.face, 330.0, 268.0, s, |d| {
                    d.text(t!("usage_title"), 18.0, 12.0, 294.0, 24.0, 14.0, true, Align::Left, WHITE);
                    let mut y = 42.0;
                    for (n, l) in [(t!("limit_5h"), c.five_hour), (t!("limit_week"), c.seven_day)] {
                        d.text(n, 18.0, y, 150.0, 18.0, 12.0, false, Align::Left, WHITE);
                        let t = l.as_ref().map_or(t!("no_data").into(), |l| percent(l.percent));
                        d.text(&t, 212.0, y, 100.0, 18.0, 12.0, true, Align::Right, WHITE);
                        let f = l.map_or(0.0, |l| l.percent);
                        d.bar(18.0, y + 20.0, 294.0, 6.0, f as f32 / 100.0, limit_color(f));
                        let t = l.as_ref().map_or(t!("updates_hint").into(), resets);
                        d.text(&t, 18.0, y + 28.0, 294.0, 16.0, 10.5, false, Align::Left, DIM);
                        y += 52.0;
                    }
                    d.rounded(18.0, 152.0, 294.0, 1.0, 0.5, FAINT);
                    d.text(t!("tokens"), 18.0, 158.0, 120.0, 18.0, 11.0, false, Align::Left, DIM);
                    d.text(t!("today"), 150.0, 158.0, 76.0, 18.0, 11.0, false, Align::Right, DIM);
                    d.text(t!("week"), 236.0, 158.0, 76.0, 18.0, 11.0, false, Align::Right, DIM);
                    let rows = [
                        (t!("input"), c.today.input, c.week.input),
                        (t!("output"), c.today.output, c.week.output),
                        (t!("cache_write"), c.today.cache_write, c.week.cache_write),
                        (t!("cache_read"), c.today.cache_read, c.week.cache_read),
                    ];
                    let mut y = 177.0;
                    for (i, (n, a, b)) in rows.into_iter().enumerate() {
                        let k = if i == 3 { DIM } else { WHITE };
                        d.text(n, 18.0, y, 140.0, 19.0, 12.0, false, Align::Left, k);
                        d.text(&claude::human(a), 150.0, y, 76.0, 19.0, 12.0, true, Align::Right, k);
                        d.text(&claude::human(b), 236.0, y, 76.0, 19.0, 12.0, true, Align::Right, k);
                        y += 20.0;
                    }
                })?;
            }
        }
        p.scroll = p.scroll.clamp(0.0, (p.size.1 - room).max(0.0));
        self.wake();
        Ok(())
    }

    /// Alto disponible sobre el dock, en las unidades de los paneles.
    pub(super) fn room_above(&self) -> f32 {
        let hidden = (STAGE_H * self.base - (self.mon.bottom - self.mon.top) as f32).max(0.0);
        (self.dock_rect.1 - hidden) / self.panel_scale() - 24.0
    }

    pub(super) fn step_popup(&mut self, dt: f32) -> Result<bool> {
        let (s, room) = (self.panel_scale(), self.room_above());
        let Some(p) = &mut self.pop else { return Ok(false) };
        let busy = approach(&mut p.show, if p.closing { 0.0 } else { 1.0 }, dt, 20.0);
        if p.closing && !busy {
            self.drop_popup();
            return Ok(true);
        }
        if let Some(i) = self.items.iter().find(|i| i.kind == p.anchor) {
            p.at = (i.rect.0, i.rect.2);
        }
        let r = p.at;
        let goal = p.size.1.min(room);
        // Al abrirse sale entero; después, los cambios de alto se animan.
        let growing = if p.tall == 0.0 || p.closing {
            p.tall = if p.tall == 0.0 { goal } else { p.tall };
            false
        } else {
            let mut left = p.tall - goal;
            let moving = approach(&mut left, 0.0, dt, 22.0) && left.abs() > 0.3;
            p.tall = goal + if moving { left } else { 0.0 };
            moving
        };
        let busy = busy || growing;
        let top = (p.scroll * s).round();
        p.clip.SetTopInset(top)?;
        p.clip.SetBottomInset(((p.size.1 - p.tall) * s - top).max(0.0))?;
        p.face.SetOffset(Vector3 { X: 0.0, Y: -top, Z: 0.0 })?;
        let (w, hh) = ((p.size.0 * s).ceil(), (p.tall * s).ceil());
        let full = (self.mon.right - self.mon.left) as f32;
        let x = (r.0 + (r.1 - w) / 2.0).clamp(8.0, full - w - 8.0).round();
        let y = (self.dock_rect.1 - 10.0 * s - hh + (1.0 - p.show) * 12.0 * s).round();
        p.glass.place(x, y, w, hh)?;
        p.glass.visual.SetOpacity(p.show)?;
        preview::place(p, x, y, s);
        let closing = p.closing;
        if !closing {
            let r = self.to_screen(x, y, w, hh);
            tray::set_anchor(r);
            unsafe {
                let f = SWP_NOACTIVATE | SWP_SHOWWINDOW;
                let _ = SetWindowPos(self.pop_input, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, f);
            }
        }
        Ok(busy)
    }

    pub(super) fn popup_hit(&self, x: i32, y: i32) -> Option<Act> {
        let p = self.pop.as_ref().filter(|p| !p.closing)?;
        let s = self.panel_scale();
        match p.kind {
            PopKind::Tray => {}
            PopKind::Usage => return None,
            PopKind::Windows => return self.preview_hit(x as f32 / s, y as f32 / s),
            _ => return panel::hit(&p.rows, p.size.0, x as f32 / s, y as f32 / s + p.scroll),
        }
        let (x, y) = (x as f32 / s - 8.0, y as f32 / s - 8.0);
        if x < 0.0 || y < 0.0 || x >= 252.0 {
            return None;
        }
        let i = (y / 42.0) as usize * 6 + (x / 42.0) as usize;
        (i < p.icons.len()).then_some(Act::Tray(i))
    }
}
