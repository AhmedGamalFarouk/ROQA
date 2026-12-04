//! Copy text from the screen. The monitor under the pointer is photographed once (`capture`), shown dimmed as a
//! per-pixel-alpha overlay while the user drags a rectangle (`Snip`), and the chosen part is read offline by
//! `Windows.Media.Ocr` on a short worker (`read`). The picture and the text live in RAM only: nothing is written to
//! disk, the still is dropped when the overlay closes, and the text goes to the clipboard and nowhere else.

use crate::{
    dock,
    graphics::{batch_gdi, dock_label_width},
    layout::Bounds,
    motion::{self, Tween},
    native_window::NativeWindow,
    theme::Palette,
};
use std::sync::{
    Mutex, PoisonError,
    atomic::{AtomicBool, Ordering},
};
/// A COLORREF from an (r, g, b) triple.
fn color((r, g, b): (u8, u8, u8)) -> u32 {
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

use windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::{
        Foundation::{COLORREF, HWND, RECT},
        Graphics::Gdi::{
            AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, BitBlt,
            CAPTUREBLT, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
            DeleteObject, GetDC, ReleaseDC, SRCCOPY, SelectObject, SetDIBitsToDevice,
        },
        System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
        UI::{
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
            WindowsAndMessaging::{
                MSG, ULW_ALPHA, UpdateLayeredWindow, WM_APP, WM_CAPTURECHANGED, WM_LBUTTONDOWN,
                WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP,
            },
        },
    },
};

/// The `WM_HOTKEY` id of Esc while the picker is open (outside the shortcut groups' ids).
pub const ESC: i32 = 0xE5C;
/// Posted to the host when the worker has an answer; the host reads it on every pass.
pub const READY: u32 = WM_APP + 131;
/// How long the result line holds.
pub const HOLD: std::time::Duration = std::time::Duration::from_secs(3);
/// A selection narrower or lower than this (DIPs) does nothing.
const MIN_DIPS: i32 = 8;
/// How much of the screen's own look the dim leaves: 45 parts still, 55 parts body colour.
const DIM_PERCENT: u32 = 55;
const MK_LBUTTON: usize = 1;

/// A picture of part of the screen: opaque BGRA pixels, top row first.
pub struct Still {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
}

fn info(width: i32, height: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// One `BitBlt` of `rect` (screen pixels) into memory. Taken before the overlay shows, so it is never in the shot.
pub fn capture(rect: Bounds) -> Option<Still> {
    let (width, height) = (rect.width, rect.height);
    if width <= 0 || height <= 0 {
        return None;
    }
    // SAFETY: the screen DC, memory DC and DIB are local and released on every path; the bits are copied out before
    // the DIB is deleted.
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let mut bits = std::ptr::null_mut();
        let picture = CreateDIBSection(
            Some(screen),
            &info(width, height),
            DIB_RGB_COLORS,
            &mut bits,
            None,
            0,
        );
        let still = picture.ok().and_then(|picture| {
            let old = SelectObject(memory, picture.into());
            let copied = BitBlt(
                memory,
                0,
                0,
                width,
                height,
                Some(screen),
                rect.x,
                rect.y,
                SRCCOPY | CAPTUREBLT,
            )
            .is_ok();
            let still = copied.then(|| {
                let mut pixels =
                    std::slice::from_raw_parts(bits.cast::<u32>(), (width * height) as usize)
                        .to_vec();
                pixels.iter_mut().for_each(|pixel| *pixel |= 0xFF00_0000);
                Still {
                    width,
                    height,
                    pixels,
                }
            });
            SelectObject(memory, old);
            let _ = DeleteObject(picture.into());
            still
        });
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        still
    }
}

/// The rectangle dragged between two corners, kept inside a `size` picture; `None` when a side is under 8 DIPs.
pub fn selection(a: (i32, i32), b: (i32, i32), size: (i32, i32), dpi: u32) -> Option<Bounds> {
    let (left, right) = (a.0.min(b.0).max(0), a.0.max(b.0).min(size.0));
    let (top, bottom) = (a.1.min(b.1).max(0), a.1.max(b.1).min(size.1));
    let least = dock::px(MIN_DIPS, dpi);
    (right - left >= least && bottom - top >= least).then_some(Bounds {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    })
}

/// A copy of `part` of `still`.
fn crop(still: &Still, part: Bounds) -> Still {
    let mut pixels = Vec::with_capacity((part.width * part.height) as usize);
    for row in part.y..part.y + part.height {
        let start = (row * still.width + part.x) as usize;
        pixels.extend_from_slice(&still.pixels[start..start + part.width as usize]);
    }
    Still {
        width: part.width,
        height: part.height,
        pixels,
    }
}

pub fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

/// What a read came to.
pub enum Outcome {
    Text(String),
    Nothing,
    NoLanguage,
    Failed,
}

impl Outcome {
    /// The pill's line.
    pub fn line(&self) -> String {
        match self {
            Self::Text(text) => match word_count(text) {
                1 => "Copied 1 word.".into(),
                count => format!("Copied {count} words."),
            },
            Self::Nothing => "No text found.".into(),
            Self::NoLanguage => "Add a language in Windows.".into(),
            Self::Failed => "Couldn't read that.".into(),
        }
    }
}

fn recognise(still: &Still) -> Outcome {
    let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() else {
        return Outcome::NoLanguage;
    };
    let fits = |side: i32| OcrEngine::MaxImageDimension().is_ok_and(|max| side as u32 <= max);
    if !fits(still.width) || !fits(still.height) {
        return Outcome::Failed;
    }
    let read = || -> windows::core::Result<String> {
        let bytes: Vec<u8> = still.pixels.iter().flat_map(|p| p.to_le_bytes()).collect();
        let writer = DataWriter::new()?;
        writer.WriteBytes(&bytes)?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Bgra8,
            still.width,
            still.height,
        )?;
        Ok(engine.RecognizeAsync(&bitmap)?.join()?.Text()?.to_string())
    };
    match read() {
        Ok(text) if text.trim().is_empty() => Outcome::Nothing,
        Ok(text) => Outcome::Text(text),
        Err(_) => Outcome::Failed,
    }
}

static BUSY: AtomicBool = AtomicBool::new(false);
static ANSWER: Mutex<Option<Outcome>> = Mutex::new(None);

/// Whether a read is still running.
pub fn busy() -> bool {
    BUSY.load(Ordering::Acquire)
}

/// Reads `still` on a short worker that ends with its answer; the picture goes with it. False when one is running.
pub fn read(host: u32, still: Still) -> bool {
    if BUSY.swap(true, Ordering::AcqRel) {
        return false;
    }
    let spawned = std::thread::Builder::new()
        .name("roqa-ocr".into())
        .spawn(move || {
            // SAFETY: joins this worker to the multithreaded apartment the blocking wait below needs.
            let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
            let outcome = recognise(&still);
            drop(still);
            *ANSWER.lock().unwrap_or_else(PoisonError::into_inner) = Some(outcome);
            BUSY.store(false, Ordering::Release);
            crate::native_window::post_wake(host, READY);
        });
    if spawned.is_err() {
        BUSY.store(false, Ordering::Release);
    }
    spawned.is_ok()
}

/// The finished read's answer, once.
pub fn answer() -> Option<Outcome> {
    ANSWER.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// A pixel dimmed toward `body`.
fn dim(pixel: u32, body: (u8, u8, u8)) -> u32 {
    let mix = |shift: u32, over: u8| {
        let kept = (pixel >> shift) & 0xFF;
        (kept * (100 - DIM_PERCENT) + u32::from(over) * DIM_PERCENT) / 100
    };
    0xFF00_0000 | mix(16, body.0) << 16 | mix(8, body.1) << 8 | mix(0, body.2)
}

/// How much of the pixel at (`x`, `y`) of a `width` x `height` rounded rectangle of corner `radius` is inside it (0 to 1).
fn coverage(x: i32, y: i32, width: i32, height: i32, radius: i32) -> f32 {
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let r = radius as f32;
    let cx = px.clamp(r, width as f32 - r);
    let cy = py.clamp(r, height as f32 - r);
    let outside = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
    (r - outside + 0.5).clamp(0.0, 1.0)
}

/// The undimmed selection with soft corners, blended over the dimmed picture where they cut.
fn patch(still: &Still, dimmed: &[u32], part: Bounds, radius: i32) -> Vec<u32> {
    let mut pixels = crop(still, part).pixels;
    let r = radius.min(part.width / 2).min(part.height / 2);
    for y in 0..part.height {
        for x in 0..part.width {
            if (x >= r && x < part.width - r) || (y >= r && y < part.height - r) {
                continue;
            }
            let cover = coverage(x, y, part.width, part.height, r);
            if cover < 1.0 {
                let under = dimmed[((part.y + y) * still.width + part.x + x) as usize];
                let at = (y * part.width + x) as usize;
                pixels[at] = lerp(under, pixels[at], cover);
            }
        }
    }
    pixels
}

fn lerp(from: u32, to: u32, amount: f32) -> u32 {
    let mix = |shift: u32| {
        let (a, b) = ((from >> shift & 0xFF) as f32, (to >> shift & 0xFF) as f32);
        (a + (b - a) * amount).round() as u32
    };
    0xFF00_0000 | mix(16) << 16 | mix(8) << 8 | mix(0)
}

/// What the pointer did to the overlay.
pub enum Event {
    None,
    /// A drag finished on a real selection: read it.
    Read,
    /// Right click: close.
    Cancel,
}

/// The picker: the dimmed still over one monitor, the dragged rectangle and the pill.
pub struct Snip {
    window: NativeWindow,
    /// The surface it was opened from (the quick links), kept up while the picker is.
    pub owner: Option<HWND>,
    rect: Bounds,
    dpi: u32,
    palette: Palette,
    still: Still,
    dimmed: Vec<u32>,
    from: Option<(i32, i32)>,
    to: (i32, i32),
    reading: bool,
    dirty: bool,
    fade: Tween,
    slide: Tween,
}

impl Snip {
    /// Shows `still` (a picture of `rect`) dimmed, fading in.
    pub fn open(
        rect: Bounds,
        dpi: u32,
        palette: Palette,
        owner: Option<HWND>,
        still: Still,
    ) -> windows::core::Result<Self> {
        let body = (palette.body.0, palette.body.1, palette.body.2);
        let dimmed = still.pixels.iter().map(|&pixel| dim(pixel, body)).collect();
        let window = NativeWindow::create_overlay("ROQA Screen Text", owner)?;
        let mut snip = Self {
            window,
            owner,
            rect,
            dpi,
            palette,
            still,
            dimmed,
            from: None,
            to: (0, 0),
            reading: false,
            dirty: false,
            fade: Tween::rest(0.0),
            slide: Tween::rest(0.0),
        };
        snip.paint()?;
        snip.set_alpha(0);
        snip.window.show();
        snip.fade
            .retarget(1.0, motion::HOVER_IN_TIME, motion::SETTLE);
        snip.slide.retarget(1.0, motion::PAGE_TIME, motion::SLIDE);
        Ok(snip)
    }

    pub fn reading(&self) -> bool {
        self.reading
    }

    fn line(&self) -> &'static str {
        if self.reading {
            "Reading."
        } else {
            "Drag over the text."
        }
    }

    /// Changes only how solid the whole picture is.
    fn set_alpha(&self, alpha: u8) {
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        // SAFETY: our own live layered window; no new picture, only the blend changes.
        let _ = unsafe {
            UpdateLayeredWindow(
                self.window.0,
                None,
                None,
                None,
                None,
                None,
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        };
    }

    /// One frame: the fade, then the picture when it changed or the pill still slides. True while either runs.
    pub fn frame(&mut self, now: std::time::Instant) -> windows::core::Result<bool> {
        let fading = self.fade.running(now);
        if fading || self.fade.value(now) < 1.0 {
            self.set_alpha((255.0 * self.fade.value(now)) as u8);
        }
        let sliding = self.slide.running(now);
        if self.dirty || sliding {
            self.dirty = false;
            self.paint_at(self.slide.value(now))?;
        }
        Ok(fading || sliding)
    }

    fn paint(&mut self) -> windows::core::Result<()> {
        self.paint_at(self.slide.value(std::time::Instant::now()))
    }

    fn paint_at(&self, slide: f32) -> windows::core::Result<()> {
        let size = (self.rect.width, self.rect.height);
        let part = self
            .from
            .and_then(|from| selection(from, self.to, size, self.dpi));
        let text = self.line();
        let scale = |dips: i32| dock::px(dips, self.dpi);
        let (width, height) = (
            dock_label_width(text, self.dpi).unwrap_or(scale(160)),
            scale(36),
        );
        let rise = (scale(16) + height) as f32 * (1.0 - slide);
        let pill = RECT {
            left: (size.0 - width) / 2,
            top: scale(16) - rise as i32,
            right: (size.0 - width) / 2 + width,
            bottom: scale(16) - rise as i32 + height,
        };
        let body = (
            self.palette.body.0,
            self.palette.body.1,
            self.palette.body.2,
        );
        self.window.present(self.rect, |dc, _| {
            let bits = info(size.0, size.1);
            // SAFETY: both pixel buffers hold exactly the sizes the headers say and outlive the calls.
            unsafe {
                SetDIBitsToDevice(
                    dc,
                    0,
                    0,
                    size.0 as u32,
                    size.1 as u32,
                    0,
                    0,
                    0,
                    size.1 as u32,
                    self.dimmed.as_ptr().cast(),
                    &bits,
                    DIB_RGB_COLORS,
                );
                if let Some(part) = part {
                    let patch = patch(&self.still, &self.dimmed, part, scale(14));
                    SetDIBitsToDevice(
                        dc,
                        part.x,
                        part.y,
                        part.width as u32,
                        part.height as u32,
                        0,
                        0,
                        0,
                        part.height as u32,
                        patch.as_ptr().cast(),
                        &info(part.width, part.height),
                        DIB_RGB_COLORS,
                    );
                }
            }
            batch_gdi(dc, pill, |draw| {
                draw.round(pill, height / 2, color(body), color(body));
                let mut label = pill;
                label.left += scale(24);
                label.right -= scale(24);
                draw.title(
                    label,
                    text,
                    13.0 * self.dpi as f32 / 96.0,
                    color(self.palette.ink),
                );
            });
        })
    }

    /// Mouse messages for the overlay; true when this was one of its own.
    pub fn message(&mut self, message: &MSG) -> Option<Event> {
        if message.hwnd != self.window.0 {
            return None;
        }
        let at = (
            i32::from(message.lParam.0 as i16),
            i32::from((message.lParam.0 >> 16) as i16),
        );
        let size = (self.rect.width, self.rect.height);
        let mut event = Event::None;
        match message.message {
            WM_LBUTTONDOWN if !self.reading => {
                self.from = Some(at);
                self.to = at;
                self.dirty = true;
                // SAFETY: captures the pointer for our own live window until release.
                unsafe {
                    SetCapture(self.window.0);
                }
            }
            WM_MOUSEMOVE if self.from.is_some() && !self.reading => {
                if message.wParam.0 & MK_LBUTTON == 0 {
                    self.from = None; // the release was lost
                } else {
                    self.to = at;
                }
                self.dirty = true;
            }
            WM_LBUTTONUP if self.from.is_some() && !self.reading => {
                // SAFETY: releases this thread's capture; harmless when it is already gone.
                let _ = unsafe { ReleaseCapture() };
                self.to = at;
                if self
                    .from
                    .and_then(|from| selection(from, at, size, self.dpi))
                    .is_some()
                {
                    self.reading = true;
                    event = Event::Read;
                } else {
                    self.from = None;
                }
                self.dirty = true;
            }
            WM_CAPTURECHANGED if !self.reading => {
                self.from = None;
                self.dirty = true;
            }
            WM_RBUTTONUP => event = Event::Cancel,
            _ => {}
        }
        Some(event)
    }

    /// A copy of the selected part, for the worker.
    pub fn selected(&self) -> Option<Still> {
        let size = (self.rect.width, self.rect.height);
        let part = selection(self.from?, self.to, size, self.dpi)?;
        Some(crop(&self.still, part))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selection_stays_on_the_monitor_and_tiny_ones_are_nothing() {
        let size = (1920, 1080);
        assert_eq!(
            selection((100, 100), (10, 40), size, 96),
            Some(Bounds {
                x: 10,
                y: 40,
                width: 90,
                height: 60
            })
        );
        // Dragged off every edge: clamped to the picture.
        assert_eq!(
            selection((-50, -50), (3000, 2000), size, 96),
            Some(Bounds {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080
            })
        );
        assert_eq!(selection((10, 10), (17, 300), size, 96), None, "7 px wide");
        assert!(selection((10, 10), (18, 18), size, 96).is_some());
        // 8 DIPs are 16 px at 200%.
        assert_eq!(selection((10, 10), (20, 300), size, 192), None);
    }

    #[test]
    fn words_are_counted_and_each_outcome_has_its_line() {
        assert_eq!(word_count("  two\nwords  and three "), 4);
        assert_eq!(Outcome::Text("one".into()).line(), "Copied 1 word.");
        assert_eq!(Outcome::Text("a b c".into()).line(), "Copied 3 words.");
        assert_eq!(Outcome::Nothing.line(), "No text found.");
        assert_eq!(Outcome::NoLanguage.line(), "Add a language in Windows.");
        assert_eq!(Outcome::Failed.line(), "Couldn't read that.");
    }

    #[test]
    fn the_dim_leaves_alpha_and_pulls_toward_the_body() {
        assert_eq!(dim(0xFFFF_FFFF, (0, 0, 0)), 0xFF72_7272);
        assert_eq!(dim(0xFF12_3456, (0x12, 0x34, 0x56)), 0xFF12_3456);
    }

    #[test]
    fn corners_are_soft_and_the_middle_is_whole() {
        assert_eq!(coverage(50, 30, 100, 60, 14), 1.0);
        assert_eq!(coverage(0, 0, 100, 60, 14), 0.0);
        let edge = coverage(3, 4, 100, 60, 14);
        assert!(edge > 0.0 && edge < 1.0, "{edge}");
    }

    #[test]
    fn the_selection_patch_is_the_still_with_soft_corners_over_the_dim() {
        let still = Still {
            width: 40,
            height: 40,
            pixels: vec![0xFFFF_FFFF; 1600],
        };
        let dimmed = vec![0xFF00_0000; 1600];
        let part = Bounds {
            x: 5,
            y: 5,
            width: 30,
            height: 30,
        };
        let pixels = patch(&still, &dimmed, part, 10);
        assert_eq!(pixels.len(), 900);
        assert_eq!(pixels[15 * 30 + 15], 0xFFFF_FFFF, "inside is undimmed");
        assert_eq!(pixels[0], 0xFF00_0000, "the very corner is the dim");
        assert_eq!(crop(&still, part).pixels.len(), 900);
    }
}
