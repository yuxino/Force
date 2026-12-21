//! 「使用追踪」: a compact local-only overview of foreground app and window time.
//!
//! `UsageState` lives on `ForceView` and is refreshed from the local store.
//! The model synchronizes sampling after a tracking setting change.

use std::{collections::HashMap, sync::Arc};

use chrono::{Datelike, Days, Local, TimeDelta, TimeZone, Timelike};
use force_core::{Store, UsageAppTotal, UsageOverview, UsageSegment, UsageWindowTotal};
use gpui::{prelude::*, *};
use gpui_component::{
    Icon, IconName,
    button::{Button, ButtonVariants},
    tooltip::Tooltip,
};

use crate::{
    label::single_line,
    model::{ForceView, day_bounds},
    view::{
        CHART_BLUE, ControlState as _, DESTRUCTIVE, INK, LINE, MUTED, PAPER, SURFACE, action_icon,
        button, choice_button, compact_time, control_icon, control_label, field_label,
        outlined_button, primary_button, quiet_variant, section_heading, shell_content_width,
        surface_gradient, timer_font,
    },
};

const TOGGLE_WIDTH: f32 = 116.;
const TOGGLE_HEIGHT: f32 = 36.;
const APP_ROW_HEIGHT: f32 = 60.;
const WINDOW_ROW_HEIGHT: f32 = 54.;
const PERCENT_WIDTH: f32 = 44.;
const ROW_GAP: f32 = 10.;
const TRACK_HEIGHT: f32 = 4.;
const HOURLY_BAR_HEIGHT: f32 = 52.;
const RECENT_ROWS: usize = 8;
const RANKING_ROWS: usize = 8;

#[derive(Clone, Copy)]
enum Ranking {
    Apps,
    Windows,
}
/// The track is INK at about 8% alpha; only the fill carries the chart hue.
const TRACK_COLOR: u32 = 0x1d1d1f14;
const SUMMARY_GAP: f32 = 16.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UsageRange {
    Today,
    Week,
}

impl UsageRange {
    fn label(self) -> &'static str {
        match self {
            Self::Today => "今天",
            Self::Week => "近 7 天",
        }
    }

    fn selector(self) -> &'static str {
        match self {
            Self::Today => "usage-range-today",
            Self::Week => "usage-range-week",
        }
    }
}

/// A segment clipped to the selected local-day range. One row is one
/// foreground stretch: it ends when the app or window title changes, when the
/// user becomes idle, or when tracking pauses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UsageActivity {
    pub(crate) app_id: String,
    pub(crate) app_name: String,
    pub(crate) window_title: String,
    pub(crate) started_at: i64,
    pub(crate) ended_at: i64,
    pub(crate) seconds: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct UsageInsights {
    pub(crate) sessions: usize,
    pub(crate) average_seconds: i64,
    pub(crate) longest_seconds: i64,
    pub(crate) peak_hour: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct UsageAppMeta {
    pub(crate) sessions: usize,
    pub(crate) average_seconds: i64,
}

/// Derived detail for the selected range. The overview answers "how much per
/// app"; this structure answers "when, how long each stretch, and what was
/// open" without another database query per render.
#[derive(Default)]
pub(crate) struct UsageRangeData {
    pub(crate) activities: Vec<UsageActivity>,
    pub(crate) insights: UsageInsights,
    pub(crate) hourly: [i64; 24],
    pub(crate) app_meta: HashMap<(String, String), UsageAppMeta>,
}

impl UsageRangeData {
    fn from_segments(raw: &[UsageSegment], start: i64, end: i64) -> Self {
        let mut activities = Vec::new();
        for segment in raw {
            let started_at = segment.started_at.max(start);
            let ended_at = segment.ended_at.min(end);
            if ended_at > started_at {
                activities.push(UsageActivity {
                    app_id: segment.app_id.clone(),
                    app_name: segment.app_name.clone(),
                    window_title: segment.window_title.clone(),
                    started_at,
                    ended_at,
                    seconds: ended_at - started_at,
                });
            }
        }

        let sessions = activities.len();
        let total_seconds: i64 = activities.iter().map(|activity| activity.seconds).sum();
        let longest_seconds = activities
            .iter()
            .map(|activity| activity.seconds)
            .max()
            .unwrap_or(0);
        let average_seconds = if sessions == 0 {
            0
        } else {
            total_seconds / sessions as i64
        };

        let mut hourly = [0i64; 24];
        let slots = local_hour_slots(start, end);
        for activity in &activities {
            let first = slots.partition_point(|&(_, end, _)| end <= activity.started_at);
            for &(slot_start, slot_end, hour) in &slots[first..] {
                if slot_start >= activity.ended_at {
                    break;
                }
                let overlap = activity.ended_at.min(slot_end) - activity.started_at.max(slot_start);
                if overlap > 0 {
                    hourly[hour as usize] += overlap;
                }
            }
        }
        let mut peak_hour = None;
        for (hour, &seconds) in hourly.iter().enumerate() {
            if seconds <= 0 {
                continue;
            }
            let better = peak_hour
                .map(|(_, best): (u32, i64)| seconds > best)
                .unwrap_or(true);
            if better {
                peak_hour = Some((hour as u32, seconds));
            }
        }
        let peak_hour = peak_hour.map(|(hour, _)| hour);

        let mut app_totals: HashMap<(String, String), (usize, i64)> = HashMap::new();
        for activity in &activities {
            let entry = app_totals
                .entry((activity.app_id.clone(), activity.app_name.clone()))
                .or_insert((0, 0));
            entry.0 += 1;
            entry.1 += activity.seconds;
        }
        let app_meta = app_totals
            .into_iter()
            .map(|(key, (sessions, seconds))| {
                (
                    key,
                    UsageAppMeta {
                        sessions,
                        average_seconds: seconds / sessions.max(1) as i64,
                    },
                )
            })
            .collect();

        Self {
            activities,
            insights: UsageInsights {
                sessions,
                average_seconds,
                longest_seconds,
                peak_hour,
            },
            hourly,
            app_meta,
        }
    }
}

/// Split the range into local-clock hour slots. Activities are clipped to
/// `[start, end)` first, so summing overlaps by slot gives local-hour totals
/// even for a stretch that crosses an hour boundary.
fn local_hour_slots(start: i64, end: i64) -> Vec<(i64, i64, u32)> {
    let mut slots = Vec::new();
    let mut cursor = start;
    while cursor < end {
        let Some(local) = Local.timestamp_opt(cursor, 0).single() else {
            break;
        };
        let hour = local.hour();
        let next = local
            .date_naive()
            .and_hms_opt(hour, 0, 0)
            .and_then(|naive| naive.checked_add_signed(TimeDelta::hours(1)))
            .and_then(|naive| Local.from_local_datetime(&naive).earliest())
            .map(|next| next.timestamp())
            .filter(|&next| next > cursor)
            .unwrap_or(cursor + 3_600)
            .min(end);
        slots.push((cursor, next, hour));
        cursor = next;
    }
    slots
}

/// Page state owned by `ForceView`. `enabled` and `idle_seconds` mirror the
/// persisted `usage_settings` row; `window_titles` and `supported` are updated
/// from the sampler platform checks by the model's tick.
pub(crate) struct UsageState {
    pub(crate) enabled: bool,
    pub(crate) idle_seconds: i64,
    pub(crate) today: UsageOverview,
    pub(crate) week: UsageOverview,
    pub(crate) range: UsageRange,
    /// Whether window titles can currently be captured (macOS Screen Recording).
    pub(crate) window_titles: bool,
    /// Whether foreground sampling is supported on this platform.
    pub(crate) supported: bool,
    pub(crate) error: Option<String>,
    pub(crate) now: i64,
    pub(crate) today_data: UsageRangeData,
    pub(crate) week_data: UsageRangeData,
    history_outside_overviews: bool,
    pub(crate) apps_page: usize,
    pub(crate) windows_page: usize,
    icons: HashMap<String, Option<Arc<gpui::Image>>>,
}

fn empty_overview() -> UsageOverview {
    UsageOverview {
        total_seconds: 0,
        apps: Vec::new(),
        windows: Vec::new(),
    }
}

impl UsageState {
    pub(crate) fn new() -> Self {
        Self {
            enabled: false,
            idle_seconds: 300,
            today: empty_overview(),
            week: empty_overview(),
            range: UsageRange::Today,
            window_titles: false,
            // The model overwrites this each tick from the sampler's access
            // check; the compile-time fallback keeps the first frame honest on
            // platforms where sampling is not implemented yet.
            supported: cfg!(any(target_os = "macos", target_os = "windows")),
            error: None,
            now: 0,
            today_data: UsageRangeData::default(),
            week_data: UsageRangeData::default(),
            history_outside_overviews: false,
            apps_page: 0,
            windows_page: 0,
            icons: HashMap::new(),
        }
    }

    pub(crate) fn reset_history(&mut self) {
        self.today = empty_overview();
        self.week = empty_overview();
        self.today_data = UsageRangeData::default();
        self.week_data = UsageRangeData::default();
        self.icons.clear();
        self.history_outside_overviews = false;
        self.apps_page = 0;
        self.windows_page = 0;
        self.error = None;
    }

    pub(crate) fn refresh_settings(&mut self, store: &Store) -> force_core::Result<()> {
        let settings = store.usage_settings()?;
        self.enabled = settings.enabled;
        self.idle_seconds = settings.idle_seconds;
        Ok(())
    }

    /// Reads the persisted switch and recomputes both overviews:
    /// today is `[local midnight, now)` and the week is the same range starting
    /// six local days earlier. Settings are only read, never written here.
    /// On failure the previous overviews and error stay untouched so the page
    /// can keep showing the last good snapshot.
    pub(crate) fn refresh(&mut self, store: &Store, now: i64) -> Result<(), force_core::Error> {
        let settings = store.usage_settings()?;
        let today = Local
            .timestamp_opt(now, 0)
            .single()
            .map(|at| at.date_naive())
            .ok_or(force_core::Error::InvalidData)?;
        let week_start = today
            .checked_sub_days(Days::new(6))
            .ok_or(force_core::Error::InvalidData)?;
        let (today_start, _) = day_bounds(today);
        let (week_start, _) = day_bounds(week_start);
        let today_overview = store.usage_overview(today_start, now)?;
        let week_overview = store.usage_overview(week_start, now)?;
        let history_outside_overviews =
            week_overview.total_seconds == 0 && store.has_usage_history()?;
        let week_raw = store.usage_segments_overlapping(week_start, now)?;
        let today_data = UsageRangeData::from_segments(&week_raw, today_start, now);
        let week_data = UsageRangeData::from_segments(&week_raw, week_start, now);

        for app_id in today_overview
            .apps
            .iter()
            .chain(week_overview.apps.iter())
            .map(|app| app.app_id.as_str())
        {
            if self.icons.contains_key(app_id) {
                continue;
            }
            let image = crate::usage_tracker::app_icon_png(app_id).and_then(|bytes| {
                if bytes.is_empty() {
                    None
                } else {
                    Some(Arc::new(gpui::Image::from_bytes(
                        gpui::ImageFormat::Png,
                        bytes,
                    )))
                }
            });
            self.icons.insert(app_id.to_owned(), image);
        }

        self.enabled = settings.enabled;
        self.idle_seconds = settings.idle_seconds;
        self.history_outside_overviews = history_outside_overviews;
        self.today = today_overview;
        self.week = week_overview;
        self.today_data = today_data;
        self.week_data = week_data;
        let last_app_page = self.selected().apps.len().saturating_sub(1) / RANKING_ROWS;
        let last_window_page = self.selected().windows.len().saturating_sub(1) / RANKING_ROWS;
        self.apps_page = self.apps_page.min(last_app_page);
        self.windows_page = self.windows_page.min(last_window_page);
        self.now = now;
        self.error = None;
        Ok(())
    }

    pub(crate) fn set_range(&mut self, range: UsageRange, cx: &mut Context<ForceView>) {
        if self.range == range {
            return;
        }
        self.range = range;
        self.apps_page = 0;
        self.windows_page = 0;
        cx.notify();
    }

    fn selected(&self) -> &UsageOverview {
        match self.range {
            UsageRange::Today => &self.today,
            UsageRange::Week => &self.week,
        }
    }

    pub(crate) fn selected_data(&self) -> &UsageRangeData {
        match self.range {
            UsageRange::Today => &self.today_data,
            UsageRange::Week => &self.week_data,
        }
    }

    /// The most recent stretch is still receiving samples. The recorder keeps
    /// the open row's `ended_at` at the last confirmed sample, so two seconds of
    /// tolerance covers one missed poll without reviving old idle history.
    pub(crate) fn current_activity(&self) -> Option<&UsageActivity> {
        if !self.enabled {
            return None;
        }
        self.selected_data()
            .activities
            .iter()
            .rev()
            .find(|activity| activity.started_at <= self.now && activity.ended_at >= self.now - 2)
    }

    pub(crate) fn icon_for(&self, app_id: &str) -> Option<&Arc<gpui::Image>> {
        self.icons.get(app_id).and_then(Option::as_ref)
    }

    fn has_records(&self) -> bool {
        self.history_outside_overviews
            || usage_overview_has_data(&self.today)
            || usage_overview_has_data(&self.week)
    }

    fn empty_copy(&self) -> (&'static str, &'static str) {
        if self.history_outside_overviews {
            return ("近 7 天没有使用时长", "本机仍有记录，可在下方清除。");
        }
        usage_empty_copy(self.enabled, self.has_records())
    }
}

/// Labels used by the empty-state panel. The pinned copies cover the two
/// product states; the middle branch only appears when tracking is paused but
/// the other range still has history.
pub(crate) fn usage_empty_copy(enabled: bool, has_records: bool) -> (&'static str, &'static str) {
    if enabled {
        ("还没记录到使用时长", "切换到其他应用后，这里会出现统计。")
    } else if has_records {
        ("这段时间还没有记录", "切换到其他时间范围看看。")
    } else {
        ("还没有使用记录", "开启追踪后只在本机记录应用与窗口时长。")
    }
}

pub(crate) fn usage_overview_has_data(overview: &UsageOverview) -> bool {
    overview.total_seconds > 0
        || overview.apps.iter().any(|app| app.seconds > 0)
        || overview.windows.iter().any(|window| window.seconds > 0)
}

/// App rows always read from the heaviest use down; positive-only filtering
/// matches the store's aggregation and keeps zero-length synthetic rows out of
/// the ranking and the active-app count.
pub(crate) fn sorted_apps(overview: &UsageOverview) -> Vec<&UsageAppTotal> {
    let mut apps: Vec<&UsageAppTotal> =
        overview.apps.iter().filter(|app| app.seconds > 0).collect();
    apps.sort_by(|left, right| {
        right
            .seconds
            .cmp(&left.seconds)
            .then_with(|| left.app_name.cmp(&right.app_name))
            .then_with(|| left.app_id.cmp(&right.app_id))
    });
    apps
}

/// Window rows follow the same ordering as the store: seconds descending, then
/// app name, app id and window title ascending for stable ties.
pub(crate) fn sorted_windows(overview: &UsageOverview) -> Vec<&UsageWindowTotal> {
    let mut windows: Vec<&UsageWindowTotal> = overview
        .windows
        .iter()
        .filter(|window| window.seconds > 0)
        .collect();
    windows.sort_by(|left, right| {
        right
            .seconds
            .cmp(&left.seconds)
            .then_with(|| left.app_name.cmp(&right.app_name))
            .then_with(|| left.app_id.cmp(&right.app_id))
            .then_with(|| left.window_title.cmp(&right.window_title))
    });
    windows
}

/// Rounded share of the selected range total. Positive shares below one
/// percent read `<1%`; zero or missing totals read `0%` rather than a bogus
/// sliver.
pub(crate) fn usage_percent_label(seconds: i64, total: i64) -> String {
    if seconds <= 0 || total <= 0 {
        return "0%".to_owned();
    }
    let percent = (seconds as f64 / total as f64 * 100.).min(100.);
    if percent < 1. {
        "<1%".to_owned()
    } else {
        format!("{}%", percent.round() as i64)
    }
}

/// Fraction of the selected range total used for the bar fill; clamped so a
/// slightly inconsistent overview can never paint outside its track.
pub(crate) fn usage_bar_fraction(seconds: i64, total: i64) -> f32 {
    if seconds <= 0 || total <= 0 {
        0.
    } else {
        (seconds as f32 / total as f32).clamp(0., 1.)
    }
}

pub(crate) fn usage_window_title(title: &str) -> &str {
    let title = title.trim();
    if title.is_empty() {
        "（未命名窗口）"
    } else {
        title
    }
}

/// Height fraction for one local-hour bar; a positive hour never becomes an
/// invisible sliver in the chart.
pub(crate) fn usage_hourly_fraction(seconds: i64, max: i64) -> f32 {
    if seconds <= 0 || max <= 0 {
        0.
    } else {
        (seconds as f32 / max as f32).clamp(0., 1.)
    }
}

/// One-line summary of how the selected range was made up: stretch count,
/// average/longest stretch and the busiest local hour. Returns `None` when
/// there is no stretch-level data (for example a directly assigned overview).
pub(crate) fn usage_insights_text(insights: &UsageInsights) -> Option<String> {
    if insights.sessions == 0 {
        return None;
    }
    let mut text = format!(
        "共 {} 段 · 平均 {} · 最长 {}",
        insights.sessions,
        compact_time(insights.average_seconds),
        compact_time(insights.longest_seconds)
    );
    if let Some(hour) = insights.peak_hour {
        text.push_str(&format!(" · 高峰 {:02}:00–{:02}:00", hour, hour + 1));
    }
    Some(text)
}

/// Secondary line for one app row: how many separate stretches it received
/// and the average stretch length.
pub(crate) fn usage_app_meta_text(meta: UsageAppMeta) -> Option<String> {
    if meta.sessions == 0 {
        return None;
    }
    Some(format!(
        "{} 次 · 平均 {}",
        meta.sessions,
        compact_time(meta.average_seconds)
    ))
}

/// Latest first, capped for the "最近在看" block. The full activity history
/// stays available through [`UsageRangeData::activities`] for other views.
pub(crate) fn usage_recent_activities(data: &UsageRangeData) -> Vec<&UsageActivity> {
    data.activities.iter().rev().take(RECENT_ROWS).collect()
}

fn usage_clock_label(timestamp: i64, include_date: bool) -> String {
    let Some(local) = Local.timestamp_opt(timestamp, 0).single() else {
        return String::new();
    };
    if include_date {
        format!(
            "{:02}-{:02} {:02}:{:02}",
            local.month(),
            local.day(),
            local.hour(),
            local.minute()
        )
    } else {
        format!("{:02}:{:02}", local.hour(), local.minute())
    }
}

pub(crate) fn usage_activity_time(activity: &UsageActivity, range: UsageRange) -> String {
    match range {
        UsageRange::Today => format!(
            "{}–{}",
            usage_clock_label(activity.started_at, false),
            usage_clock_label(activity.ended_at, false)
        ),
        UsageRange::Week => usage_clock_label(activity.started_at, true),
    }
}

/// Application mark used in rankings, the live "now" card and the recent
/// timeline. A decoded native icon wins; otherwise a neutral initial tile
/// keeps the row aligned and readable.
fn usage_app_icon(
    state: &UsageState,
    app_id: &str,
    app_name: &str,
    size: f32,
    container_selector: String,
    fallback_selector: String,
) -> Div {
    let mut icon = div()
        .debug_selector(move || container_selector.clone())
        .flex_shrink_0()
        .size(px(size))
        .rounded(px(if size >= 20. { 6. } else { 4. }))
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .bg(surface_gradient(0xe9edf3, 0xdce2ec, 180.));
    if let Some(image) = state.icon_for(app_id) {
        icon = icon.child(
            img(ImageSource::Image(image.clone()))
                .w(px(size))
                .h(px(size)),
        );
    } else {
        let initial = app_name
            .trim()
            .chars()
            .next()
            .map(|character| character.to_uppercase().collect::<String>())
            .unwrap_or_else(|| "·".to_owned());
        icon = icon.child(
            div()
                .debug_selector(move || fallback_selector.clone())
                .text_size(px((size * 0.44).max(9.)))
                .line_height(px(size))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(INK))
                .child(initial),
        );
    }
    icon
}

impl ForceView {
    /// Apply the new sampling state only after the setting is saved.
    pub(crate) fn toggle_usage_tracking(&mut self, cx: &mut Context<Self>) {
        if !self.usage.supported {
            return;
        }
        let enabled = !self.usage.enabled;
        let result = match self.store.as_mut() {
            Some(store) => store.set_usage_enabled(enabled),
            None => {
                self.usage.error = Some("本地数据尚未打开，请稍后重试。".to_owned());
                cx.notify();
                return;
            }
        };
        match result {
            Ok(()) => {
                self.usage.enabled = enabled;
                self.apply_usage_tracking();
                cx.notify();
            }
            Err(_) => {
                self.usage.error = Some("无法保存追踪设置，请稍后重试。".to_owned());
                cx.notify();
            }
        }
    }

    /// Ask once, then delete every usage segment while preserving the enabled
    /// switch and idle threshold.
    pub(crate) fn clear_usage_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.usage.has_records() {
            return;
        }
        if self.store.is_none() {
            self.usage.error = Some("本地数据尚未打开，请稍后重试。".to_owned());
            cx.notify();
            return;
        }
        let answer = window.prompt(
            PromptLevel::Warning,
            "清除全部使用记录？",
            Some("应用与窗口的使用时长将被永久删除，无法恢复。追踪开关会保留。"),
            &[PromptButton::cancel("取消"), PromptButton::new("清除")],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let choice = answer.await;
            let _ = cx.update(|_window, cx| {
                let _ = this.update(cx, |this, cx| match choice {
                    Ok(1) => match this.clear_usage_data() {
                        Ok(()) => {
                            this.notify("使用记录已清除。", cx);
                        }
                        Err(_) => {
                            this.usage.error = Some("无法清除使用记录，请稍后重试。".to_owned());
                            cx.notify();
                        }
                    },
                    Ok(_) => {}
                    Err(_) => this.notify("无法确认清除，请重试。", cx),
                });
            });
        })
        .detach();
    }

    pub(crate) fn usage_panel(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let content_width = shell_content_width(window);
        let state = &self.usage;
        let mut column = div()
            .debug_selector(|| "usage-panel".into())
            .w_full()
            .max_w(px(content_width))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(self.usage_header(cx));

        if let Some(error) = state
            .error
            .as_deref()
            .map(str::trim)
            .filter(|error| !error.is_empty())
        {
            column = column.child(self.usage_error_row(error, cx));
        }

        if !state.supported {
            column = column.child(usage_empty_panel(
                "usage-unsupported",
                "暂不支持使用追踪",
                "使用追踪目前仅支持 macOS 与 Windows。",
            ));
            return column.into_any_element();
        }

        if !state.window_titles {
            column = column.child(self.usage_permission(cx));
        }
        column = column.child(self.usage_range_row(cx));

        let overview = state.selected();
        if !usage_overview_has_data(overview) {
            let (title, description) = state.empty_copy();
            column = column.child(usage_empty_panel("usage-empty", title, description));
        } else {
            let data = state.selected_data();
            let apps = sorted_apps(overview);
            column = column.child(self.usage_summary(overview, &apps, cx));
            if let Some(text) = usage_insights_text(&data.insights) {
                column = column.child(self.usage_insights(&text));
            }
            if let Some(activity) = state.current_activity() {
                column = column.child(self.usage_current(activity, cx));
            }
            if !apps.is_empty() {
                column = column.child(self.usage_apps_section(overview, &apps, data, cx));
            }
            if state.window_titles {
                column = column.child(self.usage_windows_section(overview, cx));
            }
            if !data.activities.is_empty() {
                column = column.child(self.usage_recent_section(data, cx));
            }
            if data.hourly.iter().any(|&seconds| seconds > 0) {
                column = column.child(self.usage_hourly_section(data, cx));
            }
        }

        if state.has_records() {
            column = column.child(self.usage_clear_row(cx));
        }

        column.into_any_element()
    }

    fn usage_header(&self, cx: &mut Context<Self>) -> Div {
        let supported = self.usage.supported;
        let enabled = self.usage.enabled;
        let (summary, tone) = if !supported {
            ("当前平台暂不支持使用追踪。", MUTED)
        } else if enabled {
            ("正在追踪 · 记录只保存在本机", INK)
        } else if self.usage.has_records() {
            ("追踪已暂停 · 恢复后继续累计", MUTED)
        } else {
            ("追踪已关闭 · 数据只保存在本机", MUTED)
        };
        div()
            .debug_selector(|| "usage-header".into())
            .w_full()
            .h(px(TOGGLE_HEIGHT))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .debug_selector(|| "usage-status-dot".into())
                            .flex_shrink_0()
                            .size(px(6.))
                            .rounded_full()
                            .bg(rgb(if enabled && supported { INK } else { MUTED })),
                    )
                    .child(
                        div()
                            .debug_selector(|| "usage-status".into())
                            .flex_1()
                            .min_w_0()
                            .child(single_line(summary, 13.).text_color(rgb(tone))),
                    ),
            )
            .when(supported, |row| row.child(self.usage_toggle(cx)))
    }

    fn usage_toggle(&self, cx: &mut Context<Self>) -> Button {
        if self.usage.enabled {
            outlined_button("usage-toggle")
                .debug_selector(|| "usage-toggle".into())
                .w(px(TOGGLE_WIDTH))
                .h(px(TOGGLE_HEIGHT))
                .px(px(12.))
                .flex_shrink_0()
                .icon(control_icon(action_icon("pause"), INK))
                .child(control_label("暂停追踪", INK))
                .on_click(cx.listener(|this, _, _, cx| this.toggle_usage_tracking(cx)))
        } else {
            primary_button("usage-toggle")
                .debug_selector(|| "usage-toggle".into())
                .w(px(TOGGLE_WIDTH))
                .h(px(TOGGLE_HEIGHT))
                .px(px(12.))
                .flex_shrink_0()
                .icon(control_icon(action_icon("play"), PAPER))
                .child(control_label("开启追踪", PAPER))
                .on_click(cx.listener(|this, _, _, cx| this.toggle_usage_tracking(cx)))
        }
    }

    fn usage_error_row(&self, message: &str, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "usage-error".into())
            .w_full()
            .min_h(px(30.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(rgb(DESTRUCTIVE))
                    .whitespace_normal()
                    .child(message.to_owned()),
            )
            .child(
                button("usage-retry")
                    .debug_selector(|| "usage-retry".into())
                    .custom(quiet_variant(cx))
                    .flex_shrink_0()
                    .h(px(30.))
                    .px(px(8.))
                    .rounded(px(8.))
                    .child(control_label("重试", INK))
                    .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
            )
    }

    /// macOS only: window titles need Screen Recording permission. The notice
    /// stays neutral and appears only while titles are unavailable; the sampler
    /// keeps recording apps in the meantime.
    fn usage_permission(&self, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "usage-permission".into())
            .w_full()
            .min_h(px(40.))
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(LINE))
            .bg(rgb(SURFACE))
            .pl(px(12.))
            .pr(px(6.))
            .py(px(5.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div().flex_1().min_w_0().child(
                    single_line(
                        if self.usage.enabled {
                            "未授权读取窗口标题，仅记录应用，无法统计窗口和文档。"
                        } else {
                            "未授权读取窗口标题，开启追踪后将只记录应用。"
                        },
                        13.,
                    )
                    .text_color(rgb(MUTED)),
                ),
            )
            .child(
                button("usage-permission-settings")
                    .debug_selector(|| "usage-permission-settings".into())
                    .custom(quiet_variant(cx))
                    .flex_shrink_0()
                    .h(px(30.))
                    .px(px(8.))
                    .rounded(px(8.))
                    .child(control_label("去系统设置授权", INK))
                    .on_click(cx.listener(|_, _, _, _| {
                        crate::usage_tracker::open_window_title_settings();
                    })),
            )
    }

    fn usage_range_row(&self, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "usage-range".into())
            .w_full()
            .flex()
            .items_center()
            .child(
                div()
                    .debug_selector(|| "usage-range-control".into())
                    .h(px(30.))
                    .p(px(2.))
                    .rounded(px(8.))
                    .bg(rgb(SURFACE))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .children([UsageRange::Today, UsageRange::Week].map(|range| {
                        let selected = self.usage.range == range;
                        let id = range.selector();
                        choice_button(id, selected, PAPER, cx)
                            .debug_selector(move || id.into())
                            .h(px(26.))
                            .px(px(12.))
                            .rounded(px(6.))
                            .when(selected, |button| button.font_weight(FontWeight::MEDIUM))
                            .child(control_label(
                                range.label(),
                                if selected { INK } else { MUTED },
                            ))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.usage.set_range(range, cx)),
                            )
                    })),
            )
    }

    fn usage_insights(&self, text: &str) -> Div {
        div()
            .debug_selector(|| "usage-insights".into())
            .w_full()
            .text_size(px(12.))
            .line_height(px(18.))
            .text_color(rgb(MUTED))
            .whitespace_normal()
            .child(text.to_owned())
    }

    fn usage_current(&self, activity: &UsageActivity, cx: &App) -> Div {
        let state = &self.usage;
        let title = activity.window_title.trim();
        let (title_text, title_selector) = if !state.window_titles {
            (
                "窗口标题未授权，仅记录到应用".to_owned(),
                "usage-current-title",
            )
        } else if title.is_empty() {
            ("（未命名窗口）".to_owned(), "usage-current-title")
        } else {
            (title.to_owned(), "usage-current-title")
        };
        let title_help = title_text.clone();
        let elapsed = self.usage.now.saturating_sub(activity.started_at).max(0);
        div()
            .debug_selector(|| "usage-current".into())
            .w_full()
            .min_h(px(58.))
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(LINE))
            .bg(surface_gradient(0xffffff, 0xf7f8fb, 180.))
            .px(px(14.))
            .py(px(10.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(usage_app_icon(
                state,
                &activity.app_id,
                &activity.app_name,
                28.,
                "usage-current-icon".to_owned(),
                "usage-current-icon-fallback".to_owned(),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(12.))
                                    .line_height(px(18.))
                                    .text_color(rgb(MUTED))
                                    .child("现在在看"),
                            )
                            .child(
                                div().flex_1().min_w_0().child(
                                    single_line(activity.app_name.clone(), 15.)
                                        .debug_selector(|| "usage-current-app".into())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(INK)),
                                ),
                            ),
                    )
                    .child(
                        single_line(title_text, 13.)
                            .id(("usage-current-title", 0u64))
                            .debug_selector(move || title_selector.into())
                            .text_color(rgb(MUTED))
                            .tooltip(move |window, cx| {
                                Tooltip::new(title_help.clone()).build(window, cx)
                            }),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(1.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .text_color(rgb(MUTED))
                            .child("已持续"),
                    )
                    .child(
                        div()
                            .debug_selector(|| "usage-current-elapsed".into())
                            .font(timer_font(cx))
                            .text_size(px(16.))
                            .line_height(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(INK))
                            .whitespace_nowrap()
                            .child(compact_time(elapsed)),
                    ),
            )
    }

    fn usage_summary(&self, overview: &UsageOverview, apps: &[&UsageAppTotal], cx: &App) -> Div {
        let top = apps.first().copied();
        let total_column = div()
            .debug_selector(|| "usage-summary-total".into())
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(field_label("总使用时长"))
            .child(
                single_line(compact_time(overview.total_seconds), 20.)
                    .font(timer_font(cx))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(INK)),
            );
        let mut top_column = div()
            .debug_selector(|| "usage-summary-top".into())
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(field_label("最常使用"));
        if let Some(app) = top {
            let name = app.app_name.clone();
            let help = name.clone();
            top_column = top_column
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(usage_app_icon(
                            &self.usage,
                            &app.app_id,
                            &app.app_name,
                            20.,
                            "usage-summary-top-icon".to_owned(),
                            "usage-summary-top-icon-fallback".to_owned(),
                        ))
                        .child(
                            div().flex_1().min_w_0().child(
                                single_line(name, 16.)
                                    .id(("usage-summary-top-name", 0u64))
                                    .debug_selector(|| "usage-summary-top-name".into())
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(INK))
                                    .tooltip(move |window, cx| {
                                        Tooltip::new(help.clone()).build(window, cx)
                                    }),
                            ),
                        ),
                )
                .child(single_line(compact_time(app.seconds), 12.).text_color(rgb(MUTED)));
        } else {
            top_column = top_column.child(
                single_line("—", 16.)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(INK)),
            );
        }
        let mut apps_column = div()
            .debug_selector(|| "usage-summary-apps".into())
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(field_label("用过的应用"))
            .child(
                single_line(format!("{} 个", apps.len()), 20.)
                    .font(timer_font(cx))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(INK)),
            );
        if self.usage.window_titles {
            apps_column = apps_column.child(
                single_line(
                    format!(
                        "{} 个窗口",
                        overview
                            .windows
                            .iter()
                            .filter(|row| row.seconds > 0)
                            .count()
                    ),
                    12.,
                )
                .debug_selector(|| "usage-summary-window-count".into())
                .text_color(rgb(MUTED)),
            );
        }
        div()
            .debug_selector(|| "usage-summary".into())
            .w_full()
            .flex()
            .gap(px(SUMMARY_GAP))
            .py(px(14.))
            .border_t_1()
            .border_b_1()
            .border_color(rgb(LINE))
            .child(total_column)
            .child(top_column)
            .child(apps_column)
    }

    fn ranking_heading(
        &self,
        ranking: Ranking,
        count: usize,
        cx: &mut Context<Self>,
    ) -> (Div, usize) {
        let (title, id, previous, next, page) = match ranking {
            Ranking::Apps => (
                "时间花到了哪里",
                "usage-apps-heading",
                "usage-apps-prev",
                "usage-apps-next",
                self.usage.apps_page,
            ),
            Ranking::Windows => (
                "打开了什么",
                "usage-windows-heading",
                "usage-windows-prev",
                "usage-windows-next",
                self.usage.windows_page,
            ),
        };
        let mut heading = div()
            .debug_selector(move || id.into())
            .w_full()
            .flex()
            .items_center()
            .child(section_heading(title));
        let pages = count.div_ceil(RANKING_ROWS);
        if pages <= 1 {
            return (heading, 0);
        }
        let page = page.min(pages - 1);
        let arrow = |id: &'static str, icon, tooltip: &'static str, target: usize| {
            let disabled = target == page;
            button(id)
                .debug_selector(move || id.into())
                .custom(quiet_variant(cx))
                .size(px(30.))
                .icon(control_icon(icon, if disabled { MUTED } else { INK }))
                .tooltip(tooltip)
                .unavailable(disabled)
                .on_click(cx.listener(move |this, _, _, cx| {
                    match ranking {
                        Ranking::Apps => this.usage.apps_page = target,
                        Ranking::Windows => this.usage.windows_page = target,
                    }
                    cx.notify();
                }))
        };
        heading = heading
            .child(div().flex_1())
            .child(arrow(
                previous,
                IconName::ChevronLeft,
                "上一页",
                page.saturating_sub(1),
            ))
            .child(control_label(format!("{} / {pages}", page + 1), MUTED))
            .child(arrow(
                next,
                IconName::ChevronRight,
                "下一页",
                (page + 1).min(pages - 1),
            ));
        (heading, page * RANKING_ROWS)
    }

    fn usage_apps_section(
        &self,
        overview: &UsageOverview,
        apps: &[&UsageAppTotal],
        data: &UsageRangeData,
        cx: &mut Context<Self>,
    ) -> Div {
        let (heading, offset) = self.ranking_heading(Ranking::Apps, apps.len(), cx);
        let card = div()
            .debug_selector(|| "usage-apps-card".into())
            .w_full()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(LINE))
            .bg(surface_gradient(0xffffff, 0xf7f8fb, 180.))
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(ROW_GAP))
            .children(
                apps.iter()
                    .copied()
                    .enumerate()
                    .skip(offset)
                    .take(RANKING_ROWS)
                    .map(|(index, app)| {
                        let meta = data
                            .app_meta
                            .get(&(app.app_id.clone(), app.app_name.clone()))
                            .copied();
                        usage_app_row(&self.usage, index, app, overview.total_seconds, meta, cx)
                    }),
            );
        div()
            .debug_selector(|| "usage-apps".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(heading)
            .child(card)
    }

    fn usage_windows_section(&self, overview: &UsageOverview, cx: &mut Context<Self>) -> Div {
        let windows = sorted_windows(overview);
        let (heading, offset) = self.ranking_heading(Ranking::Windows, windows.len(), cx);
        let body: AnyElement = if windows.is_empty() {
            div()
                .debug_selector(|| "usage-windows-empty".into())
                .w_full()
                .py(px(6.))
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(rgb(MUTED))
                .child("还没有窗口标题记录。")
                .into_any_element()
        } else {
            div()
                .debug_selector(|| "usage-windows-card".into())
                .w_full()
                .rounded(px(14.))
                .border_1()
                .border_color(rgb(LINE))
                .bg(surface_gradient(0xffffff, 0xf7f8fb, 180.))
                .p(px(14.))
                .flex()
                .flex_col()
                .gap(px(ROW_GAP))
                .children(
                    windows
                        .iter()
                        .copied()
                        .enumerate()
                        .skip(offset)
                        .take(RANKING_ROWS)
                        .map(|(index, window)| usage_window_row(&self.usage, index, window, cx)),
                )
                .into_any_element()
        };
        div()
            .debug_selector(|| "usage-windows".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(heading)
            .child(body)
    }

    fn usage_recent_section(&self, data: &UsageRangeData, cx: &App) -> Div {
        let recent = usage_recent_activities(data);
        let card = div()
            .debug_selector(|| "usage-recent-card".into())
            .w_full()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(LINE))
            .bg(surface_gradient(0xffffff, 0xf7f8fb, 180.))
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(ROW_GAP))
            .children(recent.iter().enumerate().map(|(index, activity)| {
                let title = activity.window_title.trim();
                let (main_title, sub_title) = if title.is_empty() {
                    (activity.app_name.clone(), None)
                } else {
                    (title.to_owned(), Some(activity.app_name.clone()))
                };
                let title_help = main_title.clone();
                let time = usage_activity_time(activity, self.usage.range);
                let mut main_column = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        single_line(main_title, 14.)
                            .id(("usage-recent-title", index as u64))
                            .debug_selector(move || format!("usage-recent-title-{index}"))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(INK))
                            .tooltip(move |window, cx| {
                                Tooltip::new(title_help.clone()).build(window, cx)
                            }),
                    );
                if let Some(app_name) = sub_title {
                    main_column = main_column.child(
                        single_line(app_name, 12.)
                            .debug_selector(move || format!("usage-recent-app-{index}"))
                            .text_color(rgb(MUTED)),
                    );
                }
                div()
                    .debug_selector(move || format!("usage-recent-row-{index}"))
                    .w_full()
                    .min_w_0()
                    .h(px(44.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .debug_selector(move || format!("usage-recent-time-{index}"))
                            .w(px(94.))
                            .flex_shrink_0()
                            .font(timer_font(cx))
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .text_color(rgb(MUTED))
                            .whitespace_nowrap()
                            .child(time),
                    )
                    .child(usage_app_icon(
                        &self.usage,
                        &activity.app_id,
                        &activity.app_name,
                        18.,
                        format!("usage-recent-icon-{index}"),
                        format!("usage-recent-icon-fallback-{index}"),
                    ))
                    .child(main_column)
                    .child(
                        div()
                            .debug_selector(move || format!("usage-recent-duration-{index}"))
                            .flex_shrink_0()
                            .font(timer_font(cx))
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(rgb(MUTED))
                            .whitespace_nowrap()
                            .child(compact_time(activity.seconds)),
                    )
            }));
        div()
            .debug_selector(|| "usage-recent".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .debug_selector(|| "usage-recent-heading".into())
                    .child(section_heading("最近在看")),
            )
            .child(card)
    }

    fn usage_hourly_section(&self, data: &UsageRangeData, cx: &App) -> Div {
        let max = data.hourly.iter().copied().max().unwrap_or(0);
        let bars = (0usize..24).map(|hour| {
            let seconds = data.hourly[hour];
            let height = if seconds > 0 {
                (HOURLY_BAR_HEIGHT * usage_hourly_fraction(seconds, max)).max(2.)
            } else {
                3.
            };
            let mut bar = div()
                .debug_selector(move || format!("usage-hour-bar-{hour}"))
                .w_full()
                .h(px(height))
                .rounded(px(2.));
            bar = if seconds > 0 {
                bar.bg(rgb(CHART_BLUE))
            } else {
                bar.bg(rgba(TRACK_COLOR))
            };
            div()
                .flex_1()
                .min_w_0()
                .h(px(HOURLY_BAR_HEIGHT))
                .flex()
                .items_end()
                .child(bar)
        });
        let labels = ["0", "6", "12", "18", "23"]
            .into_iter()
            .map(|label| div().child(label));
        div()
            .debug_selector(|| "usage-hourly".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .debug_selector(|| "usage-hourly-heading".into())
                    .child(section_heading("使用时段")),
            )
            .child(
                div()
                    .debug_selector(|| "usage-hourly-card".into())
                    .w_full()
                    .rounded(px(14.))
                    .border_1()
                    .border_color(rgb(LINE))
                    .bg(surface_gradient(0xffffff, 0xf7f8fb, 180.))
                    .p(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .w_full()
                            .h(px(HOURLY_BAR_HEIGHT))
                            .flex()
                            .items_end()
                            .gap(px(3.))
                            .children(bars),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .justify_between()
                            .px(px(2.))
                            .font(timer_font(cx))
                            .text_size(px(11.))
                            .line_height(px(15.))
                            .text_color(rgb(MUTED))
                            .children(labels),
                    ),
            )
    }

    fn usage_clear_row(&self, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "usage-footer".into())
            .w_full()
            .flex()
            .items_center()
            .justify_end()
            .child(
                button("usage-clear")
                    .debug_selector(|| "usage-clear".into())
                    .custom(quiet_variant(cx))
                    .h(px(30.))
                    .px(px(8.))
                    .rounded(px(8.))
                    .child(control_label("清除记录", DESTRUCTIVE))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.clear_usage_history(window, cx)),
                    ),
            )
    }
}

fn usage_app_row(
    state: &UsageState,
    index: usize,
    app: &UsageAppTotal,
    total: i64,
    meta: Option<UsageAppMeta>,
    cx: &App,
) -> Div {
    let name = app.app_name.clone();
    let help = name.clone();
    let fraction = usage_bar_fraction(app.seconds, total);
    let mut label = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(1.))
        .child(
            single_line(name, 14.)
                .id(("usage-app-name", index as u64))
                .debug_selector(move || format!("usage-app-name-{index}"))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(INK))
                .tooltip(move |window, cx| Tooltip::new(help.clone()).build(window, cx)),
        );
    if let Some(meta_text) = meta.and_then(usage_app_meta_text) {
        label = label.child(
            single_line(meta_text, 12.)
                .debug_selector(move || format!("usage-app-meta-{index}"))
                .text_color(rgb(MUTED)),
        );
    }
    div()
        .debug_selector(move || format!("usage-app-row-{index}"))
        .w_full()
        .min_w_0()
        .h(px(APP_ROW_HEIGHT))
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(7.))
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(usage_app_icon(
                    state,
                    &app.app_id,
                    &app.app_name,
                    24.,
                    format!("usage-app-icon-{index}"),
                    format!("usage-app-icon-fallback-{index}"),
                ))
                .child(label)
                .child(
                    div()
                        .debug_selector(move || format!("usage-app-time-{index}"))
                        .flex_shrink_0()
                        .font(timer_font(cx))
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(INK))
                        .whitespace_nowrap()
                        .child(compact_time(app.seconds)),
                )
                .child(
                    div()
                        .debug_selector(move || format!("usage-app-percent-{index}"))
                        .w(px(PERCENT_WIDTH))
                        .flex_shrink_0()
                        .text_align(TextAlign::Right)
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(rgb(MUTED))
                        .whitespace_nowrap()
                        .child(usage_percent_label(app.seconds, total)),
                ),
        )
        .child(
            div()
                .debug_selector(move || format!("usage-app-track-{index}"))
                .w_full()
                .h(px(TRACK_HEIGHT))
                .rounded(px(2.))
                .bg(rgba(TRACK_COLOR))
                .overflow_hidden()
                .child(
                    div()
                        .debug_selector(move || format!("usage-app-fill-{index}"))
                        .h_full()
                        .w(relative(fraction))
                        .when(fraction > 0., |fill| fill.min_w(px(2.)))
                        .rounded(px(2.))
                        .bg(rgb(CHART_BLUE)),
                ),
        )
}

fn usage_window_row(state: &UsageState, index: usize, window: &UsageWindowTotal, cx: &App) -> Div {
    let title = usage_window_title(&window.window_title).to_owned();
    let help = title.clone();
    let app_name = window.app_name.clone();
    div()
        .debug_selector(move || format!("usage-window-row-{index}"))
        .w_full()
        .min_w_0()
        .h(px(WINDOW_ROW_HEIGHT))
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    single_line(title, 14.)
                        .id(("usage-window-title", index as u64))
                        .debug_selector(move || format!("usage-window-title-{index}"))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(INK))
                        .tooltip(move |window, cx| Tooltip::new(help.clone()).build(window, cx)),
                )
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(usage_app_icon(
                            state,
                            &window.app_id,
                            &window.app_name,
                            14.,
                            format!("usage-window-icon-{index}"),
                            format!("usage-window-icon-fallback-{index}"),
                        ))
                        .child(
                            div().flex_1().min_w_0().child(
                                single_line(app_name, 12.)
                                    .debug_selector(move || format!("usage-window-app-{index}"))
                                    .text_color(rgb(MUTED)),
                            ),
                        ),
                ),
        )
        .child(
            div()
                .debug_selector(move || format!("usage-window-time-{index}"))
                .flex_shrink_0()
                .font(timer_font(cx))
                .text_size(px(13.))
                .line_height(px(20.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(INK))
                .whitespace_nowrap()
                .child(compact_time(window.seconds)),
        )
}

fn usage_empty_panel(
    selector: &'static str,
    title: &'static str,
    description: &'static str,
) -> Div {
    div()
        .debug_selector(move || selector.into())
        .w_full()
        .min_h(px(220.))
        .rounded(px(18.))
        .border_1()
        .border_color(rgb(LINE))
        .bg(surface_gradient(0xffffff, 0xf7f8fb, 180.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .child(
            div()
                .size(px(48.))
                .rounded(px(14.))
                .bg(surface_gradient(0xe9edf3, 0xdce2ec, 180.))
                .flex()
                .items_center()
                .justify_center()
                .child(control_icon(Icon::new(IconName::Globe).size(px(22.)), INK)),
        )
        .child(
            div()
                .debug_selector(move || format!("{selector}-title"))
                .text_size(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(INK))
                .child(title),
        )
        .child(
            div()
                .debug_selector(move || format!("{selector}-description"))
                .text_size(px(13.))
                .text_center()
                .text_color(rgb(MUTED))
                .child(description),
        )
}
