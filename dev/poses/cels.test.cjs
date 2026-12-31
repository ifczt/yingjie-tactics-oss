const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const cels = require('./cels.cjs')
const inlay = require('./inlay.cjs')

delete process.env.SHIN_CEL_PREVIEW
const root = path.join(__dirname, '../..')
const rust = path.join(root, 'crates/hero-game/src/screens/battle/officers')
const core = [
  ['idle',36], ['walk',36], ['attack',24], ['hurt',24], ['art',60], ['fall',36],
]
const rally = [['rally',60]]

test('整身原画、游戏内全色图集、动作预览和兵器轨迹保持一致', async () => {
  const preview = fs.readFileSync(path.join(__dirname,'cels/preview.js'), 'utf8')
  const tracks = JSON.parse(preview.match(/^const wholeSheets = (.+)$/m)[1])
  const tips = fs.readFileSync(path.join(rust,'tips.rs'), 'utf8')
  const mounts = {}
  const keys = fs.readdirSync(path.join(__dirname,'cels')).filter(key =>
    fs.existsSync(path.join(__dirname,'cels',key,'review.json')))
  assert.deepEqual(Object.keys(tracks).sort(), keys.sort())
  for (const key of keys) {
    const actions = key === 'liu_rally' ? rally : core
    const { png, report, track, mounts: points } = await cels.build(key, cels.read(key,true), actions)
    assert.ok(report.approved, key + ' 与复核结果不符')
    assert.equal(report.checked, actions === rally ? 60 : 216)
    assert.equal(png[24], 8)
    assert.equal(png[25], 6)
    assert.equal(png.readUInt32BE(16), 256 * 12)
    assert.equal(png.readUInt32BE(20), 208 * report.frames / 12)
    assert.ok(png.equals(fs.readFileSync(path.join(root,'资源/三英',key+'.png'))), key)
    assert.deepEqual(track, tracks[key])
    const start = tips.indexOf('const '+key.toUpperCase()+': [[i16; 2]; 60] = [')
    assert.notEqual(start, -1, key)
    const first = tips.indexOf('= [',start)+2
    const body = tips.slice(first, tips.indexOf('];',first)+1)
    assert.deepEqual(JSON.parse(body.replace(/,\s*\]$/,']')), track)
    if (points) mounts[key] = points
  }
  assert.equal(fs.readFileSync(path.join(rust,'mounts.rs'),'utf8'), inlay.table(mounts))
})

test('帧表拒绝漏画、越界和仅有一个姿势的动作', () => {
  const { spec } = cels.read('liu_rally', true)
  const original = [...spec.actions.rally]
  spec.actions.rally.pop()
  assert.throws(() => cels.sequence(spec,rally), /格数/)
  spec.actions.rally = [...original]
  spec.actions.rally[0] = -1
  assert.throws(() => cels.sequence(spec,rally), /无效原画/)
  spec.actions.rally[0] = original[0]
  spec.cels.push(spec.cels[0])
  assert.throws(() => cels.sequence(spec,rally), /没播放/)
  spec.actions.rally.fill(0)
  assert.throws(() => cels.sequence(spec,rally), /姿势不足/)
})

test('刘备的盾边混入相邻剑尖时中止导出', async () => {
  const source = cels.read('liu_battle', true)
  delete source.spec.clips
  await assert.rejects(cels.build('liu_battle', source, core), /不相连/)
})

test('改动已审图集或刃饰定位后不能直接应用', async () => {
  const key = 'liu_rally'
  const source = cels.read(key,true)
  source.checked.mounts[0][0]++
  assert.equal((await cels.build(key,source,rally)).report.approved, false)
  source.checked.mounts[0][0]--
  source.checked.atlas = ''
  assert.equal((await cels.build(key,source,rally)).report.approved, false)
})

test('战场与动作页共用呼吸权重，所有支撑点在整轮呼吸中保持不动', () => {
  const {rigs,pose}=require('./breath.js')
  const game=path.join(root,'crates/hero-game/src/performance/breath/rigs.rs')
  assert.equal(require('./breath-rigs.cjs')(),fs.readFileSync(game,'utf8'))
  for(const key of Object.keys(rigs)){
    let peak=0
    for (let n=0;n<=216;n++){
      const joints=pose(key,n/216)
      for (const [i,[x,y,a,b]] of joints.entries()) {
        if(y>=171 || key==='driver' && x>=116) assert.deepEqual([a,b],[x,y],key)
        if(i%6) assert.ok(joints[i-1][2]<a,key)
        if(i>=6) assert.ok(joints[i-6][3]<b,key)
        if(n===0 || n===216) assert.deepEqual([a,b],[x,y],key)
        peak=Math.max(peak,y-b)
      }
    }
    assert.ok(peak>1.9 && peak<2.2,key)
  }
})

test('全员站姿从呼气到吸气都有上身动作，靴底、马蹄和车轮接地点不漂移', async () => {
  const {createCanvas,loadImage}=require('@napi-rs/canvas')
  const {mounted}=require('./render.cjs')
  const {paint,troop}=require('./breath.js')
  const officers=path.join(root,'资源/三英')
  const army=path.join(root,'资源/core/gfx/remaster/combat')
  const units = [
    ...fs.readdirSync(officers).filter(file=>file.endsWith('_battle.png'))
      .map(file=>[path.join(officers,file),mounted.has(file.slice(0,-11))?'rider':'foot']),
    ...fs.readdirSync(army).filter(file=>/_(player|enemy)\.png$/.test(file))
      .map(file=>[path.join(army,file),troop(file.replace(/_(player|enemy)\.png$/,''))]),
  ]
  assert.equal(units.length,207+82)
  const c=createCanvas(256,208).getContext('2d')
  for(const [file,kind] of units){
    const img=await loadImage(file)
    const at=phase=>{
      paint(c,img,kind,phase)
      return c.getImageData(0,0,256,208).data
    }
    const low=at(0),high=at(.42),ground=4*256*176
    assert.deepEqual(high.subarray(ground),low.subarray(ground),file)
    let moved=0
    for(let i=0;i<ground;i+=4) if(Math.abs(low[i]-high[i])>12) moved++
    assert.ok(moved>200,file+' 上身动作不足')
  }
})
