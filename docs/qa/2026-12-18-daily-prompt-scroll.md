# 每日提示弹窗滚动修复验收记录

日期：2026-12-18（2026-12-19 发布） · 分支：`main` · 发布版本：v0.5.1

结果：**“今天做了吗？”弹窗中的倒数日与习惯列表可以滚动，底部操作区保持固定；正式应用已替换。**

## 原因与修复

- 弹窗原先在每次渲染时新建 `gpui::ScrollHandle` 交给 `editor_dialog::fields`。滚轮更新偏移后 GPUI 会通知重绘，下一帧的新句柄偏移为零，列表立刻弹回顶部，表现为完全无法滚动。
- 将 `ScrollHandle` 存入 `DailyPromptState`，每次渲染复用同一个句柄；`maybe_show_daily_prompt` 打开弹窗时把偏移重置到顶部（同一天的提示只弹一次，新的一天会复用这份状态）。
- 新增 UI 回归 `daily_prompt_scrolls_long_habit_list_and_keeps_offset_across_renders`：在 1040×780 与 780×620 下使用 8 条合成习惯，确认最后一项初始位于滚动视口下方，滚轮后偏移为负且行位置随之上移，重绘后偏移与位置不变，滚到底后最后一项完整可见、底部操作区仍在面板内。已确认旧的每帧新建句柄实现下该用例失败（偏移停在 `0px`）。

## 验证

| 检查 | 结果 |
| --- | --- |
| `scripts/check.sh` | 通过：fmt、workspace clippy、workspace tests、`git diff --check`。 |
| UI 回归 | `cargo test -p force-app --locked --features ui-test-support`：**373 passed，0 failed，1 ignored**。 |
| 新增回归用例 | 通过（修复后）；旧实现下失败。 |
| 原生预览 | 签名 `Force Dev` + 全新临时数据目录（3 个合成倒数日、7 条合成习惯）：打开时列表在第三条习惯处截断；在列表内滚动后倒数日滚出、最后一条习惯完整可见；等待刷新及点击“今天做了”后列表保持滚动位置，按钮变为“已打卡”，底部操作区始终可见。临时数据目录已删除，截图未入库。 |
| 正式构建 | `scripts/build-macos.sh --production` 通过并签名；可执行文件 SHA-256：`95558b5ef1a511fb7350f3b6af353a00631762b9df13a4465511e371744eeb51`。 |
| 正式应用替换 | 退出正在运行的 Force，用暂存目录原子替换 `/Applications/Force.app`；安装副本与构建副本 SHA-256 一致；bundle id `app.yuxino.force`、版本 0.5.0、`codesign --verify --deep --strict` 通过；重新启动后管理窗口 1040×812 与 88×128 浮窗均出现。未读取或修改用户正式数据。 |
| 正式构建 v0.5.1 | `scripts/build-macos.sh --production` 通过并签名；可执行文件 SHA-256：`cfea9b2f4b9f89347e2d2f1dc09dc55df78fd845630d0749b20d242e3cc2a35e`；`/Applications/Force.app` 已原子替换为 0.5.1，`force --version` 输出 `Force 0.5.1`，`codesign --verify --deep --strict` 通过，重新启动后管理窗口 1040×812 与 88×128 浮窗均出现。 |

## 发布 v0.5.1

- 发布提交 `460679f`（`release: Force v0.5.1 with daily prompt scroll fix`）：`Cargo.toml` / `Cargo.lock` 升至 0.5.1，新增 `docs/releases/v0.5.1.md` 双语说明；`main` 已推送。
- 标注标签 `v0.5.1` 指向 `460679f` 并推送；Release 工作流 `50460948239` 一次通过（四个平台安装包与 publish 全部成功），`Check` 工作流 `50460936930` / `50460948234` 三平台通过。
- **v0.5.1 已发布**：<https://github.com/yuxino/Force/releases/tag/v0.5.1>，发布时间 `2026-12-19T07:49:15Z`；非 draft、非 prerelease，已确认为 Latest；发布说明即 `docs/releases/v0.5.1.md`。
- 发布资产完整：`Force-v0.5.1-macos-aarch64.dmg`、`Force-v0.5.1-macos-x86_64.dmg`、`Force-v0.5.1-windows-x86_64.zip`、`Force-v0.5.1-linux-x86_64.tar.gz`、`SHA256SUMS`；下载后 `shasum -a 256 -c SHA256SUMS` 四项全部 OK。
  - macOS aarch64 DMG：`fe5beb031d2b32783683e4a6ca68ad02af3240bc1b3951745bcc082af8fe0c56`
  - macOS x86_64 DMG：`eeaf9ceead44e2627f89bf69041d95e0ce071348c97d325f5e69c30c1052d312`
  - Windows x86_64 ZIP：`ac4a51d1b68072e68b70787f5212116e407696cc01cefefe516cdd54dda444f0`
  - Linux x86_64 tar.gz：`89a6f57fcfbc03490af07fdd55119f4004b93dd918eff655d16024be0b878f86`

## 未做

- 未做 Windows / Linux 原生界面验收（CI 三平台检查与安装包构建已通过）。
