# Input language pill | 2026-12-14

Report-only check, main d257ccb with concurrent working-tree edits; src/keys.rs matched HEAD. Started scripts/run.ps1 start -Test with a private profile after checking for competing runs. Second display only, 1920 x 1080. Expected one transient, single-line language notice per actual switch, then the usual closed notch.

Evidence: cook/stills/lang-pill/ (before.png, then nine Cap.Raw notch samples per shortcut, about 250 ms apart). Sent left-hand shortcuts to a focused blank Windows text field and read Windows InputLanguage before and after.

- PASS Win+Space: en-US to ar-EG. One Arabic label, then closed. See win-space-3.png and win-space-9.png.
- PASS Alt+Shift: ar-EG to de-DE. One Deutsch label, then closed. See alt-shift-3.png and alt-shift-9.png.
- FAIL Ctrl+Shift (switch blocked): de-DE stayed de-DE. No pill. Windows listed only one layout per language, including only German for de-DE. See ctrl-shift-3.png. This does not establish a missed ROQA event.
- BLOCKED tray click: the secondary taskbar showed just the clock and date before launch (tray.png), and the dock replaced it during the test (tray-live.png). No language control to click. No post-click notch still or product verdict. Primary display excluded.

English restored. No layouts added or removed. Quit test PID 4620 with scripts/run.ps1 quit and confirmed zero ROQA processes. Release size 2,791,936 B (0 B delta). No source edits or verify.ps1 run.
