"""刘备·鼓舞。双翼共用一只凤凰，羽火留在翼尖掠过的位置。"""
from author import Project, BACK, CASTER, TIP, PATH_A, PATH_B, FIRE, GLOW, ORBIT, SPARK
from battle import GROUND, HIT, LEAF, FOIL


def phoenix(p):
    e = p.emit
    # Charge at the caster, then rise through the space behind the shoulders.
    # Keep the broad light behind the bird so its individual primaries read.
    e('引辉', CASTER, GLOW, 'f69a29', 1, -36, 23, (0, -35),
      (139, 47), grow=(-3, -.8), alpha=91)
    e('剑尖金芒', TIP, GLOW, 'ffb841', 2, -34, 13, (0, 0),
      (39, 39), step=9, grow=(-1.8, -1.8), alpha=129)
    e('丹霞初升', BACK, GLOW, 'ff8126', 1, -25, 30, (0, 18),
      (88, 104), v=(0, 3.12), grow=(1.2, .81), alpha=138)
    e('暖焰', BACK, FIRE, 'ff941e', 6, -22, (9, 15), ((-13, 13), 39),
      ((21, 33), (43, 71)), step=1.72, v=((-1.1, 1.1), (2.1, 3.8)),
      rot=(-14, 14), spin=(-1.9, 1.9), alpha=151)

    for layer, side in [(PATH_A, -1), (PATH_B, 1)]:
        # In the windup the last 18 baked frames cover 0.57 seconds. Wing
        # anchors are sampled at birth, never dragged by the next downstroke.
        e('聚金', BACK, SPARK, 'ffe38d', 8, -26, (9, 15),
          ((side*27, side*42), -8), (2.5, (9, 23)), step=1.61,
          v=(-side*1.46, (3.6, 6.1)), acc=(0, -.17), rot=side*14, alpha=182)
        e('翎缘朱火', layer, FIRE, 'ff641b', 15, -9, (7, 11),
          (-side*5, -6), ((13, 22), (29, 47)), step=1.72,
          v=(side*.94, -.35), rot=(-side*66, -side*39),
          spin=side*2.08, grow=(-.44, -1.45), alpha=156)
        e('翼梢金焰', layer, FIRE, 'ffb72d', 9, -6, (6, 9),
          (side*1.8, -3), (14, (21, 33)), step=2.18,
          v=(side*1.66, -.26), rot=-side*57, grow=(-.65, -1.39), alpha=161)
        e('流萤', layer, SPARK, 'ffde72', 22, -9, (10, 19),
          ((-4, 4), (-6, 2)), ((6, 16), (1.7, 3.3)), step=1.53,
          v=((side*.7, side*3.46), (-1.34, .86)), acc=(-side*.037, -.09),
          rot=(-side*33, side*14), spin=-side*2.08, alpha=213)
        e('细碎箔光', layer, FOIL, 'fff0a5', 7, -3, (12, 21),
          (side*3, -7), ((4, 7), (5, 9)), step=3.1,
          v=((side*.24, side*2.01), (-.94, .51)), acc=(0, -.13),
          rot=(-68, 68), spin=(-12, 12), alpha=194)
        # The heavier scarlet quills turn first. The inner gold ones fall
        # later and curl back towards the healing circles.
        e('丹翎', layer, LEAF, 'ff8434', 4, -5+side*.56, (23, 30),
          (-side*8, -9), ((16, 24), (6, 9)), step=6.31,
          v=((side*1.15, side*2.03), (-1.86, -.93)), acc=(-side*.074, -.127),
          rot=-side*27, spin=(-side*5.4, -side*2.6), alpha=222)
        e('金翎', layer, LEAF, 'ffda6c', 4, 1-side*.74, (18, 26),
          (-side*13, -11), ((12, 19), (5, 8)), step=6.24,
          v=((-side*1.58, -side*.56), (-1.74, -.76)), acc=(side*.044, -.136),
          rot=side*29, spin=(side*3.3, side*7.8), alpha=210)

    # Per healed ally. An opening gold ring and a few rising motes at the
    # sides of the body, leaving the face and the two recovery numbers clear.
    e('沐辉', GROUND, GLOW, 'ffad34', 1, 0, 36, (0, -37), (133, 51),
      grow=(1.3, .48), alpha=97)
    e('金环初展', GROUND, ORBIT, 'ffce5c', 1, 0, 32, (0, -38), (102, 39),
      grow=(3.24, 1.22), alpha=199)
    e('金环回收', GROUND, ORBIT, 'ffe599', 1, 10, 31, (0, -38), (167, 64),
      grow=(-2.83, -1.08), alpha=118)
    for side in [-1, 1]:
        e('回春微光', HIT, SPARK, 'ffef94', 4, 0, (15, 24), ((side*29, side*42), -36),
          (2.9, (8, 21)), step=3.6, v=(side*.54, (2.01, 3.78)), acc=(0, -.063),
          rot=-side*9, alpha=198)
        e('暖羽舒展', HIT, LEAF, 'ffca52', 3, 3, (21, 30), (side*31, -36),
          ((10, 18), (4, 7)), step=5.28, v=((side*1.04, side*1.94), (2.32, 3.45)),
          acc=(-side*.096, -.069), rot=side*32, spin=side*3.45, alpha=192)


if __name__ == '__main__':
    project = Project('cast_phoenix', 36, 49)
    phoenix(project)
    project.bake()
