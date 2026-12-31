// 主线与水墨演出共用游戏窗口。所有素材都来自工程目录。
(() => {
  const webview = window.chrome?.webview;
  const post = window.inkPost = message => webview
    ? webview.postMessage(message)
    : window.webkit.messageHandlers.ink.postMessage(message);
  let engineReady;
  if (webview) {
    // 首次编译 WebGL 着色器可能很慢。先亮出对阵图，等到首帧就绪再开锋。
    engineReady = new Promise(resolve => { window.inkEngineReady = resolve; });
    const params = new URLSearchParams(location.search);
    window.inkGain = Number(params.get("gain") ?? 1);
    window.inkSilent = !window.inkGain;
    webview.addEventListener("message", ({data}) => {
      if (data === "pause") window.toggleInk();
      else window.playCampaign(data, params.has("preview"));
    });
    // 焦点移到子窗口后，暂停与跳过仍由游戏主循环统一处理。
    window.addEventListener("keydown", e => {
      if (!e.repeat && (e.code === "Escape" || e.code === "Space")) {
        e.preventDefault();
        post(e.code === "Escape" ? "skip" : "pause");
      }
    });
    setInterval(() => window.inkPump?.(), 80);
  }
  const error = e => post("error:" + String(e) + " " + (e?.stack || "").slice(0,650));
  window.addEventListener('error', e => error(e.error || e.message));
  window.addEventListener('unhandledrejection', e => error(e.reason));
  const get = id => document.getElementById(id);
  const assets = JSON.parse(get('assets').textContent);
  const files = new Map(assets.map(([name,kind,b64]) => [name,{kind,b64}]));
  for (const [name, file] of files) if(name.endsWith(".webp")) files.set(name.slice(0,-5)+".png",file);
  function bytes(name) {
    const f = files.get(name);
    if (!f) throw new Error("缺少单挑资源 " + name);
    if (!f.data) f.data = Uint8Array.from(atob(f.b64), c=>c.charCodeAt(0)).buffer;
    return f.data;
  }
  function url(name) {
    const data = bytes(name), f = files.get(name);
    const type = ({webp:"image/webp",mp3:"audio/mpeg",png:"image/png",wav:"audio/wav"})[name.split('.').pop()];
    return f.url ||= URL.createObjectURL(new Blob([data], {type}));
  }
  window.duelPack = {bytes, url, text:name=>new TextDecoder().decode(bytes(name)),
    ready:async name=>bytes(name), list:kind=>assets.filter(a=>a[1]===kind).map(a=>a[0]),
    decoded(){}, done:async()=>{}, all:Promise.resolve(), fetched:()=>1, takeMode:false};
  for (const [id, file, slice] of [['face','portrait',34],['words','window',40],['who','plaque',36]]) {
    get(id).style.borderImage = 'url("'+url('a_'+file+'.png')+'") '+slice+' / 1.5 stretch';
  }
  window.toggleInk = () => {
    const pause = get("paused");
    if (!window.entryFrame) {
      if(pause.hidden) window.duel.pause(); else window.duel.resume();
    }
    pause.hidden = !pause.hidden;
  };
  window.playCampaign = async ({scene,spec,lines,faces,fighters}, test) => {
    try {

      const images = Object.values(faces).map(uri => {const img = new Image();img.src=uri;return img});
      await Promise.all(images.map(img=>img.decode()));
      let last, sample = 0;
      const shots = [1.7,4.2,5.35,8.8,13.1,16.2];
      let opening = 0;
      const preview = [.13,.34,.61,.96];
      window.inkHud = 0;
      window.inkClock = time => {
        window.inkReveal?.(time);
        if (test && time >= preview[opening]) post('shot:'+scene+'-开锋'+(++opening));
        const line = lines.find(l=>time>=l.at && time<l.to);
        if (last !== line) {
          last = line;
          get('caption').hidden = !line;
          if(line) {
            get('words').textContent = line.text;
            get('who').textContent = line.name;
            get('face').style.backgroundImage = 'url("'+faces[line.name]+'")';
          }
        }
        if (test && time>=shots[sample]) post('shot:'+scene+'-'+(++sample));
      };
      // 卡面完全不透明时预绘真实战场，保持战斗、对白及音效时钟都停在第零帧。
      const info = await window.inkEntry(scene, fighters, faces, test, async () => {
        if (engineReady) {
          get("preparing").hidden = false;
          window.inkStart();
          await engineReady;
        }
        window.duel.on("end",result=>post('end:'+result.winner));
        const shots = spec.shots.map((shot,i) => i ? shot : {...shot, in:0});
        const first = await window.duel.play({...spec, shots}, {paused:true});
        if (!first) throw new Error("单挑首帧未就绪");
        get("preparing").hidden = true;
        return first;
      });
      window.duel.resume();
      post("start:"+info.length);
    } catch(e) { error(e); }
  };
})();
