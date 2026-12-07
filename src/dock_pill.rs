//! The return pill: a small draggable capsule on each monitor while the dock is hidden by its Hide button or
//! shortcut. A click brings the dock back; a drag moves the pill (its spot is kept for the session only). Each
//! pill is a per-pixel-alpha overlay (`NativeWindow::present`), so its edge is anti-aliased, and it is event
//! driven: it paints on creation and on a hover, press or drag change, never on a timer.
use crate::{
    dock::px,
    graphics::{Glyph, draw_settings_glyph, round_gdi},
    layout::Bounds,
    native_window::NativeWindow,
    theme::{Palette, Rgb},
};
use windows::Win32::{
    Foundation::{POINT, RECT},
    UI::{
        Controls::WM_MOUSELEAVE,
        Input::KeyboardAndMouse::{
            GetCapture, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
        },
        WindowsAndMessaging::{MSG, WM_CAPTURECHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE},
    },
};

const WIDTH: i32 = 48;
const HEIGHT: i32 = 24;
/// How far in from the work area's bottom edge the pill first sits.
const INSET: i32 = 8;
/// Pointer travel before a press becomes a drag instead of a click.
const DRAG: i32 = 4;
/// `WM_MOUSEMOVE`'s key-state bit for the left button.
const MK_LBUTTON: usize = 0x0001;

struct Held {
    /// The pointer and the pill where the press landed.
    from: POINT,
    origin: (i32, i32),
    dragging: bool,
}

struct Pill {
    window: NativeWindow,
    monitor: String,
    dpi: u32,
    work: Bounds,
    at: Bounds,
    hovered: bool,
    tracking: bool,
    held: Option<Held>,
}

#[derive(Default)]
pub struct Pills {
    pills: Vec<Pill>,
    /// Where each monitor's pill was left, top-left in pixels.
    spots: Vec<(String, (i32, i32))>,
}

fn color((r, g, b): Rgb) -> u32 {
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

/// The pill at `dpi` with its top-left at `spot` (or the bottom centre of `work` without one), kept inside `work`.
fn place(work: Bounds, dpi: u32, spot: Option<(i32, i32)>) -> Bounds {
    let (width, height) = (px(WIDTH, dpi), px(HEIGHT, dpi));
    let (x, y) = spot.unwrap_or((
        work.x + (work.width - width) / 2,
        work.y + work.height - height - px(INSET, dpi),
    ));
    Bounds {
        x: x.clamp(work.x, (work.x + work.width - width).max(work.x)),
        y: y.clamp(work.y, (work.y + work.height - height).max(work.y)),
        width,
        height,
    }
}

impl Pill {
    fn repaint(&self, palette: &Palette) {
        let active = self.hovered || self.held.is_some();
        let _ = self.window.present(self.at, |dc, rect| {
            let body = palette.body;
            let (fill, ink) = if active {
                (palette.ink, palette.on_ink)
            } else {
                ((body.0, body.1, body.2), palette.ink)
            };
            round_gdi(dc, rect, rect.bottom / 2, color(fill), color(fill));
            let side = px(16, self.dpi);
            let (left, top) = ((rect.right - side) / 2, (rect.bottom - side) / 2);
            let glyph = RECT {
                left,
                top,
                right: left + side,
                bottom: top + side,
            };
            draw_settings_glyph(dc, glyph, Glyph::Chevron, color(ink));
        });
    }

    fn track(&mut self) {
        if self.tracking {
            return;
        }
        let mut request = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: self.window.0,
            ..Default::default()
        };
        // SAFETY: requests one leave notification for this owned live HWND.
        self.tracking = unsafe { TrackMouseEvent(&mut request) }.is_ok();
    }
}

impl Pills {
    /// Makes one pill per `(device, work area, dpi)` wanted and drops the rest; empty removes them all.
    pub fn sync(&mut self, want: &[(String, Bounds, u32)], palette: &Palette) {
        self.pills
            .retain(|pill| want.iter().any(|(device, ..)| *device == pill.monitor));
        for (device, work, dpi) in want {
            let spot = self.spots.iter().find(|s| s.0 == *device).map(|s| s.1);
            let at = place(*work, *dpi, spot);
            if let Some(pill) = self.pills.iter_mut().find(|p| p.monitor == *device) {
                if (pill.work, pill.dpi) != (*work, *dpi) {
                    (pill.work, pill.dpi, pill.at) = (*work, *dpi, at);
                    let _ = pill.window.resize(at);
                }
                pill.repaint(palette);
                continue;
            }
            let Ok(window) = NativeWindow::create_overlay("ROQA Dock Pill", None) else {
                continue;
            };
            let pill = Pill {
                window,
                monitor: device.clone(),
                dpi: *dpi,
                work: *work,
                at,
                hovered: false,
                tracking: false,
                held: None,
            };
            pill.repaint(palette);
            pill.window.show();
            self.pills.push(pill);
        }
    }

    /// A mouse message for a pill: `None` when it is not one, `Some(true)` for a click (the dock should return).
    pub fn message(&mut self, message: &MSG, palette: &Palette) -> Option<bool> {
        let index = self.pills.iter().position(|p| p.window.0 == message.hwnd)?;
        let pill = &mut self.pills[index];
        match message.message {
            WM_LBUTTONDOWN => {
                pill.held = Some(Held {
                    from: message.pt,
                    origin: (pill.at.x, pill.at.y),
                    dragging: false,
                });
                // SAFETY: capture belongs to our live pill until release or cancellation.
                unsafe {
                    SetCapture(pill.window.0);
                }
                pill.repaint(palette);
            }
            // The release was lost: drop the press, as the capture would take every move over ROQA.
            WM_MOUSEMOVE if pill.held.is_some() && message.wParam.0 & MK_LBUTTON == 0 => {
                pill.held = None;
                // SAFETY: releases this thread's pointer capture; harmless if it is already gone.
                unsafe {
                    if GetCapture() == pill.window.0 {
                        let _ = ReleaseCapture();
                    }
                }
                pill.repaint(palette);
            }
            WM_MOUSEMOVE => {
                if let Some(held) = &mut pill.held {
                    let (dx, dy) = (message.pt.x - held.from.x, message.pt.y - held.from.y);
                    held.dragging |= dx.abs().max(dy.abs()) > px(DRAG, pill.dpi);
                    if held.dragging {
                        let spot = (held.origin.0 + dx, held.origin.1 + dy);
                        pill.at = place(pill.work, pill.dpi, Some(spot));
                        let _ = pill.window.resize(pill.at);
                    }
                } else if !pill.hovered {
                    pill.hovered = true;
                    pill.repaint(palette);
                }
                pill.track();
            }
            WM_MOUSELEAVE => {
                pill.tracking = false;
                if pill.hovered {
                    pill.hovered = false;
                    pill.repaint(palette);
                }
            }
            WM_LBUTTONUP => {
                let Some(held) = pill.held.take() else {
                    return Some(false);
                };
                // SAFETY: releases this thread's pointer capture; harmless if it is already gone.
                unsafe {
                    if GetCapture() == pill.window.0 {
                        let _ = ReleaseCapture();
                    }
                }
                if held.dragging {
                    let spot = (pill.at.x, pill.at.y);
                    let device = pill.monitor.clone();
                    pill.repaint(palette);
                    self.spots.retain(|s| s.0 != device);
                    self.spots.push((device, spot));
                    return Some(false);
                }
                return Some(true);
            }
            WM_CAPTURECHANGED => pill.held = None,
            _ => return None,
        }
        Some(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const WORK: Bounds = Bounds {
        x: 1920,
        y: 0,
        width: 1920,
        height: 1040,
    };

    #[test]
    fn the_first_spot_is_the_bottom_centre_and_a_spot_is_kept_inside_the_work_area() {
        let first = place(WORK, 96, None);
        assert_eq!(
            (first.x, first.y, first.width, first.height),
            (1920 + (1920 - 48) / 2, 1040 - 24 - 8, 48, 24)
        );
        // Dragged off the monitor's far corner: pulled back in on both axes.
        let out = place(WORK, 96, Some((9999, -50)));
        assert_eq!((out.x, out.y), (1920 + 1920 - 48, 0));
        let scaled = place(WORK, 144, Some((0, 5000)));
        assert_eq!((scaled.x, scaled.y + scaled.height), (1920, 1040));
    }
}
