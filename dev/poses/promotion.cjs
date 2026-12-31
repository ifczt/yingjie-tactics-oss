// 新阶各有独立连续原画。同阶两军共用造型和接触点，蓝色军服按阵营配色。
// 只取蓝色面料的饱和分量，保留金、银、肤色、墨线和透明边缘。
const ranks = [
  'guard_cavalry_master','outlaw_master',
  ...['band','sorcerer','supply','beast','martial','tribe'].flatMap(id=>[2,3,4].map(n=>id+'_'+n))
]
function uniform(cells) {
  for (const {data} of cells) {
    for (let p=0;p<data.length;p+=4) {
      if(data[p+3]===0)continue
      const r=data[p],g=data[p+1],b=data[p+2]
      const blue=b-Math.max(r,g)
      if(blue<=0)continue
      const amount=Math.min(1,blue/24)*Math.min(1,blue/Math.max(1,b*.25))
      const shade=Math.min(r,g)
      data[p]=r+(shade-r)*amount
      data[p+1]=g+(shade+.78*(b-shade)-g)*amount
      data[p+2]=b-(b-shade)*.67*amount
    }
  }
}
module.exports={ranks,uniform}
