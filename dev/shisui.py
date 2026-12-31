"""调整以下阵列后运行 python3 dev/shisui.py 同步四条援军路线。"""
from pathlib import Path
import re

# 行号 -> 该行每个战位的横坐标。绕开友军、宝物、河流和城墙。
LINES = [
    (17, 2, "关前哨兵", "gate_picket", {6:[13,14,15],7:[13,14,15],8:[13,14,15],9:[13,14,15],10:[13,14,15],11:[13,14,15],12:[13,14]}),
    (13, 4, "关中锐卒", "gate_guard", {6:[9,11],7:[8,10,12],8:[9,11],9:[8,10,12],10:[9,11],11:[8,10,12],12:[9,11],13:[8,10,12]}),
    (8, 6, "西凉精卫", "gate_elite", {6:[4,6],7:[5,7],8:[2,4,5,7],9:[1,2,3,4,6],10:[2,4,5,7],11:[4,6],12:[5]}),
]
GENERALS = {(3,9):("hua_xiong","pass_warlord"),(5,10):("li_su","archer"),
            (4,9):("hu_zhen","short_infantry"),(6,9):("zhao_cen","short_infantry")}

def formation():
    lines=[]
    for zone,(alert,level,name,kind,rows) in enumerate(LINES):
        slots=[(x,y) for y,xs in rows.items() for x in xs]
        assert len(slots)==20 and all(x<alert for x,y in slots)
        for x,y in slots:
            boss=(x,y)==(3,9)
            if (x,y) in GENERALS:
                who,cls=GENERALS[x,y]
                role=f'officer = "{who}"'
            else:
                cls='archer' if (x,y) in [(13,7),(13,11),(8,7),(8,11),(4,6),(4,11)] else kind
                role=f'name = "{"弓兵队" if cls=="archer" else name}"\nstats = [{39+zone*10}, 30, {37+zone*11}]'
            lines.append(f'''[[units]]
side = "enemy"
{role}
class = "{cls}"
level = {level+6 if boss else level}
pos = [{x}, {y}]
ai = "hold"
ai_pos = [{alert}, 10]
commander = {str(boss).lower()}
''' + ('kill_exp = 48\n' if boss else ''))
    return '\n'.join(lines)

if __name__=='__main__':
    for path in sorted((Path(__file__).resolve().parents[1]/'中文剧本/base/battles').glob('c0_s0_b5*.toml')):
        old=path.read_text()
        head=old[:old.index('[[units]]\nside = "enemy"')]
        tail=old[old.index('[[victory]]'):]
        head=re.sub('(?m)^objective = .*','objective = "击败华雄。关羽与华雄上下左右相邻时单挑。"',head)
        # 每人只在对应的谈话分支出场。骑兵牵制前锋，输送队从桥东跟随主力。
        head=re.sub(r'officer = "gongsun_zan"\n(?:level = \d+\n)?pos = \[16, 7\]', 'officer = "gongsun_zan"\nlevel = 6\npos = [16, 7]',head)
        head=re.sub(r'officer = "tao_qian"\n(?:class = "supply"\nlevel = \d+\n)?pos = \[(?:16, 6|19, 8)\]', 'officer = "tao_qian"\nclass = "supply"\nlevel = 5\npos = [19, 8]',head)
        path.write_text(head+formation()+'\n'+tail)
