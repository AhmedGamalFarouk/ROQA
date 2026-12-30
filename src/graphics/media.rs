//! The Media page: its plan (cover, words, times, chips and volume row) and the Direct2D drawing of it; then what the
//! closed notch needs for its system readings.

use super::*;
use crate::theme::Stand;
use windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT_MEDIUM;

/// The closed pill's next prayer: its text now, the widest it gets before the next change of wording, and how far in
/// it is (0 to 1).
#[derive(Clone, Copy)]
pub struct NextPrayer<'a> {
    pub text: &'a str,
    pub widest: &'a str,
    pub shown: f32,
}

pub(super) fn next_font(scale: f32) -> Font {
    Font {
        family: TEXT_FONT,
        size: 12.5 * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_TRAILING,
    }
}

/// `time` as wide as this format gets ("44:44 pm" for "9:41 pm"), so nothing beside it moves each minute.
pub(super) fn widest_time(time: &str) -> String {
    let mut widest: String = time
        .chars()
        .map(|c| if c.is_ascii_digit() { '4' } else { c })
        .collect();
    if widest.find(':') == Some(1) {
        widest.insert(0, '4');
    }
    widest
}

/// The pill's side margins in DIPs, clear of the Keep awake mark or battery bolt at the left and the privacy dots at
/// the right (`tab_art::draw_awake`, `draw_low`, `draw_privacy`).
pub(super) fn pill_margins(privacy: [f32; 4], low: bool) -> (f32, f32) {
    let [mic, cam, muted, awake] = privacy;
    let left = if low || awake > 0.0 { 32.0 } else { 16.0 };
    let right = if mic.max(muted) > 0.0 {
        32.0
    } else if cam > 0.0 {
        23.0
    } else {
        14.0
    };
    (left, right)
}

/// The output button at the volume row's end (`layout::output_button` is the click target): an 18 headphones glyph
/// in secondary ink, primary over a raised circle on hover. It reveals with the panel's other rows.
fn output_button(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    p: &Palette,
) -> Result<()> {
    let reveal = motion::reveal(scene.progress);
    if scene.output.is_none() || reveal <= 0.0 {
        return Ok(());
    }
    let scale = scene.dpi as f32 / 96.0;
    let button = layout::output_button(scene.dpi);
    let cell = D2D_RECT_F {
        left: body.left + button.x as f32,
        top: body.top + button.y as f32,
        right: body.left + (button.x + button.width) as f32,
        bottom: body.top + (button.y + button.height) as f32,
    };
    let wash = scene.line_wash;
    if wash > 0.0 {
        let side = 28.0 * scale;
        let disc = pixel_square(
            (cell.left + cell.right - side) / 2.0,
            (cell.top + cell.bottom - side) / 2.0,
            side,
        );
        let over = (HOVER, Stand::Hover);
        face::surface(
            context,
            p,
            &rounded(disc, side / 2.0),
            over,
            (wash * reveal, scale),
        )?;
    }
    let strength = SECONDARY + (1.0 - SECONDARY) * wash;
    let size = (18.0 * scale).round();
    let glyph = pixel_square(
        ((cell.left + cell.right - size) / 2.0).round(),
        ((cell.top + cell.bottom - size) / 2.0).round(),
        size,
    );
    let ink = with_alpha(p.ink, p.ink_alpha(strength * reveal));
    glyphs::draw(context, glyph, Glyph::Headphones, ink)
}

/// The system capsule's wings either side of the pill's centre (`sysbar.rs`), the next prayer in place of the network's: the left one ends `gap` DIP (28 or
/// more, past the clock) before the centre, the right one starts `gap` after it, so the clock and the eyes never move. Labels, arrows and the unit are
/// secondary, values primary, 8 DIP between items. It also records the capsule's width from the widest readings,
/// so the pill never breathes as digits change.
pub(super) fn sysbar_wings(
    context: &ID2D1DeviceContext,
    (view, next): (&crate::sysbar::View, Option<NextPrayer>),
    body: &D2D_RECT_F,
    (scale, gap, mark): (f32, f32, f32),
    alpha: f32,
    p: &Palette,
) -> Result<()> {
    let font = Font {
        family: TEXT_FONT,
        size: BODY * scale,
        weight: DWRITE_FONT_WEIGHT_NORMAL,
        designator: 1.0,
        align: DWRITE_TEXT_ALIGNMENT_LEADING,
    };
    let mut widest = 0.0f32;
    let next_widest = next.map(|next| next.widest);
    for text in crate::sysbar::WIDEST.into_iter().chain(next_widest) {
        widest = widest.max(text_width(text, &font)? / scale);
    }
    layout::set_sysbar_width((2.0 * (gap + widest + 14.0 + mark)).ceil() as u16);
    if alpha <= 0.0 {
        return Ok(());
    }
    // (text, or an arrow down/up for `None`, its ink, the gap after it in DIPs)
    type Piece<'a> = (Option<&'a str>, bool, f32, f32);
    let left: [Piece; 4] = [
        (Some("CPU"), false, SECONDARY, 4.0),
        (Some(&view.cpu), false, 1.0, 8.0),
        (Some("RAM"), false, SECONDARY, 4.0),
        (Some(&view.ram), false, 1.0, 0.0),
    ];
    let right: Vec<Piece> = if let Some(next) = &next {
        vec![(Some(next.text), false, STRONG, 0.0)]
    } else if view.offline {
        vec![(Some("Offline"), false, SECONDARY, 0.0)]
    } else {
        vec![
            (None, true, SECONDARY, 2.0),
            (Some(&view.down), false, 1.0, 8.0),
            (None, false, SECONDARY, 2.0),
            (Some(&view.up), false, 1.0, 8.0),
            (Some(view.unit), false, SECONDARY, 0.0),
        ]
    };
    let width = |pieces: &[Piece]| -> Result<f32> {
        let mut total = 0.0;
        for (text, _, _, gap) in pieces {
            total += text.map_or(Ok(10.0 * scale), |t| text_width(t, &font))? + gap * scale;
        }
        Ok(total)
    };
    let centre = (body.left + body.right) / 2.0;
    let middle = body.top + 15.0 * scale;
    for (pieces, start) in [
        (&left[..], centre - gap * scale - width(&left)?),
        (&right[..], centre + gap * scale),
    ] {
        let mut x = start;
        for &(text, down, ink, gap) in pieces {
            let color = text_ink(p, ink, alpha, crate::theme::TextSurface::Body, false);
            let advance = match text {
                Some(text) => {
                    let advance = text_width(text, &font)?;
                    let rect = D2D_RECT_F {
                        left: x,
                        top: middle - 12.0 * scale,
                        right: x + advance + scale,
                        bottom: middle + 12.0 * scale,
                    };
                    draw_text(context, text, &font, rect, color)?;
                    advance
                }
                None => {
                    arrow(context, x + 5.0 * scale, middle, scale, down, color.color)?;
                    10.0 * scale
                }
            };
            x += advance + gap * scale;
        }
    }
    Ok(())
}

/// A 10 x 12 DIP outline arrow centred on (`x`, `middle`), pointing down or up: stroke 1.75, round caps.
fn arrow(
    context: &ID2D1DeviceContext,
    x: f32,
    middle: f32,
    scale: f32,
    down: bool,
    color: D2D1_COLOR_F,
) -> Result<()> {
    let point = |dx: f32, dy: f32| Vector2 {
        X: x + dx * scale,
        Y: middle + dy * scale * if down { 1.0 } else { -1.0 },
    };
    // SAFETY: live draw context between BeginDraw/EndDraw; the brush and style are scoped to this draw.
    unsafe {
        let style = glyphs::stroke_style(&context.GetFactory()?)?;
        let brush = context.CreateSolidColorBrush(&color, None)?;
        let width = 1.75 * scale;
        for (from, to) in [
            ((0.0, -6.0), (0.0, 6.0)),
            ((-4.0, 2.0), (0.0, 6.0)),
            ((4.0, 2.0), (0.0, 6.0)),
        ] {
            context.DrawLine(
                point(from.0, from.1),
                point(to.0, to.1),
                &brush,
                width,
                &style,
            );
        }
    }
    Ok(())
}

/// Fill of the cover slot when the track has no album art; art fills the same geometry.
const COVER_FILL: f32 = SELECTED;
/// Side of the panel cover, the largest drawn album art; the host decodes art for it.
pub const COVER_DIPS: f32 = layout::MEDIA_COVER.2;

/// One text element of the media notch, in physical pixels.
struct Line<'a> {
    strength: f32,
    text: Cow<'a, str>,
    font: Font,
    rect: D2D_RECT_F,
    alpha: f32,
}

/// What the page draws of a track in one frame, in physical pixels: the cover slot with its centred play-state glyph (a
/// triangle while playing, two bars while paused), the text lines, then the controls.
struct MediaPlan<'a> {
    cover: D2D1_ROUNDED_RECT,
    /// Album art fills the cover in place of the slot and its glyph.
    art: Option<&'a IconPixels>,
    glyph: D2D_RECT_F,
    playing: bool,
    /// Glyph opacity, and a factor of the title's: 1 playing, 0.6 paused.
    dim: f32,
    /// How much of the page shows.
    reveal: f32,
    lines: Vec<Line<'a>>,
    /// The progress bar's track and filled part, and their opacity.
    bar: Option<([D2D1_ROUNDED_RECT; 2], f32)>,
    chips: Vec<Chip>,
    players: Vec<PlayerChip<'a>>,
    volume: Option<VolumeBar>,
    /// The lyric lines, drawn clipped to their band (`lyrics.rs`).
    band: Vec<Line<'a>>,
    band_clip: D2D_RECT_F,
}

/// The volume level bar: a thin track, and its fill to the shown percent, dimmed while muted or
/// without an endpoint. Both fade in with the controls.
struct VolumeBar {
    track: D2D1_ROUNDED_RECT,
    track_alpha: f32,
    fill: D2D1_ROUNDED_RECT,
    fill_alpha: f32,
    /// Muted or without an endpoint: high contrast draws the fill in the system grey-text colour.
    dim: bool,
    /// The thumb at the fill's end: centre x, centre y and radius, in pixels.
    thumb: (f32, f32, f32),
    /// The percent readout above the thumb while pressed.
    readout: Option<(String, D2D_RECT_F)>,
}
/// The bar's drawn thickness in DIPs, centred in its hit box.
const VOLUME_THICKNESS: f32 = 4.0;
/// The thumb's radius at rest, under the pointer and while pressed, in DIPs.
const THUMB: [f32; 3] = [4.5, 6.0, 7.5];
/// The bar's track: white 40 % is about 3.7 : 1 on black, the non-text contrast a target needs.
const VOLUME_TRACK: f32 = TERTIARY;
/// The fill while muted: white 60 % over the track is about 3.2 : 1 against it, and dimmer than the
/// audible white fill.
const MUTED_FILL: f32 = SECONDARY;

/// One media control: a line glyph, with a soft accent wash for play/pause. A control
/// the player does not accept now is drawn at `DISABLED` opacity.
struct Chip {
    rect: D2D_RECT_F,
    glyph: D2D_RECT_F,
    shape: Glyph,
    /// The primary action: a solid accent capsule.
    filled: bool,
    /// A transport capsule (previous, play/pause, next); the mute toggle is a bare glyph.
    capsule: bool,
    alpha: f32,
    /// The player does not accept it now: high contrast draws it in the system grey-text colour.
    disabled: bool,
    /// A mode (shuffle, repeat): on, its glyph wears the accent; off, it is quieter.
    lit: Option<bool>,
}

/// A player chip under the cover when two or more players are open: the shown one wears the accent.
struct PlayerChip<'a> {
    rect: D2D_RECT_F,
    name: &'a str,
    chosen: bool,
    alpha: f32,
    font: Font,
}
/// The shuffle and repeat icons at the title's right, for a player that accepts the change. A mode that is on wears the
/// accent.
fn mode_chips(scene: &NotchScene, track: &Track, body: &D2D_RECT_F) -> Vec<Chip> {
    let reveal = motion::reveal(scene.progress);
    if reveal <= 0.0 {
        return Vec::new();
    }
    let scale = scene.dpi as f32 / 96.0;
    let repeat = match track.repeat {
        Some(1) => Glyph::RepeatOne,
        _ => Glyph::Repeat,
    };
    [
        (track.shuffle, Glyph::Shuffle, track.shuffle == Some(true)),
        (track.repeat.map(|_| true), repeat, track.repeat > Some(0)),
    ]
    .into_iter()
    .enumerate()
    .filter_map(|(index, (offered, shape, lit))| {
        offered?;
        let cell = layout::mode_chip(scene.dpi, index);
        let rect = D2D_RECT_F {
            left: body.left + cell.x as f32,
            top: body.top + cell.y as f32,
            right: body.left + (cell.x + cell.width) as f32,
            bottom: body.top + (cell.y + cell.height) as f32,
        };
        let size = (16.0 * scale).round();
        Some(Chip {
            rect,
            glyph: pixel_square(
                rect.left + ((cell.width as f32 - size) / 2.0).round(),
                rect.top + ((cell.height as f32 - size) / 2.0).round(),
                size,
            ),
            shape,
            filled: false,
            capsule: false,
            alpha: reveal,
            disabled: false,
            lit: Some(lit),
        })
    })
    .collect()
}

/// The chips for `track`'s players, placed like the controls and faded in with them.
fn player_chips<'a>(
    scene: &NotchScene,
    track: &'a Track,
    body: &D2D_RECT_F,
) -> Vec<PlayerChip<'a>> {
    let reveal = motion::reveal(scene.progress);
    if reveal <= 0.0 {
        return Vec::new();
    }
    let scale = scene.dpi as f32 / 96.0;
    track
        .players
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let cell = layout::player_chip(scene.dpi, track.players.len(), index);
            PlayerChip {
                rect: D2D_RECT_F {
                    left: body.left + cell.x as f32,
                    top: body.top + cell.y as f32,
                    right: body.left + (cell.x + cell.width) as f32,
                    bottom: body.top + (cell.y + cell.height) as f32,
                },
                name,
                chosen: index == track.chosen,
                alpha: reveal,
                font: Font {
                    family: TEXT_FONT,
                    size: LABEL * scale,
                    weight: DWRITE_FONT_WEIGHT_NORMAL,
                    designator: 1.0,
                    align: DWRITE_TEXT_ALIGNMENT_CENTER,
                },
            }
        })
        .collect()
}

/// The page's plan for `track`, everything in DIPs from the body's left and top edges, where it stays while the body
/// grows. Empty text is skipped.
fn media_plan<'a>(scene: &NotchScene<'a>, track: &'a Track, body: &D2D_RECT_F) -> MediaPlan<'a> {
    let scale = scene.dpi as f32 / 96.0;
    let reveal = motion::reveal(scene.progress);
    let (x, y, side, _) = layout::MEDIA_COVER;
    let side = (side * scale).round();
    let cover = pixel_square(body.left + x * scale, body.top + y * scale, side);
    let glyph = (24.0 * scale).round();
    let inset = ((side - glyph) / 2.0).round();
    // The words end before the mode icons, or at the margin without them.
    let modes = track.shuffle.is_some() || track.repeat.is_some();
    let end = layout::NOTCH_EXPANDED.width - layout::PAD - if modes { 56.0 } else { 0.0 };
    let row = |(left, right): (f32, f32), middle: f32, half: f32| D2D_RECT_F {
        left: body.left + left * scale,
        top: body.top + (middle - half) * scale,
        right: body.left + right * scale,
        bottom: body.top + (middle + half) * scale,
    };
    let font = |size: f32, weight, align| Font {
        family: TEXT_FONT,
        size: size * scale,
        weight,
        designator: 1.0,
        align,
    };
    let lead = DWRITE_TEXT_ALIGNMENT_LEADING;
    let dim = if track.playing { 1.0 } else { SECONDARY };
    let mut lines = vec![
        Line {
            strength: dim,
            text: track.title.as_str().into(),
            font: font(TITLE, DWRITE_FONT_WEIGHT_SEMI_BOLD, lead),
            rect: row((layout::MEDIA_COLUMN, end), 60.0, 12.0),
            alpha: reveal,
        },
        Line {
            strength: SECONDARY,
            text: track.artist.as_str().into(),
            font: font(BODY, DWRITE_FONT_WEIGHT_NORMAL, lead),
            rect: row((layout::MEDIA_COLUMN, end), 77.0, 10.0),
            alpha: reveal,
        },
    ];
    let band_top = layout::lyric_top();
    let across = (layout::PAD, layout::NOTCH_EXPANDED.width - layout::PAD);
    let band = scene.lyric.iter().flat_map(|lyric| {
        let line = move |(text, rise, alpha): (&'a str, f32, f32)| (text, rise, alpha * lyric.band);
        lyric.lines().map(line)
    });
    let band = band.map(|(text, rise, alpha)| Line {
        strength: 1.0,
        text: text.into(),
        font: font(
            LABEL,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        ),
        rect: row(across, band_top + 12.0 + rise, 10.0),
        alpha: alpha * reveal,
    });
    let shown = |line: &Line| line.alpha > 0.0 && !line.text.is_empty();
    let bar = progress_row(&mut lines, scene, body);
    lines.retain(shown);
    let mut chips = media_chips(scene, Some(track), body);
    chips.extend(mode_chips(scene, track, body));
    MediaPlan {
        cover: rounded(cover, layout::TILE_RADIUS * scale),
        art: scene.art.map(|(_, pixels)| pixels),
        glyph: pixel_square(cover.left + inset, cover.top + inset, glyph),
        playing: track.playing,
        dim,
        reveal,
        lines,
        bar,
        chips,
        players: player_chips(scene, track, body),
        volume: volume_bar(scene, body),
        band: band.filter(shown).collect(),
        band_clip: D2D_RECT_F {
            top: body.top + band_top * scale,
            bottom: body.top + (band_top + 24.0) * scale,
            ..*body
        },
    }
}

/// The page's progress row (`layout::media_progress`), fading in with the controls: the elapsed time, the 4 DIP bar
/// centred in its target, and the time left at the right margin. Adds the times to `lines` and returns the bar's
/// track, fill and opacity; none while the row is hidden or the scene has none.
fn progress_row(
    lines: &mut Vec<Line>,
    scene: &NotchScene,
    body: &D2D_RECT_F,
) -> Option<([D2D1_ROUNDED_RECT; 2], f32)> {
    let reveal = motion::reveal(scene.progress);
    let played = scene.played.filter(|_| reveal > 0.0)?;
    let scale = scene.dpi as f32 / 96.0;
    let target = layout::media_progress(scene.dpi);
    let thickness = (4.0 * scale).round();
    let left = body.left + target.x as f32;
    let top = (body.top + target.y as f32 + (target.height as f32 - thickness) / 2.0).round();
    let track = D2D_RECT_F {
        left,
        top,
        right: left + target.width as f32,
        bottom: top + thickness,
    };
    let fill = D2D_RECT_F {
        right: left + played.filled as f32,
        ..track
    };
    let ends = [
        DWRITE_TEXT_ALIGNMENT_LEADING,
        DWRITE_TEXT_ALIGNMENT_TRAILING,
    ];
    for ((text, (from, y, w, h)), align) in
        (played.times().into_iter().zip(layout::MEDIA_TIMES)).zip(ends)
    {
        lines.push(Line {
            strength: SECONDARY,
            text: text.into(),
            font: Font {
                family: TEXT_FONT,
                size: CAPTION * scale,
                weight: DWRITE_FONT_WEIGHT_NORMAL,
                designator: 1.0,
                align,
            },
            rect: D2D_RECT_F {
                left: body.left + from * scale,
                top: body.top + (y - 1.0) * scale,
                right: body.left + (from + w) * scale,
                bottom: body.top + (y + h + 1.0) * scale,
            },
            alpha: reveal,
        });
    }
    let radius = thickness / 2.0;
    Some(([rounded(track, radius), rounded(fill, radius)], reveal))
}

/// The level bar right of the mute toggle, placed and revealed like the controls; the fill ends at
/// the shown whole percent.
fn volume_bar(scene: &NotchScene, body: &D2D_RECT_F) -> Option<VolumeBar> {
    let reveal = motion::reveal(scene.progress);
    if reveal <= 0.0 {
        return None;
    }
    let bar = layout::volume_bar(scene.dpi, scene.output.is_some(), scene.track.is_none());
    let thickness = (VOLUME_THICKNESS * scene.dpi as f32 / 96.0).round();
    let left = body.left + bar.x as f32;
    let top = body.top + bar.y as f32 + ((bar.height as f32 - thickness) / 2.0).round();
    let percent = scene.volume.map_or(0, |level| level.percent);
    let radius = THUMB[usize::from(scene.grip.hover) + usize::from(scene.grip.drag)]
        * scene.dpi as f32
        / 96.0;
    let filled = (bar.width as f32 * scene.volume_fill.clamp(0.0, 100.0) / 100.0).round();
    let rect = |width: f32| {
        rounded(
            D2D_RECT_F {
                left,
                top,
                right: left + width,
                bottom: top + thickness,
            },
            thickness / 2.0,
        )
    };
    Some(VolumeBar {
        track: rect(bar.width as f32),
        track_alpha: reveal * VOLUME_TRACK,
        fill: rect(filled),
        fill_alpha: reveal
            * match scene.volume {
                Some(level) if !level.muted => 1.0,
                Some(_) => MUTED_FILL,
                None => DISABLED,
            },
        dim: scene.volume.is_none_or(|level| level.muted),
        thumb: (left + filled, top + thickness / 2.0, radius),
        readout: (scene.grip.drag && scene.volume.is_some()).then(|| {
            let scale = scene.dpi as f32 / 96.0;
            let middle = left + filled;
            let bottom = top + thickness / 2.0 - radius - 2.0 * scale;
            (
                format!("{percent}%"),
                D2D_RECT_F {
                    left: middle - 22.0 * scale,
                    top: bottom - 14.0 * scale,
                    right: middle + 22.0 * scale,
                    bottom,
                },
            )
        }),
    })
}

/// Previous, play/pause, next and mute, or mute alone without a track. They keep their place in the body, so its clip
/// reveals them as it opens. None are planned while they are invisible.
fn media_chips(scene: &NotchScene, track: Option<&Track>, body: &D2D_RECT_F) -> Vec<Chip> {
    let scale = scene.dpi as f32 / 96.0;
    let reveal = motion::reveal(scene.progress);
    if reveal <= 0.0 {
        return Vec::new();
    }
    let toggle = if track.is_some_and(|track| track.playing) {
        Glyph::TransportPause
    } else {
        Glyph::TransportPlay
    };
    let speaker = scene.volume.map_or(Glyph::Speaker, |level| {
        Glyph::speaker(level.percent, level.muted)
    });
    let [previous, play_pause, next] = track.map_or([false; 3], |track| track.controls);
    let enabled = [previous, play_pause, next, scene.volume.is_some()];
    layout::media_controls(scene.dpi, track.is_none())
        .into_iter()
        .zip([Glyph::Previous, toggle, Glyph::Next, speaker])
        .enumerate()
        .skip(if track.is_some() {
            0
        } else {
            crate::audio::MUTE
        })
        .map(|(index, (control, shape))| {
            let rect = D2D_RECT_F {
                left: body.left + control.x as f32,
                top: body.top + control.y as f32,
                right: body.left + (control.x + control.width) as f32,
                bottom: body.top + (control.y + control.height) as f32,
            };
            let glyph = if shape.is_transport() {
                let half = if index == PLAY_PAUSE { 10.0 } else { 8.0 } * scale;
                let center_x = (rect.left + rect.right) / 2.0;
                let center_y = (rect.top + rect.bottom) / 2.0;
                D2D_RECT_F {
                    left: center_x - half,
                    right: center_x + half,
                    top: center_y - half,
                    bottom: center_y + half,
                }
            } else {
                let size = (18.0 * scale)
                    .round()
                    .min(rect.right - rect.left)
                    .min(rect.bottom - rect.top);
                let centre = |extent: i32| ((extent as f32 - size) / 2.0).round();
                pixel_square(
                    rect.left + centre(control.width),
                    rect.top + centre(control.height),
                    size,
                )
            };
            Chip {
                rect,
                glyph,
                shape,
                filled: index == PLAY_PAUSE && enabled[index],
                capsule: shape.is_transport(),
                alpha: reveal * if enabled[index] { 1.0 } else { DISABLED },
                disabled: !enabled[index],
                lit: None,
            }
        })
        .collect()
}

/// The page for a playing or paused track.
pub(super) fn track_page(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    track: &Track,
    body: &D2D_RECT_F,
    bitmap: Option<&ID2D1Bitmap1>,
    p: &Palette,
) -> Result<()> {
    let scale = scene.dpi as f32 / 96.0;
    let plan = &media_plan(scene, track, body);
    if let (Some(art), Some(bitmap)) = (plan.art, bitmap) {
        let shown = plan.dim * plan.reveal;
        fill_art(context, &plan.cover, art.width, bitmap, shown)?;
    } else {
        let (color, strength) = p.track(COVER_FILL);
        // SAFETY: context is live between surface BeginDraw/EndDraw; brushes are scoped to this draw.
        unsafe {
            let slot = with_alpha(color, strength * plan.reveal);
            let slot = context.CreateSolidColorBrush(&slot, None)?;
            context.FillRoundedRectangle(&plan.cover, &slot);
        }
        let state = if plan.playing {
            Glyph::Play
        } else {
            Glyph::Pause
        };
        let ink = with_alpha(p.ink, p.ink_alpha(plan.dim) * plan.reveal);
        glyphs::draw(context, plan.glyph, state, ink)?;
    }
    if let Some(([track, fill], alpha)) = &plan.bar {
        // The song is one dot pulled along its length, lit while it moves.
        let whole = track.rect.right - track.rect.left;
        let pen = lines::Pen {
            context,
            scale,
            ink: lines::Ink::new(p, plan.playing, *alpha),
        };
        let middle = (track.rect.top + track.rect.bottom) / 2.0;
        let part = (fill.rect.right - fill.rect.left) / whole.max(1.0);
        pen.track((track.rect.left, middle, whole), part, lines::PAGE)?;
    }
    for line in &plan.lines {
        draw_text(
            context,
            &line.text,
            &line.font,
            line.rect,
            text_ink(
                p,
                line.strength,
                line.alpha,
                crate::theme::TextSurface::Body,
                false,
            ),
        )?;
    }
    if !plan.band.is_empty() {
        // SAFETY: live draw context between BeginDraw/EndDraw; popped below on every path.
        unsafe { context.PushAxisAlignedClip(&plan.band_clip, D2D1_ANTIALIAS_MODE_ALIASED) };
        let drawn = plan.band.iter().try_for_each(|line| {
            let color = text_ink(
                p,
                line.strength,
                line.alpha,
                crate::theme::TextSurface::Body,
                false,
            );
            draw_text(context, &line.text, &line.font, line.rect, color)
        });
        // SAFETY: balances the push above.
        unsafe { context.PopAxisAlignedClip() };
        drawn?;
    }
    draw_chips(context, &plan.chips, (p, scale))?;
    for chip in &plan.players {
        let shape = rounded(chip.rect, (chip.rect.bottom - chip.rect.top) / 2.0);
        let mut content = *p;
        if chip.chosen {
            content = p.on(Stand::Selected);
            let fill = tint(p.accent_dim(false, 0.35 * chip.alpha));
            // SAFETY: as above.
            unsafe {
                let brush = context.CreateSolidColorBrush(&fill, None)?;
                context.FillRoundedRectangle(&shape, &brush);
            }
        } else {
            let rest = (HOVER, Stand::Rest);
            face::surface(context, p, &shape, rest, (chip.alpha, scale))?;
        }
        let text = D2D_RECT_F {
            left: chip.rect.left + 12.0 * scale,
            right: (chip.rect.right - 12.0 * scale).max(chip.rect.left + 12.0 * scale),
            ..chip.rect
        };
        let strength = if chip.chosen { 1.0 } else { SECONDARY };
        draw_text(
            context,
            chip.name,
            &chip.font,
            text,
            text_ink(
                &content,
                strength,
                chip.alpha,
                crate::theme::TextSurface::Quick,
                false,
            ),
        )?;
    }
    draw_volume(context, plan.volume.as_ref(), p)?;
    output_button(context, scene, body, p)
}

/// The volume row alone, with nothing playing.
pub(super) fn volume_row(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    body: &D2D_RECT_F,
    p: &Palette,
) -> Result<()> {
    let scale = scene.dpi as f32 / 96.0;
    draw_chips(context, &media_chips(scene, None, body), (p, scale))?;
    draw_volume(context, volume_bar(scene, body).as_ref(), p)?;
    output_button(context, scene, body, p)
}

fn draw_chips(
    context: &ID2D1DeviceContext,
    chips: &[Chip],
    (p, scale): (&Palette, f32),
) -> Result<()> {
    for chip in chips {
        let stand = if chip.disabled {
            Stand::Disabled
        } else if chip.lit == Some(true) {
            Stand::Selected
        } else {
            Stand::Rest
        };
        let dim = if chip.disabled { DISABLED } else { 1.0 };
        let strength = match chip.lit {
            Some(false) => SECONDARY,
            _ => dim,
        };
        let color = tint(p.icon_ink(
            strength,
            chip.alpha / dim,
            crate::theme::TextSurface::Hover,
            chip.disabled,
        ));
        if chip.capsule {
            let shape = rounded(chip.rect, (chip.rect.bottom - chip.rect.top) / 2.0);
            // The primary play/pause is a solid ink capsule, the others a faint ink one.
            if chip.filled {
                let fill = with_alpha(p.main_button().0, p.ink_alpha(chip.alpha));
                // SAFETY: as above.
                unsafe {
                    let circle = context.CreateSolidColorBrush(&fill, None)?;
                    context.FillRoundedRectangle(&shape, &circle);
                }
            } else {
                // A disabled one's dimming belongs to its tone: high contrast has grey for it instead.
                let tone = (HOVER * dim, stand);
                face::surface(context, p, &shape, tone, (chip.alpha / dim, scale))?;
            }
        }
        if chip.filled {
            glyphs::draw(
                context,
                chip.glyph,
                chip.shape,
                with_alpha(p.main_button().1, p.ink_alpha(chip.alpha)),
            )?;
        } else if chip.lit == Some(true) {
            // High contrast has no accent to tell on from off, so the icon sits on a chosen disc there.
            let mut ink = p.accent_text_ink();
            if p.high_contrast.is_some() {
                let disc = rounded(chip.rect, (chip.rect.bottom - chip.rect.top) / 2.0);
                face::surface(context, p, &disc, (SELECTED, stand), (chip.alpha, scale))?;
                ink = p.on(stand).ink;
            }
            glyphs::draw(
                context,
                chip.glyph,
                chip.shape,
                with_alpha(ink, p.ink_alpha(chip.alpha)),
            )?;
        } else {
            glyphs::draw(context, chip.glyph, chip.shape, color)?;
        }
    }
    Ok(())
}

/// The volume bar with its thumb, and the percent over it while it is held.
fn draw_volume(context: &ID2D1DeviceContext, bar: Option<&VolumeBar>, p: &Palette) -> Result<()> {
    if let Some(bar) = bar {
        // SAFETY: as above.
        unsafe {
            draw_track(context, p, &bar.track, bar.track_alpha)?;
            let fill =
                context.CreateSolidColorBrush(&tint(p.ink_dim(bar.dim, bar.fill_alpha)), None)?;
            context.FillRoundedRectangle(&bar.fill, &fill);
            let (x, y, r) = bar.thumb;
            // The head lights while it is held.
            let head = match bar.readout {
                Some(_) => with_alpha(p.accent, p.ink_alpha(bar.fill_alpha)),
                None => with_alpha(p.ink, p.ink_alpha(bar.fill_alpha)),
            };
            let thumb = context.CreateSolidColorBrush(&head, None)?;
            let dot = D2D_RECT_F {
                left: x - r,
                top: y - r,
                right: x + r,
                bottom: y + r,
            };
            context.FillRoundedRectangle(&rounded(dot, r), &thumb);
        }
        if let Some((text, rect)) = &bar.readout {
            let font = Font {
                family: TEXT_FONT,
                size: (rect.bottom - rect.top) * 0.85,
                weight: DWRITE_FONT_WEIGHT_SEMI_BOLD,
                designator: 1.0,
                align: DWRITE_TEXT_ALIGNMENT_CENTER,
            };
            draw_text(
                context,
                text,
                &font,
                *rect,
                text_ink(p, STRONG, 1.0, crate::theme::TextSurface::Body, false),
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

/// The keyboard focus ring (`cook/design/notch-keys.md`): the icon stroke in Lamp, 2 outside the control and
/// following its capsule; `scene.ring` is the control in window pixels.
pub(super) fn focus_ring(
    context: &ID2D1DeviceContext,
    scene: &NotchScene,
    surface: D2D_RECT_F,
    p: &Palette,
) -> Result<()> {
    let Some(ring) = scene.ring else {
        return Ok(());
    };
    let scale = scene.dpi as f32 / 96.0;
    let gap = 2.0 * scale;
    let cell = D2D_RECT_F {
        left: surface.left + ring.x as f32 - gap,
        top: surface.top + ring.y as f32 - gap,
        right: surface.left + (ring.x + ring.width) as f32 + gap,
        bottom: surface.top + (ring.y + ring.height) as f32 + gap,
    };
    // Capsules keep radius = height / 2; a tall target (the cover, a card) keeps a tile's corner.
    let radius = (ring.height as f32 / 2.0).min(layout::TILE_RADIUS * scale) + gap;
    // SAFETY: the brush and stroke belong to the live frame context.
    unsafe {
        let brush = context.CreateSolidColorBrush(&with_alpha(p.accent, 1.0), None)?;
        context.DrawRoundedRectangle(&rounded(cell, radius), &brush, 1.75 * scale, None);
    }
    Ok(())
}
