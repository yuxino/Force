# Interaction refactor: one time line

Status: both implementation passes are in the working tree and the signed
second-pass build is installed. Automated and native-keyboard checks passed;
native pointer/visual and IME verification remain explicitly unverified with
the user's acceptance of that limitation.
This document owns the interaction model for the next pass; where it differs
from older navigation or composition notes, this document wins.

Implemented in the working tree: three primary destinations, the header timer
status, the task switcher drawer, records as a first-class destination, the
shared day/week selection tray and the expandable daily composition table.
Native acceptance of the first pass is complete with temporary data. The
second-pass signed build replaced the formal app after the user accepted the
unverified native pointer/visual and IME portions recorded in the QA note.

## Diagnosis

Force currently exposes two tabs but hides four kinds of work

- `日历` holds planning and real records.
- `计时` is a full workspace with no stable entry point. It is only reachable
  after starting a timer or from `返回计时`.
- `记录` is buried under `统计` as `明细与导出`.
- `统计` mixes trends with day records.
- A saved, unscheduled task can become difficult to find after leaving the
  timer workspace.

The interface also repeats the current timer in page bodies, after it already
exists in the floating clock. Creation works from several places with similar
but different rules.

## Direction

Make the management window one continuous time line:

**plan in the calendar → do it in the focus workspace → review it in records → see it accumulate in analysis.**

### Primary destinations

The header has exactly three primary destinations:

| Destination | Job |
| --- | --- |
| 日历 | Plan and review time structure. Month, week, day and year share one toolbar. |
| 记录 | Review one real day: sessions, notes, search and CSV export. |
| 分析 | Read trends and daily distribution. It no longer hides record details. |

The focus workspace is contextual, not a fourth tab. It opens when work starts,
when the current timer is opened, or when a task is chosen.

### One global timer presence

A compact timer status sits in the header beside `新建` whenever a running or
paused session exists. It shows the same time as the clock and offers
pause/continue without changing page. Opening it returns to the focus
workspace. Page-level `返回计时` banners are removed; there is one place to see
and return to the current timer.

The timer chip follows the floating clock's priority: a running session wins
over a paused one, and browsing a paused task never retargets the running
timer.

### Task list without a fourth tab

A `任务 N` control in the header opens a task drawer from the right. It is a
contextual task picker, not primary navigation. Choosing a task opens the
focus workspace with that task selected. This gives saved tasks a stable home
without making `计时` a tab. The focus workspace keeps its 240-point task
sidebar.

On the focus workspace the switcher is hidden because the same list is already
visible.

### One creation language

`新建` remains the one global creation action. Its tabs keep their four jobs:
任务, 安排, 补记, 随手记. The task tab starts with the activity picker, then an
optional description, then timing mode. `保存任务` saves without starting;
`开始计时` starts explicitly.

Date-specific entry remains contextual: the calendar day details and the
time-grid selection tray open the same dialog with the date and time already
filled. Each type retains its own draft. Close, Escape and outside clicks
suspend a draft; explicit Cancel discards the current type.

### Calendar selection

A time-grid click or drag selects a range with visible 15-minute feedback.
A selection tray appears at the bottom of the calendar, showing date, range,
duration and the applicable actions. `记录时间` and `安排日程` open the shared
creation dialog with prefilled context. The tray is shared by day and week
views; the month view keeps click-to-open day details.

The tray does not replace the shared dialog with a second set of fields. The
existing quick-record behaviour is preserved in the tray as direct activity
choices where appropriate.

### Records and analysis

`记录` becomes a real destination with the 53-week activity calendar, date
navigation, day total, search, expandable rows, notes and CSV export. It no
longer has a back link to analysis.

`分析` shows only trends, daily composition and the existing focus/habit
scope. It becomes less dense by showing a daily composition bar instead of
five repeated time columns; expanding a row reveals the exact class totals and
a link to that day's records.

### Visual rules

- Keep the existing black, white and neutral-gray system, system type,
  tabular numbers, the wordmark and the Siamese cat.
- Keep the 68-point header, 976-point wrapper, 40-point side insets,
  32-point content gap and 240-point task sidebar.
- Add no decorative cards, gradients or marketing prose. Rules, spacing and
  type weight carry hierarchy.
- One primary action per state. Errors stay beside the field; disabled actions
  stay legible.
- At 780 × 620 the header must still fit brand, three destinations, timer
  status, task switcher, 新建 and settings. The task switcher hides on the
  focus workspace.

## Prototype

Open [the self-contained prototype](../design/force-interaction-prototype.html)
in a browser. It uses synthetic data and needs no server.

Key states:

- month overview, day detail drawer, day selection and week/year views;
- records, analysis and settings;
- focus setup, running, paused and saved receipt;
- the shared 任务/安排/补记/随手记 dialog.

Screenshots rendered headlessly at 1040 × 780 and 780 × 620 live in
`docs/design/screenshots/`.

The prototype is a design artifact, not native acceptance. GPUI layout tests,
the signed native app and real input methods remain the acceptance boundary.

## Implementation order

1. [x] Split primary navigation into 日历, 记录 and 分析; move records out of
   analysis.
2. [x] Add the global timer status and remove duplicate return banners.
3. [x] Add the task drawer and wire it to the task list.
4. [x] Keep creation unified and prefill it from calendar selections.
5. [x] Refine the selection tray, analysis composition rows and header density.
6. [x] Complete available second-pass verification and deliver the signed formal
   app. GPUI tests, the full check and native keyboard verification passed; the
   user accepted that this CUA session could not deliver verified pointer
   input, capture the window, or exercise real IME composition.
