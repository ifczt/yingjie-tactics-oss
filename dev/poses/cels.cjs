// 整身连续原画。每张画有独立的脚底和武器定位，按动作的时间表曝光。
// 整帧直接写入游戏图集，避免 GIF 调色板丢失袖口、轮廓和半透明像素。
const fs = require('node:fs')
const path = require('node:path')
const { createHash } = require('node:crypto')
const { createCanvas, loadImage } = require('@napi-rs/canvas')
const reduce = require('./reduce.cjs')
const inlay = require('./inlay.cjs')
const W = 256, H = 208, X = 116, Y = 188
const hash = data => createHash('sha256').update(data).digest('hex')
const base = path.join(__dirname, 'cels')
function read(key, selected) {
  const dir = path.join(base, key)
  const layout = path.join(dir, 'layout.json')
  const release = path.join(dir, 'review.json')
  if (!fs.existsSync(layout)) {
    if (fs.existsSync(release)) throw Error(key+' 缺失已应用原画的帧表')
    return
  }
  const checked = fs.existsSync(release) && JSON.parse(fs.readFileSync(release))
  if (!selected && !checked) return
  const spec = JSON.parse(fs.readFileSync(layout))
  if (!selected) return { track:checked.track, mounts:checked.mounts }
  return { dir, spec, checked }
}
function sequence(spec, actions) {
  const indices = []
  for (const [act, length] of actions) {
    const frames = spec.actions[act]
    if (!Array.isArray(frames) || frames.length !== length || new Set(frames).size < 3)
      throw Error(act+' 的格数或姿势不足')
    for (const i of frames) {
      if (!Number.isInteger(i) || !spec.cels[i]) throw Error(act+' 引用了无效原画 '+i)
      indices.push(i)
    }
  }
  if (new Set(indices).size !== spec.cels.length) throw Error('存在没播放的原画')
  return indices
}
function edges(data) {
  const bounds = [W,H,0,0]
  let area=0
  for (let i=0;i<W*H;i++) {
    if(data[4*i+3]<24)continue
    const x=i%W, y=Math.floor(i/W)
    bounds[0]=Math.min(bounds[0],x);bounds[2]=Math.max(bounds[2],x)
    bounds[1]=Math.min(bounds[1],y);bounds[3]=Math.max(bounds[3],y)
    area++
  }
  if (area<1000 || bounds[0]<2 || bounds[1]<2 || bounds[2]>=W-2 || bounds[3]>=H-2)
    throw Error('空白或超出安全边界 '+bounds)
  return bounds
}
// 裁框偶尔会带入邻格的剑尖、衣角。整身原画应该只有一个相连的主体。
// 仅忽略缩小时留下的单像素抗锯齿斑点。
function checkConnected(data, name, separateOperator) {
  const seen = new Uint8Array(W*H), queue = new Int32Array(W*H)
  let parts = 0
  for (let p=0;p<seen.length;p++) {
    if(seen[p] || data[p*4+3]<55) continue
    queue[0]=p
    seen[p]=1
    let count=1
    for(let k=0;k<count;k++){
      const at=queue[k]
      // edges 已检查图集四边的透明留白。
      for(let dy=-1;dy<=1;dy++)for(let dx=-1;dx<=1;dx++){
        const next=at+dy*W+dx
        if(!seen[next] && data[next*4+3]>=55){
          queue[count++]=next
          seen[next]=1
        }
      }
    }
    if(count<2)continue
    // 发石车松手瞬间，操作员和车体是同一幅原画中的两个完整轮廓。
    if (separateOperator && count < 500) throw Error(name+' 操作员或车体轮廓不全')
    parts++
  }
  if (parts !== (separateOperator ? 2 : 1)) throw Error(name+' 有不相连的图块，请检查裁框或重画')
}
function tip(cel,scale) {
  const [,, , , ,cx,cy,tx,ty] = cel
  const x=Math.round((tx-cx)*scale), y=Math.round((ty-cy)*scale)
  if (!(x>=-X && x<W-X && y>=-Y && y<H-Y)) throw Error('缺少兵器定位或坐标越界')
  return [x,y]
}
async function drawings(key, {dir,spec}) {
  const src = await Promise.all(spec.sheets.map(async ({file,scale,alphaRange})=>{
    if (!(scale>0 && scale<=2) || !/^[a-z0-9_-]+\.png$/.test(file)) throw Error('无效的原画参数')
    const im=await loadImage(path.join(dir,file))
    if (!alphaRange) return im
    // 半透明底的原画先按空白区与实色区的透明度还原遮罩，避免导出时出现方形光晕。
    const [floor,ceiling]=alphaRange
    if(!Number.isInteger(floor)||!Number.isInteger(ceiling)||floor<0||floor>=ceiling||ceiling>255)throw Error('无效的透明底阈值')
    const page=createCanvas(im.width,im.height), c=page.getContext('2d')
    c.drawImage(im,0,0)
    const raw=c.getImageData(0,0,im.width,im.height)
    for(let i=3;i<raw.data.length;i+=4)
      raw.data[i]=255*(raw.data[i]-floor)/(ceiling-floor)
    c.putImageData(raw,0,0)
    return page
  }))
  const pose = createCanvas(W,H).getContext('2d')
  pose.imageSmoothingQuality = 'high'
  const cells = [], marks = new Set()
  const bounds = [W,H,0,0]
  for (const [i,cel] of spec.cels.entries()) {
    const [sheet,x,y,w,h,cx,cy] = cel
    const im=src[sheet], scale=spec.sheets[sheet].scale
    const dx=X+Math.round((x-cx)*scale),dy=Y+Math.round((y-cy)*scale)
    const dw=Math.round(w*scale),dh=Math.round(h*scale)
    if (!cel.every(Number.isFinite) || x<0 || y<0 || x+w>im.width || y+h>im.height ||
        dx<0 || dy<0 || dx+dw>W || dy+dh>H)
      throw Error(key+' 原画 '+i+' 裁框越界 '+[x,y,w,h,dx,dy,dw,dh])
    pose.clearRect(0,0,W,H)
    if (scale < 0.5 || spec.clips?.[i]) {
      reduce(pose, im, x,y,w,h,dx,dy,dw,dh,spec.clips?.[i])
    } else {
      pose.drawImage(im,x,y,w,h,dx,dy,dw,dh)
    }
    const frame = pose.getImageData(0,0,W,H)
    // 图集外沿的微弱残余透明度会在战场受光时形成矩形。
    for(let p=3;p<frame.data.length;p+=4)
      if(frame.data[p]<9)frame.data.fill(0,p-3,p+1)
    const mark=hash(frame.data)
    if(marks.has(mark)) throw Error(key+' 两幅原画完全重复 '+i)
    marks.add(mark)
    const b=edges(frame.data)
    const separate = /^catapult_(player|enemy)$/.test(key) && spec.separateOperator?.includes(i)
    checkConnected(frame.data,key+' 原画 '+i,separate)
    for(let j=0;j<4;j++)bounds[j]=(j<2?Math.min:Math.max)(bounds[j],b[j])
    cells.push(frame)
  }
  return {cells,bounds}
}
async function build(key, data, actions) {
  const {spec,checked}=data
  const seq = sequence(spec,actions)
  const {cells,bounds}=await drawings(key,data)
  function checkMark(i,[x,y]) {
    let covered=false
    for(let a=-4;a<=4;a++)for(let b=-4;b<=4;b++) {
      const u=X+x+a,v=Y+y+b
      if(u>=0&&u<W&&v>=0&&v<H&&cells[i].data[(v*W+u)*4+3]>60) covered=true
    }
    if(!covered) throw Error(key+' 原画 '+i+' 兵器定位悬空 '+[x,y])
    return [x,y]
  }
  const track=(spec.actions.art || spec.actions.rally).map(i=>{
    const cel=spec.cels[i]
    return checkMark(i,tip(cel,spec.sheets[cel[0]].scale))
  })
  let mounts
  if(Object.hasOwn(inlay.blades,key)){
    const points=spec.cels.map((cel,i)=>{
      const scale=spec.sheets[cel[0]].scale
      if(cel.length!==11)throw Error(key+' 原画 '+i+' 缺少刃根坐标')
      checkMark(i,tip(cel,scale))
      checkMark(i,tip([...cel.slice(0,7),...cel.slice(9)],scale))
      return inlay.register(key,cel,scale)
    })
    mounts=seq.map(i=>points[i])
  }
  const atlas=createCanvas(W*12,H*seq.length/12), g=atlas.getContext('2d')
  for(const [i,n] of seq.entries()){
    const x=i%12*W,y=Math.floor(i/12)*H
    g.putImageData(cells[n],x,y)
    if(hash(g.getImageData(x,y,W,H).data)!==hash(cells[n].data))
      throw Error(key+' 第 '+i+' 格与指定整帧不符')
  }
  const png=atlas.toBuffer('image/png')
  const stamp={atlas:hash(png),track,mounts}
  const approved=checked && stamp.atlas===checked.atlas &&
    JSON.stringify(checked.track)===JSON.stringify(track) &&
    JSON.stringify(checked.mounts)===JSON.stringify(mounts)
  const report={key,frames:seq.length,bounds,checked:seq.length,issues:0,drawings:cells.length,
    gap:null,visible:null,overlap:null,approved:!!approved}
  if(process.env.SHIN_CEL_PREVIEW) {
    const out=path.resolve(process.env.SHIN_CEL_PREVIEW)
    fs.mkdirSync(out,{recursive:true})
    fs.writeFileSync(path.join(out,key+'.png'),png)
    fs.writeFileSync(path.join(out,key+'.json'),JSON.stringify(stamp)+'\n')
  }
  return {png,track,report,mounts}
}
module.exports={read,build,sequence,drawings,tip}
