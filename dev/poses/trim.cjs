// 从已复核的完整动作定位专武。预览和战场共用同一张逐帧装配表。
const { createCanvas, Path2D, loadImage } = require('@napi-rs/canvas')
const cels = require('./cels.cjs')
const inlay = require('./inlay.cjs')
const path = require('node:path'),
  fs = require('node:fs')
const root = path.resolve(__dirname, '../..')
const art = path.join(root, '资源/铁匠')
const S = 224
const atlas = createCanvas(S * 4, S * 3),
  c = atlas.getContext('2d')
const plate = createCanvas(256 * 5, 208 * 3),
  q = plate.getContext('2d')
const rigs = ['liu', 'guan', 'zhang']
const pivots = [
  [102, 154],
  [160, 94],
  [151, 93],
]
// 在原画标注武器的装配点与刃尖。重用兵器图，而不是另绘一套发光的刃饰。
// 顺序为双股剑长剑、青龙偃月刀、丈八蛇矛。同一坐标系内，最后一列表示实际刃宽倍率。
const inlays = [
  ['heroes-01', [153, 789, 462, 557, 1.43], [801, 741, 945, 529, 1.12], [1292, 740, 1501, 547, 1.16]],
  ['heroes-2', [207, 414, 692, 65, 1.55], [1170, 284, 1377, 10, 1.05], [1860, 298, 2158, 32, 1.13]],
  ['heroes-3', [206, 417, 696, 69, 1.59], [1167, 284, 1368, 11, 1.09], [1853, 296, 2158, 33, 1.12]],
  ['heroes-4', [148, 772, 469, 526, 1.34], [753, 746, 916, 508, 1.04], [1261, 744, 1517, 520, 1.17]],
]
const mount = [
  // 握点、尖端、局部可见区。手与盾保持原有层级。
  [95, 137, 62, 66, 'M-6 -15L10 -15L16 -8L83 -8L83 8L12 8L8 11L-6 11Z'],
  [176, 76, 184, 21, 'M-13 -11L-8 -18L19 -23L60 -24L60 33L6 30L-5 12L-13 6Z'],
  [168, 82, 224, 48, 'M-9 -10L1 -20L84 -18L84 20L15 17L6 11L-9 9Z'],
]
function attach(sheet, source, i, n, silhouette) {
  const [u, v, s, t, breadth] = source
  const [x, y, x1, y1, mask] = mount[i]
  const k = Math.hypot(x1 - x, y1 - y) / Math.hypot(s - u, t - v)
  const [ox, oy] = pivots[i]
  // 先在部件坐标中覆盖刃面，再用原部件的 alpha 限定轮廓。
  // 这样副剑和邻格的穗带不会跟着动作飘在空中。
  const zoom = 4
  const tile = createCanvas(S * zoom, S * zoom)
  const ink = tile.getContext('2d')
  ink.scale(zoom, zoom)
  ink.translate(S / 2 - ox, S / 2 - oy)
  ink.save()
  ink.translate(x, y)
  ink.rotate(Math.atan2(y1 - y, x1 - x))
  ink.clip(new Path2D(mask))
  ink.scale(k, breadth * k)
  ink.rotate(-Math.atan2(t - v, s - u))
  ink.drawImage(sheet, -u, -v)
  ink.restore()
  ink.globalCompositeOperation = 'destination-in'
  ink.drawImage(silhouette, 0, 0)
  c.imageSmoothingQuality = 'high'
  c.drawImage(tile, (n - 1) * S, i * S, S, S)
  const pixels = c.getImageData((n - 1) * S, i * S, S, S).data
  let area = 0,
    tip = false
  for (let j = 0; j < S * S; j++) {
    if (pixels[j * 4 + 3] < 64) continue
    const col = j % S,
      row = Math.floor(j / S)
    if (col < 2 || row < 2 || col >= S - 2 || row >= S - 2) throw Error(rigs[i] + ' +' + n + ' 刃饰越界')
    if (Math.hypot(col - S / 2 + ox - x1, row - S / 2 + oy - y1) < 8) tip = true
    area++
  }
  if (area < 400 || !tip) throw Error(rigs[i] + ' +' + n + ' 刃面缺失或尖端未对齐')
}
async function main() {
  const blades = await Promise.all(
    ['剑锋', '刀锋', '蛇矛'].map((name, i) =>
      loadImage(path.join(root, '资源/四将部件', rigs[i], name + '.png')),
    ),
  )
  for (const [idx, [file, ...pieces]] of inlays.entries()) {
    const sheet = await loadImage(path.join(__dirname, 'weapons', file + '.png'))
    pieces.forEach((part, i) => attach(sheet, part, i, idx + 1, blades[i]))
  }
  q.fillStyle = '#433127'
  q.fillRect(0, 0, plate.width, plate.height)
  const mounts = {}
  for (const key of Object.keys(inlay.blades)) {
    const data = cels.read(key, true)
    const result = await cels.build(key, data, Object.entries(data.spec.actions).map(([k,v]) => [k,v.length]))
    if (!result.report.approved) throw Error(key + ' 专武位置尚未复核')
    mounts[key] = result.mounts
    if (key === 'liu_rally' || !process.argv.includes('--preview')) continue
    const row = rigs.indexOf(key.split('_')[0])
    const hero = await loadImage(result.png)
    const [x,y,a,size] = result.mounts[0]
    for (let tier = 0; tier <= 4; tier++) {
      q.save()
      q.translate(256 * tier, 208 * row)
      q.drawImage(hero, 0, 0, 256, 208, 0, 0, 256, 208)
      q.translate(116 + x / 10, 188 + y / 10)
      q.rotate(a / 1000)
      q.scale(size / 1000, size / 1000)
      if (tier) q.drawImage(atlas, (tier - 1) * S, row * S, S, S, -S / 2, -S / 2, S, S)
      q.restore()
    }
  }
  const dest = path.join(root, 'crates/hero-game/src/screens/battle/officers/mounts.rs')
  const table = inlay.table(mounts)
  if (!fs.existsSync(dest) || fs.readFileSync(dest, 'utf8') !== table) fs.writeFileSync(dest, table)
  fs.mkdirSync(art, { recursive: true })
  fs.writeFileSync(path.join(art, 'trim.png'), atlas.toBuffer('image/png'))
  if (process.argv.includes('--preview')) {
    fs.mkdirSync(path.join(root, 'artifacts'), { recursive: true })
    fs.writeFileSync(path.join(root, 'artifacts/战场专武五阶.png'), plate.toBuffer('image/png'))
  }
}
main().catch((err) => {
  console.error(err)
  process.exitCode = 1
})
