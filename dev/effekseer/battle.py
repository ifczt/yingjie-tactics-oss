"""Effekseer battle library. One unit is 1/100 tile. Authored at 60 Hz.
A cast has a charge (-36), release (-18) and contact (0). The last two
anchors use each actual recipient's clock, including propagated waves.
"""
from math import cos, sin, tau
from author import (Project, BACK, FRONT, CASTER, TIP, PATH_A, PATH_B,
                    SMOKE, FIRE, ROCK, SPARK, ORBIT, SCYTHE, BOLT, WAVE,
                    GLOW, SPIKE, INK)

GROUND, HIT = 6, 7
PETAL, LEAF, FOIL, DROP, SEAL = range(11, 16)
# Runtime palette slots. Literal colours are preserved, including the secondary accents.
EDGE, CORE, SHADE = 'ffa63d', 'fff2aa', '482843'


def winds(e, brush, twin=False):
    e('聚气', CASTER, GLOW, EDGE, 1, -36, 23, (0, -34), (170, 66), alpha=116)
    e('刃尖星轮', TIP, ORBIT, EDGE, 2, -33, 20, (0, 0), (96, 96),
      step=5, grow=(-3.6, -3.6), spin=9, alpha=162)
    e('逆风', CASTER, brush,  EDGE, 13, -35, (11, 19), ((-41, 27), -35),
      (9, 5) if brush != SMOKE else (48, 34), step=1.3,
      v=((-2.6, .3), (1.1, 4)), spin=(-9, 9), alpha=156)
    for layer in [PATH_A, PATH_B] if twin else [PATH_A]:
        e('追光', layer, GLOW, EDGE, 14, -18, 9, (0, 0), (54, 46),
          step=1.23, grow=(-3, -3), alpha=94)
        e('余韵', layer, brush, CORE, 21, -18, (7, 14), ((-6, 6), (-6, 6)),
          (26, 17) if brush == SMOKE else ((6, 14), (2, 7)), step=.82,
          v=((-1.3, .4), (-1.4, 2.1)), rot=(-60, 60), spin=(-6, 6), alpha=196)


def burst(e, brush=SPARK, colour=EDGE, speed=1., gravity=.28, count=14, anchor=HIT):
    for s in [-1, 1]:
        e('迸散', anchor, brush, colour, count, 0, (13, 31), (s*7, 3),
          ((13, 55), (1.3, 3.6)) if brush == SPARK else ((6, 18), (4, 13)),
          step=.38, v=((s*1.6*speed, s*6.9*speed), (.3, 5.8*speed)),
          acc=(0, -gravity), rot=(s*5, s*49),
          spin=0 if brush == SPARK else (-12, 12))


def ring(e, size=1, colour=EDGE, anchor=GROUND, delay=0):
    e('震波', anchor, WAVE, colour, 1, delay, 23, (0, -38), (32, 14),
      grow=(12*size, 5*size), alpha=175)
    e('接地辉光', anchor, GLOW, EDGE, 1, delay, 32, (0, -38),
      (180*size, 67*size), alpha=158)


def fire(p, form):
    e = p.emit
    winds(e, SPARK, form == 'dragon')
    ring(e, 1.1)
    burst(e, SPARK, 'ffcd5b', 1.05, .17)
    if form == 'blast':
        # A short gunpowder flash, followed by a slower mushroom of ash and brass.
        e('白炽爆心', FRONT, GLOW, 'ffd485', 1, 0, 8, (0, 0), (62, 61),
          grow=(21, 19), alpha=213)
        e('爆风', FRONT, WAVE, CORE, 1, 0, 14, (0, 0), (8, 8),
          grow=(27, 23), alpha=184)
        for j in range(9):
            a = j*tau/9
            e('破空冲焰', BACK, FIRE, 'ff7315', 2, 0, 14, (0, 0), (53, 138),
              step=2, v=(cos(a)*7, sin(a)*6), rot=j*40-90)
            e('焰末烟团', BACK, SMOKE, 'ff6a22', 2, 4, (21, 32),
              (cos(a)*42, sin(a)*36), (49, 42), v=(cos(a)*2.2, sin(a)*1.1+1.2),
              grow=(2.1, 2.4), spin=(-5, 5), step=4, alpha=211)
        burst(e, ROCK, 'ff923a', 1.27, .48, 9)
        return

    # Small flame dragons recoil into the impact point.
    for lane, x in enumerate({
        'conflagration': [-67, -31, 0, 31, 67],
        'dragon': [-49, -23, 0, 23, 49],
    }[form]):
        d = 1 if x >= 0 else -1
        delay = int((49-abs(x))*.13) if form == 'dragon' else int(abs(x)*.11)
        e('翻滚黑烟', BACK, SMOKE, 'ff5427', 4, delay, (19, 30), (x, 7),
          (65, 72), step=2.7, v=((d*.3, d*1.7), (1.1, 3.2)), grow=(2.3, 2.1),
          spin=(-4, 4), alpha=198)
        e('焰柱', BACK, FIRE, 'ff4514' if lane%2 else 'ff7809', 6, delay, (15, 25),
          (x, 11), ((59, 98), (128, 194)), step=2.35, v=(x*.019, (1.4, 2.8)),
          rot=-x*.28, alpha=226)
        e('焰根', FRONT, FIRE, 'ff9624', 3, delay, 16, (x, -29),
          (62, 82), step=4, v=(0, 1.4), rot=-x*.31, alpha=165)
    e('流动余烬', BACK, SPARK, 'ffad56', 27, 7, (18, 27), ((-64, 65), -18),
      ((1, 4), (4, 12)), step=.72, v=((-1.6, 1.6), (2, 5.3)), rot=(-31, 31))
    if form == 'dragon':
        for a in (PATH_A, PATH_B):
            e('火鳞', a, FIRE, 'ff6321', 24, -18, 13, (0, 0), (41, 70),
              step=.72, rot=72, spin=3, alpha=191)
            e('龙背金鳞', a, FOIL, 'ffc350', 12, -17, (9, 16), (0, 0),
              ((4, 9), (7, 16)), step=1.38, rot=(-78, 72), spin=(-13, 15))
        for j in range(3):
            e('盘龙', BACK, SCYTHE, 'ff9838', 1, j*3, 30, (0, 14),
              (144, 160), rot=j*120, spin=10, grow=(6, 6), alpha=172)
    else:
        e('大焦热引燃', HIT, FIRE, 'ff7214', 4, 0, 20, ((-23, 19), -11),
          ((32, 59), (83, 135)), step=3, v=(0, 1.4), rot=(-23, 19), alpha=179)


def water(p, form):
    e = p.emit
    whirl = form == 'whirlpool'
    surge = form == 'tsunami'
    winds(e, DROP, False)
    ring(e, .85 if whirl else 1.2, '5bc6e8')
    # Droplets fall back into the water before fading. The vortex flings its
    # spray tangentially, as opposed to the forward motion of a breaking wave.
    if whirl:
        for j in range(5):
            a = j*tau/5
            e('涡心暗流', BACK, SCYTHE, '218cd7' if j%2 else '3972bd', 1,
              -6+j, 34, (0, -19), (221-j*11, 199-j*9), rot=j*72, spin=-8,
              grow=(-3, -2.7), alpha=129)
            e('切向水珠', HIT, DROP, '7ce7ff', 6, j, (13, 21),
              (40*cos(a), 17*sin(a)-22), ((4, 9), (4, 12)), step=2.1,
              v=(3.9*sin(a), 3.9-1.5*cos(a)), acc=(-.3*cos(a), -.42),
              rot=(-74, 74), spin=(-8, 8), alpha=196)
        e('水眼', BACK, ORBIT, '48acdc', 2, -6, 24, (0, -34), (195, 70), step=10,
          grow=(-6, -2), spin=1, alpha=109)
        e('涟漪', GROUND, WAVE, '76dbff', 2, 9, 28, (0, -35), (28, 11),
          grow=(6, 2.6), step=8, alpha=119)
    else:
        burst(e, DROP, '70dfff' if surge else '73e7da', 1.22 if surge else .9, .48, 14)
        for j in range(4 if surge else 2):
            x = j*29-40
            e('卷浪背光', BACK, SCYTHE, '1899d8' if surge else '20acb6', 1,
              -6+j*3, 26, (x, 4), (199, 208+j*22 if surge else 141),
              rot=-63, spin=-4, v=(2.4, .6), alpha=139)
            e('浪尖白沫', BACK, DROP, 'b1faff', 11, j*3, (12, 24), (x, -22),
              ((3, 8), (8, 23)), v=((1.7, 4.1), (5.2, 10.6 if surge else 7.6)),
              acc=(0, -.53), step=.47, rot=(-43, -8), spin=-3)
            e('飞沫', FRONT, SPARK, 'baf6ff', 8, 3+j*3, (10, 21), (x+12, -30),
              ((4, 21), (1.2, 3)), step=.9, v=((2, 5), (.2, 1.6)), rot=(-19, 17))
        e('浪脚', FRONT, WAVE, '73d2ff', 2, 2, 23, (15, -29), (61, 27),
          step=7, grow=(11, 3.8), v=(2.4, 0), alpha=128)


def earth(p, form):
    e = p.emit
    if form == 'rockfall':
        # GROUND/HIT repeat per victim. The rock body is drawn in front of its slipstream.
        e('地影', GROUND, SMOKE, '41253a', 3, -19, 29, (0, -38),
          (146, 52), step=2, grow=(-2.7, -.7), alpha=173)
        e('下坠气流', HIT, SPARK, 'ffd882', 24, -17, 8, ((-36, 36), (4, 57)),
          ((1, 4), (32, 79)), step=.66, v=(0, 2), alpha=162)
        e('岩粉', HIT, SMOKE, 'ffab5a', 11, -17, 12, ((-24, 24), 12),
          (34, 67), step=1.41, v=(0, 1.6), grow=(1.9, .7), alpha=140)
        e('碎裂', HIT, WAVE, CORE, 1, 0, 13, (0, 34), (22, 16), grow=(16, 9))
        for s in [-1, 1]:
            e('岩块', HIT, ROCK, 'ffc982', 14, 0, (16, 31), (7*s, 39),
              ((8, 26), (8, 21)), step=.27, v=((s*1.6, s*6.7), (-1.8, 4.6)),
              acc=(0, -.57), rot=(-162, 162), spin=(-14, 14))
            e('爆屑', HIT, SPARK, 'ffd875', 12, 0, 15, (s*6, 35),
              ((9, 54), (1.7, 3)), step=.34, v=((s*3, s*9), (-2.3, 4.4)), rot=(-28, 28))
        ring(e, 1.12, delay=5)
    else:
        winds(e, ROCK)
        burst(e, ROCK, 'ffc46a', 1.3, .46, 24)
        ring(e, 1.51)
        for j in range(8):
            x = (j-3.5)*24
            delay = j*2 if form == 'mud' else abs(j-4)*2
            e('岩脊', BACK, SPIKE, EDGE, 1, delay, 29, (x, -44),
              (59, 111 if form == 'mud' else 229-abs(x)), rot=-x*.49)
        if form == 'mud':
            e('泥浪', FRONT, SMOKE, 'e37e46', 26, 0, 22, ((-66, 52), -24), (51, 47),
              step=.58, v=((2.3, 4.5), (.5, 2.5)), grow=(2.4, 1.4), spin=-7, alpha=212)
    for s in [-1, 1]:
        e('贴地尘墙', GROUND, SMOKE, 'eab16c', 12, 5, (22, 34), (s*14, -36),
          ((41, 68), (36, 54)), step=.65, v=((s*1.1, s*4.4), (.2, 1.6)),
          grow=(2.4, 1.8), spin=(-5, 5), alpha=213)


def support(p, form):
    e = p.emit
    brush = dict(bloom=PETAL, restore=LEAF, cleanse=DROP, rebirth=PETAL,
                 granary=LEAF, ward=FOIL, remount=FOIL, banner=FOIL, muster=LEAF)[form]
    winds(e, brush, form in ('rebirth', 'banner', 'muster'))
    # Each beneficiary gets a small pool of reflected light. Keep the face and
    # the rising number clear by putting the large silhouettes behind the actor.
    e('足下暖光', GROUND, GLOW, EDGE, 1, -3, 36, (0, -37), (169, 53), alpha=121)
    for s in [-1, 1]:
        e('两侧星尘', HIT, SPARK, CORE, 8, 1, (17, 31), ((s*34, s*54), -36),
          (3, (7, 21)), step=1.7, v=(s*.28, (1.8, 3.4)), acc=(0, -.058), alpha=191)

    if form == 'bloom':
        e('莲池涟漪', GROUND, WAVE, 'ffcfab', 2, 0, 31, (0, -39),
          (51, 18), step=9, grow=(7, 2.4), alpha=173)
        for s in [-1, 1]:
            # The bud opens from the lower rim. The detached petals crest
            # beyond the old gold stamens before drifting down the two sides.
            for j in range(4):
                e('绯莲外瓣', GROUND, PETAL, 'ff93bd' if j%2 else 'ffcfce',
                  1, j*2-4, 38, (s*(12+8*j), -31), (22, 13),
                  v=(s*(1.4+j*.44), 3.7-.78*j), acc=(-s*.086, -.086),
                  rot=90-17*s, spin=-s*(.87+.39*j), grow=(1.63, .6), alpha=231)
            e('桃瓣随风', HIT, PETAL, 'ffaccf', 13, 0, (25, 37), (s*42, -29),
              ((11, 23), (8, 16)), step=1.04, v=((s*.65, s*2.5), (2.4, 6.3)),
              acc=(-s*.046, -.24), rot=(-142, 142), spin=(-11, 11))
            e('碧色萼片', HIT, LEAF, EDGE, 3, -3, 23, (s*14, -39), (34, 11),
              step=2.4, v=(s*1.7, .34), rot=s*14, spin=s*.87, alpha=218)
    elif form == 'restore':
        for s in [-1, 1]:
            e('新芽', GROUND, LEAF, EDGE, 6, -2, 29, (s*31, -36), (21, 12),
              step=2.4, v=(s*1.22, (1.7, 3.3)), grow=(.85, .24), rot=s*27, spin=s*1.9)
            e('飞叶', HIT, LEAF, 'b9f66a', 9, 1, (21, 31), (s*39, -30),
              ((9, 19), (5, 10)), step=1.4, v=((s*.25, s*1.6), (2.5, 4.5)),
              acc=(-s*.036, -.095), rot=(-80, 80), spin=(-8, 8))
    elif form == 'rebirth':
        e('曙光', GROUND, GLOW, 'fff3af', 2, -5, 34, (0, 29), (85, 210),
          step=7, grow=(2.6, 1.5), alpha=154)
        for s in [-1, 1]:
            for j in range(5):
                e('金羽展翼', GROUND, LEAF, 'ffcd62' if j%2 else CORE,
                  1, j*2, 31, (s*22, -21), (47, 13), rot=s*(59-j*10),
                  spin=s*1.1, v=(s*(2.5+j*.21), 4.1-.69*j), acc=(-s*.11, -.069),
                  grow=(1.25, .29))
            e('还魂', HIT, PETAL, 'fff2c0', 9, 5, (17, 33), (s*44, -13),
              ((7, 15), (6, 10)), step=1.36, v=(s*1.15, (1.8, 4.9)), spin=(-9, 9))
    elif form == 'granary':
        # Paired stalks grow from the heels. A second beat scatters the grain.
        for s in [-1, 1]:
            for j in range(5):
                e('青穗', GROUND, LEAF, EDGE, 1, j*2, 32, (s*(39+j*4), -30+j*14),
                  (18, 8), grow=(.79, .19), v=(s*.22, .66), rot=s*(32+7*j))
            e('金粟', HIT, LEAF, 'ffcc58', 17, 5, (17, 31), (s*47, 26),
              ((8, 15), (4, 8)), step=.8, v=((s*.18, s*2.5), (1.1, 4.3)),
              acc=(-s*.05, -.42), rot=(28, 136), spin=(-14, 14))
            e('落穗金尘', GROUND, GLOW, 'ffb032', 2, 14, 24, (s*55, -35),
              (81, 37), step=8, alpha=132)
    elif form == 'cleanse':
        e('净水涟漪', GROUND, WAVE, '81fffc', 3, 0, 24,
          (0, -35), (42, 14), step=8, grow=(8, 2.9), alpha=189)
        for s in [-1, 1]:
            e('垂露', GROUND, DROP, '82f9ff', 14, -12, 19, ((s*26, s*74), (66, 94)),
              ((4, 9), (14, 31)), v=(0, -4.7), acc=(0, -.25), step=1.8)
            e('溅玉', HIT, DROP, '95faff', 12, 2, (14, 22), (s*35, -34),
              ((5, 12), (9, 18)), step=1.15, v=((s*.45, s*2.7), (2.5, 6.2)),
              acc=(0, -.57), rot=-s*22, spin=-s*5)
    elif form == 'ward':
        e('护体玉璧', GROUND, WAVE, EDGE, 2, -5, 35, (0, 9), (79, 84),
          step=6, grow=(4.1, 4.1), alpha=149)
        for j in range(6):
            a = j*tau/6
            e('六角护印', GROUND, FOIL, CORE, 1, 0, 33,
              (64*cos(a), 64*sin(a)+7), (17, 28),
              rot=j*60-90, spin=3, v=(.71*cos(a), .71*sin(a)))
            e('玉璧流光', GROUND, SCYTHE, EDGE, 1, j, 31, (0, 7),
              (160, 160), rot=j*60, spin=4, alpha=108)
    elif form == 'remount':
        for s in [-1, 1]:
            e('马蹄扬尘', GROUND, SMOKE, 'e8924e', 9, 0, (14, 28), (s*19, -34), (39, 27),
              step=1.18, v=((s*1.6, s*3.4), (.38, 1.4)), grow=(1.75, .78),
              spin=(-3, 3), alpha=144)
            e('金铁火星', HIT, SPARK, 'ffd378', 14, 0, (9, 16), (s*25, -34),
              ((11, 34), (1.4, 3)), step=.54, v=((s*1.1, s*6), (.5, 3)),
              acc=(0, -.34), rot=s*17)
            e('羁勒流苏', HIT, FOIL, 'ffb652', 7, 4, (19, 29), (s*38, 61),
              (10, 13), step=1.7, v=((s*.2, s*1.2), (-1.1, .3)), acc=(0, -.26),
              rot=(-54, 54), spin=(-8, 8))
    elif form == 'banner':
        for s in [-1, 1]:
            e('竖旗', GROUND, SPARK, CORE, 1, -4, 35, (s*53, -16),
              (5, 74), grow=(0, 4.5), v=(s*.43, 1.98))
            for j in range(3):
                e('令旗翻卷', GROUND, INK, 'ff6432' if j == 0 else EDGE, 1, j*2, 30,
                  (s*57, 39-j*14), (100-j*13, 42), v=(s*.95, 1.09), rot=s*(16+j*3), alpha=182)
            e('旗穗飞金', HIT, FOIL, CORE, 11, 0, (18, 32), (s*58, 43),
              ((7, 14), (8, 17)), v=((s*.9, s*2.1), (-.7, 1.1)), acc=(0, -.22),
              step=.93, spin=(-11, 11))
    elif form == 'muster':
        e('鼓点', BACK, WAVE, EDGE, 3, 0, 19, (0, -14), (59, 36),
          step=9, grow=(13, 7), alpha=139)
        for s in [-1, 1]:
            for j in range(4):
                e('振翅', GROUND, SPARK, 'ffd568', 2, 1+j, 15,
                  (s*29, -21), (67-j*6, 5), step=9,
                  v=(s*(3.7-.64*j), 1.53+j*.71), rot=s*(22+13*j))
            e('凤翎', HIT, LEAF, 'ffcd5d', 10, 0, (16, 30), (s*42, -29),
              ((12, 22), (5, 9)), step=1.8, v=((s*.74, s*1.9), (2.6, 5.3)),
              acc=(0, -.1), rot=s*39, spin=s*3.7)


def hexes(p, form):
    e = p.emit
    winds(e, SEAL)
    e('符引', PATH_A, SEAL, 'ffde92', 7, -18, 14, (0, 0), (14, 23),
      step=2.4, v=((-1, .3), (.38, 1.7)), rot=(-48, 48), spin=(-8, 8), alpha=197)
    e('地煞', GROUND, SMOKE, EDGE, 9, -5, (16, 31), ((-33, 33), -28), (63, 53),
      step=1.17, grow=(1.8, 1.2), spin=(-5, 5), v=((-1.4, 1.4), (.38, 1.9)), alpha=151)
    if form == 'illusion':
        # Two silhouettes peel away from one body. Thin paper remains visible
        # along the outer edges while the actor stays in front of the smoke.
        for s in [-1, 1]:
            e('分身', BACK, SMOKE, 'ac8af7', 11, -2, (17, 30), (s*21, 0), (53, 135),
              step=1.23, v=(s*3.4, .7), spin=s*1.2, alpha=181)
            e('雾中残影', BACK, SCYTHE, EDGE, 2, 1, 24, (s*18, 5),
              (171, 172), step=8, rot=s*87, spin=s*2, v=(s*1.9, .23), alpha=129)
            e('蝶符', HIT, SEAL, 'd4affe', 5, 0, (19, 33), (s*41, -16),
              (17, 28), step=2.78, v=(s*1.96, (1.8, 3.8)), acc=(-s*.074, -.073),
              rot=(-47, 47), spin=s*6, alpha=212)
    elif form == 'chain':
        for s in [-1, 1]:
            e('交锁', BACK, BOLT, EDGE, 3, -3, 14, (0, 9), (228, 49),
              step=7, rot=s*41, alpha=178)
            for j in range(4):
                e('锁扣', GROUND, ORBIT, CORE, 1, j*2, 22,
                  (s*(78-j*15), 64-j*14), (34, 17), rot=s*43,
                  v=(-s*.91, -.86), alpha=189)
            e('缚符', HIT, SEAL, 'ffcb85', 3, 0, 29, (s*67, 38),
              (16, 29), step=3, v=(-s*1.62, -2.75), rot=s*26, spin=s*4)
        burst(e, FOIL, EDGE, .74, .12, 6)
    elif form == 'fear':
        e('下压', BACK, INK, EDGE, 2, -8, 23, (0, 58), (245, 109),
          step=6, v=(0, -3.71), rot=-11, alpha=185)
        for s in [-1, 1]:
            e('令符急落', HIT, SEAL, 'ff9164', 6, -7, 18, ((s*39, s*71), 76),
              (19, 36), step=1.63, v=(-s*.43, -4.96), acc=(0, -.39), rot=(-16, 16))
            e('震慑', GROUND, BOLT, EDGE, 2, -4, 15, (s*42, 21),
              (147, 57), step=6, rot=s*77, alpha=194)
        ring(e, .86, delay=5)
    elif form == 'curse':
        e('阵眼', GROUND, ORBIT, EDGE, 2, -8, 31, (0, -25),
          (248, 131), step=9, grow=(-5.7, -2.6), alpha=153)
        for j in range(8):
            a = j*tau/8
            # Accelerate into a spiral, then cast the talismans tangentially.
            e('八门封印', GROUND if sin(a) > .1 else HIT, SEAL, 'ffc583' if j%2 else CORE,
              1, -7, 32, (91*cos(a), 53*sin(a)-9), (19, 36),
              v=(-3.43*cos(a)-2.81*sin(a), -2.14*sin(a)+1.76*cos(a)),
              acc=(.057*cos(a), .046*sin(a)), rot=45*j, spin=6)
        burst(e, FOIL, EDGE, .6, .09, 7)


def martial(p, form):
    e = p.emit
    # Portraits, weapons and the main emblem occupy the centre. Keep the Effekseer
    # accents at the leading edge and the feet, particularly for multi-target casts.
    sides = (-1, 1)
    if form in ('flank', 'twin_arrow', 'letter', 'riders', 'command', 'roar', 'serpent', 'pincer'):
        e('刃口聚辉', TIP, GLOW, EDGE, 2, -31, 17, (0, 0), (56, 56),
          step=6, grow=(-1.8, -1.8), alpha=141)
        for sign in sides:
            e('收锋', TIP, SPARK, CORE, 8, -35, 11, (sign*32, (-9, 9)),
              ((9, 21), 2), step=1.3, v=(-sign*3, 0), rot=(-14, 14), alpha=171)
    else:
        winds(e, SMOKE if form == 'stampede' else SPARK, form in ('twin', 'volley'))
    e('落点', GROUND, GLOW, EDGE, 1, 0, 28, (0, -37), (141, 49), alpha=103)
    if form == 'stampede':
        e('蹄下黄沙', PATH_A, SMOKE, 'e6a062', 22, -18, 28, ((-18, 22), -34),
          (44, 34), step=.79, v=((-2.6, -.7), (.4, 2.1)), spin=(-4, 4), grow=(2, 1.6), alpha=175)
        for j in range(3):
            e('铁骑破阵', BACK, INK, EDGE, 1, -6+j*3, 25, (-26, -32+j*22), (309, 74),
              rot=8+j*4, v=(3, 1.2), alpha=163)
        e('踏石', HIT, ROCK, 'ffbc68', 12, 0, (13, 26), (12, -36),
          ((6, 16), (5, 13)), step=.5, v=((1.4, 6.4), (2, 6.8)),
          acc=(0, -.51), rot=(-90, 90), spin=(-16, 16))
    elif form == 'riders':
        # The horse's mane streams back. Its hoof prints roll forwards under it.
        e('飞鬃', PATH_A, SPARK, 'c0f3ff', 28, -18, (9, 17), ((-20, 6), (14, 53)),
          ((18, 52), (1.5, 3)), step=.62, v=((-4.4, -2), (.3, 2)), rot=(-18, 1), alpha=184)
        e('蹄风', PATH_A, WAVE, EDGE, 4, -15, 16, (0, -36), (26, 12),
          step=4.5, grow=(6.4, 2), alpha=156)
        for j in range(3):
            e('白练', BACK, SCYTHE, '91dcff', 1, -3+j*3, 19, (-43, j*18-27),
              (208, 160), v=(4, .5), rot=38+j*7, spin=5, grow=(4, 4), alpha=152)
        burst(e, LEAF, 'e1fbff', .86, .22, 7)
    elif form == 'letter':
        e('牵朱墨', PATH_A, SMOKE, 'b91a11', 17, -18, (11, 19), (-8, 1),
          (35, 21), step=1, v=(-1.3, .22), grow=(1.2, .7), spin=(-6, 6), alpha=134)
        e('帛书金屑', PATH_A, FOIL, 'ffbc4b', 20, -18, (11, 23), (0, (-9, 9)),
          ((4, 12), (6, 13)), step=.9, v=((-2, -.3), (1.2, 2.3)), acc=(0, -.29), spin=(-13, 13))
        for sign in sides:
            e('朱印散笺', HIT, SEAL, 'ffc572', 5, 1, (21, 35), (sign*27, -33),
              ((8, 13), (17, 28)), step=1.8, v=((sign*.9, sign*2.8), (2.3, 6.2)),
              acc=(0, -.32), rot=(-25, 25), spin=(-6, 6), alpha=224)
    elif form == 'twin_arrow':
        for layer, delay, color, sign in [(PATH_A, -18, 'c6ff8d', 1), (PATH_B, -13, 'ffd761', -1)]:
            e('两弧分色', layer, SPARK, color, 16, delay, 9, (-5, 0),
              ((12, 39), 3), step=-delay/16, v=(-1.6, sign*.44), alpha=182)
            e('离弦风眼', TIP, WAVE, color, 1, delay, 8, (0, 0),
              (9, 25), grow=(3.2, 7.2), alpha=157)
            e('穿甲', HIT, SPARK, color, 8, 0, 15, (16, sign*7), ((16, 61), (2, 5)),
              v=((2.8, 8.2), (sign*.8, sign*3.4)), step=.53, rot=sign*15, alpha=204)
        burst(e, LEAF, EDGE, .8, .22, 6)
    elif form == 'volley':
        # Follow the real projectile count, including Huang Zhong's single arrow.
        e('箭羽', PATH_A, LEAF, CORE, 15, -17, (8, 17), (0, 0), (15, 5),
          step=1.08, v=(-1.1, -.26), spin=(-7, 7), alpha=185)
        e('破土', GROUND, SMOKE, 'd49050', 8, 0, 22, ((-28, 25), -34), (40, 23),
          step=1.2, v=((-2, 2), .76), grow=(2.3, 1.4), alpha=177)
        e('箭镞飞砂', HIT, SPARK, EDGE, 19, 0, (9, 22), ((-26, 26), -34),
          ((9, 22), 3), step=.4, v=((-3.4, 2.8), (1.7, 5.3)), acc=(0, -.36), rot=(40, 135))
    elif form == 'flank':
        for layer, sign in [(PATH_A, 1), (PATH_B, -1)]:
            e('翼尖冰羽', layer, LEAF, 'b7ecff', 17, -18, (11, 21), (0, 0),
              ((11, 21), (3, 6)), step=1, v=((-2.4, -.44), (sign*.7, sign*2.4)),
              rot=(-37, 37), spin=sign*4, alpha=202)
            for j in range(4):
                e('合翼', BACK, SPARK, EDGE, 1, -8+j, 13, (-18-j*8, sign*(86-j*7)),
                  (134-j*13, 5), v=(3.3, -sign*9.5), rot=-sign*(57-j*6), alpha=141)
            e('冰棱', HIT, FOIL, '8ae2ff', 13, 0, (15, 29), (sign*21, 0),
              ((6, 16), (6, 12)), step=.56, v=((sign*1.7, sign*5.3), (.8, 5.9)),
              acc=(0, -.4), spin=(-12, 12))
    elif form == 'pincer':
        for layer, sign in [(PATH_A, -1), (PATH_B, 1)]:
            e('盾锋对合', layer, SPARK, EDGE, 16, -18, 9, (0, (-29, 29)),
              ((17, 46), 3), step=1.07, v=(sign*1.4, 0), rot=(-23, 23), alpha=164)
            e('赤刃', BACK, SCYTHE, EDGE, 1, -12, 18, (sign*47, 0),
              (137, 118), v=(-sign*6, 0), rot=sign*90, alpha=177)
            e('合刃飞金', HIT, SPARK, 'ffba49', 12, 0, (10, 18), (0, sign*11),
              (3, (11, 32)), step=.5, v=((-2, 2), (sign*2.3, sign*6.4)), rot=(-24, 24), alpha=204)
    elif form in ('slash', 'twin', 'sweep'):
        n = dict(slash=1, twin=2, sweep=3)[form]
        for j in range(n):
            a = j*360/n
            e('泼墨', BACK, INK, EDGE, 1, -8+j*2, 23, (0, 0), (286, 82), rot=a-31, alpha=176)
            e('回锋', FRONT, SCYTHE, EDGE, 1, -5+j*2, 22, (0, 0),
              (173, 183), rot=a+23, spin=8, grow=(8, 6), alpha=159)
        burst(e, LEAF if form == 'sweep' else FOIL, EDGE, 1, .25, 9)
    elif form == 'serpent':
        # Seven staggered wakes under the seven existing lance silhouettes.
        for j in range(7):
            bank = (6-j) * (-1 if j%2 else 1)
            e('七路枪风', BACK, SCYTHE, '58b6f9', 1, -5+j*2, 17, (-34, bank*7),
              (96, 161), rot=55+bank*6, spin=4, v=(6.2, bank*.4), alpha=125)
            e('银鳞', HIT, FOIL, CORE, 3, j*2, (13, 25), (32, bank*6), ((5, 13), (6, 14)),
              v=((1.6, 4.7), (1, 3.4)), acc=(0, -.24), spin=(-9, 9), step=1.2)
        e('银枪气旋', PATH_A, DROP, '8fdfff', 33, -18, (8, 14), (0, 0),
          ((5, 9), (6, 15)), step=.53, v=((-2.6, -.42), (-1.3, 1.3)), rot=(66, 110), alpha=175)
    elif form in ('spear', 'thrust'):
        for sign in sides:
            e('穿阵', BACK, SPARK, EDGE, 2, -3, 16, (31, sign*11), (183, 7),
              step=4, rot=sign*8, v=(4.6, sign*.9), alpha=157)
        e('破甲', BACK, WAVE, CORE, 2, 0, 18, (12, 0), (25, 51),
          step=4, grow=(3, 9), v=(4, 0), alpha=113)
        if form == 'spear':
            e('蛇矛焰尾', PATH_A, FIRE, 'ff480f', 17, -10, (7, 14), (-9, 0),
              ((16, 32), (28, 68)), step=.56, rot=(66, 115), alpha=159)
            e('飞烬', HIT, SPARK, 'ffba4e', 24, 0, (17, 29), (14, (-34, -14)),
              ((6, 23), 3), step=.41, v=((.7, 5.2), (1.5, 5.4)), rot=(16, 58), acc=(0, -.15))
        else:
            burst(e, SPARK, CORE, .95, .25, 9)
    elif form == 'roar':
        e('剑鞘火星', PATH_A, SPARK, EDGE, 19, -18, (7, 14), (0, 0),
          ((9, 23), 3), step=.91, v=((-1.5, 1.5), (1.1, 3.4)), rot=(33, 127), alpha=149)
        for j in range(10):
            a = j*tau/10
            # Start at the first ring and shear the gold sparks off tangentially.
            e('虎啸鎏金', BACK, SPARK, 'ffbc55', 6, j%3, (13, 28),
              (78*cos(a), 78*sin(a)), ((12, 41), (2, 4)), step=1.5, rot=j*36+41,
              v=(6.2*cos(a)-4.4*sin(a), 6.2*sin(a)+4.4*cos(a)), acc=(0, -.21), alpha=191)
        e('虎威余震', BACK, WAVE, 'ff682c', 2, 0, 22, (0, 0), (183, 183),
          step=6, grow=(16, 16), alpha=123)
        e('踏地赤尘', GROUND, SMOKE, 'ff5327', 8, 0, 27, ((-23, 23), -31),
          (37, 28), step=.8, v=((-2.9, 2.9), (1, 2.3)), grow=(2, 1), alpha=181)
    elif form == 'command':
        e('金印流苏', PATH_A, FOIL, 'ffbc48', 16, -18, (11, 16), ((-16, 16), -4),
          ((4, 8), (8, 17)), step=.9, v=((-1.6, 1.6), (-2.2, -.7)), spin=(-10, 10), alpha=185)
        # A square stamp under each affected tile, not a circular blow at the caster.
        for j in range(4):
            a = j*tau/4
            e('令印', GROUND, SPARK, 'ffb72e', 1, 0, 22, (29*cos(a), 29*sin(a)),
              (86, 6), rot=j*90+90, v=(.96*cos(a), .96*sin(a)), grow=(2, 0), alpha=190)
        for sign in sides:
            e('金令坠地', GROUND, SPARK, CORE, 5, -8, 11, (sign*31, 87), (3, (38, 81)),
              v=(0, -14), step=.72, alpha=159)
            e('金箔回落', HIT, FOIL, 'ffb531', 10, 0, (17, 34), (sign*31, -28),
              ((5, 11), (7, 15)), step=1.1, v=((sign*.4, sign*1.7), (3.6, 6.8)),
              acc=(0, -.41), rot=(-65, 65), spin=(-12, 12))
    elif form == 'orbit':
        for j in range(8):
            e('八方轮转', BACK, SCYTHE, EDGE, 1, -4+j, 27, (0, 0),
              (152, 152), rot=j*45, spin=5, grow=(7, 7), alpha=129)
            a = j*tau/8
            e('八卦符箓', GROUND, SEAL, EDGE, 1, 0, 34, (46*cos(a), 32*sin(a)),
              (11, 24), v=(-1.68*sin(a), 1.27*cos(a)+.65), rot=j*45, spin=2, alpha=187)
    else:
        raise ValueError(form)


def weapon(p, form):
    # Weapon space follows the direction of the blow. GROUND/HIT only on a confirmed reaction.
    e = p.emit
    shot = form in ('bow', 'bolt', 'stone')
    arc = form in ('blade', 'charge', 'lash', 'other')
    e('弦光' if shot else '蓄力', TIP, GLOW, EDGE, 1, -12, 10, (0, 0), (71, 52), alpha=159)
    if shot:
        e('离弦', TIP, WAVE, CORE, 1, -10, 10, (0, 0), (9, 24), grow=(3, 6), alpha=183)
    if arc:
        for j in range(2 if form == 'lash' else 1):
            e('刃光', FRONT, SCYTHE, EDGE, 1, -9+j*3, 16, (-39, 0),
              (154, 153) if form != 'blade' else (224, 223), rot=161, spin=-9)
    if form in ('charge', 'stone'):
        e('风尘', PATH_A, SMOKE, 'f8bf82', 15, -10, (8, 16), (0, 9),
          (24, 23), step=.68, v=((-2, .2), (.7, 1.8)), grow=(2, 2), alpha=185)
    if form in ('bolt', 'spear'):
        e('穿风', PATH_A, BOLT, EDGE, 5, -9, 7, (0, 0), (68, 21), step=1.6)
    if shot:
        # The renderer stretches each ribbon segment to the local flight speed.
        e('飞羽', PATH_A, GLOW, EDGE, 11, -10, 8, (0, 0), (139, 15),
          step=1, grow=(-3, -1.5), alpha=147 if form != 'stone' else 64)
        e('破风', PATH_A, SPARK, CORE, 10, -10, 7, (0, 0), (102, 4),
          step=1, grow=(-2, -.29), alpha=174 if form != 'stone' else 62)
    else:
        e('拖尾', PATH_A, GLOW, EDGE, 14, -10, 8, (0, 0), (50, 26),
          step=.7, grow=(-3, -2), alpha=117)
    e('锋芒', PATH_A, SPARK, CORE, 16, -10, (5, 10), (0, (-7, 7)), ((7, 31), 2),
      step=.61, v=(-1, (-1.1, 1.1)), rot=(-20, 20))
    e('命中', HIT, GLOW, EDGE, 1, 0, 11, (0, 0), (133, 75), alpha=208)
    e('火星', HIT, SPARK, CORE, 19, 0, (6, 15), (0, 0), ((8, 44), (1.4, 4.3)),
      step=.22, v=((.4, 6), (-4.1, 4.1)), rot=(-48, 48))
    if form in ('stone', 'charge', 'blade'):
        burst(e, ROCK if form != 'blade' else LEAF, EDGE, .73, .36, 8)
        e('震动', GROUND, WAVE, EDGE, 1, 0, 14, (0, 0), (26, 19), grow=(11, 8), alpha=168)
    else:
        e('击穿', HIT, SPARK, EDGE, 1, 0, 10, (7, 0), (161, 14),
          rot=41 if form == 'sword' else 0)
    if form == 'pike':
        e('破甲', HIT, FOIL, 'b8e8ff', 8, 1, (8, 21), (3, 0), (9, 8),
          v=((1, 5), (-3, 4)), acc=(0, -.24), step=.4, spin=(-14, 14))
    if form == 'bow':
        e('落羽', HIT, LEAF, 'c4ef74', 6, 0, 19, (0, 2), (12, 7),
          v=((-2.3, 3), (.8, 4.2)), acc=(0, -.36), step=.65, spin=(-8, 8))
    if form == 'lash':
        e('鞭梢', HIT, BOLT, CORE, 3, 0, 9, (4, 0), (127, 44), rot=(-66, 66), step=2)


def cleave(p):
    e = p.emit
    e('赤焰', PATH_A, FIRE, 'ff4711', 33, 0, 17, (0, 0), (55, 89),
      step=.71, v=((-1.6, .6), (.3, 2.2)), rot=(31, 72))
    e('刀火', TIP, ORBIT, 'ff8c29', 2, -26, 25, (0, 0), (106, 106),
      step=4, grow=(-3.5, -3.5), spin=-9)
    e('飞白', PATH_A, SPARK, CORE, 30, 0, (7, 18), (0, 0),
      ((7, 24), 3), step=.81, v=((-1.4, 1), (-3, 3)), rot=(-40, 40))
    ring(e, .82)
    burst(e, ROCK, 'ffa534', .77, .32, 6)
    e('裂土', GROUND, SMOKE, 'f76c39', 9, 0, 28, (0, -33), (48, 28),
      step=.6, v=((-2, 2), (.6, 2.2)), grow=(2.1, 1.7), spin=(-4, 4), alpha=204)


groups = {
    fire: 'conflagration dragon blast',
    water: 'torrent whirlpool tsunami',
    earth: 'rockfall landslide mud',
    support: 'bloom restore cleanse rebirth granary ward remount banner muster',
    hexes: 'chain fear illusion curse',
    martial: 'stampede riders volley twin_arrow letter slash twin sweep flank pincer spear thrust serpent roar command orbit',
    weapon: 'sword blade spear bow bolt pike charge stone lash other',
}
if __name__ == '__main__':
    for family, names in groups.items():
        for form in names.split():
            base = family == weapon
            p = Project(('attack_' if base else 'cast_') + form, 16 if base else 36, 32 if base else 49)
            family(p, form)
            p.bake()
    from hellfire import hellfire
    from rising_dragon import rising_dragon
    from disguise import disguise
    from phoenix import phoenix
    from red_cliffs import red_cliffs
    from campfire import campfire
    for form, create in [('inferno', hellfire), ('rising_dragon', rising_dragon),
                         ('disguise', disguise), ('phoenix', phoenix),
                         ('red_cliffs', red_cliffs), ('campfire', campfire)]:
        p = Project('cast_' + form, 36, 49)
        create(p)
        p.bake()
    p = Project('cast_cleave', 30, 48)
    cleave(p)
    p.bake()
