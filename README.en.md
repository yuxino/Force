<p align="center">
  <a href="https://force.yuxino.cn/">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/readme-cover-en-dark.png">
      <img src="assets/readme-cover-en.png" width="100%" alt="Force website. Mint writes in a journal by the window.">
    </picture>
  </a>
</p>

# Force

Use Force to schedule work and track time on your calendar. If you forget to start the timer, you can add the time later.

Force is free and open source. Your calendar, tasks, and time records stay on your device by default. No account is required. The desktop app is currently available in Simplified Chinese.

[Download](https://github.com/yuxino/Force/releases/latest) · [Website (Chinese)](https://force.yuxino.cn/) · [Release notes](https://github.com/yuxino/Force/releases) · [Issues](https://github.com/yuxino/Force/issues) · [中文](README.md)

## A simple daily workflow

- **Focus:** Pick an activity or task, then start an elapsed timer or countdown. Mint is a freely draggable floating clock. Closing the main window does not interrupt the timer; unfinished timers can be recovered after restart.
- **Plan and record:** Day, week, month and year views distinguish plans from actual work. Drag to plan or backfill; edit, search and export records as CSV.
- **Reflect:** Review focus trends and activity breakdowns. Countdown dates and habit check-ins are tracked separately and do not add focus time.

Optional features:

- **App usage tracking:** Local foreground app durations on macOS and Windows. Off by default; unsupported on Linux. On macOS, window titles require Screen Recording permission.
- **Smart entry:** Supply your own OpenAI-compatible endpoint, model and API key. The configured provider may charge for requests. Turn a sentence into draft records, plans, tasks or notes, then review and confirm them. This feature is not needed for the calendar or timer.

## Install

Download from [GitHub Releases](https://github.com/yuxino/Force/releases/latest) and verify the files against `SHA256SUMS`.

| System | Installation |
| --- | --- |
| macOS 15+ | Choose `aarch64` for Apple silicon or `x86_64` for Intel. Open the DMG and drag the app into Applications. The installer is not notarized; verify its source and keep system protections enabled. |
| Windows x64 | Extract the ZIP and run `Force.exe`; requires the [Visual C++ v14 x64 runtime](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist). |
| Linux x64 | Extract and run `force`. Built on Ubuntu 24.04; system graphics and audio libraries are required. |

Quit Force before updating. Back up your data before upgrading from v0.1.2 or earlier; those versions cannot read the upgraded database.

## Privacy

- Local SQLite storage, with no cloud sync or account. Optional app usage tracking records app names, foreground time and available window titles; it does not capture keystrokes or window contents.
- The desktop app uses the network only when you explicitly check for an update or request smart entry. The latter sends only the current input, local time and time zone, and activity names to your configured service—not your task history, records or file paths.
- Your API key is stored in a local configuration file and masked in the interface. Review smart-entry drafts before writing them to your database.

[MIT license](LICENSE)
