# Adhkar: design spec (designer, v2, 2026-12-11)

Plan and owner decisions: `cook/design/adhkar.md`. Brand: `cook/brand/BRAND.md`. Units are DIP. Stills are in `cook/design/adhkar/`: HTML mocks rendered in Chrome with DirectWrite at 150% (`fonts-*-100.png` at 100%). They show intent; build from the numbers. Implement workers build to this and do not redesign.
v2 replaces v1 (owner feedback: notice, reading page and font). Two render-and-critique rounds were done; what each round changed is in section 10.

## 1. Decisions in one screen
- Arabic font: **Dubai** (Regular), then Simplified Arabic, Segoe UI, Tahoma. Chosen for diacritic legibility.
- Notice: a taller Peek row (52), text centred, Arabic 17 over meaning 12, a quiet bead ring at the left. Not clickable-looking until hovered.
- Reading page: ONE dhikr at a time on a single large card; tap anywhere on it to count. Quiet previous and next chevrons, a `3 of 7` position, the repeat count as a row of beads that fill Lamp (a capsule fill past 10), a calm Done card. No list.
- Entry follows the prayers: Morning from Fajr to Dhuhr, Evening from Asr to Isha.
- Settings: card "Adhkar", 3 rows (unchanged from v1).
- Lamp: only the bead and capsule fill (progress fill). Nowhere else new.

## 2. Arabic font (decision 1, redone)
Judged on harakat: fully vowelled text, the same vowelled lines in nine fonts, at notice size and card size, Classic and Light, 100% and 150% (`fonts-{classic,light}-{100,150}.png`). Lines: `سُبْحَانَ اللَّهِ وَبِحَمْدِهِ` and `رَبَّنَا آتِنَا فِي الدُّنْيَا حَسَنَةً` (shadda with fatha, tanween, kasra under, damma above). Ink extent measured per 100 px of size (above and below the baseline).

| font | notice / card DIP | ink up / down (em) | harakat verdict |
|---|---|---|---|
| **Dubai** | 16 to 17 / 36 | 1.01 / 0.40 | Chosen. Marks are large, evenly spaced and separate from the letters, at 100% as well as 150%. Shadda stacks cleanly. Even, calm, modern naskh. |
| Simplified Arabic | 19 / 36 | 0.87 / 0.36 | Second: clear marks, plain naskh, narrower. Fallback. |
| Segoe UI (Arabic) | 15 / 28 | 0.99 / 0.27 | Legible but marks small and crowded at notice size. Last resort that always exists. |
| Tahoma | 14 / 27 | 1.02 / 0.34 | Marks clear, a bit heavy and dated. Fallback after Segoe. |
| Sakkal Majalla | 21 / 40 | 0.78 / 0.41 | Elegant but thin; marks fray at 100%. Rejected. |
| Arabic Typesetting | 24 / 46 | 0.67 / 0.29 | Thin, small marks. Rejected. |
| Traditional Arabic | 20 / 38 | 0.86 / 0.30 | Light and tight. Rejected. |
| Aldhabi | 24 / 46 | 0.84 / 0.35 | Ruq'ah calligraphy: marks merge with letters. Rejected. |
| Segoe UI Variable | 15 / 28 | 0.97 / 0.21 | Renders as a fallback face with tiny marks. Rejected. |

Fallback chain (size and line height per font, because families differ):
| font | notice size / line | card size / line |
|---|---|---|
| Dubai | 17 / 26 | 36 / 56 (two lines: 26 / 38) |
| Simplified Arabic | 19 / 28 | 36 / 56 (two lines: 26 / 38) |
| Segoe UI | 15 / 24 | 28 / 44 (two lines: 21 / 32) |
| Tahoma | 14 / 24 | 27 / 44 (two lines: 20 / 32) |
Resolve once at first use: probe the system collection (`IDWriteFontCollection::FindFamilyName`) in this order and keep the first hit and its sizes. A missing family does not walk a chain by itself, it drops to the default font, so the probe is required. All four are installed on this PC. Dubai ships with Windows 11 but I could not verify a clean install; the chain covers it.
Line height rule: ink reaches about 1.0 em above and 0.4 em below the baseline, so each line box is at least 1.5 em (17 DIP -> 26; 36 -> 56). Draw with uniform line spacing, no layer clip, 2 DIP of vertical slack so marks never clip.

## 3. Shaping and RTL rules
- The Arabic text is its own layout: reading direction right-to-left, alignment centred, no wrap on the notice (ellipsis trim at the logical end, the left), wrap up to two lines on the card. Never put Arabic and English in one layout.
- English meaning: its own left-to-right layout, centred, Segoe UI Variable Text, secondary ink (0.62).
- Never strip harakat. Latin digits only, tabular, left-to-right (`2/3`, `37/100`).
- Do not mirror the card, the chevrons, the back disc or the row. Previous is the left chevron, next the right, even though the Arabic text reads right to left.
- Fit rule, measured in Dubai: every random-pool phrase at notice size 17 is at most 224 wide (slot 242). A new pool phrase must be measured and stay under 230. Card: one line at 36 when the text is at most 296 wide (8 of the 13 pool phrases), otherwise two lines at 26, centred, trimmed with an ellipsis if it still overflows.
- Test for the implement worker: each meaning has 7 words or fewer, no `!`, no em dash.

## 4. The notice (part a, redone)
Stills: `notice-classic.png`, `notice-light.png`.
Owner disliked v1 (cramped two-line row, small Arabic, text hugging the disc). Now the Arabic gets room and the text sits in the middle of the row like a greeting.

Geometry: the existing compact Peek row, but 52 high instead of 40 for these three kinds (the glance grows by 56 instead of 44; the body is 320 x 86). Row 300 wide at x 10. Bead ring: 24 DIP, left edge 12, vertically centred, ink 0.62 (quiet). Text block x 46 to 288 (242), centred as a pair, 42 high centred in the row (5 above and below): Arabic line 26 (Dubai 17, ink 1.0), meaning line 16 (Segoe UI Variable Text 12, ink 0.62). Add the 12 of growth to the notice-row room (`layout/notice_footer.rs`), nothing else. If the taller row is not wanted the fallback is the 40 row with Arabic 16 and meaning 10.5; it reads cramped, so I do not recommend it.

Kinds and exact strings (`\n` between lines):
| notice | line 1 | line 2 |
|---|---|---|
| Morning | `أَذْكَارُ الصَّبَاحِ` | `Morning adhkar. Tap to read.` |
| Evening | `أَذْكَارُ الْمَسَاءِ` | `Evening adhkar. Tap to read.` |
| Random dhikr | a phrase from section 8.2 | its meaning |

States:
| state | rule |
|---|---|
| Rest | as above, no buttons, no plate fill, no sound |
| Enter and exit | existing notice tween (slide 240). The ring turns one bead (60 degrees) over the same tween, no clock of its own. Fast mode: no turn |
| Hover (only when a click does something) | a capsule wash on the row, 300 x 52, radius 26, ink 0.12, settle 260 in and out. Morning and Evening always. Random only while the Dhikr tab is on (then it opens it); otherwise not clickable, no wash |
| Press | wash 0.18, no scale |
| Click | Morning or Evening: opens the reading page on that list, even with the Dhikr tab off (owner decision). Random: opens the Dhikr tab. The notice then dismisses |
| Light theme | body `#ECEEF2`, ink `#14161A`, same numbers |
| Other themes | surface and ink only |
| Full-screen app | never shows (Peek row; not `Mark::Notice` or `Mark::Prayer`) |
Curves: slide and settle. Lamp is not used. Mark: existing `Glyph::Dhikr`, new `Mark::Beads`.

## 5. The reading page (part b, redone)
Stills: `reading-{classic,light}.png` (start of an item, counting and pressed, a capsule-fill count, an item at its target, Done). The Dhikr tab entry is in `dhikr-entry-settings-*.png` (still from v1: only its rule below changed).

Panel: 360 wide, 208 high, a tall page through the existing page-height path (`set_page_height`; 208 plus the 44 shadow room fits the 288 window). Bottom radius 40, top flares 14.

Grid from the body corner:
| part | x, y, w, h | notes |
|---|---|---|
| Back disc | 12, 7, 24, 24 | raised 0.08, chevron-left 16, ink 0.62. Back to where the page was opened from (Dhikr tab, or closes the panel if it came from the notice) |
| Title | 44, 10 | `Morning adhkar` or `Evening adhkar`, Segoe UI Variable Text 12 / 600 |
| Reset | 290, 8, 54 x 18 | the Dhikr page's Reset style. Shown only while any count is above 0. Resets the whole list to item 1 |
| Card | 16, 38, 328 x 128, radius 28 | raised 0.08; hover 0.12; pressed 0.18 (settle). Tap anywhere on it counts |
| Arabic | in the card, x 32 to 312, y 48, 72 high, centred both ways | Dubai 36 / 56 on one line; two lines at 26 / 38 when too wide (section 3). Ink 1.0 |
| Meaning | card y 84 from card top, 16 high | Segoe UI Variable Text 12, ink 0.62, centred, at most 7 words |
| Count | card y 106 from card top | beads: 8 DIP dots, gap 6, centred, one per repeat for counts 2 to 10; uncounted ink 0.18, counted Lamp (Light `#9A5200`). Count 1: one 12 ring (stroke 1.75, ink 0.42) that fills Lamp. Counts above 10: a 120 x 4 capsule track (ink 0.18, Lamp fill) with `37/100` at its right, 10.5 / 500 tabular |
| Previous | 16, 174, 24 x 24 | chevron-left 16, ink 0.42 (0.18 when on the first item and disabled) |
| Position | centred, y 178 | `3 of 7`, 10.5 / 500, ink 0.62, tabular |
| Next | right edge 16, 174, 24 x 24 | chevron-right 16, ink 0.42; ink 1.0 when the item has reached its target (the quiet cue) |

States:
| state | rule |
|---|---|
| Rest | card raised 0.08, beads empty, position shown |
| Hover | card 0.12, settle 260 |
| Press | card 0.18 while down; on release count +1 (`dhikr::Count::tap`); the new bead fills Lamp (settle 260); a long count's fill slides (settle) and the number cross-fades |
| Item at target | all beads Lamp, next chevron ink 1.0. A further tap on the card goes to the next item (no over-count). No auto-advance, no timer |
| Change item | previous or next chevron, or the tap above; the Arabic and meaning slide out and in (slide 240, direction of the chevron); counts are kept per item |
| Last item at target, then next | the Done card (below) |
| Done card | the card shows the six-bead ring 36 (ink 0.62), `All done for this morning.` (or `evening.`) in Segoe UI Variable Display 15 / 600, and under it `Come back this evening.` (evening list: `Come back tomorrow.`) 12 / ink 0.62. Position reads `7 of 7`; previous goes back to review. Reset visible |
| Reset | counts to 0, back to item 1 (slide) |
| Light theme | same numbers; Lamp `#9A5200`; ink `#14161A` |
| Lamp | only bead and capsule fills. Never a check, a chevron, a title or a switch |
Hit rule: 2 DIP slack on every target. Targets: back, Reset, card, previous, next. Keyboard: none (matches the dock and notch).
Counting rules: reuse `dhikr::Count` tap and `MAX`; target per item is its repeat count; saved state is numbers only (day plus one count per item per list), a new local day starts at 0; no text, no history, no streaks (plan).

Entry from the Dhikr tab (owner decision, redone): the capsule at (182, 8, 100 x 18) left of Reset, raised 0.08, caption 10.5 / 500, a 12 chevron-right in ink 0.62, text `Morning adhkar` or `Evening adhkar`. It shows Morning from Fajr until Dhuhr and Evening from Asr until Isha, from the same prayer times the Prayer tab uses (shifts included). Between those windows it is hidden. With no place set the page cannot know the prayers: no entry, and the notice is the only way in (open question 1). The Settings switches control only the notices.

## 6. Settings card (part c)
Still: `dhikr-entry-settings-{classic,light}.png`, right half. Build the rows with the existing `Card`, `r(...)` rows and widget kinds; draw like "Daily practice" pixel for pixel.

Prayer page, directly after "Daily practice". Card label `Adhkar`.
| row | kind | title | caption |
|---|---|---|---|
| 1 | Check | `Morning adhkar` | `20 min after Fajr. Needs a place.` |
| 2 | Check | `Evening adhkar` | `20 min after Asr. Needs a place.` |
| 3 | Combo (216 wide, the usual picker) | `Random dhikr` | `A quiet phrase, between 9 and 21.` |

Random dhikr items, in order: `Off` (default), `2 a day`, `4 a day`, `6 a day`. Defaults: both Check rows off. A switch drawn on follows the existing switch exactly (the still shows the current on look). Backup labels: `Morning adhkar`, `Evening adhkar`, `Random dhikr`.
Greyed rule: none; the captions say "Needs a place". With no place the two switches stay clickable and simply never fire (same as the other prayer extras).

## 7. Sizes, tiers, curves, colours at a glance
- Ink tiers only: 1.0, 0.62, 0.42, 0.18 (disabled chevron); fills 0.08, 0.12, 0.18. No off-ladder value.
- Curves: settle (hovers, bead fill, count cross-fade), slide (notice in and out, item change). Pop is not used.
- Type: Dubai chain for Arabic, Segoe UI Variable Text and Display for the rest, sentence case, tabular numerals, no uppercase.
- Lamp: bead and capsule fills only (plus the existing switch look in Settings). No new thread, timer, font file or glyph art.

## 8. Phrase lists (vetted)
Each item keeps its source in a code comment. Source numbers are from memory of the standard collections (Hisn al-Muslim, Riyad as-Salihin); the implement worker or the owner must check each Arabic text and hadith number against the printed book before shipping. Meanings are 7 words or fewer.

### 8.1 Reading page lists
Text shown is the opening words, ending with a space and `…` when the dhikr continues; the page counts, it does not teach text. Counts follow Hisn al-Muslim.
| # | Arabic shown | Meaning | Count | Source | Lists |
|---|---|---|---|---|---|
| 1 | `اللَّهُ لَا إِلَٰهَ إِلَّا هُوَ الْحَيُّ الْقَيُّومُ …` | Ayat al-Kursi | 1 | Quran 2:255; al-Hakim | both |
| 2 | `قُلْ هُوَ اللَّهُ أَحَدٌ` | Surah al-Ikhlas | 3 | Abu Dawud, Tirmidhi | both |
| 3 | `قُلْ أَعُوذُ بِرَبِّ الْفَلَقِ` | Surah al-Falaq | 3 | Abu Dawud, Tirmidhi | both |
| 4 | `قُلْ أَعُوذُ بِرَبِّ النَّاسِ` | Surah an-Nas | 3 | Abu Dawud, Tirmidhi | both |
| 5 | `أَصْبَحْنَا وَأَصْبَحَ الْمُلْكُ لِلَّهِ` / evening `أَمْسَيْنَا وَأَمْسَى الْمُلْكُ لِلَّهِ` | Morning and the kingdom are Allah's / Evening and the kingdom are Allah's | 1 | Muslim | morning / evening |
| 6 | `اللَّهُمَّ بِكَ أَصْبَحْنَا وَبِكَ أَمْسَيْنَا` / evening `اللَّهُمَّ بِكَ أَمْسَيْنَا وَبِكَ أَصْبَحْنَا` | By You we reach morning and evening / By You we reach evening and morning | 1 | Tirmidhi | morning / evening |
| 7 | `اللَّهُمَّ أَنْتَ رَبِّي لَا إِلَٰهَ إِلَّا أَنْتَ …` | The master of seeking forgiveness | 1 | Bukhari (Sayyid al-Istighfar) | both |
| 8 | `رَضِيتُ بِاللَّهِ رَبًّا وَبِالْإِسْلَامِ دِينًا …` | Pleased with Allah as my Lord | 3 | Abu Dawud, Tirmidhi | both |
| 9 | `بِسْمِ اللَّهِ الَّذِي لَا يَضُرُّ مَعَ اسْمِهِ شَيْءٌ …` | In Allah's name, nothing can harm | 3 | Abu Dawud, Tirmidhi | both |
| 10 | `سُبْحَانَ اللَّهِ وَبِحَمْدِهِ` | Glory and praise to Allah | 100 | Muslim | both |
| 11 | `لَا إِلَٰهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ …` | There is no god but Allah | 10 | Abu Dawud, Ibn Majah | both |
| 12 | `اللَّهُمَّ إِنِّي أَسْأَلُكَ الْعَفْوَ وَالْعَافِيَةَ …` | I ask You for pardon and wellbeing | 1 | Abu Dawud, Ibn Majah | both |
| 13 | `أَعُوذُ بِكَلِمَاتِ اللَّهِ التَّامَّاتِ مِنْ شَرِّ مَا خَلَقَ` | I take refuge in Allah's perfect words | 3 | Muslim, Tirmidhi | evening only |
Morning has 12 rows, Evening 13. The card shows the text on one line at 36 when it fits 296, else two lines at 26 (section 3).
Left out on purpose (graded weak or disputed, or no clear count): the "Allahumma inni asbahtu ushhiduka" dua, "Hasbiya Allah" x7 (attributed to Abu ad-Darda), "Salawat x10".

### 8.2 Random pool (13)
Each fits the notice slot (widest 207 of 242). Pick never repeats the last one shown.
| Arabic | Meaning | Source |
|---|---|---|
| `سُبْحَانَ اللَّهِ` | Glory be to Allah | Bukhari, Muslim |
| `الْحَمْدُ لِلَّهِ` | All praise belongs to Allah | Muslim |
| `اللَّهُ أَكْبَرُ` | Allah is the Greatest | Bukhari, Muslim |
| `لَا إِلَٰهَ إِلَّا اللَّهُ` | There is no god but Allah | Tirmidhi |
| `سُبْحَانَ اللَّهِ وَبِحَمْدِهِ` | Glory and praise to Allah | Bukhari |
| `سُبْحَانَ اللَّهِ الْعَظِيمِ` | Glory to Allah, the Magnificent | Bukhari |
| `أَسْتَغْفِرُ اللَّهَ` | I ask Allah for forgiveness | Muslim |
| `لَا حَوْلَ وَلَا قُوَّةَ إِلَّا بِاللَّهِ` | No power or might but Allah's | Bukhari, Muslim |
| `حَسْبُنَا اللَّهُ وَنِعْمَ الْوَكِيلُ` | Allah is enough for us | Quran 3:173 |
| `رَبِّ اغْفِرْ لِي وَتُبْ عَلَيَّ` | Lord, forgive me and accept my repentance | Abu Dawud, Tirmidhi |
| `يَا مُقَلِّبَ الْقُلُوبِ ثَبِّتْ قَلْبِي عَلَىٰ دِينِكَ` | Keep my heart firm in faith | Tirmidhi |
| `رَبِّ زِدْنِي عِلْمًا` | Lord, increase me in knowledge | Quran 20:114 |
| `اللَّهُمَّ صَلِّ عَلَىٰ مُحَمَّدٍ وَعَلَىٰ آلِ مُحَمَّدٍ` | Bless Muhammad and his family | Bukhari |

## 9. Exact strings (all of them)
`Adhkar` (card) · `Morning adhkar` · `Evening adhkar` · `Random dhikr` · `20 min after Fajr. Needs a place.` · `20 min after Asr. Needs a place.` · `A quiet phrase, between 9 and 21.` · `Off` `2 a day` `4 a day` `6 a day` · `Morning adhkar. Tap to read.` · `Evening adhkar. Tap to read.` · `{n} of {total}` · `Reset` · `{n}/{N}` · `All done for this morning.` · `All done for this evening.` · `Come back this evening.` · `Come back tomorrow.` · plus the Arabic and meaning lines of section 8. The v1 switch labels and `All done.` are gone. No exclamation marks, no em dashes, no emoji.

## 10. What the two rounds changed, and open items
Round 1 (render, critique): the first card put Arabic 34 in a 328 card with a bead row and flanking chevrons; critique: the single bead for a count of 1 looked like a stray dot, the done card was cropped, notice ring was too faint and the meaning line too small at 10.5. Round 2: count of 1 is a 12 ring that fills, notice ring 24 at ink 0.62, notice meaning 12, notice Arabic 17 (the widest pool phrase measured 237 at 18, too close to the 242 slot), card Arabic 36 and 26, Done card redrawn at full height. Against the brand: capsule and tile radii only (card 28 = parent 40 minus 12), one accent, no outline box, no glow, voice 7 words or fewer. Against a calm reader: one thing on screen, the big text first, controls recede to ink 0.42.
1. With no place the Dhikr-tab entry cannot follow prayers, so it is hidden. Say if a fixed clock window (for example 05:00 to 12:00 and 15:30 to 21:00) should stand in.
2. The 52 high notice row is a layout change (+12). It reads much better than 40 high, but it touches `notice_footer`.
3. Arabic text and hadith numbers still need a reader who knows them to proof once.
4. Dubai is not confirmed on every clean Windows 11; the chain falls back to Simplified Arabic, Segoe UI, Tahoma.
