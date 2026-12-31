"""将本地单挑渲染器、材质和主线台词组装为离线演出。"""
import base64
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
CODE = ROOT / 'crates/hero-game/ink'
ART = ROOT / '资源/单挑'


def encode(path):
    return base64.b64encode(path.read_bytes()).decode('ascii')


def assemble(base):
    index = json.loads((CODE / 'resources.json').read_text())
    assets = [(name, kind, encode(ART/name)) for name, kind in index]
    cards = json.loads((ROOT/'中文剧本/对阵.json').read_text())
    card_art = ROOT/'资源/core/gfx/remaster/card'
    portrait_codes = json.loads((ROOT/'中文剧本/人物立绘.json').read_text())
    pages = {v[0] for v in cards['at'].values()}
    for name in ['grain.webp'] + [f'signs/{n:02d}.webp' for n in sorted(pages)]:
        assets.append(('card/'+name,'card',encode(card_art/name)))
    page = (CODE/'stage.html').read_text()
    for key, value in [('CONTROLS', (CODE/'controls.html').read_text()),
                       ('ASSETS', json.dumps(assets)),
                       ('BRIDGE', (CODE/'bridge.js').read_text()),
                       ('INTRO', (CODE/'intro.js').read_text()),
                       ('SIGNS', json.dumps(cards['at'], ensure_ascii=False)),
                       ('RENDERER', (CODE/'renderer.js').read_text())]:
        page = page.replace('%%'+key+'%%', value)
    out = base/'ink'
    out.mkdir(exist_ok=True)
    (out/'stage.html').write_text(page)
    scenes = {}
    for script in (base/'dramas').glob('*.drama'):
        for block in script.read_text().split('== ')[1:]:
            name, _, body = block.partition('\n')
            scenes[name.strip()] = body
    encounters = json.loads((ROOT/'中文剧本/单挑.json').read_text())
    names = {e[k]['id']: e[k]['name'] for e in encounters for k in 'ab'}
    names.update({'liu_bei':'刘备', 'guan_yu':'关羽'})
    for encounter in encounters:
        scene = encounter['scene']
        assert re.fullmatch(r'\w+',scene)
        body = scenes[scene].split('@duel ',1)[1].split('@duel_end',1)[0]
        lines, faces = [], {}
        for line in body.splitlines()[1:]:
            if line.startswith(' ') and line.strip():
                lines[-1]['text'] += line.strip()
            who, sep, text = line.partition(': ')
            if not sep or line.startswith('@'):
                continue
            speaker, _, face = who.partition('@')
            name = names.get(speaker, speaker)
            if re.search('[a-zA-Z가-힣]', name):
                raise ValueError((scene, speaker))
            image = base/'gfx/portraits'/((face or speaker)+'.png')
            faces[name] = 'data:image/webp;base64,' + encode(image)
            lines.append(dict(name=name, text=text))
        timing = encounter['lines']
        if len(lines) != len(timing):
            raise ValueError(f'{scene} 的单挑台词数和时间表不一致，分别为 {len(lines)} 和 {len(timing)}')
        for cue, line in zip(timing, lines):
            line.update(cue)
        spec = encounter['spec']
        spec['heroHud'] = 'retreat' if encounter['result']=='flee' else 'battle'
        fighters = []
        for key in ('a','b'):
            officer = spec[key]
            name = officer['name']
            # Windows 用副本而非符号链接，按原始立绘编号匹配对阵图蒙版。
            number = ROOT/'资源/base/gfx/face_numbers'/(officer['id']+'.txt')
            code = number.read_text().strip() if number.is_file() else portrait_codes[name]
            art = base/'gfx/portraits/remaster_b/full'/(code+'.png')
            faces[name] = 'data:image/webp;base64,' + encode(art)
            matte = card_art/'matte_b'/(code+'.webp')
            hanja = officer.get('hanja') or cards['hanja'].get(name) or name
            fighters.append(dict(name=name, ink=hanja, war=officer['stats']['war'],
                                crop=cards['faces'][int(code)], matte='data:image/webp;base64,'+encode(matte)))
        data = dict(scene=scene, spec=spec, lines=lines, faces=faces, fighters=fighters)
        (out/(scene+'.json')).write_text(json.dumps(data,ensure_ascii=False))
