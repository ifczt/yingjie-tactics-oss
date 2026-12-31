// 八将的双表情按同一幅原画的眉线配准，不随张口后下颌的长度缩放。
// [源页、裁片左上、宽高、目标左上、缩放、第二格纵向间距]。张郃朝左，装配时转向。
const {loadImage,createCanvas}=require('@napi-rs/canvas')
const path=require('node:path')
const cells={
  liu:[2,140,645,403,544,86,0,.232,0],
  guan:[2,710,49,423,554,77,0,.190,602],
  zhang:[0,894,0,428,442,75,3,.205,444],
  hua:[0,1341,0,409,442,82,1,.198,444],
  zhang_liao:[1,43,0,371,443,73,0,.260,444],
  zhang_he:[1,470,0,397,443,75,0,.213,444],
  cao_cao:[1,921,0,365,443,76,0,.203,444],
  lu_bu:[1,1351,0,396,443,78,2,.214,444],
}
function register(body) {
  for(const id of Object.keys(cells)) body[id].喊杀=body[id].头脸
}
async function prepare(only) {
  const sheets=[]
  for (const [id,[page]] of Object.entries(cells)) {
    if (only && !only.has(id)) continue
    for(const n of id==='liu'?[0,2]:[page]) {
      if(sheets[n])continue
      const src=await loadImage(path.join(__dirname,'群英','veterans'+n+'.png'))
      const g=createCanvas(src.width,src.height).getContext('2d')
      g.drawImage(src,0,0)
      // 透明底上有低透明度的散点，先剔除再缩小，保留边缘的抗锯齿。
      const pixels=g.getImageData(0,0,src.width,src.height), a=pixels.data
      for(let i=3;i<a.length;i+=4)a[i]=Math.max(0,(a[i]-60)*255/195)
      g.putImageData(pixels,0,0)
      sheets[n]=g.canvas
    }
  }
  return (id,key,g)=>{
    if(!cells[id] || !['头脸','喊杀','闭目'].includes(key))return false
    let [page,x,y,w,h,l,t,s,step]=cells[id]
    if(key==='喊杀'){
      y+=step
      if(id==='liu') [page,x,y,w,h,l,t,s]=[0,51,444,368,443,86,3,.255]
    }
    if(key==='闭目')y-=601
    const sheet=sheets[page]
    if (x+w>sheet.width || y+h>sheet.height || l+w*s>256 || t+h*s>256)
      throw Error(id+key+' 原画越界')
    g.save()
    g.imageSmoothingQuality='high'
    g.translate(id==='zhang_he'?l+w*s:l,t)
    g.scale(id==='zhang_he'?-s:s,s)
    g.drawImage(sheet,x,y,w,h,0,0,w,h)
    g.restore()
    return true
  }
}
module.exports={register,prepare}
