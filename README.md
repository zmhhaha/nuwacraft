# NuwaCraft · 女娲工坊

**女娲下班了，AI 接着捏。**

*Nuwa clocked out. Your AI just clocked in.*

NuwaCraft 是一个可离线运行的 Rust 三维捏人工具。通过原生 [MCP](https://modelcontextprotocol.io/) 或命令行调整体型和面部参数，生成固定四视图，导出静态 GLB。程序内置人体资产，无需启动 Blender、Unity 或 Python。

**v0.2.2** 新增双眼视线、虹膜、眉毛、上睫毛、肤色和唇色控制。离线编辑器、命令行和 MCP 共用 59 项参数，保留青柳、丹枫、玄岩三套人物及对应的局部换脸预设。面部采用风格化顶点着色，颈部下方保留青色素模。暂不支持眨眼、发型、换装和动作。

![青柳、丹枫、玄岩在同一体型下的面部效果与上一版对照](docs/characters022.png)

## 试用

用稳定版 Rust 在仓库根目录构建。首次构建需要下载 Cargo 依赖。以下命令适用于 PowerShell。

```powershell
cargo build --release --locked
./target/release/nuwacraft.exe render output/sample --preset willow height_cm=175
./target/release/nuwacraft.exe render output/face --preset stone_face jaw_width=0.5
./target/release/nuwacraft.exe demo NuwaCraft.html
```

- 双击生成的 `NuwaCraft.html` 进入离线工坊。在「神采」里拖动圆点改变视线，点「回中」恢复正视。左右拖动观察轮廓，切换面部与全身，按住对比中立形体。勾选「只换脸」后再选预设，可保持现有身体参数。页面内嵌真实网格，无需网络或服务进程。
- `render` 输出全身和头部四视图 `body.png`、`head.png` 以及静态 `model.glb`。可用 `--preset` 或 `--values` 指定参数，也可继续使用旧版的 `render output/sample 0.5 -0.5`。重复输出会更新对应文件。
- 身高范围为 145 到 192 厘米。其他参数范围为 −1 到 1，见[参数、预设与验收记录](docs/v0.2.2.md)。
- Linux 和 macOS 构建后使用 `./target/release/nuwacraft`。本次验收平台为 Windows x64。

## 让 AI 捏人

在支持 stdio 的 MCP 客户端中配置可执行文件的绝对路径。以下示例使用 Codex 的 TOML 格式。

```toml
[mcp_servers.nuwacraft]
command = "D:/github/nuwacraft/target/release/nuwacraft.exe"
args = ["mcp"]
```

可以让助手执行这样的操作。

> 用 mh-reference 创建一个角色，把肩宽调到 0.5，鼻宽调到 −0.5。给我看头部四视图，然后保存角色卡并导出 GLB。

默认数据目录是用户主目录下的 `.nuwacraft`，其中 `cards/` 保存可编辑的角色卡，`exports/` 保存 GLB。可以用 `NUWACRAFT_HOME` 或 `mcp --data-dir DIR` 更改目录，命令行优先。卡片和导出使用支持硬链接的本地文件系统，例如 NTFS。重启后使用保存时返回的 `card_id` 加载。详见 [8 个 MCP 工具](docs/mcp.md)。

## 验收

```powershell
cargo test --release --locked
python tests/acceptance.py target/release/nuwacraft.exe
node tests/studio.cjs target/release/nuwacraft.exe
```

第二项用 Python 标准库测试 MCP，第三项用 Node.js 20+ 对照编辑器与 Rust 的位置、法线和颜色。详见 [v0.2.2 验收记录](docs/v0.2.2.md)。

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
