# NuwaCraft · 女娲工坊

**女娲下班了，AI 接着捏。**

*Nuwa clocked out. Your AI just clocked in.*

NuwaCraft 是一个面向 AI 助手的三维捏人引擎设计。目标是让助手通过原生 [MCP](https://modelcontextprotocol.io/) 在本地创建角色、查看多角度预览、微调五官和体型，并保存能再次编辑的角色卡。运行时无需启动 Blender 或 Unity。

**当前处于设计与资产验证阶段。** 仓库包含设计文档和一组实测数据，尚无可安装的服务。

## 从一次改肩宽开始

> 把肩膀再加宽一点，鼻子和身高保持原样。让我看看正面和背面。

助手先读取当前角色和参数范围，提出一组局部修改，再查看同一镜头下的前后对比。用户选定版本后保存角色卡。日后给这个人换装、摆动作，仍能认出是同一个人。

![同一比例下收窄、中立和加宽三种肩部投影，圆点标出肩关节定位点](docs/shoulders.png)

这张图来自 [MakeHuman 资产测量](docs/assets.md)，展示原始网格沿正面投影的肩颈局部。圆点是随形变移动的关节定位点。缩肩和扩肩幅度并不对称，两个方向需要各自的形变数据。这里的数值使用 OBJ 原始单位。

## 第一版要证明什么

1. **捏得准。** 分别调整肩宽和鼻宽，能在网格与测量值上看到对应变化。
2. **看得清。** AI 和用户看到相同的正面、斜侧面、侧面、背面预览。对比期间锁定相机和比例。
3. **存得住。** 重启服务后用角色卡恢复同一份几何，能继续编辑，也能导出静态 GLB。

后续再扩展体型、表情、服装、发型和动作。NuwaCraft 提供角色与三维场景数据。[InkPose](https://github.com/zmhhaha/ink-pose) 等下游工具可以据此绘制拳谱、漫画或其他风格的画面。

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

NuwaCraft 自研代码采用 [Apache-2.0](LICENSE)。首批选用的 7 个 MakeHuman 数据文件沿用 [CC0-1.0](https://github.com/makehumancommunity/makehuman/blob/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/LICENSE.ASSETS.md)，可修改、再分发和商用。当前仓库提供[来源与校验值](docs/makehuman-sources.json)和测量图，未打包模型原文件。

新增的服装、发型、动作等资产需逐项核对授权。详见[许可边界](docs/assets.md#许可边界)。
