"""导出名将演武。使用原生冒烟测试的 RGBA 流和同一次回放的声音事件。"""
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
out = ROOT / 'artifacts'
out.mkdir(exist_ok=True)
raw, log = map(Path, sys.argv[1:])
record = log.read_text()
size = re.search(r'画幅 (\d+)x(\d+)', record)
w, h = map(int, size.groups())
cues = re.findall(r'^录音点 (\d+) (\w+)$', record, re.M)
frames = int(re.search(r'名将演武完成 (\d+) 帧', record)[1])
if not cues or raw.stat().st_size != frames * w * h * 4:
    raise ValueError('帧数、画幅或声音时间点不完整。请保留同一次录制的画面与日志。')

title = os.environ.get('SHIN_DEV_REEL_NAME', '名将演武')
for speed, name in [(1, title), (2, title + '-半速')]:
    cmd = [os.environ.get('FFMPEG', 'ffmpeg'), '-nostdin', '-loglevel', 'error', '-y',
           '-f', 'rawvideo', '-pixel_format', 'rgba', '-video_size', f'{w}x{h}',
           '-framerate', str(60 // speed), '-i', raw]
    mix = []
    for i, (n, sound) in enumerate(cues, 1):
        path=ROOT / '资源/三英/兵器声' / (sound + '.wav')
        if not path.is_file():
            path=next((ROOT / '.dev/play/base/sfx').glob(sound+'.*'))
        cmd.extend(['-i', path])
        # 整段挥击声中也有起势与出手的间隔，慢放时让这些间隔与画面同时拉长。
        rate = 'aresample=48000,asetrate=24000,aresample=48000,' if speed == 2 else ''
        mix.append(f'[{i}:a]{rate}adelay={round(int(n) * speed * 1000 / 60)}:all=1[a{i}]')
    layers = ''.join(f'[a{i+1}]' for i in range(len(cues)))
    mix.append(layers + f'amix=inputs={len(cues)}:normalize=0,alimiter=limit=0.85:level=0:latency=1,'
               f'apad,atrim=duration={frames * speed / 60:.6f}[sfx]')
    subprocess.run(cmd + ['-filter_complex', ';'.join(mix), '-map', '0:v', '-map', '[sfx]',
                   '-vf', 'vflip,scale=1920:1080:force_original_aspect_ratio=decrease:force_divisible_by=2,'
                   'pad=1920:1080:(ow-iw)/2:(oh-ih)/2', '-c:v', 'libx264', '-crf', '16',
                   '-pix_fmt', 'yuv420p', '-preset', 'veryfast', '-c:a', 'aac', '-b:a', '160k',
                   '-movflags', '+faststart', out / (name + '.mp4')], check=True)
