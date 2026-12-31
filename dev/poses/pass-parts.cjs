// 虎牢关两幅透明原画以原始像素定位。喊杀格以眉眼和耳根对齐待机格，嘴部留出张口空间。
const { loadImage } = require('@napi-rs/canvas')
const path = require('node:path')
const generals = require('./generals.js')
const officers = {
  // 原画横向范围、上下格的纵向起点、缩放、颈部相对裁片左上角的偏移、甲胄中间色
  gongsun_zan: { x: 38,  w: 344, rows: [16, 412], scale: .251, neck: [44, 72], dye: [26, 108, 115], blade: 'spear' },
  tao_qian:    { sheet: '陶谦原画.png', x: 240, pitch: 813, w: 452, rows: [0, 0], height: 455, scale: .256, neck: [61, 90], dye: [49, 85, 150] },
  wei_xu:      { x: 810, w: 355, rows: [17, 414], scale: .307, neck: [56, 89], dye: [50, 111, 80] },
  li_su:       { sheet: '李肃原画.png', x: 0, pitch: 887, w: 887, rows: [0, 0], height: 887, scale: .125, neck: [61, 91], dye: [95, 116, 46] },
  song_xian:   { x: 1200,w: 352, rows: [16, 414], scale: .307, neck: [57, 91], dye: [39, 124, 133] },
  hou_cheng:   { x: 1598,w: 340, rows: [16, 413], scale: .266, neck: [49, 71], dye: [51, 68, 158], blade: 'ji' },
}

for (const [id,g] of Object.entries(generals)) {
  if (g.index == null) continue
  officers[id] = {sheet:'群英/'+Math.floor(g.index/15)+'.png', dye:g.dye, blade:g.blade}
}

// 装备按握点拆分成单独关节。枪刃在原画中朝上，装配时对准枪杆。
function equip(g, sheet, box, origin, grip, scale, angle = 0) {
  const [x, y, w, h] = box
  g.save()
  g.translate(...grip)
  g.rotate(angle)
  g.scale(scale, scale)
  g.drawImage(sheet, x, y, w, h, x - origin[0], y - origin[1], w, h)
  g.restore()
}

function cloth(g, name, dye, whiteHorse) {
  const pixels = g.getImageData(0, 0, 256, 256)
  const data = pixels.data
  const coat = whiteHorse && /马|腿/.test(name)
  for (let i = 0; i < data.length; i += 4) {
    if (!data[i + 3]) continue
    const r = data[i], v = data[i + 1], b = data[i + 2]
    // 只替换原甲的紫绢，暗色描边、金属包边和高光保留原画的明暗。
    if (b > v * 1.14 && b > 44 && b > r * .72) {
      const light = (r + v + b) / 300
      for (let k = 0; k < 3; k++) data[i + k] = dye[k] * light + Math.max(0, light - 1.2) * 130
    } else if (coat && r > 58 && v > 37 && b < r && (v < 103 || b > v * .55) && v > r * .43) {
      const light = Math.min(251, r * 1.06 + 30)
      data[i] = light - 9
      data[i + 1] = light
      data[i + 2] = light + 14
    }
  }
  g.putImageData(pixels, 0, 0)
}

module.exports = async function prepare(only) {
  const sheets = new Map(), expressions = new Map()
  for (const [id, { sheet = '虎牢关五将原画.png' }] of Object.entries(officers)) {
    if (only && !only.has(id)) continue
    if (!sheets.has(sheet)) sheets.set(sheet, await loadImage(path.join(__dirname, sheet)))
  }
  const gear = await require('./arsenal.cjs')('arms')
  const robe = await loadImage(path.join(__dirname,'陶谦原画.png'))
  const arms = await loadImage(path.join(__dirname, '虎牢关五将兵器.png'))
  return (id, name, g) => {
    if (!generals[id]?.rig) return
    if (!officers[id]) throw Error(id + ' 缺少专属头脸原画定位')
    const { x: start, pitch = 0, w, rows, scale, neck, dye, blade, height = 378, sheet = '虎牢关五将原画.png' } = officers[id]
    const cell = generals[id].index
    const white = generals[id].whiteHorse
    const rider = generals[id].rig === 'lancer'
    if (generals[id].rig === 'tablet' && (name === '躯干' || name === '宽袖')) {
      g.clearRect(0, 0, 256, 256)
      g.imageSmoothingQuality = 'high'
      if (name === '躯干') equip(g, robe, [230,456,530,431], [495,670], [111,160], .286)
      else equip(g, robe, [1040,472,477,415], [1420,557], [150,135], .206)
      if (cell != null) {
        const raw=g.getImageData(0,0,256,256), d=raw.data
        for(let i=0;i<d.length;i+=4) if(d[i+2]>d[i]*1.25 && d[i+2]>48) {
          const light=d[i+2]/145
          for(let j=0;j<3;j++) d[i+j]=dye[j]*light+Math.max(0,light-1.1)*94
        }
        g.putImageData(raw,0,0)
      }
      return
    }
    if (!['头脸', '喊杀', '弓臂', '箭囊', '玉笏', '枪头'].includes(name)) {
      cloth(g, name, dye, white)
      return
    }
    g.clearRect(0, 0, 256, 256)
    g.imageSmoothingQuality = 'high'
    if (name === '头脸' || name === '喊杀') {
      const faces = sheets.get(sheet)
      const index = Number(name === '喊杀')
      if (cell != null) {
        if (!expressions.has(id)) expressions.set(id,
          require('./heads.cjs').pair(faces,cell%15*2,rider,id==='taishi_ci'))
        expressions.get(id)[index](g)
        return
      }
      const x = start + index * pitch, y = rows[index]
      const h = height
      const [cx, cy] = rider ? [118, 81] : [129, 102]
      const left = cx - neck[0], top = cy - neck[1]
      if (!(x >= 0 && y >= 0 && w > 0 && h > 0 && scale > 0 && x + w <= faces.width &&
          y + h <= faces.height && left >= 0 && top >= 0 && left + w*scale <= 256 && top + h*scale <= 256))
        throw Error(id + name + ' 裁片超出原画或目标画布')
      g.drawImage(faces, x, y, w, h, left, top, w * scale, h * scale)
    } else if (name === '弓臂') {
      equip(g, arms, [120, 0, 260, 710], [314, 350], [153, 128], .196)
    } else if (name === '箭囊') {
      equip(g, arms, [920, 40, 296, 630], [1066, 360], [80, 132], .166)
    } else if (name === '玉笏') {
      if (cell != null) {
        const kind = generals[id].tablet
        const [x,y,gripX,gripY] = [[0,0,223,348],[444,0,586,358],[888,0,1109,330],
          [1331,0,1546,298],[0,444,222,793]][kind]
        equip(g,gear,[x,y,442,442],[gripX,gripY],[128,128],kind===3?.19:.158,Math.PI/2)
        return
      }
      equip(g, arms, [535, 40, 211, 650], [640, 458], [128, 128], .146, Math.PI / 2)
    } else {
      if (!['spear', 'ji'].includes(blade)) throw Error(id + ' 需要指定枪刃')
      if (generals[id].axe) {
        equip(g,gear,[444,444,442,442],[724,792],[186,115],.185,Math.atan2(64,6))
        return
      }
      if (generals[id].glaive) {
        equip(g,gear,[1331,444,442,442],[1536,851],[186,115],.149,Math.atan2(64,6)-.30)
        return
      }
      const box = blade === 'spear' ? [1390, 12, 211, 688] : [1780, 12, 340, 688]
      const socket = blade === 'spear' ? [1490, 495] : [1890, 495]
      equip(g, arms, box, socket, [186, 115], .139, Math.atan2(64, 6))
    }
  }
}
