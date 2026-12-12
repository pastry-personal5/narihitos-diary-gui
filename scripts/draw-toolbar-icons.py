#!/usr/bin/env python3
"""Draw the original app PNG masks with the Python standard library.

24-unit geometry is rasterized at 4x with antialiased, round-ended strokes.
These app-owned drawings contain no font glyphs or third-party icon artwork.
"""
import math
from pathlib import Path
import struct
import zlib

ROOT = Path(__file__).resolve().parents[1] / "src/assets/toolbar"
SIZE = 96


def path(*points):
    return list(zip(points, points[1:]))


def arc(x, y, radius, start, end):
    return path(*[
        (x + radius * math.cos(math.radians(a)),
         y + radius * math.sin(math.radians(a)))
        for a in range(start, end + 1, 5)
    ])


def star(x, y, radius):
    short = radius * 0.3
    return path((x, y-radius), (x+short, y-short), (x+radius, y),
                (x+short, y+short), (x, y+radius), (x-short, y+short),
                (x-radius, y), (x-short, y-short), (x, y-radius))


ICONS = {
    "illustrated-upload": path((3, 5), (17, 5), (17, 21), (3, 21), (3, 5))
        + path((5, 17), (8, 12), (11, 15), (14, 10), (17, 17))
        + path((20, 13), (20, 2)) + path((17, 5), (20, 2), (23, 5)),
    "illustrated-create": path((3, 4), (18, 4), (18, 21), (3, 21), (3, 4))
        + path((5, 17), (9, 12), (12, 15), (15, 11), (18, 17))
        + star(20, 5, 3),
    "create-empty": path((13, 3), (5, 3), (5, 21), (15, 21))
        + path((13, 3), (18, 8), (13, 8), (13, 3))
        + path((19, 13), (19, 21)) + path((15, 17), (23, 17)),
    "export-icloud": arc(8, 13, 4, 90, 270) + arc(13, 9, 5, 185, 355)
        + arc(18, 13, 4, 270, 450) + path((8, 17), (9, 17))
        + path((15, 17), (18, 17)) + path((12, 22), (12, 12))
        + path((9, 15), (12, 12), (15, 15)),
    "export-notion": path((4, 3), (17, 3), (20, 6), (20, 21), (4, 21), (4, 3))
        + path((8, 17), (8, 8), (16, 17), (16, 8))
        + path((7, 8), (9, 8)) + path((15, 8), (17, 8)),
    "command-palette": path((4, 5), (20, 5), (20, 19), (4, 19), (4, 5))
        + path((8, 9), (11, 12), (8, 15)) + path((13, 15), (16, 15)),
    "trash-recovery": path((4, 7), (16, 7)) + path((8, 4), (12, 4))
        + path((5, 7), (6, 20), (12, 20)) + path((15, 7), (14.7, 11))
        + path((9, 10), (9, 16)) + arc(17, 17, 4, 0, 285)
        + path((18, 11), (18, 14), (21, 14)),
    "activities": path((3, 4), (3, 20), (21, 20))
        + path((6, 13), (9, 13), (11, 7), (15, 17), (17, 11), (21, 11))
        + star(19, 4, 2),
    "save": path((4, 3), (17, 3), (21, 7), (21, 21), (3, 21), (3, 3), (4, 3))
        + path((7, 3), (7, 9), (16, 9), (16, 3))
        + path((7, 21), (7, 14), (17, 14), (17, 21)),
    "generate": star(10, 14, 7) + star(19, 5, 3) + star(20, 19, 2),
    "paragraph-review": path((3, 5), (16, 5))
        + path((3, 10), (9, 10)) + path((3, 15), (7, 15))
        + path((3, 20), (10, 20)) + arc(15.5, 13.5, 4.5, 0, 360)
        + path((18.7, 16.7), (22, 20)),
}

NAVIGATION_ICONS = {
    "previous-month": path((15, 5), (8, 12), (15, 19)),
    "next-month": path((9, 5), (16, 12), (9, 19)),
}

CONTROL_ICONS = {
    "close": path((6, 6), (18, 18)) + path((18, 6), (6, 18)),
    "chat-send": path((12, 19), (12, 5)) + path((6, 11), (12, 5), (18, 11)),
    "chat-context": path((13, 3), (5, 3), (5, 21), (19, 21), (19, 9), (13, 3))
        + path((13, 3), (13, 9), (19, 9))
        + path((8, 13), (15, 13)) + path((8, 17), (13, 17)),
    "jump-to-latest": path((12, 3), (12, 16))
        + path((7, 11), (12, 16), (17, 11))
        + path((5, 20), (19, 20)),
    "draft": path((12, 3), (4, 3), (4, 21), (14, 21))
        + path((10, 17), (11, 12), (19, 4), (22, 7), (14, 15), (10, 17))
        + path((17, 6), (20, 9)),
    "entry": path((13, 3), (4, 3), (4, 21), (20, 21), (20, 10))
        + path((8, 8), (11, 8)) + path((8, 13), (11, 13))
        + path((8, 17), (16, 17))
        + path((14, 7), (17, 10), (22, 4)),
}


def distance(x, y, a, b):
    dx, dy = b[0]-a[0], b[1]-a[1]
    t = max(0, min(1, ((x-a[0])*dx + (y-a[1])*dy) / (dx*dx+dy*dy)))
    return math.hypot(x-a[0]-t*dx, y-a[1]-t*dy)


def chunk(kind, data):
    return struct.pack('!I', len(data)) + kind + data + struct.pack('!I', zlib.crc32(kind+data))


def draw(segments):
    rows = bytearray()
    for row in range(SIZE):
        rows.append(0)
        for col in range(SIZE):
            d = min(distance((col+.5)/4, (row+.5)/4, a, b) for a, b in segments)
            alpha = round(255 * max(0, min(1, (.8-d)*4+.5)))
            rows.extend((255, 255, 255, alpha))
    return (b'\x89PNG\r\n\x1a\n'
            + chunk(b'IHDR', struct.pack('!2I5B', SIZE, SIZE, 8, 6, 0, 0, 0))
            + chunk(b'IDAT', zlib.compress(rows, 9)) + chunk(b'IEND', b''))


if __name__ == '__main__':
    ROOT.mkdir(parents=True, exist_ok=True)
    for name, segments in ICONS.items():
        (ROOT / f'{name}.png').write_bytes(draw(segments))
    navigation = ROOT.parent / 'navigation'
    navigation.mkdir(parents=True, exist_ok=True)
    for name, segments in NAVIGATION_ICONS.items():
        (navigation / f'{name}.png').write_bytes(draw(segments))
    controls = ROOT.parent / 'controls'
    controls.mkdir(parents=True, exist_ok=True)
    for name, segments in CONTROL_ICONS.items():
        (controls / f'{name}.png').write_bytes(draw(segments))
