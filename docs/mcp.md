# MCP 工具与角色卡

[返回首页](../README.md) · v0.2.3 工具说明

目标是让任何支持工具调用和图片回传的 MCP 客户端完成一次捏人。没有图像能力的客户端仍可读取测量结果。使用 `nuwacraft mcp` 启动服务。当前内置的资产包为 `mh-reference`。

## 连接和发现

以 MCP 2025-11-25 的[生命周期](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle)、[传输](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)及[工具规范](https://modelcontextprotocol.io/specification/2025-11-25/server/tools)为设计基线。客户端启动本地进程，通过 `initialize` 协商版本与 `tools` 能力，发出 `notifications/initialized` 后再用 `tools/list` 和 `tools/call`。

`stdio` 使用 UTF-8，每行一条 JSON-RPC 消息。标准输出只写协议消息，日志走标准错误。每个工具提供 `inputSchema`，返回的 `structuredContent` 与声明的 `outputSchema` 一致。`content` 中兼容返回一份序列化 JSON 文本，图片作为独立的 `image` 块。

## 工具边界

| 工具 | 参数 | 结果 |
| --- | --- | --- |
| `list_parameters` | 可选 `pack_id` 和 `group` | 已安装的资产包、参数范围、默认值、单位、受影响部位及可用视图 |
| `create_character` | `pack_id`、`name`，可选 `preset`、`values` | 新实例的 `character_id`、`revision = 1`、完整参数与测量值 |
| `get_character` | `character_id` | 当前版本、资产包、参数、锁定项和测量值 |
| `edit_character` | `character_id`、`if_revision`、`values`，可选 `preset`、`locked` | 原子提交，返回当前版本、修改前后值及测量值 |
| `preview_character` | `character_id`、`revision`、`framing` | 一张四格 PNG、相机标识、实际渲染的版本及测量值 |
| `save_character` | `character_id`、`revision` | 新建本地 JSON 角色卡并返回持久 `card_id` |
| `load_character` | `card_id` | 从卡片建立一个新实例，版本从 1 开始 |
| `export_character` | `character_id`、`revision`、`format` | 首版仅 `glb`，返回文件 URI、字节数及来源版本 |

角色实例随进程结束释放，卡片在本地持久保存。卡片和导出结果由服务在配置目录内分配新文件名。角色昵称不参与路径拼接。工具不能接受任意绝对路径、脚本或远程下载地址。

## 参数与角色预设

`list_parameters` 返回参数范围、单位、默认值、推荐取景和预设内容。创建和编辑时可传入 `preset`，先应用预设，再应用 `values`。编辑仅使用预设时传入 `"values": {}`。锁定项与预设冲突时整次拒绝。[全部参数和预设](v0.2.3.md)可在离线工坊操作。

用 `{"group":"hair"}` 查询发型、发色和蓬松度。`hair_style` 取整数 0、1、2、3，依次对应无发、侧分、挽髻、短发。应用 `_face` 预设时保留发型组和身体组。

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

`framing` 可取 `body` 或 `head`。预览图片块的 `mimeType` 为 `image/png`，`data` 只存 Base64 数据。较大的 GLB 单独写入本地，避免将网格塞进模型上下文。

## 修改与错误处理

- `values` 是绝对值映射。首版 `shoulder_width` 和 `nose_width` 均为无量纲数，范围 −1 到 1，默认 0。未传入的字段保持不变。相同版本下重复写入相同状态不增加版本。
- 省略 `locked` 保留原锁定清单。提供该字段会整体替换清单，传空数组可解锁。若修改触及原有或本次新增的锁定参数，整次拒绝。解锁和修改分两次进行。
- 版本不匹配时返回 `revision_conflict` 和当前版本。助手先重新读取再决定是否提交。旧的预览或导出请求不会悄悄改用新版本。
- 参数超出资产范围、参数锁定、缺少资产或几何无效等业务错误返回 `isError: true`，包含错误码、字段及恢复提示。失败时不改变角色或产生半份文件。未知工具等协议问题按 JSON-RPC 报错。

## 角色卡

v0.2.3 写入 `schema_version=5`、`evaluator_version="0.2.3"` 和完整的 63 项参数。读取匹配旧版资产摘要的 v0.1、v0.2、v0.2.1 或 v0.2.2 角色卡时，补齐其余参数的中立值，返回 `migration` 说明。原文件保持不变。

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
