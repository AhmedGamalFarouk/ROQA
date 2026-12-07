# Dock Settings without glow

Mode: Operate. Narrow refinement using the existing ROQA brand and drawing as authority.

Remove the coloured hover capsule behind the dock Settings cog. The plain cog is the intended result at rest, during hover fade-in/out, and while Settings is open. No replacement halo, outline, shadow or background.

## Exact implementation

In `src/graphics.rs::draw_button`, the `if hover > 0.0` block immediately after `centre` creates the rounded hover chip with `p.accent_dim(false, 0.18 * hover)` and `FillRoundedRectangle`. Exclude `dock::Button::Settings` from that block, e.g. `if hover > 0.0 && button != dock::Button::Settings`. Preserve the shared drawing for all other dock buttons. This is an accent fill, not a blur effect; there is no separate Settings glow shader to remove.

Keep the existing `Glyph::Cog` path in `src/graphics/glyphs.rs`, its 20-DIP box, pixel snapping, stroke, `p.glyph` colour, centre and final `glyphs::draw` call. Keep dock layout, cell bounds, hover tracking, hit testing and the Settings click handler unchanged. Do not alter the Settings window, notch controls, dock material or other icons.

## Mock still

`dock-settings-no-glow.svg` is an illustrative four-times enlarged Classic dock detail using the actual Cog path, not a live capture or a proposal for a different dock layout. It shows the plain cog with no accent behind it. Production keeps all existing theme colours and DPI handling; the mock does not replace those tokens.

## Acceptance

- Settings has no accent capsule at hover values 0, intermediate values, or 1 in every theme.
- The cog remains unchanged and centred; the full original cell still opens Settings.
- Other dock buttons retain their existing hover feedback.
- No new animation, setting, dependency or idle work.
- Implementer reads `.agents/skills/rust-best-practices`; run `scripts/verify.ps1` and report the executable byte delta. Live confirmation, if performed, uses the second monitor through the existing test workflow.

Design-only delivery: no source edits or build. Existing executable: 2,457,088 B; executable delta 0 B.
