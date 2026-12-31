"""Two painted masks swap sides, reveal two sets of doubles, then shed their seals."""
from author import Project, BACK, FRONT, CASTER, TIP, SMOKE, ORBIT, SPARK, GLOW
from battle import GROUND, HIT, SEAL, FOIL


def disguise(p):
    e = p.emit
    e('暗场', CASTER, SMOKE, '632cbf', 11, -35, (13, 25), ((-28, 28), -38),
      (49, 38), step=1.41, v=((-1.25, .46), (.52, 1.7)), grow=(1.8, .86),
      spin=(-5, 5), alpha=149)
    e('朱笔', TIP, SEAL, 'ffcf7d', 5, -33, 15, (0, 0), (15, 28),
      step=3.14, rot=(-56, 51), spin=(-8, 8), v=((-.78, .55), (1.4, 2.76)), alpha=211)
    e('翻面', TIP, ORBIT, 'b672ff', 1, -32, 19, (0, 0), (105, 105),
      grow=(-4.7, -4.7), spin=8, alpha=181)
    e('落印', GROUND, ORBIT, 'c397ff', 1, -4, 34, (0, -39), (52, 21),
      grow=(3.62, 1.45), alpha=161)
    for s, ink, gold in [(-1, '2cbbdd', 'aaf7ff'), (1, 'ee4425', 'ffcf68')]:
        # The main effect is scaled by the rank. Its final location matches the
        # mask in disguise.rs, while the lower smoke follows each affected unit.
        e('换面曳光', BACK, SPARK, gold, 14, -16, (7, 14), (-s*58, (57, 75)),
          ((16, 48), (1.5, 3)), v=(s*9.21, (1.5, 3.7)), acc=(0, -.15),
          rot=s*15, step=.39, alpha=204)
        e('面后流霞', BACK, GLOW, ink, 1, -6, 40, (s*111, 99), (162, 141), alpha=178)
        e('勾脸云烟', BACK, SMOKE, ink, 13, -6, (17, 32), (s*102, 79),
          ((43, 66), (36, 58)), step=1.24, v=((s*.46, s*2.35), (.12, 2.03)),
          grow=(1.24, 1.48), spin=(-4, 4), alpha=209)
        e('飞符', FRONT, SEAL, gold, 6, 0, (22, 33), (s*145, 82),
          ((12, 18), (22, 29)), step=2.43, rot=(-40, 40), spin=s*7,
          v=((s*.2, s*2.5), (1.05, 2.49)), acc=(-s*.041, -.31), alpha=224)
        e('碎金', FRONT, FOIL, gold, 16, 11, (15, 26), ((s*91, s*137), 91),
          ((5, 13), (7, 18)), step=1.01, rot=(-62, 62), spin=(-14, 14),
          v=((s*.48, s*4.15), (-1.1, 2.71)), acc=(0, -.29))
        e('分身水袖', GROUND, SMOKE, ink, 9, -2, (16, 29), (s*26, -28),
          (61, 86), step=1.34, v=((s*2.04, s*4.78), (1.13, 2.27)),
          grow=(.74, 1.16), spin=s*2.14, alpha=167)
        e('脚边符灰', HIT, SPARK, gold, 6, 1, (11, 18), (s*31, -34),
          ((6, 16), (1.6, 3)), step=1.54, rot=s*23,
          v=((s*1.74, s*5.36), (.4, 1.71)), acc=(0, -.19))
        e('收魂纸', HIT, SEAL, 'd2a2ff', 2, 9, (23, 31), (s*79, -27),
          (14, 24), step=5, v=(-s*1.53, (1.41, 2.49)), rot=s*24, spin=-s*5, alpha=195)


if __name__ == '__main__':
    project = Project('cast_disguise', 36, 49)
    disguise(project)
    project.bake()
