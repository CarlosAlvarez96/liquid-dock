//! Menús de cristal.
use super::*;

impl App {
    /// Menú de cristal sobre `anchor`. `pick` recibe el número de la fila pulsada (`Act::Pick`).
    pub(super) fn menu(&mut self, anchor: Kind, rows: Vec<Body>, pick: impl FnOnce(&mut App, u32) -> Result<()> + 'static) -> Result<()> {
        self.open_popup(PopKind::Menu, anchor, rows, Some(Box::new(pick)))
    }

    pub(super) fn menu_at(&self, k: &Kind) -> bool {
        self.pop.as_ref().is_some_and(|p| p.kind == PopKind::Menu && !p.closing && p.anchor == *k)
    }

    /// Las apps que no caben: una fila por ventana, o la app si no tiene ninguna.
    pub(super) fn more_menu(&mut self) -> Result<()> {
        let mut rows = vec![];
        let mut what: Vec<(String, Option<isize>)> = vec![];
        for k in self.extra.clone() {
            self.know_app(&k);
            let name = self.icons.get(&k).map_or(String::new(), |i| i.0.clone());
            let wins: Vec<&Win> = self.wins.iter().filter(|w| w.key.eq_ignore_ascii_case(&k)).collect();
            let mut add = |text: String, w: Option<isize>| {
                let act = Some(Act::Pick(what.len() as u32));
                rows.push(Body::Item(Row { act, text, icon: Some(k.clone()), ..Default::default() }));
                what.push((k.clone(), w));
            };
            match wins.as_slice() {
                [] => add(name, None),
                [w] => add(name, Some(w.hwnd)),
                many => many.iter().for_each(|w| add(w.title.clone(), Some(w.hwnd))),
            }
        }
        self.menu(Kind::More, rows, move |_, c| {
            match what.get(c as usize) {
                Some((_, Some(w))) => wl::activate(h(*w)),
                Some((k, None)) => wl::launch(k),
                None => {}
            }
            Ok(())
        })
    }

    /// Guarda el nombre y el icono de una app para dibujarlos en los paneles.
    pub(super) fn know_app(&mut self, key: &str) {
        self.icons.entry(key.to_string()).or_insert_with(|| match key {
            system::SYSTEM_SOUNDS => (t!("system_sounds").into(), None),
            k => (wl::app_name(k), wl::app_icon(k, 48)),
        });
    }

    pub(super) fn context_menu(&mut self, k: Option<Kind>) -> Result<()> {
        let Some(k) = k else { return Ok(()) };
        self.peek.done = true;
        if self.menu_at(&k) || (k == Kind::Prefs && self.pop.as_ref().is_some_and(|p| p.kind == PopKind::Prefs && !p.closing)) {
            self.close_popup();
            return Ok(());
        }
        let row = |id: u32, t: &str| Body::Item(Row { act: Some(Act::Pick(id)), text: t.into(), ..Default::default() });
        let remove = || row(9, t!("remove"));
        match k.clone() {
            Kind::App(key) => {
                let wins: Vec<isize> =
                    self.wins.iter().filter(|w| w.key.eq_ignore_ascii_case(&key)).map(|w| w.hwnd).collect();
                let mut rows = self.window_rows(&key);
                if !rows.is_empty() {
                    rows.push(Body::Line);
                }
                let pinned = self.cfg.is_pinned(&key);
                rows.push(row(1, if wins.is_empty() { t!("open") } else { t!("new_window") }));
                rows.push(row(2, if pinned { t!("unpin") } else { t!("pin") }));
                if !wins.is_empty() {
                    rows.push(row(3, if wins.len() > 1 { t!("close_all") } else { t!("close") }));
                }
                self.menu(k, rows, move |a, c| {
                    match c {
                        1 => a.start_app(&key),
                        2 => {
                            if pinned {
                                a.cfg.pins.retain(|p| !p.eq_ignore_ascii_case(&key));
                            } else {
                                a.cfg.pins.push(key);
                            }
                            a.cfg.save();
                            a.sync_items()?;
                        }
                        3 => wins.iter().for_each(|w| wl::close(h(*w))),
                        _ => {
                            if let Some(w) = wins.get(c as usize - 100) {
                                wl::activate(h(*w));
                            }
                        }
                    }
                    Ok(())
                })
            }
            Kind::More => self.more_menu(),
            Kind::Session => self.toggle_popup(PopKind::Sessions),
            Kind::Game(id) => {
                let rows = vec![row(1, t!("play")), row(2, t!("library")), row(3, &t!("open_app", "Steam")), Body::Line, remove()];
                self.menu(k, rows, move |a, c| {
                    match c {
                        1 => wl::open(&format!("steam://rungameid/{id}")),
                        2 => wl::open(&format!("steam://nav/games/details/{id}")),
                        3 => wl::open("steam://open/games"),
                        _ => a.toggle_widget("steam")?,
                    }
                    Ok(())
                })
            }
            Kind::Start => {
                self.close_popup();
                wl::chord(&[VK_LWIN, VK_X]);
                Ok(())
            }
            Kind::Spotify => {
                let mut rows = vec![];
                if let Some(t) = &self.playing {
                    rows.push(row(1, if t.playing { t!("pause") } else { t!("resume_play") }));
                    rows.push(row(2, t!("next")));
                    rows.push(Body::Line);
                }
                rows.push(row(3, &t!("open_app", "Spotify")));
                rows.push(remove());
                self.menu(k, rows, |a, c| {
                    match c {
                        1 => drop(a.commands.send(Command::Toggle)),
                        2 => drop(a.commands.send(Command::Next)),
                        3 => a.open_or_focus(Kind::Spotify, &crate::feeds::spotify()),
                        _ => a.toggle_widget("spotify")?,
                    }
                    Ok(())
                })
            }
            Kind::YouTube => {
                let rows = vec![row(1, &t!("open_app", "YouTube")), row(2, t!("subscriptions")), row(3, t!("watch_later")), Body::Line, remove()];
                self.menu(k, rows, |a, c| {
                    match c {
                        1 => a.click_youtube(),
                        2 => wl::open("https://www.youtube.com/feed/subscriptions"),
                        3 => wl::open("https://www.youtube.com/playlist?list=WL"),
                        _ => a.toggle_widget("youtube")?,
                    }
                    Ok(())
                })
            }
            Kind::Trash => {
                let mut rows = vec![row(1, t!("open_trash"))];
                if self.trash > 0 {
                    rows.push(row(2, t!("empty_trash")));
                }
                rows.extend([Body::Line, remove()]);
                self.menu(k, rows, |a, c| {
                    match c {
                        1 => wl::open(wl::TRASH),
                        2 => wl::empty_trash(),
                        _ => a.toggle_widget("papelera")?,
                    }
                    Ok(())
                })
            }
            Kind::WhatsApp => self.menu(k, vec![row(1, &t!("open_app", "WhatsApp")), remove()], |a, c| {
                match c {
                    1 => a.open_or_focus(Kind::WhatsApp, WHATSAPP),
                    _ => a.toggle_widget("whatsapp")?,
                }
                Ok(())
            }),
            Kind::Bluetooth => self.menu(k, vec![row(1, t!("bt_settings")), remove()], |a, c| {
                match c {
                    1 => wl::open("ms-settings:bluetooth"),
                    _ => a.toggle_widget("bluetooth")?,
                }
                Ok(())
            }),
            Kind::Vol => {
                let mute = if self.vol.muted { t!("unmute") } else { t!("mute") };
                self.menu(k, vec![row(1, mute), row(2, t!("sound_settings"))], |a, c| match c {
                    1 => a.set_volume(system::toggle_mute()),
                    _ => {
                        wl::open("ms-settings:sound");
                        Ok(())
                    }
                })
            }
            Kind::Net => self.settings_menu(k, t!("network_settings"), "ms-settings:network"),
            Kind::Clock => self.settings_menu(k, t!("date_settings"), "ms-settings:dateandtime"),
            Kind::Battery => self.settings_menu(k, t!("power_settings"), "ms-settings:powersleep"),
            Kind::Prefs => self.toggle_popup(PopKind::Prefs),
            _ => Ok(()),
        }
    }

    pub(super) fn settings_menu(&mut self, k: Kind, text: &str, target: &'static str) -> Result<()> {
        let row = Body::Item(Row { act: Some(Act::Pick(1)), text: text.into(), ..Default::default() });
        self.menu(k, vec![row], move |_, _| {
            wl::open(target);
            Ok(())
        })
    }

    /// Una fila por ventana de la app, con números desde 100.
    pub(super) fn window_rows(&self, key: &str) -> Vec<Body> {
        let wins = self.wins.iter().filter(|w| w.key.eq_ignore_ascii_case(key)).enumerate();
        wins.map(|(i, w)| {
            let act = Some(Act::Pick(100 + i as u32));
            Body::Item(Row { act, text: w.title.clone(), current: w.hwnd == self.active, ..Default::default() })
        })
        .collect()
    }

    pub(super) fn toggle_widget(&mut self, id: &str) -> Result<()> {
        // En unos se guarda que se han quitado; en los opcionales, que se han puesto.
        let list = if OPTIONAL.contains(&id) { &mut self.cfg.extras } else { &mut self.cfg.hidden };
        if list.iter().any(|w| w == id) {
            list.retain(|w| w != id);
        } else {
            list.push(id.into());
        }
        self.cfg.save();
        self.sync_items()
    }

    /// Guarda y rehace el dock con el aspecto nuevo, sin perder el apartado abierto.
    pub(super) fn restyle(&mut self, fold: &'static str) -> Result<()> {
        self.cfg.save();
        let (m, dpi) = monitor();
        self.relayout(m, dpi * self.cfg.size)?;
        self.toggle_popup(PopKind::Prefs)?;
        self.fold = Some(fold);
        self.draw_popup()
    }
}
