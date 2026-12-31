// 九宫格原画的各个关节独立转动。每格以关节而非裁框中心定位。
// [原画格，关节坐标，缩放]。握点在掌骨，腕口朝左。
const { loadImage } = require('@napi-rs/canvas')
const path = require('node:path')
const generals = require('./generals.js')
const parts = {
  拳:[0,222,232,.096], 执握:[1,625,212,.098], 托掌:[2,969,246,.111],
  护臂:[3,204,632,.102], 肩甲:[4,616,591,.126], 上臂:[5,1040,631,.09],
  垂袖:[6,329,978,.196], 剑指:[7,564,1086,.113], 扣弦:[8,1122,1015,.094],
}
const dyes = {
  guan:0x367938, zhang:0x26304b, liu:0x205492, hua:0x383248,
  lu_bu:0x76331b, cao_cao:0x413769, zhang_he:0x754d78, zhang_liao:0x754679,
  wei_xu:0x326f50, gongsun_zan:0x1a6c73, li_su:0x5f742e, tao_qian:0x315596,
  song_xian:0x277c85, hou_cheng:0x33449e,
}
// [裁框, 锚点, 缩放]。腿分远近两层，远侧压暗，马具和马毛分色。
function armor(id,key) {
  const rig=generals[id]?.rig
  const front=key[1]==='前', near=key[0]==='左'
  if (key.endsWith('腿')) return [[915,847,278,392],[1046,1205],[front?(near?138:166):(near?61:93),248],front?.249:.234,.254]
  if (key==='前足'||key==='后足') return [[899,1,305,403],[1052,377],[key==='前足'?155:85,248],key==='前足'?.225:-.225,.215]
  if (key==='躯干' && rig==='lancer') return [[481,425,345,396],[621,582],[117,139],.326,.355]
  return ({
    躯干:[[55,13,345,385],[241,240],[111,160],.365,.36],
    盾牌:[[476,3,323,396],[648,210],[171,155],.28,.28],
    披风:[[9,437,410,379],[357,506],[93,99],.284,.273],
    马身:[[0,868,447,367],[290,981],[120,146],.405,.319],
    马首:[[460,842,400,392],[604,1085],[156,144],.255,.251],
  })[key]
}
function shade(g,id,key) {
  const cavalry=key.startsWith('马') || key.endsWith('腿')
  const color=dyes[id], dye=generals[id]?.dye || [color>>16,color>>8&255,color&255]
  const horses=[[155,85,54],[90,77,79],[188,117,69],[132,59,40]]
  const coat=generals[id]?.whiteHorse ? [238,246,255] : horses[(generals[id]?.index||0)%4]
  const shadow=key.startsWith('右') || key==='后足'
  const p=g.getImageData(0,0,256,256),d=p.data
  for(let j=0;j<d.length;j+=4) {
    if(!d[j+3])continue
    const [r,v,b]=[d[j],d[j+1],d[j+2]]
    if(cavalry && r>53 && r-v<39 && v-b<22 && b>=v*.83 && v>=b*.95) {
      const value=(r+v+b)/667
      for(let k=0;k<3;k++) d[j+k]=coat[k]*value+Math.max(0,value-.92)*215
    } else if(b>v*1.14 && b>r*.70) {
      const value=(r+v+b)/282
      for(let k=0;k<3;k++) d[j+k]=dye[k]*value+Math.max(0,value-1)*106
    }
    if(shadow)for(let k=0;k<3;k++)d[j+k]*=.72
  }
  g.putImageData(p,0,0)
}
function register(body) {
  for (const [id,items] of Object.entries(body)) {
    const rig = generals[id]?.rig
    const keys = rig === 'tablet' ? ['垂袖','托掌','剑指','拳'] :
      ['拳','执握','上臂','护臂','肩甲',...(rig === 'bow' ? ['扣弦'] : [])]
    if(rig) {
      delete items.胸甲
      delete items.裙甲
      delete items.宽袖
      if (rig!=='tablet') keys.push('躯干')
      if (rig==='lancer') keys.push('马身','马首','披风','左前腿','右前腿','左后腿','右后腿')
      else keys.push('前足','后足')
      if (rig==='shield') keys.push('盾牌')
    }
    for (const key of keys) items[key] = null
  }
}
async function prepare() {
  const atlas = await loadImage(path.join(__dirname,'群英/gauntlets.png'))
  const gear = await loadImage(path.join(__dirname,'群英/barding.png'))
  const pitch = 418
  if (atlas.width!==pitch*3 || atlas.height!==pitch*3) throw Error('手势原画尺寸有误')
  return (id,key,g)=>{
    g.imageSmoothingQuality='high'
    if (!parts[key]) {
      const [box,[x,y],pivot,sx,sy]=armor(id,key)
      g.save()
      g.translate(...pivot)
      g.scale(sx,sy)
      g.drawImage(gear,...box,box[0]-x,box[1]-y,box[2],box[3])
      g.restore()
      return shade(g,id,key)
    }
    const [i,cx,cy,scale]=parts[key]
    const l=i%3*pitch+5, t=Math.floor(i/3)*pitch+5
    const side=(pitch-10)*scale
    g.imageSmoothingQuality='high'
    g.drawImage(atlas,l,t,pitch-10,pitch-10,128+(l-cx)*scale,128+(t-cy)*scale,side,side)
    if (i<3 || i>6) return
    shade(g,id,key)
  }
}
module.exports={prepare,register}
