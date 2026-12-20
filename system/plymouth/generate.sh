#!/bin/sh
# generate.sh: draw the PNG images of the Plymouth theme niwoe.
#
#   system/plymouth/generate.sh [FONT_DIR]
#
# Writes system/plymouth/niwoe/*.png (1x) and *@2x.png (for screens of
# 1800 pixels height or more). Needs python3 with Pillow and the Inter font
# (static TTFs, Void package font-inter: /usr/share/fonts/TTF/inter).
#
# Every value below belongs to a design token (docs/DESIGN.md, "Boot und
# Login"). This script is a stopgap: a generator in Rust that reads
# niwoe-tokens is to replace it, so that the boot cannot drift from the
# shell. Until then, change a token here too.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
out=$here/niwoe
font_dir=${1:-${FONT_DIR:-/usr/share/fonts/TTF/inter}}

# --- Tokens (dark mode; the boot is always dark) ----------------------------
TEXT="#e8ecf3"        # Palette::DARK.text
TEXT_MUTED="#9aa5b8"  # draft value, no token yet (nearest: Palette::DARK.text_dim #a9b4c7)
ACCENT="#6ea8ff"      # Palette::DARK.accent
TRACK_ALPHA=0.07      # text colour at 7 % for tracks and the password pill
# BACKGROUND #0b0f17 (Palette::DARK.background) is set in niwoe.script.

# Wordmark "NIWOE": Inter SemiBold (600), 44 px, tracking 0.32 em, 56 px line.
MARK_FONT=Inter-SemiBold.ttf
MARK_SIZE=44
MARK_TRACKING=0.32
MARK_LINE=56

# Progress track and runner (fully rounded).
TRACK_W=160
TRACK_H=4
RUNNER_W=48

# Password pill: 420 x 48, focus ring 2 px with 2 px gap (DESIGN.md, Fokus),
# lock symbol left, dots 8 px with 6 px gap.
PILL_W=420
PILL_H=48
RING_W=2
RING_GAP=2
DOT=8

# Text lines under the pill and the progress track.
LINE_FONT=Inter-Regular.ttf
ENCRYPTED_SIZE=13
ENCRYPTED_TEXT="Der Datenträger ist verschlüsselt"
POWER_SIZE=14
SHUTDOWN_TEXT="Wird ausgeschaltet"
REBOOT_TEXT="Wird neu gestartet"

for f in "$MARK_FONT" "$LINE_FONT"; do
    [ -r "$font_dir/$f" ] || { echo "generate.sh: $font_dir/$f fehlt (Paket font-inter)" >&2; exit 1; }
done
mkdir -p "$out"

export TEXT TEXT_MUTED ACCENT TRACK_ALPHA MARK_FONT MARK_SIZE MARK_TRACKING MARK_LINE \
    TRACK_W TRACK_H RUNNER_W PILL_W PILL_H RING_W RING_GAP DOT LINE_FONT \
    ENCRYPTED_SIZE ENCRYPTED_TEXT POWER_SIZE SHUTDOWN_TEXT REBOOT_TEXT

python3 -I - "$font_dir" "$out" <<'PY'
import os, sys
from PIL import Image, ImageDraw, ImageFont

font_dir, out = sys.argv[1], sys.argv[2]
E = os.environ
SS = 4  # supersampling for shapes


def rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


TEXT, MUTED, ACCENT = rgb(E["TEXT"]), rgb(E["TEXT_MUTED"]), rgb(E["ACCENT"])
TRACK = TEXT + (round(255 * float(E["TRACK_ALPHA"])),)


def save(img, name, scale):
    img.save(os.path.join(out, name if scale == 1 else name.replace(".png", "@2x.png")), optimize=True)


def pill(w, h, fill, scale):
    """Fully rounded bar, drawn supersampled for clean ends."""
    big = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))
    ImageDraw.Draw(big).rounded_rectangle((0, 0, w * SS - 1, h * SS - 1), radius=h * SS // 2, fill=fill)
    return big.resize((w, h), Image.LANCZOS)


def text_line(text, font_file, size, colour, line):
    """Text on a transparent line box of height `line`, baseline as in CSS."""
    font = ImageFont.truetype(os.path.join(font_dir, font_file), size)
    asc, desc = font.getmetrics()
    baseline = (line - (asc + desc)) / 2 + asc
    width = int(font.getlength(text) + 0.999) + 2
    img = Image.new("RGBA", (width, line), colour + (0,))
    mask = Image.new("L", img.size, 0)
    ImageDraw.Draw(mask).text((1, baseline), text, font=font, fill=255, anchor="ls")
    img.putalpha(mask)
    return img


def wordmark(scale):
    size, line = int(E["MARK_SIZE"]) * scale, int(E["MARK_LINE"]) * scale
    track = float(E["MARK_TRACKING"]) * size
    font = ImageFont.truetype(os.path.join(font_dir, E["MARK_FONT"]), size)
    asc, desc = font.getmetrics()
    baseline = (line - (asc + desc)) / 2 + asc
    word = "NIWOE"
    # Tracking between the letters only, so the ink is centred (CSS would
    # add it after the last letter too and shift the word left).
    width = sum(font.getlength(c) for c in word) + track * (len(word) - 1)
    img = Image.new("RGBA", (int(width + 0.999) + 2, line), TEXT + (0,))
    mask = Image.new("L", img.size, 0)
    d = ImageDraw.Draw(mask)
    x = 1.0
    for c in word:
        d.text((x, baseline), c, font=font, fill=255, anchor="ls")
        x += font.getlength(c) + track
    img.putalpha(mask)
    return img


def lock_symbol(scale):
    """Padlock, 14 x 18 at 1x, in the muted text colour."""
    w, h = 14 * scale, 18 * scale
    big = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(big)
    s = scale * SS
    d.rounded_rectangle((0, 7 * s, 14 * s - 1, 18 * s - 1), radius=2 * s, fill=MUTED + (255,))
    d.arc((2 * s, 0, 12 * s - 1, 12 * s), start=180, end=360, fill=MUTED + (255,), width=2 * s)
    d.rectangle((2 * s, 6 * s, 4 * s - 1, 8 * s), fill=MUTED + (255,))
    d.rectangle((10 * s, 6 * s, 12 * s - 1, 8 * s), fill=MUTED + (255,))
    return big.resize((w, h), Image.LANCZOS)


def password_pill(scale):
    pw, ph = int(E["PILL_W"]) * scale, int(E["PILL_H"]) * scale
    ring, gap = int(E["RING_W"]) * scale, int(E["RING_GAP"]) * scale
    off = ring + gap
    w, h = pw + 2 * off, ph + 2 * off
    big = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(big)
    d.rounded_rectangle((0, 0, w * SS - 1, h * SS - 1), radius=h * SS // 2,
                        outline=ACCENT + (255,), width=ring * SS)
    o = off * SS
    d.rounded_rectangle((o, o, o + pw * SS - 1, o + ph * SS - 1), radius=ph * SS // 2, fill=TRACK)
    img = big.resize((w, h), Image.LANCZOS)
    lock = lock_symbol(scale)
    img.alpha_composite(lock, (off + 18 * scale, off + (ph - lock.height) // 2))
    return img


def dot(scale):
    n = int(E["DOT"]) * scale
    return pill(n, n, TEXT + (255,), scale)


for scale in (1, 2):
    save(wordmark(scale), "wordmark.png", scale)
    save(pill(int(E["TRACK_W"]) * scale, int(E["TRACK_H"]) * scale, TRACK, scale), "track.png", scale)
    save(pill(int(E["RUNNER_W"]) * scale, int(E["TRACK_H"]) * scale, ACCENT + (255,), scale), "runner.png", scale)
    save(password_pill(scale), "password.png", scale)
    save(dot(scale), "dot.png", scale)
    es, ps = int(E["ENCRYPTED_SIZE"]) * scale, int(E["POWER_SIZE"]) * scale
    save(text_line(E["ENCRYPTED_TEXT"], E["LINE_FONT"], es, MUTED, round(es * 1.5)), "encrypted.png", scale)
    save(text_line(E["SHUTDOWN_TEXT"], E["LINE_FONT"], ps, MUTED, round(ps * 1.5)), "shutdown.png", scale)
    save(text_line(E["REBOOT_TEXT"], E["LINE_FONT"], ps, MUTED, round(ps * 1.5)), "reboot.png", scale)
print("written to", out)
PY
