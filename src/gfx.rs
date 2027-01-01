//! A thin drawing layer over Direct2D and DirectWrite.

use crate::palette::Rgb;
use std::{cell::{Cell, RefCell}, collections::HashMap, rc::Rc};
use windows::{
    Win32::{
        Foundation::{GENERIC_READ, GENERIC_WRITE},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Imaging::*,
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    },
    core::{HSTRING, Interface, Result, w},
};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    /// Heavy and wide, for the sung words.
    Loud,
    Plain,
    Mono,
    Type,
    Serif,
    Poster,
    Hand,
    /// Small and square, for the scene drawn in real pixels.
    Pixel,
}

#[derive(Clone)]
struct Text {
    layout: IDWriteTextLayout,
    width: f32,
    height: f32,
}

pub struct Tools {
    pub d2d: ID2D1Factory1,
    write: IDWriteFactory,
    wic: IWICImagingFactory,
}

impl Tools {
    pub fn new() -> Result<Self> {
        unsafe {
            Ok(Tools {
                d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
                write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
            })
        }
    }

    fn scaled(&self, src: &IWICBitmapSource, most: u32) -> Result<IWICBitmapSource> {
        unsafe {
            let (mut w, mut h) = (0, 0);
            src.GetSize(&mut w, &mut h)?;
            let k = (most as f32 / w.max(h).max(1) as f32).min(1.0);
            let s = self.wic.CreateBitmapScaler()?;
            s.Initialize(src, ((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1), WICBitmapInterpolationModeFant)?;
            WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &s)
        }
    }

    pub fn open(&self, path: &str) -> Result<IWICBitmapSource> {
        unsafe {
            let d = self.wic.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnLoad)?;
            self.scaled(&d.GetFrame(0)?.cast()?, 3840)
        }
    }

    pub fn decode(&self, bytes: &[u8]) -> Result<IWICBitmapSource> {
        unsafe {
            let s = self.wic.CreateStream()?;
            s.InitializeFromMemory(bytes)?;
            let d = self.wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?;
            // A cached copy, because the stream only borrows `bytes`.
            let small = self.scaled(&d.GetFrame(0)?.cast()?, 640)?;
            self.wic.CreateBitmapFromSource(&small, WICBitmapCacheOnLoad)?.cast()
        }
    }

    /// A tiny copy: colours are read from it, and stretched large it is a free blur.
    pub fn tiny(&self, src: &IWICBitmapSource, size: u32) -> Result<(IWICBitmapSource, Vec<u8>)> {
        unsafe {
            let s = self.scaled(src, size)?;
            let (mut w, mut h) = (0, 0);
            s.GetSize(&mut w, &mut h)?;
            let mut px = vec![0; (w * h * 4) as usize];
            s.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            Ok((s, px))
        }
    }

    /// An off-screen picture to draw on, and the target that draws on it.
    pub fn sheet(&self, w: u32, h: u32) -> Result<(IWICBitmap, ID2D1RenderTarget)> {
        unsafe {
            let b = self.wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let rt = self.d2d.CreateWicBitmapRenderTarget(&b, &D2D1_RENDER_TARGET_PROPERTIES::default())?;
            Ok((b, rt))
        }
    }

    pub fn save_png(&self, b: &IWICBitmap, path: &str) -> Result<()> {
        unsafe {
            let s = self.wic.CreateStream()?;
            s.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;
            let e = self.wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            e.Initialize(&s, WICBitmapEncoderNoCache)?;
            let mut f = None;
            e.CreateNewFrame(&mut f, std::ptr::null_mut())?;
            let f = f.unwrap();
            f.Initialize(None)?;
            f.WriteSource(b, std::ptr::null())?;
            f.Commit()?;
            e.Commit()
        }
    }
}

fn color([r, g, b]: Rgb, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

pub struct Gfx<'a> {
    pub tools: &'a Tools,
    pub rt: ID2D1RenderTarget,
    brush: ID2D1SolidColorBrush,
    texts: RefCell<HashMap<(String, Face, u32), Text>>,
    /// The size scenes are told, while one is drawn as a miniature.
    pretend: Cell<Option<(f32, f32)>>,
    /// One brush for each colour of glow: making them is slow, moving them is not.
    glows: RefCell<HashMap<[u8; 3], ID2D1RadialGradientBrush>>,
    pages: RefCell<HashMap<(usize, u32, u32), Rc<Page<'a>>>>,
    /// Numbers that scenes carry from frame to frame, each with the time it was last changed.
    kept: RefCell<HashMap<usize, (f32, f32)>>,
}

/// A page used as ink: whatever is drawn with it shows that part of the page.
pub struct Glass(ID2D1BitmapBrush);

/// A picture kept between frames, drawn on like the screen.
pub struct Page<'a> {
    target: ID2D1BitmapRenderTarget,
    g: Gfx<'a>,
}

impl<'a> Page<'a> {
    pub fn paint(&self, draw: impl FnOnce(&Gfx<'a>)) {
        unsafe {
            self.target.BeginDraw();
            draw(&self.g);
            _ = self.target.EndDraw(None, None);
        }
    }

    /// Hard edges from here on.
    pub fn blocky(&self) {
        unsafe {
            self.g.rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
            self.g.rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_ALIASED);
        }
    }
}

impl<'a> Gfx<'a> {
    pub fn new(tools: &'a Tools, rt: ID2D1RenderTarget) -> Result<Self> {
        unsafe {
            rt.SetDpi(96.0, 96.0);
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = rt.CreateSolidColorBrush(&color([1.0; 3], 1.0), None)?;
            Ok(Gfx { tools, rt, brush, texts: RefCell::default(), pretend: Cell::new(None), glows: RefCell::default(), pages: RefCell::default(), kept: RefCell::default() })
        }
    }

    /// The page with this number, and whether it was only just made.
    pub fn page(&self, id: usize, w: u32, h: u32) -> Option<(Rc<Page<'a>>, bool)> {
        if let Some(p) = self.pages.borrow().get(&(id, w, h)) {
            return Some((p.clone(), false));
        }
        let size = D2D_SIZE_F { width: w as f32, height: h as f32 };
        let px = D2D_SIZE_U { width: w, height: h };
        let target = unsafe { self.rt.CreateCompatibleRenderTarget(Some(&size), Some(&px), None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE) }.ok()?;
        let g = Gfx::new(self.tools, target.cast().ok()?).ok()?;
        let p = Rc::new(Page { target, g });
        self.pages.borrow_mut().insert((id, w, h), p.clone());
        Some((p, true))
    }

    /// Copies part of a page here. `sharp` keeps its pixels square when it is drawn full size.
    pub fn blit(&self, p: &Page, from: (f32, f32, f32, f32), to: (f32, f32, f32, f32), sharp: bool) {
        let mode = if sharp && self.pretend.get().is_none() { D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
        unsafe {
            if let Ok(b) = p.target.GetBitmap() {
                self.rt.DrawBitmap(&b, Some(&rect(to.0, to.1, to.2, to.3)), 1.0, mode, Some(&rect(from.0, from.1, from.2, from.3)));
            }
        }
    }

    /// The page as ink, stretched over a `w` by `h` screen.
    pub fn glass(&self, p: &Page, w: f32, h: f32) -> Option<Glass> {
        let props = D2D1_BITMAP_BRUSH_PROPERTIES {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
        };
        unsafe {
            let b = p.target.GetBitmap().ok()?;
            let s = b.GetSize();
            let brush = self.rt.CreateBitmapBrush(&b, Some(&props), None).ok()?;
            brush.SetTransform(&Matrix3x2 { M11: w / s.width, M12: 0.0, M21: 0.0, M22: h / s.height, M31: 0.0, M32: 0.0 });
            Some(Glass(brush))
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text_glass(&self, c: &Glass, s: &str, face: Face, size: f32, x: f32, y: f32, a: f32) {
        if let Some(t) = self.lay(s, face, size) {
            unsafe {
                c.0.SetOpacity(a);
                self.rt.DrawTextLayout(v(x, y), &t.layout, &c.0, D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn line_glass(&self, c: &Glass, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, a: f32) {
        unsafe {
            c.0.SetOpacity(a);
            self.rt.DrawLine(v(x1, y1), v(x2, y2), &c.0, width, None);
        }
    }

    /// A drop, a little taller than wide.
    pub fn drop_glass(&self, c: &Glass, x: f32, y: f32, r: f32, a: f32) {
        unsafe {
            c.0.SetOpacity(a);
            self.rt.FillEllipse(&D2D1_ELLIPSE { point: v(x, y), radiusX: r, radiusY: r * 1.35 }, &c.0);
        }
    }

    /// Moves a number on from where it was: `next` gets the old value and the seconds since.
    pub fn keep(&self, id: usize, time: f32, next: impl FnOnce(Option<f32>, f32) -> f32) -> f32 {
        let old = self.kept.borrow().get(&id).copied();
        let now = next(old.map(|o| o.1), old.map_or(0.0, |o| (time - o.0).clamp(0.0, 0.1)));
        self.kept.borrow_mut().insert(id, (time, now));
        now
    }

    pub fn size(&self) -> (f32, f32) {

        if let Some(s) = self.pretend.get() {
            return s;
        }
        let s = unsafe { self.rt.GetSize() };
        (s.width, s.height)
    }

    fn ink(&self, c: Rgb, a: f32) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&color(c, a)) };
        &self.brush
    }

    pub fn clear(&self, c: Rgb) {
        unsafe { self.rt.Clear(Some(&color(c, 1.0))) }
    }

    pub fn bar(&self, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: f32) {
        unsafe { self.rt.FillRectangle(&rect(x, y, w, h), self.ink(c, a)) }
    }

    pub fn pill(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb, a: f32) {
        let shape = D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r };
        unsafe { self.rt.FillRoundedRectangle(&shape, self.ink(c, a)) }
    }

    pub fn disc(&self, x: f32, y: f32, r: f32, c: Rgb, a: f32) {
        let e = D2D1_ELLIPSE { point: v(x, y), radiusX: r, radiusY: r };
        unsafe { self.rt.FillEllipse(&e, self.ink(c, a)) }
    }

    pub fn ring(&self, x: f32, y: f32, r: f32, width: f32, c: Rgb, a: f32) {
        let e = D2D1_ELLIPSE { point: v(x, y), radiusX: r, radiusY: r };
        unsafe { self.rt.DrawEllipse(&e, self.ink(c, a), width, None) }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, c: Rgb, a: f32) {
        unsafe { self.rt.DrawLine(v(x1, y1), v(x2, y2), self.ink(c, a), width, None) }
    }

    fn stops(&self, from: (Rgb, f32), to: (Rgb, f32)) -> Result<ID2D1GradientStopCollection> {
        let s = [
            D2D1_GRADIENT_STOP { position: 0.0, color: color(from.0, from.1) },
            D2D1_GRADIENT_STOP { position: 1.0, color: color(to.0, to.1) },
        ];
        unsafe { self.rt.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) }
    }

    /// A soft blob of light.
    pub fn glow(&self, x: f32, y: f32, rx: f32, ry: f32, c: Rgb, a: f32) {
        if a <= 0.0 {
            return;
        }
        let mut all = self.glows.borrow_mut();
        if all.len() > 200 {
            all.clear();
        }
        let key = c.map(|v| (v * 255.0).round() as u8);
        if !all.contains_key(&key) {
            let made = self.stops((c, 1.0), (c, 0.0)).and_then(|s| unsafe { self.rt.CreateRadialGradientBrush(&Default::default(), None, &s) });
            let Ok(b) = made else { return };
            all.insert(key, b);
        }
        let b = &all[&key];
        let e = D2D1_ELLIPSE { point: v(x, y), radiusX: rx, radiusY: ry };
        unsafe {
            b.SetCenter(e.point);
            b.SetRadiusX(rx);
            b.SetRadiusY(ry);
            b.SetOpacity(a.min(1.0));
            self.rt.FillEllipse(&e, b);
        }
    }

    /// Fades down the screen from one colour to another.
    pub fn fade(&self, x: f32, y: f32, w: f32, h: f32, from: (Rgb, f32), to: (Rgb, f32)) {
        let p = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v(0.0, y), endPoint: v(0.0, y + h) };
        unsafe {
            if let Ok(b) = self.stops(from, to).and_then(|s| self.rt.CreateLinearGradientBrush(&p, None, &s)) {
                self.rt.FillRectangle(&rect(x, y, w, h), &b);
            }
        }
    }

    /// Fills the outline through `points`.
    pub fn shape(&self, points: &[(f32, f32)], c: Rgb, a: f32) {
        let pts: Vec<Vector2> = points.iter().map(|p| v(p.0, p.1)).collect();
        let build = || unsafe {
            let g = self.tools.d2d.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(pts[0], D2D1_FIGURE_BEGIN_FILLED);
            s.AddLines(&pts[1..]);
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            self.rt.FillGeometry(&g, self.ink(c, a), None);
            Result::Ok(())
        };
        if pts.len() > 2 {
            _ = build();
        }
    }

    pub fn bitmap(&self, src: &IWICBitmapSource) -> Result<ID2D1Bitmap> {
        unsafe { self.rt.CreateBitmapFromWicBitmap(src, None) }
    }

    /// Fills the box with the picture, cropping what does not fit.
    pub fn cover(&self, b: &ID2D1Bitmap, x: f32, y: f32, w: f32, h: f32, a: f32) {
        unsafe {
            let s = b.GetSize();
            let k = (w / s.width).max(h / s.height);
            let (cw, ch) = (w / k, h / k);
            let from = rect((s.width - cw) / 2.0, (s.height - ch) / 2.0, cw, ch);
            self.rt.DrawBitmap(b, Some(&rect(x, y, w, h)), a, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&from));
        }
    }

    /// The picture cut to a circle, turned by `deg`.
    pub fn round_cover(&self, b: &ID2D1Bitmap, x: f32, y: f32, r: f32, deg: f32) {
        unsafe {
            let s = b.GetSize();
            let k = 2.0 * r / s.width.min(s.height);
            let props = D2D1_BITMAP_BRUSH_PROPERTIES {
                extendModeX: D2D1_EXTEND_MODE_CLAMP,
                extendModeY: D2D1_EXTEND_MODE_CLAMP,
                interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            };
            if let Ok(brush) = self.rt.CreateBitmapBrush(b, Some(&props), None) {
                let m = Matrix3x2::translation(-s.width / 2.0, -s.height / 2.0)
                    * Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: 0.0, M32: 0.0 }
                    * Matrix3x2::rotation(deg)
                    * Matrix3x2::translation(x, y);
                brush.SetTransform(&m);
                self.rt.FillEllipse(&D2D1_ELLIPSE { point: v(x, y), radiusX: r, radiusY: r }, &brush);
            }
        }
    }

    /// Draws with everything turned by `deg` around a point.
    pub fn turned(&self, deg: f32, x: f32, y: f32, draw: impl FnOnce()) {
        unsafe {
            let mut old = Matrix3x2::identity();
            self.rt.GetTransform(&mut old);
            let m = Matrix3x2::translation(-x, -y) * Matrix3x2::rotation(deg) * Matrix3x2::translation(x, y) * old;
            self.rt.SetTransform(&m);
            draw();
            self.rt.SetTransform(&old);
        }
    }

    /// Draws without leaving the box.
    pub fn inside(&self, x: f32, y: f32, w: f32, h: f32, draw: impl FnOnce()) {
        unsafe {
            self.rt.PushAxisAlignedClip(&rect(x, y, w, h), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            draw();
            self.rt.PopAxisAlignedClip();
        }
    }

    /// Draws something made for a `w` by `h` screen, shrunk by `k`, at a point.
    pub fn scaled(&self, x: f32, y: f32, k: f32, w: f32, h: f32, draw: impl FnOnce()) {
        unsafe {
            let mut old = Matrix3x2::identity();
            self.rt.GetTransform(&mut old);
            self.rt.SetTransform(&(Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: x, M32: y } * old));
            let before = self.pretend.replace(Some((w, h)));
            self.inside(0.0, 0.0, w, h, draw);
            self.pretend.set(before);
            self.rt.SetTransform(&old);
        }
    }

    pub fn outline(&self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, c: Rgb, a: f32) {
        let shape = D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r };
        unsafe { self.rt.DrawRoundedRectangle(&shape, self.ink(c, a), width, None) }
    }

    fn lay(&self, s: &str, face: Face, size: f32) -> Option<Text> {
        let key = (s.to_owned(), face, (size * 2.0).round() as u32);
        if let Some(t) = self.texts.borrow().get(&key) {
            return Some(t.clone());
        }
        let (font, weight) = match face {
            Face::Loud => (w!("Segoe UI Variable Display"), DWRITE_FONT_WEIGHT_BLACK),
            Face::Plain => (w!("Segoe UI Variable Text"), DWRITE_FONT_WEIGHT_SEMI_BOLD),
            Face::Mono => (w!("Consolas"), DWRITE_FONT_WEIGHT_BOLD),
            Face::Type => (w!("Courier New"), DWRITE_FONT_WEIGHT_BOLD),
            Face::Serif => (w!("Georgia"), DWRITE_FONT_WEIGHT_BOLD),
            Face::Poster => (w!("Impact"), DWRITE_FONT_WEIGHT_NORMAL),
            Face::Pixel => (w!("Tahoma"), DWRITE_FONT_WEIGHT_BOLD),
            Face::Hand => (w!("Segoe Print"), DWRITE_FONT_WEIGHT_BOLD),
        };
        let text = unsafe {
            let px = (key.2 as f32 / 2.0).max(1.0);
            let f = self.tools.write.CreateTextFormat(font, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px, w!("")).ok()?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).ok()?;
            let wide: Vec<u16> = s.encode_utf16().collect();
            let layout = self.tools.write.CreateTextLayout(&wide, &f, 100_000.0, 1_000.0).ok()?;
            let mut m = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut m).ok()?;
            Text { layout, width: m.widthIncludingTrailingWhitespace, height: m.height }
        };
        let mut all = self.texts.borrow_mut();
        if all.len() > 800 {
            all.clear();
        }
        all.insert(key, text.clone());
        Some(text)
    }

    pub fn measure(&self, s: &str, face: Face, size: f32) -> (f32, f32) {
        self.lay(s, face, size).map_or((0.0, 0.0), |t| (t.width, t.height))
    }

    /// Text with its top left corner at the point.
    pub fn text(&self, s: &str, face: Face, size: f32, x: f32, y: f32, c: Rgb, a: f32) {
        if a > 0.003
            && let Some(t) = self.lay(s, face, size)
        {
            unsafe { self.rt.DrawTextLayout(v(x, y), &t.layout, self.ink(c, a), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT) }
        }
    }

    /// Text with its middle at the point.
    pub fn text_mid(&self, s: &str, face: Face, size: f32, x: f32, y: f32, c: Rgb, a: f32) {
        let (w, h) = self.measure(s, face, size);
        self.text(s, face, size, x - w / 2.0, y - h / 2.0, c, a);
    }
}
