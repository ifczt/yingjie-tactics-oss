// 单骑接战的对阵图。画布坐标为 1600 × 900，运动和停顿以秒为单位。
// 背景预绘与对阵图并行，刀光劈开画面时才开始计算第一招的时间。
(() => {
  const at = JSON.parse(document.getElementById("signs").textContent);
  const clamp = x=>Math.max(0,Math.min(1,x));
  const ease = x=>1-(1-clamp(x))**3;
  const mix = (a,b,t)=>a+(b-a)*t;
  const paper = document.getElementById('entry');
  function layer(w,h) {
    const c=document.createElement("canvas");
    c.width=w;c.height=h;
    return c.getContext("2d",{willReadFrequently:true});
  }
  async function image(src) {
    const img=new Image();
    img.src=src.startsWith('data:') ? src : window.duelPack.url('card/'+src);
    await img.decode();
    return img;
  }
  // 同一张噪声图的三个通道分别控制纸纹、墨色浓淡和边缘渗化。
  function ground(grain,random) {
    const ctx=layer(1600,900);
    ctx.drawImage(grain,0,0,1600,900);
    const pixels=ctx.getImageData(0,0,1600,900), p=pixels.data;
    for(let y=0,i=0;y<900;y++) for(let x=0;x<1600;x++,i+=4) {
      const dx=x/1600,dy=y/900;
      const noise=(p[i]-128)*.095+(p[i+1]-128)*.058+random()*11-5.5;
      const wash=(p[i+2]-128)*.0011+(p[i+1]-128)*.0009;
      const red=clamp(1.06-Math.hypot(dx*5.6,dy*3.7)+wash)*.84;
      const blue=clamp(1.12-Math.hypot((1-dx)*4.6,(1-dy)*3.1)-wash)*.77;
      const vignette=28*((dx-.5)**2+(dy-.5)**2);
      const v=noise-vignette;
      p[i]=243+v-48*red-158*blue;p[i+1]=232+v-168*red-116*blue;p[i+2]=213+v-171*red-77*blue;p[i+3]=255;
    }
    ctx.putImageData(pixels,0,0);
    return ctx.canvas;
  }

  function portrait(photo, matte, right, grain) {
    const w=768,h=960;
    const ctx=layer(w,h), mask=layer(w,h), speck=layer(w,h);
    ctx.drawImage(photo,0,0,w,h);
    mask.drawImage(matte,0,0,w,h);
    speck.drawImage(grain,0,0,w,h);
    const pixels=ctx.getImageData(0,0,w,h), d=pixels.data;
    const m=mask.getImageData(0,0,w,h).data,n=speck.getImageData(0,0,w,h).data;
    for(let i=0;i<d.length;i+=4) {
      const y=Math.floor(i/4/w)/h;
      const r=d[i],g=d[i+1],b=d[i+2],l=.3*r+.56*g+.14*b;
      const wash=(n[i]-127)*.00064+(n[i+2]-127)*.00038;
      const x=i/4%w/w;
      const inner=Math.min(x,1-x);
      const fade=Math.min((inner+wash*.65)*6, right ? (1-y+wash)*4.5 : (y+wash)*5.2);
      const skin=clamp((r-b)/75)*clamp((r-g)/38);
      const color=.09+.89*skin;
      d[i]=mix(l*(right?.94:1.1),r,color)+(right?0:12);
      d[i+1]=mix(l*.97,g,color);
      d[i+2]=mix(l*(right?1.09:.91),b,color)+(right?7:0);
      d[i+3]=m[i]*clamp(fade)*clamp((m[i]/255+wash)*2.5);
    }
    ctx.putImageData(pixels,0,0);
    return ctx.canvas;
  }

  // 字库红色通道保存有符号距离，绿色通道为笔顺。
  function inscribe(pages,key,colour) {
    const [page,x,w]=at[key];
    const ctx=layer(w,w);
    ctx.drawImage(pages.get(page),x,0,w,w,0,0,w,w);
    const pixels=ctx.getImageData(0,0,w,w),d=pixels.data;
    for(let i=0;i<d.length;i+=4){
      const distance=d[i];
      d[i+3]=255*clamp((distance-116)/23);
      d[i]=colour>>16;d[i+1]=colour>>8&255;d[i+2]=colour&255;
    }
    ctx.putImageData(pixels,0,0);
    return ctx.canvas;
  }

  function brushed(ctx,rand,x,y,angle,width,length,alpha=1) {
    ctx.save();ctx.translate(x,y);ctx.rotate(angle);
    for(let i=0;i<width*2;i++){
      const a=(i/2-width*.5)+rand()*1.2, b=length*(.855+rand()*.145);
      const weight=(1-Math.abs(a/width)*1.85);
      ctx.strokeStyle='rgba(20,13,11,'+(alpha*(.35+.53*rand()))+')';
      ctx.lineWidth=rand()*1.5+weight*2.3+1.2;
      ctx.beginPath();ctx.moveTo(a,-rand()*43);
      ctx.bezierCurveTo(a+rand()*8,b*.3,a+rand()*4,b*.78,a+rand()*7,b+weight*26);
      ctx.stroke();
    }
    ctx.restore();
  }

  const smooth=x=>{x=clamp(x);return x*x*(3-2*x)};
  const seam=y=>958-.365*y;
  // 沿印心落刀。两侧各保留一片纸、毛边和飞白，毛刺固定在纸上，避免逐帧闪烁。
  function splitCard(paper,rand) {
    const sides=[];
    for(const dir of [-1,1]){
      const fragment=document.createElement("canvas");
      fragment.width=paper.width;fragment.height=paper.height;
      const c=fragment.getContext("2d"), scale=paper.width/1600;
      c.scale(scale,scale);
      const rough=y=>Math.sin(.043*y+dir)*3+Math.sin(.104*y)*2+Math.sin(.019*y+dir)*5;
      const edge=(offset,amp)=>{
        const path=new Path2D();
        path.moveTo(dir<0?-1:1601,-1);
        for(let y=-1;y<904;y+=2){
          path.lineTo(seam(y)+dir*(offset+amp*(rough(y)+rand()*7-3)),y);
        }
        path.lineTo(dir<0?-1:1601,903);path.closePath();
        return path;
      };
      c.fillStyle="#28170ef5";c.fill(edge(-21,2.1));
      c.fillStyle="#93572d";c.fill(edge(-13,1.1));
      c.fillStyle="#ffdc91";c.fill(edge(-9,1));
      c.fillStyle="#190f0d";c.fill(edge(-4,.85));
      const clip=edge(1,.72);
      for(let i=0;i<640;i++){
        const y=rand()*976-26,x=seam(y)+dir*(rough(y)-8-rand()**2*48);
        const l=1+rand()**3*69;
        c.fillStyle=i%6===0?"#ffdc98":i%3===0?"#ad713c90":"#1f1411c0";
        c.beginPath();c.ellipse(x,y,.3+rand()**4*3.1,l,.35+(rand()-.5)*.1,0,Math.PI*2);c.fill();
      }
      sides.push({dir,fragment,clip});
    }
    return sides;
  }

  function cutover(pen,rand,seal) {
    const card=document.createElement("canvas");
    card.width=paper.width;card.height=paper.height;
    card.getContext('2d').drawImage(paper,0,0);
    const stage=document.querySelector("main");
    const parts=splitCard(paper,rand);
    const sparks=Array.from({length:133},(_,i)=>{
      const angle=rand()*Math.PI*2;
      const speed=90+rand()**.6*863;
      return {vx:Math.cos(angle)*speed,vy:Math.sin(angle)*speed*.55,
        y:i%3?516+(rand()-.5)*70:rand()*900,life:.45+rand()*.83,
        wait:rand()*.12,size:.6+rand()**3*3.3,ink:i%6===0};
    });
    // 金线先落在印章上。真实交锋从封面打开时起算，此前只画刀光。
    function glint(advance,intensity){
      const a=clamp(advance), y=mix(971,-90,a);
      pen.save();pen.globalAlpha=clamp(intensity);
      pen.translate(seam(900),900);pen.rotate(.35);
      const bloom=pen.createLinearGradient(-58,0,58,0);
      for(const [at,color] of [[0,"#c5570300"],[.39,"#ff9a1060"],[.5,"#fff8c7"],[.61,"#ff9a1060"],[1,"#c5570300"]]){
        bloom.addColorStop(at,color);
      }
      pen.fillStyle=bloom;pen.fillRect(-58,(y-900)*1.065,116,1100);
      pen.fillStyle="#fffce0";pen.fillRect(-1.8,(y-900)*1.065,3.6,1100);
      pen.restore();
      flash(seam(y),y,1,205);
    }
    function flash(x,y,intensity,r){
      if(intensity<=0)return;
      pen.save();pen.translate(x,y);pen.globalAlpha=clamp(intensity);
      const light=pen.createRadialGradient(0,0,0,0,0,r);
      light.addColorStop(0,"#fffee1");light.addColorStop(.13,"#ffdb83d6");
      light.addColorStop(.43,"#ff960747");light.addColorStop(1,"#fd742000");
      pen.fillStyle=light;pen.fillRect(-r,-r,2*r,2*r);
      pen.scale(2.4,.067);pen.fillRect(-r,-r,2*r,2*r);pen.restore();
    }
    return (time)=>{
      const release=clamp(time/.79);
      const gap=1080*smooth(release**.84);
      const scale=paper.width/1600;
      pen.setTransform(scale,0,0,scale,0,0);
      pen.clearRect(0,0,1600,900);
      stage.style.transform=time<1.18 ? 'scale('+(1+.085*(1-ease(time/1.18)))+')' : "";
      window.inkHud=smooth((time-.47)/.46);
      for(const {dir,fragment,clip} of parts){
        if(release>=1) break;
        pen.save();
        pen.translate(766+dir*gap,524+dir*72*release);
        pen.rotate(dir*.047*release);
        const s=1+release*.082;
        pen.scale(s,s);pen.globalAlpha=1-smooth((release-.59)/.39);
        pen.translate(-766,-524);
        pen.drawImage(fragment,0,0,1600,900);
        pen.clip(clip);
        // 墨边比纸上的人像快，开场的目光在两侧多停留几帧。
        pen.drawImage(card,-dir*gap*.72,0,1600,900);
        pen.restore();
      }
      if(time<0) {
        seal(1-smooth((time+.19)/.09));
        glint((time+.255)/.245,1);
        flash(766,524,smooth((time+.20)/.07),203);
      }
      if(time>=0) {
        flash(766,524,1-smooth(time/.36),265+time*600);
        for(const p of sparks){
          const t=(time-p.wait)/p.life;
          if(t<=0||t>=1)continue;
          const k=1-(1-t)**2;
          const x=seam(p.y)+p.vx*k,y=p.y+p.vy*k+92*t*t;
          pen.save();pen.translate(x,y);
          pen.rotate(Math.atan2(p.vy+95*t,p.vx));
          pen.globalAlpha=(1-smooth((t-.18)/.82))*Math.min(1,t*18);
          pen.fillStyle=p.ink?"#25170f":p.size>1.6?"#ffd479":"#fff9dc";
          pen.beginPath();pen.ellipse(0,0,p.size*(1+3.8*(1-t)),p.size*.57,0,0,2*Math.PI);pen.fill();
          pen.restore();
        }
      }
      if(time>=1.4){
        paper.hidden=true;
        window.inkReveal=null;
        // 释放对阵图和练笔层的显存，保留场内绘图层。
        paper.width=1;paper.height=1;card.width=1;
        for(const {fragment} of parts)fragment.width=1;
      }
    };
  }

  window.inkEntry = async (scene,fighters,faces,test,prepare) => {
    let seed=1121;
    const rand=()=>((seed=Math.imul(seed,1664525)+1013904223>>>0)/4294967296);
    const pages=new Map(), glyphs=new Map();
    const keys=[..."新單騎接戰"+fighters.map(f=>f.ink+f.war).join('')].map(c=>(/\d/.test(c)?'s':'b')+c);
    const required=new Set(keys.filter(k=>at[k]).map(k=>at[k][0]));
    const [grain, photos, masks] = await Promise.all([
      image('grain.webp'),Promise.all(fighters.map(f=>image(faces[f.name]))),
      Promise.all(fighters.map(f=>image(f.matte))),
      Promise.all([...required].map(async n=>pages.set(n,await image('signs/'+String(n).padStart(2,'0')+'.webp'))))
    ]);
    const bg=ground(grain,rand);
    const portraits=photos.map((photo,i)=>portrait(photo,masks[i],i,grain));
    const ink=layer(1600,900);
    brushed(ink,rand,948,82,-1.31,72,380,.17);
    brushed(ink,rand,881,315,-1.54,16,277,.13);
    brushed(ink,rand,656,681,1.71,75,404,.19);
    brushed(ink,rand,674,898,1.95,20,223,.13);
    for(let i=0;i<66;i++){
      const x=845+(rand()-.5)*473,y=rand()*900;
      ink.beginPath();ink.ellipse(x,y,1+rand()**3*10,1+rand()**2*6,rand()*3,0,Math.PI*2);
      ink.fillStyle=i%5?'#1c110dd9':'#d59c4899';ink.fill();
    }
    brushed(ink,rand,974,-80,.34,224,552);
    brushed(ink,rand,735,578,.24,134,468);
    brushed(ink,rand,677,576,.19,51,494,.32);
    for(let i=0;i<53;i++){
      const x=592+(rand()-.5)*99,y=534+(rand()-.5)*108;
      ink.beginPath();ink.ellipse(x,y,.6+rand()**4*15,.55+rand()**5*6,rand()*.64-.25,0,Math.PI*2);
      ink.fillStyle=i%4?'#201512cd':'#ca8a3eaa';ink.fill();
    }
    const seal=layer(180,180);
    seal.translate(90,90);seal.rotate(-.073);
    seal.beginPath();
    for(let i=0;i<112;i++){
      if(i%28===0&&i)seal.rotate(Math.PI*.5);
      seal.lineTo(-67+(i%28)*4.9,-67+rand()*7-3);
    }
    seal.closePath();seal.fillStyle='#bb130a';seal.fill();seal.strokeStyle='#610b05';seal.lineWidth=3;seal.stroke();
    const width=2400,scale=width/1600;
    paper.width=width;paper.height=900*scale;
    const pen=paper.getContext('2d');
    function sign(char,x,y,size,color){
      const key=(/\d/.test(char)?'s':'b')+char;
      if(!at[key]) {
        pen.fillStyle='#1b1110';pen.font='bold '+size*.83+'px STKaiti,serif';pen.textAlign='center';
        pen.fillText(char,x,y+size*.31);return;
      }
      const cache=key+color;
      if(!glyphs.has(cache))glyphs.set(cache,inscribe(pages,key,color));
      pen.drawImage(glyphs.get(cache),x-size/2,y-size/2,size,size);
    }
    function column(text,x,y,size,color) {
      pen.font='bold '+size+'px "Songti SC",STSong,serif';
      pen.textAlign="center";pen.fillStyle=color;
      [...text].forEach((c,i)=>pen.fillText(c,x,y+i*size*1.13));
    }
    function stampSeal(alpha,stamp=1){
      pen.save();pen.translate(766,524);pen.globalAlpha=alpha;
      pen.scale(2.7-1.7*stamp,2.7-1.7*stamp);
      pen.drawImage(seal.canvas,-90,-90);sign("新",0,0,111,0xffdd70);pen.restore();
    }
    function draw(t,clean=false){
      const letters=1-smooth((t-2.67)/.355);

      pen.setTransform(scale,0,0,scale,0,0);
      pen.drawImage(bg,0,0);
      const swipe=ease((t-.04)/.6);
      pen.save();pen.globalAlpha=swipe;
      pen.drawImage(ink.canvas,0,-140*(1-swipe));pen.restore();
      fighters.forEach((hero,i)=>{
        const [cx,cy,fw,,dir]=hero.crop;
        const v=ease((t-i*.2)/.72),drift=Math.min(1,t/4);
        const w=Math.max(580,Math.min(821,(i?367:323)/fw))*(1.018-.018*drift);
        const h=w*1.25;
        const centreX=(i?1393:263)+(i?1:-1)*(185*(1-v)+12*(1-drift));
        const centreY=i?367:549;
        pen.save();pen.translate(centreX,centreY);
        pen.scale(dir===(i?1:-1)?-1:1,1);
        pen.globalAlpha=v;pen.drawImage(portraits[i],-cx*w,-cy*h,w,h);pen.restore();
        const nameTime=letters*ease((t-.35-i*.17)/.42);
        const chars=[...hero.ink],fit=Math.min(125,253/chars.length);
        const x=i?969:630,top=i?548:105;
        pen.save();pen.globalAlpha=nameTime;pen.translate(0,28*(1-nameTime));
        chars.forEach((ch,j)=>sign(ch,x,top+j*fit,fit*1.2,0x170e0b));
        const color=i?0x0a4d79:0xb21208;
        column(hero.name,x+(i?87:-95),top-5,37,i?'#0b446b':'#a3120b');
        const baseline=i?799:360;
        column('武力',x-(i?69:113),baseline-5,29,'#211512');
        const digits=[...String(hero.war)];
        const size=digits.length===3?90:103;
        pen.globalAlpha=letters*ease((t-.61-i*.17)/.28);
        digits.forEach((c,j)=>sign(c,x+(i?28:-27)+(j-(digits.length-1)/2)*size*.559,baseline,size,color));
        pen.restore();
      });
      pen.save();
      [...'單騎接戰'].forEach((c,i)=>{
        pen.globalAlpha=letters*ease((t-.3-i*.085)/.25);
        sign(c,890-i*28,82+i*89,105,0xf6cb74);
      });
      pen.globalAlpha=letters*ease((t-.7)/.3);
      pen.translate(942,161);pen.rotate(.277);
      column('單騎接戰',0,0,43,'#f6e3b8');pen.restore();
      const stamp=ease((t-.93)/.2);
      if(!clean) stampSeal(stamp,stamp);
    }
    const cutSound=window.inkSilent?null:new Audio(window.duelPack.url('sfx/swing-2.mp3'));
    if(cutSound) cutSound.volume=clamp(window.inkGain??1)*.62;
    paper.hidden=false;
    draw(0);
    window.inkPost("entry");
    return new Promise((resolve,reject)=>{
      let last=performance.now(), time=0, captured=false, loading=false, first=null;
      function update(now) {
        if (window.entryFrame!==update || now<=last) return;
        const elapsed=Math.min(.08,(now-last)/1000);last=now;
        if (!document.getElementById("paused").hidden) return;
        time+=elapsed;
        if(!loading && time>1.16) {
          loading=true;
          prepare().then(info=>{first=info}).catch(error=>{
            window.entryFrame=null;reject(error);
          });
        }
        // 机器较慢时保留完整对阵图，首帧未就绪绝不拉开画面。
        if(!first)time=Math.min(time,2.97);
        if(time<3.035)draw(time);
        else {
          if(!window.inkReveal){
            draw(3.035,true);
            window.inkReveal=cutover(pen,rand,stampSeal);
            cutSound?.play().catch(()=>{});
            if(test) window.inkPost("shot:"+scene+"-落刀");
          }
          window.inkReveal(Math.min(0,time-3.3));
        }
        if(test && !captured && time>2.1){
          captured=true;
          window.inkPost("shot:"+scene+"-对阵");
        }
        if(time>=3.3){window.entryFrame=null;resolve(first)}
      }
      window.entryFrame=update;
      function frame(now){update(now);if(window.entryFrame)requestAnimationFrame(frame)}
      requestAnimationFrame(frame);
    });
  };
})();
