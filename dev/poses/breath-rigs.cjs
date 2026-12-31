// 只导出控制点。战场直接在原图上采样，不另存插值后的低清图片。
const { rigs } = require('./breath.js')
module.exports = () => {
  const lines = ['// 由 dev/poses/breath.js 和 render.cjs 生成。每行六个控制点。']
  for(const [name, points] of Object.entries(rigs)){
    if (points.length%6) throw Error(name+' 呼吸控制点行不全')
    lines.push('#[rustfmt::skip]', 'pub(crate) const '+name.toUpperCase()+': &[[i16; 5]] = &[')
    for(let i=0;i<points.length;i+=6)
      lines.push('    '+points.slice(i,i+6).map(p=>'['+p.join(', ')+']').join(', ')+',')
    lines.push('];')
  }
  return lines.join('\n')+'\n'
}
