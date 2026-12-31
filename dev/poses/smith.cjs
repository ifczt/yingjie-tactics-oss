// 锻造页、商店和装备栏共用的武器图集。保留透明原画，每格独立取景、等比缩放。
// 运行 node dev/poses/smith.cjs --preview 同时导出三英和全武器对照图。
const { createCanvas, loadImage } = require('@napi-rs/canvas')
const { createHash } = require('node:crypto')
const path = require('node:path'),
  fs = require('node:fs')
const root = path.resolve(__dirname, '../../资源')
const out = path.join(root, '铁匠')
const source = path.join(__dirname, 'weapons')
const cw = 364,
  ch = 312
const names = [
  '雌雄双股剑',
  '青龙偃月刀',
  '丈八蛇矛',
  '环首刀',
  '虎纹剑',
  '青釭剑',
  '霸者剑',
  '倚天剑',
  '英杰剑',
  '七星剑',
  '方天画戟',
  '三尖刀',
]
const pigments = [
  '#18bda7',
  '#0eb67d',
  '#e43124',
  '#df8d39',
  '#ffab2d',
  '#338cf4',
  '#cc3c36',
  '#62cddd',
  '#2ea780',
  '#9171de',
  '#d34428',
  '#297abb',
]
const goods = createCanvas(cw * 5, ch * names.length),
  g = goods.getContext('2d')
const filled = new Set(),
  signatures = new Set()
g.imageSmoothingEnabled = true
g.imageSmoothingQuality = 'high'

// 基于 alpha 连通域确定真实边界。原画分格之间留白不齐，不能直接按宽高平分。
// 分离的穗、刀镡和双剑按部件重心归到同一格，绝不裁到相邻一格的刃尖。
async function unpack(file, cols, rows, slot) {
  const img = await loadImage(path.join(source, file + '.png'))
  const { width: w, height: h } = img
  const ctx = createCanvas(w, h).getContext('2d')
  ctx.drawImage(img, 0, 0)
  const { data } = ctx.getImageData(0, 0, w, h)
  const groups = Array.from({ length: cols * rows }, () => ({ x: w, y: h, r: 0, b: 0, area: 0 }))
  const mask = new Uint8Array(w * h)
  for (let i = 0; i < mask.length; i++) mask[i] = +(data[i * 4 + 3] >= 32)
  const stack = []
  for (let i = 0; i < mask.length; i++) {
    if (!mask[i]) continue
    let x = w,
      y = h,
      r = 0,
      b = 0,
      size = 0
    mask[i] = 0
    stack.push(i)
    while (stack.length) {
      const v = stack.pop(),
        u = v % w,
        j = Math.floor(v / w)
      size++
      x = Math.min(x, u)
      y = Math.min(y, j)
      r = Math.max(r, u)
      b = Math.max(b, j)
      for (let m = -1; m <= 1; m++)
        for (let k = -1; k <= 1; k++) {
          const z = v + m * w + k
          if (u + k >= 0 && u + k < w && mask[z]) {
            mask[z] = 0
            stack.push(z)
          }
        }
    }
    if (size < 36) continue
    const col = Math.floor(((x + r + 1) * cols) / (2 * w)),
      row = Math.floor(((y + b + 1) * rows) / (2 * h))
    const cell = groups[row * cols + col]
    cell.x = Math.min(cell.x, x)
    cell.y = Math.min(cell.y, y)
    cell.r = Math.max(cell.r, r)
    cell.b = Math.max(cell.b, b)
    cell.area += size
  }
  for (const [i, box] of groups.entries()) {
    const pos = slot(i % cols, Math.floor(i / cols))
    if (!pos) continue
    const [id, rank] = pos,
      title = names[id] + ' +' + rank
    if (filled.has(title)) throw Error('重复兵器 ' + title)
    if (box.area < 1000) throw Error('原画缺失 ' + file + ' ' + title)
    const { x, y, r, b } = box
    if (groups.some((other) => other !== box && other.x <= r && x <= other.r && other.y <= b && y <= other.b))
      throw Error('原画区域相交 ' + title)
    const l = Math.max(0, x - 2),
      t = Math.max(0, y - 2),
      sw = Math.min(w, r + 3) - l,
      sh = Math.min(h, b + 3) - t
    const scale = Math.min((cw - 14) / sw, (ch - 14) / sh)
    const dw = sw * scale,
      dh = sh * scale
    g.drawImage(img, l, t, sw, sh, (rank + 0.5) * cw - dw / 2, (id + 0.5) * ch - dh / 2, dw, dh)
    const pixels = g.getImageData(rank * cw, id * ch, cw, ch).data
    const hash = createHash('sha256').update(pixels).digest('hex')
    if (signatures.has(hash)) throw Error('外观重复 ' + title)
    filled.add(title)
    signatures.add(hash)
  }
}
async function build() {
  await unpack('heroes-01', 3, 2, (i, row) => [i, row])
  await unpack('heroes-2', 3, 1, (i) => [i, 2])
  await unpack('heroes-3', 3, 1, (i) => [i, 3])
  await unpack('heroes-4', 3, 2, (i, row) => (row === 1 ? [i, 4] : null))
  for (const [k, key] of ['sabres', 'swords', 'polearms'].entries()) {
    await unpack(key, 5, 3, (n, row) => [3 + k * 3 + row, n])
  }
  if (filled.size !== names.length * 5) throw Error('图集未排满')
  console.log('武器外观已校验', filled.size, '图集尺寸', goods.width, goods.height)
  fs.mkdirSync(out, { recursive: true })
  fs.writeFileSync(path.join(out, 'arms.png'), goods.toBuffer('image/png'))
  // 铁匠铺用于锤击和验刃的通用热光，单独存放。
  const glow = createCanvas(256, 256),
    light = glow.getContext('2d')
  const ramp = light.createRadialGradient(128, 128, 0, 128, 128, 127)
  ramp.addColorStop(0, 'rgba(255,255,255,1)')
  ramp.addColorStop(1, 'rgba(255,255,255,0)')
  light.fillStyle = ramp
  light.fillRect(0, 0, 256, 256)
  fs.writeFileSync(path.join(out, 'light.png'), glow.toBuffer('image/png'))
  if (process.argv.includes('--preview')) preview()
}
function preview() {
  const { GlobalFonts } = require('@napi-rs/canvas')
  const type = '指南'
  const font = [
    '/System/Library/Fonts/STHeiti Medium.ttc',
    '/System/Library/Fonts/Supplemental/Arial Unicode.ttf',
    path.resolve(root, '../.dev/play/core/fonts/remaster.otf'),
  ].find((f) => fs.existsSync(f))
  if (font) GlobalFonts.registerFromPath(font, type)
  const dest = path.resolve(root, '../artifacts')
  fs.mkdirSync(dest, { recursive: true })
  for (const count of [3, names.length]) {
    const width = 1596,
      height = 98 + count * 242
    const page = createCanvas(width, height),
      pc = page.getContext('2d')
    const bg = pc.createLinearGradient(0, 0, width, height)
    bg.addColorStop(0, '#291b12')
    bg.addColorStop(1, '#100d0e')
    pc.fillStyle = bg
    pc.fillRect(0, 0, width, height)
    pc.font = '31px "指南"'
    pc.textAlign = 'center'
    pc.fillStyle = '#ecca84'
    pc.fillText('兵　器', 104, 56)
    for (let x = 0; x < 5; x++) {
      pc.fillStyle = x === 4 ? '#ffd28a' : '#eee3cf'
      pc.fillText(x > 0 ? '＋ ' + x : '初 始', 339 + x * 278, 56)
    }
    for (let row = 0; row < count; row++) {
      const y = 80 + row * 242
      pc.fillStyle = '#624528'
      pc.fillRect(30, y, width - 60, 2)
      pc.fillStyle = '#efca8a'
      pc.font = '28px "指南"'
      pc.fillText(names[row], 105, y + 127)
      for (let n = 0; n < 5; n++) {
        const x = 203 + n * 278
        const a = pc.createRadialGradient(x + 133, y + 121, 2, x + 133, y + 121, 134)
        a.addColorStop(0, pigments[row] + ['09', '10', '16', '21', '38'][n])
        a.addColorStop(1, '#20120700')
        pc.fillStyle = a
        pc.fillRect(x, y, 278, 242)
        pc.drawImage(goods, n * cw, row * ch, cw, ch, x, y + 3, 274, 235)
      }
    }
    fs.writeFileSync(
      path.join(dest, count === 3 ? '三英专武五阶.png' : '武器强化五阶.png'),
      page.toBuffer('image/png'),
    )
  }
}
build().catch((err) => {
  console.error(err)
  process.exitCode = 1
})
