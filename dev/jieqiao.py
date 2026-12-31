"""平原至界桥。编辑逐行阵位后运行 python3 dev/jieqiao.py，仅替换敌军编制。"""
from pathlib import Path

BASE = Path(__file__).resolve().parents[1] / '中文剧本/base'
# 各阵按 y: [x, ...] 布置，依次为前军、中军、后军。留空村庄、桥面、宝物和突破点。
LINES = {
    4: [
        (16, '林口刀盾队', {1:[13,14], 2:[11,12,14], 3:[11,13,15],
            4:[10,11,12,14,15], 5:[10,12,13,15], 6:[10,11,12,14], 7:[10,11,12], 8:[10,11]}),
        (11, '村西长枪队', {1:[4,5], 2:[5,6], 3:[5,7,8,9], 4:[6,7,8,9],
            5:[5,6,8,9], 6:[5,6,8,9], 7:[6,7,9], 8:[5,7,8,9], 9:[6]}),
        (6, '帅旗亲卫队', {0:[0,2], 1:[0,1,3], 2:[0,2,3,4], 3:[0,1,3,4],
            4:[1,2,4], 5:[0,2,3,4], 6:[0,1,3,4], 7:[1,2,4], 8:[2,4], 9:[3]}),
    ],
    6: [
        (19, '东道刀盾队', {0:[12,13], 1:[13,14,15], 2:[14,15], 3:[13,15,16],
            4:[13,14,16,17], 5:[13,15,16,18], 6:[14,15,17], 7:[15,16,17], 8:[15,16]}),
        (14, '双桥长枪队', {0:[9,10], 1:[9,11,12], 2:[8,9,10,12,13], 3:[9,10,11,12],
            4:[9,10,12], 7:[8], 8:[6,7,8,10,11], 9:[6,7,9,11,12]}),
        (8, '围城亲卫队', {0:[7,8], 1:[7,8], 2:[7], 3:[0,2,4,5,6,7,8],
            4:[0,1,2,3,4,6,7], 5:[0,1,3,4,5], 6:[1,2,4,5], 7:[1,2]}),
    ],
    11: [
        (21, '东岸刀盾队', {2:[16,17,19], 3:[16,18,20], 4:[16,17,19,20],
            5:[16,18,19], 6:[16,17,19,20], 7:[16,18], 8:[16,17,19,20],
            9:[16,18,19], 10:[17,19], 11:[17,18]}),
        (15, '桥西长枪队', {3:[7,9], 4:[8,9,10], 5:[8,10], 6:[8,9,10,11,12],
            7:[7,9,11,12], 8:[8,9,10,12], 9:[7,8,10,12], 10:[8,9,11,12],
            11:[9,10,11], 12:[10]}),
        (9, '先登锐士队', {4:[3,5], 5:[1,3,4,6], 6:[0,2,4,5,6], 7:[1,3,5,6],
            8:[0,2,3,4,6,7], 9:[0,2,4,5,6], 10:[0,1,2,5,6], 11:[2,4,6]}),
    ],
    13: [
        (4, '崖口刀盾队', {1:[7,8], 2:[7,9,10], 3:[7,9,11,12],
            4:[7,8,12,13,14], 5:[7,8,11,12,14,15], 6:[8,10,12,13,15,16],
            7:[10,12,14,16]}),
        (7, '坡下长枪队', {8:[13,14,16,17], 9:[14,15,16], 10:[10,11,13,15,16,17],
            11:[10,12,13,14,16], 12:[9,10,12,14,15], 13:[9,11,12,14],
            14:[10,11,13], 15:[11,12]}),
        (10, '西营亲卫队', {8:[2,4], 9:[1,3,5,7], 10:[2,4,6,8], 11:[1,3,5,7,9],
            12:[3,5,7], 13:[4,6,8], 14:[3,4,6,8], 15:[4,5,6,7],
            16:[4,5,7], 17:[5,9]}),
    ],
    15: [
        (5, '河湾刀盾队', {13:[5,6], 14:[7], 15:[6,7], 16:[4,6,7,9],
            17:[5,6,8,10],18:[5,7,9,10,11],19:[5,6,8,9,11],
            20:[6,7,9,10],21:[9,11],22:[10]}),
        (11, '南寨长枪队', {17:[12,13],18:[12,13,14,15],19:[12,13,15,16,18],
            20:[12,14,15,16,17,18],21:[12,13,14,15,17,18],
            22:[12,13,14,16,17,18],23:[13,15,17]}),
        (18, '东营亲卫队', {11:[23,25],12:[22,24,26],13:[21,23,25,27],
            14:[22,24,26,27],15:[21,23,25,26,28],16:[21,22,24,25,27],
            17:[20,22,24,26],18:[20,21,23,25],19:[19,21,23],20:[20,22]}),
        (24, '粮道护军', {0:[25,28],1:[24,26,28,30],2:[25,27,29],
            3:[26,28,30],4:[27,29],6:[26,28,29],7:[23,25,27],8:[24,26]}),
    ],
}
COMMANDERS = {4:'feng_ji', 6:'chunyu_qiong', 11:'qu_yi', 13:'zhang_he', 15:'yuan_shao'}
OFFICERS = {
    4: {(0,2):('feng_ji','short_infantry')},
    6: {(1,4):('chunyu_qiong','light_cavalry')},
    11: {(2,10):('qu_yi','light_cavalry')},
    13: {(5,17):('zhang_he','light_cavalry'), (6,15):('yan_liang','light_cavalry'),
         (4,14):('gao_lan','archer'), (12,6):('shen_pei','short_infantry'),
         (11,14):('feng_ji','short_infantry')},
    15: {(4,16):('wen_chou','light_cavalry'), (7,20):('ju_shou','archer'),
         (15,23):('chen_lin','supply'), (16,22):('jiao_chu','archer'),
         (25,15):('yuan_shao','short_infantry'), (26,15):('tian_feng','archer'),
         (28,3):('guo_tu','short_infantry')},
}
# 清河、巨鹿两条来路的敌将分别留在东营和南寨。
WINGS = {
    '': {(9,18):('gao_lan','archer'), (12,19):('feng_ji','short_infantry'),
         (23,19):('zhang_he','light_cavalry'), (25,18):('yan_liang','light_cavalry'),
         (24,16):('shen_pei','short_infantry')},
    '_f133': {(9,18):('zhang_nan','archer'), (25,18):('qu_yi','light_cavalry'),
              (24,16):('chen_zhen','short_infantry'), (25,16):('xu_you','band')},
}
# 留守分队的中心和起始格。守兵只能在中心三格内接战，避免全军被引走。
POSTS = {
    4: {(7,6):[(6,4),(7,7),(8,6),(6,6)], (0,2):[(1,3),(2,2)]},
    6: {(1,3):[(0,4),(2,3),(2,4),(1,5)], (8,8):[(7,8),(8,8),(8,7)]},
    11: {(12,8):[(11,7),(12,7),(12,8),(12,9),(9,8)], (2,10):[(2,9),(1,10)]},
    13: {(0,10):[(1,9),(2,10),(1,11)], (12,11):[(12,11),(11,10),(12,12)]},
    15: {(15,22):[(15,21),(14,22),(16,22),(15,23),(17,21)],
         (25,15):[(26,15),(24,14),(26,14),(24,16),(25,16),(23,15),(25,13),(27,16)],
         (27,1):[(26,1),(28,1),(27,2),(28,3)], (28,5):[(27,4),(29,4),(28,6),(29,6)]},
}
ARCHERS = {
    4: {(11,3),(12,6),(6,4),(7,8),(1,3),(3,6)},
    6: {(13,3),(14,6),(9,2),(8,8),(0,4),(4,5)},
    11: {(16,4),(16,9),(9,6),(9,8),(9,10),(2,9),(5,7),(4,11)},
    13: {(11,3),(13,6),(16,7),(12,11),(12,13),(4,10),(3,12),(9,17)},
    15: {(25,13),(27,16),(8,17),(9,20),(10,18),(14,18),(14,20),(17,21),(22,14),(24,14),
         (23,18),(26,17),(26,1),(29,4),(26,6),(25,7)},
}
RIDERS = {
    4: {(10,8),(11,8),(7,7),(8,8),(2,4),(3,5)},
    6: {(15,6),(15,7),(11,9),(7,9),(5,3),(7,4)},
    11: {(17,6),(17,8),(10,6),(11,10),(3,8),(5,9),(5,10),(6,10)},
    13: {(14,5),(15,6),(13,10),(10,14),(3,9),(5,11),(4,15),(7,15)},
    15: {(19,19),(21,18),(22,17),(24,17),(7,16),(10,17),(8,19),(13,19),(16,20),(18,21),(17,22),(20,18),
         (21,19),(22,20),(22,16),(23,13),(26,8),(28,6)},
}
TAGS = {6:{(4,6):'person_257',(5,6):'person_310'},
        13:{(7,16):'person_257',(9,17):'person_274',(4,16):'person_348'}}
RESERVES = {
    4: ('grove', [(16,3),(17,3),(17,4),(18,4)]),
    6: ('south', [(5,10),(7,10),(9,10),(11,10)]),
    11: ('original_4', [(14,0),(13,1),(15,0),(16,0),(15,1),(17,1)]),
    13: ('original_4', [(2,0),(1,1),(0,2),(0,0),(0,1),(1,0)]),
    15: ('south_riders', [(9,23),(10,23),(11,23),(12,23),(9,22),(11,22),(10,21),(11,20)]),
}


def formation(n, suffix=''):
    occupied = set()
    officers = dict(OFFICERS[n])
    if n == 15:
        officers.update(WINGS[suffix])
    archers = ARCHERS[n].copy()
    if suffix == '_f133':
        # 巨鹿来路没有张郃、颜良的双骑，以麴义的先登弓阵封住南寨和东营。
        archers.update({(12,19),(17,23),(21,15),(24,12)})
    posts = {p:home for home,points in POSTS[n].items() for p in points}
    maps = (BASE/'maps/original.toml').read_text()
    map_id = {4:'02', 6:'03', 11:'05', 13:'04', 15:'06'}[n]
    terrain = maps.split(f'id = "hexz_{map_id}"')[1].split("rows = '''")[1].split("'''")[0].strip().splitlines()
    base = {4:9,6:9,11:12,13:12,15:15}[n]
    out = []
    def unit(pos, zone, name, alert=None, group=None):
        x,y = pos
        assert pos not in occupied and terrain[y][x] in '017bd', (n,pos,terrain[y][x])
        occupied.add(pos)
        boss = False
        if pos in officers:
            who,cls = officers[pos]
            boss = who == COMMANDERS[n]
            label = f'officer = "{who}"'
            level = base + (4 if boss else 1)
        else:
            cls = 'gate_picket' if zone == 0 else 'gate_guard'
            if pos in archers:
                cls,name = 'archer','伏弓队'
            if pos in RIDERS[n] or group == 'south_riders' or (n == 13 and group and x == 2):
                assert terrain[y][x] != '1', (n,pos)
                cls,name = 'gate_elite','冀州骑队'
            label = f'name = "{name}"\nstats = [{47+zone*8}, 36, {44+zone*9}]'
            level = base + zone
        active = group or (n == 13 and pos in {(12,6),(10,6),(11,5),(12,5)})
        if n == 15 and pos in {(6,16),(6,17),(7,16),(7,20),(9,18)}:
            active = True
        mode = 'guard' if pos in posts else 'aggressive' if active else 'hold'
        lines = ['[[units]]', 'side = "enemy"', label, f'class = "{cls}"',
                 f'level = {level}', f'pos = [{x}, {y}]', f'ai = "{mode}"']
        if boss:
            lines.append('commander = true')
        elif pos in posts:
            hx,hy = posts[pos]
            assert abs(x-hx)+abs(y-hy) <= 3
            lines.append(f'ai_pos = [{hx}, {hy}]')
        elif not active:
            lines.append(f'ai_pos = {[10,alert] if n == 13 else [alert,y]}')
        if pos in TAGS.get(n,{}):
            lines.append(f'tag = "{TAGS[n][pos]}"')
        if group:
            lines.append(f'group = "{group}"')
        out.append('\n'.join(lines)+'\n')

    for zone,(alert,name,rows) in enumerate(LINES[n]):
        size = sum(map(len,rows.values()))
        sizes = [30,32,36,22] if n == 15 else [26,28,30] if n in (4,6) else [30,32,34]
        assert size == sizes[zone], (n,zone,size)
        out.append(f'# {name} · {size} 队')
        for y,xs in rows.items():
            for x in xs:
                unit((x,y),zone,name,alert)
    assert sum(who == COMMANDERS[n] for who, _ in officers.values()) == 1
    assert set(officers) | archers | RIDERS[n] | set(TAGS.get(n,{})) | set(posts) <= occupied
    group, reinforcements = RESERVES[n]
    out.append('# 剧情伏兵')
    for i,p in enumerate(reinforcements):
        unit(p,1,'截道伏兵队',group='north' if n == 11 and i >= 3 else group)
    return '\n'.join(out)


if __name__ == '__main__':
    for n,suffix in [(k,'') for k in LINES] + [(15,'_f133')]:
        path = BASE/f'battles/c1_s0_b{n}{suffix}.toml'
        old = path.read_text()
        header = old.split('# 军阵起')[0].split('[[units]]\nside = "enemy"')[0]
        events = old[old.index('[[victory]]'):]
        path.write_text(header+'# 军阵起 · 由 dev/jieqiao.py 生成\n'+formation(n,suffix)+'\n'+events)
