# 10. Media and calls | Name what a control changes

## 1. Verdict

The audit wants "Headset mic muted" instead of "Muted". The real gap is bigger: **ROQA may mute a different microphone from the one the call uses.** It binds only the default *console* recording device (`src/mic.rs:179`), while Teams and other calling apps often use the default *communications* device or their own pick. The pill then says "Mic muted" with no device name (`src/mic.rs:187-193`), and the user cannot tell.
Most important change: **Ctrl+Alt+M and the mic dot mute both Windows default mics (console and communications, one or two devices), and the pill names the device ("Jabra Evolve2 mic muted").** After that, say where sound went when the output changes on its own.

## 2. Audit claims checked

Static read of HEAD `ac13315` plus the uncommitted edits in the shared checkout. Nothing was built or run.

| Claim | Finding | Evidence |
|---|---|---|
| Playback, lyrics, volume, per-app audio, output switching and mic span several entry points | VERIFIED. Notch media panel: play, skip, seek by click, master volume, mute, player chips, wheel skip. Dock volume popup: master, up to 6 apps, up to 8 outputs. Lyrics in the media pill and panel (off by default, LRCLIB). Mic: dot click and Ctrl+Alt+M. | `src/host/notch_clicks.rs:805-833`, `src/host.rs:3925-3940`, `src/host/levels.rs:1-3`, `:119-121`, `src/audio.rs:74`, `:90`, `src/lyrics.rs:1-5`, `src/host/notices.rs:443-449` |
| A muted recording device and a muted meeting are different claims | VERIFIED, and it is worse than the audit says. ROQA mutes the device (`SetMute` on the endpoint), never the meeting. It binds only `eCapture, eConsole`; a change of the communications default is ignored on purpose (test). Output switching sets all three roles, so the two sides disagree. | `src/mic.rs:175-184`, `:53-58`, `:219-224`, `src/policy_config.rs:52-55` |
| Feedback should name the target | WRONG today (claim of a gap is right). Mic: "Mic muted" / "Mic on" / "Mic is muted". Volume changed elsewhere: "Muted" or "Volume 40%". No device name in any line. | `src/mic.rs:187-196`, `src/host.rs:4204-4220` |
| Show the confirmed state, not an optimistic checkmark | MOSTLY VERIFIED. Mic text follows a successful `SetMute` and the dot follows the re-read (`refresh`); media buttons draw the player's reported state, not a guess. Gap: a refused media command is only logged, the user sees nothing. | `src/mic.rs:139-172`, `src/media.rs:1007-1017` |
| Reuse one output selector in Media and Volume | ABSENT. Output rows exist only in the dock volume popup; the media panel has a level and mute, no device. | `src/host/levels.rs:406-427`, `src/host/notch_clicks.rs:819-833` |
| With two players show the controlled app and let users choose | VERIFIED. Chips (up to 3, short app names) show with 2+ players; a pick holds; commands, seek and mode act on the shown session. | `src/media.rs:95`, `:372-436`, `:846-925`, `:1159-1172` |
| Keep the source stable during interaction | PARTLY WRONG. When Windows' current player changes, the pick ends and the shown player swaps, even while the pointer is on the panel. A click aimed at one player can land on another. | `src/media.rs:366-381` |
| When headphones disconnect show the new route | ABSENT. Connect is announced ("Jabra connected. 80%." or "Speaker connected."); removal or a default switch only rebinds silently. | `src/host/notices.rs:136-180`, `src/device_battery.rs:123-136`, `src/audio.rs:283-289`, `:628-646` |
| Never resume audio users paused | VERIFIED. ROQA never sends play on its own; the prayer pause is one request, "never undone". | `src/host/notices.rs:31-39` |
| (Not in audit) Call detection | Finding. "In a call" is any app using the mic (consent store), so voice typing or an open-mic game starts the call stopwatch. Harmless, but the word "call" is a guess. | `src/privacy.rs:1-4`, `src/host/notices.rs:450-475` |
| (Not in audit) Muted-on-join warning | VERIFIED. When the mic goes in use while muted, "Mic is muted" shows once. It checks the console device only, so the same wrong-device risk applies. | `src/host/notices.rs:461-466` |

Performance fits priority 1: mic, volume, devices and sessions are COM callbacks that set a bit and post one wake; media is GSMTC events; the visualizer samples only while shown. No polling (`src/mic.rs:1-3`, `src/audio.rs:628-633`, `src/media.rs:1-6`).

## 3. Market notes

- **Windows 11 call mute.** A taskbar mic icon appears only during a call and Win+Alt+K mutes, but only for apps that integrate (Teams); users report the icon toggling while the meeting stays unmuted ([Microsoft Insider blog](https://techcommunity.microsoft.com/blog/microsoft365insiderblog/mute-and-unmute-yourself-from-windows-taskbar-in-microsoft-teams/4226422), [forum](https://techcommunity.microsoft.com/discussions/microsoftteams/windows-11-global-mute-windows--alt--k-not-working-in-new-microsoft-teams/4052383/replies/4188719)). Lesson: even Microsoft blurs device and meeting mute; ROQA can be honest by naming the device.
- **Teams and Zoom device choice.** Teams follows the communications default or its own setting; Zoom keeps its own list and never follows the Windows default ([Teams forum](https://techcommunity.microsoft.com/t5/microsoft-teams/audio-device-default-communication-device/m-p/1113616), [Zoom community](https://community.zoom.com/t5/Zoom-Meetings/Using-windows-default-Communication-Device-instead-of-speakers/m-p/229469)). Lesson: muting one default device is a guess; muting both defaults and naming them is the honest small step.
- **EarTrumpet.** Per-app sliders grouped by output, default device from the tray menu, per-app routing ([GitHub](https://github.com/File-New-Project/EarTrumpet/blob/master/CHANGELOG.md), [Windows Central](https://www.windowscentral.com/eartrumpet-review-best-audio-control-app-windows)). ROQA already has the core (apps + outputs in one popup); per-app routing is not worth its size.
- **boring.notch (macOS).** Added an output selector inside the notch player in 2.8 ([GitHub](https://github.com/TheBoredTeam/boring.notch), [changelog](https://mac.softpedia.com/progChangelog/Boring-Notch-Changelog-143461.html)). NotchNook shows art and a waveform ([MacStories](https://www.macstories.net/reviews/notchnook-and-mediamate-two-apps-to-add-a-dynamic-island-to-the-mac/)). Lesson: output in the media panel is now expected in notch apps; ROQA can reuse its dock rows.

Where ROQA can be different: it already sees mic use, mute and devices from events, at zero idle cost. It can be the one place that tells you plainly *which* mic is muted and *where* sound is going, without pretending to know the meeting's own state.

## 4. Ranked proposals

None adds a thread, polling or an idle timer. Sizes are release-exe guesses.

**1. Mute the mics a call can use, and name them. H / S-M / UI (wording only) / ~+1.5 KB.**
- `Mic` binds the default capture endpoint for `eConsole` and, when different, `eCommunications` (compare ids; one or two `Endpoint`s). `OnDefaultDeviceChanged` rebinds for either role (flip the existing test).
- `toggle` sets the same mute on each bound endpoint, then re-reads `GetMute`; `muted()` is true only when all are muted, so the dot never claims more than is true.
- Pill text names the device: "Jabra Evolve2 mic muted", "Jabra Evolve2 mic on"; with two devices "2 mics muted". Name from the endpoint's friendly name (`audio::endpoint_name` exists), shortened like `device_battery::arrival_line`. The muted-on-join line becomes "Jabra Evolve2 mic is muted".
- Touches: `src/mic.rs` (bind, refresh, toggle, toggle_text, tests), `src/host/notices.rs:443-466`, `audio::endpoint_name` made `pub(crate)`. Perf: one or two COM calls on a keypress or a device event only.
- Risk: a user who deliberately keeps a second mic live for another app. Low; both are Windows *defaults*, and the name tells them what happened.

**2. Say where sound went. H / S / UI (one pill line) / ~+800 B.**
- When the bound output rebinds because the bound device was removed or disabled (`rebind_for` already sees it) and not because the user chose a row, show one peek: "Sound now on Laptop speakers" (5 words, `Mark::Speaker`). Never pause, never resume.
- Touches: `src/audio.rs` (keep the bound name; a `moved` flag set on a removal-driven rebind, cleared by `choose_device`), `src/host.rs:4196-4220`. Perf: one property read per rebind.
- Audit's "test whether users want playback paused": deferred; most players already pause on Bluetooth loss, and ROQA must never resume.

**3. Hold the shown player while the pointer is on the media panel. M / S / non-UI / ~+200 B.**
- `order_players` ends a pick when Windows' current changes. Defer that swap (raise `SESSION` again on leave) while the media panel is hovered, using the existing hover/leave tracking. A click then always reaches the player it was aimed at.
- Touches: `src/media.rs` (`set_expanded` sibling `set_held`, `replace_session`), `src/host/notch_clicks.rs`. Test: current changes while held, shown id stays, swaps on release.

**4. Output in the media panel. M / M / UI / ~+2 KB.**
- One quiet line under the media volume naming the output ("Laptop speakers"); click opens the existing dock volume popup's output rows anchored to the notch (`anchored::Owner`, per AGENTS.md anchored rules). Reuses `Audio::devices` and `choose_device`; no second selector.
- Touches: `src/layout.rs` (ceiling file: say so), `src/graphics` media panel art, `src/host/levels.rs` (owner = notch). Designer first.

**5. Name the device in the external volume pill, only with 2+ outputs. L / S / UI / ~+300 B.** "Headphones 40%" instead of "Volume 40%". Fold into P2's name plumbing.

**6. A refused media command says so. L / S / UI / ~+200 B.** "Spotify did not respond" peek on `Ok(false)` (`src/media.rs:1016`). Low value; players rarely refuse.

**Cut or defer:** reading Teams or Zoom's own mute state (no public Windows API; Teams' local API needs pairing and a socket: defer), per-app output routing (EarTrumpet territory, private API, size), auto-pause on disconnect (players do it; risk of fighting them), renaming the "call" stopwatch (harmless, cosmetic).

## 5. First slice

Proposal 1, mute and name.
Done when:
- With console and communications defaults set to different mics (Sound settings), Ctrl+Alt+M mutes both, the pill reads "2 mics muted", and both show muted in Windows Sound settings; pressing again unmutes both.
- With one device, the pill reads "<short name> mic muted" / "<short name> mic on"; with no capture device, "No microphone found" as today.
- The mic dot shows muted only when every bound mic is muted; changing either default rebinds without a restart.
- The muted-on-join line names the device.
- Tests: role filter (both capture roles rebind, render does not), all-muted rule, name shortening; existing `mic.rs` tests updated.
- `verify.ps1` passes; byte delta reported. Second-monitor live check with a headset and a webcam mic.

## 6. Design handoff

- **P1 wording:** no full spec; designer confirms the strings in `cook/design/mic-naming.md` (short): name source (interface name in brackets vs description), the 18-ish character cut, "2 mics muted" vs listing names, brand voice (7 words max, sentence case, no exclamation).
- **P2 route line:** same note file: "Sound now on X" wording, mark (Speaker), whether it shows over full-screen (recommend no, like device notices), and duration (`DEVICE_NOTICE`).
- **P4 output line:** `cook/design/media-output.md` plus stills on Classic and Light, open and hover: placement under the media volume, ink (secondary, never Lamp), popup anchoring from the notch, long names, single-output case (hide the line). Must respect `cook/design/spacing-system.md` as is; do not re-plan spacing.

## 7. Owner decisions

1. Should Ctrl+Alt+M mute both Windows default mics (normal and calls) and name them? **Recommend yes.** Today it may mute a mic the call is not using.
2. When headphones drop and sound moves to the speakers, show "Sound now on Laptop speakers"? **Recommend yes**, no auto-pause.
3. Keep the media panel on the player you are pointing at, even if another app starts? **Recommend yes.**
4. Add an output line to the media panel (opens the same list as the dock)? **Recommend yes, after 1-3**, designer first.
5. Try to read Teams or Zoom's own mute? **Recommend no**: no public way to do it.

## 8. Decision log (auto-decided, owner asleep)

- CEO review mode: selective expansion. Re-ranked the audit: the wrong-device mute beats wording, because the wording fix alone would name the wrong device confidently.
- Both defaults over "find the active capture session": the session scan (IAudioSessionManager2 on every capture endpoint) is more exact but larger and still misses apps with exclusive mode; both defaults is the smallest step that covers Teams. Logged as a follow-up if owner wants it.
- `muted()` = all bound mics muted: chose the conservative claim (the dot never says muted while a default mic is live).
- Route line: chose naming only, no Pause button; the audit's pause question is left untested rather than built.
- Did not re-propose the idle "Now" page (commit e27de00) or any spacing change.
- Eng review: no new abstraction; reuse `endpoint_name`, `arrival_line`-style cut, existing pill and anchored popup. `layout.rs` ceiling may need raising for P4: flagged, not assumed.
- Design review: P1 and P2 are strings on existing rows (short note); P4 reshapes UI and goes to the designer.

## Owner answers (owner asleep, Chief auto-accepted 2026-12-14)
Recommendations accepted. Build now: Ctrl+Alt+M mutes both default mics and names the device; headphone-disconnect notice says where sound went. Then media panel follows the player under the pointer. The output line in the media panel is deferred (needs designer and a layout.rs ceiling raise). No reading of Teams or Zoom mute state.
