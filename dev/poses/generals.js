// 名将的原画编号、身法与出手时间。秒数和格序由 render.cjs 一起导出给战场。
// 曲线每一行是 [秒, 握点横坐标, 握点纵坐标, 兵器角度]，以原画格为坐标系。
const generals = {
  gongsun_zan: {
    rig: 'lancer', whiteHorse: true,
    model:'cast16', name:'公孙瓒', title:'白马义从', skill:'white_riders', form:'WhiteHorse',
    wind:.27, release:.52, impact:.82, spread:0, recover:1.22, life:1.70,
    ready:[109,124,-22],
    art:[[.13,89,141,-8],[.32,76,107,-46],[.43,120,108,-17],[.52,181,111,-3],
      [.61,168,135,9],[.82,146,112,-15],[1.03,110,99,-45],[1.22,97,105,-56],[1.49,118,133,-18]],
  },
  tao_qian: {
    rig: 'tablet',
    model:'cast14', name:'陶谦', title:'徐州赈济', skill:'xuzhou_relief', form:'Granary',
    wind:.36, release:.68, impact:1.02, spread:0, recover:1.43, life:1.90,
    ready:[158,151,-54],
    art:[[.18,149,160,-42],[.36,167,148,-65],[.53,181,123,-77],[.68,188,103,-60],
      [.86,193,119,-42],[1.02,184,136,-22],[1.31,166,155,-36],[1.43,153,146,-60],[1.68,158,143,-67]],
  },
  wei_xu: {
    rig: 'shield',
    model:'cast14', name:'魏续', title:'合围', skill:'pincer', form:'Pincer',
    wind:.24, release:.46, impact:.65, spread:0, recover:.98, life:1.41,
    ready:[91,151,-114],
    art:[[.1,76,147,-137],[.27,64,103,-167],[.36,77,91,-108],[.46,163,130,0],
      [.55,155,140,36],[.65,142,136,9],[.85,94,152,-52],[.98,78,133,-102],[1.25,90,138,-121]],
  },
  hou_cheng: {
    rig: 'lancer',
    model:'cast16', name:'侯成', title:'献马', skill:'remount', form:'Remount',
    wind:.31, release:.58, impact:.91, spread:0, recover:1.26, life:1.69,
    ready:[114,125,-27],
    art:[[.16,92,132,-42],[.33,86,99,-65],[.45,114,93,-65],[.58,158,113,-20],
      [.77,164,138,2],[.91,151,129,-7],[1.13,129,123,-24],[1.26,122,119,-39],[1.51,107,137,-17]],
  },
  li_su: {
    rig: 'bow',
    model:'cast14', name:'李肃', title:'游说', skill:'persuasion', form:'LetterArrow',
    wind:.44, release:.84, impact:1.38, spread:0, recover:1.73, life:2.20,
    ready:[182,155,24],
    // 先垂弓系帛，沉肩仰射，松弦后拉弦手留在肩侧。
    art:[[.15,169,166,37],[.31,183,151,13],[.44,198,118,-13],[.65,217,102,-16],
      [.76,221,101,-16],[.84,229,100,-15],[.93,214,91,-21],[1.15,207,110,-12],
      [1.38,194,134,1],[1.53,188,154,21],[1.73,174,165,34],[1.99,184,149,17]],
  },
  song_xian: {
    rig: 'bow',
    model:'cast14', name:'宋宪', title:'连矢', skill:'double_shot', form:'TwinArrows',
    wind:.30, release:.57, impact:.85, spread:0, recover:1.11, life:1.55,
    ready:[182,153,28],
    art:[[.14,197,135,14],[.30,218,106,-4],[.47,224,110,-2],[.57,232,115,0],
      [.62,218,111,-3],[.73,223,110,-2],[.85,219,111,-1],[1.11,188,142,19],[1.33,176,157,30]],
  },
  lu_bu: {
    model: 'cast04', name: '吕布', title: '无双乱舞', skill: 'peerless_dance', form: 'Peerless',
    wind: .32, release: .61, impact: 1.08, spread: .14, recover: 1.59, life: 2.14,
    // 赤兔抬蹄。横戟卷出第一道刃气，翻腕挑起，再借落蹄之势劈下。
    ready: [119, 133, -35],
    art: [
      [.14, 99, 146, -12], [.31, 64, 123, 1], [.44, 80, 89, -63],
      [.53, 122, 81, -64], [.61, 169, 129, 5], [.72, 145, 146, 30],
      [.86, 88, 119, -36], [.96, 101, 85, -89], [1.02, 139, 87, -64],
      [1.08, 172, 119, -5], [1.22, 150, 139, 19], [1.39, 114, 143, 14],
      [1.59, 98, 115, -16], [1.76, 112, 104, -58], [1.98, 123, 131, -33],
    ],
  },
  zhang_liao: {
    model: 'cast14', name: '张辽', title: '威震逍遥津', skill: 'xiaoyao_roar', form: 'Roar',
    life: 1.62, release: 0.56, impact: 0.67, spread: 0.11, recover: 1.12, wind: 0.38,
    // 以盾掩剑，后撤蓄力。踏出后剑锋沿弧线扫下，回腕护身。
    ready: [86, 151, -115],
    art: [
      [0.16, 65, 137, -148], [0.32, 53, 101, -168], [0.40, 56, 82, -132],
      [0.49, 98, 74, -66], [0.56, 158, 113, -14], [0.67, 178, 144, 18],
      [0.81, 159, 143, 43], [1.03, 113, 133, 16], [1.22, 95, 129, -64], [1.43, 85, 140, -121],
    ],
  },
  zhang_he: {
    model: 'cast16', name: '张郃', title: '巧变奇袭', skill: 'flank_strike', form: 'Flank',
    life: 1.48, release: 0.44, impact: 0.69, spread: 0, recover: 1.00, wind: 0.30,
    // 枪尖先虚晃，向腰后回收，马身前压时平刺，最后挑枪。
    ready: [113, 122, -27],
    art: [
      [0.11, 135, 105, -16], [0.21, 93, 98, -33], [0.31, 58, 117, -10],
      [0.38, 100, 112, -6], [0.44, 176, 109, -3], [0.53, 164, 122, 10],
      [0.69, 148, 105, -21], [0.85, 122, 95, -41], [1.04, 82, 129, -15], [1.25, 102, 124, -23],
    ],
  },
  cao_cao: {
    model: 'cast10', name: '曹操', title: '魏武挥鞭', skill: 'wei_command', form: 'Command',
    life: 1.94, release: 0.74, impact: 0.95, spread: 0.12, recover: 1.43, wind: 0.56,
    // 挺身举枪，短暂停顿号令三军，落枪后保持前指，待军阵散开再收枪。
    ready: [113, 111, -24],
    art: [
      [0.18, 94, 92, -44], [0.38, 75, 70, -96], [0.51, 66, 63, -110],
      [0.61, 83, 66, -89], [0.69, 123, 82, -45], [0.74, 158, 108, -6],
      [0.85, 164, 125, 8], [1.12, 151, 115, 1], [1.36, 146, 117, 2], [1.65, 103, 127, -10],
    ],
  },
}
// 胸甲、马身与兵器关节共用，兵器握点和时钟独立。上挑、劈斩与连击的重心不同。
const tablets = {zhuge_liang:0,sima_yi:4,zhou_yu:1,orig_p150:1,pang_tong:4,
  feng_ji:3,yuan_shao:2,jia_xu:4,guo_jia:3,xun_yu:2,xu_shu:0,fa_zheng:3}
const castRows = typeof module === 'undefined' ? roster : require('./roster.js')
const colors = {青:0x177575,蓝:0x32509c,赤:0xa63327,橙:0xb96221,紫:0x733779,绿:0x2c6745,墨:0x343849,靛:0x303568,金:0xa27a2d,银:0x9baac1}
for (const [index,[id,name,title,face,dress,path,ally,tempo]] of castRows.entries()) {
  const rig = ({盾:'shield',弓:'bow',文:'tablet'})[dress[0]] || 'lancer'
  const rider = rig === 'lancer'
  const base = generals[({shield:'wei_xu',bow:'song_xian',tablet:'tao_qian',lancer:'gongsun_zan'})[rig]]
  const seconds = value => Math.round(value * tempo * 10) / 1000
  const color = colors[dress[1]]
  const dye = [color>>16,(color>>8)&255,color&255]
  const lead = (index%5)-2
  let keys = base.art
  if (rider && path === 'Slash') keys = [
    [.11,103,136,-27],[.26,69,108,-55],[.39,92,83,-59],[.52,167,121,8],
    [.64,157,145,15],[.82,135,142,3],[1.06,94,99,-52],[1.22,97,117,-46],[1.52,116,130,-19]]
  if (path === 'Twin' && rider || path === 'Dragon') keys = [
    [.10,125,118,-13],[.23,78,136,-24],[.38,68,93,-52],[.52,181,104,-5],
    [.62,112,134,2],[.73,92,137,-36],[.82,171,128,-6],[.98,124,129,3],[1.22,89,111,-43],[1.46,119,135,-16]]
  if (rig === 'tablet' && !ally) keys = [
    [.13,152,163,-36],[.34,161,129,-67],[.49,182,102,-82],[.57,186,96,-73],
    [.68,205,122,-16],[.81,201,130,-8],[1.02,184,132,-14],[1.29,173,145,-35],[1.43,159,149,-66],[1.70,155,153,-51]]
  // 收枪沿马首绕回，刃尖避开眼睛。
  if (rider) keys = keys.map(row=>row[0]===1.22 ? [1.22,142,129,-24] : row)
  // 蓄力时横枪在胸前，转刃从帽檐外经过；昂首后再前送。
  if (rider) keys=keys.map(([t,x,y,a])=>[t,x,y,a<-35 && x<108 ? Math.max(-32,a+19) : a])
  const art = keys.map(([t,x,y,a],j)=>[seconds(t), x+lead, y+Math.round(lead*2*Math.sin(j)), a+lead*2])
  generals[id] = {...base, rig, index, name, title, face, dye, path, ally,
    tablet:tablets[id] ?? index%5,
    axe:['xu_huang','xu_chu','pang_de','lei_tong'].includes(id),
    glaive:['guan_xing','guan_ping','ling_tong','ma_dai','xiahou_dun'].includes(id),
    whiteHorse:dress[0]==='白', blade:dress[0]==='戟'?'ji':'spear',
    skill:index ? 'art_'+id : 'sow_doubt', form:'Officer('+index+')',
    art, wind:seconds(base.wind), release:seconds(base.release), impact:seconds(base.impact),
    spread:.047, recover:seconds(base.recover), life:seconds(base.life)+.19}
}
if (typeof module !== 'undefined') module.exports = generals
