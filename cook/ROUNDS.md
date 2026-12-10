# Design QA ledger (short)

Bar: 8.5 in each dimension (rubric: `cook/RUBRIC.md`). Scores are critic opinions, not measurements. Owner approval is never inferred.
Full r07/r09 detail: `cook/archive/ROUNDS-r07-r09.md`. One row per round below; add a row, do not add prose.

| Round | Commit | Exe bytes | Shape | Color | Motion | Icons | Type | Coherence | Mean | Critics | Notes |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
| r07 | 30fc488 | 1,175,552 | 8.0 | 8.0 | 7.0 | 8.0 | 7.8 | 6.8 | 7.60 | Opus, Sol, Sonnet | lenient panel |
| r09 | a68fd90 | 1,183,232 | 7.4 | 7.1 | 6.8 | 6.5 | 7.2 | 6.65 | 6.94 | Opus x2 | stricter panel; not comparable to r07 |
| r10 | 055df55 | 1,183,232 | 8.0 | 8.4 | 7.5 | 7.4 | 8.1 | 8.0 | 7.90 | Luna x1 | `cook/compare/r10/critic-codex.md`; 13 r09 defects fixed |
| r12 | bcc7a98 | 1,176,064 | 8.4 | 8.2 | 7.8 | 8.0 | 8.3 | 8.2 | 8.15 | Luna x1 (partial view) | `cook/compare/r12/critic-codex.md`; hotkeys removed, Settings/Limits/Media/Widgets fixes; Settings pages after Notch not captured |
| r931 | fb2a82d | 2,672,640 | 7.9 | 8.1 | 8.5 | 7.9 | 7.8 | 8.0 | 7.99 | Sol 6.1 (8.23), Opus 5.5 (7.75) | `cook/compare/r931/critic-*.md`; first round on repaired capture tool and r932 dock menus; spread 0.48, no tie-breaker; confirmed by both: Settings combo list square with blue border, white app glyph lost on Light dock |

## Standing adjudications (do not re-raise)
- Eyes absent from collapsed/open stills: idle-triggered by design.
- Light theme amber `#9A5200` is deliberate (contrast).
- Prayer shows two highlights: one is past, one is next.
- Frame timestamps in eye bursts are capture sampling, not FPS.
- Settings on/off toggles stay amber (owner decision 2026-11-16).

## Never captured so far
Running-app previews (privacy), second monitor, populated Shelf, FPS. (Settings pages after Notch first captured in r13, after the crash fix.)

## Not yet confirmed on screen by the owner
Dock folders drag-create, Shelf Copied on a real clipboard, tab-glyph rail hover.

## Open live checks
Start, Search and Tray toggle behavior; Settings and notch glyphs at 125% and 150% scaling. The r18 images are a pre-redesign baseline. Historical frame counts describe the original runs, not the retained stills.
