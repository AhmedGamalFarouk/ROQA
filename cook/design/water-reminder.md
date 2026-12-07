# Water reminder notice

Mode: Operate. Motion: `water-fill-preview.html`. Mock: `water-reminder.svg` (illustrative 2x, Classic and Light, goal 8; not a live capture). Companion to `water-tile.md`; build both together. Brand and AGENTS.md hold: one clock, three curves, no particles, no glow, no tooltips.

## Decisions (owner, 2026-12-06)

1. A click on the Water dock tile adds a glass (`water-tile.md` decision 2 is decided, not open).
2. The water reminder has its own design, not the generic notice row. The person chooses **Drink** or **Snooze**.

## Layout (DIP, default notch size, same top-attached pill grammar as `notice-redesign.md`)

| Part | Bounds and styling |
|---|---|
| Body | 340 x 78, radius 39, centred like the rest pill, original glance stays on top (clock y=14). Same shadow and flares. |
| Row | `(10, 28, 320, 44)`, radius 22. Clip paint and hits to it. Only the upper glance can open the notch. |
| Glass | `(20, 34, 32, 32)`: the tile's `Glyph::Glass` and `glass_fill` drawn at 32 DIP (stroke 1.75, whole pixels), water in the blue of `water-tile.md` (per theme; 32 DIP glass also gets the wall sheen). Same level rule as the tile (`0.12 + 0.88 * n/goal`), same two-layer ripple and slosh (800 ms). Not in a tile or circle. |
| Title | x=62, y=46, Segoe UI Variable 13/600, primary ink: "Time for water". |
| Reading | x=62, y=62, 12/400, secondary ink, tabular: "3 of 8 glasses" (no ml here; the card has it). Text width 100 DIP; ellipsize, never touch buttons. |
| Snooze | `(170, 36, 72, 28)`, radius 14, neutral capsule, 12/600 primary ink. Secondary. |
| Drink | `(250, 36, 72, 28)`, radius 14, Lamp fill, ink `#14161A` (Light: `#9A5200` fill, `#FFFFFF` ink). The one accent action. |

The drawn capsule is the hit region. Row outside the capsules is inert (no dismiss by row click: the choice is the point). Replaces `Extra::Water`'s generic footer buttons ("Later", "Drank") with this compact layout; if the notch is already open the same row sits in the footer slot (`notice-redesign.md` expanded footer rules, 36 high there: glass 24 DIP, buttons 64 x 24).

## Actions

- **Drink**: same path as the tile click and the card's "Add a glass" (`water_drink`, stored, tile animates). One glass per click, after the existing 500 ms settle guard; stale presses cannot act on a replacement.
- **Snooze**: hides the notice and re-arms the one water deadline to **10 minutes** from now (matches the Reminder notice's "Snooze 10 min"), never later than the next regular slot, and never outside the active hours (past the last hour it behaves like today's "Later": the clock gives tomorrow's first slot). It reuses Later's dismissal path (clear, promote the waiting notice, close) plus `water_due = min(now + 10 min, regular slot)`. Silent: the chime only plays when a reminder appears, never on a snooze. No toast.
- The notice's 8 s hold (`PRAYER_NOTICE`) is unchanged; expiry without a choice acts like Later (next regular slot), not like Snooze.

## After Drink (all on the same notice, no second pill)

1. Buttons fade out over 120 ms (`slide`, 5 DIP rise-fade like other notice exits); their hits die at once.
2. Glass level rises (`POP`, 360 ms) with the ripple (`SETTLE`, 800 ms), exactly the tile's add animation; reading slides to "4 of 8 glasses" (existing number slide).
3. Title becomes "One more glass" (existing copy), crossfaded 160 ms.
4. Hold 1.2 s after the ripple settles (about 2.0 s from the click), then the standard exit (240 ms `slide`, 5 DIP fade).
5. **Goal met by this glass**: ripple boost 1.8 (tile rule), the mascot's existing happy peek, title "Goal reached", reading "8 of 8 glasses", hold 2.4 s, then exit. No ring, particles or glow; goal brighten from `water-tile.md`; nothing accent.
6. Row click during the after-state dismisses it at once (existing settled row dismiss).
Replaces today's `pill_with(... Peek(Glass))` second pill (4 s): update in place, so a later writer never replaces anything.

## Enter and exit

Arrival: the compact row grows with the existing notice tween (no new curve); the glass water starts at its level with a gentle ripple (boost 0.6, `SETTLE`) once the row is revealed so it reads as alive. Exit: row retires with the standard fade; the glass freezes (no frames after). Only `settle`, `pop`, `slide` are used. `--fast` shortens all through `Tween`; Windows' Animation effects switch stays ignored.

## Slot, queue, grace

- One notice row, as today: `announce` returns false when the row is busy, the first refused water reminder waits (one slot), `promote_notice` rewords it for the current count and chimes then. A later water slot never replaces an earlier one; a second slot while one shows or waits is dropped (the deadline recomputes from the clock).
- If the goal is reached elsewhere (tile, card, notch +1) while the notice shows, `water_sync` retires it with the standard exit; the waiting one is forgotten. A count change from elsewhere rewords the reading and animates the glass.
- Hover grace is unchanged (`notice_grace.rs`: 1.8 s grace after admission, then the normal dwell opens the notch when hovering the glance; hover on the row neither extends the hold nor opens the notch). Stationary-pointer arrival never counts as opening intent.
- Full-screen suppression, explicit visibility and `Extra::Water` ownership in `interaction_owners` stay as they are.

## Themes

Seven themes change surface and ink only (body, row, capsule, text, glass stroke from `p.glyph`). The water is blue (owner exemption 2026-12-06, see `water-tile.md`); Lamp stays on the Drink capsule only (Light `#9A5200`). Mock colours: Classic body `#000000`, row `#141416`, Snooze capsule `#26262B`; Light `#ECEEF2`, `#DDE0E6`, `#CDD1D9`. Keep settled text contrast at least 4.5:1 on every theme, Frosted tint and Liquid glass included (use `text_ink`).

## Copy (7 words or fewer, no exclamation, no em dashes)

"Time for water" / "3 of 8 glasses" / buttons "Snooze", "Drink" / after: "One more glass" / goal: "Goal reached".

## Files an implementer touches

`power.rs` (`Extra::Water` stays; footer geometry/`buttons()` as 2), `layout.rs` (compact water row, one geometry for paint and hits), `graphics/notice_footer.rs` (labels, glass via the tile's glyph code, after-state), `host/notices.rs` (`drink_from_notice` updates in place; new `snooze_water`; `water_copy` drops ml), `host/notch_clicks.rs` (Quiet = Snooze, Primary = Drink, row inert). No new timers or threads beyond the existing deadline; frames only while animating.

## Acceptance

- Arrival, Drink (partial and goal), Snooze, expiry, queued-behind-another-notice, goal reached elsewhere, hover grace and full screen behave as above; second-monitor live check.
- Seven themes read; long goal numbers (30) and 150 percent DPI do not clip the reading or buttons.
- `scripts\verify.ps1` passes; report the exe byte delta. Implementer reads `.agents/skills/rust-best-practices`.

Design-only delivery: no source edits.
