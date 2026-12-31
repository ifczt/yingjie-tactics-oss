// 强化后显示的刃饰仍取自铁匠铺。按每幅整身原画的刃根和刃尖反求缩放、旋转和中心点。
// 源坐标是 trim.png 中每格 224×224 的局部坐标。
const blades = {
  liu_battle: [105, 95, 72, 24],
  liu_rally: [105, 95, 72, 24],
  guan_battle: [126, 94, 136, 40],
  zhang_battle: [128, 101, 184, 67],
}
function register(key, cel, scale) {
  const [,, , , ,cx,cy,tx,ty,bx,by] = cel
  const [sx,sy,ex,ey] = blades[key]
  const size = scale * Math.hypot(tx-bx,ty-by) / Math.hypot(ex-sx,ey-sy)
  const a = Math.atan2(ty-by,tx-bx) - Math.atan2(ey-sy,ex-sx)
  const c = Math.cos(a)*size, s = Math.sin(a)*size
  const u = (bx-cx)*scale + (112-sx)*c - (112-sy)*s
  const v = (by-cy)*scale + (112-sx)*s + (112-sy)*c
  if (!(size>.15 && size<1.2 && u>=-116 && u<140 && v>=-188 && v<20))
    throw Error(key+' 刃饰定位或比例异常 '+[u,v,size])
  return [Math.round(u*10),Math.round(v*10),Math.round(a*1000),Math.round(size*1000)]
}
function table(mounts) {
  const rows = ['// 由 dev/poses/inlay.cjs 生成。相对脚底的坐标单位为 0.1 像素，角度和缩放分别为弧度和倍率的千分之一。']
  for(const key of Object.keys(blades)){
    const poses=mounts[key], n=key==='liu_rally'?60:216
    if(poses?.length!==n) throw Error(key+' 缺少专武装配点')
    const name=key==='liu_rally'?'RALLY':key.split('_')[0].toUpperCase()
    rows.push('#[rustfmt::skip]', 'pub(super) const '+name+': [[i16; 4]; '+n+'] = [')
    for(let i=0;i<n;i+=6)rows.push('    '+poses.slice(i,i+6).map(p=>'['+p.join(', ')+']').join(', ')+',')
    rows.push('];')
    // 兵阶附件使用真正的肩心和刃根，独立于专武强化等级。
    const spec = require('./cels/'+key+'/layout.json')
    const shoulder = require('./shoulders.cjs')[key]
    const seq = key==='liu_rally' ? spec.actions.rally :
      ['idle','walk','attack','hurt','art','fall'].flatMap(action=>spec.actions[action])
    if(shoulder.length!==spec.cels.length || seq.length!==n) throw Error(key+' 肩甲定位与动作表不符')
    const gear = seq.map(i=>{
      const [sheet,,,,,cx,cy,tx,ty,bx,by]=spec.cels[i]
      const scale=spec.sheets[sheet].scale
      const angle=Math.round(Math.atan2(tx-bx,by-ty)*1000)
      return [...shoulder[i],Math.round((bx-cx)*scale),Math.round((by-cy)*scale),angle]
    })
    rows.push('#[rustfmt::skip]', 'pub(super) const '+name+'_GEAR: [[i16; 5]; '+n+'] = [')
    for(let i=0;i<n;i+=6)rows.push('    '+gear.slice(i,i+6).map(p=>'['+p.join(', ')+']').join(', ')+',')
    rows.push('];')
  }
  return rows.join('\n')+'\n'
}
module.exports={blades,register,table}
