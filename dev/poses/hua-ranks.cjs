// 华雄专用披挂。以本人整身原画为底，保留五官、握姿、人马遮挡与兵器时序。
// 坐标均在 cels/hua_battle/poses.png 上。每行依次为马眼与俯角、鞍心、
// 当胸、肩、执枪手、盔顶、近侧两只马蹄上沿与腿的倾角、非技能帧的刃尖。
const pathName=require('node:path')
const {createCanvas,Path2D,loadImage}=require('@napi-rs/canvas')
const {read,tip}=require('./cels.cjs')
const points=[
 [[230,81,40],[167,117],[215,126],[152,82],[169,88],[157,18],[134,173,3],[191,174,7]],
 [[532,79,42],[470,118],[519,125],[456,80],[473,88],[464,15],[436,174,2],[493,174,6],[420,16]],
 [[842,122,92],[770,122],[813,138],[756,86],[775,94],[771,19],[734,174,1],[789,173,4],[726,21]],
 [[1147,82,42],[1084,118],[1131,128],[1064,80],[1085,88],[1071,16],[1043,174,0],[1100,174,4],[1026,19]],
 [[243,288,40],[171,317],[221,325],[157,282],[176,288],[173,220],[114,364,32],[236,361,-42],[129,222]],
 [[546,298,39],[470,323],[520,334],[455,288],[479,296],[476,225],[452,366,-24],[501,364,28],[430,224]],
 [[852,297,40],[781,319],[830,333],[766,288],[790,296],[784,226],[745,353,28],[800,363,20],[741,228]],
 [[1173,284,35],[1095,314],[1151,318],[1079,278],[1105,291],[1093,223],[1024,348,63],[1171,340,-54],[1056,222]],
 [[228,491,40],[166,527],[213,539],[151,492],[134,481],[142,430],[127,583,9],[191,585,4],[60,458]],
 [[540,498,43],[470,523],[519,537],[449,487],[434,451],[457,427],[437,585,1],[491,585,4]],
 [[856,504,39],[779,528],[827,541],[770,500],[798,513],[788,435],[725,582,14],[806,581,7]],
 [[1151,497,42],[1089,528],[1134,539],[1071,497],[1086,501],[1075,429],[1049,583,1],[1104,585,3]],
 [[226,689,33],[169,736],[218,738],[142,705],[159,712],[127,645],[134,790,-7],[201,783,-3],[89,661]],
 [[509,665,18],[468,725],[517,716],[438,687],[455,699],[428,631],[443,791,8],[528,749,8],[384,641]],
 [[803,647,6],[770,718],[813,687],[739,681],[751,690],[721,624],[751,788,2],[843,711,-23],[680,634]],
 [[1158,692,40],[1089,736],[1136,742],[1067,700],[1084,712],[1073,641],[1053,789,-6],[1121,789,-2],[1018,651]],
 [[238,916,40],[154,941],[205,958],[143,902],[141,914],[164,845],[105,985,22],[178,985,-11]],
 [[544,910,38],[460,936],[515,945],[438,895],[462,909],[467,839],[397,982,35],[516,975,-35]],
 [[850,913,35],[766,929],[821,939],[759,888],[799,897],[747,836],[694,967,55],[831,959,-39]],
 [[1161,916,44],[1083,935],[1131,954],[1075,901],[1107,918],[1072,842],[1024,980,20],[1122,982,-21]],
 [[231,1106,39],[157,1143],[210,1154],[146,1107],[164,1120],[169,1037],[129,1194,2],[185,1191,-4],[103,1056]],
 [[535,1129,67],[458,1144],[511,1167],[449,1119],[470,1126],[468,1044],[426,1190,-17],[497,1192,21],[421,1055]],
 [[843,1149,92],[756,1152],[808,1173],[748,1127],[768,1136],[779,1054],null,null,[725,1071]],
 [[1168,1173,42],[1061,1162],[1128,1190],[1075,1137],[1086,1173],[1139,1090],null,null,[1175,1203]]
]

const bronze=['#2a1315','#63341c','#a45b34','#e89f5c','#fff0aa']
const iron=['#180f16','#26202b','#443147','#80636a','#d2b1a0']
const gold=['#351714','#6a2e13','#ce7625','#f8ba4e','#ffefac']
const silk=['#350e15','#5f1113','#a52114','#d72b12','#f05d2b']
const ink='#261118'
const rad=deg=>deg*Math.PI/180

function outfit(sheet,cel,i,scale,level,shoulder) {
  const [eye,seat,chest,arm,fist,helm,rear,fore,end]=points[i]
  const [,left,top,width,height,cx,cy,tx,ty]=cel
  const blade=tx==null?end:[tx,ty]
  const [sx,sy]=seat, [ax,ay]=arm
  const plate=[bronze,iron,gold][level-2],rim=level===2?bronze:gold
  const tilt=Math.atan2(chest[1]-sy,chest[0]-sx)-.18
  // 染披风只取背后橙红布料。盔甲的暖紫暗面沿用原画的明暗结构。
  const base=createCanvas(512,416), raw=base.getContext('2d')
  raw.drawImage(sheet,left,top,width,height,232+(left-cx)*scale*2,376+(top-cy)*scale*2,width*scale*2,height*scale*2)
  const frame=raw.getImageData(0,0,512,416)
  const data=frame.data
  for(let p=0;p<data.length;p+=4){
    if(!data[p+3])continue
    const x=(p/4%512-232)/(scale*2)+cx, y=((p>>11)-376)/(scale*2)+cy
    const r=data[p],g=data[p+1],b=data[p+2]
    let c
    if(x<ax-8 && y<ay+34 && r>g*1.83 && g>b*1.55 && r>66){
      const dye=Math.min(1,(ax-8-x)/15)
      c=[r*(1-.06*dye),g*(1-(level===2?.3:.56)*dye),b*.96+4*dye]
    }
    if(r>b*.85 && b>g*1.13 && b>28 && r<190 && x<sx+34 && x>ax-40 && y<sy+27){
      const v=Math.min(3.99,(r+g+b)/92)
      const lo=parseInt(plate[Math.floor(v)].slice(1),16), hi=parseInt(plate[Math.ceil(v)].slice(1),16)
      c=[16,8,0].map(n=>((lo>>n)&255)*(1-v%1)+((hi>>n)&255)*(v%1))
    }
    if(c)for(let k=0;k<3;k++)data[p+k]=c[k]
  }
  raw.putImageData(frame,0,0)
  const hi=createCanvas(512,416),g=hi.getContext('2d')
  const shift=(x,y,angle,paint)=>{
    g.save();g.translate(x,y);g.rotate(angle);paint();g.restore()
  }
  const path=(shape,fill,edge=ink,width=2.2)=>{
    const p=new Path2D(shape)
    if(fill){g.fillStyle=fill;g.fill(p)}
    if(width){g.strokeStyle=edge;g.lineWidth=width;g.stroke(p)}
  }
  const metal=(colors,x,y,x2,y2)=>{
    const v=g.createLinearGradient(x,y,x2,y2)
    for(const [t,n] of [[0,1],[.23,3],[.34,4],[.48,2],[.77,1],[1,2]])v.addColorStop(t,colors[n])
    return v
  }
  const stud=(x,y,r,gem=false)=>{
    g.beginPath();g.arc(x,y,r,0,Math.PI*2)
    g.fillStyle=metal(gem?['#130c2c','#100c3c','#0659c7','#58cdfd','#e4f7ff']:rim,x-r,y-r,x+r,y+r)
    g.fill();g.strokeStyle=ink;g.lineWidth=Math.min(r*.48,1.8);g.stroke()
  }
  const lion=(x,y,r)=>{
    g.save();g.beginPath();g.arc(x,y,r,0,Math.PI*2)
    g.strokeStyle=ink;g.lineWidth=2.5;g.stroke();g.clip()
    g.drawImage(shoulder,126,118,18,18,x-r,y-r,r*2,r*2)
    g.restore()
  }
  g.translate(232,376);g.scale(scale*2,scale*2);g.translate(-cx,-cy)
  g.lineJoin='round';g.lineCap='round'
  // 整片朱红披风从肩下翻出，两层衣摆在冲刺、腾空和后仰时随肩胯夹角扬起。
  if(i<22)shift(ax,ay,([4,5,6,7,10,16,17,18,19].includes(i)?.21:-.18)+tilt*.39,()=>{
    g.scale([.96,1.11,1.22][level-2],.96)
    path('M4 -9 C-28 -4 -47 -35 -82 -6 Q-64 -10 -71 8 Q-72 14 -88 16 Q-61 38 -36 28 L-45 37 Q-7 42 9 11Z',metal(silk,-52,-24,-61,53))
    path('M-76 -8 Q-56 -18 -34 -6 Q-56 -13 -66 -4 Q-51 4 -42 8 Q-67 7 -76 -8Z','#ee4d1a',null,0)
    path('M-85 16 Q-61 20 -34 8 Q-47 25 -68 24 Q-49 27 -36 28 L-45 37 Q-26 35 -12 28','#7c120f','#520f0a',1.3)
    path('M-83 18 Q-59 34 -36 26 M-41 35 Q-19 32 -11 25',null,rim[3],1.7)
    if(level===4)path('M-71 18 Q-58 21 -53 14 Q-45 17 -31 8 Q-36 14 -48 18 L-53 22Z',rim[3],rim[1],1)
  })
  g.save();g.resetTransform();g.drawImage(base,0,0,512,416);g.restore()
  // 马腿按当帧蹄尖的朝向收束。护胫上宽下窄，腾空时不会垂直插入马腹。
  for(const hoof of [rear,fore])if(hoof)shift(hoof[0],hoof[1],rad(hoof[2]),()=>{
    g.scale(1.1+(level-2)*.18,1.02+(level-2)*.16)
    path('M-13 -16 Q-1 -24 12 -17 L10 -2 L2 3 L-9 0Z',metal(plate,-13,-9,13,-4))
    path('M-13 -15 Q0 -22 12 -16 M-10 -9 Q1 -14 11 -10 M-8 -3 L1 0 L9 -5',null,rim[3],1.55)
    if(level>2)stud(1,-12,2.5)
  })
  // 鞍裙与前胸铠用同一马背轴，后幅切成向尾侧张开的鱼鳞甲。
  shift(sx,sy,tilt,()=>{
    const reach=i>=22?.56:1
    g.scale(1,reach)
    if(i<22)shift(0,0,0,()=>{
      g.scale(.94+(level-2)*.13,.95+(level-2)*.13)
      path('M-52 3 Q-61 31 -70 34 L-21 37 L6 28 L-6 1 Z',metal(silk,-45,2,-45,44))
      path('M-62 31 L-28 34',null,rim[3],1.4)
    })
    for(let n=0;n<level;n++)shift(-45+n*12,-2+n*.5,rad(9-n*4),()=>{
      g.scale(1,.81+(level-2)*.22)
      path('M-1 -2 Q5 -6 20 -5 L18 26 L8 35 L-13 28 Q-3 12 -1 -2Z',metal(plate,-5,-4,10,25))
      path('M-10 26 L7 31 L16 24 M-6 16 L8 21 L16 16',null,ink,3)
      path('M-10 25 L7 30 L16 23 M-6 15 L8 20 L16 15',null,rim[3],1.6)
      if(level>=3)path('M-3 10 Q-1 8 1 4 M-2 23 L5 26 L12 22',null,rim[4],1.2)
      stud(5,9,2.3)
    })
    path('M-14 -4 Q1 -17 17 -6 L15 18 L-13 18Z',metal(plate,-16,0,16,10))
    for(let j=0;j<3;j++)shift(0,-3+j*8,0,()=>{
      path('M-16 2 Q-3 -8 14 -2 L17 6 Q0 1 -15 9Z',metal(plate,-15,-4,15,4),ink,1.7)
      path('M-14 6 Q1 0 15 4',null,rim[3],1.8)
    })
    if(level>=3)lion(0,-2,7.5)
  })
  // 四节颈甲顺着缰线斜向耳根收窄，避开低头姿势中的鼻梁。
  if(level>2 && i<22 && eye[2]<60){
    const neck=Math.atan2(eye[1]-chest[1],eye[0]-chest[0])
    shift(chest[0]-5,chest[1]-13,neck+Math.PI/2,()=>{
      for(let j=0;j<3;j++)shift(j*2,-8-j*8,0,()=>{
        g.scale(1-j*.09,1)
        path('M-19 -8 Q-8 -5 9 -4 L11 6 Q-5 9 -23 2Z',metal(plate,-21,-5,11,2),ink,1.6)
        path('M-20 0 Q-8 5 9 4',null,rim[3],1.6)
        stud(-14,-1,1.7)
      })
    })
  }
  if(i<22)shift(...chest,tilt,()=>{
    g.scale(1+(level-2)*.2,1.01+(level-2)*.19)
    path('M-29 -8 L-4 -4 L14 -11 L16 4 L9 22 L0 26 L-22 15Z',metal(plate,-18,-9,14,20))
    for(let k=0;k<3;k++){
      path('M-21 '+(k*5+1)+' L1 '+(k*5+11)+' L13 '+(k*5),null,ink,3.8)
      path('M-21 '+(k*5)+' L1 '+(k*5+10)+' L13 '+(k*5-1),null,rim[3],1.4)
    }
    path('M-18 -8 L-4 -6 L2 -10 L13 -15 L11 -4 L2 9 L-7 7Z',metal(rim,-10,-14,8,8))
    lion(-2,-3,10)
    if(level===4)stud(1,10,3,true)
  })
  // 马额的蓝宝石、立耳与鼻梁分开定位，眼睛和口鼻不覆盖。
  shift(eye[0],eye[1],rad(eye[2]-40),()=>{
    if(level===4)path('M-9 -8 Q-19 -18 -17 -34 Q-10 -24 4 -17 L6 -9Z',metal(gold,-17,-30,-2,-9))
    path('M-18 -15 Q-5 -19 11 -10 L19 5 L11 9 L8 0 L0 -5 L-10 -3Z',metal(plate,-10,-18,12,6))
    path('M-14 -13 Q-4 -14 9 -8 L16 4',null,rim[3],2)
    if(level>2){
      path('M-11 -6 L-3 6 L7 9 L2 15 L-12 11 L-17 1Z',metal(plate,-16,-7,3,12))
      stud(-11,-4,4,true)
    }
    stud(2,-10,2.8)
  })
  // 肩甲绕原握点向后展开，靠近刀柄的边缘压在护臂下面。
  shift(ax,ay,Math.atan2(fist[1]-ay,fist[0]-ax)*.13,()=>{
    g.scale(.78+(level-2)*.09,.8+(level-2)*.08)
    if(level>2)path('M0 -8 Q-16 -16 -29 -11 L-21 -5 L-26 -2 L-15 7 L0 10Z',metal(rim,-13,-18,-16,7))
    path('M-20 11 Q-17 -13 -1 -12 Q13 -11 12 8 Q-8 4 -20 11Z',metal(plate,-15,-10,12,4))
    path('M-18 7 Q-3 1 11 5 M-13 -4 Q-4 -14 6 -7',null,rim[3],2)
    g.drawImage(shoulder,107,110,45,44,-21,-14,37,35)
    if(level===4)path('M-21 3 Q-12 -21 7 -10 L3 -14 Q-14 -23 -21 -5Z',metal(rim,-20,-18,8,-4),ink,1.5)
  })
  // 降阶或换装不改变枪首。把当帧的整条枪杆和手掌复绘在铠甲前面。
  const angle=Math.atan2(blade[1]-fist[1],blade[0]-fist[0])
  const length=Math.hypot(blade[1]-fist[1],blade[0]-fist[0])
  shift(...fist,angle,()=>{
    g.save()
    g.clip(new Path2D(`M-8 -7 Q0 -13 10 -6 L${length-28} -5 L${length-28} 5 L10 6 Q0 13 -8 7Z`))
    g.resetTransform();g.drawImage(base,0,0,512,416)
    g.restore()
    if(level>2)path('M14 -2.4 L23 -2.6 L25 0 L23 2.6 L14 2.4Z',metal(gold,16,-3,16,3),ink,1)
    g.translate(length,0)
    path('M-3 0 L-23 -7 L-33 0 L-23 7Z',metal(level===2?bronze:gold,-19,-7,-19,7),ink,1.7)
    path('M-3 0 L-21 -4 L-30 0 L-21 3Z','#f6ecde',iron[2],.95)
    if(level===4){
      for(const d of [-1,1])path(`M-32 0 L-39 ${d*13} L-26 ${d*8} L-20 ${d*5} L-27 0Z`,metal(gold,-34,-5,-24,6),ink,1.4)
      stud(-30,0,4,true)
    }
  })
  if(level>=3)shift(...helm,0,()=>{
    path('M-10 3 Q0 -5 10 3 L7 7 Q0 3 -7 7Z',metal(rim,-7,-2,7,5),ink,1.4)
    stud(0,2,3.9,true)
  })
  const result=createCanvas(256,208).getContext('2d')
  result.imageSmoothingQuality='high'
  // 重装马匹略宽，围绕同一脚底放大整个骑姿，武器尖端用同一个变换。
  const zoom=1+(level-1)*.044
  result.drawImage(hi,116*(1-zoom),188*(1-zoom),256*zoom,208*zoom)
  const image=result.getImageData(0,0,256,208)
  const mark=tip([...cel.slice(0,7),...blade],scale*zoom)
  let covered=false
  for(let y=-3;y<=3;y++)for(let x=-3;x<=3;x++)
    if(image.data[4*((188+mark[1]+y)*256+116+mark[0]+x)+3]>70)covered=true
  if(!covered)throw Error('华雄兵器定位悬空 '+level+' 阶姿势 '+i)
  return {frame:image,mark:[...mark,0,0,0,0]}
}

module.exports=async function huaRanks(tier){
  const {dir,spec}=read('hua_battle',true)
  const {cels,sheets}=spec
  if(points.length!==cels.length || sheets.length!==1)throw Error('华雄披挂与整身原画数量不符')
  const sheet=await loadImage(pathName.join(dir,sheets[0].file))
  const shoulder=await loadImage(pathName.join(__dirname,'../../资源/四将部件/hua/肩甲.png'))
  return cels.map((cel,i)=>outfit(sheet,cel,i,sheets[0].scale,tier,shoulder))
}
