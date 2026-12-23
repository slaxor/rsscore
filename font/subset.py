"""Makes lib/assets/stich-music.otf: the glyphs rsscore draws, taken from
Bravura (SIL Open Font License 1.1). Bravura is a Reserved Font Name, so
the subset is renamed.

usage: python3 font/subset.py Bravura.otf lib/assets/stich-music.otf
"""

import sys

from fontTools import subset
from fontTools.ttLib import TTFont

GLYPHS = [
    0xE000,  # brace
    0xE002,  # bracket
    0xE050, 0xE062, 0xE05C,  # G, F and C clefs
    *range(0xE080, 0xE08C),  # time signature digits, common and cut time
    0xE0A0, 0xE0A2, 0xE0A3, 0xE0A4,  # noteheads: breve, whole, half, black
    0xE1E7,  # augmentation dot
    *range(0xE240, 0xE246),  # flags: 8th to 32nd, up and down
    *range(0xE260, 0xE265),  # flat, natural, sharp, double sharp, double flat
    *range(0xE4E2, 0xE4E9),  # rests: breve to 32nd
]

FAMILY = "Stich Music"


def main(source, target):
    font = TTFont(source)
    options = subset.Options()
    options.layout_features = []
    options.hinting = False
    options.desubroutinize = True
    options.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=GLYPHS)
    subsetter.subset(font)
    names = font["name"]
    for record in names.names:
        if record.nameID in (1, 4, 16):
            record.string = FAMILY
        elif record.nameID in (3, 6):
            record.string = FAMILY.replace(" ", "")
    font["CFF "].cff.fontNames = [FAMILY.replace(" ", "")]
    font.save(target)


if __name__ == "__main__":
    main(*sys.argv[1:3])
