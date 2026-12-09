"""One-shot helper: rasterize launcher icons from the master art."""

from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent
SRC_CANDIDATES = [
    Path(
        r"C:\Users\lukas\.grok\agent-host-daemon\projects\D-repos-runemate\assets\runemate-icon.jpg"
    ),
    ROOT / "icon-master.png",
]


def main() -> None:
    src = next((p for p in SRC_CANDIDATES if p.is_file()), None)
    if src is None:
        raise SystemExit("missing icon source (assets/runemate-icon.jpg or icon-master.png)")
    img = Image.open(src).convert("RGBA")
    master = ROOT / "icon-master.png"
    img.resize((1024, 1024), Image.Resampling.LANCZOS).save(master, "PNG")

    densities = {
        "mipmap-mdpi": 48,
        "mipmap-hdpi": 72,
        "mipmap-xhdpi": 96,
        "mipmap-xxhdpi": 144,
        "mipmap-xxxhdpi": 192,
    }
    fg_sizes = {
        "drawable-mdpi": 108,
        "drawable-hdpi": 162,
        "drawable-xhdpi": 216,
        "drawable-xxhdpi": 324,
        "drawable-xxxhdpi": 432,
    }

    def round_mask(size: int) -> Image.Image:
        mask = Image.new("L", (size, size), 0)
        draw = ImageDraw.Draw(mask)
        draw.ellipse((0, 0, size - 1, size - 1), fill=255)
        return mask

    for folder, size in densities.items():
        out_dir = ROOT / "res" / folder
        out_dir.mkdir(parents=True, exist_ok=True)
        icon = img.resize((size, size), Image.Resampling.LANCZOS)
        icon.save(out_dir / "ic_launcher.png", "PNG")
        rounded = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        rounded.paste(icon, (0, 0))
        rounded.putalpha(round_mask(size))
        rounded.save(out_dir / "ic_launcher_round.png", "PNG")

    for folder, size in fg_sizes.items():
        out_dir = ROOT / "res" / folder
        out_dir.mkdir(parents=True, exist_ok=True)
        canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        content = int(size * 0.72)
        mark = img.resize((content, content), Image.Resampling.LANCZOS)
        pixels = mark.load()
        for y in range(content):
            for x in range(content):
                r, g, b, _a = pixels[x, y]
                if r < 40 and g < 40 and b < 45:
                    pixels[x, y] = (r, g, b, 0)
        off = (size - content) // 2
        canvas.paste(mark, (off, off), mark)
        canvas.save(out_dir / "ic_launcher_foreground.png", "PNG")

    values = ROOT / "res" / "values"
    values.mkdir(parents=True, exist_ok=True)
    (values / "colors.xml").write_text(
        """<?xml version="1.0" encoding="utf-8"?>
<resources>
    <color name="ic_launcher_background">#12141A</color>
</resources>
""",
        encoding="utf-8",
    )

    anydpi = ROOT / "res" / "mipmap-anydpi-v26"
    anydpi.mkdir(parents=True, exist_ok=True)
    adaptive = """<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_launcher_background" />
    <foreground android:drawable="@drawable/ic_launcher_foreground" />
</adaptive-icon>
"""
    (anydpi / "ic_launcher.xml").write_text(adaptive, encoding="utf-8")
    (anydpi / "ic_launcher_round.xml").write_text(adaptive, encoding="utf-8")
    print(f"wrote icon resources under {ROOT / 'res'}")


if __name__ == "__main__":
    main()
