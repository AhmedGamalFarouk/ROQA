//! The Now page (`design/one-place`) in the places `layout::now` gives, all but its number, which is the notch's own
//! clock; and the Media page while nothing plays.

use super::*;
use crate::{
    layout::now::{self, Part, Row},
    theme::TextSurface::{Body, Raised},
};

/// A row's words: their left edge, and the right one that keeps them clear of its buttons.
const WORDS: (f32, f32) = (64.0, 278.0);
/// A timer row's figures and its line where the label leaves them this place, the line's end and its weight.
const FIGURES_X: f32 = 112.0;
const LINE: (f32, f32) = (168.0, 276.0);
const WEIGHT: lines::Weight = (3.0, 8.0);

pub(super) fn now_page(g: &Page, scene: &NotchScene, art: Option<&ID2D1Bitmap1>) -> Result<()> {
    let Some(today) = scene.today else {
        return Ok(());
    };
    g.words(&today.date)?;
    g.text(
        &today.under,
        &g.fitted(&today.under, g.font(BODY, NORMAL, LEAD), BESIDE_W)?,
        g.at(BESIDE_X, 72.0, BESIDE_W, 18.0),
        g.text_ink(SECONDARY, Body),
    )?;
    for ((x, y, w, h), part) in now::parts(scene.on) {
        let place = g.at(x, y, w, h);
        if let Part::Press(row, index) = part {
            let paused = match row {
                Row::Song => scene.track.is_none_or(|track| !track.playing),
                _ => scene.timer.is_some_and(|view| view.paused),
            };
            let glyph = match (index, row) {
                (0, _) if paused => Glyph::TransportPlay,
                (0, _) => Glyph::TransportPause,
                (_, Row::Song) => Glyph::Next,
                _ => Glyph::Close,
            };
            // A player can refuse a control, as on the Media page.
            let on = row != Row::Song
                || scene
                    .track
                    .is_some_and(|track| track.controls[PLAY_PAUSE + index]);
            let main = row == Row::Song && index == 0 && on;
            press(g, place, (glyph, main, on), wash(scene, part))?;
            continue;
        }
        g.choice(place, part == Part::Add, Stand::Rest)?;
        if wash(scene, part) > 0.0 {
            g.faded(wash(scene, part))
                .choice(place, false, Stand::Hover)?;
        }
        match part {
            Part::Weather => {
                let view = scene.weather.filter(|view| view.message.is_none());
                let (icon, temp) = view.map_or((Default::default(), "--"), |view| {
                    (view.icon, view.temp.as_str())
                });
                reading(g, (x, y, w), (Glyph::weather(icon), None), ("", temp))?;
            }
            Part::Prayer => {
                let view = scene.prayer.filter(|view| view.message.is_none());
                let said = view.map_or(("Prayer", ""), |view| {
                    (
                        view.next.as_str(),
                        crate::prayer_tab::split_half(&view.at).0,
                    )
                });
                reading(g, (x, y, w), (Glyph::Prayer, None), said)?;
            }
            Part::Water => {
                let water = with_alpha(g.p.signal(Signal::Water), g.reveal);
                let count = format!("{}/{}", today.drank, today.goal);
                // The round button takes the end of the capsule.
                let room = (x, y, w - 30.0);
                reading(g, room, (Glyph::Glass, Some(water)), ("", &count))?;
            }
            Part::Add => glyph_in(g, Glyph::Add, place, 14.0, g.icon(1.0))?,
            Part::Row(Row::Song) => song_row(g, scene, art, y)?,
            Part::Row(Row::Timer) => timer_row(g, scene, y)?,
            Part::Row(Row::Reminder) => {
                row_words(g, Glyph::Bell, "Reminder", y)?;
                g.text(
                    scene.reminder.unwrap_or_default(),
                    &g.font(LABEL, NORMAL, TRAIL),
                    g.at(262.0, y, 98.0, h),
                    g.text_ink(SECONDARY, Raised),
                )?;
            }
            Part::Press(..) => {}
        }
    }
    Ok(())
}

/// How much of the pointer's light lies on `part`.
fn wash(scene: &NotchScene, part: Part) -> f32 {
    scene
        .over
        .filter(|&over| over == part)
        .map_or(0.0, |_| scene.line_wash)
}

/// One of the three readings in the capsule from `x`, `y`: its icon with its dot in its own colour, then its words and
/// its figures, centred together in `w`.
fn reading(
    g: &Page,
    (x, y, w): (f32, f32, f32),
    (glyph, dot): (Glyph, Option<D2D1_COLOR_F>),
    (words, figures): (&str, &str),
) -> Result<()> {
    let font = g.font(LABEL, SEMI, LEAD);
    let said = text_width(words, &font)? / g.scale;
    let gap = if words.is_empty() || figures.is_empty() {
        0.0
    } else {
        6.0
    };
    let left = x + (w - 26.0 - said - gap - figures_width(g, figures)?) / 2.0;
    glyphs::draw_lit(
        g.context,
        g.at(left, y + 9.0, 18.0, 18.0),
        glyph,
        g.icon(SECONDARY),
        dot,
    )?;
    let left = left + 26.0;
    g.text(
        words,
        &font,
        g.at(left, y, said + 1.0, layout::ROW_H),
        g.text_ink(1.0, Raised),
    )?;
    let at = (left + said + gap, y + 12.5);
    g.number(figures, numerals::SMALL, at, 1.0).map(drop)
}

/// How wide `Page::number` sets `text` in the small figures, in DIPs.
fn figures_width(g: &Page, text: &str) -> Result<f32> {
    if numerals::draws(text) {
        return Ok(numerals::SMALL.width(text));
    }
    let font = g.display(numerals::SMALL.height, SEMI, LEAD);
    Ok(text_width(text, &font)? / g.scale)
}

/// A row's icon and its name. Returns where the name ends, in DIPs from the body's corner.
fn row_words(g: &Page, glyph: Glyph, name: &str, y: f32) -> Result<f32> {
    glyph_in(
        g,
        glyph,
        g.at(34.0, y + 9.0, 18.0, 18.0),
        18.0,
        g.icon(STRONG),
    )?;
    let font = g.font(LABEL, SEMI, LEAD);
    let wide = (text_width(name, &font)? / g.scale).min(WORDS.1 - WORDS.0);
    g.text(
        name,
        &font,
        g.at(WORDS.0, y, wide + 1.0, layout::ROW_H),
        g.text_ink(1.0, Raised),
    )?;
    Ok(WORDS.0 + wide)
}

/// The song's row: its cover, its title and as much of the artist as fits after it.
fn song_row(g: &Page, scene: &NotchScene, art: Option<&ID2D1Bitmap1>, y: f32) -> Result<()> {
    let Some(track) = scene.track else {
        return Ok(());
    };
    let dim = if track.playing { 1.0 } else { SECONDARY };
    if let (Some((_, pixels)), Some(bitmap)) = (scene.art, art) {
        let cover = rounded(g.at(30.0, y + 6.0, 24.0, 24.0), 7.0 * g.scale);
        fill_art(g.context, &cover, pixels.width, bitmap, dim * g.reveal)?;
    } else {
        let place = g.at(34.0, y + 9.0, 18.0, 18.0);
        glyph_in(g, Glyph::Music, place, 18.0, g.icon(STRONG))?;
    }
    let mut left = WORDS.0;
    for (text, weight, strength) in [
        (&track.title, SEMI, dim),
        (&track.artist, NORMAL, SECONDARY),
    ] {
        let room = WORDS.1 - left;
        // The letter or two that fit after a long title would say nothing.
        if text.is_empty() || room < 30.0 {
            continue;
        }
        // Each in its own width, so that Arabic, which starts at the right, stays beside the rest.
        let font = g.font(LABEL, weight, LEAD);
        let wide = (text_width(text, &font)? / g.scale + 1.0).min(room);
        g.text(
            text,
            &font,
            g.at(left, y, wide, layout::ROW_H),
            g.text_ink(strength, Raised),
        )?;
        left += wide + 5.0;
    }
    Ok(())
}

/// The timer's row: what it is, the time left and its line. A stopwatch has no end, so no line.
fn timer_row(g: &Page, scene: &NotchScene, y: f32) -> Result<()> {
    let Some(view) = scene.timer else {
        return Ok(());
    };
    let glyph = if view.cycle.is_some() {
        Glyph::Focus
    } else {
        Glyph::Timer
    };
    let name = match view.cycle {
        _ if view.watch => "Stopwatch",
        Some((at, _)) if at % 2 == 0 => "Focus",
        // "Short break, paused": its dimmed figures and its button say the rest.
        Some(_) => view.label.split(',').next().unwrap_or_default(),
        None => "Timer",
    };
    let x = (row_words(g, glyph, name, y)? + 10.0).max(FIGURES_X);
    let time = view.panel.split(' ').next().unwrap_or_default();
    let strength = if view.paused { SECONDARY } else { 1.0 };
    g.number(time, numerals::SMALL, (x, y + 12.5), strength)?;
    if view.watch {
        return Ok(());
    }
    // The figures at their widest, so that a second moves nothing.
    let widest = time.replace(|c: char| c.is_ascii_digit(), "4");
    let from = (x + figures_width(g, &widest)? + 14.0).max(LINE.0);
    let place = (from, y + layout::ROW_H / 2.0, LINE.1 - from);
    g.amount(place, view.elapsed(), WEIGHT, !view.paused)
}

/// A row's button. The page's `main` one is solid ink; one that can do nothing now is dimmed.
fn press(
    g: &Page,
    place: D2D_RECT_F,
    (glyph, main, on): (Glyph, bool, bool),
    wash: f32,
) -> Result<()> {
    let size = if matches!(glyph, Glyph::TransportPlay | Glyph::TransportPause) {
        16.0
    } else {
        14.0
    };
    if main {
        let (fill, ink) = g.p.main_button();
        g.fill(place, None, with_alpha(fill, g.reveal))?;
        return glyph_in(g, glyph, place, size, with_alpha(ink, g.reveal));
    }
    let (stand, dim) = if on {
        (Stand::Rest, 1.0)
    } else {
        (Stand::Disabled, DISABLED)
    };
    g.surface(place, None, SELECTED * dim, stand)?;
    if on && wash > 0.0 {
        g.faded(wash).choice(place, false, Stand::Hover)?;
    }
    let ink = g.p.icon_ink(dim, g.reveal, Raised, !on);
    glyph_in(g, glyph, place, size, tint(ink))
}

/// The Media page with nothing playing: the sound can still be set here.
pub(super) fn silent_page(g: &Page, scene: &NotchScene) -> Result<()> {
    let (x, y, side, _) = layout::MEDIA_COVER;
    let tile = g.at(x, y, side, side);
    g.tile(tile)?;
    glyph_in(g, Glyph::Music, tile, 24.0, g.icon(SECONDARY))?;
    let left = layout::MEDIA_COLUMN;
    let room = layout::NOTCH_EXPANDED.width - layout::PAD - left;
    g.text(
        "Nothing playing",
        &g.font(TITLE, SEMI, LEAD),
        g.at(left, 58.0, room, 20.0),
        g.text_ink(1.0, Body),
    )?;
    let line = scene.status.unwrap_or("Play a song in any app.");
    g.text(
        line,
        &g.fitted(line, g.font(BODY, NORMAL, LEAD), room)?,
        g.at(left, 79.0, room, 16.0),
        g.text_ink(SECONDARY, Body),
    )?;
    media::volume_row(g.context, scene, g.body, g.p)
}
