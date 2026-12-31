"""业火 · fissure glow, rising curtains, ballistic debris, cinders and smoke."""
from author import BACK, FRONT, TIP, SMOKE, SPARK, ROCK, FIRE, GLOW, WAVE


def hellfire(p):
    e = p.emit
    e('扇尖炭火', TIP, FIRE, 'ed3414', 8, -31, (9, 13), ((-6, 6), 11),
      ((21, 35), (31, 55)), v=(0, 1.3), step=2, rot=(-17, 18), alpha=188)
    e('地底熔池', BACK, GLOW, 'ef2704', 2, -19, 37, (0, -37), (68, 15),
      grow=(7, 2.1), step=17, alpha=169)
    e('火星倒卷', BACK, SPARK, 'ff9a28', 21, -18, (9, 18), ((-84, 84), -34),
      ((1, 4), (4, 15)), step=.81, v=((-1.2, 1.2), (1.1, 3.7)), alpha=200)
    e('裂地气浪', BACK, WAVE, 'fe540c', 1, 0, 18, (0, -38), (18, 7),
      grow=(24, 7), alpha=199)
    # Start the rolling, light-absorbing smoke behind the bright channels.
    for s in (-1, 1):
        e('烟幛', BACK, SMOKE, 'b91a18', 11, -3, (22, 36), (s*54, -5),
          ((77, 115), (80, 123)), step=1.3, v=((s*.4, s*2.5), (3.2, 6)),
          acc=(0, -.12), spin=(-3, 3), grow=(2.9, 2.1), alpha=242)
        e('翻卷暗焰', BACK, FIRE, 'bd0715', 10, 1, (13, 24), (s*85, 17),
          ((58, 111), (110, 166)), rot=(-s*41, -s*9), spin=s*2.2,
          v=((s*.6, s*1.9), (2.8, 4.4)), step=1.79, alpha=224)
    e('中央火舌', BACK, FIRE, 'ff4215', 9, -2, (12, 18), ((-11, 11), 24),
      ((92, 156), (117, 201)), step=1.4, v=((-1.4, 1.4), (3.4, 6.8)),
      rot=(-15, 15), grow=(.45, 1.5), alpha=226)
    for s in (-1, 1):
        e('两翼明焰', BACK, FIRE, 'ff720b', 9, 1, (13, 20), (s*40, -4),
          ((61, 97), (131, 208)), step=1.6, v=(s*3.2, (3.4, 5.4)), acc=(-s*.25, -.08),
          rot=-s*26, spin=s*2, alpha=238)
        e('冲击飞石', FRONT, ROCK, 'ff9b3e', 10, 0, (15, 28), (s*32, -31),
          ((6, 24), (7, 19)), step=.65, v=((s*1.6, s*5), (5.1, 12.3)), acc=(0, -.64),
          rot=(-150, 150), spin=(-16, 16))
        e('裂缝喷金', FRONT, SPARK, 'ffd04a', 17, 0, (8, 18), (s*35, -31),
          ((11, 47), (1, 3)), step=.73, v=((s*2.6, s*7.8), (1.6, 7.1)),
          acc=(0, -.18), rot=(s*16, s*59), alpha=233)
        e('脚边飞火', FRONT, FIRE, 'ff890e', 7, 2, (11, 19), ((s*41, s*62), -31),
          ((31, 57), (56, 92)), rot=(-s*44, -s*10), step=2, v=(s*1.1, (1, 2.1)), alpha=191)
        e('散作灰烬', FRONT, SMOKE, 'cd3819', 7, 14, (17, 27), (s*45, -32),
          ((34, 75), (27, 53)), v=((s*1.6, s*4.6), (.2, 2.5)), step=1.62,
          grow=(1.9, 1.6), spin=(-6, 6), alpha=192)
        e('浮火', FRONT, SPARK, 'ff942e', 30, 5, (16, 27), ((s*48, s*125), (-34, 37)),
          ((1.7, 4.3), (4, 14)), step=.74, v=((-1.2, 1.2), (2.2, 6.1)),
          rot=(-34, 34), spin=(-3, 3))
