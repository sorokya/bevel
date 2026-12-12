#!/usr/bin/env python3
"""Writes assets/icons/icons16.bmp: bevel's own 16×16 icons (original pixel art) as one
4-bit BMP strip in the 16 VGA colors, with fuchsia as the transparent color.

    python3 tools/icons/make_icons.py
"""
import os
import struct

# The 16 VGA colors, as Windows' 4-bit palette orders them.
PALETTE = {
    "K": (0, 0, 0), "m": (128, 0, 0), "g": (0, 128, 0), "o": (128, 128, 0),
    "n": (0, 0, 128), "p": (128, 0, 128), "t": (0, 128, 128), "s": (192, 192, 192),
    "G": (128, 128, 128), "r": (255, 0, 0), "l": (0, 255, 0), "y": (255, 255, 0),
    "b": (0, 0, 255), ".": (255, 0, 255), "c": (0, 255, 255), "W": (255, 255, 255),
}
KEYS = list(PALETTE)

FOLDER = [
    "................",
    "................",
    "..KKKKK.........",
    ".KWyWyWK........",
    "KWyWyWyWKKKKKKK.",
    "KWWWWWWWWWWWWWyK",
    "KWyyyyyyyyyyyyoK",
    "KWyyyyyyyyyyyyoK",
    "KWyyyyyyyyyyyyoK",
    "KWyyyyyyyyyyyyoK",
    "KWyyyyyyyyyyyyoK",
    "KWyyyyyyyyyyyyoK",
    "KWyyyyyyyyyyyyoK",
    "KoooooooooooooooK"[:16],
    "KKKKKKKKKKKKKKKK",
    "................",
]

FOLDER_OPEN = [
    "................",
    "................",
    "..KKKKK.........",
    ".KWyWyWK........",
    "KWyWyWyWKKKKKK..",
    "KWyyyyyyyyyyyoK.",
    "KWyyyyyyyyyyyoK.",
    "KWyyKKKKKKKKKKKK",
    "KWyKWWWWWWWWWWK.",
    "KWKWyyyyyyyyyoK.",
    "KKWyyyyyyyyyoK..",
    "KWyyyyyyyyyoK...",
    "KWyyyyyyyyoK....",
    "KKKKKKKKKKK.....",
    "................",
    "................",
]

DOCUMENT = [
    "................",
    "..KKKKKKKK......",
    "..KWWWWWWKK.....",
    "..KWWWWWWKWK....",
    "..KWWWWWWKKKK...",
    "..KWWWWWWWWWK...",
    "..KWGGGGGGGWK...",
    "..KWWWWWWWWWK...",
    "..KWGGGGGGGWK...",
    "..KWWWWWWWWWK...",
    "..KWGGGGGGGWK...",
    "..KWWWWWWWWWK...",
    "..KWGGGGWWWWK...",
    "..KWWWWWWWWWK...",
    "..KKKKKKKKKKK...",
    "................",
]

APPLICATION = [
    "................",
    "................",
    "KKKKKKKKKKKKKKK.",
    "KnnnnnnnnnnnnnKG",
    "KnWWWWnnnnnnnnKG",
    "KnnnnnnnnnnnnnKG",
    "KKKKKKKKKKKKKKKG",
    "KWWWWWWWWWWWWWKG",
    "KWWWWWWWWWWWWWKG",
    "KWWWWWWWWWWWWWKG",
    "KWWWWWWWWWWWWWKG",
    "KWWWWWWWWWWWWWKG",
    "KWWWWWWWWWWWWWKG",
    "KKKKKKKKKKKKKKKG",
    ".GGGGGGGGGGGGGGG",
    "................",
]

DRIVE = [
    "................",
    "................",
    "................",
    "................",
    "................",
    "KKKKKKKKKKKKKKKK",
    "KWWWWWWWWWWWWWsK",
    "KWssssssssssssGK",
    "KWssssssssssssGK",
    "KWsssssssssslsGK",
    "KWssssssssssssGK",
    "KsGGGGGGGGGGGGGK",
    "KKKKKKKKKKKKKKKK",
    "................",
    "................",
    "................",
]

COMPUTER = [
    "................",
    "..KKKKKKKKKKKK..",
    "..KWWWWWWWWWsK..",
    "..KWKKKKKKKKsK..",
    "..KWKttttttWsK..",
    "..KWKttttttWsK..",
    "..KWKttttttWsK..",
    "..KWKWWWWWWWsK..",
    "..KWssssssssGK..",
    "..KKKKKKKKKKKK..",
    "......KsGK......",
    "..KKKKKKKKKKKK..",
    "..KWWWWWWWWWsK..",
    "..KsGGGGGGGlGK..",
    "..KKKKKKKKKKKK..",
    "................",
]

UP_ARROW = [
    "...K...",
    "..KKK..",
    ".KKKKK.",
    "KKKKKKK",
    "..KKK..",
    "..KKK..",
    "..KKK..",
]

BACK = [
    "................",
    "................",
    "................",
    "......K.........",
    ".....KK.........",
    "....KlK.........",
    "...KllKKKKKKKK..",
    "..KlllllllllllK.",
    ".KllllllllllllK.",
    "..KgllllllllllK.",
    "...KglKKKKKKKK..",
    "....KgK.........",
    ".....KK.........",
    "......K.........",
    "................",
    "................",
]

CUT = [
    "................",
    "....K.....K.....",
    "....K.....K.....",
    "....KK...KK.....",
    ".....K...K......",
    ".....KK.KK......",
    "......KKK.......",
    ".......K........",
    "......nKn.......",
    "....nnn.nnn.....",
    "...n..n.n..n....",
    "...n..n.n..n....",
    "...n..n.n..n....",
    "....nn...nn.....",
    "................",
    "................",
]

COPY = [
    "................",
    "KKKKKKK.........",
    "KWWWWWKK........",
    "KWGGGWKWK.......",
    "KWWWWWKKKK......",
    "KWGGKKKKKKK.....",
    "KWWWKWWWWWKK....",
    "KWGGKWGGGWKWK...",
    "KWWWKWWWWWKKKK..",
    "KWGGKWGGGGGGWK..",
    "KWWWKWWWWWWWWK..",
    "KKKKKWGGGGGGWK..",
    "....KWWWWWWWWK..",
    "....KWGGGGGGWK..",
    "....KWWWWWWWWK..",
    "....KKKKKKKKKK..",
]

PASTE = [
    "................",
    ".....KKKK.......",
    "..KKKKssKKKK....",
    ".KooKssssKooK...",
    ".KoooKKKKoooK...",
    ".KooooooooooK...",
    ".KooooooKKKKKKK.",
    ".KooooooKWWWWWK.",
    ".KooooooKWGGGWK.",
    ".KooooooKWWWWWK.",
    ".KooooooKWGGGWK.",
    ".KooooooKWWWWWK.",
    ".KooooooKWGGWWK.",
    ".KKKKKKKKWWWWWK.",
    "........KKKKKKK.",
    "................",
]

DELETE = [
    "................",
    "................",
    "..rr.......rr...",
    "..rrr.....rrr...",
    "...rrr...rrr....",
    "....rrr.rrr.....",
    ".....rrrrr......",
    "......rrr.......",
    ".....rrrrr......",
    "....rrr.rrr.....",
    "...rrr...rrr....",
    "..rrr.....rrr...",
    "..rr.......rr...",
    "................",
    "................",
    "................",
]

PROPERTIES = [
    "................",
    "..KKKKKKKKKKKK..",
    "..KnnnnnnnnnnK..",
    "..KKKKKKKKKKKK..",
    "..KWWWWWWWWWsK..",
    "..KWKKWGGGGWsK..",
    "..KWKKWWWWWWsK..",
    "..KWWWWWWWWWsK..",
    "..KWKKWGGGGWsK..",
    "..KWKKWWWWWWsK..",
    "..KWWWWWWWWWsK..",
    "..KWKKWGGGGWsK..",
    "..KWKKWWWWWWsK..",
    "..KsssssssssGK..",
    "..KKKKKKKKKKKK..",
    "................",
]

VIEWS = [
    "................",
    "................",
    "..nn.KKKKKKKK...",
    "..nn............",
    "................",
    "..nn.KKKKKKKK...",
    "..nn............",
    "................",
    "..nn.KKKKKKKK...",
    "..nn............",
    "................",
    "..nn.KKKKKKKK...",
    "..nn............",
    "................",
    "................",
    "................",
]

PICTURE = [
    "................",
    "..KKKKKKKK......",
    "..KWWWWWWKK.....",
    "..KWWWWWWKWK....",
    "..KWWWWWWKKKK...",
    "..KWcccccccWK...",
    "..KWccyccccWK...",
    "..KWcccccccWK...",
    "..KWccgcccgWK...",
    "..KWcgggcggWK...",
    "..KWgggggggWK...",
    "..KWWWWWWWWWK...",
    "..KWGGGGGGGWK...",
    "..KWWWWWWWWWK...",
    "..KKKKKKKKKKK...",
    "................",
]


def overlay(base, top, x, y):
    rows = [list(r) for r in base]
    for dy, row in enumerate(top):
        for dx, c in enumerate(row):
            if c != ".":
                rows[y + dy][x + dx] = c
    return ["".join(r) for r in rows]


UP = overlay(FOLDER, UP_ARROW, 5, 6)
FORWARD = [row[::-1] for row in BACK]

# The order is the API: `bevel::icons` names these indices.
ICONS = [
    FOLDER, FOLDER_OPEN, DOCUMENT, APPLICATION, DRIVE, COMPUTER, UP, BACK, FORWARD, CUT,
    COPY, PASTE, DELETE, PROPERTIES, VIEWS, PICTURE,
]


def main():
    for i, icon in enumerate(ICONS):
        assert len(icon) == 16 and all(len(r) == 16 for r in icon), f"icon {i} is not 16×16"
    width, height = 16 * len(ICONS), 16
    stride = (width * 4 + 31) // 32 * 4
    pixels = bytearray()
    for y in reversed(range(height)):
        row = bytearray()
        for x in range(0, width, 2):
            a = KEYS.index(ICONS[x // 16][y][x % 16])
            b = KEYS.index(ICONS[(x + 1) // 16][y][(x + 1) % 16])
            row.append(a << 4 | b)
        pixels += row + bytes(stride - len(row))
    palette = b"".join(bytes((b, g, r, 0)) for r, g, b in PALETTE.values())
    offset = 14 + 40 + len(palette)
    header = struct.pack("<2sIHHI", b"BM", offset + len(pixels), 0, 0, offset)
    info = struct.pack("<IiiHHIIiiII", 40, width, height, 1, 4, 0, len(pixels), 2835, 2835, 16, 0)
    out = os.path.join(os.path.dirname(__file__), "..", "..", "assets", "icons", "icons16.bmp")
    with open(out, "wb") as f:
        f.write(header + info + palette + pixels)
    print(f"wrote {os.path.normpath(out)}: {len(ICONS)} icons")


if __name__ == "__main__":
    main()
