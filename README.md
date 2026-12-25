# NuwaCraft · 女娲工坊

**女娲下班了，AI 接着捏。**

*Nuwa clocked out. Your AI just clocked in.*

NuwaCraft 是一个可离线运行的 Rust 三维捏人工具。你可以用浏览器、命令行或原生 [MCP](https://modelcontextprotocol.io/) 调整同一张角色卡，给人物换装、摆武术动作，导出带骨骼的 GLB。核心功能无需 Blender、Unity 或 Python。

**v2.0.0** 提供 104 个内置参数、15 个原生 MCP 工具。默认打开云雀，可切换到岳川。脸型面板包含六组五官联动，全身面板包含八项体型与肌肉控制。将独立 Morph 文件放进本地资产目录，重启服务就能搜索、编辑、锁定和保存新参数。

![云雀和岳川三视图](docs/portraits20.png)

[效果评审与验收](docs/v2.0.md) · [云雀角色卡](docs/samples/lark.json) · [岳川角色卡](docs/samples/peak.json) · [自定义 Morph 示例](examples/morphs/forehead_arc.morph.json)

### 早期版本对照

![仅调整六个精雕参数的四种轮廓](docs/heads12.png)

[霁月灰模六视图](docs/clay12.png) · [设计与验收](docs/v1.2.md) · [霁月角色卡](docs/samples/jade.json)

助手可以把描述整理成体型、五官等 10 类特征，生成带编号的候选图，混合两个角色的脸或身形，再按厘米核对目标。

![青岑的四位候选，半侧脸与冲拳对照](docs/selection11.png)

[设计与实测](docs/v1.1.md) · [九张脸](docs/variants11.png) · [九种身形](docs/bodies11.png) · [青岑角色卡](docs/samples/qingcen.json)

![青柳五式与 InkPose 对应线稿](docs/martial10.png)

[同一张角色卡的新旧对照](docs/faces10.png) · [体型与左右动作](docs/body10.png) · [整体效果评审与验收](docs/v1.0.md) · [GLB 转 SVG 示例](examples/inkpose.py)

## 试用

用稳定版 Rust 在仓库根目录构建。首次构建需要下载 Cargo 依赖。以下命令适用于 PowerShell。

```powershell
cargo build --release --locked
./target/release/nuwacraft.exe sculpt output/jade --preset jade
./target/release/nuwacraft.exe render output/sample --preset willow pose=4 outfit=1
./target/release/nuwacraft.exe sequence output/flow 4,5,6,7,8 --preset willow hair_style=4
./target/release/nuwacraft.exe catalog
./target/release/nuwacraft.exe demo NuwaCraft.html
```

- 双击生成的 `NuwaCraft.html` 进入离线工坊。默认进入「云雀」的上色头像。点「看灰模」检查骨相，点「低头」「抬头」临时检查轮廓。在「动作」里点「播放一轮」。打开「动作编排」可加入当前式或选择「示例三式」，再点「播放编排」或「导出编排 GLB」。在「神采」里拖动圆点改变视线，点「回中」恢复正视。左右拖动观察轮廓，切换面部与全身，点「设为对照」保留当前外观，编辑后按住「按住对照」查看原样。勾选「只换脸」后再选预设，可保持现有身体参数。页面内嵌真实网格，无需网络或服务进程。
- `render` 输出全身和头部四视图 `body.png`、`head.png` 以及 `model.glb`。动作和进度均非零时，GLB 同时带有选定定格和一段骨骼动画。可用 `--preset`、`--card` 或 `--values` 指定参数，也可继续使用旧版的 `render output/sample 0.5 -0.5`。重复输出会更新对应文件。
- 身高范围为 145 到 192 厘米。发型使用整数 0 到 4。动作取 0 到 8，服装取 0 到 2。完整范围可用 `catalog` 查询。
- Linux 和 macOS 构建后使用 `./target/release/nuwacraft`。本次验收平台为 Windows x64。

## 让 AI 捏人

在支持 stdio 的 MCP 客户端中配置可执行文件的绝对路径。以下示例使用 Codex 的 TOML 格式。

```toml
[mcp_servers.nuwacraft]
command = "D:/github/nuwacraft/target/release/nuwacraft.exe"
args = ["mcp"]
```

可以让助手执行这样的操作。

> 用青柳预设创建角色，保留她的脸和发型，换上交领练功服，摆一个侧踢。给我看全身四视图，保存角色卡。再把弓步冲拳、马步架打和侧踢编在一起，导出一段 GLB 动画。

默认数据目录是用户主目录下的 `.nuwacraft`，其中 `cards/` 保存可编辑的角色卡，`exports/` 保存 GLB。可以用 `NUWACRAFT_HOME` 或 `mcp --data-dir DIR` 更改目录，命令行优先。卡片和导出使用支持硬链接的本地文件系统，例如 NTFS。重启后使用保存时返回的 `card_id` 加载。详见 [15 个 MCP 工具](docs/mcp.md)。

也可以直接跑[选角示例](examples/design_character.py)。它用 Python 标准库启动本地 MCP 服务，输出四套九宫格、九张可编辑角色卡和一段三式动画。运行后打开 `output/study/selection.html`，切换正脸、半侧脸、全身和冲拳，选择想继续编辑的人物。

```powershell
python examples/design_character.py target/release/nuwacraft.exe output/study --pick 5
```

## 验收

```powershell
cargo test --release --locked
python tests/acceptance.py target/release/nuwacraft.exe
node tests/studio.cjs target/release/nuwacraft.exe
```

第二项用 Python 标准库测试 MCP，第三项用 Node.js 20+ 对照编辑器与 Rust 的位置、法线和颜色。详见 [v2.0 验收记录](docs/v2.0.md)。

## 设计文档

| 文档 | 解决的问题 |
| --- | --- |
| [系统架构](docs/architecture.md) | 如何在独立进程中计算形变、更新关节并复用同一份场景 |
| [动作编排、NuwaCraft 与 InkPose 的分工](docs/scene-handoff.md) | 从一次弓步冲拳看姿态求解、镜头传递与 SVG 绘制 |
| [人体资产与测量记录](docs/assets.md) | 哪些数据可以复用，如何验证形变与骨架兼容 |
| [MCP 工具与角色卡](docs/mcp.md) | AI 如何发现参数、编辑、看图、保存和导出 |
| [开发顺序与验收](docs/roadmap.md) | 首版边界、回归样例以及后续扩展条件 |

欢迎在 [Issues](https://github.com/zmhhaha/nuwacraft/issues) 提出想捏的角色或操作。最有帮助的反馈会说明希望改变什么、哪些特征应保持不动，以及从哪个角度最容易看出差别。

## 代码与资产许可

NuwaCraft 自研代码采用 [Apache-2.0](LICENSE)。当前选用的 133 个 MakeHuman 数据文件沿用 [CC0-1.0](https://github.com/makehumancommunity/makehuman/blob/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/LICENSE.ASSETS.md)，可修改、再分发和商用。仓库包含[原始数据](assets/)、[上游许可](assets/LICENSE.ASSETS.md)和[来源与校验值](docs/makehuman-sources.json)。

新增的服装、发型、动作等资产需逐项核对授权。详见[许可边界](docs/assets.md#许可边界)。
