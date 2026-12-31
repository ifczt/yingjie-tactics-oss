"""用分镜日志和战场 WAV 生成逐招试听。音轨与动作帧以 60 Hz 采样，包含命中停顿。"""
from array import array
import csv
from functools import lru_cache
import json
from pathlib import Path
import re
import sys
import wave

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'artifacts/群英演武/试听'
HZ = 44100
STEP = HZ // 60


@lru_cache(None)
def sample(key):
    source = ROOT / '.dev/play/base/sfx' / (key + '.wav')
    with wave.open(str(source), 'rb') as w:
        if (w.getnchannels(), w.getframerate(), w.getsampwidth()) != (1, HZ, 2):
            raise ValueError(source)
        pcm = array('h', w.readframes(w.getnframes()))
        if sys.byteorder == 'big':
            pcm.byteswap()
        if not pcm or max(map(abs, pcm)) < 128:
            raise ValueError(f'{key} 没有有效声音')
        return pcm


def render(name, events, frames):
    if not frames or not events or any(f < 0 or f > 59 for f in frames):
        raise ValueError(f'{name} 缺少有效的动作或声音')
    if any(i >= len(frames) for i, _ in events):
        raise ValueError(f'{name} 声音触发点超出动作时长')
    end = max(len(frames) * STEP, max(i * STEP + len(sample(k)) for i, k in events))
    mix = [0] * end
    for i, key in events:
        start = STEP * i
        for j, v in enumerate(sample(key)):
            mix[start + j] += v
    # 仅峰值过大时衰减整招，不单独放大起手或收势。
    gain = min(1., 30200 / max(map(abs, mix)))
    audio = array('h', (round(v * gain) for v in mix))
    if sys.byteorder == 'big':
        audio.byteswap()
    with wave.open(str(OUT / (name + '.wav')), 'wb') as w:
        w.setparams((1, 2, HZ, 0, 'NONE', 'not compressed'))
        w.writeframes(audio.tobytes())


def build(files):
    OUT.mkdir(parents=True, exist_ok=True)
    index = {}
    for file in files:
        for line in Path(file).read_text().splitlines():
            match = re.fullmatch(r'试听 ([a-z0-9_]+(?:-r[1-5])?) ([a-z_0-9,=]+) (\[.*\])', line)
            if not match:
                continue
            name, cues, times = match.groups()
            if name in index:
                raise ValueError('演武重复 ' + name)
            events = [(int(t), key) for t, key in (pair.split('=') for pair in cues.split(','))]
            frames = json.loads(times)
            render(name, events, frames)
            index[name] = dict(events=events, frames=frames)
    if not index:
        raise ValueError('日志中没有试听记录，请启用 SHIN_DEV_CONTACTS=1')
    (OUT / '索引.json').write_text(json.dumps(index, separators=(',', ':')))
    with (OUT / '录音点.csv').open('w', encoding='utf-8-sig', newline='') as out:
        rows = csv.writer(out)
        rows.writerow(['招式或武将','播放帧','时刻（秒）','音源'])
        for name, cast in index.items():
            for i, key in cast['events']:
                rows.writerow([name, i, f'{i/60:.3f}', key])
    print(f"试听 {len(index)} 招，共 {sum(len(v['events']) for v in index.values())} 个声音事件")


if __name__ == '__main__':
    build(sys.argv[1:])
