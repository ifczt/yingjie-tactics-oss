// 高清战场动画。直接装配项目已有的原画部件，不替换人物造型。
// 正面朝右。每个部件围绕原画格内的指定关节转动，镜像在战场统一完成。
const { sin, cos, PI, hypot, atan2, max, min } = Math
const deg = (x) => (x * PI) / 180
const sat = (x) => max(0, min(1, x))
const ease = (x) => ((x = sat(x)), x * x * (3 - 2 * x))
const pulse = (t, a, b, c) => ease((t - a) / (b - a)) * ease((c - t) / (c - b))
const mix = (a, b, k) => a + (b - a) * k
const turn = ([x, y], [a, b], r) => [
  a + (x - a) * cos(r) - (y - b) * sin(r),
  b + (x - a) * sin(r) + (y - b) * cos(r),
]
const at = ([x, y], len, a) => [x + len * cos(a), y + len * sin(a)]
const rigFrames = {}
// 头部原画中的视线倾角。按眼角和耳根校平，不用帽尖、长须或飘带作基准。
const gaze = {
  xu_chu:.103, pang_tong:.086, sima_shi:.074, xun_you:.08, gu_yong:.077,
  huo_jun:.064, cao_zhang:.055, zhou_cang:.049, wang_fu:.073, fei_yi:.066,
  zhang_he:-.048, xiahou_dun:-.058, zhao_yun:-.032, chen_ying:-.057, wei_xu:-.044,
}
const profiles = typeof module !== 'undefined' ? require('./generals.js') : generals
async function load(pending, only) {
  const { loadImage } = require('@napi-rs/canvas')
  const { body, folder } = require('./split.cjs')
  const path = require('node:path')
  for (const [id, keys] of Object.entries(body)) {
    if (only && !only.has(id)) continue
    const d = (rigFrames[id] = {})
    for (const key of Object.keys(keys)) {
      const file = path.join(folder, id, key + '.png')
      d[key] = await loadImage(pending?.get(file) ?? file)
    }
  }
}
function draw(c, id, act, t, hidden, attachment, inspect, watchHand) {
  const profile = profiles[id], rig = profile?.rig
  const G = id === 'guan',
    Z = id === 'zhang',
    H = id === 'hua',
    bow = rig === 'bow',
    relief = rig === 'tablet',
    T = id === 'zhang_liao' || bow || relief || rig === 'shield',
    J = id === 'zhang_he' || rig === 'lancer',
    C = id === 'cao_cao',
    B = id === 'lu_bu',
    L = id === 'liu' || T
  const mounted = J || C || B
  const data = rigFrames[id],
    stride = act === 'walk',
    hurt = act === 'hurt' || act === 'fall'
  const skill = act === 'art' || act === 'rally',
    ward = L && !T && act === 'art',
    attack = skill || act === 'attack'
  const contact = skill && profile ? profile.release : skill ? (G ? 0.56 : Z ? 0.48 : H ? 0.49 : ward ? 0.66 : 0.75) : 0.27
  const life = skill && profile ? profile.life : skill ? (G ? 1.42 : Z ? 1.18 : H ? 1.4 : ward ? 1.48 : 1.57) : 0.9
  const s = t * life
  const ground = profile ? 248 : H ? 250 : Z ? 234 : 237
  const w = 2 * PI * t
  const power = skill ? 1 : attack ? 0.7 : 0
  const returnCut = B && skill ? pulse(s,.91,1.08,1.49) : 0
  const load = pulse(s, 0, contact * 0.65, contact) * power + (B && skill ? .54*pulse(s,.70,.94,1.08) : 0)
  const drive = pulse(s, contact * (profile && skill ? 0.76 : 0.64), contact, contact + (skill && C ? .52 : .33)) * power + .87*returnCut
  const brake = pulse(s, contact, contact + 0.17, life) * power
  const settle = profile && skill ? pulse(s, contact+.04, contact+.21, contact+.5) - .48*pulse(s, contact+.22, contact+.42, contact+.68) : 0
  const rest = act === 'idle'
  const x0 = 128,
    y0 = ground
  // 所有骨骼均以同一比例尺对齐，脚底与原版 224 像素高武将图一致。
  c.translate(-x0, -y0)
  function part(key, pivot, target = pivot, a = 0, sx = 1, sy = sx) {
    if (!data || hidden?.has(key)) return
    if (!data[key]) throw Error(id+' 缺少 '+key)
    c.save()
    c.translate(...target)
    c.rotate(a)
    c.scale(sx, sy)
    if (inspect?.layer) inspect.layer(c,key,data[key],pivot)
    const record = watchHand && ['拳','执握','扣弦','托掌','剑指'].includes(key) && watchHand(c,key)
    c.drawImage(data[key], -pivot[0], -pivot[1])
    if (record) record()
    if (attachment && (key === '剑锋' || key === '刀锋' || key === '蛇矛')) {
      attachment(target[0] - x0, target[1] - y0, a)
    }
    c.restore()
  }
  function stroke(a, b, width, col) {
    if (hidden?.has('连接线')) return
    c.beginPath()
    c.moveTo(...a)
    c.lineTo(...b)
    c.strokeStyle = col
    c.lineWidth = width
    c.stroke()
  }
  function sample(points) {
    for (let i = 1; i < points.length; i++) {
      const a = points[i - 1],
        b = points[i]
      if (s > b[0]) continue
      const k = sat((s - a[0]) / (b[0] - a[0]))
      // 单调三次插值。过渡点保留速度，回枪和转腕的极值处才刹住，避免逐键停顿。
      if (profile && skill) {
        const slope = (n,j) => {
          if (n===0 || n===points.length-1) return 0
          const l=points[n-1], m=points[n], r=points[n+1]
          const d0=(m[j]-l[j])/(m[0]-l[0]), d1=(r[j]-m[j])/(r[0]-m[0])
          return d0*d1<=0 ? 0 : 2*d0*d1/(d0+d1)
        }
        return a.slice(1).map((x,j) => mix(x,b[j+1],ease(k)) + k*(1-k)*(b[0]-a[0])*((1-k)*slope(i-1,j+1)-k*slope(i,j+1)))
      }
      const v = a[0] <= contact && b[0] >= contact ? mix(k, ease(k), 0.41) : ease(k)
      return a.slice(1).map((x, j) => mix(x, b[j + 1], v))
    }
    return points.at(-1).slice(1)
  }
  // 非攻击状态只使用关节曲线。受击先被推开，肩、头、武器依次跟上。
  const fall = act === 'fall'
  const breath = rest ? sin(w) : 0
  const recoil = hurt ? pulse(t, 0, H ? .24 : Z ? .18 : .22, .68) : 0
  const catchStep = hurt ? pulse(t,.22,.58,.97) : 0
  const sag = fall ? ease((t-.20)/.80) : 0
  const collapse = fall ? ease((t-.1)/.69) + .095*pulse(t,.68,.8,1) : 0
  const swing = stride ? sin(w) : 0
  const bounce = stride ? sin(2*w-.54) : 0
  const follow = stride ? sin(w-.6) : 0
  const pace = G ? 1 : H ? .94 : Z ? 1.14 : .91
  const carry = attack ? 0 : (rest ? .012*sin(w-.8) : .024*follow) - recoil*.125 + catchStep*.085 + sag*.37
  const rein = profile?.whiteHorse ? .17 : B ? .205 : C ? .155 : J ? .103 : H ? 0.24 : G ? 0.19 : 0.093
  const bodyAngle = -rein*load + drive*.062 + brake*.048 + .013*swing - recoil*.052 + .097*collapse
  const rideY = 3.2*settle + (H ? -2 : 0) - 1.25*breath - 2.4*bounce + 3*catchStep + (H?32:26)*collapse
  const ride = (p) => {
    const [x, y] = turn(p, [87, ground], bodyAngle)
    return [x - 11*load + 6*drive - 7*recoil - 13*collapse + 1.5*swing, y + rideY + 3*drive]
  }
  const seated=ride([117,139])
  const hip = L ? [130 - 5*load + 6*drive - 6*recoil - 9*sag + swing*2,160 + 6*load - 4*drive - breath*1.45 - bounce*2.85 + 7*catchStep + 22*collapse]
    : [seated[0] + follow*1.8, seated[1] - .94*breath - 1.75*bounce + 5*sag]
  const lean = carry + (C ? -.085 : .064)*settle + (L
    ? ward ? -.065*load + .11*drive : -.14*drive + .07*brake
    : -.13*load + (G ? .137 : Z ? .155 : .135)*drive + .06*brake + bodyAngle*.37)
  const torso = ([x, y]) => turn([x + hip[0] - (L ? 130 : 117), y + hip[1] - (L ? 160 : 139)], hip, lean)
  // 支撑期蹄沿地面向后推，回摆期抬膝。将同一条腿分为两个有交叠的裁片，在膝盖处拼接。
  function gait(phase,step,lift) {
    const f=(t+phase)%1, u=sat((f-.56)/.44)
    return stride ? [step*(f<.56 ? 1-2*f/.56 : 2*ease(u)-1),lift*sin(PI*u)**2] : [0,0]
  }
  let bridle=0
  if (!L) {
    function leg(front,near){
      const key=(near?'左':'右')+(front?'前腿':'后腿')
      if(hidden?.has(key))return
      const x=B ? (front ? (near?150:179) : (near?82:114)) : mounted ? (front ? (near?138:166) : (near?61:93)) : front ? (near?(Z?149:154):(H?181:173)) : (near?(H?68:Z?86:80):(H?101:Z?111:104))
      const top=front?179:185
      const foot=ground-(near?0:2), knee=top+(foot-top)*.51
      const seat=ride([x,top])
      const phase=(near?0:.5)+(front?.24:0)
      const [advance,lift]=gait(phase,pace*(front?16:14),front?14:11)
      const brace = pulse(t,near?.11:.23,near?.32:.46,near?.60:.79)
      const liftRest=rest && front && !near ? 3*pulse(t,.31,.47,.68):0

      const off=front?-.59*load-.24*drive+.12*brake:-.1*load+.15*drive
      const angle=bodyAngle + off*(near?1:.72) + (hurt?.11*brace:0)
      const base=turn(ride([x,foot]),seat,angle-bodyAngle)
      const ankle=[(attack?base[0]:x)+advance + (near?-3:5)*recoil + (front?-28:9)*collapse,
        (attack?base[1]:foot) - lift - liftRest - (hurt?4*brace:0) - (front?3:1)*sag]
      const joint=[(seat[0]+ankle[0])/2+(front?1:-1)*(lift*.77+liftRest+collapse*16+load*6), (seat[1]+ankle[1])/2-lift*.19]
      function limb(a,b,y,end,upper){
        const dx=b[0]-a[0],dy=b[1]-a[1]
        c.save()
        c.translate(...a)
        c.rotate(-atan2(dx,dy))
        c.scale(1,max(.58,hypot(dx,dy)/(end-y)))
        c.translate(-x,-y)
        c.beginPath()
        c.rect(0,upper?0:knee-4,256,upper?knee+4:256-knee+4)
        c.clip()
        if (data) c.drawImage(data[key],0,0)
        c.restore()
      }
      // 屈膝时关节外缘由相同的毛色衔接，蹄与腿的轮廓始终来自贴图。
      if (collapse>.13 || lift>2) {
        const coat=profile?.whiteHorse ? (near?'#dfecf3':'#657c96') : B ? (near?'#b91a0e':'#6b110a') : mounted ? (near?'#ac7651':'#583026') : Z?(near?'#302d34':'#1d191f'):(near?'#935533':'#4a2817')
        backing(joint,near?7:6,7,coat)
      }
      limb(seat,joint,top,knee,true)
      limb(joint,ankle,knee,foot,false)
    }
    leg(false,false); leg(true,false)
    leg(false,true); leg(true,true)
    part('马身', [120,146],ride([120,146]),bodyAngle)
    const toss=rest?.027*sin(w-.65):stride?.064*sin(2*w-.96):-.129*recoil+.074*catchStep+.30*collapse
    if (mounted && !rig) backing(ride([152,138]), 26, 26, '#40211d')
    bridle=-.1*load+.08*drive+.03*sin(3*w)*brake+toss
  } else {
    for (const front of [false,true]){
      const [dx,lift]=gait(front?.5:0,15,10)
      const x=T ? (front ? 155 : 85) : front?165:110
      const tilt=(front?-.08*drive:-.09*load+.13*drive) - dx*.009 + (front?.39:-.19)*collapse
      const toe=[x+dx+(T && skill ? (front?24*drive:-16*load) : (front?12*drive:-7*load))-(front?3:9)*recoil-(front?11:5)*sag,(T?248:234)-lift-(T && skill && front ? 11*pulse(s,.24,.395,.56) : 0)]
      part(front?'前足':'后足',[x,T?248:234],toe,tilt,1,1-.32*collapse)
    }
  }
  const shoulder = torso(relief ? [104, 127] : T ? [97, 123] : L ? [105, 127] : [95, 99])
  const neck = B ? [118,86] : T ? [129, 102] : C ? [116, 77] : J ? [118, 81] : L ? [134, 113] : H ? [128, 75] : [121, 83]
  const cloak = L ? [98, 142] : [93, 99]
  const flow = .19*settle + (rest?.046*sin(w-1.14):stride?.069*sin(2*w-.7)+.082:0) + .18*recoil - .17*sag + 0.09 * sin(w * 2) * power + 0.14 * drive + 0.06 * load - 0.08 * brake
  if (!L) {
    // 骑手腰背与披风内衬。马鞍露出的上半截留在衣摆下。
    if (B) {
      // 补齐红披风内侧被原画马尾遮住的折返。
      part('披风',cloak,torso([96,112]),lean*.5+flow-.17,.91,1.09)
    }
    if (!rig) backing(torso([105,125]),29,37,B?'#6e1513':G?'#264620':Z?'#672008':'#422536')
  }
  if(!T) part('披风', cloak, torso(cloak), lean * 0.5 + flow, 1 + 0.13 * drive, 1)
  if(bow) part('箭囊', [80, 132], torso([78, 132]), lean - .41 + flow * .28)
  // 转体时留出被头盔和肩甲挡住的内衬，避免抬手时透出地面。
  function backing(pos, width, height, fill) {
    c.beginPath()
    c.ellipse(...pos, width, height, lean, 0, 2 * PI)
    c.fillStyle = fill
    c.fill()
  }
  // 颈根随胸椎平移，视线抵消躯干前倾和马背颠簸。只在受创时明显低头。
  const nod = -.024*settle + (rest?.012*sin(w+.5):stride?.019*sin(2*w-1.2):0) - .091*recoil + .23*sag + (L ? -.06*drive+.04*load : -.02*load-.048*drive+.01*brake)
  const [offsetX,offsetY,ratio] = profile?.index!=null ? [rig==='lancer'?-3:relief?2:-2,rig==='lancer'?7:relief?5:2,1] :
    ({liu:[-11,8,.96], guan:[-7,1,1.02],zhang:[-6,2,1],hua:[-10,5,1.04],
      lu_bu:[-7,0,1],zhang_liao:[-13,2,.93],zhang_he:[-6,4,.99],cao_cao:[-5,1,.98],
      li_su:[-12,4,.89],tao_qian:[-11,4,.9],wei_xu:[-12,4,.92],song_xian:[-12,4,.92],
      gongsun_zan:[-7,3,.94],hou_cheng:[-7,3,.94]})[id]
  const head = torso([neck[0]+offsetX,neck[1]+offsetY])
  const angle = lean*.28+nod+(gaze[id] || 0)
  const cry=skill && !ward && s>=(profile?.wind ?? contact*.62) && s<(profile?.recover ?? contact+.37)
  const shout=cry || (act==='attack' && s>=.18 && s<.39)
  // 远肩、远袖从胸甲后面伸出，近臂在胸甲前，近手最后扣住武器。
  // 披风和箭囊留在背后。头脸跟躯干一起遮住远肩，避免袖根盖住胡须。
  function body() {
    // 领座跟随胸甲，内衬向上进入下颌。靠两端的实际骨点衔接，不用圆片堵洞。
    const seat=torso(L ? [relief?127:119,119] : [114,99])
    const jaw=turn([head[0]-4,head[1]-8],head,angle)
    const width=relief?14:L?16:13
    c.save()
    c.translate(...seat)
    c.rotate(atan2(jaw[0]-seat[0],seat[1]-jaw[1]))
    const rise=dist(jaw,seat)
    c.beginPath()
    c.moveTo(-width-3,5)
    c.lineTo(-width+1,-rise)
    c.lineTo(width-2,-rise)
    c.lineTo(width+3,4)
    c.closePath()
    c.fillStyle=relief?'#46261c':G?'#14342b':H?'#482614':'#29202b'
    c.fill()
    c.lineWidth=2.4;c.strokeStyle='#21141a';c.stroke()
    c.restore()
    if (inspect?.neck) inspect.neck(seat,jaw,width)
    if (!rig) backing(torso(L ? [122, 145] : [118, 117]), L ? 29 : 24, 23, T ? '#71547a' : L ? '#24426b' : '#603b19')
    part('躯干', T ? [111,160] : L ? [130, 160] : [117, 139], hip, lean)
    if (rig==='lancer' || id==='zhang_he') {
      // 护颈上缘藏在下颌后，下缘压住胸甲。长须与短须共享相同的颈根。
      part('上臂',[128,128],torso([113,91]),lean-1.28,.97,1.19)
    }
    if (id === 'zhang_liao') {
      backing(torso([116,106]),20,17,'#33203f')
      part('裙甲',[111,163],torso([120,161]),lean*.6,.96,1)
      part('胸甲',[121,133],torso([115,131]),lean,1.26,1.12)
    }
    if (G || Z || id === 'zhang_liao' || id === 'zhang_he') part('飘带', [97, 62], torso([97, 62]), lean * 0.24 + flow * 1.35)
    // 刘备静心治疗时闭目，鼓舞时开口。
    const blink = rest ? pulse(t, .63, .694, .758) : ward ? ease((s-.23)/.1) * ease((1.12-s)/.1) : 0
    const shut = id === 'liu' ? max(blink, ease((recoil-.55)/.2), ease((sag-.2)/.15)) : 0
    // 头盔、发带和眼睑共用颈部旋转。
    if(B) {
      const crown = turn([head[0]+2,head[1]-48],head,angle)
      part('雉翎', [120,38], crown, angle + flow*.6 + .045*sin(2*w-.8))
    }
    part(shout?'喊杀':'头脸',neck,head,angle,ratio)
    if (shut>0 && !hidden?.has('头脸')) {
      c.save()
      c.globalAlpha*=shut
      part('闭目',neck,head,angle,ratio)
      c.restore()
    }
  }
  // 前后臂各有肩、肘、腕。以腕口为前臂终点，手心另用握点约束。
  const pivot = [128,128]
  const delta = (p,q) => [q[0]-p[0],q[1]-p[1]]
  const dist = (p,q) => hypot(...delta(p,q))
  const between = (p,q,k) => [mix(p[0],q[0],k),mix(p[1],q[1],k)]
  const bearing = (p,q) => atan2(q[1]-p[1],q[0]-p[0])
  const hands = []
  function arms(root,grip,far,pose='拳',angle=0) {
    const d=dist(root,grip)
    const length = L ? (far ? 28 : 30) : 25
    // 将手腕折回肩膀时保持上臂和前臂的投影长度。
    const bend=Math.sqrt(max(0,length*length-d*d*.23))
    const pole = bearing(root,grip)+PI/2
    // 完全屈臂时，按持械方式选肘尖的自然弯曲方向。沿圆弧过渡，
    // 避免两个相反向量相加时经过零点，下一帧肘尖跳到肩的另一侧。
    const neutral=deg(bow ? 0 : L ? 270 : G || H ? 48 : 136)
    const turnBy=atan2(sin(pole-neutral),cos(pole-neutral))
    const direction=far ? pole : neutral+turnBy*ease((d-7)/26)
    const elbow=at(between(root,grip,.47),bend*(far?.84:1),direction)
    if(pose==='扣弦') {
      // 弓手放箭后继续向后拉肘，手指始终朝向弓弦。
      const [dx,dy]=delta(root,grip)
      const open=max(ease((dx-3)/34),ease((d-37)/18))
      const retract=at(grip,-max(21,min(30,dx+40)-7*ease((dy-12)/16)),min(.82,dy/45)-.61)
      elbow[0]=mix(retract[0],elbow[0],open)
      elbow[1]=mix(retract[1],elbow[1],open)
    }
    if(!far && d<33) {
      for(const end of [root,grip]) {
        if(dist(end,elbow)>=21)continue
        const p=at(end,21,bearing(end,elbow))
        elbow[0]=p[0];elbow[1]=p[1]
      }
    }
    const upper=bearing(root,elbow)
    const size=L ? 1.09 : .96
    // 从拳背逆推腕口，护腕两端分别套住肘和掌根。
    const axis=bearing(elbow,grip)
    const rot=pose==='扣弦' ? angle : far ? axis*.47+angle*.18 : axis+.22*sin(angle-axis)
    const joint=at(grip,-(pose==='拳'?11:10)*size,rot)
    const fore=bearing(elbow,joint)
    const wrist=between(elbow,joint,.5)
    const sleeve=between(root,elbow,.49)
    const shoulderSize = far ? .62 : L ? 1.15 : .96
    part('上臂',pivot,sleeve,upper,(dist(root,elbow)+11)/34,size)
    part('肩甲',pivot,root,.55*sin(upper-1.2),shoulderSize)
    // 远臂从背侧的肩窝伸出。屈肘后，前臂、盾把与控缰手可以横到胸前。
    if (far && !bow) body()
    part('护臂',pivot,wrist,fore,max(.48,(dist(elbow,joint)+7)/35),size)
    if (far && bow) body()
    const hand=() => part(pose,pivot,grip,rot,size)
    hands.push({root,elbow,joint,grip,far,heel:at(grip,-(pose==='拳'?15:12)*size,rot)})
    return hand
  }
  function arm(grip,phi,pose) {
    return arms(shoulder,grip,false,pose,phi)
  }
  // 控缰臂始终在马首远侧。握点、衔铁和马首共用一个局部坐标系，
  // 不再为了避让近侧枪杆将手压到马脸上。马首遮住远手后再画近臂。
  function reins() {
    const root=torso([132,111])
    const mount=p=>turn(ride(p),ride([156,144]),bridle)
    const fist=mount([rig?162:167, (rig?125:H?113:129)+2*breath-5*load+2*follow])
    const bit=mount(rig?[195,138]:B?[219,161]:C?[207,151]:mounted?[204,152]:G?[210,139]:Z?[193,136]:[212,122])
    function line(y,width,color) {
      c.beginPath()
      c.moveTo(fist[0]-9,fist[1]+y-2)
      c.quadraticCurveTo((bit[0]+fist[0])*.5,bit[1]+14+y-10*load,bit[0],bit[1])
      c.lineWidth=width;c.strokeStyle=color;c.stroke()
    }
    for(const y of [4,0]){line(y,4,'#351618');line(y,1.5,y?'#a9441d':'#edab54')}
    backing(bit,4.6,4.6,'#422326');backing(bit,3,3,'#ffd576')
    arms(root,fist,true,'执握')()
    part('马首',C ? [165,143] : [156,144],ride([156,144]),bodyAngle+bridle)
  }
  function guard(center,rotation,blade,phi) {
    // 握住盾后靠内侧的纵把，外缘只遮住最前端的指节。
    const local = (x,y) => turn([center[0]+x,center[1]+y],center,rotation)
    const gx = T?-34:-31
    if (id==='liu' && act==='attack') center[1]+=35*pulse(s,.1,.32,.66)
    // 把手靠胸甲外缘，前臂从盾后探出。
    const rim = torso([T?178:177,153])
    center[0]+=max(0,rim[0]-local(gx,-3)[0])
    const near = local(gx,-3)
    const cross = ease((52-Math.abs(blade[0]-near[0]))/23)
    center[1]+=max(0,blade[1]+34-near[1])*cross
    // 收剑横扫时把盾压低、收向胁下。沿剑刃法线让开剑锋与护手。
    if (T && attack) {
      const [dx,dy]=delta(blade,local(gx,-3))
      const along=dx*cos(phi)+dy*sin(phi)
      const across=dy*cos(phi)-dx*sin(phi)
      const tuck=ease((along+35)/24)*ease((cos(phi)-.08)/.46)
      const space=max(0,30-across)*tuck
      center[0]-=space*sin(phi)
      center[1]=min(184,center[1]+space*cos(phi))
    }
    const grip=local(gx,-3)
    const hold=arms(torso([143,124]),grip,true,'执握',rotation)
    part('盾牌', T?[171,155]:[177,151],center,rotation)
    const top=local(T?-33:-30,-22), bottom=local(T?-33:-30,18)
    for (const [a,h] of [[top,-22],[bottom,18]]) {
      stroke(a,local(-15,h),8,'#351813')
      stroke(a,local(-15,h),4,'#d99c40')
    }
    stroke(top,bottom,8,'#381e17');stroke(top,bottom,4,'#d28b3f')
    for(const p of [top,bottom]){backing(p,5,5,'#572510');backing(p,3,3,'#ffd473')}
    hold()
  }
  // 袖根在左上角的肩褶，袖口中心在右侧金边内。两端都要随肩、腕走，
  // 否则垂袖下摆会像从腰带生出，抬扇时手背也会穿过金边。
  function robe(root,grip,far,pose,rot) {
    const size=far ? .91 : .86
    const cuff=at(grip,-(far?11:8)*size,rot)
    const a=bearing(root,cuff)
    const length=dist(root,cuff)
    const sy=far ? .77 : .83
    // 沿袖根到腕口的真实斜线变换，垂褶在手臂下面。
    const scale=Math.sqrt(max(1,length**2-(9*sy)**2))/55
    const tilt=a-atan2(9*sy,55*scale)
    part('垂袖',[78,119],root,tilt,scale,sy)
    const elbow=at(between(root,cuff,.47),10,a+PI/2)
    const rim=at(at(root,55*scale,tilt),9*sy,tilt+PI/2)
    const heel=at(grip,-(far?15:11)*size,rot)
    hands.push({root,elbow,joint:rim,grip,far,heel})
    return ()=>part(pose,pivot,grip,rot,size)
  }
  function invoke(point,phi) {
    // 远臂持器，从衣领另一侧伸出。近臂从露出的肩膀向胸前托掌或并指。
    const front=torso([146,123])
    const gesture=skill ? pulse(s,contact*.12,contact*.9,contact+.47) : .52*drive
    const ally=profile.ally || id==='tao_qian'
    const fan=profile.tablet===0 || profile.tablet===4
    const hand=[max(front[0]+41,point[0]+33-15*ease((point[0]-158)/36)),point[1]-9+3*drive+16*sag]
    phi+=1.69*sag+.24*recoil
    const tilt=max(-.58,min(.57,bearing(front,hand)*.65))
    const grip=robe(front,hand,true,'拳',tilt)
    const size=fan ? 1.29 : 1.07
    part('玉笏',pivot,hand,phi,size)
    grip()
    body()
    const palm=torso([140+10*gesture+3*follow,151-17*gesture+2*breath+6*sag])
    palm[0]=min(hand[0]-40,palm[0])
    const angle=(ally ? -.19 : .18)-.19*gesture+.06*swing
    robe(shoulder,palm,false,ally?'托掌':'剑指',angle)()
    return at(hand,([53,54,49,51,54][profile.tablet] ?? 57)*size,phi)
  }
  let tip
  if (profile) {
    // 名将使用各自的原画握点与刃尖，刃光轨迹跟随实际兵器。
    const st = profile.ready
    const ordinary = relief ? [[.14,156,158,-67],[.27,191,132,-17],[.41,187,149,5],[.62,160,154,-42]] : bow ? [[.13,210,114,0],[.27,224,117,-2],[.36,217,109,-4],[.58,189,141,19]] : T
      ? [[.11,67,105,-115],[.2,124,100,-43],[.27,170,137,-3],[.42,150,140,20],[.62,82,133,-95]]
      : [[.12,84,108,-21],[.20,117,114,-13],[.27,160,116,-5],[.39,145,116,1],[.6,103,115,-14]]
    const [x,y,ang] = attack ? sample([[0,...st],...(skill ? profile.art : ordinary),[life,...st]])
      : [...torso([st[0]+4*follow-9*recoil,st[1]+3*bounce+14*sag]),st[2]+swing*6+breath*2-27*recoil+(T?-48:24)*sag]
    const hand=[x,bow ? y-25*collapse : relief ? y-16*collapse : y], phi=deg(ang)
    const pivot=B ? [171,94] : T ? [162,129] : C ? [193,102] : [186,115]
    const point=B ? [241,47] : T ? [247,116] : C ? [251,99] : profile.axe ? [240,82] : profile.glaive ? [247,107] : [250,109]
    const rotation=phi-(profile.axe ? atan2(-6,64) : atan2(point[1]-pivot[1],point[0]-pivot[0]))
    const base=at(hand,B ? 67 : T ? 15 : C ? 84 : 73, phi)
    if (bow) {
      const tension=attack?pulse(s,0,contact,contact+.038):0
      // 松弦后弓弦弹回，扣弦手继续后移，回到箭囊前再搭箭。
      // 箭杆从虎口上方经过，拉弓时箭身长度保持不变。
      const nock=(p,a,f)=>at(at(p,-41-66*f,a),-10,a+PI/2)
      const pull=nock(hand,phi,tension)
      const end=at(pull,142,phi)
      const aim = arms(torso([143,128]),hand,true,'执握',phi)
      part('弓臂',[153,128],hand,phi)
      aim()
      for (const sign of [-1,1]) stroke(at(at(hand,-27,phi),sign*59,phi+PI/2),pull,1.8,'#ebd4ae')
      const reload=life-.24
      if (s<contact || !attack || s>=reload) {
        stroke(pull,end,4.5,'#30212c')
        stroke(pull,end,1.7,'#ffe294')
        for(const sign of [-1,1]) {
          stroke(end,at(end,-12,phi+sign*.37),4,'#dbedfc')
          stroke(at(pull,8,phi),at(pull,21,phi+sign*.26),3,'#fcce68')
        }
      }
      let wrist=pull
      if(attack && s>=contact) {
        const [,rx,ry,a]=(skill ? profile.art : ordinary).find(([time])=>time===contact)
        const release=nock([rx,ry],deg(a),1)
        const dt=reload-contact
        wrist=sample([[contact,...release],[contact+.19*dt,83,119],
          [contact+.49*dt,98,151],[contact+.72*dt,117,163],[reload,...pull]])
      }
      // 弓弦扣在食指和拇指间，腕心退到弦后。箭尾和弦只共用扣点。
      arm(at(wrist,-7,phi),phi,'扣弦')()
      tip=attack && s>=contact && s<reload ? at(nock(hand,phi,1),142,phi) : end
    } else if (relief) {
      tip=invoke(hand,phi)
    } else {
    if(T) {
      const center=torso([202+7*load-4*drive-10*recoil,157-14*load+18*drive])
      guard(center,lean*.58-.28*load+.2*drive+.2*sag,hand,phi)
    } else reins()
    const grasp=arm(hand,phi)
    const haft=at(hand,T?-17:-54,phi)
    stroke(haft,base,12,'#1d1010')
    stroke(haft,base,7,C?'#70252a':'#783f2c')
    stroke(haft,base,2,'#e39f53')
    for (const k of T ? [-15,12] : [-51,-43,50,58]) {
      const p=at(hand,k,phi)
      stroke(at(p,-5,phi+PI/2),at(p,5,phi+PI/2),4.5,'#f3bf63')
    }
    part(B?'画戟':T?'剑锋':'枪头', pivot,base,rotation)
    grasp()
    const edge=turn(point,pivot,rotation)
    tip=[base[0]+edge[0]-pivot[0],base[1]+edge[1]-pivot[1]]
    }
  } else if (L) {
    const st = [102, 155, -114]
    const sequence = ward
      ? [
          [0.19, 79, 157, -132],
          [0.37, 68, 133, -116],
          [0.55, 69, 109, -102],
          [contact, 65, 124, -138],
          [0.88, 59, 141, -148],
          [1.22, 78, 155, -135],
        ]
      : skill
        ? [
            [0.22, 84, 160, -134],
            [0.43, 64, 128, -122],
            [0.66, 81, 106, -106],
            [contact, 88, 90, -83],
            [0.9, 86, 92, -72],
            [1.2, 74, 121, -111],
            [1.43, 90, 143, -123],
          ]
        : [
            [0.13, 66, 103, -120],
            [0.2, 103, 93, -70],
            [contact, 166, 148, -4],
            [0.39, 157, 153, 16],
            [0.61, 78, 126, -108],
          ]
    const [x, y, ang] = attack ? sample([[0, ...st], ...sequence, [life, ...st]]) :
      [...torso([st[0]-follow*9 - recoil*7,st[1]+swing*3+17*sag]),st[2]+swing*7+breath*2-23*recoil-51*sag]
    const hand = [x, y],
      phi = deg(ang)
    const shield = torso([177 + 11 * drive+6*follow-10*recoil, 151-14*recoil-6*sag - 6 * load - (ward ? 18 : 3) * drive])
    shield[0]+=15
    guard(shield,lean+.34*sag-.2*load-(ward?.45:.12)*drive,hand,phi)
    const grasp=arm(hand,phi)
    part('剑锋', [102, 154], hand, phi - deg(-115))
    grasp()
    tip = at(hand, hypot(38,88), phi - deg(-115) + atan2(-88,-38))
  } else {
    const st = G ? [131, 125, -54] : Z ? [112, 127, -35] : [115, 111, -128]
    const sequence = skill
      ? G
        ? [
            [0.14, 83, 86, -65],
            [0.3, 64, 48, -132],
            [0.365, 78, 35, -155],
            [0.445, 108, 43, -78],
            [0.5, 138, 77, -28],
            [contact, 161, 118, 5],
            [0.69, 153, 139, 24],
            [0.88, 134, 147, 11],
            [1.11, 110, 128, -18],
            [1.3, 122, 123, -41],
          ]
        : Z
          ? [
              [0.15, 91, 85, -38],
              [0.32, 76, 106, 1],
              [0.4, 86, 106, -5],
              [contact, 168, 111, -4],
              [0.555, 163, 111, -1],
              [0.68, 145, 121, 7],
              [0.85, 94, 117, -18],
              [0.99, 105, 124, -26],
            ]
          : [
              [0.18, 89, 104, -132],
              [0.32, 65, 51, -148],
              [0.405, 94, 55, -98],
              [contact, 155, 113, 5],
              [0.65, 149, 139, 25],
              [0.87, 127, 125, 8],
              [1.15, 92, 90, -96],
            ]
      : Z
        ? [
            [0.15, 85, 106, -8],
            [contact, 155, 114, -5],
            [0.38, 148, 119, 2],
            [0.61, 95, 111, -16],
          ]
        : [
            [0.135, 96, 78, -118],
            [0.2, 126, 85, -58],
            [contact, 150, 113, 1],
            [0.4, 140, 130, 14],
            [0.6, 120, 112, -66],
          ]
    const [x, y, angle] = attack ? sample([[0, ...st], ...sequence, [life, ...st]]) :
      [...torso([st[0]+3*follow - 5*recoil,st[1]+bounce*3+15*sag]),st[2]+pace*(swing*4+1.6*breath)+ (H?11:-15)*recoil + (H?-45:G?70:44)*sag]
    const hand = [x, y],
      phi = deg(angle)
    const seat = G ? [160, 94] : Z ? [151, 93] : [86, 57]
    const shaft = G ? 46 : Z ? 58 : 63
    const base = at(hand, shaft, phi)
    reins()
    const grasp=arm(hand,phi)
    const tail = H ? 41 : G ? 48 : 64
    const haft = at(hand, -tail, phi)
    stroke(haft, base, 13, '#180d09')
    stroke(haft, base, 8, H ? '#a14818' : '#64371f')
    stroke([haft[0], haft[1] - 1.7], [base[0], base[1] - 1.7], 2.4, '#e29f53')
    for (let k of [3-tail, 9-tail, shaft - 8, shaft - 3]) {
      const pt = at(hand, k, phi)
      stroke(at(pt, -5.2, phi + PI / 2), at(pt, 5.2, phi + PI / 2), 4.5, '#ffce59')
    }
    const rotation = phi - deg(G ? -50 : Z ? -31 : -136)
    part(G ? '刀锋' : Z ? '蛇矛' : '枪头', seat, base, rotation)
    grasp()
    const point = G ? [185, 21] : Z ? [224, 48] : [44, 16]
    const q = turn(point, seat, rotation)
    tip = [base[0] + q[0] - seat[0], base[1] + q[1] - seat[1]]
  }
  if (inspect) inspect({head,angle,hands,tip,shout,torso:torso(L?[120,122]:[117,97])})
  return [tip[0] - x0, tip[1] - y0]
}
if (typeof module !== 'undefined') module.exports = { load, draw }
