"""Make the built-in Persian tabular glyphs the default in Win32 controls.

Usage: python make-tabular-fonts.py UPSTREAM_TTF_DIR OUTPUT_DIR
Input: Vazirmatn v33.003, Regular and SemiBold. Requires fonttools.
"""

import sys
from pathlib import Path

from fontTools.ttLib import TTFont


def convert(source: Path, output: Path, weight: str) -> None:
    font = TTFont(source / f"Vazirmatn-{weight}.ttf")
    layout = font["GSUB"].table
    indices = {
        index
        for record in layout.FeatureList.FeatureRecord
        if record.FeatureTag == "tnum"
        for index in record.Feature.LookupListIndex
    }
    substitutions = {
        original: replacement
        for index in indices
        for table in layout.LookupList.Lookup[index].SubTable
        for original, replacement in table.mapping.items()
    }
    digits = range(0x06F0, 0x06FA)
    cmap = font.getBestCmap()
    tabular = {code: substitutions[cmap[code]] for code in digits}
    assert len({font["hmtx"][glyph][0] for glyph in tabular.values()}) == 1
    for table in font["cmap"].tables:
        if table.isUnicode() and table.format in (4, 12):
            table.cmap.update(tabular)

    family = "Vazirmatn MehrAzan" + (" Semibold" if weight == "SemiBold" else "")
    names = {
        1: family,
        2: "Regular",
        3: f"MehrAzan-Vazirmatn-33.003-{weight}",
        4: family,
        6: f"VazirmatnMehrAzan-{weight}",
        16: family,
        17: "Regular",
    }
    for record in font["name"].names:
        if record.nameID in names:
            record.string = names[record.nameID]
    font.save(output / f"Vazirmatn-Tabular-{weight}.ttf", reorderTables=True)


if __name__ == "__main__":
    source_dir, output_dir = map(Path, sys.argv[1:])
    for style in ("Regular", "SemiBold"):
        convert(source_dir, output_dir, style)
