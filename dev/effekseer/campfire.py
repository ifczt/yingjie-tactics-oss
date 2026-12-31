"""陆逊 · 火烧连营。独立的军帐燃烧序列和逐格命中粒子。"""
from author import BACK, FRONT, TIP, PATH_A, GLOW, SMOKE, FIRE, SPARK

GROUND, HIT = 6, 7
FOIL = 13


def campfire(p):
    e = p.emit
    e('令旗暗焰', TIP, FIRE, 'ee3212', 6, -32, (9, 13), ((-4, 4), 7),
      (24, 37), v=(.4, 1.6), step=2.7, rot=(-20, 8), alpha=147)
    # PATH_A samples the same five trajectories as the officer's flame tips.
    e('引火金屑', PATH_A, SPARK, 'ffc750', 41, -18, (6, 13), ((-4, 4), (-4, 4)),
      ((7, 19), (1, 3)), step=.43, v=((-1.4, .4), (-1.1, 1.2)),
      rot=(-56, 41), alpha=213)
    e('燎原火种', PATH_A, FIRE, 'fb480f', 23, -18, (7, 13), (0, 0),
      ((14, 28), (21, 44)), step=.76, v=((-1.1, 0), (.2, 1.6)),
      rot=(37, 83), alpha=161)
    # Centre, left and right inner tents, then the distant pickets. These
    # timings are visual echoes only. Hits below use the actual wave clock.
    sites = [(0, -47, 0, 1.22), (-95, -17, 5, 1.03), (95, -21, 9, 1.01),
             (-170, 13, 13, .74), (170, 10, 17, .75)]
    for x, y, start, scale in sites:
        e('暗夜营灯', BACK, GLOW, 'f05b14', 1, -16, 22, (x, y+21*scale),
          (65*scale, 54*scale), alpha=89)
        e('烟柱', BACK, SMOKE, 'dc2610', 5, start+4, (15, 24), (x, y+55*scale),
          ((51, 81), (66, 83)), step=2.1, grow=(2.4, 2.1),
          v=((.6, 2.2), (1.6, 3.1)), spin=(-4, 4), alpha=187)
        e('焚帐', BACK, FIRE, 'fb370b', 7, start+4, (13, 19),
          ((x-23*scale, x+19*scale), y+39*scale),
          ((43*scale, 66*scale), (87*scale, 134*scale)), step=1.74,
          v=((.5, 1.9), (1.8, 3.7)), rot=(-24, 6), spin=(-1.6, 1.6), alpha=218)
        e('风卷灰烬', BACK, FOIL, 'ff8c30', 5, start+9, (10, 20),
          ((x-16, x+18), y+57*scale), ((3, 8), (4, 10)),
          step=1.35, v=((.3, 2.6), (2.1, 5.6)), rot=(-60, 57), spin=(-13, 11), alpha=197)
        e('地火', BACK, GLOW, 'fb3009', 1, start, 27, (x, y),
          (128*scale, 48*scale), alpha=134)
    e('焦烟随风', FRONT, SMOKE, 'bf421e', 9, 13, (14, 23),
      ((-123, 125), -48), (46, 26), step=1.72, v=(2.3, .6),
      grow=(2.8, .9), spin=(-3, 2), alpha=115)
    # Keep the centre of each recipient transparent, especially on adjacent rows.
    e('足底火光', GROUND, GLOW, 'ff7016', 1, 0, 27, (0, -37), (111, 42), alpha=174)
    for s in (-1, 1):
        e('火绒落地', HIT, FIRE, 'ff670c', 3, 0, (10, 15), (s*37, -32),
          ((23, 41), (42, 63)), v=(s*.61, 1.34), rot=-s*19, step=3, alpha=173)
        e('金星', HIT, SPARK, 'ffd87b', 6, 0, (10, 18), (s*19, -34),
          ((3, 13), (1, 3.2)), v=((s*1.6, s*3.8), (1.6, 5.9)), acc=(0, -.26),
          rot=(s*15, s*68), step=.72, alpha=210)
