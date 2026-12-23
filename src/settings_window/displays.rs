use super::*;

pub(super) const HINT: &str = "Choose where ROQA appears";

pub(super) struct Face {
    identity: String,
    primary: bool,
    metadata: String,
}

fn taskbar_note(bar: foot::Bar, hidden: bool, count: usize) -> &'static str {
    match bar {
        foot::Bar::Paused => "Windows taskbar back until ROQA shows",
        foot::Bar::Failed => "ROQA couldn't hide the Windows taskbar",
        foot::Bar::Normal if !hidden => "Windows controls the taskbar",
        foot::Bar::Normal => match count {
            1 => "Windows taskbar hidden on this display",
            2 => "Windows taskbar hidden on both displays",
            _ => "Windows taskbar hidden on all displays",
        },
    }
}

/// Each tile is one native checkbox. Split the available pixels after scaling
/// the gap so fractional DPI never leaves a seam or an uneven outer inset.
fn tile_rect(width: i32, top: i32, scale: f64, count: usize, position: usize) -> RECT {
    let px = |dip| (f64::from(dip) * scale).round() as i32;
    let inset = px(16).min(width / 4);
    let gap = px(12);
    let mut left = inset;
    let mut right = width - inset;
    let paired = count > 1 && right - left >= 2 * px(200) + gap;
    let row = if paired {
        let split = (width - gap) / 2;
        if position.is_multiple_of(2) {
            right = split;
        } else {
            left = split + gap;
        }
        position / 2
    } else {
        position
    };
    let top = top + px(16) + row as i32 * (px(114) + gap);
    RECT {
        left,
        top,
        right,
        bottom: top + px(114),
    }
}

fn measure(dc: HDC, label: &str, width: i32) -> RECT {
    let mut words: Vec<u16> = label.encode_utf16().collect();
    let mut rect = RECT {
        right: width.max(1),
        ..Default::default()
    };
    // SAFETY: initialized text and rectangle on the live layout DC.
    unsafe {
        DrawTextW(
            dc,
            &mut words,
            &mut rect,
            DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
        )
    };
    rect
}

impl SettingsWindow {
    pub(super) fn is_primary_display(&self, index: usize) -> bool {
        let at_origin = |monitor: &Monitor| monitor.rect.x == 0 && monitor.rect.y == 0;
        at_origin(&self.monitors[index])
            && self
                .monitors
                .iter()
                .filter(|monitor| at_origin(monitor))
                .count()
                == 1
    }

    pub(super) fn place_displays(
        &self,
        width: i32,
        top: i32,
        scale: f64,
        dc: HDC,
        geometry: &mut Geometry,
    ) -> Result<i32> {
        let px = |dip| (f64::from(dip) * scale).round() as i32;
        if self.monitors.is_empty() {
            geometry.display_empty = Some(RECT {
                left: px(16),
                right: width - px(16),
                top,
                bottom: top + px(44),
            });
            return Ok(top + px(44));
        }
        let inset = px(16).min(width / 4);
        let mut order: Vec<_> = (0..self.monitors.len()).collect();
        // SAFETY: reads a style bit of our own live Settings dialog.
        let rtl =
            unsafe { GetWindowLongPtrW(self.window, GWL_EXSTYLE) } as u32 & WS_EX_LAYOUTRTL.0 != 0;
        order.sort_by_key(|&index| {
            let r = self.monitors[index].rect;
            (r.y, if rtl { -r.x } else { r.x }, index)
        });
        let mut previous = self.h(NOTCH);
        let mut bottom = top;
        for (position, index) in order.into_iter().enumerate() {
            let rect = tile_rect(width, top, scale, self.monitors.len(), position);
            bottom = rect.bottom;
            let Some(item) = self.items.iter().find(|item| item.id == MONITOR + index) else {
                continue;
            };
            // SAFETY: our own live sibling controls; the order is also the dialog manager's Tab order.
            unsafe {
                SetWindowPos(
                    item.h,
                    Some(previous),
                    rect.left,
                    rect.top,
                    (rect.right - rect.left).max(1),
                    rect.bottom - rect.top,
                    SWP_NOACTIVATE | SWP_NOCOPYBITS,
                )?
            };
            item.row.set((rect.top, rect.bottom));
            previous = item.h;
        }
        // Custom draw indexes by control id, independent of the physical or Tab order.
        geometry.displays = self
            .monitors
            .iter()
            .enumerate()
            .map(|(index, monitor)| Face {
                identity: format!("Display {}", index + 1),
                primary: self.is_primary_display(index),
                metadata: format!(
                    "{} \u{d7} {}   \u{b7}   {}%",
                    monitor.rect.width,
                    monitor.rect.height,
                    monitor.dpi * 100 / 96
                ),
            })
            .collect();
        let note = taskbar_note(self.footer.bar, self.taskbar_hidden(), self.monitors.len());
        let left = inset + px(32);
        let right = width - inset;
        let height = measure(dc, note, right - left).bottom.max(px(22));
        let top = bottom + px(17);
        geometry.display_note = Some((
            RECT {
                left,
                top,
                right,
                bottom: top + height,
            },
            note,
        ));
        Ok(top + height + px(18))
    }
}

pub(super) fn draw(note: &NMCUSTOMDRAW, p: &Paint, face: &Face) {
    let px = |dip| (f64::from(dip) * p.scale).round() as i32;
    let (dc, rect, hwnd) = (note.hdc, note.rc, note.hdr.hwndFrom);
    let on = checked(hwnd);
    let focused = focus_ring(hwnd);
    let surface = if p.pal.contrast {
        p.pal.well
    } else if on {
        p.pal.sel
    } else {
        p.pal.side
    };
    // A small screen beside the words, when there is room for both.
    let pictured = rect.right - rect.left >= px(240);
    let screen = RECT {
        left: rect.left + px(16),
        top: rect.top + px(14),
        right: rect.left + px(72),
        bottom: rect.top + px(52),
    };
    let left = rect.left + px(if pictured { 84 } else { 16 });
    let right = rect.right - px(16);
    let line = |y| RECT {
        left,
        right,
        top: rect.top + px(y - 11),
        bottom: rect.top + px(y + 11),
    };
    let switch = draw::switch_rect(right, rect.bottom - px(32), p.scale);
    // SAFETY: the notification supplies the live paint DC and rectangle.
    unsafe {
        fill(dc, rect, p.pal.card);
        batch_gdi(dc, rect, |batch| {
            let outline = if p.pal.contrast { p.pal.text } else { surface };
            batch.round(rect, px(14), swap(surface), swap(outline));
            if pictured {
                let wall = swap(if on { 0x9fb0bd } else { p.pal.field });
                batch.round(screen, px(8), wall, wall);
                let middle = (screen.left + screen.right) / 2;
                for (top, high, half) in [(screen.top, 6, 9), (screen.bottom - px(10), 6, 14)] {
                    let part = RECT {
                        left: middle - px(half),
                        top,
                        right: middle + px(half),
                        bottom: top + px(high),
                    };
                    batch.round(part, px(3), 0, 0);
                }
            }
            draw::switch(batch, switch, hwnd, on, true, focused, p);
        });
        let mut name = line(22);
        if face.primary {
            SelectObject(dc, p.display_meta.into());
            let stacked = right - left < px(132);
            let tag = if stacked { line(42) } else { name };
            write(dc, "Primary", tag, p.pal.dim, DT_RIGHT | DT_NOPREFIX);
            if !stacked {
                name.right -= px(56);
            }
        }
        SelectObject(dc, p.bold.into());
        write(
            dc,
            &face.identity,
            name,
            p.pal.text,
            DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        SelectObject(dc, p.display_meta.into());
        let meta_y = if face.primary && right - left < px(132) {
            60
        } else {
            46
        };
        write(
            dc,
            &face.metadata,
            line(meta_y),
            p.pal.dim,
            DT_LEFT | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        SelectObject(dc, p.bold.into());
        write(
            dc,
            if on { "On" } else { "Off" },
            RECT {
                left,
                right: switch.left - px(4),
                ..switch
            },
            p.pal.text,
            DT_LEFT | DT_NOPREFIX,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_display_fills_the_group_and_more_wrap_in_reading_order() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let px = |dip| (f64::from(dip) * scale).round() as i32;
            let tile = |width, count, pos| tile_rect(px(width), px(303), scale, count, pos);
            let one = tile(640, 1, 0);
            assert_eq!((one.left, one.right), (px(16), px(624)));
            let [a, b, c] = [0, 1, 2].map(|i| tile(640, 3, i));
            assert_eq!((a.left, a.top, b.right), (one.left, one.top, one.right));
            assert_eq!(b.left - a.right, px(12));
            assert_eq!(a.bottom - a.top, px(114));
            let switch = draw::switch_rect(a.right - px(16), a.bottom - px(32), scale);
            assert_eq!(a.right - switch.right, px(16));
            assert_eq!(switch.right - switch.left, px(40));
            assert_eq!(switch.bottom - switch.top, px(23));
            assert_eq!((c.left, c.top), (a.left, a.bottom + px(12)));
            assert_eq!(tile(320, 2, 1).top, c.top);
        }
    }

    #[test]
    fn taskbar_note_follows_visibility_and_connected_count() {
        use foot::Bar::*;
        assert!(taskbar_note(Normal, true, 1).ends_with("this display"));
        assert!(taskbar_note(Normal, true, 2).ends_with("both displays"));
        assert!(taskbar_note(Normal, true, 3).ends_with("all displays"));
        for bar in [Normal, Failed, Paused] {
            assert!(!taskbar_note(bar, false, 2).contains("hidden"));
        }
    }
}
