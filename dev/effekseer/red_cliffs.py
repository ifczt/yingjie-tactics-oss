"""周瑜 · 赤壁烈焰。4、5 层取飞羽与尾羽出生时的锚点，6、7 层按各自命中计时。"""
from math import cos, sin, tau

from author import (Project, BACK, FRONT, CASTER, TIP, PATH_A, PATH_B,
                    FIRE, GLOW, SMOKE, SPARK, WAVE)

GROUND, HIT = 6, 7
LEAF = 12


def red_cliffs(p):
    e = p.emit
    e('江面火影', CASTER, GLOW, 'df260a', 1, -36, 24, (0, -36),
      (142, 49), grow=(-2, -.6), alpha=155)
    e('扇上引火', TIP, FIRE, 'ff630d', 6, -33, 9, (0, 7), (26, 46),
      step=2.52, rot=(-19, 18), v=(0, 1.3), alpha=171)
    for i in range(7):
        a = i*tau/7
        e('烁金', TIP, SPARK, 'ffd890', 2, -35+i%4, 10,
          (39*cos(a), 39*sin(a)), (17, 2.5), step=5.1,
          v=(-3.9*cos(a), -3.9*sin(a)), rot=i*360/7, alpha=223)

    # A short-lived wing flare remains distinct from the much longer falling feathers.
    e('凤翼残霞', PATH_A, FIRE, 'ff3910', 24, -18, (6, 10),
      ((-9, 9), 7), ((17, 29), (29, 49)), step=1.12, rot=(-38, 38),
      v=((-1.2, 1.2), (1.1, 2.4)), spin=(-4, 4), alpha=163)
    e('散翎', PATH_A, LEAF, 'ff8725', 13, -16, (16, 25),
      ((-5, 5), 3), ((13, 26), (6, 11)), step=2.2, rot=(-110, 110),
      v=((-1.6, 1.6), (1.3, 2.8)), acc=(0, -.26), spin=(-11, 11), alpha=226)
    e('尾焰', PATH_B, FIRE, 'e21d09', 25, -17, (7, 12),
      ((-9, 9), 2), ((18, 37), (33, 57)), step=1.44,
      rot=(-33, 33), v=((-1.2, 1.2), (1.1, 2.4)), alpha=158)
    e('尾羽碎金', PATH_B, SPARK, 'ffcb55', 43, -18, (9, 15),
      ((-6, 6), (-7, 7)), ((6, 13), (1.8, 3.4)), step=.88,
      v=((-1.7, 1.7), (-1.8, 2.3)), rot=(-72, 72), spin=(-9, 9), alpha=227)

    e('火浪', BACK, WAVE, 'ff8129', 1, 0, 18, (0, -36), (21, 8),
      grow=(19, 7.6), alpha=175)
    e('赤焰', BACK, FIRE, 'f9390e', 7, 0, (13, 19), ((-21, 21), -12),
      ((37, 67), (76, 137)), v=((-1.4, 1.4), 1.5), step=2.68, rot=(-25, 25),
      alpha=202)
    for x, y in ((1, 0), (-1, 0), (0, -1), (0, 1)):
        e('连营火海', BACK, FIRE, 'ed290e', 10, 1, (11, 18),
          (48*x, 54*y-14), ((32, 61), (61, 103)), step=2.32,
          v=(x*3.5, 1.7+y*3.3), rot=-x*31, spin=x*1.2, alpha=198)
        e('薄烟', BACK, SMOKE, 'b6422b', 4, 6, (17, 27),
          (91*x, 88*y-24), ((45, 63), (28, 46)), step=4.7,
          v=(x*.8, 1.7), grow=(1.9, 1.5), spin=(-3, 3), alpha=129)
        e('火羽', FRONT, LEAF, 'ff962c', 4, 1, (13, 23), (x*21, y*21-35),
          ((10, 21), (6, 11)), step=2.9, rot=(-56, 56), spin=(-14, 14),
          v=(x*6.1, y*5.7+2.1), acc=(0, -.17), alpha=212)

    e('足下焰光', GROUND, GLOW, 'ff590e', 1, 0, 23, (0, -36),
      (107, 47), alpha=181)
    for sign in (-1, 1):
        e('着火', HIT, SPARK, 'ffd659', 3, 0, (8, 14), (sign*18, -29),
          ((11, 23), (1.9, 3.2)), step=1.21, rot=(sign*32, sign*67),
          v=((sign*2.1, sign*4.8), (2.2, 5.7)), acc=(0, -.26), alpha=233)


if __name__ == '__main__':
    project = Project('cast_red_cliffs', 36, 49)
    red_cliffs(project)
    project.bake()
