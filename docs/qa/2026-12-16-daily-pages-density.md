# 倒数日与习惯页面密度调整验收记录

日期：2026-12-16 · 发布线：v0.4.0（本阶段构建时 Cargo 版本仍为 0.3.1）

结果：**页面层级、卡片密度、紧迫感提示与原生布局检查通过。**

## 调整

- 两个页面去掉与工具栏重复的“重要的日子 / 每天坚持”大标题和说明，改为一行摘要加右侧主按钮：倒数日只显示总数，避免把最近一项误读成整体；习惯显示总数和今日完成情况。
- 倒数日卡片将大数字和状态合并为“还有 / 只剩 / 已过 X 天”“今天”，去掉右侧重复的“还有 X 天”；日期、备注与进度条收进右侧窄列。
- 倒数日按原有规则强化紧迫感：7 天内红色卡面与边框，8–30 天琥珀色卡面与边框，超过 30 天保持冷静蓝。
- 习惯卡片把标题/状态/今日按钮和近 7 天/补打卡/编辑合并为两行；今日已打卡使用浅绿卡面和图标提示，状态摘要使用单行省略。
- 卡片高度在 1040 × 780 管理窗口下实测：倒数日约 122 pt，习惯约 107 pt。

## 验证

| 检查 | 结果 |
| --- | --- |
| `scripts/check.sh` | 通过：fmt、workspace clippy、workspace tests、`git diff --check`。 |
| UI 回归 | `cargo test -p force-app --features ui-test-support --locked`：**349 passed，0 failed，1 ignored**。 |
| 新增布局测试 | `countdown_and_habit_cards_stay_compact` 通过：摘要与主按钮左右对齐且不相撞，倒数日卡片高度 ≤ 130 pt，习惯卡片高度 ≤ 120 pt。 |
| 原生预览 | 使用签名 `Force Dev` 与全新临时数据目录，写入合成倒数日（5 天、20 天、94 天等）和习惯数据，确认两页布局、摘要右对齐、紧迫感配色与今日完成态；截图未入库，临时目录已清理。 |
| 正式构建 | `scripts/build-macos.sh --production` 通过，签名校验通过；可执行文件 SHA-256：`abda11b12c8194e9a3842bdb35917d580a9da917deb0e4827ad0cd1918e74a8e`。 |
| 正式应用替换 | `/Applications/Force.app` 已替换为 0.3.1（bundle id `app.yuxino.force`），`codesign --verify --deep --strict` 通过；已重新启动。 |

## 未做

- 本阶段未发布 GitHub Release；改动随 v0.4.0 发布。
- 未在 Windows / Linux 做原生界面验收。
