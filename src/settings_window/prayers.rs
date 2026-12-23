//! The Prayer pages' two pictures (`design/two-dots`): the five time adjustments side by side, each between a minus
//! and a plus, and this month's record as a dot for every prayer of every day.

use super::*;
use crate::tracking::{Mark, NAMES, PRAYERS};

/// DIPs: the space between two columns, the narrowest column before they take two rows, and one row of them.
const GAP: i32 = 8;
const NARROW: i32 = 88;
const ROW: i32 = 86;
/// The minus and the plus at the two ends of a box.
const STEP: i32 = 28;
/// The month: a prayer's line and the room for its name.
const LINE: i32 = 16;
const NAME: i32 = 68;

/// Which of the five time adjustments the control `id` is.
pub(super) fn shift_of(id: usize) -> Option<usize> {
    id.checked_sub(PSHIFT).filter(|&at| at < PRAYERS)
}

/// The month as painted: where, and each day's five marks.
pub(super) struct Month {
    pub rect: RECT,
    pub days: Vec<[Mark; PRAYERS]>,
}

/// Where the month goes, between `left` and `right` from `y`; `None` without a record.
pub(super) fn month(
    days: &[[Mark; PRAYERS]],
    (left, right): (i32, i32),
    y: i32,
    scale: f64,
) -> Option<Month> {
    let tall = (f64::from(LINE * PRAYERS as i32) * scale).round() as i32;
    (!days.is_empty()).then(|| Month {
        rect: RECT {
            left,
            top: y,
            right,
            bottom: y + tall,
        },
        days: days.to_vec(),
    })
}

/// One prayer a row, one dot a day: full when prayed, a ring when the day passed without it, faint when still to
/// come, lit while its time runs.
pub(super) fn paint_month(dc: HDC, dirty: RECT, month: &Month, p: &Paint) {
    let px = |v: i32| (f64::from(v) * p.scale).round() as i32;
    let r = month.rect;
    let (line, left) = (px(LINE), r.left + px(NAME));
    let pitch = ((r.right - left) / month.days.len().max(1) as i32).min(px(18));
    let across = (pitch - px(2)).min(px(8)).max(2);
    batch_gdi(dc, dirty, |b| {
        for (day, marks) in month.days.iter().enumerate() {
            for (prayer, mark) in marks.iter().enumerate() {
                let x = left + pitch * day as i32;
                let top = r.top + line * prayer as i32 + (line - across) / 2;
                let dot = RECT {
                    left: x,
                    top,
                    right: x + across,
                    bottom: top + across,
                };
                let (fill, ring) = match mark {
                    Mark::Done | Mark::Late => (p.pal.text, p.pal.text),
                    Mark::Missed | Mark::Unrecorded => (p.pal.card, p.pal.dim),
                    Mark::Open => (p.pal.accent, p.pal.accent),
                    Mark::Excused => (p.pal.dim, p.pal.dim),
                    Mark::Later => (p.pal.field, p.pal.field),
                };
                b.round(dot, across / 2, swap(fill), swap(ring));
            }
        }
    });
    // SAFETY: the caller's live page DC and the window's own font.
    unsafe {
        SelectObject(dc, p.font.into());
        for (prayer, name) in NAMES.iter().enumerate() {
            let top = r.top + line * prayer as i32;
            let at = RECT {
                left: r.left,
                top,
                right: left,
                bottom: top + line,
            };
            write(
                dc,
                name,
                at,
                p.pal.dim,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
        }
    }
}

/// The minus (`row` 0) or the plus of a box.
pub(super) fn paint_step(dc: HDC, pick: &pictures::Pick, p: &Paint) {
    // SAFETY: the caller's live page DC and the window's own font.
    unsafe {
        SelectObject(dc, p.bold.into());
        write(
            dc,
            if pick.row == 0 { "\u{2212}" } else { "+" },
            pick.rect,
            if pick.live {
                p.pal.text
            } else {
                p.pal.disabled
            },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
}

/// The five columns: five across, or three and two when narrow. Returns each one's left, top and width.
fn columns((left, right): (i32, i32), y: i32, scale: f64) -> [(i32, i32, i32); PRAYERS] {
    let px = |v: i32| (f64::from(v) * scale).round() as i32;
    let gap = px(GAP);
    let across = |n: i32| (right - left - gap * (n - 1)) / n;
    let n = if across(5) < px(NARROW) { 3 } else { 5 };
    std::array::from_fn(|at| {
        let at = at as i32;
        (
            left + (at % n) * (across(n) + gap),
            y + at / n * px(ROW),
            across(n),
        )
    })
}

impl SettingsWindow {
    /// Lays the five adjustments from `y`: name, time, then the box with a minus and a plus. Returns their height.
    pub(super) fn place_shifts(
        &self,
        sides: (i32, i32),
        y: i32,
        scale: f64,
        geometry: &mut place::Geometry,
    ) -> Result<i32> {
        let px = |v: i32| (f64::from(v) * scale).round() as i32;
        let mut bottom = y;
        for (at, (x, top, width)) in columns(sides, y, scale).into_iter().enumerate() {
            let Some(item) = self.items.iter().find(|item| item.id == PSHIFT + at) else {
                continue;
            };
            let boxed = RECT {
                left: x,
                top: top + px(46),
                right: x + width,
                bottom: top + px(78),
            };
            let put = |h: HWND, left: i32, top: i32, width: i32, tall: i32| -> Result<()> {
                // SAFETY: our own live child. NOCOPYBITS: a moved control repaints itself.
                unsafe {
                    SetWindowPos(
                        h,
                        None,
                        left,
                        top,
                        width.max(1),
                        tall,
                        SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS,
                    )?;
                }
                Ok(())
            };
            put(item.label, x, top + px(2), width, px(20))?;
            put(item.cap, x, top + px(22), width, px(20))?;
            let step = px(STEP);
            put(
                item.h,
                boxed.left + step + px(4),
                boxed.top + px(7),
                width - 2 * step - px(8),
                px(18),
            )?;
            // SAFETY: a scalar query of our own child.
            let live = unsafe { IsWindowEnabled(item.h) }.as_bool();
            for (row, left) in [boxed.left, boxed.right - step].into_iter().enumerate() {
                geometry.picks.push(pictures::Pick {
                    rect: RECT {
                        left,
                        right: left + step,
                        ..boxed
                    },
                    id: item.id,
                    row,
                    chosen: false,
                    live,
                });
            }
            geometry.fields.push(boxed);
            item.row.set((top, boxed.bottom));
            bottom = boxed.bottom;
        }
        Ok(bottom - y + px(10))
    }

    /// A minus or a plus, or the up and down keys in the box: one minute, kept within the range.
    pub(super) fn step_shift(&mut self, id: usize, later: bool) -> Result<()> {
        let Some(at) = shift_of(id) else {
            return Ok(());
        };
        let h = self.h(id);
        // SAFETY: a scalar query of our own child.
        if !unsafe { IsWindowEnabled(h) }.as_bool() {
            return Ok(());
        }
        let (now, _) = parse_shift(&text(h, 4), self.current.prayer_shift[at]);
        let max = i32::from(MAX_SHIFT);
        let next = (i32::from(now) + if later { 1 } else { -1 }).clamp(-max, max);
        set_text(h, &next.to_string())?;
        self.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_five_boxes_wrap_when_narrow_and_a_step_stays_in_range() {
        let wide = columns((0, 600), 0, 1.0);
        assert!(wide.iter().all(|c| c.1 == 0) && wide[4].0 + wide[4].2 <= 600);
        let narrow = columns((0, 300), 0, 1.0);
        assert_eq!(narrow.iter().filter(|c| c.1 == 0).count(), 3);

        let mut window = window_tests::sample(880, 900);
        window.step_shift(PSHIFT + 1, true).expect("a minute later");
        assert_eq!(window.current.prayer_shift[1], 1);
        window.step_shift(PSHIFT + 1, false).expect("and back");
        assert_eq!(window.current.prayer_shift[1], 0);
        for _ in 0..=MAX_SHIFT {
            window.step_shift(PSHIFT, false).expect("earlier");
        }
        assert_eq!(window.current.prayer_shift[0], -MAX_SHIFT);
    }

    #[test]
    fn the_month_takes_room_only_with_a_record() {
        assert!(month(&[], (0, 600), 0, 1.0).is_none());
        let drawn = month(&[[Mark::Done; PRAYERS]; 31], (0, 600), 10, 1.0).expect("a month");
        assert_eq!(drawn.rect.bottom - drawn.rect.top, 80);
    }
}
