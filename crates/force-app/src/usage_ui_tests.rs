//! Headless UI checks for the usage-tracking page on GPUI's TestPlatform.
//!
//! These assert layout bounds and dispatched events only. Native pixels, font
//! shaping and the OS window-title permission are verified separately.

use chrono::{Days, Local, NaiveDate, TimeZone, Timelike};
use force_core::{UsageAppTotal, UsageOverview, UsageWindowTotal};
use gpui::{Bounds, Pixels, TestAppContext, point, px};

use crate::{
    headless_ui_tests::ManagerHarness,
    model::{Page, day_bounds},
    usage_view::{
        UsageActivity, UsageAppMeta, UsageInsights, UsageRange, UsageRangeData, UsageState,
        sorted_apps, sorted_windows, usage_activity_time, usage_app_meta_text, usage_bar_fraction,
        usage_empty_copy, usage_hourly_fraction, usage_insights_text, usage_overview_has_data,
        usage_percent_label, usage_recent_activities, usage_window_title,
    },
};

const ATLAS_APP_ID: &str = "dev.synthetic.atlas";
const LUMEN_APP_ID: &str = "dev.synthetic.lumen";
const PULSE_APP_ID: &str = "dev.synthetic.pulse";
const PINBOARD_APP_ID: &str = "dev.synthetic.pinboard";
const RARE_APP_ID: &str = "dev.synthetic.rare";
const ARCHIVE_APP_ID: &str = "dev.synthetic.archive";

const LONG_APP: &str =
    "Atlas Notes with a deliberately long synthetic application name for truncation";
const LONG_WINDOW: &str =
    "Quarterly planning notes with a deliberately long synthetic window title";

const TODAY_TOTAL: i64 = 10_000;
const WEEK_TOTAL: i64 = 19_000;

/// Synthetic foreground segments for one local day. Six segments produce five
/// apps and six windows: 60%, 30%, 9%, 0.99% and 0.01% of today's total.
const TODAY_SEGMENTS: &[(&str, &str, &str, i64)] = &[
    (ATLAS_APP_ID, LONG_APP, LONG_WINDOW, 4_000),
    (ATLAS_APP_ID, LONG_APP, "Roadmap review", 2_000),
    (LUMEN_APP_ID, "Lumen Reader", "Reference article", 3_000),
    (PULSE_APP_ID, "Pulse Mail", "", 900),
    (PINBOARD_APP_ID, "Pinboard", "Saved links", 99),
    (RARE_APP_ID, "Rare Tool", "One small task", 1),
];

fn settle(manager: &mut ManagerHarness) {
    manager.cx.update(|window, _| window.refresh());
    manager.cx.run_until_parked();
}

fn fits_width(child: Bounds<Pixels>, parent: Bounds<Pixels>) {
    assert!(
        child.left() >= parent.left() - px(1.),
        "{child:?} outside {parent:?}"
    );
    assert!(
        child.right() <= parent.right() + px(1.),
        "{child:?} outside {parent:?}"
    );
}

fn named_bounds(manager: &mut ManagerHarness, selector: String) -> Bounds<Pixels> {
    let selector: &'static str = Box::leak(selector.into_boxed_str());
    manager.bounds(selector)
}

fn has_selector(manager: &mut ManagerHarness, selector: &str) -> bool {
    let selector: &'static str = Box::leak(selector.to_owned().into_boxed_str());
    manager.cx.debug_bounds(selector).is_some()
}

/// Bring a control that lives below the fold into the outer page viewport
/// with real wheel input, the same way the analysis UI tests do.
fn reveal(manager: &mut ManagerHarness, selector: &'static str) {
    let viewport = manager.bounds("manager-viewport");
    let row = manager.bounds(selector);
    let delta = viewport.bottom() - px(12.) - row.bottom();
    if delta < px(0.) {
        manager.scroll_at(
            point(viewport.left() + px(8.), viewport.center().y),
            f32::from(delta),
        );
    }
}

fn update_usage(manager: &mut ManagerHarness, update: impl FnOnce(&mut UsageState)) {
    manager.view.update(&mut manager.cx, |view, cx| {
        update(&mut view.usage);
        cx.notify();
    });
    settle(manager);
}

/// Render the usage page with state pinned by the caller. The view is switched
/// directly instead of through `navigate`, because `navigate` refreshes the
/// overviews and switch from the store and would replace the synthetic state.
fn show_usage_page(manager: &mut ManagerHarness) {
    manager.view.update_in(&mut manager.cx, |view, _, cx| {
        view.page = Page::Usage;
        cx.notify();
    });
    settle(manager);
}

fn open_usage_with(
    cx: &mut TestAppContext,
    width: f32,
    height: f32,
    update: impl FnOnce(&mut UsageState),
) -> ManagerHarness {
    let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Focus);
    update_usage(&mut manager, update);
    show_usage_page(&mut manager);
    manager
}

fn today_overview() -> UsageOverview {
    UsageOverview {
        total_seconds: TODAY_TOTAL,
        apps: vec![
            UsageAppTotal {
                app_id: ATLAS_APP_ID.to_owned(),
                app_name: LONG_APP.to_owned(),
                seconds: 6_000,
            },
            UsageAppTotal {
                app_id: LUMEN_APP_ID.to_owned(),
                app_name: "Lumen Reader".to_owned(),
                seconds: 3_000,
            },
            UsageAppTotal {
                app_id: PULSE_APP_ID.to_owned(),
                app_name: "Pulse Mail".to_owned(),
                seconds: 900,
            },
            UsageAppTotal {
                app_id: PINBOARD_APP_ID.to_owned(),
                app_name: "Pinboard".to_owned(),
                seconds: 99,
            },
            UsageAppTotal {
                app_id: RARE_APP_ID.to_owned(),
                app_name: "Rare Tool".to_owned(),
                seconds: 1,
            },
        ],
        windows: vec![
            UsageWindowTotal {
                app_id: ATLAS_APP_ID.to_owned(),
                app_name: LONG_APP.to_owned(),
                window_title: LONG_WINDOW.to_owned(),
                seconds: 4_000,
            },
            UsageWindowTotal {
                app_id: LUMEN_APP_ID.to_owned(),
                app_name: "Lumen Reader".to_owned(),
                window_title: "Reference article".to_owned(),
                seconds: 3_000,
            },
            UsageWindowTotal {
                app_id: ATLAS_APP_ID.to_owned(),
                app_name: LONG_APP.to_owned(),
                window_title: "Roadmap review".to_owned(),
                seconds: 2_000,
            },
            UsageWindowTotal {
                app_id: PULSE_APP_ID.to_owned(),
                app_name: "Pulse Mail".to_owned(),
                window_title: String::new(),
                seconds: 900,
            },
            UsageWindowTotal {
                app_id: PINBOARD_APP_ID.to_owned(),
                app_name: "Pinboard".to_owned(),
                window_title: "Saved links".to_owned(),
                seconds: 99,
            },
            UsageWindowTotal {
                app_id: RARE_APP_ID.to_owned(),
                app_name: "Rare Tool".to_owned(),
                window_title: "One small task".to_owned(),
                seconds: 1,
            },
        ],
    }
}

fn fixed_now(today: NaiveDate) -> i64 {
    // A deterministic local evening, after every seeded segment and before the
    // next local midnight, independent of when the test actually runs.
    day_bounds(today).0 + 20 * 3600
}

/// Persist synthetic segments just after local midnight of `day`, ending well
/// before the fixed ``now`` used by the page state.
fn seed_segments(
    manager: &mut ManagerHarness,
    day: NaiveDate,
    segments: &[(&str, &str, &str, i64)],
) {
    let (day_start, _) = day_bounds(day);
    let total: i64 = segments.iter().map(|(_, _, _, seconds)| *seconds).sum();
    let mut cursor = day_start + total + 60;
    manager.view.update(&mut manager.cx, move |view, _| {
        let store = view.store.as_mut().unwrap();
        for (app_id, app_name, title, seconds) in segments.iter().rev() {
            let start = cursor - *seconds;
            let id = store
                .start_usage_segment(app_id, app_name, title, start)
                .unwrap();
            store.finish_usage_segment(id, cursor).unwrap();
            cursor = start;
        }
    });
}

fn seed_exact_segments(manager: &mut ManagerHarness, segments: &[(&str, &str, &str, i64, i64)]) {
    manager.view.update(&mut manager.cx, |view, _| {
        let store = view.store.as_mut().unwrap();
        for (app_id, app_name, title, started_at, ended_at) in segments {
            let id = store
                .start_usage_segment(app_id, app_name, title, *started_at)
                .unwrap();
            store.finish_usage_segment(id, *ended_at).unwrap();
        }
    });
}

fn refresh_usage_at(manager: &mut ManagerHarness, now: i64) {
    manager.view.update(&mut manager.cx, |view, cx| {
        let store = view.store.as_ref().unwrap();
        view.usage.refresh(store, now).unwrap();
        cx.notify();
    });
    settle(manager);
}

#[gpui::test]
fn usage_page_navigates_from_sidebar_and_empty_states_switch_tracking(cx: &mut TestAppContext) {
    for (width, height, content_width) in [(1040., 780., 768.), (780., 620., 668.)] {
        let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Focus);
        // Pin the platform flags before the first usage frame so the test is
        // independent of the host and the permission strip is never rendered.
        update_usage(&mut manager, |usage| {
            usage.supported = true;
            usage.window_titles = true;
            usage.enabled = false;
            usage.today = UsageOverview::default();
            usage.week = UsageOverview::default();
            usage.range = UsageRange::Today;
            usage.error = None;
        });
        manager.click("usage-tab");
        manager.view.read_with(&manager.cx, |view, _| {
            assert_eq!(view.page, Page::Usage);
            assert!(!view.usage.enabled);
            assert_eq!(view.usage.range, UsageRange::Today);
            assert!(view.usage.window_titles);
            assert!(view.usage.supported);
        });

        let panel = manager.bounds("usage-panel");
        assert!(
            (panel.size.width - px(content_width)).abs() <= px(1.),
            "{width}: panel {panel:?}"
        );
        let header = manager.bounds("usage-header");
        fits_width(header, panel);
        assert!((header.size.height - px(36.)).abs() <= px(0.5));
        manager.bounds("usage-status");
        manager.bounds("usage-range-today");
        manager.bounds("usage-range-week");

        // Pristine, paused, no history: the 220-high empty panel replaces the
        // summary, rankings and clear action.
        let empty = manager.bounds("usage-empty");
        fits_width(empty, panel);
        assert!(empty.size.height >= px(220.));
        manager.bounds("usage-empty-title");
        manager.bounds("usage-empty-description");
        for selector in [
            "usage-summary",
            "usage-apps",
            "usage-windows",
            "usage-clear",
            "usage-error",
        ] {
            assert!(
                !has_selector(&mut manager, selector),
                "{selector} must not render in the pristine empty state"
            );
        }

        // The primary action keeps one 116 × 36 box while it flips between
        // "开启追踪" and "暂停追踪"; the header does not shift.
        let off_toggle = manager.bounds("usage-toggle");
        assert!((off_toggle.size.width - px(116.)).abs() <= px(0.5));
        assert!((off_toggle.size.height - px(36.)).abs() <= px(0.5));
        fits_width(off_toggle, header);
        assert!((off_toggle.right() - header.right()).abs() <= px(0.5));

        manager.click("usage-toggle");
        manager.view.read_with(&manager.cx, |view, _| {
            assert!(view.usage.enabled);
            assert!(view.usage.error.is_none());
            assert_eq!(view.page, Page::Usage);
            let settings = view.store.as_ref().unwrap().usage_settings().unwrap();
            assert!(settings.enabled);
            assert_eq!(settings.idle_seconds, 300);
        });
        assert!(!manager.cx.has_pending_prompt());
        // Enabled but still no samples: the page stays empty instead of
        // inventing a summary or ranking.
        manager.bounds("usage-empty");
        assert!(!has_selector(&mut manager, "usage-apps"));
        let on_toggle = manager.bounds("usage-toggle");
        assert_eq!(off_toggle.size, on_toggle.size);
        assert!(
            (off_toggle.left() - on_toggle.left()).abs() <= px(0.5),
            "off={off_toggle:?} on={on_toggle:?}"
        );

        manager.click("usage-toggle");
        manager.view.read_with(&manager.cx, |view, _| {
            assert!(!view.usage.enabled);
            assert!(
                !view
                    .store
                    .as_ref()
                    .unwrap()
                    .usage_settings()
                    .unwrap()
                    .enabled
            );
        });
        let off_again = manager.bounds("usage-toggle");
        assert_eq!(off_toggle.size, off_again.size);
        assert!((off_toggle.left() - off_again.left()).abs() <= px(0.5));
        manager.bounds("usage-empty");
    }
}

#[gpui::test]
fn usage_selected_range_empty_state_wins_over_history_in_the_other_range(cx: &mut TestAppContext) {
    // Pin the usage flags before the first usage frame: GPUI's TestPlatform
    // keeps debug bounds keyed by selector, so a selector that should never
    // render must not have been rendered by an earlier frame in this window.
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Focus);
    update_usage(&mut manager, |usage| {
        usage.supported = true;
        usage.window_titles = true;
        usage.error = None;
    });
    manager.click("usage-tab");

    // Pristine, paused, no history: the 220-high empty panel replaces the
    // summary, rankings and clear action.
    manager.bounds("usage-empty");
    for selector in [
        "usage-summary",
        "usage-apps",
        "usage-windows",
        "usage-clear",
        "usage-error",
    ] {
        assert!(
            !has_selector(&mut manager, selector),
            "{selector} must not render in the pristine empty state"
        );
    }

    // The week has no data even though today does: only the selected range's
    // empty state is shown, never today's summary or rankings.
    update_usage(&mut manager, |usage| {
        usage.enabled = true;
        usage.today = today_overview();
        usage.week = UsageOverview::default();
        usage.range = UsageRange::Week;
    });
    manager.bounds("usage-empty");
    for selector in [
        "usage-summary",
        "usage-apps",
        "usage-windows",
        "usage-app-row-0",
        "usage-window-row-0",
    ] {
        assert!(
            !has_selector(&mut manager, selector),
            "{selector} must not fall back to today's data"
        );
    }
    // The other range still holds history, so clearing remains reachable.
    manager.bounds("usage-clear");

    // Tracking paused with history only outside the selected range still uses
    // the range-empty copy, not the pristine "no records" message.
    update_usage(&mut manager, |usage| usage.enabled = false);
    manager.bounds("usage-empty");
    assert!(!has_selector(&mut manager, "usage-summary"));
    manager.bounds("usage-clear");
    assert_eq!(
        usage_empty_copy(false, true),
        ("这段时间还没有记录", "切换到其他时间范围看看。")
    );

    // Selecting the range that does have data reveals the summary and rankings.
    update_usage(&mut manager, |usage| usage.range = UsageRange::Today);
    manager.bounds("usage-summary");
    manager.bounds("usage-apps");
    manager.bounds("usage-windows");
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.usage.range, UsageRange::Today);
        assert_eq!(view.page, Page::Usage);
        assert_eq!(view.usage.today.total_seconds, TODAY_TOTAL);
    });
    assert_eq!(
        usage_empty_copy(false, false),
        ("还没有使用记录", "开启追踪后只在本机记录应用与窗口时长。")
    );
}

#[gpui::test]
fn usage_range_switch_reads_today_and_week_without_navigating(cx: &mut TestAppContext) {
    let today = Local::now().date_naive();
    let yesterday = today.checked_sub_days(Days::new(1)).unwrap();
    let two_days_ago = today.checked_sub_days(Days::new(2)).unwrap();
    let now = fixed_now(today);
    for (width, height, content_width) in [(1040., 780., 768.), (780., 620., 668.)] {
        let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Usage);
        manager.view.update(&mut manager.cx, |view, _| {
            view.store
                .as_mut()
                .unwrap()
                .set_usage_enabled(true)
                .unwrap();
        });
        seed_segments(&mut manager, today, TODAY_SEGMENTS);
        seed_segments(
            &mut manager,
            yesterday,
            &[(LUMEN_APP_ID, "Lumen Reader", "Reference article", 1_800)],
        );
        seed_segments(
            &mut manager,
            two_days_ago,
            &[(ARCHIVE_APP_ID, "Archive Sync", "Weekly archive", 7_200)],
        );
        refresh_usage_at(&mut manager, now);
        update_usage(&mut manager, |usage| {
            usage.supported = true;
            usage.window_titles = true;
            usage.error = None;
        });

        let panel = manager.bounds("usage-panel");
        assert!((panel.size.width - px(content_width)).abs() <= px(1.));
        assert_eq!(manager.page(), Page::Usage);
        manager.view.read_with(&manager.cx, |view, _| {
            assert!(view.usage.enabled);
            assert_eq!(view.usage.range, UsageRange::Today);
            assert_eq!(view.usage.today.total_seconds, TODAY_TOTAL);
            assert_eq!(view.usage.week.total_seconds, WEEK_TOTAL);
            assert_eq!(view.usage.today.apps.len(), 5);
            assert_eq!(view.usage.week.apps.len(), 6);
            assert_eq!(view.usage.today.windows.len(), 6);
            assert_eq!(view.usage.week.windows.len(), 7);
            assert_eq!(sorted_apps(&view.usage.today)[0].app_name, LONG_APP);
            assert_eq!(sorted_apps(&view.usage.week)[0].app_name, "Archive Sync");
        });

        // Today: five app rows and six window rows; the first bar is 60% of
        // the track (6000 of 10000 seconds).
        manager.bounds("usage-app-row-4");
        assert!(!has_selector(&mut manager, "usage-app-row-5"));
        manager.bounds("usage-window-row-5");
        assert!(!has_selector(&mut manager, "usage-window-row-6"));
        let today_track = manager.bounds("usage-app-track-0");
        let today_fill = manager.bounds("usage-app-fill-0");
        let expected_today =
            f32::from(today_track.size.width) * usage_bar_fraction(6_000, TODAY_TOTAL);
        assert!(
            (f32::from(today_fill.size.width) - expected_today).abs() <= 1.5,
            "today fill {today_fill:?} track {today_track:?}"
        );
        let range_before = manager.bounds("usage-range");

        manager.click("usage-range-week");
        manager.view.read_with(&manager.cx, |view, _| {
            assert_eq!(view.usage.range, UsageRange::Week);
            assert_eq!(view.page, Page::Usage);
            assert_eq!(
                view.usage.today.total_seconds, TODAY_TOTAL,
                "switching ranges must not rewrite the cached overview"
            );
        });
        assert_eq!(manager.page(), Page::Usage);
        assert_eq!(manager.bounds("usage-range"), range_before);
        // Week: six app rows and seven window rows. Archive Sync (7200 s) is
        // now the largest app, so the first bar is 7200 / 19000 of the track.
        manager.bounds("usage-app-row-5");
        assert!(!has_selector(&mut manager, "usage-app-row-6"));
        manager.bounds("usage-window-row-6");
        assert!(!has_selector(&mut manager, "usage-window-row-7"));
        let week_track = manager.bounds("usage-app-track-0");
        let week_fill = manager.bounds("usage-app-fill-0");
        assert!((week_track.size.width - today_track.size.width).abs() <= px(0.5));
        let expected_week =
            f32::from(week_track.size.width) * usage_bar_fraction(7_200, WEEK_TOTAL);
        assert!(
            (f32::from(week_fill.size.width) - expected_week).abs() <= 1.5,
            "week fill {week_fill:?} track {week_track:?}"
        );
        assert!(
            f32::from(week_fill.size.width) < f32::from(today_fill.size.width) - 20.,
            "the week's top app is a smaller share of its larger total"
        );

        manager.click("usage-range-today");
        manager.view.read_with(&manager.cx, |view, _| {
            assert_eq!(view.usage.range, UsageRange::Today);
            assert_eq!(view.page, Page::Usage);
            assert_eq!(view.usage.today.total_seconds, TODAY_TOTAL);
            assert_eq!(view.usage.week.total_seconds, WEEK_TOTAL);
        });
        // The week frame has already registered a row-5 debug selector, and
        // TestPlatform keeps debug bounds keyed by selector; the restored bar
        // geometry and cached row count are what show today's five rows again.
        let restored = manager.bounds("usage-app-fill-0");
        assert!((restored.size.width - today_fill.size.width).abs() <= px(0.5));
    }
}

#[gpui::test]
fn usage_ranking_summary_and_long_titles_fit_both_content_widths(cx: &mut TestAppContext) {
    let today = Local::now().date_naive();
    let now = fixed_now(today);
    let seconds_by_row = [6_000, 3_000, 900, 99, 1];
    for (width, height, content_width) in [(1040., 780., 768.), (780., 620., 668.)] {
        let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Usage);
        manager.view.update(&mut manager.cx, |view, _| {
            view.store
                .as_mut()
                .unwrap()
                .set_usage_enabled(true)
                .unwrap();
        });
        seed_segments(&mut manager, today, TODAY_SEGMENTS);
        refresh_usage_at(&mut manager, now);
        update_usage(&mut manager, |usage| {
            usage.supported = true;
            usage.window_titles = true;
            usage.error = None;
        });

        let panel = manager.bounds("usage-panel");
        assert!(
            (panel.size.width - px(content_width)).abs() <= px(1.),
            "{width}: panel {panel:?}"
        );
        assert!(panel.left() >= px(0.) && panel.right() <= px(width));
        let header = manager.bounds("usage-header");
        let range = manager.bounds("usage-range");
        let summary = manager.bounds("usage-summary");
        fits_width(header, panel);
        fits_width(range, panel);
        fits_width(summary, panel);
        assert!(summary.top() >= range.bottom());
        assert!(summary.top() >= header.bottom());

        // Three equal flexible summary columns, no wrapping or overlap.
        let column_width = (summary.size.width - px(32.)) / 3.;
        let total_column = manager.bounds("usage-summary-total");
        let top_column = manager.bounds("usage-summary-top");
        let apps_column = manager.bounds("usage-summary-apps");
        let columns = [
            ("usage-summary-total", total_column),
            ("usage-summary-top", top_column),
            ("usage-summary-apps", apps_column),
        ];
        for (selector, column) in columns {
            fits_width(column, summary);
            assert!(
                (column.size.width - column_width).abs() <= px(1.),
                "{selector}: {column:?} expected {column_width:?}"
            );
            assert!(column.size.height > px(0.));
        }
        assert!(total_column.right() <= top_column.left());
        assert!(top_column.right() <= apps_column.left());
        let top_name = manager.bounds("usage-summary-top-name");
        fits_width(top_name, top_column);
        assert!(top_name.size.width > px(10.));
        manager.bounds("usage-summary-window-count");

        // App ranking: 14px names with tooltips, fixed 44px percentages, a
        // 4px track and a chart-blue fill, descending with the seconds.
        let apps_section = manager.bounds("usage-apps");
        let apps_card = manager.bounds("usage-apps-card");
        let apps_heading = manager.bounds("usage-apps-heading");
        fits_width(apps_section, panel);
        fits_width(apps_card, apps_section);
        fits_width(apps_heading, apps_section);
        assert!(apps_section.top() >= summary.bottom());
        assert!(apps_card.top() >= apps_heading.bottom());
        let mut previous_bottom: Option<Pixels> = None;
        let mut previous_fill = f32::MAX;
        for (index, seconds) in seconds_by_row.into_iter().enumerate() {
            let row = named_bounds(&mut manager, format!("usage-app-row-{index}"));
            let name = named_bounds(&mut manager, format!("usage-app-name-{index}"));
            let time = named_bounds(&mut manager, format!("usage-app-time-{index}"));
            let percent = named_bounds(&mut manager, format!("usage-app-percent-{index}"));
            let track = named_bounds(&mut manager, format!("usage-app-track-{index}"));
            let fill = named_bounds(&mut manager, format!("usage-app-fill-{index}"));
            fits_width(row, apps_card);
            assert!(
                (row.size.height - px(60.)).abs() <= px(0.5),
                "app row {index}: {row:?}"
            );
            if let Some(bottom) = previous_bottom {
                assert!((row.top() - bottom - px(10.)).abs() <= px(0.5));
            }
            previous_bottom = Some(row.bottom());
            fits_width(name, row);
            fits_width(time, row);
            fits_width(percent, row);
            assert!(
                name.size.width > px(40.),
                "app name {index} collapsed: {name:?}"
            );
            assert!(name.right() <= time.left() + px(0.5));
            assert!(time.right() <= percent.left() + px(0.5));
            assert!((percent.size.width - px(44.)).abs() <= px(0.5));
            assert!(percent.right() <= row.right() + px(0.5));
            assert!(track.left() >= row.left() - px(0.5));
            assert!(track.right() <= row.right() + px(0.5));
            assert!(fill.left() >= track.left() - px(0.5));
            assert!(fill.right() <= track.right() + px(0.5));
            let expected =
                (f32::from(track.size.width) * usage_bar_fraction(seconds, TODAY_TOTAL)).max(2.);
            assert!(
                (f32::from(fill.size.width) - expected).abs() <= 1.5,
                "app fill {index}: {fill:?} expected {expected} track {track:?}"
            );
            assert!(fill.size.width >= px(2.));
            let fill_width = f32::from(fill.size.width);
            assert!(
                fill_width < previous_fill,
                "bar fills must descend with seconds at row {index}"
            );
            previous_fill = fill_width;
        }
        assert!(!has_selector(&mut manager, "usage-app-row-5"));

        // Window ranking: 54px rows with a title over its 12px app name and no
        // percentage column; long synthetic titles stay inside the row.
        let windows_section = manager.bounds("usage-windows");
        let windows_card = manager.bounds("usage-windows-card");
        let windows_heading = manager.bounds("usage-windows-heading");
        fits_width(windows_section, panel);
        fits_width(windows_card, windows_section);
        fits_width(windows_heading, windows_section);
        assert!(windows_section.top() >= apps_section.bottom());
        assert!(windows_card.top() >= windows_heading.bottom());
        let mut previous_window_bottom: Option<Pixels> = None;
        for index in 0..6usize {
            let row = named_bounds(&mut manager, format!("usage-window-row-{index}"));
            let title = named_bounds(&mut manager, format!("usage-window-title-{index}"));
            let app_name = named_bounds(&mut manager, format!("usage-window-app-{index}"));
            let time = named_bounds(&mut manager, format!("usage-window-time-{index}"));
            fits_width(row, windows_card);
            assert!(
                (row.size.height - px(54.)).abs() <= px(0.5),
                "window row {index}: {row:?}"
            );
            if let Some(bottom) = previous_window_bottom {
                assert!((row.top() - bottom - px(10.)).abs() <= px(0.5));
            }
            previous_window_bottom = Some(row.bottom());
            fits_width(title, row);
            fits_width(app_name, row);
            fits_width(time, row);
            assert!(
                title.size.width > px(40.),
                "window title {index} collapsed: {title:?}"
            );
            assert!(title.right() <= time.left() + px(0.5));
            assert!(app_name.right() <= time.left() + px(0.5));
            assert!(time.right() <= row.right() + px(0.5));
            assert!(
                title.bottom() <= app_name.top() + px(0.5),
                "window title sits above its app name"
            );
        }
        assert!(!has_selector(&mut manager, "usage-window-row-6"));
        assert!(!has_selector(&mut manager, "usage-windows-empty"));

        // The quiet destructive clear action is right-aligned below the
        // rankings and is reachable through the outer page scroll.
        let footer = manager.bounds("usage-footer");
        fits_width(footer, panel);
        assert!(footer.top() >= windows_section.bottom());
        let clear = manager.bounds("usage-clear");
        fits_width(clear, panel);
        assert!((clear.right() - footer.right()).abs() <= px(1.));
        let before_scroll = clear.top();
        reveal(&mut manager, "usage-clear");
        let revealed = manager.bounds("usage-clear");
        let viewport = manager.bounds("manager-viewport");
        assert!(revealed.top() >= viewport.top() - px(1.));
        assert!(revealed.bottom() <= viewport.bottom() + px(1.));
        assert!(
            revealed.top() <= before_scroll,
            "revealing the footer should scroll the page down"
        );
    }
}

#[gpui::test]
fn usage_permission_notice_gates_window_ranking(cx: &mut TestAppContext) {
    for (width, height) in [(1040., 780.), (780., 620.)] {
        // 1) Denied from the first usage frame: the neutral notice sits between
        // the header and the range picker; apps still rank, while no window
        // section or window count is rendered at all.
        let mut denied = open_usage_with(cx, width, height, |usage| {
            usage.supported = true;
            usage.window_titles = false;
            usage.enabled = true;
            usage.today = today_overview();
            usage.week = today_overview();
            usage.range = UsageRange::Today;
            usage.error = None;
        });
        let panel = denied.bounds("usage-panel");
        let header = denied.bounds("usage-header");
        let permission = denied.bounds("usage-permission");
        let range = denied.bounds("usage-range");
        fits_width(permission, panel);
        assert!(
            permission.size.height >= px(38.) && permission.size.height <= px(42.),
            "permission strip {permission:?}"
        );
        assert!(permission.top() >= header.bottom() - px(0.5));
        assert!(permission.bottom() <= range.top() + px(0.5));
        let settings = denied.bounds("usage-permission-settings");
        assert!(
            settings.size.height >= px(29.) && settings.size.height <= px(31.),
            "settings action {settings:?}"
        );
        assert!(settings.left() >= permission.left());
        assert!(settings.right() <= permission.right() + px(0.5));
        denied.bounds("usage-apps");
        denied.bounds("usage-summary");
        for selector in [
            "usage-windows",
            "usage-windows-card",
            "usage-windows-empty",
            "usage-window-row-0",
            "usage-summary-window-count",
        ] {
            assert!(
                !has_selector(&mut denied, selector),
                "{selector} must stay hidden without title access"
            );
        }

        // 2) Granted from the first usage frame: no notice is laid out (the
        // range picker sits one 14px gap below the header) and the ranking card
        // plus the window count column appear.
        let mut granted = open_usage_with(cx, width, height, |usage| {
            usage.supported = true;
            usage.window_titles = true;
            usage.enabled = true;
            usage.today = today_overview();
            usage.week = today_overview();
            usage.range = UsageRange::Today;
            usage.error = None;
        });
        let panel = granted.bounds("usage-panel");
        let header = granted.bounds("usage-header");
        let range = granted.bounds("usage-range");
        assert!(!has_selector(&mut granted, "usage-permission"));
        assert!(
            (range.top() - header.bottom() - px(14.)).abs() <= px(1.),
            "no notice should sit between the header and range: header {header:?}, range {range:?}"
        );
        let windows = granted.bounds("usage-windows");
        let card = granted.bounds("usage-windows-card");
        let heading = granted.bounds("usage-windows-heading");
        fits_width(windows, panel);
        fits_width(card, windows);
        assert!(card.top() >= heading.bottom());
        granted.bounds("usage-window-row-0");
        assert!(!has_selector(&mut granted, "usage-windows-empty"));
        granted.bounds("usage-summary-window-count");

        // 3) Granted but no windows recorded yet: one quiet 13px hint line
        // replaces the card, and the window count still reads zero.
        let mut empty_windows = open_usage_with(cx, width, height, |usage| {
            usage.supported = true;
            usage.window_titles = true;
            usage.enabled = true;
            let mut overview = today_overview();
            overview.windows.clear();
            usage.today = overview.clone();
            usage.week = overview;
            usage.range = UsageRange::Today;
            usage.error = None;
        });
        let panel = empty_windows.bounds("usage-panel");
        let heading = empty_windows.bounds("usage-windows-heading");
        let hint = empty_windows.bounds("usage-windows-empty");
        fits_width(hint, panel);
        assert!(hint.top() >= heading.bottom());
        assert!(hint.size.height >= px(20.));
        assert!(!has_selector(&mut empty_windows, "usage-windows-card"));
        assert!(!has_selector(&mut empty_windows, "usage-window-row-0"));
        assert!(!has_selector(&mut empty_windows, "usage-permission"));
        empty_windows.bounds("usage-summary-window-count");
    }
}

#[gpui::test]
fn usage_clear_requires_confirmation_and_preserves_enabled(cx: &mut TestAppContext) {
    let today = Local::now().date_naive();
    let now = fixed_now(today);
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Focus);
    manager.view.update(&mut manager.cx, |view, _| {
        view.store
            .as_mut()
            .unwrap()
            .set_usage_enabled(true)
            .unwrap();
    });
    seed_segments(&mut manager, today, TODAY_SEGMENTS);
    update_usage(&mut manager, |usage| {
        usage.supported = true;
        usage.window_titles = true;
        usage.range = UsageRange::Today;
    });
    manager.view.update(&mut manager.cx, |view, cx| {
        let store = view.store.as_ref().unwrap();
        view.usage.refresh(store, now).unwrap();
        // An existing inline error must survive a cancelled prompt and be
        // cleared by a successful clear.
        view.usage.error = Some("读取使用记录失败。".to_owned());
        cx.notify();
    });
    settle(&mut manager);
    show_usage_page(&mut manager);

    let panel = manager.bounds("usage-panel");
    let header = manager.bounds("usage-header");
    let error = manager.bounds("usage-error");
    let range = manager.bounds("usage-range");
    fits_width(error, panel);
    assert!(error.size.height >= px(30.));
    assert!((error.top() - header.bottom() - px(14.)).abs() <= px(1.));
    assert!((range.top() - error.bottom() - px(14.)).abs() <= px(1.));
    let segments_before = manager.view.read_with(&manager.cx, |view, _| {
        view.store.as_ref().unwrap().usage_segments().unwrap().len()
    });
    assert_eq!(segments_before, TODAY_SEGMENTS.len());
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.usage.today.total_seconds, TODAY_TOTAL);
        assert_eq!(view.usage.week.total_seconds, TODAY_TOTAL);
        assert!(view.usage.enabled);
    });

    reveal(&mut manager, "usage-clear");
    manager.click("usage-clear");
    assert!(manager.cx.has_pending_prompt());
    manager.cx.simulate_prompt_answer("取消");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.usage.today.total_seconds, TODAY_TOTAL);
        assert_eq!(view.usage.week.total_seconds, TODAY_TOTAL);
        assert!(view.usage.enabled);
        assert_eq!(view.usage.error.as_deref(), Some("读取使用记录失败。"));
        assert_eq!(
            view.store.as_ref().unwrap().usage_segments().unwrap().len(),
            segments_before
        );
        assert_eq!(view.page, Page::Usage);
    });
    manager.bounds("usage-apps");
    assert!(has_selector(&mut manager, "usage-error"));

    reveal(&mut manager, "usage-clear");
    manager.click("usage-clear");
    assert!(manager.cx.has_pending_prompt());
    manager.cx.simulate_prompt_answer("清除");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.usage.today.total_seconds, 0);
        assert!(view.usage.today.apps.is_empty());
        assert!(view.usage.today.windows.is_empty());
        assert_eq!(view.usage.week.total_seconds, 0);
        assert!(view.usage.week.apps.is_empty());
        assert!(view.usage.week.windows.is_empty());
        assert!(view.usage.today_data.activities.is_empty());
        assert!(view.usage.week_data.activities.is_empty());
        assert!(view.usage.current_activity().is_none());
        // The switch and idle threshold survive; the error and toast settle.
        assert!(view.usage.enabled);
        assert_eq!(view.usage.idle_seconds, 300);
        assert!(view.usage.error.is_none());
        assert_eq!(view.usage.range, UsageRange::Today);
        assert_eq!(
            view.toast.as_ref().map(|(message, _)| message.as_str()),
            Some("使用记录已清除。")
        );
        let settings = view.store.as_ref().unwrap().usage_settings().unwrap();
        assert!(settings.enabled);
        assert_eq!(settings.idle_seconds, 300);
        assert!(
            view.store
                .as_ref()
                .unwrap()
                .usage_segments()
                .unwrap()
                .is_empty()
        );
        assert_eq!(view.page, Page::Usage);
    });
    assert!(!manager.cx.has_pending_prompt());

    // The empty panel is now the only body under the range picker, and the
    // error row is gone: the range picker returns to the 14px header gap.
    manager.bounds("usage-empty-title");
    manager.bounds("usage-empty-description");
    let empty = manager.bounds("usage-empty");
    let range = manager.bounds("usage-range");
    let header = manager.bounds("usage-header");
    fits_width(empty, panel);
    assert!(empty.size.height >= px(220.));
    assert!(
        (empty.top() - range.bottom() - px(14.)).abs() <= px(1.),
        "empty {empty:?} range {range:?}"
    );
    assert!(
        (range.top() - header.bottom() - px(14.)).abs() <= px(1.),
        "header {header:?} range {range:?}"
    );
    manager.bounds("usage-toggle");
}

#[gpui::test]
fn usage_errors_are_inline_and_retry_reloads(cx: &mut TestAppContext) {
    let mut manager = open_usage_with(cx, 1040., 780., |usage| {
        usage.supported = true;
        usage.window_titles = true;
        usage.enabled = false;
        usage.error = None;
    });
    let panel = manager.bounds("usage-panel");
    let header = manager.bounds("usage-header");
    assert!(!has_selector(&mut manager, "usage-error"));
    assert!(!has_selector(&mut manager, "usage-retry"));
    assert!(
        (manager.bounds("usage-range").top() - header.bottom() - px(14.)).abs() <= px(1.),
        "the first usage frame has no error row between header and range"
    );

    // A toggle with no open store fails inline and leaves the switch untouched.
    let store = manager
        .view
        .update(&mut manager.cx, |view, _| view.store.take());
    manager.click("usage-toggle");
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.usage.enabled);
        assert!(view.usage.error.is_some());
        assert!(view.store.is_none());
    });
    let error = manager.bounds("usage-error");
    let retry = manager.bounds("usage-retry");
    fits_width(error, panel);
    assert!(error.size.height >= px(30.));
    fits_width(retry, error);
    assert!(retry.size.height >= px(30.) && retry.size.height <= px(36.));
    assert!((error.top() - header.bottom() - px(14.)).abs() <= px(1.));
    assert!(
        (manager.bounds("usage-range").top() - error.bottom() - px(14.)).abs() <= px(1.),
        "the error row sits between the header and range"
    );
    // The retry button sits inside the error row and the empty state remains.
    manager.bounds("usage-empty");

    // Restore the store; the failed toggle was never persisted.
    manager
        .view
        .update(&mut manager.cx, |view, _| view.store = store);
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.usage.enabled);
        assert!(
            !view
                .store
                .as_ref()
                .unwrap()
                .usage_settings()
                .unwrap()
                .enabled
        );
    });
    assert!(has_selector(&mut manager, "usage-error"));

    // Retry reloads; the inline error disappears from the layout and the range
    // picker closes the gap under the header again.
    manager.click("usage-retry");
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.usage.enabled);
        assert!(view.usage.error.is_none());
    });
    let range = manager.bounds("usage-range");
    let header = manager.bounds("usage-header");
    assert!(
        (range.top() - header.bottom() - px(14.)).abs() <= px(1.),
        "error row should be gone: header {header:?} range {range:?}"
    );
    manager.bounds("usage-empty");
}

#[gpui::test]
fn usage_unsupported_platform_explains_and_hides_controls(cx: &mut TestAppContext) {
    let mut manager = open_usage_with(cx, 780., 620., |usage| {
        usage.supported = false;
        usage.window_titles = false;
        usage.enabled = true;
        usage.today = today_overview();
        usage.week = today_overview();
        usage.error = None;
    });
    let panel = manager.bounds("usage-panel");
    let header = manager.bounds("usage-header");
    fits_width(header, panel);
    let unsupported = manager.bounds("usage-unsupported");
    fits_width(unsupported, panel);
    assert!(unsupported.size.height >= px(220.));
    assert!(unsupported.top() >= header.bottom());
    for selector in [
        "usage-toggle",
        "usage-range-today",
        "usage-range-week",
        "usage-permission",
        "usage-empty",
        "usage-summary",
        "usage-apps",
        "usage-windows",
        "usage-clear",
    ] {
        assert!(
            !has_selector(&mut manager, selector),
            "{selector} should be hidden when sampling is unsupported"
        );
    }

    // Even stale history cannot expose controls the platform cannot honor.
    update_usage(&mut manager, |usage| {
        usage.today = today_overview();
        usage.week = today_overview();
        usage.enabled = true;
    });
    manager.bounds("usage-unsupported");
    for selector in ["usage-toggle", "usage-clear", "usage-apps", "usage-summary"] {
        assert!(!has_selector(&mut manager, selector));
    }
}

#[test]
fn usage_percent_bars_empty_copy_and_window_titles_are_consistent() {
    assert_eq!(usage_percent_label(6_000, 10_000), "60%");
    assert_eq!(usage_percent_label(3_000, 10_000), "30%");
    assert_eq!(usage_percent_label(900, 10_000), "9%");
    assert_eq!(usage_percent_label(100, 10_000), "1%");
    assert_eq!(usage_percent_label(99, 10_000), "<1%");
    assert_eq!(usage_percent_label(1, 10_000), "<1%");
    assert_eq!(usage_percent_label(0, 10_000), "0%");
    assert_eq!(usage_percent_label(0, 0), "0%");
    assert_eq!(usage_percent_label(500, 0), "0%");
    assert_eq!(usage_percent_label(10_000, 10_000), "100%");
    assert_eq!(usage_percent_label(2, 3), "67%");
    assert_eq!(usage_percent_label(1, 3), "33%");
    // An inconsistent total can never claim more than the whole range.
    assert_eq!(usage_percent_label(12_000, 10_000), "100%");

    assert!((usage_bar_fraction(6_000, 10_000) - 0.6).abs() < 1e-6);
    assert!((usage_bar_fraction(99, 10_000) - 0.0099).abs() < 1e-6);
    assert!((usage_bar_fraction(1, 10_000) - 0.0001).abs() < 1e-7);
    assert_eq!(usage_bar_fraction(0, 10_000), 0.);
    assert_eq!(usage_bar_fraction(1_000, 0), 0.);
    assert_eq!(usage_bar_fraction(12_000, 10_000), 1.);
    assert_eq!(usage_bar_fraction(-5, 10_000), 0.);

    assert_eq!(
        usage_empty_copy(false, false),
        ("还没有使用记录", "开启追踪后只在本机记录应用与窗口时长。")
    );
    assert_eq!(
        usage_empty_copy(false, true),
        ("这段时间还没有记录", "切换到其他时间范围看看。")
    );
    assert_eq!(
        usage_empty_copy(true, false),
        ("还没记录到使用时长", "切换到其他应用后，这里会出现统计。")
    );
    assert_eq!(
        usage_empty_copy(true, true),
        ("还没记录到使用时长", "切换到其他应用后，这里会出现统计。")
    );

    assert_eq!(usage_window_title(""), "（未命名窗口）");
    assert_eq!(usage_window_title("   "), "（未命名窗口）");
    assert_eq!(
        usage_window_title("Quarterly planning notes"),
        "Quarterly planning notes"
    );
    assert_eq!(usage_window_title("  季度计划  "), "季度计划");

    assert!(!usage_overview_has_data(&UsageOverview::default()));
    assert!(usage_overview_has_data(&UsageOverview {
        total_seconds: 5,
        ..UsageOverview::default()
    }));
    assert!(usage_overview_has_data(&UsageOverview {
        apps: vec![UsageAppTotal {
            app_id: "a".to_owned(),
            app_name: "Alpha".to_owned(),
            seconds: 1,
        }],
        ..UsageOverview::default()
    }));
    assert!(!usage_overview_has_data(&UsageOverview {
        total_seconds: 0,
        apps: vec![UsageAppTotal {
            app_id: "zero".to_owned(),
            app_name: "Zero".to_owned(),
            seconds: 0,
        }],
        windows: vec![UsageWindowTotal {
            app_id: "zero".to_owned(),
            app_name: "Zero".to_owned(),
            window_title: String::new(),
            seconds: 0,
        }],
    }));
}

#[test]
fn usage_rows_sort_by_seconds_with_stable_tie_breaks() {
    let overview = UsageOverview {
        total_seconds: 170,
        apps: vec![
            UsageAppTotal {
                app_id: "z".to_owned(),
                app_name: "Zeta".to_owned(),
                seconds: 10,
            },
            UsageAppTotal {
                app_id: "b".to_owned(),
                app_name: "Beta".to_owned(),
                seconds: 50,
            },
            UsageAppTotal {
                app_id: "a".to_owned(),
                app_name: "Alpha".to_owned(),
                seconds: 10,
            },
            UsageAppTotal {
                app_id: "zero".to_owned(),
                app_name: "Zero".to_owned(),
                seconds: 0,
            },
        ],
        windows: vec![
            UsageWindowTotal {
                app_id: "b".to_owned(),
                app_name: "Beta".to_owned(),
                window_title: "Second".to_owned(),
                seconds: 30,
            },
            UsageWindowTotal {
                app_id: "a".to_owned(),
                app_name: "Alpha".to_owned(),
                window_title: "Zed".to_owned(),
                seconds: 30,
            },
            UsageWindowTotal {
                app_id: "a".to_owned(),
                app_name: "Alpha".to_owned(),
                window_title: "Able".to_owned(),
                seconds: 30,
            },
            UsageWindowTotal {
                app_id: "z".to_owned(),
                app_name: "Zeta".to_owned(),
                window_title: "Big".to_owned(),
                seconds: 80,
            },
            UsageWindowTotal {
                app_id: "zero".to_owned(),
                app_name: "Zero".to_owned(),
                window_title: "None".to_owned(),
                seconds: 0,
            },
        ],
    };
    let apps: Vec<_> = sorted_apps(&overview)
        .into_iter()
        .map(|app| app.app_name.as_str())
        .collect();
    assert_eq!(apps, ["Beta", "Alpha", "Zeta"]);
    let windows: Vec<_> = sorted_windows(&overview)
        .into_iter()
        .map(|window| window.window_title.as_str())
        .collect();
    assert_eq!(
        windows,
        ["Big", "Able", "Zed", "Second"],
        "seconds descending, then app name, app id and title ascending"
    );
}

#[test]
fn usage_refresh_clips_to_local_day_and_week_bounds() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = force_core::Store::open(directory.path().join("force.sqlite3")).unwrap();
    let today = Local::now().date_naive();
    let (today_start, _) = day_bounds(today);
    let week_start_date = today.checked_sub_days(Days::new(6)).unwrap();
    let (week_start, _) = day_bounds(week_start_date);
    let now = fixed_now(today);

    // Crosses local midnight: only the part after midnight belongs to today.
    let crossing = store
        .start_usage_segment(
            "dev.synthetic.cross",
            "Cross Midnight",
            "Night shift",
            today_start - 1_000,
        )
        .unwrap();
    store
        .finish_usage_segment(crossing, today_start + 500)
        .unwrap();
    // Ends just after the week start: only 200 seconds fall inside the week.
    let edge = store
        .start_usage_segment(
            "dev.synthetic.edge",
            "Week Edge",
            "Edge window",
            week_start - 100,
        )
        .unwrap();
    store.finish_usage_segment(edge, week_start + 200).unwrap();
    store.set_usage_enabled(true).unwrap();

    let mut state = UsageState::new();
    assert_eq!(state.range, UsageRange::Today);
    assert!(!state.enabled);
    assert!(state.error.is_none());
    state.error = Some("stale".to_owned());
    state.refresh(&store, now).unwrap();
    assert!(state.enabled);
    assert_eq!(state.idle_seconds, 300);
    assert_eq!(
        state.range,
        UsageRange::Today,
        "refresh must not change the selected range"
    );
    assert!(
        state.error.is_none(),
        "a successful refresh clears the error"
    );
    assert_eq!(state.today.total_seconds, 500);
    assert_eq!(state.today.apps.len(), 1);
    assert_eq!(state.today.apps[0].app_name, "Cross Midnight");
    assert_eq!(state.today.windows.len(), 1);
    assert_eq!(state.week.total_seconds, 1_500 + 200);
    assert_eq!(state.week.apps.len(), 2);
    assert_eq!(state.week.apps[0].app_name, "Cross Midnight");
    assert_eq!(state.week.apps[1].app_name, "Week Edge");

    // A failing refresh keeps the last good overview and does not touch the
    // caller-owned error message.
    let today_before = state.today.clone();
    let week_before = state.week.clone();
    state.error = Some("keep".to_owned());
    assert!(state.refresh(&store, -1).is_err());
    assert_eq!(state.today, today_before);
    assert_eq!(state.week, week_before);
    assert_eq!(state.error.as_deref(), Some("keep"));
    assert!(state.enabled);
}

#[gpui::test]
fn usage_current_insights_recent_and_hourly_sections_fit_both_widths(cx: &mut TestAppContext) {
    let today = Local::now().date_naive();
    let now = fixed_now(today);
    let day = day_bounds(today).0;
    let local_hour = |timestamp: i64| Local.timestamp_opt(timestamp, 0).single().unwrap().hour();
    let morning_hour = local_hour(day + 9 * 3_600);
    let morning_next_hour = local_hour(day + 10 * 3_600);
    let afternoon_hour = local_hour(day + 14 * 3_600);
    let segments = [
        (
            ATLAS_APP_ID,
            LONG_APP,
            LONG_WINDOW,
            day + 9 * 3_600,
            day + 10 * 3_600 + 1_800,
        ),
        (
            LUMEN_APP_ID,
            "Lumen Reader",
            "Reference article",
            day + 14 * 3_600,
            day + 15 * 3_600,
        ),
        (PULSE_APP_ID, "Pulse Mail", "", now - 600, now - 300),
        (
            ARCHIVE_APP_ID,
            "Archive Sync",
            "Weekly archive",
            now - 300,
            now - 2,
        ),
    ];
    for (width, height, content_width) in [(1040., 780., 768.), (780., 620., 668.)] {
        let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Usage);
        manager.view.update(&mut manager.cx, |view, _| {
            view.store
                .as_mut()
                .unwrap()
                .set_usage_enabled(true)
                .unwrap();
        });
        seed_exact_segments(&mut manager, &segments);
        refresh_usage_at(&mut manager, now);
        update_usage(&mut manager, |usage| {
            usage.supported = true;
            usage.window_titles = true;
            usage.error = None;
        });

        let panel = manager.bounds("usage-panel");
        assert!(
            (panel.size.width - px(content_width)).abs() <= px(1.),
            "{width}: panel {panel:?}"
        );
        manager.view.read_with(&manager.cx, |view, _| {
            let data = &view.usage.today_data;
            assert_eq!(data.activities.len(), 4);
            assert_eq!(data.insights.sessions, 4);
            assert_eq!(data.insights.average_seconds, 2_399);
            assert_eq!(data.insights.longest_seconds, 5_400);
            assert_eq!(
                data.insights.peak_hour,
                Some(morning_hour),
                "hours 9 and 14 tie at one hour; the earliest hour wins"
            );
            assert_eq!(data.hourly[morning_hour as usize], 3_600);
            assert_eq!(data.hourly[morning_next_hour as usize], 1_800);
            assert_eq!(data.hourly[afternoon_hour as usize], 3_600);
            assert_eq!(data.hourly[19], 598);
            assert_eq!(data.activities[0].started_at, day + 9 * 3_600);
            assert_eq!(data.activities[0].ended_at, day + 10 * 3_600 + 1_800);
            let meta = data
                .app_meta
                .get(&(ATLAS_APP_ID.to_owned(), LONG_APP.to_owned()))
                .copied();
            assert_eq!(
                meta,
                Some(UsageAppMeta {
                    sessions: 1,
                    average_seconds: 5_400,
                })
            );
            let current = view.usage.current_activity().expect("live segment");
            assert_eq!(current.app_id, ARCHIVE_APP_ID);
            assert_eq!(current.started_at, now - 300);
            assert_eq!(current.ended_at, now - 2);
        });

        // Application icons keep their 24px slot even with the fallback tile.
        let icon = manager.bounds("usage-app-icon-0");
        assert!((icon.size.width - px(24.)).abs() <= px(0.5));
        assert!((icon.size.height - px(24.)).abs() <= px(0.5));
        let fallback = manager.bounds("usage-app-icon-fallback-0");
        fits_width(fallback, icon);
        manager.bounds("usage-app-meta-0");

        let summary = manager.bounds("usage-summary");
        let insights = manager.bounds("usage-insights");
        fits_width(insights, panel);
        assert!(insights.top() >= summary.bottom());

        let current = manager.bounds("usage-current");
        fits_width(current, panel);
        assert!(current.top() >= insights.bottom());
        let current_icon = manager.bounds("usage-current-icon");
        assert!((current_icon.size.width - px(28.)).abs() <= px(0.5));
        let current_app = manager.bounds("usage-current-app");
        let current_title = manager.bounds("usage-current-title");
        let current_elapsed = manager.bounds("usage-current-elapsed");
        fits_width(current_app, current);
        fits_width(current_title, current);
        fits_width(current_elapsed, current);

        let recent = manager.bounds("usage-recent");
        fits_width(recent, panel);
        for index in 0..4usize {
            let _ = named_bounds(&mut manager, format!("usage-recent-row-{index}"));
            let _ = named_bounds(&mut manager, format!("usage-recent-time-{index}"));
            let title = named_bounds(&mut manager, format!("usage-recent-title-{index}"));
            let duration = named_bounds(&mut manager, format!("usage-recent-duration-{index}"));
            fits_width(title, recent);
            fits_width(duration, recent);
        }
        assert!(!has_selector(&mut manager, "usage-recent-row-4"));

        let hourly = manager.bounds("usage-hourly");
        fits_width(hourly, panel);
        let bar9 = named_bounds(&mut manager, format!("usage-hour-bar-{morning_hour}"));
        let bar0 = manager.bounds("usage-hour-bar-0");
        assert!(bar9.size.height > bar0.size.height);
        assert!(bar0.size.height >= px(3.));
        for hour in 0..24usize {
            let _ = named_bounds(&mut manager, format!("usage-hour-bar-{hour}"));
        }

        reveal(&mut manager, "usage-clear");
        manager.bounds("usage-clear");
    }
}

#[test]
fn usage_insights_meta_hourly_and_recent_helpers_are_consistent() {
    let insights = UsageInsights {
        sessions: 4,
        average_seconds: 120,
        longest_seconds: 3_600,
        peak_hour: Some(23),
    };
    assert_eq!(
        usage_insights_text(&insights).as_deref(),
        Some("共 4 段 · 平均 2分 · 最长 1时 · 高峰 23:00–24:00")
    );
    assert_eq!(usage_insights_text(&UsageInsights::default()), None);
    assert_eq!(
        usage_app_meta_text(UsageAppMeta {
            sessions: 3,
            average_seconds: 125,
        })
        .as_deref(),
        Some("3 次 · 平均 2分")
    );
    assert_eq!(usage_app_meta_text(UsageAppMeta::default()), None);
    assert_eq!(usage_hourly_fraction(50, 100), 0.5);
    assert_eq!(usage_hourly_fraction(0, 100), 0.);
    assert_eq!(usage_hourly_fraction(100, 0), 0.);
    assert_eq!(usage_hourly_fraction(200, 100), 1.);

    let start = Local
        .with_ymd_and_hms(2026, 12, 16, 14, 2, 0)
        .single()
        .unwrap()
        .timestamp();
    let end = Local
        .with_ymd_and_hms(2026, 12, 16, 14, 15, 0)
        .single()
        .unwrap()
        .timestamp();
    let activity = UsageActivity {
        app_id: "dev.synthetic.atlas".to_owned(),
        app_name: "Atlas Notes".to_owned(),
        window_title: "Quarterly planning".to_owned(),
        started_at: start,
        ended_at: end,
        seconds: end - start,
    };
    assert_eq!(
        usage_activity_time(&activity, UsageRange::Today),
        "14:02–14:15"
    );
    assert_eq!(
        usage_activity_time(&activity, UsageRange::Week),
        "12-16 14:02"
    );

    // Ten activities: "最近在看" keeps the latest eight, newest first.
    let activities = (0..10i64)
        .map(|index| UsageActivity {
            app_id: format!("dev.synthetic.app{index}"),
            app_name: format!("App {index}"),
            window_title: String::new(),
            started_at: 1_000 + index * 10,
            ended_at: 1_008 + index * 10,
            seconds: 8,
        })
        .collect::<Vec<_>>();
    let mut state = UsageState::new();
    state.enabled = true;
    state.now = 1_090;
    state.today_data = UsageRangeData {
        activities: activities.clone(),
        ..Default::default()
    };
    let recent = usage_recent_activities(&state.today_data);
    assert_eq!(recent.len(), 8);
    assert_eq!(recent[0].app_id, "dev.synthetic.app9");
    assert_eq!(recent[7].app_id, "dev.synthetic.app2");
    assert_eq!(
        state.current_activity().unwrap().app_id,
        "dev.synthetic.app9"
    );
    state.enabled = false;
    assert!(state.current_activity().is_none());
    state.enabled = true;
    state.now = 1_101;
    assert!(
        state.current_activity().is_none(),
        "a segment ending more than two seconds ago is no longer live"
    );

    // The earliest of evenly tied hours stays the peak hour.
    let local_date = Local::now().date_naive();
    let (start, _) = day_bounds(local_date);
    let directory = tempfile::tempdir().unwrap();
    let mut store = force_core::Store::open(directory.path().join("force.sqlite3")).unwrap();
    let id = store
        .start_usage_segment("dev.synthetic.app", "App", "", start + 9 * 3_600)
        .unwrap();
    store
        .finish_usage_segment(id, start + 9 * 3_600 + 3_600)
        .unwrap();
    let id = store
        .start_usage_segment("dev.synthetic.app", "App", "", start + 14 * 3_600)
        .unwrap();
    store
        .finish_usage_segment(id, start + 14 * 3_600 + 3_600)
        .unwrap();
    let mut state = UsageState::new();
    state.refresh(&store, start + 20 * 3_600).unwrap();
    let first_hour = Local
        .timestamp_opt(start + 9 * 3_600, 0)
        .single()
        .unwrap()
        .hour();
    let second_hour = Local
        .timestamp_opt(start + 14 * 3_600, 0)
        .single()
        .unwrap()
        .hour();
    assert_eq!(
        state.today_data.insights.peak_hour,
        Some(first_hour.min(second_hour))
    );
    assert_eq!(state.today_data.hourly[first_hour as usize], 3_600);
    assert_eq!(state.today_data.hourly[second_hour as usize], 3_600);
}

#[gpui::test]
fn usage_old_history_is_clearable_even_when_both_ranges_are_empty(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new(cx, 780., 620.);
    update_usage(&mut manager, |usage| {
        usage.supported = true;
        usage.window_titles = true;
    });
    seed_exact_segments(
        &mut manager,
        &[(ATLAS_APP_ID, LONG_APP, LONG_WINDOW, 100, 130)],
    );
    manager.click("usage-tab");
    manager.bounds("usage-empty");
    reveal(&mut manager, "usage-clear");
    let before = manager.bounds("usage-panel").size.height;
    manager.click("usage-clear");
    manager.cx.simulate_prompt_answer("取消");
    settle(&mut manager);
    manager.click("usage-clear");
    manager.cx.simulate_prompt_answer("清除");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(
            view.store
                .as_ref()
                .unwrap()
                .usage_segments()
                .unwrap()
                .is_empty()
        );
        assert!(!view.usage.enabled);
    });
    assert!(manager.bounds("usage-panel").size.height < before);
}

#[gpui::test]
fn usage_refresh_loads_settings_but_defers_history_until_visible(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new(cx, 1040., 780.);
    let now = Local::now().timestamp();
    seed_exact_segments(
        &mut manager,
        &[(ATLAS_APP_ID, LONG_APP, LONG_WINDOW, now - 60, now)],
    );
    manager.view.update(&mut manager.cx, |view, cx| {
        let store = view.store.as_mut().unwrap();
        store.set_usage_enabled(true).unwrap();
        store.set_usage_idle_seconds(120).unwrap();
        view.refresh(cx);
        assert!(view.usage.enabled);
        assert_eq!(view.usage.idle_seconds, 120);
        assert_eq!(view.usage.week.total_seconds, 0);
    });
    manager.click("usage-tab");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert_eq!(view.usage.week.total_seconds, 60);
        view.hide_manager(window, cx);
        view.store.as_mut().unwrap().clear_usage_history().unwrap();
        view.tick(cx);
        assert_eq!(view.usage.week.total_seconds, 60);
        view.show_manager(window, cx);
        assert_eq!(view.usage.week.total_seconds, 0);
    });
}

#[gpui::test]
fn usage_long_rankings_page_independently_and_reset_on_range_change(cx: &mut TestAppContext) {
    for (width, height) in [(1040., 780.), (780., 620.)] {
        let mut manager = open_usage_with(cx, width, height, |usage| {
            usage.supported = true;
            usage.window_titles = true;
            for index in 0..17 {
                let app_id = format!("dev.synthetic.sample{index}");
                let seconds = 100 - index;
                usage.today.apps.push(UsageAppTotal {
                    app_id: app_id.clone(),
                    app_name: LONG_APP.into(),
                    seconds,
                });
                usage.today.windows.push(UsageWindowTotal {
                    app_id,
                    app_name: LONG_APP.into(),
                    window_title: LONG_WINDOW.into(),
                    seconds,
                });
                usage.today.total_seconds += seconds;
            }
            usage.week = usage.today.clone();
        });
        manager.bounds("usage-app-row-7");
        manager.bounds("usage-window-row-7");
        assert!(!has_selector(&mut manager, "usage-app-row-8"));
        assert!(!has_selector(&mut manager, "usage-window-row-8"));
        reveal(&mut manager, "usage-apps-next");
        manager.click("usage-apps-next");
        manager.bounds("usage-app-row-8");
        manager.bounds("usage-window-row-0");
        reveal(&mut manager, "usage-windows-next");
        manager.click("usage-windows-next");
        manager.bounds("usage-window-row-15");
        let full = manager.bounds("usage-windows-card").size.height;
        manager.click("usage-windows-next");
        manager.bounds("usage-window-row-16");
        assert!(manager.bounds("usage-windows-card").size.height < full / 2.);
        manager.click("usage-windows-prev");
        assert_eq!(manager.bounds("usage-windows-card").size.height, full);
        manager.bounds("usage-app-row-8");
        manager.scroll("manager-viewport", 3000.);
        manager.click("usage-range-week");
        manager.view.read_with(&manager.cx, |view, _| {
            assert_eq!(view.usage.range, UsageRange::Week);
            assert_eq!((view.usage.apps_page, view.usage.windows_page), (0, 0));
        });
        manager.bounds("usage-app-row-0");
        manager.bounds("usage-window-row-0");
    }
}
