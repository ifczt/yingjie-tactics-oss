// 用第一格站姿绑定呼吸。格点以脚底为原点，向右、向上为正，单位为图集像素。
// 游戏与工具共用这些关节权重。左右翻转在摆好姿势后进行。
const breathing = (() => {
  // 头、手和持械跟随肩膀，稍晚回落。甲领在两者之间过渡。
  // 每个控制点依次为胸肩抬升、头手跟随、胸廓向前或向后展开，单位为 0.01 像素。
  const fixed = [0,0,0], head = [0,142,0], grip = [0,108,0]
  const neck = [95,88,0], chest = [216,0,22], back = [205,0,-26]
  const belt = [64,0,8], elbow = [50,64,-10]
  function rig(xs, rows) {
    return rows.flatMap(([y,...joints])=>xs.map((x,i)=>[x,y,...(joints[i] || joints[0])]))
  }
  // 四肢、盔缨和兵器末端保持刚性。鞍下、车轴、靴底永远不动。
  const infantry = [-116,-20,-11,8,25,140]
  const rides = [-116,-33,-15,4,22,140]
  const rigs = {
    foot:rig(infantry,[
      [188,grip,grip,head,head,grip,grip],
      [78,grip,grip,head,head,grip,grip],
      [66,grip,grip,back,chest,grip,grip],
      [52,grip,grip,elbow,neck,grip,grip],
      [41,grip,grip,belt,belt,grip,grip],
      [23,fixed],[-20,fixed],
    ]),
    rider:rig(rides,[
      [188,head],[90,head],
      [79,head,head,back,neck,head,head],
      [68,head],
      [54,head,head,belt,belt,fixed,fixed],
      [43,fixed],[-20,fixed],
    ]),
    camp:rig([-116,-56,-29,30,60,140],[
      [188,head],[112,head],
      [96,grip,grip,back,chest,grip,grip],
      [74,grip,grip,elbow,neck,grip,grip],
      [57,belt],[36,fixed],[-20,fixed],
    ]),
    soldier:rig(infantry,[
      [188,head],[67,head],
      [55,grip,grip,back,chest,grip,grip],
      [39,grip,grip,elbow,elbow,grip,grip],
      [30,grip,grip,belt,belt,grip,grip],
      [17,fixed],[-20,fixed],
    ]),
    cavalry:rig(rides,[
      [188,head,head,head,head,fixed,fixed],
      [85,head,head,head,head,fixed,fixed],
      [73,grip,grip,back,neck,fixed,fixed],
      [61,belt,belt,belt,belt,fixed,fixed],
      [52,fixed],[-20,fixed],
    ]),
    // 人在器械后方。右手压住车把，车、牵引马和投石臂不随人起落。
    driver:rig([-116,-44,-27,-12,0,140],[
      [188,head,head,head,head,fixed,fixed],
      [65,head,head,head,head,fixed,fixed],
      [54,grip,back,chest,neck,fixed,fixed],
      [42,belt,belt,belt,fixed,fixed,fixed],
      [35,fixed],[-20,fixed],
    ]),
  }
  function troop(id) {
    id = id.replace(/_(?:master|[2-4])$/,'')
    if (/cavalry$|^beast$/.test(id)) return 'cavalry'
    if (['supply','chariot','catapult'].includes(id)) return 'driver'
    return 'soldier'
  }
  // 吸气约四成，呼气更长，呼完缓一拍。跟随延迟约 0.1 秒。
  function lift(t) {
    const u = Math.max(0,Math.min(1,t < .40 ? t/.40 : (.96-t)/.56))
    return u*u*(3-2*u)
  }
  function pose(kind,phase) {
    const rise=lift(phase), follow=lift((phase+.97)%1)
    return rigs[kind].map(([x,y,a,b,c])=>[x+116,188-y,x+116+c*rise/100,188-y-(a*rise+b*follow)/100])
  }
  // 离线页面也能读取本地图集。两片三角形沿左上至右下对角线连接，
  // 各边外扩不到一个输出像素，避免浏览器抗锯齿在接缝处透出背景。
  function paint(c,img,kind,phase,zoom=1) {
    const points=pose(kind,phase)
    c.save()
    c.resetTransform()
    c.clearRect(0,0,c.canvas.width,c.canvas.height)
    c.scale(zoom,zoom)
    function triangle([x,y,u,v],[ax,ay,au,av],[bx,by,bu,bv]){
      c.save()
      c.beginPath()
      function edge(x1,y1,x2,y2){
        const amount=.85/(zoom*Math.hypot(x2-x1,y2-y1))
        const dx=(y1-y2)*amount,dy=(x2-x1)*amount
        c.lineTo(x1+dx,y1+dy)
        c.lineTo(x2+dx,y2+dy)
      }
      edge(u,v,au,av)
      edge(au,av,bu,bv)
      edge(bu,bv,u,v)
      c.closePath()
      c.clip()
      // 第二点与原点同一行，第三点同一列。
      const a=(au-u)/(ax-x), b=(av-v)/(ax-x)
      const d=(bu-u)/(by-y), e=(bv-v)/(by-y)
      c.transform(a,b,d,e,u-a*x-d*y,v-b*x-e*y)
      c.drawImage(img,0,0,256,208,0,0,256,208)
      c.restore()
    }
    for(let i=7;i<points.length;i++)if(i%6){
      triangle(points[i-6],points[i-7],points[i])
      triangle(points[i-1],points[i],points[i-7])
    }
    c.restore()
  }
  let surface
  function draw(c,img,kind,phase) {
    if (!surface) surface=document.createElement('canvas')
    const zoom=Math.abs(c.getTransform().a)>1?3:1
    if(surface.width!==256*zoom){
      surface.width=256*zoom
      surface.height=208*zoom
    }
    paint(surface.getContext('2d'),img,kind,phase,zoom)
    c.drawImage(surface,-116,-188,256,208)
  }
  return {rigs, troop, pose, paint, draw, period:3.6}
})()
if(typeof module !== 'undefined')module.exports=breathing
