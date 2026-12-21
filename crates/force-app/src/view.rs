use chrono::{Datelike, Local, TimeZone};
use force_core::{Session, TagClass};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Disableable, Icon, IconName,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    input::Input,
    scroll::ScrollableElement,
    tooltip::Tooltip,
};

use crate::{
    model::{ForceView, Page},
    settings_view::tag_color_rgb,
};

pub(crate) const INK: u32 = 0x1d1d1f;
pub(crate) const MUTED: u32 = 0x595d66;
// Surface and interaction roles are deliberately separate: a divider should
// not look like an input border, and selection should not resemble disabled UI.
pub(crate) const LINE: u32 = 0xe1e3e9;
pub(crate) const CONTROL_LINE: u32 = 0xc6c9d1;
pub(crate) const PAPER: u32 = 0xffffff;
pub(crate) const CHROME: u32 = 0xf2f2f7;
pub(crate) const SURFACE: u32 = 0xf2f2f7;
pub(crate) const HOVER: u32 = 0xe9ebf0;
pub(crate) const PRESSED: u32 = 0xe7e8ec;
pub(crate) const SELECTED: u32 = 0xe4e4e9;
pub(crate) const DESTRUCTIVE: u32 = 0xb3261e;
// Graphite is the single interactive tint. Force keeps its black/white
// identity; color is reserved for activity classification and destructive
// semantics instead of competing with a saturated chrome accent.
pub(crate) const ACCENT: u32 = 0x1d1d1f;
pub(crate) const ACCENT_HOVER: u32 = 0x333336;
pub(crate) const ACCENT_ACTIVE: u32 = 0x111113;

// Restrained chart palette: enough hue to separate data, never louder than the
// content. The chrome and interactive controls keep the graphite system.
// Every non-text mark below clears 3:1 on white. Small copy uses a text-safe
// stop instead of reusing a decorative chart colour.
pub(crate) const CHART_BLUE: u32 = 0x5f88b0;
pub(crate) const CHART_BLUE_TEXT: u32 = 0x456b8e;
pub(crate) const CHART_BLUE_LIGHT: u32 = 0x6a93b6;
pub(crate) const CHART_BLUE_HISTORY: u32 = 0x6f8ba5;
pub(crate) const CHART_TEAL: u32 = 0x5f9b8f;
pub(crate) const CHART_TEAL_LIGHT: u32 = 0x5a9689;
pub(crate) const CHART_TEAL_DEEP: u32 = 0x4f8e83;
pub(crate) const CHART_ROSE: u32 = 0xbe7f78;
pub(crate) const CHART_AMBER: u32 = 0xa78045;
pub(crate) const CHART_SLATE: u32 = 0x7e8ca0;

// Annual heatmap ramp. L4 carries white 11px day numbers, so its stop is deep
// enough for 4.5:1 on paper and the hover stop stays one step darker.
pub(crate) const HEAT_COLORS: [u32; 5] = [PAPER, 0xeef3f8, 0xdce8f2, 0xbcd2e4, 0x547a9b];
pub(crate) const HEAT_L4_HOVER: u32 = 0x4b6f8d;
pub(crate) const HEAT_L4_ACTIVE: u32 = 0x42637f;

// Checked-in habit pills paint white 12px dates over this teal ramp, so both
// stops are deep enough for 4.5:1 even against the card's #f7f8fb bottom.
pub(crate) const HABIT_DONE_TOP: u32 = 0x407a71;
pub(crate) const HABIT_DONE_BOTTOM: u32 = 0x367066;

/// Unset classification colors use the restrained chart palette on every data
/// surface, so calendar records, legends and settings previews agree.
pub(crate) fn default_class_chart_color(class: TagClass) -> u32 {
    match class {
        TagClass::Positive => CHART_BLUE,
        TagClass::Neutral => CHART_TEAL,
        TagClass::Negative => CHART_ROSE,
        TagClass::Leisure => CHART_AMBER,
        TagClass::Legacy => CHART_SLATE,
    }
}

/// Resolve a data-mark colour: an explicit tag or classification colour wins,
/// while an unset or unreadable value falls back to the muted chart defaults.
pub(crate) fn class_chart_color_for(class: TagClass, custom: Option<&str>) -> u32 {
    custom
        .and_then(tag_color_rgb)
        .unwrap_or_else(|| default_class_chart_color(class))
}

/// Two-stop tonal fill shared by opaque chrome surfaces and the deliberate
/// data/state marks above. Neutral chrome gradients stay within a few percent
/// and never encode state; chart bars and checked-in days pass their explicit
/// palette stops here instead of hard-coding colours at the call site.
pub(crate) fn surface_gradient(top: u32, bottom: u32, angle: f32) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(rgb(top), 0.),
        linear_color_stop(rgb(bottom), 1.),
    )
}

#[cfg(test)]
pub(crate) fn relative_luminance(color: u32) -> f64 {
    let linear = |component: u32| {
        let value = f64::from(component & 0xff) / 255.;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color >> 16) + 0.7152 * linear(color >> 8) + 0.0722 * linear(color)
}

#[cfg(test)]
pub(crate) fn contrast_ratio(foreground: u32, background: u32) -> f64 {
    let foreground = relative_luminance(foreground);
    let background = relative_luminance(background);
    (foreground.max(background) + 0.05) / (foreground.min(background) + 0.05)
}

pub(crate) const TASK_TAG_WIDTH: f32 = 168.;
pub(crate) const TASK_SIDEBAR_WIDTH: f32 = 240.;
pub(crate) const SIDEBAR_WIDTH: f32 = 208.;
pub(crate) const SIDEBAR_RAIL_WIDTH: f32 = 64.;
pub(crate) const SIDEBAR_BREAKPOINT: f32 = 960.;
pub(crate) const TOOLBAR_HEIGHT: f32 = 56.;
pub(crate) const CONTENT_MAX_WIDTH: f32 = 960.;
pub(crate) const CONTENT_GUTTER: f32 = 32.;
pub(crate) const CONTENT_COMPACT_GUTTER: f32 = 24.;

/// The sidebar collapses to an icon rail before the content column gets too
/// narrow for a seven-column calendar. These helpers are the single source of
/// horizontal geometry for every management page and for centered sheets.
pub(crate) fn shell_sidebar_width(window: &Window) -> f32 {
    if f32::from(window.viewport_size().width) >= SIDEBAR_BREAKPOINT {
        SIDEBAR_WIDTH
    } else {
        SIDEBAR_RAIL_WIDTH
    }
}

pub(crate) fn shell_main_width(window: &Window) -> f32 {
    (f32::from(window.viewport_size().width) - shell_sidebar_width(window)).max(320.)
}

pub(crate) fn shell_gutter(window: &Window) -> f32 {
    if f32::from(window.viewport_size().width) < SIDEBAR_BREAKPOINT {
        CONTENT_COMPACT_GUTTER
    } else {
        CONTENT_GUTTER
    }
}

/// Width inside a standard page's padded column, capped at 896 points.
pub(crate) fn shell_content_width(window: &Window) -> f32 {
    (shell_main_width(window).min(CONTENT_MAX_WIDTH) - 2. * shell_gutter(window)).max(240.)
}

/// Keep toolbar controls aligned to the centered column on large displays.
pub(crate) fn toolbar_gutter(window: &Window) -> f32 {
    (shell_main_width(window) - shell_content_width(window)) / 2.
}

pub(crate) fn focus_operation_width(window: &Window) -> f32 {
    (shell_content_width(window) - TASK_SIDEBAR_WIDTH - 32. - 4.).max(260.)
}

impl ForceView {
    pub(crate) fn current_session(&self) -> Option<&Session> {
        self.active
            .iter()
            .find(|session| Some(session.id) == self.selected_session)
            .or_else(|| {
                self.preparing
                    .then(|| {
                        self.active
                            .iter()
                            .find(|session| session.is_running())
                            .or_else(|| self.active.last())
                    })
                    .flatten()
            })
    }

    pub(crate) fn browsing_other_timer(&self) -> bool {
        self.active.iter().any(|session| {
            session.is_running()
                && (self.preparing
                    || self.completed.is_some()
                    || self.selected_session != Some(session.id))
        })
    }

    /// The class used for chart defaults follows the live tag when it exists,
    /// matching `display_color`; archived snapshots cover deleted tags.
    pub(crate) fn display_mark_class(
        &self,
        tag_id: Option<i64>,
        snapshot_class: TagClass,
    ) -> TagClass {
        tag_id
            .and_then(|id| self.tags.iter().find(|tag| tag.id == id))
            .map_or(snapshot_class, |tag| tag.class)
    }

    /// Resolved colour for data marks such as dots, bars, legends and timeline
    /// blocks. Custom tag or classification colours win; unset or unreadable
    /// values fall back to the classification's restrained chart default.
    pub(crate) fn display_mark_color(
        &self,
        tag_id: Option<i64>,
        snapshot_class: TagClass,
        snapshot_color: Option<&str>,
    ) -> u32 {
        let class = self.display_mark_class(tag_id, snapshot_class);
        class_chart_color_for(
            class,
            self.display_color(tag_id, snapshot_class, snapshot_color),
        )
    }

    fn unfinished_task_count(&self) -> usize {
        self.tasks
            .iter()
            .filter(|task| task.completed_at.is_none())
            .count()
            + self
                .active
                .iter()
                .filter(|session| session.task_id.is_none())
                .count()
    }

    fn sidebar_nav_button(
        &self,
        id: &'static str,
        label: &'static str,
        icon: IconName,
        page: Page,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> Button {
        let active = self.page == page;
        let count = (page == Page::Focus).then(|| self.unfinished_task_count());
        let tooltip = count.map_or_else(
            || {
                if page == Page::Settings {
                    shortcut(label, ",", ",")
                } else {
                    label.to_owned()
                }
            },
            |count| format!("{label} · {count} 项未完成"),
        );
        // Button content wrappers shrink auto-width descendants in GPUI
        // 0.2.2. Give the row an explicit width so the count stays at the
        // trailing edge instead of collapsing beside the label.
        let content_width = if wide {
            SIDEBAR_WIDTH - 16. - 20.
        } else {
            SIDEBAR_RAIL_WIDTH - 18.
        };
        button(id)
            .debug_selector(move || id.into())
            .custom(
                ButtonCustomVariant::new(cx)
                    .color(if active {
                        rgb(SELECTED).into()
                    } else {
                        rgba(0x00000000).into()
                    })
                    .foreground(rgb(if active { INK } else { 0x3f3f44 }).into())
                    .border(if active {
                        rgb(SELECTED).into()
                    } else {
                        rgba(0x00000000).into()
                    })
                    .hover(rgb(if active { SELECTED } else { HOVER }).into())
                    .active(rgb(PRESSED).into()),
            )
            .h(px(36.))
            .w_full()
            .rounded(px(10.))
            .px(px(if wide { 10. } else { 0. }))
            .justify_start()
            .flex_shrink_0()
            .when(!wide || page == Page::Settings, |button| {
                button.tooltip(tooltip)
            })
            .when(active, |button| {
                button.bg(surface_gradient(0xe6e9f0, 0xd9dde6, 180.))
            })
            .child(
                div()
                    .w(px(content_width))
                    .flex()
                    .items_center()
                    .when(wide, |row| row.gap(px(9.)))
                    .when(!wide, |row| row.justify_center())
                    .child(control_icon(
                        Icon::new(icon).size(px(17.)),
                        if active { INK } else { MUTED },
                    ))
                    .when(wide, |row| {
                        row.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13.5))
                                .line_height(relative(1.2))
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(rgb(if active { INK } else { 0x3f3f44 }))
                                .child(label),
                        )
                    })
                    .when_some(count.filter(|_| wide), |row, count| {
                        row.child(
                            div()
                                .debug_selector(|| "sidebar-task-count".into())
                                .text_size(px(12.))
                                .text_color(rgb(MUTED))
                                .child(count.to_string()),
                        )
                    }),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.page != page || page == Page::Agenda {
                    this.navigate(page, window, cx);
                } else if let Some(scroll) = this.page_scroll() {
                    scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }
            }))
    }

    /// One compact live-session controller in the sidebar replaces the old
    /// header chip and keeps the current round reachable from every page.
    fn sidebar_timer(&self, wide: bool, cx: &mut Context<Self>) -> Option<Div> {
        let session = self.strip_session()?;
        let id = session.id;
        let title = session.title.clone();
        let running = session.is_running();
        let elapsed = session.elapsed_at(self.now);
        let seconds = session
            .target_seconds
            .map_or(elapsed, |target| target.saturating_sub(elapsed).max(0));
        let timer_typeface = timer_font(cx);
        let open_content_width = if wide {
            SIDEBAR_WIDTH - 16. - 2. - 32.
        } else {
            SIDEBAR_RAIL_WIDTH - 18. - 2.
        };
        let state = if running { "计时中" } else { "已暂停" };
        let dot = if running { ACCENT } else { MUTED };
        let open = {
            let timer_typeface = timer_typeface.clone();
            let title = title.clone();
            let tooltip = format!("{state} · {title}");
            if wide {
                button("header-timer-open")
                    .debug_selector(|| "header-timer-open".into())
                    .custom(quiet_variant(cx))
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .rounded(px(8.))
                    .border_0()
                    .px(px(0.))
                    .tooltip(tooltip)
                    .child(
                        div()
                            .w(px(open_content_width))
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .px(px(10.))
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(div().size(px(6.)).rounded_full().bg(rgb(dot)))
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(rgb(MUTED))
                                            .child(state),
                                    )
                                    .child(div().flex_1())
                                    .child(
                                        div()
                                            .font(timer_typeface)
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(INK))
                                            .child(clock(seconds)),
                                    ),
                            )
                            .child(
                                crate::label::single_line(title, 12.5)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(INK)),
                            ),
                    )
            } else {
                button("header-timer-open")
                    .debug_selector(|| "header-timer-open".into())
                    .custom(quiet_variant(cx))
                    .w_full()
                    .h(px(27.))
                    .rounded(px(8.))
                    .border_0()
                    .px(px(0.))
                    .tooltip(tooltip)
                    .child(
                        div()
                            .w(px(open_content_width))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(3.))
                            .child(div().size(px(5.)).rounded_full().bg(rgb(dot)))
                            .child(
                                div()
                                    .font(timer_typeface)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(INK))
                                    .child(clock(seconds)),
                            ),
                    )
            }
            .on_click(cx.listener(move |this, _, window, cx| {
                this.select_session(id, window, cx);
            }))
        };
        let toggle = button("header-timer-toggle")
            .debug_selector(|| "header-timer-toggle".into())
            .custom(quiet_variant(cx))
            .when(wide, |button| button.h_full().w(px(32.)))
            .when(!wide, |button| button.h(px(23.)).w_full())
            .rounded(px(if wide { 0. } else { 7. }))
            .border_0()
            .when(wide, |button| button.border_l_1().border_color(rgb(LINE)))
            .when(!wide, |button| button.border_t_1().border_color(rgb(LINE)))
            .icon(control_icon(
                action_icon(if running { "pause" } else { "play" }),
                MUTED,
            ))
            .tooltip(if running {
                "暂停计时"
            } else {
                "继续计时"
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_pause(id, cx);
            }));
        if wide {
            Some(
                div()
                    .debug_selector(|| "header-timer".into())
                    .mx(px(8.))
                    .mb(px(6.))
                    .h(px(58.))
                    .flex()
                    .items_center()
                    .rounded(px(9.))
                    .border_1()
                    .border_color(rgb(0xe0e0e5))
                    .bg(surface_gradient(0xffffff, 0xf5f6fa, 180.))
                    .overflow_hidden()
                    .child(open)
                    .child(toggle),
            )
        } else {
            Some(
                div()
                    .debug_selector(|| "header-timer".into())
                    .mx(px(9.))
                    .mb(px(6.))
                    .w(px(46.))
                    .flex()
                    .flex_col()
                    .rounded(px(9.))
                    .border_1()
                    .border_color(rgb(0xe0e0e5))
                    .bg(surface_gradient(0xffffff, 0xf5f6fa, 180.))
                    .overflow_hidden()
                    .child(open)
                    .child(toggle),
            )
        }
    }

    fn sidebar(&self, wide: bool, cx: &mut Context<Self>) -> Div {
        let brand = if wide {
            div()
                .h(px(TOOLBAR_HEIGHT))
                .flex_shrink_0()
                .flex()
                .items_center()
                .px(px(18.))
                .child(
                    img(crate::embedded_image_source("force-wordmark.png"))
                        .w(px(88.))
                        .h(px(18.)),
                )
                .into_any_element()
        } else {
            div()
                .h(px(TOOLBAR_HEIGHT))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    img(crate::embedded_image_source("force-logo.png"))
                        .size(px(28.))
                        .rounded(px(7.)),
                )
                .into_any_element()
        };
        div()
            .debug_selector(|| "manager-sidebar".into())
            .w(px(if wide {
                SIDEBAR_WIDTH
            } else {
                SIDEBAR_RAIL_WIDTH
            }))
            .h_full()
            .flex_shrink_0()
            .bg(surface_gradient(0xf8f9fc, 0xeef0f5, 180.))
            .border_r_1()
            .border_color(rgb(LINE))
            .flex()
            .flex_col()
            .child(brand)
            .child(
                div()
                    .px(px(if wide { 8. } else { 9. }))
                    .pt(px(6.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(self.sidebar_nav_button(
                        "today-tab",
                        "今天",
                        IconName::Inbox,
                        Page::Focus,
                        wide,
                        cx,
                    ))
                    .child(self.sidebar_nav_button(
                        "agenda-tab",
                        "日历",
                        IconName::Calendar,
                        Page::Agenda,
                        wide,
                        cx,
                    ))
                    .child(self.sidebar_nav_button(
                        "records-tab",
                        "记录",
                        IconName::File,
                        Page::Records,
                        wide,
                        cx,
                    ))
                    .child(self.sidebar_nav_button(
                        "analysis-tab",
                        "分析",
                        IconName::ChartPie,
                        Page::Analysis,
                        wide,
                        cx,
                    ))
                    .child(self.sidebar_nav_button(
                        "countdown-tab",
                        "倒数日",
                        IconName::Bell,
                        Page::Countdown,
                        wide,
                        cx,
                    ))
                    .child(self.sidebar_nav_button(
                        "habits-tab",
                        "习惯",
                        IconName::CircleCheck,
                        Page::Habits,
                        wide,
                        cx,
                    ))
                    .child(self.sidebar_nav_button(
                        "usage-tab",
                        "使用追踪",
                        IconName::Globe,
                        Page::Usage,
                        wide,
                        cx,
                    )),
            )
            .child(div().flex_1())
            .when_some(self.sidebar_timer(wide, cx), |sidebar, timer| {
                sidebar.child(timer)
            })
            .child(
                div()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .px(px(if wide { 8. } else { 9. }))
                    .py(px(6.))
                    .child(self.sidebar_nav_button(
                        "settings-tab",
                        "设置",
                        IconName::Settings,
                        Page::Settings,
                        wide,
                        cx,
                    )),
            )
    }

    fn top_toolbar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let title = match self.page {
            Page::Agenda => "日历",
            Page::Focus => "今天",
            Page::Records => "记录",
            Page::Analysis => "分析",
            Page::Countdown => "倒数日",
            Page::Habits => "习惯",
            Page::Usage => "使用追踪",
            Page::Settings => "设置",
        };
        div()
            .debug_selector(|| "manager-header".into())
            .h(px(TOOLBAR_HEIGHT))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(LINE))
            .bg(rgba(0x00000000))
            .px(px(toolbar_gutter(window)))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(20.))
                    .line_height(relative(1.2))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(INK))
                    .child(title),
            )
            .child(div().flex_1())
            .when(self.page == Page::Records, |row| {
                row.child(
                    button("export-records")
                        .debug_selector(|| "export-records".into())
                        .custom(quiet_variant(cx))
                        .h(px(32.))
                        .px(px(8.))
                        .icon(control_icon(
                            Icon::new(IconName::ArrowDown).size(px(14.)),
                            MUTED,
                        ))
                        .unavailable(self.export_busy || self.storage_failed)
                        .child(control_label(
                            if self.export_busy {
                                "正在导出…"
                            } else {
                                "导出 CSV"
                            },
                            MUTED,
                        ))
                        .on_click(cx.listener(|this, _, window, cx| this.export(window, cx))),
                )
            })
            .when(self.page == Page::Settings && !self.storage_failed, |row| {
                row.child(self.settings_links(cx))
            })
            .when(self.page != Page::Settings, |row| {
                row.child(
                    primary_button("global-new-task")
                        .debug_selector(|| "global-new-task".into())
                        .h(px(32.))
                        .px(px(11.))
                        .rounded(px(7.))
                        .flex_shrink_0()
                        .child(control_icon(Icon::new(IconName::Plus).size(px(14.)), PAPER))
                        .child(control_label("新建", PAPER))
                        .child(control_icon(
                            Icon::new(if self.creation_menu_open {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            })
                            .size(px(11.)),
                            PAPER,
                        ))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.toggle_creation_menu(window, cx);
                        })),
                )
            })
    }

    fn feedback_toast(&self, message: &str, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "manager-feedback".into())
            .absolute()
            .bottom(px(18.))
            .right(px(24.))
            .occlude()
            .max_w(px(360.))
            .px(px(14.))
            .py(px(9.))
            .rounded(px(12.))
            .bg(surface_gradient(0x303139, INK, 180.))
            .border_1()
            .border_color(rgb(INK))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(14.))
                    .whitespace_normal()
                    .text_color(rgb(PAPER))
                    .child(message.to_owned()),
            )
            .child(
                button("dismiss-feedback")
                    .custom(
                        ButtonCustomVariant::new(cx)
                            .color(rgb(INK).into())
                            .foreground(rgb(PAPER).into())
                            .border(rgb(INK).into())
                            .hover(rgb(0x303030).into())
                            .active(rgb(0x414141).into()),
                    )
                    .size(px(28.))
                    .icon(control_icon(IconName::Close, PAPER))
                    .tooltip("关闭提示")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toast = None;
                        cx.notify();
                    })),
            )
    }

    fn page_scroll(&self) -> Option<&ScrollHandle> {
        Some(
            &self.panel_scroll[match self.page {
                Page::Agenda => return None,
                Page::Focus => 0,
                Page::Records => 1,
                Page::Settings => 2,
                Page::Analysis => 3,
                Page::Countdown => 4,
                Page::Habits => 5,
                Page::Usage => 6,
            }],
        )
    }

    fn management_page(
        &self,
        compact: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.page == Page::Agenda {
            return self.agenda_panel(window, cx).into_any_element();
        }
        if self.page == Page::Focus {
            return self.focus_panel(compact, window, cx).into_any_element();
        }
        let scroll = self
            .page_scroll()
            .expect("calendar and today have their own scroll views");
        div()
            .debug_selector(|| "manager-viewport".into())
            .flex_1()
            .min_h_0()
            .relative()
            .child(
                div()
                    .id("manager-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(scroll)
                    .child(
                        div()
                            .debug_selector(|| "manager-content".into())
                            .w_full()
                            .max_w(px(CONTENT_MAX_WIDTH))
                            .mx_auto()
                            .px(px(shell_gutter(window)))
                            .pt(px(if compact { 18. } else { 22. }))
                            .pb(px(40.))
                            .when(self.storage_failed, |body| {
                                body.child(self.storage_notice(cx))
                            })
                            .when(!self.storage_failed, |body| {
                                body.child(match self.page {
                                    Page::Agenda => {
                                        self.agenda_panel(window, cx).into_any_element()
                                    }
                                    Page::Focus => {
                                        self.focus_panel(compact, window, cx).into_any_element()
                                    }
                                    Page::Records => {
                                        self.records_panel(window, cx).into_any_element()
                                    }
                                    Page::Analysis => {
                                        self.analysis_panel(window, cx).into_any_element()
                                    }
                                    Page::Countdown => {
                                        self.countdown_panel(window, cx).into_any_element()
                                    }
                                    Page::Habits => self.habits_panel(cx).into_any_element(),
                                    Page::Usage => self.usage_panel(window, cx).into_any_element(),
                                    Page::Settings => self
                                        .settings_panel(shell_content_width(window) >= 720., cx)
                                        .into_any_element(),
                                })
                            }),
                    ),
            )
            .vertical_scrollbar(scroll)
            .into_any_element()
    }
}

impl Render for ForceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_tag_picker(window, cx);
        self.sync_record_editor_picker(window, cx);
        self.sync_completion_editor_picker(window, cx);
        self.sync_agenda_tag_picker(window, cx);
        let viewport = window.viewport_size();
        // Shape activity labels to the available task-operation column.
        self.tag_picker.update(cx, |picker, cx| {
            picker.set_trigger_width(focus_operation_width(window), cx);
        });
        let compact = viewport.width < px(860.) || viewport.height < px(700.);
        let wide_sidebar = viewport.width >= px(SIDEBAR_BREAKPOINT);
        div()
            .id("force-manager")
            .track_focus(&self.focus_handle)
            .key_context("Force")
            .size_full()
            .relative()
            .bg(surface_gradient(0xf8f9fc, 0xf0f2f6, 180.))
            .text_color(rgb(INK))
            .text_size(px(14.))
            .flex()
            .flex_row()
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                this.handle_calendar_pointer_move(event, window, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.handle_calendar_pointer_up(window, cx);
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.handle_calendar_pointer_up(window, cx);
                }),
            )
            .child(self.sidebar(wide_sidebar, cx))
            .child(
                div()
                    .debug_selector(|| "manager-workspace".into())
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .rounded_l(px(18.))
                    .bg(surface_gradient(0xffffff, 0xf2f3f7, 180.))
                    .child(self.top_toolbar(window, cx))
                    .child(self.management_page(compact, window, cx)),
            )
            .when_some(
                self.life
                    .edit
                    .as_ref()
                    .filter(|_| self.life_editor_active()),
                |body, edit| body.child(self.life_editor(edit, window, cx)),
            )
            .when_some(self.toast.as_ref(), |body, (message, _)| {
                body.child(self.feedback_toast(message, cx))
            })
            .when(self.moments.visible, |body| {
                body.child(self.moment_editor(window, cx))
            })
            .when(self.record_editor.visible, |body| {
                body.child(self.record_editor(window, cx))
            })
            .when(self.completion_editor.visible, |body| {
                body.child(self.completion_editor(window, cx))
            })
            .when(self.countdown_editor.visible, |body| {
                body.child(self.countdown_editor(window, cx))
            })
            .when(self.time_picker.read(cx).is_open(), |body| {
                body.child(self.time_picker.clone())
            })
            .when(self.date_picker.read(cx).is_open(), |body| {
                body.child(self.date_picker.clone())
            })
            .when(self.smart_entry.visible, |body| {
                body.child(self.smart_entry_sheet(window, cx))
            })
            .when(self.creation_menu_open, |body| {
                body.child(self.creation_menu_layer(window, cx))
            })
            .when(self.daily_prompt.visible, |body| {
                body.child(self.daily_prompt_layer(window, cx))
            })
    }
}

pub(crate) fn button(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .text_size(px(14.))
        .rounded(px(9.))
        .cursor_pointer()
}

// Custom variants retain hover/pressed/focus feedback even for the current
// choice. Button::selected suppresses hover and pressed styles in 0.5.1.
pub(crate) fn choice_button(
    id: impl Into<ElementId>,
    selected: bool,
    selected_surface: u32,
    cx: &App,
) -> Button {
    button(id)
        .when(selected, |button| button.font_weight(FontWeight::MEDIUM))
        .custom(
            ButtonCustomVariant::new(cx)
                .color(if selected {
                    rgb(selected_surface).into()
                } else {
                    rgba(0x00000000).into()
                })
                .foreground(rgb(if selected { INK } else { MUTED }).into())
                .border(if selected {
                    rgb(CONTROL_LINE).into()
                } else {
                    rgba(0x00000000).into()
                })
                .hover(rgb(HOVER).into())
                .active(rgb(PRESSED).into()),
        )
}

pub(crate) fn quiet_variant(cx: &App) -> ButtonCustomVariant {
    // The library's Ghost darkens the base by a fixed amount, independently of
    // secondary_hover. Use the same hover/press roles on every quiet action.
    ButtonCustomVariant::new(cx)
        .color(rgba(0x00000000).into())
        .foreground(rgb(INK).into())
        .border(rgba(0x00000000).into())
        .hover(rgb(HOVER).into())
        .active(rgb(PRESSED).into())
}

pub(crate) fn outlined_button(id: impl Into<ElementId>) -> Button {
    // Keep the library's pointer/focus behavior, without its default shadow.
    button(id).outline().shadow(Vec::new())
}

pub(crate) fn selection_button(id: impl Into<ElementId>, selected: bool, cx: &App) -> Button {
    button(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(rgb(if selected { PAPER } else { SURFACE }).into())
                .foreground(rgb(if selected { INK } else { MUTED }).into())
                .border(if selected {
                    rgb(CONTROL_LINE).into()
                } else {
                    rgba(0x00000000).into()
                })
                .hover(rgb(HOVER).into())
                .active(rgb(PRESSED).into()),
        )
        .when(selected, |button| button.font_weight(FontWeight::MEDIUM))
}

pub(crate) fn primary_button(id: impl Into<ElementId>) -> Button {
    button(id)
        .primary()
        .font_weight(FontWeight::MEDIUM)
        .bg(surface_gradient(0x2f2f33, 0x18181a, 180.))
}

pub(crate) fn field(state: &Entity<gpui_component::input::InputState>) -> Input {
    // Input::h only affects multiline editors; Styled::h sets the single-line
    // control height too. Use one geometry across task, search and settings.
    Styled::h(Input::new(state), px(40.))
        .text_size(px(14.))
        .line_height(px(20.))
        .px(px(9.))
        .py(px(5.))
        .bg(surface_gradient(0xffffff, 0xf6f7fa, 180.))
        .rounded(px(10.))
}

// gpui-component 0.5.1 hardcodes a red hover foreground. Keep each label and
// icon explicitly colored; registering another hover handler would panic.
pub(crate) fn control_label(value: impl Into<SharedString>, foreground: u32) -> Div {
    div()
        .text_size(px(14.))
        .line_height(relative(1.2))
        .text_color(rgb(foreground))
        .child(value.into())
}

pub(crate) fn control_icon(value: impl Into<Icon>, foreground: u32) -> Icon {
    value.into().text_color(rgb(foreground))
}

pub(crate) trait ControlState {
    fn unavailable(self, disabled: bool) -> Self;
}

impl ControlState for Button {
    fn unavailable(self, disabled: bool) -> Self {
        self.disabled(disabled)
            .when(disabled, |button| button.cursor_default())
    }
}

pub(crate) fn action_icon(name: &str) -> Icon {
    // Row actions share one 14px glyph size; Icon::default() would render 16px.
    Icon::default()
        .path(format!("force-icons/{name}.svg"))
        .size(px(14.))
}
pub(crate) fn page_heading(title: &str) -> Div {
    div()
        .text_size(px(26.))
        .line_height(relative(1.2))
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.to_owned())
}

pub(crate) fn section_heading(title: &str) -> Div {
    div()
        .text_size(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.to_owned())
}

pub(crate) fn field_label(label: &str) -> Div {
    div()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(MUTED))
        .child(label.to_owned())
}
/// Shared empty-state hint: 13px muted text on the py8 rhythm.
pub(crate) fn empty_hint(text: impl Into<SharedString>) -> Div {
    div()
        .py(px(8.))
        .text_size(px(13.))
        .text_color(rgb(MUTED))
        .child(text.into())
}
pub(crate) fn timer_font(cx: &App) -> Font {
    let mut font = font(cx.theme().font_family.clone());
    font.features = FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]));
    font
}
pub(crate) fn clock(seconds: i64) -> String {
    let seconds = seconds.max(0);
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }
}
pub(crate) fn short_time(seconds: i64) -> String {
    let minutes = seconds.max(0) / 60;
    if minutes >= 60 && minutes % 60 == 0 {
        format!("{} 小时", minutes / 60)
    } else if minutes >= 60 {
        format!("{} 小时 {} 分", minutes / 60, minutes % 60)
    } else if seconds > 0 && minutes == 0 {
        format!("{seconds} 秒")
    } else {
        format!("{minutes} 分钟")
    }
}
/// The single compact duration format for summaries, task rows and calendar
/// cells: "1时30分" / "45分" / "30秒". Whole hours drop the zero minutes.
pub(crate) fn compact_time(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let minutes = seconds / 60;
    if minutes >= 60 {
        let hours = minutes / 60;
        let rest = minutes % 60;
        if rest == 0 {
            format!("{hours}时")
        } else {
            format!("{hours}时{rest}分")
        }
    } else if seconds > 0 && minutes == 0 {
        format!("{seconds}秒")
    } else {
        format!("{minutes}分")
    }
}
pub(crate) fn session_times(session: &Session) -> String {
    let start = Local.timestamp_opt(session.started_at, 0).single();
    let end = session
        .finished_at
        .and_then(|at| Local.timestamp_opt(at, 0).single());
    let format = match (start, end) {
        (Some(a), Some(b)) if a.year() != b.year() => "%Y/%m/%d %H:%M",
        (Some(a), Some(b)) if a.date_naive() == b.date_naive() => "%H:%M",
        _ => "%m/%d %H:%M",
    };
    let from = start.map_or_else(
        || "时间不可用".to_owned(),
        |at| at.format(format).to_string(),
    );
    let to = if session.finished_at.is_none() {
        if session.is_running() {
            "现在"
        } else {
            "已暂停"
        }
        .to_owned()
    } else {
        end.map_or_else(
            || "时间不可用".to_owned(),
            |at| at.format(format).to_string(),
        )
    };
    format!("{from}–{to}")
}

pub(crate) fn record_timestamp(timestamp: i64) -> String {
    Local.timestamp_opt(timestamp, 0).single().map_or_else(
        || "时间不可用".to_owned(),
        |time| time.format("%Y/%m/%d %H:%M:%S").to_string(),
    )
}

pub(crate) fn record_detail(label: &str, value: String) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .text_size(px(13.))
        .child(
            div()
                .w(px(28.))
                .flex_shrink_0()
                .text_color(rgb(MUTED))
                .child(label.to_owned()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .whitespace_normal()
                .text_color(rgb(INK))
                .child(value),
        )
}

pub(crate) fn task_heading(title: &str) -> impl IntoElement {
    let label = title.to_owned();
    let help = label.clone();
    div()
        .id("task-heading")
        .debug_selector(|| "focus-task-title".into())
        .text_size(px(28.))
        .font_weight(FontWeight::MEDIUM)
        .line_height(relative(1.35))
        .line_clamp(2)
        .tooltip(move |window, cx| Tooltip::new(help.clone()).build(window, cx))
        .child(label)
}

pub(crate) fn key_hint(mac: &'static str, other: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        mac
    } else {
        other
    }
}

pub(crate) fn shortcut(label: &str, mac: &str, other: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("{label} · ⌘{mac}")
    } else {
        format!("{label} · Ctrl {other}")
    }
}

#[cfg(test)]
mod record_tests {
    use super::{compact_time, session_times};
    use chrono::{Local, TimeZone};

    #[test]
    fn compact_time_uses_one_dense_format_everywhere() {
        for (seconds, expected) in [
            (0, "0分"),
            (-5, "0分"),
            (30, "30秒"),
            (60, "1分"),
            (45 * 60, "45分"),
            (3600, "1时"),
            (3600 + 30 * 60, "1时30分"),
            (12 * 3600 + 59 * 60, "12时59分"),
        ] {
            assert_eq!(compact_time(seconds), expected, "seconds={seconds}");
        }
    }

    #[test]
    fn record_time_ranges_show_dates_across_midnight_and_years() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = force_core::Store::open(directory.path().join("force.sqlite3")).unwrap();
        let at = |y, m, d, h, min| {
            Local
                .with_ymd_and_hms(y, m, d, h, min, 0)
                .earliest()
                .unwrap()
                .timestamp()
        };
        for (start, end, expected) in [
            (
                at(2026, 10, 22, 20, 52),
                at(2026, 10, 23, 1, 19),
                "10/22 20:52–10/23 01:19",
            ),
            (
                at(2026, 12, 31, 23, 50),
                at(2027, 1, 1, 0, 10),
                "2026/12/31 23:50–2027/01/01 00:10",
            ),
            (
                at(2026, 10, 22, 9, 0),
                at(2026, 10, 22, 10, 0),
                "09:00–10:00",
            ),
        ] {
            let session = store.start("Time range", 1, start).unwrap();
            let session = store.finish(session.id, end).unwrap();
            assert_eq!(session_times(&session), expected);
        }
    }
}

#[cfg(test)]
mod palette_contrast_tests {
    use super::{
        CHART_AMBER, CHART_BLUE, CHART_BLUE_HISTORY, CHART_BLUE_LIGHT, CHART_BLUE_TEXT, CHART_ROSE,
        CHART_SLATE, CHART_TEAL, CHART_TEAL_DEEP, CHART_TEAL_LIGHT, HABIT_DONE_BOTTOM,
        HABIT_DONE_TOP, HEAT_COLORS, HEAT_L4_ACTIVE, HEAT_L4_HOVER, PAPER, contrast_ratio,
        relative_luminance,
    };

    const CARD_BOTTOM: u32 = 0xf7f8fb;

    #[test]
    fn chart_marks_clear_non_text_contrast_on_white_and_card_bottoms() {
        for color in [
            CHART_BLUE,
            CHART_BLUE_LIGHT,
            CHART_BLUE_HISTORY,
            CHART_TEAL,
            CHART_TEAL_LIGHT,
            CHART_TEAL_DEEP,
            CHART_ROSE,
            CHART_AMBER,
            CHART_SLATE,
        ] {
            assert!(
                contrast_ratio(color, PAPER) >= 3.,
                "chart mark #{color:06x} must reach 3:1 on white"
            );
            assert!(
                contrast_ratio(color, CARD_BOTTOM) >= 3.,
                "chart mark #{color:06x} must stay visible on #f7f8fb"
            );
        }
    }

    #[test]
    fn highest_heat_cell_keeps_white_text_readable_with_a_darker_hover() {
        let level_four = HEAT_COLORS[4];
        assert!(
            contrast_ratio(PAPER, level_four) >= 4.5,
            "L4 white day numbers need 4.5:1 on #{level_four:06x}"
        );
        assert!(
            contrast_ratio(PAPER, HEAT_L4_HOVER) >= 4.5,
            "the L4 hover stop must keep white day numbers readable"
        );
        assert!(
            contrast_ratio(PAPER, HEAT_L4_ACTIVE) >= 4.5,
            "the L4 pressed stop must keep white day numbers readable"
        );
        assert!(
            relative_luminance(HEAT_L4_HOVER) < relative_luminance(level_four),
            "L4 hover must remain darker than the resting cell"
        );
        assert!(
            relative_luminance(HEAT_L4_ACTIVE) < relative_luminance(HEAT_L4_HOVER),
            "L4 press must deepen past hover"
        );
    }

    #[test]
    fn checked_in_habit_pills_keep_white_dates_readable_at_both_stops() {
        for stop in [HABIT_DONE_TOP, HABIT_DONE_BOTTOM] {
            assert!(
                contrast_ratio(PAPER, stop) >= 4.5,
                "white 12px habit date on #{stop:06x} must reach 4.5:1"
            );
            assert!(
                contrast_ratio(CARD_BOTTOM, stop) >= 4.5,
                "white habit date on #{stop:06x} must also stay readable over the card's #f7f8fb"
            );
        }
    }

    #[test]
    fn countdown_status_blue_clears_text_contrast_on_light_cards() {
        assert!(
            contrast_ratio(CHART_BLUE_TEXT, CARD_BOTTOM) >= 4.5,
            "13px countdown status copy needs 4.5:1 on the card's #f7f8fb stop"
        );
        assert!(contrast_ratio(CHART_BLUE_TEXT, PAPER) >= 4.5);
        assert!(
            contrast_ratio(CHART_BLUE, PAPER) >= 3.,
            "the large countdown figure, bell and progress bar may keep CHART_BLUE"
        );
    }
}

#[cfg(test)]
mod class_chart_color_tests {
    use super::{
        CHART_AMBER, CHART_BLUE, CHART_ROSE, CHART_SLATE, CHART_TEAL, class_chart_color_for,
        default_class_chart_color,
    };
    use force_core::TagClass;

    #[test]
    fn unset_classification_colors_map_to_distinct_muted_chart_defaults() {
        assert_eq!(default_class_chart_color(TagClass::Positive), CHART_BLUE);
        assert_eq!(default_class_chart_color(TagClass::Neutral), CHART_TEAL);
        assert_eq!(default_class_chart_color(TagClass::Negative), CHART_ROSE);
        assert_eq!(default_class_chart_color(TagClass::Leisure), CHART_AMBER);
        assert_eq!(default_class_chart_color(TagClass::Legacy), CHART_SLATE);
        for class in [
            TagClass::Positive,
            TagClass::Neutral,
            TagClass::Negative,
            TagClass::Leisure,
            TagClass::Legacy,
        ] {
            assert_eq!(
                class_chart_color_for(class, None),
                default_class_chart_color(class)
            );
            assert_eq!(
                class_chart_color_for(class, Some("")),
                default_class_chart_color(class),
                "an empty override must not erase the chart default"
            );
            assert_eq!(
                class_chart_color_for(class, Some("not-a-colour")),
                default_class_chart_color(class),
                "an unreadable override must fall back to the chart default"
            );
        }
    }

    #[test]
    fn explicit_tag_and_classification_colors_win_over_chart_defaults() {
        assert_eq!(
            class_chart_color_for(TagClass::Positive, Some("#6C9079")),
            0x6c9079
        );
        assert_eq!(
            class_chart_color_for(TagClass::Leisure, Some("#123456")),
            0x123456
        );
        // A custom color may match another class's default hue; it must still
        // resolve to the user's saved value.
        assert_eq!(
            class_chart_color_for(TagClass::Positive, Some("#A78045")),
            0xa78045
        );
    }
}
