// 战场军徽。node dev/poses/insignia.cjs 生成底栏、兵力填色和三枚可单独使用的徽记。
// 每排 52×12 个游戏像素，按十倍坐标绘制，再缩到五倍。与 battle/insignia.rs 对应。
const { createCanvas, Path2D } = require('@napi-rs/canvas')
const fs = require('node:fs')
const path = require('node:path')
const master = createCanvas(1040, 720)
const g = master.getContext('2d')
g.scale(2, 2)
g.lineJoin = 'round'
g.lineCap = 'round'

function gradient(x, y, u, v, colors) {
  const ink = g.createLinearGradient(x, y, u, v)
  colors.forEach((c, i) => ink.addColorStop(i / (colors.length - 1), c))
  return ink
}
function paint(d, fill, stroke, width) {
  const p = new Path2D(d)
  if (fill) { g.fillStyle = fill; g.fill(p) }
  if (stroke) { g.strokeStyle = stroke; g.lineWidth = width; g.stroke(p) }
}
function mirror(draw) {
  draw()
  g.save()
  g.translate(120, 0)
  g.scale(-1, 1)
  draw()
  g.restore()
}
const outline = '#1e1009'
const ivory = '#fff6c6'
function bezel(d, ink) {
  const brass = gradient(24, 28, 84, 95, ['#fff3a9','#cd7623','#ffda70','#8e4814','#ffe495'])
  paint(d, outline, outline, 17)
  paint(d, '#653209', '#713607', 10)
  paint(d, ink, brass, 8)
  paint(d, null, '#411e09', 1.8)
}
function gild(d) {
  paint(d, gradient(52, 36, 52, 87, ['#fffce5','#fff5c4','#ffd678']), '#452212', 2)
}

// 盾顶挑角，双羽合成向上的锋。下缘留出深绿的背光面。
function shield() {
  const d = 'M60 17 Q79 27 98 28 L95 58 Q94 81 60 100 Q26 81 25 58 L22 28 Q41 27 60 17Z'
  bezel(d, gradient(48, 22, 73, 94, ['#87ffad','#11dc74','#06944f','#01432e']))
  paint('M28 34 Q41 33 60 24 L90 34 Q55 34 30 56Z', '#d2ffbf61')
  mirror(() => {
    paint('M29 59 Q35 80 60 93 L60 73Z', '#06341b7d')
    paint('M24 29 Q41 28 56 20', null, ivory, 2)
    paint('M33 38 l3 -3 3 3 -3 3Z', '#ffde81')
  })
  gild('M60 35 L88 62 L73 58 L60 51 L47 58 L32 62Z')
  gild('M60 58 L75 68 L65 69 L60 83 L55 69 L45 68Z')
}

// 双钩玉，阴刻内孔。保留足够大的明暗间隔，缩小时仍然是空心环。
function jade() {
  bezel('M60 21 A39 39 0 1 0 60 99 A39 39 0 1 0 60 21Z',
    gradient(39, 23, 74, 97, ['#7be6ff','#0d9cff','#0d6ee4','#0b2b88']))
  for (let i = 0; i < 2; i++) {
    g.save()
    if (i) { g.translate(120, 120); g.rotate(Math.PI) }
    paint('M26 63 C24 36 51 19 76 30 Q42 29 35 60 Q31 72 40 80 Q29 77 26 63Z', '#c7faffbd')
    paint('M31 32 Q41 21 56 19', null, ivory, 2.5)
    g.restore()
  }
  paint('M60 40 A20 20 0 1 0 60 80 A20 20 0 1 0 60 40Z', '#073c84', '#71ceff', 2)
  paint('M60 46 A14 14 0 1 0 60 74 A14 14 0 1 0 60 46Z', '#0c1731', ivory, 5)
  paint('M60 20 L66 30 L60 36 L54 30Z M60 100 L66 90 L60 84 L54 90Z', '#ffec8e', '#59340a', 1.5)
}

// 朱漆菱牌，双刃交错。刀尖和护手用一整块亮色，避免细线在小图上消失。
function blades() {
  bezel('M60 15 Q77 35 105 60 Q80 82 60 105 Q41 83 15 60 Q41 38 60 15Z',
    gradient(55, 19, 68, 97, ['#ff8c48','#ff4128','#df1e19','#810f22']))
  paint('M22 59 L60 22 L79 42 Q46 37 22 59', '#ffbc7066')
  paint('M17 59 L58 17 M78 87 L102 61', null, ivory, 2.2)
  paint('M60 22 L65 30 L60 33 L55 30Z', '#ffe28c')
  mirror(() => {
    gild('M37 39 L48 42 L75 68 L80 65 L83 68 L79 74 L84 80 L80 84 L74 79 L68 83 L65 80 L68 75 L40 49Z')
  })
}

function rail(level) {
  // 槽身铜包角，末端的黄、红斜纹只占空槽，在半血和四分之一血时出现。
  const metal = gradient(0, 12, 0, 48, ['#f8cf75','#92531c','#fcdd84','#713913','#d29a42'])
  paint('M136 14 L368 14 L386 30 L368 46 L136 46Z', metal, outline, 7)
  paint('M152 17 L369 17 L381 30 L369 43 L152 43Z', '#241713')
  paint('M162 20 H370 V40 H162Z', gradient(0, 20, 0, 40, ['#0e090c','#271e1e','#382b26']))
  paint('M159 13 H368 M167 46 H364', null, '#f5c978', 2)
  paint('M165 15 H199 M323 15 H358', null, ivory, 1.5)
  paint('M371 19 L381 30 L371 41Z', metal)
  paint('M152 14 L163 20 V40 L152 46Z', metal)
  for (let j = 0; j < level; j++) {
    const x = 352 - j * 16
    paint('M'+x+' 21 h10 l-8 18 h-10Z', level === 1 ? '#ffcd48' : '#ff5031')
  }
}
// 角花沿格线外侧收尖。各方向复用左上角，瞄准时使用朱红描边。
function bracket(target) {
  g.save()
  g.translate(400, 0)
  const edge = target ? ['#ff9672','#fff1b2','#ff301e','#ff6941'] :
    ['#fff6ae','#fffbd2','#f6a827','#fff08c']
  const face = gradient(15, 15, 57, 57, edge)
  const corner = 'M11 105 L11 30 L30 11 L105 11 L88 28 L49 28 L28 49 L28 88Z'
  paint(corner, outline, '#251104', 11)
  paint(corner, face, target ? '#a40c0c' : '#ba6c17', 4)
  paint('M18 79 V33 L33 18 H79', null, target ? '#fe5239' : '#fffec3', 5)
  paint('M12 12 L34 12 L43 24 L24 43 L12 34Z', face, outline, 4)
  paint('M26 17 L36 26 L26 36 L17 26Z', target ? '#f22416' : '#e7880b', ivory, 3)
  g.restore()
}
// 绿色我军、蓝色友军、红色敌军。金属边与警示纹不染色。
const lacquers = [
  ['#c6ffab','#6bfc8d','#24e363','#11b64a','#08722d'],
  ['#b1f2ff','#51bdff','#198fff','#1672ed','#114db0'],
  ['#ffcf87','#ff8260','#fc4b38','#ec3526','#ac1c15'],
]
for (const [i, draw] of [shield, jade, blades].entries()) {
  g.save()
  g.translate(0, i * 120)
  draw()
  rail(i)
  if (i < 2) bracket(i === 1)
  g.fillStyle = gradient(0, 80, 0, 100, lacquers[i])
  g.fillRect(120, 79, 202, 22)
  g.restore()
}
const atlas = createCanvas(260, 180)
const ctx = atlas.getContext('2d')
ctx.imageSmoothingQuality = 'high'
ctx.drawImage(master, 0, 0, atlas.width, atlas.height)
const output = path.resolve(__dirname, '../../资源/core/gfx/ui/frames/insignia.png')
fs.writeFileSync(output, atlas.toBuffer('image/png'))
