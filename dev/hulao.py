"""调整虎牢关后运行 python3 dev/hulao.py，同步四条援军路线。"""
from pathlib import Path
import re

# 从南向北。每区按纵坐标列出各行的横坐标，留出村庄、宝物和桥头合围位。
LINES = [
    (18, 3, "虎牢前哨", "gate_picket", {
        16: [4, 6, 8, 9, 10, 11, 13, 15],
        15: [5, 7, 8, 9, 10, 12, 13, 14],
        14: [4, 6, 7, 9, 11, 12, 14, 15],
    }),
    (14, 5, "虎牢枪卫", "gate_guard", {
        13: [3, 5, 7, 9, 11, 13],
        12: [2, 4, 6, 8, 10, 12, 14],
        11: [1, 3, 5, 7, 9, 10, 12],
        10: [2, 4, 6, 8, 10, 12],
    }),
    (10, 7, "陷阵锐士", "gate_guard", {
        9: [2, 4, 6, 8, 10, 11],
        8: [3, 5, 6, 7, 9, 10],
        7: [2, 3, 4, 6, 8, 10, 11],
        6: [3, 5, 7, 9],
        5: [2, 3, 4, 6, 8, 9, 10],
    }),
]
GENERALS = {
    (10, 11): ("wei_xu", "short_infantry"),
    (3, 7): ("zhang_liao", "short_infantry"),
    (6, 8): ("hou_cheng", "light_cavalry"),
    (10, 8): ("song_xian", "archer"),
    (6, 5): ("lu_bu", "light_cavalry"),
}
ARCHERS = {(9, 14), (14, 14), (5, 11), (10, 10), (4, 7)}


def formation():
    units = []
    for zone, (alert, level, name, kind, rows) in enumerate(LINES):
        slots = [(x, y) for y, xs in rows.items() for x in xs]
        assert len(slots) == (24, 26, 30)[zone]
        for x, y in slots:
            boss = (x, y) == (6, 5)
            if (x, y) in GENERALS:
                who, cls = GENERALS[x, y]
                role = f'officer = "{who}"'
            else:
                cls = "archer" if (x, y) in ARCHERS else kind
                if (x, y) in {(2, 5), (3, 5), (9, 5), (10, 5)}:
                    cls = "gate_elite"
                label = {"archer": "弓兵队", "gate_elite": "并州铁骑"}.get(cls, name)
                role = f'name = "{label}"\nstats = [{42+zone*10}, 30, {40+zone*10}]'
            units.append(f'''[[units]]
side = "enemy"
{role}
class = "{cls}"
level = {6 if boss else level}
pos = [{x}, {y}]
ai = "hold"
ai_pos = [6, {alert}]
commander = {str(boss).lower()}
''' + ('tag = "hulao_lu_bu"\n' if boss else ''))
    return '\n'.join(units)


def duels(roster):
    # 三英合围优先。张飞主动贴身的判定在移动时处理，吕布冲近则等敌军阶段再挑将。
    entries = ['''[[events]]
trigger = { type = "surrounded", target = "lu_bu", by = ["liu_bei", "guan_yu", "zhang_fei"] }
actions = [
    { type = "drama", scene = "orig_c0_s0_b7_3" },
    { type = "level_up", target = "zhang_fei", amount = 1 },
    { type = "drama", scene = "orig_c0_s0_b7_3_2" },
    { type = "move_unit", target = "lu_bu", to = [6, 0] },
    { type = "retreat", target = "lu_bu" },
    { type = "set_flag", flag = "orig_c0_s0_b7_ended", value = 1 },
    { type = "victory" },
]
''']
    for who in ['zhang_fei', 'guan_yu', 'liu_bei', *roster]:
        entries.append(f'''[[events]]
trigger = {{ type = "surrounded", target = "lu_bu", by = ["{who}"], side = "enemy" }}
actions = [
    {{ type = "drama", scene = "hulao_vs_{who}" }},
    {{ type = "retreat", target = "{who}" }},
]
''')
    return '\n'.join(entries)


def update(path):
    old = path.read_text()
    head = old[:old.index('[[units]]\nside = "enemy"')]
    head = re.sub(r'(?m)^objective = .*', 'objective = "攻下虎牢关"', head)
    head = re.sub(r'(?m)^victory = .*\n', '', head)
    head = re.sub(r'(?m)^defeat = .*', 'victory = []\ndefeat = [{ type = "unit_retreated", target = "guan_yu" }, { type = "unit_retreated", target = "zhang_fei" }]', head)
    allies = re.findall(r'side = "ally"\nofficer = "(\w+)"', head)
    opening = old[old.index('[[events]]'):old.index('[[events]]', old.index('[[events]]') + 1)]
    tail = old[old.index('[[treasures]]'):]
    path.write_text(head + formation() + '\n' + opening + duels(allies) + '\n' + tail)


if __name__ == '__main__':
    for battle in sorted((Path(__file__).resolve().parents[1] / '中文剧本/base/battles').glob('c0_s0_b7*.toml')):
        update(battle)
