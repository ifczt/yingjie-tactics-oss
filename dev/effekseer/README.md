# 战场与转职粒子特效

战场使用 [Effekseer 1.80.8](https://github.com/effekseer/Effekseer/releases/tag/1808) 离线生成的精灵轨迹。按 `中文剧本/base/rules/strategies.toml` 的招式编号选择特效，覆盖当前 244 条计策和武将技，另有横扫、裂关斩与十类普通攻击。焦热由所有施法者共用。大焦热有独立的逐目标火场。

58 个战场工程按动作与元素复用。关羽「武圣断岳」、吕布「无双乱舞」和通用「焦热」保持独立时钟。其余由 44 组技能工程、1 组裂关斩和 10 组普攻组成。武将保留原本的兵器动作、专属图案、配色与徽记，粒子按释放帧、接触帧、军阶和目标位置重新定时与定位。

## 龙凤与火计

龙凤的轮廓由运动中的火焰构成。普通火龙随扇尖抬首，弓身后加速咬向敌将。大火龙从敌将脚下盘升，单位夹在两张同步的火焰图集之间。金凤从「鼓舞」选中格升起，赤凤收翼俯冲，喙尖在伤害生效时到达目标，随后掠过。可看[四招实机](../../artifacts/Effekseer/龙凤四招-火焰凝形实机.mp4)、[实体版与火焰版对比](../../artifacts/Effekseer/龙凤四招-实体与火焰凝形对比.mp4)和[三招动作精修前后](../../artifacts/Effekseer/火龙与双凤-本轮动作精修对比.mp4)。

最新的[两招动作对照](../../artifacts/Effekseer/火龙与赤壁烈焰-游动振翅对比.mp4)含原速演武和半速特写。火龙用 128 节等长骨段把起伏从颈部传到尾尖，第 35 帧咬合。赤凤在第 9、28、48 帧举翼，第 18、37 帧下拍，第二次下拍与伤害同步。帧号从 0 起算。两招沿用战斗事件里的命中时间。

| 演出 | 发射器 | 游戏层 |
| --- | --- | --- |
| 火龙 | `cast_dragon` | 龙身游动，头、脊背和尾焰依次越过弧顶，撞击后顺着原方向继续移动 |
| 大火龙 | `rising_dragon.py` | 按螺旋深度分出身前、身后两段，火星留在龙首和脊背的出生位置 |
| 业火 | `hellfire.py` | 熔岩裂口错峰喷焰，烟中怒目随火势开合 |
| 伪装 | `disguise.py` | 青朱面具交错，重影只跟随生效的角色 |
| 刘备·鼓舞 | `phoenix.py` | 三阶起从选定格正中升起。群体技选自身格，恢复粒子按受益者分别播放 |
| 周瑜·赤壁烈焰 | `red_cliffs.py` | 赤凤在周瑜肩后振翅，第二次下拍时扑向阵心，地火沿十字四臂展开 |
| 陆逊·火烧连营 | `campfire.py` | 营帐向两翼依次起火，逐格受击沿用原有事件时钟 |

上述发射器由 `battle.py` 调用，每个工程保留接触前 36 帧、接触起 49 帧。粒子仍按技能时钟取样。龙凤的火焰轮廓由独立的 64 帧透明图集播放，粒子从口鼻、脊背、翼尖或尾羽的当帧坐标出发。大火龙、火龙和双凤的图集依次为每格 416×320、448×352 和 384×320 像素。

图集由本项目的轨迹、热量场与粒子生成。动作参考 ParticleFX Studio 的[火龙盘旋](https://particlefx.studio/zh/effects/fire-dragon-spiral)与[凤凰涅槃](https://particlefx.studio/zh/effects/phoenix-rebirth)公开演示。重新生成只需 Python 3.9+、Pillow、NumPy 和 C++17 编译器，在仓库根目录运行以下命令。

```sh
python3 dev/effekseer/dragon.py
python3 dev/effekseer/birds.py
```

输出为 `资源/三英/dragon_{back,front,flight}.png` 和 `资源/三英/phoenix_{gold,red}.png`。`dragon.py --proof` 只在 `.dev/efk/spiral/` 生成关键帧预览。仅制作飞龙时用 `python3 dev/effekseer/dragon.py --flight-only` 保留大火龙原图集。修改盘升轨迹后同步 `dragon_raster.cpp` 和 `performance/magic/rising_dragon.rs` 的曲线。双凤姿态挂点写入 `.dev/efk/beasts/birds/{gold,red}.json`，调整动作后用相对胸口的坐标更新 `phoenix.rs` 与 `red_cliffs.rs` 里的 `MARKS`。

## 播放

游戏编译时通过 `include_bytes!` 嵌入 `crates/hero-game/src/performance/magic/effekseer/*.bin`。普通构建和游玩都无需安装特效工具。每帧按原技能时钟从表中取精灵，用游戏内的 GLSL 材质绘制。水墨、刀戟和火线仍沿原有轨迹运动。落空跳过命中层，停顿冻结粒子，伤害、声音与击退继续由战斗事件控制。着色器无法编译时保留基础绘制。原生版用 `SHIN_DEV_OLD_FX=1` 关闭 Effekseer 粒子层，落石和海啸等基础造型仍采用新版。

## 修改与导出

本机制作工具为 macOS ARM64 版。用 Python 3.9+、CMake 3.31、C++17 编译器和上面的官方发行包，在仓库根目录运行以下命令。SDK 指向含 CMakeLists.txt 和 src 的目录。编辑器命令位于 Effekseer.app/Contents/Resources/Effekseer。

```sh
SDK="$PWD/.dev/efk/sdk/EffekseerForCpp1.80.8" \
EFFEKSEER="$PWD/.dev/efk/tool/Effekseer" \
CMAKE="$PWD/.dev/efk/pylib/cmake/data/bin/cmake" dev/effekseer/build.sh
```

- 修改 `author.py` 或 `battle.py` 中的发射器、出生时刻、位置、速度、加速度、旋转、大小与颜色。脚本在 `.dev/efk` 下生成 XML 工程、可编辑的 .efkefc 和运行库使用的 .efk 文件。重建会覆盖同名文件。
- `bake.cpp` 调用官方 C++ Manager，以固定种子 7319 按 60 帧每秒模拟。SpriteRenderer 接收逐粒子的变换、颜色和生存时间。每格 100 个单位，Y 轴向上。Z 的整数部分编码锚点 × 16 + 材质编号，小数部分为每个粒子的噪声相位。编辑器可调发射参数，最终笔触、折射、层次和武器跟随以游戏内演出为准。
- `crescent`、`peerless`、`scorch` 的命中分别在第 58、64、36 帧（从 0 计）。调整预备帧数时同步修改 `effekseer.rs` 的帧偏移。
- 二进制按小端排列。文件头为 u16 帧数和帧数加一项的 u16 精灵偏移表。每条记录 20 字节，由锚点与材质、相位、归一化年龄、RGBA、秒数乘 255 共 8 个字节，以及中心、两条半轴共六个 i16 组成。坐标以地图格为单位，缩放 4096 倍。

## 三英转职

`awakening.py` 生成三套独立工程。刘备用桃瓣和金莲，关羽用青叶和偃月刀风，张飞用雷火和碎石。已编译好 SDK 工具后，单独运行 `python3 -B dev/effekseer/awakening.py` 即可更新 `awaken_*.bin`。修改脚本或重新导出前，另存编辑器中手动修改的工程。

每套工程有 166 帧，第 68 帧对应出招顿帧。第 0、1 层分别在武将身后和身前，第 2 层跟随换甲分界，第 3 层跟随当前刃尖。第 4、5 层根据粒子出生时的刃尖或光带位置抛射。第 6 层取前 36 帧，按进、退场各自时长贴合幕边。

游戏在 `screens/camp/equip/awakening/emit.rs` 中计算动作位置，在 `performance/magic/effekseer/sprites.glsl` 中绘制桃瓣、青叶和金箔。用 `awakening.rs` 中的 `FIGURE_SCALE` 同步调整右侧武将和随身效果，左侧立绘与全屏转场保持原尺寸。

运行 `SHIN_DEV_CAREER=1 ./dev.sh smoke` 查看转职流程。指定 `SHIN_DEV_RECORD` 后，录制文件为每秒 60 帧的 RGBA，画幅见日志，首行为画面顶部。

## 战场锚点

- `crates/hero-game/src/performance/magic/effekseer/battle.rs` 按招式选择工程。0、1 层是主体的地面与前景，2、3 层跟随起手者和兵器尖端，4、5 层采样两条历史轨迹，6、7 层按照每个有效目标的命中时刻分别采样。常规技能的预备、释放、命中帧为 0、18、36。命中后按实际秒数播放。
- `rockfall.rs` 用同一轨迹驱动石体和尾迹。落石、大落石在每个有效目标上方生成，横坐标锁定，垂直加速，从头顶崩碎。场上位置不随受击者后仰漂移。发石车继续沿抛物线投射。
- `effekseer/attack.rs` 的普通攻击用第 16 帧对准接触，挥击和反击共用武器轨迹，命中层由受击事件独立触发。华雄裂关斩以第 30 帧为释放点，沿用逐格到达时间。
- `effekseer/steel.rs` 复用 `attack_blade`、`attack_spear`、`cast_sweep` 和 `cast_spear` 的粒子帧。关羽的刀弧和张飞的螺旋矛锋从 `officers.rs` 读取各兵阶的武器尖端。普攻和反击共用轨迹，伤害事件单独触发命中火星。
- `magic/dragon.rs` 负责关羽普攻横扫的青龙。龙身和爪子沿曲线绘制在队伍背后，`sprites.glsl` 的材质 18 沿脊线铺设鳞片。前景的龙首使用 `资源/三英/azure_dragon_head.png`，正侧面朝右，宽高比 2∶1。替换原画后核对 `dragon_head` 中的眼睛和长须挂点。
- `sprites.glsl` 新增水滴与纸符，保留转职所用的花瓣、叶片和金箔。工程色值 `ffa63d` 和 `fff2aa` 在运行时分别映射到技能主色与高光色。

<details>
<summary>青龙头部原画提示词（内置 imagegen，透明背景）</summary>

绘制一枚原创三国战棋的战斗特效精灵素材。真正透明背景，仅有一只中国青龙的龙头，严格向右的水平正侧脸，轮廓完整，头部宽大占满横幅，角、须、下巴四周留出少量透明边距。龙头处于怒吼冲锋的瞬间，威严凌厉。额头饱满，两根粗壮的分叉鎏金鹿角向左上方后掠，眉骨高挑，一只明亮金色眼睛，长而有力的凸鼻龙吻，张开约30度的上下颚，深红口腔，尖锐象牙白龙牙。翡翠青绿龙鳞、藏青暗部、玉白色眉鬃，浓密的松石青火焰状鬃毛和两条金色龙须向左飘动，左端收在鬃毛中，不画颈部延长或身体。中国传统重彩龙纹结合日系复古战棋的高品质手绘赛璐璐风，粗细分明的深色勾线，明暗大块分明，少而亮的金边与冰青高光，缩到100像素仍能辨认眉眼、龙吻、犄角。无烟雾、无法阵、无龙珠、无外发光、无文字、无徽章、无背景色、无水印。

</details>

## 定向演武

```sh
SHIN_DEV_GENERALS=1 SHIN_DEV_RANKS=1 SHIN_DEV_CONTACTS=1 \
SHIN_DEV_OFFICER=guan_yu,lu_bu,scorch ./dev.sh smoke

# 仅看关羽与张飞的普攻
SHIN_DEV_UNITS=1 SHIN_DEV_ATTACKS=guan_zhang ./dev.sh smoke

# 青龙偃月刀横扫与丈八破阵
SHIN_DEV_GENERALS=1 SHIN_DEV_OFFICER=blade_sweep,pierce SHIN_DEV_CONTACTS=1 ./dev.sh smoke
```

落石演武使用 `SHIN_DEV_OFFICER=rockfall,great_rockfall`。普通攻击和裂关斩用 `SHIN_DEV_UNITS=1 SHIN_DEV_ATTACKS=1 ./dev.sh smoke`，由固定动作时钟驱动实机渲染。未指定录像时每种动作截三帧，指定录像时普攻以半速播放，裂关斩以原速播放。粒子定向检查用 `cargo test --locked -p hero-game --lib --no-default-features performance::magic::effekseer`。

生成三招对比视频时去掉 SHIN_DEV_CONTACTS，另设 SHIN_DEV_RECORD 为原始 RGBA 输出路径。分别在旧版和新版录制同一组演武，保留各自的日志。用 FFmpeg 按日志画幅、60 fps 读取 RGBA，垂直翻转后以 FFV1 无损编码为 take.mkv。将两份 take.mkv 和对应的 record.log 分别放在两个目录里。

```sh
python3 dev/effekseer/compare.py .dev/efk/old .dev/efk/shared
```

合成工具依赖 Pillow 和 FFmpeg，可用 FFMPEG 指定可执行文件。脚本检查事件与帧数，依照演武记录合成一份音效，输出原速和半速连续对比片、无裁切的新版原速演武。
