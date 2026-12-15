# Force 品牌资产

原创 Q 版看板娘 **薄荷（Mint）**：薄荷青到淡紫渐变的蓬松双马尾、奶油白连帽卫衣与薄荷色蝴蝶结，双手抱一只薄荷色小闹钟。气质软糯、治愈、略带天然呆；只借鉴青绿色双马尾的软萌偶像感，不复刻任何既有动漫角色的服装、标志或具体造型。角色色只用于品牌插画，管理界面继续使用黑、白和中性冷灰。

- `mint-mascot.png`：全身主视觉源稿（1752 × 2336，透明底）。
- `mint-mascot-blink.png`：闭眼帧，与主视觉同尺寸同构图；仅眼部区域由 Gemini 生成的闭眼稿羽化合成，其他像素保持睁眼稿不变。
- `mint-portrait.png`：从主视觉裁出的 1120 × 1120 方形头像，用于小标志、字标与应用图标。
- `mascot-clock.png` / `mascot-blink.png`：按相同取景框导出的 304 × 448 图像，在薄荷钟中按 76 × 112 点区域显示。使用保色图像渲染，不能当作单色图标蒙版。
- `mint-grip-left.png` / `mint-grip-right.png`：独立的「小手抓边」贴边把手，右侧为左侧的水平镜像；从奶油白袖口里伸出的小手在 40 × 36 点边缘窗口内完整显示。仅在空闲或准备状态显示，不与计时读数叠放。生成规格见 [grip-prompt.md](grip-prompt.md)。
- `logo.png`（256 × 256）与 `wordmark.png` / `wordmark-dark.png`（912 × 192）：头像与原有 FORCE 几何字形；明暗版只切换字色。
- `wordmark-lettering.svg`：原有 FORCE 字形路径，不依赖字体。
- `icon.png` / `Force.icns` / `Force.ico`：新头像配白色圆角底的应用图标；ICO 包含 16、32、48、256 px。
- `cat-side-expanded-clock.svg` / `cat-side-expanded-clock-outline.svg`：沿用旧文件名的中性深色控制面板与轮廓，与角色无关，展开时不拉伸角色。
- `readme-cover.png` / `readme-cover-dark.png`：以薄荷主视觉为参考的封面，保留两行现代黑体主标语，下方用灰色小字放置两句辅助文案。README 不额外重复 Logo 或句子。

角色和封面画稿由图像生成工具（Gemini）制作；透明底由脚本从纯白背景抠出，闭眼稿与主视觉同框后由导出脚本统一取景。修改角色时更新源画稿，再运行以下命令导出应用资源：

```sh
swift scripts/generate-brand-assets.swift
swift scripts/generate-icons.swift
```

第一步统一取景与尺寸并生成字标，第二步导出平台图标；不手工重画派生图。眨眼稿需与主视觉保持相同尺寸和位置，导出的 `mascot-blink.png` 必须只与睁眼版在眼部有差异；检查眼部淡入淡出与计时文字在真实薄荷钟里的效果。封面保留角色配色、白色卫衣与抱钟姿态；明暗版保持相同的主标语、辅助小字与排版；辅助文案不得替换或抢占主标语。

README 明暗图片通过链接上的 `#gh-light-mode-only` / `#gh-dark-mode-only` 跟随 GitHub 页面主题。验收需覆盖系统主题与 GitHub 主题相反的组合；仅检查本地 `prefers-color-scheme` 不能证明 GitHub 显示正确。
