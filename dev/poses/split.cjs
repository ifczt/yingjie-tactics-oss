// 装配战场骨骼使用的原画部件。坐标统一在各自 256 像素的原始格内，避免切图后丢失对齐关系。
// [原画格序号, 蒙版]。边缘在关节内互相覆盖，遮挡处可由另一个动作提供。
const { createCanvas, loadImage, Path2D } = require('@napi-rs/canvas')
const fs = require('node:fs'),
  path = require('node:path')
const root = path.resolve(__dirname, '../../资源')
const folder = path.join(root, '四将部件')
const generals = require('./generals.js')
const body = {
  ...require('./general-parts.cjs'),
  guan: {
    头脸: [0, 'M74 0H161V64L150 74L149 103L150 111L137 125L124 114L119 94L103 82L91 75L76 70Z'],
    飘带: [0, 'M96 56L90 64L42 77L48 96L66 96L98 76Z'],
    披风: [19, 'M16 102L63 87L102 101L99 134L74 132L53 120L8 137Z'],
    躯干: [19, 'M97 79L126 78L144 122L141 166L102 177L88 161L71 139L85 115L84 100Z'],
    马身: [0, 'M0 152L75 140L83 135L99 150L129 142L158 115L184 109L194 169L187 192L119 196L81 199L0 227Z'],
    马首: [0, 'M137 137L166 100L189 86L249 77L247 172L192 198L163 181L142 149Z'],
    左前腿: [0, 'M138 174L163 175L163 213L169 242H137Z'],
    右前腿: [0, 'M164 174L186 179L193 241H169L163 219Z'],
    左后腿: [0, 'M70 177H92L89 214L92 243H62Z'],
    右后腿: [0, 'M94 177H115L128 245H93L88 211Z'],
    肩甲: [0, 'M82 84L94 75L115 82L129 105L106 121L88 109Z'],
    护臂: [9, 'M92 99L115 103L130 114L117 136L91 123L86 108Z'],
    拳: [0, 'M118 117L128 111L146 120L147 133L136 140L118 131Z'],
    刀锋: [0, 'M154 88L166 64L170 28L185 15L228 18L226 76L189 82L179 97L161 96Z'],
  },
  zhang: {
    头脸: [0, 'M87 0L149 3L153 77L137 93L124 103L92 77Z'],
    飘带: [0, 'M40 14L102 28L96 60L37 85Z'],
    披风: [9, 'M0 85L57 81L91 102L80 129L44 140L0 126Z'],
    躯干: [7, 'M91 86L132 77L161 126L149 171L110 180L78 164L95 132Z'],
    马身: [0, 'M8 138L83 138L111 145L151 120L185 110L193 177L181 191L95 201L64 194L40 204L16 193Z'],
    马首: [0, 'M143 130L165 102L180 94L189 82L242 79L241 159L193 190L157 180Z'],
    左前腿: [0, 'M132 173L159 174L162 240H131Z'],
    右前腿: [0, 'M159 174H183L189 242H162Z'],
    左后腿: [0, 'M76 178H99L95 214L103 240H72Z'],
    右后腿: [0, 'M99 180H116L132 246H107L99 214Z'],
    肩甲: [0, 'M71 105L81 81L96 75L114 83L122 107L106 121L78 115Z'],
    护臂: [9, 'M95 90L123 95L146 93L150 115L120 122L99 113Z'],
    拳: [0, 'M98 119L114 111L128 122L124 135L105 142L93 132Z'],
    蛇矛: [0, 'M145 86L178 58L206 31L240 38L221 75L173 95L155 100Z'],
  },
  hua: {
    头脸: [0, 'M93 10L168 6L168 76L147 87L137 79L102 63Z'],
    披风: [0, 'M5 73L83 76L99 65L98 114L75 122L43 122L4 133Z'],
    躯干: [1, 'M89 87L120 74L156 95L137 179L85 177L80 127Z'],
    马身: [0, 'M9 138L76 136L101 118L160 122L197 145L185 195L65 202L42 224L10 218Z'],
    马首: [0, 'M136 131L159 79L178 58L245 48L250 150L190 200L138 153Z'],
    左前腿: [0, 'M131 178L169 179L166 228L169 256H128Z'],
    右前腿: [0, 'M169 178L192 179L210 256H169L167 225Z'],
    左后腿: [0, 'M54 181H86L83 222L85 256H46Z'],
    右后腿: [0, 'M87 179H111L130 256H86L83 222Z'],
    肩甲: [0, 'M75 94L93 70L112 72L130 90L111 103L90 117Z'],
    护臂: [5, 'M96 91L124 85L137 111L113 118L94 105Z'],
    拳: [0, 'M106 105L122 99L134 110L126 125L105 124Z'],
    枪头: [0, 'M28 3L92 21L95 56L81 66L39 46Z'],
  },
  liu: {
    头脸: [0, 'M73 3L211 3L192 91L156 129L126 113L99 102Z'],
    闭目: [20, 'M86 11L181 6L190 101L155 127L109 100L92 53Z'],
    披风: [21, 'M4 131L113 119L121 181L88 219L15 224Z'],
    躯干: [7, 'M75 128L98 109L132 105L157 125L162 194L131 215L78 197L95 154Z'],
    后足: [0, 'M97 179L132 191L123 245L70 240Z'],
    前足: [0, 'M150 183L179 183L208 244L142 245Z'],
    盾牌: [0, 'M146 131L180 105L209 125L217 180L196 209L165 184L153 159Z'],
    肩甲: [0, 'M98 117L110 106L124 111L132 131L105 132Z'],
    护臂: [7, 'M63 120L94 119L87 149L57 155Z'],
    拳: [0, 'M89 144L108 138L119 151L118 167L98 171L87 160Z'],
    剑锋: [0, 'M52 56L80 75L102 117L113 127L116 143L80 154L70 142L74 124L53 88Z'],
  },
}
const costume = require('./costume.cjs')
costume.register(body)
const veterans = require('./veterans.cjs')
veterans.register(body)
function src(id) {
  if (generals[id]) return path.join(root, 'core/gfx/remaster/units/named', generals[id].model + '.webp')
  return id === 'hua'
    ? path.join(root, 'core/gfx/remaster/units/named/cast26.webp')
    : path.join(root, '三英', id + '_field.png')
}
function connected(g) {
  const pixels = g.getImageData(0, 0, 256, 256)
  const rgba = pixels.data,
    seen = new Uint8Array(256 * 256)
  for (let i = 0; i < seen.length; i++) {
    if (seen[i] || !rgba[4 * i + 3]) continue
    const q = [i]
    seen[i] = 1
    for (let j = 0; j < q.length; j++) {
      const k = q[j]
      for (const n of [k - 256, k + 256, k - 1, k + 1]) {
        if (seen[n] || !rgba[4 * n + 3] || Math.abs((n % 256) - (k % 256)) > 1) continue
        seen[n] = 1
        q.push(n)
      }
    }
    if (q.length < 140) for (const k of q) rgba[4 * k + 3] = 0
  }
  g.putImageData(pixels, 0, 0)
}
async function split(only, write = fs.writeFileSync) {
  const kit = await costume.prepare()
  const portrait = await veterans.prepare(only)
  const dress = await require('./pass-parts.cjs')(only)
  const keys = Object.fromEntries(Object.entries(body).map(([k,v])=>[k,Object.keys(v)]))
  write(path.join(__dirname,'layers.js'), 'const layers = '+JSON.stringify(keys,null,2)+'\n')
  for (const [id, items] of Object.entries(body)) {
    if (only && !only.has(id)) continue
    const raw = await loadImage(src(id))
    const dir = path.join(folder, id)
    if (!only) fs.mkdirSync(dir, { recursive: true })
    for (const [name, source] of Object.entries(items)) {
      const c = createCanvas(256, 256),
        g = c.getContext('2d')
      if (portrait(id,name,g)) {
        connected(g)
        write(path.join(dir, name + '.png'), c.toBuffer('image/png'))
        continue
      }
      if (!source) {
        kit(id,name,g)
        write(path.join(dir, name + '.png'), c.toBuffer('image/png'))
        continue
      }
      const [i,mask] = source
      const cols = id === 'hua' || generals[id] ? 4 : 6,
        w = raw.width / cols
      g.save()
      g.clip(new Path2D(mask))
      g.drawImage(raw, (i % cols) * w, Math.floor(i / cols) * w, w, w, 0, 0, 256, 256)
      g.restore()
      connected(g)
      dress(id, name, g)
      write(path.join(dir, name + '.png'), c.toBuffer('image/png'))
    }
  }
}
module.exports = { body, folder, src, split }
if (require.main === module)
  split().catch((e) => {
    console.error(e)
    process.exitCode = 1
  })
