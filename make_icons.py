#!/usr/bin/env python3
"""Draw the PWA icons: Chief of Stuff's avatar (the primary Bot) on white.

Usage: python3 make_icons.py <output-dir>
Writes icon-512.png, icon-192.png and icon-180.png into the output dir.
The PNGs are generated at build time so the repo only carries text files.

Geometry matches the web app's avatar (48-unit box): a #171717 circle of
radius 17 at the centre, with the "neutral" expression's two white capsule
eyes at (28.5, 18.5) and (34.8, 17.6), 7.4 long, 3.4 wide, tilted -16°.
"""
import sys
from PIL import Image, ImageDraw

SS = 4  # supersampling factor
BODY = (0x17, 0x17, 0x17)
EYE = (255, 255, 255)
BG = (255, 255, 255)


def draw_icon(size):
    s = size * SS
    img = Image.new("RGB", (s, s), BG)
    d = ImageDraw.Draw(img)

    # 48-unit avatar box scaled so the body fills ~68% of the icon (inside the
    # maskable safe zone), centred.
    u = s * 0.68 / 34
    ox = oy = s / 2 - 24 * u

    def p(x, y):
        return ox + x * u, oy + y * u

    cx, cy = p(24, 24)
    r = 17 * u
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=BODY)

    for ex, ey in ((28.5, 18.5), (34.8, 17.6)):
        w, h = 3.4 * u, 7.4 * u
        eye = Image.new("RGBA", (int(h * 2), int(h * 2)), (0, 0, 0, 0))
        ed = ImageDraw.Draw(eye)
        x0, y0 = (eye.width - w) / 2, (eye.height - h) / 2
        ed.rounded_rectangle([x0, y0, x0 + w, y0 + h], radius=w / 2, fill=EYE + (255,))
        # SVG rotate(-16) turns counter-clockwise; PIL's positive angle does too.
        eye = eye.rotate(16, resample=Image.BICUBIC, center=(eye.width / 2, eye.height / 2))
        px, py = p(ex, ey)
        img.paste(eye, (int(px - eye.width / 2), int(py - eye.height / 2)), eye)

    return img.resize((size, size), Image.LANCZOS)


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "web"
    for size in (512, 192, 180):
        draw_icon(size).save(f"{out}/icon-{size}.png")
        print(f"wrote {out}/icon-{size}.png")


if __name__ == "__main__":
    main()
