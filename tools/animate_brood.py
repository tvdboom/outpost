"""Bake the Hive sprite sheets from brood-atlas.png using Pillow and NumPy.

Run from the repository root with: python tools/animate_brood.py
Add --review DIRECTORY to export contact sheets for inspecting the animation cels.
"""

import argparse
from dataclasses import dataclass
from math import cos, sin, tau
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont


ART = Path("assets/art/hive")
ATLAS_COLUMNS = 4
PORTRAIT_CELL = 224
FRAMES = 12
CELL = 128
MOTIONS = ("walk", "run", "fly", "swim", "emerge", "die", "attack", "leap")
LUMA = np.array((.26, .57, .17), dtype=np.float32)
Y, X = np.mgrid[0:CELL, 0:CELL].astype(np.float32) / CELL * 1.40 - 0.20


def frame_count(motion):
    return 24 if motion == "emerge" else FRAMES


@dataclass(frozen=True)
class Rig:
    name: str
    legs: tuple[tuple[float, float], ...]  # Y at each hip and toe, front pair first.
    hips: float  # Half-width of the central shell, in atlas coordinates.
    palette: tuple[float, float, float]
    stride: float = 1.0
    jaw: float = .15
    wings: tuple[float, float, float] | None = None  # Fore and aft limits and wing root offset.
    segmented: bool = False


# The rows track Kind::HIVE. Each pair has its own phase and pivot geometry.
RIGS = (
    Rig("Wood ant", ((.45, .16), (.56, .48), (.69, .66), (.80, .93)), .13, (1.13, .86, .65), 1.10),
    Rig("Sand spider", ((.41, .07), (.54, .12), (.65, .49), (.77, .87)), .10, (.85, 1.00, 1.16), 1.25),
    Rig("Stag beetle", ((.46, .33), (.58, .54), (.73, .75)), .14, (.77, 1.07, .90), .81),
    Rig("Fire wasp", ((.39, .13), (.53, .34), (.75, .91)), .20, (1.18, .89, .54), wings=(.53, .95, .09)),
    Rig("Venom tick", ((.38, .11), (.49, .19), (.55, .30), (.72, .87)), .14, (.72, 1.08, .68), .83),
    Rig("Root grub", ((.29, .28), (.41, .40), (.52, .48), (.63, .63), (.75, .77), (.84, .86)),
        .18, (1.02, 1.04, .85), .72, jaw=.19, segmented=True),
    Rig("Spring cricket", ((.37, .13), (.53, .32), (.71, .91)), .11, (.69, 1.10, .82), 1.15),
    Rig("Red scorpion", ((.46, .35), (.53, .49), (.63, .57), (.66, .72)), .12, (1.18, .72, .57), .92),
    Rig("Rhino beetle", ((.41, .35), (.54, .52), (.72, .76)), .12, (.75, .96, 1.19), .76),
    Rig("Brood spider", ((.45, .08), (.54, .25), (.65, .48), (.82, .81)), .13, (1.03, .81, 1.09), 1.15),
    Rig("Pulse cicada", ((.35, .10), (.56, .45), (.79, .89)), .13, (.67, 1.10, 1.09), .86),
    Rig("Dive dragonfly", ((.20, .09), (.32, .28), (.48, .55)), .10, (.64, 1.02, 1.28), wings=(.13, .57, .06)),
    Rig("Slate centipede", ((.33, .10), (.42, .25), (.51, .42), (.60, .51), (.69, .63), (.78, .76), (.87, .87)),
        .12, (.71, .93, 1.21), .93, segmented=True),
    Rig("Bombardier beetle", ((.36, .12), (.46, .19), (.58, .41), (.70, .61)), .15, (.78, 1.08, .77), .86),
    Rig("Lantern moth", ((.41, .20), (.57, .52), (.82, .90)), .15, (1.14, 1.03, .71),
        wings=(.39, .86, .10)),
    Rig("Crown tarantula", ((.42, .06), (.50, .14), (.57, .28), (.71, .68)), .16, (.79, .85, 1.22), 1.12),
    Rig("Dust mite", ((.31, .22), (.45, .36), (.61, .65), (.72, .92)),
        .18, (1.13, .80, .66), 1.16, jaw=.19),
    Rig("Needle thrips", ((.31, .20), (.41, .46), (.56, .71)),
        .10, (.95, .75, 1.20), 1.27, jaw=.17),
    Rig("Moss weevil", ((.36, .20), (.50, .59), (.74, .91)),
        .16, (.82, 1.07, .67), .88, jaw=.21),
)

# Accent color, mirrored offset from the spine and height, then horizontal and vertical radii.
ACCENTS = {
    "Wood ant": ((242, 165, 64), (.05, .77), (.27, .29)),
    "Sand spider": ((216, 145, 90), (.28, .34), (.25, .39)),
    "Stag beetle": ((241, 150, 69), (.16, .21), (.25, .31)),
    "Fire wasp": ((245, 204, 127), (.29, .72), (.24, .33)),
    "Venom tick": ((192, 88, 132), (.12, .78), (.29, .27)),
    "Root grub": ((170, 61, 91), (.02, .23), (.30, .31)),
    "Spring cricket": ((208, 158, 66), (.28, .74), (.23, .36)),
    "Red scorpion": ((238, 157, 76), (.34, .27), (.24, .34)),
    "Rhino beetle": ((171, 106, 83), (.15, .78), (.28, .32)),
    "Brood spider": ((226, 156, 63), (.10, .77), (.26, .29)),
    "Pulse cicada": ((178, 91, 157), (.28, .61), (.24, .40)),
    "Dive dragonfly": ((227, 151, 59), (.02, .59), (.15, .54)),
    "Slate centipede": ((211, 135, 80), (.31, .53), (.20, .58)),
    "Bombardier beetle": ((235, 118, 59), (.09, .76), (.27, .28)),
    "Lantern moth": ((176, 75, 123), (.30, .68), (.22, .29)),
    "Crown tarantula": ((220, 91, 69), (.19, .37), (.26, .35)),
    "Dust mite": ((84, 175, 150), (.30, .57), (.25, .49)),
    "Needle thrips": ((233, 179, 78), (.00, .49), (.15, .53)),
    "Moss weevil": ((223, 120, 55), (.08, .74), (.25, .33)),
}

# Mirrored eye positions on the north-facing source tiles.
EYES = {
    "Sand spider": (.031, .505),
    "Venom tick": (.030, .404),
    "Brood spider": (.033, .399),
    "Dive dragonfly": (.048, .120),
    "Crown tarantula": (.031, .430),
    "Dust mite": (.094, .225),
    "Needle thrips": (.061, .197),
    "Moss weevil": (.055, .234),
}


def ease(t):
    t = np.clip(t, 0., 1.)
    return t * t * (3. - 2. * t)


def source_tile(atlas, row, rig):
    x, y = row % ATLAS_COLUMNS, row // ATLAS_COLUMNS
    bounds = tuple(round(v * atlas.width / ATLAS_COLUMNS) for v in (x, y, x + 1, y + 1))
    tile = atlas.crop(bounds)
    if row < 16 and row != 11:
        tile = tile.transpose(Image.Transpose.ROTATE_180)
    pixels = np.array(tile, dtype=np.float32) / 255.
    color = pixels[..., :3]
    light = color @ LUMA
    chroma = color - light[..., None]
    # Keep metallic highlights and replace some of the red in the midtones.
    pigment = np.array(rig.palette)
    cool = pigment[0] < .95
    base = (light[..., None] + chroma * (.46 if cool else .76)) * pigment

    # Follow the shell and limbs with a soft second pigment, preserving surface detail.
    rgb, center, radius = ACCENTS[rig.name]
    reach = np.abs((np.arange(tile.width) + .5) / tile.width - .5)
    height = ((np.arange(tile.height) + .5) / tile.height)[:, None]
    distance = np.hypot((reach - center[0]) / radius[0], (height - center[1]) / radius[1])
    mask = ease((1. - distance) / .64)[..., None] * .92
    tint = np.array(rgb, dtype=np.float32)
    tint /= tint @ LUMA
    light = base @ LUMA
    accent = light[..., None] * tint
    contrast = .83 + .28 * ease((light - .10) / .38)
    shaded = (base + (accent - base) * mask) * contrast[..., None]
    if rig.name in EYES:
        eye_x, eye_y = EYES[rig.name]
        dx = reach - eye_x
        distance = (dx / .013) ** 2 + ((height - eye_y + dx * .35) / .010) ** 2
        glow = .70 * np.exp(-distance) + .13 * np.exp(-distance * .15)
        shaded += glow[..., None] * np.array((1., .30, .06), dtype=np.float32)
    color[:] = np.clip(shaded, 0, 1)
    color *= pixels[..., 3:]
    return pixels


def sample(tile, x, y):
    height, width = tile.shape[:2]
    px, py = x * width - .5, y * height - .5
    left, top = np.floor(px).astype(int), np.floor(py).astype(int)
    fx, fy = (px - left)[..., None], (py - top)[..., None]
    result = np.zeros((*x.shape, 4), dtype=np.float32)
    for dx, dy, weight in ((0, 0, (1 - fx) * (1 - fy)), (1, 0, fx * (1 - fy)),
                           (0, 1, (1 - fx) * fy), (1, 1, fx * fy)):
        col, row = left + dx, top + dy
        inside = (col >= 0) & (col < width) & (row >= 0) & (row < height)
        result += tile[row.clip(0, height - 1), col.clip(0, width - 1)] * weight * inside[..., None]
    return result


def sprite(pixels, visibility=1.):
    alpha = pixels[..., 3:]
    color = np.divide(pixels[..., :3], alpha, out=np.zeros_like(pixels[..., :3]), where=alpha > .001)
    alpha = alpha * np.asarray(visibility)[..., None]
    return Image.fromarray((np.concatenate((color, alpha), axis=-1).clip(0, 1) * 255 + .5).astype("uint8"))


def legs(rig, x, y, phase, sweep, lift):
    side = np.where(x < .5, -1., 1.)
    reach = np.abs(x - .5)
    extension = ease((reach - rig.hips) / (.38 - rig.hips))
    stride, swing = np.zeros_like(x), np.zeros_like(y)
    weights = np.full_like(x, .12)
    for pair, (hip, toe) in enumerate(rig.legs):
        center = hip + (toe - hip) * extension
        band = .035 if rig.segmented else .066
        weight = np.exp(-((y - center) / band) ** 2)
        # Spiders and insects alternate contacts across the body. Grubs and
        # centipedes pass a wave from the front segment toward the tail.
        angle = phase + pair * (1.12 if rig.segmented else np.pi) + (side + 1.) * np.pi * .5
        stride += weight * np.sin(angle)
        swing += weight * np.maximum(np.cos(angle), 0.)
        weights += weight
    return x + side * lift * swing / weights * extension, y - sweep * stride / weights * extension


def wings(rig, x, y, phase, strength):
    if rig.wings is None:
        return x, y
    fore, aft, root = rig.wings
    reach = np.abs(x - .5)
    blade = ease((reach - root) / .12) * ease((y - fore) / .08) * ease((aft - y) / .08)
    return .5 + (x - .5) * (1. + strength * blade * (.53 - .47 * cos(phase))), y - .048 * blade * sin(phase)


def motion_frame(tile, rig, motion, frame):
    frames = frame_count(motion)
    cycle = frame / frames * tau
    progress = frame / (frames - 1)
    x, y = X.copy(), Y.copy()
    visible = 1.
    sweep, lift = .059, .040
    if motion == "run":
        sweep, lift = .100, .061
        y = .5 + (y - .5) * (1. - .05 * cos(cycle * 2))
        y -= .011 * sin(cycle * 2)
    elif motion == "fly":
        sweep, lift = .024, .061
        x, y = wings(rig, x, y, cycle, 1.35)
        y -= .021 * cos(cycle)
    elif motion == "swim":
        sweep, lift = .120, .055
        x -= .046 * np.sin(cycle - y * 5.2)
        y += .022 * cos(cycle * 2)
    elif motion == "emerge":
        stride = float(ease(progress))
        y -= .59 * (1. - stride)
        x -= .047 * sin(stride * tau * 1.5) * (1. - stride)
        lip = .69 + .44 * ease((progress - .52) / .48)
        lip += .014 * np.cos((X - .5) * 23.) + .009 * np.sin(X * 56.)
        visible = 1. - ease((Y - lip + .012) / .046)
        sweep, lift = .069 * (1. - stride), .063 * (1. - stride)
        cycle = progress * tau * 1.5
    elif motion == "attack":
        # Cels brace, open and snap at the combat impact, then release.
        open_jaw = np.interp(progress, (0, .34, .48, .62, 1), (0, 1, -.64, -.20, 0))
        bite = np.exp(-((y - rig.jaw) / .26) ** 2)
        spread = ease(np.abs(x - .5) / .18)
        x -= (x - .5) * bite * (spread + .25) * open_jaw * (.23 if rig.wings else .28)
        y = rig.jaw + (y - rig.jaw) * (1. - .25 * bite * open_jaw)
        x, y = wings(rig, x, y, cycle, .86)
        cycle = progress * np.pi
        sweep, lift = .015, .034
    elif motion == "leap":
        tuck = sin(progress * np.pi)
        x = .5 + (x - .5) * (1. + tuck * .42)
        y = .5 + (y - .5) * (1. - tuck * .22)
        sweep, lift = .064 * tuck, .024
        x, y = wings(rig, x, y, cycle, tuck)
    elif rig.segmented:
        x -= .022 * np.sin(cycle - y * 6.) * np.sin(np.clip(y, 0, 1) * np.pi)
    x, y = legs(rig, x, y, cycle, sweep * rig.stride, lift * rig.stride)
    return sprite(sample(tile, x, y), visible)


def death_parts(tile, rig):
    pieces = []
    pixels = sample(tile, X, Y)
    for side, (_, toe) in zip((-1., 1.), (rig.legs[0], rig.legs[-1])):
        # Take a distal leg from each side. Find the colored strip closest to
        # that leg's tip, which keeps the cut clear of the central carapace.
        reach = (X - .5) * side
        strip = np.exp(-((Y - toe) / .08) ** 2)
        coverage = pixels[..., 3] * strip * ease((reach - rig.hips - .035) / .07)
        peak = np.unravel_index(coverage.argmax(), coverage.shape)
        cx, cy = X[peak], Y[peak]
        cut = 1. - ease((np.hypot((X - cx) / .105, (Y - cy) / .14) - .70) / .30)
        cut *= ease((reach - rig.hips - .02) / .04)
        piece = sprite(pixels, cut)
        if piece.getbbox():
            pieces.append((piece.crop(piece.getbbox()), cut, cx, cy, side))
    return pieces


def blood(rig, progress):
    layer = Image.new("RGBA", (CELL, CELL))
    if progress < .26:
        return layer
    draw = ImageDraw.Draw(layer)
    spread = float(ease((progress - .26) / .66))
    hue = (48, 125, 108) if rig.palette[2] > 1. else (99, 130, 54)
    for scale, alpha in ((1.08, 92), (1., 176), (.77, 210)):
        points = []
        for i in range(32):
            angle = i * tau / 32
            radius = (.24 + spread * .76) * scale * (
                .89 + .13 * sin(angle * 5 + rig.hips * 19) + .09 * cos(angle * 9)
            )
            points.append((pixel(.51 + cos(angle) * radius * .34),
                           pixel(.54 + sin(angle) * radius * .24)))
        draw.polygon(points, fill=(*hue, alpha))
    for i in range(13):
        angle = i * 2.399 + rig.hips * 13
        radius = spread * (.24 + (i % 5) * .046)
        x, y = .51 + cos(angle) * radius, .54 + sin(angle) * radius * .75
        r = (.011 + i % 4 * .005) * min(1., spread * 4.)
        puddle(draw, x, y, r, r * .70, (*hue, 155 + (i % 3) * 21))
    return layer


def puddle(draw, x, y, rx, ry, fill):
    draw.ellipse(tuple(pixel(v) for v in (x - rx, y - ry, x + rx, y + ry)), fill=fill)


def pixel(value):
    return round((value + .20) * CELL / 1.40)


def death_frame(tile, rig, parts, frame):
    t = frame / (FRAMES - 1)
    collapse = float(ease(t / .49))
    settle = float(ease((t - .53) / .47))
    kick = sin(t * tau * 2.0) * (1. - collapse)
    angle = (.51 if rig.segmented else .88 - rig.hips * .5) * collapse + .10 * kick - .10 * settle
    x, y = X - .5 - .08 * collapse, Y - .5 + .11 * collapse
    x, y = .5 + (x * cos(angle) - y * sin(angle)) / (.98 + .08 * collapse), .5 + (x * sin(angle) + y * cos(angle)) / (1. - .30 * collapse)
    x, y = legs(rig, x, y, settle * tau - .6, .091 * (1. - settle), .14 * collapse)
    pixels = sample(tile, x, y)
    remaining = np.ones_like(X)
    scatter = float(ease((t - .28) / .69))
    for _, cut, _, _, _ in parts:
        # The detached shape is masked in undeformed source coordinates.
        cut_tile = np.repeat(cut[..., None], 4, axis=-1)
        remaining *= 1. - sample(cut_tile, (x + .2) / 1.4, (y + .2) / 1.4)[..., 3] * min(1., scatter * 4.)
    layer = blood(rig, t)
    # Leave a transparent gutter between neighboring cels.
    border = ease((np.minimum(.70 - np.abs(X - .5), .70 - np.abs(Y - .5)) * CELL / 1.40 - 1.) / 2.)
    layer.alpha_composite(sprite(pixels, remaining * border * (1. - .10 * collapse)))
    if scatter > 0.:
        for piece, _, cx, cy, side in parts:
            piece = piece.rotate(side * scatter * 137., Image.Resampling.BICUBIC, expand=True)
            center_x = cx + side * (.014 + .105 * scatter)
            center_y = cy + (.10 * scatter - .12 * sin(scatter * np.pi)) * side
            left = min(max(1, pixel(center_x) - piece.width // 2), CELL - piece.width - 1)
            top = min(max(1, pixel(center_y) - piece.height // 2), CELL - piece.height - 1)
            layer.alpha_composite(piece, (left, top))
    return layer


def review(directory, motion, sheet):
    directory.mkdir(parents=True, exist_ok=True)
    for first in (0, 8):
        for start in range(0, frame_count(motion), FRAMES):
            review_board(directory, motion, sheet, first, start)


def review_board(directory, motion, sheet, first, start):
    thumb, gutter, row_height = 77, 114, 81
    board = Image.new("RGB", (gutter + thumb * FRAMES, 28 + row_height * 8), "#252c28")
    draw = ImageDraw.Draw(board)
    font = ImageFont.load_default(size=13)
    draw.text((8, 6), motion.title(), fill="#e1eadc", font=font)
    for frame in range(FRAMES):
        draw.text((gutter + frame * thumb + 31, 6), str(start + frame + 1), fill="#a2b3a5")
    for row in range(first, first + 8):
        y = 28 + (row - first) * row_height
        draw.text((8, y + 29), RIGS[row].name, fill="#e1eadc", font=font)
        for frame in range(FRAMES):
            col = start + frame
            bounds = (col * CELL, row * CELL, (col + 1) * CELL, (row + 1) * CELL)
            tile = sheet.crop(bounds).resize((thumb, thumb), Image.Resampling.LANCZOS)
            board.paste(tile, (gutter + frame * thumb, y), tile)
    suffix = f"-part-{start // FRAMES + 1}" if frame_count(motion) > FRAMES else ""
    board.save(directory / f"{motion}-{first // 8 + 1}{suffix}.png")


def update_image(image, path, *, check, force):
    if not force and path.is_file():
        try:
            with Image.open(path) as existing:
                if existing.size == image.size and existing.convert("RGBA").tobytes() == image.tobytes():
                    return True
        except OSError:
            pass
    if check:
        print(f"Missing or out of date: {path}")
        return False
    image.save(path)
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--review", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true", help="Verify generated images without rewriting them")
    mode.add_argument("--force", action="store_true", help="Rewrite generated images even if unchanged")
    args = parser.parse_args()
    atlas = Image.open(ART / "brood-atlas.png").convert("RGBA")
    tiles = [source_tile(atlas, row, rig) for row, rig in enumerate(RIGS)]
    rows = (len(RIGS) + ATLAS_COLUMNS - 1) // ATLAS_COLUMNS
    portraits = Image.new("RGBA", (ATLAS_COLUMNS * PORTRAIT_CELL, rows * PORTRAIT_CELL))
    for row, tile in enumerate(tiles):
        # Face down in the interface.
        portrait = sprite(tile).resize((PORTRAIT_CELL, PORTRAIT_CELL), Image.Resampling.LANCZOS)
        portraits.paste(
            portrait.transpose(Image.Transpose.ROTATE_180),
            (row % ATLAS_COLUMNS * PORTRAIT_CELL, row // ATLAS_COLUMNS * PORTRAIT_CELL),
        )
    current = update_image(portraits, ART / "brood-portraits.png", check=args.check, force=args.force)
    for motion in MOTIONS:
        frames = frame_count(motion)
        sheet = Image.new("RGBA", (CELL * frames, CELL * len(RIGS)))
        for row, (tile, rig) in enumerate(zip(tiles, RIGS)):
            parts = death_parts(tile, rig) if motion == "die" else None
            for frame in range(frames):
                cel = death_frame(tile, rig, parts, frame) if parts is not None else motion_frame(tile, rig, motion, frame)
                sheet.paste(cel, (frame * CELL, row * CELL))
        matches = update_image(sheet, ART / f"brood-{motion}.png", check=args.check, force=args.force)
        current = current and matches
        if args.review:
            review(args.review, motion, sheet)
        print(f"{motion}: {len(RIGS)} sequences, {frames} cels each", flush=True)
    return 0 if current else 1


if __name__ == "__main__":
    raise SystemExit(main())
