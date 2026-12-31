// 同一原画导出战场和转职特写两组格子，避免直接在地图上缩小十几倍丢失金属纹路。
const { createCanvas, loadImage } = require('@napi-rs/canvas')
const path = require('node:path')
const fs = require('node:fs')
const reduce = require('../reduce.cjs')
function crop(id,row,col) {
  if(id==='rank_armor') {
    const [x,w,h]=[[102,240,254],[433,314,276],[829,371,302]][col]
    const y=[[54,33,14],[362,335,317],[667,642,626],[974,948,936]][row][col]
    return [x,y,w,h]
  }
  const [x,w]=[[13,354],[379,411],[791,463]][col]
  const [y,h]=[[24,290],[326,295],[632,264],[901,299]][row]
  return [x,y,w,h]
}
async function write(id) {
  const im=await loadImage(path.join(__dirname,id+'.png'))
  const sheet=createCanvas(576,1024), g=sheet.getContext('2d')
  for(let row=0;row<4;row++)for(let col=0;col<3;col++){
    const [x,y,w,h]=crop(id,row,col)
    for(const [size,origin] of [[64,0],[192,256]]) {
      const width=size*7/8,height=Math.round(h*width/w)
      reduce(g,im,x,y,w,h,col*size+(size-width)/2,origin+row*size+Math.round((size-height)/2),width,height)
    }
  }
  const file=path.resolve(__dirname,'../../../资源/三英/'+id+'.png')
  const data=sheet.toBuffer('image/png')
  if(process.argv[2]==='--check') {
    if(!fs.readFileSync(file).equals(data))throw Error(id+' 图集与原画不符')
  } else if(process.argv[2]==='--apply')fs.writeFileSync(file,data)
  else throw Error('请选择 --apply 或 --check')
}
Promise.all(['rank_armor','rank_guards'].map(write)).catch(e=>{console.error(e);process.exitCode=1})
