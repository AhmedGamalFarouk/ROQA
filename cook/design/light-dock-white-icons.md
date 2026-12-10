# Light dock: white app icons vanish (r931 defect, both critics)

Still: `cook/stills/r931/31-light-dock.png` (the ChatGPT knot is white on the `#ECEEF2` Light dock). Spec only; nothing built.

## What is wrong
- The dock draws each app's shell icon as a plain bitmap on the bar, with no backing: `graphics.rs:2050-2059` (`else if let Some(pixels) = slot.icon`, `DrawBitmap`). A white icon on a near-white body has about 1:1 contrast; a black icon would do the same on a dark theme.
- Icons come from the worker thread (`icons.rs:255` `extract`, `:335` `bitmap_pixels`, premultiplied at `:385`) and nothing looks at their tone.
- The only plate in the dock today is the no-icon fallback disc (`graphics.rs:2060-2065`, `p.tile`).

## Smallest change
1. At load, on the existing icon worker, classify once in `bitmap_pixels` after `premultiply`: un-premultiply pixels with alpha at least 32; the icon is mono-light when at least 90% of them have channel spread under 24 and luma over 215, mono-dark when luma is under 40; and opaque coverage is under 80% of the bitmap (a full square tile needs no plate). Store as `IconPixels.mono: Option<Mono>` (`Light` or `Dark`). Cached with the icon; never per frame.
2. At draw, one rule: plate only when the icon tone matches the surface. `Mono::Light` and `p.body` luma over 0.6 (Light theme), or `Mono::Dark` and `p.body` luma under 0.35. Skip when `p.high_contrast.is_some()`.
3. Plate: a capsule disc (radius = size/2, the fallback disc's shape) in `p.ink` at 0.85 alpha, drawn on the same `frame` as the bitmap, so hover grow/lift, whole-pixel snap and the 0.5 faded-opacity (multiply the plate alpha too) all stay one effect. Ink is dark on Light and light on dark themes, so no new colour.
No timer, thread or setting.

## States and themes
- Rest, hover (accent wash chip behind stays), pressed/grow, faded (minimised or not running), running dot and badge unchanged (they sit outside the frame).
- Light: white icons get a dark plate; black icons none. Classic, Midnight, Ember, Moss, Frosted tint, Liquid glass (all dark bodies): white icons none; black icons get a light plate. Frosted and Liquid bodies are translucent but baked dark, so the dark rule applies.
- Group minis (2x2) and mixer/menu rows: out of scope for v1; add the same helper later if wanted.
- Not covered: Opus also noted the filled dark disc in Light where other themes show an outline circle (`31-light-dock.png`, x about 1072). Separate, unconfirmed by Sol; check which control it is before touching.

## Files
- `src/icons.rs` (688): field, classifier in `bitmap_pixels`, tests. `art` (`:310`) sets `None`.
- `src/graphics/dock_art.rs` (445): new `pub(super) fn app_icon(context, frame, pixels, faded, p)` holding the plate rule and the `DrawBitmap`.
- `src/graphics.rs` (2,490, near the 2,500 ceiling): move the 9-line branch at `:2050-2059` into `app_icon`, leaving a 1-line call. Net about -8 lines, so it never grows.
- Literal sites needing `mono: None`: `shots.rs:240, 273`, `media.rs` test helper (`:2250`), `graphics/media/tests.rs:8, 153`.
- Not `dock.rs` (2,533, no-growth ceiling).

## Effort and risk
- Effort S (about 70 lines plus tests). Risk low: a colourful or tile-style icon is never touched; a grey-white icon with a dark outline could get an unneeded plate, which still looks tidy. No per-frame cost.

## Done when
- Unit tests in `icons.rs`: white knot on transparent gives `Light`; black glyph gives `Dark`; colourful icon, opaque full-coverage white square and a mostly empty bitmap give `None`. Test in `dock_art.rs` for the surface rule on `body` luma (Light yes, Classic no, high contrast no).
- `scripts\verify.ps1` passes; report exe byte delta.
- Stills (second monitor, extend the existing capture fixtures with one white and one black mono test icon): `31-light-dock` with a clear plate behind the white icon; Classic, Midnight and Liquid glass without a plate on it; a black icon plated on Classic; hover and faded states in Light. Eyeball two neighbouring icons for equal size.
