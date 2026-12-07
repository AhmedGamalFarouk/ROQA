# Sohrus extras: synced lyrics, system capsule, update notice

Design handoff, 2026-12-05. Mode: Operate. Authority: AGENTS.md, `cook/brand/BRAND.md`. The owner overrides the "skip" calls in `sohrus-first-batch.md` items 4, 6 and 7: all three get built. Where this file and that supplement disagree, this file wins for these three items. Everything else in that supplement (hover grace, contrast) still stands. Consistent with `hover-open-delay.md`, `fullscreen-strip.md`, `themes.md`, `sleek-notices.md`, `media-controls.md`.

Stills (synthetic, HTML rendered at 2x, viewed by the designer): [lyrics.png](sohrus-extras/lyrics.png), [stats.png](sohrus-extras/stats.png), [update.png](sohrus-extras/update.png). Sources: `sohrus-extras/*.html` + `base.css`, re-render with `sh sohrus-extras/render.sh <name> <w> <h>` (headless Chrome).

Shared rules: Segoe UI Variable, tabular numerals, capsule grammar, ink ladder from `theme.rs`, Lamp only on the one primary action, progress fill and eyes. Curves: `slide` and `settle` only, as named in `motion.rs`. Fast motion x0.6 through `motion::time`. Every switch acts immediately and cancels its own in-flight work by generation. Nothing from these features is written to disk except the switch values in the store.

---

## 1. Synced lyrics

### Source (what ROQA can and cannot read)
- **Windows media sessions: no lyrics.** `GlobalSystemMediaTransportControlsSessionMediaProperties` carries title, subtitle, artist, album, album artist, track number/count, genres, playback type and thumbnail. Nothing timed. Spotify, browsers and the Windows player expose nothing more.
- **Local `.lrc` files: not chosen.** A media session gives no file path, so ROQA cannot find a song's `.lrc` file next to it. A "lyrics folder" matched by name would mostly miss, and it needs a folder picker. Not built.
- **Chosen: LRCLIB** (`lrclib.net`, free, no key, no account, community-contributed). `GET https://lrclib.net/api/get?track_name=&artist_name=&album_name=&duration=` (duration in whole seconds from `Track.timeline`). On 404 or missing album: `GET /api/search?track_name=&artist_name=` and take the first result whose duration is within 2 s. Read only `syncedLyrics`; `instrumental: true` or no synced text means no lyrics. User-Agent `ROQA <version>`, nothing else identifying.
- **Privacy cost (goes in the Settings caption and About):** while the switch is on, every new track sends its title, artist, album and length, plus the user's IP address, to lrclib.net. That happens once per track, whether or not the notch is open. No cookies. WinHTTP keeps no disk cache. Lyrics live in RAM only: the current track's lines plus the last 3 tracks (so skipping back does not ask again). All of it is dropped when the switch turns off.
- **Owner risk:** LRCLIB's lyrics are user-submitted and may be copyrighted. ROQA only displays them, one line at a time, and never stores them. The owner accepts or rejects this (see OPEN).

### Placement and sizes (DIP)
- **Media panel (open):** today's 360 x 128 panel grows to **360 x 160** only for a track that has lyrics, once per track (never per line, `settle` 260 ms). The lyric band is y 128 to 160 under the controls. The line is 13/500, primary ink, centred, max width 296 (x 32 to 328), top y 135. It ends in an ellipsis, never scrolls, never wraps. A notice footer goes after the band, with today's gap.
- **Closed media pill:** `MEDIA_NOTCH` 262 x 30 widens to **340 x 30** (new `LYRIC_NOTCH`), once per track that has lyrics (`settle` 260 ms). The cover stays at x 4 (22 x 22). The line replaces the title in the title lane: x 34, width 248 up to the clock, 12/400 primary. With 10-DIP ears it is 360 wide, inside the fixed 440 notch window.
- **Window height check:** `NOTCH_WINDOW` is 440 x 256. The open media panel at 160, plus a notice footer and open overshoot, may not fit. The implementer checks `tall(MEDIA_EXPANDED)` + 32 against it. If it does not fit, raise the height by 32 and say so in the report.

### States
| State | Panel | Closed pill |
|---|---|---|
| Off (default) | today | today (262, title) |
| On, looking up / not found / offline / error | today, no band, no message | today |
| Playing, a line is current | band with the line | 340, the line |
| Before the first line, or a gap of 4 s or more between lines | band stays, text fades out (`settle`) | 340, title in secondary 0.62 |
| Paused | line holds still, no deadline | same |
| Seek, track change, player change | snap to the right line, no slide; old lines and requests dropped | same |
| Panel on another page, notch hidden, full screen | no line deadlines; on show, recompute from position | same |

### Motion
On a normal line change: the outgoing line moves 0 to -14 DIP with alpha `1 - min(p/0.6, 1)`. The incoming line moves +14 to 0 with alpha `p`. `p` is the `slide` curve over **260 ms** (reuse `SETTLE_TIME`), clipped to the band or title lane. Fast mode gives 156 ms. If lines come faster than 260 ms, jump to the newest line without queueing. 14 DIP rather than 8, so the two lines never sit on top of each other mid-change (checked in the filmstrip). No word highlight, no karaoke fill, no marquee.

### Settings
Notch page, card **In the notch**, after "Show Windows notifications": switch `Synced lyrics`, caption `Sends song and artist to lrclib.net.`, store key `lyrics`, default 0. About page, card **Online**: the note becomes `Weather, Limits, lyrics and updates go online.`

### Cost
- Off: zero. No request, no parser, no deadline.
- On: one HTTPS request per new track, 1 to 30 KB typical. It runs on a transient worker, the same pattern as the weather fetch; no permanent thread. Caps: response 256 KB, 1,500 lines, 200 characters per line. Over a cap means no lyrics for that track. RAM: about 5 KB per track, 300 KB worst case.
- Wakes: one host deadline per line change, only while playing and the media pill or panel is visible. Each change draws 260 ms of frames, about 16 at 60 Hz. While paused or hidden: no wakes.
- Exe: estimated +10 to 20 KB (LRC parser, query encoding, layout). Must be measured.

### Build notes
- `weather_os::get` already does bounded HTTPS through WinHTTP. Generalise its host and path, keep its caps, set the User-Agent. Its JSON `string()` turns `\n` into a space. LRC needs real newlines, so add a flag or a small sibling that keeps `\n`.
- New `src/lyrics.rs`: query encoding, request, LRC parse (`[mm:ss.xx]`, several stamps per line, `[offset:]`, blank lines, sort by time, duplicate stamps keep the first), `cue_at(position)`.
- Media scene: one optional current line plus the slide tween. Hook it into the existing media timeline rebase events; no polling.

### Build gate
Unit tests: LRC parser edge cases, caps, query encoding, `cue_at` around boundaries and after a backwards seek, stale result rejected after a track change. `scripts\verify.ps1` passes, with the exe byte delta reported. `scripts\measure-idle.ps1` with the switch on and music paused shows the same wakes as off. Live check on the second monitor: a real song in Spotify and in a browser, both themes, a notice arriving while the band shows, fast mode. Owner signs off on the LRCLIB licensing risk before merge.

---

## 2. System capsule (CPU, RAM, network in the closed notch)

### What it looks like
The plain pill is 150 x 30, with the clock (or the eyes, which cross-fade with it as today) at the centre. With the switch on, the pill widens symmetrically. Two wings sit either side of the centre, so the clock and the eyes never move:
- Left wing, right-aligned 28 DIP from centre: `CPU 18%` and `RAM 42%`.
- Right wing, left-aligned 28 DIP from centre: down arrow `2.4`, up arrow `0.3`, then `MB/s`. Units follow the existing **Network speed** setting (bytes or bits).
- Labels and the unit in secondary 0.62. Values primary 12/400. Arrows are the 20-grid outline style at 10 x 12, stroke 1.75, secondary ink. 8 DIP between items, 14 DIP end inset.
- **Width: 304 in the still.** The implementation measures the worst-case strings once (`CPU 100%  RAM 100%`, three-digit rates in the longest unit) and keeps that width fixed while the switch is on, so the pill never breathes as numbers change. Expected about 320. The widening runs once, with `settle` 260 ms.
- No warning colours, no graphs, no activity dots, no accent anywhere in the capsule.

### When it shows
Only the plain closed pill. The media pill, a notice, the open panel, the full-screen slim strip, a hidden notch and a locked session all take over: the capsule is not drawn, and **sampling stops**. It returns on the next plain-pill show, with a fresh first reading. Each monitor that shows the notch draws the same reading; there is one sampler, not one per monitor.

### States
- First reading (0 to 2 s): RAM shows. CPU and rates show an en dash until two readings 2 s apart exist. Never a fake zero.
- Normal: values change in place with no animation. A repaint happens only when a shown string changes.
- No connected physical adapter: right wing reads `Offline`.
- A read fails: that value shows an en dash. Counter reset, suspend or resume: drop the pair and start again.

### Cadence and cost (bends a hard rule)
- **AGENTS.md rule it bends:** "event-driven, no idle timers". While the capsule shows on an idle desktop, ROQA wakes every **2 s** through the existing host deadline. No new thread, no worker: the reads are sub-millisecond, so they run on the host thread. The existing `roqa-system-reading` worker stays for the dock tiles and is not used here.
- Measured on this PC (2026-12-05, Python ctypes, so real Rust is a little faster): `GetSystemTimes` 0.03 to 0.13 ms, `GlobalMemoryStatusEx` 0.002 ms, `GetIfEntry2` 0.05 ms per adapter. `GetIfTable2` takes 0.6 ms, so call it only on show and every 60 s to refresh the cached physical-adapter list; between those, read each cached adapter with `GetIfEntry2`.
- Per reading: about 0.25 ms on the UI thread, plus one small notch repaint when a digit changes. That is 30 wakes a minute and at most 30 repaints a minute, well under 0.1% of one core. Must be measured, see the gate.
- Off: zero reads, zero wakes, zero state.
- Exe: estimated +4 to 8 KB.

### Settings
Notch page, card **In the notch**, after "Mascot eyes": switch `System readings`, caption `Reads every 2 seconds while shown.`, store key `sysbar`, default 0.

### Build notes
- Reuse `widgets.rs` `cpu_times`, `memory`, and `rates()`. Add a per-adapter `GetIfEntry2` path next to `net_bytes`, using the same physical-adapter filter.
- One `Option<Instant>` deadline in the host's existing deadline set, armed only while the capsule is drawn.
- `layout.rs`: `SYS_NOTCH` width from the measured worst case; hit-testing and drawing share `notch_body` as today.

### Build gate
Tests: rate maths with a counter reset, first-reading dashes, the width stays fixed for changing digits, the deadline is absent when the capsule is not drawn (media, notice, open, full screen, off). `verify.ps1` passes, with the exe delta reported. `scripts\measure-idle.ps1 -SampleSeconds 900` three times: off must equal today's baseline. On must show at most 30 wakes a minute and at most 30 paints a minute, with the CPU time per minute stated in the report. Live check on the second monitor, both themes, eyes appearing, media starting and stopping.

---

## 3. Update notice and verified update

### Behaviour
- **One check per run**, 30 s after start, from a single host deadline that then disarms. No retry, no daily timer, no check on focus. Turning the switch on mid-run checks once if this run has not checked yet.
- **Endpoint:** the origin GitHub repo's latest release asset `roqa-update.txt`: `https://github.com/<owner>/<repo>/releases/latest/download/roqa-update.txt`, with owner and repo fixed at build time.
- **Notice:** when a newer version is found, a sleek notice pill (`sleek-notices.md` anatomy: 360 x 74, radius 37, disc 30, two buttons) is queued through normal admission. It never replaces a notice, and it is never forced over full screen. The resting glance gets no badge or dot.
- **About mirrors it:** the same state shows in Settings, so Later loses nothing.

### Notice states (copy within 7 words)
| State | Disc glyph | Title / subtitle | Buttons | Width |
|---|---|---|---|---|
| Available | download | `ROQA 0.2.0 is ready` / `Takes a few seconds.` | Later (quiet 72), **Update** (Lamp 64) | 360 |
| Downloading | download | `Getting the update` / progress fill (bytes over the manifest size) | Cancel (quiet) | 320 |
| Checking | download | `Checking the update` / `Making sure it is genuine.` | none | 320 |
| Ready | check | `Update checked` / `Restart to finish.` | Later (quiet), **Restart** (Lamp) | 360 |
| Failed | info | `Couldn't verify the update` / `Nothing was installed.` (or `Couldn't download. Try again.`) | none; a row click dismisses | 320 |

Later, or a row click on Available, hides the notice for this run only. Restart is the only action that replaces the exe. On quit without Restart, the downloaded file is deleted and the next run checks again.

### Settings (About page)
- Card **ROQA**, after the version line: switch `Check for updates`, caption `Asks GitHub once when ROQA starts.`, store key `updchk`, default 1 (owner to confirm; off would mean most people never hear of updates).
- Under it, one status row: `Checking for updates.` / `You're up to date.` / `ROQA 0.2.0 is ready.` with subline `You have 0.1.0.` and a Lamp `Update` button / `Couldn't check. Try next start.` During a download the button reads `Cancel` (neutral). When ready, it reads `Restart` (Lamp).
- Card **Online**: the note shared with item 1.
- Off: no request, no notice, no status line beyond the version.

### Trust and network code (what must be built)
1. **Manifest** (`roqa-update.txt`, at most 4 KB, plain lines, no JSON): `roqa-update 1`, `version x.y.z`, `size <bytes>`, `sha256 <64 hex>`, `url <https asset URL>`, then `sig <base64>`. The signature is ECDSA P-256 over the exact bytes of the lines before it.
2. **Signature check:** the public key is compiled into ROQA. Verify with Windows CNG (`BCryptImportKeyPair` + `BCryptVerifySignature`). This needs the `Win32_Security_Cryptography` feature of the existing `windows` crate; no new crate. Without a valid signature, nothing further happens. This is what makes the SHA-256 meaningful: a hash fetched from the same place as the file only proves integrity, but the signature proves the release came from the owner's key. GitHub TLS alone is not trusted.
3. **Accept rules:** a strictly newer stable `x.y.z` than `CARGO_PKG_VERSION`. The `url` must be https on `github.com`, and redirects are followed by hand (at most 3) only to `objects.githubusercontent.com` or `release-assets.githubusercontent.com`. `size` must be at most 16 MB. Anything malformed means the check failed silently, and About shows `Couldn't check. Try next start.`
4. **Download:** WinHTTP on a transient worker, streaming to a new file **next to `roqa.exe`** (same volume, so the swap is a rename). The name is `roqa.<random>.part`, created exclusively, with the write handle kept open. The download is hashed with CNG SHA-256 as it arrives. It stops at `size` bytes and has a 60 s total timeout. A wrong size or hash deletes the file and gives Failed.
5. **Swap on Restart:** with the handle still held (nothing can replace the verified bytes), rename the running `roqa.exe` to `roqa.old.exe`, rename the verified file to `roqa.exe`, launch it with `--updated`, then quit. The new ROQA deletes `roqa.old.exe` at start. If any rename fails, roll back and show Failed; the running ROQA keeps working.
6. **Folder ROQA cannot write to** (for example Program Files): the Update button becomes `Open release page` (neutral), which opens the GitHub release in the browser. No elevation prompt from ROQA, ever.
7. **Release side (owner):** generate one P-256 key pair once, keep the private key off the repo and off the machine's synced folders, and sign each release's manifest with it. A small `scripts/sign-update.ps1` using .NET `ECDsa` can do this, written in the implementation change. ROQA never publishes releases; the owner does.

### Cost
- Off: zero.
- On: one HTTPS request of 4 KB or less per run, on a transient worker 30 s after start, then nothing. A download happens only after the user clicks Update. No idle work, no permanent thread.
- Exe: estimated +15 to 30 KB (manifest parse, CNG calls, streaming download, swap). The CNG feature adds import bindings only. Must be measured.

### Build gate
Tests: manifest parser (missing or extra lines, bad hex, oversize), signature verify against a test key pair (valid, one flipped byte, wrong key), version comparison, redirect host allowlist, size and hash mismatch deletes the part file, swap rollback when a rename fails, the switch off cancels an in-flight check by generation. `verify.ps1` passes, with the exe delta reported. One real end-to-end run against a throwaway pre-release asset signed with a test key; never the owner's real key in CI or in the repo. Live check on the second monitor: the notice queues behind a running timer notice and never replaces it. Privacy docs and the About Online note are updated in the same commit.

---

## Design review notes
Critique passes on the stills: (1) at 8 DIP of travel the lyric lines overlapped mid-change and were unreadable, so travel went to 14 and the outgoing fade finishes at 60%; (2) stats wings were unbalanced, so the width now comes from the measured wider wing and the centre stays fixed; (3) the update Ready subtitle collided with Later, so the copy was cut to `Restart to finish.`; (4) the lyrics band is centred, so right-to-left lines need no special case. Rejected: a lyrics folder (no file path from the media session), inner raised plates behind the stats (noise on a 30-DIP pill), per-surface lyric switches and a release-notes line in the notice (both unasked for; release notes would put unsigned-looking text in the notch).
