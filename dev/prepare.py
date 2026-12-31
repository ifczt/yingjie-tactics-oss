#!/usr/bin/env python3
"""Local view for the editable Rust engine. Use only editable local data."""
from collections import Counter
import json
import os
from pathlib import Path
import re
import shutil
import unicodedata
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / ".dev/zh"
DEV = ROOT / ".dev"
CORE, BASE = DATA / "core", DATA / "base"
ART = CORE / "gfx/remaster"
def link(src, dst):
    if not src.exists():
        raise FileNotFoundError(src)
    dst.parent.mkdir(parents=True, exist_ok=True)
    if dst.is_symlink():
        dst.unlink()
    dst.symlink_to(os.path.relpath(src, dst.parent))


def media(src, dst):
    for f in src.iterdir():
        if f.is_file():
            # Keys in the engine end in .png. Its decoder detects the actual format.
            link(f, dst / (f.stem + ".png" if f.suffix == ".webp" else f.name))


def drama(text, stats, faces):
    for line in text.splitlines():
        cmd, _, arg = line.partition(" ")
        if cmd.endswith(':') and cmd[:-1] in faces:
            stats['localized_speaker_portrait'] += 1
            yield cmd[:-1] + '@by_face/' + faces[cmd[:-1]] + ': ' + arg
        elif cmd == "@scene":
            stats["scene_to_bg"] += 1
            yield "@bg " + arg
        else:
            yield line


def fixture():
    # The test suite reads the upstream sample pack. Audio comes only from this ZIP.
    dest = ROOT / 'data/base'
    for src in (CORE / 'bgm').glob('*.ogg'):
        link(src, dest / 'bgm' / src.name)
    for src in (CORE / 'sfx/remaster').glob('*.wav'):
        link(src, dest / 'sfx' / src.name)
    for name, src in [('victory', 'levelup'), ('defeat', 'retreat')]:
        link(CORE / f'sfx/remaster/{src}.wav', dest / f'sfx/{name}.wav')


def generate(out):
    stats = Counter()
    base = out / "base"
    base.mkdir(parents=True)
    link(CORE, out / "core")
    for key in ("world.toml","places","rules", "battles", "maps", "officers.toml", "gfx/tiles", "gfx/units/units.toml",
                "gfx/maps/hazard_flood.png","text"):
        link(BASE / key, base / key)
    # The release omits classic frame bitmaps. Use the resizable UI at its canvas size.
    manifest = (BASE / 'pack.toml').read_text()
    manifest = re.sub(r'(?ms)^\[presentation\.battle_frame\].*?(?=^\[rules\])', '', manifest)
    manifest = manifest.replace("canvas = [640, 400]", "canvas = [640, 360]")
    (base / 'pack.toml').write_text(manifest)
    (base / 'campaign.toml').write_text((BASE / "campaign.toml").read_text())
    # Keep names independent of portrait file names. Numbered keys also avoid
    # exposing arbitrary translated text as a relative asset path.
    faces=json.loads((ROOT/'中文剧本/人物立绘.json').read_text())
    full=CORE / 'gfx/portraits/remaster_b/full'
    target=base / 'gfx/portraits'
    media(full, target / 'remaster_b/full')
    for code in faces.values():
        link(full / (code+'.webp'), target / 'by_face' / (code+'.png'))
    numbers=BASE / 'gfx/face_numbers'
    for path in numbers.rglob('*.txt'):
        code=path.read_text().strip()
        link(full / (code+'.webp'), target / path.relative_to(numbers).with_suffix('.png'))
    stats['portraits']=len(list(full.glob('*.webp')))
    stats['places']=len(list((BASE/'places').glob('*.toml')))
    (base / "dramas").mkdir()
    for path in (BASE / 'dramas').glob("*.drama"):
        (base / 'dramas' / path.name).write_text("\n".join(drama(path.read_text(), stats, faces)) + "\n")
    gfx = base / 'gfx'
    for key in ('bg', 'pictures', 'units', 'fx', 'maps', 'duel'):
        media(ART / key, gfx / key)
    # 兵种大图按单排动作排列，和地图图标的四向六行布局不同。
    for sheet in (ART / 'combat').glob('*_*.png'):
        if sheet.stem.endswith(('_enemy', '_player')):
            link(sheet, gfx / 'combat' / sheet.name)
    media(ART / 'scenes', gfx / 'bg')
    media(DATA / '铁匠', gfx / 'smith')
    for n in range(228):
        link(DATA / '铁匠/forge' / f'{n:03}.webp', gfx / 'smith/forge' / f'{n:03}.png')
    for sheet in (DATA / '三英').glob('*.png'):
        link(sheet, gfx / 'heroes' / sheet.name)
    media(ART / 'lite/maps', gfx / 'remake/maps')
    for key in ("icons.png", "flags.png"):
        link(ART / 'ui' / key, gfx / 'ui' / key)
    (gfx / "ui/icons.toml").write_text("tile_size = 128\n" + (CORE / "gfx/ui/icons.toml").read_text())
    for key in ("Galmuri11.ttf", "Galmuri9.ttf"):
        font = Path(os.environ.get('SHIN_FONT', '/System/Library/Fonts/Supplemental/Arial Unicode.ttf')).expanduser().resolve()
        if not font.is_file():
            raise SystemExit("缺少中文字体，请设置 SHIN_FONT 为本机中文字体的绝对路径。")
        link(font, base / "fonts" / key)
    link(CORE / "opening", base / "opening")
    link(CORE / "ending", base / "ending")
    media(ART / "ending", gfx / "remaster/ending")
    media(ART / "opening", gfx / "remaster/opening")
    media(ART / "ui", gfx / "remaster/ui")
    media(ART / "pictures", gfx / "remaster/pictures")
    for key in ('figures','ui/side_icons'):
        media(ART/key,gfx/key)
    media(CORE/'gfx/ui/frames',gfx/'ui/frames')
    link(ART / "ui/title.webp", gfx / 'ui/title.png')
    link(ART / "ui/title_logo.png", gfx / 'ui/title_logo.png')
    media(CORE / 'bgm/remaster', base / 'bgm')
    media(CORE / 'sfx/remaster', base / 'sfx')
    media(DATA / '三英/兵器声', base / 'sfx')
    for key in ('victory', 'defeat'):
        link((ROOT / f'data/base/sfx/{key}.wav').resolve(), base / f'sfx/{key}.wav')
    # 城镇用人物号，战场会用武将号或中文名。把每张可用动作表列入索引。
    models = json.loads((ROOT/'中文剧本/武将模型.json').read_text())
    sheets = []
    for sub in ('', 'walk'):
        directory = ART/'units/named'/sub
        for src in sorted(directory.glob('cast*.webp')):
            key = src.relative_to(ART/'units/named').with_suffix('')
            sheets.append(key.as_posix())
            link(src, gfx/'named'/key.with_suffix('.png'))
    figures = [f.stem for f in (ART/'figures').glob('*.png')]
    for m in models:
        assert m['model']+'_idle' in figures and m['model']+'_walk' in figures, m
        if m['battle']:
            assert m['model'] in sheets, m
    (base/'models.json').write_text(json.dumps(dict(cast=models, sheets=sheets, figures=sorted(figures)), ensure_ascii=False))
    from ink import assemble
    assemble(base)
    (out / "compatibility.json").write_text(json.dumps(stats, indent=2, sort_keys=True) + "\n")


def prepare():
    DEV.mkdir(exist_ok=True)
    if DATA.exists():
        shutil.rmtree(DATA)
    for origin in (ROOT/'资源',ROOT/'中文剧本'):
        for src in origin.rglob('*'):
            if src.is_file() and not src.name.startswith('.'):
                link(src, DATA/src.relative_to(origin))
    fixture()
    with TemporaryDirectory(dir=DEV) as temp:
        dest = DEV / "play"
        # Generate beside play so the relative links also work after the rename.
        pending = Path(temp)
        generate(pending)
        if dest.exists():
            shutil.rmtree(dest)
        pending.rename(dest)


if __name__ == '__main__':
    prepare()
