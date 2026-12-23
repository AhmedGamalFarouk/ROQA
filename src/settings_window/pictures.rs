//! The choices that are things you see (`design/two-dots`, "Settings shows pictures"): the themes, the dock's
//! style and Nuqta's home, drawn as small screens above their list. A click picks the row in that list, which
//! stays for the keyboard.

use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;

/// Posted by the page to the dialog: `wParam` is the list's id, `lParam` the row clicked.
pub(super) const PICK: u32 = WM_APP + 69;

/// A desktop behind the small screens.
const WALL: u32 = 0x9fb0bd;

/// One picture: where it is (with its name under it), the list and row it stands for, and whether it is chosen.
#[derive(Clone, Copy)]
pub(super) struct Pick {
    pub rect: RECT,
    pub id: usize,
    pub row: usize,
    pub chosen: bool,
    /// Its list takes a choice; a greyed one dims its pictures.
    pub live: bool,
}

/// How tall the pictures above list `id` are in DIPs, and how many there are; `None` for a list without any.
pub(super) fn room(id: usize) -> Option<(i32, i32)> {
    match id {
        THEME => Some((92, Theme::ALL.len() as i32)),
        DOCKSTYLE => Some((96, DockStyle::ALL.len() as i32)),
        mascot::MASCOT_HOME => Some((96, 2)),
        _ => None,
    }
}

/// The pictures of list `id` side by side between `left` and `right`, from `y`.
pub(super) fn place(
    id: usize,
    (left, right): (i32, i32),
    y: i32,
    scale: f64,
    (current, live): (&Settings, bool),
) -> impl Iterator<Item = Pick> {
    let px = move |v: i32| (f64::from(v) * scale).round() as i32;
    let (height, count) = room(id).unwrap_or((0, 0));
    let chosen = match id {
        THEME => Theme::ALL.iter().position(|&t| t == current.theme),
        DOCKSTYLE => DockStyle::ALL.iter().position(|&s| s == current.dock_style),
        _ => Some(usize::from(current.mascot_dock)),
    };
    let gap = px(12);
    let width = (right - left - gap * (count - 1).max(0)) / count.max(1);
    (0..count).map(move |row| {
        let x = left + row * (width + gap);
        let row = row as usize;
        Pick {
            rect: RECT {
                left: x,
                top: y + px(8),
                right: x + width,
                bottom: y + px(height - 6),
            },
            id,
            row,
            chosen: chosen == Some(row),
            live,
        }
    })
}

/// The list and row under (`x`, `y`) of the page.
pub(super) fn hit(picks: &[Pick], x: i32, y: i32) -> Option<(usize, usize)> {
    picks
        .iter()
        .find(|p| {
            (p.rect.left..p.rect.right).contains(&x) && (p.rect.top..p.rect.bottom).contains(&y)
        })
        .map(|p| (p.id, p.row))
}

/// Draws one picture and its name.
pub(super) fn paint(dc: HDC, dirty: RECT, pick: &Pick, p: &Paint, theme: Theme) {
    if prayers::shift_of(pick.id).is_some() {
        return prayers::paint_step(dc, pick, p);
    }
    let px = |v: i32| (f64::from(v) * p.scale).round() as i32;
    let r = pick.rect;
    // The screen, inset so its ring stays inside the pick.
    let screen = RECT {
        left: r.left + px(3),
        top: r.top + px(3),
        right: r.right - px(3),
        bottom: r.bottom - px(22),
    };
    let shown = match pick.id {
        THEME => Theme::ALL[pick.row],
        _ => theme,
    };
    let body = shown.palette().body;
    let body = u32::from(body.0) << 16 | u32::from(body.1) << 8 | u32::from(body.2);
    let lamp = shown.palette().accent;
    let lamp = u32::from(lamp.0) << 16 | u32::from(lamp.1) << 8 | u32::from(lamp.2);
    let middle = (screen.left + screen.right) / 2;
    let at = |left: i32, top: i32, right: i32, bottom: i32| RECT {
        left,
        top,
        right,
        bottom,
    };
    batch_gdi(dc, dirty, |b| {
        let round = |rect: RECT, radius: i32, colour: u32| {
            b.round(rect, radius, swap(colour), swap(colour));
        };
        let out = |rect: RECT, by: i32| {
            at(
                rect.left - by,
                rect.top - by,
                rect.right + by,
                rect.bottom + by,
            )
        };
        if pick.chosen && pick.live {
            round(out(screen, px(3)), px(13), p.pal.accent);
            round(out(screen, px(1)), px(11), p.pal.card);
        }
        round(screen, px(10), if pick.live { WALL } else { p.pal.sel });
        // Nuqta: a drop of the theme with its two dots.
        let nuqta = |x: i32, y: i32| {
            round(
                at(x - px(10), y - px(10), x + px(10), y + px(10)),
                px(10),
                body,
            );
            for side in [-4, 4] {
                let (x, half) = (x + px(side), px(2));
                round(at(x - half, y - half, x + half, y + half), half, lamp);
            }
        };
        // The notch hangs from the top edge, the attached dock stands on the bottom one: one side of each is square.
        let notch = |half: i32| {
            let edge = at(
                middle - half,
                screen.top,
                middle + half,
                screen.top + px(10),
            );
            round(edge, px(5), body);
            round(
                at(edge.left, edge.top, edge.right, edge.top + px(5)),
                0,
                body,
            );
        };
        let dock = |lift: i32| {
            let half = (screen.right - screen.left) / 5;
            let bottom = screen.bottom - lift;
            let bar = at(middle - half, bottom - px(12), middle + half, bottom);
            round(bar, px(6), body);
            if lift == 0 {
                round(at(bar.left, bottom - px(6), bar.right, bottom), 0, body);
            }
            bar.top
        };
        match (pick.id, pick.row) {
            (THEME, _) => {
                notch(px(17));
                nuqta(middle, screen.top + px(16));
            }
            (DOCKSTYLE, row) => {
                notch(px(22));
                dock(if DockStyle::ALL[row] == DockStyle::Floating {
                    px(6)
                } else {
                    0
                });
            }
            (_, 0) => {
                notch(px(30));
                nuqta(middle, screen.top + px(16));
            }
            _ => {
                let top = dock(px(6));
                nuqta(middle, top - px(8));
            }
        }
    });
    let name = match pick.id {
        THEME => Theme::ALL[pick.row].label(),
        DOCKSTYLE => DockStyle::ALL[pick.row].label(),
        _ => ["In the notch", "On the dock"][pick.row],
    };
    let under = at(r.left, r.bottom - px(19), r.right, r.bottom);
    let ink = match (pick.live, pick.chosen) {
        (false, _) => p.pal.disabled,
        (true, true) => p.pal.text,
        (true, false) => p.pal.dim,
    };
    // SAFETY: the caller's live page DC and the window's own font.
    unsafe {
        SelectObject(dc, p.font.into());
        write(
            dc,
            name,
            under,
            ink,
            DT_CENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
    }
}

impl SettingsWindow {
    /// A picture was clicked: the same as picking its row in the list. A greyed list takes nothing.
    pub(super) fn pick_picture(&mut self, id: usize, row: usize) -> Result<()> {
        if prayers::shift_of(id).is_some() {
            return self.step_shift(id, row == 1);
        }
        let combo = self.h(id);
        // SAFETY: a scalar query of our own child.
        if !unsafe { IsWindowEnabled(combo) }.as_bool() {
            return Ok(());
        }
        select(combo, Some(row));
        if id == mascot::MASCOT_HOME {
            self.call_mascot();
        }
        self.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_on_a_picture_picks_that_row_of_its_list() {
        let picks: Vec<_> =
            place(DOCKSTYLE, (18, 618), 0, 1.0, (&Settings::default(), true)).collect();
        assert_eq!(picks.iter().filter(|p| p.chosen).count(), 1);
        let second = picks[1].rect;
        assert_eq!(hit(&picks, second.left, second.top), Some((DOCKSTYLE, 1)));
        assert_eq!(hit(&picks, second.left - 1, second.top), None, "the gap");

        let mut window = window_tests::sample(880, 900);
        window.pick_picture(THEME, 2).expect("the theme is picked");
        assert_eq!(window.current.theme, Theme::ALL[2]);
    }
}
