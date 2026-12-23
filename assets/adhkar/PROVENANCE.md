# Adhkar content and fonts: where they come from

Everything here is offline. Nothing is fetched at run time.

## Seen Arabic adhkar DB (notes: translations, virtues, sources)

- Repository: Seen Arabic adhkar DB, MIT licence (see `seen-arabic/LICENSE`).
- Pinned commit: `39d422fb3e3a6608b47a8f4e1040543220bfd215`.
- Files vendored unchanged, with SHA-256:
  - `seen-arabic/ar.json`: `9e0dd6a10d26ddc0e2b36b94098c287644996c7f81b707f8ad24f1ce40b8c821`
  - `seen-arabic/en.json`: `eec053c4138bed6f3ec7dc3c0e06e926a935dca24663788e5b97a0bfb5f71896`
  - `seen-arabic/LICENSE`: `a72f0268608c31d32da8e5a9c934fef80cc8f377eb018b83f0d660a2894b0825`
- `scripts/adhkar-import.ps1` generates `src/dhikr/seen.rs` from these files.
  The test
  `the_generated_notes_are_the_vendored_db_text_but_for_the_listed_corrections`
  checks that the generated notes match the vendored JSON.
- Corrections, made by the script and not in the vendored files. The words of
  the dhikr are never changed.
  - Record 20, translation: "The All-Seeing" is now "The All-Hearing", as the
    Arabic says السميع.
  - Records 20, 21, 28 and 32, source: a stray `‘` after "ابن باز" is removed.
    It stands for a glyph the DB lost. Which one is not known, so none is added.
- Type field: 0 = both, 1 = morning, 2 = evening.

## Cross-reference: Hisn al-Muslim, chapter 27

- `https://www.hisnmuslim.com/api/ar/27.json`, IDs 75–98. Each reading's
  `source` names its Hisn ID.
- Known inconsistency: in ID 83 the `REPEAT` field says 1, but the text says
  seven times. That record is excluded anyway (see below).

## Quran text

- Quran.com API v4, imlaei script. Used for 2:255 (Ayat al-Kursi), 112–114
  (the three Quls) and 2:285–286. Retrieved 2026-12-21.
- For 2:285–286 the waqf pause marks were removed and the text was split at
  those pauses. The words and harakat are unchanged.
- The reader sets Quran passages in Noto Naskh Arabic. The end-of-verse sign and its digits use Amiri Quran so Windows draws the number inside the ornament.

## What is included

- Daily lists: the 12 morning and 13 evening readings. Their IDs, order and
  targets have not changed, and their checked Arabic is kept as it was. Each
  one is mapped to its DB record for notes only.
- Optional "More adhkar" lists, opened from the Done card. They do not count
  toward the daily goal, the week, the log or reminders.
  - Morning: DB records 19, 22, 25, 27, 31, 32, 33.
  - Evening: DB records 3, 19, 22, 26.

## Excluded until reviewed

DB records 1 (the preface, not a dhikr), 12–17 (Hisn 80–83; these include the
REPEAT/text mismatch), 23–24 (Hisn 89) and 29 (Hisn 98). They are left out
because their wording, count or grading needs a scholarly check first.

## Fonts (private to the app, never installed)

- Google Fonts repository, commit `c29af71b7353b0de06f47579a7d0ed1091d82664`.
- `fonts/NotoNaskhArabic.ttf` (`67b5a525a661b607971fbd3f96a81b89d3a768e74534fca84f18ac97e6fab72f`), from `ofl/notonaskharabic` (NotoNaskhArabic[wght].ttf).
- `fonts/AmiriQuran-Regular.ttf` (`e2a47644762d16bdfb6d33e0d8db8c6ff30beae84150ef5a705316bbd829455c`), from `ofl/amiriquran`.
- `fonts/ArefRuqaa-Bold.ttf` (`247071015b7eefd63f94d6e47949c5d10294ed31bd432f809ba9a219d93f91bb`), from `ofl/arefruqaa` at commit `47401edc4eeeb709bd28e357868278170ff9ac1b`. Names and headings only, never a passage.
- All use SIL Open Font License 1.1: `fonts/OFL-NotoNaskhArabic.txt`,
  `fonts/OFL-AmiriQuran.txt` and `fonts/OFL-ArefRuqaa.txt`.
- The fonts are compiled into the binary and loaded into a private DirectWrite
  collection. If they fail to load, the system Arabic face is used.

## Audio

No recordings are shipped: the reuse rights of the DB's audio links are not
verified. Users can attach their own local file to each reading. Only the file
path is saved in the store.
