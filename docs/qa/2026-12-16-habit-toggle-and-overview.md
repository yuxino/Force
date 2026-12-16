# 习惯日期切换与全部习惯总览验收记录

日期：2026-12-16 · 发布线：v0.4.0（本阶段构建时 Cargo 版本仍为 0.3.1）

结果：**日期格切换打卡、全部习惯近 7 天总览、倒数日摘要修正与正式应用替换通过。**

## 调整

- 习惯页近 7 天的日期格改为可点击：未打卡时点击写入当天打卡；已打卡时点击取消。取消只解除 `life_check_ins` 关联，保留对应的每日记录；再次点击会复用匹配的未关联记录，不重复创建。
- “今天做了”按钮与日期格共用同一套切换逻辑，避免取消后用按钮重新打卡时产生重复记录。
- 分析 → 坚持：当有多个打卡型习惯时，顶部新增“全部习惯”卡片，按行展示每个习惯的连续/累计摘要与近 7 天完成格，不需要在下拉框里逐个点看。工具栏选择器的标签改为“明细”，用于查看下方单习惯详情。
- 倒数日顶部摘要只显示数量（如“3 个倒数日”），不再把最近一项的剩余天数写成整页摘要。

## 验证

| 检查 | 结果 |
| --- | --- |
| `scripts/check.sh` | 通过：fmt、workspace clippy、workspace tests、`git diff --check`。 |
| 数据层测试 | `toggling_a_habit_day_relinks_records_without_duplicating_them` 通过：打卡、取消、再打卡后每日记录仍为 1 条；未来日期被拒绝。 |
| UI 回归 | `cargo test -p force-app --features ui-test-support --locked`：**349 passed，0 failed，1 ignored**；新增 `habit_week_pills_toggle_check_ins_without_duplicating_records`。 |
| 总览布局 | `habit_analysis_can_choose_subject_metric_and_displayed_modules` 在 780 × 620 下断言总览卡片不超出视口、两个习惯行同时存在且按顺序排列。 |
| 原生预览 | 签名 `Force Dev` + 独立临时数据目录（4 个合成习惯）核对全部习惯总览：标题、7 天日期、完成格、摘要对齐正常；临时目录与截图已清理。 |
| 正式构建 | `scripts/build-macos.sh --production` 通过，签名校验通过；可执行文件 SHA-256：`4456263717971b951da36b06cefe4b79b65dbf34eeb6aa382fde2dca6832a0a4`。 |
| 正式应用替换 | `/Applications/Force.app` 已替换为 0.3.1（bundle id `app.yuxino.force`），`codesign --verify --deep --strict` 通过；已重新启动。 |

## 未做

- 本阶段未发布 GitHub Release；改动随 v0.4.0 发布。
- 未在 Windows / Linux 做原生界面验收。
