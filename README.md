# NuwaCraft · 女娲工坊

**女娲下班了，AI 接着捏。**

*Nuwa clocked out. Your AI just clocked in.*

NuwaCraft 是一个可离线运行的 Rust 三维捏人工具。通过原生 [MCP](https://modelcontextprotocol.io/) 或命令行调整体型和面部参数，生成固定四视图，导出静态 GLB。程序内置人体资产，无需启动 Blender、Unity 或 Python。

**v0.1.0** 提供一套中立人体和两个可独立调节的连续参数，分别是肩宽和鼻宽。MCP 支持角色卡保存与恢复。当前使用玉色素模，眼球、毛发、装扮、动作和 InkPose 对接仍在后续计划中。

![肩宽和鼻宽在收窄、中立、加宽三档的实测渲染](docs/comparison.png)

## 试用

用稳定版 Rust 在仓库根目录构建。首次构建需要下载 Cargo 依赖。以下命令适用于 PowerShell。

```powershell
cargo build --release --locked
./target/release/nuwacraft.exe render output/sample 0.5 -0.5
./target/release/nuwacraft.exe demo NuwaCraft.html
```

- 打开 `output/sample/` 查看全身和头部的 `body.png`、`head.png`，以及以米为单位的 `model.glb`。参数顺序是肩宽、鼻宽，范围均为 −1 到 1。省略两项则使用中立值。重复渲染到同一目录会更新这三个文件。
- 双击生成的 `NuwaCraft.html`，拖动滑块、切换全身与头部，点击单格放大。离线页内嵌 25 组实测预览，每个参数提供五档。向下滚动对照中立与当前状态。页面无需服务进程。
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
```

第二项是独立的 Python 标准库测试。详见[验收结果和限制](docs/acceptance.md)。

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

NuwaCraft 自研代码采用 [Apache-2.0](LICENSE)。首批选用的 7 个 MakeHuman 数据文件沿用 [CC0-1.0](https://github.com/makehumancommunity/makehuman/blob/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/LICENSE.ASSETS.md)，可修改、再分发和商用。仓库包含[原始数据](assets/)、[上游许可](assets/LICENSE.ASSETS.md)和[来源与校验值](docs/makehuman-sources.json)。

新增的服装、发型、动作等资产需逐项核对授权。详见[许可边界](docs/assets.md#许可边界)。
