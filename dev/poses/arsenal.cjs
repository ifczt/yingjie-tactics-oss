// 介于原画和战场图集之间的裁片。边缘近白底只从外部漫入，保留白羽、剑锋和金边高光。
const {createCanvas,loadImage} = require('@napi-rs/canvas')
const path = require('node:path')
async function source(name) {
  const p = await loadImage(path.join(__dirname,'群英',name+'.png'))
  const w=p.width, h=p.height
  const g=createCanvas(w,h).getContext('2d')
  g.drawImage(p,0,0)
  const raw=g.getImageData(0,0,w,h), d=raw.data
  const mask=new Uint8Array(w*h), q=[]
  for(let i=0;i<w*h;i++) {
    const j=i*4
    if (name!=='arms') {
      const low=Math.min(d[j],d[j+1],d[j+2])
      const a=d[j+3]
      d[j+3]=Math.max(0,(a-60)*1.31)*Math.min(1,(255-low)/28)
      // 第二张底稿的白色光晕与格线相交，先去除接近无色的底雾，再柔化外缘。
      if(name==='seals1') {
        const chroma=Math.max(d[j],d[j+1],d[j+2])-low
        const fringe=Math.min(1,Math.max(0,(chroma-4)/28+(181-low)/52))
        const u=(i%w)/(w/4)%1,v=Math.floor(i/w)/(h/4)%1
        const margin=Math.min(u,1-u,v,1-v)
        d[j+3]*=Math.max(fringe,Math.min(.95,margin*2.1)*Math.min(1,Math.max(0,(232-low)/65)))*Math.min(1,margin/.075)
      }
    } else if(!i || i%w===0 || i%w===w-1 || i<w || i>=w*h-w) q.push(i)
  }
  while(q.length) {
    const i=q.pop()
    if(i<0||i>=mask.length||mask[i]) continue
    mask[i]=1
    if(Math.min(d[4*i],d[4*i+1],d[4*i+2])<162)continue
    d[4*i+3]=0
    q.push(i-1,i+1,i-w,i+w)
  }
  g.putImageData(raw,0,0)
  return g.canvas
}
module.exports = source
if(require.main===module) (async()=>{
  const size=256
  const g=createCanvas(size*8,size*8).getContext('2d')
  g.imageSmoothingQuality='high'
  for(let page=0;page<4;page++){
    const src=await source('seals'+page), pitch=src.width/4
    for(let i=0;i<16;i++){
      const n=page*16+i
      const x=i%4*pitch,y=Math.floor(i/4)*pitch
      g.drawImage(src,x+3,y+3,pitch-6,pitch-6,n%8*size+4,Math.floor(n/8)*size+4,size-8,size-8)
    }
  }
  require('fs').writeFileSync(path.join(__dirname,'../../资源/三英/field_seals.png'),g.canvas.toBuffer('image/png'))
})()
