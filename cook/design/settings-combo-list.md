# Settings drop-down list: rounded, borderless, theme-coloured (r931 defect, both critics)

Still: `cook/stills/r931/21-settings-combo-open.png`. Spec only; nothing built.

## What is wrong
- The closed combo is ROQA's own capsule (`settings_window/draw.rs:451` `combo_proc`, subclass set at `settings_window.rs:1054, 1246, 1291`). The open list is not ours: it is the Windows `ComboLBox` popup that every `CBS_DROPDOWNLIST` creates (`settings_window.rs:1045, 1237, 1282`).
- We already own its rows (`CBS_OWNERDRAWFIXED`, `draw_combo` at `draw.rs:184`, lit row = accent capsule) but not its frame. Windows draws the square corners and the blue 1 px border (likely the `DarkMode_CFD` theme set at `settings_window.rs:1982`; unproven, see probe).
- Rows are filled `pal.card` (`draw.rs:208`, `:204`, and `WM_CTLCOLORLISTBOX` `:373`), the same colour as the card behind. Once the border goes, the list would vanish on the card. It needs its own surface.
- The list covering the control below is normal drop-down behaviour. Not a defect.

## Smallest change (recommended)
1. New `pub(super) fn subclass_combo(combo: HWND)` in `settings_window/draw.rs`: the existing `SetWindowSubclass(.., combo_proc, 1, 0)`, then, unless `high_contrast()`: read the list HWND with `CB_GETCOMBOBOXINFO`, and on it `DwmSetWindowAttribute` `DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND` and `DWMWA_BORDER_COLOR = DWMWA_COLOR_NONE`. Anti-aliased by Windows, no window region (banned).
2. Rows and list back fill `pal.sel` (the closed field's raised tone) instead of `pal.card`, only while not `pal.contrast`. Depth is fill, not outline.
3. Replace the three 4-line `unsafe` blocks with `draw::subclass_combo(..)`. Done once at creation; no relayout hook, no timer, no setting.
Probe first (10 min, second monitor): if the blue stays after step 1, also strip `WS_BORDER` from the list (`SetWindowLongPtrW` + `SWP_FRAMECHANGED`) or `SetWindowTheme(list, "", "")`. If Windows ignores the corner preference on `ComboLBox`, go to the fallback below.

## States and themes
- States: closed, open, lit row (accent capsule, dark ink), disabled combo (stays closed), keyboard open (`keyboard.rs:132`), first and last row against the rounded corner (check the lit capsule is not clipped; if so inset it 2 DIP vertically).
- All seven themes: Classic, Midnight, Ember, Moss, Frosted tint, Liquid glass use `sel` on a dark card; Light uses `sel` on its light card with ink `#14161A`. Windows high contrast keeps the system list unchanged (skip rule above).
- Radius is Windows' 8 px, not ROQA's capsule/panel radius. Honest limit: a rounded rectangle, not our own grammar.

## Files
- `src/settings_window/draw.rs` (554 lines): new fn and the two colour swaps.
- `src/settings_window.rs` (2,478): three call sites, net about -9 lines. Drop `SetWindowSubclass` from its imports only if now unused.
- `src/settings_window/window_tests.rs`: new test. Nothing in `graphics.rs`.

## Feasibility, honest
- Fallback if the native list cannot be rounded: replace every native combo with ROQA's own anchored list. Count: 32 `Kind::Combo` rows in `routes.rs` plus the nav and page-picker combos, 34 in all, one code path. It needs a new popup window (per-pixel alpha via `NativeWindow::present`), keyboard and wheel handling, focus return, scrolling, dismissal, and rewriting the `CB_SETCURSEL` tests (`window_tests.rs:591, 942`). Settings popups are independent windows, so the `anchored::Owner` rule is not triggered, but the list must still be owned by Settings.

## Effort and risk
- Recommended route: S (about 30 lines + test). Risk low: cosmetic, older Windows ignores the attributes, closed combo untouched.
- Fallback: L (new popup, about 400 lines, touches all 34 combos and 4 tests). Risk medium: input and focus regressions.

## Done when
- Test: after `layout()`, every combo's list HWND exists and, off high contrast, reads back corner preference round (tolerate Windows 10); existing `CB_GETDROPPEDCONTROLRECT` test (`window_tests.rs:743`) still passes.
- `scripts\verify.ps1` passes; report exe byte delta.
- Stills on the second monitor, via `cook\tools\run-capture.ps1`: `21-settings-combo-open` in all seven themes, plus first-row lit and last-row lit in Light; no blue line, rounded corners, list visibly separate from the card.
