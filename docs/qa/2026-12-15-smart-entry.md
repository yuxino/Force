# 智能录入验收记录

- 日期：2026-12-15
- 分支：`feat/apple-native-refactor`
- 计划：[智能录入](../plans/smart-entry.md)
- 结果：**自动测试、真实配置的兼容 API 解析、签名 v0.2.0 构建与正式安装通过**
- 发布：<https://github.com/yuxino/Force/releases/tag/v0.2.0>（最终版同时包含倒数日与习惯，见 [每日坚持验收](2026-12-15-daily-rituals.md)）。

## 自动检查

| 检查 | 命令 | 结果 |
| --- | --- | --- |
| 工作区检查 | `scripts/check.sh` | 通过；force-app 70 passed / 1 ignored（需真实 Key 的 live smoke）、force-core 138 passed（含倒数日 3 项）、中断进程 2 |
| GPUI UI 测试（含智能录入） | `MACOSX_DEPLOYMENT_TARGET=15.0 cargo test -p force-app --features ui-test-support --locked` | **330 passed / 0 failed / 1 ignored**（最终版含倒数日/习惯 5 项新测试） |
| 功能开关 clippy | `MACOSX_DEPLOYMENT_TARGET=15.0 cargo clippy -p force-app --all-targets --features ui-test-support --locked -- -D warnings` | 通过 |

智能录入相关测试：

- `smart_entry::tests`（6 passed +1 ignored）：URL 拼接与 HTTPS/loopback 限制、`ai.json` 0600 读写往返、聊天响应/代码围栏 JSON 提取、有效/无效解析项校验（含跳过未来补记和未知活动）、四类确认项写入临时 `Store`、本机 loopback HTTP 服务器验证请求路径、Bearer 头、模型字段与响应解析；ignored 项为需环境变量配置的 live provider smoke。
- `smart_entry_ui_tests`（5）：`新建 → 智能录入` 菜单入口与无配置内联错误、预览勾选后仅写入选中的项（并断言标题/摘要宽度大于 160px 且位于行内）、修改输入使旧预览失效且 Escape 关闭、设置 AI 分组在 1040×780 与 780×620 内容宽内并保存/验证配置、loading 时出现光效扫光与光晕。

另修改一条既有设置测试：智能录入设置区使设置页在 1040×780 下变长，旧断言“设置页 max scroll 为 0”改为“打开时页面 offset 为 0”；不是功能回退。

## 真实服务验证

- 用户已在正式应用设置中配置自己的 OpenAI 兼容接口与 Key；配置只保存在本地 `ai.json`（0600），验收过程没有打印或写入日志 Key。
- 以该配置文件作为 `FORCE_AI_CONFIG_PATH` 运行 `cargo test -p force-app --locked --features ui-test-support smart_entry::tests::live_configured_provider_smoke -- --ignored`：**1 passed**（0.78s），实际向配置的兼容接口发送“昨天下午2点到3点半阅读写论文”，解析出至少一项 record/plan。未把真实 Key 写入仓库或测试临时文件。

## 原生验收与安装

- 签名 `Force Dev` 用全新临时数据目录 `/tmp/force-ai-native-test` 启动；CUA 激活后窗口列表出现 1040×812 管理窗口与 88×128 猫钟。临时目录已清理。
- v0.2.0 最终正式构建（含倒数日/习惯）：`scripts/build-macos.sh --production` → `build/Force.app`，bundle id `app.yuxino.force`，版本 0.2.0；签名身份保留；可执行文件 SHA-256 `feee809f8d7c5b2e40ea7b393ccb1808d5d695b019752d651d8951aed77bff88`。
- v0.2.0 最终开发构建：`build/Force Dev.app`，bundle id `app.yuxino.force.dev`；可执行文件 SHA-256 `b4762830e301dec1d15f16ffa5d4f2beed20083e0291b5507d57b4c38d7358fa`。
- 正式安装：v0.2.0 已原子替换 `/Applications/Force.app`，安装副本与构建哈希一致，签名校验通过并启动；最终进程 94162，CUA 窗口列表出现 1040×812 管理窗口与 88×128 猫钟，`force --version` 输出 `Force 0.2.0`。最初智能录入阶段未改正式数据；随后用户明确要求的倒数日/习惯历史录入见 [每日坚持验收](2026-12-15-daily-rituals.md)。

## 动画

- `smart_entry_view.rs` 在 loading 时给 sheet 加一圈低饱和冷灰光晕（`smart-entry-aura`）与顶部一次扫光（`smart-entry-sheen`）；结果行以 240ms opacity 渐显（`smart-entry-reveal`）。全部 one-shot，不做无限循环，不改变布局/点击区域；loading 关闭后光效消失。另在标题左侧加了 28px 的 Bot 图标徽记。
- 智能录入每次打开时清空 prompt，成功写入后也清空；预览行内层显式设置宽度，修复实际截图中 Button wrapper 把标题/摘要压成 0 宽的问题。

## 未验证 / 限制

- 已用用户本机的 Key 对配置的兼容服务完成一次真实 smoke；其他厂商未验证。请求形状与 JSON 往返由 loopback HTTP 测试覆盖。
- 解析质量（模型是否能正确理解某句自然语言）依赖具体服务与模型，本轮无法评价。
- 原生指针和视觉仍受 Screen Recording 权限限制未验证；光效动画的存在/状态由 GPUI 测试覆盖，未做原生帧率或录屏验收。
- 逐项写入使用现有事务 API；若中途某项写入失败，前面的项可能已写入，界面会报错。正常路径已逐项验证。
- 真实中文输入法组合、系统确认对话框后的立即键入仍未在本轮单独验证。
