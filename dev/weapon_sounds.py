"""将工程已有的兵器音效分成挥动、触刃、落地三层。替换音源后可用 FFmpeg 重新导出。"""
import os
from pathlib import Path
import subprocess
import tempfile
from spell_sounds import SPELLS, textures

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / '资源/三英/兵器声'
FX = ROOT / '资源/单挑/sfx'

# 片段名、起始毫秒、保留毫秒、播放速率、增益、延迟毫秒
MIXES = {
    'arrival_drum': [('drum-1', 4, 644, .83, .51, 0), ('cloak-2', 79, 326, .91, .22, 60)],
    'blade_wind': [('swing-2', 112, 412, 1.1, .39, 0), ('cloak-2', 129, 211, .89, .19, 0)],
    'lance_wind': [('swing-2', 141, 270, 1.38, .28, 0), ('cut-1', 53, 115, 1.10, .44, 28)],
    'draw_steel': [('cloak-2', 133, 194, 1.2, .27, 0), ('cut-1', 24, 205, 1.11, .42, 0)],
    'blade_bite': [('heavy-slash-1', 190, 563, .94, .47, 0), ('sword-block-4', 0, 344, .84, .33, 0),
                   ('shaft-block-5', 22, 365, .77, .43, 2)],
    'lance_bite': [('spear-clash-3', 0, 810, 1.12, .42, 0), ('shaft-block-5', 41, 500, .82, .48, 0),
                   ('cut-3', 0, 225, .91, .28, 32)],
    'sword_bite': [('sword-block-1', 0, 325, 1.08, .54, 0), ('arrow-hit-A', 0, 244, .77, .53, 4)],
    'arrow_bite': [('arrow-hit-A', 0, 237, .94, .61, 0), ('weapon-drop-5', 0, 236, 1.14, .16, 13)],
    'boot_dust': [('horse-stamp-1', 110, 287, .96, .23, 0), ('skid-1', 0, 369, 1.25, .15, 0)],
    'armor_fall': [('fall-5', 391, 344, .88, .39, 0), ('weapon-drop-5', 0, 524, .92, .34, 48)],
    'armor_hit': [('shaft-block-5', 37, 384, 1.07, .41, 0), ('cut-3', 0, 239, .89, .39, 9)],
    # 名将分别为蓄势、出手、首次命中、收势。其余受击沿用一次轻响，避免叠音。
    'guan_yu_ready': [('horse-snort-2', 41, 483, .88, .36, 0), ('horse-stamp-1', 85, 325, .87, .45, 85),
                      ('sword-block-1', 28, 287, 1.32, .16, 330)],
    'guan_yu_wind': [('cloak-2', 92, 353, .86, .28, 0), ('swing-2', 106, 385, .81, .52, 209),
                     ('cut-2', 28, 198, 1.35, .34, 393)],
    'guan_yu_hit': [('heavy-slash-1', 186, 510, .82, .53, 0), ('drum-1', 9, 621, .79, .48, 0),
                    ('shaft-block-5', 20, 408, .72, .30, 25), ('weapon-drop-5', 57, 358, 1.19, .17, 122)],
    'guan_yu_return': [('horse-paw-1', 87, 403, 1.04, .31, 0), ('scrape-4', 72, 349, 1.12, .24, 48)],
    'gongsun_zan_ready': [('horse-snort-2', 45, 430, 1.14, .48, 0), ('horse-stamp-1', 92, 274, .90, .31, 54)],
    'gongsun_zan_wind': [('swing-2', 122, 389, 1.05, .38, 0), ('horse-stamp-2', 81, 342, 1.13, .36, 162),
                         ('arrow-flight-A', 0, 343, 1.32, .22, 259)],
    'gongsun_zan_hit': [('spear-clash-3', 0, 574, 1.17, .39, 0), ('drum-1', 14, 496, .95, .34, 0)],
    'gongsun_zan_return': [('horse-paw-1', 91, 427, 1.12, .42, 0), ('cloak-2', 122, 326, 1.17, .23, 84)],
    'tao_qian_ready': [('cloak-2', 94, 307, .80, .39, 0), ('skid-1', 33, 191, 1.17, .15, 15)],
    'tao_qian_wind': [('twirl-3', 43, 384, .79, .32, 0), ('swing-2', 129, 383, .90, .23, 250)],
    'tao_qian_hit': [('gong-2', 37, 875, 1.38, .25, 0), ('sword-block-1', 24, 312, 1.76, .14, 46)],
    'tao_qian_return': [('cloak-2', 65, 375, 1.05, .35, 0)],
    'hou_cheng_ready': [('horse-paw-2', 52, 356, .95, .50, 0)],
    'hou_cheng_wind': [('twirl-3', 30, 373, 1.04, .38, 0), ('horse-blow-2', 86, 469, 1.12, .21, 180)],
    'hou_cheng_hit': [('horse-stamp-1', 91, 311, .90, .45, 0), ('horse-stamp-2', 96, 378, 1.05, .42, 102),
                      ('shaft-block-5', 17, 418, .91, .19, 0)],
    'hou_cheng_return': [('horse-paw-1', 53, 351, 1.13, .36, 0)],
    'wei_xu_ready': [('shaft-block-5', 9, 297, .99, .36, 0)],
    'wei_xu_wind': [('swing-2', 105, 365, 1.07, .41, 0), ('cut-3', 37, 247, .89, .26, 120)],
    'wei_xu_hit': [('sword-block-2', 0, 462, .90, .46, 0), ('heavy-slash-1', 186, 541, 1.18, .41, 12)],
    'wei_xu_return': [('scrape-4', 58, 317, 1.2, .29, 0)],
    'li_su_ready': [('bow-draw-A', 0, 534, .88, .50, 203), ('cloak-2', 95, 297, 1.05, .35, 0),
                     ('gong-2', 48, 598, 1.61, .17, 175)],
    'li_su_wind': [('bow-release-C', 0, 326, 1.02, .57, 0), ('arrow-flight-A', 0, 460, 1.08, .44, 27),
                    ('horse-snort-2', 50, 447, 1.25, .28, 53)],
    'li_su_hit': [('arrow-hit-B', 0, 318, .93, .51, 0), ('drum-1', 13, 493, 1.08, .41, 7),
                   ('gong-2', 37, 490, 1.47, .21, 23)],
    'li_su_return': [('bow-stow-C', 0, 344, .93, .42, 0)],
    'song_xian_ready': [('bow-draw-A', 0, 541, 1.0, .53, 0)],
    'song_xian_wind': [('bow-release-A', 0, 314, 1.1, .57, 0), ('bow-release-C', 0, 326, 1.22, .54, 72),
                       ('arrow-flight-A', 0, 317, 1.54, .30, 69)],
    'song_xian_hit': [('arrow-hit-B', 0, 318, .95, .57, 0), ('arrow-body-D', 0, 201, 1.05, .40, 14)],
    'song_xian_return': [('bow-stow-C', 0, 344, 1.04, .44, 0)],
    'lu_bu_ready': [('horse-stamp-1', 95, 356, .82, .41, 0), ('scrape-4', 31, 381, .79, .27, 46)],
    'lu_bu_wind': [('twirl-3', 53, 352, 1.07, .36, 0), ('swing-2', 111, 370, .92, .52, 176),
                   ('cut-2', 38, 259, 1.05, .34, 544)],
    'lu_bu_hit': [('heavy-slash-1', 190, 594, .83, .47, 0), ('drum-1', 9, 597, .71, .57, 0),
                  ('spear-clash-3', 0, 613, 1.12, .38, 140), ('shaft-block-5', 15, 373, .88, .27, 142)],
    'lu_bu_return': [('cloak-2', 97, 310, .91, .32, 0), ('horse-paw-1', 118, 419, .89, .37, 67)],
    'zhang_liao_ready': [('scrape-4', 32, 350, .88, .30, 0), ('sword-block-4', 0, 266, .74, .20, 65)],
    'zhang_liao_wind': [('swing-2', 102, 403, .92, .50, 0), ('cut-2', 42, 319, .84, .37, 59)],
    'zhang_liao_hit': [('heavy-slash-1', 186, 610, .88, .50, 0), ('drum-1', 16, 529, .80, .51, 4),
                       ('sword-block-2', 0, 326, .97, .32, 35)],
    'zhang_liao_return': [('cloak-2', 122, 299, 1.14, .35, 2), ('shaft-block-5', 55, 269, .84, .16, 83)],
    'zhang_he_ready': [('horse-stamp-1', 114, 271, 1.12, .29, 0), ('twirl-3', 54, 303, 1.27, .42, 21)],
    'zhang_he_wind': [('swing-2', 154, 275, 1.46, .41, 0), ('arrow-cut-B', 0, 259, 1.23, .36, 66),
                      ('arrow-cut-A', 0, 220, 1.34, .28, 117)],
    'zhang_he_hit': [('spear-clash-6', 0, 560, 1.24, .54, 0), ('cut-3', 0, 290, 1.17, .41, 0),
                     ('arrow-hit-C', 0, 276, .96, .45, 24)],
    'zhang_he_return': [('horse-stamp-1', 106, 302, .91, .28, 0), ('cloak-2', 103, 235, 1.07, .21, 41)],
    'cao_cao_ready': [('drum-1', 4, 536, .93, .34, 0), ('scrape-5', 5, 402, .85, .24, 124)],
    'cao_cao_wind': [('swing-2', 131, 325, .81, .39, 0), ('cut-1', 41, 230, .87, .37, 87)],
    'cao_cao_hit': [('gong-2', 0, 778, 1.06, .38, 0), ('drum-1', 0, 568, .72, .52, 0),
                    ('shaft-block-5', 27, 403, .82, .39, 14)],
    'cao_cao_return': [('horse-stamp-1', 117, 353, .94, .37, 0), ('cloak-2', 147, 331, .98, .29, 88)],
}

MIXES.update(SPELLS)


def export(folder, mixes):
    OUT.mkdir(exist_ok=True)
    for key, layers in mixes.items():
        cmd = [os.environ.get('FFMPEG','ffmpeg'), '-nostdin','-loglevel','error','-y']
        chain = []
        for i, (clip, start, ms, rate, gain, delay) in enumerate(layers):
            if clip.startswith('@'):
                source = ROOT / '资源/core/sfx/remaster' / (clip[1:]+'.wav')
            elif clip.startswith('#'):
                source = folder / (clip[1:]+'.wav')
            else:
                source = FX/(clip+'.mp3')
            cmd.extend(['-i', source])
            fade = min(.07, ms/4000/rate)
            chain.append(f'[{i}]atrim=start={start/1000}:duration={ms/1000},asetpts=PTS-STARTPTS,'
                         f'aresample=44100,asetrate={round(rate*44100)},aresample=44100,'
                         f'afade=t=in:d=0.002,afade=t=out:st={ms/1000/rate-fade}:d={fade},'
                         f'volume={gain},adelay={delay}:all=1[l{i}]')
        inputs = ''.join(f'[l{i}]' for i in range(len(layers)))
        chain.append(inputs+f'amix=inputs={len(layers)}:normalize=0,highpass=f=45,'
                     'alimiter=limit=0.79:attack=2:release=70:level=0:latency=1')
        subprocess.run(cmd+['-filter_complex',';'.join(chain),'-ar','44100','-ac','1',
                            '-c:a','pcm_s16le', OUT/(key+'.wav')],check=True)

def build(mixes=MIXES):
    with tempfile.TemporaryDirectory() as tmp:
        textures(Path(tmp))
        export(Path(tmp), mixes)


if __name__ == '__main__':
    build()
