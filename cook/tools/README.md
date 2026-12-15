# ROQA capture tools

Run these from the repository root or pass their paths to PowerShell. Captures use the existing `target\release\roqa.exe`; they never build it.

## Capture

```powershell
powershell -File cook\tools\run-capture.ps1 -Round rNN
powershell -File cook\tools\run-capture.ps1 -Round rNN -SkipEyes
powershell -File cook\tools\run-capture.ps1 -Round rNN -Only matrix,dock,extra
powershell -File cook\tools\run-capture.ps1 -Round rNN -Only matrix,eyes
powershell -File cook\tools\run-capture.ps1 -Round rNN -DryRun
```

The available passes are `matrix`, `dock`, `eyes`, and `extra`. The matrix pass includes the six notch tabs, a Dhikr and reordered rail, Settings samples, seven themes (Classic, Midnight, Light, Ember, Moss, Frosted tint, Liquid glass), and every tab with Dhikr on in Classic, Light and Liquid glass (`34-<theme>-<tab>`). The extra pass holds all 12 Settings pages (and their scrolled stills) plus two compact ones, and the first-run hello replayed from About (`80` to `83`: line 2 closed and open, line 3 after the Shelf's + adds a sample file, line 4 closed). Then desktop safety: `84` the "Keep this desktop?" trial after the taskbar switch turns on, `85` Settings reopened by a plain second launch with "Show taskbar". A real capture quits ROQA with `--quit`, closes Nusa, shows the gray backdrop, and captures the same filenames as the r10 scripts. Its `finally` block closes the backdrop and restarts ROQA with `scripts\run.ps1 start` and Nusa.

`-DryRun` validates the round and pass selection and reports the current exe size, SHA256, and git HEAD. It does not stop or start applications. A real capture reuses an existing round only when git HEAD, exe SHA256, the hash of the tool scripts, `Cap.cs` and `NativeProbe.cs`, the DPI, monitor geometry, high-contrast state, fixture and all requested phases match, the round's `manifestPassed` is true and its files still hold their recorded digests. Older records without these are not reused. Use a new round number to capture missing phases without overwriting an earlier round. New rounds receive an `INDEX.md` and `provenance.json` with git HEAD, exe SHA256, byte size, UTC capture time, and the completed phases.

Captures use the second (non-primary) monitor when available; `scripts\monitor.ps1` picks it. With one monitor the tools warn and use the primary. Pass and tool coordinates are local to that monitor (1920x1080 at its origin), the backdrop covers only it, Settings is centred on it, and ROQA is kept off the other monitors with `off=` lines in the capture store.

A still that is only the gray backdrop (ROQA was not on screen), only black, outside the test monitor or from a failed screen copy fails the pass at once. `Cap.cs` copies from the virtual desktop in the same pixels as the probe and the mouse (so a monitor left of the primary works) and validates before it saves.

### What makes a still count

Each still is a manifest entry (page, state, layout, theme) with a visible cue, checked before the still is kept (three tries, then the run stops):

- Settings pages are opened by name: the rail is a list box, so the tool reads its rows and their measured pitch (it fails if they disagree with the 12 routes in `src/settings_window/routes.rs`) and clicks the row by label; compact Settings is picked by the picker's text. A page counts when the selection, a control only that page has, and the page title read off the pixels (Windows OCR, English pack) all agree, plus the scroll state (a real wheel turn) and the theme's brightness.
- Notch tabs are chosen by name from the shown order (`pageorder=`, `tabdhikr=1` and `tab<key>=0` in the store), 30 px apart around the centre. A tab counts when its rail glyph is the only warm one in its slot and its fixed text is readable.
- The dock pass opens the context menu of the folder slot and of three test apps it builds and starts itself (stopped, one window, two windows; each has a solid-colour icon that gives its slot), in both dock styles, at rest and with the pointer on one named row (`44` to `47`). Then `48` clicks a fourth test app (four windows, two minimized with their place on the other monitor) until its window list shows from the click, with "Other screen" on those two rows. "Close all windows" acts on every window of a dock item, so the menus only ever belong to those test windows; the pointer rests on a row but never clicks it, a still counts only when OCR reads the variant's rows (and none it must not have), and only the processes the pass started are stopped.
- Two copies 150 ms apart must match (the Media clock is excluded) before a still is saved; stills that cannot settle in 4 s fail.
- A phase ends with `Complete-Phase`: every expected still exists and was verified, no two stills of one theme are the same picture (a short allow list in `capture-lib.ps1`), and the 12 Settings title crops differ. It writes `manifest-<phase>.json`. `run-capture.ps1` writes `provenance.json` last, with `manifestPassed`, and `INDEX.md` lists a SHA-256 per file.
- `run-capture.ps1 -Round rNN -SelfCheck` lies on purpose (swapped page, scrolled or light state claimed wrongly, wrong tab) and fails unless every lie is caught; the result is `selfcheck.txt`.
- The fixture store sets `clipcopy=0`, so text the owner copies during a run never reaches disk; the Shelf's Copied still shows its empty state.
- The tool refuses a monitor that is not at 100% scale. Windows high contrast is a by-hand check, recorded as unverified.

Each capture starts ROQA from its own private store, which sets `notchauto=0` and `dockauto=0` (notch and dock never tuck, or the notch cannot be found). It is thrown away with the run; the owner's real store is never changed, so nothing needs restoring.

## Compare

```powershell
powershell -File cook\tools\compare.ps1 -Before r10 -After r11
powershell -File cook\tools\compare.ps1 -Before r10 -After r11 -Names 10-media-rest,20-settings-general
```

Matching PNGs are written as side-by-side images in `cook\compare\<After>\`. `-Names` accepts comma-separated names, with or without `.png`.

## Files

- `run-capture.ps1` coordinates a capture and records its index and provenance.
- `capture-matrix.ps1`, `capture-dock.ps1`, `capture-eyes.ps1`, and `capture-extra.ps1` capture their named passes.
- `capture-lib.ps1` holds shared capture helpers; `Cap.cs` performs screen grabs; `scripts\monitor.ps1` (shared with `run.ps1`) chooses the test monitor.
- `backdrop.ps1` supplies the gray screen backdrop; `compare.ps1` makes round comparisons.
