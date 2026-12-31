"""导出可以独立准备资源和编译的中文工程。"""
import hashlib
from pathlib import Path
import platform
import subprocess
import tempfile
from zipfile import ZipFile, ZIP_DEFLATED, ZIP_STORED

ROOT = Path(__file__).resolve().parents[1]
TOP = "新英杰传-中文工程/"
TEXT = {'.txt', '.rs', '.py', '.toml', '.html', '.md', '.json', '.js', '.m', '.lock', '.drama'}
LAUNCHER = '启动高清中文版.command'


def launcher_metadata():
    """只为启动脚本打包 Finder 自定义图标，不带入工作目录的其他扩展属性。"""
    with tempfile.TemporaryDirectory() as tmp:
        clean = Path(tmp)/'launcher'
        clean.write_bytes((ROOT/LAUNCHER).read_bytes())
        subprocess.run(['osascript', '-l', 'JavaScript', ROOT/'dev/launcher-icon.js',
                        ROOT/'crates/hero-game/icon/新英杰传.icns', clean], check=True)
        bundle = Path(tmp)/'launcher.zip'
        subprocess.run(['ditto', '-c', '-k', '--sequesterRsrc', clean, bundle], check=True)
        with ZipFile(bundle) as source:
            return source.read('__MACOSX/._launcher')


def sources():
    for name in ('LICENSE', 'Cargo.toml', 'Cargo.lock', '.gitignore', '.gitattributes', 'dev.sh',
                 'AGENTS.md', 'README.md', 'CREDITS.md', 'README.upstream.md', 'BACKLOG.md', LAUNCHER):
        yield ROOT/name
    for folder in ('crates', 'dev', 'data/base', 'docs', 'tools', 'web', '中文剧本', '资源', '授权说明'):
        for path in (ROOT / folder).rglob('*'):
            if path.is_symlink() or not path.is_file() or path.name in ('.DS_Store','Thumbs.db'):
                continue
            if {'__pycache__', '.cache', 'node_modules', 'dist', 'target', '.git'}.intersection(path.relative_to(ROOT).parts):
                continue
            if path.suffix in ('.dylib', '.o', '.pyc') or path.name=='shin-hero-bin':
                raise ValueError(path)
            yield path


def export():
    out = ROOT/'artifacts/新英杰传-高清中文开发工程.zip'
    out.parent.mkdir(exist_ok=True)
    pending = out.with_suffix('.partial')
    with ZipFile(pending,'w',compression=ZIP_DEFLATED,compresslevel=6) as z:
        for path in sorted(sources()):
            z.write(path, TOP+path.relative_to(ROOT).as_posix(),
                    compress_type=ZIP_DEFLATED if path.suffix in TEXT else ZIP_STORED)
        if platform.system() == 'Darwin':
            z.writestr('__MACOSX/'+TOP+'._'+LAUNCHER, launcher_metadata(), compress_type=ZIP_STORED)
        # 附带由本仓库编译的程序，便于尚未安装 Rust 的同架构 Mac 运行。
        if platform.system()=='Darwin' and platform.machine()=='arm64':
            z.write(ROOT/'target/release/eiketsuden', TOP+'bin/新英杰传')
    with ZipFile(pending) as z:
        assert z.testzip() is None
        names=z.namelist()
        assert [p for p in names if p.startswith(TOP) and p.endswith('.command')]==[TOP+LAUNCHER]
        for p in ['中文剧本/单挑.json','crates/hero-game/ink/renderer.js',
                  '资源/单挑/brush.webp','资源/core/bgm/remaster/duel.ogg','dev/ink.py',
                  'dev/poses/paint.js','dev/poses/split.cjs','dev/poses/layers.js','dev/poses/武将动作.html','dev/poses/render.cjs','dev/poses/package.json',
                  'AGENTS.md','docs/武将造型定制规范.md','docs/武将技能制作规范.md','docs/武将专属技能清单.md',
                  'dev/poses/generals.js','dev/poses/review.cjs','dev/poses/general-parts.cjs','dev/poses/pass-parts.cjs',
                  'dev/poses/虎牢关五将原画.png','dev/poses/虎牢关五将兵器.png','dev/poses/虎牢关五将绘制说明.md',
                  'crates/hero-game/src/screens/battle/officers/tips.rs',
                  'crates/hero-game/src/screens/battle/officers/mounts.rs',
                  'crates/hero-core/src/battle/souls.rs',
                  'crates/hero-game/src/screens/camp/smith/clip.rs',
                  'dev/poses/trim.cjs','dev/poses/smith.cjs','dev/poses/forge/forge.cjs','dev/poses/forge/铁匠正面.png',
                  'dev/poses/weapons/原画提示词.md',
                  *[f'dev/poses/weapons/{name}.png' for name in
                    ('heroes-01','heroes-2','heroes-3','heroes-4','sabres','swords','polearms')],
                  '资源/铁匠/arms.png','资源/铁匠/trim.png','资源/铁匠/idle.webp',
                  *[f'资源/铁匠/forge/{i:03}.webp' for i in range(228)],
                  'crates/hero-game/src/performance/magic/dragon.rs',
                  *['资源/三英/'+k+'.png' for k in ('guan_battle','zhang_battle','liu_battle','hua_battle','liu_rally')]]:
            assert TOP+p in names
        layers=list((ROOT/'资源/四将部件').glob('*/*.png'))
        assert layers and all(TOP+f.relative_to(ROOT).as_posix() in names for f in layers)
        print(f'逐项校验通过，共 {len(names)} 个文件')
    pending.replace(out)
    sha=hashlib.sha256()
    with out.open('rb') as source:
        for chunk in iter(lambda:source.read(2**20),b''):
            sha.update(chunk)
    out.with_suffix('.sha256').write_text(sha.hexdigest()+'  '+out.name+'\n')
    print(out)


if __name__=='__main__':
    export()
