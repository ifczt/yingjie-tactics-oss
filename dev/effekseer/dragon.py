"""离线烘焙火龙。运行时只需 3 张透明图集和原有的 Effekseer 轨迹。"""
import os
from pathlib import Path
import subprocess
import sys

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
TMP = ROOT / '.dev/efk/spiral'
OUT = ROOT / '资源/三英'


def bake():
    TMP.mkdir(exist_ok=True, parents=True)
    exe = TMP / 'dragon'
    subprocess.run([os.environ.get('CXX', 'c++'), '-std=c++17', '-O3',
                    Path(__file__).with_name('dragon_raster.cpp'), '-o', exe], check=True)
    proof = '--proof' in sys.argv
    for rise, w, h, cols, names in [
        (1, 416, 320, 8, ['dragon_back', 'dragon_front']),
        (0, 448, 352, 8, ['dragon_flight']),
    ]:
        if rise and '--flight-only' in sys.argv:
            continue
        n = 3 if proof else cols
        with subprocess.Popen([exe, str(rise), str(int(proof))], stdout=subprocess.PIPE) as proc:
            for name in (names[:1] if proof else names):
                raw = proc.stdout.read(w * h * n * n * 4)
                dst = (TMP if proof else OUT) / (name + '.png')
                Image.frombytes('RGBA', (w * n, h * n), raw).save(dst, compress_level=5)
                print(dst.relative_to(ROOT), flush=True)
            assert proc.wait() == 0


if __name__ == '__main__':
    bake()
