//! Vista previa de las ventanas de una app que tiene varias. La imagen, siempre al día, la pone Windows.
use super::*;
use windows::Win32::Graphics::Dwm::*;

/// Lo que hay que quedarse sobre el icono para que salga.
const WAIT: Duration = Duration::from_millis(400);
/// Para pasar a otra app con la vista ya abierta, y para cerrarla al alejarse.
const NEXT: Duration = Duration::from_millis(120);
const LEAVE: Duration = Duration::from_millis(300);

const EDGE: f32 = 8.0;
const INSET: f32 = 8.0;
const TITLE: f32 = 28.0;
const SHOT: (f32, f32) = (184.0, 112.0);

/// Miniatura de una ventana; deja de verse al soltarla.
struct Thumb(isize);

impl Thumb {
    fn new(on: HWND, of: HWND) -> Option<Self> {
        unsafe { DwmRegisterThumbnail(on, of).ok().map(Self) }
    }

    fn size(&self) -> (f32, f32) {
        let s = unsafe { DwmQueryThumbnailSourceSize(self.0) }.unwrap_or_default();
        (s.cx.max(1) as f32, s.cy.max(1) as f32)
    }

    fn place(&self, r: RECT, opacity: f32) {
        let p = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
            rcDestination: r,
            opacity: (opacity * 255.0) as u8,
            fVisible: true.into(),
            ..Default::default()
        };
        unsafe {
            let _ = DwmUpdateThumbnailProperties(self.0, &p);
        }
    }
}

impl Drop for Thumb {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.0);
        }
    }
}

pub(super) struct Card {
    hwnd: isize,
    title: String,
    thumb: Option<Thumb>,
}

/// Sobre qué app con varias ventanas está el ratón, y qué se ha hecho ya.
#[derive(Default)]
pub(super) struct Peek {
    on: Option<Kind>,
    since: Option<Instant>,
    /// Ya salió, o se hizo clic: no vuelve a salir hasta que el ratón se vaya.
    pub(super) done: bool,
    /// Abierta con un clic: no se cierra al apartar el ratón.
    pub(super) pinned: bool,
    away: Option<Instant>,
}

/// Columnas y tamaño para que `n` ventanas quepan en ese hueco; nada si ni así caben.
fn arrange(n: usize, wide: f32, tall: f32) -> Option<(usize, f32)> {
    [1.0, 0.85, 0.7, 0.55].into_iter().find_map(|k| {
        let (w, h) = card(k);
        let cols = (((wide - 2.0 * EDGE) / w) as usize).min(n);
        (cols > 0 && n.div_ceil(cols) as f32 * h + 2.0 * EDGE <= tall).then_some((cols, k))
    })
}

fn card(k: f32) -> (f32, f32) {
    (SHOT.0 * k + 2.0 * INSET, SHOT.1 * k + TITLE + INSET)
}

/// Esquina de la ficha `i`.
fn corner(i: usize, cols: usize, k: f32) -> (f32, f32) {
    let (w, h) = card(k);
    (EDGE + (i % cols) as f32 * w, EDGE + (i / cols) as f32 * h)
}

impl App {
    fn layout(&self, n: usize) -> Option<(usize, f32)> {
        let wide = (self.mon.right - self.mon.left) as f32 / self.panel_scale() - 24.0;
        arrange(n, wide, self.room_above())
    }

    fn windows_of(&self, k: &Kind) -> Vec<Win> {
        let Kind::App(key) = k else { return vec![] };
        self.wins.iter().filter(|w| w.key.eq_ignore_ascii_case(key)).cloned().collect()
    }

    pub(super) fn preview_at(&self, k: &Kind) -> bool {
        self.pop.as_ref().is_some_and(|p| p.kind == PopKind::Windows && !p.closing && p.anchor == *k)
    }

    /// Devuelve false si son demasiadas ventanas para enseñarlas.
    pub(super) fn open_preview(&mut self, k: Kind, pinned: bool) -> Result<bool> {
        let wins = self.windows_of(&k);
        if wins.len() < 2 || self.layout(wins.len()).is_none() {
            return Ok(false);
        }
        self.peek.pinned = pinned;
        self.peek.away = None;
        self.open_popup(PopKind::Windows, k, vec![], None)?;
        Ok(true)
    }

    /// Pone al día las fichas: ventanas que se abren, se cierran o cambian de título.
    pub(super) fn refresh_preview(&mut self) -> Result<()> {
        let Some(p) = self.pop.as_ref().filter(|p| p.kind == PopKind::Windows && !p.closing) else { return Ok(()) };
        let wins = self.windows_of(&p.anchor);
        if wins.len() < 2 || self.layout(wins.len()).is_none() {
            self.close_popup();
            return Ok(());
        }
        let same = p.cards.len() == wins.len()
            && p.cards.iter().all(|c| wins.iter().any(|w| w.hwnd == c.hwnd) && c.title == wl::title(h(c.hwnd)));
        if !same {
            self.draw_popup()?;
        }
        Ok(())
    }

    pub(super) fn draw_preview(&mut self) -> Result<()> {
        let Some(anchor) = self.pop.as_ref().map(|p| p.anchor.clone()) else { return Ok(()) };
        let wins = self.windows_of(&anchor);
        let Some((cols, k)) = self.layout(wins.len()) else { return Ok(()) };
        let (s, stage, active) = (self.panel_scale(), self.stage, self.active);
        let Some(p) = &mut self.pop else { return Ok(()) };
        // Las que ya estaban no cambian de sitio.
        p.cards.retain(|c| wins.iter().any(|w| w.hwnd == c.hwnd));
        for w in &wins {
            if !p.cards.iter().any(|c| c.hwnd == w.hwnd) {
                p.cards.push(Card { hwnd: w.hwnd, title: String::new(), thumb: Thumb::new(stage, h(w.hwnd)) });
            }
        }
        for c in &mut p.cards {
            c.title = wl::title(h(c.hwnd));
        }
        p.grid = (cols, k);
        let (w, hh) = card(k);
        p.size = (cols as f32 * w + 2.0 * EDGE, wins.len().div_ceil(cols) as f32 * hh + 2.0 * EDGE);
        let (cards, hot) = (&p.cards, &p.hot);
        self.gfx.paint(&p.face, p.size.0, p.size.1, s, |d| {
            for (i, c) in cards.iter().enumerate() {
                let (x, y) = corner(i, cols, k);
                if *hot == Some(Act::Pick(i as u32)) {
                    d.rounded(x + 1.0, y + 1.0, w - 2.0, hh - 2.0, 10.0, FAINT);
                }
                d.text(&c.title, x + INSET + 2.0, y, w - 2.0 * INSET - 4.0, TITLE, 12.0, c.hwnd == active, Align::Left, WHITE);
            }
        })
    }

    pub(super) fn pick_window(&mut self, i: u32) {
        let w = self.pop.as_ref().and_then(|p| p.cards.get(i as usize)).map(|c| c.hwnd);
        self.close_popup();
        if let Some(w) = w {
            wl::activate(h(w));
        }
    }

    pub(super) fn preview_hit(&self, x: f32, y: f32) -> Option<Act> {
        let p = self.pop.as_ref()?;
        let (w, hh) = card(p.grid.1);
        (0..p.cards.len()).find_map(|i| {
            let (a, b) = corner(i, p.grid.0, p.grid.1);
            (x >= a && x < a + w && y >= b && y < b + hh).then_some(Act::Pick(i as u32))
        })
    }

    /// Abre la vista al quedarse sobre un icono y la cierra al irse.
    pub(super) fn step_peek(&mut self, hover: Option<usize>) -> Result<bool> {
        let on = hover.map(|i| self.items[i].kind.clone()).filter(|k| self.windows_of(k).len() > 1);
        if self.peek.on != on {
            self.peek.on = on.clone();
            self.peek.since = Some(Instant::now());
            self.peek.done = false;
        }
        let waited = self.peek.since.map_or(Duration::ZERO, |t| t.elapsed());
        let Some(p) = self.pop.as_ref().filter(|p| !p.closing) else {
            let free = self.pressed.is_none() && !self.files && self.panel.is_none_or(|p| p.1.elapsed() > LEAVE);
            let Some(k) = on.filter(|_| free && !self.peek.done) else { return Ok(false) };
            if waited >= WAIT {
                self.peek.done = true;
                self.open_preview(k, false)?;
            }
            return Ok(true);
        };
        if p.kind != PopKind::Windows || self.peek.pinned && self.drag.is_none() {
            return Ok(false);
        }
        if self.drag.is_some() {
            self.close_popup();
            return Ok(true);
        }
        if on.as_ref() == Some(&p.anchor) || self.over_popup() {
            self.peek.away = None;
            return Ok(false);
        }
        if let Some(k) = on {
            if waited >= NEXT {
                self.peek.done = true;
                if !self.open_preview(k, false)? {
                    self.close_popup();
                }
            }
            return Ok(true);
        }
        if self.peek.away.get_or_insert_with(Instant::now).elapsed() >= LEAVE {
            self.close_popup();
        }
        Ok(true)
    }

    fn over_popup(&self) -> bool {
        let (mut p, mut r) = (POINT::default(), RECT::default());
        unsafe {
            GetCursorPos(&mut p).is_ok()
                && GetWindowRect(self.pop_input, &mut r).is_ok()
                && p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
        }
    }
}

/// Coloca las miniaturas de un panel que está en ese punto del escenario.
pub(super) fn place(p: &Popup, x: f32, y: f32, s: f32) {
    let (cols, k) = p.grid;
    for (i, c) in p.cards.iter().enumerate() {
        let Some(t) = &c.thumb else { continue };
        let (cx, cy) = corner(i, cols, k);
        let (bw, bh) = (SHOT.0 * k * s, SHOT.1 * k * s);
        let (sw, sh) = t.size();
        // Entera y sin agrandarla.
        let f = (bw / sw).min(bh / sh).min(1.0);
        let (w, hh) = (sw * f, sh * f);
        let l = x + (cx + INSET) * s + (bw - w) / 2.0;
        let u = y + (cy + TITLE) * s + (bh - hh) / 2.0;
        t.place(RECT { left: l.round() as i32, top: u.round() as i32, right: (l + w).round() as i32, bottom: (u + hh).round() as i32 }, p.show);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_ventanas_caben_o_no_se_ensenan() {
        assert_eq!(arrange(2, 1900.0, 900.0), Some((2, 1.0)));
        for n in 2..60 {
            for (w, h) in [(1900.0, 900.0), (1340.0, 600.0), (900.0, 300.0)] {
                if let Some((cols, k)) = arrange(n, w, h) {
                    let (cw, ch) = card(k);
                    let (x, y) = corner(n - 1, cols, k);
                    assert!(cols as f32 * cw + 2.0 * EDGE <= w && x + cw <= w && y + ch + EDGE <= h);
                }
            }
        }
        assert_eq!(arrange(500, 900.0, 300.0), None);
    }
}
