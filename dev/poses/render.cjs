const { createCanvas } = require('@napi-rs/canvas')
const generals = require('./generals.js')
const sundering = require('./guan.cjs')
// 单独绘制的六名骑将没有通用的 lancer 标记。这里记录原画本身，战场再按当前兵种选图。
const mounted = new Set(['guan','zhang','hua','cao_cao','zhang_he','lu_bu',
  ...Object.keys(generals).filter(id => generals[id].rig === 'lancer')])
const riderScale = 1.08
const checkJoints = require('./joints.cjs')
const cels = require('./cels.cjs')
const inlay = require('./inlay.cjs')
const { draw, load } = require('./paint.js')
const fs = require('node:fs'),
  path = require('node:path')
const output = (require.main === module && process.argv[2]) || path.resolve(__dirname, '../../资源/三英')
const W = 256,
  H = 208,
  cols = 12
const core = [
  ['idle', 36],
  ['walk', 36],
  ['attack', 24],
  ['hurt', 24],
  ['art', 60],
  ['fall', 36],
]
const overview = process.argv[3] && require.main === module ? createCanvas(7 * 230, (5 + Object.keys(generals).length) * 194) : createCanvas(1,1)
const ctx = overview.getContext('2d')
ctx.fillStyle = '#998066'
ctx.fillRect(0, 0, overview.width, overview.height)
const poses = createCanvas(2 * W, 2 * H),
  p = poses.getContext('2d')
const frame = createCanvas(W, H).getContext('2d')
// 复读整张图集，防止后续清画布时已提交的姿势也被替换成末帧。
function silhouette(data, offset = 0, stride = W) {
  let mark=0
  for(let y=0;y<H;y++) {
    const base=(offset + y*stride)*4+3
    for(let x=0;x<W;x++) mark=(Math.imul(31,mark)+data[base+x*4])|0
  }
  return mark
}
// 技能的出手、命中、音效与收招共用秒表。导出前拦截乱序、越界与收招过早。
function soundsFor(id,g) {
  if(g.index == null) return ['ready','wind','hit','return'].map(k=>id+'_'+k)
  // 起手、归位听兵器材质，出手、落点听实际战法。射手不再借用自带双箭的整段录音。
  const [ready,rest]={
    bow:['arrow_draw','song_xian_return'], tablet:['seal_focus','seal_close'],
    shield:['wei_xu_ready','wei_xu_return'], lancer:['zhang_he_ready','zhang_he_return'],
  }[g.rig]
  const [release,hit]={
    Dragon:['dragon_thrust','dragon_strike'], Slash:['blade_wind','blade_bite'],
    Twin:['twin_cut','blade_bite'], Thrust:['lance_wind','lance_bite'],
    Stampede:['stampede','gongsun_zan_hit'], Volley:['arrow_loose','arrow_bite'],
    Boulder:['stone_drop','stone_crush'], Banner:['morale_call','morale_rise'],
    Bless:['seal_cast','blessing'], Flare:['fire_spark','fire_roar'],
    Chain:['hex_cast','chain_bind'], Curse:['hex_cast','hex_bind'],
    Orbit:['array_open',g.ally?'array_heal':'array_break'],
    Ward:['morale_call',g.ally?'ward_lock':'ward_bash'],
  }[g.path]
  return [ready,release,hit,rest]
}
function timing() {
  const skills = {guan_yu: sundering, ...generals}
  for (const key of ['skill', 'form']) {
    const keys = Object.values(skills).map(g => g[key])
    if (keys.some(k => !k) || new Set(keys).size !== keys.length)
      throw Error('名将演出缺失或重复 ' + key)
  }
  const code = ['// 由 dev/poses/render.cjs 从 generals.js 导出。请勿手改。', 'use super::{Form, General};', '', '#[rustfmt::skip]', 'pub(super) const GENERALS: &[General] = &[']
  for (const [officer, g] of Object.entries(skills)) {
    const last = g.impact + g.spread * (g.index != null ? 2 : g.form === 'Command' ? Math.SQRT2 : 1)
    const times = [0, g.wind, g.release, g.impact, g.recover, g.life]
    const poses = g.cells ? times : [0, ...g.art.map(key => key[0]), g.life]
    const ordered = arr => arr.every((t, i) => Number.isFinite(t) && (!i || t > arr[i-1]))
    if (!ordered(times) || !ordered(poses) || !poses.includes(g.release) ||
        !Number.isFinite(g.spread) || g.spread < 0 || (g.form === 'Roar' && !g.spread) ||
        g.art?.some(row => row.length !== 4 || !row.every(Number.isFinite)) ||
        last >= g.recover || last + .59 > g.life) throw Error(officer + ' 技能时序错误')
    const seconds = key => g[key].toFixed(3)
    const sounds = soundsFor(officer,g).map(k=>JSON.stringify(k))
    code.push('    General {',
      `        officer: "${officer}", id: "${g.skill}", form: Form::${g.form},`,
      `        wind: ${seconds('wind')}, release: ${seconds('release')}, impact: ${seconds('impact')},`,
      `        spread: ${seconds('spread')}, recover: ${seconds('recover')}, life: ${seconds('life')},`,
      `        sounds: [${sounds.join(', ')}],`, '    },')
  }
  const roster = Object.values(generals).filter(g=>g.index != null)
  code.push('];', '', '#[rustfmt::skip]', 'pub(super) const ARTS: &[(super::Art, bool)] = &[')
  for(const g of roster) code.push('    (super::Art::'+g.path+', '+g.ally+'),')
  return [...code, '];', ''].join('\n')
}
async function render(only, pending) {
  const report = []
  const sheets = new Map()
  const mounts = {}
  const illustrated = {}
  const tracks = ['// 由 dev/poses/render.cjs 生成。技能每一帧的兵器尖端，以脚底为原点，单位为图集像素。']
  const timeline = timing()
  function track(key, tips) {
    if (tips.length !== 60) throw Error(key)
    const lines = Array.from({ length: 10 }, (_, i) => '    ' + tips.slice(i * 6, i * 6 + 6).join(', ') + ',')
    tracks.push('#[rustfmt::skip]',
      'pub(super) const ' + key.toUpperCase() + ': [[i16; 2]; 60] = [', ...lines, '];')
  }
  track('guan_strike', sundering.track.map(([x,y]) => '['+x+', '+y+']'))
  tracks.push('#[rustfmt::skip]', 'pub(super) const GUAN_STRIKE_CELLS: [usize; 60] = ['+sundering.cells.join(', ')+'];')
  await load(pending, only)
  for (const [id, actions] of [
    ['guan', core],
    ['zhang', core],
    ['hua', core],
    ['liu', core],
    ['liu', [['rally', 60]]],
    ...Object.keys(generals).map(id => [id, core]),
  ]) {
    const key = id + (actions === core ? '_battle' : '_rally'),
      rows = actions.reduce((n, a) => n + a[1], 0) / cols
    // 定向构建只重画点名的武将。其余人只计算共用轨迹表，保留已有图集。
    const selected = !only || only.has(id)
    const source = cels.read(key, selected)
    if (source) {
      const result = selected ? await cels.build(key, source, actions) : source
      illustrated[key] = result.track
      track(key, result.track.map(([x,y]) => '['+x+', '+y+']'))
      if(result.mounts) mounts[key]=result.mounts
      if (selected) {
        if (!pending && !result.report.approved) throw Error(key+' 原画尚未复核')
        sheets.set(key,result.png)
        if (require.main === module && process.argv[3]) {
          const image=await require('@napi-rs/canvas').loadImage(result.png)
          for (const [j, i] of [0,10,17,23,29,41,56].entries()) {
            const frame = actions===core ? i+120 : i
            ctx.drawImage(image, frame%12*W, Math.floor(frame/12)*H, W,H, j*230, report.length*194,230,187)
          }
        }
        report.push(result.report)
      }
      continue
    }
    const sheet = selected && createCanvas(W * cols, H * rows),
      s = selected && sheet.getContext('2d')
    const tips = []
    const expected = []
    let checked=0, gap=Infinity, issues=0, visible=1, overlap=Infinity
    const sample=checkJoints.overlap()
    let n = 0,
      bounds = [W, H, 0, 0]
    for (const [action, frames] of actions) {
      if (!selected && action !== 'art' && action !== 'rally') continue
      const stamps = new Set()
      for (let i = 0; i < frames; i++) {
        p.resetTransform()
        p.clearRect(0, 0, W * 2, H * 2)
        p.save()
        p.translate(116 * 2, 188 * 2)
        p.scale(1.12, 1.12)
        p.lineJoin = 'round'
        p.lineCap = 'round'
        let pose,neck
        const hands=selected && checkJoints.visibility()
        const inspect=rig=>{pose=rig}
        inspect.neck=(seat,jaw,width)=>{neck={seat,jaw,width}}
        inspect.layer=(ctx,part,img,pivot)=>{
          hands.layer(ctx,part,img,pivot)
          const coverage=sample(ctx,part,img,pivot)
          if (coverage==null)return
          overlap=Math.min(overlap,coverage)
          if (coverage<48) throw Error(id+' '+action+' 第 '+(i+1)+' 帧 '+part+' 掌根脱离袖口')
        }
        const tip = draw(p, id, action, i / (action === 'idle' || action === 'walk' ? frames : frames - 1),
          null,null,selected ? inspect : null,selected ? hands.watch : null)
        p.restore()
        const art = action === 'art' || action === 'rally'
        if (art) {
          const [tx, ty] = tip.map(v => Math.round(v * 0.56))
          if (!(tx >= -116 && tx < W - 116 && ty >= -188 && ty < H - 188))
            throw Error(`${key} 第 ${i + 1} 格兵器尖端越界`)
          tips.push(`[${tx}, ${ty}]`)
        }
        if (!selected) continue
        const x = (n % cols) * W,
          y = Math.floor(n / cols) * H
        const pixels = p.getImageData(0, 0, W * 2, H * 2).data
        // 拆分手层采样后，画布后端可能延迟读取源图。逐格固化再复用源画布。
        frame.clearRect(0,0,W,H)
        frame.drawImage(poses, 0, 0, W, H)
        const cell=frame.getImageData(0,0,W,H)
        expected.push(silhouette(cell.data))
        s.putImageData(cell, x, y)
        let l = W,
          r = 0,
          u = H,
          d = 0,
          mark = 0
        for (let k = 3; k < pixels.length; k += 4) {
          if (pixels[k] < 5) continue
          const j = k >> 2,
            X = (j % (W * 2)) / 2,
            Y = Math.floor(j / (W * 2)) / 2
          l = Math.min(l, X)
          r = Math.max(r, X)
          u = Math.min(u, Y)
          d = Math.max(d, Y)
          mark = (mark + pixels[k - 1] * j) % 4294967291
        }
        if (l < 1 || u < 1 || r > W - 2 || d > H - 2)
          ((process.exitCode = 1), console.error('越界', key, action, i, [l, u, r, d]))
        const palms=hands.read(pixels)
        if(!neck)throw Error(id+' 缺失颈部定位')
        const result=checkJoints(id,action,i,pose,pixels,[l,u,r,d],neck,palms[0]?.covered)
        if (palms.length!==2) throw Error(key+' 缺少手部图层')
        for(const {key:part,total,ratio} of palms) {
          visible=Math.min(visible,ratio)
          if(total<180 || ratio<.55) {
            console.error('手被遮挡',id,action,i,part,total,ratio.toFixed(3))
            issues++
          }
        }
        gap=Math.min(gap,result.gap)
        issues+=result.issues
        checked++
        bounds = [
          Math.min(bounds[0], l),
          Math.min(bounds[1], u),
          Math.max(bounds[2], r),
          Math.max(bounds[3], d),
        ]
        stamps.add(mark)
        if (art) {
          const sample = [0, 10, 17, 23, 29, 41, 56].indexOf(i)
          if (sample >= 0) ctx.drawImage(poses, sample * 230, report.length * 194, 230, 187)
        }
        n++
      }
      if (selected && stamps.size < frames - 1)
        ((process.exitCode = 1), console.error('检查重复姿势', key, action, stamps.size, frames))
    }
    track(key,tips)
    if (!selected) continue
    const atlas=s.getImageData(0,0,sheet.width,sheet.height).data
    for(const [i,mark] of expected.entries()) {
      const offset=Math.floor(i/cols)*H*sheet.width+i%cols*W
      if(silhouette(atlas,offset,sheet.width)!==mark) throw Error(key+' 图集与源帧不一致 '+i)
    }
    sheets.set(key, sheet.toBuffer('image/png'))
    if(issues) process.exitCode=1
    report.push({ key, frames: n, bounds, checked, gap:gap.toFixed(1), issues, visible:(visible*100).toFixed(1)+'%', overlap })
  }
  tracks.push('', '#[rustfmt::skip]', 'pub(super) const FIELD: &[(&str, &str, &[[i16; 2]; 60])] = &[')
  for (const [id,g] of Object.entries(generals)) if(g.index != null)
    tracks.push(`    ("${id}", "heroes/${id}_battle", &${id.toUpperCase()}_BATTLE),`)
  tracks.push('];')
  tracks.push('', 'pub(super) const RIDER_SCALE: f32 = '+riderScale+';',
    '#[rustfmt::skip]', 'pub(super) const MOUNTED: &[&str] = &[',
    ...Array.from(mounted, id => '    "heroes/'+id+'_battle",'), '];')
  for (const [rig, name] of [['bow', 'ARCHERS'], ['tablet', 'ADVISORS']]) {
    const keys = Object.keys(generals).filter(id => generals[id].rig === rig)
    tracks.push('', '#[rustfmt::skip]', 'pub(super) const '+name+': &[&str] = &[',
      ...keys.map(id => '    "heroes/'+id+'_battle",'), '];')
  }
  console.table(report)
  if (require.main === module && process.argv[3]) fs.writeFileSync(process.argv[3], overview.toBuffer('image/png'))

  // 先检查全部动作，错误的格子不得覆盖正在使用的游戏资源。
  if (process.exitCode) throw new Error('请修正上面的动作后再生成图集')
  const mountTable = Object.keys(mounts).length && inlay.table(mounts)
  const write = pending ? (file, data) => pending.set(file, data) : fs.writeFileSync
  if (!pending) fs.mkdirSync(output, { recursive: true })
  for (const [name, data] of sheets) write(path.join(output, name + '.png'), data)
  const trackFile = path.resolve(__dirname, '../../crates/hero-game/src/screens/battle/officers/tips.rs')
  write(path.resolve(__dirname, '../../crates/hero-game/src/performance/magic/timing.rs'), timeline)
  write(path.resolve(__dirname, '../../crates/hero-game/src/performance/breath/rigs.rs'), require('./breath-rigs.cjs')())
  write(trackFile, tracks.join('\n') + '\n')
  write(path.join(__dirname,'cels','preview.js'),
    '// 由 render.cjs 导出，供离线逐帧预览。\nconst mounted = new Set('+JSON.stringify([...mounted])+')\n'+
    'const riderScale = '+riderScale+'\nconst wholeSheets = '+JSON.stringify(illustrated)+'\n'+
    'const sundering = '+JSON.stringify(sundering)+'\n')
  if (mountTable) write(path.join(path.dirname(trackFile),'mounts.rs'),mountTable)
  return report
}
module.exports = { render, mounted, riderScale }
if (require.main === module) render().catch((e) => {
  console.error(e)
  process.exitCode = 1
})
