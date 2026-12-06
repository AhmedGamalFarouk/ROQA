# Roomier dock sliders

Implementation-ready design, 2026-12-06. Mode: Operate. Scoped refinement of the dock Volume and Brightness popups. This supersedes only their visual geometry in `dock-sliders.md`; it does not redesign Quick/Command Center. Mock PNGs are illustrative, not captures of ROQA.

## Evidence and direction

Inspected current checkout at HEAD `5c844eb9d415ac40dfc8c98852b57b85748b33aa`, including shared uncommitted changes. `edge::list_layout` makes a 256 DIP panel with 6 DIP insets and 36 DIP rows. `graphics::paint_list` paints the entire level row as the track, then overlays the name and percent; after icon space and the 48 DIP value reservation, only about 156 DIP remains for a name. The apparent spacious track doubles as the text background. `dock_menu::message` maps that whole row to 0–100, including text. These are the causes of the cramped appearance.

Important implementation truth: `host/levels.rs::Levels::rows` already appends all output devices inline when there is more than one. It does not open a separate chooser on the master name. Only app icons mute in these dock popups; the master has no mute button. Preserve those behaviors, despite the older brief's different description. Pending and unsupported brightness are inert `Item::Label` rows. Monitor order is `(work.x, work.y)`; the originating dock's monitor is called “This screen”.

Impeccable context ran successfully with `--target src/dock_menu.rs`. It found no PRODUCT.md/DESIGN.md; this scoped refinement uses AGENTS.md, BRAND.md and the incumbent implementation. Layout assessment performed in-thread because this designer brief forbids subagents. Mechanical layout detector on `edge.rs` and `dock_menu.rs` returned `[]`; it cannot inspect Rust drawing geometry, so this is not visual validation.

Primary reading path: name and value, then an unobstructed rail. App rows follow the master at the same rhythm. Device choices are a quieter group, separated by space. No section headings, new settings, disclosure buttons, tooltips or new interaction modes.

## Geometry contract

All numbers are DIP at 96 DPI. Coordinates below are relative to the painted panel, excluding the existing transparent 8 DIP window margin on each side. Use `dock::px` at the originating dock's DPI; derive shared edges once to prevent cumulative rounding errors. Normal panel width **360**, horizontal and vertical padding **16**, outer radius **40** (clamped to half panel height). Keep the existing antialiased layered surface, material, shadow and popup reveal.

| Element | Exact rectangle / rule |
| --- | --- |
| Slider/state row | x=16, width=328, height=72; first y=16; subsequent y +=72 |
| Name line | x=16, row y+8, width=268, height=17; single line |
| Value | x=292, row y+8, width=52, height=17; trailing aligned; 8 DIP name/value gap |
| Rail | x=56, row y+36, width=288, height=24; radius=12 |
| Icon target | x=16, row y+32, 32×32; visible 20×20 centered at (32,row y+48) |
| Fill | starts at rail left; width=288×clamp(percent,0,100)/100; radius=min(12,fill width/2) |
| Device group gap | 12 after the final slider/state row, only if devices exist |
| Device choice | x=16, width=328, height=48, radius=24; successive rows contiguous |
| Selected-device dot | x=30, center y=row y+24, diameter=6; slot is reserved on every choice |
| Device name | x=48, row y+7, width=280, height=34; at most two 16.25 DIP lines |
| Bottom padding | 16 after last visible row |

Panel height = 32 + 72×S + (12 + 48×D if D>0), where S includes master, every app, quiet/no-device state and every brightness monitor; D is the existing number of device choices. No new header. A master plus three apps is 360×320; three brightness monitors is 360×248; master plus quiet state plus three devices is 360×332. Add 16 DIP to width and height for the transparent window frame.

Label line: Segoe UI Variable Text, **13 DIP / 500**, line height 16.25. Value: **13 / 500**, tabular numerals, same line height. Device labels: **13 / 400**, 16.25 line height; selected choice 500. State copy below a monitor/name: **12 / 400**, 15 line height, x=56, row y+40, width=288, height=16. Quiet/no-device text occupies the top name line at 13/400. No custom font asset or typography outside BRAND.md's existing label/body scale.

## Paint and interaction must share geometry

Derive a single set of visible row, rail and icon rectangles for both `Menu::paint` and `Menu::message`. Specialize only menus whose origin is Volume or Brightness; a generic `Item::Level` test would accidentally change Command Center. Do not globally change `ROW_H`, `LIST_W`, `MIX_ICON` or generic menu drawing. A small local geometry function is enough; no generic layout framework.

Map level changes against the **rail**, not the enclosing row: round(100×(pointer_x−rail.left)/rail.width), clamped 0–100. Preserve the current full-row press/drag gesture: pressing a name, value or the row's surrounding blank area adjusts that row using the same rail mapping; left of the rail is 0, right is 100. There is no separate clickable label affordance. For app rows only, the 32×32 icon target takes priority and toggles mute. It remains a mute target while an icon is pending; use the existing speaker glyph as fallback rather than silently changing the action when the bitmap arrives. Master speaker and brightness sun are neutral identifiers, with no new button action; presses there follow the existing row-level adjustment. No master mute control is added.

Keep pointer capture, release/lost-capture handling, app/session indices, wheel ±3/Shift ±1, keyboard selection and existing offset scrolling. Wheel selection remains row-based, including its name area; inert states never receive level events. Device choice hit area is the full 328×48 row; selecting preserves the existing default-device operation and failure route to Windows Sound settings. Choice rows stay inline and are not collapsible.

Only the rail has a track fill. Name and value remain on the panel, legible at every percentage. Rail track uses the existing theme track recipe (ink 0.30, documented contrast exception); Lamp fills only the progress. No accent wash over an entire row. Hover uses a neutral 0.12 ink fill on the icon target for mutable app icons, or on the device capsule. No persistent row cards or outlines. A neutral speaker/sun outline uses the existing 20 DIP grid, 1.75 DIP stroke, round caps. App icons remain the real available icons; the mocks use neutral placeholders and explicitly say so.

## Content and states

- Long level labels use measured end ellipsis in the fixed 268 DIP name box; never reduce type, wrap into the rail or cover the value. Preserve the original source string in memory. There are no tooltips or marquees. Device choices wrap at whitespace to two lines, then measured end ellipsis on the second. Device names come from Windows, so sentence-case rewriting and the seven-word product-copy limit do not apply to them.
- Muted keeps the stored percentage as a dimmed fill (existing `accent_dim(true,0.40)`), shows “Muted” in the reserved value box and dims the app icon to 0.40. Keep the name at primary ink so the app can still be identified. Do not falsely show 0% if the stored level is nonzero. Preserve existing behavior where dragging changes/unmutes the level.
- Brightness pending shows the monitor name above, “Reading” in the lower control slot. Unsupported shows “Not supported” in that slot. Neither paints a fake rail or percentage; both keep the same 72 DIP slot so worker responses do not shift other monitors. Name uses primary ink; status uses secondary 0.62 ink so it is readable rather than visually disabled. No spinner or new timer. Retain the existing read timeout and write throttle.
- “Nothing is playing” and “No sound device” keep the existing inert row and source ordering. The quiet row retains 72 DIP for the smallest implementation and stable spacing. A no-device row has no rail/icon action/value; any existing appended app/device rows remain present as the source provides them. No synthesized devices or apps.
- No volume device list when the source exposes only one device. When several are present, reserve the selected-dot slot on every row, keep each name aligned and use Lamp only for the current dot. Hover is neutral; selection is still legible without hover.
- All seven themes reuse current palette body, ink, shadow and glass rendering; Light uses #9A5200 progress, dark themes #FFB454. No geometry or type changes by theme, no live blur, new animation or background work.

## Fit and multiple monitors

Resolve monitor/work area/DPI from the originating dock HWND and pass it through existing owned placement. Both dock instances list every brightness target in the existing spatial order; only “This screen” changes. Never assume a primary monitor, change enabled-monitor settings or move a foreign HWND.

Prefer 360 DIP width. If the available work width cannot fit its 16 DIP transparent margins, reduce panel width to the available width minus those margins, down to 280 DIP; keep insets, value and icon targets fixed, giving width−92 to the name and width−72 to the rail (208 DIP rail at 280). If even 280 cannot fit, use the existing fitted-DPI technique for this popup until one complete row and margins fit, never clip the right end. Fit is based on the space above the originating dock, not the entire screen. Keep all coordinates in the same effective DPI for paint and hits.

Tall lists use existing list offset/scroll navigation with variable row heights: compute the largest contiguous visible prefix from the current offset whose summed heights plus 32 padding and any visible group gap fit. Show only complete rows. Apply the device gap only at a visible slider-to-device boundary. Use the same prefix sums in sizing, hit tests and scroll selection; never index a row with the old `index×36` formula. At least one full row must fit via effective-DPI fallback. No new scrollbar, pinned header, pagination control or scrolling gesture. While dragging, retain the held row identity and existing refresh suppression; async app/device updates must not redirect a drag.

## Mock stills and limits

All PNGs are native **1 px per DIP**, Classic theme, resting popup reveal=1. They have the existing 8 DIP transparent margin and no annotation inside the product. Captions in `index.html` label them as design mocks. Text is rasterized from installed Segoe UI Variable; app symbols are neutral illustrative placeholders, not extracted app assets. Values and device names are fixtures. PNGs are layout evidence, not proof of Direct2D text metrics, live shell input or theme behavior.

- `roomier-sliders/volume-apps.png`: master plus three app rows, one muted.
- `roomier-sliders/brightness-monitors.png`: three monitors, one pending, one unsupported.
- `roomier-sliders/device-chooser.png`: inline three-device chooser and quiet state.
- `roomier-sliders/long-labels.png`: truncated master/app names and two-line long device choices.
- `roomier-sliders/index.html`: viewable gallery with honest captions.

Live baseline not captured: existing capture pass sources contain no Volume/Brightness-specific phase, and two running ROQA processes were observed. Running broad capture would stop/restart existing sessions without supplying this baseline. No new capture script, owner-store edits or app control were performed. Baseline is the focused source evidence above. Existing exe observed at 2,556,416 B; this design builds nothing, delta **0 B**.

Design verification: inspected all four PNGs at native size and the rendered 800 px gallery. Names, percentages and muted readouts remain separate from the rails; monitor state transitions reserve equal-height slots; device labels wrap inside their reserved space. Corrected a shell-encoding ellipsis artifact in the long-label mock and the gallery's fallback text contrast. Repeated layout detector returned `[]`; no hook finding was suppressed or left standing. These mock checks do not replace native implementation tests or the live checks below.

## Implementation handoff and verification

Rust implementer reads `.agents/skills/rust-best-practices/SKILL.md`. Expected source touches: `dock_menu.rs` (dedicated levels geometry, sizing/visibility/hit mapping), `graphics.rs` or a focused graphics helper (separate name and rail paint), `edge.rs` only if needed for narrowly shared rail math/types, `host/levels.rs` (structured pending/unavailable name/status and stable row role metadata), relevant graft cards. Reuse existing source paths and avoid `host.rs` growth. Preserve public owner APIs, data-source lifecycle and Command Center layouts; no `command-center.md` edit. Resolve visual roles explicitly from popup origin/row metadata, not translated display strings. Source paths are proposed, no production files were edited by this designer.

Required checks: `scripts/verify.ps1`; focused geometry tests at 96/120/144/192 DPI for row boundaries, 0/50/100 rail mapping, app mute target vs drag, inert states, device switching and mixed-height list offset, narrow/short work areas and negative-origin second monitor. Verify all seven themes at 0/1/50/99/100 and muted, including 100%/“Muted” label widths and ellipsis. Second-monitor live check: open by hover/click, drag to both endpoints, wheel/Shift, app mute, device change/failure route, async reading transition, long names, close/reopen, dock hold/tuck and monitor topology change behavior as currently implemented. Confirm no idle work was added and record actual release byte delta. These checks are for the implementer; design-only `verify.ps1` is not run.
