"""Mock stills for cook/design/codex-allow-deny.md, drawn at 2x (192 dpi) from the code's numbers.

Run: python -I cook/design/codex-allow-deny/mocks.py  (needs Pillow). Writes the PNGs next to this file.
The ask row and the eyes pill are drawn, not captured; the Settings still edits r973's real capture.
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).parent
ROOT = HERE.parents[2]
S = 2  # 192 dpi
FONT = "C:/Windows/Fonts/SegUIVar.ttf"
LAMP = (0xFF, 0xB4, 0x54)
INK = (0xF2, 0xF2, 0xF2)
BACK = (0x4A, 0x4A, 0x4A)  # the capture tool's gray backdrop


def font(size, weight=400):
    f = ImageFont.truetype(FONT, round(size * S))
    try:
        f.set_variation_by_axes([weight])
    except OSError:
        pass
    return f


def mix(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def ask_panel(lines, out, note):
    """Open panel 360 wide, the Ask row at the bottom: two caption lines, Allow (quiet) then Deny (Lamp, rightmost)."""
    w, h = 360, 158  # NOTCH_EXPANDED 128 + NOTICE_ROOM 16 + ASK_ROOM 14
    img = Image.new("RGB", ((w + 80) * S, (h + 56) * S), BACK)
    d = ImageDraw.Draw(img)
    x0 = 40 * S
    d.rounded_rectangle([x0, -40 * S, x0 + w * S, h * S], radius=40 * S, fill=(0, 0, 0))
    # The page above the row, dimmed: whatever page was open stays.
    d.text((x0 + 16 * S, 22 * S), "11:55", font=font(28, 600), fill=mix((0, 0, 0), INK, 0.35))
    d.text((x0 + 16 * S, 60 * S), "Tue 15 Dec", font=font(12), fill=mix((0, 0, 0), INK, 0.3))
    # Row: buttons 64 x 28, 8 apart (spacing-system gap), 16 from the body's right edge.
    row_y, row_h = 108, 36
    bw, bh, gap = 64, 28, 8
    deny_x = w - 16 - bw
    allow_x = deny_x - gap - bw
    by = row_y + (row_h - bh) // 2
    for label, bx, fill, ink in (
        ("Allow", allow_x, mix((0, 0, 0), INK, 0.16), INK),
        ("Deny", deny_x, LAMP, (0x1A, 0x12, 0x06)),
    ):
        d.rounded_rectangle([x0 + bx * S, by * S, x0 + (bx + bw) * S, (by + bh) * S], radius=bh * S // 2, fill=fill)
        d.text((x0 + (bx + bw / 2) * S, (by + bh / 2) * S), label, font=font(12, 600), fill=ink, anchor="mm")
    # Text column: 16 in, to 8 before Allow; centred, two lines of 10.5.
    cx = x0 + ((16 + allow_x - 8) / 2) * S
    for i, line in enumerate(lines):
        d.text((cx, (row_y + 9 + i * 18) * S), line, font=font(10.5), fill=INK, anchor="mm")
    d.text((x0, (h + 20) * S), note, font=font(11), fill=(0xD0, 0xD0, 0xD0))
    img.save(HERE / out)


def eyes_pill(text, out, note):
    """The existing peek pill: eyes then the status words. Same pill Codex shows today for 'needs you'."""
    w, h = 300, 30
    img = Image.new("RGB", ((w + 80) * S, (h + 70) * S), BACK)
    d = ImageDraw.Draw(img)
    x0 = 40 * S
    d.rounded_rectangle([x0, -15 * S, x0 + w * S, h * S], radius=15 * S, fill=(0, 0, 0))
    for ex in (16, 26):
        d.rounded_rectangle([x0 + ex * S, 8 * S, x0 + (ex + 6) * S, 22 * S], radius=3 * S, fill=LAMP)
    d.text((x0 + 44 * S, 15 * S), text, font=font(12, 600), fill=INK, anchor="lm")
    d.text((x0, (h + 22) * S), note, font=font(11), fill=(0xD0, 0xD0, 0xD0))
    img.save(HERE / out)


def settings_row(out):
    """r973 Agents card plus one row, 'Codex questions', under 'Claude Code questions'. 96 dpi capture."""
    src = Image.open(ROOT / "cook/stills/r973/70-settings-agents.png").convert("RGB")
    card = src.crop((192, 0, 896, 600))
    row_top, row_h = 540, 42  # the Claude Code questions row
    out_img = Image.new("RGB", (card.width, card.height + row_h), (0, 0, 0))
    # Rows above stay; a plain middle row (opencode) is copied in as Claude's questions row, and the old last row
    # (with the card's rounded end) moves down one row and becomes Codex's.
    out_img.paste(card.crop((0, 0, card.width, row_top)), (0, 0))
    out_img.paste(card.crop((0, row_top - row_h, card.width, row_top)), (0, row_top))
    out_img.paste(card.crop((0, row_top, card.width, card.height)), (0, row_top + row_h))
    d = ImageDraw.Draw(out_img)
    f = ImageFont.truetype(FONT, 15)
    for y, label, action in (
        (row_top, "Claude Code questions: hook added", "Undo"),
        (row_top + row_h, "Codex questions: detected", "Add hook"),
    ):
        surface = out_img.getpixel((30, y + 21))
        d.rectangle([36, y + 6, 520, y + row_h - 6], fill=surface)
        button = out_img.getpixel((552, y + 21))
        d.rounded_rectangle([546, y + 5, 642, y + 37], radius=16, fill=button)
        d.text((40, y + 21), label, font=f, fill=(0xEE, 0xEE, 0xEE), anchor="lm")
        d.text((594, y + 20), action, font=f, fill=(0xEE, 0xEE, 0xEE), anchor="mm")
    out_img.save(HERE / out)


if __name__ == "__main__":
    ask_panel(
        ["Codex in roqa: Bash: cargo test", "--locked"],
        "01-codex-question.png",
        "Allow shows: a plain Bash command, nothing hidden.",
    )
    ask_panel(
        ["Claude in roqa: Bash: git push"],
        "00-claude-question-today.png",
        "Today's Claude question, the same surface.",
    )
    eyes_pill(
        "Codex needs you in roqa",
        "02-codex-pass-through.png",
        "Anything else: no buttons, the terminal asks.",
    )
    settings_row("03-settings-codex-questions.png")
