"""The letters of a loading screen: a TrueType font with those of a text alone, as the
`src` of an `@font-face`, small enough to come inside the page.

    python3 letters.py JetBrainsMono-Regular.ttf "0123456789./ MB"
"""
import base64
import struct
import sys
import zlib

font, text = open(sys.argv[1], "rb").read(), sys.argv[2]
tables = {}
for i in range(struct.unpack(">H", font[4:6])[0]):
    tag, _, at, size = struct.unpack(">4sLLL", font[12 + 16 * i : 28 + 16 * i])
    tables[tag] = font[at : at + size]

# Which glyph each letter is, by the table of Unicode's first plane.
cmap = tables[b"cmap"]
found = [struct.unpack(">HHL", cmap[4 + 8 * i : 12 + 8 * i]) for i in range(struct.unpack(">H", cmap[2:4])[0])]
sub = cmap[next(at for kind, way, at in found if (kind, way) in [(3, 1), (0, 3)]) :]
assert struct.unpack(">H", sub[:2])[0] == 4
half = struct.unpack(">H", sub[6:8])[0]
row = lambda n, code="H": struct.unpack(f">{half // 2}{code}", sub[14 + n * half + 2 * (n > 0) :][:half])


def glyph(letter):
    for i, (end, start, delta, offset) in enumerate(zip(row(0), row(1), row(2), row(3))):
        if start <= letter <= end:
            if not offset:
                return (letter + delta) & 0xFFFF
            at = 16 + 3 * half + 2 * i + offset + 2 * (letter - start)
            own = struct.unpack(">H", sub[at : at + 2])[0]
            return own and (own + delta) & 0xFFFF
    raise SystemExit(f"no {chr(letter)!r} in the font")


letters = sorted(set(map(ord, text)))
old = [0] + [glyph(letter) for letter in letters]
count = struct.unpack(">H", tables[b"maxp"][4:6])[0]
long = struct.unpack(">h", tables[b"head"][50:52])[0]
loca = struct.unpack(f">{count + 1}{'L' if long else 'H'}", tables[b"loca"])
shapes = [tables[b"glyf"][loca[g] * (1 if long else 2) : loca[g + 1] * (1 if long else 2)] for g in old]
# One made of others would name them by the numbers they had.
assert all(not shape or struct.unpack(">h", shape[:2])[0] >= 0 for shape in shapes)
wides = struct.unpack(">H", tables[b"hhea"][34:36])[0]
metric = lambda g: tables[b"hmtx"][4 * min(g, wides - 1) :][:4]

ends = [0]
for shape in shapes:
    ends.append(ends[-1] + len(shape))
new = len(old)
segments = [(letter, letter, (i + 1 - letter) & 0xFFFF) for i, letter in enumerate(letters)] + [(0xFFFF, 0xFFFF, 1)]
n = len(segments)
power = 2 ** (n.bit_length() - 1)
shorts = lambda values: struct.pack(f">{len(values)}H", *values)
body = shorts([2 * n, 2 * power, power.bit_length() - 1, 2 * (n - power)])
body += shorts([end for _, end, _ in segments]) + shorts([0]) + shorts([start for start, _, _ in segments])
body += shorts([delta for *_, delta in segments]) + shorts([0] * n)
made = {
    b"OS/2": tables[b"OS/2"],
    b"cmap": struct.pack(">HHHHL", 0, 1, 3, 1, 12) + shorts([4, len(body) + 6, 0]) + body,
    b"glyf": b"".join(shapes),
    b"head": tables[b"head"][:50] + struct.pack(">h", 1) + tables[b"head"][52:],
    b"hhea": tables[b"hhea"][:34] + struct.pack(">H", new),
    b"hmtx": b"".join(map(metric, old)),
    b"loca": struct.pack(f">{new + 1}L", *ends),
    b"maxp": tables[b"maxp"][:4] + struct.pack(">H", new) + tables[b"maxp"][6:],
    b"name": struct.pack(">HHH", 0, 0, 6),
    b"post": struct.pack(">L", 0x30000) + tables[b"post"][4:32],
}
# WOFF 1: each table packed by zlib, which every browser reads and Python writes.
padded = lambda data: data + bytes(-len(data) % 4)
total = 12 + 16 * len(made) + sum(len(padded(data)) for data in made.values())
at, rows, packed = 44 + 20 * len(made), b"", b""
for tag, data in sorted(made.items()):
    small = zlib.compress(data, 9)
    small = small if len(small) < len(data) else data
    words = struct.unpack(f">{len(padded(data)) // 4}L", padded(data))
    rows += struct.pack(">4sLLLL", tag, at, len(small), len(data), sum(words) & 0xFFFFFFFF)
    packed += padded(small)
    at += len(padded(small))
woff = struct.pack(">4sLLHHLHHLLLLL", b"wOFF", 0x10000, at, len(made), 0, total, 1, 0, 0, 0, 0, 0, 0) + rows + packed
print(f"url(data:font/woff;base64,{base64.b64encode(woff).decode()})")
