# Apple / iOS 原生感重构验收记录

> 发布更新：本文保留 v0.1.9 阶段的验收记录；包含智能录入、倒数日与习惯的 v0.2.0 验收见 [智能录入验收](2026-12-15-smart-entry.md)、[倒数日与每日坚持验收](2026-12-15-daily-rituals.md) 与 GitHub Release `v0.2.0`。

- 状态：**自动与原生键盘验收通过；原生像素/指针与真实 IME 受限**
- 日期：2026-12-15
- 分支：`feat/apple-native-refactor`
- 代码提交：`16527b7`（壳与页面重构）、`6acc335`（iOS 毛玻璃材质）；文档提交见分支尾部
- 配色与材质复核：石墨强调色 + 不透明同色系中性渐变（不再使用窗口透明/背景模糊）
- 计划与评分依据：[Apple 原生感重构计划](../plans/apple-native-refactor.md)
- 设计参考：[设计预览](../design/apple-refactor/index.html)、[合成截图](../design/apple-refactor/screenshots/)

## 0. 范围与数据

- 管理窗口改为 iOS 风格玻璃质感左侧栏 + 56 pt 工具条：今天 / 日历 / 记录 / 分析，设置固定在侧栏底部。
- 取消任务抽屉和页头计时条；任务列表成为“今天”的常驻栏，实时计时移到侧栏底部。
- `新建` 改为四项意图菜单；三张专用表单去掉类型 tab；独立任务对话框及 `task_editor` 模块删除，新任务统一走今天内联表单。
- 记录页移除 53 周热图；分析页收拢工具条；设置按内容宽 720 pt 选择双列/堆叠，并改为圆角分组。
- 首版蓝调材质被用户指出“配色突兀”后复核：主操作/焦点/进度/运行状态全部改用石墨色阶（`#1d1d1f` / `#333336` / `#111113`），新建菜单 hover 改为中性灰；颜色只留给活动分类与危险/错误。
- **真实画面复核（随后）**：用户提供了一张中性配色后的原生截图，指出实际与预览不一致。截图确认：未选中侧栏项被填成了白色胶囊（把 `PAPER` 误作非选中底色/边框），且 Button 内容包装器收缩导致“今天 6”计数贴到标签旁而不是行尾。修复为未选中背景/边框完全透明、圆角 10 + 行高 36，并给导航与计时卡内容设置显式宽度；新增 GPUI 回归断言检查宽栏“今天”行宽 192、计数位于行尾。重新运行检查与全量 UI 测试通过。
- **圆角透底与渐变复核（第二张真实截图）**：截图显示半透明工作区仍把后面的浏览器内容透了出来，工作区左上圆角也跟着露底。根因是 `WindowBackgroundAppearance::Blurred` + 半透明表面在当前 GPUI/macOS 组合下只会减弱而不会可靠遮住下层内容。已改回不透明窗口，删除窗口背景模糊与 `glass` 透明 helper；侧栏 `#f8f9fc → #eef0f5`、工作区 `#ffffff → #f2f3f7`、选中导航、主按钮、计时卡、输入框、sheet、菜单、设置分组全部改为不透明的低对比同色渐变。工作区圆角后只露同套侧栏底色，不再可能穿透；全部自动检查通过。
- 原生验收只用专用临时目录 `/tmp/force-apple-native-glass-20261215`；未读取或修改正式数据目录内的记录。

## 1. 自动测试

| 检查 | 命令 | 结果 |
| --- | --- | --- |
| 格式、工作区 lint、测试与 diff 检查 | `scripts/check.sh` | 通过；force-app 64 + force-core 135 + 中断进程 2 测试全过 |
| GPUI TestPlatform UI 测试 | `MACOSX_DEPLOYMENT_TARGET=15.0 cargo test -p force-app --features ui-test-support --locked` | **314 passed / 0 failed / 0 ignored**（渐变复核后重跑） |
| 功能开关下 clippy | `MACOSX_DEPLOYMENT_TARGET=15.0 cargo clippy -p force-app --all-targets --features ui-test-support --locked -- -D warnings` | 通过（渐变复核后重跑） |
| 设计预览渲染 | Playwright + 已安装 Chrome，1040×780 与 780×620 | 预览截图已更新到 `docs/design/apple-refactor/screenshots/`；**不是**原生像素证据 |

覆盖变化：

- 新增/改写：侧栏几何与管理窗口尺寸、四项新建菜单的键盘打开/切换/选择与关闭、Today 内联表单聚焦、`⌘N` 直接进入 Today 新任务、运行中计时不被新任务/选任务重定向、记录页日期导航与滚动保留、设置内容宽断点、分析 scope/period 工具行。
- 删除：依赖已删除任务对话框、任务抽屉、创建类型 tab 和 53 周热图的旧测试；`activity_ui_tests.rs` 随热图移除。
- 全量运行里曾出现一次整体点击范围引起的旧断言失败（`agenda_ui_outside_click_suspends...`），移除工作区 `overflow_hidden` 后由 314 项全量测试验证通过。
- GPUI TestPlatform 只验证布局边界和派发事件，不等于原生像素、真实输入法或跨平台视觉。

## 2. 原生键盘

环境：macOS 27.0.1（Apple 芯片），独立 `Force Dev` 签名包，bundle id `app.yuxino.force.dev`，数据目录 `/tmp/force-apple-native-glass-20261215`。

| 检查 | 结果 | 证据 / 备注 |
| --- | --- | --- |
| `⌘N` | 通过 | 打开今天内联新任务，不先弹菜单 |
| 键盘选活动 | 通过 | 空格打开活动菜单，方向下键 + Return 选“工作” |
| Tab 到说明并输入 | 通过 | 两次 Tab 后连续键入 ASCII `NativeKeyTest2`，新任务与计时写入临时库 |
| `⌘↩` 开始计时 | 通过 | 创建 task 2 并新增 running session 2 |
| `⌘⇧P` 结束本次计时 | 通过 | session 2 写入 `finished_at`，任务保留 |
| Escape 挂起 + 重开恢复草稿 + 立即继续键入 | 通过 | 输入 `EscapeKeepsDraft`，Escape；`⌘N` 恢复后追加 `s`，用 `⌘↩` 保存并开始 → task 3 `EscapeKeepsDrafts` |
| 真实中文输入法组合、候选确认/取消、Return | **未验证** | 本轮未实际使用系统中文 IME 组合 |
| 原生保存/确认对话框关闭后立即键入、管理窗口关闭后重开立刻输入 | **未验证** | 不在本轮已执行范围内；自动测试覆盖应用内保存/确认行为 |
| CUA 应用级 key dispatch | 未作为证据 | CUA 报告 keyboard=`app`、systemInput=`false`；派发未产生可核对的数据写入。改用系统级 System Events 按键操作（窗口已激活）完成上表验证 |

## 3. 原生指针、滚动与视觉

- CUA 权限复查：accessibility=`true`，screenRecording=`false`，systemInput=`false`，sessionLocked=`false`。
- 截图尝试返回 `PERMISSION_DENIED`（Screen Recording permission required）；GPUI 窗口的辅助功能树只暴露 `AXWindow` 与标题栏按钮，不暴露内部控件。
- 原生窗口列表可验证：`Force Dev` 管理窗口外框 1040×812（含系统标题栏；GPUI 内容仍为 1040×780），猫钟 88×128；均 on-screen。正式安装包启动后同样出现 1040×812 与 88×128 两个窗口。
- 原生指针 hover/点击/拖动、滚动、弹层命中、猫钟贴边拖放的真实 frame/viewport 对照：**未验证**（权限限制）。没有把 Chromium 预览当作原生视觉证据。
- 窗口已改回 `WindowOptions.window_background = Opaque`，代码中不再有窗口透明/背景模糊；新的不透明渐变原生画面尚无本轮自动截图，需实际打开确认（真实截图只来自用户前两次提供）。

## 4. 构建、签名与安装

| 项目 | 记录 |
| --- | --- |
| 开发构建 | `scripts/build-macos.sh` → `build/Force Dev.app`；bundle id `app.yuxino.force.dev`；version 0.1.9；`codesign --verify --deep --strict` 通过；身份 Apple Development: nbsawz@gmail.com (59X76VS7L6)，Team `U6F848UXRP`；含不透明渐变修复的最新可执行文件 SHA-256 `0e000c0141968c64bfeea92905bc2984a890afb656e7aa549aef20396618a21c` |
| 正式构建 | `scripts/build-macos.sh --production` → `build/Force.app`；bundle id `app.yuxino.force`；version 0.1.9；签名校验通过；含不透明渐变修复的最新可执行文件 SHA-256 `27b4f1ca9ba0608c4bdee9b0c559a65a98fd825f82d95f50652e73ff41a7f6b8` |
| 替换前 | `/Applications/Force.app` 存在，签名身份相同，bundle id `app.yuxino.force`，version 0.1.9，旧可执行文件 SHA-256 `93e26af07693e348a067ab5eb331cdca05a0b5deddd537cd669cead3671fb95d` |
| 替换方式 | 退出正式进程；用 `ditto` 暂存到 `/Applications/.Force.app.new.*`，校验签名后原子替换原安装路径；保留安装路径、bundle id、版本号、签名身份 |
| 替换后 | 版本历史：`df831a1f...` → `314706ab...` → `e20cb4af...` → 当前 `27b4f1ca...`；当前 `/Applications/Force.app` 签名校验通过，bundle id `app.yuxino.force`，Team `U6F848UXRP`，安装副本与 `build/Force.app` 哈希一致；已启动，新进程 65609，CUA 窗口列表出现 1040×812 管理窗口与 88×128 猫钟 |
| 正式数据目录 | `~/Library/Application Support/app.yuxino.force/` 仍存在；未读取内容。原备份在验证后删除 |

## 5. 结果汇总

| 类别 | 状态 | 说明 |
| --- | --- | --- |
| 自动测试 | 通过 | 314 UI 测试 + 201 其他工作区测试全部通过；fmt/clippy 通过 |
| 原生键盘 | 部分通过 | `⌘N`、活动选择、Tab 编辑、`⌘↩`、`⌘⇧P`、Escape 挂起草稿与立即继续键入均写入临时库；真实 IME 与窗口重开后的键入未验证 |
| 原生指针/滚动/视觉 | 受限未验证 | Screen Recording 权限 false，无法取原生截图或验证 hover/点击；预览截图仅为合成设计图 |
| 猫钟原生尺寸 | 未完整验证 | 启动后窗口 bounds 符合 88×128；拖放收拢/展开 frame 未实测 |
| 构建/签名/安装 | 通过 | Force Dev 与正式 Force 均签名校验；正式安装副本与构建哈希一致并成功启动 |
| 未关闭的问题 | 仍有 | 年度日历视图保留原 12 月网格，尚未做专项年度设计；真实 IME、原生视觉与跨平台验收待补 |

最终结论：**部分通过但受限**。本轮结构、去重、iOS 毛玻璃方向、自动化、临时数据原生键盘和正式安装替换已完成并可复核；原生像素、指针与真实中文 IME 未验证，未宣称为全量原生验收通过。
