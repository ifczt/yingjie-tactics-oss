// 骑将与军师共用装备样式，但按各自原画定位。三英单独在 inlay.cjs 中登记。
// 重画或调整动作帧后用 node dev/poses/fittings.cjs --check 复查。
const fs = require('node:fs')
const path = require('node:path')
const { mounted } = require('./render.cjs')
const generals = require('./generals.js')
const { read, drawings, tip } = require('./cels.cjs')
const root = path.resolve(__dirname, '../..')
const dest = path.join(root,'crates/hero-game/src/screens/battle/officers/fittings.rs')
const stage = path.join(root,'.dev/whole/fittings.rs')

// 近侧肩部、兵器的持握方向。只有旧的行军和受击原画缺少刃尖标记。
// 优先使用原画刃尖，沿向握把的方向定位枪缨、扇托，最后贴合实际像素。
function fit(id, spec, index, data, rider) {
  const cel = spec.cels[index]
  const attack = index===10 || index===11 || index===18
  const rear = index===13 || index===14
  const [sx,sy] = rider ?
    (rear ? [-30,-73] : attack ? [-13,-72] : [-18,-74]) :
    (rear ? [-16,-61] : attack ? [-7,-62] : [-12,-65])
  const origin = rider ? [0,-63] : [13,-51]
  let end
  if (cel.length>=9) end=tip(cel,spec.sheets[cel[0]].scale)
  else if(index<4) end=tip(spec.cels[0],spec.sheets[spec.cels[0][0]].scale)
  else if (rider) end = index===9 ? [48,-128] : index===10 ? [88,-77] :
    rear ? [40,-119] : index===7 ? [67,-68] : [65,-91]
  else end= index===9 ? [37,-112] : index===10 ? [72,-78] :
    index===11 ? [51,-29] : rear ? [34,-78] : [44,-72]
  // 华雄反握大刀，赵云收枪时横指前下方，公孙瓒起手高举。
  if(id==='hua' && cel.length===7)end=[-39,-120]
  if(id==='zhao_yun' && index===11)end=[84,-57]
  if(id==='gongsun_zan' && index===9)end=[22,-137]
  if(id==='zhao_yun' && index===13)end=[22,-126]
  const dx=end[0]-origin[0],dy=end[1]-origin[1]
  const angle=Math.atan2(dx,-dy)
  const inset=Math.min(rider?24:15,Math.hypot(dx,dy)*.44)
  function solid(x,y) {
    let best=Infinity,point
    for(let j=Math.round(y)-24;j<=Math.round(y)+24;j++)
      for(let i=Math.round(x)-24;i<=Math.round(x)+24;i++) {
        if(i< -116 || i>=140 || j< -188 || j>=20 || data[4*((188+j)*256+116+i)+3]<188)continue
        const error=(i-x)**2+(j-y)**2
        if(error<best){best=error;point=[i,j]}
      }
    if(!point)throw Error('装配位置脱离原画 '+[index,x,y])
    return point
  }
  return [...solid(sx,sy),...solid(end[0]-inset*Math.sin(angle),end[1]+inset*Math.cos(angle)),Math.round(angle*1000)]
}
async function table() {
  const ids = [...mounted,...Object.keys(generals).filter(id=>generals[id].rig==='tablet')]
    .filter(id=>!['guan','zhang'].includes(id))
  const rows=['// 由 dev/poses/fittings.cjs 导出。每段记录截止格、肩心、兵器配件中心与角度（毫弧度）。',
    '#[rustfmt::skip]','pub(super) fn pins(sheet: &str, cell: usize) -> Option<[i16; 5]> {',
    '    let poses: &[(u8, [i16; 5])] = match sheet {']
  for(const id of ids) {
    const key=id+'_battle', source=read(key,true), {spec}=source
    const {cells}=await drawings(key,source)
    const seq=['idle','walk','attack','hurt','art'].flatMap(k=>spec.actions[k])
    if(seq.length!==180)throw Error('动作长度不匹配 '+id)
    const poses=[]
    for (const [n,i] of seq.entries()) {
      if(seq[n+1]===i)continue
      const pins=fit(id,spec,i,cells[i].data,mounted.has(id))
      const row='['+pins.join(',')+']'
      if(poses.at(-1)?.endsWith(row+')'))poses.pop()
      poses.push('('+n+','+row+')')
    }
    rows.push('        "heroes/'+key+'" => &[')
    for(let i=0;i<poses.length;i+=5)rows.push('            '+poses.slice(i,i+5).join(', ')+',')
    rows.push('        ],')
  }
  rows.push('        _ => return None,','    };',
    '    poses.get(poses.partition_point(|(end, _)| (*end as usize) < cell)).map(|(_, p)| *p)','}')
  return rows.join('\n')+'\n'
}
async function main(mode) {
  const data=await table()
  if(mode==='--build') {
    fs.mkdirSync(path.dirname(stage),{recursive:true})
    fs.writeFileSync(stage,data)
  } else if(mode==='--apply'){
    if(fs.readFileSync(stage,'utf8')!==data)throw Error('与校样不符，请重新构建')
    fs.writeFileSync(dest,data)
  } else if(mode!=='--check'||fs.readFileSync(dest,'utf8')!==data)throw Error('请复核 --build 的装配表后再 --apply')
  console.log(mode, data.match(/"heroes\//g).length+' 名武将的肩甲与兵器定位')
}
if(require.main===module) main(process.argv[2]).catch(e=>{console.error(e); process.exitCode=1})
