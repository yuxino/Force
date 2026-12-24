# 智能录入（云端大模型，自带 API Key）

状态：已实现并用真实配置 API Key 验证解析；随 Force v0.2.0 发布 · 日期：2026-12-15 · 分支：`feat/apple-native-refactor`

## 入口与流程

1. `新建 → 智能录入`（`creation-menu-ai`）打开居中 sheet。打开和输入时不联网。
2. 用户在设置页 `AI 录入` 分组填写并保存接口地址、模型和 API Key。默认地址/模型为 DeepSeek：`https://api.deepseek.com` / `deepseek-flash`；任何兼容 OpenAI Chat Completions 的服务都可改地址和模型。
3. 用户输入一段自然语言（最多 4000 字）并**主动点击“解析”**。此时才向配置的接口发送：
   - 用户当前输入的文字；
   - 当前本地日期、时间、时区和星期；
   - 当前 Focus 活动名称列表。
   
   不发送任务、历史记录、时长统计、本地路径或账号标识。模型输出视为不可信内容。
4. 返回结果只接受四种 `items`：`record`（补记）、`plan`（安排）、`task`（待办）、`moment`（随手记）。服务端必须是 JSON；代码会从 ```json 围栏中提取对象，拒绝超过 20 项、超过响应大小或格式错误。
5. 逐项验证后再预览：`activity` 必须精确匹配现有 Focus 活动；标题 1–200 字；安排备注 ≤2000 字；随手记 ≤2000 字；时间使用 `HH:MM` 24 小时制，同日结束必须晚于开始；补记结束时间不得晚于当前本地时间。会跳过并提示无法验证的项。活动不存在、日期/时间无效、活动不匹配都不会写入。
6. 预览中每项可勾选；点`写入 N 项`才调用现有 `Store` 写入 API（`create_completed_record` / `create_plan` / `create_task` / `create_moment`）。写入完成后关闭 sheet 并刷新页面。关闭、取消、Escape、切换页面或修改输入会丢弃尚未确认的解析结果，不写库；每次重新打开以及成功写入后输入框都会清空，预览行标题/摘要使用显式宽度避免被 Button 包装器压成 0 宽。
7. 错误留在表单内：未配置 Key、空输入、超长、网络超时、HTTP 状态码（只显示服务端 message 的前 180 字）、无效 JSON、没有可录入内容或部分结果被跳过都有明确提示。

## 接口与安全边界

- OpenAI 兼容 `POST {endpoint}/chat/completions`；若用户已填完整 `/chat/completions` 路径则不重复拼接。请求包含 `model`、`messages`（一条 system + 一条 user）、`temperature: 0`、`stream: false`；`Authorization: Bearer {key}`。
- 接口必须 HTTPS；仅 `localhost` / `127.0.0.1` / `::1` 允许 HTTP。拒绝 URL 内嵌用户名/密码、query 与 fragment；客户端不跟随重定向；连接 10 秒、总超时 45 秒，响应最多 512 KiB。
- API Key 输入为 masked；只在本机数据目录 `ai.json` 保存，Unix 权限 0600；使用临时文件写入再 rename；错误信息/日志不包含 Key。默认配置不含 Key，未配置时解析在本地直接报错，不发请求。
- `ai.json` 位于 Force 的本地数据目录（开发包为 `app.yuxino.force.dev`，正式包为 `app.yuxino.force`）。删除该文件可重置 AI 配置。
- 无后台请求、无启动时请求、无自动保存。用户在设置中保存的地址/模型/Key 只被后续主动“解析”使用。
- loading 时 sheet 带一圈低饱和冷灰光晕和顶部一次扫光，结果行淡入；全部是一次性动画，不改变点击区域也不循环。

## 已知边界

- 不含流式输出、历史对话、工具调用或自动重试；一次解析最多 20 项。
- 写入是逐项调用现有事务 API；若第 N 项写入失败，前面的项可能已写入，错误提示会明确说明本次未全部完成。正常路径已逐项验证，通常不会触发。
- 解析质量取决于所选模型和用户输入；代码只做结构、范围与活动匹配校验，不会凭空创造活动或日期。
- 自动测试默认不调用真实外部服务；用本机 loopback HTTP 服务器验证请求行、Bearer 头、模型字段、请求/响应 JSON 往返。另有 `live_configured_provider_smoke`（ignored，读取 `FORCE_AI_CONFIG_PATH`）已用用户本机配置的接口实际通过一次；其他厂商未验证。
- 这是用户主动配置的可选外发能力，不改变 Force 的本地数据存储与离线使用能力；设置页与 sheet 中有清楚说明。

## 代码位置

- 解析、校验、配置、请求：`crates/force-app/src/smart_entry.rs`
- 智能录入 sheet、设置 AI 分组：`crates/force-app/src/smart_entry_view.rs`、`crates/force-app/src/settings_view.rs`
- 菜单入口、状态与生命周期：`crates/force-app/src/creation.rs`、`crates/force-app/src/model.rs`、`crates/force-app/src/view.rs`、`crates/force-app/src/main.rs`
- 回归测试：`smart_entry::tests`、`crates/force-app/src/smart_entry_ui_tests.rs`

确认写入的全部所选条目使用单一数据库事务。任何条目校验或数据库写入失败时，整批回滚，已存在的数据保持不变；修正后重试不会重复创建前面的条目。
