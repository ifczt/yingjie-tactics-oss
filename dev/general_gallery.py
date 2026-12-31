"""用定向造型检查、五阶演武和主线画面生成离线核查页。仅写检查结果，不应用造型。"""
import argparse
import csv
import json
import os
from pathlib import Path
import shutil
import subprocess

try:
    import tomllib
except ImportError:  # macOS 自带的 Python 3.9
    from pip._vendor import tomli as tomllib

from general_audio import ROOT, OUT, build

CACHE = ROOT / '.dev/gallery'
ART = ROOT / 'artifacts'
FACES = ART / '群英造型'
CASTS = ART / '群英演武'
VETERANS = dict(guan='关羽', zhang='张飞', liu='刘备', hua='华雄')
# 与 general_review.rs 的 spell_caster 一致，三英使用图集文件名。
EXTRA = {
    **dict.fromkeys(('aid', 'resupply', 'relief'), 'ma_liang'),
    **dict.fromkeys(('encourage', 'inspire', 'cheer'), 'xun_yu'),
    'crescent': 'guan', 'pierce': 'zhang', 'kind_heal': 'liu', 'rally_army': 'liu',
}
ORDER = ['zhuge_liang', 'rockfall', 'scorch', 'huang_zhong', 'zhao_yun', 'zhang_liao',
         'guo_jia', 'wei_xu', 'hu_zhen', 'zhou_yu', 'hua', 'crescent', 'pierce',
         'rally_army', 'kind_heal', 'lu_bu', 'zhang_he', 'cao_cao']


def roster():
    source = 'console.log(JSON.stringify(require("./dev/poses/generals.js")))'
    generals = json.loads(subprocess.check_output(['node', '-e', source], cwd=ROOT))
    generals.update({k: dict(name=name) for k, name in VETERANS.items()})
    ids = sorted((k for k in generals if 'index' in generals[k]), key=lambda k: generals[k]['index'])
    pages = [ids[i:i+15] for i in range(0, len(ids), 15)]
    pages.append('gongsun_zan tao_qian li_su song_xian wei_xu hou_cheng'.split())
    pages.append('guan zhang liu hua zhang_he zhang_liao cao_cao lu_bu'.split())
    return generals, pages


def inspect(pages, cached):
    CACHE.mkdir(parents=True, exist_ok=True)
    FACES.mkdir(parents=True, exist_ok=True)
    metrics = {}
    for page, ids in enumerate(pages):
        image, report = CACHE / f'{page}.png', CACHE / f'{page}.json'
        if not cached:
            env = dict(os.environ, SHIN_REVIEW_METRICS=str(report), SHIN_REVIEW_PAGE=str(image))
            subprocess.run(['node', 'dev/poses/review.cjs', '--build', *ids], cwd=ROOT,
                           env=env, check=True)
        checked = json.loads(report.read_text())
        if checked['ids'] != ids or checked['changed']:
            raise ValueError(f'第 {page} 组与游戏资源不同，请确认定向导出后再检查')
        for m in checked['report']:
            failed = not m['approved'] if m.get('drawings') else m['overlap'] < 48
            if m['frames'] != m['checked'] or m['issues'] or failed:
                raise ValueError(m)
            metrics[m['key']] = m
        shutil.copyfile(image, FACES/image.name)
    return metrics


def capture(keys):
    # 使用演武的测试存档，华雄的双目标时钟来自独立战斗测试。
    env = dict(os.environ, SHIN_DEV_GENERALS='1', SHIN_DEV_CONTACTS='1',
               SHIN_DEV_RANKS='5', SHIN_DEV_OFFICER=','.join(keys))
    env.pop('SHIN_DEV_RECORD', None)
    logs = []
    for name, command in [('casts', ['smoke']), ('hua', ['test', 'cleave_times_each', '--', '--nocapture'])]:
        log = CACHE / (name+'.log')
        with log.open('w') as stream:
            subprocess.run(['./dev.sh', *command], cwd=ROOT, env=env, check=True,
                           stdout=stream, stderr=subprocess.STDOUT)
        logs.append(log)
    build(logs)


def export(generals, pages, metrics, rules):
    where = {k: (p, i) for p, ids in enumerate(pages) for i, k in enumerate(ids)}
    audio = json.loads((OUT/'索引.json').read_text())
    rows = []
    for rule in rules + [dict(id='hua', name='裂关斩')]:
        code = rule['id']
        officer = rule.get('signature', {}).get('officer')
        actor = officer or ('hua' if code == 'hua' else EXTRA.get(code, 'zhuge_liang'))
        key = officer or code
        page, row = where[actor]
        clip = 'hua' if key == 'hua' else key+'-r5'
        if officer or actor in VETERANS:
            category = '武将战法'
        elif code in EXTRA or code == 'blast':
            category = '支援与道具'
        else:
            category = '奇门计策'
        sheet = actor + ('_rally' if key == 'rally_army' else '_battle')
        m = metrics[sheet]
        if key == 'hua':
            pics = [ART/'preview'/name for name in ('08f-华雄蓄力.png', '08g-裂关斩.png')]
        else:
            pics = [CASTS/f'{clip}-{i}.png' for i in range(4)]
            for pic in pics:
                shutil.copyfile(ART/'preview'/pic.name, pic)
        for path in [*pics, ROOT/'资源/三英'/(sheet+'.png'), OUT/(clip+'.wav')]:
            if not path.is_file():
                raise FileNotFoundError(path)
        timing = audio[clip]
        rows.append(dict(total=m['checked'], visible=m['visible'], overlap=m['overlap'], drawings=m.get('drawings'),
                         key=key, id=actor, n=generals[actor]['name'], title=rule['name'],
                         category=category, page=page, row=row,
                         pics=[p.relative_to(ART).as_posix() for p in pics], code=code,
                         clip=clip, sync=timing['frames'], cues=timing['events']))
    if {r['id'] for r in rows} != set(generals) or len({r['key'] for r in rows}) != len(rows):
        raise ValueError('武将或招式有重复、缺漏')
    rows.sort(key=lambda r: ORDER.index(r['key']) if r['key'] in ORDER else
              len(ORDER)+15*r['page']+r['row'] if r['category']=='武将战法' else
              1000 if r['category']=='奇门计策' else 1100)
    data = json.dumps(rows, ensure_ascii=False, separators=(',', ':')).replace('</', '<\\/')
    template = Path(__file__).with_name('general_gallery.html.in').read_text()
    (ART/'群英演武核查.html').write_text(template.replace('/*DATA*/', data)
        .replace('OFFICER_COUNT', str(len(generals))).replace('RULE_COUNT', str(len(rules))))
    with (ART/'武将逐人检查.csv').open('w', encoding='utf-8-sig', newline='') as out:
        writer = csv.writer(out)
        writer.writerow(['姓名', '动作图集', '检查帧数', '双手最小距离（部件像素）', '单手最低留存率（含马首自然遮挡）',
                         '手掌与袖口最小重叠像素数', '连接或遮挡报警', '同尺度样张'])
        for sheet, m in metrics.items():
            actor = sheet.rsplit('_', 1)[0]
            writer.writerow([generals[actor]['name'], sheet, m['checked'], m['gap'], m['visible'],
                             m['overlap'], m['issues'], f'群英造型/{where[actor][0]}.png'])
    print(f"核查 {len(generals)} 将，{len(rows)} 招，{sum(m['checked'] for m in metrics.values())} 帧")


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cached-poses', action='store_true', help='复用本地已核对的同尺度样张与关节记录')
    parser.add_argument('--cached-casts', action='store_true', help='复用五阶演武截图和逐招试听')
    args = parser.parse_args()
    generals, pages = roster()
    metrics = inspect(pages, args.cached_poses)
    rules = tomllib.loads((ROOT/'中文剧本/base/rules/strategies.toml').read_text())['strategy']
    if not args.cached_casts:
        capture([r.get('signature', {}).get('officer', r['id']) for r in rules])
    export(generals, pages, metrics, rules)
