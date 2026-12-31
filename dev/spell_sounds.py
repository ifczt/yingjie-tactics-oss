"""术法、阵法和兵器的分段拟音。时钟由动作提供，音频文件不预埋蓄势到释放的等待。"""
from array import array
from math import exp, pi, sin
import random
import wave

# @ 是工程内原有计策声音，# 是下方合成的瞬态和余响，其余取自单挑音库。
SPELLS = {
    'spell_focus': [('cloak-2', 55, 206, .97, .22, 0), ('ui-wind', 225, 206, 1.08, .38, 24)],
    'spell_fade': [('ui-wind', 523, 321, 1.24, .35, 0)],
    'seal_focus': [('cloak-2', 76, 282, .86, .24, 0), ('#fall', 0, 201, 1.24, .12, 23)],
    'seal_cast': [('ui-wind', 310, 472, .96, .54, 0), ('#jade', 0, 396, 1.32, .21, 0)],
    'seal_close': [('cloak-2', 135, 223, 1.05, .12, 28)],
    'array_open': [('cloak-2', 99, 316, .94, .25, 0), ('#fall', 0, 295, .86, .27, 23),
                   ('ui-wind', 229, 484, 1.05, .47, 14)],
    'array_heal': [('#jade', 0, 525, .84, .15, 0), ('#fall', 0, 332, .65, .28, 20),
                   ('cloak-2', 85, 275, .78, .23, 36)],
    'array_break': [('gong-2', 42, 501, 1.42, .26, 0), ('#crack', 0, 525, 1.32, .54, 0)],
    'blessing': [('#jade', 0, 658, 1.21, .32, 0), ('@heal', 0, 634, 1.16, .46, 0)],
    'restore': [('@heal', 0, 770, .95, .60, 0), ('#jade', 0, 574, 1.4, .26, 62)],
    'morale_call': [('cloak-2', 116, 234, 1.02, .20, 0), ('drum-1', 26, 250, .97, .16, 0)],
    'morale_rise': [('drum-1', 60, 482, .81, .22, 0), ('@morale_up', 290, 674, 1.17, .42, 0)],
    'morale_break': [('@morale_down', 0, 694, 1.04, .40, 0), ('#thump', 0, 348, .8, .48, 0)],
    'ward_lock': [('shaft-block-5', 25, 314, .80, .22, 0), ('#jade', 0, 639, .66, .39, 0)],
    'ward_bash': [('shaft-block-5', 0, 285, .76, .4, 0), ('#thump', 0, 332, .89, .46, 0)],
    'hex_cast': [('ui-wind', 342, 470, .86, .60, 0), ('#veil', 0, 425, 1.22, .28, 0)],
    'hex_bind': [('@confuse', 0, 536, .74, .22, 0), ('#veil', 0, 624, .87, .47, 0)],
    'chain_bind': [('scrape-4', 122, 297, 1.2, .26, 0), ('sword-block-4', 0, 318, 1.29, .32, 3),
                   ('sword-block-1', 0, 298, 1.64, .22, 82), ('shaft-block-5', 5, 364, .74, .35, 162)],
    'stone_drop': [('#fall', 0, 314, 1, .72, 0)],
    'stone_crush': [('#rubble', 0, 737, 1, .96, 0), ('#thump', 0, 330, .82, .41, 0)],
    'rock_slide': [('#rubble', 0, 663, .97, .74, 0), ('#thump', 0, 404, .79, .41, 0),
                   ('#rubble', 0, 530, 1.13, .43, 123)],
    'mud_wave': [('@water', 256, 565, .85, .32, 0), ('#thump', 0, 389, .88, .6, 0),
                 ('#crack', 0, 535, .76, .55, 43)],
    'fire_spark': [('#ignite', 0, 318, 1.04, .59, 0), ('#ember', 0, 212, .95, .24, 10)],
    'fire_burst': [('#combust', 0, 742, 1.08, .84, 0), ('#ember', 0, 595, .89, .36, 18),
                   ('#thump', 0, 214, 1.16, .21, 0)],
    'fire_roar': [('#combust', 0, 729, .94, .88, 0), ('#ignite', 0, 279, .83, .30, 61),
                  ('#ember', 0, 530, .96, .46, 127), ('#thump', 0, 394, .92, .27, 0)],
    'wave_surge': [('ui-rain', 1088, 439, 1.12, .81, 0), ('@water', 68, 270, 1.17, .17, 0)],
    'wave_break': [('@water', 252, 660, .92, .44, 0), ('ui-rain', 1901, 691, 1, .88, 22),
                   ('#thump', 0, 338, .93, .36, 0)],
    'whirlpool': [('@water', 234, 617, 1.1, .32, 0), ('@water', 176, 485, .81, .21, 122),
                  ('ui-rain', 2009, 580, 1.37, .77, 0)],
    'arrow_loose': [('bow-release-A', 0, 314, 1.03, .64, 0), ('arrow-flight-C', 0, 356, 1.24, .36, 5)],
    'arrow_draw': [('cloak-2', 90, 241, 1.16, .16, 0), ('bow-draw-A', 91, 432, 1.04, .81, 0)],
    'dragon_thrust': [('swing-2', 185, 301, 1.38, .32, 0), ('arrow-cut-A', 0, 228, 1.14, .37, 0),
                      ('arrow-cut-B', 0, 212, 1.44, .29, 63)],
    'dragon_strike': [('spear-clash-6', 0, 229, .89, .27, 0), ('#thump', 0, 420, 1.16, .62, 0),
                      ('arrow-hit-C', 0, 226, .87, .52, 19), ('cut-3', 0, 261, 1.25, .35, 68)],
    'twin_cut': [('cut-2', 26, 223, 1.05, .43, 0), ('swing-2', 189, 204, 1.28, .28, 78)],
    'stampede': [('gallop-6', 125, 527, 1.13, .47, 0), ('horse-stamp-2', 87, 294, .91, .34, 0)],
}
RATE = 44100


def impact_texture(key, buf, rng):
    """破岩使用多段短促宽带撞击。火焰的低频湍流与火星分轨。"""
    def noise_burst(start, duration, gain, pole, sustain, attack):
        low, mid = 0., 0.
        for j in range(min(int(duration*RATE),len(buf)-start)):
            u = j/(duration*RATE)
            low += pole*(rng.uniform(-1,1)-low)
            mid += .003*(low-mid)
            envelope = min(1.,u/attack) * (1-u)**sustain
            buf[start+j] += gain*(low-mid)*envelope
    if key == 'rubble':
        noise_burst(0,.58,3.1,.024,3,.012)
        noise_burst(0,.102,1.23,.28,4,.02)
        # 石块分批触地，后两次反弹减弱。撞击留下短促、不等长的低频共振。
        for moment,gain in [(0.,1.0),(.061,.66),(.116,.48),(.196,.27),(.347,.16)]:
            start = round(moment*RATE)
            for j in range(round(.113*RATE)):
                t=j/RATE
                buf[start+j]+=gain*min(1.,t*800)*exp(-52*t)*(
                    .8*sin(2*pi*137*t)+.63*sin(2*pi*306*t)+.37*sin(2*pi*711*t))
            noise_burst(start,.074,gain*1.42,.38,4,.02)
        for i in range(36):
            begin = rng.uniform(.008,.58)**1.38
            span = rng.uniform(.019,.105)
            noise_burst(int(begin*RATE),span,1.12*exp(-begin*4),rng.uniform(.06,.43),3,.025)
            noise_burst(int((begin+.012)*RATE),span*1.8,1.4*exp(-begin*5),.051,4,.06)
    elif key=='fall':
        noise_burst(0,.319,3.7,.031,.45,.77)
        noise_burst(0,.312,.9,.14,.6,.74)
    else:
        small=key=='ignite'
        length=.318 if small else .758
        noise_burst(0,length,2.8,.061 if small else .019,2.4,.19 if small else .042)
        noise_burst(0,length,.68,.32 if small else .16,1.8,.074)
        for i in range(17):
            begin=rng.uniform(0.,length*.68)
            noise_burst(int(begin*RATE),length*rng.uniform(.12,.37),2.9*exp(-3.7*begin),.028,2,.19)


def textures(folder):
    """非乐音的短促撞击、颗粒和风声。固定随机序列保证在不同关卡复用相同样本。"""
    for key in ['jade', 'thump', 'crack', 'ember', 'veil', 'fall', 'rubble', 'ignite', 'combust']:
        rng = random.Random(key)
        buf = [0.] * int(.82 * RATE)
        if key in ('fall', 'rubble', 'ignite', 'combust'):
            impact_texture(key,buf,rng)
        elif key in ('crack', 'ember'):
            stone = key == 'crack'
            for i in range(74 if stone else 125):
                start = 0 if i == 0 else int(rng.random()**1.65 * RATE * .69)
                freq = rng.uniform(490, 3200) if stone else rng.uniform(1450, 6200)
                dur = rng.uniform(.008, .044) if stone else rng.uniform(.003, .013)
                amp = rng.uniform(.19, .94)*exp(-start/RATE*3.1)
                for j in range(int(dur*RATE)):
                    t = j/RATE
                    x = sin(2*pi*freq*t) if stone else sin(2*pi*freq*t*(1-29*t))
                    buf[start+j] += amp*(x+rng.uniform(-1,1))*exp(-6*t/dur)
        else:
            for j in range(len(buf)):
                t = j/RATE
                if key == 'thump':
                    # 冲击后迅速降频，尾声留空间给碎屑。
                    x = sin(2*pi*(62*t+2.2*(1-exp(-56*t))))*exp(-15*t)
                elif key == 'jade':
                    x = sum(sin(2*pi*f*t)*a*exp(-t*k) for f,a,k in
                            [(973,1,5), (979,.41,7), (2287,.47,11), (3733,.2,18), (5381,.12,31)])
                else:
                    x = (sin(2*pi*(539*t-248*t*t))+sin(2*pi*(523*t-222*t*t)))*exp(-4*t)
                buf[j] = x * min(1, t*340)
        with wave.open(str(folder/(key+'.wav')), 'wb') as sound:
            sound.setparams((1,2,RATE,0,'NONE','not compressed'))
            scale=28500/max(map(abs,buf))
            samples=array('h',(round(x*scale) for x in buf))
            sound.writeframes(samples.tobytes())
