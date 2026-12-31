const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { createCanvas, loadImage } = require('@napi-rs/canvas')
const { render, allKeys } = require('./troops.cjs')
const { drawings } = require('./cels.cjs')
const root = path.resolve(__dirname, '../..')
const game = path.join(root, '资源/core/gfx/remaster/combat')
const sources = path.join(__dirname, 'troops')
const keys = names => names.filter(key => /_(player|enemy)$/.test(key)).sort()

test('两军所有兵种都能从原画重建，待机脚底对齐，骑兵比步兵略高', async () => {
  const expected = keys(fs.readdirSync(game).filter(k => k.endsWith('.png')).map(k => k.slice(0,-4)))
  assert.equal(expected.length, 82)
  assert.deepEqual(allKeys(),expected)
  const pose = createCanvas(256,208).getContext('2d')
  const heights = {}
  for(const key of expected){
    const {png} = await render(key)
    assert.ok(png.equals(fs.readFileSync(path.join(game,key+'.png'))), key)
    const im = await loadImage(png)
    assert.deepEqual([im.width,im.height,png[24],png[25]], [1536,832,8,6])
    pose.clearRect(0,0,256,208)
    pose.drawImage(im,0,0,256,208,0,0,256,208)
    const d = pose.getImageData(0,0,256,208).data
    let top=208, bottom=0
    for(let i=3;i<d.length;i+=4) if(d[i]>=128) {
      const y=Math.floor(i/1024)
      top=Math.min(top,y)
      bottom=Math.max(bottom,y)
    }
    assert.ok(Math.abs(bottom-187)<=1, key+' 脚底 '+bottom)
    heights[key]=bottom-top+1
  }
  for(const side of ['enemy','player']){
    const foot=heights['short_infantry_'+side]
    for(const name of ['light_cavalry','heavy_cavalry','guard_cavalry','chariot','beast']){
      const scale=heights[name+'_'+side]/foot
      assert.ok(scale>1.03 && scale<1.16, name+' '+side+' '+scale)
    }
  }
})

test('发石车只允许标记过的松手帧出现两个轮廓', async () => {
  const key='catapult_player'
  const dir=path.join(sources,key)
  const spec=JSON.parse(fs.readFileSync(path.join(dir,'layout.json')))
  await drawings(key,{dir,spec})
  spec.separateOperator=[0]
  await assert.rejects(drawings(key,{dir,spec}), /不相连/)
})

test('投石车的车轮和操作手在轴的两侧，装石、压臂、离斗和向前甩臂都有实物',async()=>{
  const c=createCanvas(256,208).getContext('2d')
  for(const side of ['player','enemy']) for(const tier of ['catapult','catapult_master']) {
    const key=tier+'_'+side
    const im=await loadImage(path.join(game,key+'.png'))
    for(let i=0;i<24;i++){
      c.clearRect(0,0,256,208)
      c.drawImage(im,i%6*256,Math.floor(i/6)*208,256,208,0,0,256,208)
      const solid=(x,y,w,h)=>{
        const d=c.getImageData(x,y,w,h).data
        let count=0
        for(let p=3;p<d.length;p+=4) if(d[p]>100)count++
        return count
      }
      const label=key+' '+i
      assert.ok(solid(21,153,117,35)>2000,label+' 左侧车轮')
      assert.ok(solid(158,88,80,100)>2100,label+' 右侧操作手')
      assert.equal(solid(0,0,3,208)+solid(253,0,3,208),0,label+' 越界')
      const phase=(i>=8&&i<12)||(i>=16&&i<20)?i%4:0
      const rect=[[18,45,45,46],[4,75,46,46],[70,38,37,33],[105,43,40,42]][phase]
      assert.ok(solid(...rect)>300,label+' 抛臂缺失')
      if(phase===2) {
        const y=tier==='catapult'?36:31
        assert.equal(solid(83,y-8,10,14),0,label+' 出石后重复画石')
        assert.ok(solid(81,y+12,14,12)>75,label+' 弹道起点与筐口不符')
      }
    }
  }
})

test('每次升阶拥有独立的甲胄兵器原画，不靠披风、背旗或调色区分',async()=>{
  const {ranks}=require('./promotion.cjs')
  const c=createCanvas(256,208).getContext('2d')
  for(const id of ranks) {
    const before=id.replace(/_master$/,'').replace(/_2$/,'').replace(/_([34])$/,(_,n)=>'_'+(n-1))
    const read=async name=>loadImage(path.join(game,name+'_player.png'))
    const [a,b]=await Promise.all([read(before),read(id)])
    for (let i of [0,4,10,13,18,22]){
      const mask=img=>{
        c.clearRect(0,0,256,208)
        c.drawImage(img,i%6*256,Math.floor(i/6)*208,256,208,0,0,256,208)
        return c.getImageData(0,0,256,208).data
      }
      const prev=mask(a),next=mask(b)
      let union=0,delta=0
      for(let j=3;j<prev.length;j+=4){
        const u=prev[j]>=110, v=next[j]>=110
        if(u||v)union++
        if(u!==v)delta++
      }
      assert.ok(delta/union>0.08,id+' 第 '+i+' 格升阶轮廓无变化')
    }
  }
})
