<div align="center">
  <a href="docs/brand/product-icon.png"><img src="https://cdn.jsdelivr.net/gh/yuxino/Force@ed2e29543210a500104f0be2ea46e9aea3bba51e/docs/brand/product-icon.png" width="96" height="96" alt="Force"></a>
  <h1>Force</h1>
  <p>Plan your day, track time and fill in missed hours on one calendar.</p>
  <p><a href="https://force.yuxino.cn/en.html">Website</a> · <a href="https://github.com/yuxino/Force/releases/latest">Download</a> · <a href="https://github.com/yuxino/Force/releases">Release notes</a> · <a href="https://github.com/yuxino/Force/issues">Issues</a></p>
  <p><strong>English</strong> · <a href="README.zh-CN.md">简体中文</a></p>
</div>

<p align="center">
  <a href="https://force.yuxino.cn/en.html">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/readme-cover-en-dark.png">
      <img src="assets/readme-cover-en.png" width="100%" alt="Force website. Mint writes in a journal by the window.">
    </picture>
  </a>
</p>

Force is free and open source. Your calendar, tasks, and time records stay on your device by default. No account is required. The desktop app is currently available in Simplified Chinese.

<a name="用-force-做什么"></a>

## A simple daily workflow

- **Time an activity or task** with a count-up timer or a countdown. Drag the floating Mint clock anywhere on your desktop. Closing the main window keeps the timer running. You can resume unfinished timers after restarting Force.
- **Compare planned and actual time** by day, week, month or year. Drag to schedule work or add time you missed. You can edit, search and export records as CSV.
- **Review focus trends** and see how much time you spend on each activity. Countdown dates and habit check-ins are tracked separately and do not add focus time.

### Optional features

- **App usage tracking** records how long each app stays in the foreground on macOS and Windows. It is off by default and unavailable on Linux. On macOS, window titles require Screen Recording permission.
- **Smart entry** uses your own OpenAI-compatible endpoint, model and API key. The configured provider may charge for requests. Turn a sentence into draft records, plans, tasks or notes, then review and confirm them. This feature is not needed for the calendar or timer.

<a name="安装"></a>

## Install

Download from [GitHub Releases](https://github.com/yuxino/Force/releases/latest) and verify the files against `SHA256SUMS`.

| System | Installation |
| --- | --- |
| macOS 15+ | Choose `aarch64` for Apple silicon or `x86_64` for Intel. Open the DMG and drag the app into Applications. The installer is not notarized. Verify its source and keep system protections enabled. |
| Windows x64 | Extract the ZIP and run `Force.exe`. You need the [Visual C++ v14 x64 runtime](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist). |
| Linux x64 | Extract and run `force`. The Ubuntu 24.04 build requires system graphics and audio libraries. |

Quit Force before updating. Back up your data before upgrading from v0.1.2 or earlier. Those versions cannot read the upgraded database.

<a name="隐私"></a>

## Privacy

- Local SQLite storage, with no cloud sync or account. Optional app usage tracking records app names, foreground time and available window titles. It does not capture keystrokes or window contents.
- The desktop app uses the network only when you explicitly check for an update or request smart entry. Smart entry sends only your current input, local time and time zone, and activity names to your chosen provider. Your task history, records and file paths stay on your device.
- Your API key is stored in a local configuration file and masked in the interface. Review smart-entry drafts before writing them to your database.

[MIT license](LICENSE)
