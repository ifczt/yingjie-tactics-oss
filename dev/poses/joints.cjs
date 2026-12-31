// 对构建时的双倍采样帧检查骨架和可见像素。小于一格描边的独立锯齿忽略。
const W=512,H=416,mask=new Uint8Array(W*H),queue=new Int32Array(W*H)
const distance = (a,b) => Math.hypot(a[0]-b[0],a[1]-b[1])
function inspect(id,action,frame,{head,angle,hands,tip,torso},pixels,bounds,neck,covered=0) {
  const why=[]
  const at=([x,y])=>Math.round(232+(x-128)*1.12)+W*Math.round(376+(y-(id==='hua'?250:id==='zhang'?234:id==='liu'||id==='guan'?237:248))*1.12)
  const solid=i=>pixels[i*4+3]>=40
  if(hands.length!==2 || hands[0].far===hands[1].far)throw Error(id+' 双手绑定错误')
  const gap=distance(hands[0].grip,hands[1].grip)
  // 只有被真实马首轮廓挡住的远手才可与近手投影相交。
  if (gap<24 && covered<.5) why.push('叠手')
  if (neck) {
    const {seat,jaw,width}=neck
    const dx=seat[0]-jaw[0], dy=seat[1]-jaw[1], len=Math.hypot(dx,dy)
    if(!(len>5 && len<38 && dy>0))why.push('颈长')
    // 透明度直接取整帧，颈部两侧留出描边和插值缓冲。
    for(let j=0;j<=len;j++) {
      const p=[jaw[0]+dx*j/len,jaw[1]+dy*j/len]
      for(let k=-width+4;k<=width-4;k++){
        if(pixels[4*at([p[0]+dy*k/len,p[1]-dx*k/len])+3]<200){
          why.push('颈部透底'); j=len+1; break
        }
      }
    }
  }
  if (!Number.isFinite(angle) || !(distance(head,torso)<32)) why.push('颈根')
  for(const {root,elbow,joint,grip,far,heel} of hands) {
    // 袖口由部件变换得到，掌根从手形原画反推。仅检查骨点是否不透明会漏掉腰部伸出的手。
    const upper=distance(root,elbow), fore=distance(elbow,joint)
    if(!(upper>14 && upper<48 && fore>7 && fore<47 && distance(root,grip)<98))
      why.push((far?'副臂':'主臂')+' '+upper.toFixed(1)+'/'+fore.toFixed(1))
    if(!(distance(joint,grip)<13 && distance(heel,joint)<5)) why.push(far?'副腕':'主腕')
    for (const p of [root,elbow,joint,grip]) {
      const k=at(p)
      if (![k,k-3,k+3,k-3*W,k+3*W].some(solid)) {why.push(far?'副手缺口':'主手缺口');break}
    }
  }
  if (!Number.isFinite(tip[0]+tip[1])) why.push('刃尖')
  const [x,y,r,b]=bounds.map(v=>v*2)
  let islands=0, biggest=0, spot
  mask.fill(0)
  for(let v=y;v<=b;v++)for(let i=v*W+x;i<=v*W+r;i++) {
    if(mask[i]||!solid(i))continue
    queue[0]=i
    mask[i]=1
    let tail=1
    for(let j=0;j<tail;j++) {
      const k=queue[j]
      for(let n=k-W;n<=k+W;n+=W)for(let p=n-1;p<=n+1;p++) {
        if(mask[p]||!solid(p))continue
        mask[p]=1;queue[tail++]=p
      }
    }
    if(tail<30)continue
    islands++
    if(tail>biggest) {biggest=tail;spot=i}
    else spot=i
  }
  if(islands!==1) why.push('分离'+islands+'@'+(spot%W)+','+Math.floor(spot/W))
  if(why.length) console.warn('关节',id,action,frame,why.join('/'))
  return {gap,issues:why.length}
}
module.exports = inspect

// 只看手的中心有没有像素，会把覆盖手掌的盾或枪杆也当成手。
// 分别取绘手前、绘手后、全身合成后三个局部样本，仅统计有实质颜色变化的像素。
function visibility() {
  const samples=[]
  let horse
  function layer(c,key,img,pivot) {
    if(key!=='马首')return
    if(samples.length!==1 || samples[0].key!=='执握')throw Error('马首必须在控缰手与持械手之间')
    horse={mask:maskOf(img),pivot,inv:c.getTransform().inverse()}
  }
  const watch=(c,key)=>{
    const {e,f}=c.getTransform()
    const x=Math.round(e)-27, y=Math.round(f)-27, n=54
    const get=()=>c.getImageData(x,y,n,n).data
    const before=get()
    return ()=>samples.push({key,x,y,n,before,after:get()})
  }
  function read(final) {
    return samples.map(({key,x,y,n,before,after},index)=>{
      let total=0, left=0, covered=0
      for(let i=0;i<after.length;i+=4) {
        if(after[i+3]<160 || Math.abs(after[i]-before[i])+Math.abs(after[i+1]-before[i+1])+
          Math.abs(after[i+2]-before[i+2])+Math.abs(after[i+3]-before[i+3])<40) continue
        const j=i>>2, k=((y+Math.floor(j/n))*W+x+j%n)*4
        total++
        if(horse && index===0) {
          // 只认可马首 alpha 蒙版内的自然遮挡。武器、身体等意外遮手仍然报错。
          const {inv:m,pivot,mask}=horse
          const X=x+j%n+.5,Y=y+Math.floor(j/n)+.5
          const u=Math.floor(m.a*X+m.c*Y+m.e+pivot[0]),v=Math.floor(m.b*X+m.d*Y+m.f+pivot[1])
          if(u>=0 && u<256 && v>=0 && v<256 && mask[v*256+u]) { covered++;continue }
        }
        if (after[i]===final[k] && after[i+1]===final[k+1] && after[i+2]===final[k+2]) left++
      }
      return {key,total,left,covered:covered/Math.max(1,total),ratio:(left+covered)/Math.max(1,total)}
    })
  }
  return {watch,read,layer}
}
module.exports.visibility=visibility

// 独立查询袖口和手形原画的 alpha，排除躯干、兵器和缰绳。
// 在手的本地像素网格中反向投影到袖口，矩阵包括旋转、缩放和镜像。
const masks=new WeakMap()
function maskOf(image) {
  if (!masks.has(image)) {
    const g=require('@napi-rs/canvas').createCanvas(256,256).getContext('2d')
    g.drawImage(image,0,0)
    const rgba=g.getImageData(0,0,256,256).data
    const mask=new Uint8Array(65536)
    for(let i=0;i<mask.length;i++) mask[i]=rgba[4*i+3]>=128
    masks.set(image,mask)
  }
  return masks.get(image)
}
function overlap() {
  let cuff
  return (c,key,img,pivot)=>{
    if(key==='护臂' || key==='垂袖') {
      cuff={mask:maskOf(img),pivot,transform:c.getTransform().inverse()}
      return
    }
    if(!['拳','执握','扣弦','托掌','剑指'].includes(key))return
    if(!cuff)throw Error(key+' 缺少袖口')
    const m=cuff.transform.multiply(c.getTransform()), hand=maskOf(img)
    // 腕口在掌根一侧。只算掌根的覆盖，避免拇指搭在了错误的袖子上。
    let count=0
    for(let y=-11;y<=11;y++)for(let x=-17;x<=-4;x++){
      if (!hand[(pivot[1]+y)*256+pivot[0]+x])continue
      const u=Math.round(m.a*x+m.c*y+m.e+cuff.pivot[0])
      const v=Math.round(m.b*x+m.d*y+m.f+cuff.pivot[1])
      if(cuff.mask[256*v+u])count++
    }
    cuff=null
    return count
  }
}
module.exports.overlap=overlap
