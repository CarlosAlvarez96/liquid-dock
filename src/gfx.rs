//! Composición (cristal, capas) y dibujo 2D de cada pieza.
use crate::glass::{Theme, SHINE};
use crate::windows_list::Pixels;
use windows::core::{w, Interface, Result, HSTRING};
use windows::Foundation::Size;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::Win32::Foundation::{HMODULE, HWND, POINT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Composition::*;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Matrix3x2, Vector2, Vector3};

pub type Rgba = [f32; 4];
pub const WHITE: Rgba = [1.0, 1.0, 1.0, 0.96];
pub const DIM: Rgba = [1.0, 1.0, 1.0, 0.82];
pub const FAINT: Rgba = [1.0, 1.0, 1.0, 0.16];
pub const CORAL: Rgba = [0.95, 0.55, 0.42, 1.0];
pub const GREEN: Rgba = [0.40, 0.86, 0.55, 1.0];
pub const AMBER: Rgba = [0.98, 0.76, 0.35, 1.0];
pub const BLUE: Rgba = [0.36, 0.67, 1.0, 1.0];
/// Rojo para textos pequeños; el otro es para marcas.
pub const ROSE: Rgba = [1.0, 0.78, 0.78, 1.0];
pub const RED: Rgba = [0.98, 0.42, 0.42, 1.0];

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub struct Gfx {
    pub compositor: Compositor,
    _target: DesktopWindowTarget,
    pub root: ContainerVisual,
    graphics: CompositionGraphicsDevice,
    dwrite: IDWriteFactory,
    /// El cristal es claro: los blancos se dibujan en tinta oscura.
    light: std::cell::Cell<bool>,
}

/// Color que se ve de verdad. Sobre cristal claro, los blancos translúcidos de la interfaz pasan a tinta;
/// el blanco puro ([1.0; 4]) va siempre sobre un color y no cambia.
fn themed(c: Rgba, light: bool) -> Rgba {
    match c {
        _ if !light => c,
        [1.0, 1.0, 1.0, a] if a < 1.0 => [0.08, 0.09, 0.12, a],
        CORAL => [0.80, 0.36, 0.22, 1.0],
        GREEN => [0.10, 0.55, 0.28, 1.0],
        AMBER => [0.72, 0.45, 0.0, 1.0],
        RED | ROSE => [0.70, 0.13, 0.16, 1.0],
        BLUE => [0.10, 0.44, 0.88, 1.0],
        _ => c,
    }
}

fn color(c: Rgba) -> Color {
    let b = |v: f32| (v * 255.0).round() as u8;
    Color { A: b(c[3]), R: b(c[0]), G: b(c[1]), B: b(c[2]) }
}

impl Gfx {
    pub fn new(hwnd: HWND) -> Result<Self> {
        unsafe {
            let mut d3d: Option<ID3D11Device> = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d),
                None,
                None,
            )?;
            let dxgi: IDXGIDevice = d3d.unwrap().cast()?;
            let d2d = D2D1CreateDevice(&dxgi, None)?;
            let compositor = Compositor::new()?;
            let graphics = compositor.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&d2d)?;
            let target = compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, true)?;
            let root = compositor.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            let dwrite = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            Ok(Self { compositor, _target: target, root, graphics, dwrite, light: Default::default() })
        }
    }

    pub fn set_light(&self, on: bool) {
        self.light.set(on)
    }

    pub fn sprite(&self, parent: &ContainerVisual) -> Result<SpriteVisual> {
        let v = self.compositor.CreateSpriteVisual()?;
        parent.Children()?.InsertAtTop(&v)?;
        Ok(v)
    }

    /// Pinta `v` con lo que dibuje `f`, en unidades independientes de la escala.
    pub fn paint(&self, v: &SpriteVisual, w: f32, h: f32, scale: f32, f: impl FnOnce(&Painter)) -> Result<()> {
        let (pw, ph) = ((w * scale).ceil().max(1.0), (h * scale).ceil().max(1.0));
        let s = self.graphics.CreateDrawingSurface(
            Size { Width: pw, Height: ph },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )?;
        let i: ICompositionDrawingSurfaceInterop = s.cast()?;
        unsafe {
            let mut o = POINT::default();
            let dc: ID2D1DeviceContext = i.BeginDraw(None, &mut o)?;
            dc.SetDpi(96.0, 96.0);
            dc.SetTransform(&Matrix3x2 { M11: scale, M12: 0.0, M21: 0.0, M22: scale, M31: o.x as f32, M32: o.y as f32 });
            dc.Clear(Some(&D2D1_COLOR_F::default()));
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            f(&Painter { dc: &dc, dwrite: &self.dwrite, light: self.light.get() });
            i.EndDraw()?;
        }
        let b = self.compositor.CreateSurfaceBrushWithSurface(&s)?;
        b.SetStretch(CompositionStretch::Fill)?;
        v.SetBrush(&b)?;
        v.SetSize(Vector2 { X: pw, Y: ph })
    }

    pub fn text_width(&self, s: &str, size: f32, bold: bool) -> f32 {
        text_layout(&self.dwrite, s, size, bold, false, 2000.0, 100.0)
            .and_then(|l| unsafe {
                let mut m = DWRITE_TEXT_METRICS::default();
                l.GetMetrics(&mut m).map(|_| m.widthIncludingTrailingWhitespace)
            })
            .unwrap_or(0.0)
    }
}

fn text_layout(
    f: &IDWriteFactory, s: &str, size: f32, bold: bool, icon: bool, w: f32, h: f32,
) -> Result<IDWriteTextLayout> {
    unsafe {
        let family = if icon { w!("Segoe Fluent Icons") } else { w!("Segoe UI Variable Text") };
        let weight = if bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        let fmt = f.CreateTextFormat(
            family, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("es"),
        )?;
        fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        let dots = f.CreateEllipsisTrimmingSign(&fmt)?;
        fmt.SetTrimming(
            &DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots,
        )?;
        f.CreateTextLayout(&HSTRING::from(s), &fmt, w, h)
    }
}

pub struct Painter<'a> {
    dc: &'a ID2D1DeviceContext,
    dwrite: &'a IDWriteFactory,
    light: bool,
}

impl Painter<'_> {
    fn brush(&self, c: Rgba) -> Option<ID2D1SolidColorBrush> {
        let c = themed(c, self.light);
        unsafe { self.dc.CreateSolidColorBrush(&D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] }, None).ok() }
    }

    pub fn rounded(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) {
        let rect = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
        if let Some(b) = self.brush(c) {
            unsafe { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: r, radiusY: r }, &b) }
        }
    }

    /// Texto en una línea, centrado en vertical dentro del recuadro.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&self, s: &str, x: f32, y: f32, w: f32, h: f32, size: f32, bold: bool, al: Align, c: Rgba) {
        self.write(s, x, y, w, h, size, bold, al, c, false)
    }

    pub fn glyph(&self, s: &str, x: f32, y: f32, w: f32, h: f32, size: f32, c: Rgba) {
        self.write(s, x, y, w, h, size, false, Align::Center, c, true)
    }

    #[allow(clippy::too_many_arguments)]
    fn write(&self, s: &str, x: f32, y: f32, w: f32, h: f32, size: f32, bold: bool, al: Align, c: Rgba, icon: bool) {
        let (Ok(l), Some(b)) = (text_layout(self.dwrite, s, size, bold, icon, w, h), self.brush(c)) else { return };
        unsafe {
            let _ = l.SetTextAlignment(match al {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            self.dc.DrawTextLayout(Vector2 { X: x, Y: y }, &l, &b, D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
    }

    pub fn bar(&self, x: f32, y: f32, w: f32, h: f32, frac: f32, c: Rgba) {
        self.rounded(x, y, w, h, h / 2.0, FAINT);
        if frac > 0.0 {
            self.rounded(x, y, (w * frac.min(1.0)).max(h), h, h / 2.0, c);
        }
    }

    fn bitmap(&self, p: &Pixels) -> Option<ID2D1Bitmap> {
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        unsafe {
            let size = D2D_SIZE_U { width: p.w, height: p.h };
            let rt: ID2D1RenderTarget = self.dc.cast().unwrap();
            rt.CreateBitmap(size, Some(p.data.as_ptr() as *const _), p.w * 4, &props).ok()
        }
    }

    pub fn image(&self, p: &Pixels, x: f32, y: f32, w: f32, h: f32) {
        if let Some(b) = self.bitmap(p) {
            unsafe {
                let r = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
                self.dc.DrawBitmap(&b, Some(&r), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None);
            }
        }
    }

    pub fn image_rounded(&self, p: &Pixels, x: f32, y: f32, w: f32, h: f32, r: f32) {
        unsafe {
            let Some(b) = self.bitmap(p) else { return };
            let Ok(br) = self.dc.CreateBitmapBrush(&b, None, None) else { return };
            br.SetInterpolationMode1(D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC);
            br.SetTransform(&Matrix3x2 { M11: w / p.w as f32, M12: 0.0, M21: 0.0, M22: h / p.h as f32, M31: x, M32: y });
            let rect = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
            self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: r, radiusY: r }, &br);
        }
    }

    /// El muñeco de Claude Code, centrado y con unos `w` de ancho. `scale` ajusta sus cuadros a píxeles enteros.
    pub fn mascot(&self, cx: f32, cy: f32, w: f32, scale: f32) {
        const BODY: Rgba = [0.85, 0.467, 0.341, 1.0];
        const EYES: Rgba = [0.15, 0.15, 0.14, 1.0];
        let u = (w * scale / 16.0).round().max(1.0);
        let (x, y) = ((cx * scale - 8.0 * u).round(), (cy * scale - 5.0 * u).round());
        let part = |l: f32, t: f32, w: f32, h: f32, c| {
            self.rounded((x + l * u) / scale, (y + t * u) / scale, w * u / scale, h * u / scale, 0.0, c)
        };
        part(2.0, 0.0, 12.0, 8.0, BODY);
        part(0.0, 4.0, 16.0, 2.0, BODY);
        for leg in [3.0, 5.0, 10.0, 12.0] {
            part(leg, 8.0, 1.0, 2.0, BODY);
        }
        for eye in [4.0, 11.0] {
            part(eye, 2.0, 1.0, 2.0, EYES);
        }
    }

    /// Engranaje de línea con una L, al estilo de los iconos de red y volumen de Windows.
    pub fn gear(&self, cx: f32, cy: f32, c: Rgba) {
        const TEETH: usize = 8;
        let step = std::f32::consts::TAU / TEETH as f32;
        let mut p = vec![];
        for i in 0..TEETH {
            let a = i as f32 * step - std::f32::consts::FRAC_PI_2;
            for (r, d) in [(6.6, -0.30), (8.7, -0.19), (8.7, 0.19), (6.6, 0.30)] {
                let t = a + d * step;
                p.push(Vector2 { X: cx + r * t.cos(), Y: cy + r * t.sin() });
            }
        }
        self.polyline(&p, true, 1.25, c);
        let v = |x: f32, y: f32| Vector2 { X: cx + x, Y: cy + y };
        self.polyline(&[v(-1.7, -2.9), v(-1.7, 2.7), v(2.2, 2.7)], false, 1.35, c);
    }

    fn polyline(&self, p: &[Vector2], closed: bool, width: f32, c: Rgba) {
        let draw = || -> Result<()> {
            unsafe {
                let f = self.dc.GetFactory()?;
                let g = f.CreatePathGeometry()?;
                let k = g.Open()?;
                k.BeginFigure(p[0], D2D1_FIGURE_BEGIN_HOLLOW);
                k.AddLines(&p[1..]);
                k.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
                k.Close()?;
                let round = D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 1.0,
                    ..Default::default()
                };
                let style = f.CreateStrokeStyle(&round, None)?;
                if let Some(b) = self.brush(c) {
                    self.dc.DrawGeometry(&g, &b, width, &style);
                }
                Ok(())
            }
        };
        let _ = draw();
    }

    /// Triángulo de «reproducir» centrado en (cx, cy).
    pub fn play(&self, cx: f32, cy: f32, s: f32, c: Rgba) {
        unsafe {
            let (Ok(f), Some(b)) = (self.dc.GetFactory(), self.brush(c)) else { return };
            let Ok(g) = f.CreatePathGeometry() else { return };
            let Ok(k) = g.Open() else { return };
            let v = |x: f32, y: f32| Vector2 { X: cx + x * s, Y: cy + y * s };
            k.BeginFigure(v(-0.42, -0.56), D2D1_FIGURE_BEGIN_FILLED);
            k.AddLines(&[v(0.58, 0.0), v(-0.42, 0.56)]);
            k.EndFigure(D2D1_FIGURE_END_CLOSED);
            if k.Close().is_ok() {
                self.dc.FillGeometry(&g, &b, None);
            }
        }
    }
}

/// Lámina de cristal: fondo desenfocado, tinte, brillo y borde.
pub struct Glass {
    pub visual: ContainerVisual,
    back: SpriteVisual,
    clip: RectangleClip,
    shape: ShapeVisual,
    geo: CompositionRoundedRectangleGeometry,
    radius: f32,
    line: f32,
}

impl Glass {
    pub fn new(g: &Gfx, parent: &ContainerVisual, radius: f32, scale: f32, theme: &Theme, tint: f32) -> Result<Self> {
        let c = &g.compositor;
        let visual = c.CreateContainerVisual()?;
        parent.Children()?.InsertAtTop(&visual)?;
        let back = g.sprite(&visual)?;
        back.SetBrush(&crate::glass::backdrop(c)?)?;
        let clip = c.CreateRectangleClip()?;
        let r = Vector2 { X: radius, Y: radius };
        clip.SetTopLeftRadius(r)?;
        clip.SetTopRightRadius(r)?;
        clip.SetBottomLeftRadius(r)?;
        clip.SetBottomRightRadius(r)?;
        back.SetClip(&clip)?;

        let gradient = |stops: &[(f32, Rgba)]| -> Result<CompositionLinearGradientBrush> {
            let b = c.CreateLinearGradientBrush()?;
            b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            b.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
            for (o, k) in stops {
                b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(*o, color(*k))?)?;
            }
            Ok(b)
        };
        let geo = c.CreateRoundedRectangleGeometry()?;
        let shape = c.CreateShapeVisual()?;
        let tinted = c.CreateSpriteShapeWithGeometry(&geo)?;
        let alpha = (tint + theme.extra).min(1.0);
        let across = c.CreateLinearGradientBrush()?;
        across.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        across.SetEndPoint(Vector2 { X: 1.0, Y: 0.0 })?;
        for (at, [r, g, b]) in [(0.0, theme.from), (1.0, theme.to)] {
            across.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, color([r, g, b, alpha]))?)?;
        }
        tinted.SetFillBrush(&across)?;
        shape.Shapes()?.Append(&tinted)?;
        let shine = c.CreateSpriteShapeWithGeometry(&geo)?;
        shine.SetFillBrush(&gradient(&[
            (0.0, [1.0, 1.0, 1.0, SHINE[0]]),
            (0.45, [1.0, 1.0, 1.0, SHINE[1]]),
            (1.0, [1.0, 1.0, 1.0, SHINE[2]]),
        ])?)?;
        shine.SetStrokeBrush(&gradient(&[
            (0.0, [1.0, 1.0, 1.0, 0.55]),
            (0.5, [1.0, 1.0, 1.0, 0.16]),
            (1.0, [1.0, 1.0, 1.0, 0.28]),
        ])?)?;
        let line = scale.round().max(1.0);
        shine.SetStrokeThickness(line)?;
        shape.Shapes()?.Append(&shine)?;
        visual.Children()?.InsertAtTop(&shape)?;
        Ok(Self { visual, back, clip, shape, geo, radius, line })
    }

    pub fn place(&self, x: f32, y: f32, w: f32, h: f32) -> Result<()> {
        let size = Vector2 { X: w, Y: h };
        self.visual.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
        self.visual.SetSize(size)?;
        self.back.SetSize(size)?;
        self.clip.SetRight(w)?;
        self.clip.SetBottom(h)?;
        self.shape.SetSize(size)?;
        let i = self.line / 2.0;
        self.geo.SetOffset(Vector2 { X: i, Y: i })?;
        self.geo.SetSize(Vector2 { X: (w - 2.0 * i).max(1.0), Y: (h - 2.0 * i).max(1.0) })?;
        self.geo.SetCornerRadius(Vector2 { X: self.radius - i, Y: self.radius - i })
    }
}
