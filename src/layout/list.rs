//! The Shelf page's two lists (Files and Copied) in DIPs from the body's corner: a tool row, then up to `ROWS_SHOWN`
//! rows of 36; a longer list scrolls by whole rows. Shared by painting, pointer hits and keyboard focus.
use super::*;

/// How many rows show at once; `shelf::MAX` items wait at most.
pub const ROWS_SHOWN: usize = 6;
const TOP: f32 = 96.0;
const ROW: f32 = 36.0;
const TOOL_Y: f32 = 54.0;
const TOOL_H: f32 = 32.0;
/// The scroll track at the content's right edge, 8 clear of the rows.
pub const LIST_TRACK: (f32, f32, f32, f32) = (372.0, TOP + 4.0, 4.0, ROW * ROWS_SHOWN as f32 - 8.0);

/// The page's height for a list of `count`; an empty one shows its drop tile.
pub fn list_height(count: usize) -> u16 {
    match count {
        0 => 196,
        _ => (TOP + ROW * count.min(ROWS_SHOWN) as f32) as u16 + 20,
    }
}

/// The page's height while a file is over the notch.
pub const TAKING_HEIGHT: u16 = 184;
/// The two places a file over the notch can go: kept, the larger one (anywhere else keeps it too), or `share`.
pub fn shelf_place(dpi: u32, share: bool) -> Bounds {
    let (x, width) = if share { (260.0, 116.0) } else { (PAD, 228.0) };
    scaled_bounds((x, 56.0, width, 96.0), dpi)
}
/// Whether a window point is on Share. The notch may still be opening: it answers as it will be when open.
pub fn on_share(window_width: i32, dpi: u32, media: bool, (x, y): (i32, i32)) -> bool {
    on_slot(shelf_place(dpi, true), window_width, dpi, 1.0, media, x, y)
}

/// The Files | Copied switch; `index` 0 is Files, 1 is Copied.
pub fn shelf_switch(dpi: u32, index: usize) -> Bounds {
    scaled_bounds((PAD + 80.0 * index as f32, TOOL_Y, 80.0, TOOL_H), dpi)
}
/// Which half of the switch (0 Files, 1 Copied) a window point is on.
pub fn shelf_switch_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    (x, y): (i32, i32),
) -> Option<usize> {
    (0..2).find(|&index| {
        let half = shelf_switch(dpi, index);
        on_slot(half, window_width, dpi, progress, media, x, y)
    })
}

/// The Files tools: Undo beside the switch while a removal can come back, Add at the right end.
pub fn shelf_action(dpi: u32, undo: bool) -> Bounds {
    let x = if undo { 200.0 } else { 344.0 };
    scaled_bounds((x, TOOL_Y, TOOL_H, TOOL_H), dpi)
}
pub fn shelf_action_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    (x, y): (i32, i32),
    undo: bool,
) -> bool {
    let slot = shelf_action(dpi, undo);
    on_slot(slot, window_width, dpi, progress, media, x, y)
}
/// The "Drag all N" chip, left of Add.
pub fn shelf_take_all(dpi: u32) -> Bounds {
    scaled_bounds((240.0, TOOL_Y, 96.0, TOOL_H), dpi)
}

/// The Copied tools: Pause/Resume steady at the right end, Clear (only with clips) left of it.
pub fn copied_button(dpi: u32, pause: bool) -> Bounds {
    let x = if pause { 304.0 } else { 224.0 };
    scaled_bounds((x, TOOL_Y, 72.0, TOOL_H), dpi)
}
pub fn copied_button_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    (x, y): (i32, i32),
    pause: bool,
) -> bool {
    let slot = copied_button(dpi, pause);
    on_slot(slot, window_width, dpi, progress, media, x, y)
}

/// The empty list's dashed drop tile; on Files it is the add target too.
pub fn shelf_zone(dpi: u32) -> Bounds {
    scaled_bounds((PAD, ROW_Y, CONTENT, 68.0), dpi)
}

/// Row `slot` (0 is the first one showing) of a list of `count`; a scrolling list gives its track room.
pub fn list_row(slot: usize, count: usize, dpi: u32) -> Bounds {
    let width = CONTENT - if count > ROWS_SHOWN { 12.0 } else { 0.0 };
    scaled_bounds((PAD, TOP + ROW * slot as f32, width, ROW), dpi)
}
/// The row's Remove target, or with `share` its Share target left of that. Both stay put when the list starts to
/// scroll.
pub fn list_remove(slot: usize, dpi: u32, share: bool) -> Bounds {
    let x = if share { 292.0 } else { 326.0 };
    scaled_bounds((x, TOP + ROW * slot as f32, 32.0, ROW), dpi)
}

/// The row under a window point among a list of `count` (0 for the empty tile); none while the panel is closed.
pub fn list_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    count: usize,
    (x, y): (i32, i32),
) -> Option<usize> {
    let on = |slot| on_slot(slot, window_width, dpi, progress, media, x, y);
    if count == 0 {
        return on(shelf_zone(dpi)).then_some(0);
    }
    (0..count.min(ROWS_SHOWN)).find(|&slot| on(list_row(slot, count, dpi)))
}
/// The row whose Remove (or Share) target is under a window point.
pub fn list_remove_at(
    window_width: i32,
    dpi: u32,
    progress: f32,
    media: bool,
    share: bool,
    (x, y): (i32, i32),
) -> Option<usize> {
    (0..ROWS_SHOWN).find(|&slot| {
        let target = list_remove(slot, dpi, share);
        on_slot(target, window_width, dpi, progress, media, x, y)
    })
}

/// The scroll thumb on `LIST_TRACK` with `top` the first row showing; none when every row fits.
pub fn list_thumb(top: usize, count: usize) -> Option<(f32, f32, f32, f32)> {
    let (x, y, w, h) = LIST_TRACK;
    (count > ROWS_SHOWN).then(|| {
        let each = h / count as f32;
        (x, y + each * top as f32, w, each * ROWS_SHOWN as f32)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apart(a: Bounds, b: Bounds) -> bool {
        a.x + a.width <= b.x
            || b.x + b.width <= a.x
            || a.y + a.height <= b.y
            || b.y + b.height <= a.y
    }

    #[test]
    fn a_dropped_file_is_shared_on_share_and_kept_everywhere_else() {
        for dpi in [96, 120, 144, 192, 240] {
            let width = scaled(NOTCH_WINDOW.0 as f32, dpi);
            let left = notch_body(width, dpi, notch_shape(1.0, false)).left;
            let centre = |b: Bounds| (left + b.x + b.width / 2, b.y + b.height / 2);
            let [keep, share] = [false, true].map(|share| shelf_place(dpi, share));
            assert!(apart(keep, share), "dpi {dpi}");
            assert!(on_share(width, dpi, false, centre(share)), "dpi {dpi}");
            assert!(!on_share(width, dpi, false, centre(keep)), "dpi {dpi}");
            assert!(
                !on_share(width, dpi, false, (left + keep.x, 2)),
                "dpi {dpi}"
            );
        }
    }

    #[test]
    fn each_row_and_its_two_targets_answer_their_own_centre() {
        for dpi in [96, 120, 144, 192, 240] {
            let width = scaled(NOTCH_WINDOW.0 as f32, dpi);
            let left = notch_body(width, dpi, notch_shape(1.0, false)).left;
            let centre = |b: Bounds| (left + b.x + b.width / 2, b.y + b.height / 2);
            for slot in 0..ROWS_SHOWN {
                let at = centre(list_row(slot, 12, dpi));
                assert_eq!(list_at(width, dpi, 1.0, false, 12, at), Some(slot));
                assert_eq!(list_remove_at(width, dpi, 1.0, false, false, at), None);
                for share in [false, true] {
                    let at = centre(list_remove(slot, dpi, share));
                    assert_eq!(list_at(width, dpi, 1.0, false, 12, at), Some(slot));
                    let hit = |share| list_remove_at(width, dpi, 1.0, false, share, at);
                    assert_eq!((hit(share), hit(!share)), (Some(slot), None), "{dpi}");
                }
                assert_eq!(list_at(width, dpi, 0.0, false, 12, at), None, "closed");
            }
            let past = centre(list_row(3, 3, dpi));
            assert_eq!(
                list_at(width, dpi, 1.0, false, 3, past),
                None,
                "3 rows only"
            );
        }
    }

    #[test]
    fn the_tools_never_overlap_and_everything_stays_inside_the_margins() {
        for dpi in [96, 120, 144, 192, 240] {
            let switch = [shelf_switch(dpi, 0), shelf_switch(dpi, 1)];
            let files = [
                shelf_action(dpi, true),
                shelf_take_all(dpi),
                shelf_action(dpi, false),
            ];
            let copied = [copied_button(dpi, false), copied_button(dpi, true)];
            for tools in [&files[..], &copied[..]] {
                let row: Vec<_> = switch.iter().chain(tools).copied().collect();
                assert!(row.windows(2).all(|pair| apart(pair[0], pair[1])), "{dpi}");
                assert!(row.iter().all(|&tool| apart(tool, list_row(0, 3, dpi))));
            }
            let edges = |b: Bounds| (b.x, b.x + b.width);
            let content = (scaled(PAD, dpi), scaled(PAD + CONTENT, dpi));
            assert_eq!(edges(list_row(0, 3, dpi)), content);
            assert_eq!(edges(shelf_zone(dpi)), content);
            assert_eq!((switch[0].x, edges(files[2]).1), content);
            let track = scaled_bounds(LIST_TRACK, dpi);
            assert_eq!(edges(track).1, content.1);
            assert!(apart(track, list_row(0, 12, dpi)));
        }
    }

    #[test]
    fn six_rows_show_and_the_thumb_reaches_both_ends() {
        assert_eq!((list_height(3), list_height(6)), (224, 332));
        assert_eq!(list_height(12), 332);
        assert_eq!(list_thumb(0, 6), None);
        let (_, top, _, height) = LIST_TRACK;
        let (_, first, _, _) = list_thumb(0, 12).unwrap();
        let (_, last, _, size) = list_thumb(6, 12).unwrap();
        assert_eq!(first, top);
        assert!((last + size - (top + height)).abs() < 0.01);
    }
}
