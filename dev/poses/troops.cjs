// 普通兵种与武将共用画格、脚底线、透明边界与连通性检查。
// --build 只写候选集与逐格校样。复核校样后 --apply 核对候选图并写入游戏。
const fs = require('node:fs')
const path = require('node:path')
const { createCanvas, GlobalFonts } = require('@napi-rs/canvas')
const { drawings } = require('./cels.cjs')
const {ranks, uniform} = require('./promotion.cjs')
const src = path.join(__dirname,'troops')
const root = path.resolve(__dirname,'../..')
const output = path.join(root,'资源/core/gfx/remaster/combat')
const stage = path.join(root,'.dev/whole/army')
GlobalFonts.registerFromPath(path.join(root,'资源/字体/NotoSansSC-Medium.ttf'), 'TroopReview')
const w = 256, h = 208
const actions = ['待机','行军','出手','受击','强攻','败退']

async function render(key) {
  if (!/^[a-z_2-4]+_(player|enemy)$/.test(key)) throw Error('无效的兵种编号')
  // 三、四阶共用牵引动作，分别装配木梁与金龙抛臂。
  const base = key.replace(/^catapult_master_/, 'catapult_')
  const id = key.replace(/_(player|enemy)$/, '')
  const upgrade = ranks.includes(id)
  const dir = upgrade ? path.join(src,'upgrades',id) : path.join(src,base)
  const spec = JSON.parse(fs.readFileSync(path.join(dir,'layout.json')))
  if (spec.cels.length !== 24) throw Error(key+' 应含六组动作，每组四帧')
  let {cells} = await drawings(base,{dir,spec})
  if (upgrade && key.endsWith('_enemy')) uniform(cells)
  if (base.startsWith('catapult_')) cells = await require('./siege.cjs').assemble(key,cells)
  const atlas = createCanvas(6*w,4*h)
  const ctx = atlas.getContext('2d')
  for (const [i,frame] of cells.entries()) ctx.putImageData(frame,i%6*w,Math.floor(i/6)*h)
  const png = atlas.toBuffer('image/png')
  const page = createCanvas(4*w,6*h+35)
  const c = page.getContext('2d')
  c.fillStyle='#12332f'
  c.fillRect(0,0,page.width,page.height)
  c.fillStyle='#ffefcb'
  c.font='bold 20px sans-serif'
  c.fillText(key,15,24)
  for(let i=0;i<24;i++) {
    const row=Math.floor(i/4), x=i%4*w, y=35+row*h
    c.fillStyle=row%2?'#d2e0d6':'#f7edd9'
    c.fillRect(x,y,w-1,h-1)
    c.fillStyle='#839d9450'
    c.fillRect(x,y+188,w-1,1)
    c.fillRect(x+116,y+188,1,8)
    c.fillStyle='#1f4941'
    c.font='15px TroopReview'
    c.fillText((i%4===0 ? actions[row]+'  ' : '')+i,x+7,y+19)
    c.drawImage(atlas,i%6*w,Math.floor(i/6)*h,w,h,x,y,w,h)
  }
  return {png,proof:page.toBuffer('image/png')}
}

async function main([mode,...keys]) {
  if (!['--build','--apply','--check'].includes(mode)) throw Error('请选择 --build、--apply 或 --check')
  if (!keys.length) keys=allKeys()
  const pending = new Map()
  for(const key of keys) {
    try {
      const {png,proof}=await render(key)
      const name=key+'.png'
      const file=path.join(output,name)
      const candidate=path.join(stage,'candidate',name)
      const page=path.join(stage,'preview',name)
      if(mode==='--build'){
        for(const [to,data] of [[candidate,png],[page,proof]]) {
          fs.mkdirSync(path.dirname(to),{recursive:true})
          fs.writeFileSync(to,data)
        }
      }else if(mode==='--apply'){
        if(!png.equals(fs.readFileSync(candidate)) || !proof.equals(fs.readFileSync(page)))
          throw Error('与待审校样不一致，请重新构建')
        if(!fs.existsSync(file) || !png.equals(fs.readFileSync(file))) pending.set(file,png)
        pending.set(path.join(root,'artifacts/整身动作/兵种',name),proof)
      }else if(!png.equals(fs.readFileSync(file))){
        throw Error('战场图集与原画不一致')
      }
    } catch(err) { console.error(key,err.message);process.exitCode=1 }
  }
  if(process.exitCode)return
  for(const [to,data] of pending){
    fs.mkdirSync(path.dirname(to),{recursive:true})
    fs.writeFileSync(to,data)
  }
  console.log(mode,keys.length+' 套普通兵种，'+keys.length*24+' 格')
}
if(require.main===module)main(process.argv.slice(2)).catch(err=>{console.error(err);process.exitCode=1})
function allKeys() {
  return fs.readdirSync(src).filter(name=>/_(player|enemy)$/.test(name))
    .concat(['catapult_master', ...ranks].flatMap(id=>[id+'_player',id+'_enemy'])).sort()
}
module.exports = {render,allKeys}
