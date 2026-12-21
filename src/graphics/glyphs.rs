//! Every drawn icon (features I1, direction B "crisp line"): one 24-unit grid, 1.75-unit strokes with round
//! caps and joins, no fills, one `DrawGeometry` per icon. Each glyph is one SVG-style path string; the cached
//! geometry is cached per Direct2D factory and size. Most strokes snap to device pixels; media transport
//! keeps fractional spacing and stroke widths. No raster, no icon font.

use super::*;
use crate::weather::Icon;
use std::cell::RefCell;
use windows::Win32::Graphics::Direct2D::{
    Common::{
        D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN,
    },
    D2D1_ARC_SIZE_LARGE, D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_SOLID,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1,
    D2D1_LINE_JOIN_ROUND, D2D1_RENDER_TARGET_PROPERTIES, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1Geometry, ID2D1RenderTarget,
    ID2D1SolidColorBrush, ID2D1StrokeStyle,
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
    /// The dock's Hide button: a chevron down over a ledge.
    Hide,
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
    Focus,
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
    /// The Dhikr tab: a ring of six beads.
    Dhikr,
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
    /// The dock's Calendar tile: a box with a rule and ticks.
    Calendar,
    /// The Weather page's hours/days switch: a sun with leading rays and a chevron to later days.
    Ahead,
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
    /// The media panel's output button.
    Headphones,
}
const ALL: [Glyph; 69] = [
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
    Glyph::Hide,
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
    Glyph::Focus,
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
    Glyph::Dhikr,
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
    Glyph::Ahead,
    Glyph::Glass,
    Glyph::Gauge,
    Glyph::Refresh,
    Glyph::Download,
    Glyph::Check,
    Glyph::Lock,
    Glyph::Power,
    Glyph::Headphones,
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
            Tab::Dhikr => Glyph::Dhikr,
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
            // Lucide (lucide.dev, ISC licence) on the same 24 grid; circles and rounded rects are arcs.
            Glyph::Close => "M18 6 6 18M6 6l12 12",
            Glyph::Play => "M6 3L20 12L6 21L6 3z",
            Glyph::Pause => {
                "M15 4h2a1 1 0 0 1 1 1v14a1 1 0 0 1 -1 1h-2a1 1 0 0 1 -1 -1v-14a1 1 0 0 1 1 -1zM7 4h2a1 1 0 0 1 1 1v14a1 1 0 0 1 -1 1h-2a1 1 0 0 1 -1 -1v-14a1 1 0 0 1 1 -1z"
            }
            Glyph::TransportPlay => "M6 3L20 12L6 21L6 3z",
            Glyph::TransportPause => {
                "M15 4h2a1 1 0 0 1 1 1v14a1 1 0 0 1 -1 1h-2a1 1 0 0 1 -1 -1v-14a1 1 0 0 1 1 -1zM7 4h2a1 1 0 0 1 1 1v14a1 1 0 0 1 -1 1h-2a1 1 0 0 1 -1 -1v-14a1 1 0 0 1 1 -1z"
            }
            Glyph::Next => "M5 4L15 12L5 20L5 4zM19 5L19 19",
            Glyph::Previous => "M19 20L9 12L19 4L19 20zM5 19L5 5",
            Glyph::Speaker => {
                "M11 4.702a.705 .705 0 0 0 -1.203 -.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0 -1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997 .413l3.383 3.384A.705 .705 0 0 0 11 19.298zM16 9a5 5 0 0 1 0 6M19.364 18.364a9 9 0 0 0 0 -12.728"
            }
            Glyph::SpeakerLow => {
                "M11 4.702a.705 .705 0 0 0 -1.203 -.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0 -1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997 .413l3.383 3.384A.705 .705 0 0 0 11 19.298zM16 9a5 5 0 0 1 0 6"
            }
            Glyph::Muted => {
                "M11 4.702a.705 .705 0 0 0 -1.203 -.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0 -1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997 .413l3.383 3.384A.705 .705 0 0 0 11 19.298zM22 9L16 15M16 9L22 15"
            }
            Glyph::Gear => {
                "M21 4L14 4M10 4L3 4M21 12L12 12M8 12L3 12M21 20L16 20M12 20L3 20M14 2L14 6M8 10L8 14M16 18L16 22"
            }
            Glyph::Cog => {
                "M12.22 2h-.44a2 2 0 0 0 -2 2v.18a2 2 0 0 1 -1 1.73l-.43 .25a2 2 0 0 1 -2 0l-.15 -.08a2 2 0 0 0 -2.73 .73l-.22 .38a2 2 0 0 0 .73 2.73l.15 .1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1 -1 1.74l-.15 .09a2 2 0 0 0 -.73 2.73l.22 .38a2 2 0 0 0 2.73 .73l.15 -.08a2 2 0 0 1 2 0l.43 .25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2 -2v-.18a2 2 0 0 1 1 -1.73l.43 -.25a2 2 0 0 1 2 0l.15 .08a2 2 0 0 0 2.73 -.73l.22 -.39a2 2 0 0 0 -.73 -2.73l-.15 -.08a2 2 0 0 1 -1 -1.74v-.5a2 2 0 0 1 1 -1.74l.15 -.09a2 2 0 0 0 .73 -2.73l-.22 -.38a2 2 0 0 0 -2.73 -.73l-.15 .08a2 2 0 0 1 -2 0l-.43 -.25a2 2 0 0 1 -1 -1.73V4a2 2 0 0 0 -2 -2zM9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z"
            }
            Glyph::Sun | Glyph::Clear => {
                "M8 12a4 4 0 1 0 8 0a4 4 0 1 0 -8 0zM12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"
            }
            Glyph::PartlyCloudy => {
                "M12 2v2M4.93 4.93l1.41 1.41M20 12h2M19.07 4.93l-1.41 1.41M15.947 12.65a4 4 0 0 0 -5.925 -4.128M13 22H7a5 5 0 1 1 4.9 -6H13a3 3 0 0 1 0 6Z"
            }
            Glyph::Cloud => "M17.5 19H9a7 7 0 1 1 6.71 -9h1.79a4.5 4.5 0 1 1 0 9Z",
            Glyph::Fog => {
                "M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242M16 17H7M17 21H9"
            }
            Glyph::Drizzle => {
                "M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242M8 19v1M8 14v1M16 19v1M16 14v1M12 21v1M12 16v1"
            }
            Glyph::Rain => {
                "M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242M16 14v6M8 14v6M12 16v6"
            }
            Glyph::Snow => {
                "M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242M8 15h.01M8 19h.01M12 17h.01M12 21h.01M16 15h.01M16 19h.01"
            }
            Glyph::Storm => {
                "M6 16.326A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 .5 8.973M13 12l-3 5h4l-3 5"
            }
            Glyph::Timer => "M10 2L14 2M12 14L15 11M4 14a8 8 0 1 0 16 0a8 8 0 1 0 -16 0z",
            Glyph::Focus => {
                "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0zM8 12a4 4 0 1 0 8 0a4 4 0 1 0 -8 0z"
            }
            Glyph::Shelf => {
                "M22 12L16 12L14 15L10 15L8 12L2 12M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2 -2v-6l-3.45 -6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0 -1.79 1.11z"
            }
            Glyph::Apps => {
                "M4 3h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1zM15 3h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1zM15 14h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1zM4 14h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1z"
            }
            Glyph::Limits => "M12 14l4 -4M3.34 19a10 10 0 1 1 17.32 0",
            Glyph::Search => "M3 11a8 8 0 1 0 16 0a8 8 0 1 0 -16 0zM21 21l-4.3 -4.3",
            Glyph::Bell => {
                "M10.268 21a2 2 0 0 0 3.464 0M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74 -1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499 -1.411 5.956 -2.738 7.326"
            }
            Glyph::Clock => "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0zM12 6L12 12L16 14",
            Glyph::Chevron => "M18 15l-6 -6 -6 6",
            Glyph::Hide => "M6 8l6 6 6 -6M6 19h12",
            Glyph::Expand => "M6 9l6 6 6 -6",
            Glyph::Back => "M15 18l-6 -6 6 -6",
            Glyph::Forward => "M9 18l6 -6 -6 -6",
            Glyph::WiFi => {
                "M12 20h.01M2 8.82a15 15 0 0 1 20 0M5 12.859a10 10 0 0 1 14 0M8.5 16.429a5 5 0 0 1 7 0"
            }
            Glyph::Bluetooth => "M7 7l10 10 -5 5V2l5 5L7 17",
            Glyph::Airplane => {
                "M17.8 19.2 16 11l3.5 -3.5C21 6 21.5 4 21 3c-1 -.5 -3 0 -4.5 1.5L13 8 4.8 6.2c-.5 -.1 -.9 .1 -1.1 .5l-.3 .5c-.2 .5 -.1 1 .3 1.3L9 12l-2 3H4l-1 1 3 2 2 3 1 -1v-3l3 -2 3.5 5.3c.3 .4 .8 .5 1.3 .3l.5 -.2c.4 -.3 .6 -.7 .5 -1.2z"
            }
            Glyph::Hotspot => {
                "M4.9 16.1C1 12.2 1 5.8 4.9 1.9M7.8 4.7a6.14 6.14 0 0 0 -.8 7.5M10 9a2 2 0 1 0 4 0a2 2 0 1 0 -4 0zM16.2 4.8c2 2 2.26 5.11 .8 7.47M19.1 1.9a9.96 9.96 0 0 1 0 14.1M9.5 18h5M8 22l4 -11 4 11"
            }
            Glyph::MoonTheme => "M12 3a6 6 0 0 0 9 9 9 9 0 1 1 -9 -9Z",
            Glyph::Sliders => {
                "M4 21L4 14M4 10L4 3M12 21L12 12M12 8L12 3M20 21L20 16M20 12L20 3M2 14L6 14M10 8L14 8M18 16L22 16"
            }
            Glyph::Calendar => {
                "M8 2v4M16 2v4M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2zM3 10h18"
            }
            Glyph::Ahead => {
                "M5 12a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0zM8.5 3.5v1.5M8.5 19v1.5M1.5 12h1.5M4.26 7.76l-1.06 -1.06M4.26 16.24l-1.06 1.06M16 7l5 5l-5 5"
            }
            Glyph::Gauge => {
                "M6 4h12a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2zM10 9h4a1 1 0 0 1 1 1v4a1 1 0 0 1 -1 1h-4a1 1 0 0 1 -1 -1v-4a1 1 0 0 1 1 -1zM15 2v2M15 20v2M2 15h2M2 9h2M20 15h2M20 9h2M9 2v2M9 20v2"
            }
            Glyph::Refresh => "M21 12a9 9 0 1 1 -9 -9c2.52 0 4.93 1 6.74 2.74L21 8M21 3v5h-5",
            Glyph::Download => {
                "M21 15v4a2 2 0 0 1 -2 2H5a2 2 0 0 1 -2 -2v-4M7 10L12 15L17 10M12 15L12 3"
            }
            Glyph::Check => "M20 6 9 17l-5 -5",
            Glyph::Lock => {
                "M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-7a2 2 0 0 1 2 -2zM7 11V7a5 5 0 0 1 10 0v4"
            }
            Glyph::Power => "M12 2v10M18.4 6.6a9 9 0 1 1 -12.77 .04",
            Glyph::Headphones => {
                "M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1 -2 2h-1a2 2 0 0 1 -2 -2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1 -2 2h-1a2 2 0 0 1 -2 -2v-3a2 2 0 0 1 2 -2h3"
            }
            Glyph::Shuffle => {
                "M18 14l4 4 -4 4M18 2l4 4 -4 4M2 18h1.973a4 4 0 0 0 3.3 -1.7l5.454 -8.6a4 4 0 0 1 3.3 -1.7H22M2 6h1.972a4 4 0 0 1 3.6 2.2M22 18h-6.041a4 4 0 0 1 -3.3 -1.8l-.359 -.45"
            }
            Glyph::Repeat => {
                "M17 2l4 4 -4 4M3 11v-1a4 4 0 0 1 4 -4h14M7 22l-4 -4 4 -4M21 13v1a4 4 0 0 1 -4 4H3"
            }
            Glyph::RepeatOne => {
                "M17 2l4 4 -4 4M3 11v-1a4 4 0 0 1 4 -4h14M7 22l-4 -4 4 -4M21 13v1a4 4 0 0 1 -4 4H3M11 10h1v4"
            }
            Glyph::Battery => {
                "M4 7h12a2 2 0 0 1 2 2v6a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-6a2 2 0 0 1 2 -2zM22 11L22 13"
            }
            Glyph::Charging => {
                "M4 14a1 1 0 0 1 -.78 -1.63l9.9 -10.2a.5 .5 0 0 1 .86 .46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5 .5 0 0 1 -.86 -.46l1.92 -6.02A1 1 0 0 0 11 14z"
            }
            Glyph::Add => "M5 12h14M12 5v14",
            Glyph::Share => "M4 12v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2 -2v-8M16 6L12 2L8 6M12 2L12 15",
            Glyph::More => {
                "M11 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0zM18 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0zM4 12a1 1 0 1 0 2 0a1 1 0 1 0 -2 0z"
            }
            Glyph::File => {
                "M15 2H6a2 2 0 0 0 -2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2 -2V7ZM14 2v4a2 2 0 0 0 2 2h4"
            }
            Glyph::Music => {
                "M9 18V5l12 -2v13M3 18a3 3 0 1 0 6 0a3 3 0 1 0 -6 0zM15 16a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z"
            }
            Glyph::Info => "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0zM12 16v-4M12 8h.01",
            Glyph::Drive => {
                "M22 12L2 12M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2 -2v-6l-3.45 -6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0 -1.79 1.11zM6 16L6.01 16M10 16L10.01 16"
            }
            Glyph::Keys => {
                "M10 8h.01M12 12h.01M14 8h.01M16 12h.01M18 8h.01M6 8h.01M7 16h10M8 12h.01M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2z"
            }
            // The 20-grid spec scaled to 24: screen (2,4)-(18,16) r3, chevron, underscore.
            Glyph::Prompt => {
                "M6 4.8h12a3.6 3.6 0 0 1 3.6 3.6v7.2a3.6 3.6 0 0 1 -3.6 3.6h-12a3.6 3.6 0 0 1 -3.6 -3.6v-7.2a3.6 3.6 0 0 1 3.6 -3.6zM7.2 9.6l2.4 2.4 -2.4 2.4M12 14.4h4.8"
            }
            Glyph::Widgets => {
                "M4 3h5a1 1 0 0 1 1 1v16a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-16a1 1 0 0 1 1 -1zM15 3h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1zM15 14h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1z"
            }
            Glyph::Dhikr => {
                "M17.9 12a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM14.15 18.5a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM6.65 18.5a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM2.9 12a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM6.65 5.5a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM14.15 5.5a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0z"
            }
            Glyph::Notch => {
                "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2zM3 9h18M9 16l3 -3 3 3"
            }
            Glyph::Prayer => {
                "M2 21V11l1.5 -3L5 11v10M19 21V11l1.5 -3L22 11v10M8 14a4 4 0 0 1 8 0M8 14v7M16 14v7M12 10V7M10.5 21v-3a1.5 1.5 0 0 1 3 0v3M2 21h20"
            }
            Glyph::TaskView => {
                "M10 8h10a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-10a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2zM4 16c-1.1 0 -2 -.9 -2 -2V4c0 -1.1 .9 -2 2 -2h10c1.1 0 2 .9 2 2"
            }
            // Lucide glass-water without its wave line: the live water surface is that line.
            Glyph::Glass => {
                "M5.116 4.104A1 1 0 0 1 6.11 3h11.78a1 1 0 0 1 .994 1.105L17.19 20.21A2 2 0 0 1 15.2 22H8.8a2 2 0 0 1-2-1.79z"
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
    /// A cubic curve: two controls, then the end point.
    C(f32, f32, f32, f32, f32, f32),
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

/// Walks SVG path data (the `M L H V A C S Z` subset our glyphs use, arcs circular) as absolute segments.
fn parse(path: &str, mut emit: impl FnMut(Seg)) {
    let mut scan = Scan {
        text: path.as_bytes(),
        at: 0,
    };
    let (mut x, mut y, mut start) = (0.0, 0.0, (0.0, 0.0));
    let mut command = b'M';
    let mut control = None;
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
        let reflect = control.take();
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
            b'C' | b'S' => {
                let smooth = command.eq_ignore_ascii_case(&b'S');
                let first = match reflect {
                    Some((cx, cy)) if smooth => (2.0 * x - cx, 2.0 * y - cy),
                    _ if smooth => (x, y),
                    _ => (dx + scan.number(), dy + scan.number()),
                };
                let second = (dx + scan.number(), dy + scan.number());
                (x, y) = (dx + scan.number(), dy + scan.number());
                control = Some(second);
                emit(Seg::C(first.0, first.1, second.0, second.1, x, y));
                continue;
            }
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
            Seg::M(x, y) | Seg::L(x, y) | Seg::A(_, _, _, x, y) | Seg::C(_, _, _, _, x, y) => {
                (x, y)
            }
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
                Seg::C(a, b, c, d, x, y) => Seg::C(a * k, b * k, c * k, d * k, x * k, y * k),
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
            Seg::C(a, b, c, d, x, y) => {
                let (x, y) = point(x, y);
                Seg::C(a * k, b * k, c * k, d * k, x, y)
            }
            Seg::Z => Seg::Z,
        })
        .collect()
}

fn build(
    factory: &ID2D1Factory,
    glyph: Glyph,
    side: f32,
    begin: D2D1_FIGURE_BEGIN,
) -> Result<ID2D1PathGeometry> {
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
                    sink.BeginFigure(Vector2 { X: x, Y: y }, begin);
                    open = true;
                }
                Seg::L(x, y) => sink.AddLine(Vector2 { X: x, Y: y }),
                Seg::C(a, b, c, d, x, y) => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: Vector2 { X: a, Y: b },
                    point2: Vector2 { X: c, Y: d },
                    point3: Vector2 { X: x, Y: y },
                }),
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

/// The Water glass: the clipped water, then the outline in `stroke` over it. `sheen` adds the wall's light strip
/// (glasses of 28 DIP and up).
pub(super) fn glass(
    context: &ID2D1DeviceContext,
    square: D2D_RECT_F,
    level: f32,
    ripple: Ripple,
    water: (&crate::theme::Palette, bool),
    stroke: D2D1_COLOR_F,
) -> Result<()> {
    glass_fill(context, square, level, ripple, water)?;
    draw(context, square, Glyph::Glass, stroke)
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
    draw_with_brush(context, &brush, square, glyph, color, true)
}

/// Keep a cached, fixed-size glyph on its fractional animation path.
pub(super) fn moving(
    context: &ID2D1RenderTarget,
    square: D2D_RECT_F,
    glyph: Glyph,
    color: D2D1_COLOR_F,
) -> Result<()> {
    // SAFETY: the frame owns both the target and the short-lived brush.
    let brush = unsafe { context.CreateSolidColorBrush(&color, None)? };
    draw_with_brush(context, &brush, square, glyph, color, false)
}

fn draw_with_brush(
    context: &ID2D1RenderTarget,
    brush: &ID2D1SolidColorBrush,
    square: D2D_RECT_F,
    glyph: Glyph,
    color: D2D1_COLOR_F,
    snap: bool,
) -> Result<()> {
    let (width, height) = (square.right - square.left, square.bottom - square.top);
    let (side, left, top) = if !snap || glyph.is_transport() {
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
            let shape = build(&factory, glyph, side, D2D1_FIGURE_BEGIN_HOLLOW)?;
            if slot.len() == 4 {
                slot.remove(0);
            }
            slot.push((side, shape.clone()));
            Ok((shape, kit.style.clone()))
        })?;
        brush.SetColor(&color);
        let mut before = Matrix3x2::identity();
        context.GetTransform(&mut before);
        // Keep the caller's hover/slide transform when placing the cached glyph geometry.
        context.SetTransform(&(Matrix3x2::translation(left, top) * before));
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

/// One water ripple: `w` is its eased progress (0 start, 1 the rest wave), `boost` the extra amplitude and `dir`
/// +1 (a glass added, runs right) or -1 (lowered, runs left). `REST` is the still picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ripple {
    pub w: f32,
    pub boost: f32,
    pub dir: f32,
}

impl Ripple {
    #[cfg(test)]
    pub const REST: Self = Self {
        w: 1.0,
        boost: 0.0,
        dir: 1.0,
    };
}

/// The water's surface layers at one instant: (amplitude, phase) of the front and the back layer, and the tilt
/// of the whole surface (grid units of rise per grid unit of x). A pure function of `(level, ripple)`: nothing is
/// integrated per frame, and at `w = 1` it is the rest wave (cook/design/water-tile.md).
pub(super) fn wave(level: f32, ripple: Ripple) -> [f32; 5] {
    use std::f32::consts::TAU;
    let Ripple { w, boost, dir } = ripple;
    let env = (1.0 - w).powi(2);
    let shallow = (level / 0.3).min(1.0);
    [
        (0.030 + 0.075 * boost * env) * GRID * shallow,
        dir * TAU * 2.0 * w,
        (0.018 + 0.050 * boost * env) * GRID * shallow,
        1.1 - dir * TAU * 3.0 * w,
        dir * 0.16 * boost.min(1.2) * env * (TAU * 2.0 * w).sin() * shallow,
    ]
}

/// The surface of one layer on the 24 grid: 13 points, x = 3 to 21 every 1.5 (past the walls, so the glass clips
/// it). `level` is 0 to 1; the surface stays 0.6 under the rim and above the floor.
pub(super) fn surface(
    level: f32,
    (amp, phase): (f32, f32),
    lambda: f32,
    slope: f32,
) -> [(f32, f32); 13] {
    let centre = 20.95 - 15.45 * level;
    std::array::from_fn(|i| {
        let x = 3.0 + 1.5 * i as f32;
        let sine = (std::f32::consts::TAU * (x - 5.1) / lambda + phase).sin();
        (
            x,
            (centre - amp * sine + slope * (x - 12.0)).clamp(3.6, 22.5),
        )
    })
}

/// The water's colours for a palette (cook/design/water-tile.md): blue, per theme. Water is the one thing
/// exempt from the one-accent rule (owner decision 2026-12-06). Returns (top, bottom, crest, wall sheen alpha).
pub(super) fn water_colors(p: &crate::theme::Palette) -> ([u8; 3], [u8; 3], [u8; 3], f32) {
    if p.sheen.is_some() {
        (
            [0x6C, 0xCB, 0xFF],
            [0x2E, 0x8C, 0xF0],
            [0xCF, 0xEF, 0xFF],
            0.20,
        )
    } else if p.ink.0 < 128 {
        (
            [0x2F, 0x7F, 0xE6],
            [0x1B, 0x5F, 0xC4],
            [0x7D, 0xB4, 0xFF],
            0.35,
        )
    } else {
        (
            [0x5B, 0xB4, 0xFF],
            [0x24, 0x78, 0xE0],
            [0xBF, 0xE3, 0xFF],
            0.20,
        )
    }
}

/// `a` mixed toward white by `t`.
fn lighten([r, g, b]: [u8; 3], t: f32) -> [u8; 3] {
    [r, g, b].map(|c| (f32::from(c) + (255.0 - f32::from(c)) * t).round() as u8)
}

/// The water in the Water glass (`square` physical pixels, placed like the glyph): the shown `level` (0 to 1) and
/// the `ripple`, in the palette's blue, clipped to the glass outline so the stroke drawn over it hides the edge.
/// Back layer (half alpha), front layer (vertical gradient), a crest line on the front surface, and for a big
/// glass (`sheen`) a static light strip on the wall. Nothing at all for an empty glass without the strip.
pub(super) fn glass_fill(
    context: &ID2D1DeviceContext,
    square: D2D_RECT_F,
    level: f32,
    ripple: Ripple,
    (p, sheen): (&crate::theme::Palette, bool),
) -> Result<()> {
    let level = level.clamp(0.0, 1.0);
    let water = level >= 0.004;
    if !water && !sheen {
        return Ok(());
    }
    let (width, height) = (square.right - square.left, square.bottom - square.top);
    let side = width.round().max(1.0);
    let left = (square.left + (width - side) / 2.0).round();
    let top = (square.top + (height - side) / 2.0).round();
    let k = side / GRID;
    let (top_c, bottom_c, crest_c, sheen_alpha) = water_colors(p);
    // The goal's one-time brighten (a boost of 1.8 is the goal add).
    let lift = if ripple.boost >= 1.79 {
        (std::f32::consts::PI * ripple.w).sin()
    } else {
        0.0
    };
    let rgb = |c: [u8; 3], alpha: f32| rgba(c[0], c[1], c[2], alpha);
    // SAFETY: context is live between BeginDraw/EndDraw; the brushes, geometries and sinks are local, each sink is
    // closed before its geometry is used, and the layer and transform are restored before returning.
    unsafe {
        let factory = context.GetFactory()?;
        let mut mask = D2D1_LAYER_PARAMETERS1 {
            contentBounds: D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: side,
                bottom: side,
            },
            geometricMask: ManuallyDrop::new(Some(
                build(&factory, Glyph::Glass, side, D2D1_FIGURE_BEGIN_FILLED)?
                    .cast::<ID2D1Geometry>()?,
            )),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        let drawn = {
            // A polygon down to the floor (a layer) or an open polyline (the crest), on the pixel grid.
            let shape = |points: &[(f32, f32)], closed: bool| -> Result<_> {
                let geometry = factory.CreatePathGeometry()?;
                let sink = geometry.Open()?;
                let at = |(x, y): (f32, f32)| Vector2 { X: x * k, Y: y * k };
                sink.BeginFigure(
                    at(points[0]),
                    if closed {
                        D2D1_FIGURE_BEGIN_FILLED
                    } else {
                        D2D1_FIGURE_BEGIN_HOLLOW
                    },
                );
                for point in &points[1..] {
                    sink.AddLine(at(*point));
                }
                if closed {
                    sink.AddLine(at((21.0, 23.0)));
                    sink.AddLine(at((3.0, 23.0)));
                }
                sink.EndFigure(if closed {
                    D2D1_FIGURE_END_CLOSED
                } else {
                    D2D1_FIGURE_END_OPEN
                });
                sink.Close()?;
                Ok(geometry)
            };
            let mut before = Matrix3x2::identity();
            context.GetTransform(&mut before);
            context.SetTransform(&(Matrix3x2::translation(left, top) * before));
            context.PushLayer(&mask, None);
            let painted = (|| {
                if water {
                    let [af, pf, ab, pb, slope] = wave(level, ripple);
                    let back = surface(level, (ab, pb), 9.0, slope);
                    let front = surface(level, (af, pf), 13.0, slope);
                    let top_c = lighten(top_c, 0.22 * lift);
                    let bottom_c = lighten(bottom_c, 0.13 * lift);
                    let high = front.iter().fold(f32::MAX, |m, point| m.min(point.1));
                    context.FillGeometry(
                        &shape(&back, true)?,
                        &context.CreateSolidColorBrush(&rgb(top_c, 0.5), None)?,
                        None,
                    );
                    context.FillGeometry(
                        &shape(&front, true)?,
                        &line(
                            context,
                            (0.0, high * k),
                            (0.0, 22.0 * k),
                            &[(0.0, rgb(top_c, 1.0)), (1.0, rgb(bottom_c, 1.0))],
                        )?,
                        None,
                    );
                    context.DrawGeometry(
                        &shape(&front, false)?,
                        &context.CreateSolidColorBrush(&rgb(crest_c, 0.85), None)?,
                        (0.9 * k).max(1.0),
                        &stroke_style(&factory)?,
                    );
                }
                if sheen {
                    context.FillRectangle(
                        &D2D_RECT_F {
                            left: 7.1 * k,
                            top: 6.0 * k,
                            right: 8.0 * k,
                            bottom: 17.0 * k,
                        },
                        &context.CreateSolidColorBrush(&rgba(255, 255, 255, sheen_alpha), None)?,
                    );
                }
                Ok(())
            })();
            context.PopLayer();
            context.SetTransform(&before);
            painted
        };
        ManuallyDrop::drop(&mut mask.geometricMask);
        drawn
    }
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

/// The dock's Group button: four rings on the 24 grid (radius 3, centres 7 and 17, a 2.25 gap between strokes).
/// `spread` pixels push each ring outward from the middle; the colour runs from `rest` to `open` (Lamp) with
/// `open_share`.
pub(super) fn dots(
    context: &ID2D1RenderTarget,
    square: D2D_RECT_F,
    (rest, open): (D2D1_COLOR_F, D2D1_COLOR_F),
    (open_share, spread): (f32, f32),
) -> Result<()> {
    let mix = |from: f32, to: f32| from + (to - from) * open_share;
    let ink = D2D1_COLOR_F {
        r: mix(rest.r, open.r),
        g: mix(rest.g, open.g),
        b: mix(rest.b, open.b),
        a: mix(rest.a, open.a),
    };
    let (side, unit) = (
        square.right - square.left,
        (square.right - square.left) / GRID,
    );
    let middle = (
        (square.left + square.right) / 2.0,
        (square.top + square.bottom) / 2.0,
    );
    // SAFETY: context is live between BeginDraw/EndDraw; the brush and style are local.
    unsafe {
        let brush = context.CreateSolidColorBrush(&ink, None)?;
        let style = stroke_style(&context.GetFactory()?)?;
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (x, y) = (
                middle.0 + dx * (5.4 * unit + spread),
                middle.1 + dy * (5.4 * unit + spread),
            );
            context.DrawEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: x, Y: y },
                    radiusX: 3.0 * unit,
                    radiusY: 3.0 * unit,
                },
                &brush,
                stroke_pixels(side),
                Some(&style),
            );
        }
    }
    Ok(())
}

/// The show-desktop capsule brightens with `hover`; the whole cell is the click target.
pub(super) fn desktop_pill(
    context: &ID2D1DeviceContext,
    cell: &D2D_RECT_F,
    hover: f32,
    rtl: bool,
    px: &dyn Fn(i32) -> f32,
    p: &Palette,
) -> Result<()> {
    let half_w = px(3) + px(1) * hover;
    let centre_x = if rtl {
        cell.left + px(14)
    } else {
        cell.right - px(14)
    };
    let mid = (cell.top + cell.bottom) / 2.0;
    let pill = D2D_RECT_F {
        left: centre_x - half_w,
        top: mid - px(14),
        right: centre_x + half_w,
        bottom: mid + px(14),
    };
    // SAFETY: context is live between surface BeginDraw/EndDraw; the brush is scoped to this draw.
    unsafe {
        let brush =
            context.CreateSolidColorBrush(&with_alpha(p.glyph, 0.38 + 0.52 * hover), None)?;
        context.FillRoundedRectangle(&rounded(pill, half_w), &brush);
    }
    Ok(())
}

/// The Windows 11 logo for the Start button: four equal squares, a gap of a ninth of the side, in Windows blue.
/// It is a brand mark like an app icon, so it ignores theme and accent. Whole device pixels keep the edges crisp.
pub(super) fn windows_logo(
    context: &ID2D1DeviceContext,
    centre: (f32, f32),
    px: &dyn Fn(i32) -> f32,
) -> Result<()> {
    let side = px(28).round();
    let gap = (side / 9.0).round().max(1.0);
    let square = ((side - gap) / 2.0).floor();
    let origin = (
        (centre.0 - (2.0 * square + gap) / 2.0).round(),
        (centre.1 - (2.0 * square + gap) / 2.0).round(),
    );
    // SAFETY: context is live between surface BeginDraw/EndDraw; the brush is scoped to this draw.
    unsafe {
        let brush = context.CreateSolidColorBrush(&rgba(0x00, 0x78, 0xD4, 1.0), None)?;
        for (column, row) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let left = origin.0 + column * (square + gap);
            let top = origin.1 + row * (square + gap);
            context.FillRectangle(
                &D2D_RECT_F {
                    left,
                    top,
                    right: left + square,
                    bottom: top + square,
                },
                &brush,
            );
        }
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
    glass_labels: Cell<bool>,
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
        self.text_rgba(rect, text, &font, ink);
    }

    /// A medium caption, right-aligned in `rect` (as wide as `caption_width`, so it is never cut).
    pub fn caption_rgba(&self, rect: RECT, text: &str, size: f32, ink: crate::theme::Rgba) {
        self.text_rgba(rect, text, &caption_font(size), ink);
    }

    fn text_rgba(&self, rect: RECT, text: &str, font: &Font, ink: crate::theme::Rgba) {
        let width = (rect.right - rect.left) as f32;
        let height = (rect.bottom - rect.top) as f32;
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        let Ok(layout) = text_layout(text, font, width, height) else {
            return;
        };
        // SAFETY: the batch owns the live target and brush for this draw.
        unsafe {
            let at = Vector2 {
                X: rect.left as f32 - self.origin.0,
                Y: rect.top as f32 - self.origin.1,
            };
            if self.glass_labels.get() {
                // Preview windows use a DC target without the composition shadow effect.
                self.brush.SetColor(&rgba(0, 0, 0, ink.3 * 0.48));
                for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
                    self.target.DrawTextLayout(
                        Vector2 {
                            X: at.X + x,
                            Y: at.Y + y,
                        },
                        &layout,
                        &self.brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                    );
                }
            }
            self.brush.SetColor(&color(ink));
            self.target
                .DrawTextLayout(at, &layout, &self.brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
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

    /// Small glass surface with the same reflections as the dock and notch.
    pub fn surface(
        &self,
        rect: RECT,
        radius: i32,
        rim_width: i32,
        palette: &Palette,
        backdrop: Option<&Backdrop>,
    ) {
        self.glass_labels
            .set(palette.sheen.is_some() && backdrop.is_some());
        let shape = self.rounded(rect, radius as f32);
        let width = rim_width as f32;
        let half = width / 2.0;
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
        let paint = |brush: &ID2D1Brush, stroke: Option<f32>| {
            // SAFETY: all brushes belong to this batch's target, between BeginDraw and EndDraw.
            unsafe {
                match stroke {
                    None => self.target.FillRoundedRectangle(&shape, brush),
                    Some(width) => self.target.DrawRoundedRectangle(&inner, brush, width, None),
                }
            }
        };
        if let Some(sheen) = &palette.sheen
            && let Ok(glass) = Glass::new(self.target, palette, sheen)
        {
            let light = backdrop.and_then(|b| {
                b.brush(
                    self.target,
                    &shape.rect,
                    POINT::default(),
                    radius as f32,
                    0.0,
                )
                .ok()
                .flatten()
            });
            glass.paint(&shape.rect, light.as_ref(), width, &paint);
            return;
        }
        self.round_rgba(rect, radius, palette.body);
        if let Some(rim) = palette.rim
            && let Ok(brush) = rim_brush(
                self.target,
                palette.ink,
                rim,
                (shape.rect.top, shape.rect.bottom),
            )
        {
            paint(&brush, Some(width));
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
        let _ = draw_with_brush(self.target, &self.brush, square, glyph, bgr(ink), true);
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
            glass_labels: Cell::new(false),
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
        release_test_graphics();
        pixels
    }
}

/// Release cached Direct2D objects before COM teardown. Dropping them at thread exit can hang later tests.
#[cfg(test)]
pub(super) fn release_test_graphics() {
    DC_TARGET.with(|held| held.borrow_mut().take());
    KIT.with(|kit| kit.borrow_mut().clear());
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
                // Two 12 x 12 grid-unit diagonals: each long edge shows partly covered pixels all along it,
                // and no stroke is built only of whole pixels.
                let length = 2.0 * 12.0 * k * std::f32::consts::SQRT_2;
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

    /// A dock button's glyph, centred in its 52 DIP cell, inks 28 wide, so it sits 12 from a hairline on the cell's
    /// edge like an app icon. Left as drawn: the chevron, the search loupe and the one-wave speaker, whose art is narrower.
    #[test]
    fn every_full_width_dock_glyph_sits_12_from_its_cell_edge() {
        for glyph in [
            Glyph::TaskView,
            Glyph::Sliders,
            Glyph::Drive,
            Glyph::Battery,
            Glyph::Limits,
            Glyph::Speaker,
            Glyph::Muted,
            Glyph::Sun,
        ] {
            let (cell, side) = (crate::dock::BTN_DIPS, super::super::DOCK_GLYPH);
            let at = (cell - side) / 2;
            let pixels = sample(cell, |dc, _| {
                let rect = windows::Win32::Foundation::RECT {
                    left: at,
                    top: at,
                    right: at + side,
                    bottom: at + side,
                };
                draw_gdi(dc, rect, glyph, 0xffffff);
            });
            // The visible edge: the first and last columns with a pixel at least half covered.
            let inked = |x: i32| (0..cell).any(|y| pixels[(y * cell + x) as usize] >> 24 >= 128);
            let left = (0..cell).find(|&x| inked(x)).expect("ink");
            let right = cell - 1 - (0..cell).rev().find(|&x| inked(x)).expect("ink");
            assert!(
                (11..=13).contains(&left) && (11..=13).contains(&right),
                "{glyph:?}: {left} and {right} from the cell edges"
            );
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
                batch_gdi(dc, rect, |draw| draw.surface(rect, 20, 1, &palette, None));
            });
            let top = pixels[5 * 100 + 50];
            let bottom = pixels[94 * 100 + 50];
            if palette.sheen.is_some() {
                assert!(top >> 24 > bottom >> 24, "the sheen fades down");
                assert!(top >> 24 < 255, "glass must remain translucent");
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
    fn dock_glyphs_inherit_hover_growth_and_restore_the_transform() {
        let render = |glyph, hover| {
            sample(80, |dc, rect| {
                with_dc(dc, rect, |target| {
                    let transform =
                        Matrix3x2::scale_around(1.25, 1.25, Vector2 { X: 40.0, Y: 40.0 })
                            * Matrix3x2::translation(0.0, -5.0);
                    let before = if hover {
                        transform
                    } else {
                        Matrix3x2::identity()
                    };
                    // SAFETY: this test owns the live render target and restores its transform.
                    unsafe { target.SetTransform(&before) };
                    draw(target, pixel_square(27.0, 27.0, 26.0), glyph, bgr(0xffffff))?;
                    let mut after = Matrix3x2::identity();
                    // SAFETY: the target remains live through this test draw.
                    unsafe { target.GetTransform(&mut after) };
                    assert_eq!(
                        (after.M11, after.M22, after.M31, after.M32),
                        (before.M11, before.M22, before.M31, before.M32)
                    );
                    // SAFETY: keep the cached render target neutral for subsequent tests.
                    unsafe { target.SetTransform(&Matrix3x2::identity()) };
                    Ok(())
                })
            })
        };
        let bounds = |pixels: &[u32]| {
            pixels
                .iter()
                .enumerate()
                .filter(|(_, p)| *p >> 24 > 32)
                .fold((80, 80, 0, 0), |(l, t, r, b), (i, _)| {
                    let (x, y) = (i % 80, i / 80);
                    (l.min(x), t.min(y), r.max(x), b.max(y))
                })
        };
        for glyph in [
            Glyph::Search,
            Glyph::Cog,
            Glyph::Glass,
            Glyph::Calendar,
            Glyph::Battery,
        ] {
            let (l, t, r, b) = bounds(&render(glyph, false));
            let (hl, ht, hr, hb) = bounds(&render(glyph, true));
            assert!(hr - hl > r - l && hb - ht > b - t, "{glyph:?} did not grow");
            assert!(ht + hb < t + b, "{glyph:?} did not lift");
        }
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
    fn the_surface_stays_under_the_rim_and_a_shallow_pool_is_flat() {
        for level in [0.12, 0.5, 1.0] {
            for boost in [0.0, 0.6, 1.8] {
                for w in [0.0, 0.25, 0.5, 0.9, 1.0] {
                    for dir in [1.0, -1.0] {
                        let [af, pf, ab, pb, slope] = wave(level, Ripple { w, boost, dir });
                        for points in [
                            surface(level, (af, pf), 13.0, slope),
                            surface(level, (ab, pb), 9.0, slope),
                        ] {
                            assert!(points.iter().all(|&(_, y)| (3.6..=22.5).contains(&y)));
                        }
                    }
                }
            }
        }
        let flat = wave(0.12, Ripple::REST);
        assert!(flat[0] < 0.72 * 0.4 + 1e-3, "a shallow pool is scaled down");
        assert_eq!(wave(0.0, Ripple::REST)[0], 0.0);
    }

    #[test]
    fn the_wave_formulas_start_at_the_splash_and_land_on_the_rest_wave() {
        use std::f32::consts::TAU;
        let at = |w| {
            wave(
                1.0,
                Ripple {
                    w,
                    boost: 1.0,
                    dir: 1.0,
                },
            )
        };
        let start = at(0.0);
        assert!(
            (start[0] - 0.105 * 24.0).abs() < 1e-4,
            "front peak 2.52 at boost 1"
        );
        assert!((start[2] - 0.068 * 24.0).abs() < 1e-4);
        let end = at(1.0);
        assert!((end[0] - 0.72).abs() < 1e-4 && (end[2] - 0.432).abs() < 1e-4);
        assert!(end[4].abs() < 1e-6, "no tilt at rest");
        // The layers run opposite ways: two cycles right, three cycles left, ending on the rest phases.
        assert!((end[1] - 2.0 * TAU).abs() < 1e-4);
        assert!((end[3] - (1.1 - 3.0 * TAU)).abs() < 1e-4);
        let rest = surface(1.0, (end[0], end[1]), 13.0, 0.0);
        let still = surface(1.0, (0.72, 0.0), 13.0, 0.0);
        assert!(
            rest.iter()
                .zip(still)
                .all(|(a, b)| (a.1 - b.1).abs() < 1e-3)
        );
    }

    #[test]
    fn the_slosh_swings_both_ways_decays_and_flips_for_an_undo() {
        let tilt = |w, dir| wave(1.0, Ripple { w, boost: 1.8, dir })[4];
        assert!(tilt(0.125, 1.0) > 0.0 && tilt(0.375, 1.0) < 0.0);
        assert!(tilt(0.125, 1.0).abs() > tilt(0.625, 1.0).abs(), "damped");
        assert_eq!(tilt(0.125, -1.0), -tilt(0.125, 1.0));
        assert!(
            tilt(0.125, 1.0) <= 0.16 * 1.2 + 1e-6,
            "boost is capped at 1.2"
        );
    }

    #[test]
    fn the_water_is_blue_in_every_theme() {
        for theme in crate::theme::Theme::ALL {
            let (top, bottom, crest, _) = water_colors(&theme.palette());
            assert!(top[2] > top[0] && bottom[2] > bottom[0] && crest[2] > crest[0]);
        }
        let light = water_colors(&crate::theme::Theme::Light.palette());
        assert_eq!((light.0, light.3), ([0x2F, 0x7F, 0xE6], 0.35));
        let liquid = water_colors(&crate::theme::Theme::Liquid.palette());
        assert_eq!(liquid.0, [0x6C, 0xCB, 0xFF]);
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
                        let shape = build(&factory, glyph, side, D2D1_FIGURE_BEGIN_HOLLOW).unwrap();
                        let bounds = shape
                            .GetWidenedBounds(glyph.stroke(side), Some(&style), None, 0.01)
                            .unwrap();
                        assert!(
                            bounds.left <= bounds.right && bounds.top <= bounds.bottom,
                            "{glyph:?}: empty geometry"
                        );
                        // Half a pixel of slack: the cloud's snapped rails bow its arcs out a hair.
                        assert!(
                            bounds.left >= -0.5
                                && bounds.top >= -0.5
                                && bounds.right <= side + 0.5
                                && bounds.bottom <= side + 0.5,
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
                    Seg::M(x, y)
                    | Seg::L(x, y)
                    | Seg::A(_, _, _, x, y)
                    | Seg::C(_, _, _, _, x, y) => (x, y),
                    Seg::Z => panic!("no end"),
                };
                // Battery: the four body rails and the nub land on whole px; a corner keeps radius and chord.
                let battery = place(Glyph::Battery, side);
                for (index, x) in [(3, true), (7, true), (10, true), (0, false), (5, false)] {
                    let (px, py) = end(battery[index]);
                    crisp(if x { px } else { py });
                }
                let Seg::A(radius, ..) = battery[2] else {
                    panic!("corner")
                };
                assert!((radius - 2.0 * k).abs() < 1e-3);
                let (a, b) = (end(battery[1]), end(battery[2]));
                assert!((b.0 - a.0 - 2.0 * k).abs() < 1e-3 && (b.1 - a.1 - 2.0 * k).abs() < 1e-3);
                // A disc: its centre is on the stroke's phase grid, its radius whole px.
                let info = place(Glyph::Info, side);
                let (left, Seg::A(radius, ..)) = (end(info[0]), info[1]) else {
                    panic!("disc")
                };
                let right = end(info[1]);
                assert_eq!(radius, radius.round());
                crisp((left.0 + right.0) / 2.0);
                crisp(left.1);
                // Limits: the needle starts on the dial's centre.
                let limits = place(Glyph::Limits, side);
                let Seg::A(radius, large, sweep, ..) = limits[3] else {
                    panic!("dial")
                };
                let pivot = centre(end(limits[2]), radius, large, sweep, end(limits[3]));
                let needle = end(limits[0]);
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
