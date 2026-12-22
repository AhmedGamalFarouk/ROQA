//! Test-only: draws a surface offscreen (no window, nothing on screen) and reads its pixels back.
use super::*;
use windows::Win32::Graphics::Direct2D::{
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES, D2D1CreateFactory,
    ID2D1Factory1,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapCacheOnLoad,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};

/// Premultiplied BGRA pixels, top row first.
pub(crate) struct Shot {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// What `draw` puts on a `width` by `height` pixel body of the palette's own fill.
pub(super) fn offscreen(
    (width, height): (u32, u32),
    p: &Palette,
    draw: impl FnOnce(&ID2D1DeviceContext, D2D_RECT_F) -> Result<()>,
) -> Shot {
    let _com = crate::shelf_os::Sta::enter();
    // SAFETY: a test-owned WIC bitmap and render target, drawn between BeginDraw and EndDraw, then read back.
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
        let bitmap = wic
            .CreateBitmap(
                width,
                height,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapCacheOnLoad,
            )
            .unwrap();
        let factory: ID2D1Factory1 =
            D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap();
        let target = factory
            .CreateWicBitmapRenderTarget(
                &bitmap,
                &D2D1_RENDER_TARGET_PROPERTIES {
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let context: ID2D1DeviceContext = target.cast().unwrap();
        context.BeginDraw();
        // As the notch does: ClearType's coloured edges have no meaning on a layered surface.
        context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let Rgba(r, g, b, _) = p.body;
        context.Clear(Some(&rgba(r, g, b, 1.0)));
        draw(
            &context,
            D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: width as f32,
                bottom: height as f32,
            },
        )
        .unwrap();
        context.EndDraw(None, None).unwrap();
        glyphs::release_test_graphics();
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        bitmap
            .CopyPixels(std::ptr::null(), width * 4, &mut pixels)
            .unwrap();
        Shot {
            pixels,
            width,
            height,
        }
    }
}

impl Shot {
    pub fn at(&self, x: u32, y: u32) -> crate::theme::Rgb {
        let at = ((y * self.width + x) * 4) as usize;
        (self.pixels[at + 2], self.pixels[at + 1], self.pixels[at])
    }

    /// Writes the shot as a BMP when `ROQA_STILLS` names a folder (evidence for a review; never the store).
    pub fn still(&self, name: &str) {
        let Ok(folder) = std::env::var("ROQA_STILLS") else {
            return;
        };
        let mut file = Vec::new();
        file.extend_from_slice(b"BM");
        file.extend_from_slice(&(54 + self.pixels.len() as u32).to_le_bytes());
        file.extend_from_slice(&[0; 4]);
        file.extend_from_slice(&54u32.to_le_bytes());
        file.extend_from_slice(&40u32.to_le_bytes());
        file.extend_from_slice(&(self.width as i32).to_le_bytes());
        file.extend_from_slice(&(-(self.height as i32)).to_le_bytes());
        file.extend_from_slice(&1u16.to_le_bytes());
        file.extend_from_slice(&32u16.to_le_bytes());
        file.extend_from_slice(&[0; 24]);
        file.extend_from_slice(&self.pixels);
        #[expect(
            clippy::disallowed_methods,
            reason = "test-only evidence still, written only when ROQA_STILLS names a folder; never the store"
        )]
        let _ = std::fs::write(format!("{folder}/{name}.bmp"), file);
    }
}
