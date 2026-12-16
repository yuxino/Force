# 纸偶图标与字标验收记录

日期：2026-12-16 · 发布线：v0.4.0（本阶段构建时 Cargo 版本仍为 0.3.1）

结果：**图标、侧栏 logo、字标与正式应用替换通过；悬浮薄荷钟插画未改。**

## 范围

- 托盘、Dock / 任务栏与安装包图标（`Force.icns`、`Force.ico`、`icon.png`）改用新版手作纸偶头像。
- 侧栏 `logo.png` 与 `wordmark.png` / `wordmark-dark.png` 同步改用纸偶头像。
- `mint-portrait.png` 更新为纸偶胸像的 1024 × 1024 圆角透明源图，来自纸偶原图；`scripts/generate-icons.swift` 直接导出圆角图标，不再额外叠白色圆角底。
- 修复 `scripts/generate-icons.swift` 导出小尺寸时误用缩放后画布坐标的问题；重新导出后，`Force.icns` 的 10 个尺寸帧与 `Force.ico` 的 4 个尺寸帧都完整铺满。
- 桌角悬浮薄荷钟、眨眼帧与贴边把手仍使用软 Q 版 `mint-mascot*.png`，本轮未替换。
- `AGENTS.md` 与 `assets/README.md` 已同步说明两套形象的用途边界。

## 验证

| 检查 | 结果 |
| --- | --- |
| `scripts/check.sh` | 通过：fmt、workspace clippy、workspace tests、`git diff --check` 全部通过。 |
| UI 回归 | `cargo test -p force-app --features ui-test-support --locked`：**347 passed，0 failed，1 ignored**。 |
| 资产导出 | `swift scripts/generate-brand-assets.swift` 与 `swift scripts/generate-icons.swift` 通过；`Force.ico` 含 16 / 32 / 48 / 256 px 四帧。 |
| 正式构建 | `scripts/build-macos.sh --production` 通过，签名校验通过；可执行文件 SHA-256：`699a62e9a4b6c156125c0e8adb523bc9724c75b558e501537b84b646016ecf21`。 |
| 正式应用替换 | `/Applications/Force.app` 已替换为 0.3.1（bundle id `app.yuxino.force`），`codesign --verify --deep --strict` 通过；`Force.icns` SHA-256 为 `7ae5ac430a88f9b08663872f0c5c61d13d97c757edc8b42941051b03cffef502`，与构建一致；已重新启动并刷新 Dock。 |

## 未做

- 本阶段未发布 GitHub Release；改动随 v0.4.0 发布。
- 未做 Windows / Linux 实际运行验收。
- 未替换桌角悬浮薄荷钟的软 Q 版插画与贴边小手。
