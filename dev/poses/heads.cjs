// 六列五行，按每一对常态 / 喊杀的实际轮廓定位。相邻头冠会跨过理论格线，
// 以两格间最稀疏的透明带为界，再按主连通域裁出头脸，留下抗锯齿边。
const {createCanvas} = require('@napi-rs/canvas')
module.exports = function cut(sheet, cell) {
  const w = sheet.width / 6, h = sheet.height / 5
  const x = (cell % 6 + .5) * w, y = (Math.floor(cell / 6) + .5) * h
  const n = Math.ceil(Math.max(w,h) * 1.32)
  const g = createCanvas(n,n).getContext('2d')
  g.drawImage(sheet, Math.round(n/2-x), Math.round(n/2-y))
  const pixels = g.getImageData(0,0,n,n), data = pixels.data
  const center = Math.floor(n / 2)
  function seam(delta, horizontal) {
    let best = Infinity, at
    for (let i = -26; i <= 26; i++) {
      const pos = Math.round(center + delta / 2 + i)
      let cost = Math.abs(i)
      for (let k = 25; k < n-25; k++) {
        cost += data[4*(horizontal ? pos*n+k : k*n+pos)+3] / 16
      }
      if (cost < best) { best=cost; at=pos }
    }
    return at
  }
  const l=seam(-w,false), r=seam(w,false), t=seam(-h,true), b=seam(h,true)
  const seen = new Uint8Array(n*n), q=[center*n+center]
  seen[q[0]]=1
  let left=n, right=0, top=n, bottom=0
  for(let j=0;j<q.length;j++) {
    const i=q[j], X=i%n, Y=Math.floor(i/n)
    if (data[i*4+3]<30) continue
    left=Math.min(left,X); right=Math.max(right,X)
    top=Math.min(top,Y); bottom=Math.max(bottom,Y)
    if (X<=l || X>=r || Y<=t || Y>=b) continue
    for(const k of [i-1,i+1,i-n,i+n]) if(!seen[k]) { seen[k]=1; q.push(k) }
  }
  if (q.length < w*h*.30) throw Error('头脸原画分格错误 '+cell)
  for (let i=0; i<seen.length; i++) if(!seen[i]) data[i*4+3]=0
  g.putImageData(pixels,0,0)
  return {image:g.canvas, box:[left,top,right-left+1,bottom-top+1]}
}

// 长须、发髻会改变裁框。按两侧轮廓定头围，用额头、眼角和耳朵配准两种表情。
// 搜索中不计下颌，允许张口时自然下移。采样在 80 像素格完成，最终仍用原分辨率。
module.exports.pair = function pair(sheet,cell,rider,mirror) {
  const faces = [0,1].map(i=>module.exports(sheet,cell+i))
  const N=80
  const samples=faces.map(({image,box})=>{
    const g=createCanvas(N,N).getContext('2d')
    if (mirror) { g.translate(N,0);g.scale(-1,1) }
    g.drawImage(image,...box,0,0,N,N)
    const raw=g.getImageData(0,0,N,N).data
    return Int16Array.from({length:N*N},(_,i)=>raw[i*4+3]<96?-80:(raw[4*i]+2*raw[4*i+1]+raw[4*i+2])/4)
  })
  const [a,b]=samples
  let best=Infinity,correct
  for(let zoom=94;zoom<=106;zoom+=2)for(let dy=-5;dy<=5;dy++)for(let dx=-5;dx<=5;dx++) {
    let cost=5*(dx*dx+dy*dy)+(zoom-100)**2
    for(let y=14;y<56;y+=2) {
      const j=Math.round((y-42)*zoom/100)+42+dy
      for(let x=8;x<77;x+=2) {
        const i=Math.round((x-49)*zoom/100)+49+dx
        cost+=Math.abs(a[y*N+x]-(i>=N?-80:b[j*N+i]))*(x>=40&&y>30?1.7:1)
      }
    }
    if(cost<best) {best=cost;correct=[zoom/100,dx,dy]}
  }
  const [, ,w,h]=faces[0].box
  const scale = (rider?76:94)/(h*.55+w*.45)
  const edges=[]
  for(let y=43;y<65;y++) {
    let x=N-1
    while(x>0 && a[N*y+x]<0) x--
    edges.push(x+1)
  }
  const nose=edges.sort((a,b)=>a-b)[17]/N
  const width=w*scale,height=h*scale
  const left = (rider?146:159)-width*nose
  const top = (rider?89:110)-height
  return faces.map(({image,box},i)=>{
    const [z,dx,dy]=i?correct:[1,0,0]
    const x=left+width*(49-(49+dx)/z)/N, y=top+height*(42-(42+dy)/z)/N
    return g=>{
      g.save()
      g.translate(mirror?x+width/z:x,y)
      if(mirror)g.scale(-1,1)
      g.drawImage(image,...box,0,0,width/z,height/z)
      g.restore()
    }
  })
}
