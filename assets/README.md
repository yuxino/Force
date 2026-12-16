# Force 品牌资产

薄荷（Mint）有两种品牌形象：托盘、Dock / 任务栏、应用图标、侧栏 logo 和字标使用新版手作撕纸纸偶；桌角悬浮的薄荷钟仍使用软 Q 版角色。管理界面继续使用黑、白和中性冷灰。

- `mint-mascot.png`：悬浮薄荷钟使用的软 Q 版全身主视觉源稿（1752 × 2336，透明底）。
- `mint-mascot-blink.png`：悬浮薄荷钟的闭眼帧，与主视觉同尺寸同构图；仅眼部区域由 Gemini 生成的闭眼稿羽化合成，其他像素保持睁眼稿不变。
- `mint-portrait.png`：从手作撕纸纸偶原图裁出的 1024 × 1024 圆角头像，用于应用图标、logo 与字标。
- `mascot-clock.png` / `mascot-blink.png`：按相同取景框导出的 304 × 448 图像，在薄荷钟中按 76 × 112 点区域显示。使用保色图像渲染，不能当作单色图标蒙版。
- `mint-grip-left.png` / `mint-grip-right.png`：独立的「小手抓边」贴边把手，右侧为左侧的水平镜像；从奶油白袖口里伸出的小手在 40 × 36 点边缘窗口内完整显示。仅在空闲或准备状态显示，不与计时读数叠放。生成规格见 [grip-prompt.md](grip-prompt.md)。
- `logo.png`（256 × 256）与 `wordmark.png` / `wordmark-dark.png`（912 × 192）：纸偶头像与原有 FORCE 几何字形；明暗版只切换字色。
- `wordmark-lettering.svg`：原有 FORCE 字形路径，不依赖字体。
- `icon.png` / `Force.icns` / `Force.ico`：纸偶头像应用图标；ICO 包含 16、32、48、256 px。macOS 的 Dock 图标和 Windows 的托盘 / 任务栏图标都使用这一组文件。
- `cat-side-expanded-clock.svg` / `cat-side-expanded-clock-outline.svg`：沿用旧文件名的中性深色控制面板与轮廓，与角色无关，展开时不拉伸角色。
- `readme-cover.png` / `readme-cover-dark.png`：1706 × 922 手作纸偶封面，浅色与深色各一版；主标题为「今天的事，先记下来。慢慢来就行。」，下方是产品说明与平台行。

纸偶原图来自手作撕纸素材，软 Q 版薄荷来自图像生成工具（Gemini）。应用图标、头像、字标由脚本从源图导出；悬浮薄荷钟和贴边把手仍由 `mint-mascot*.png` 生成。修改对应源图后运行以下命令导出应用资源：

```sh
swift scripts/generate-brand-assets.swift
swift scripts/generate-icons.swift
```

第一步统一取景与尺寸并生成字标，第二步导出平台图标；不手工重画派生图。眨眼稿需与主视觉保持相同尺寸和位置，导出的 `mascot-blink.png` 必须只与睁眼版在眼部有差异；检查眼部淡入淡出与计时文字在真实薄荷钟里的效果。封面保留角色配色、白色卫衣与抱钟姿态；明暗版保持相同的主标语、辅助小字与排版；辅助文案不得替换或抢占主标语。

README 明暗图片通过链接上的 `#gh-light-mode-only` / `#gh-dark-mode-only` 跟随 GitHub 页面主题。验收需覆盖系统主题与 GitHub 主题相反的组合；仅检查本地 `prefers-color-scheme` 不能证明 GitHub 显示正确。
