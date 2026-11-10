#!/usr/bin/env python3
"""Generate src/logos.rs: small two-tone distro marks in Unicode quadrants.

Each mark is drawn as geometry in a unit square, sampled at 4x4 per
quadrant subpixel and turned into quadrant block characters. A cell has one
tone (1 = main, 2 = detail), chosen by majority. Terminal cells are about
twice as tall as wide, so a cell holds 2x2 subpixels that are 0.5 x 1.0
cell-widths: the grid below is square in physical units.

The drawings are simplified, original renderings of each project's mark,
made to sit beside the fetch text. Run: python3 tools/gen-logos.py
"""
import math
import pathlib

COLS, ROWS = 20, 10
QUAD = " ▘▝▀▖▌▞▛▗▚▐▜▄▙▟█"


def ring(x, y, cx, cy, r_out, r_in):
    d = math.hypot(x - cx, y - cy)
    return r_in <= d <= r_out


def angle(x, y, cx=0.0, cy=0.0):
    # Screen coordinates (y down); 0 = right, counter-clockwise positive.
    return math.degrees(math.atan2(-(y - cy), x - cx)) % 360


def near_angle(a, target, half):
    d = abs((a - target + 180) % 360 - 180)
    return d <= half


def debian(x, y):
    # A swirl: a thick spiral stroke that thins towards both ends, open at
    # the lower left like the Debian mark.
    cx, cy = 0.08, -0.02
    best = None
    steps = 400
    t0, t1 = 0.0, 1.0
    for i in range(steps + 1):
        t = t0 + (t1 - t0) * i / steps
        theta = math.radians(200 - 470 * t)  # clockwise from lower left
        r = 0.30 + 0.62 * t
        px = cx + r * math.cos(theta)
        py = cy - r * math.sin(theta)
        width = 0.10 + 0.14 * math.sin(math.pi * min(1.0, t * 1.1))
        d = math.hypot(x - px, y - py) - width
        if best is None or d < best:
            best = d
    return 1 if best <= 0 else 0


def arch(x, y):
    # The Arch triangle with its rounded inner arch.
    if y < -0.98 or y > 0.98:
        return 0
    half = (y + 0.98) / 1.96 * 0.98
    if abs(x) > half:
        return 0
    # Rounded cut-out between the legs.
    if ((x / 0.42) ** 2 + ((y - 1.0) / 0.62) ** 2) <= 1.0:
        return 0
    return 1


def void(x, y):
    # A ring broken along the diagonal, with an inner disc cut by a slash.
    on_ring = ring(x, y, 0, 0, 0.98, 0.66)
    a = angle(x, y)
    if on_ring and not (near_angle(a, 45, 16) or near_angle(a, 225, 16)):
        return 1
    if math.hypot(x, y) <= 0.48:
        # Slash from lower left to upper right.
        if abs(x + y) <= 0.16:
            return 0
        return 2
    return 0


def ubuntu(x, y):
    # Circle of friends: a broken ring and three heads.
    heads = (90, 210, 330)
    for a0 in heads:
        hx = 0.78 * math.cos(math.radians(a0))
        hy = -0.78 * math.sin(math.radians(a0))
        if math.hypot(x - hx, y - hy) <= 0.21:
            return 1
    if ring(x, y, 0, 0, 0.62, 0.34):
        a = angle(x, y)
        if any(near_angle(a, a0, 13) for a0 in heads):
            return 0
        return 1
    return 0


def fedora(x, y):
    # A disc with the "f" cut out.
    if math.hypot(x, y) > 0.96:
        return 0
    stem = abs(x + 0.04) <= 0.17 and -0.30 <= y <= 0.98
    bar = abs(y - 0.02) <= 0.15 and -0.46 <= x <= 0.34
    hook = ring(x, y, 0.30, -0.30, 0.51, 0.17) and y <= -0.30 and x >= -0.04
    if stem or bar or hook:
        return 0
    return 1


def nirux(x, y):
    # Naudiz (ᚾ), the N rune: a stave with a falling crossbar, and a ring.
    stave = abs(x) <= 0.13 and -0.86 <= y <= 0.86
    # Crossbar from upper left to lower right through the centre.
    bar = abs((y + 0.06) - 0.55 * x) <= 0.12 and abs(x) <= 0.52
    if stave or bar:
        return 1
    if ring(x, y, 0, 0, 0.98, 0.86):
        return 2
    return 0


def render(shape, cols=COLS, rows=ROWS):
    sub_w, sub_h = cols * 2, rows * 2
    ss = 4
    grid = [[0] * sub_w for _ in range(sub_h)]
    for sy in range(sub_h):
        for sx in range(sub_w):
            counts = {0: 0, 1: 0, 2: 0}
            for iy in range(ss):
                for ix in range(ss):
                    x = ((sx + (ix + 0.5) / ss) / sub_w) * 2 - 1
                    y = ((sy + (iy + 0.5) / ss) / sub_h) * 2 - 1
                    counts[shape(x, y)] += 1
            filled = counts[1] + counts[2]
            if filled * 2 >= ss * ss:
                grid[sy][sx] = 1 if counts[1] >= counts[2] else 2
    lines, tones = [], []
    for row in range(rows):
        line, tone = "", ""
        for col in range(cols):
            cells = [
                grid[row * 2][col * 2],
                grid[row * 2][col * 2 + 1],
                grid[row * 2 + 1][col * 2],
                grid[row * 2 + 1][col * 2 + 1],
            ]
            mask = sum(1 << i for i, v in enumerate(cells) if v)
            line += QUAD[mask]
            ones = sum(1 for v in cells if v == 1)
            twos = sum(1 for v in cells if v == 2)
            tone += " " if mask == 0 else ("1" if ones >= twos else "2")
        lines.append(line.rstrip())
        tones.append(tone[: len(line.rstrip())])
    # Drop empty rows at the top and bottom.
    while lines and not lines[0].strip():
        lines.pop(0)
        tones.pop(0)
    while lines and not lines[-1].strip():
        lines.pop()
        tones.pop()
    # Remove a common left margin.
    margin = min(len(l) - len(l.lstrip()) for l in lines if l.strip())
    lines = [l[margin:] for l in lines]
    tones = [t[margin:] for t in tones]
    return lines, tones


# Tux for distributions without a mark of their own (the well-known
# public-domain ASCII penguin).
TUX = [
    "    .--.",
    "   |o_o |",
    "   |:_/ |",
    "  //   \\ \\",
    " (|     | )",
    "/'\\_   _/`\\",
    "\\___)=(___/",
]
TUX_TONES = [
    "    1111",
    "   12221",
    "   12221",
    "  11   11",
    " 11     11",
    "1111   1111",
    "22222222222",
]

# Distribution colours for `logo_colors = "distro"`: main and detail tone.
MARKS = [
    ("debian", debian, (0xD7, 0x0A, 0x53), (0xD7, 0x0A, 0x53)),
    ("arch", arch, (0x17, 0x93, 0xD1), (0x10, 0x6F, 0xA0)),
    ("void", void, (0x47, 0x80, 0x61), (0xAB, 0xC2, 0xAB)),
    ("ubuntu", ubuntu, (0xE9, 0x54, 0x20), (0xE9, 0x54, 0x20)),
    ("fedora", fedora, (0x51, 0xA2, 0xDA), (0xFF, 0xFF, 0xFF)),
    ("nirux", nirux, None, None),
]


def rust_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def emit():
    out = [
        "//! Generated by tools/gen-logos.py; do not edit by hand.",
        "//! Small two-tone marks: `lines` are the glyphs, `tones` mark each",
        "//! cell as main (1) or detail (2).",
        "",
        "/// An RGB colour.",
        "pub type Rgb = (u8, u8, u8);",
        "",
        "pub struct Mark {",
        "    pub id: &'static str,",
        "    pub lines: &'static [&'static str],",
        "    pub tones: &'static [&'static str],",
        "    /// The distribution's own colours (main, detail), when it has them.",
        "    pub colours: Option<(Rgb, Rgb)>,",
        "}",
        "",
        "pub const MARKS: &[Mark] = &[",
    ]
    previews = []
    entries = [(n, *render(f), c1, c2) for n, f, c1, c2 in MARKS]
    entries.append(("linux", TUX, TUX_TONES, (0xE5, 0xE5, 0xE5), (0xE0, 0xB0, 0x30)))
    for name, lines, tones, c1, c2 in entries:
        out.append("    Mark {")
        out.append(f"        id: {rust_str(name)},")
        out.append("        lines: &[")
        out += [f"            {rust_str(l)}," for l in lines]
        out.append("        ],")
        out.append("        tones: &[")
        out += [f"            {rust_str(t)}," for t in tones]
        out.append("        ],")
        if c1:
            out.append(
                f"        colours: Some((({c1[0]:#04x}, {c1[1]:#04x}, {c1[2]:#04x}), "
                f"({c2[0]:#04x}, {c2[1]:#04x}, {c2[2]:#04x}))),"
            )
        else:
            out.append("        colours: None,")
        out.append("    },")
        previews.append((name, lines))
    out.append("];")
    root = pathlib.Path(__file__).resolve().parent.parent
    (root / "src" / "logos.rs").write_text("\n".join(out) + "\n")
    for name, lines in previews:
        print(f"== {name}")
        print("\n".join(lines))


if __name__ == "__main__":
    emit()
