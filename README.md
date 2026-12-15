<p align="center">
  <a href="assets/readme-cover.png#gh-light-mode-only">
    <img src="assets/readme-cover.png" width="100%" alt="Force — 时间会把微小的坚持，变成意想不到的改变。下方小字：鸡蛋从外面打破是食物，从里面打破才是新生。我的未来居然全部取决于我自己吗？会不会有点太不靠谱了？右侧是原创 Q 版看板娘薄荷：薄荷青到淡紫渐变的蓬松双马尾、奶油白卫衣，抱着一只薄荷色小闹钟。" />
  </a>
  <a href="assets/readme-cover-dark.png#gh-dark-mode-only">
    <img src="assets/readme-cover-dark.png" width="100%" alt="Force — 时间会把微小的坚持，变成意想不到的改变。下方小字：鸡蛋从外面打破是食物，从里面打破才是新生。我的未来居然全部取决于我自己吗？会不会有点太不靠谱了？右侧是原创 Q 版看板娘薄荷：薄荷青到淡紫渐变的蓬松双马尾、奶油白卫衣，抱着一只薄荷色小闹钟。" />
  </a>
</p>

Force 是一款带悬浮薄荷钟的桌面日历与计时工具。无需账号，数据保存在本机。

[下载最新版](https://github.com/yuxino/Force/releases/latest) · [更新说明](https://github.com/yuxino/Force/releases) · [反馈问题](https://github.com/yuxino/Force/issues) · [MIT](LICENSE)

## 功能

- **薄荷钟**：Q 版看板娘薄荷陪你正计时、倒计时、暂停与继续；macOS / Windows 支持贴边收纳。
- **日历**：提供日、周、月、年四种视图；在日/周时间轴或月历上按住拖动连选即可快速记录时间、批量安排或批量删除，年视图展示全年专注热力。
- **记录**：按日查看并搜索真实投入，支持批量删除、修正记录及导出 CSV。
- **分析**：查看专注趋势、活动投入与坚持打卡。
- **倒数日**：记下考试和重要日子；大号剩余天数、铃铛与进度线按紧迫程度着色——已过期、今天或 7 天内红褐，8–30 天暖琥珀，更远期使用沉静蓝；每天打开时会提醒。
- **习惯**：每天问一句“今天做了吗？”，一键打卡并在日历当天留下标记；没打卡的日期保持空白。
- **智能录入（可选，自带 API Key）**：配置 OpenAI 兼容接口后，输入“昨天下午 2 点到 3 点半写论文”这类文字，解析为补记、安排、待办或随手记，勾选确认后写入。只有主动点“解析”才发送当前输入、时间和活动名称；Key 只保存在本机数据目录。

## 安装

- **macOS 15+**：Apple 芯片选 `aarch64`，Intel 选 `x86_64`；打开 DMG 后拖入应用程序文件夹。安装包未公证。
- **Windows x64**：解压 ZIP，运行 `Force.exe`；需要 [Visual C++ v14 x64 运行库](https://learn.microsoft.com/zh-cn/cpp/windows/latest-supported-vc-redist)。
- **Linux x64**：解压后运行 `force`；基于 Ubuntu 24.04 构建，需要系统图形与音频库。

更新前退出 Force。从 v0.1.2 或更早版本升级前请备份数据，升级后这些旧版本无法读取。
