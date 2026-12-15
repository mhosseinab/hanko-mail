#!/usr/bin/env bash
# Writes the sample PDF files again. All text in them is made up.
# Needs: a Chromium (path in CHROMIUM), groff, gs, pango-view, qpdf, python3 with cairo.
# The tests only read the files; they never run this.
set -euo pipefail
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Chromium (Skia): words, table, Persian, Arabic, two columns. Embeds parts of DejaVu Sans and Noto Naskh Arabic.
"$CHROMIUM" --no-sandbox --disable-gpu --no-pdf-header-footer --user-data-dir="$work/profile" \
  --print-to-pdf="$PWD/chromium.pdf" "file://$PWD/report.html" 2>/dev/null
# The same: brackets, numbers, dates and addresses inside Persian and Arabic lines.
"$CHROMIUM" --no-sandbox --disable-gpu --no-pdf-header-footer --user-data-dir="$work/profile" \
  --print-to-pdf="$PWD/rtl.pdf" "file://$PWD/rtl.html" 2>/dev/null

# Ghostscript from groff: letters placed one by one, the space drawn as letter spacing.
printf '.nf\n.fi\n.ad b\nThe office staff offered a final affidavit about the flight. The delivery is due on Monday and the price is 250 euros for all AVAILABLE Tokens.\n.bp\nSecond page with other words.\n' |
  groff -Tps | gs -q -sDEVICE=pdfwrite -o groff.pdf -

# Cairo: each Persian word placed on its own.
pango-view --font="Noto Naskh Arabic 14" --text="سلام مریم، جلسه روز دوشنبه ساعت ۱۰ برگزار می‌شود. مبلغ ۲۵۰ یورو" -qo cairo.pdf

# A picture and nothing else.
python3 - <<'PY'
import cairo
surface = cairo.PDFSurface("scan.pdf", 200, 100)
picture = cairo.ImageSurface(cairo.FORMAT_RGB24, 40, 20)
draw = cairo.Context(picture); draw.set_source_rgb(.8, .8, .8); draw.paint()
page = cairo.Context(surface); page.scale(5, 5); page.set_source_surface(picture); page.paint()
surface.finish()
PY

qpdf --encrypt secret owner 256 -- groff.pdf locked.pdf
qpdf --encrypt "" owner 256 -- groff.pdf owner-only.pdf
