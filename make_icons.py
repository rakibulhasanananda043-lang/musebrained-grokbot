#!/usr/bin/env python3
"""Draw the PWA icons (white blob with two slanted black eyes on black).

Usage: python3 make_icons.py <output-dir>
Writes icon-512.png, icon-192.png and icon-180.png into the output dir.
The PNGs are generated at build time so the repo only carries text files.
"""
import sys
from PIL import Image, ImageDraw

SS = 4  # supersampling factor


def draw_icon(size):
    s = size * SS
    img = Image.new("RGB", (s, s), (0, 0, 0))
    d = ImageDraw.Draw(img)

    # White blob: a soft circle centred slightly above middle.
    r = s * 0.335
    cx, cy = s * 0.5, s * 0.47
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(255, 255, 255))

    # Two slanted black capsule eyes.
    eye_w, eye_h = s * 0.055, s * 0.155
    for ex, tilt in ((cx - s * 0.115, -18), (cx + s * 0.115, 18)):
        eye = Image.new("RGBA", (int(eye_w * 3), int(eye_h * 3)), (0, 0, 0, 0))
        ed = ImageDraw.Draw(eye)
        ew, eh = eye_w, eye_h
        x0 = (eye.width - ew) / 2
        y0 = (eye.height - eh) / 2
        ed.rounded_rectangle([x0, y0, x0 + ew, y0 + eh], radius=ew / 2, fill=(0, 0, 0, 255))
        eye = eye.rotate(tilt, resample=Image.BICUBIC, center=(eye.width / 2, eye.height / 2))
        img.paste(eye, (int(ex - eye.width / 2), int(cy - s * 0.045 - eye.height / 2)), eye)

    return img.resize((size, size), Image.LANCZOS)


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "web"
    for size in (512, 192, 180):
        draw_icon(size).save(f"{out}/icon-{size}.png")
        print(f"wrote {out}/icon-{size}.png")


if __name__ == "__main__":
    main()
