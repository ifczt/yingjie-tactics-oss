// 独立动作样片。全身骨架用模型原画的像素坐标，锤面、握把、手指使用握点的局部坐标。
// node forge.cjs  框架以 60 Hz 导出。传入帧号时只渲染接触检查图。
const { createCanvas, Path2D, loadImage } = require('@napi-rs/canvas'),
  fs = require('node:fs'),
  path = require('node:path')
const W = 2080,
  H = 1664,
  ox = 1056,
  oy = 262,
  FPS = 60,
  N = 228
const ratio = +(process.env.RATIO || 0.5),
  width = Math.round(W * ratio),
  height = Math.round(H * ratio)
const main = createCanvas(width, height),
  scene = createCanvas(width, height)
const out = process.env.OUT || process.cwd()
let c = main.getContext('2d'),
  skin
const TAU = Math.PI * 2,
  ink = '#241710',
  clamp = (t) => Math.max(0, Math.min(1, t)),
  smooth = (t) => clamp(t) ** 2 * (3 - 2 * clamp(t))
const v = (x, y) => ({ x, y }),
  plus = (a, b) => v(a.x + b.x, a.y + b.y),
  sub = (a, b) => v(a.x - b.x, a.y - b.y),
  mul = (a, b) => v(a.x * b, a.y * b),
  len = (a) => Math.hypot(a.x, a.y)
const rot = (p, a) => v(p.x * Math.cos(a) - p.y * Math.sin(a), p.x * Math.sin(a) + p.y * Math.cos(a))
const local = (pt, angle, x, y) => plus(pt, rot(v(x, y), angle))
const arg = (p) => Math.atan2(p.y, p.x),
  lerp = (a, b, f) => a + (b - a) * f
function track(t, keys) {
  let j = keys.findIndex((k) => k[0] > t)
  if (j <= 0) return keys[j < 0 ? keys.length - 1 : 0].slice(1)
  const l = keys[j - 1],
    r = keys[j],
    d = r[0] - l[0],
    x = (t - l[0]) / d
  return l.slice(1).map((a, i) => {
    const k = i + 1,
      b = r[k],
      u = (b - a) / d
    const slope = (m, n) => (n[k] - m[k]) / (n[0] - m[0])
    const knot = (m, n) => (m * n > 0 ? (2 * m * n) / (m + n) : 0)
    const m = j === 1 ? 0 : knot(slope(keys[j - 2], l), u),
      n = j === keys.length - 1 ? 0 : knot(u, slope(r, keys[j + 1]))
    return lerp(a, b, smooth(x)) + x * (1 - x) * d * ((1 - x) * m - x * n)
  })
}
function at(pt, angle, fn) {
  c.save()
  c.translate(pt.x, pt.y)
  c.rotate(angle)
  fn()
  c.restore()
}
function pen(d, fill, edge = ink, w = 9) {
  const p = new Path2D(d)
  if (fill) {
    c.fillStyle = fill
    c.fill(p)
    if (grain && edge && w >= 6) {
      c.save()
      c.globalAlpha *= 0.32
      c.fillStyle = grain
      c.fill(p)
      c.restore()
    }
  }
  if (edge) {
    c.lineWidth = w
    c.strokeStyle = edge
    c.stroke(p)
  }
}
function line(d, col = ink, w = 3) {
  pen(d, null, col, w)
}
function oval(x, y, a, b, f, s, w = 6) {
  c.beginPath()
  c.ellipse(x, y, a, b, 0, 0, TAU)
  c.fillStyle = f
  c.fill()
  if (s) {
    c.lineWidth = w
    c.strokeStyle = s
    c.stroke()
  }
}
function grad(x, y, X, Y, ...list) {
  const g = c.createLinearGradient(x, y, X, Y)
  list.forEach((k, i) => g.addColorStop(i / (list.length - 1), k))
  return g
}
function glow(x, y, w, h, hue, q) {
  at(v(x, y), 0, () => {
    c.globalAlpha *= clamp(q)
    c.globalCompositeOperation = 'lighter'
    c.scale(w, h)
    const gr = c.createRadialGradient(0, 0, 0, 0, 0, 1)
    gr.addColorStop(0, hue)
    gr.addColorStop(0.35, hue + '81')
    gr.addColorStop(1, hue + '00')
    oval(0, 0, 1, 1, gr)
  })
}
function part(d, src) {
  c.save()
  c.clip(new Path2D(d))
  c.drawImage(skin, ...src, ...src)
  c.restore()
}
const dark = ['#432319', '#935238', '#d98951', '#673020', '#381e19'],
  steel = ['#17171f', '#584e50', '#bcb0a0', '#695354', '#31252b'],
  gold = ['#663216', '#ffce6b', '#d58b37', '#8b471d']
// 上身、发带、颈部和髋关节分时发力。靴底始终支撑在地面。
// 局部坐标：面向左侧，右手在远侧执锤，左手在近侧持钳。
// 关节曲线在 60 Hz 采样，横移、屈膝、腰部旋转、颈部点头、头巾摆动分别记录。
const torsoKeys = [
  [0, 0, 3, -0.092, -0.176, 0],
  [9, -14, 22, -0.129, -0.18, -0.045],
  [22, 19, -5, 0.016, -0.168, -0.035],
  [29, 32, -16, 0.057, -0.18, 0.017],
  [34, 31, -15, 0.047, -0.17, 0.07],
  [39, -4, 6, -0.096, -0.085, 0.083],
  [44, -32, 35, -0.18, -0.111, 0.008],
  [47, -37, 44, -0.201, -0.14, -0.103],
  [52, -29, 31, -0.171, -0.14, -0.118],
  [60, -8, 13, -0.096, -0.132, 0.026],
  [69, 14, -6, 0.008, -0.144, 0.047],
  [74, 13, -4, 0.002, -0.149, 0.049],
  [80, -13, 19, -0.121, -0.088, 0.045],
  [84, -30, 36, -0.192, -0.105, -0.052],
  [87, -36, 44, -0.2, -0.135, -0.121],
  [95, -20, 21, -0.126, -0.134, -0.03],
  [100, -18, 20, -0.136, -0.124, 0.063],
  [105, -23, 25, -0.148, -0.15, 0.032],
  [117, 18, -9, 0.032, -0.157, 0.027],
  [128, 45, -27, 0.093, -0.21, 0.038],
  [135, 43, -29, 0.091, -0.2, 0.073],
  [140, 26, -18, 0.04, -0.161, 0.103],
  [145, -16, 19, -0.123, -0.08, 0.088],
  [150, -45, 48, -0.211, -0.091, -0.059],
  [154, -48, 60, -0.221, -0.16, -0.176],
  [160, -41, 46, -0.184, -0.15, -0.092],
  [171, -13, 17, -0.118, -0.152, 0.042],
  [182, 5, 0, -0.065, -0.199, -0.034],
  [199, -7, 10, -0.091, -0.203, 0.008],
  [213, 1, -2, -0.068, -0.174, 0.039],
  [228, 0, 3, -0.092, -0.176, 0],
]
// 相同锤柄长度、不同起势幅度。肘的抬升早于腕、腕早于锤头，接触后先承重再弹起。
// 时间、上臂抬角、前臂抬角、锤柄仰角。角度以水平向左为零。
const cast = [
  [0, -37, -16, 44],
  [8, -42, -24, 30],
  [16, -35, -6, 48],
  [22, -26, 20, 75],
  [29, -14, 42, 101],
  [34, -10, 45, 109],
  [36, -9, 43, 109],
  [38, -18, 29, 100],
  [40, -29, 11, 83],
  [42, -40, -10, 54],
  [43, -43, -21, 32],
  [44, -40, -34, 7],
  [46, -40, -34, 7],
  [49, -37, -25, 25],
  [53, -33, -17, 36],
  [57, -35, -20, 31],
  [62, -26, 0, 51],
  [69, -22, 28, 88],
  [73, -16, 31, 94],
  [76, -13, 29, 92],
  [79, -23, 13, 74],
  [81, -34, -2, 57],
  [83, -43, -20, 28],
  [84, -40, -32, 7],
  [86, -40, -32, 7],
  [89, -36, -20, 29],
  [93, -33, -16, 36],
  [100, -34, -19, 32],
  [105, -38, -21, 31],
  [111, -33, -2, 53],
  [119, -28, 27, 83],
  [126, -21, 48, 107],
  [132, -15, 56, 118],
  [137, -12, 57, 121],
  [140, -8, 54, 120],
  [143, -9, 41, 110],
  [145, -17, 26, 98],
  [147, -28, 7, 73],
  [148, -34, -6, 56],
  [149, -38, -19, 35],
  [150, -40, -33, 7],
  [153, -40, -33, 7],
  [156, -30, -20, 29],
  [160, -27, -10, 44],
  [166, -33, -15, 37],
  [173, -32, 1, 58],
  [183, -31, 18, 76],
  [192, -31, 19, 79],
  [201, -33, 11, 72],
  [213, -36, -6, 56],
  [228, -37, -16, 44],
]
// 送坯、抬坯、验刃。绕同一销轴作刚体转动，钳嘴咬住的坯尾全程保持厚度。
const stockKeys = [
  [0, 1, 0, 0],
  [9, -9, 0, 0],
  [31, 0, 0, 0],
  [46, 0, 0, 0],
  [54, 8, -8, 0.007],
  [62, 53, -13, 0.014],
  [72, 75, 0, 0],
  [86, 75, 0, 0],
  [94, 62, -8, 0.01],
  [106, -10, -15, 0.015],
  [125, -25, 0, 0],
  [153, -25, 0, 0],
  [164, -24, -4, 0.003],
  [176, -22, -53, 0.046],
  [185, -16, -87, 0.084],
  [192, -8, -94, 0.093],
  [199, 6, -80, 0.064],
  [209, 12, -29, 0.019],
  [219, 3, 0, 0],
  [228, 1, 0, 0],
]
const hits = [44, 84, 150],
  slagY = 988,
  armLength = 226,
  foreLength = 268,
  shaft = 322,
  face = 127,
  rad = Math.PI / 180
const step = (p, a, r) => local(p, a, -r, 0)
// 三次落点固定。接触后肘部吸收惯性，肩仍跟随躯干；掌、柄和锤头在停顿期保持静止。
const locks = hits.map((t, i) => {
  const [dx, dy, a] = track(t, torsoKeys),
    shoulder = local(v(511 + dx, 774 + dy), a, -93, -242)
  const alpha = track(t, cast)[1] * rad
  const y = slagY - face + shaft * Math.sin(7 * rad)
  const beta = Math.asin((shoulder.y - y - foreLength * Math.sin(alpha)) / armLength)
  const anchor = step(step(shoulder, beta, armLength), alpha, foreLength)
  return { t, until: t + (i === 2 ? 3 : 2), anchor, beta }
})
function solve(shoulder, anchor) {
  const d = sub(shoulder, anchor),
    r = len(d),
    phi = -Math.acos(
      Math.max(-1, Math.min(1, (r * r - armLength ** 2 - foreLength ** 2) / (2 * armLength * foreLength))),
    )
  const upper = arg(d) + Math.atan2(foreLength * Math.sin(phi), armLength + foreLength * Math.cos(phi))
  return [upper, upper - phi]
}
function socket(t) {
  const [x, y, a] = track(t, torsoKeys)
  return local(v(511 + x, 774 + y), a, -93, -242)
}
const arcs = cast.map(([t, e, u, h]) => {
  const lock = locks.find((l) => t === l.t || t === l.until)
  return lock ? [t, ...solve(socket(t), lock.anchor), 7 * rad] : [t, e * rad, u * rad, h * rad]
})
// 肩先启动，用更长的弧线完成末段加速。触砧时刻和停锤时长不受调速影响。
function swingTime(t) {
  for (const [i, l] of locks.entries()) {
    const d = l.t - t
    if (d > 0 && d < 18) return t + [0.268, 0.205, 0.248][i] * d * smooth((18 - d) / 11)
    const u = t - l.until
    if (u > 0 && u < 7) return t - 0.3 * u * (1 - smooth(u / 7))
  }
  return t
}
const toolAngle = 0.365
function pose(t) {
  const clock = t
  t = swingTime(t)
  const [dx, dy, a, nod, drag] = track(t, torsoKeys)
  const [shift, lift, pitch] = track(t, stockKeys)
  const tilt = toolAngle - pitch
  const hip = v(511 + dx, 774 + dy),
    root = (x, y) => local(hip, a, x - 511, y - 774)
  const shoulder = socket(t),
    lock = locks.find((l) => t >= l.t && t <= l.until)
  const [e, u, h] = lock ? [...solve(shoulder, lock.anchor), 7 * rad] : track(t, arcs)
  const elbow = step(shoulder, e, armLength),
    palm = step(elbow, u, foreLength)
  const wrist = step(palm, u, -82),
    hammer = step(palm, h, shaft)
  const pivot = v(82 + shift, slagY + 28 + lift)
  const hold = step(pivot, -tilt, -353)
  const near = root(727, 555)
  // 肘朝外且略低，近臂在景深方向有缩短，掌根按肘到手心的轴回退。
  const ne = joint(near, hold, 254, 300, 0.92)
  const na = arg(sub(ne, hold))
  const nw = local(hold, na, 81, 0)
  return {
    t: clock,
    heat: Math.max(...hits.map((f) => (clock < f ? 0 : Math.exp(-(clock - f) / 5)))),
    pitch,
    dx,
    dy,
    hip,
    a,
    nod,
    drag,
    theta: h,
    root,
    palm,
    pivot,
    hold,
    hammer,
    tilt,
    wrist,
    shoulder,
    elbow,
    near,
    ne,
    na,
    nw,
    u,
  }
}
function lower(m) {
  const { hip, dx, dy, a, drag } = m
  oval(536, 1325, 427, 59, '#10090991')
  c.save()
  c.translate(0, 1345)
  c.transform(1, 0, -dx / 571, (571 - dy) / 571, 0, 0)
  c.translate(0, -1345)
  part('M224 1380V992H792V1380Z', [224, 990, 578, 384])
  c.restore()
  at(hip, a * 0.4, () => {
    c.translate(-511, -774)
    part('M252 958L354 786L382 760H681L719 799L800 965L722 1087H297Z', [245, 753, 562, 340])
  })
}
function eyes(t) {
  // 迎接碎屑时短暂眯眼。眼睑随头部变化，不在屏幕上单独移动。
  const blink = Math.max(
    ...[
      [45, 3.9, 0.83],
      [85, 3.3, 0.61],
      [151, 4.65, 0.98],
      [206, 4.3, 1],
    ].map(([k, d, amp]) => amp * smooth(1 - Math.abs(t - k) / d)),
  )
  const inspect = smooth((t - 167) / 16) * (1 - smooth((t - 199) / 18))
  const look = 4.8 + 1.35 * Math.cos((3 * TAU * t) / N) - inspect * 2
  const gaze = track(t, [
    [0, -0.4],
    [44, -0.5],
    [77, -2],
    [89, -1.9],
    [126, 1],
    [150, 1],
    [171, 1],
    [185, -6],
    [200, 3.4],
    [219, -0.4],
    [228, -0.4],
  ])[0]
  for (const [x, y, w, h] of [
    [424, 337, 17, 21],
    [508, 337, 31, 22.5],
  ]) {
    at(v(x, y), 0, () => {
      const shade = grad(0, -23, 0, 27, '#cd854f', '#fac286', '#ffd3a4')
      oval(1, 1, w + 4, h + 5, shade)
      const k = Math.max(0.015, 1 - 0.99 * blink)
      c.translate(0, blink * 6)
      c.scale(1, k)
      oval(0, 0, w, h, '#ffead0')
      c.save()
      c.beginPath()
      c.ellipse(0, 0, w, h, 0, 0, TAU)
      c.clip()
      const z = x > 450 ? -7 + gaze : -2 + gaze * 0.67
      oval(z, look, w * 0.53, h * 0.89, grad(z, -18, z, 25, '#201310', '#38221c', '#5e3625'))
      oval(z - 1, look - 3, 6, 11, '#1e1310')
      oval(z - 3, look - 8, 2.7, 4, '#fffaf1')
      c.restore()
      line('M' + [-w, -5] + 'Q' + [-w * 0.82, -h * 1.23, -2, -h] + 'Q' + [w * 0.86, -h, w, -6], '#301a11', 5)
    })
    if (blink > 0.23)
      line(
        'M' + [x - w + 1, y - 4 + blink * 8] + 'q' + [w, -(1 - blink) * 28 - 4, 2 * w - 1, 0],
        '#48221b',
        6 * blink,
      )
  }
}

function body(m) {
  const { hip, a, nod, drag } = m
  at(hip, a, () => {
    c.translate(-511, -774)
    pen(
      'M487 407Q554 337 640 370L663 439L540 534Z',
      grad(556, 384, 599, 489, '#75412b', '#bf7145', '#ffca89'),
      ink,
      8,
    )
    // 胸背和围裙，腰带随骨盆倾斜。
    pen('M404 496L474 455L679 447L744 513L691 739L655 777H376Z', '#26304c')
    part(
      'M406 562L425 516L451 492L501 455L660 423L720 452L774 473L740 635L689 697L705 750L677 805H366L380 710L406 649Z',
      [346, 413, 437, 399],
    )
    part(
      'M348 762L386 736L530 738L630 715L700 729L704 785L683 833L690 972L610 1032L520 948L543 816L357 816Z',
      [341, 707, 369, 327],
    )
    at(v(550, 439), nod, () => {
      c.translate(-550, -439)
      at(v(697, 235), drag, () => {
        c.translate(-697, -235)
        part('M657 148L776 185L900 202L920 405H705L644 256Z', [650, 140, 267, 276])
      })
      part(
        'M365 0H771L769 158L707 191L736 244L731 317L718 396Q699 435 661 428L650 416L621 409L619 443Q575 460 477 497L391 462L370 453Z',
        [357, 0, 418, 507],
      )
      eyes(m.t)
      // 热坯的反光压在颊面和胡须下方，眉眼轮廓保留。
      glow(451, 419, 150, 98, '#ff7621', 0.045 + 0.13 * m.heat)
    })
  })
}
function joint(a, b, u, f, flex = 1) {
  const d = sub(b, a),
    l = Math.max(1, len(d)),
    n = mul(d, 1 / l)
  const k = Math.min(0.68 * l, Math.max(0.32 * l, (l * l + u * u - f * f) / (2 * l)))
  const offset = Math.sqrt(Math.max(0, u * u - k * k)) * flex
  return plus(a, plus(mul(n, k), mul(v(n.y, -n.x), offset)))
}
// 肩、肘的轮廓共用关节点。上臂在袖中，袖口斜切覆盖肘部。
function arm(s, e, w, near) {
  const d = sub(e, s),
    f = sub(w, e)
  const turn = arg(d)
  at(s, turn, () => {
    c.scale(len(d) / 250, near ? 1 : 0.94)
    pen(
      'M-65 -52Q-25 -97 37 -102Q124 -106 160 -92Q217 -96 240 -63Q271 -33 247 48Q221 95 136 90Q54 113 -19 95Q-91 76 -65 -52Z',
      grad(-18, -108, -10, 109, '#15172b', '#2d3557', '#384571', '#4b5886', '#282b49'),
    )
    pen('M-52 42 Q18 73 61 59 Q30 79 -23 71 Q24 83 89 67Q51 91 4 90Q-37 84 -52 42Z', '#8594c244', null)
    line('M-48 58Q-13 85 44 71M171 41Q114 68 91 62', '#a0aedd42', 6)
    pen('M-13 -66Q43 -52 84 -88Q80 -66 42 -54Q57 -53 75 -50Q19 -42 -13 -66', '#212643a6', null)
    pen('M139 58Q122 22 97 14Q129 14 142 33L164 -57L173 58Z', '#22213c96', null)
    if (near) line('M-55 58Q-76 8 -52 -47Q-9 -98 57 -94', '#292538', 7)
  })
  at(e, arg(f), () => {
    c.scale(len(f) / 205, near ? 1 : 0.94)
    pen(
      'M-73 -42Q-38 -91 47 -81Q123 -73 182 -58L212 -55Q229 -1 208 52Q124 67 59 77Q-23 97 -60 52Q-86 21 -73 -42Z',
      grad(2, -85, -6, 77, '#8b4830', '#ca7746', '#f6b472', '#ffd099', '#da9052'),
    )
    line('M8 53 Q63 68 111 48', '#ffe7bd9a', 9)
    line('M19 -57 Q62 -66 111 -53', '#78381660', 7)
    // 棕革腕甲从袖口外逐渐收窄，掌根不再跟着工具轴旋转。
    pen(
      'M107 -63Q111 -84 137 -74L203 -62Q221 -19 209 57Q155 73 107 71Q126 1 107 -63Z',
      grad(0, -76, 5, 74, '#3b1f19', '#6b3520', '#975539', '#ad7049', '#52281e'),
    )
    line('M144 -70Q166 -40 144 67M170 -61Q196 -9 175 55', '#402114', 6)
    line('M155 -65Q174 -31 156 54 M190 -50Q202 18 183 55', '#dd976052', 6)
  })
  at(s, turn, () => {
    c.scale(len(d) / 250, near ? 1 : 0.95)
    pen(
      'M143 -89Q156 -111 188 -97Q225 -107 247 -80Q277 -14 246 80Q241 107 206 98Q142 115 127 84Q155 -14 143 -89Z',
      grad(0, -107, 0, 111, '#835f47', '#c79770', '#f4d1aa', '#fff2d9', '#d9b695'),
    )
    pen('M187 -92Q218 -35 179 93Q198 8 187 -92', '#916449', null)
    line('M159 -79 Q181 -11 145 73M208 -57 Q235 18 201 74', '#fff3dd98', 10)
    line('M211 88 Q244 30 241 -49', '#a7795544', 8)
  })
}
function hammer(m) {
  at(m.palm, m.theta, () => {
    const tilt = m.u - m.theta
    // 右手掌根承住锤柄，四指从外侧卷回，拇指压在靠锤头的食指上。
    at(v(0, 0), tilt, () => {
      pen(
        'M100 -50Q72 -62 37 -63Q-48 -83 -59 -24Q-70 36 -8 42L91 50Q80 -11 100 -50Z',
        grad(0, -81, 0, 87, '#9b5233', '#dc824b', '#ffc381', '#ed9450'),
      )
    })
    pen(
      'M-346 -21 L-252 -27Q-112 -20 82 -28Q108 -29 113 -12L113 16Q108 32 86 31Q-110 20 -294 32L-346 20Z',
      grad(0, -29, 0, 33, '#4c2117', '#935022', '#d9843e', '#fabc6a', '#9d5427', '#53281c'),
      ink,
      8,
    )
    for (let i = 0; i < 8; i++) {
      let y = -18 + i * 5
      line(
        'M-327 ' + y + ' q45 ' + ((i % 3) * 5 - 6) + ' 95 0 t82 2 l90 -2',
        i % 2 ? '#55251591' : '#ffbd6877',
        2,
      )
    }
    oval(102, 1, 12, 27, '#73432a', ink, 4)
    for (let x of [-224, -209, 87])
      pen('M' + x + ' -27 l12 -1 v57 l-11 1Z', grad(0, -25, 0, 31, ...gold), ink, 4)
    at(v(-shaft, 0), -7 * rad, () => {
      // 两个锤面均与榫眼轴垂直，受力面与铁坯上表面相切。
      pen(
        'M-78 -114L56 -114L66 -63L94 -33L94 48L69 82L68 109H-81L-67 66L-77 -53Z',
        grad(-78, 0, 93, 0, '#171419', '#5c5054', '#4b4344', '#241e26', '#625356'),
        ink,
        9,
      )
      pen('M-77 -72L-47 -62L-44 76L-78 91Z', grad(-85, 28, -40, 28, '#b6a59b', '#8e7870', '#d4b998'), ink, 4)
      line('M-56 -67L-51 75', '#d7ccc388', 5)
      line('M-32 -54H50L61 -36 M-31 55H45L60 40', '#9e7760', 5)
      line('M-33 -40l8 1M63 -15l5 4M-26 41l14 -2M34 41l8 -5', '#ecd8be6d', 3)
      pen('M-34 0 L3 -38L42 0L3 37Z', grad(-28, -12, 38, 14, ...gold), ink, 6)
      pen('M-16 0 L2 -20 L23 0L2 17Z', '#44271e', ink, 4)
      for (let sign of [-1, 1]) {
        c.save()
        c.scale(1, sign)
        pen(
          'M-77 69L72 69L84 112L76 123H-83L-93 114Z',
          grad(-93, 0, 88, 0, '#655457', '#e2d3b8', '#706565', '#afa49b', '#615053'),
          ink,
          8,
        )
        line('M-86 110H75', '#e0c49b', 4)
        line('M-59 79L-64 104 M25 83L18 99', '#f4f1e58f', 4)
        c.restore()
      }
      const close = smooth(1 - (slagY - m.hammer.y - face) / 395)
      line('M-82 119H74', 'rgba(255,181,77,' + 0.91 * close + ')', 6)
      glow(-1, 128, 135, 81, '#ff8023', close * 0.29 + m.heat * 0.25)
    })
    // 四指间的遮挡线沿握杆横向排列，靠杆尾的小指短一节。
    pen(
      'M-70 13Q-69 -20 -42 -19Q-26 -35 -7 -23Q5 -34 22 -20Q54 -30 63 -2L62 25Q57 48 31 51Q24 64 -5 59Q-26 66 -40 58Q-67 58 -70 13Z',
      grad(-4, -30, 0, 62, '#ffd29f', '#f8b778', '#ed9c5b', '#ab5737'),
      ink,
      8,
    )
    for (let i = 0; i < 3; i++) {
      let x = -33 + i * 32,
        y = i === 1 ? -22 : -17
      line('M' + x + ' ' + y + 'q-9 11 -4 41q1 13 -7 21', '#8a452c', 5)
      line('M' + (x + 10) + ' ' + (y + 8) + 'q-7 9 -4 24', '#fff1bb99', 6)
    }
    pen(
      'M-22 -59Q-43 -73 -67 -54Q-82 -45 -85 -15Q-81 10 -67 21Q-42 25 -36 5L-35 -12Q-19 -28 0 -30',
      grad(-80, -43, -23, 8, '#fab470', '#ffdaab', '#e68a52'),
      '#5b2d1d',
      6,
    )
    line('M-70 -28Q-72 -2 -57 2', '#fff5ccaa', 5)
    pen('M-72 -15Q-61 -25 -48 -19L-48 -3Q-55 7 -65 1Q-71 -5 -72 -15Z', '#ffd1a7ab', '#c1814f', 2.7)
    line('M-52 27q6 4 11 0M-22 22q9 6 15 1M13 25q5 4 10 0M42 18l9 -2', '#b2693e9a', 3)
    glow(-30, 37, 97, 70, '#ff6d17', 0.19 * m.heat)
  })
}
function tongs(m) {
  at(m.pivot, m.pitch, () => {
    // 钳嘴上下紧贴坯料，两根钳柄由同一铆钉铰接。
    for (let k of [-1, 1]) {
      const h = (x, y) => Object.values(local(v(0, 0), -toolAngle, x, y))
      const d =
        'M' +
        h(413, k * 21) +
        'Q' +
        [...h(294, k * 21), ...h(121, k * 32)] +
        'Q' +
        [...h(71, k * 35), 0, 0] +
        'Q' +
        [-39, -k * 31, -66, -k * 39] +
        'H-105'
      line(d, ink, 35)
      line(d, '#45383d', 25)
      line(d, grad(-74, 0, 370, -160, '#d58546', '#977660', '#d2bba2', '#74625c', '#423339'), 12)
      c.save()
      c.translate(0, -5)
      line(d, '#fbdaaa85', 3.8)
      c.restore()
      c.save()
      c.scale(1, k)
      pen('M-58 28L-131 28L-121 51L-62 51L-43 40Z', grad(-20, 21, -20, 46, ...steel), ink, 6)
      line('M-113 38L-67 38', '#deab69', 5)
      line('M-117 31H-65', '#ff9956', 4)
      line('M-107 36l3 6M-94 36l3 7M-80 36l3 7', '#66351da0', 3)
      c.restore()
    }
    oval(0, 0, 39, 39, grad(0, -42, 0, 43, ...steel), ink, 8)
    oval(0, 0, 21, 21, grad(0, -19, 0, 23, ...gold), ink, 5)
    line('M-11 -7q6 -9 16 -6', '#fff3b8', 4)
    line('M-6 8l12 -14', '#945528', 4)
  })
}
function grip(m) {
  // 近侧是左手手背。虎口朝钳嘴，拇指在另一侧托住钳柄。
  at(m.hold, m.na * 0.67 - m.tilt * 0.33, () => {
    pen(
      'M-16 -46Q-51 -80 -77 -59Q-91 -40 -74 -8L-33 -18Z',
      grad(0, -70, 0, -17, '#ffcf8a', '#b56035'),
      ink,
      7,
    )
    pen(
      'M82 -53Q58 -61 30 -74Q-2 -90 -33 -75Q-75 -64 -82 -29Q-85 3 -71 33Q-64 52 -51 49Q-33 72 -11 59Q9 74 27 60Q49 68 64 44Q69 34 89 36',
      grad(-32, -77, 7, 70, '#f09a57', '#ffd09a', '#f6b873', '#cf7646', '#91412b'),
      ink,
      8,
    )
    pen('M-65 -16Q-42 -27 -14 -16L42 -17Q48 -10 25 -12Q-14 -17 -56 -5Z', '#ffcf8a88', null)
    for (let j = 0; j < 3; j++) {
      let x = -51 + j * 37,
        y = j === 0 ? 46 : 58
      line('M' + x + ' ' + y + 'q-9 -13 -4 -42', '#8c482b', 5)
      line('M' + (x + 10) + ' ' + (y - 25) + 'q-5 -18 2 -31', '#ffe5b885', 5)
    }
    line('M-67 -30Q-63 -44 -44 -44 M-25 -56Q-9 -62 3 -56M24 -50l12 3', '#ffecbdab', 7)
    line('M68 -42Q42 -45 23 -32M67 -6Q44 -21 23 -10', '#c3774794', 4)
    line('M-66 9l9 -3M-37 12l10 -3M0 15l9 -2M38 15l8 -2', '#b96f425c', 3)
    glow(-49, 25, 100, 64, '#ff9a29', 0.082 + 0.09 * m.heat)
  })
}

const strikes = locks.map((l) => step(l.anchor, 7 * rad, shaft).x)
// 表层氧化皮按铁坯坐标分布。落锤时受力区变亮并剥落，在验刃时逐渐冷却。
const flecks = (() => {
  const r = seed(5329)
  return Array.from({ length: 87 }, () => ({
    x: -613 + 478 * r(),
    y: -20 + r() * 41,
    w: r() * 11 + 2,
    h: 1 + r() * 4,
  }))
})()
function metal(m) {
  const { t, pitch, pivot } = m
  const inspect = smooth((t - 163) / 19) * (1 - smooth((t - 200) / 24))
  const hot = hits.map((start, i) => ({
    x: strikes[i] - 82 - track(start, stockKeys)[0],
    intensity: t < start ? 0 : Math.exp(-(t - start) / 20),
  }))
  const light = hot.reduce((s, v) => s + v.intensity, 0)
  const rise = slagY + 28 - pivot.y
  // 钢坯离砧时投影变宽、亮斑变暗。
  oval(pivot.x - 380, 1042, 303, 7 + rise * 0.094, 'rgba(34,9,5,' + (0.49 - rise * 0.004) + ')')
  glow(pivot.x - 366, 1046, 437, 82, '#ff5510', 0.45 - 0.32 * inspect + 0.05 * light)
  at(pivot, pitch, () => {
    const spine = -9 - 10 * inspect
    const outline = 'M-61 -28L-613 -28Q-628 -27 -654 -17L-719 7L-625 28H-61Z'
    pen(
      outline,
      grad(0, -28, 0, 28, '#b5380d', '#ed5715', '#ff982b', '#ffba48', '#ff6d20', '#a52d14'),
      '#692317',
      4,
    )
    c.save()
    c.clip(new Path2D(outline))
    pen(
      'M-711 6L-626 -28H-70V' + spine + 'L-622 ' + spine + 'Z',
      grad(-606, 0, -103, 0, '#fdaf33', '#ffe58e', '#ffd058', '#e26e25', '#a53c18'),
      null,
    )
    pen('M-718 6L-622 12L-76 11V31H-649Z', grad(0, 9, 0, 30, '#f28122', '#bb3b0c', '#731d0b'), null)
    pen(
      'M-678 21L-578 11L-288 9L-169 2L-60 -17V38H-645Z',
      grad(-662, 0, -70, 0, '#ad220e1c', '#bc2f161a', '#65192470', '#481f20c8'),
      null,
    )
    for (const f of flecks) {
      const k = Math.max(...hot.map((z) => z.intensity * clamp(1 - Math.abs(f.x - z.x) / 149)))
      c.globalAlpha = 0.62 * (1 - k)
      pen(
        'M' + [f.x, f.y] + 'l' + [f.w, -f.h] + 'l' + [1, f.h] + 'l' + [-f.w * 0.72, f.h * 0.3] + 'Z',
        f.y > 9 ? '#651a1280' : '#ad351c78',
        null,
      )
    }
    c.globalAlpha = 1
    glow(-405, -5, 294, 50, '#ff710b', 0.54 - 0.29 * inspect)
    for (const z of hot) {
      if (z.intensity < 0.01) continue
      glow(z.x, -11, 166, 58, '#ffb12f', z.intensity)
      glow(z.x, -22, 120, 17, '#fff9b6', z.intensity)
    }
    line(
      'M-704 5L-620 ' + spine + 'L-106 ' + spine,
      grad(-704, 0, -106, 0, '#ffc74f', '#fff1a0', '#fff7a9', '#ea8524'),
      3.8,
    )
    line('M-707 8L-624 21L-110 21', '#ffad46aa', 2.8)
    line('M-675 -9L-617 -24H-118', '#ffe597', 4)
    // 微微抬刃验光时才出现窄亮边，过半程后消退。
    const shimmer = smooth((t - 176) / 24)
    if (shimmer > 0 && shimmer < 1) {
      const x = lerp(-803, -56, shimmer)
      glow(x, -16, 149, 53, '#ffeba8', 0.57 * Math.sin(shimmer * Math.PI))
      glow(x, -20, 90, 10, '#fffcce', 0.88 * Math.sin(shimmer * Math.PI))
    }
    c.restore()
    glow(-394, -13, 341, 63, '#ff750d', 0.43 - 0.24 * inspect + 0.08 * light)
    glow(-424, -22, 240, 20, '#ffd63e', 0.2 + 0.25 * light)
  })
}
// 刃面余热，高温空气只在铁坯上方淡淡上升。
function air(m) {
  const inspect = smooth((m.t - 160) / 16) * (1 - smooth((m.t - 201) / 24))
  for (let j = 0; j < 4; j++) {
    const f = ((m.t * (2 + (j % 2))) / N + 0.193 * j) % 1
    const x = -224 - j * 110
    const { x: X, y: Y } = local(m.pivot, m.pitch, x, -31)
    const a = f * TAU,
      y = Y - 98 * f
    const w = 6 + 10 * f + 5 * Math.cos(j * 3.7)
    const d = 13 * Math.sin(a + j * 3.2)
    const shape =
      'M' +
      [X + d, y] +
      'q' +
      [22, -41, -2, -71] +
      't' +
      [w, -79] +
      'q' +
      [-19, 29, 1, 66] +
      'q' +
      [27, 52, -w + 1, 84] +
      'Z'
    c.save()
    c.globalAlpha = Math.sin(Math.PI * f) * (0.024 + 0.073 * inspect)
    pen(shape, grad(0, y, 0, y - 145, '#ffba7340', '#ffdeb4', '#e9ddc300'), null)
    c.restore()
  }
}
function work() {
  pen(
    'M-581 1068Q-579 967 -20 1019 L-30 1310 Q-276 1417 -568 1313Z',
    grad(-589, 1105, -25, 1080, '#331817', '#854326', '#ae6235', '#74351c', '#451b14', '#211116'),
  )
  for (let i = 0; i < 20; i++) {
    const x = -308 + 255 * Math.sin(i * 0.161 - 1.52)
    line('M' + x + ' 1074l-7 255', '#341812', 10)
    line('M' + (x + 8) + ' 1093l-5 244', '#ce7d47', 3)
    for (let j = 1; j < 5; j++) line('M' + (x + j * 7) + ' 1130q6 51 -1 139', '#4822149b', 3)
  }
  oval(-296, 1045, 290, 62, '#9a5632', ink, 10)
  for (let q of [1095, 1251])
    at(v(-300, q), 0, () => {
      pen('M-286 0Q-86 74 283 0L282 76Q-37 152 -289 75Z', grad(-275, 0, 284, 0, ...steel), ink, 9)
      line('M-279 10Q-56 84 274 7', '#e8ab68', 6)
      for (let i = -2; i <= 2; i++) {
        const x = i * 108,
          y = 69 - i * i * 5
        oval(x, y, 16, 23, grad(x, y - 17, x, y + 16, ...gold), ink, 4)
      }
    })
  pen(
    'M-459 873L-65 875Q-206 987 -67 1021L-47 1064Q-247 1111 -533 1071L-510 1020Q-375 976 -459 873Z',
    grad(-527, 0, -52, 23, '#3c3339', '#746064', '#36303b', '#201e26', '#635352'),
    ink,
    13,
  )
  line('M-506 1023Q-299 1057 -78 1020', '#c8823f', 13)
  pen(
    'M-725 804L111 785L78 910L-444 951Q-608 944 -725 804Z',
    grad(-277, 801, -266, 953, '#b07a57', '#514044', '#312934', '#262130'),
    ink,
    12,
  )
  pen(
    'M-730 796L-478 762L28 747L116 783L35 826L-440 844Z',
    grad(-272, 748, -263, 846, '#4a3537', '#886053', '#b59a80', '#fad392'),
    ink,
    9,
  )
  line('M-689 814L-440 851L37 831L107 795', '#eac298', 7)
  line('M37 839L12 906L-448 942', '#514552', 6)
  line('M-620 821l87 11M-574 835l23 3M-402 854l204 -6M-101 842l41 -2', '#ffdda676', 4)
  line('M-597 852l22 15M-579 848l13 9M-514 876l34 5M-101 863l13 -12M-119 866l6 -9', '#e0b58860', 4)
  line('M-394 1042Q-317 1050 -165 1033', '#e8a25988', 6)
  for (let x of [-449, -55]) {
    oval(x, 892 - x * 0.061, 17, 15, grad(x, 872 - x * 0.061, x, 901 - x * 0.061, ...gold), ink, 6)
  }
  at(v(-261, 948), -0.044, () => {
    c.scale(0.88, 1.24)
    pen('M-72 -34L0 -80L72 -34L57 24L0 60L-57 24Z', grad(0, -72, 0, 55, ...gold), ink, 9)
    pen('M-48 -26L0 -58L48 -26L39 12L0 42L-39 12Z', '#5d2417', ink, 6)
    pen('M-21 9Q-43 -9 -17 -23L-12 -11Q2 -8 2 -42Q34 -17 23 8L3 23Z', '#f5ad42', null)
  })
}
// 独立预演场景。背景为静态景片，保留火口和砧面作为两个主要光源。
function seed(x) {
  return () => {
    x = (1664525 * x + 1013904223) >>> 0
    return x / 4294967296
  }
}
function box(x, y, w, h, fill) {
  c.fillStyle = fill
  c.fillRect(x, y, w, h)
}
function environment() {
  const rnd = seed(852)
  box(-ox, -oy, W, H, grad(-300, -250, 8, 1270, '#151c28', '#33414b', '#654532', '#371917'))
  // 木墙与汉式棂窗。
  box(-ox, -oy, W, 909, grad(-258, -oy, -292, 673, '#172632', '#252531', '#472928', '#37221d'))
  for (let x = -490; x < 1130; x += 139) {
    box(x, -oy, 130, 1096, grad(x, -oy, x + 40, 924, '#161c24', '#2a2630', '#402928', '#2f1b1c'))
    for (let k = 0; k < 10; k++) {
      let a = x + 6 + rnd() * 100
      line(
        'M' + [a, -270] + 'q' + [rnd() * 26 - 13, 342, 2, 768],
        k % 3 ? '#25191b5d' : '#60443433',
        2 + rnd() * 5,
      )
    }
  }
  for (let base of [-347, 212, 771]) {
    box(base - 21, -300, 473, 480, '#120f16')
    box(base, -300, 427, 454, grad(base, -254, base + 128, 154, '#112735', '#32586a', '#5f8083'))
    pen('M' + [base, 89] + 'l65 -68 71 44 100 -116 72 59 44 -47 75 70 v119 h-427Z', '#20354299', null)
    for (let x = base; x < base + 408; x += 72) {
      box(x, -270, 12, 427, '#171a21')
      for (let y = -237; y < 140; y += 138) {
        line('M' + [x + 6, y] + 'l34 36 34 -36 m-68 68l34 -32 34 32', '#171a21', 10)
      }
    }
    for (let y of [-170, -102, -31, 35, 105, 145]) box(base, y, 428, 10, '#141820')
    box(base - 28, 161, 486, 25, '#1e161a')
    box(base - 29, 156, 480, 8, '#604539')
  }
  for (let x of [-456, 118, 684]) {
    box(x, -310, 96, 1230, grad(x, 0, x + 95, 0, '#1e1316', '#543631', '#291b20', '#130f15'))
    for (let y of [115, 205, 653]) {
      box(x - 10, y, 118, 35, grad(x, 0, x + 108, 0, '#201416', '#674539', '#1a1316'))
      line('M' + [x - 8, y] + 'l114 0', '#9f6f49', 5)
      for (let dx of [16, 82]) oval(x + dx, y + 14, 7, 8, '#835335', '#1b1416', 4)
    }
  }
  // 工作台、旧料、墙边兵器。
  box(-760, 686, 1900, 338, grad(0, 686, 0, 1024, '#442822', '#22161a'))
  for (let i = 0; i < 35; i++) {
    let x = -462 + rnd() * 1500
    let h = 58 + rnd() * 112
    box(x, 714 - h, 38 + rnd() * 146, h, grad(x, 722 - h, x, 719, '#533b32', '#29181e'))
  }
  box(-782, 736, 1970, 51, '#1c1419')
  line('M-783 739H1071', '#74402a', 10)
  for (let x of [823, 874, 931, 1000]) {
    at(v(x, 950), 0.038 + (0.5 - rnd()) * 0.224, () => {
      line('M0 40V-497', '#1c1010', 33)
      line('M-6 40V-497', '#694029', 12)
      pen(
        'M-14 -487L-41 -542L-5 -690L37 -548L14 -487Z',
        grad(-38, -590, 44, -590, '#17131a', '#57504c', '#2a2a31'),
        ink,
        6,
      )
      box(-18, -490, 36, 30, '#76503b')
    })
  }
  box(-ox, 998, W, 449, grad(-112, 980, -82, 1458, '#31201f', '#53352b', '#251719'))
  for (let k = 0; k < 6; k++) {
    const y = 1004 + Math.pow(k, 1.35) * 49
    line('M' + [-ox, y] + 'l2080 35', '#1e1416', 5)
    for (let j = 0; j < 18; j++) {
      let x = -1070 + rnd() * 2070
      line(
        'M' + [x, y + 12 + rnd() * 45] + 'q83 -6 140 3t88 2',
        j % 4 ? '#24141642' : '#d0703320',
        1 + rnd() * 4,
      )
    }
  }
  for (let x = -1300; x <= 1100; x += 360) line('M' + [x, 999] + 'l' + [(x - 280) * 0.42, 565], '#140f13', 7)
  for (let base of [-556, 942]) {
    for (let j = 0; j < 8; j++) {
      let y = -251 + j * 46
      oval(base, y, 12 + (j % 2) * 4, 27, '#1a1114', '#0e0e11', 7)
      oval(base, y, 6, 18, '#382526')
      line('M' + [base - 9, y - 15] + 'l-1 20', '#815744', 4)
    }
  }
  // 石砌炉墙。
  for (let k = 0; k < 12; k++)
    for (let i = 0; i < 4; i++) {
      const x = -1360 + (k % 2) * 113 + 201 * i,
        y = -283 + k * 114
      if (x > -625) continue
      pen(
        'M' + [x, y] + 'l184 -4 10 11 -3 89 -16 10 -170 -3 -11 -15Z',
        grad(x, y, x + 35, y + 106, '#493033', '#3e2626', '#28191d'),
        '#1f1418',
        7,
      )
      line('M' + [x + 12, y + 7] + 'l169 -3', '#8f5b4052', 6)
    }
  pen(
    'M-1110 837V425Q-1090 231 -932 224Q-705 215 -681 475L-679 839Z',
    grad(-871, 251, -871, 829, '#221012', '#641709', '#c54410', '#e95f13'),
    '#170f11',
    33,
  )
  for (let i = 0; i < 11; i++) {
    const a = Math.PI + (i * Math.PI) / 11
    at(v(-928 + 285 * Math.cos(a), 478 + 285 * Math.sin(a)), a + Math.PI / 2, () => {
      pen(
        'M-40 -62H44L29 66H-32Z',
        grad(0, -61, 0, 66, '#372027', '#704033', '#a4502d', '#f89035'),
        '#271515',
        7,
      )
      line('M-25 52H28', '#fa9c45', 6)
    })
  }
  for (let k = 0; k < 3; k++)
    for (let x of [-1218, -656])
      box(x - 55, 465 + 105 * k, 123, 100, grad(x - 56, 0, x + 67, 0, '#ed7931', '#6e3022', '#352125'))
  box(-1100, 813, 609, 216, grad(-790, 810, -790, 1029, '#72361f', '#26191b', '#37221f'))
  box(-1100, 814, 653, 72, '#3e2927')
  box(-1100, 814, 646, 13, '#95502e')
  box(-1090, 892, 611, 12, '#221418')
  for (let i = 0; i < 34; i++) {
    let x = -1062 + rnd() * 459,
      y = 811 - rnd() * 28
    at(v(x, y), rnd() * 0.7, () =>
      pen(
        'M-35 7L-32 -14L-12 -26L30 -21L42 7L26 21H-17Z',
        grad(0, -26, 0, 24, '#a84721', '#38191c', '#160f14'),
        '#30141a',
        4,
      ),
    )
  }
  box(-ox, -oy, W, H, '#130d1838')
  glow(-920, 652, 685, 846, '#fa5a0d', 0.27)
  glow(666, 24, 770, 640, '#356490', 0.13)
  const shade = c.createRadialGradient(-3, 531, 509, -3, 540, 1421)
  shade.addColorStop(0, '#0c081100')
  shade.addColorStop(1, '#0e0815ae')
  box(-ox, -oy, W, H, shade)
}
function flame(t) {
  const z = (TAU * t) / N
  const flicker = 0.75 + 0.13 * Math.sin(21 * z) + 0.12 * Math.cos(37 * z)
  glow(-917, 693, 496, 476, '#ff5e08', 0.51 * flicker)
  for (let j = 0; j < 3; j++)
    for (let i = 0; i < 8; i++) {
      const x = -1107 + i * 48 + (i % 2) * 7,
        phase = z * (6 + (i % 3)) + i * 2 + j * 0.8
      const y = 727 + Math.sin(phase) * 18
      const h = (213 + 68 * Math.cos(phase) + 62 * Math.cos(z * 9 + i)) * (1 - j * 0.25)
      const bend = 39 * Math.sin(phase)
      at(v(x, y), 0, () => {
        const color = grad(
          0,
          31,
          0,
          -h,
          ...[
            ['#ff930c', '#fc5116', '#b7220e60'],
            ['#ffbf18', '#ff8d0b', '#ff671580'],
            ['#ffe896', '#ffd14b', '#ffb02380'],
          ][j],
        )
        pen(
          'M-42 0Q-70 ' +
            [-h * 0.26, -49, -h * 0.48] +
            'Q-41 ' +
            [-h * 0.36, -29, -h * 0.29] +
            'Q' +
            [17, -h * 0.42, bend, -h] +
            'C' +
            [bend + 58, -h * 0.5, 54, -h * 0.28, 48, -3] +
            'Q13 50 -42 0Z',
          color,
          null,
        )
      })
    }
  glow(-952, 687, 406, 212, '#f86006', 0.59 * flicker)
  glow(-890, 1110, 683, 181, '#d34804', 0.19 * flicker)
  for (let i = 0; i < 49; i++) {
    const f = ((t / N) * ((i % 3) + 2) + i * 0.61803) % 1
    const x = -1097 + ((i * 73) % 397) + 38 * Math.sin(f * 8 + i),
      y = 773 - 642 * f
    line('M' + [x, y] + 'l4 ' + (4 + (i % 8)), 'rgba(255,175,60,' + 0.92 * (1 - f) + ')', 2 + (i % 4))
  }
}
const sprays = hits.map((frame, i) => {
  let r = seed(581 + 292 * i)
  return Array.from({ length: [75, 56, 108][i] }, (_, j) => {
    const sign = r() < 0.6 ? -1 : 1,
      a = (0.06 + r() * 1.45) * (j % 7 === 0 ? 1.19 : 1),
      speed = (275 + r() ** 1.3 * 1116) * [1, 0.87, 1.19][i]
    return {
      vx: sign * Math.cos(a) * speed * (sign < 0 ? 1 : 0.72),
      vy: -Math.sin(a) * speed * (sign < 0 ? 1.09 : 0.84),
      dx: sign * (j % 4 === 0 ? r() * 58 : 51 + r() * 33),
      dt: j % 4 === 0 ? 0.039 + 0.033 * r() : r() * 0.018,
      life: 0.09 + r() * 0.43,
      size: 2 + r() * 3.5,
      tail: 0.004 + r() * 0.027,
      gravity: 920 + r() * 1333,
    }
  })
})
// 从两侧剥落的氧化皮先落砧，再按很小的恢复系数弹起。
const flakes = hits.map((_, i) => {
  const r = seed(97 + 19 * i)
  return Array.from({ length: [12, 9, 19][i] }, (_, j) => {
    const sign = j % 2 ? 1 : -1
    return {
      dx: sign * (50 + 32 * r()),
      vx: sign * (125 + r() * 430),
      speed: 170 + 375 * r(),
      w: 2 + r() * 4,
      spin: (r() - 0.5) * 47,
      dt: 0.05 * r(),
    }
  })
})
function rebound(i, age, x) {
  const g = 3540
  for (const f of flakes[i]) {
    let u = age - f.dt
    if (u < 0) continue
    const fall = (f.speed + Math.sqrt(f.speed ** 2 + 2 * g * 66)) / g
    const z = Math.max(0, u - fall),
      v = 0.32 * (g * fall - f.speed)
    const X = x + f.dx + f.vx * (u - z) + 0.51 * f.vx * z
    const bounced = X > -736 && X < 9
    const Y =
      slagY + (z > 0 && bounced ? 66 + Math.min(0, -v * z + 0.5 * g * z * z) : -f.speed * u + 0.5 * g * u * u)
    const k = clamp((0.58 - u) / 0.22)
    if (k <= 0 || Y > 1368) continue
    at({ x: X, y: Y }, f.spin * (u - Math.max(0, z - (2 * v) / g)), () => {
      c.globalAlpha = 0.89 * k
      const col = u < 0.09 ? '#ffce43' : u < 0.18 ? '#f97922' : u < 0.29 ? '#8b371f' : '#362129'
      pen(
        'M' +
          [-f.w, 0] +
          'l' +
          [f.w, -f.w * 0.68] +
          'l' +
          [1.49 * f.w, f.w * 0.73] +
          'l' +
          [-f.w, f.w * 0.69] +
          'Z',
        col,
        null,
      )
    })
  }
}
function sparks(t) {
  for (let i = 0; i < hits.length; i++) {
    const age = (t - hits[i]) / 60
    if (age < 0 || age > 0.64) continue
    const o = step(locks[i].anchor, 7 * rad, shaft),
      fade = Math.exp(-age * 18)
    glow(o.x, slagY, 563, 226, '#ff7612', 0.56 * fade)
    glow(o.x, slagY, 311, 49, '#fff486', 0.65 * fade)
    glow(273, 695, 831, 815, '#ff6913', 0.14 * fade)
    rebound(i, age, o.x)
    for (let bit of sprays[i]) {
      const a = age - bit.dt
      if (a <= 0 || a >= bit.life) continue
      const fly = (u) => v(o.x + bit.dx + bit.vx * u, slagY - 2 + bit.vy * u + bit.gravity * u * u)
      const p = fly(a),
        q = fly(Math.max(0, a - bit.tail))
      if (p.y > slagY + 13 && p.x > -794 && p.x < 50) continue
      const energy = 1 - a / bit.life
      c.save()
      c.globalAlpha = energy ** 0.64
      c.globalCompositeOperation = 'lighter'
      line('M' + [p.x, p.y] + 'L' + [q.x, q.y], '#ed5f0d', bit.size * 1.7)
      line('M' + [p.x, p.y] + 'L' + [q.x, q.y], energy > 0.58 ? '#ffe882' : '#ffab32', bit.size * 0.85)
      c.restore()
    }
  }
}
let grain
// 在各个骨段的局部空间给布、铁、皮革上色。纹理随物体走，不在屏幕坐标抖动。
function threads() {
  const tile = createCanvas(256, 256),
    g = tile.getContext('2d'),
    rnd = seed(4193)
  for (let i = 0; i < 12400; i++) {
    let a = rnd() * 256,
      b = rnd() * 256
    g.fillStyle = rnd() > 0.49 ? '#ffdfa816' : '#3318211a'
    g.fillRect(a, b, 1 + rnd() * 3, 1 + rnd() * 3)
  }
  for (let j = 0; j < 850; j++) {
    g.strokeStyle = rnd() > 0.46 ? '#ffd0960d' : '#2e0d160e'
    g.beginPath()
    g.lineWidth = 1 + rnd() * 4
    const a = 256 * rnd(),
      b = 256 * rnd()
    g.moveTo(a, b)
    g.lineTo(a + 6 + rnd() * 13, b - 5 - rnd() * 11)
    g.stroke()
  }
  return main.getContext('2d').createPattern(tile, 'repeat')
}
function init() {
  c = scene.getContext('2d')
  begin()
  environment()
  grain = threads()
}
function begin() {
  c.setTransform(ratio, 0, 0, ratio, ox * ratio, oy * ratio)
  c.lineJoin = c.lineCap = 'round'
  c.imageSmoothingQuality = 'high'
}
function frame(t, ambient = t) {
  c = main.getContext('2d')
  c.setTransform(1, 0, 0, 1, 0, 0)
  c.drawImage(scene, 0, 0)
  begin()
  const m = pose(t)
  flame(ambient)
  oval(-340, 1350, 469, 49, '#10080599')
  lower(m)
  arm(m.shoulder, m.elbow, m.wrist, false)
  body(m)
  at(v(-54, 578), 0, () => {
    c.scale(1.04, 0.572)
    work()
  })
  glow(-314, 1058, 524, 119, '#e9530e', 0.17)
  metal(m)
  air(m)
  tongs(m)
  arm(m.near, m.ne, m.nw, true)
  grip(m)
  swing(m)
  glow(m.pivot.x - 395, m.pivot.y - 18, 355, 69, '#ff680e', 0.17)
  glow(210, m.pivot.y - 82, 450, 289, '#fa5a04', 0.13)
  sparks(t)
}
function audit() {
  const check = require('node:assert/strict')
  const close = (a, b, eps = 1e-6) => check(Math.abs(a - b) < eps, [a, b].join('/'))
  let angleMin = 180,
    angleMax = 0,
    nearest = Infinity,
    handMin = Infinity,
    maxWrist = 0,
    peak = 0,
    minTip = Infinity
  // 每 1/4 帧核对刚性长度、左右手、击打面和接触锁定。
  for (let n = 0; n <= N * 4; n++) {
    const t = n / 4,
      m = pose(t)
    const a = 180 - (m.u - arg(sub(m.shoulder, m.elbow))) / rad
    const b = 180 + (arg(sub(m.near, m.ne)) - m.na) / rad
    const tilt = m.theta - 7 * rad
    const contactY = m.hammer.y + face * Math.cos(tilt)
    angleMin = Math.min(angleMin, a, b)
    angleMax = Math.max(angleMax, a, b)
    check(a > 75 && a < 178 && b > 75 && b < 178, '肘关节超限 ' + t)
    check(m.theta - m.u > 30 * rad && m.theta - m.u < 77 * rad, '右腕方向 ' + t)
    maxWrist = Math.max(maxWrist, Math.abs(m.na + m.tilt) / rad)
    peak = Math.max(peak, len(sub(m.hammer, pose(t - 1).hammer)))
    check(Math.abs(m.na + m.tilt) < 12 * rad, '左腕方向 ' + t)
    close(len(sub(m.palm, m.hammer)), shaft)
    close(len(sub(m.elbow, m.shoulder)), armLength)
    close(len(sub(m.elbow, m.palm)), foreLength)
    close(len(sub(m.hold, m.pivot)), 353)
    // 在铁坯的局部坐标检查两个端面和两侧突角，验刃时坯料相对地面存在倾角。
    const inStock = (p) => rot(sub(p, m.pivot), -m.pitch)
    for (const side of [-1, 1]) {
      for (const [x, y] of [
        [-83, 127],
        [76, 127],
        [-97, 114],
        [88, 114],
      ]) {
        const q = inStock(local(m.hammer, tilt, x, side * y))
        check(q.y <= -28 + 1e-6, '锤角进入铁坯 ' + t)
      }
      const edge = local(m.pivot, m.pitch, -99, side * 28)
      const jaw = local(m.pivot, -m.tilt, ...Object.values(rot(v(-99, side * 28), toolAngle)))
      close(len(sub(edge, jaw)), 0)
      const p = local(m.hold, -m.tilt, 60, side * 21)
      const end = rot(sub(p, m.hold), -(m.na * 0.67 - m.tilt * 0.33))
      minTip = Math.min(minTip, 75 - Math.abs(end.x), 40 - Math.abs(end.y))
    }
    check(local(m.pivot, m.pitch, -61, 28).y <= slagY + 56 + 1e-6, '坯尾入砧 ' + t)
    check(m.hammer.y - 130 > -oy, '锤头出界 ' + t)
    const lock = locks.find((l) => t >= l.t && t <= l.until)
    if (lock) {
      close(contactY, slagY)
      close(m.pitch, 0)
      close(m.pivot.y - 28, slagY)
      close(m.palm.x, lock.anchor.x)
      close(tilt, 0)
      check(m.hammer.x - 84 > m.pivot.x - 628 && m.hammer.x + 84 < m.pivot.x - 131)
    }
    const p = local(m.palm, m.theta, 112, 0)
    nearest = Math.min(nearest, len(sub(p, m.pivot)) - 30 - 39)
    handMin = Math.min(handMin, len(sub(m.hold, m.palm)))
  }
  check(nearest > 0)
  check(minTip > 0, '钳柄伸出握区')
  check(peak < 200, '挥锤每帧移动过大')
  for (const k of ['palm', 'hold', 'hammer', 'elbow', 'wrist', 'shoulder', 'pivot', 'ne', 'hip']) {
    close(len(sub(pose(0)[k], pose(N)[k])), 0)
  }
  console.log('检查通过。时长 ' + N / FPS + ' 秒，' + N + ' 帧动作，' + (4 * N + 1) + ' 个采样点。')
  console.log(
    '触砧区间（从 0 计） ' +
      locks.map((l) => l.t + '–' + l.until).join('、') +
      '。各段保持锤面高度及水平落点不变。',
  )
  console.log(
    '投影肘角 ' +
      angleMin.toFixed(1) +
      '°–' +
      angleMax.toFixed(1) +
      '°。柄尾到钳轴净距最小 ' +
      nearest.toFixed(1) +
      '，双手中心最近 ' +
      handMin.toFixed(1) +
      '（模型坐标）。',
  )
  console.log(
    '左手腕前臂与钳柄轴线最大投影夹角 ' +
      maxWrist.toFixed(1) +
      '°。锤头一帧内最大位移约 ' +
      peak.toFixed(1) +
      '。',
  )
  console.log('检查锤头的上下端面及侧角，钳口相对坯尾的位置已锁定，柄尾位于握区。')
  console.log('按四分之一帧间隔取样，刚性长度、肘腕方向、平面接触、首尾握点均通过约束检查。')
}
// 只在挥锤速度足够高时给锤和右手作快门积分。主体按当前时刻合成，触砧不带拖影。
const trail = createCanvas(width, height),
  paint = trail.getContext('2d')
const exposure = createCanvas(width, height),
  accum = exposure.getContext('2d')
function swing(m) {
  const t = m.t,
    speed = len(sub(m.hammer, pose(t - 0.55).hammer))
  if (speed < 18 || locks.some((l) => t >= l.t && t <= l.until)) return hammer(m)
  const count = Math.min(9, Math.ceil(speed / 13) + 1)
  const duration = 0.22 * smooth(speed / 58)
  const g = c
  accum.clearRect(0, 0, width, height)
  accum.globalCompositeOperation = 'lighter'
  for (let i = 0; i < count; i++) {
    const f = i / (count - 1)
    c = paint
    c.setTransform(1, 0, 0, 1, 0, 0)
    c.clearRect(0, 0, width, height)
    begin()
    hammer(pose(t - duration * (1 - f)))
    accum.globalAlpha = (0.35 + 1.3 * f) / count
    accum.drawImage(trail, 0, 0)
  }
  c = g
  c.save()
  c.setTransform(1, 0, 0, 1, 0, 0)
  c.drawImage(exposure, 0, 0)
  c.restore()
}
function sample(t) {
  frame(t)
  return main
}
;(async () => {
  const args = process.argv.slice(2)
  if (args[0] === '--check') return audit()
  skin = await loadImage(path.join(__dirname, '铁匠正面.png'))
  init()
  // 商店待机只在起手附近呼吸，炉火独立循环。缩略图与演出采用同一副骨架。
  if (['--game', '--idle'].includes(args[0])) {
    const atlas = createCanvas(6 * 440, 6 * 352)
    const g = atlas.getContext('2d')
    g.imageSmoothingQuality = 'high'
    for (let i = 0; i < 36; i++) {
      const t = i * N / 36
      frame(1.8 - 1.8 * Math.cos(t * TAU / N), t)
      g.drawImage(main, (i % 6) * 440, Math.floor(i / 6) * 352, 440, 352)
    }
    const file = path.resolve(__dirname, '../../../资源/铁匠/idle.webp')
    fs.writeFileSync(file, atlas.toBuffer('image/webp', 90))
    if (args[0] === '--idle') return
  }
  if (args[0] === '--game') {
    if (ratio !== 0.5) throw new Error('主线资源按 1040 × 832 导出，请取消 RATIO。')
    const target = path.resolve(__dirname, '../../../资源/铁匠/forge')
    fs.mkdirSync(target, { recursive: true })
    for (let n = 0; n < N; n++) {
      const pixel = sample(n)
      const name = String(n).padStart(3, '0') + '.webp'
      fs.writeFileSync(path.join(target, name), pixel.toBuffer('image/webp', 93))
    }
    return
  }
  const frames = args.map(Number)
  if (frames.length) {
    for (const n of frames) {
      const image = sample(n)
      fs.writeFileSync(path.join(out, 'key' + n + '.png'), image.toBuffer('image/png'))
    }
    return
  }
  const rate = +(process.env.FPS || FPS)
  for (let i = 0; i < Math.round((N * rate) / FPS); i++) {
    const buf = Buffer.from(sample((i * FPS) / rate).data())
    if (!process.stdout.write(buf)) await new Promise((ok) => process.stdout.once('drain', ok))
  }
})().catch((e) => {
  console.error(e)
  process.exit(1)
})
