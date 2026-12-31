const test = require('node:test')
const assert = require('node:assert/strict')
const path = require('node:path')
const fs = require('node:fs')
const { createCanvas, loadImage } = require('@napi-rs/canvas')
const { ids, build, catalog } = require('./panoply.cjs')
const root = path.resolve(__dirname,'../..')
const game = path.join(root,'资源/三英')
const rust = path.join(root,'crates/hero-game/src/screens/battle/officers/outfit/catalog.rs')

test('每位骑将、军师与刘备都有动作映射，升阶兵器定位点与原画一致', async () => {
  assert.equal(new Set(ids).size,109)
  for (const id of ids) assert.ok(fs.existsSync(path.join(game,id+'_ranks.png')),id)
  assert.equal(await catalog(),fs.readFileSync(rust,'utf8'))
})

// 只看脚底以上 56 像素的剪影，排除头盔、肩甲、旗子与刃饰的影响。
// 骑将要能看出马铠、马腿的变化，步将与军师要能看出下装的变化。
function difference(a,b) {
  let union=0, changed=0
  for(let i=3;i<a.length;i+=4) {
    const old=a[i]>=128, next=b[i]>=128
    if(old || next)union++
    if(old !== next)changed++
  }
  return changed/union
}

test('专用造型与两类共用套装的相邻兵阶都有独立下半身，行军与攻击也会换装',async () => {
  const pose=createCanvas(256,208).getContext('2d')
  for(const id of ['liu','guan','zhang','lu_bu','zhao_yun','zhuge_liang','cao_cao','xun_yu']){
    const {atlas,cols,count,seq}=await build(id)
    const first=await loadImage(path.join(game,id+'_battle.png'))
    const g=atlas.getContext('2d')
    for(const step of [0,49,79]) {
      pose.clearRect(0,0,256,208)
      pose.drawImage(first,(step%12)*256,Math.floor(step/12)*208,256,208,0,0,256,208)
      let before=pose.getImageData(0,132,256,56).data
      for(let tier=2;tier<=4;tier++){
        const cell=(tier-2)*count+seq[step]
        const now=g.getImageData(cell%cols*256,Math.floor(cell/cols)*208+132,256,56).data
        const ratio=difference(before,now)
        assert.ok(ratio>0.08,id+' '+tier+'阶 动作格'+step+' 剪影差异'+ratio)
        before=now
      }
    }
  }
})
