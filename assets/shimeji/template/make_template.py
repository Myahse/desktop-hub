"""Builds Momo's drawing template: every pose a Shimeji mascot needs, with guide lines
and a faint pose sketch (from the 3D renders) to draw over.

  python -I make_template.py

Writes, next to this script:
  momo_template.png      the whole sheet, to print or look at
  guides/shimeN.png      one 256×256 guide per frame, to draw over (double size)
"""
import os
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageOps

HERE = os.path.dirname(os.path.abspath(__file__))
RENDERS = os.path.join(HERE, '..', 'momo', 'img')
GUIDES = os.path.join(HERE, 'guides')
os.makedirs(GUIDES, exist_ok=True)

S = 2  # guides are drawn at double size: 256 px for a 128 px frame
CELL = 128 * S

# n: (title, what to draw, anchor kind)
# anchor kinds: feet (bottom centre), wall (wall on the left at the middle line),
# ceiling (ceiling line 48 px from the top), seat (edge 16 px up from the bottom),
# grab (held up by the pointer 120 px above the feet), edge (lying at an edge, anchor 96,128)
FRAMES = {
    1: ('Stand', 'Standing still, relaxed. Also the middle step of walking.', 'feet'),
    2: ('Walk A', 'Walking step: one front paw and the opposite back paw forward.', 'feet'),
    3: ('Walk B', 'Walking step: the other pair forward.', 'feet'),
    4: ('Falling', 'In the air, paws spread out, surprised face.', 'feet'),
    5: ('Held: tilt left 1', 'Held up by the scruff, swinging a little (feet slightly to the left). Also kicking while struggling.', 'grab'),
    6: ('Held: tilt right 1', 'Held by the scruff, feet slightly to the right. Also kicking while struggling.', 'grab'),
    7: ('Held: tilt left 2', 'Held by the scruff, swung further (feet further left).', 'grab'),
    8: ('Held: tilt right 2', 'Held by the scruff, feet further right.', 'grab'),
    9: ('Held: tilt left 3', 'Held by the scruff, swung all the way (feet far left).', 'grab'),
    10: ('Held: tilt right 3', 'Held by the scruff, feet far right.', 'grab'),
    11: ('Sit', 'Sitting on its bottom, facing you, paws in front.', 'feet'),
    12: ('Climb wall A', 'Clinging to a wall on its LEFT (red line), one paw reaching up.', 'wall'),
    13: ('Climb wall: hold', 'Clinging to the wall, both paws on it, resting.', 'wall'),
    14: ('Climb wall B', 'Clinging to the wall, the other paw reaching up.', 'wall'),
    15: ('Sit, head turned', 'Sitting, head turned to look over its shoulder.', 'feet'),
    16: ('Sit, head back', 'Sitting, head turned right round (looking behind).', 'feet'),
    17: ('Sit, head other way', 'Sitting, head turned the other way.', 'feet'),
    18: ('Land: squash', 'Just landed: squashed flat, knees bent.', 'feet'),
    19: ('Land: bounce', 'Bouncing back up after landing / tripping forward.', 'feet'),
    20: ('Creep', 'Crawling low on its belly, one paw reaching forward.', 'feet'),
    21: ('Sprawl', 'Lying flat on its belly, relaxed.', 'feet'),
    22: ('Jump', 'Leaping up and forward, stretched out.', 'feet'),
    23: ('Hang from ceiling', 'Hanging from the ceiling (red line) by both front paws, legs dangling.', 'ceiling'),
    24: ('Ceiling: move A', 'Hanging, moving along the ceiling: one paw reaching forward.', 'ceiling'),
    25: ('Ceiling: move B', 'Hanging, the other paw reaching forward.', 'ceiling'),
    26: ('Sit, look up', 'Sitting, looking up (at the pointer).', 'feet'),
    27: ('Sit, look up, turn 1', 'Sitting, looking up, head turned a little.', 'feet'),
    28: ('Sit, look up, turn 2', 'Sitting, looking up, head turned more.', 'feet'),
    29: ('Sit, look up, turn 3', 'Sitting, looking up, head turned the other way.', 'feet'),
    30: ('Edge: legs up', 'Sitting on an edge (red line), legs stretched out forward.', 'seat'),
    31: ('Edge: legs down', 'Sitting on an edge, legs hanging down over it.', 'seat'),
    32: ('Edge: swing A', 'Sitting on an edge, legs swinging (one forward).', 'seat'),
    33: ('Edge: swing B', 'Sitting on an edge, legs swinging (the other forward).', 'seat'),
    34: ('Carry window A', 'Walking upright, holding something big over its head (a window).', 'feet'),
    35: ('Carry window B', 'Same, next step.', 'feet'),
    36: ('Carry window C', 'Same, other step (also used falling while holding it).', 'feet'),
    37: ('Throw window', 'Throwing the thing it carried, arms flung forward.', 'feet'),
    38: ('Pull up: reach', 'Lying at an edge, reaching down to help a friend up.', 'edge'),
    39: ('Pull up: grab', 'Same, gripping the friend.', 'edge'),
    40: ('Pull up: heave', 'Same, pulling hard.', 'edge'),
    41: ('Pull up: done', 'Same, nearly up.', 'edge'),
    42: ('Split 1', 'About to split in two: squashed down, gathering itself.', 'feet'),
    43: ('Split 2', 'Stretching up.', 'feet'),
    44: ('Split 3', 'Wobbling wide.', 'feet'),
    45: ('Split 4', 'Wide, two shapes separating.', 'feet'),
    46: ('Split 5', 'Back to normal, pleased (the copy pops out beside it).', 'feet'),
}

ANCHOR = {'feet': (64, 128), 'wall': (64, 128), 'ceiling': (64, 48), 'seat': (64, 112), 'grab': (64, 128), 'edge': (96, 128)}

RED = (230, 60, 60, 255)
GREEN = (40, 170, 90, 255)
BLUE = (60, 120, 230, 255)
GREY = (190, 190, 200, 255)


def font(size, bold=False):
    for f in (('segoeuib.ttf' if bold else 'segoeui.ttf'), 'arial.ttf'):
        try:
            return ImageFont.truetype(os.path.join('C:/Windows/Fonts', f), size)
        except OSError:
            pass
    return ImageFont.load_default()


def ghost(n):
    """The 3D render as a faint grey pose sketch: an outline and a light fill."""
    p = os.path.join(RENDERS, 'shime%d.png' % n)
    if not os.path.exists(p):
        return None
    im = Image.open(p).convert('RGBA').resize((CELL, CELL), Image.LANCZOS)
    a = im.getchannel('A').point(lambda v: 255 if v > 60 else 0)
    edge = a.filter(ImageFilter.FIND_EDGES).filter(ImageFilter.MaxFilter(3))
    g = Image.new('RGBA', (CELL, CELL), (0, 0, 0, 0))
    g.paste((150, 150, 165, 45), (0, 0), a)  # light fill
    g.paste((120, 120, 140, 150), (0, 0), edge)  # outline
    return g


def guide(n, with_ghost=True):
    title, what, kind = FRAMES[n]
    im = Image.new('RGBA', (CELL, CELL), (255, 255, 255, 0))
    d = ImageDraw.Draw(im)
    # the 128 px frame (in double size), a soft grid every 16 px
    for i in range(0, CELL + 1, 16 * S):
        d.line([(i, 0), (i, CELL)], fill=(220, 220, 228, 255))
        d.line([(0, i), (CELL, i)], fill=(220, 220, 228, 255))
    d.rectangle([0, 0, CELL - 1, CELL - 1], outline=GREY, width=2)
    if with_ghost:
        g = ghost(n)
        if g:
            im.alpha_composite(g)
    ax, ay = ANCHOR[kind]
    # the ground the feet stand on
    if kind in ('feet', 'grab', 'edge'):
        d.line([(0, CELL - 2), (CELL, CELL - 2)], fill=GREEN, width=3)
    if kind == 'wall':
        d.line([(ax * S, 0), (ax * S, CELL)], fill=RED, width=3)
    if kind == 'ceiling':
        d.line([(0, ay * S), (CELL, ay * S)], fill=RED, width=3)
    if kind == 'seat':
        d.line([(0, ay * S), (CELL, ay * S)], fill=RED, width=3)
    if kind == 'grab':
        # where the pointer holds it: 120 px above the feet
        gy = (128 - 120) * S
        d.ellipse([ax * S - 7, gy - 7, ax * S + 7, gy + 7], outline=BLUE, width=3)
        d.line([(ax * S, gy - 12), (ax * S, gy + 12)], fill=BLUE, width=2)
    # the anchor point (Shimeji places the mascot by this point)
    x, y = ax * S, min(ay * S, CELL - 3)
    d.line([(x - 10, y), (x + 10, y)], fill=BLUE, width=3)
    d.line([(x, y - 10), (x, y + 3)], fill=BLUE, width=3)
    return im


def main():
    for n in FRAMES:
        guide(n).save(os.path.join(GUIDES, 'shime%d.png' % n))
    # the sheet
    cols = 6
    label_h = 92
    pad = 14
    head_h = 230
    rows = (len(FRAMES) + cols - 1) // cols
    W = cols * (CELL + pad) + pad
    H = head_h + rows * (CELL + label_h + pad) + pad
    sheet = Image.new('RGBA', (W, H), (250, 249, 246, 255))
    d = ImageDraw.Draw(sheet)
    d.text((pad, 14), 'Momo — Shimeji drawing template', font=font(40, True), fill=(40, 30, 30, 255))
    lines = [
        '46 frames, each 128 × 128 px (guides here are 256 px: draw at double size, export at 128). Transparent background, PNG, named shime1.png … shime46.png.',
        'Momo faces LEFT in every frame (the app mirrors it to face right). Keep the same size and line style in all frames.',
        'Green line: the ground (feet touch it).  Red line: the wall / ceiling / edge it holds onto.  Blue cross: the anchor point.  Blue ring: where the pointer holds it.',
        'The grey sketch is only a pose suggestion from the 3D model — draw your own Momo on top, in your style. References: reference/front.png and side.png.',
    ]
    for i, t in enumerate(lines):
        d.text((pad, 70 + i * 34), t, font=font(21), fill=(70, 60, 60, 255))
    # legend swatches
    for i, n in enumerate(FRAMES):
        r, c = divmod(i, cols)
        x = pad + c * (CELL + pad)
        y = head_h + r * (CELL + label_h + pad)
        cell = Image.new('RGBA', (CELL, CELL), (255, 255, 255, 255))
        cell.alpha_composite(guide(n))
        sheet.paste(cell, (x, y))
        title, what, kind = FRAMES[n]
        label = 'shime%d · %s' % (n, title)
        size = 19
        while size > 12 and d.textlength(label, font=font(size, True)) > CELL:
            size -= 1
        d.text((x, y + CELL + 4), label, font=font(size, True), fill=(30, 30, 40, 255))
        # wrap the description
        words, line, yy = what.split(), '', y + CELL + 30
        for w in words:
            test = (line + ' ' + w).strip()
            if d.textlength(test, font=font(15)) > CELL:
                d.text((x, yy), line, font=font(15), fill=(90, 85, 90, 255))
                yy += 19
                line = w
            else:
                line = test
        if line:
            d.text((x, yy), line, font=font(15), fill=(90, 85, 90, 255))
    out = os.path.join(HERE, 'momo_template.png')
    sheet.convert('RGB').save(out, optimize=True)
    print('template', out, sheet.size)


if __name__ == '__main__':
    main()
