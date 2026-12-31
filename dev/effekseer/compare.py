"""Synchronized A/B film for the three in-game captures. Run after recording both takes."""
from pathlib import Path
import os
import re
import subprocess
import sys
from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).resolve().parents[2]
work = root / '.dev/efk'
out = root / 'artifacts' / 'Effekseer'
out.mkdir(exist_ok=True)
ff = os.environ.get('FFMPEG', 'ffmpeg')
old, new = (Path(p).resolve() for p in sys.argv[1:3])
font_dir = Path('/System/Library/Fonts/Supplemental/')
regular = root / '资源/字体/NotoSansSC-Medium.ttf'
title = font_dir / 'Songti.ttc'
number = font_dir / 'DIN Alternate Bold.ttf'
if not title.exists():
    title = number = regular
gold, ivory, celadon, faint = '#EBBD72', '#FFF0D2', '#9FC3C4', '#547579'


def take(folder):
    log = (folder/'record.log').read_text()
    assert '画幅 2560x1440' in log and '技能光效切换到兼容模式' not in log
    count = int(re.search(r'名将演武完成 (\d+) 帧',log)[1])
    events = [(int(i),key) for i,key in re.findall(r'^录音点 (\d+) (\w+)$', log, re.M)]
    return count, events


total, cues = take(new)
assert (total, cues) == take(old)
assert [v for _,v in cues[::4]] == ['lu_bu_ready','guan_yu_ready','spell_focus']
cuts = [i - 36 for i,_ in cues[::4]] + [total]
names = [('吕布','无双乱舞'),('关羽','武圣断岳'),('通用计策','焦热')]
order = [1,0,2]
# The spell uses its second sound for release. The two heroes' second sound is the windup.
release = [36+round(.61*60),36+round(.77*60),cues[9][0]-cuts[2]]
base = [ff,'-nostdin','-hide_banner','-loglevel','error','-y']
video = ['-c:v','libx264','-preset','veryfast','-crf','15','-pix_fmt','yuv420p','-threads','6']


def draw_card(i, slow):
    # Only the letterpress titles, border and timeline are drawn here. FFmpeg places the
    # two screen recordings in the transparent windows without altering their colours.
    plate = Image.new('RGBA',(2560,1080),'#0B171D')
    draw = ImageDraw.Draw(plate)
    def text(x,y,label,pt,color,font=regular,anchor='mm'):
        draw.text((x,y),label,fill=color,anchor=anchor,font=ImageFont.truetype(str(font),pt))
    def diamond(x,y,size,color):
        draw.polygon([(x-size,y),(x,y-size),(x+size,y),(x,y+size)],fill=color)
    for y in range(1080):
        h = max(0,1-abs(y-400)/690)
        draw.line((0,y,2560,y),fill=(int(6+8*h),int(14+19*h),int(19+21*h)))
    for x in [40,1296]:
        side = x==1296
        tint = gold if side else celadon
        draw.rectangle((x-2,198,x+1225,889),outline=('#846339' if side else '#3F6065'),width=2)
        draw.rectangle((x,200,x+1223,887),fill=(0,0,0,0))
        for a in [x-2,x+1225]:
            for b in [198,889]:
                diamond(a,b,7,tint)
        label = '新版  ·  Effekseer' if side else '原版'
        text(x+22,150,label,35,tint,anchor='lm')
        draw.line((x,132,x,171),fill=tint,width=5)
        text(x+1222,152,['紫霆  /  双月戟刃','赤金刀芒  /  碎岩尘浪','飞火  /  卷焰热浪'][i] if side else '一阶演武',29,'#9EB4B2',anchor='rm')
    # Red studio seal and centred title.
    draw.rounded_rectangle((40,31,107,98),radius=6,fill='#A53A27')
    draw.rounded_rectangle((45,36,102,93),radius=4,outline='#F2BE8D',width=2)
    text(73,62,'武',47,ivory,title)
    text(132,64,'新 英 杰 传',37,ivory,title,anchor='lm')
    text(354,65,'/   0%d   —   03'%(order.index(i)+1),29,gold,number,anchor='lm')
    who,skill=names[i]
    label = who+'  ·  '+skill
    text(1280,64,label,67,ivory,title)
    for direction in [-1,1]:
        a=1280+direction*311
        draw.line((a,68,a+direction*173,68),fill='#8F754E',width=2)
        diamond(a,68,7,gold)
        diamond(a+direction*16,68,3,gold)
    text(2520,65,'半速回放   × 0.5' if slow else '正常速度   × 1.0',36,gold,anchor='rm')
    start, length = cuts[i], cuts[i+1]-cuts[i]
    marks = [36,release[i],cues[4*i+2][0]-start,cues[4*i+3][0]-start]
    draw.line((40,954,2520,954),fill=faint,width=2)
    for key,n in zip(['蓄势','出手','命中','收招'],marks):
        x=40+round(n*2480/(length-1))
        diamond(x,954,11,'#12232D')
        diamond(x,954,7,gold if key=='命中' else celadon)
        text(x,1003,key,31,ivory if key=='命中' else celadon)
    if i==2:
        text(2520,1003,'诸葛亮演示',30,celadon,anchor='rm')
    path = work/f'plate-{i}-{slow}.png'
    plate.save(path)
    return path


def compare():
    cursor = Image.new('RGBA',(42,42))
    pen=ImageDraw.Draw(cursor)
    for size,color in [(18,'#9F6F38'),(15,'#FBD28D'),(7,'#FFF6D4')]:
        pen.polygon([(21-size,21),(21,21-size),(21+size,21),(21,21+size)],fill=color)
    cursor.save(work/'cursor.png')
    segments=[]
    for i in order:
        start, end = cuts[i:i+2]
        n=end-start
        # Do the expensive source decode once per shot. FFV1 keeps the two passes identical.
        crop = 'trim=start_frame=%d:end_frame=%d,setpts=N/(60*TB),crop=1884:1058:338:190,scale=1224:688:flags=lanczos'%(start,end)
        graph=f'[0:v]{crop},pad=1240:688:0:0[l];[1:v]{crop},pad=1240:688:16:0[r];[l][r]hstack,pad=2560:1080:40:200'
        pair = work/f'pair-{i}.mkv'
        inputs = sum((['-threads','4','-i',p/'take.mkv'] for p in [old,new]),[])
        subprocess.run(base+inputs+['-filter_complex_threads','4','-filter_complex',graph,
                       '-pix_fmt','bgr0','-c:v','ffv1','-threads','5',pair],check=True)
        for speed in [1,2]:
            filename=f'segment-{speed}-{i}.mp4'
            segments.append((speed,filename))
            layers=(f'[0:v]settb=1/60,setpts=N*{speed},tpad=stop_mode=clone:stop=2,fps=60,trim=end_frame={n*speed}[pair];'
                    f'[pair][1:v]overlay=0:0:format=auto[plate];'
                    f'[plate][2:v]overlay=x=19+2480*t*60/{(n-1)*speed}:y=934:format=auto,format=yuv420p')
            subprocess.run(base+['-threads','4','-i',pair,'-i',draw_card(i,speed==2),'-i',work/'cursor.png',
                           '-filter_complex_threads','4','-filter_complex',layers,'-frames:v',str(n*speed)]
                           +video+[work/filename],check=True)
            print(filename,flush=True)
    manifest=work/'segments.txt'
    manifest.write_text(''.join(f"file '{name}'\n" for _,name in sorted(segments,key=lambda x:x[0])))
    soundtrack(['-f','concat','-safe','0','-i',manifest],True)


def soundtrack(inputs,ab):
    timeline=[]
    length=0
    for speed in ([1,2] if ab else [1]):
        for i in (order if ab else range(3)):
            timeline.extend((length+(pos-cuts[i])*speed,key,speed) for pos,key in cues[4*i:4*i+4])
            length+=(cuts[i+1]-cuts[i])*speed
    filters=[]
    cmd=base+inputs
    for j,(pos,key,speed) in enumerate(timeline,1):
        cmd+=['-i',root/'资源/三英/兵器声'/(key+'.wav')]
        rate='aresample=48000,asetrate=24000,aresample=48000,' if speed==2 else 'aresample=48000,'
        filters.append(f'[{j}:a]{rate}adelay={pos*800}S:all=1[a{j}]')
    mix=''.join(f'[a{j+1}]' for j in range(len(timeline)))
    filters.append(mix+f'amix=inputs={len(timeline)}:normalize=0,alimiter=limit=0.85:level=0:latency=1,apad,atrim=end_sample={length*800}[sfx]')
    argv=cmd+['-filter_complex',';'.join(filters),'-map','0:v','-map','[sfx]']
    argv+=['-c:v','copy'] if ab else video
    name='三招新旧对比-原速与半速.mp4' if ab else '三招新版-原画幅.mp4'
    subprocess.run(argv+['-c:a','aac','-b:a','160k','-movflags','+faststart',out/name],check=True)


if __name__=='__main__':
    compare()
    soundtrack(['-threads','4','-i',new/'take.mkv'],False)
