//! One live rust-glass lens per visible panel. Direct2D still owns the exact
//! geometry, rim, text and hit targets. A tinted gradient covers startup and
//! devices where desktop duplication is unavailable.
use super::*;
use std::cell::OnceCell;
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1Morphology, CLSID_D2D1TableTransfer, D2D1_BITMAP_PROPERTIES,
    D2D1_MORPHOLOGY_MODE_DILATE, D2D1_MORPHOLOGY_PROP_HEIGHT, D2D1_MORPHOLOGY_PROP_MODE,
    D2D1_MORPHOLOGY_PROP_WIDTH, D2D1_PROPERTY_TYPE_BLOB, D2D1_PROPERTY_TYPE_ENUM,
    D2D1_PROPERTY_TYPE_UINT32, D2D1_TABLETRANSFER_PROP_ALPHA_TABLE, ID2D1CommandList,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
mod capture;
mod live;
mod render;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Profile {
    Rounded(f32),
    Notch(notch_surface::NotchSurface),
}

impl From<f32> for Profile {
    fn from(radius: f32) -> Self {
        Self::Rounded(radius.round())
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Lens {
    bounds: Bounds,
    profile: Profile,
    dpi: u32,
    hover: u8,
    frost: bool,
}

pub(crate) struct Backdrop {
    hwnd: HWND,
    frost: bool,
    feed: OnceCell<Option<live::Feed>>,
    texture: RefCell<Option<(ID2D1Brush, u32, u32)>>,
    foreground: Cell<Option<(ID2D1Image, ID2D1CommandList)>>,
    /// Settings "Improve text contrast": labels get help over bright glass.
    helps: bool,
    /// `glass_glare` of the picture in `texture`; 0 while there is none.
    glare: Cell<f32>,
}

impl Backdrop {
    pub(crate) fn new(hwnd: HWND, palette: &Palette) -> Self {
        Self {
            hwnd,
            frost: palette.sheen.is_some_and(|sheen| sheen.frost),
            feed: OnceCell::new(),
            texture: RefCell::default(),
            foreground: Cell::default(),
            helps: palette.improves_text(),
            glare: Cell::default(),
        }
    }
    pub(super) fn glare(&self) -> f32 {
        self.glare.get()
    }
    fn see(&self, frame: Option<&IconPixels>) {
        self.glare.set(
            frame
                .filter(|_| self.helps)
                .map_or(0.0, |frame| crate::theme::glass_glare(&frame.pixels)),
        );
    }
    pub(crate) fn ready(&self) -> bool {
        self.feed
            .get()
            .and_then(Option::as_ref)
            .is_some_and(live::Feed::ready)
    }

    /// Record only what comes after the glass, so the lens itself casts no shadow.
    pub(super) fn begin_foreground(&self, context: &ID2D1DeviceContext) -> Result<()> {
        // SAFETY: draw_within restores the surface even if drawing the controls fails.
        unsafe {
            let target = context.GetTarget()?;
            let ink = context.CreateCommandList()?;
            context.SetTarget(&ink);
            self.foreground.set(Some((target, ink)));
        }
        Ok(())
    }

    pub(super) fn finish_foreground(&self, context: &ID2D1DeviceContext) -> Result<()> {
        let Some((target, ink)) = self.foreground.take() else {
            return Ok(());
        };
        // SAFETY: restore the same live target before using the recorded commands as input.
        // The list already contains the popup/slide transform, so playback uses identity.
        unsafe {
            context.SetTarget(&target);
            ink.Close()?;
            let glare = self.glare.get();
            let ink: ID2D1Image = if glare > 0.0 {
                let firm = context.CreateEffect(&CLSID_D2D1TableTransfer)?;
                firm.SetInput(0, &ink, true);
                let table: Vec<u8> = (0..=20)
                    .flat_map(|step| {
                        crate::theme::glare_ink(step as f32 / 20.0, glare).to_le_bytes()
                    })
                    .collect();
                firm.SetValue(
                    D2D1_TABLETRANSFER_PROP_ALPHA_TABLE.0 as u32,
                    D2D1_PROPERTY_TYPE_BLOB,
                    &table,
                )?;
                firm.GetOutput()?
            } else {
                ink.into()
            };
            // Spread the silhouette by one physical pixel before softening it. This
            // gives narrow strokes an edge even in front of a white document.
            let spread = context.CreateEffect(&CLSID_D2D1Morphology)?;
            spread.SetInput(0, &ink, true);
            spread.SetValue(
                D2D1_MORPHOLOGY_PROP_MODE.0 as u32,
                D2D1_PROPERTY_TYPE_ENUM,
                &D2D1_MORPHOLOGY_MODE_DILATE.0.to_le_bytes(),
            )?;
            for prop in [D2D1_MORPHOLOGY_PROP_WIDTH, D2D1_MORPHOLOGY_PROP_HEIGHT] {
                spread.SetValue(
                    prop.0 as u32,
                    D2D1_PROPERTY_TYPE_UINT32,
                    &3u32.to_le_bytes(),
                )?;
            }
            draw_shadow(
                context,
                &spread.GetOutput()?,
                0.8,
                crate::theme::glare_shadow(glare),
            )?;
            context.DrawImage(
                &ink,
                None,
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
        }
        Ok(())
    }
    pub(super) fn brush(
        &self,
        target: &ID2D1RenderTarget,
        span: &D2D_RECT_F,
        origin: POINT,
        profile: impl Into<Profile>,
        hover: f32,
    ) -> Result<Option<ID2D1Brush>> {
        let Some(feed) = self.feed.get_or_init(|| live::Feed::new(self.hwnd)) else {
            return Ok(None);
        };
        let mut transform = Matrix3x2::identity();
        // SAFETY: the live target copies its transform and the window owns the canvas.
        let dpi = unsafe {
            target.GetTransform(&mut transform);
            GetDpiForWindow(self.hwnd)
        };
        let bounds = Bounds {
            x: (span.left * transform.M11 + transform.M31).round() as i32 - origin.x,
            y: (span.top * transform.M22 + transform.M32).round() as i32 - origin.y,
            width: ((span.right - span.left) * transform.M11).round() as i32,
            height: ((span.bottom - span.top) * transform.M22).round() as i32,
        };
        let lens = Lens {
            bounds,
            profile: profile.into(),
            dpi,
            hover: (hover.clamp(0., 1.) * 16.).round() as u8,
            frost: self.frost,
        };
        let mut texture = self.texture.borrow_mut();
        if let Some(frame) = feed.take(lens) {
            self.see(frame.as_ref());
            *texture = frame
                .as_ref()
                .map(|pixels| upload_light(target, pixels))
                .transpose()?;
        }
        let Some((brush, width, height)) = texture.as_ref() else {
            return Ok(None);
        };
        let map = Matrix3x2 {
            M11: (span.right - span.left) / *width as f32,
            M22: (span.bottom - span.top) / *height as f32,
            M31: span.left,
            M32: span.top,
            ..Default::default()
        };
        // SAFETY: this canvas or preview owns the bitmap brush on its UI thread.
        unsafe { brush.SetTransform(&map) };
        Ok(Some(brush.clone()))
    }
}

fn upload_light(target: &ID2D1RenderTarget, pixels: &IconPixels) -> Result<(ID2D1Brush, u32, u32)> {
    let (width, height) = (pixels.width, pixels.height);
    let properties = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.,
        dpiY: 96.,
    };
    // SAFETY: the renderer returns exactly height rows of premultiplied BGRA, copied on creation.
    unsafe {
        let bitmap = target.CreateBitmap(
            D2D_SIZE_U { width, height },
            Some(pixels.pixels.as_ptr().cast()),
            width * 4,
            &properties,
        )?;
        Ok((
            target.CreateBitmapBrush(&bitmap, None, None)?.into(),
            width,
            height,
        ))
    }
}

#[derive(Clone)]
pub(super) struct Glass {
    body: ID2D1LinearGradientBrush,
    rim: ID2D1LinearGradientBrush,
    edge: ID2D1SolidColorBrush,
}

impl Glass {
    pub(super) fn new(target: &ID2D1RenderTarget, p: &Palette, sheen: &Sheen) -> Result<Self> {
        let (lit, dim) = p.rim.unwrap_or_default();
        Ok(Self {
            body: line(
                target,
                (0.0, 0.0),
                (0.0, 1.0),
                &[
                    (0.0, fallback(sheen.top)),
                    (0.5, fallback(p.body)),
                    (1.0, fallback(sheen.bottom)),
                ],
            )?,
            // iOS-style specular: white catches on opposite corners, nearly gone between.
            rim: line(
                target,
                (0.0, 0.0),
                (0.50, 1.12),
                &[
                    (0.0, with_alpha(p.ink, lit)),
                    (0.42, with_alpha(p.ink, 0.22)),
                    (0.80, with_alpha(p.ink, dim)),
                    (1.0, with_alpha(p.ink, 0.62)),
                ],
            )?,
            // SAFETY: the brush is created on the same target as the gradients.
            edge: unsafe { target.CreateSolidColorBrush(&rgba(0, 0, 0, GLASS_EDGE), None)? },
        })
    }

    pub(super) fn paint(
        &self,
        span: &D2D_RECT_F,
        backdrop: Option<&ID2D1Brush>,
        width: f32,
        shape: &dyn Fn(&ID2D1Brush, Option<f32>),
    ) {
        let map = Matrix3x2 {
            M11: span.right - span.left,
            M22: span.bottom - span.top,
            M31: span.left,
            M32: span.top,
            ..Default::default()
        };
        // SAFETY: the brushes are owned by this canvas or batch on the UI thread.
        unsafe {
            self.body.SetTransform(&map);
            self.rim.SetTransform(&map);
        }
        shape(backdrop.unwrap_or(&self.body), None);
        // Live glass has no dark outline; the tinted fallback keeps it to read as a panel.
        if backdrop.is_none() {
            shape(&self.edge, Some(width));
        }
        shape(&self.rim, Some(width));
    }
}

// Retain the native palette's hue while the lens starts or capture is unavailable.
fn fallback(Rgba(r, g, b, alpha): Rgba) -> D2D1_COLOR_F {
    rgba(r, g, b, alpha * 0.52)
}
