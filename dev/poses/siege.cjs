// 向右牵引，车在左，人在右。两军共用机械结构，整组装好后才按朝向镜像。
// 图集上排是负重待发和压臂，下排是出石和前摆。锁定车轮底线，不能按斗顶对齐。
const {createCanvas,loadImage}=require('@napi-rs/canvas')
const path=require('node:path')
const reduce=require('./reduce.cjs')

async function assemble(key,cells) {
  const master=key.startsWith('catapult_master_')
  const file=master?'catapult_master.png':'catapult.png'
  const art=await loadImage(path.join(__dirname,'troops',file))
  const k=master ? 0.234 : 0.226
  // 每帧记录源矩形及轮轴正下方的坐标。蓄力帧向左多出半个石筐。
  const poses=master?[
    [10,4,606,590,354,588],[590,124,653,470,978,588],
    [10,605,606,642,354,1241],[637,628,606,619,978,1241],
  ]:[
    [10,6,588,584,354,584],[602,130,623,460,978,584],
    [10,598,588,645,354,1237],[637,631,588,612,978,1237],
  ]
  const engines=poses.map(([x,y,w,h,ax,ay],i)=>{
    const c=createCanvas(256,208)
    // 朱漆车的龙首与右侧蓄力帧的石筐在水平方向交叠，沿两者之间的透明空隙裁切。
    const clip = master && i===0 ? [[0,0],[589,0],[589,336],[625,336],[625,600],[0,600]]
      : master && i===1 ? [[590,0],[1254,0],[1254,600],[620,600],[620,336],[590,336]] : null
    reduce(c.getContext('2d'),art,x,y,w,h,95+Math.round((x-ax)*k),188+Math.round((y-ay)*k),
      Math.round(w*k),Math.round(h*k),clip)
    return c
  })
  const crew=createCanvas(256,208)
  const g=createCanvas(256,208).getContext('2d')
  return cells.map((operator,i)=>{
    const attack=(i>=8&&i<=11)||(i>=16&&i<=19)
    const phase=attack?i%4:0
    g.clearRect(0,0,256,208)
    g.drawImage(engines[phase],0,0)
    crew.getContext('2d').putImageData(operator,0,0)
    g.drawImage(crew,0,0)
    return g.getImageData(0,0,256,208)
  })
}
module.exports={assemble}
