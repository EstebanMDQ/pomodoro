#!/usr/bin/env python3
"""Generate the tray icon set as PNGs.

A tomato in four states. The silhouette stays constant so the app is
recognisable at a glance; the states differ by fill and by what is knocked out
of the body, never by colour alone - these are macOS template images (black
plus alpha), and many Linux tray themes render them monochrome too.

    idle    tomato outline          nothing running
    work    solid tomato            work period running
    rest    tomato with a crescent  rest period running
    paused  tomato with pause bars  period paused

No third-party imaging library - PNGs are assembled directly.
"""

import math
import struct
import zlib
from pathlib import Path

SIZES = (32, 64)
OUT_DIR = Path(__file__).resolve().parent.parent / "src-tauri" / "icons" / "tray"

# Body geometry, as fractions of the icon size. Slightly wider than tall, and
# sitting low, to leave room for the leaves.
CX, CY = 0.50, 0.60
RX, RY = 0.395, 0.315
# Normalised radius at which the outline's inner edge sits.
OUTLINE_INNER = 0.62


def write_png(path: Path, size: int, alpha: list[list[float]]) -> None:
    raw = bytearray()
    for y in range(size):
        raw.append(0)  # filter type 0
        for x in range(size):
            a = max(0.0, min(1.0, alpha[y][x]))
            raw += bytes((0, 0, 0, int(round(a * 255))))

    def chunk(tag: bytes, data: bytes) -> bytes:
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def coverage(size: int, inside, samples: int = 4) -> list[list[float]]:
    """Supersample `inside(x, y)` so edges are anti-aliased."""
    grid = [[0.0] * size for _ in range(size)]
    step = 1.0 / samples
    offset = step / 2.0
    for py in range(size):
        for px in range(size):
            hits = 0
            for sy in range(samples):
                for sx in range(samples):
                    if inside(px + offset + sx * step, py + offset + sy * step):
                        hits += 1
            grid[py][px] = hits / (samples * samples)
    return grid


def body_radius(x: float, y: float, size: int) -> float:
    """Normalised distance from the body centre: 1.0 is exactly on the edge."""
    dx = (x - CX * size) / (RX * size)
    dy = (y - CY * size) / (RY * size)
    return math.hypot(dx, dy)


def in_leaves(x: float, y: float, size: int) -> bool:
    """The calyx: five leaves splaying from the top of the body, plus a stalk."""
    sx, sy = CX * size, (CY - RY * 0.88) * size

    # Stalk.
    if abs(x - sx) <= 0.030 * size and sy - 0.13 * size <= y <= sy:
        return True

    length, width = 0.215 * size, 0.050 * size
    for deg in (-84.0, -44.0, 0.0, 44.0, 84.0):
        a = math.radians(deg)
        # Leaf axis points up and outward from the stalk base.
        ux, uy = math.sin(a), -math.cos(a)
        # Foreshorten the near-vertical leaf so the calyx reads as a crown
        # rather than a spike.
        scale = 0.72 if deg == 0.0 else 1.0
        lx, ly = sx + ux * length * scale * 0.5, sy + uy * length * scale * 0.5
        # Project into the leaf's own frame.
        px, py = x - lx, y - ly
        along = px * ux + py * uy
        across = -px * uy + py * ux
        if (along / (length * scale * 0.5)) ** 2 + (across / width) ** 2 <= 1.0:
            return True
    return False


def in_body(x: float, y: float, size: int) -> bool:
    return body_radius(x, y, size) <= 1.0


def in_body_outline(x: float, y: float, size: int) -> bool:
    return OUTLINE_INNER <= body_radius(x, y, size) <= 1.0


def in_crescent_cut(x: float, y: float, size: int) -> bool:
    """A moon knocked out of the body - the rest state."""
    cx, cy = (CX + 0.13) * size, (CY - 0.11) * size
    return math.hypot(x - cx, y - cy) <= 0.295 * size


def in_pause_cut(x: float, y: float, size: int) -> bool:
    """Two bars knocked out of the body - the universal pause glyph."""
    if abs(y - CY * size) > 0.165 * size:
        return False
    dx = abs(x - CX * size)
    return 0.055 * size <= dx <= 0.135 * size


def idle(size: int):
    return coverage(
        size,
        lambda x, y: in_leaves(x, y, size) or in_body_outline(x, y, size),
    )


def work(size: int):
    return coverage(
        size,
        lambda x, y: in_leaves(x, y, size) or in_body(x, y, size),
    )


def rest(size: int):
    return coverage(
        size,
        lambda x, y: in_leaves(x, y, size)
        or (in_body(x, y, size) and not in_crescent_cut(x, y, size)),
    )


def paused(size: int):
    return coverage(
        size,
        lambda x, y: in_leaves(x, y, size)
        or (in_body(x, y, size) and not in_pause_cut(x, y, size)),
    )


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    for name, fn in {"idle": idle, "work": work, "rest": rest, "paused": paused}.items():
        for size in SIZES:
            suffix = "" if size == SIZES[0] else "@2x"
            path = OUT_DIR / f"{name}{suffix}.png"
            write_png(path, size, fn(size))
            print(f"wrote {path.name}")


if __name__ == "__main__":
    main()
