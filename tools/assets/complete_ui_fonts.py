"""Add missing Chinese UI characters to the upstream sample fonts.

Run after build_fonts.py with fontTools and a static Noto Sans SC Medium TTF.
Keep the SIL OFL notices alongside the results.
"""
import re
import sys
from pathlib import Path

from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont


ROOT = Path(__file__).resolve().parents[2]


def complete(path, donor, needed):
    font = TTFont(path, recalcTimestamp=False)
    missing = sorted(needed - font.getBestCmap().keys())
    if not missing:
        return
    source = donor.getBestCmap()
    glyphs = donor.getGlyphSet()
    em = font["head"].unitsPerEm
    scale = em / donor["head"].unitsPerEm
    # Centre a CJK cell on the pixel font's grid, including its right gap.
    transform = (scale, 0, 0, scale, -50, round(em * 0.1))
    for code in missing:
        key = f"ui{code:04X}"
        pen = TTGlyphPen(None)
        glyphs[source[code]].draw(TransformPen(pen, transform))
        font["glyf"][key] = pen.glyph()
        font["glyf"][key].recalcBounds(font["glyf"])
        font["hmtx"][key] = (em, font["glyf"][key].xMin)
        for table in font["cmap"].tables:
            if table.isUnicode():
                table.cmap[code] = key
    names = font["name"]
    family = path.stem + " ER SC"
    ps = family.replace(" ", "") + "-Regular"
    copyright = names.getDebugName(0)
    if "Noto Sans SC" not in copyright:
        copyright += ". Noto Sans SC: " + donor["name"].getDebugName(0)
    for index, value in {
        0: copyright, 1: family, 3: ps + ";Yingjie Tactics", 4: family + " Regular", 6: ps,
        10: "Galmuri ER with Chinese UI glyphs from Noto Sans SC Medium.",
    }.items():
        names.removeNames(nameID=index)
        names.setName(value, index, 3, 1, 0x409)
        if value.isascii():
            names.setName(value, index, 1, 0, 0)
    font.save(path)
    print(f"{path.name}: added {len(missing)} glyphs")


if __name__ == "__main__":
    donor = TTFont(sys.argv[1])
    codes = {ord(ch) for file in (ROOT / "crates").rglob("*.rs")
             for ch in re.findall(r"[\u3400-\u9fff]", file.read_text(encoding="utf-8"))}
    for filename in ("Galmuri11.ttf", "Galmuri9.ttf"):
        complete(ROOT / "data/base/fonts" / filename, donor, codes)
