# 人体资产与测量记录

[返回首页](../README.md) · 资产预研

**先验证一个容易被忽略的问题。** 肩膀变宽时，手臂的旋转中心会不会留在原地？我们用一组固定版本的 MakeHuman 数据做了离线测量。下文给出源资产的测量方法，v0.1 的独立运行结果见[验收记录](acceptance.md)。

![三种肩宽及肩关节定位点的正面投影](shoulders.png)

## v0.2.1 扩展

新增 100 份逐文件核对 CC0 声明的目标形变数据。固定清单现含 133 个文件，编译期嵌入并按摘要校验。眼部曲面由 NuwaCraft 根据眼睑插值生成，未引入额外纹理。[参数清单与验收](v0.2.1.md)包含分组和使用示例。

## v0.2 扩展

固定提交和基础拓扑保持不变。[清单](makehuman-sources.json)新增 26 份明确标记 CC0 的形变文件，包括头部、双眼、下颌、鼻部深度、嘴宽、上臂与前臂、大腿与小腿。全部 33 个文件编译进程序并核对 SHA-256。[形变组合及限制](v0.2.md)中说明了面部隔离与身高约束。下文 7 个文件是 v0.1 的基准样本。

## 固定样本

使用 MakeHuman 提交 [a8bc2d54ff0ac92e78ff71431b1023eda42bf482](https://github.com/makehumancommunity/makehuman/tree/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/makehuman/data)，下列路径相对于 `makehuman/data/`。

| 文件 | 实测内容 | 用途 |
| --- | --- | --- |
| [3dobjs/base.obj](https://github.com/makehumancommunity/makehuman/blob/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/makehuman/data/3dobjs/base.obj) | 共 19,158 个顶点，`body` 面使用 13,380 个 | 基础网格和辅助点 |
| [rigs/default.mhskel](https://github.com/makehumancommunity/makehuman/blob/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/makehuman/data/rigs/default.mhskel) | 163 根骨骼，326 个关节定位定义 | 从形变后的顶点重算关节 |
| [rigs/default_weights.mhw](https://github.com/makehumancommunity/makehuman/blob/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/makehuman/data/rigs/default_weights.mhw) | 与上述骨架同为版本 110 | 后续蒙皮验证 |
| [targets/measure](https://github.com/makehumancommunity/makehuman/tree/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/makehuman/data/targets/measure) 下的 `measure-shoulder-dist-{decr,incr}.target` | 分别有 5,920 和 5,568 条位移 | 肩宽 |
| [targets/nose](https://github.com/makehumancommunity/makehuman/tree/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/makehuman/data/targets/nose) 下的 `nose-width1-{decr,incr}.target` | 分别有 62 和 60 条位移 | 鼻宽 |

关节定位共引用 1,117 个不同顶点，其中 982 个在 `body` 面所用顶点集合之外。比如 `upperarm01.L____head` 依赖索引 14046 到 14053。若一开始就只保留可见人体，肩关节的原始定位数据会丢失。

## 如何复核

1. 保留 OBJ 中 `v` 行的出现顺序。OBJ 面引用的正顶点索引从 1 开始，读入时减 1。上表中的形变文件和骨架定义已使用从 0 开始的顶点编号。
2. 从未变形的顶点复制工作网格。参数 `p` 取负时选择 `decr`，取正时选择 `incr`，把每行位移乘以 `abs(p)` 加到指定顶点。零值不加位移。始终在原始空间测量，保留源文件比例。
3. 分别取 `upperarm01.L____head` 与 `upperarm01.R____head` 所引用顶点的平均 X 坐标。两者之差的绝对值记为 `shoulder_joint_span`。取顶点 6899 和 115 的 X 坐标差绝对值，记为 `nose_probe_span`。
4. 肩宽和鼻宽各取下表第一列的五个值，两两组合。按肩宽参数查第二列，按鼻宽参数查第三列。例如肩宽取 +0.5、鼻宽取 −0.5 时，两项间距应分别为 3.60325 和 0.13340。

| 参数 | 肩关节定位点间距 | 鼻部测试点间距 |
| ---: | ---: | ---: |
| −1.0 | 3.08625 | 0.11540 |
| −0.5 | 3.22025 | 0.13340 |
| 0.0 | 3.35425 | 0.15140 |
| +0.5 | 3.60325 | 0.17040 |
| +1.0 | 3.85225 | 0.18940 |

已用上述源文件核对全部 25 组组合，两项测量均与表中数值一致。肩宽和鼻宽形变涉及的顶点没有重叠。此结论仅针对本次选取的四份形变文件。

以上均为原始 OBJ 单位的回归测试值。肩关节间距与衣服外沿宽度是两种测量，鼻部测试点只用来确认位移。服务输出常规尺寸前应先校准单位和人体测量标志点。图中沿 Z 轴正交投影 `body` 面，截取 Y 约 4.15 到 6.36 的肩颈区域，按相同比例叠加关节圆点。

## 资产包约定

- **来源可追溯。** 清单逐文件记录相对路径、来源 URL、作者、版本、内容 SHA-256、授权文件和再分发条件。资产包标识由规范化清单的摘要确定，角色卡保存该标识。
- **拓扑可检查。** 对源顶点顺序、基准坐标和面索引计算指纹。形变、关节、权重和衣物映射各自声明依赖的指纹。同样的顶点数不能保证编号相同。
- **不兼容时明确失败。** 缺失依赖、摘要不符、顶点越界或拓扑不符时，指出具体文件与所需版本。加载旧卡时不得擅自替换为新版资产。
- **支持多套人体。** 给不同拓扑分别制作参数映射。例如两个资产包都可以提供 `shoulder_width`，但各自持有匹配的形变、骨架和衣物映射。缺失参数由能力清单显式报告。
- **离线使用。** 安装或导入资产与日常编辑分离。只从配置的资产目录读取清单声明的文件，禁止路径越界。v0.1 将固定资产直接嵌入可执行文件。外部资产包导入属于后续规划。

## 许可边界

**自研代码采用 [Apache-2.0](../LICENSE)。** NuwaCraft 将独立实现资产加载、形变、骨骼与蒙皮、预览、导出和 MCP 服务。[MakeHuman 上游许可 B、C、D 节](https://github.com/makehumancommunity/makehuman/blob/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/LICENSE.md)区分程序、随附资产和输出。MakeHuman 的程序代码、着色器和界面图标受 AGPL-3.0-or-later 约束，均未纳入本项目。

**首批 7 个数据文件沿用 [CC0-1.0](https://github.com/makehumancommunity/makehuman/blob/a8bc2d54ff0ac92e78ff71431b1023eda42bf482/LICENSE.ASSETS.md)。** 这些文件可修改、转换格式、再分发和商用。单独使用这些数据不会要求独立编写的引擎采用 AGPL。

| 核验对象 | 许可声明的位置 |
| --- | --- |
| 基础网格和 4 份肩宽、鼻宽形变文件 | 各文件第 3 行明确声明于 2020 年 9 月以 CC0 发布 |
| 默认骨架与蒙皮权重 | 两个 JSON 文件的 `license` 字段均为 `CC0` |

[上游来源清单](makehuman-sources.json)记录固定提交、原始文件地址、版权信息、许可证和 SHA-256。保留这些信息是为了追溯来源，CC0 本身不要求署名。复核时直接对下载的原始字节计算 SHA-256，避免编辑器或 Git 转换换行符。资产包若转换了格式，另记转换后文件的摘要。

本仓库在 [assets](../assets/) 分发这 7 个原文件和[上游 CC0 声明](../assets/LICENSE.ASSETS.md)。构建时保留文件原始字节，启动时按固定摘要核对。[肩宽测量图](shoulders.png)由项目根据基础网格、两份肩宽形变和默认骨架的关节定义生成。

**其他资产逐项核验。** 新增自制资产时单独声明许可。引入社区服装、发型、材质或动作时，先核对修改、商用、署名和再分发条件。角色卡默认只引用资源标识。若资产不允许随模型再分发，导出时应指出受限资源并提供排除选项。
