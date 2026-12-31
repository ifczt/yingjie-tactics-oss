"""核对可以在游戏中显示的剧本、对话、人物和单挑资料。"""
from pathlib import Path
from collections import Counter
import re, json, wave
ROOT=Path(__file__).resolve().parents[1]
PLAY=ROOT/'.dev/play/base'
SOURCE=ROOT/'中文剧本'
bad=re.compile(r'[\u1100-\u11ff\u3130-\u318f\uac00-\ud7af\u3040-\u30ff\u0e00-\u0e7f]')
latin=re.compile(r'[A-Za-z]{2,}')
errors=[]
c=Counter()
# 装备与武将按不随翻译变动的编号对照，避免主线改名后备用数据仍显示旧称。
def display_names(path):
    return dict(re.findall(r'^id = "([^"]+)"\nname = "([^"]+)"', path.read_text(), re.M))

for file in ('rules/items.toml', 'officers.toml'):
    common=display_names(SOURCE / 'core' / file)
    main=display_names(SOURCE / 'base' / file)
    for key, label in common.items():
        if key in main and main[key] != label:
            errors.append(f'{file} 名称不一致 {key} {label} / {main[key]}')
    c['共用名称核对']+=len(main.keys() & common.keys())
gear=display_names(PLAY / 'rules/items.toml')
for key, label in {'twin_swords':'雌雄双股剑', 'serpent_spear':'丈八蛇矛',
                   'green_dragon_blade':'青龙偃月刀','blue_steel_sword':'青釭剑',
                   'scroll_landslide':'山崩书','scroll_mudflow':'山洪书'}.items():
    if gear.get(key) != label:
        errors.append(f'{key} 应显示为{label}')
if len(gear) != len(set(gear.values())):
    errors.append('主线物品有重名，请逐项核对')
for key in ('arms.png','trim.png','idle.png',*(f'forge/{i:03}.png' for i in range(228))):
    assert (PLAY / 'gfx/smith'/key).is_file(),key
for atlas, cols, rows, width, height in (('arms',5,12,364,312),('trim',4,3,224,224)):
    with (PLAY / 'gfx/smith' / (atlas+'.png')).open('rb') as f:
        header=f.read(24)
    size=(int.from_bytes(header[16:20],'big'),int.from_bytes(header[20:24],'big'))
    if header[:8]!=b'\x89PNG\r\n\x1a\n' or size!=(cols*width, rows*height):
        errors.append(f'{atlas}.png 图集尺寸 {size} 与游戏分格不符')
    else:
        c['装备武器外观' if atlas=='arms' else '专武战场刃饰']+=cols*rows
wrong_terms=re.compile(r'雌雄一[对對][劍剑]|青空剑|瓦龙老师|指针书|水静老师|汉堡的狮子|山海啸|\[汽车\]')
for path in SOURCE.rglob('*'):
    if not path.is_file():continue
    if path.suffix not in ('.toml','.drama','.txt','.json'):continue
    c['可编辑数据文件']+=1
    for n,line in enumerate(path.read_text().splitlines(),1):
        if line.lstrip().startswith('#'):continue
        if wrong_terms.search(line):
            errors.append(f'{path.name} 第 {n} 行出现旧译名')
        if bad.search(line):
            errors.append(f'{path.name} 第 {n} 行包含未翻译字符')
        if path.suffix!='.drama' or not line.strip():continue
        if line.startswith('== '):c['剧情记录']+=1;continue
        if line.startswith('@duel '):c['单挑触发']+=1
        if line.startswith('@duel_act '):c['单挑动作']+=1
        if line.startswith('@') and not re.match(r'^@(chapter|title|objective|narr) ',line):continue
        shown=re.sub(r'^@\w+ ','',line.split(' -> ')[0].split(': ',1)[-1])
        if latin.search(shown):errors.append(f'{path.name} 第 {n} 行  {shown[:65]}')
        c['剧情文字行']+=1
for p in (ROOT/'crates/hero-game/src').rglob('*.rs'):
    for i,line in enumerate(p.read_text().split('#[cfg(test)]')[0].splitlines(),1):
        if not line.lstrip().startswith('//') and any(bad.search(x) for x in re.findall(r'"(.*?)"',line)):
            errors.append(f'{p.name} 第 {i} 行界面含外文')
book=json.loads((SOURCE/'单挑.json').read_text())
scenes=(PLAY/'dramas/original_battles.drama').read_text().split('\n== ')
keys={s.splitlines()[0] for s in scenes if '\n@duel ' in s}
assert len(keys)==len(book)==76 and keys=={d['scene'] for d in book},'单挑记录与战斗脚本不一致'
for d in book:
    assert (PLAY/('gfx/duel/'+d['spec']['field']+'.png')).is_file()
duel_names=set()
for path in sorted((PLAY/'ink').glob('*.json')):
    payload=json.loads(path.read_text())
    assert len(payload['fighters'])==2
    assert path.stem==payload['scene']
    for key,fighter in zip(('a','b'),payload['fighters']):
        who=fighter['name']
        assert who==payload['spec'][key]['name'] and who in payload['faces']
        assert fighter['crop'][2]>0 and fighter['crop'][4] in (-1,1) and fighter['matte']
        assert fighter['war']==payload['spec'][key]['stats']['war']
        assert not bad.search(who+fighter['ink'])
        duel_names.add(who)
    for line in payload['lines']:
        assert line['at']<line['to'] and line['name'] in payload['faces']
        assert not bad.search(line['name']+line['text'])
    c['对阵转场']+=1
    c['定时对白']+=len(payload['lines'])
assert c['对阵转场']==len(book)
c['对阵人物']=len(duel_names)
for p in (SOURCE/'base/places').glob('*.toml'):
    c['场景文件']+=1
    for k in re.findall(r'^\[\[stage\.(\w+)\]\]',p.read_text(),re.M):c['触发器 '+k]+=1
for file in (PLAY/'gfx/portraits').rglob('*.png'):
    if 'remaster_b/full/' not in str(file.resolve()):errors.append('非新版立绘 '+file.name)
c['高清立绘']=len(list((PLAY/'gfx/portraits/remaster_b/full').glob('*.png')))
assert c['高清立绘']==240
index=json.loads((PLAY/'models.json').read_text())
roster=index['cast']
assert len({m['model'] for m in roster})==len(roster)==30
assert len({m['person'] for m in roster})==len({m['name'] for m in roster})==len(roster)
for m in roster:
    for pose in ['idle','walk']:
        assert (PLAY/'gfx/figures'/(m['model']+'_'+pose+'.png')).is_file()
    c['城镇专属形象']+=1
    if m['battle']:
        assert m['model'] in index['sheets']
        c['旧版战场形象']+=1
assert c['旧版战场形象']==29
for sheet in index['sheets']:
    assert (PLAY/'gfx/named'/(sheet+'.png')).is_file()
    c['旧版动作图集']+=1
trio=[f'{hero}_{scene}' for hero in ('liu','guan','zhang') for scene in ('camp','field')]
for name in [*trio,'skills']:
    path=PLAY/'gfx/heroes'/(name+'.png')
    with path.open('rb') as f:
        header=f.read(26)
    assert header.startswith(b'\x89PNG\r\n\x1a\n') and header[12:16]==b'IHDR',path
    assert (int.from_bytes(header[16:20],'big'),int.from_bytes(header[20:24],'big'))==(1536,1024),path
    assert header[24:26]==bytes([8,6]),f'{name} 需要 8 位 RGBA 透明图集'
    c['三英技能特效格数' if name=='skills' else '三英角色动作格数']+=6*4
emblems=PLAY/'gfx/heroes/general_emblems.png'
with emblems.open('rb') as f:
    header=f.read(26)
width,height=(int.from_bytes(header[i:i+4],'big') for i in (16,20))
assert header.startswith(b'\x89PNG\r\n\x1a\n') and header[12:16]==b'IHDR',emblems
assert height>0 and width==3*height and header[24:26]==bytes([8,6]),'名将纹样需要横排三枚等大的正方形 RGBA 图'
c['名将技能纹样']=3
with (PLAY/'gfx/heroes/field_seals.png').open('rb') as f:
    header=f.read(26)
assert (int.from_bytes(header[16:20],'big'),int.from_bytes(header[20:24],'big'))==(2048,2048)
assert header[24:26]==bytes([8,6])
c['群英和计策纹样']=64
for filename in ('persuasion', 'battle_arrival'):
    with (PLAY/'gfx/heroes'/(filename+'.png')).open('rb') as f:
        header=f.read(26)
    assert header.startswith(b'\x89PNG\r\n\x1a\n') and header[12:16]==b'IHDR',filename
    width,height=(int.from_bytes(header[i:i+4],'big') for i in (16,20))
    if filename=='persuasion':
        assert (width,height)==(1774,887) and header[24:26]==bytes([8,6]),'游说纹样与卷轴裁框不符'
    else:
        assert width>height>0,'战场卷首需要横幅原画'
manifest=(ROOT/'dev/poses/layers.js').read_text().split('=',1)[1].strip().rstrip(';')
for name,parts in json.loads(manifest).items():
    for part in parts:
        path=ROOT/'资源/四将部件'/name/(part+'.png')
        with path.open('rb') as source:
            header=source.read(26)
        assert header[16:26]==bytes.fromhex('00000100 00000100 0806'),path
        c['武将分层部件']+=1
c['具名武将战场图集']=len(json.loads(manifest))
assert c['具名武将战场图集']==207
for key in [*(name+'_battle' for name in json.loads(manifest)), 'liu_rally']:
    path=PLAY/'gfx/heroes'/(key+'.png')
    with path.open('rb') as f:
        header=f.read(26)
    rows=5 if key=='liu_rally' else 18
    assert header.startswith(b'\x89PNG\r\n\x1a\n') and header[12:16]==b'IHDR',path
    assert (int.from_bytes(header[16:20],'big'),int.from_bytes(header[20:24],'big'))==(12*256,rows*208),path
    assert header[24:26]==bytes([8,6]),f'{key} 需要 8 位 RGBA 透明图集'
    c['武将战场动作格数']+=12*rows
    c['其中专属技能动作格数']+=60
catalog=(ROOT/'crates/hero-game/src/screens/battle/officers/outfit/catalog.rs').read_text()
outfits=re.findall(r'texture: "heroes/([a-z0-9_]+_ranks)", cols: (\d+), count: (\d+)', catalog)
assert len(outfits)==len({name for name,_,_ in outfits})==109,'兵阶整身图集缺失或重复'
for key,cols,count in outfits:
    cols,count=int(cols),int(count)
    path=PLAY/'gfx/heroes'/(key+'.png')
    with path.open('rb') as f:
        header=f.read(26)
    assert header.startswith(b'\x89PNG\r\n\x1a\n') and header[24:26]==bytes([8,6]),path
    assert count%cols==0 and tuple(int.from_bytes(header[i:i+4],'big') for i in (16,20))==(256*cols,208*3*count//cols),path
    c['升阶武将整身图集']+=1
    c['升阶武将整身动作格数']+=3*count
sprites=set(re.findall(r'^sprite = "([^"]+)"', (PLAY/'rules/classes.toml').read_text(),re.M))
assert len(sprites)==19
classes=(PLAY/'rules/classes.toml').read_text()
sprites.update(re.findall(r'^id = "((?:chariot|catapult|outlaw|guard_cavalry)_master|(?:beast|martial|band|sorcerer|supply|tribe)_[234])"',classes,re.M))
assert len(sprites)==41
for trim in ('rank_banners','rank_cloaks','rank_armor','rank_guards'):
    assert (PLAY/'gfx/heroes'/f'{trim}.png').is_file()
for sprite in sorted(sprites):
    for army in ('enemy','player'):
        path=PLAY/'gfx/combat'/f'{sprite}_{army}.png'
        with path.open('rb') as f:
            header=f.read(26)
        w,h=(int.from_bytes(header[i:i+4],'big') for i in (16,20))
        assert header.startswith(b'\x89PNG\r\n\x1a\n') and (w,h)==(6*256,4*208),path
        assert header[24:26]==bytes([8,6]),path
        c['普通兵种战斗图集']+=1
        c['普通兵种战斗图格']+=(w//256)*(h//208)
    c['普通兵种']+=1
from weapon_sounds import MIXES
for key in MIXES:
    with wave.open(str(PLAY/'sfx'/f'{key}.wav'),'rb') as sample:
        assert sample.getnframes()>0 and (sample.getframerate(),sample.getnchannels(),sample.getsampwidth())==(44100,1,2),key
    c['挥击命中与落地音效']+=1
for key in ('step_cavalry','step_wagon','whip','catapult','catapult_hit'):
    assert (PLAY/'sfx'/f'{key}.ogg').is_file(),key
for battle in sorted((PLAY/'battles').glob('c0_s0_b5*.toml')):
    script=battle.read_text()
    assert '警戒' not in script,battle.name
    enemies=[unit for unit in script.split('[[units]]')[1:] if 'side = "enemy"' in unit]
    assert all('ai = "hold"' in unit for unit in enemies),battle.name
    zones=Counter(int(re.search(r'ai_pos = \[(\d+),',unit).group(1)) for unit in enemies)
    assert zones=={17:20,13:20,8:20},battle.name
    c['汜水关六十人分支']+=1
assert c['汜水关六十人分支']==4
for battle in sorted((PLAY/'battles').glob('c0_s0_b7*.toml')):
    script=battle.read_text()
    enemies=[unit for unit in script.split('[[units]]')[1:] if 'side = "enemy"' in unit]
    zones=Counter(int(re.search(r'ai_pos = \[6, (\d+)\]',unit).group(1)) for unit in enemies)
    assert zones=={18:24,14:26,10:30},battle.name
    assert all('ai = "hold"' in unit for unit in enemies),battle.name
    assert script.count('tag = "hulao_lu_bu"')==1,battle.name
    assert set(re.findall(r'scene = "(hulao_vs_\w+)"',script))<=keys,battle.name
    c['虎牢关八十人分支']+=1
assert c['虎牢关八十人分支']==4
for f in [ROOT/'dev.sh',ROOT/'dev/prepare.py',*ROOT.glob('*.command')]:
    for key in ['shin-hero-bin','remaster.py','duel-web','SHIN_ZIP','game/data','Downloads/']:
        if key in f.read_text():errors.append(f'{f.name} 仍引用 {key}')
assert len(list(ROOT.glob('*.command')))==1
result={**c,'需复核':errors}
(ROOT/'artifacts/中文与资源校验.json').write_text(json.dumps(result,indent=2,ensure_ascii=False)+'\n')
print(json.dumps(result,indent=2,ensure_ascii=False)[:1400])
if errors:raise SystemExit(1)
