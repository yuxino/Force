# Force 界面与交互复验（发布 v0.5.2）

本轮使用独立临时目录、合成数据和签名 Force Dev。使用追踪的历史、分页及清除场景见[专项验收](2026-12-20-usage-history.md)。

## 自动检查

- 最后一次样式和交互微调后重新运行 `scripts/check.sh`。格式、工作区全目标 Clippy、测试和差异检查均通过。应用 97 项、核心 150 项、集成 2 项，共 249 项通过，0 失败。
- `cargo clippy -p force-app --all-targets --features ui-test-support --locked -- -D warnings` 通过。
- `cargo test -p force-app --locked --features ui-test-support` 通过 385 项，0 失败，包含上述应用测试。两次测试均按默认设置跳过同一项真实 AI 服务测试，本机回环模拟请求已通过。
- 回归覆盖新建菜单与按钮对齐、键盘循环选择、记录搜索和退出、前台表单提交、智能录入跳转设置、提示显示日期、倒数日排序、打卡总览切换、窄窗随手记和时钟状态标记。

## macOS 原生验收

- 在每日提示打卡后切到习惯，核对进度、补打卡和月历标记。同一天重启没有再次提示，次日启动重新显示。取消删除倒数日后可以直接查找记录并编辑搜索词。
- 用方向键移动新建菜单焦点。创建并开始计时，隐藏、重开主窗口后键入随手记，提交后结束本段，核对任务与月历。未配置智能录入时可直达设置并聚焦接口地址。
- 最终签名预览中，取消删除确认框后立即用 ⌘F 搜索、键入和退格。取消 CSV 保存面板后用系统拼音输入法组词、空格选词、Esc 取消和 Return 提交原文。隐藏再打开管理窗口后可立即输入。当天重启直接进入日历，保留计时记录和打卡，拼音选词后能搜到对应随手记。
- 复查「分析 → 坚持」的七个日期均为单行，点击另一习惯名称后，选中标记和明细同步切换。780 点宽原生预览曾复现月历文字截断。修正后在 1040 × 780 原生窗口确认同一天两条随手记均显示时间和短正文，在 780 × 620 的 TestPlatform 核对文字边界。最终构建未能把原生窗口缩至最小尺寸。
- 实测薄荷展开、暂停、继续、保存、闲置收起及点击进入新任务。暂停、保存后时长一致。原生日志中 frame、content、view 和 GPUI viewport 在紧凑和展开时分别一致为 88 × 128 和 244 × 152 点。仅有浮窗时拖动工具返回 `noWindowsAvailable`，双窗口下未观察到坐标变化。拖动松开后再展开仍需手动复验。未在 Windows 或 Linux 进行原生验收。

## 本机正式版

发布 v0.5.2 后从标签 `v0.5.2` 的源码重新运行 `scripts/build-macos.sh --production` 并签名（`Force 0.5.2`）。核对新旧签名证书、应用标识、TeamIdentifier 和指定要求一致，正常退出旧进程后原位原子交换 `/Applications/Force.app`。替换后严格签名校验通过，新进程从安装位置运行，可执行文件与构建副本逐字节一致。SHA-256 为 `dc25b99c480b5709a4cbe50c369ea68cc4c43868729691e66c6d9afafbbbb360`。

## 发布 v0.5.2

- 发布提交 `5e65895`（`release: Force v0.5.2 with usage history and interaction fixes`）：`Cargo.toml` / `Cargo.lock` 升至 0.5.2，新增 `docs/releases/v0.5.2.md` 双语说明；`main` 已推送。
- 标注标签 `v0.5.2` 指向 `5e65895` 并推送；Release 工作流 `50790052449` 一次通过（四个平台安装包与 publish 全部成功），`Check` 工作流 `50790052552` / `50790052587` 三平台通过。
- **v0.5.2 已发布**：<https://github.com/yuxino/Force/releases/tag/v0.5.2>，发布时间 `2026-12-21T11:35:14Z`；非 draft、非 prerelease，已确认为 Latest；发布说明即 `docs/releases/v0.5.2.md`。
- 发布资产完整：`Force-v0.5.2-macos-aarch64.dmg`、`Force-v0.5.2-macos-x86_64.dmg`、`Force-v0.5.2-windows-x86_64.zip`、`Force-v0.5.2-linux-x86_64.tar.gz`、`SHA256SUMS`；下载后 `shasum -a 256 -c SHA256SUMS` 四项全部 OK。
  - macOS aarch64 DMG：`9931ea026cc251c86a4035f8f86bc8b905fc3d1d822d82502b2b0b388d1c8120`
  - macOS x86_64 DMG：`fee36ecd185ee94ae6c304c6593ece3506d863e7a320bc26327a34988b08b770`
  - Windows x86_64 ZIP：`faea98bed3289075131516ea902091cae9550a0151ef571c2f93f8e0efad5907`
  - Linux x86_64 tar.gz：`f75e4734e9312380b3b092e4202c9143c8070e2b5335e71235444582cb19cadc`
