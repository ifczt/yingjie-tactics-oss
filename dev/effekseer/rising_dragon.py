"""大火龙。时间以命中为零，4、5 层在粒子出生时取龙首和脊背的位置。"""
from math import cos, sin, tau

from author import (Project, BACK, FRONT, CASTER, TIP, PATH_A, PATH_B,
                    FIRE, GLOW, ROCK, SMOKE, SPARK, WAVE)

GROUND, HIT = 6, 7
FOIL = 13


def rising_dragon(p):
    e = p.emit
    e('引火', CASTER, GLOW, 'cf2610', 1, -36, 23, (0, -35), (162, 59),
      grow=(-3.8, -1.4), alpha=144)
    e('扇尖火种', TIP, FIRE, 'ff6d0d', 5, -34, 10, (0, 10), (26, 41),
      step=3.1, v=(0, 1), rot=(-21, 21), alpha=190)
    for j in range(6):
        a = j*tau/6
        e('聚芒', TIP, SPARK, 'ffd06a', 2, -35+j%3, 11,
          (37*cos(a), 37*sin(a)), (15, 2.4), step=5.6,
          v=(-3.3*cos(a), -3.3*sin(a)), rot=j*60, alpha=197)

    # Only the low lip of the vent passes in front of the troops.
    e('暗红地脉', BACK, GLOW, 'b71b09', 1, -18, 55, (0, -36), (128, 49),
      grow=(4.4, 1.7), alpha=176)
    e('山腹震波', BACK, WAVE, 'ff691e', 2, -16, 23, (0, -36), (39, 16),
      step=10, grow=(13.6, 5.1), alpha=160)
    for sign in (-1, 1):
        e('破土薄烟', BACK, SMOKE, 'df4618', 7, -14, (17, 25), (sign*18, -34),
          ((35, 62), (31, 52)), step=1.46, v=((sign*2, sign*4.6), (.7, 2.4)),
          grow=(1.8, 1.4), spin=(-4, 4), alpha=152)
        e('熔岩碎块', FRONT, ROCK, 'ff8d36', 6, -12, (12, 19), (sign*24, -31),
          ((6, 16), (6, 13)), step=.77, v=((sign*2.4, sign*6.5), (2.8, 6.1)),
          acc=(0, -.59), rot=(-165, 165), spin=(-12, 12), alpha=226)
        e('向外翻卷的地焰', BACK, FIRE, 'd5260b', 10, -15, (13, 19), (sign*31, -21),
          ((44, 69), (67, 103)), step=3.7, v=((sign*1.9, sign*3.9), (.7, 2.3)),
          rot=-sign*34, spin=sign*1.3, alpha=208)
        e('焰口', FRONT, FIRE, 'f7510a', 5, -12, 12, (sign*40, -39),
          (36, 44), step=4, v=(sign*2.4, .72), rot=-sign*51, alpha=136)

    # Keep a gap between the bright scales and the face. The short-lived plumes
    # stay at their birth points as the head accelerates through the next turn.
    e('龙鬃', PATH_A, FIRE, 'ff4a0c', 44, -12, (6, 10), ((-12, 12), 20),
      ((22, 38), (37, 72)), step=1, v=((-1.2, 1.2), (1.6, 3.2)),
      rot=(-29, 29), spin=(-4, 4), alpha=179)
    for j in range(8):
        a = j*tau/8
        e('放射火星', PATH_A, SPARK, 'ffe792' if j%2 else 'ff991f',
          9, -12+j*.59, (7, 12), (18*cos(a), 18*sin(a)), ((10, 29), (1.6, 3.5)),
          step=4.85, v=(4.3*cos(a), 4.3*sin(a)), acc=(0, .09),
          rot=j*45, grow=(-.66, -.08), alpha=221)
    e('背鳍尾火', PATH_B, FIRE, 'f03209', 29, -9, (8, 12), ((-7, 7), 9),
      ((25, 42), (42, 72)), step=1.4, v=((-1.1, 1.1), (1.4, 2.1)),
      rot=(-43, 43), alpha=167)
    for sign in (-1, 1):
        e('赤鳞', PATH_B, FOIL, 'ff6925', 11, -8, (11, 17), (sign*14, 3),
          ((10, 19), (13, 22)), step=3.8, v=((sign*1.5, sign*3.9), (1.6, 4.6)),
          acc=(0, -.34), rot=(-74, 74), spin=(sign*5, sign*14), alpha=222)
        e('碎金', PATH_B, FOIL, 'ffcc54', 18, -7, (9, 15), (sign*12, 7),
          ((4, 9), (6, 12)), step=2.25, v=((sign*.9, sign*4.2), (-1.6, 3.8)),
          acc=(0, -.11), rot=(-81, 81), spin=(-19, 19))

    # A cross can have five recipients. Leave their face and floating text clear.
    e('受击焰底', GROUND, GLOW, 'ff3d0b', 1, 0, 20, (0, -36), (109, 49), alpha=154)
    for sign in (-1, 1):
        e('受击金星', HIT, SPARK, 'ffd171', 3, 0, (9, 16), (sign*17, -27),
          ((9, 26), (1.8, 3.5)), step=.81, v=((sign*1.8, sign*4.6), (2.3, 5.4)),
          acc=(0, -.25), rot=(sign*28, sign*62), alpha=228)


if __name__ == '__main__':
    project = Project('cast_rising_dragon', 36, 49)
    rising_dragon(project)
    project.bake()
