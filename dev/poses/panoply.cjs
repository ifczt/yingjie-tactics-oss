// 从各阶原画导出紧凑整身图集。每幅姿势只存一次，复用本人各动作的帧序。
// node dev/poses/review.cjs --build --ranks liu guan zhang
const fs = require('node:fs')
const path = require('node:path')
const {createCanvas,loadImage,GlobalFonts}=require('@napi-rs/canvas')
const {mounted}=require('./render.cjs')
const generals=require('./generals.js')
const {read,drawings}=require('./cels.cjs')
const inlay=require('./inlay.cjs')
const root=path.resolve(__dirname,'../..')
const src=path.join(__dirname,'panoply')
const dest=path.join(root,'资源/三英')
const stage=path.join(root,'.dev/whole/grades')
const rust=path.join(root,'crates/hero-game/src/screens/battle/officers/outfit/catalog.rs')
const smiths=['liu','guan','zhang']
const unique=[...smiths,'lu_bu','zhao_yun','zhuge_liang','hua']
const advisors=Object.keys(generals).filter(id=>generals[id].rig==='tablet')
const ids=['liu',...mounted,...advisors]
const rankName=id=>id+'_ranks'
const type=id=>unique.includes(id)?id:mounted.has(id)?'lancer':'advisor'
const actions=['idle','walk','attack','hurt','art','fall']
const levels=[2,3,4]
const w=256,h=208
const familyData = new Map()
const readJson=file=>JSON.parse(fs.readFileSync(file))
async function source(kind,tier) {
  const key=kind+'_'+tier
  if(familyData.has(key))return familyData.get(key)
  if(kind==='hua'){
    const result=await require('./hua-ranks.cjs')(tier)
    familyData.set(key,result)
    return result
  }
  const dir=path.join(src,key),spec=readJson(path.join(dir,'layout.json'))
  const {cells}=await drawings(key,{spec,dir})
  const marks=readJson(path.join(dir,'points.json'))
  if(marks.length!==cells.length)throw Error(key+' 武器坐标数有误')
  const result=cells.map((frame,i)=>{
    const mark=marks[i]
    if(!mark||mark.length<2||!mark.every(Number.isInteger))throw Error(key+' 缺少兵器位置 '+i)
    const [x,y,bx,by]=mark
    const at=(u,v)=>u>=-116&&u<140&&v>=-188&&v<20&&frame.data[4*((v+188)*w+u+116)+3]>70
    let covered=false
    for(let dy=-4;dy<=4;dy++)for(let dx=-4;dx<=4;dx++)if(at(x+dx,y+dy))covered=true
    if(!covered)throw Error(key+' 兵器与标记不相交 '+i+' '+[x,y])
    if((kind==='advisor'||kind==='lancer')&&!at(bx,by))throw Error(key+' 颈部定位点不在原画上 '+i)
    let mount=[0,0,0,0]
    if(smiths.includes(kind)||kind==='mercy'){
      const blade=kind==='mercy'?'liu_battle':kind+'_battle'
      mount=inlay.register(blade,[0,0,0,0,0,0,0,x,y,bx,by],1)
    }
    return {frame,mark:[x,y,...mount],anchor:mark.slice(2)}
  })
  familyData.set(key,result)
  return result
}
async function family(kind) {
  let all=[]
  for(const tier of levels) {
    const poses=await source(kind,tier)
    const count=['zhao_yun','zhuge_liang'].includes(kind)?30:24
    if(poses.length!==count)throw Error(kind+' 各阶姿势数应为 '+count)
    all.push(...poses)
    if(kind==='liu') {
      const special=await source('mercy',tier)
      if(special.length!==16)throw Error('刘备仁心与鼓舞共需 16 幅')
      all.push(...special)
    }
  }
  const cols=kind==='liu'?10:6, count=all.length/3
  if(!Number.isInteger(count)||all.length%cols!==0)throw Error('图集格数有误 '+kind)
  return {all,cols,count}
}

function schedule(id,count){
  const {spec}=read(id+'_battle',true)
  const seq=[]
  // 专用转职画保留仁心、鼓舞和断岳原画的全部姿势。关羽旧图第五行只有三张。
  for(const act of actions){
    const frames=spec.actions[act]
    let poses=[...new Set(frames)]
    for(const i of frames){
      if(id==='guan'){seq.push(i>=16?i+1:i);continue}
      if(unique.includes(id)){seq.push(i);continue}
      if(act==='fall') {
        seq.push(i===frames[0]?12:Math.min(23,20+poses.indexOf(i)-1))
      } else if(act==='art'&&i>15) {
        // 分段施法、回马蓄力和多段突刺沿用每名武将的停帧节奏。
        const extra=poses.filter(j=>j>15)
        seq.push(16+Math.round(3*extra.indexOf(i)/Math.max(1,extra.length-1)))
      } else {
        seq.push(i)
      }
    }
  }
  if(id==='liu')seq.push(...read('liu_rally',true).spec.actions.rally.map(i=>i+32))
  if(seq.length!==(id==='liu'?276:216)||seq.some(i=>!(i>=0&&i<count)))throw Error(id+' 动作序号无效')
  return seq
}

async function catalog() {
  const out=['// 由 dev/poses/panoply.cjs 导出。军阶、兵器定位和每名武将的动作表。','use super::Outfit;']
  const seqs=new Map(), lines=[]
  const table=(name,values,columns)=>{
    out.push('#[rustfmt::skip]',name+' = &[')
    for(let i=0;i<values.length;i+=columns)out.push('    '+values.slice(i,i+columns).join(', ')+',')
    out.push('];')
  }
  for(const kind of new Set(ids.map(type))) {
    const {all}=await family(kind)
    table('const '+kind.toUpperCase()+': &[[i16; 6]]',all.map(f=>'['+f.mark.join(',')+']'),4)
  }
  for(const id of ids) {
    const kind=type(id), {cols,count}=await family(kind)
    const seq=schedule(id,count),signature=seq.join(',')
    if(!seqs.has(signature)){
      const name='POSES_'+seqs.size
      seqs.set(signature,name)
      table('const '+name+': &[u8]',seq,24)
    }
    lines.push('        "heroes/'+id+'_battle" => &Outfit { texture: "heroes/'+rankName(id)+'", cols: '+cols+', count: '+count+', frames: '+seqs.get(signature)+', marks: '+kind.toUpperCase()+' },')
  }
  return [...out,'#[rustfmt::skip]',"pub(super) fn find(key:&str)->Option<&'static Outfit>{",'    Some(match key {',...lines,'        _ => return None,','    })','}',''].join('\n')
}

// 每一名骑将和军师使用本人原画中成对的表情。紫色圆点是原画中登记的颈点。
async function head(id,part) {
  const img=await loadImage(path.join(root,'资源/四将部件',id,part+'.png'))
  const c=createCanvas(256,256).getContext('2d')
  c.drawImage(img,0,0)
  const pixels=c.getImageData(0,0,256,256).data
  let x=256,y=256,r=0,b=0
  for(let j=0;j<65536;j++)if(pixels[4*j+3]>20){
    x=Math.min(x,j%256);r=Math.max(r,j%256)
    y=Math.min(y,j>>8);b=Math.max(b,j>>8)
  }
  const width=r-x+1,height=b-y+1
  if(width<30||height<30)throw Error(id+' 表情不完整')
  const k=Math.min((mounted.has(id)?51:58)/height,58/width)
  return {img,x,y,width,height,k}
}

const dyes={
  zhang_he:[129,57,164],cao_cao:[116,28,65],
  gongsun_zan:[32,129,142],hou_cheng:[46,66,169],tao_qian:[48,101,176]
}
function kit(frame,anchor,dye) {
  const {data}=frame, [nx,ny]=anchor
  const copy=new Uint8ClampedArray(data)
  // 军服和鞍布使用本人配色。保持甲片、刀刃、毛发和轮廓的亮度。
  for(let i=0;i<copy.length;i+=4){
    if(!copy[i+3])continue
    const r=data[i],g=data[i+1],b=data[i+2]
    if(r>g+27&&b>g+27&&Math.abs((i/4)%256-116-nx)<13&&Math.abs(Math.floor(i/1024)-188-ny)<13){
      copy[i]=70;copy[i+1]=43;copy[i+2]=29
    }else if(b>g+15&&b>r+18){
      const ratio=Math.min(1,(b-g-15)/20,(b-r-18)/20)
      for(let k=0;k<3;k++)copy[i+k]=data[i+k]*(1-ratio)+ratio*(dye[k]*b/165+Math.max(0,b-166)*.8)
    }
  }
  return copy
}
async function build(id) {
  if(!ids.includes(id))throw Error('未登记兵阶原画 '+id)
  const kind=type(id),{all,cols,count}=await family(kind)
  const atlas=createCanvas(cols*w,all.length/cols*h)
  const g=atlas.getContext('2d')
  const faces=kind!==id&&await Promise.all(['头脸','喊杀'].map(part=>head(id,part)))
  const dye=dyes[id]||generals[id]?.dye
  if(faces&&dye?.length!==3)throw Error(id+' 缺少军服配色')
  const patch=g.createImageData(w,h)
  for(const [j,{frame,anchor}] of all.entries()){
    const x=j%cols*w,y=Math.floor(j/cols)*h
    if(!faces){g.putImageData(frame,x,y);continue}
    const [u,v]=anchor, i=j%count
    patch.data.set(kit(frame,anchor,dye))
    g.putImageData(patch,x,y)
    const tilt=[0,-.03,.025,0,.04,.065,.08,.12,-.04,-.14,.08,.1,-.05,-.28,-.15,0,.045,-.09,.08,.19,.1,.25,.47,.76][i]
    const shout=[9,10,13,14,17,18,19].includes(i)
    const face=faces[Number(shout)]
    const dw=face.k*face.width,dh=face.k*face.height
    g.save()
    g.translate(x+116+u,y+188+v)
    g.rotate(tilt)
    g.imageSmoothingQuality='high'
    g.drawImage(face.img,face.x,face.y,face.width,face.height,-dw*.47,-dh*.8,dw,dh)
    g.restore()
  }
  return {atlas,cols,count,seq:schedule(id,count)}
}

// 每名武将三行，按战场的统一脚底线检查出招、喊杀、反向收势和 64 像素小图。
async function proof(keys,mode){
  const page=createCanvas(1120,(keys.length*3+3)*164)
  const g=page.getContext('2d')
  const labels={liu:'刘备',guan:'关羽',zhang:'张飞',hua:'华雄'}
  function line(id,row,rank,atlas,cols,frame,reference=false) {
    const y=row*164, feet=y+156
    g.fillStyle=reference?'#c0d5c7':row%2?'#e8ddc5':'#f6edd7'
    g.fillRect(0,y,1120,163)
    g.font='22px Rank'
    g.fillStyle='#383d36'
    g.fillText(labels[id]||generals[id].name,10,y+70)
    g.font='17px Rank';g.fillText(reference?'原画参照':rank+' 阶',10,y+104)
    const shots=[0,49,79,139,161,0]
    for(let [n,f] of shots.entries()){
      const cell=frame(f)
      let k=(n===5?.48:.91)*(mounted.has(id)?1.08:1)
      g.save()
      g.translate([174,360,552,762,957,1076][n],n===5?feet-35:feet)
      g.scale(n===4?-k:k,k)
      g.drawImage(atlas,(cell%cols)*w,Math.floor(cell/cols)*h,w,h,-116,-188,w,h)
      g.restore()
    }
  }
  for(let [i,id] of keys.entries()){
    const {atlas,cols,count,seq}=await build(id)
    for(let j=0;j<3;j++)line(id,i*3+j,j+2,atlas,cols,f=>seq[f]+j*count)
    verify(mode,rankName(id)+'.png',atlas.toBuffer('image/png'))
  }
  for(const [i,id] of ['zhang_liao','zhang_he','lu_bu'].entries()){
    line(id,keys.length*3+i,1,await loadImage(path.join(dest,id+'_battle.png')),12,f=>f,true)
  }
  if(mode==='--build'){
    const file=path.join(stage,keys[0]+'-review.png')
    fs.writeFileSync(file,page.toBuffer('image/png'))
    console.log(file)
  }
}
const changed=[]
function verify(mode,name,bytes){
  const preview=path.join(stage,name)
  const target=name==='catalog.rs'?rust:path.join(dest,name)
  if(mode==='--build')fs.writeFileSync(preview,bytes)
  if(mode==='--apply'&&!fs.readFileSync(preview).equals(bytes))throw Error('校样有变，重新构建 '+name)
  if(fs.existsSync(target)&&fs.readFileSync(target).equals(bytes))return
  if(mode==='--check')throw Error(name+' 与原画不一致')
  changed.push({preview,target})
}
async function review(args){
  const [mode,flag,...keys]=args
  if(!['--build','--apply','--check'].includes(mode)||flag!=='--ranks'||!keys.length)throw Error('请指定 --build/--apply/--check --ranks 武将编号')
  const selected=keys[0]==='all'?ids:keys
  GlobalFonts.registerFromPath(path.join(root,'资源/字体/NotoSansSC-Medium.ttf'),'Rank')
  fs.mkdirSync(stage,{recursive:true})
  for(let k=0;k<selected.length;k+=6)await proof(selected.slice(k,k+6),mode)
  verify(mode,'catalog.rs',Buffer.from(await catalog()))
  if(mode==='--apply'){
    for(const {preview,target} of changed){
      fs.mkdirSync(path.dirname(target),{recursive:true})
      fs.copyFileSync(preview,target)
    }
  }
  console.log(mode,selected.length+' 名武将，差异 '+changed.length+' 个文件')
}
module.exports={ids,review,source,build,proof,catalog,schedule}
