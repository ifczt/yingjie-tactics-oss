// 从候选图集或游戏图集输出逐格检查页。GIF 仅用于分享和检查节奏。
const fs = require('node:fs')
const path = require('node:path')
const { homedir } = require('node:os')
const { execFileSync } = require('node:child_process')
const { createHash } = require('node:crypto')
const { createCanvas, loadImage } = require('@napi-rs/canvas')
const generals = require('./generals.js')
const cels = require('./cels.cjs')
const breathing = require('./breath.js')
const { mounted } = require('./render.cjs')

const root = path.resolve(__dirname, '../..')
const W = 256, H = 208
const [dest, ...args] = process.argv.slice(2)
const source = process.env.SHIN_CEL_PREVIEW
const gif = args.includes('--gif')
const ids = args.filter(x => x !== '--gif')

function timings(spec, life) {
  const frames = []
  const lengths = { idle:Math.round(100*breathing.period), walk:72, attack:90, hurt:57, art:Math.round(100*life), fall:55, rally:157 }
  let base = 0
  for (const [action, seq] of Object.entries(spec.actions)) {
    // 呼吸按一轮 36 格采样。单次动作按最近格取样。
    const loop = action === 'walk' || action === 'idle'
    const time = i => Math.round(lengths[action] *
      (loop ? i/seq.length : Math.min(1, Math.max(0,(i-.5)/(seq.length-1)))))
    for (let repeat = 0; repeat < (action === 'walk' ? 2 : 1); repeat++) {
      for (let i=0; i<seq.length;) {
        let end = i+1
        while (action !== 'idle' && end < seq.length && seq[end] === seq[i]) end++
        const x = (base+i)%12*W, y = Math.floor((base+i)/12)*H
        frames.push({rect:[x,y,W,H], anchor:[x+116,y+188], delay:time(end)-time(i)})
        i = end
      }
    }
    base += seq.length
    if (action === 'fall') frames.at(-1).delay += 48
  }
  return frames
}

async function proof(id, key) {
  const data = cels.read(key, true)
  if (!data) throw Error('缺少整身原画 '+key)
  const { spec } = data
  const file = path.resolve(source || path.join(root,'资源/三英'), key+'.png')
  const png = fs.readFileSync(file)
  const check = source ? JSON.parse(fs.readFileSync(path.join(source,key+'.json'))) : data.checked
  if (createHash('sha256').update(png).digest('hex') !== check?.atlas)
    throw Error(key+' 需要重新构建')
  const img = await loadImage(png)
  const total = createCanvas(img.width/2,img.height/2)
  const unique = createCanvas(W*6,Math.ceil(spec.cels.length/6)*H)
  const all = total.getContext('2d'), poses = unique.getContext('2d')
  const seen = new Set()
  let n = 0
  for (const [a, [action,seq]] of Object.entries(spec.actions).entries()) {
    const bg = a%2 ? '#d9e8e3' : '#f6ead3'
    for (const [i,pose] of seq.entries()) {
      const x = n%12*W, y = Math.floor(n/12)*H
      n++
      all.fillStyle = bg
      all.fillRect(x/2,y/2,W/2-1,H/2-1)
      all.drawImage(img,x,y,W,H,x/2,y/2,W/2,H/2)
      if (seen.has(pose)) continue
      const u = seen.size%6*W, v = Math.floor(seen.size/6)*H
      seen.add(pose)
      poses.fillStyle = bg
      poses.fillRect(u,v,W-1,H-1)
      poses.drawImage(img,x,y,W,H,u,v,W,H)
      poses.fillStyle = '#455655'
      poses.font = '12px sans-serif'
      poses.fillText(action+' '+pose, u+4,v+14)
      if (action === 'art' || action === 'rally') {
        const [tx,ty] = check.track[i]
        poses.strokeStyle = '#e84026'
        poses.beginPath()
        poses.arc(u+116+tx,v+188+ty,4,0,2*Math.PI)
        poses.stroke()
      }
    }
  }
  if (n !== img.height/H*12 || seen.size !== spec.cels.length)
    throw Error(key+' 的原画与帧表数量不一致')
  const name = key.replace(/_battle$/, '')
  for (const [suffix, page] of [['all',total],['unique',unique]])
    fs.writeFileSync(path.join(dest,name+'-'+suffix+'.png'),page.toBuffer('image/png'))
  if (gif) {
    const life = generals[id]?.life ?? {hua:1.4,liu:1.48,guan:1.42,zhang:1.18}[id]
    const frameTable = path.resolve(dest,name+'-gif.json')
    const script = process.env.SPRITE_GIF || path.join(homedir(),'.codex/skills/sprite-gif/scripts/animate.cjs')
    fs.writeFileSync(frameTable, JSON.stringify({frames:timings(spec,life)})+'\n')
    let sheet = file
    if (spec.actions.idle) {
      // 原图集继续用于上面的逐格校样，另存与动图帧表对应的呼吸演示图集。
      const demo = createCanvas(img.width,img.height)
      const g = demo.getContext('2d'), frame = createCanvas(W,H)
      const kind = mounted.has(id) ? 'rider' : 'foot'
      g.drawImage(img,0,0)
      g.clearRect(0,0,img.width,3*H)
      for(let i=0;i<36;i++){
        breathing.paint(frame.getContext('2d'),img,kind,i/36)
        g.drawImage(frame,i%12*W,Math.floor(i/12)*H)
      }
      sheet = path.resolve(dest,name+'-gif.png')
      fs.writeFileSync(sheet,demo.toBuffer('image/png'))
    }
    execFileSync(process.execPath,[script,sheet,path.resolve(dest,name),frameTable],{stdio:'inherit'})
  }
}

async function main() {
  if (!ids.length) throw Error('用法 node dev/poses/cel-proof.cjs 输出目录 武将编号... [--gif]')
  fs.mkdirSync(dest,{recursive:true})
  for (const id of ids) {
    if (!/^[a-z0-9_]+$/.test(id)) throw Error('无效武将编号')
    await proof(id,id+'_battle')
    if (id === 'liu') await proof(id,'liu_rally')
  }
}
main().catch(e => { console.error(e.message); process.exitCode = 1 })
