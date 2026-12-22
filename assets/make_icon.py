# Draws the app icon (purple tile with sound bars, like the sidebar logo): assets/icon.png + assets/icon.ico.
import sys
from PIL import Image, ImageDraw
S = 1024
img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
# vertical gradient tile
grad = Image.new("RGBA", (S, S))
top, bot = (150, 120, 255), (98, 64, 230)
for y in range(S):
    t = y / (S - 1)
    grad.paste(tuple(int(a + (b - a) * t) for a, b in zip(top, bot)) + (255,), (0, y, S, y + 1))
mask = Image.new("L", (S, S), 0)
ImageDraw.Draw(mask).rounded_rectangle((40, 40, S - 40, S - 40), radius=230, fill=255)
img.paste(grad, (0, 0), mask)
d = ImageDraw.Draw(img)
w = 84
for x, h in [(-2, 170), (-1, 400), (0, 620), (1, 400), (2, 170)]:
    cx = S / 2 + x * 165
    d.rounded_rectangle((cx - w / 2, S / 2 - h / 2, cx + w / 2, S / 2 + h / 2), radius=w / 2, fill=(255, 255, 255, 255))
out = sys.argv[1] if len(sys.argv) > 1 else "assets"
img.resize((256, 256), Image.LANCZOS).save(f"{out}/icon.png")
img.save(f"{out}/icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
