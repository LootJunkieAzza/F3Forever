"""Draws `classic.png`, the plain frame of the Classic dialogue presenter.

The project's own drawing, made by this script from flat colours, lines and one word of
text: no game, mod or generated artwork is involved. The openings are where
`dialogue_touch/classic.rs` (`WIDE`) expects them. Run from this folder with Pillow:

    python make_classic.py

Another Pillow version may write different bytes for the same picture; after running it,
update the checksum in this folder's README and in `.github/workflows/game-data-guard.yml`.
"""
from PIL import Image, ImageDraw, ImageFont

W, H = 1774, 887
PANEL, EDGE, LINE = (30, 36, 40), (58, 68, 74), (88, 102, 110)
# Openings, inclusive pixel bounds, and their corner radius (classic.rs `WIDE.clear`).
OPENINGS = [((42, 181, 553, 636), 12), ((613, 181, 1736, 278), 12),
            ((620, 326, 1733, 820), 12), ((45, 737, 120, 781), 5)]
TRADE, LAMP = (416, 713, 512, 800), (447, 754, 483, 791)

image = Image.new("RGB", (W, H), PANEL)
draw = ImageDraw.Draw(image)
draw.rectangle((0, 0, W - 1, H - 1), outline=EDGE, width=6)
# A plain header strip with evenly spaced ticks, so the top is not an empty band.
draw.rectangle((24, 24, W - 25, 150), outline=EDGE, width=3)
for x in range(60, W - 60, 48):
    draw.line((x, 60, x, 114), fill=EDGE, width=3)
for (x0, y0, x1, y1), radius in OPENINGS:
    draw.rounded_rectangle((x0 - 10, y0 - 10, x1 + 10, y1 + 10), radius + 8, fill=EDGE, outline=LINE, width=2)
    draw.rounded_rectangle((x0, y0, x1, y1), radius, fill=(0, 0, 0))
draw.rounded_rectangle(TRADE, 8, fill=(44, 52, 58), outline=LINE, width=2)
font = ImageFont.load_default(size=20)
draw.text(((TRADE[0] + TRADE[2]) // 2, TRADE[1] + 22), "TRADE", font=font, fill=(206, 214, 220), anchor="mm")
draw.ellipse(LAMP, fill=(168, 40, 36), outline=LINE, width=2)
image.save("classic.png", optimize=True)
