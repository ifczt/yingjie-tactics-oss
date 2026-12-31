# 新英杰传 · 三国战棋开源版

用 Rust 和 Macroquad 开发的回合制战棋项目，基于 [Eiketsuden Reloaded](https://github.com/jeiel85/eiketsuden-reloaded) 改编。这里可以阅读战斗规则、运行汜水关示例，或从示例数据开始制作自己的关卡。

**本仓库提供引擎源码和一个静音示例。** 界面以中文为主，示例沿用上游的韩文剧本和像素素材。完整中文战役、原作转换数据、高清素材包、安装包中的单挑渲染器、音视频和可执行文件均未随仓库发布。

## 快速开始

安装 [Rust stable](https://www.rust-lang.org/tools/install) 和系统 C/C++ 构建工具。macOS 需要 Xcode 命令行工具，Windows 可使用带有 C++ 桌面开发组件的 Visual Studio Build Tools。首次构建需要联网下载依赖。

在终端运行以下命令。示例从仓库内的 `data/base` 读取数据。

```sh
git clone https://github.com/ifczt/yingjie-tactics-oss.git
cd yingjie-tactics-oss
cargo run --locked -p hero-game --no-default-features -- --data data/base
```

方向键移动，回车或空格确认，Esc 取消。要检查关卡文件，可以在仓库根目录运行下列命令，无需打开游戏窗口。

```sh
cargo run --locked -p hero-tools -- info data/base
cargo run --locked -p hero-tools -- validate data/base
```

## 从哪里读代码

| 想了解的内容 | 入口 |
| --- | --- |
| 回合、移动、战斗结算、剧情脚本与存档 | [hero-core](crates/hero-core/src) |
| 地图、人物、界面与输入 | [hero-game](crates/hero-game/src) |
| 挥刀、光影、受击和反击衔接 | [战场光影](docs/战场光影.md) · [着色器](crates/hero-game/src/performance/lighting) |
| 专属技能和粒子特效 | [技能制作规范](docs/武将技能制作规范.md) · [离线特效工具](dev/effekseer) |
| 关卡和对白 | [汜水关战斗](data/base/battles/p1_sishui.toml) · [事件剧本](data/base/dramas/sishui.drama) · [数据包格式](docs/MODDING.md) |
| 数据检查与本地导入 | [hero-tools](crates/hero-tools/src) · [hero-import](crates/hero-import/src) |

`local-campaign` 是完整本地工程的可选功能，依赖未发布的中文剧本和资源。构建本仓库时请使用上面的命令。部分美术工具、演武文档和测试引用本地工程文件，示例不会展示全部高清演出。制作自己的数据包时，可将 `data/base` 复制至新目录，并用 `--data` 指向该目录。

## 来源与许可

- 引擎和工具代码沿用 [GPL-3.0-or-later](LICENSE)。本分支在上游代码基础上增加中文界面、武将成长、战场演出与开发工具。上游项目说明保留在 [README.upstream.md](README.upstream.md)。
- 示例剧本与规则数据来自 [Eiketsuden Reloaded contributors](https://github.com/jeiel85/eiketsuden-reloaded)，按 [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) 发布。本版移除了示例战斗和对白中的外部音频引用。
- 图片、字体及第三方代码分别遵循各自许可。示例字体补入了 Noto Sans SC 的简体字形。详见 [CREDITS.md](CREDITS.md)、[字体许可](data/base/fonts)和[第三方说明](授权说明)。
- 本项目为非官方作品，与光荣特库摩无关联。请勿把本地转换的原作数据、个人存档或未经授权的素材提交到仓库。
