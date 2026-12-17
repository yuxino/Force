# Force 使用追踪、自由浮窗与新薄荷肖像验收

- 日期：2026-12-16
- 分支：`feat/usage-tracker`（基于 `main` / v0.4.0），合入并发布为 **v0.5.0**
- 结果：源码检查、UI 回归、原生 `Force Dev` 预览、签名正式构建、本机正式应用替换与 GitHub Release v0.5.0 发布全部通过

## 本次改动

- **使用追踪**：新增侧栏页面 `Page::Usage`；schema 13 的 `usage_segments` / `usage_settings`；默认关闭、只记录本机前台应用与窗口元数据、不记录输入内容。
- **真实使用口径**：仅当前台且未达到空闲阈值的前台应用进入统计；macOS 仅普通激活策略应用并排除权限提示、Dock、控制中心、登录窗口等系统辅助进程；Windows 排除已知系统壳/后台进程。汇总文案为“用过的应用”，与“正在运行的应用”区分。
- **更多有用数据**：应用真实图标与回退首字母、应用段数/平均时长、范围洞察（段数/平均/最长/高峰小时）、`现在在看` 实时卡片、`最近在看` 最近 8 段、24 小时 `使用时段` 分布；窗口标题排行在获授权时显示。
- **移除贴边吸附**：删除薄荷浮窗的屏幕边缘吸附检测、贴边把手素材/布局、相关测试、文档与嵌入资源；浮窗保持自由拖动，展开仅在屏幕工作区内夹取。
- **新薄荷主形象**：用 Google Gemini Flow 以旧头像作为风格参考重新生成同风格头像，导出 `mint-portrait.png`、`logo.png`、`wordmark*.png`、`icon.png`、`Force.icns`、`Force.ico`；随后把悬浮薄荷钟换成同一纸偶角色的全身图 `mint-mascot.png`，并按用户偏好把下装改为奶油白到淡薄荷色渐变的及踝层叠撕纸长裙、白色短袜与薄荷色圆头鞋，用 Flow 图像编辑只改眼睛得到 `mint-mascot-blink.png` 闭眼帧（最终导出仅眼部差异），导出 `mascot-clock.png` / `mascot-blink.png`（304×448）。两张 README 封面也同步替换右侧插画为新的长裙全身角色，左侧文字与底部色条保持不变。应用图标、Dock 图标、侧栏 logo/字标与悬浮钟现为同一 Flow 生成的手作撕纸纸偶角色。

## 自动检查

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all --check` | 通过 |
| 本地 `scripts/check.sh`（fmt、workspace clippy、workspace tests、`git diff --check`） | 通过 |
| `cargo clippy -p force-app --all-targets --features ui-test-support --locked -- -D warnings` | 通过 |
| `cargo test -p force-app --locked --features ui-test-support` | **372 passed / 0 failed / 1 ignored**（本机刚过零点时 8 个依赖“今天”的旧回归用例会因 `now - 100` 跨日而假失败，切到 `TZ=UTC` 重跑全部通过；与本次改动无关） |
| `cargo test -p force-core --locked` | **150 passed / 0 failed** + 2 integration passed |
| 使用追踪新增 UI 测试 | 13 项通过（含当前活动、洞察规则、最近 8 段、小时分布、回退图标、权限提示、清除确认） |
| macOS 原生采样冒烟 | 真实窗口标题、空闲秒数与应用 ID 捕获成功；系统辅助进程未进入数据 |

## 原生预览

- 使用签名 `Force Dev` 与独立临时数据目录，写入合成使用区间后进入“使用追踪”页检查了 1040×780 默认尺寸下的摘要、应用图标、段数/平均值、洞察、窗口排行、最近在看、使用时段与清除入口。
- 在临时数据目录中点击“开启追踪”后确认状态切换、实时状态点、`现在在看` 卡片与当前活动持续时长更新；关闭预览 App 后数据仍保留。实际预览中捕获到的真实窗口标题只存在于临时数据目录，未写入仓库或文档，临时目录已删除。
- 浮窗在原生窗口列表中为独立的 88×128 自由窗口；截图确认不再出现贴边手形把手。展开/收缩几何由单元测试覆盖。
- 生产应用的窗口标题权限沿用系统授权；首次使用时页面会显示中性提示与“去系统设置授权”入口，不阻断应用时长记录。

## 构建与正式安装

- `scripts/build-macos.sh --production` 通过并签名；bundle 为 `Force 0.5.0`，bundle id `app.yuxino.force`，签名身份 `Apple Development: nbsawz@gmail.com (59X76VS7L6)`。
- `build/Force.app` 可执行文件 SHA-256：`ee9ff602171480e41a970f54b0a91ab0c38c6204924b8cc8ae5ba14c9450442a`。
- `/Applications/Force.app` 已通过暂存目录原子替换；安装副本与构建副本 SHA-256 一致，`codesign --verify --deep --strict` 通过，`force --version` 输出 `Force 0.5.0`；重新启动后管理窗口与 88×128 浮窗均出现，用户正式数据未被改动。`Force.icns` 在源码、构建和安装副本中的 SHA-256 均为 `44abff43e94517855744cd7d3448151cc95c0a69d279a054e9d434dc9a67d654`。
- 已合并 `main`、打标签 `v0.5.0` 并推送，GitHub Release 由 Release 工作流构建四平台安装包后发布（见下节）。

## GitHub Release v0.5.0

- **v0.5.0 已发布**：<https://github.com/yuxino/Force/releases/tag/v0.5.0>，发布时间 `2026-12-17T04:30:14Z`；非 draft、非 prerelease，已确认为 Latest。发布说明即 `docs/releases/v0.5.0.md`（双语）。
- 发布提交为 `3f71cf6`：`main` 从 `fa0a1a7` 快进合并整个 `feat/usage-tracker`，随后打标签 `v0.5.0` 并推送；`Cargo.toml`、`Cargo.lock` 中 `force-app` / `force-core` 均为 `0.5.0`。
- 首次 Release 运行的 Windows / Linux 安装包一次成功；两个 macOS job 在 runner 队列中等待 15 分钟后被取消（未分配到 runner，实际未开始构建）。`gh run rerun --failed` 重跑（attempt 2）后四个平台全部成功，`publish` job 通过并发布。
- 发布资产完整：`Force-v0.5.0-macos-aarch64.dmg`、`Force-v0.5.0-macos-x86_64.dmg`、`Force-v0.5.0-windows-x86_64.zip`、`Force-v0.5.0-linux-x86_64.tar.gz`、`SHA256SUMS`；从 Release 下载后 `shasum -a 256 -c SHA256SUMS` 四项全部 OK。
  - macOS aarch64 DMG：`a0891ccd9f27e17a075cf19f650186026eea5b9a476b73e829a82b560e35d853`
  - macOS x86_64 DMG：`1b6556a582bd8a5b80c4c4bfb3dce827fafbbd2aaa603ff0643baa6a2345a071`
  - Windows x86_64 ZIP：`12d709e749c623f0f9fb7d8cac3308a4cb58b41ca1bb805df7eaa4d83cd78137`
  - Linux x86_64 tar.gz：`325153ef2b94f3e2b09708a19c68c6d37e65a2d9a02ab192edab5e4e6f9b0dfe`
- `main` 上另有一个小修 `9d284de`：`floating_view.rs::begin_face_press` 的 `window` 参数在非 macOS 下未使用，Windows/Linux 的 clippy 会报错，改名为 `_window`（纯改名，不改变任何平台的行为）。该提交在标签之后，不改变发布提交与资产；`main` 的 `Check` 工作流（三平台）重跑后全绿。
- 本地 `/Applications/Force.app` 为 Apple Development 签名的正式构建（SHA-256 `ee9ff602171480e41a970f54b0a91ab0c38c6204924b8cc8ae5ba14c9450442a`），与 CI 发布的 ad-hoc DMG 相互独立。
