# MCP 工具与角色卡

[返回首页](../README.md) · [v2.0.0 说明](v2.0.md) · [v1.2.0 说明](v1.2.md) · [v1.1.0 接口说明](v1.1.md) · [v1.0.0 已实现](v1.0.md)

v2.0.0 保持 15 个 MCP 工具，提供 104 个内置参数，并可从用户数据目录加载最多 64 个自定义形变。角色卡使用 schema 9 / evaluator 2.0.0。`traits` 仍是有限语义词表，未改为自由文本雕刻。详情见 [v2.0.0 说明](v2.0.md)；v1.x 版本说明继续保留。

## 选角与拟合

| 工具 | 参数与结果 |
| --- | --- |
| `search_parameters` | 可选 `query`、`group`、`limit`。按中文标签、别名或英文名查找，默认最多 12 项；当前目录最多 168 项（104 内置加 64 自定义） |
| `generate_variants` | 返回 2 至 9 个独立角色和编号图。默认 `count=9`、`seed=0`、`strength=0.8`、`scope=face`。第一格复制当前角色；脸部候选包含六项面部轴 |
| `compare_characters` | 当前角色排第一位，`others` 传入另外 1 至 8 个角色的引用。返回编号对照图与相对第一位的差异键 |
| `blend_characters` | `other` 指定第二人，`amount` 从 0 到 1，默认 0.5。新角色继承第一人的服装、发型、表情、锁定项、身高和姿势；脸部混合包含六项面部轴 |
| `measure_character` | 返回中立尺寸。可选 `targets_cm` 传肩宽、胸腰臀围的目标值，返回建议值和残差 |
| `evaluate_character` | 返回当前姿势的足部接地、画框、骨架、表面质心、衣物锚点和相应提示 |
| `solve_pose` | `targets` 传手腕或脚踝的世界坐标。返回近似的预设动作、镜向、进度、预览和定位误差 |

以上工具除搜索外，都需要 `character_id` 和 `revision`。对象引用也使用这两个字段。生成和混合可选 `scope`，取 `face`、`body` 或 `both`。生成和对照可选 `framing` 与 `angle`。拟合与姿势搜索只返回建议，需要用 `edit_character` 提交。

```json
{
  "name": "create_character",
  "arguments": {
    "pack_id": "mh-reference",
    "name": "清朗体型",
    "traits": { "build": "lean_athletic", "face_shape": "oval", "eyes": "almond" },
    "values": { "shoulder_width": 0.25 }
  }
}
```

上例中 `values.shoulder_width` 覆盖语义体型映射出的肩宽。完整可运行示例见[选角脚本](../examples/design_character.py)。

## 连接和发现

以 MCP 2025-11-25 的[生命周期](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle)、[传输](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)及[工具规范](https://modelcontextprotocol.io/specification/2025-11-25/server/tools)为设计基线。客户端启动本地进程，通过 `initialize` 协商版本与 `tools` 能力，发出 `notifications/initialized` 后再用 `tools/list` 和 `tools/call`。

`stdio` 使用 UTF-8，每行一条 JSON-RPC 消息。标准输出只写协议消息，日志走标准错误。每个工具提供 `inputSchema`，返回的 `structuredContent` 与声明的 `outputSchema` 一致。`content` 中兼容返回一份序列化 JSON 文本，图片作为独立的 `image` 块。

## 目录与角色管理

| 工具 | 参数 | 结果 |
| --- | --- | --- |
| `list_parameters` | 可选 `pack_id`、`group`、`preset_mode` | 已安装的资产包、参数范围、默认值、单位、受影响部位及可用视图 |
| `create_character` | `pack_id`、`name`，可选 `preset`、`traits`、`values` | 新实例的 `character_id`、`revision = 1`、完整参数与测量值 |
| `get_character` | `character_id` | 当前版本、资产包、参数、锁定项和测量值 |
| `edit_character` | `character_id`、`if_revision`，另传 `preset`、`traits`、`values`、`locked` 中至少一种 | 原子提交，返回当前版本、修改前后值及测量值 |
| `preview_character` | `character_id`、`revision`、`framing`（`body`、`head` 或 `clay`） | 标准四视图，或 1536×1024 灰模六视图 PNG；返回相机标识、实际渲染版本及测量值 |
| `save_character` | `character_id`、`revision` | 新建本地 JSON 角色卡并返回持久 `card_id` |
| `load_character` | `card_id` | 从卡片建立一个新实例，版本从 1 开始 |
| `export_character` | `character_id`、`revision`、`format`，可选 `sequence` | `format` 为 `glb`，序列为 1 至 8 个 1 至 8 的整数，返回文件 URI、字节数及来源版本 |

角色实例随进程结束释放，卡片在本地持久保存。卡片和导出结果由服务在配置目录内分配新文件名。角色昵称不参与路径拼接。工具不能接受任意绝对路径、脚本或远程下载地址。

## 参数与角色预设

`list_parameters` 返回 104 个内置参数以及当前已加载的自定义形变。内置脸部/身体形变由 `face_shape`、`build` 等语义选项联动；额外形变以独立滑块暴露。9 个预设为 `willow`、`ember`、`stone`、三个 `_face` 变体、`jade`、`lark`（云雀）和 `peak`（岳川）。创建和编辑依次应用 `preset`、`traits`、`values`。可单独提交预设或语义特征。锁定项与预设冲突时整次拒绝。参数目录也可在离线工坊操作。

`preset_mode` 支持 `full`、`names`、`none`。不分组默认返回完整预设，分组默认省略预设数值。

用 `{"group":"hair"}` 查询发型、发色和蓬松度。`hair_style` 取整数 0 至 4，依次对应无发、侧分、挽髻、短发、高马尾。应用 `_face` 预设时保留发型组和身体组。

用 `{"group":"look"}` 查看视线、虹膜、眉毛和睫毛，用 `{"group":"skin"}` 查看肤色、唇色和肤质。角色正面朝向镜头时，`gaze_x` 为正表示向画面右侧看。转动观察视角不会改变角色已保存的视线。

```json
{
  "name": "create_character",
  "arguments": {
    "pack_id": "mh-reference",
    "name": "青柳 · 侧望",
    "preset": "willow",
    "values": { "gaze_x": -0.65, "gaze_y": 0.12, "iris_hue": 0.48, "lip_tint": 0.2 }
  }
}
```

## 示例 · 肩宽加一点，鼻子不动

助手先取回实例 `c17` 的第 3 版（这里使用简写 ID，实际调用时请保留服务返回的完整 ID）。假设两个参数当前均为 0，助手选择把肩宽设为 0.5，并锁住鼻宽。下文的调用示例只展示 `tools/call` 的 `params`，省略外层消息。

```json
{
  "name": "edit_character",
  "arguments": {
    "character_id": "c17",
    "if_revision": 3,
    "values": { "shoulder_width": 0.5 },
    "locked": ["nose_width"]
  }
}
```

一次成功修改只增加一个版本。返回的 `structuredContent` 主要字段如下，测量基于[固定资产样本](assets.md)。

```json
{
  "character_id": "c17",
  "revision": 4,
  "changes": { "shoulder_width": { "from": 0, "to": 0.5 } },
  "locked": ["nose_width"],
  "measurements": {
    "unit": "source_obj",
    "shoulder_joint_span": 3.60325,
    "nose_probe_span": 0.15140
  }
}
```

接着请求同一版本的固定四视图。

```json
{
  "name": "preview_character",
  "arguments": { "character_id": "c17", "revision": 4, "framing": "body" }
}
```

`framing` 可取 `body`、`head` 或 `clay`；`clay` 返回六视图检查图，其余返回四视图。图片块的 `mimeType` 为 `image/png`，`data` 只存 Base64 数据。较大的 GLB 单独写入本地，避免将网格塞进模型上下文。

## 动作序列导出

`export_character` 可选接收 `sequence` 数组，长度为 1 至 8，每项是 1 至 8 的整数动作编号。序列使用同一角色、镜向和完整动作进度。每招之后回到中立，再进入下一招。GLB 采样点数为 `1 + 17*n`，时长为 `2.125*n` 秒，默认场景定格在第一招的完整动作峰值。服装、头部方向、左右手型和镜向沿用角色当前参数。

CLI 可用 `nuwacraft sequence DIR 4,7,6 --preset willow` 导出同类序列；`nuwacraft render DIR --card FILE.json` 从角色卡渲染 PNG 和 GLB。参数与预设目录可通过 `nuwacraft catalog` 读取。

## 修改与错误处理

- `values` 是绝对值映射。首版 `shoulder_width` 和 `nose_width` 均为无量纲数，范围 −1 到 1，默认 0。未传入的字段保持不变。相同版本下重复写入相同状态不增加版本。
- 省略 `locked` 保留原锁定清单。提供该字段会整体替换清单，传空数组可解锁。若修改触及原有或本次新增的锁定参数，整次拒绝。解锁和修改分两次进行。
- 版本不匹配时返回 `revision_conflict` 和当前版本。助手先重新读取再决定是否提交。旧的预览或导出请求不会悄悄改用新版本。
- 参数超出资产范围、参数锁定、缺少资产或几何无效等业务错误返回 `isError: true`，包含错误码、字段及恢复提示。失败时不改变角色或产生半份文件。未知工具等协议问题按 JSON-RPC 报错。

## 自定义形变文件

服务启动时从用户数据目录的 `morphs` 子目录读取 `.morph.json` 文件。默认根目录为 `%USERPROFILE%\.nuwacraft`（Windows）或 `$HOME/.nuwacraft`；`NUWACRAFT_HOME` 可改根目录，MCP 也可用 `--data-dir DIR` 指定。`NUWACRAFT_MORPHS` 可直接指定形变目录。内置 14 项形变始终加载，外部文件最多 64 个。

每个文件描述针对固定 `mh-reference-13380` 拓扑的稀疏顶点位移，含 `version`、`topology`、`id`、`label`、`description`、`group`（`face` 或 `body`）和 `deltas`（按顶点索引递增的 `[index, x, y, z]` 数组）。参数范围是 −1 到 1。文件上限 1 MiB，每个文件最多 13,380 个不同顶点；单顶点位移上限为 15 mm。重复 ID、未知字段、错误拓扑、越界索引或无效数据会被拒绝。

```json
{
  "version": 1,
  "topology": "mh-reference-13380",
  "id": "soft_cheek",
  "label": "柔和面颊",
  "description": "调整面颊轮廓",
  "group": "face",
  "deltas": [[5201, 0.0, 0.0, 2.0]]
}
```

角色卡只记录实际使用或锁定的外部形变及其 SHA-256。加载卡片时，本机必须有 ID 和摘要都匹配的形变文件；缺失或内容变化会报资产不匹配。卡片不内嵌形变数据。形变按固定基础网格的顶点索引应用，不能直接用于其它拓扑或资产包。

## 面部灰模检查

`preview_character` 的 `framing` 可设为 `clay`。返回 1536×1024 PNG，固定排布正面、45°、90°、−45°、低头和抬头六视图；统一中立灰模并重置发型、衣着、表情和视线表现，便于观察面部形体。它不修改角色状态。CLI 可用 `nuwacraft sculpt DIR --preset jade` 输出 `clay.png`。`jade` 的显示名为“霁月”；没有 `jade_face` 预设。
## 角色卡

v2.0.0 写入 `schema_version=9`、`evaluator_version="2.0.0"`。已知 schema 1 至 8 的旧卡会迁移到 schema 9；新增内置参数取默认值，旧参数值和锁定项保留，源卡不改写。v1.2.0 的 schema 8 / evaluator 1.2.0 也是已知迁移来源。使用中的外部形变需在加载端以相同 ID 和 SHA-256 提供；保存卡片会记录其依赖摘要。

下面是一个旧版迁移输入示意卡片，`asset_pack.digest` 是占位符，实际保存时由服务写入清单的完整 SHA-256 摘要。卡片只保存可重建人物的输入，派生网格和测量结果在加载时重新求值。

```json
{
  "schema_version": 1,
  "evaluator_version": "0.1",
  "name": "习武者",
  "asset_pack": {
    "id": "mh-reference",
    "digest": "<manifest-sha256>"
  },
  "values": { "shoulder_width": 0.5, "nose_width": 0 },
  "locked": ["nose_width"]
}
```

同一外形可以有多张卡。`character_id` 和 `revision` 只在当前会话中有效，不写进角色卡。发现未知格式、缺失资产或无法复现的求值器版本时，报告所需版本并保留原卡。迁移后保存会生成新卡。
