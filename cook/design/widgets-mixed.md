# Widgets: mixed design (Sonnet + Sol + Gemini), 2026-12-01

Design only. Authority: AGENTS.md, cook/brand/BRAND.md. Sources: `widgets-sonnet.md`, `widgets-sol.md`, `widgets-gemini.md` (stills in their folders). Where this file is silent, the source named in brackets wins; where it differs, this file wins. An implement worker builds to this and does not redesign.

## Owner choices (2026-12-01)
1. Character: full companion. Voice lines in popups, eye moods (rain, adhan), happy peek on the water goal.
2. Notch: bring back the Widgets tab as a small `Today` tab (Gemini option 2, normal 360 x 128 notch, three tiles). Not Sol's 420-wide page.
3. Dock tiles: living icons, no resting capsule (Sonnet). Hover chip only.
4. Popups: Water pips + Timer ring (Sonnet).

## Decided by the mix (owner can overrule)
- Dock texts: Weather `29°`; Prayer `Asr 12m` and `Fajr 5:01` at an hour or more (Gemini, fixes clipping); Calendar `Tue` beside a leaf with the day number (Sonnet); Water `3/8`; Timer `18:04`; System glyph only.
- Glyphs: Weather by real code, moon after sunset (Sonnet); Water = filling glass (Sonnet, not Gemini's droplet); System = Gemini's gauge glyph (reads as "system", Pulse reads as health); Timer ring (Sonnet); Prayer turns Lamp under 15 min (Sonnet).
- No Lamp bars under tiles (Gemini's idea dropped; the icon already shows progress).
- Dropped: Gemini's `motion::breath` 3.2 s timer ring loop (breaks "no idle frames"); Sol's section 6 page (not chosen).
- Popup shell: Sol's geometry (width 304, radius 40, inner tiles radius 14, no separators). Gemini's radius 24 is dropped; do not touch Moon and Limits radius.
- Calendar popup: header with month centred and two capsule arrows, plus a `Today` capsule only when browsing another month (Gemini + Sonnet); click title also returns to today. Neighbour-month days stay blank (Sol; avoids noise). Today = Lamp circle, dark ink (white in Light).
- Prayer popup: header `Asr in 12 min`, Hijri date right (Gemini), small day line with Lamp sun (Sonnet), five rows, next row in raised capsule with Lamp dot, passed rows 50% ink. No amber text.
- Weather popup: hero temperature, place, condition, forecast band of real hours (3 to 4, no blank slot), glyph per hour. Voice line from rules below.
- System popup: Sol's layout (three meters + network row, `Unavailable` per row, `Measuring.` first sample) with Sonnet's caption (`All calm` under 30%, `Busy` 30 to 79, `Working hard` 80+). Meters Lamp fill. Sampling only while open, 1 s, as today.
- Timer popup: ring 96 DIP with time inside, mode caption, buttons `Pause` (Lamp) + `Add 5 min`; paused `Resume` (Lamp) + `Cancel`; paused ring and text 60% ink plus the word `Paused` (Sol: never rely on dimming alone).
- Water popup: pips, one per glass (up to 12, a bar above), `Add a glass` (the one Lamp fill), round minus when above 0 (maps to existing WaterRemove), caption `3 of 8`; goal reached: caption `Goal reached.`, button `One more`.
- Motion, three curves only: hover glyph pop 1.0 to 1.10 (pop 360); press 0.92 (pop); text change slides 4 px (slide 240); water add hop + fill (pop 360, settle 260); month change slides 8 px (slide 240); popup open 0.96 to 1.0 (pop), close settle 180; timer chip grows from 0 width (pop), leaves (settle 260). Fast motion x0.6, overshoot clamped. Nothing loops.

## Voice (7 words or fewer, sentence case, no `!`, no em dash, no emoji)
- Water by progress: 0 `Start with a fresh glass.` / under half `Off to a calm start.` / past half `Past halfway. Keep going.` / one left `One more glass for today.` / done `Goal reached. Nice work today.`
- Weather by rule, first match: rain soon `Rain soon. Take an umbrella.` (or Gemini's `Rain in 40 min. Pack a coat.` when the minutes are known); 35+ `Hot out. Drink some water.`; 10 or under `Cold out. Wear a layer.`; else none. No report: `No weather yet. Trying again soon.`
- Prayer within 1 min: `Asr is now.` Unavailable: `No prayer times here today.`
- System caption as above. Timer done: `Round done. Rest a little.`

## Eyes (existing moods and poses only, no new scheduler)
- Weather page: rain, drizzle or storm gives `Mood::Rain`.
- Prayer page: within 15 min of the next prayer gives `Mood::Adhan`.
- Water goal first reached by an Add: existing `Happy` once, only if the notch is visible; never forces the notch open.
- Timer done: `Happy` + one `Wave` (pop, no loop).

## Today tab (notch)
Bring `Tab::Widgets` back as `Today` inside the normal 360 x 128 notch: three tiles 104 x 76, radius 14: Water (tile shows pips-lite count and a `+1` Lamp capsule, the only click), Calendar (day number, weekday, Hijri date), System (meters, sampled only while this page is open). Reuse the old tab flag and order machinery; reconcile the current five-item order first, add no config key. Remove the unused `WIDE_W`, `WIDGETS_PAGE`, `WIDGETS_TALL` in `layout.rs`. Existing Weather, Prayer and Timer pages keep their layout and only gain the eye moods above. Gemini's idle-glance Water pill is not built (Today tab covers it).

## Performance (unchanged rules)
No new thread, timer, font, dependency. Frames only during a tween. System sampled only while its popup or the Today tab is open. Timer ticks only while a chip or popup is visible. New glyphs (Glass, gauge, calendar leaf, ring) are static paths in `graphics/glyphs.rs`. Report the exe byte delta.

## Build order (each step passes verify.ps1)
1. Glyphs and dock readings: Glass, gauge, leaf with date, ring, Weather by code, new texts and widths.
2. Tile hover and press pop, value slide.
3. Popup shell and item kinds (`Hero`, `HourTiles`, `Pips`, `Ring`, meters): Water and Timer first, then Calendar, Weather, Prayer, System.
4. Voice lines and System caption as pure functions with unit tests.
5. Eye moods and water-goal peek.
6. Today tab.
7. Second-monitor live pass: five themes, narrow dock, RTL, 100 to 200% DPI, fast motion.

## Not doing
Resting tile capsules, Lamp bars under tiles, breathing or looping motion, sparklines, per-widget settings, new widget kinds, tooltips, Sol's 420-wide page, battery tile, idle-glance water pill.
