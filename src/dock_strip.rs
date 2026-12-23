//! The dock's widget strip (`cook/design/dock-widget-group.md`, style A): the Group button's tiles in a panel of
//! their own above the dock, drawn and hit-tested by the dock's own layout (`dock::span`, `draw_button`). A separate
//! per-pixel-alpha window, not activating and not in Alt+Tab; it exists only while the group is open.
use crate::{
    dock::{self, Button, Buttons, Hit},
    graphics::{Canvas, DockScene, Graphics, Readings},
    layout::Bounds,
    motion::{self, Tween},
    native_window::NativeWindow,
    theme::Palette,
};
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT},
        UI::{
            Controls::WM_MOUSELEAVE,
            Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent},
            WindowsAndMessaging::{
                GetCursorPos, MSG, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN,
                WM_RBUTTONUP,
            },
        },
    },
    core::{Result, w},
};

/// The strip's bottom edge sits this far above the dock's top edge, and keeps this margin from the work area.
const GAP_DIPS: i32 = 8;
/// How far the strip rises while it opens.
const RISE_DIPS: i32 = 8;
/// How the strip's window answers a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Ignored,
    Consumed,
    /// The pointer moved onto this tile.
    Over(Button),
    /// A click released on this tile.
    Press(Button),
}

/// The tiles that fit and where the strip goes (window pixels on the dock's monitor): bottom edge `GAP_DIPS` above
/// the dock's top, centred on `centre` and clamped inside `work` with the same margin. Tiles that do not fit drop
/// from the end (the dock's own rule); `None` when none are left.
pub fn layout(
    tiles: [bool; 5],
    (rtl, order): (bool, [u8; 6]),
    (dock, centre, work, dpi): (Bounds, i32, Bounds, u32),
) -> Option<(Buttons, Bounds)> {
    let margin = dock::px(GAP_DIPS, dpi);
    let mut buttons = Buttons {
        rtl,
        order,
        ..Buttons::of([false; 8])
    };
    buttons.widgets[..5].copy_from_slice(&tiles);
    let width = |buttons| dock::strip_width_px(buttons, dpi);
    for index in order.into_iter().rev().map(usize::from).filter(|&i| i < 5) {
        if width(buttons) <= (work.width - 2 * margin).max(1) {
            break;
        }
        buttons.widgets[index] = false;
    }
    if !buttons.widgets.contains(&true) {
        return None;
    }
    let (width, height) = (width(buttons), dock::px(dock::HEIGHT_DIPS, dpi));
    Some((
        buttons,
        Bounds {
            x: (centre - width / 2).clamp(
                work.x + margin,
                (work.x + work.width - margin - width).max(work.x + margin),
            ),
            y: (dock.y - margin - height).max(work.y + margin),
            width,
            height,
        },
    ))
}

pub struct Strip {
    window: NativeWindow,
    canvas: Canvas,
    /// The dock this strip belongs to.
    pub dock: HWND,
    /// Where it rests (the window rises into it while it opens).
    pub bounds: Bounds,
    dpi: u32,
    buttons: Buttons,
    hover: Option<Button>,
    glow: [Tween; 5],
    /// 0 closed, 1 open: the rise and the fade.
    show: Tween,
    closing: bool,
    /// Something changed since the last frame (a reading, a hover).
    dirty: bool,
    /// Shown after the first frame, so no empty capsule flashes.
    visible: bool,
    pub close_at: Option<Instant>,
}
impl Strip {
    pub fn open(
        graphics: &Graphics,
        palette: Palette,
        dock: HWND,
        (buttons, bounds, dpi): (Buttons, Bounds, u32),
    ) -> Result<Self> {
        let window = NativeWindow::create_hidden(bounds, w!("ROQA Dock Group"))?;
        let canvas = Canvas::create(
            graphics,
            window.0,
            Bounds {
                x: 0,
                y: 0,
                ..bounds
            },
            palette,
        )?;
        let mut show = Tween::rest(0.0);
        show.retarget(1.0, motion::PAGE_TIME, motion::SLIDE);
        Ok(Self {
            window,
            canvas,
            dock,
            bounds,
            dpi,
            buttons,
            hover: None,
            glow: std::array::from_fn(|_| Tween::rest(0.0)),
            show,
            closing: false,
            dirty: true,
            visible: false,
            close_at: None,
        })
    }
    /// Where a tile's card is centred (screen x).
    pub fn centre_of(&self, button: Button) -> i32 {
        let (left, width) = dock::span(
            self.buttons,
            self.bounds.width,
            self.dpi,
            Hit::Button(button),
        );
        self.bounds.x + left + width / 2
    }
    pub fn closing(&self) -> bool {
        self.closing
    }
    /// Fades out in the settle curve, with no rise; false to bring it back while it still shows.
    pub fn set_open(&mut self, open: bool) {
        self.closing = !open;
        let (time, curve) = if open {
            (motion::PAGE_TIME, motion::SLIDE)
        } else {
            (motion::SETTLE_TIME, motion::SETTLE)
        };
        self.show.retarget(f32::from(open), time, curve);
        self.dirty = true;
    }
    /// Closed and faded out: drop it.
    pub fn gone(&self, now: Instant) -> bool {
        self.closing && !self.show.running(now)
    }
    pub fn running(&self, now: Instant) -> bool {
        self.show.running(now) || self.glow.iter().any(|glow| glow.running(now))
    }
    /// A repaint is wanted next frame (a reading changed).
    pub fn touch(&mut self) {
        self.dirty = true;
    }
    /// The pointer is over the strip's window (its padding too).
    pub fn under_pointer(&self) -> bool {
        let mut at = POINT::default();
        // SAFETY: only scalar cursor coordinates are read.
        let read = unsafe { GetCursorPos(&mut at).is_ok() };
        read && (self.bounds.x..self.bounds.x + self.bounds.width).contains(&at.x)
            && (self.bounds.y..self.bounds.y + self.bounds.height).contains(&at.y)
    }
    /// One frame when something moves or changed; the window rises to its place while it opens.
    pub fn paint(&mut self, readings: &Readings, now: Instant) -> Result<()> {
        if !self.dirty && !self.running(now) && !readings.running(now) && !self.canvas.glass_ready()
        {
            return Ok(());
        }
        self.dirty = false;
        // A run that began at a mouse message starts its clock at its first frame (`Tween::restart`).
        self.show.restart(now);
        self.glow.iter_mut().for_each(|glow| glow.restart(now));
        let shown = self.show.value(now);
        let rise = if self.closing || motion::calm() {
            0
        } else {
            (dock::px(RISE_DIPS, self.dpi) as f32 * (1.0 - shown)).round() as i32
        };
        self.window.resize(Bounds {
            y: self.bounds.y + rise,
            ..self.bounds
        })?;
        self.canvas.set_opacity(shown.clamp(0.0, 1.0))?;
        self.canvas.paint_strip(&DockScene {
            marker: None,
            slots: Vec::new(),
            layout: self.buttons,
            buttons: Button::WIDGETS[..5]
                .iter()
                .filter(|button| self.buttons.on(**button))
                .map(|&button| {
                    (
                        button,
                        button.widget().map_or(0.0, |at| self.glow[at].value(now)),
                    )
                })
                .collect(),
            widget_readings: readings,
            inside: 1.0,
            dpi: self.dpi,
            attached: false,
            slide: 0,
            magnify: false,
            group: 0.0,
        })?;
        if !std::mem::replace(&mut self.visible, true) {
            self.window.show();
        }
        Ok(())
    }
    fn hover_to(&mut self, hover: Option<Button>) {
        if hover == self.hover {
            return;
        }
        for (at, glow) in self.glow.iter_mut().enumerate() {
            let on = hover.and_then(Button::widget) == Some(at);
            let (time, curve) = if on {
                (motion::POP_TIME, motion::POP)
            } else {
                (motion::SETTLE_TIME, motion::SETTLE)
            };
            glow.retarget(f32::from(on), time, curve);
        }
        self.hover = hover;
        self.dirty = true;
    }
    fn tile_at(&self, lparam: LPARAM) -> Option<Button> {
        let x = i32::from(lparam.0 as i16);
        match dock::hit_at(self.buttons, x, self.bounds.width, self.dpi, 0) {
            Some(Hit::Button(button)) => Some(button),
            _ => None,
        }
    }
    /// A mouse message for the strip's window; anything for another window is `Ignored`.
    pub fn message(&mut self, message: &MSG) -> Event {
        if message.hwnd != self.window.0 {
            return Event::Ignored;
        }
        match message.message {
            WM_MOUSEMOVE => {
                // SAFETY: registers one leave notification for this live window.
                let _ = unsafe {
                    TrackMouseEvent(&mut TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.window.0,
                        dwHoverTime: 0,
                    })
                };
                let over = self.tile_at(message.lParam);
                let changed = over != self.hover;
                self.hover_to(over);
                match over {
                    Some(button) if changed => Event::Over(button),
                    _ => Event::Consumed,
                }
            }
            WM_MOUSELEAVE => {
                self.hover_to(None);
                Event::Consumed
            }
            WM_LBUTTONUP => self
                .tile_at(message.lParam)
                .map_or(Event::Consumed, Event::Press),
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_RBUTTONUP => Event::Consumed,
            _ => Event::Ignored,
        }
    }
}

/// How long the pointer may be off the button and the open group before it closes.
pub const LEAVE: Duration = Duration::from_millis(180);

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(x: i32, width: i32) -> Bounds {
        Bounds {
            x,
            y: 0,
            width,
            height: 1040,
        }
    }
    fn dock_at(work: Bounds, dpi: u32) -> Bounds {
        let height = dock::px(dock::HEIGHT_DIPS, dpi);
        Bounds {
            x: work.x + work.width / 2 - 100,
            y: work.y + work.height - dock::px(12, dpi) - height,
            width: 200,
            height,
        }
    }

    #[test]
    fn the_strip_sits_above_the_dock_inside_a_second_monitors_work_area() {
        for dpi in [96, 144] {
            let work = monitor(1920, 1920);
            let dock = dock_at(work, dpi);
            // Near the left edge, the middle and the right edge of the second monitor.
            for centre in [work.x + 5, work.x + 960, work.x + work.width - 5] {
                let (buttons, strip) =
                    layout([true; 5], (false, dock::ORDER), (dock, centre, work, dpi))
                        .expect("fits");
                assert_eq!(buttons.widgets, [true, true, true, true, true, false]);
                let margin = dock::px(GAP_DIPS, dpi);
                assert!(
                    strip.x >= work.x + margin
                        && strip.x + strip.width <= work.x + work.width - margin
                );
                assert_eq!(strip.y + strip.height, dock.y - margin);
                assert_eq!(strip.height, dock::px(dock::HEIGHT_DIPS, dpi));
            }
        }
    }

    #[test]
    fn tiles_that_do_not_fit_drop_from_the_end_and_none_means_no_strip() {
        let work = monitor(0, 400);
        let dock = dock_at(work, 96);
        let (buttons, strip) =
            layout([true; 5], (false, dock::ORDER), (dock, 200, work, 96)).expect("some fit");
        assert!(buttons.widgets[0] && !buttons.widgets[4]);
        assert!(strip.width <= work.width - 2 * dock::px(GAP_DIPS, 96));
        assert!(layout([false; 5], (false, dock::ORDER), (dock, 200, work, 96)).is_none());
        assert!(
            layout(
                [true; 5],
                (false, dock::ORDER),
                (dock, 20, monitor(0, 30), 96)
            )
            .is_none()
        );
    }

    #[test]
    fn the_strip_balances_both_edges_for_every_widget_combination() {
        let work = monitor(0, 1920);
        for dpi in [96, 120, 144, 192] {
            for rtl in [false, true] {
                for mask in 1..32 {
                    let tiles = std::array::from_fn(|i| mask & (1 << i) != 0);
                    let (buttons, strip) = layout(
                        tiles,
                        (rtl, dock::ORDER),
                        (dock_at(work, dpi), 960, work, dpi),
                    )
                    .unwrap();
                    let mut left = strip.width;
                    let mut right = 0;
                    for button in Button::WIDGETS.into_iter().filter(|&b| buttons.on(b)) {
                        let hit = Hit::Button(button);
                        let (x, width) = dock::span(buttons, strip.width, dpi, hit);
                        left = left.min(x);
                        right = right.max(x + width);
                        assert_eq!(
                            dock::hit_at(buttons, x + width / 2, strip.width, dpi, 0),
                            Some(hit)
                        );
                    }
                    assert_eq!(left, strip.width - right);
                }
            }
        }
    }

    #[test]
    fn every_tile_hits_its_own_cell_in_both_directions() {
        for rtl in [false, true] {
            let work = monitor(0, 1920);
            let (buttons, strip) = layout(
                [true, false, true, true, false],
                (rtl, dock::ORDER),
                (dock_at(work, 96), 960, work, 96),
            )
            .expect("fits");
            let order: Vec<Button> = (0..dock::cell_count(buttons, 0))
                .filter_map(|cell| match dock::cell(buttons, 0, cell) {
                    Some(Hit::Button(button)) => Some(button),
                    _ => None,
                })
                .collect();
            assert_eq!(order, [Button::Weather, Button::Calendar, Button::Water]);
            for button in order {
                let (left, width) = dock::span(buttons, strip.width, 96, Hit::Button(button));
                assert_eq!(
                    dock::hit_at(buttons, left + width / 2, strip.width, 96, 0),
                    Some(Hit::Button(button))
                );
            }
        }
    }
}
