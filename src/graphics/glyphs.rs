//! Every drawn icon (features I1, direction B "crisp line"): one 24-unit grid, 1.75-unit strokes with round
//! caps and joins, no fills, one `DrawGeometry` per icon. Each glyph is one SVG-style path string; the cached
//! geometry is cached per Direct2D factory and size. Most strokes snap to device pixels; media transport
//! keeps fractional spacing and stroke widths. No raster, no icon font.

use super::*;
use crate::weather::Icon;
use std::cell::RefCell;
use windows::Win32::Graphics::Direct2D::{
    Common::{D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN},
    D2D1_ARC_SIZE_LARGE, D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_SOLID,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_LINE_JOIN_ROUND, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory,
    ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Play,
    Pause,
    TransportPlay,
    TransportPause,
    Previous,
    Next,
    /// The mute toggle: a speaker with two sound waves, one wave at a low level, none while muted.
    Speaker,
    SpeakerLow,
    Muted,
    /// Settings' own row icon: two sliders.
    Gear,
    /// The dock's Settings button: a cog.
    Cog,
    /// The brightness slider's icon: a half-filled sun.
    Sun,
    Clear,
    PartlyCloudy,
    Cloud,
    Fog,
    Drizzle,
    Rain,
    Snow,
    Storm,
    Prayer,
    Timer,
    Shelf,
    Limits,
    /// A grid of nine dots: the stand-in for a folder tile's missing app icon.
    Apps,
    Search,
    TaskView,
    Chevron,
    Expand,
    Charging,
    Battery,
    Add,
    More,
    /// A shelf entry whose system icon did not load.
    File,
    /// The Media tab: a note.
    Music,
    /// The Widgets tab: a tall and two small tiles.
    Widgets,
    Close,
    /// A Shelf file's Share button: an arrow rising out of a tray.
    Share,
    /// Settings' Notch page: the notch hanging from the screen edge, with its eyes.
    Notch,
    /// Settings' About page.
    Info,
    /// The dock's Places button: a hard drive.
    Drive,
    /// Settings' Hotkeys page: a keyboard.
    Keys,
    /// Settings' Agents page: a terminal prompt in a capsule-cornered screen.
    Prompt,
    /// The month page's arrows: a chevron left and right.
    Back,
    Forward,
    /// The Music page's mode chips: two arrows crossing, a loop of two arrows, and the loop with a 1.
    Shuffle,
    Repeat,
    RepeatOne,
    /// The notice row's mark for an app's notification.
    Bell,
    Clock,
    WiFi,
    Bluetooth,
    Airplane,
    Hotspot,
    MoonTheme,
    Sliders,
    /// The Weather page's hours/days switch.
    Calendar,
    /// The dock's Water tile: an empty glass (`glass_fill` raises the water in it).
    Glass,
    /// The dock's System tile: a gauge with its hub.
    Gauge,
    /// The Limits popup's Refresh row: an open circle arrow.
    Refresh,
    /// The update notice: an arrow down into a tray, and a check once the file is verified.
    Download,
    Check,
    /// The Command Center's Lock and Sleep tiles: a padlock and a power mark.
    Lock,
    Power,
}
const ALL: [Glyph; 64] = [
    Glyph::Play,
    Glyph::Pause,
    Glyph::TransportPlay,
    Glyph::TransportPause,
    Glyph::Previous,
    Glyph::Next,
    Glyph::Speaker,
    Glyph::SpeakerLow,
    Glyph::Muted,
    Glyph::Gear,
    Glyph::Cog,
    Glyph::Sun,
    Glyph::Clear,
    Glyph::PartlyCloudy,
    Glyph::Cloud,
    Glyph::Fog,
    Glyph::Drizzle,
    Glyph::Rain,
    Glyph::Snow,
    Glyph::Storm,
    Glyph::Prayer,
    Glyph::Timer,
    Glyph::Shelf,
    Glyph::Limits,
    Glyph::Apps,
    Glyph::Search,
    Glyph::TaskView,
    Glyph::Chevron,
    Glyph::Expand,
    Glyph::Charging,
    Glyph::Battery,
    Glyph::Add,
    Glyph::More,
    Glyph::File,
    Glyph::Music,
    Glyph::Widgets,
    Glyph::Close,
    Glyph::Share,
    Glyph::Notch,
    Glyph::Info,
    Glyph::Drive,
    Glyph::Keys,
    Glyph::Prompt,
    Glyph::Back,
    Glyph::Forward,
    Glyph::Shuffle,
    Glyph::Repeat,
    Glyph::RepeatOne,
    Glyph::Bell,
    Glyph::Clock,
    Glyph::WiFi,
    Glyph::Bluetooth,
    Glyph::Airplane,
    Glyph::Hotspot,
    Glyph::MoonTheme,
    Glyph::Sliders,
    Glyph::Calendar,
    Glyph::Glass,
    Glyph::Gauge,
    Glyph::Refresh,
    Glyph::Download,
    Glyph::Check,
    Glyph::Lock,
    Glyph::Power,
];
/// Grid size and stroke, in grid units.
const GRID: f32 = 24.0;
// Normalize the 24-unit source paths to the brand 20-unit optical grid.
const STROKE: f32 = 1.75 * GRID / 20.0;

impl Glyph {
    /// The speaker for a level: silent or muted shows no waves, up to a third one wave, above it two.
    pub fn speaker(percent: u8, muted: bool) -> Glyph {
        match percent {
            _ if muted => Glyph::Muted,
            0 => Glyph::Muted,
            1..=33 => Glyph::SpeakerLow,
            _ => Glyph::Speaker,
        }
    }
    /// The tab's icon on the handle: the one stroke style, the accent when selected.
    pub(super) fn tab(tab: crate::tabs::Tab) -> Glyph {
        use crate::tabs::Tab;
        match tab {
            Tab::Media => Glyph::Music,
            Tab::Weather => Glyph::PartlyCloudy,
            Tab::Prayer => Glyph::Prayer,
            Tab::Timer => Glyph::Timer,
            Tab::Shelf => Glyph::Shelf,
            Tab::Limits => Glyph::Limits,
            Tab::Widgets => Glyph::Widgets,
        }
    }
    pub(super) fn weather(icon: Icon) -> Glyph {
        match icon {
            Icon::Clear => Glyph::Clear,
            Icon::PartlyCloudy => Glyph::PartlyCloudy,
            Icon::Cloud => Glyph::Cloud,
            Icon::Fog => Glyph::Fog,
            Icon::Drizzle => Glyph::Drizzle,
            Icon::Rain => Glyph::Rain,
            Icon::Snow => Glyph::Snow,
            Icon::Storm => Glyph::Storm,
        }
    }
    pub(super) fn is_transport(self) -> bool {
        matches!(
            self,
            Glyph::TransportPlay | Glyph::TransportPause | Glyph::Previous | Glyph::Next
        )
    }
    fn stroke(self, side: f32) -> f32 {
        if self.is_transport() {
            STROKE * side / GRID
        } else {
            stroke_pixels(side)
        }
    }
    /// The glyph's path on the 24-unit grid (SVG syntax: M L H V A Z, absolute or relative).
    fn path(self) -> &'static str {
        match self {
            Glyph::Close => "M7 7l10 10M17 7L7 17",
            Glyph::Play => {
                "M8.5 5.8v12.4a.6.6 0 0 0 .9.5l9.6-6.2a.6.6 0 0 0 0-1L9.4 5.3a.6.6 0 0 0-.9.5z"
            }
            Glyph::Pause => {
                "M8 5.5h1.8a.7.7 0 0 1 .7.7v11.6a.7.7 0 0 1-.7.7H8a.7.7 0 0 1-.7-.7V6.2a.7.7 0 0 1 .7-.7zM14.2 5.5H16a.7.7 0 0 1 .7.7v11.6a.7.7 0 0 1-.7.7h-1.8a.7.7 0 0 1-.7-.7V6.2a.7.7 0 0 1 .7-.7z"
            }
            Glyph::TransportPlay => "M8.1 5.7L18.3 12L8.1 18.3Z",
            Glyph::TransportPause => "M6.9 5.7H10.5V18.3H6.9ZM13.5 5.7H17.1V18.3H13.5Z",
            Glyph::Next => "M18.9 5.7V18.3M5.1 5.7L14.7 12L5.1 18.3Z",
            Glyph::Previous => "M5.1 5.7V18.3M18.9 5.7L9.3 12L18.9 18.3Z",
            Glyph::Speaker => {
                "M4.5 9.5h2.7L12 5.6v12.8l-4.8-3.9H4.5a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1zM15.2 9.2a4 4 0 0 1 0 5.6M18 6.6a8 8 0 0 1 0 10.8"
            }
            Glyph::SpeakerLow => {
                "M4.5 9.5h2.7L12 5.6v12.8l-4.8-3.9H4.5a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1zM15.2 9.2a4 4 0 0 1 0 5.6"
            }
            Glyph::Muted => {
                "M4.5 9.5h2.7L12 5.6v12.8l-4.8-3.9H4.5a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1zM16 9.6l5 5M21 9.6l-5 5"
            }
            Glyph::Gear => {
                "M4 7h2M12 7h8M4 17h8M18 17h2M9 4a3 3 0 1 0 0 6a3 3 0 1 0 0-6zM15 14a3 3 0 1 0 0 6a3 3 0 1 0 0-6z"
            }
            Glyph::Cog => {
                "M12 9.3a2.7 2.7 0 1 0 0 5.4a2.7 2.7 0 1 0 0 -5.4zM18.66 14.7a1.48 1.48 0 0 0 0.3 1.64l0.05 0.05a1.8 1.8 0 0 1 0 2.55a1.8 1.8 0 0 1 -2.55 0l-0.05 -0.05a1.48 1.48 0 0 0 -1.64 -0.3a1.48 1.48 0 0 0 -0.9 1.36V20.1a1.8 1.8 0 0 1 -1.8 1.8a1.8 1.8 0 0 1 -1.8 -1.8v-0.08A1.48 1.48 0 0 0 9.3 18.66a1.48 1.48 0 0 0 -1.64 0.3l-0.05 0.05a1.8 1.8 0 0 1 -2.55 0a1.8 1.8 0 0 1 0 -2.55l0.05 -0.05a1.48 1.48 0 0 0 0.3 -1.64a1.48 1.48 0 0 0 -1.36 -0.9H3.9a1.8 1.8 0 0 1 -1.8 -1.8a1.8 1.8 0 0 1 1.8 -1.8h0.08A1.48 1.48 0 0 0 5.34 9.3a1.48 1.48 0 0 0 -0.3 -1.64l-0.05 -0.05a1.8 1.8 0 0 1 0 -2.55a1.8 1.8 0 0 1 2.55 0l0.05 0.05a1.48 1.48 0 0 0 1.64 0.3H9.3a1.48 1.48 0 0 0 0.9 -1.36V3.9a1.8 1.8 0 0 1 1.8 -1.8a1.8 1.8 0 0 1 1.8 1.8v0.08a1.48 1.48 0 0 0 0.9 1.36a1.48 1.48 0 0 0 1.64 -0.3l0.05 -0.05a1.8 1.8 0 0 1 2.55 0a1.8 1.8 0 0 1 0 2.55l-0.05 0.05a1.48 1.48 0 0 0 -0.3 1.64V9.3a1.48 1.48 0 0 0 1.36 0.9H20.1a1.8 1.8 0 0 1 1.8 1.8a1.8 1.8 0 0 1 -1.8 1.8h-0.08a1.48 1.48 0 0 0 -1.36 0.9z"
            }
            // The brightness sun and the clear sky are one tracing: rays long enough to read at 16 px.
            Glyph::Sun | Glyph::Clear => {
                "M12 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8zM12 2.8v2M12 19.2v2M2.8 12h2M19.2 12h2M5.5 5.5l1.4 1.4M17.1 17.1l1.4 1.4M5.5 18.5l1.4-1.4M17.1 6.9l1.4-1.4"
            }
            Glyph::PartlyCloudy => {
                "M5.6 11.6A3.4 3.4 0 1 1 11.3 9.2M9.5 20.5h8a3.2 3.2 0 0 0 .5-6.36A4.7 4.7 0 0 0 9.8 13.3 3.6 3.6 0 0 0 9.5 20.5z"
            }
            Glyph::Cloud => {
                "M7 19h10.5a3.6 3.6 0 0 0 .5-7.15A5.7 5.7 0 0 0 7.2 10.4 4.3 4.3 0 0 0 7 19z"
            }
            Glyph::Fog => "M5 7h11M3.5 11h16M6 15h14M3.5 19h9",
            Glyph::Drizzle => {
                "M7 14.5h9.5a3 3 0 0 0 .4-5.97A4.6 4.6 0 0 0 8.4 7.9 3.3 3.3 0 0 0 7 14.5zM9.5 17.5l-.6 1.8M14.5 17.5l-.6 1.8"
            }
            Glyph::Rain => {
                "M7 14.5h9.5a3 3 0 0 0 .4-5.97A4.6 4.6 0 0 0 8.4 7.9 3.3 3.3 0 0 0 7 14.5zM8.5 17.5l-1 2.8M12.5 17.5l-1 2.8M16.5 17.5l-1 2.8"
            }
            Glyph::Snow => {
                "M7 14.5h9.5a3 3 0 0 0 .4-5.97A4.6 4.6 0 0 0 8.4 7.9 3.3 3.3 0 0 0 7 14.5zM8 18.6h.01M12 20.6h.01M16 18.6h.01M10 21h.01"
            }
            Glyph::Storm => {
                "M7 14.5h9.5a3 3 0 0 0 .4-5.97A4.6 4.6 0 0 0 8.4 7.9 3.3 3.3 0 0 0 7 14.5zM12.8 15.6l-2.6 3.2h3l-2 3.2"
            }
            Glyph::Prayer => "M3 18h18M6 18a6 6 0 0 1 12 0M12 4v2M4.5 9l1.5 1.5M19.5 9L18 10.5",
            Glyph::Timer => "M12 6a7.5 7.5 0 1 0 0 15a7.5 7.5 0 1 0 0-15zM12 10v4l3 2M9 2.5h6",
            Glyph::Shelf => {
                "M3.5 15h17v4a1.5 1.5 0 0 1-1.5 1.5H5a1.5 1.5 0 0 1-1.5-1.5zM12 3v11M7.5 9.5L12 14l4.5-4.5"
            }
            Glyph::Apps => {
                "M6 4h2a2 2 0 0 1 2 2v2a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM16 4h2a2 2 0 0 1 2 2v2a2 2 0 0 1-2 2h-2a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM6 14h2a2 2 0 0 1 2 2v2a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-2a2 2 0 0 1 2-2zM16 14h2a2 2 0 0 1 2 2v2a2 2 0 0 1-2 2h-2a2 2 0 0 1-2-2v-2a2 2 0 0 1 2-2z"
            }
            Glyph::Limits => "M4.64 18.25A8.5 8.5 0 1 1 19.36 18.25M12 14l3.2-3.2",
            Glyph::Search => "M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 1 0 0-13zM15.4 15.4L20.5 20.5",
            Glyph::TaskView => {
                "M10 9h8a2 2 0 0 1 2 2v5.5a2 2 0 0 1-2 2h-8a2 2 0 0 1-2-2V11a2 2 0 0 1 2-2zM5 14.5V8a2 2 0 0 1 2-2h8"
            }
            Glyph::Bell => "M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15zM10 20.5a2 2 0 0 0 4 0",
            Glyph::Clock => "M12 3a9 9 0 1 1 0 18a9 9 0 1 1 0-18zM12 7v5l4 2",
            Glyph::Chevron => "M6 15l6-6 6 6",
            Glyph::Expand => "M6 9l6 6 6-6",
            Glyph::Back => "M15 6l-6 6 6 6",
            Glyph::WiFi => {
                "M3 8a14 14 0 0 1 18 0M6 12a9 9 0 0 1 12 0M9 16a4.5 4.5 0 0 1 6 0M12 20h.01"
            }
            Glyph::Bluetooth => "M12 3v18l5-5-10-8M7 16l10-8-5-5",
            Glyph::Airplane => "M12 3v18M4 14l8-5 8 5M9 21l3-2 3 2",
            Glyph::Hotspot => {
                "M6 6a9 9 0 0 0 0 12m12-12a9 9 0 0 1 0 12M9 9a4 4 0 0 0 0 6m6-6a4 4 0 0 1 0 6m-3-3h.01"
            }
            Glyph::MoonTheme => "M20 16a8 8 0 0 1-12-11 8 8 0 1 0 12 11z",
            Glyph::Sliders => "M4 8h16M4 16h16M9 5v6m6 2v6",
            Glyph::Calendar => {
                "M5 4.8h14a3 3 0 0 1 3 3v10.2a3 3 0 0 1-3 3h-14a3 3 0 0 1-3-3v-10.2a3 3 0 0 1 3-3zM2 10.2h20M7.8 2.4v4.2M16.2 2.4v4.2"
            }
            Glyph::Glass => "M6.5 4h11l-1.4 14.6a2 2 0 0 1-2 1.8h-4.2a2 2 0 0 1-2-1.8z",
            Glyph::Gauge => "M4.5 16.5A8 8 0 1 1 19.5 16.5M12 13l3.6-3.6M12 13.5a.6.6 0 1 0 .01 0",
            Glyph::Refresh => "M20 12a8 8 0 1 1-2.34-5.66M20 4v4.5h-4.5",
            Glyph::Download => "M12 4v11M8 11l4 4 4-4M5 15v2a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-2",
            Glyph::Check => "M5 12.5l4.5 4.5L19 7.5",
            Glyph::Lock => {
                "M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-7a2 2 0 0 1 2 -2zM7 11V7a5 5 0 0 1 10 0v4"
            }
            Glyph::Power => "M12 2v10M18.4 6.6a9 9 0 1 1 -12.77 .04",
            Glyph::Forward => "M9 6l6 6-6 6",
            Glyph::Shuffle => "M4 7h3l10 10h3M17 14l3 3l-3 3M4 17h3l3-3M14 10l3-3h3M17 4l3 3l-3 3",
            Glyph::Repeat => {
                "M17 3l3 3l-3 3M20 6H8a4 4 0 0 0-4 4v1M7 21l-3-3l3-3M4 18h12a4 4 0 0 0 4-4v-1"
            }
            Glyph::RepeatOne => {
                "M17 3l3 3l-3 3M20 6H8a4 4 0 0 0-4 4v1M7 21l-3-3l3-3M4 18h12a4 4 0 0 0 4-4v-1M11 10.5l1.5-1.2V15"
            }
            Glyph::Battery => {
                "M5.5 6.5h9.5a3 3 0 0 1 3 3v5a3 3 0 0 1-3 3H5.5a3 3 0 0 1-3-3v-5a3 3 0 0 1 3-3zM21.25 10.5v3"
            }
            Glyph::Charging => "M13 2L5 13h6l-1 9 9-12h-6z",
            Glyph::Add => "M12 4v16M4 12h16",
            Glyph::Share => "M12 15V4M8 8l4-4 4 4M5 13v4a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-4",
            Glyph::More => "M5 12h.01M12 12h.01M19 12h.01",
            Glyph::File => {
                "M7 3.5h6l5 5v10a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-13a2 2 0 0 1 2-2zM13 3.5v5h5"
            }
            Glyph::Music => {
                "M7.5 4h9A3.5 3.5 0 0 1 20 7.5v9a3.5 3.5 0 0 1-3.5 3.5h-9A3.5 3.5 0 0 1 4 16.5v-9A3.5 3.5 0 0 1 7.5 4zM10.5 9.2l4.2 2.8-4.2 2.8z"
            }
            Glyph::Notch => {
                "M3 4.5h18M6.5 4.5V8a5.5 5.5 0 0 0 5.5 5.5 5.5 5.5 0 0 0 5.5-5.5V4.5M10 8.2v.6M14 8.2v.6"
            }
            Glyph::Info => "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18zM12 11v5.5M12 7.8h.01",
            Glyph::Drive => {
                "M4 14.5a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2zM4 14.5l2.3-7.6A2 2 0 0 1 8.2 5.5h7.6a2 2 0 0 1 1.9 1.4l2.3 7.6M16.5 16h.01"
            }
            Glyph::Keys => {
                "M6 6.5h12a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2zM8 10.2h.01M12 10.2h.01M16 10.2h.01M8.5 14h7"
            }
            // The 20-grid spec scaled to 24: screen (2,4)-(18,16) r3, chevron, underscore.
            Glyph::Prompt => {
                "M6 4.8h12a3.6 3.6 0 0 1 3.6 3.6v7.2a3.6 3.6 0 0 1 -3.6 3.6h-12a3.6 3.6 0 0 1 -3.6 -3.6v-7.2a3.6 3.6 0 0 1 3.6 -3.6zM7.2 9.6l2.4 2.4 -2.4 2.4M12 14.4h4.8"
            }
            Glyph::Widgets => {
                "M5.5 4h3.5a1.5 1.5 0 0 1 1.5 1.5v13a1.5 1.5 0 0 1-1.5 1.5H5.5A1.5 1.5 0 0 1 4 18.5v-13A1.5 1.5 0 0 1 5.5 4zM15 4h3.5A1.5 1.5 0 0 1 20 5.5V9a1.5 1.5 0 0 1-1.5 1.5H15A1.5 1.5 0 0 1 13.5 9V5.5A1.5 1.5 0 0 1 15 4zM15 13.5h3.5a1.5 1.5 0 0 1 1.5 1.5v3.5a1.5 1.5 0 0 1-1.5 1.5H15a1.5 1.5 0 0 1-1.5-1.5V15a1.5 1.5 0 0 1 1.5-1.5z"
            }
        }
    }
}

/// One path command, absolute, on the grid. `A` is radius, large-arc, clockwise, then the end point.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Seg {
    M(f32, f32),
    L(f32, f32),
    A(f32, bool, bool, f32, f32),
    Z,
}

struct Scan<'a> {
    text: &'a [u8],
    at: usize,
}
impl Scan<'_> {
    fn skip(&mut self) {
        while self
            .text
            .get(self.at)
            .is_some_and(|&b| b == b' ' || b == b',')
        {
            self.at += 1;
        }
    }
    fn number_next(&mut self) -> bool {
        self.skip();
        self.text
            .get(self.at)
            .is_some_and(|&b| b == b'-' || b == b'.' || b.is_ascii_digit())
    }
    fn number(&mut self) -> f32 {
        self.skip();
        let start = self.at;
        if self.text.get(self.at) == Some(&b'-') {
            self.at += 1;
        }
        while self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
            self.at += 1;
        }
        if self.text.get(self.at) == Some(&b'.') {
            self.at += 1;
            while self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
                self.at += 1;
            }
        }
        std::str::from_utf8(&self.text[start..self.at])
            .ok()
            .and_then(|text| text.parse().ok())
            .unwrap_or(0.0)
    }
}

/// Walks SVG path data (the `M L H V A Z` subset our glyphs use, arcs circular) as absolute segments.
fn parse(path: &str, mut emit: impl FnMut(Seg)) {
    let mut scan = Scan {
        text: path.as_bytes(),
        at: 0,
    };
    let (mut x, mut y, mut start) = (0.0, 0.0, (0.0, 0.0));
    let mut command = b'M';
    loop {
        scan.skip();
        let Some(&byte) = scan.text.get(scan.at) else {
            return;
        };
        if byte.is_ascii_alphabetic() {
            command = byte;
            scan.at += 1;
        } else if !scan.number_next() {
            return;
        }
        let (dx, dy) = if command.is_ascii_lowercase() {
            (x, y)
        } else {
            (0.0, 0.0)
        };
        match command.to_ascii_uppercase() {
            b'Z' => {
                emit(Seg::Z);
                (x, y) = start;
                continue;
            }
            b'H' => x = dx + scan.number(),
            b'V' => y = dy + scan.number(),
            b'A' => {
                let radius = scan.number();
                scan.number();
                scan.number();
                let (large, sweep) = (scan.number() != 0.0, scan.number() != 0.0);
                (x, y) = (dx + scan.number(), dy + scan.number());
                emit(Seg::A(radius, large, sweep, x, y));
                continue;
            }
            _ => (x, y) = (dx + scan.number(), dy + scan.number()),
        }
        if command.eq_ignore_ascii_case(&b'M') {
            start = (x, y);
            emit(Seg::M(x, y));
            command = if command == b'M' { b'L' } else { b'l' };
        } else {
            emit(Seg::L(x, y));
        }
    }
}

/// The stroke for an icon `side` physical pixels wide: 1.75 grid units snapped to whole device pixels (at
/// least one), so axis-aligned lines are crisp at 100, 125, 150 and 200 percent.
fn stroke_pixels(side: f32) -> f32 {
    (STROKE * side / GRID).round().max(1.0)
}

fn snap(value: f32, side: f32) -> f32 {
    let phase = (stroke_pixels(side) % 2.0) / 2.0;
    (value * side / GRID - phase).round() + phase
}

/// Geometry and stroke style for one factory; rebuilt when the device (and its factory) is.
struct Kit {
    factory: usize,
    style: ID2D1StrokeStyle,
    shapes: [Vec<(f32, ID2D1PathGeometry)>; ALL.len()],
}
thread_local! {
    // Two factories live on the host thread: the dock device's and the Settings DC target's.
    static KIT: RefCell<Vec<Kit>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn stroke_style(factory: &ID2D1Factory) -> Result<ID2D1StrokeStyle> {
    // SAFETY: the factory is live and copies this local stroke descriptor before returning.
    unsafe {
        factory.CreateStrokeStyle(
            &D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 1.0,
                dashStyle: D2D1_DASH_STYLE_SOLID,
                dashOffset: 0.0,
            },
            None,
        )
    }
}

/// The centre of a circular arc from `from` to `to` (SVG endpoint form, no rotation).
fn centre(from: (f32, f32), radius: f32, large: bool, sweep: bool, to: (f32, f32)) -> (f32, f32) {
    let (hx, hy) = ((from.0 - to.0) / 2.0, (from.1 - to.1) / 2.0);
    let half = hx.hypot(hy).max(f32::EPSILON);
    let rise = (radius * radius - half * half).max(0.0).sqrt() / half;
    let sign = if large == sweep { -1.0 } else { 1.0 };
    (
        (from.0 + to.0) / 2.0 + sign * rise * hy,
        (from.1 + to.1) / 2.0 - sign * rise * hx,
    )
}

/// A grid point's pixel position per axis, where a rule fixed it.
type Fix = ((f32, f32), [Option<f32>; 2]);

fn slot(fixes: &mut Vec<Fix>, at: (f32, f32)) -> &mut [Option<f32>; 2] {
    let index = fixes
        .iter()
        .position(|fix| (fix.0.0 - at.0).abs() < 5e-3 && (fix.0.1 - at.1).abs() < 5e-3)
        .unwrap_or_else(|| {
            fixes.push((at, [None; 2]));
            fixes.len() - 1
        });
    &mut fixes[index].1
}

/// A glyph's path in device pixels for an icon `side` px wide: rails, not points
/// (`cook/design/limits-icons-polish.md` C). A horizontal or vertical run snaps its fixed coordinate, an
/// arc end rides the rail its other end sits on, a figure of arcs only snaps its centre and rounds its
/// radius, a node on such a centre follows it, and everything else stays exact.
fn place(glyph: Glyph, side: f32) -> Vec<Seg> {
    let k = side / GRID;
    // Each segment with the point it starts from, its figure's start and the figure's index.
    let mut walk = Vec::new();
    let (mut at, mut start, mut figure) = ((0.0, 0.0), (0.0, 0.0), 0);
    parse(glyph.path(), |segment| {
        if let Seg::M(x, y) = segment {
            figure += 1;
            start = (x, y);
        }
        walk.push((at, segment, start, figure));
        at = match segment {
            Seg::M(x, y) | Seg::L(x, y) | Seg::A(_, _, _, x, y) => (x, y),
            Seg::Z => start,
        };
    });
    if glyph.is_transport() {
        return walk
            .into_iter()
            .map(|(_, segment, _, _)| match segment {
                Seg::M(x, y) => Seg::M(x * k, y * k),
                Seg::L(x, y) => Seg::L(x * k, y * k),
                Seg::A(radius, large, sweep, x, y) => {
                    Seg::A(radius * k, large, sweep, x * k, y * k)
                }
                Seg::Z => Seg::Z,
            })
            .collect();
    }
    let mut fixes: Vec<Fix> = Vec::new();
    // Rails (and `h.01` dots, which are both): the fixed coordinate snaps.
    for &(from, segment, start, _) in &walk {
        let to = match segment {
            Seg::L(x, y) => (x, y),
            Seg::Z if (from.0 - start.0).hypot(from.1 - start.1) > 0.02 => start,
            _ => continue,
        };
        for (axis, (a, b)) in [(from.0, to.0), (from.1, to.1)].into_iter().enumerate() {
            if (a - b).abs() < 0.02 {
                slot(&mut fixes, from)[axis] = Some(snap(a, side));
                slot(&mut fixes, to)[axis] = Some(snap(b, side));
            }
        }
    }
    // Circles and dials: the centre snaps, the radius rounds to whole pixels, the points follow.
    let mut radii = vec![None; figure + 1];
    for (index, radius) in radii.iter_mut().enumerate() {
        let mut rest = walk.iter().filter(|w| w.3 == index).skip(1).peekable();
        let Some(&&(from, Seg::A(r, large, sweep, x, y), _, _)) = rest.peek() else {
            continue;
        };
        if !rest.all(|w| matches!(w.1, Seg::A(..) | Seg::Z)) {
            continue;
        }
        let grid = centre(from, r, large, sweep, (x, y));
        let new = (snap(grid.0, side), snap(grid.1, side));
        let round = (r * k).round().max(1.0);
        *radius = Some(round);
        for &(_, segment, _, _) in walk.iter().filter(|w| w.3 == index) {
            if let Seg::M(x, y) | Seg::A(_, _, _, x, y) = segment {
                *slot(&mut fixes, (x, y)) = [
                    Some(new.0 + (x - grid.0) * round / r),
                    Some(new.1 + (y - grid.1) * round / r),
                ];
            }
        }
        // Anchor: a node on the centre (the gauge needle's pivot) takes the centre's pixel.
        *slot(&mut fixes, grid) = [Some(new.0), Some(new.1)];
    }
    // Corners ride their rails: an unfixed arc end takes its other end's offset on that axis.
    let mut rides = Vec::new();
    for &(from, segment, _, index) in &walk {
        let Seg::A(_, _, _, x, y) = segment else {
            continue;
        };
        if radii[index].is_some() {
            continue;
        }
        let (a, b) = (*slot(&mut fixes, from), *slot(&mut fixes, (x, y)));
        for (axis, (from_v, to_v)) in [(from.0, x), (from.1, y)].into_iter().enumerate() {
            match (a[axis], b[axis]) {
                (None, Some(fixed)) => rides.push((from, axis, fixed + (from_v - to_v) * k)),
                (Some(fixed), None) => rides.push(((x, y), axis, fixed + (to_v - from_v) * k)),
                _ => {}
            }
        }
    }
    for (at, axis, value) in rides {
        slot(&mut fixes, at)[axis].get_or_insert(value);
    }
    let mut point = |x: f32, y: f32| {
        let fix = *slot(&mut fixes, (x, y));
        (fix[0].unwrap_or(x * k), fix[1].unwrap_or(y * k))
    };
    walk.iter()
        .map(|&(_, segment, _, index)| match segment {
            Seg::M(x, y) => {
                let (x, y) = point(x, y);
                Seg::M(x, y)
            }
            Seg::L(x, y) => {
                let (x, y) = point(x, y);
                Seg::L(x, y)
            }
            Seg::A(r, large, sweep, x, y) => {
                let (x, y) = point(x, y);
                Seg::A(radii[index].unwrap_or(r * k), large, sweep, x, y)
            }
            Seg::Z => Seg::Z,
        })
        .collect()
}

fn build(factory: &ID2D1Factory, glyph: Glyph, side: f32) -> Result<ID2D1PathGeometry> {
    // SAFETY: the geometry and sink are local COM objects; the sink is closed before the geometry is used.
    unsafe {
        let shape = factory.CreatePathGeometry()?;
        let sink = shape.Open()?;
        let mut open = false;
        for segment in place(glyph, side) {
            match segment {
                Seg::M(x, y) => {
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    sink.BeginFigure(Vector2 { X: x, Y: y }, D2D1_FIGURE_BEGIN_HOLLOW);
                    open = true;
                }
                Seg::L(x, y) => sink.AddLine(Vector2 { X: x, Y: y }),
                Seg::A(radius, large, sweep, x, y) => sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: Vector2 { X: x, Y: y },
                    size: D2D_SIZE_F {
                        width: radius,
                        height: radius,
                    },
                    rotationAngle: 0.0,
                    sweepDirection: if sweep {
                        D2D1_SWEEP_DIRECTION_CLOCKWISE
                    } else {
                        D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
                    },
                    arcSize: if large {
                        D2D1_ARC_SIZE_LARGE
                    } else {
                        D2D1_ARC_SIZE_SMALL
                    },
                }),
                Seg::Z => {
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    open = false;
                }
            }
        }
        if open {
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        sink.Close()?;
        Ok(shape)
    }
}

/// Strokes `glyph` in `square` (physical pixels) in `color`.
pub(super) fn draw(
    context: &ID2D1RenderTarget,
    square: D2D_RECT_F,
    glyph: Glyph,
    color: D2D1_COLOR_F,
) -> Result<()> {
    // SAFETY: context is live between surface BeginDraw/EndDraw; the brush is local.
    let brush = unsafe { context.CreateSolidColorBrush(&color, None)? };
    draw_with_brush(context, &brush, square, glyph, color)
}

fn draw_with_brush(
    context: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    square: D2D_RECT_F,
    glyph: Glyph,
    color: D2D1_COLOR_F,
) -> Result<()> {
    let (width, height) = (square.right - square.left, square.bottom - square.top);
    let (side, left, top) = if glyph.is_transport() {
        (width, square.left, square.top)
    } else {
        let side = width.round().max(1.0);
        (
            side,
            (square.left + (width - side) / 2.0).round(),
            (square.top + (height - side) / 2.0).round(),
        )
    };
    // SAFETY: context is live between BeginDraw/EndDraw; the cached geometry and style belong to this
    // thread's factory, the brush is live on `context`, and the transform is restored before returning.
    unsafe {
        let factory = context.GetFactory()?;
        let key = windows::core::Interface::as_raw(&factory) as usize;
        let (shape, style) = KIT.with(|kit| -> Result<_> {
            let mut kits = kit.borrow_mut();
            let at = match kits.iter().position(|held| held.factory == key) {
                Some(at) => at,
                None => {
                    let style = stroke_style(&factory)?;
                    kits.push(Kit {
                        factory: key,
                        style,
                        shapes: std::array::from_fn(|_| Vec::new()),
                    });
                    kits.len() - 1
                }
            };
            let kit = &mut kits[at];
            let slot = &mut kit.shapes[glyph as usize];
            if let Some((_, shape)) = slot.iter().find(|(size, _)| *size == side) {
                return Ok((shape.clone(), kit.style.clone()));
            }
            let shape = build(&factory, glyph, side)?;
            if slot.len() == 4 {
                slot.remove(0);
            }
            slot.push((side, shape.clone()));
            Ok((shape, kit.style.clone()))
        })?;
        brush.SetColor(&color);
        let mut before = Matrix3x2::identity();
        context.GetTransform(&mut before);
        context.SetTransform(&Matrix3x2 {
            M11: 1.0,
            M12: 0.0,
            M21: 0.0,
            M22: 1.0,
            M31: left,
            M32: top,
        });
        context.DrawGeometry(&shape, brush, glyph.stroke(side), Some(&style));
        context.SetTransform(&before);
    }
    Ok(())
}

/// How the moon is inked: the lit share's fill, the disc under it (the dark side), and a ring round the disc
/// with its width in pixels.
pub(super) struct MoonInk {
    pub lit: D2D1_COLOR_F,
    pub disc: Option<D2D1_COLOR_F>,
    pub ring: Option<(D2D1_COLOR_F, f32)>,
}

/// The moon in `square` (physical pixels, a 9-unit disc on the 24 grid): the disc, the lit share filled over it,
/// bounded by the limb on the `right` (or left) and the terminator, a half ellipse `|1 - 2 lit|` of the radius wide,
/// then the ring.
pub(super) fn moon(
    context: &ID2D1RenderTarget,
    square: D2D_RECT_F,
    lit: f32,
    right: bool,
    ink: &MoonInk,
) -> Result<()> {
    let side = square.right - square.left;
    let radius = 9.0 * side / GRID;
    let (x, y) = (
        (square.left + square.right) / 2.0,
        (square.top + square.bottom) / 2.0,
    );
    let sweep = |clockwise: bool| {
        if clockwise {
            D2D1_SWEEP_DIRECTION_CLOCKWISE
        } else {
            D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
        }
    };
    let arc = |to: f32, width: f32, clockwise: bool| D2D1_ARC_SEGMENT {
        point: Vector2 { X: x, Y: to },
        size: D2D_SIZE_F {
            width,
            height: radius,
        },
        rotationAngle: 0.0,
        sweepDirection: sweep(clockwise),
        arcSize: D2D1_ARC_SIZE_SMALL,
    };
    // SAFETY: context is live between BeginDraw/EndDraw; the brush, geometry and sink are local, and the sink
    // is closed before the geometry is filled.
    unsafe {
        let disc = D2D1_ELLIPSE {
            point: Vector2 { X: x, Y: y },
            radiusX: radius,
            radiusY: radius,
        };
        if let Some(color) = ink.disc {
            context.FillEllipse(&disc, &context.CreateSolidColorBrush(&color, None)?);
        }
        let brush = context.CreateSolidColorBrush(&ink.lit, None)?;
        let shape = context.GetFactory()?.CreatePathGeometry()?;
        let sink = shape.Open()?;
        sink.BeginFigure(
            Vector2 {
                X: x,
                Y: y - radius,
            },
            D2D1_FIGURE_BEGIN_FILLED,
        );
        sink.AddArc(&arc(y + radius, radius, right));
        // A crescent's terminator bows toward the lit limb, a gibbous moon's away from it.
        sink.AddArc(&arc(
            y - radius,
            radius * (1.0 - 2.0 * lit).abs(),
            right != (lit < 0.5),
        ));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        context.FillGeometry(&shape, &brush, None);
        if let Some((color, width)) = ink.ring {
            let ring = context.CreateSolidColorBrush(&color, None)?;
            context.DrawEllipse(&disc, &ring, width, None);
        }
    }
    Ok(())
}

/// The dock's moon icon ink: dark themes fill the lit share in ink round a faint ring; Light fills the disc in
/// ink and cuts the lit share back to `body`, so a full moon is an open ring, never a black disc.
pub(super) fn moon_icon(ink: (u8, u8, u8), body: D2D1_COLOR_F, side: f32) -> MoonInk {
    let color = |alpha: f32| D2D1_COLOR_F {
        r: f32::from(ink.0) / 255.0,
        g: f32::from(ink.1) / 255.0,
        b: f32::from(ink.2) / 255.0,
        a: alpha,
    };
    let width = stroke_pixels(side);
    if ink.0 < 128 {
        MoonInk {
            lit: body,
            disc: Some(color(1.0)),
            ring: Some((color(0.55), width)),
        }
    } else {
        MoonInk {
            lit: color(1.0),
            disc: None,
            ring: Some((color(0.3), width)),
        }
    }
}

/// The water in the Water tile's glass (`square` physical pixels, the glyph's 24 grid): the share `level` (0 to 1) of
/// the inside filled from the bottom in `color`, flush with the glass's inner walls. Nothing at 0.
pub(super) fn glass_fill(
    context: &ID2D1RenderTarget,
    square: D2D_RECT_F,
    level: f32,
    color: D2D1_COLOR_F,
) -> Result<()> {
    let level = level.clamp(0.0, 1.0);
    if level <= 0.0 {
        return Ok(());
    }
    let k = (square.right - square.left) / GRID;
    // The inner wall leans 1.4 grid units over 14.6 and sits 1.4 inside the stroke; the floor is 19.4.
    let (top, floor) = (5.4, 19.4);
    let y = floor - (floor - top) * level;
    let wall = |y: f32| {
        (
            6.5 + (y - 4.0) * 1.4 / 14.6 + 1.4,
            17.5 - (y - 4.0) * 1.4 / 14.6 - 1.4,
        )
    };
    let corner = (floor - 3.0).max(y);
    let (left, right) = (wall(y), wall(y));
    let (foot_l, foot_r) = (wall(corner), wall(corner));
    let at = |x: f32, y: f32| Vector2 {
        X: square.left + x * k,
        Y: square.top + y * k,
    };
    // SAFETY: context is live between BeginDraw/EndDraw; the brush, geometry and sink are local, and the sink
    // is closed before the geometry is filled.
    unsafe {
        let shape = context.GetFactory()?.CreatePathGeometry()?;
        let sink = shape.Open()?;
        sink.BeginFigure(at(left.0, y), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(at(right.1, y));
        sink.AddLine(at(foot_r.1, corner));
        if corner < floor {
            sink.AddLine(at(foot_r.1 - 1.6, floor));
            sink.AddLine(at(foot_l.0 + 1.6, floor));
        }
        sink.AddLine(at(foot_l.0, corner));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        context.FillGeometry(&shape, &context.CreateSolidColorBrush(&color, None)?, None);
    }
    Ok(())
}

/// A progress ring: a full circle of `track` and, from the top clockwise, the `share` (0 to 1) of it in `fill`,
/// round-capped. `radius` is to the stroke's middle; all in physical pixels.
pub(super) fn ring(
    context: &ID2D1RenderTarget,
    centre: (f32, f32),
    radius: f32,
    width: f32,
    (track, fill): (D2D1_COLOR_F, D2D1_COLOR_F),
    share: f32,
) -> Result<()> {
    let share = share.clamp(0.0, 1.0);
    // SAFETY: context is live between BeginDraw/EndDraw; the brushes, style, geometry and sink are local.
    unsafe {
        let factory = context.GetFactory()?;
        let style = stroke_style(&factory)?;
        context.DrawEllipse(
            &D2D1_ELLIPSE {
                point: Vector2 {
                    X: centre.0,
                    Y: centre.1,
                },
                radiusX: radius,
                radiusY: radius,
            },
            &context.CreateSolidColorBrush(&track, None)?,
            width,
            Some(&style),
        );
        if share <= 0.0 {
            return Ok(());
        }
        let angle = (share.min(0.9999) * std::f32::consts::TAU) - std::f32::consts::FRAC_PI_2;
        let shape = factory.CreatePathGeometry()?;
        let sink = shape.Open()?;
        sink.BeginFigure(
            Vector2 {
                X: centre.0,
                Y: centre.1 - radius,
            },
            D2D1_FIGURE_BEGIN_HOLLOW,
        );
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: Vector2 {
                X: centre.0 + radius * angle.cos(),
                Y: centre.1 + radius * angle.sin(),
            },
            size: D2D_SIZE_F {
                width: radius,
                height: radius,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: if share > 0.5 {
                D2D1_ARC_SIZE_LARGE
            } else {
                D2D1_ARC_SIZE_SMALL
            },
        });
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
        context.DrawGeometry(
            &shape,
            &context.CreateSolidColorBrush(&fill, None)?,
            width,
            Some(&style),
        );
    }
    Ok(())
}

thread_local! {
    static DC_TARGET: RefCell<Option<ID2D1DCRenderTarget>> = const { RefCell::new(None) };
}

/// Runs `f` on an anti-aliased Direct2D target bound to `rect` of a GDI DC (Settings paints with GDI text
/// and this for every shape); (0, 0) is the rect's top left, units are physical pixels.
fn with_dc(
    dc: windows::Win32::Graphics::Gdi::HDC,
    rect: windows::Win32::Foundation::RECT,
    f: impl FnOnce(&ID2D1RenderTarget) -> Result<()>,
) {
    let run = || -> Result<()> {
        let target = DC_TARGET.with(|held| -> Result<_> {
            let mut held = held.borrow_mut();
            if held.is_none() {
                // SAFETY: a single-threaded factory used only on the host thread that owns Settings.
                let factory: ID2D1Factory =
                    unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
                let props = D2D1_RENDER_TARGET_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    // 96 dpi: coordinates are physical pixels, as the GDI callers already compute them.
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                };
                // SAFETY: plain value properties.
                *held = Some(unsafe { factory.CreateDCRenderTarget(&props)? });
            }
            Ok(held.clone().expect("set above"))
        })?;
        // SAFETY: the caller's DC is live; BeginDraw/EndDraw bracket the drawing.
        unsafe {
            target.BindDC(dc, &rect)?;
            target.BeginDraw();
            let result = f(&target);
            target.EndDraw(None, None)?;
            result
        }
    };
    let _ = run();
}

fn bgr(value: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: (value & 0xff) as f32 / 255.0,
        g: (value >> 8 & 0xff) as f32 / 255.0,
        b: (value >> 16 & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

/// A Direct2D batch bound once to a GDI DC so many shapes and glyphs paint in one `BindDC`/`BeginDraw`/`EndDraw`.
pub struct GdiBatch<'a> {
    target: &'a ID2D1RenderTarget,
    brush: ID2D1SolidColorBrush,
    origin: (f32, f32),
}

impl GdiBatch<'_> {
    pub fn title(&self, rect: RECT, text: &str, size: f32, ink: u32) {
        self.title_rgba(
            rect,
            text,
            size,
            crate::theme::Rgba(
                (ink & 0xff) as u8,
                (ink >> 8 & 0xff) as u8,
                (ink >> 16 & 0xff) as u8,
                1.0,
            ),
        );
    }

    /// Text with palette alpha, composited over the existing control.
    pub fn title_rgba(&self, rect: RECT, text: &str, size: f32, ink: crate::theme::Rgba) {
        let font = Font {
            family: TEXT_FONT,
            size,
            weight: DWRITE_FONT_WEIGHT_NORMAL,
            designator: 1.0,
            align: DWRITE_TEXT_ALIGNMENT_LEADING,
        };
        let width = (rect.right - rect.left) as f32;
        let height = (rect.bottom - rect.top) as f32;
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        let Ok(layout) = text_layout(text, &font, width, height) else {
            return;
        };
        // SAFETY: the batch owns the live target and brush for this draw.
        unsafe {
            self.brush.SetColor(&color(ink));
            self.target.DrawTextLayout(
                Vector2 {
                    X: rect.left as f32 - self.origin.0,
                    Y: rect.top as f32 - self.origin.1,
                },
                &layout,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
        }
    }

    /// Anti-aliased rounded rectangle on the batch DC (`fill == u32::MAX` skips fill; `line == fill` skips outline).
    pub fn round(&self, rect: RECT, radius: i32, fill: u32, line: u32) {
        let (w, h) = (
            (rect.right - rect.left) as f32,
            (rect.bottom - rect.top) as f32,
        );
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let left = rect.left as f32 - self.origin.0;
        let top = rect.top as f32 - self.origin.1;
        let shape = |inset: f32| D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: left + inset,
                top: top + inset,
                right: left + w - inset,
                bottom: top + h - inset,
            },
            radiusX: (radius as f32 - inset).min(w / 2.0).max(0.0),
            radiusY: (radius as f32 - inset).min(h / 2.0).max(0.0),
        };
        // SAFETY: target and brush are live between BeginDraw/EndDraw for the duration of `batch_gdi`.
        unsafe {
            if fill != u32::MAX {
                self.brush.SetColor(&bgr(fill));
                self.target.FillRoundedRectangle(&shape(0.0), &self.brush);
            }
            if line != fill {
                self.brush.SetColor(&bgr(line));
                self.target
                    .DrawRoundedRectangle(&shape(0.5), &self.brush, 1.0, None);
            }
        }
    }

    /// A palette fill without an outline; Direct2D premultiplies its alpha for the DC.
    pub fn round_rgba(&self, rect: RECT, radius: i32, fill: crate::theme::Rgba) {
        let shape = self.rounded(rect, radius as f32);
        // SAFETY: target and brush belong to this live draw batch.
        unsafe {
            self.brush.SetColor(&color(fill));
            self.target.FillRoundedRectangle(&shape, &self.brush);
        }
    }

    fn rounded(&self, rect: RECT, radius: f32) -> D2D1_ROUNDED_RECT {
        rounded(
            D2D_RECT_F {
                left: rect.left as f32 - self.origin.0,
                top: rect.top as f32 - self.origin.1,
                right: rect.right as f32 - self.origin.0,
                bottom: rect.bottom as f32 - self.origin.1,
            },
            radius,
        )
    }

    fn vertical(
        &self,
        rect: RECT,
        top: crate::theme::Rgba,
        bottom: crate::theme::Rgba,
    ) -> Result<ID2D1LinearGradientBrush> {
        use windows::Win32::Graphics::Direct2D::D2D1_GAMMA_2_2;
        let shape = self.rounded(rect, 0.0).rect;
        // SAFETY: the stop collection and brush are owned COM values on the batch target.
        unsafe {
            let stops = self.target.CreateGradientStopCollection(
                &[
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: color(top),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: color(bottom),
                    },
                ],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            self.target.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: Vector2 {
                        X: shape.left,
                        Y: shape.top,
                    },
                    endPoint: Vector2 {
                        X: shape.left,
                        Y: shape.bottom,
                    },
                },
                None,
                &stops,
            )
        }
    }

    /// Small glass surface: palette body/sheen and an inner fading rim, without a specular blob.
    pub fn surface(&self, rect: RECT, radius: i32, rim_width: i32, palette: &Palette) {
        let shape = self.rounded(rect, radius as f32);
        if let Some(sheen) = palette.sheen
            && let Ok(brush) = self.vertical(rect, sheen.top, sheen.bottom)
        {
            // SAFETY: the shape and brush are live for this batch.
            unsafe {
                self.target.FillRoundedRectangle(&shape, &brush);
            }
        } else {
            self.round_rgba(rect, radius, palette.body);
        }
        if let Some((top, bottom)) = palette.rim
            && let Ok(brush) = self.vertical(
                rect,
                crate::theme::Rgba(255, 255, 255, top),
                crate::theme::Rgba(255, 255, 255, bottom),
            )
        {
            let half = rim_width as f32 / 2.0;
            let inner = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: shape.rect.left + half,
                    top: shape.rect.top + half,
                    right: shape.rect.right - half,
                    bottom: shape.rect.bottom - half,
                },
                radiusX: (shape.radiusX - half).max(0.0),
                radiusY: (shape.radiusY - half).max(0.0),
            };
            // SAFETY: target and local gradient brush are live during this draw.
            unsafe {
                self.target
                    .DrawRoundedRectangle(&inner, &brush, rim_width as f32, None);
            }
        }
    }

    /// Anti-aliased settings glyph on the batch DC; `ink` is a COLORREF.
    pub fn glyph(&self, rect: RECT, glyph: Glyph, ink: u32) {
        let side = (rect.right - rect.left) as f32;
        if side <= 0.0 {
            return;
        }
        let left = rect.left as f32 - self.origin.0;
        let top = rect.top as f32 - self.origin.1;
        let square = D2D_RECT_F {
            left,
            top,
            right: left + side,
            bottom: top + side,
        };
        let _ = draw_with_brush(self.target, &self.brush, square, glyph, bgr(ink));
    }
}

/// Runs `f` inside one Direct2D `BindDC`/`BeginDraw`/`EndDraw` pass over `rect` of `dc`.
pub fn batch_gdi(
    dc: windows::Win32::Graphics::Gdi::HDC,
    rect: windows::Win32::Foundation::RECT,
    f: impl FnOnce(&GdiBatch<'_>),
) {
    if rect.right <= rect.left || rect.bottom <= rect.top {
        return;
    }
    with_dc(dc, rect, |target| {
        // SAFETY: `target` is between BeginDraw/EndDraw; `brush` is local to this pass.
        let brush = unsafe { target.CreateSolidColorBrush(&bgr(0), None)? };
        let batch = GdiBatch {
            target,
            brush,
            origin: (rect.left as f32, rect.top as f32),
        };
        f(&batch);
        Ok(())
    });
}

/// Settings glyph on its GDI DC: the same paths and rounded stroke as the D2D tabs, anti-aliased. `ink` is a COLORREF.
pub fn draw_gdi(
    dc: windows::Win32::Graphics::Gdi::HDC,
    rect: windows::Win32::Foundation::RECT,
    glyph: Glyph,
    ink: u32,
) {
    batch_gdi(dc, rect, |batch| batch.glyph(rect, glyph, ink));
}

/// A Settings capsule or card on its GDI DC, anti-aliased: `fill` and `line` are COLORREFs, `line == fill` means no
/// outline. Corner radius `radius` px.
pub fn round_gdi(
    dc: windows::Win32::Graphics::Gdi::HDC,
    rect: windows::Win32::Foundation::RECT,
    radius: i32,
    fill: u32,
    line: u32,
) {
    batch_gdi(dc, rect, |batch| batch.round(rect, radius, fill, line));
}

/// What `draw` paints onto a transparent `side` x `side` 32-bit DIB, as premultiplied BGRA pixels (alpha in
/// the top byte), top row first. For tests that count anti-aliased edge pixels.
#[cfg(test)]
pub fn sample(
    side: i32,
    draw: impl FnOnce(windows::Win32::Graphics::Gdi::HDC, windows::Win32::Foundation::RECT),
) -> Vec<u32> {
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, SelectObject,
    };
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: a memory DC and DIB made and released here; the DIB's bits are read after drawing ends and
    // copied out before it is deleted.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let dib = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).expect("dib");
        let old = SelectObject(dc, dib.into());
        draw(
            dc,
            windows::Win32::Foundation::RECT {
                left: 0,
                top: 0,
                right: side,
                bottom: side,
            },
        );
        let pixels =
            std::slice::from_raw_parts(bits as *const u32, (side * side) as usize).to_vec();
        SelectObject(dc, old);
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(dc);
        // The test thread's Direct2D objects go now: left to thread exit, their release hangs the harness.
        DC_TARGET.with(|held| held.borrow_mut().take());
        KIT.with(|kit| kit.borrow_mut().clear());
        pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes `pixels` as a 8x enlarged BMP when `ROQA_STILLS` names a folder (evidence for a review).
    fn still(name: &str, side: i32, pixels: &[u32]) {
        let Ok(folder) = std::env::var("ROQA_STILLS") else {
            return;
        };
        let zoom = 8;
        let out = side * zoom;
        let mut file = Vec::new();
        file.extend_from_slice(b"BM");
        file.extend_from_slice(&(54 + out * out * 4).to_le_bytes());
        file.extend_from_slice(&[0; 4]);
        file.extend_from_slice(&54u32.to_le_bytes());
        file.extend_from_slice(&40u32.to_le_bytes());
        file.extend_from_slice(&out.to_le_bytes());
        file.extend_from_slice(&(-out).to_le_bytes());
        file.extend_from_slice(&1u16.to_le_bytes());
        file.extend_from_slice(&32u16.to_le_bytes());
        file.extend_from_slice(&[0; 24]);
        for y in 0..out {
            for x in 0..out {
                let p = pixels[((y / zoom) * side + x / zoom) as usize];
                let alpha = (p >> 24) as f32 / 255.0;
                // Over mid grey, so both light and dark ink and the soft edge show.
                let over = |c: u32| ((c & 0xff) as f32 + 128.0 * (1.0 - alpha)) as u8;
                file.extend_from_slice(&[over(p), over(p >> 8), over(p >> 16), 255]);
            }
        }
        #[expect(
            clippy::disallowed_methods,
            reason = "test-only evidence still, written only when ROQA_STILLS names a folder; never the store"
        )]
        let _ = std::fs::write(format!("{folder}/{name}.bmp"), file);
    }

    /// Counts (soft, full) pixels: partly covered (anti-aliased) and fully covered.
    fn edges(pixels: &[u32]) -> (usize, usize) {
        let soft = pixels
            .iter()
            .filter(|p| matches!(*p >> 24, 1..=254))
            .count();
        let full = pixels.iter().filter(|p| *p >> 24 == 255).count();
        (soft, full)
    }

    #[test]
    fn a_diagonal_glyph_and_a_disc_are_antialiased_at_every_scale() {
        for dips in [16, 20, 24, 32] {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let side = (dips as f32 * scale).round() as i32;
                let k = side as f32 / GRID;
                let cross = sample(side, |dc, rect| draw_gdi(dc, rect, Glyph::Close, 0xffffff));
                still(&format!("close-{dips}dip-x{scale}"), side, &cross);
                let (soft, full) = edges(&cross);
                // Two 10 x 10 grid-unit diagonals: each long edge shows partly covered pixels all along it,
                // and no stroke is built only of whole pixels.
                let length = 2.0 * 10.0 * k * std::f32::consts::SQRT_2;
                assert!(soft as f32 >= length, "{side}: only {soft} soft pixels");
                // The painted area is the stroke's, to a tenth: coverage is not snapped or thresholded.
                let area: f32 = cross.iter().map(|p| (p >> 24) as f32 / 255.0).sum();
                let wide = stroke_pixels(side as f32);
                let expect = wide * length + std::f32::consts::PI * wide * wide / 2.0;
                assert!(
                    (area - expect).abs() < 0.12 * expect,
                    "{side}: {area} vs {expect}"
                );
                let _ = full;
                let disc = sample(side, |dc, rect| {
                    round_gdi(dc, rect, side / 2, 0xffffff, 0xffffff)
                });
                still(&format!("disc-{dips}dip-x{scale}"), side, &disc);
                let (soft, _) = edges(&disc);
                assert!(
                    soft as i32 >= side,
                    "{side}: a disc edge has {soft} soft pixels"
                );
                assert_eq!(disc[0] >> 24, 0, "the corner outside the disc stays clear");
            }
        }
    }

    #[test]
    fn palette_fills_preserve_alpha_and_source_over_compositing() {
        use crate::theme::{Rgba, Theme};
        for theme in Theme::ALL {
            let palette = theme.palette();
            let pixels = sample(40, |dc, rect| {
                batch_gdi(dc, rect, |draw| {
                    draw.round_rgba(rect, 0, palette.body);
                    draw.round_rgba(rect, 0, palette.tile);
                });
            });
            let pixel = pixels[20 * 40 + 20];
            let a = palette.tile.3 + palette.body.3 * (1.0 - palette.tile.3);
            assert!(
                ((pixel >> 24) as f32 - a * 255.0).abs() <= 2.0,
                "{theme:?}: {pixel:08x}"
            );
            for (shift, body, tile) in [
                (16, palette.body.0, palette.tile.0),
                (8, palette.body.1, palette.tile.1),
                (0, palette.body.2, palette.tile.2),
            ] {
                let expected = f32::from(tile) * palette.tile.3
                    + f32::from(body) * palette.body.3 * (1.0 - palette.tile.3);
                assert!(
                    (((pixel >> shift) & 255) as f32 - expected).abs() <= 2.0,
                    "{theme:?}: {pixel:08x}"
                );
            }
        }
        let pixels = sample(40, |dc, rect| {
            batch_gdi(dc, rect, |draw| {
                draw.round_rgba(rect, 0, Rgba(255, 255, 255, 0.24))
            });
        });
        assert!(((pixels[20 * 40 + 20] >> 24) as i32 - 61).abs() <= 1);
    }

    #[test]
    fn small_glass_surfaces_have_sheen_and_a_fading_inner_rim() {
        use crate::theme::Theme;
        for theme in Theme::ALL {
            let palette = theme.palette();
            let pixels = sample(100, |dc, rect| {
                batch_gdi(dc, rect, |draw| draw.surface(rect, 20, 1, &palette));
            });
            let top = pixels[5 * 100 + 50];
            let bottom = pixels[94 * 100 + 50];
            if theme == Theme::Liquid {
                assert!(top >> 24 > bottom >> 24, "the sheen fades down");
                assert!(((top >> 24) as i32 - 235).abs() <= 2);
                assert!(((bottom >> 24) as i32 - 224).abs() <= 2);
            } else {
                let alpha = (palette.body.3 * 255.0).round() as i32;
                assert!(((top >> 24) as i32 - alpha).abs() <= 1);
                assert_eq!(top, bottom);
            }
            if palette.rim.is_some() {
                assert!(pixels[50] >> 24 > top >> 24);
                assert!(pixels[50] >> 24 > pixels[99 * 100 + 50] >> 24);
            }
            assert_eq!(pixels[0], 0, "rounded corner remains transparent");
        }
    }

    #[test]
    fn batched_gdi_matches_individual_round_and_glyph_draws() {
        let box_rect = windows::Win32::Foundation::RECT {
            left: 4,
            top: 6,
            right: 28,
            bottom: 30,
        };
        let glyph_rect = windows::Win32::Foundation::RECT {
            left: 8,
            top: 10,
            right: 24,
            bottom: 26,
        };
        let single = sample(36, |dc, _| {
            round_gdi(dc, box_rect, 8, 0x223344, 0x556677);
            draw_gdi(dc, glyph_rect, Glyph::Expand, 0xabcdef);
        });
        let batched = sample(36, |dc, outer| {
            batch_gdi(dc, outer, |b| {
                b.round(box_rect, 8, 0x223344, 0x556677);
                b.glyph(glyph_rect, Glyph::Expand, 0xabcdef);
            });
        });
        assert_eq!(batched, single);
    }
    #[test]
    fn a_fractional_square_draws_as_its_whole_pixel_square() {
        // 18 DIP at 125 % is 22.5 px: it snaps to 23 px, centred, so strokes keep their whole-pixel rules.
        let at = |left: f32, top: f32, side: f32| {
            sample(30, |dc, rect| {
                with_dc(dc, rect, |target| {
                    let square = D2D_RECT_F {
                        left,
                        top,
                        right: left + side,
                        bottom: top + side,
                    };
                    draw(target, square, Glyph::Close, bgr(0xffffff))
                })
            })
        };
        assert_eq!(at(1.4, 1.2, 22.5), at(1.0, 1.0, 23.0));
    }

    #[test]
    fn geometry_bounds_include_arcs_and_strokes_at_every_scale() {
        use windows::Win32::Graphics::Direct2D::{
            D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1CreateFactory,
        };
        // SAFETY: local offscreen factory/geometries only; no HWND, input, or desktop state is used.
        unsafe {
            let factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap();
            let style = stroke_style(&factory).unwrap();
            for glyph in ALL {
                for dips in [16.0, 20.0, 24.0, 32.0] {
                    for scale in [1.0, 1.25, 1.5, 2.0] {
                        let side = (dips * scale as f32).round();
                        let shape = build(&factory, glyph, side).unwrap();
                        let bounds = shape
                            .GetWidenedBounds(glyph.stroke(side), Some(&style), None, 0.01)
                            .unwrap();
                        assert!(
                            bounds.left <= bounds.right && bounds.top <= bounds.bottom,
                            "{glyph:?}: empty geometry"
                        );
                        assert!(
                            bounds.left >= -0.1
                                && bounds.top >= -0.1
                                && bounds.right <= side + 0.1
                                && bounds.bottom <= side + 0.1,
                            "{glyph:?} at {side}: {bounds:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_glyph_parses_and_stays_inside_the_grid() {
        for (index, glyph) in ALL.into_iter().enumerate() {
            assert_eq!(glyph as usize, index, "{glyph:?} is out of order in ALL");
            let mut count = 0;
            parse(glyph.path(), |segment| {
                count += 1;
                if let Seg::M(x, y) | Seg::L(x, y) | Seg::A(_, _, _, x, y) = segment {
                    assert!(
                        (0.0..=GRID).contains(&x) && (0.0..=GRID).contains(&y),
                        "{glyph:?} leaves the grid at {x} {y}"
                    );
                }
            });
            assert!(count >= 2, "{glyph:?} drew nothing");
        }
    }

    #[test]
    fn the_parser_reads_relative_arcs_implicit_lines_and_closes() {
        let mut got = Vec::new();
        parse("M1 2l.5-1H4v2a1 1 0 0 1-1 1zm1 1 2 2", |s| got.push(s));
        assert_eq!(
            got,
            [
                Seg::M(1.0, 2.0),
                Seg::L(1.5, 1.0),
                Seg::L(4.0, 1.0),
                Seg::L(4.0, 3.0),
                Seg::A(1.0, false, true, 3.0, 4.0),
                Seg::Z,
                Seg::M(2.0, 3.0),
                Seg::L(4.0, 5.0),
            ]
        );
    }

    #[test]
    fn the_moon_draws_at_every_phase_on_either_side() {
        use windows::Win32::Graphics::Gdi::{CreateCompatibleDC, DeleteDC};
        let rect = windows::Win32::Foundation::RECT {
            right: 16,
            bottom: 16,
            ..Default::default()
        };
        let square = D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: 16.0,
            bottom: 16.0,
        };
        // SAFETY: a memory DC made and deleted here; the factory and target are local.
        unsafe {
            let dc = CreateCompatibleDC(None);
            let factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).expect("factory");
            let target = factory
                .CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    ..Default::default()
                })
                .expect("target");
            target.BindDC(dc, &rect).expect("bind");
            for lit in [0.0, 0.02, 0.3, 0.5, 0.7, 0.98, 1.0] {
                for right in [true, false] {
                    target.BeginDraw();
                    let ink = MoonInk {
                        lit: bgr(0),
                        disc: Some(bgr(0x808080)),
                        ring: Some((bgr(0), 1.0)),
                    };
                    moon(&target, square, lit, right, &ink).expect("moon");
                    target.EndDraw(None, None).expect("end draw");
                }
            }
            let _ = DeleteDC(dc);
        }
    }

    #[test]
    fn strokes_snap_to_whole_pixels_at_every_size_and_scale() {
        for dips in [16.0, 20.0, 24.0, 26.0, 32.0] {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let side = (dips * scale as f32).round();
                let width = stroke_pixels(side);
                assert_eq!(width, width.round());
                assert!((1.0..=side / 8.0 + 1.0).contains(&width), "{side}: {width}");
                let k = side / GRID;
                let crisp = |v: f32| {
                    let edge = v - width / 2.0;
                    assert!((edge - edge.round()).abs() < 1e-3, "{side}: {v}");
                };
                let end = |s: Seg| match s {
                    Seg::M(x, y) | Seg::L(x, y) | Seg::A(_, _, _, x, y) => (x, y),
                    Seg::Z => panic!("no end"),
                };
                // Battery: the four body rails and the nub land on whole px; a corner keeps radius and chord.
                let battery = place(Glyph::Battery, side);
                for (index, x) in [(3, true), (7, true), (11, true), (0, false), (5, false)] {
                    let (px, py) = end(battery[index]);
                    crisp(if x { px } else { py });
                }
                let Seg::A(radius, ..) = battery[2] else {
                    panic!("corner")
                };
                assert!((radius - 3.0 * k).abs() < 1e-3);
                let (a, b) = (end(battery[1]), end(battery[2]));
                assert!((b.0 - a.0 - 3.0 * k).abs() < 1e-3 && (b.1 - a.1 - 3.0 * k).abs() < 1e-3);
                // Quick sliders: a knob's centre is on the stroke's phase grid, its radius whole px.
                let gear = place(Glyph::Gear, side);
                let (top, Seg::A(radius, ..)) = (end(gear[8]), gear[9]) else {
                    panic!("knob")
                };
                let bottom = end(gear[9]);
                assert_eq!(radius, radius.round());
                crisp(top.0);
                crisp((top.1 + bottom.1) / 2.0);
                // Limits: the needle starts on the dial's centre.
                let limits = place(Glyph::Limits, side);
                let Seg::A(radius, large, sweep, ..) = limits[1] else {
                    panic!("dial")
                };
                let pivot = centre(end(limits[0]), radius, large, sweep, end(limits[1]));
                let needle = end(limits[2]);
                assert!(
                    (pivot.0 - needle.0).abs() < 1e-3 && (pivot.1 - needle.1).abs() < 1e-3,
                    "{side}"
                );
            }
        }
        assert_eq!(stroke_pixels(16.0), 1.0);
        assert_eq!(stroke_pixels(24.0), 2.0);
        assert_eq!(stroke_pixels(64.0), 6.0);
    }
}
