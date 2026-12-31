// 从正式图集或内存中的候选图集制作同尺度样张。只有显式 --apply 才更新项目资源。
const fs = require('node:fs')
const path = require('node:path')
const { createCanvas, loadImage, GlobalFonts } = require('@napi-rs/canvas')
const { body, split, folder } = require('./split.cjs')
const cels = require('./cels.cjs')
const generals = require('./generals.js')
const { mounted, riderScale } = require('./render.cjs')
const root = path.resolve(__dirname, '../..')
const file = process.env.SHIN_REVIEW_PAGE || path.join(root, 'artifacts/武将造型对照.png')
const pending = new Map()
const read = name => pending.get(name) ?? fs.readFileSync(name)
const sheets = { ...generals,
  guan:require('./guan.cjs'),
  zhang:{name:'张飞',title:'丈八破阵',release:.48,recover:.85,life:1.18},
  liu:{name:'刘备',title:'仁心',release:.66,recover:1.22,life:1.48},
  hua:{name:'华雄',title:'裂关斩',release:.49,recover:1.15,life:1.4},
}
const refs = ['zhang_liao', 'zhang_he', 'lu_bu']

// 造型设计在注册骨架之前进行。按命令行顺序保留人物身份，风格母图单独导出。
async function references(ids) {
  if (!ids.length) throw Error('请按立绘排列顺序给出武将编号')
  const source = path.join(root, '资源')
  const sheet = createCanvas(240 * ids.length, 240)
  const g = sheet.getContext('2d')
  for (const [i, id] of ids.entries()) {
    if (!/^[a-z0-9_]+$/.test(id)) throw Error('无效武将编号 ' + id)
    const key = path.join(source, 'base/gfx/face_numbers', id + '.txt')
    const no = fs.readFileSync(key, 'utf8').trim().padStart(3, '0')
    if (!/^\d+$/.test(no)) throw Error(id + ' 缺少立绘编号')
    const face = await loadImage(path.join(source,'core/gfx/portraits/remaster_b/full', no + '.webp'))
    g.drawImage(face, 0, 0, face.width, face.width, i * 240, 0, 240, 240)
    console.log(i + 1, id, no)
  }
  const src = await loadImage(path.join(source, 'core/gfx/remaster/units/named/officers.webp'))
  const style = createCanvas(src.width, src.height)
  style.getContext('2d').drawImage(src,0,0)
  fs.mkdirSync(path.dirname(file), { recursive: true })
  for (const [name, canvas] of [['武将画风参考', style], ['武将立绘参考', sheet]]) {
    const out = path.join(path.dirname(file), name + '.png')
    fs.writeFileSync(out, canvas.toBuffer('image/png'))
    console.log(out)
  }
}

// 读取实际传给战场的 PNG。大图按同一脚底放置，小图统一每格 64 像素。
async function page(ids, references) {
  GlobalFonts.registerFromPath(path.join(root, '资源/字体/NotoSansSC-Medium.ttf'), 'Review')
  const rows = [...ids, ...references]
  const h = 180, width = 1300
  const canvas = createCanvas(width, 122 + h * rows.length + 26)
  const g = canvas.getContext('2d')
  const rect = (x,y,w,h,c) => { g.fillStyle = c; g.fillRect(x,y,w,h) }
  const text = (str,x,y,size,c,align='center') => {
    g.fillStyle = c; g.font = size + 'px Review'; g.textAlign = align
    g.fillText(str,x,y)
  }
  const ink = '#1e3635', gold = '#e3bd78', paper = '#f4ecd9'
  rect(0, 0, width, canvas.height, ink)
  text('武将造型对照', 38, 53, 32, paper, 'left')
  text('新英杰传    /    战场动作', width-38, 49, 19, gold, 'right')
  rect(36, 72, width-72, 1, '#977f53')
  const cols = [98, 278, 456, 663, 888, 1112, 1244]
  ;['武将', '常态', '喊杀', '待机', '出手', '收势 · 镜像', '小图'].forEach((s,i) => text(s,cols[i],105,18,gold))
  const scratch = createCanvas(256,256).getContext('2d')
  const faces = new Map()
  for (const [n, id] of rows.entries()) {
    const def = sheets[id], top = 122 + n * h, center = top + h / 2
    const ref = references.includes(id)
    rect(0,top,width,h,ref ? '#d8e1d9' : n % 2 ? '#eae0c9' : paper)
    rect(28,top,width-56,1,'#bdb39a')
    if (ref) rect(0,top,6,h,'#589284')
    text(def.name, cols[0], center - 7, 27, ink)
    text(ref ? '原画参照' : def.title, cols[0], center + 25, 17, ref ? '#346b5b' : '#885831')
    // 整身原画要从实际图集放大表情，旧的分层头脸只适用于拼装角色。
    const full = cels.read(id+'_battle', pending.has(path.join(root,'资源/三英',id+'_battle.png')))
    const parts = body[id]
    if (!full) for (const [i, part] of ['头脸','喊杀'].entries()) {
      if (!parts[part]) throw Error(id + ' 缺少表情 ' + part)
      const raw = read(path.join(folder, id, part + '.png'))
      const img = await loadImage(raw)
      if (img.width !== 256 || img.height !== 256) throw Error(id + part + ' 部件应为 256 × 256')
      scratch.clearRect(0,0,256,256)
      scratch.drawImage(img,0,0)
      const pixels = scratch.getImageData(0,0,256,256).data
      let x0=256, y0=256, x1=0, y1=0
      for(let k=3;k<pixels.length;k+=4) {
        if (pixels[k]<10) continue
        const x=(k>>2)%256, y=k>>10
        x0=Math.min(x0,x); x1=Math.max(x1,x)
        y0=Math.min(y0,y); y1=Math.max(y1,y)
      }
      if (x1<=x0 || y1<=y0) throw Error(id + part + ' 为空')
      const same = [...faces].find(([,data]) => data.equals(Buffer.from(pixels.buffer)))
      if (same) throw Error(id + part + ' 与 ' + same[0] + ' 像素完全相同')
      faces.set(id + part, Buffer.from(pixels))
      const w=x1-x0+1, height=y1-y0+1
      g.drawImage(img,x0,y0,w,height,cols[i+1]-w*.63,center-height*.63,w*1.26,height*1.26)
    }
    const raw = read(path.join(root,'资源/三英',id+'_battle.png'))
    const sheet = await loadImage(raw)
    if (sheet.width !== 3072 || sheet.height !== 3744 || raw[24] !== 8 || raw[25] !== 6)
      throw Error(id + ' 图集应为 12 × 18 格的 8 位 RGBA PNG')
    const draw = (frame, x, scale, mirror = false) => {
      if (!Number.isInteger(frame) || frame < 0 || frame >= 216) throw Error(id + ' 预览帧无效')
      g.save()
      g.translate(x, center + 72 * scale)
      if (mounted.has(id)) scale *= riderScale
      g.scale(mirror ? -scale : scale, scale)
      g.drawImage(sheet, (frame%12)*256, Math.floor(frame/12)*208,256,208,-116,-188,256,208)
      g.restore()
    }
    const art = sec => {
      const i = Math.round(59 * sec / def.life)
      return def.cells ? def.cells[i] : 120 + i
    }
    if (full) {
      // 仁心的施术表情是闭眼祈愿，刘备的喊杀取普攻命中帧。
      for (const [i, frame] of [0, id === 'liu' ? 79 : art(def.release)].entries()) {
        const left = (frame % 12) * 256, y = Math.floor(frame / 12) * 208
        const x = i ? 126 : 116
        // 包括冠盔和肩颈。只在躯干附近找头顶，避免高举的枪尖改变取景。
        scratch.clearRect(0,0,256,208)
        scratch.drawImage(sheet,left,y,256,208,0,0,256,208)
        const rgba = scratch.getImageData(x-24,0,48,208).data
        let top = 0
        while (top < 48*208 && rgba[top*4+3] < 96) top++
        if (top === 48*208) throw Error(id+' 的表情预览为空')
        const sy = Math.min(116, Math.max(0, Math.floor(top/48)-6))
        g.drawImage(sheet,left+x-46,y+sy,92,92,cols[i+1]-82,center-82,164,164)
      }
    }
    draw(0,cols[3],.92)
    draw(art(def.release),cols[4]-12,.92)
    draw(art(def.recover),cols[5]+5,.92,true)
    draw(0,cols[6],.50)
  }
  fs.mkdirSync(path.dirname(file), { recursive: true })
  fs.writeFileSync(file,canvas.toBuffer('image/png'))
  console.log(file)
}

async function review(args) {
  if (args.includes("--ranks")) return require("./panoply.cjs").review(args)
  if (args[0] === '--refs') return references(args.slice(1))
  const apply = args.includes('--apply')
  const build = args.includes('--build') || apply
  const ids = new Set(args.filter(k => k !== '--apply' && k !== '--build'))
  if (build && ids.size === 0) throw Error('定向导出须指定武将编号，例如 --build song_xian')
  // 默认页保留原有两关的样张。整批群英分组检查，避免超出单张画布的高度限制。
  if (!ids.size) for (const [id,g] of Object.entries(generals)) if (g.rig && g.index == null) ids.add(id)
  for (const id of ids) {
    if (!Object.hasOwn(sheets,id) || !Object.hasOwn(body,id)) throw Error('没有登记武将或部件 ' + id)
  }
  let report
  if (build) {
    await split(ids, (name,data) => pending.set(name,data))
    report = await require('./render.cjs').render(ids, pending)
  }
  await page(ids, refs.filter(id => !ids.has(id)))
  if (!build) return
  if (apply && report.some(r=>r.drawings && !r.approved))
    throw Error('整身原画尚未复核，或图集、轨迹与已复核版本不同')
  if (!apply && process.env.SHIN_CEL_PREVIEW) {
    const out = path.resolve(process.env.SHIN_CEL_PREVIEW)
    fs.mkdirSync(out, {recursive:true})
    for (const [name, data] of pending)
      if (['tips.rs','mounts.rs'].includes(path.basename(name))) fs.writeFileSync(path.join(out,path.basename(name)), data)
  }
  const changed = [...pending].filter(([name,data]) =>
    !fs.existsSync(name) || !fs.readFileSync(name).equals(Buffer.from(data)))
  for (const [name, data] of changed) {
    console.log(apply ? '更新' : '拟更新', path.relative(root, name))
    if (!apply) continue
    fs.mkdirSync(path.dirname(name), { recursive: true })
    fs.writeFileSync(name, data)
  }
  console.log('定向构建', ids.size, '名武将，差异', changed.length, '个文件')
  if (process.env.SHIN_REVIEW_METRICS) {
    const result = { ids: [...ids], changed: changed.length, report }
    fs.writeFileSync(process.env.SHIN_REVIEW_METRICS, JSON.stringify(result))
  }
}
review(process.argv.slice(2)).catch(err => { console.error(err.message); process.exitCode = 1 })
