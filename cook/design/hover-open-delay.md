# Hover wait (notch open delay)

Design handoff, 2026-12-05. Authority: AGENTS.md, `cook/brand/BRAND.md`. Still: `hover-open-delay/control.png` (source `batch-dec05-stills.py`).

## Control
Notch page, card "Opening", a new combo row right under "Open the notch":
- Label `Hover wait`, sub-line `How long before it opens`.
- Rows `None`, `Short`, `Medium`, `Long`. Default `Short`, which is today's behaviour exactly.
- Times: None 0 ms (opens on enter), Short 320 ms (today's `motion::INTENT_TIME`), Medium 600 ms, Long 1000 ms. All pass through `motion::time` (fast animations x0.6), as today.
- With "Open the notch" set to Click the row shows at `DISABLED` (0.30) and does not take input; the swell on hover is unchanged.
- None: a pointer sweeping along the top edge will open the panel; that is the owner's choice and the sub-line says enough. The swell still plays as the panel opens.

## Build notes
- `src/settings.rs`: `open_wait: u8` (0 to 3, default 1), key `openwait`, clamp like `reveal_delay` (~l.243), write, tests (default 1, round trip, clamp of 9 to 3).
- `src/motion.rs`: `configure(fast, click)` also takes the wait; replace the use of `INTENT_TIME` as the open deadline with `pub fn open_wait() -> Duration` from `const OPEN_WAIT: [Duration; 4] = [0, 320, 600, 1000] ms`, stored in an `AtomicU8` like `CLICK`. Keep `INTENT_TIME` for the swell duration.
- `src/host.rs::set_notch_hover`: `*intent = Some(now + motion::time(motion::open_wait()))`; when the wait is 0, call `open_notch(intent, &mut self.motion)` directly instead of setting a deadline.
- `src/settings_window.rs`: new id `NWAIT`, combo rows `&["None", "Short", "Medium", "Long"]`, read/write in the row matches next to `NOPEN`; disabled when `open_click`. `routes.rs`: row after `NOPEN` in "Opening" and in the Notch search list.
- `settings.rs::apply` (~l.293): pass `open_wait` to `motion::configure`.
