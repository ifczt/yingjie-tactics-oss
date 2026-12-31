"""Create the three editable Effekseer projects and bake them with the official CLI + SDK."""
import os
from pathlib import Path
import subprocess
from xml.etree import ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
work = ROOT / '.dev/efk'
out = ROOT / 'crates/hero-game/src/performance/magic/effekseer'
editor = os.environ.get('EFFEKSEER', str(work / 'tool/Effekseer'))
BACK, FRONT, CASTER, TIP, PATH_A, PATH_B = range(6)
SMOKE, FIRE, ROCK, SPARK, ORBIT, SCYTHE, BOLT, WAVE, GLOW, SPIKE, INK = range(11)


def field(node, name, value):
    child = ET.SubElement(node, name)
    if isinstance(value, dict):
        for key, val in value.items():
            field(child, key, val)
    else:
        child.text = str(value)
    return child


def span(x):
    a, b = sorted(x) if isinstance(x, tuple) else (x, x)
    return dict(Center=(a + b) / 2, Min=a, Max=b)


def vec(*values):
    return {axis: span(v) for axis, v in zip('XYZ', values)}


def pva(name, start, velocity, accel):
    return dict(Type=1, PVA={name: vec(*start), 'Velocity': vec(*velocity),
                             'Acceleration': vec(*accel)})


class Project:
    def __init__(self, name, lead, tail):
        self.name, self.lead, self.frames = name, lead, lead + tail
        self.tree = ET.Element('EffekseerProject')
        self.nodes = field(self.tree, 'Root', dict(Name='Root', Children={})).find('Children')

    def emit(self, name, anchor, brush, color, n, delay, life, pos, size, *,
             step=0, v=(0, 0), acc=(0, 0), grow=(0, 0), rot=0, spin=0, alpha=255):
        # EF 1.30 XML is imported by the 1.80 editor. All three axes use PVA.
        # X/Y in 1/100 tile, Y upwards. Fractional Z gives each instance a stable noise phase.
        tag = 16 * anchor + brush
        rgb = dict(zip('RGBA', [*bytes.fromhex(color), alpha]))
        field(self.nodes, 'Node', dict(
            CommonValues=dict(MaxGeneration=dict(Value=n), Life=span(life),
                              GenerationTime=span(step), GenerationTimeOffset=span(delay + self.lead)),
            LocationValues=pva('Location', (*pos, (tag+.01, tag+.99)), v, acc),
            RotationValues=pva('Rotation', (0, 0, rot), (0, 0, spin), ()),
            ScalingValues=pva('Scale', (*size, 1), grow, ()),
            DrawingValues=dict(Type=2, Sprite=dict(Billboard=2, ColorAll=0, ColorAll_Fixed=rgb)),
            Name=name, Children={}))

    def bake(self):
        for k, v in dict(ToolVersion='1.30', Version=3, StartFrame=0, EndFrame=self.frames,
                         IsLoop='True').items():
            field(self.tree, k, v)
        src = work / (self.name + '.efkproj')
        ET.indent(self.tree)
        ET.ElementTree(self.tree).write(src, encoding='utf-8', xml_declaration=True)
        binary = src.with_suffix('.efk')
        binary.unlink(missing_ok=True)
        subprocess.run([editor, '-cui', '-in', src, '-m', '1', '-e', binary,
                        '-o', src.with_suffix('.efkefc')], check=True)
        subprocess.run([work / 'bake', binary, out / (self.name + '.bin'), str(self.frames)], check=True)


def mountain():
    p = Project('crescent', 58, 50)
    e = p.emit
    e('马蹄墨浪', CASTER, SMOKE, 'a63218', 12, -50, (15, 30), ((-43, 7), -38),
      (43, 29), step=3, v=((-3, -.4), (.4, 1.3)), grow=(3, 1.5), spin=(-3, 3), alpha=185)
    e('刀背金轮', TIP, ORBIT, 'ff8b19', 2, -44, 31, (0, 0), (122, 122),
      grow=(-2.9, -2.9), step=5, spin=(-9, 9), alpha=132)
    e('断岳飞白', BACK, INK, 'ff3605', 1, -13, 30, (-124, 71), (429, 156), rot=-33)
    e('刃口流火', PATH_A, FIRE, 'ff4916', 34, -13, (7, 15), ((-8, 6), (-8, 8)),
      ((23, 49), (47, 92)), step=.41, rot=(36, 71), v=((-1, 1.5), (.6, 2.6)), alpha=161)
    e('地火', BACK, GLOW, 'ff4711', 1, 0, 39, (9, -41), (344, 106), alpha=210)
    e('裂地环', BACK, WAVE, 'ff9725', 1, 0, 21, (4, -42), (37, 14), grow=(22, 6.1), alpha=185)
    for s in [-1, 1]:
        e('碎岩后的赤尘', BACK, SMOKE, 'eb6626', 12, 0, (23, 40), (s*12, -32),
          ((32, 64), (30, 54)), step=.48, v=((2*s, 6*s), (.4, 3.3)),
          grow=(2.6, 2), rot=(-45, 45), spin=(-4, 4), alpha=232)
        e('砂砾金棱', FRONT, ROCK, 'ffb037', 18, 0, (15, 32), (s*12, -36),
          ((7, 21), (7, 24)), step=.25, v=((1.8*s, 6.1*s), (3.7, 10.8)),
          acc=(0, -.54), rot=(-170, 170), spin=(-15, 15))
        e('斜掠火线', FRONT, SPARK, 'ffad34', 23, 0, (10, 22), (s*9, -35),
          ((12, 59), (1, 4)), step=.24, v=((3*s, 10*s), (1, 6)),
          acc=(0, -.24), rot=(s*7, s*38))
        for j in range(4):
            e('断层石笋', BACK, SPIKE, 'ff6830', 1, j*2, 30-j*2, (s*(28+j*21), -43),
              (43-j*4, 184-j*27), rot=-s*(17+12*j))
        e('贴地墨屑', FRONT, SMOKE, 'c33c11', 6, 2, (19, 34), (s*22, -44),
          (49, 23), step=1, v=((2*s, 5*s), (0, .8)), grow=(2.6, .9), alpha=181)
    e('余烬', FRONT, SPARK, 'ffc748', 40, 3, (15, 30), ((-85, 93), (-40, 3)),
      ((2, 8), (1, 3)), step=.39, v=((-1.9, 2.4), (1.2, 4.4)), rot=(45, 115))
    p.bake()


def peerless():
    p = Project('peerless', 64, 64)
    e = p.emit
    e('煞气', CASTER, SMOKE, 'a42ae9', 24, -60, (27, 41), ((-42, 38), -32),
      ((32, 71), (45, 88)), step=1.5, v=((-1.7, .1), (1.1, 3.6)), spin=(-5, 5), alpha=212)
    e('缠戟雷火', TIP, BOLT, 'd582ff', 8, -55, 15, (0, 0), (91, 48),
      step=4, rot=(-180, 180), spin=(-4, 4))
    for anchor, s in [(PATH_A, -1), (PATH_B, 1)]:
        e('双月尾焰', anchor, FIRE, 'a34bff', 46, -28, (7, 17), ((-5, 5), (-7, 7)),
          ((21, 46), (56, 90)), step=.58, v=((-1.7, .6), (-.7, 1.6)), rot=(56, 115), alpha=225)
        e('双弧电花', anchor, SPARK, 'fad2ff', 35, -28, (7, 18), (0, 0),
          ((5, 26), (1, 2)), step=.78, v=((-4, .4), (s, s*4)), rot=(-45, 45))
    e('紫霆', BACK, BOLT, 'b75aff', 3, -10, 14, (8, 86), (226, 150),
      step=6, rot=(73, 106), alpha=202)
    e('戟落紫焰', BACK, GLOW, '500ab1', 1, 0, 34, (0, 0), (444, 316), alpha=170)
    e('震地波', BACK, WAVE, 'ca77ff', 1, 0, 25, (0, -18), (56, 35), grow=(19, 13), alpha=147)
    for j in range(4):
        e('回旋月刃', BACK, SCYTHE, '9937fa' if j%2 else 'ff3448', 1, 0, 33, (0, 0),
          (130, 130), grow=(12, 12), rot=90*j, spin=5, alpha=207)
        e('地脉奔雷', BACK, BOLT, 'b562ff', 2, 7, 14, [(98,0),(0,94),(-98,0),(0,-94)][j],
          (196, 58), step=4.1, rot=90*j)
    for s in [-1,1]:
        e('裂空', FRONT, SCYTHE, 'c560ff', 1, -4, 21, (0, 0), (165, 204),
          grow=(10, 9), rot=80*s, spin=7, alpha=177)
        e('戟风', FRONT, SPARK, 'ffb6fb', 34, 1, (16, 33), (s*25, 0),
          ((4, 27), (1.4, 3.6)), step=.25, v=((2*s, 7*s), (-5, 5)), rot=(-42, 42))
    e('雷云余辉', BACK, SMOKE, '9623d3', 25, 2, (23, 47), ((-47, 47), -11),
      ((38, 76), (26, 71)), step=.57, v=((-4, 4), (-2, 3)), grow=(1.9, 2.1), spin=(-5, 5), alpha=185)
    p.bake()


def inferno():
    p = Project('scorch', 36, 49)
    e = p.emit
    e('扇尖流火', TIP, ORBIT, 'ff7121', 2, -35, 17, (0, 0), (88, 88),
      grow=(-3.4, -3.4), step=3, spin=12)
    e('飞火', PATH_A, FIRE, 'ff7519', 25, -17, (6, 12), ((-8, 8), (-5, 7)),
      ((16, 32), (24, 50)), step=.63, v=((-1.2, -.4), (.3, 1.6)), rot=(36, 90))
    e('火种', BACK, ORBIT, 'ff5617', 1, -17, 29, (0, -40), (85, 32),
      grow=(6, 2.1))
    e('焦土', BACK, GLOW, 'ff310b', 1, -9, 54, (0, -33), (283, 106))
    e('火柱背光', BACK, GLOW, 'ff5c05', 1, -3, 36, (0, 30), (255, 286), alpha=121)
    e('浓烟', BACK, SMOKE, '962704', 18, 1, (24, 34), ((-29, 27), (16, 48)),
      ((42, 77), (49, 81)), step=.82, v=((-1.4, 2), (1.8, 3.5)), grow=(2.2, 2.1), spin=(-3, 3), alpha=242)
    e('冲天', BACK, FIRE, 'ff3707', 12, -4, (14, 28), ((-36, 36), (6, 27)),
      ((51, 105), (136, 222)), step=1.6, v=((-1, 1), (.6, 2.4)), rot=(-17, 17), alpha=203)
    for s in [-1,1]:
        e('火旋风', BACK, SCYTHE, 'ff510a', 1, -3, 28, (0, 13), (140, 208),
          grow=(4, 5), rot=90*s, spin=-3*s, alpha=195)
        e('卷焰', FRONT, FIRE, 'ff5e04', 8, -2, (14, 24), ((29*s, 53*s), -18),
          ((33, 69), (62, 135)), step=2.5, v=((s*.6, s*1.6), (.8, 2.4)), rot=(-s*26, s*15), alpha=194)
        e('炸裂', FRONT, SPARK, 'ff9e21', 24, 0, (12, 28), (s*22, -34),
          ((8, 33), (1, 3)), step=.28, v=((s*1, s*6.6), (1, 8)), rot=(s*17, s*83), acc=(0, -.22))
    e('火线', FRONT, WAVE, 'ff8113', 1, 0, 19, (0, -42), (50, 22), grow=(14, 4), alpha=156)
    e('残焰', FRONT, FIRE, 'ff960b', 12, 5, (12, 21), ((-56, 56), -34),
      ((27, 55), (28, 66)), step=2.1, v=((-1, 1), (0, 1)), alpha=194)
    e('灰烬', FRONT, SPARK, 'ffb329', 63, -8, (11, 26), ((-67, 67), (-29, 53)),
      ((3, 10), (1.1, 3.5)), step=.57, v=((-1.6, 1.6), (2.1, 5.6)), rot=(49, 126), spin=(-5, 5))
    p.bake()


if __name__ == '__main__':
    out.mkdir(exist_ok=True)
    mountain()
    peerless()
    inferno()
