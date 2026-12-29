//! Contenido de los paneles y lo que hace cada fila.
use super::*;

impl App {
    /// Contenido de un panel; vacío en los que se dibujan aparte.
    pub(super) fn rows(&mut self, kind: PopKind) -> Vec<Body> {
        match kind {
            PopKind::Volume => self.volume_rows(),
            PopKind::Bluetooth => self.bluetooth_rows(),
            PopKind::Wifi => self.wifi_rows(),
            PopKind::Prefs => self.prefs_rows(),
            PopKind::Sessions => self.session_rows(),
            _ => vec![],
        }
    }

    pub(super) fn volume_rows(&mut self) -> Vec<Body> {
        let v = self.vol;
        let value = match v {
            _ if !v.present => t!("no_output").into(),
            _ if v.muted => t!("muted_short").into(),
            _ => percent(v.level as f64 * 100.0),
        };
        let mut r = vec![
            Body::Title { text: t!("volume").into(), value, power: None },
            Body::Slider {
                app: None, glyph: volume_glyph(&v), mute: Act::Mute, volume: Act::Volume,
                level: if v.present { v.level } else { 0.0 }, muted: v.muted,
            },
            Body::Line,
            Body::Label(t!("sound_output").into()),
        ];
        r.extend(system::outputs().into_iter().map(|o| {
            Body::Item(Row { act: Some(Act::Output(o.id)), text: o.name, current: o.current, ..Default::default() })
        }));
        r.push(Body::Line);
        r.push(Body::Fold { act: Act::Fold(MIXER), text: t!(MIXER).into(), value: String::new(), open: self.fold == Some(MIXER) });
        if self.fold != Some(MIXER) {
            return r;
        }
        let mut apps = system::apps();
        for a in &apps {
            self.know_app(&a.key);
        }
        let name = |k: &str| self.icons.get(k).map_or(String::new(), |i| i.0.clone());
        apps.sort_by_key(|a| (a.key == system::SYSTEM_SOUNDS, name(&a.key).to_lowercase()));
        r.extend(apps.into_iter().map(|a| Body::Slider {
            app: Some((a.key.clone(), name(&a.key))),
            glyph: if a.muted { "\u{E74F}" } else { "\u{E767}" },
            mute: Act::AppMute(a.key.clone()),
            volume: Act::AppVolume(a.key),
            level: a.level,
            muted: a.muted,
        }));
        r
    }

    pub(super) fn bluetooth_rows(&self) -> Vec<Body> {
        let b = &self.bt;
        let mut r = vec![Body::Title { text: "Bluetooth".into(), value: String::new(), power: Some((Act::BtPower, b.on)) }];
        for d in &b.devices {
            let detail = match b.busy {
                Some((a, on)) if a == d.address => if on { t!("connecting") } else { t!("disconnecting") },
                _ if b.failed == Some(d.address) => t!("no_answer"),
                _ if d.connected => t!("connected"),
                _ => "",
            };
            r.push(Body::Item(Row {
                act: Some(Act::Bt(d.address)), text: d.name.clone(), detail: detail.into(), current: d.connected,
                failed: b.failed == Some(d.address), glyph: "\u{E7F6}", ..Default::default()
            }));
        }
        if b.devices.is_empty() {
            let t = if b.on { t!("no_devices") } else { t!("off") };
            r.push(Body::Item(Row { text: t.into(), ..Default::default() }));
        }
        r.push(Body::Line);
        r.push(Body::Item(Row { act: Some(Act::BtMore), text: t!("add_device").into(), ..Default::default() }));
        r
    }

    pub(super) fn wifi_rows(&self) -> Vec<Body> {
        let w = &self.wifi;
        let note = |t: &str| Body::Item(Row { text: t.into(), ..Default::default() });
        let link = |a, t: &str| Body::Item(Row { act: Some(a), text: t.into(), ..Default::default() });
        let mut r = vec![match w.present {
            true => Body::Title { text: "Wi-Fi".into(), value: String::new(), power: Some((Act::WifiPower, w.on)) },
            false => Body::Title { text: t!("network").into(), value: String::new(), power: None },
        }];
        if let Net::Wired(n) = &self.net {
            r.push(Body::Item(Row {
                text: n.clone(), detail: t!("by_cable").into(), current: true, glyph: "\u{E839}", ..Default::default()
            }));
        }
        for n in w.networks.iter().take(7) {
            let failed = w.failed.as_ref() == Some(&n.name);
            let detail = match () {
                _ if w.busy.as_ref() == Some(&n.name) => t!("connecting"),
                _ if failed => t!("cant_connect"),
                _ if !n.connected && !n.profile.is_empty() => t!("saved"),
                _ => "",
            };
            r.push(Body::Item(Row {
                act: (!n.connected).then(|| Act::Wifi(n.name.clone())), text: n.name.clone(), detail: detail.into(),
                current: n.connected, failed, glyph: wifi_glyph(n.bars), ghost: "\u{E701}", locked: n.secure, ..Default::default()
            }));
        }
        match () {
            _ if !w.present => r.extend((self.net == Net::None).then(|| note(t!("offline")))),
            _ if !w.on => r.push(note(t!("off"))),
            _ if w.denied => {
                r.push(note(t!("location_needed")));
                r.push(link(Act::WifiAllow, t!("allow")));
            }
            _ if w.networks.is_empty() => r.push(note(t!("searching"))),
            _ => {}
        }
        r.push(Body::Line);
        r.push(if w.present && w.on { link(Act::WifiMore, t!("more_networks")) } else { link(Act::NetMore, t!("network_settings")) });
        r
    }

    pub(super) fn panel_click(&mut self, x: i32, y: i32) -> Result<bool> {
        if self.sliding() {
            if let Some(p) = &mut self.pop {
                p.sliding = None;
            }
            return Ok(true);
        }
        let leave = |a: &mut Self, target: &str| {
            a.close_popup();
            wl::open(target);
        };
        match self.popup_hit(x, y) {
            Some(Act::Session(id)) => {
                self.close_popup();
                if let Some(s) = self.claude.sessions.iter().find(|s| s.id == id) {
                    self.open_session(s);
                }
            }
            Some(Act::PinSession(id)) => {
                let list = &mut self.cfg.pinned_sessions;
                match list.iter().position(|p| *p == id) {
                    Some(i) => drop(list.remove(i)),
                    None => list.push(id),
                }
                self.cfg.save();
                self.share_pins();
                self.draw_popup()?;
            }
            Some(Act::NewSession) => {
                self.close_popup();
                claude::start();
            }
            Some(Act::Mute) => self.set_volume(system::toggle_mute())?,
            Some(Act::Output(id)) => {
                if !system::set_output(&id) {
                    leave(self, "ms-settings:sound");
                }
                self.set_volume(system::volume())?;
            }
            Some(Act::Fold(f)) => {
                self.fold = if self.fold == Some(f) { None } else { Some(f) };
                self.draw_popup()?;
            }
            Some(Act::Pick(i)) if self.pop.as_ref().is_some_and(|p| p.kind == PopKind::Windows) => self.pick_window(i),
            Some(Act::Pick(c)) => {
                let pick = self.pop.as_mut().and_then(|p| p.pick.take());
                self.close_popup();
                if let Some(f) = pick {
                    f(self, c)?;
                }
            }
            Some(Act::Size(s)) => {
                self.cfg.size = s as f32 / 100.0;
                self.restyle(SIZE)?;
            }
            Some(Act::Theme(t)) => {
                self.cfg.theme = t.into();
                self.restyle(THEME)?;
            }
            Some(Act::Level(i)) => {
                self.cfg.tint = glass::LEVELS[i].1;
                self.restyle(GLASS)?;
            }
            Some(Act::Language(l)) => {
                self.cfg.language = l.into();
                crate::idiomas::set(l);
                self.icons.remove(system::SYSTEM_SOUNDS);
                self.restyle(LANGUAGE)?;
            }
            Some(Act::StartIcon(i)) => {
                self.cfg.start_icon = i.into();
                self.cfg.save();
                self.sync_items()?;
                self.draw_popup()?;
            }
            Some(Act::Widget(w)) => {
                self.toggle_widget(w)?;
                self.draw_popup()?;
            }
            Some(Act::Autostart) => {
                crate::set_autostart(!crate::autostart());
                self.draw_popup()?;
            }
            Some(Act::Update) => update::advance(&self.shared, self.input.0 as isize),
            Some(Act::EditConfig) => {
                self.close_popup();
                self.cfg.save();
                let _ = std::process::Command::new("notepad.exe").arg(crate::config::data_dir().join("config.json")).spawn();
            }
            Some(Act::Quit) => return Ok(false),
            Some(Act::AppMute(k)) => {
                if let Some(a) = system::apps().into_iter().find(|a| a.key == k) {
                    system::set_app(&k, None, !a.muted);
                }
                self.draw_popup()?;
            }
            Some(Act::BtPower) => drop(self.radio.send(bluetooth::Command::Power(!self.bt.on))),
            Some(Act::Bt(a)) => {
                let on = self.bt.devices.iter().any(|d| d.address == a && d.connected);
                self.connect(a, !on);
            }
            Some(Act::BtMore) => leave(self, "ms-settings:bluetooth"),
            Some(Act::WifiPower) => drop(self.wlan.send(wifi::Command::Power(!self.wifi.on))),
            Some(Act::Wifi(name)) => {
                let saved = self.wifi.networks.iter().any(|n| n.name == name && !n.profile.is_empty());
                if saved && self.wifi.busy.is_none() {
                    let _ = self.wlan.send(wifi::Command::Connect(name));
                } else if !saved {
                    // La contraseña se escribe en Windows.
                    leave(self, "ms-availablenetworks:");
                }
            }
            Some(Act::WifiMore) => leave(self, "ms-availablenetworks:"),
            Some(Act::WifiAllow) => leave(self, "ms-settings:privacy-location"),
            Some(Act::NetMore) => leave(self, "ms-settings:network"),
            _ => {}
        }
        Ok(true)
    }

    pub(super) fn session_rows(&self) -> Vec<Body> {
        let mut list: Vec<&Session> = self.claude.sessions.iter().collect();
        let pinned = |s: &Session| self.cfg.pinned_sessions.contains(&s.id);
        list.sort_by_key(|s| !pinned(s));
        let mut r = vec![Body::Title { text: t!("sessions").into(), value: String::new(), power: None }];
        if list.is_empty() {
            r.push(Body::Item(Row { text: t!("no_sessions").into(), ..Default::default() }));
        }
        r.extend(list.into_iter().map(|s| Body::Item(Row {
            act: Some(Act::Session(s.id.clone())), text: s.title.clone(), current: s.pid.is_some(),
            detail: if s.pid.is_some() { t!("session_open").into() } else { claude::ago(s.modified) },
            pin: Some((Act::PinSession(s.id.clone()), pinned(s))), ..Default::default()
        })));
        r.push(Body::Line);
        r.push(Body::Item(Row { act: Some(Act::NewSession), text: t!("new_session").into(), ..Default::default() }));
        r
    }

    pub(super) fn prefs_rows(&self) -> Vec<Body> {
        let fold = |t: &'static str, value: String| Body::Fold { act: Act::Fold(t), text: t!(t).into(), value, open: self.fold == Some(t) };
        let option = |act, text: String, current| Body::Item(Row { act: Some(act), text, current, inset: true, ..Default::default() });
        let size = (self.cfg.size * 100.0).round() as u32;
        let mut r = vec![
            Body::Title { text: "Liquid Dock".into(), value: env!("CARGO_PKG_VERSION").into(), power: None },
            fold(SIZE, percent(size as f64)),
        ];
        if self.fold == Some(SIZE) {
            r.extend(SIZES.map(|s| option(Act::Size(s), percent(s as f64), s == size)));
        }
        let theme = glass::theme(&self.cfg.theme);
        r.push(fold(THEME, t!(&format!("theme_{}", theme.id)).into()));
        if self.fold == Some(THEME) {
            r.extend(glass::THEMES.iter().map(|t| Body::Item(Row {
                act: Some(Act::Theme(t.id)), text: t!(&format!("theme_{}", t.id)).into(), current: t.id == theme.id, inset: true,
                swatch: Some((t.from, t.to)), ..Default::default()
            })));
        }
        let level = glass::level(self.cfg.tint);
        r.push(fold(GLASS, level.map_or(t!("custom").into(), |i| t!(&format!("glass_{}", glass::LEVELS[i].0)).into())));
        if self.fold == Some(GLASS) {
            r.extend(glass::LEVELS.iter().enumerate().map(|(i, l)| option(Act::Level(i), t!(&format!("glass_{}", l.0)).into(), level == Some(i))));
        }
        let icon = START_ICONS.iter().find(|i| **i == self.cfg.start_icon).map_or("", |i| t!(&format!("start_{i}")));
        r.push(fold(START_ICON, icon.into()));
        if self.fold == Some(START_ICON) {
            r.extend(START_ICONS.map(|id| option(Act::StartIcon(id), t!(&format!("start_{id}")).into(), id == self.cfg.start_icon)));
        }
        r.push(fold(WIDGET_LIST, String::new()));
        if self.fold == Some(WIDGET_LIST) {
            r.extend(WIDGETS.map(|(id, name)| (id, if name.is_empty() { t!("trash") } else { name })).map(|(id, name)| match self.has_app(id) {
                true => Body::Switch { act: Act::Widget(id), text: name.into(), on: self.shown(id), inset: true },
                false => {
                    let detail = if id == "bluetooth" { t!("no_adapter") } else { t!("not_installed") };
                    Body::Item(Row { text: name.into(), detail: detail.into(), inset: true, ..Default::default() })
                }
            }));
        }
        let languages = [(crate::idiomas::AUTO, t!("auto"))].into_iter().chain(crate::idiomas::all());
        let chosen = languages.clone().find(|l| l.0 == self.cfg.language).map_or(t!("auto"), |l| l.1);
        r.push(fold(LANGUAGE, chosen.into()));
        if self.fold == Some(LANGUAGE) {
            r.extend(languages.map(|(id, name)| option(Act::Language(id), name.into(), name == chosen)));
        }
        r.push(Body::Line);
        r.push(Body::Switch { act: Act::Autostart, text: t!("autostart").into(), on: crate::autostart(), inset: false });
        let (text, detail) = match &self.update {
            update::State::Found(r) => (t!("update_to", r.version), ""),
            s => (t!("update_search").into(), match s {
                update::State::Searching => t!("update_searching"),
                update::State::Latest => t!("update_latest"),
                update::State::Downloading => t!("update_downloading"),
                update::State::Installing => t!("update_installing"),
                update::State::Failed => t!("update_failed"),
                _ => "",
            }),
        };
        r.push(Body::Item(Row {
            act: Some(Act::Update), text, detail: detail.into(), failed: self.update == update::State::Failed,
            current: matches!(self.update, update::State::Found(_)), ..Default::default()
        }));
        for (act, text) in [(Act::EditConfig, t!("edit_config")), (Act::Quit, t!("quit"))] {
            r.push(Body::Item(Row { act: Some(act), text: text.into(), ..Default::default() }));
        }
        r
    }
}
