use windows::core::{Interface, HSTRING};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1Brush, ID2D1Device, ID2D1DeviceContext, ID2D1Factory,
    ID2D1Factory1, ID2D1GradientStopCollection, ID2D1LinearGradientBrush, ID2D1PathGeometry,
    ID2D1RadialGradientBrush, ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_CAP_STYLE_ROUND,
    D2D1_DASH_STYLE_CUSTOM, D2D1_DASH_STYLE_SOLID, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_LINE_JOIN_ROUND, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_10_0,
    D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory5, IDWriteFontCollection, IDWriteFontSetBuilder1,
    IDWriteInMemoryFontFileLoader, IDWriteTextFormat, IDWriteTextLayout,
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_READING_DIRECTION_LEFT_TO_RIGHT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1,
    DXGI_CREATE_FACTORY_FLAGS, DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

static PLUS_JAKARTA_TTF: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans.ttf");
static JETBRAINS_MONO_TTF: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono.ttf");

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a,
        }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::rgba(r, g, b, 1.0)
    }

    pub fn from_hex(hex: &str) -> Self {
        let clean = hex.trim().trim_start_matches('#');
        if clean.len() == 3 {
            let b = clean.as_bytes();
            let parse_nibble = |c: u8| -> u8 {
                let d = (c as char).to_digit(16).unwrap_or(0) as u8;
                d * 17
            };
            return Self::rgb(parse_nibble(b[0]), parse_nibble(b[1]), parse_nibble(b[2]));
        }
        if clean.len() >= 6 {
            let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(244);
            let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(63);
            let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(94);
            return Self::rgb(r, g, b);
        }
        Self::rgb(244, 63, 94)
    }

    pub fn to_hex(&self) -> String {
        let r = (self.r.clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (self.g.clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (self.b.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    pub fn to_colorref(&self) -> u32 {
        let r = (self.r.clamp(0.0, 1.0) * 255.0).round() as u32;
        let g = (self.g.clamp(0.0, 1.0) * 255.0).round() as u32;
        let b = (self.b.clamp(0.0, 1.0) * 255.0).round() as u32;
        r | (g << 8) | (b << 16)
    }

    pub fn from_colorref(cr: u32) -> Self {
        let r = (cr & 0xFF) as u8;
        let g = ((cr >> 8) & 0xFF) as u8;
        let b = ((cr >> 16) & 0xFF) as u8;
        Self::rgb(r, g, b)
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a: a.clamp(0.0, 1.0), ..self }
    }

    pub fn mul_alpha(self, factor: f32) -> Self {
        Self {
            a: (self.a * factor).clamp(0.0, 1.0),
            ..self
        }
    }

    pub fn mix(self, other: Self, t: f32) -> Self {
        let k = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * k,
            g: self.g + (other.g - self.g) * k,
            b: self.b + (other.b - self.b) * k,
            a: self.a + (other.a - self.a) * k,
        }
    }

    pub fn contrast_ink(self) -> Self {
        let luma = 0.299 * self.r + 0.587 * self.g + 0.114 * self.b;
        if luma > 0.68 {
            Self::rgb(24, 24, 27)
        } else {
            Self::rgb(255, 255, 255)
        }
    }

    pub fn to_d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: self.r,
            g: self.g,
            b: self.b,
            a: self.a,
        }
    }
}

pub const fn rect_f(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

pub struct GfxDevice {
    pub d3d_device: ID3D11Device,
    pub dxgi_factory: IDXGIFactory2,
    pub d2d_factory: ID2D1Factory1,
    pub d2d_device: ID2D1Device,
    pub dcomp_device: IDCompositionDevice,
    pub dwrite_factory: IDWriteFactory5,
    pub font_collection: Option<IDWriteFontCollection>,
    _font_loader: Option<IDWriteInMemoryFontFileLoader>,
    pub round_stroke: ID2D1StrokeStyle,
    pub dashed_stroke: ID2D1StrokeStyle,
}

impl GfxDevice {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let feature_levels = [
                D3D_FEATURE_LEVEL_11_1,
                D3D_FEATURE_LEVEL_11_0,
                D3D_FEATURE_LEVEL_10_1,
                D3D_FEATURE_LEVEL_10_0,
            ];
            let mut d3d_device: Option<ID3D11Device> = None;
            let hr = D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                None,
            );
            if hr.is_err() || d3d_device.is_none() {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_WARP,
                    None,
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&feature_levels),
                    D3D11_SDK_VERSION,
                    Some(&mut d3d_device),
                    None,
                    None,
                )
                .map_err(|e| format!("D3D11CreateDevice failed: {e}"))?;
            }
            let d3d_device = d3d_device.ok_or_else(|| "No D3D11 device".to_string())?;
            let dxgi_device: IDXGIDevice = d3d_device
                .cast()
                .map_err(|e| format!("Cast IDXGIDevice failed: {e}"))?;

            let dxgi_factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))
                .map_err(|e| format!("CreateDXGIFactory2 failed: {e}"))?;

            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                    .map_err(|e| format!("D2D1CreateFactory failed: {e}"))?;

            let d2d_device = d2d_factory
                .CreateDevice(&dxgi_device)
                .map_err(|e| format!("D2D CreateDevice failed: {e}"))?;

            let dcomp_device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)
                .map_err(|e| format!("DCompositionCreateDevice failed: {e}"))?;

            let dwrite_factory: IDWriteFactory5 =
                DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                    .map_err(|e| format!("DWriteCreateFactory failed: {e}"))?;

            let (font_collection, font_loader) = Self::load_embedded_fonts(&dwrite_factory);

            let round_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                dashStyle: D2D1_DASH_STYLE_SOLID,
                dashOffset: 0.0,
            };
            let f0: ID2D1Factory = d2d_factory
                .cast()
                .map_err(|e| format!("Cast ID2D1Factory failed: {e}"))?;
            let round_stroke = f0
                .CreateStrokeStyle(&round_props, None)
                .map_err(|e| format!("CreateStrokeStyle failed: {e}"))?;

            let dash_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                dashStyle: D2D1_DASH_STYLE_CUSTOM,
                dashOffset: 0.0,
            };
            let dashed_stroke = f0
                .CreateStrokeStyle(&dash_props, Some(&[5.0, 4.0]))
                .map_err(|e| format!("Create dashed stroke failed: {e}"))?;

            Ok(Self {
                d3d_device,
                dxgi_factory,
                d2d_factory,
                d2d_device,
                dcomp_device,
                dwrite_factory,
                font_collection,
                _font_loader: font_loader,
                round_stroke,
                dashed_stroke,
            })
        }
    }

    fn load_embedded_fonts(
        factory: &IDWriteFactory5,
    ) -> (Option<IDWriteFontCollection>, Option<IDWriteInMemoryFontFileLoader>) {
        unsafe {
            let Ok(loader) = factory.CreateInMemoryFontFileLoader() else {
                return (None, None);
            };
            let loader_base: windows::Win32::Graphics::DirectWrite::IDWriteFontFileLoader =
                match loader.cast() {
                    Ok(l) => l,
                    Err(_) => return (None, None),
                };
            if factory.RegisterFontFileLoader(&loader_base).is_err() {
                return (None, None);
            }
            let Ok(builder) = factory.CreateFontSetBuilder() else {
                return (None, Some(loader));
            };
            let builder1: Result<IDWriteFontSetBuilder1, _> = builder.cast();
            if let Ok(b1) = builder1 {
                for font_bytes in [PLUS_JAKARTA_TTF, JETBRAINS_MONO_TTF] {
                    if let Ok(file) = loader.CreateInMemoryFontFileReference(
                        factory,
                        font_bytes.as_ptr() as *const _,
                        font_bytes.len() as u32,
                        None,
                    ) {
                        let _ = b1.AddFontFile(&file);
                    }
                }
                if let Ok(font_set) = b1.CreateFontSet() {
                    if let Ok(col1) = factory.CreateFontCollectionFromFontSet(&font_set) {
                        let col: Option<IDWriteFontCollection> = col1.cast().ok();
                        return (col, Some(loader));
                    }
                }
            }
            (None, Some(loader))
        }
    }

    pub fn text_format(
        &self,
        family: &str,
        size: f32,
        weight: u32,
        align_h: TextAlignH,
        align_v: TextAlignV,
    ) -> Result<IDWriteTextFormat, String> {
        unsafe {
            let fam_h = HSTRING::from(family);
            let loc_h = HSTRING::from("en-us");
            let col_ref: Option<&IDWriteFontCollection> = self.font_collection.as_ref();
            let fmt = self
                .dwrite_factory
                .CreateTextFormat(
                    &fam_h,
                    col_ref,
                    DWRITE_FONT_WEIGHT(weight as i32),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    &loc_h,
                )
                .or_else(|_| {
                    let segoe = HSTRING::from("Segoe UI");
                    self.dwrite_factory.CreateTextFormat(
                        &segoe,
                        None,
                        DWRITE_FONT_WEIGHT(weight as i32),
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        size,
                        &loc_h,
                    )
                })
                .map_err(|e| format!("CreateTextFormat failed: {e}"))?;

            let h_align = match align_h {
                TextAlignH::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                TextAlignH::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                TextAlignH::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            let v_align = match align_v {
                TextAlignV::Top => DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
                TextAlignV::Center => DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            };
            let _ = fmt.SetTextAlignment(h_align);
            let _ = fmt.SetParagraphAlignment(v_align);
            let _ = fmt.SetReadingDirection(DWRITE_READING_DIRECTION_LEFT_TO_RIGHT);
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if let Ok(ellipsis) = self.dwrite_factory.CreateEllipsisTrimmingSign(&fmt) {
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = fmt.SetTrimming(&trim, &ellipsis);
            }
            Ok(fmt)
        }
    }

    pub fn text_layout(
        &self,
        text: &str,
        fmt: &IDWriteTextFormat,
        max_w: f32,
        max_h: f32,
        wrap: bool,
    ) -> Result<IDWriteTextLayout, String> {
        unsafe {
            let _ = fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });
            let wchars: Vec<u16> = text.encode_utf16().collect();
            self.dwrite_factory
                .CreateTextLayout(&wchars, fmt, max_w.max(1.0), max_h.max(1.0))
                .map_err(|e| format!("CreateTextLayout failed: {e}"))
        }
    }

    pub fn build_svg_path(&self, d: &str) -> Result<ID2D1PathGeometry, String> {
        unsafe {
            let geom = self
                .d2d_factory
                .CreatePathGeometry()
                .map_err(|e| format!("CreatePathGeometry failed: {e}"))?;
            let sink = geom
                .Open()
                .map_err(|e| format!("Geometry Open failed: {e}"))?;

            let tokens = tokenize_svg_path(d);
            let mut idx = 0usize;
            let mut cmd = 'M';
            let mut cur_x = 0.0_f32;
            let mut cur_y = 0.0_f32;
            let mut start_x = 0.0_f32;
            let mut start_y = 0.0_f32;
            let mut last_ctrl: Option<(f32, f32)> = None;
            let mut figure_open = false;

            while idx < tokens.len() {
                match &tokens[idx] {
                    SvgTok::Cmd(c) => {
                        cmd = *c;
                        idx += 1;
                        if cmd == 'Z' || cmd == 'z' {
                            if figure_open {
                                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                                figure_open = false;
                            }
                            cur_x = start_x;
                            cur_y = start_y;
                            last_ctrl = None;
                        }
                    }
                    SvgTok::Num(_) => {
                        let is_rel = cmd.is_ascii_lowercase();
                        let upper = cmd.to_ascii_uppercase();
                        let take_num = |i: &mut usize| -> f32 {
                            if *i < tokens.len() {
                                if let SvgTok::Num(v) = tokens[*i] {
                                    *i += 1;
                                    return v;
                                }
                            }
                            0.0
                        };

                        match upper {
                            'M' => {
                                let nx = take_num(&mut idx);
                                let ny = take_num(&mut idx);
                                let x = if is_rel { cur_x + nx } else { nx };
                                let y = if is_rel { cur_y + ny } else { ny };
                                if figure_open {
                                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                                }
                                sink.BeginFigure(
                                    D2D_POINT_2F { x, y },
                                    D2D1_FIGURE_BEGIN_FILLED,
                                );
                                figure_open = true;
                                cur_x = x;
                                cur_y = y;
                                start_x = x;
                                start_y = y;
                                last_ctrl = None;
                                cmd = if is_rel { 'l' } else { 'L' };
                            }
                            'L' => {
                                let nx = take_num(&mut idx);
                                let ny = take_num(&mut idx);
                                let x = if is_rel { cur_x + nx } else { nx };
                                let y = if is_rel { cur_y + ny } else { ny };
                                if !figure_open {
                                    sink.BeginFigure(
                                        D2D_POINT_2F { x: cur_x, y: cur_y },
                                        D2D1_FIGURE_BEGIN_FILLED,
                                    );
                                    figure_open = true;
                                }
                                sink.AddLine(D2D_POINT_2F { x, y });
                                cur_x = x;
                                cur_y = y;
                                last_ctrl = None;
                            }
                            'H' => {
                                let nx = take_num(&mut idx);
                                let x = if is_rel { cur_x + nx } else { nx };
                                if figure_open {
                                    sink.AddLine(D2D_POINT_2F { x, y: cur_y });
                                }
                                cur_x = x;
                                last_ctrl = None;
                            }
                            'V' => {
                                let ny = take_num(&mut idx);
                                let y = if is_rel { cur_y + ny } else { ny };
                                if figure_open {
                                    sink.AddLine(D2D_POINT_2F { x: cur_x, y });
                                }
                                cur_y = y;
                                last_ctrl = None;
                            }
                            'C' => {
                                let x1 = take_num(&mut idx);
                                let y1 = take_num(&mut idx);
                                let x2 = take_num(&mut idx);
                                let y2 = take_num(&mut idx);
                                let x3 = take_num(&mut idx);
                                let y3 = take_num(&mut idx);
                                let (ax1, ay1, ax2, ay2, ax3, ay3) = if is_rel {
                                    (
                                        cur_x + x1,
                                        cur_y + y1,
                                        cur_x + x2,
                                        cur_y + y2,
                                        cur_x + x3,
                                        cur_y + y3,
                                    )
                                } else {
                                    (x1, y1, x2, y2, x3, y3)
                                };
                                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                                    point1: D2D_POINT_2F { x: ax1, y: ay1 },
                                    point2: D2D_POINT_2F { x: ax2, y: ay2 },
                                    point3: D2D_POINT_2F { x: ax3, y: ay3 },
                                });
                                last_ctrl = Some((ax2, ay2));
                                cur_x = ax3;
                                cur_y = ay3;
                            }
                            'S' => {
                                let (ax1, ay1) = match last_ctrl {
                                    Some((cx, cy)) => (2.0 * cur_x - cx, 2.0 * cur_y - cy),
                                    None => (cur_x, cur_y),
                                };
                                let x2 = take_num(&mut idx);
                                let y2 = take_num(&mut idx);
                                let x3 = take_num(&mut idx);
                                let y3 = take_num(&mut idx);
                                let (ax2, ay2, ax3, ay3) = if is_rel {
                                    (cur_x + x2, cur_y + y2, cur_x + x3, cur_y + y3)
                                } else {
                                    (x2, y2, x3, y3)
                                };
                                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                                    point1: D2D_POINT_2F { x: ax1, y: ay1 },
                                    point2: D2D_POINT_2F { x: ax2, y: ay2 },
                                    point3: D2D_POINT_2F { x: ax3, y: ay3 },
                                });
                                last_ctrl = Some((ax2, ay2));
                                cur_x = ax3;
                                cur_y = ay3;
                            }
                            'Q' => {
                                let x1 = take_num(&mut idx);
                                let y1 = take_num(&mut idx);
                                let x2 = take_num(&mut idx);
                                let y2 = take_num(&mut idx);
                                let (ax1, ay1, ax2, ay2) = if is_rel {
                                    (cur_x + x1, cur_y + y1, cur_x + x2, cur_y + y2)
                                } else {
                                    (x1, y1, x2, y2)
                                };
                                sink.AddQuadraticBezier(
                                    &windows::Win32::Graphics::Direct2D::D2D1_QUADRATIC_BEZIER_SEGMENT {
                                        point1: D2D_POINT_2F { x: ax1, y: ay1 },
                                        point2: D2D_POINT_2F { x: ax2, y: ay2 },
                                    },
                                );
                                last_ctrl = Some((ax1, ay1));
                                cur_x = ax2;
                                cur_y = ay2;
                            }
                            'A' => {
                                let rx = take_num(&mut idx).abs();
                                let ry = take_num(&mut idx).abs();
                                let rot = take_num(&mut idx);
                                let large = take_num(&mut idx) != 0.0;
                                let sweep = take_num(&mut idx) != 0.0;
                                let nx = take_num(&mut idx);
                                let ny = take_num(&mut idx);
                                let x = if is_rel { cur_x + nx } else { nx };
                                let y = if is_rel { cur_y + ny } else { ny };
                                if rx == 0.0 || ry == 0.0 {
                                    sink.AddLine(D2D_POINT_2F { x, y });
                                } else {
                                    sink.AddArc(&D2D1_ARC_SEGMENT {
                                        point: D2D_POINT_2F { x, y },
                                        size: D2D_SIZE_F {
                                            width: rx,
                                            height: ry,
                                        },
                                        rotationAngle: rot,
                                        sweepDirection: if sweep {
                                            D2D1_SWEEP_DIRECTION_CLOCKWISE
                                        } else {
                                            D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
                                        },
                                        arcSize: if large {
                                            D2D1_ARC_SIZE_LARGE
                                        } else {
                                            D2D1_ARC_SIZE_SMALL
                                        },
                                    });
                                }
                                cur_x = x;
                                cur_y = y;
                                last_ctrl = None;
                            }
                            _ => {
                                idx += 1;
                            }
                        }
                    }
                }
            }

            if figure_open {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()
                .map_err(|e| format!("Geometry Close failed: {e}"))?;
            Ok(geom.into())
        }
    }

    pub fn top_rounded_rect_path(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
    ) -> Result<ID2D1PathGeometry, String> {
        let r = radius.clamp(0.0, (w * 0.5).min(h));
        let d = format!(
            "M {x} {} L {x} {} A {r} {r} 0 0 1 {} {y} L {} {y} A {r} {r} 0 0 1 {} {} L {} {} Z",
            y + h,
            y + r,
            x + r,
            x + w - r,
            x + w,
            y + r,
            x + w,
            y + h
        );
        self.build_svg_path(&d)
    }
}

#[derive(Clone, Copy)]
pub enum TextAlignH {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy)]
pub enum TextAlignV {
    Top,
    Center,
}

enum SvgTok {
    Cmd(char),
    Num(f32),
}

fn tokenize_svg_path(d: &str) -> Vec<SvgTok> {
    let mut out = Vec::new();
    let bytes = d.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        if ch.is_ascii_whitespace() || ch == ',' {
            i += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() {
            out.push(SvgTok::Cmd(ch));
            i += 1;
            continue;
        }
        let start = i;
        if ch == '-' || ch == '+' {
            i += 1;
        }
        let mut seen_dot = false;
        while i < bytes.len() {
            let c = bytes[i] as char;
            if c.is_ascii_digit() {
                i += 1;
            } else if c == '.' && !seen_dot {
                seen_dot = true;
                i += 1;
            } else {
                break;
            }
        }
        if i > start {
            if let Ok(v) = d[start..i].parse::<f32>() {
                out.push(SvgTok::Num(v));
            }
        } else {
            i += 1;
        }
    }
    out
}

pub struct DCompSurface {
    pub hwnd: HWND,
    pub dc: ID2D1DeviceContext,
    pub swap_chain: IDXGISwapChain1,
    pub _target: IDCompositionTarget,
    pub _visual: IDCompositionVisual,
    pub target_bmp: Option<ID2D1Bitmap1>,
    pub phys_w: u32,
    pub phys_h: u32,
    pub scale: f32,
}

impl DCompSurface {
    pub fn new(gfx: &GfxDevice, hwnd: HWND) -> Result<Self, String> {
        unsafe {
            let dc = gfx
                .d2d_device
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .map_err(|e| format!("CreateDeviceContext failed: {e}"))?;
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let phys_w = (rc.right - rc.left).max(1) as u32;
            let phys_h = (rc.bottom - rc.top).max(1) as u32;
            let dpi = GetDpiForWindow(hwnd);
            let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };

            let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: phys_w,
                Height: phys_h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: windows::Win32::Graphics::Dxgi::DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };

            let swap_chain = gfx
                .dxgi_factory
                .CreateSwapChainForComposition(&gfx.d3d_device, &sc_desc, None)
                .map_err(|e| format!("CreateSwapChainForComposition failed: {e}"))?;

            let target = gfx
                .dcomp_device
                .CreateTargetForHwnd(hwnd, true)
                .map_err(|e| format!("CreateTargetForHwnd failed: {e}"))?;
            let visual = gfx
                .dcomp_device
                .CreateVisual()
                .map_err(|e| format!("CreateVisual failed: {e}"))?;
            visual
                .SetContent(&swap_chain)
                .map_err(|e| format!("Visual SetContent failed: {e}"))?;
            target
                .SetRoot(&visual)
                .map_err(|e| format!("Target SetRoot failed: {e}"))?;
            gfx.dcomp_device
                .Commit()
                .map_err(|e| format!("DComp Commit failed: {e}"))?;

            let mut surf = Self {
                hwnd,
                dc,
                swap_chain,
                _target: target,
                _visual: visual,
                target_bmp: None,
                phys_w,
                phys_h,
                scale,
            };
            surf.attach_backbuffer()?;
            Ok(surf)
        }
    }

    fn attach_backbuffer(&mut self) -> Result<(), String> {
        unsafe {
            let surface: IDXGISurface = self
                .swap_chain
                .GetBuffer(0)
                .map_err(|e| format!("SwapChain GetBuffer failed: {e}"))?;
            let dpi = 96.0 * self.scale;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi,
                dpiY: dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let bmp = self
                .dc
                .CreateBitmapFromDxgiSurface(&surface, Some(&props))
                .map_err(|e| format!("CreateBitmapFromDxgiSurface failed: {e}"))?;
            self.dc.SetDpi(dpi, dpi);
            self.dc.SetTarget(&bmp);
            self.target_bmp = Some(bmp);
            Ok(())
        }
    }

    pub fn resize_if_needed(&mut self) -> Result<(f32, f32), String> {
        unsafe {
            let mut rc = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut rc);
            let w = (rc.right - rc.left).max(1) as u32;
            let h = (rc.bottom - rc.top).max(1) as u32;
            let dpi = GetDpiForWindow(self.hwnd);
            let new_scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };

            if w != self.phys_w || h != self.phys_h {
                self.dc.SetTarget(None);
                self.target_bmp = None;
                self.swap_chain
                    .ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0))
                    .map_err(|e| format!("ResizeBuffers failed: {e}"))?;
                self.phys_w = w;
                self.phys_h = h;
                self.scale = new_scale;
                self.attach_backbuffer()?;
            } else if (new_scale - self.scale).abs() > 0.001 {
                self.scale = new_scale;
                self.dc.SetTarget(None);
                self.target_bmp = None;
                self.attach_backbuffer()?;
            }

            Ok((self.phys_w as f32 / self.scale, self.phys_h as f32 / self.scale))
        }
    }

    pub fn begin(&self) {
        unsafe {
            self.dc.BeginDraw();
            self.dc.SetTransform(&Matrix3x2::identity());
            self.dc.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }
    }

    pub fn end(&mut self) {
        unsafe {
            let hr = self.dc.EndDraw(None, None);
            if hr.is_ok() {
                let _ = self.swap_chain.Present(1, DXGI_PRESENT(0));
            }
        }
    }
}

pub struct Draw<'a> {
    pub gfx: &'a GfxDevice,
    pub dc: &'a ID2D1DeviceContext,
}

impl<'a> Draw<'a> {
    pub fn solid(&self, c: Color) -> ID2D1SolidColorBrush {
        unsafe {
            self.dc
                .CreateSolidColorBrush(&c.to_d2d(), None)
                .expect("CreateSolidColorBrush")
        }
    }

    pub fn linear_grad(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        stops: &[(f32, Color)],
    ) -> ID2D1LinearGradientBrush {
        unsafe {
            let d2d_stops: Vec<D2D1_GRADIENT_STOP> = stops
                .iter()
                .map(|&(pos, col)| D2D1_GRADIENT_STOP {
                    position: pos,
                    color: col.to_d2d(),
                })
                .collect();
            let rt: ID2D1RenderTarget = self.dc.cast().unwrap();
            let col: ID2D1GradientStopCollection = rt
                .CreateGradientStopCollection(&d2d_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .expect("CreateGradientStopCollection");
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: x0, y: y0 },
                endPoint: D2D_POINT_2F { x: x1, y: y1 },
            };
            self.dc
                .CreateLinearGradientBrush(&props, None, &col)
                .expect("CreateLinearGradientBrush")
        }
    }

    pub fn radial_grad(
        &self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        stops: &[(f32, Color)],
    ) -> ID2D1RadialGradientBrush {
        unsafe {
            let d2d_stops: Vec<D2D1_GRADIENT_STOP> = stops
                .iter()
                .map(|&(pos, col)| D2D1_GRADIENT_STOP {
                    position: pos,
                    color: col.to_d2d(),
                })
                .collect();
            let rt: ID2D1RenderTarget = self.dc.cast().unwrap();
            let col: ID2D1GradientStopCollection = rt
                .CreateGradientStopCollection(&d2d_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .expect("CreateGradientStopCollection");
            let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: D2D_POINT_2F { x: cx, y: cy },
                gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                radiusX: rx,
                radiusY: ry,
            };
            self.dc
                .CreateRadialGradientBrush(&props, None, &col)
                .expect("CreateRadialGradientBrush")
        }
    }

    pub fn fill_rect(&self, r: D2D_RECT_F, c: Color) {
        unsafe {
            let b: ID2D1Brush = self.solid(c).cast().unwrap();
            self.dc.FillRectangle(&r, &b);
        }
    }

    pub fn fill_rect_grad(&self, r: D2D_RECT_F, b: &ID2D1LinearGradientBrush) {
        unsafe {
            let brush: ID2D1Brush = b.cast().unwrap();
            self.dc.FillRectangle(&r, &brush);
        }
    }

    pub fn fill_rrect(&self, r: D2D_RECT_F, rad: f32, c: Color) {
        unsafe {
            let rr = D2D1_ROUNDED_RECT {
                rect: r,
                radiusX: rad,
                radiusY: rad,
            };
            let b: ID2D1Brush = self.solid(c).cast().unwrap();
            self.dc.FillRoundedRectangle(&rr, &b);
        }
    }

    pub fn fill_rrect_grad(&self, r: D2D_RECT_F, rad: f32, b: &ID2D1LinearGradientBrush) {
        unsafe {
            let rr = D2D1_ROUNDED_RECT {
                rect: r,
                radiusX: rad,
                radiusY: rad,
            };
            let brush: ID2D1Brush = b.cast().unwrap();
            self.dc.FillRoundedRectangle(&rr, &brush);
        }
    }

    pub fn stroke_rrect(&self, r: D2D_RECT_F, rad: f32, width: f32, c: Color) {
        unsafe {
            let inset = width * 0.5;
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: r.left + inset,
                    top: r.top + inset,
                    right: r.right - inset,
                    bottom: r.bottom - inset,
                },
                radiusX: (rad - inset).max(0.0),
                radiusY: (rad - inset).max(0.0),
            };
            let b: ID2D1Brush = self.solid(c).cast().unwrap();
            self.dc.DrawRoundedRectangle(&rr, &b, width, None);
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, c: Color) {
        unsafe {
            let el = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: r,
                radiusY: r,
            };
            let b: ID2D1Brush = self.solid(c).cast().unwrap();
            self.dc.FillEllipse(&el, &b);
        }
    }

    pub fn fill_circle_linear(&self, cx: f32, cy: f32, r: f32, top: Color, bot: Color) {
        unsafe {
            let grad = self.linear_grad(cx, cy - r, cx, cy + r, &[(0.0, top), (1.0, bot)]);
            let el = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: r,
                radiusY: r,
            };
            let b: ID2D1Brush = grad.cast().unwrap();
            self.dc.FillEllipse(&el, &b);
        }
    }

    pub fn fill_circle_glossy_accent(&self, cx: f32, cy: f32, r: f32, accent: Color, hover: bool) {
        let top_a = accent.with_alpha(if hover { 1.0 } else { 0.96 });
        let bot_a = accent.with_alpha(if hover { 0.90 } else { 0.82 });
        let base_top = if hover {
            top_a.mix(Color::rgb(255, 255, 255), 0.12)
        } else {
            top_a
        };
        let base_bot = if hover {
            bot_a.mix(Color::rgb(255, 255, 255), 0.08)
        } else {
            bot_a
        };
        self.fill_circle_linear(cx, cy, r, base_top, base_bot);
        unsafe {
            let gx = cx - r + 2.0 * r * 0.34;
            let gy = cy - r + 2.0 * r * 0.26;
            let rad_grad = self.radial_grad(
                gx,
                gy,
                r * 1.12,
                r * 1.12,
                &[
                    (0.0, Color::rgba(255, 255, 255, 0.28)),
                    (0.56, Color::rgba(255, 255, 255, 0.0)),
                ],
            );
            let el = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: r,
                radiusY: r,
            };
            let b: ID2D1Brush = rad_grad.cast().unwrap();
            self.dc.FillEllipse(&el, &b);
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, r: f32, width: f32, c: Color) {
        unsafe {
            let el = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: (r - width * 0.5).max(0.5),
                radiusY: (r - width * 0.5).max(0.5),
            };
            let b: ID2D1Brush = self.solid(c).cast().unwrap();
            self.dc.DrawEllipse(&el, &b, width, None);
        }
    }

    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, c: Color, dashed: bool) {
        unsafe {
            let b: ID2D1Brush = self.solid(c).cast().unwrap();
            let style = if dashed {
                Some(&self.gfx.dashed_stroke)
            } else {
                None
            };
            self.dc.DrawLine(
                D2D_POINT_2F { x: x1, y: y1 },
                D2D_POINT_2F { x: x2, y: y2 },
                &b,
                width,
                style,
            );
        }
    }

    pub fn draw_neon_glow_bar(&self, x: f32, y: f32, w: f32, h: f32, rad: f32, c: Color) {
        if w <= 0.2 {
            return;
        }
        // Soft multi-layer neon bloom matching CSS box-shadow glow
        self.fill_rrect(
            rect_f(x - 2.0, y - 2.5, w + 4.0, h + 5.0),
            rad + 2.5,
            c.with_alpha(0.14),
        );
        self.fill_rrect(
            rect_f(x - 1.0, y - 1.2, w + 2.0, h + 2.4),
            rad + 1.2,
            c.with_alpha(0.30),
        );
        self.fill_rrect(rect_f(x, y, w, h), rad, c);
    }

    pub fn draw_text(
        &self,
        text: &str,
        r: D2D_RECT_F,
        size: f32,
        weight: u32,
        c: Color,
        align_h: TextAlignH,
        align_v: TextAlignV,
    ) {
        self.draw_text_family("Plus Jakarta Sans", text, r, size, weight, c, align_h, align_v);
    }

    pub fn draw_text_wrapped(
        &self,
        text: &str,
        r: D2D_RECT_F,
        size: f32,
        weight: u32,
        c: Color,
        align_h: TextAlignH,
        align_v: TextAlignV,
    ) {
        let Ok(fmt) = self
            .gfx
            .text_format("Plus Jakarta Sans", size, weight, align_h, align_v)
        else {
            return;
        };
        let wchars: Vec<u16> = text.encode_utf16().collect();
        let b: ID2D1Brush = self.solid(c).cast().unwrap();
        unsafe {
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let trim = DWRITE_TRIMMING {
                granularity: windows::Win32::Graphics::DirectWrite::DWRITE_TRIMMING_GRANULARITY_NONE,
                delimiter: 0,
                delimiterCount: 0,
            };
            let _ = fmt.SetTrimming(&trim, None);
            self.dc.DrawText(
                &wchars,
                &fmt,
                &r,
                &b,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    pub fn draw_mono(
        &self,
        text: &str,
        r: D2D_RECT_F,
        size: f32,
        weight: u32,
        c: Color,
        align_h: TextAlignH,
        align_v: TextAlignV,
    ) {
        self.draw_text_family("JetBrains Mono", text, r, size, weight, c, align_h, align_v);
    }

    pub fn draw_text_family(
        &self,
        family: &str,
        text: &str,
        r: D2D_RECT_F,
        size: f32,
        weight: u32,
        c: Color,
        align_h: TextAlignH,
        align_v: TextAlignV,
    ) {
        let Ok(fmt) = self.gfx.text_format(family, size, weight, align_h, align_v) else {
            return;
        };
        let wchars: Vec<u16> = text.encode_utf16().collect();
        let b: ID2D1Brush = self.solid(c).cast().unwrap();
        unsafe {
            self.dc.DrawText(
                &wchars,
                &fmt,
                &r,
                &b,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    pub fn measure_text(&self, family: &str, text: &str, size: f32, weight: u32) -> (f32, f32) {
        let Ok(fmt) = self
            .gfx
            .text_format(family, size, weight, TextAlignH::Left, TextAlignV::Top)
        else {
            return (0.0, 0.0);
        };
        let Ok(layout) = self.gfx.text_layout(text, &fmt, 2000.0, 200.0, false) else {
            return (0.0, 0.0);
        };
        unsafe {
            let mut metrics = Default::default();
            if layout.GetMetrics(&mut metrics).is_ok() {
                return (metrics.widthIncludingTrailingWhitespace, metrics.height);
            }
        }
        (0.0, 0.0)
    }

    pub fn draw_svg_stroke(
        &self,
        d: &str,
        cx: f32,
        cy: f32,
        view_box: f32,
        draw_size: f32,
        stroke_w: f32,
        c: Color,
    ) {
        let Ok(geom) = self.gfx.build_svg_path(d) else {
            return;
        };
        let scale = draw_size / view_box;
        let ox = cx - draw_size * 0.5;
        let oy = cy - draw_size * 0.5;
        let prev = self.get_transform();
        let xf = Matrix3x2 {
            M11: scale,
            M12: 0.0,
            M21: 0.0,
            M22: scale,
            M31: ox,
            M32: oy,
        } * prev;
        unsafe {
            self.dc.SetTransform(&xf);
            let b: ID2D1Brush = self.solid(c).cast().unwrap();
            self.dc
                .DrawGeometry(&geom, &b, stroke_w, Some(&self.gfx.round_stroke));
            self.dc.SetTransform(&prev);
        }
    }

    pub fn draw_svg_fill(
        &self,
        d: &str,
        cx: f32,
        cy: f32,
        view_box: f32,
        draw_size: f32,
        c: Color,
    ) {
        let Ok(geom) = self.gfx.build_svg_path(d) else {
            return;
        };
        let scale = draw_size / view_box;
        let ox = cx - draw_size * 0.5;
        let oy = cy - draw_size * 0.5;
        let prev = self.get_transform();
        let xf = Matrix3x2 {
            M11: scale,
            M12: 0.0,
            M21: 0.0,
            M22: scale,
            M31: ox,
            M32: oy,
        } * prev;
        unsafe {
            self.dc.SetTransform(&xf);
            let b: ID2D1Brush = self.solid(c).cast().unwrap();
            self.dc.FillGeometry(&geom, &b, None);
            self.dc.SetTransform(&prev);
        }
    }

    pub fn push_clip(&self, r: D2D_RECT_F) {
        unsafe {
            self.dc
                .PushAxisAlignedClip(&r, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    pub fn pop_clip(&self) {
        unsafe {
            self.dc.PopAxisAlignedClip();
        }
    }

    pub fn push_rounded_clip(&self, r: D2D_RECT_F, rad: f32) -> bool {
        unsafe {
            let rr = D2D1_ROUNDED_RECT {
                rect: r,
                radiusX: rad,
                radiusY: rad,
            };
            let Ok(geom) = self.gfx.d2d_factory.CreateRoundedRectangleGeometry(&rr) else {
                return false;
            };
            let Ok(layer) = self.dc.CreateLayer(None) else {
                return false;
            };
            let geom_base: windows::Win32::Graphics::Direct2D::ID2D1Geometry = geom.cast().unwrap();
            let params = windows::Win32::Graphics::Direct2D::D2D1_LAYER_PARAMETERS1 {
                contentBounds: r,
                geometricMask: std::mem::ManuallyDrop::new(Some(geom_base)),
                maskAntialiasMode:
                    windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: windows::Win32::Graphics::Direct2D::D2D1_LAYER_OPTIONS1_NONE,
            };
            self.dc.PushLayer(&params, &layer);
            true
        }
    }

    pub fn push_geom_clip(&self, geom: &ID2D1PathGeometry, bounds: D2D_RECT_F) -> bool {
        unsafe {
            let Ok(layer) = self.dc.CreateLayer(None) else {
                return false;
            };
            let geom_base: windows::Win32::Graphics::Direct2D::ID2D1Geometry = geom.cast().unwrap();
            let params = windows::Win32::Graphics::Direct2D::D2D1_LAYER_PARAMETERS1 {
                contentBounds: bounds,
                geometricMask: std::mem::ManuallyDrop::new(Some(geom_base)),
                maskAntialiasMode:
                    windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: windows::Win32::Graphics::Direct2D::D2D1_LAYER_OPTIONS1_NONE,
            };
            self.dc.PushLayer(&params, &layer);
            true
        }
    }

    pub fn pop_layer(&self) {
        unsafe {
            self.dc.PopLayer();
        }
    }

    pub fn get_transform(&self) -> Matrix3x2 {
        unsafe {
            let mut m = Matrix3x2::identity();
            self.dc.GetTransform(&mut m);
            m
        }
    }

    pub fn draw_hippo_icon(&self, cx: f32, cy: f32, draw_size: f32, c: Color) {
        self.draw_svg_stroke(
            "M7 7.5C6.5 5 8.5 4.2 9.8 5.8a6.2 6.2 0 0 1 4.4 0C15.5 4.2 17.5 5 17 7.5c.8 1.1 1.2 2.4 1.1 3.7 1.3.7 2.1 2 2.1 3.5 0 2.6-2.5 4.3-8.2 4.3S3.8 17.3 3.8 14.7c0-1.5.8-2.8 2.1-3.5-.1-1.3.3-2.6 1.1-3.7z",
            cx,
            cy,
            24.0,
            draw_size,
            1.85,
            c,
        );
        let scale = draw_size / 24.0;
        let ox = cx - draw_size * 0.5;
        let oy = cy - draw_size * 0.5;
        self.fill_circle(ox + 9.6 * scale, oy + 10.4 * scale, 0.85 * scale, c);
        self.fill_circle(ox + 14.4 * scale, oy + 10.4 * scale, 0.85 * scale, c);
    }

    pub fn draw_infinity_icon(&self, cx: f32, cy: f32, draw_size: f32, c: Color) {
        self.draw_svg_stroke(
            "M18.3 8.2c2.1 0 3.7 1.7 3.7 3.8s-1.6 3.8-3.7 3.8c-2.6 0-4.6-3.8-6.3-3.8s-3.7 3.8-6.3 3.8C3.6 15.8 2 14.1 2 12s1.6-3.8 3.7-3.8c2.6 0 4.6 3.8 6.3 3.8s3.7-3.8 6.3-3.8z",
            cx,
            cy,
            24.0,
            draw_size,
            2.1,
            c,
        );
    }

    pub fn draw_play_icon(&self, cx: f32, cy: f32, draw_size: f32, c: Color) {
        self.draw_svg_fill("M8 5v14l11-7z", cx, cy, 24.0, draw_size, c);
    }

    pub fn draw_pause_icon(&self, cx: f32, cy: f32, draw_size: f32, c: Color) {
        let s = draw_size / 24.0;
        let ox = cx - draw_size * 0.5;
        let oy = cy - draw_size * 0.5;
        self.fill_rrect(rect_f(ox + 6.0 * s, oy + 5.0 * s, 4.0 * s, 14.0 * s), 1.0 * s, c);
        self.fill_rrect(rect_f(ox + 14.0 * s, oy + 5.0 * s, 4.0 * s, 14.0 * s), 1.0 * s, c);
    }

    pub fn draw_reset_icon(&self, cx: f32, cy: f32, draw_size: f32, c: Color) {
        self.draw_svg_stroke(
            "M3 12a9 9 0 1 0 3-6.7L3 8 M3 3v5h5",
            cx,
            cy,
            24.0,
            draw_size,
            2.1,
            c,
        );
    }

    pub fn draw_skip_icon(&self, cx: f32, cy: f32, draw_size: f32, c: Color) {
        self.draw_svg_fill("M5 5v14l10-7z", cx, cy, 24.0, draw_size, c);
        let s = draw_size / 24.0;
        let ox = cx - draw_size * 0.5;
        let oy = cy - draw_size * 0.5;
        self.fill_rrect(rect_f(ox + 16.5 * s, oy + 5.0 * s, 2.5 * s, 14.0 * s), 1.0 * s, c);
    }
}

pub fn cubic_bezier_ease_out(t: f32) -> f32 {
    // Matches CSS cubic-bezier(0.22, 1, 0.36, 1) closely with 4 Newton iterations
    let x = t.clamp(0.0, 1.0);
    let mut u = x;
    let p1x = 0.22_f32;
    let p2x = 0.36_f32;
    let p1y = 1.0_f32;
    let p2y = 1.0_f32;
    for _ in 0..4 {
        let inv = 1.0 - u;
        let bx = 3.0 * inv * inv * u * p1x + 3.0 * inv * u * u * p2x + u * u * u;
        let dbx = 3.0 * inv * inv * p1x
            + 6.0 * inv * u * (p2x - p1x)
            + 3.0 * u * u * (1.0 - p2x);
        if dbx.abs() < 1e-5 {
            break;
        }
        u = (u - (bx - x) / dbx).clamp(0.0, 1.0);
    }
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1y + 3.0 * inv * u * u * p2y + u * u * u
}
