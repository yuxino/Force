# Force 品牌资产

薄荷（Mint）全产品统一为同一个手作撕纸纸偶角色：托盘、Dock / 任务栏、应用图标、侧栏 logo 和字标使用 Gemini Flow 生成的头像，桌角悬浮的薄荷钟使用同一角色、同一纸偶风格的全身图。管理界面继续使用黑、白和中性冷灰。

- `mint-mascot.png`：悬浮薄荷钟使用的手作撕纸纸偶全身主视觉源稿（1752 × 2336，透明底），与头像为同一个 Flow 生成的薄荷角色；服装为奶油白到淡薄荷色渐变的及踝层叠撕纸长裙、白色短袜与薄荷色圆头鞋。
- `mint-mascot-blink.png`：悬浮薄荷钟的闭眼帧，与主视觉同尺寸同构图；由 Flow 图像编辑只修改眼睛区域后羽化合成，其他像素保持睁眼稿不变。
- `mint-portrait.png`：从 Gemini Flow 生成的新薄荷肖像裁出的 1024 × 1024 圆角头像，用于应用图标、logo 与字标。
- `mascot-clock.png` / `mascot-blink.png`：按相同取景框导出的 304 × 448 图像，在薄荷钟中按 76 × 112 点区域显示。使用保色图像渲染，不能当作单色图标蒙版。
- `logo.png`（256 × 256）与 `wordmark.png` / `wordmark-dark.png`（912 × 192）：薄荷头像与原有 FORCE 几何字形；明暗版只切换字色。
- `wordmark-lettering.svg`：原有 FORCE 字形路径，不依赖字体。
- `icon.png` / `Force.icns` / `Force.ico`：薄荷头像应用图标；ICO 包含 16、32、48、256 px。macOS 的 Dock 图标和 Windows 的托盘 / 任务栏图标都使用这一组文件。
- `cat-side-expanded-clock.svg` / `cat-side-expanded-clock-outline.svg`：沿用旧文件名的中性深色控制面板与轮廓，与角色无关，展开时不拉伸角色。

新主形象由 Gemini Flow 以旧头像为风格参考生成，悬浮钟全身图以新头像为参考保持同一纸偶角色与画风（贴边收纳与贴边把手已移除）。应用图标、头像、字标与悬浮钟资源都由脚本从源图导出；修改对应源图后运行以下命令导出应用资源：

```sh
swift scripts/generate-brand-assets.swift
swift scripts/generate-icons.swift
```

第一步统一取景与尺寸并生成字标，第二步导出平台图标；不手工重画派生图。眨眼稿需与主视觉保持相同尺寸和位置，导出的 `mascot-blink.png` 必须只与睁眼版在眼部有差异；检查眼部淡入淡出与计时文字在真实薄荷钟里的效果。

## README 封面

封面沿用 [Force 官网](https://force.yuxino.cn/) 的窗边手账插画和配色，按 1706 × 922 像素单独导出，仅用于文档。上述应用资源脚本不会生成这些图片。

| 语言 | 浅色 | 深色 |
| --- | --- | --- |
| [简体中文](../README.zh-CN.md) | [readme-cover.png](readme-cover.png) | [readme-cover-dark.png](readme-cover-dark.png) |
| [English](../README.md) | [readme-cover-en.png](readme-cover-en.png) | [readme-cover-en-dark.png](readme-cover-en-dark.png) |

两份 README 都用 `<picture>` 和 `prefers-color-scheme` 选择封面，默认显示浅色版。验收时检查 GitHub 的浅色和深色主题，包括与系统主题不同的组合。
