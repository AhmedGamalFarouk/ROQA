//! The Now page (`design/one-place`): three readings that are always there, then a row for each thing that is on. The
//! paint, the pointer and the keyboard all read `parts`.

use super::*;

/// What Now holds besides the time, the date and the water: its Weather and Prayer readings, while their tabs are on,
/// and the rows of what is on, in `Row` order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct On {
    pub weather: bool,
    pub prayer: bool,
    pub rows: [bool; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Song,
    Timer,
    /// One within the hour.
    Reminder,
}

/// A part of the page that can be pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Weather,
    Prayer,
    /// The glasses' reading, which only shows.
    Water,
    /// One glass more.
    Add,
    Row(Row),
    /// A row's first button (0, pause or play) or its second (1).
    Press(Row, usize),
}

pub type Rect = (f32, f32, f32, f32);

/// The readings' own widths; a missing one gives its room to the others in proportion.
const READINGS: [f32; 3] = [88.0, 136.0, 112.0];
/// From one row to the next.
const PITCH: f32 = ROW_H + GUTTER;

/// The page's height in DIPs.
pub fn height(on: On) -> u16 {
    let rows = on.rows.iter().filter(|&&row| row).count();
    (NOTCH_EXPANDED.height + PITCH * rows as f32) as u16
}

/// Every part in reading order, a button after the row or the reading it lies on.
pub fn parts(on: On) -> Vec<(Rect, Part)> {
    let mut parts = Vec::new();
    let shown = [on.weather, on.prayer, true];
    let widths = || READINGS.into_iter().zip(shown).filter(|&(_, shown)| shown);
    let gaps = GUTTER * (widths().count() - 1) as f32;
    let grow = (CONTENT - gaps) / widths().map(|(width, _)| width).sum::<f32>();
    let mut x = PAD;
    for ((width, shown), part) in
        READINGS
            .into_iter()
            .zip(shown)
            .zip([Part::Weather, Part::Prayer, Part::Water])
    {
        if shown {
            parts.push(((x, ROW_Y, width * grow, ROW_H), part));
            x += width * grow + GUTTER;
        }
    }
    // Its round button keeps 4 from the end of the glasses' capsule, as the rows' buttons do.
    parts.push(((PAD + CONTENT - 32.0, ROW_Y + 4.0, 28.0, 28.0), Part::Add));
    let rows = [Row::Song, Row::Timer, Row::Reminder];
    let rows = rows.into_iter().zip(on.rows).filter(|&(_, shown)| shown);
    for (index, (row, _)) in rows.enumerate() {
        let y = THIRD_Y + PITCH * index as f32;
        parts.push(((PAD, y, CONTENT, ROW_H), Part::Row(row)));
        if row != Row::Reminder {
            parts.push(((292.0, y + 4.0, 44.0, 28.0), Part::Press(row, 0)));
            parts.push(((344.0, y + 4.0, 28.0, 28.0), Part::Press(row, 1)));
        }
    }
    parts
}

/// The part under a window point: the button before the row it lies on. None closed.
pub fn part_at(window: i32, dpi: u32, progress: f32, at: (i32, i32), on: On) -> Option<Part> {
    let under = |&(rect, _): &(Rect, Part)| {
        let target = scaled_bounds(rect, dpi);
        on_slot(target, window, dpi, progress, false, at.0, at.1)
    };
    parts(on).into_iter().rfind(under).map(|(_, part)| part)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: On = On {
        weather: true,
        prayer: true,
        rows: [true; 3],
    };

    fn place(on: On, wanted: Part) -> Option<Rect> {
        let found = parts(on).into_iter().find(|&(_, part)| part == wanted);
        found.map(|(rect, _)| rect)
    }

    #[test]
    fn the_readings_stand_where_the_pictures_have_them_and_share_a_missing_ones_room() {
        assert_eq!(place(ALL, Part::Weather), Some((24.0, 104.0, 88.0, 36.0)));
        assert_eq!(place(ALL, Part::Prayer), Some((120.0, 104.0, 136.0, 36.0)));
        assert_eq!(place(ALL, Part::Water), Some((264.0, 104.0, 112.0, 36.0)));
        assert_eq!(place(ALL, Part::Add), Some((344.0, 108.0, 28.0, 28.0)));
        for (weather, prayer) in [(true, false), (false, true), (false, false)] {
            let on = On {
                weather,
                prayer,
                ..ALL
            };
            let (x, _, w, _) = place(on, Part::Water).expect("always there");
            assert!((x + w - 376.0).abs() < 0.01, "to the right margin");
            assert_eq!(place(on, Part::Add), place(ALL, Part::Add));
        }
    }

    #[test]
    fn each_thing_that_is_on_adds_a_row_and_a_button_wins_over_its_row() {
        assert_eq!(height(On::default()), 164);
        assert_eq!(height(ALL), 164 + 3 * 44);
        let timer = On {
            rows: [false, true, false],
            ..ALL
        };
        assert_eq!(height(timer), 208);
        // The timer's row alone takes the first place.
        let row = Part::Row(Row::Timer);
        assert_eq!(place(timer, row), Some((24.0, 148.0, 352.0, 36.0)));
        assert_eq!(place(ALL, row), Some((24.0, 192.0, 352.0, 36.0)));
        // Body x 40..440 at 100 %.
        let at = |x, y| part_at(480, 96, 1.0, (x, y), ALL);
        assert_eq!(at(100, 160), Some(Part::Row(Row::Song)));
        assert_eq!(at(340, 160), Some(Part::Press(Row::Song, 0)));
        assert_eq!(at(390, 204), Some(Part::Press(Row::Timer, 1)));
        assert_eq!(at(390, 250), Some(Part::Row(Row::Reminder)));
        assert_eq!(at(390, 120), Some(Part::Add));
        assert_eq!(at(320, 120), Some(Part::Water));
        assert_eq!(at(156, 120), None, "between two readings");
        assert_eq!(part_at(480, 96, 0.5, (100, 160), ALL), None, "opening");
    }
}
