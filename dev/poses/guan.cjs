// 断岳与横扫共用已复核的整身原画，分别编排 60 格。这里的编号是原画序号，
// 由 layout.json 查出实际格位，使兵器尖端、强化刃饰和整身姿势始终一起切换。
const cels = require('./cels.cjs')
const {spec} = cels.read('guan_battle', true)
const atlas = Object.values(spec.actions).flat()
const frames = [
  [0,4], [8,5], [9,4], [13,4], [14,5], // 收缰、马扬前蹄，刃锋抬至最高点
  [16,3], [17,7], [18,8], [10,6],       // 催马探刀、劈落、压刀
  [11,7], [0,7],                        // 提缰回正
].flatMap(([pose, length]) => Array(length).fill(pose))
const cells = frames.map(pose => atlas.indexOf(pose))
const track = frames.map(i => {
  const cel = spec.cels[i]
  return cels.tip(cel, spec.sheets[cel[0]].scale)
})
const move = {
  name:'关羽', title:'武圣断岳', skill:'crescent', form:'Sundering',
  wind:.38, release:.77, impact:.99, spread:.12, recover:1.43, life:1.82,
  cells, track,
}
const at = time => frames[Math.round(time / move.life * 59)]
if (cells.length !== 60 || cells.includes(-1) || at(move.release) !== 17 || at(move.impact) !== 18)
  throw Error('武圣断岳的出刀与落刃未对齐原画')
module.exports = move
