<div align="center">
  <a href="docs/brand/product-icon.png"><img src="https://cdn.jsdelivr.net/gh/yuxino/Force@ed2e29543210a500104f0be2ea46e9aea3bba51e/docs/brand/product-icon.png" width="96" height="96" alt="Force"></a>
  <h1>Force</h1>
  <p>用 Force 在日历上排计划、记工时，忘了开计时也能补记。</p>
  <p><a href="https://force.yuxino.cn/">官网</a> · <a href="https://github.com/yuxino/Force/releases/latest">下载</a> · <a href="https://github.com/yuxino/Force/releases">更新说明</a> · <a href="https://github.com/yuxino/Force/issues">反馈问题</a></p>
  <p><a href="README.md">English</a> · <strong>简体中文</strong></p>
</div>

<p align="center">
  <a href="https://force.yuxino.cn/">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/readme-cover-dark.png">
      <img src="assets/readme-cover.png" width="100%" alt="Force 官网。薄荷坐在窗边写手账。">
    </picture>
  </a>
</p>

Force 免费开源，无需注册。日历、任务和时间记录默认保存在本机。

## 用 Force 做什么

- **开始专注**：选一个活动或任务，开始正计时或倒计时。薄荷钟是可以自由拖动的独立浮窗；关闭主窗口不会中断计时，未结束的计时在重启后可恢复。
- **安排与记录**：日、周、月、年日历中，计划与真实投入分开。支持拖动安排、补记时间、修改和搜索记录，以及导出 CSV。
- **回看一天**：通过专注趋势与活动占比了解时间流向；倒数日只记日期，习惯只记是否完成，不会被计入专注时长。

还可以按需启用以下功能：

- **使用追踪**：在 macOS、Windows 本机统计前台应用的时长。默认关闭；Linux 暂不支持，macOS 窗口标题需要屏幕录制权限。
- **智能录入**：自行配置 OpenAI 兼容接口、模型与 API Key（服务可能收费），写一句话生成待确认的补记、安排、待办或随手记。关闭此功能不影响核心体验。

## 安装

从 [GitHub Releases](https://github.com/yuxino/Force/releases/latest) 按系统下载安装包。可用同页 `SHA256SUMS` 核对下载文件。

| 系统 | 安装说明 |
| --- | --- |
| macOS 15+ | Apple 芯片选择 `aarch64`，Intel 选择 `x86_64`；打开 DMG 后拖入应用程序文件夹。安装包未公证，请核实来源，不要关闭系统安全保护。 |
| Windows x64 | 解压 ZIP 并运行 `Force.exe`；需要 [Visual C++ v14 x64 运行库](https://learn.microsoft.com/zh-cn/cpp/windows/latest-supported-vc-redist)。 |
| Linux x64 | 解压后运行 `force`；基于 Ubuntu 24.04 构建，需要系统图形和音频库。 |

更新前退出 Force。从 v0.1.2 或更早版本升级前请备份数据，升级后这些旧版本无法读取。

## 隐私

- 本地 SQLite，无云同步或账号；使用追踪只在明确开启后记录应用名、前台时长与获准访问的窗口标题，不记录按键或窗口内容。
- 桌面应用仅在主动检查更新或点击「解析」时联网。智能录入仅将当前输入、本地时间和时区、活动名称发送至你配置的服务商；不会发送任务历史、记录或文件路径。
- API Key 保存于本机配置文件，界面以掩码显示。智能录入结果须明确确认后才写入本地数据。

[MIT 许可证](LICENSE)
