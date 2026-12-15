# Q 版看板娘「薄荷」改版验收记录

日期：2026-12-15 · 分支：`feat/chibi-mascot` · 版本：0.3.0

结果：**自动检查、UI 测试、签名构建、原生窗口截图与正式应用替换通过**；贴边拖放真实手势与眨眼帧时序未做原生录屏。

## 素材

| 项目 | 结果 |
| --- | --- |
| 角色方向 | 原创 Q 版看板娘「薄荷（Mint）」：薄荷青到淡紫渐变的蓬松双马尾、奶油白连帽卫衣、薄荷色蝴蝶结、抱着薄荷色小闹钟。只借鉴青绿色双马尾的软萌气质，不复刻既有角色服装或标志。 |
| 生成方式 | Gemini 生成睁眼主视觉与同角色闭眼稿（均为 1752×2336、纯白背景）；闭眼帧只将眼部差异区域羽化合成到睁眼稿，其他像素保持原稿。再生成一只从袖口伸出的贴边小手。 |
| 透明哑光 | 先连通去除近白背景，再对 3px 边界带按白底混合估算 alpha 并去除白边；透明背景在深浅底色上复查。 |
| 主视觉 | `assets/mint-mascot.png`，1752×2336 RGBA；`assets/mint-mascot-blink.png` 与它同尺寸同构图。 |
| 导图 | `swift scripts/generate-brand-assets.swift` → `mascot-clock.png` / `mascot-blink.png`（304×448）、`logo.png`（256×256）、`wordmark*.png`（912×192）；`swift scripts/generate-icons.swift` → `icon.png`、`Force.icns`、`Force.ico`。 |
| 眨眼验证 | 304×448 导出图之间，阈值 >8 的差异只落在 `(91,130)–(198,197)` 的眼部区域（2204 像素，1.62% 画面）；两图 alpha 通道一致，没有位移或身体重绘。 |
| 贴边把手 | `assets/mint-grip-left.png` / `mint-grip-right.png`（927×657 RGBA，右侧水平镜像）；在 40×36 点窗口内以 40×28.35 点居中显示，保留完整小手与袖口。 |
| 封面 | `assets/readme-cover.png` / `readme-cover-dark.png` 1706×922；原主标语与两行辅助文案逐字保留，浅色/深色各用薄荷与淡紫柔光托出角色。 |
| 旧资源 | 删除 `assets/siamese-*.png`、`cat-clock.png`、`cat-blink.png`、`cat-grip-*.png`；历史 QA 与 v0.2.0 截图导览不回写。 |

## 自动检查

| 检查 | 结果 |
| --- | --- |
| `scripts/check.sh` | 通过（exit 0）：`cargo fmt --all --check`、workspace clippy `-D warnings`、`cargo test --workspace --locked`、`git diff --check`。 |
| 工作区测试 | force-app 70 passed / 1 ignored；force-core 138 passed；interrupted_process 2 passed。 |
| UI 测试 | `cargo test -p force-app --features ui-test-support --locked`：**330 passed，0 failed，1 ignored**（含资源嵌入、浮窗尺寸、贴边把手与眨眼动画的既有测试）。 |
| 资产嵌入 | `asset_tests::brand_images_resolve_from_embedded_assets` 使用新 `force-mascot-*` 资源名并通过；旧角色映射已移除，仅保留两个与角色无关的中性面板资源 `force-cat-side-expanded-clock.svg` / `force-cat-side-expanded-clock-outline.svg` 的旧名映射（`assets/README.md` 说明有意沿用）。 |

## 原生检查

- **开发构建**（最终合并后重建）：`build/Force Dev.app`，version 0.3.0，bundle id `app.yuxino.force.dev`，执行文件 SHA-256 `c9aa74bfe47f0be0495cef247474e790e80dbb1b240b5d239ac61a5c891e34f1`；`codesign --verify --deep --strict` 通过。
- **窗口**：CUA 窗口列表出现管理窗口 1040×812 与薄荷钟 88×128；用 `screencapture -x -o -l <windowId>` 截取真实窗口。命令行后台直接启动时出现一次 500ms 激活超时，经菜单「显示 / 隐藏主窗口」重新显示后两窗正常，此后截图均为正常窗口。
- **原生画面**：
  - [薄荷钟空闲态](2026-12-15-chibi-mascot-art/01-mascot-clock.png)：薄荷全身插画在 62×91 点区域完整显示，未压到下方「开始」读数板。
  - [设置页](2026-12-15-chibi-mascot-art/02-mascot-settings.png)：显示「薄荷钟始终置顶」、新头像字标与 `Force 0.3.0`。
  - [日历与侧栏](2026-12-15-chibi-mascot-art/03-mascot-calendar.png)：侧栏顶仍为原中性界面，只是头像换成新角色；布局未变。
- **正式安装**（最终合并后重建）：退出旧进程 38743，用 `ditto` 暂存并校验后原子替换 `/Applications/Force.app`。安装后 version 0.3.0，bundle id `app.yuxino.force`，Team `U6F848UXRP`，签名校验通过；安装副本与 `build/Force.app` 的 SHA-256 均为 `5f4ac1a381b0c56b475931e8ec28317aa263c8ab1fa31562a41bc0a9c30cd195`。`force --version` 输出 `Force 0.3.0`；新进程 56939 启动后 CUA 看到 1040×812 管理窗口与 88×128 薄荷钟。旧版暂存副本在验收后删除；正式数据未被改动。

## 未验证 / 限制

- 当前 CUA `systemInput=false`；对浮窗的 `window.drag` 派发未改变窗口 bounds，**贴边拖放、展开和手形把手的真实原生交互未在本轮操作验证**。手形小图已按素材与导出尺寸检查，贴边几何/呈现由既有单元测试覆盖。
- 眨眼动画由既有 `cat_click_active` / `cat_blink_opacity` 测试与导出差异验证；没有抓到 0.5 秒内的原生眨眼帧，未做逐帧录屏。
- 本轮未重新做原生键盘与真实 IME 验收（输入逻辑未改）；跨平台原生界面未在 Windows / Linux 运行。
- 版本 0.3.0 已发布：<https://github.com/yuxino/Force/releases/tag/v0.3.0>；四平台资产与本地安装详见 [v0.3.0 验收记录](2026-12-15-v0.3.0.md)。
