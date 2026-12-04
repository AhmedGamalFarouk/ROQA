# Widgets: a small companion shelf

Design handoff, 2026-12-01. Mode: Operate. Design only; no application code changed.
Authority: AGENTS.md, cook/brand/BRAND.md. Impeccable context and Operate guidance informed this pass. The explicit delegated brief supplies the audience, outcome and constraints; no discovery interview or independent reviewer was run. Project context and brand take precedence over missing PRODUCT.md / DESIGN.md. Mock values are synthetic, not live readings.

## Placement fact and build boundary

Current `Tab::available` excludes Widgets and Limits, and `graphics/tab_art.rs::page` draws nothing for Widgets. The six actual dock widgets are Weather, Prayer, Calendar, Water, System and Timer. Existing notch pages include Weather, Prayer and Timer. `widgets.rs` owns system sampling, month arithmetic and preferences, rather than a current notch dashboard renderer.

Build sections 1–5 first: these improve reachable surfaces. Section 6 supplies a complete notch Widgets layout if the Chief chooses to restore that page in the parent task. Do not silently re-enable it, change saved tab flags, add a new settings option or remove dock widgets. This is a placement decision, not a visual decision for the implementer. If restoration is outside the parent task, section 6 remains a documented future layout, and the existing notch Weather/Prayer/Timer treatment still fulfils the reachable-notch part of this handoff.

Existing reference `cook/stills/r20/10-widgets-rest.png` was inspected: it displays Timer despite its filename. Treat it as historical Timer evidence, not current Widgets evidence. No live session or fresh capture was run. Current code spans, not stale screenshot names, establish inventory and interactions. No graphify graph exists in this checkout; no graph was generated.

## 1. Shared geometry, ink and character

- All coordinates below are DIP, from the drawn body's top-left. PNG sheets render at 2 pixels per DIP; the small specimen is the actual layout, not a screenshot of running ROQA. Sheet headings and captions are handoff annotations outside the app.
- Preserve dock slot widths: Weather/Calendar/Water/Timer 86, Prayer 108, System the existing normal button width. Preserve fitting order, widget limit, RTL placement, monitor selection, tucked/full-screen behavior and user visibility settings.
- Dock chip content: 20-square outline glyph at left +9, value +34, 13/500 text vertically centred. System remains glyph-only. Glyphs neutral even when a timer runs; reserve Lamp for progress or selection. Dock hover backing is neutral, inset 2 horizontally, 36 high, radius 18. Replace any generic accent wash with the theme's neutral hover fill.
- Default popup width 304. Calendar height 288, Weather 176, Prayer 240, Water 188, System 248, Timer 188. Include shadow outside these bounds, not in the hit shape. Keep the existing owned popup placement at its originating chip; clamp to that monitor's work area. No pointer tails, detached floating badges or tooltips.
- Popup outer shape is a capsule-derived panel: radius 40, 26 side inset for content; internal filled tile radius 14 = 40−26. Rows/chips are capsules with radius half-height. No stroked container, separators, nested cards, gradients or new blur. Existing themes retain their material rendering.
- Header at (26,16,252,22), title 15/600. Content starts y48. Prominent readings 28/600; countdown 30/600; body 12/400; supporting labels 10.5/500. Segoe UI Variable, tabular numeric advances. Secondary text must retain 4.5:1 contrast; do not implement it as arbitrary opacity over translucent material.
- Popup headers are neutral. Do not duplicate mascot eyes inside each dock popup: ROQA remains one companion in the notch. Character comes from rounded alignment, warm action language and a brief response to a real action. Existing notch eyes remain the single mascot.
- Classic: body #000000, raised neutral #26262A, track #3A3A40, primary ink #FFFFFF, secondary #9A9AA3. Light: body #ECEEF2, raised #C6CAD1, ink #14161A, secondary #454B54, Lamp #9A5200. Use existing palette equivalents for Midnight, Frosted tint and Liquid glass; no new palette or theme setting.
- Lamp #FFB454 on dark belongs only to eyes, the one primary action, progress fill, selected indicator, today marker, prayer sun or muted-mic dot. No new accent warning colour. Inactive weather suns and water drops remain neutral. Selected rows use neutral fill and a small Lamp mark, not amber text.

## 2. Dock widgets and popup layout

### Weather

Chip keeps the real temperature, e.g. `29°`; never add fabricated comfort advice.

Header `Weather` (or actual existing location title when available). At y48 a 28-DIP reading at x26, condition at (108,54,170,18). Optional actual range shares x108, y74. Three forecast columns at x26/110/194, y104, width84, height46: actual time 10.5, neutral weather glyph 16, temperature 12. The columns share one background band (26,98,252,52), radius14, with no cell boxes. Use the popup's existing three-hour limit; the notch may retain four forecast items.

Read-only: clicking forecast cells does not suggest a new detail screen. Loading replaces the main reading with `Getting weather.`; no spinner. Missing city uses existing `Set city` action only if that action is already wired on that surface. Error: `Weather couldn't update.` and `Try again in Settings.`; do not claim a retry is scheduled unless it is. Cached usable weather may remain visible with `Weather may be out of date.` only when actual stale state exists.

### Prayer

Chip remains next prayer name + current countdown; reserve space for `Maghrib 12 min` within 108 DIP, truncating the name before the countdown if needed. Never abbreviate arbitrarily or shrink text.

Header `Prayer`. Summary at (26,48,252,28): actual next name 24/600, countdown right 12/500. Five rows at y88+26i, width252, height24: prayer name left, time right. Next row neutral fill; 3×12 Lamp capsule at x30, row centre. Text x40 on every row to align. No coloured row name. In the popup a sun arc is unnecessary duplication; the notch retains its prayer sun arc. Rows are read-only unless existing actions already support choosing them. Preserve locale/time formatting and Adhan behavior. Unavailable: `Prayer times aren't ready.` with factual existing configuration message; no empty five-row placeholders.

### Calendar

Chip `Tue 1` uses the real local date. Header month/year at (26,16,196,22). Previous/next are explicit named controls in the bottom row, not tiny chevrons with hidden meaning: `(26,242,122,28)` `Previous month`, `(156,242,122,28)` `Next month`. These invoke existing MonthBack/MonthNext. At supported date bounds disable the relevant action and retain its footprint.

Weekday row y56, 7 columns of 36 DIP from x26. Six date rows y80+24r, height24, same columns. Each cell centred. Current local day gets a 22×22 Lamp circle, dark ink on dark-theme Lamp and white ink on Light-theme Lamp. Spillover days remain blank, matching current month_grid behavior. No selected-date state, event dots or calendar integrations. Dates are read-only. The two footer actions are neutral, not primary. Sunday/Monday order follows week_sunday. Keep browsed month in the existing shared state; do not reset it on each refresh.

### Water

Chip keeps `3 of 8`. Header `Water`. Hero reading `3 of 8 glasses` at (26,48,252,34), 24/600. Progress (26,92,252,6), radius3; fill uses actual clamped goal fraction. Actions at (26,120,164,32) `Add a glass` and (198,120,80,32) `Undo glass`. Add is the single Lamp primary action; Undo neutral. Map Undo directly to existing WaterRemove, not a second historical undo stack. At zero keep Undo visible but disabled, neutral ink; do not shift Add. Supporting row (26,160,252,14): `A little at a time.` until goal, `Your daily goal is met.` after goal. These are labels, not queued notices.

After add: number updates immediately, progress settles to new value, button compresses/rebounds once. No splash, rising droplets or idle liquid simulation. At/beyond goal preserve true count, clamp fill to 100%, keep Add and Undo usable. Existing goal and storage rules remain. No added persistence or reminder scheduler.

### System

Chip is the existing neutral system outline glyph; no live CPU badge. Header `System`. Processor row (26,50,252,34), Memory y94, Disk y138: label left 12, percent right 12/600; 4-high capsule meter at each row's y+24. All three fills Lamp because they encode actual progress/usage, never separate semantic colours. Memory/disk detail right uses existing used/total text at 10.5 if it fits, otherwise a second line inside that row; percent is never ellipsized. Disk label includes the selected drive only when available.

Network occupies (26,186,252,38): `Network` at top; `Down 2.4 MB/s` and `Up 180 KB/s` beneath, in two 126-wide columns, 10.5/500. Preserve configured bit/byte units and true formatter output. Widen no popup for long units; formatter or text clipping must preserve the unit. First rate sample `Measuring.`. Failed sources display `Unavailable` per row, with no bar fill; 0% is a real measurement, never a missing-value substitute. No sparklines, health grade, CPU mood, historical chart, fake capacity or emotional warning.

### Timer

Chip keeps mm:ss/h:mm:ss and existing soonest running/paused countdown selection; no stopwatch or completed timer chip. Paused gets a neutral pause glyph/explicit text in popup, not only dimming. Preserve slot width and digits; no seconds bounce.

Header `Timer` or existing short timer label. Hero (26,48,252,38), centred, 30/600. Supporting label at y86: `Time left` or `Paused`. Progress (26,108,252,6) uses elapsed fraction, matching existing timer rows. Action row y132 height32: running `Pause` width122 then `Add 5 min` width122; both neutral. Paused: `Resume` Lamp primary, then neutral `Cancel`. Positions x26/156. Controls update popup in place. Do not add a Start action to a chip that is absent when idle. Finished countdown hands off to existing notch alert and chip disappears by existing logic; no second finish notice from the popup.

## 3. Interaction and motion contract

Use existing `motion.rs` curves and the one existing frame clock. Never introduce an independent animation timer, worker or idle repaint.

| Trigger | Visible reaction | Curve / bound |
|---|---|---|
| Dock pointer enter | neutral hover backing appears; glyph/value stay anchored | settle, existing 260 ms |
| Popup open/close | use shared menu reveal/lifecycle; content stays aligned | existing shared motion; if retuned, slide 240 ms |
| Action press | only pressed capsule scales 1→0.97; text stays optically centred | pop recovery, 360 ms max |
| Add/Undo water | number changes immediately; fill interpolates once | settle 260 ms |
| Month navigation | old/new month shift 8 DIP in direction and crossfade; footer fixed | slide 240 ms |
| Numeric data refresh | replace text in fixed slot; no glyph travel or bounce | immediate, no new animation |
| Timer pause/resume | label + controls change in place; progress stays at measured value | settle only if an existing transition is used |
| Goal first crossed by Add | existing notch eyes may use existing happy pose once, only if already visible | pop ≤360 ms; no forced notch opening |

Fast motion uses existing in-app time multiplier 0.6 and overshoot clamp. Do not consult the Windows Animation effects switch. No blinking progress, breathing rings, wave loops, periodic greetings or added idle eye timers. Conflicting older brand motion prose never overrides AGENTS.md's event-driven rule. Updating stats and a running countdown at their existing visible deadlines is data refresh, not a licence for frame-by-frame animation.

Popup entry, pointer transfer, actions, Escape/outside dismissal and dock tuck use existing owner APIs. Never open a second popup over the first; no new hover tooltip. Preserve ownership before asynchronous work, hold tuck until exact dismissal, discard stale system answers. Hovering read-only data does not create a button fill. Existing keyboard handling remains; any new footer/button uses existing menu focus and activation paths. No new Narrator/UI Automation work.

## 4. Existing notch pages

Retain current 360×128 body, flare14, radius40, existing rails, header eyes and notice/footer allocation. All coordinates within body; side content x26..334. Do not add extra small faces or a widget label above an existing page title.

- Weather: actual title at (26,10,120,18). Keep header eyes at body centre. Main reading (26,38,132,36) 28/600 with neutral 20 glyph beside it if space permits; condition (26,78,132,16). Forecast shared band (174,38,160,60), radius14; retain hour/day switch and real item count. Each column shows actual label, neutral glyph and temperature using 10.5/12 type. Use existing footer slot; all long city/condition strings ellipsize in their slots. No synthetic weather advice. No happy/sad weather illustration.
- Prayer: header unchanged; next name (26,34,164,28), countdown (26,64,164,18). Existing sun arc fits (200,38,134,40), accent only on prayer sun and elapsed progress. Five prayer capsules across x26..334 at y90, width56, gap7, height26; next selection is a 14×3 Lamp dash underneath, not amber name text. Names at 10.5, times at 11. Keep actual Hijri header cue in its own existing slot, clipped before eyes. No motion unless data or interaction changes.
- Timer: keep its existing modes, presets, focus/reminder/stopwatch behavior and control positions. Use 30/600 fixed-width countdown, 6-high elapsed progress capsule, neutral running Pause and +5 min, Lamp only for the one existing Start/Resume action. Header eyes may lean toward the countdown through the existing pose logic; no new pose scheduler. Preserve focus/rest wording and completion behavior rather than introducing new celebratory messages.

Water, Calendar and System stay dock-first until the placement decision below. Do not relocate them as an implementation shortcut.

## 5. States, small work areas and theme checks

| State | Required treatment |
|---|---|
| Default | readable value, neutral icon; no visible tooltip or activity animation |
| Hover/focus | filled neutral capsule for actionable control; focus never conveyed solely by hue |
| Pressed | bounded local compression, immediate actual action |
| Disabled | retain bounds, no press/hover animation, use palette disabled ink; no fake zero |
| Loading | static `Measuring.` / `Getting weather.` in the value slot; no shimmer |
| Error | per-source `Unavailable` or factual short message in neutral ink; no red/amber warning tile |
| Long content | fixed numeric/unit slots; ellipsis only for names/conditions, never vital timer digits |
| Work area too small | existing menu scrolling/fitting wins; keep action rows reachable; never move to primary monitor |
| Dismissed/hidden | no visual work or extra sampling; real countdowns keep existing deadline semantics |

DPI is scaling, not density reduction: no font shrinking at 125/150/200%. Test geometry and hit bounds through existing effective DPI and RTL conversion. For a work area narrower than 304 DIP, use the existing popup fitting mechanism and row presentation rather than negative margins or a monitor switch. Frosted/Liquid keep their existing baked surface treatment; no wallpaper sampling, backdrop worker or live blur. Check secondary text contrast on actual composed material. Theme differences change material and ink only.

## 6. Conditional notch Widgets page, fully dimensioned

This plate is conditional because the current tab is unavailable. Restore only on explicit Chief placement instruction; do not infer a new settings default from this mock. Reuse the old Widgets identity/flag/order machinery if restoration is chosen, with no new configuration key. Parent must reconcile current five-item order before implementation, never index Widgets into an array that excludes it.

Body 420×164; concave top flares14, bottom radius40. Header `Widgets` (26,10,120,18), existing eyes centred at (210,19), no extra clock in header.

- Calendar region (26,38,226,92), neutral filled tile r14. Real month/day line (38,46,202,18), 12/600. Seven weekday labels from x38, y72, pitch28; seven dates y91, 24-square hitless cells. Today circle22 Lamp. The week is read-only; current week crosses months correctly using existing date helpers. Calendar click across the tile opens the existing owned Calendar detail popup anchored to this originating notch HWND, not to a guessed dock. Only add this path if the existing menu owner contract can preserve the origin explicitly; otherwise the tile stays read-only in the first restored build. No separate date selection mode.
- Water region (260,38,134,44), neutral filled r14. Label `Water` x272,y44,12. Explicit `Add` capsule (352,44,30,24), Lamp, label `Add` at 10.5/600. Value `3 of 8` below the label at (272,62,68,14); progress (272,76,110,5). Only Add is clickable and invokes existing WaterAdd behavior. The tile itself is read-only. Undo remains available in the dock Water popup; do not invent a second history stack or a hidden right-click action.
- Battery region (260,90,134,40), neutral filled r14. `Battery` x272,y96,12, actual percent right; status `Charging` / `On battery` / `Plugged in` at y112,10.5. No battery device: `No battery` and omit percent. Low: `Battery low` plus the existing neutral bolt/warning glyph, never red or a Lamp warning fill. Existing power events and low_at/pill_low preferences win. Battery is read-only; not a second power settings shortcut.
- Footer (26,138,368,14): actual local `Tue, 1 December` left; actual clock right, 10.5/500. This does not introduce a seconds display. Existing notice allocation grows the body beneath content; never replace this footer with a late writer. Existing rail attaches beneath the grown body.
- System remains in its dock popup: the small page cannot honestly display four system sources plus a readable calendar and water controls. No new system-summary carousel.

The mock shows the authoritative explicit Add variant. If this page is restored, reuse values already present and the same source/formatters as dock widgets. Never introduce a second polling path or a per-monitor copy of sampling state. No new persistent widget layout editor.

## 7. Performance and implementation order

1. Neutral dock hover, shared typography and popup geometry. Preserve current actions and owned popup flow; avoid restyling unrelated app/context/tray menus. Reuse existing row renderer where possible; add narrowly scoped widget layout metadata only where month grid or action alignment cannot fit current row types.
2. Water and Timer: strongest visible feedback with existing mutations. Implement fixed control footprints, primary-action rules and missing/paused states.
3. Calendar header/grid/footer and Prayer aligned rows; preserve month bounds and shared month state. Then Weather forecast band.
4. System layout with existing worker/data lifecycle. `refresh_stats` currently requests samples only for an open System popup, with STATS_STEP=1 second; retain that boundary. Do not move CPU/network reads to the UI paint path. Repaint only if displayed values changed. Static errors and labels do not schedule work.
5. Existing notch Weather/Prayer/Timer neutral/material consistency. Keep shared eyes code and motion; do not reopen the broader mascot redesign already happening elsewhere.
6. Conditional restored Widgets page only after parent placement decision. Match the supplied geometry; no implementer redesign.

No new dependencies, fonts, embedded bitmap illustrations, workers, background stats feeds, continuous effects, persistent sample history or configuration. Mocks are reference files, not runtime assets. All geometry can be drawn through existing D2D/glyph/text helpers. No CreateRoundRectRgn; separate popup rendering uses NativeWindow::present per existing ownership/render path.

## 8. Evidence and acceptance

Reference files: `widgets-sol/01-dock-popups.png` (all six dock popups), `widgets-sol/02-notch.png` (three existing notch pages + conditional Widgets), `widgets-sol/03-states-themes.png` (Light and Midnight water, paused timer, missing system). `widgets-sol/draw_mocks.py` reproduces the reference PNGs with Pillow and installed Segoe UI fallback. It creates design artifacts only, not live captures. Mock fonts use installed Segoe UI; application uses Segoe UI Variable. Frosted/Liquid materials must be judged in the native renderer, not simulated from a flat PNG.

Before landing implementation: rust-best-practices applies, run verify.ps1 and report release exe bytes and byte delta. Current reference release exe observed 2,245,632 B; design-only byte delta is 0 B. This pass did not run verify.ps1 because it changes only design artifacts.

Implementation acceptance: all six reachable dock widgets retain actions and real data; calendar navigation/rollover and Water undo work; pause/resume/+5 use correct timer; first/missing system sample stays distinct from zero; popup ownership/tuck/second-monitor placement remain correct; no tooltip/new idle work; glyphs/ink/one-primary rules hold across all five themes; no clipping at effective DPI 100/125/150/200% and RTL; notice rows remain separate. Run second-monitor native checks using existing scripts/capture harness after implementation. Do not claim these design stills prove live behavior.
