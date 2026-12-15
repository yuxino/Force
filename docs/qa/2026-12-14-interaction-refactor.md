# Interaction refactor checks

Date: 2026-12-14

## Scope

Interaction direction and clickable prototype for the three-destination
navigation, global timer status, task switcher, records split and repeated
timer-banner cleanup.

The working tree implements:

- primary navigation 日历 / 记录 / 分析;
- a current-timer status in the header with open and pause/continue controls;
- a header 任务 switcher that opens the unfinished task list in a right-hand
  drawer and returns to the focus workspace with the chosen task selected;
- records as a first-class destination without the old analysis back link; and
- removal of page-body timer banners from analysis, records, settings, life
  analysis, focus and the calendar toolbar.

The second pass also implements the shared day/week selection tray and the
expandable daily composition table. Focus remains merged wall-clock time;
composition proportions use additive task investment.

## Automated checks

- `scripts/check.sh` passed (format, clippy, workspace tests and diff check).
- `cargo test -p force-app --features ui-test-support --locked` passed:
  327 tests.
- `cargo clippy -p force-app --all-targets --features ui-test-support --locked -- -D warnings`
  passed.

New GPUI TestPlatform coverage:

- `header_timer_and_task_switcher_keep_current_work_reachable` checks header
  bounds at 1040 × 780 and 780 × 620, timer pause/resume without navigation,
  drawer open/close by button and scrim, and switching to a pending task while
  preserving the running timer.
- `header_timer_keeps_header_controls_apart_for_long_rounds` checks the same
  header ordering with a long elapsed round.
- Selection-tray tests cover bounded scrolling and fixed controls at both
  window sizes, non-modal calendar controls, arrangement prefill and suspended
  draft preservation.
- Analysis tests cover composition/details bounds, distinct focus versus
  investment semantics, record links, and collapsing details with Escape,
  period changes and scope changes.

The clickable prototype was smoke-tested in headless Chromium: navigation,
task drawer, timer pause/resume, creation dialog tabs, creating and starting a
task, calendar day navigation, records search, analysis/habit scopes and adding
a settings tag.

## Artifacts

- Prototype: `docs/design/force-interaction-prototype.html`
- Headless previews: `docs/design/screenshots/` at 1040 × 780 and 780 × 620
- Signed production build: `build/Force.app`, Apple Development identity,
  bundle identifier `app.yuxino.force`, version 0.1.9.
- Native temporary-data captures:
  `docs/qa/2026-12-14-interaction-refactor-native/`

## First-pass native acceptance

The signed build was installed over `/Applications/Force.app` without changing
its bundle identifier, signing identity, install path or production data
directory. The old process was closed; the installed build launched and opened
the production database. A second installed instance was started with
`--data-dir /tmp/force-native-acceptance` for acceptance and then closed.

Checked natively with the temporary data:

- the three primary destinations and the header `任务` switcher at 1040 × 780
  and the 780 × 620 minimum;
- a seeded running timer appears in the header, pauses from the header without
  leaving the calendar, and opens the focus workspace when clicked;
- the task switcher opens the right-hand list and choosing a pending task
  opens its focus setup while another paused round remains in the task list;
- `Cmd/Ctrl+N` opens the shared creation dialog, ordinary key presses edit the
  description, Escape closes it, reopening keeps the draft, and typing works
  immediately after reopening;
- the signed app binary and install path match the new build.

The native IME composition flow was not re-exercised in this pass.

## Second-pass verification status

The new signed production build launches with `--data-dir
/tmp/force-second-native`. Using CUA keyboard events and the activity picker,
the temporary database saved `CUA键盘验收`; Escape suspended another draft,
reopening preserved it, additional typing worked, and Return saved
`CUA草稿恢复`. These checks used only the seeded temporary database.

Second-pass native pointer and visual acceptance is **not complete**. The GPUI
content does not expose internal accessibility nodes in this session. CUA
mouse movement reports `HOVER_UNAVAILABLE`; click dispatch alone did not
produce a verifiable hit. Screen Recording permission is false, so no new
native screenshot was captured. The unsuccessful coordinate attempts created
no arrangement and are not counted as acceptance. No real IME composition was
performed.

The user was informed of those limits and explicitly accepted them for formal
delivery. The signed second-pass build was installed over `/Applications/Force.app`
after closing the previous formal instance. The installed bundle kept
`app.yuxino.force`, version `0.1.9`, the existing Apple Development identity,
the install path and the production data directory. Its executable SHA-256
matches `build/Force.app`: `93e26af07693e348a067ab5eb331cdca05a0b5deddd537cd669cead3671fb95d`.
The installed process started from `/Applications/Force.app` and exposed its
native management window. Automated tests and native keyboard checks must not
be represented as native pointer, screenshot or IME acceptance.
