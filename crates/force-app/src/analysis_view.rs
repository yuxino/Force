use chrono::Datelike;
use force_core::TagClass;
use gpui::{prelude::*, *};
use gpui_component::{
    Icon, IconName,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    tooltip::Tooltip,
};

use crate::{
    analysis_model::{AnalysisDay, AnalysisPeriod, AnalysisScope},
    model::ForceView,
    view::{
        CHART_BLUE, CHART_BLUE_LIGHT, HOVER, INK, LINE, MUTED, PAPER, PRESSED, SURFACE, button,
        choice_button, compact_time, control_icon, control_label, section_heading,
        surface_gradient, timer_font,
    },
};

const CHART_HEIGHT: f32 = 148.;
const DATE_WIDTH: f32 = 128.;
const FOCUS_WIDTH: f32 = 128.;
const ROW_ACTION_WIDTH: f32 = 24.;
const COLUMN_GAP: f32 = 20.;
const ROW_HEIGHT: f32 = 44.;
const WEEKDAYS: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
const CLASSES: [(TagClass, &str); 5] = [
    (TagClass::Positive, "正向"),
    (TagClass::Neutral, "中性"),
    (TagClass::Negative, "负向"),
    (TagClass::Leisure, "休闲"),
    (TagClass::Legacy, "未分类"),
];

impl ForceView {
    /// macOS-style segmented control shared by the analysis scope and period choices.
    fn analysis_segmented() -> Div {
        div()
            .h(px(32.))
            .p(px(2.))
            .rounded(px(7.))
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(LINE))
            .flex()
            .items_center()
            .gap(px(2.))
    }

    fn analysis_segment_button(
        id: &'static str,
        label: SharedString,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> Button {
        button(id)
            .debug_selector(move || id.into())
            .custom(
                ButtonCustomVariant::new(cx)
                    .color(if selected {
                        rgb(PAPER).into()
                    } else {
                        rgba(0x00000000).into()
                    })
                    .foreground(rgb(if selected { INK } else { MUTED }).into())
                    .border(if selected {
                        rgb(LINE).into()
                    } else {
                        rgba(0x00000000).into()
                    })
                    .hover(rgb(if selected { PAPER } else { HOVER }).into())
                    .active(rgb(PRESSED).into()),
            )
            .h(px(26.))
            .px(px(12.))
            .rounded(px(5.))
            .when(selected, |choice| choice.font_weight(FontWeight::MEDIUM))
            .child(control_label(label, if selected { INK } else { MUTED }))
    }

    pub(crate) fn show_analysis_scope(
        &mut self,
        scope: AnalysisScope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.suspend_life_editor(window, cx);
        self.analysis.scope = scope;
        self.analysis.expanded_day = None;
        self.panel_scroll[3].set_offset(Point::default());
        cx.notify();
    }

    pub(crate) fn analysis_scope_picker(&self, cx: &mut Context<Self>) -> Div {
        Self::analysis_segmented().children(
            [
                (AnalysisScope::Timing, "计时", "analysis-scope-timing"),
                (AnalysisScope::Habits, "坚持", "analysis-scope-habits"),
            ]
            .into_iter()
            .map(|(scope, title, id)| {
                let selected = self.analysis.scope == scope;
                Self::analysis_segment_button(id, title.into(), selected, cx).on_click(cx.listener(
                    move |this, _, window, cx| {
                        this.show_analysis_scope(scope, window, cx);
                    },
                ))
            }),
        )
    }

    fn analysis_period_picker(&self, cx: &mut Context<Self>) -> Div {
        Self::analysis_segmented().children(
            [
                AnalysisPeriod::Week,
                AnalysisPeriod::Month,
                AnalysisPeriod::Quarter,
            ]
            .into_iter()
            .map(|period| {
                let selected = self.analysis.period == period;
                Self::analysis_segment_button(
                    period.key(),
                    format!("近 {} 天", period.days()).into(),
                    selected,
                    cx,
                )
                .on_click(
                    cx.listener(move |this, _, _, cx| this.select_analysis_period(period, cx)),
                )
            }),
        )
    }

    pub(crate) fn analysis_panel(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let timing = self.analysis.scope == AnalysisScope::Timing;
        let content_width = crate::view::shell_content_width(window);
        let range = self
            .analysis
            .days
            .first()
            .zip(self.analysis.days.last())
            .map(|(first, last)| {
                format!(
                    "{} — {}",
                    first.date.format("%Y/%m/%d"),
                    last.date.format("%m/%d")
                )
            })
            .unwrap_or_else(|| "包含今天".to_owned());
        let panel = div()
            .debug_selector(|| "analysis-content".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(24.))
            .child(
                div()
                    .debug_selector(|| "analysis-toolbar".into())
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap(px(12.))
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap(px(12.))
                            .child(self.analysis_scope_picker(cx))
                            .when(timing, |row| {
                                row.child(
                                    div()
                                        .debug_selector(|| "analysis-range".into())
                                        .text_size(px(13.))
                                        .text_color(rgb(MUTED))
                                        .child(range),
                                )
                            }),
                    )
                    .when(timing, |row| row.child(self.analysis_period_picker(cx))),
            );
        if !timing {
            return panel.child(self.life_analysis(cx));
        }
        panel
            .when(self.analysis.error, |body| {
                body.child(
                    div()
                        .debug_selector(|| "analysis-error".into())
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .text_size(px(14.))
                        .child("读取分析失败。已有记录已保留。")
                        .child(
                            button("retry-analysis")
                                .custom(crate::view::quiet_variant(cx))
                                .h(px(32.))
                                .child(control_label("重试", INK))
                                .on_click(cx.listener(|this, _, _, cx| this.refresh_analysis(cx))),
                        ),
                )
            })
            .when(!self.analysis.error, |body| {
                body.child(self.analysis_summary(content_width, cx))
                    .child(self.analysis_chart(content_width, cx))
                    .child(self.analysis_table(content_width, cx))
            })
    }

    fn analysis_summary(&self, content_width: f32, cx: &App) -> Div {
        let column_width = (content_width - 48.) / 3.;
        div()
            .debug_selector(|| "analysis-summary".into())
            .w(px(content_width))
            .flex()
            .gap(px(24.))
            .py(px(18.))
            .border_t_1()
            .border_b_1()
            .border_color(rgb(LINE))
            .children(
                [
                    (
                        "analysis-total-focus",
                        "专注时长",
                        self.analysis.total.focus_seconds,
                    ),
                    (
                        "analysis-average-focus",
                        "日均专注",
                        self.analysis.average_focus_seconds(),
                    ),
                    (
                        "analysis-total-investment",
                        "计时投入",
                        self.analysis.total.task_seconds,
                    ),
                ]
                .into_iter()
                .map(|(id, title, seconds)| {
                    let hint = match id {
                        "analysis-total-focus" => "同一时段只计算一次专注，暂停和休息不计入。",
                        "analysis-average-focus" => "专注总时长除以所选天数，包含没有计时的日子。",
                        _ => "按记录累加投入，并行任务分别计算。",
                    };
                    div()
                        .id(id)
                        .tooltip(move |window, cx| Tooltip::new(hint).build(window, cx))
                        .debug_selector(move || id.into())
                        .w(px(column_width))
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(title))
                        .child(
                            div()
                                .font(timer_font(cx))
                                .text_size(px(24.))
                                .font_weight(if id == "analysis-total-focus" {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .line_height(relative(1.2))
                                .child(compact_time(seconds)),
                        )
                }),
            )
    }

    pub(crate) fn analysis_class_color(&self, class: TagClass) -> u32 {
        analysis_class_color_for(class, self.classification.colors.color(class))
    }

    fn analysis_legend(&self) -> Div {
        div()
            .debug_selector(|| "analysis-class-legend".into())
            .flex()
            .items_center()
            .justify_end()
            .gap(px(16.))
            .text_size(px(12.))
            .text_color(rgb(MUTED))
            .children(CLASSES.into_iter().map(|(class, label)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .size(px(7.))
                            .rounded_full()
                            .bg(rgb(self.analysis_class_color(class))),
                    )
                    .child(label)
            }))
    }

    fn analysis_chart(&self, content_width: f32, cx: &mut Context<Self>) -> Div {
        let day_count = self.analysis.days.len().max(1) as f32;
        let slot_width = ((content_width - 60. - (day_count - 1.) * 2.) / day_count).max(1.);
        let peak = self
            .analysis
            .days
            .iter()
            .map(|day| day.values.focus_seconds)
            .max()
            .unwrap_or(0);
        let scale = chart_ceiling(peak);
        let labels: Vec<_> = [
            0,
            self.analysis.days.len().saturating_sub(1) / 2,
            self.analysis.days.len().saturating_sub(1),
        ]
        .into_iter()
        .filter_map(|index| self.analysis.days.get(index))
        .map(|day| day.date.format("%-m/%-d").to_string())
        .collect();
        div()
            .debug_selector(|| "analysis-trend".into())
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section_heading("专注趋势"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child("点击查看当日记录"),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .gap(px(12.))
                    .child(
                        div()
                            .w(px(48.))
                            .flex_shrink_0()
                            .h(px(CHART_HEIGHT))
                            .flex()
                            .flex_col()
                            .justify_between()
                            .text_size(px(11.))
                            .text_color(rgb(MUTED))
                            .text_align(TextAlign::Right)
                            .child(short_axis(scale))
                            .child(short_axis(scale / 2))
                            .child("0"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                div()
                                    .debug_selector(|| "analysis-chart-plot".into())
                                    .relative()
                                    .w_full()
                                    .h(px(CHART_HEIGHT))
                                    .border_b_1()
                                    .border_color(rgb(LINE))
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .top_0()
                                            .w_full()
                                            .h(px(1.))
                                            .bg(rgb(LINE)),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .top(px(CHART_HEIGHT / 2.))
                                            .w_full()
                                            .h(px(1.))
                                            .bg(rgb(LINE)),
                                    )
                                    .child(
                                        div()
                                            .relative()
                                            .size_full()
                                            .flex()
                                            .items_end()
                                            .gap(px(2.))
                                            .children(self.analysis.days.iter().map(|day| {
                                                let date = day.date;
                                                let seconds = day.values.focus_seconds;
                                                let height = if seconds > 0 {
                                                    (CHART_HEIGHT
                                                        * (seconds as f64 / scale as f64) as f32)
                                                        .max(2.)
                                                } else {
                                                    0.
                                                };
                                                let tooltip = format!(
                                                    "{} · 专注 {}",
                                                    date.format("%Y年%-m月%-d日"),
                                                    table_duration(seconds)
                                                );
                                                button(SharedString::from(format!(
                                                    "analysis-bar-{date}"
                                                )))
                                                .debug_selector(move || {
                                                    format!("analysis-bar-{date}")
                                                })
                                                .custom(crate::view::quiet_variant(cx))
                                                .w(px(slot_width))
                                                .h(px(CHART_HEIGHT))
                                                .p_0()
                                                .border_0()
                                                .rounded(px(2.))
                                                // The daily rows below expose the same
                                                // destinations in the keyboard tab order.
                                                .tab_stop(false)
                                                .tooltip(format!("{tooltip} · 查看记录"))
                                                .child(
                                                    div()
                                                        .w(px(slot_width))
                                                        .h(px(CHART_HEIGHT))
                                                        .flex()
                                                        .items_end()
                                                        .justify_center()
                                                        .child(
                                                            div()
                                                                .w(px(slot_width.min(28.)))
                                                                .h(px(height))
                                                                .bg(surface_gradient(
                                                                    CHART_BLUE_LIGHT,
                                                                    CHART_BLUE,
                                                                    180.,
                                                                )),
                                                        ),
                                                )
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.open_analysis_day(date, window, cx)
                                                    },
                                                ))
                                            })),
                                    )
                                    .when(peak == 0, |plot| {
                                        plot.child(
                                            div()
                                                .absolute()
                                                .inset_0()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_size(px(13.))
                                                .text_color(rgb(MUTED))
                                                .child("这段时间还没有专注计时"),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_size(px(12.))
                                    .text_color(rgb(MUTED))
                                    .children(labels),
                            ),
                    ),
            )
    }

    fn analysis_table(&self, content_width: f32, cx: &mut Context<Self>) -> Div {
        let composition_width =
            (content_width - DATE_WIDTH - FOCUS_WIDTH - ROW_ACTION_WIDTH - COLUMN_GAP * 3.)
                .max(80.);
        div()
            .debug_selector(|| "analysis-table".into())
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .mb(px(12.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.))
                    .child(section_heading("每日明细"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(MUTED))
                                    .child("点击一天展开分类"),
                            )
                            .child(
                                choice_button(
                                    "analysis-help",
                                    self.analysis.help_open,
                                    SURFACE,
                                    cx,
                                )
                                .debug_selector(|| "analysis-help".into())
                                .size(px(24.))
                                .icon(control_icon(
                                    Icon::new(IconName::Info).size(px(13.)),
                                    MUTED,
                                ))
                                .tooltip("统计说明")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.analysis.help_open = !this.analysis.help_open;
                                    cx.notify();
                                })),
                            ),
                    ),
            )
            .when(self.analysis.help_open, |table| {
                table.child(
                    div()
                        .debug_selector(|| "analysis-help-text".into())
                        .mb(px(12.))
                        .pl(px(12.))
                        .border_l_2()
                        .border_color(rgb(LINE))
                        .text_size(px(13.))
                        .text_color(rgb(MUTED))
                        .whitespace_normal()
                        .child("专注合并正向、负向及未分类的专注时段，暂停和休息不计入。分类与计时投入按每条记录累加，重叠记录分别计入；日均包含没有计时的日期。跨日按当地日期拆分，随手记不计时。"),
                )
            })
            .child(
                div()
                    .debug_selector(|| "analysis-table-header".into())
                    .w(px(content_width))
                    .h(px(36.))
                    .flex()
                    .items_center()
                    .gap(px(COLUMN_GAP))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .child(
                        div()
                            .debug_selector(|| "analysis-header-date".into())
                            .w(px(DATE_WIDTH))
                            .flex_shrink_0()
                            .child("日期"),
                    )
                    .child(
                        div()
                            .debug_selector(|| "analysis-header-focus".into())
                            .w(px(FOCUS_WIDTH))
                            .flex_shrink_0()
                            .text_align(TextAlign::Right)
                            .child("专注"),
                    )
                    .child(
                        div()
                            .debug_selector(|| "analysis-header-composition".into())
                            .w(px(composition_width))
                            .flex_shrink_0()
                            .child("投入构成"),
                    )
                    .child(
                        div()
                            .debug_selector(|| "analysis-header-arrow".into())
                            .w(px(ROW_ACTION_WIDTH))
                            .flex_shrink_0(),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "analysis-table-legend".into())
                    .w(px(content_width))
                    .pt(px(8.))
                    .child(self.analysis_legend()),
            )
            .children(self.analysis.days.iter().rev().map(|day| {
                self.analysis_day_row(day, content_width, composition_width, cx)
            }))
    }

    fn analysis_day_row(
        &self,
        day: &AnalysisDay,
        content_width: f32,
        composition_width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let date = day.date;
        let open = self.analysis.expanded_day == Some(date);
        let today = self.analysis.loaded_day == Some(date);
        let investment_seconds = day.values.task_seconds;
        let weekday = WEEKDAYS[date.weekday().num_days_from_monday() as usize];
        let bar = div()
            .w(px(composition_width))
            .h(px(5.))
            .flex()
            .overflow_hidden()
            .rounded(px(2.))
            .bg(rgb(SURFACE))
            .children(CLASSES.into_iter().filter_map(|(class, _)| {
                let seconds = day.values.class_seconds(class).max(0);
                if seconds == 0 || investment_seconds <= 0 {
                    return None;
                }
                Some(
                    div()
                        .w(px(
                            composition_width * seconds as f32 / investment_seconds as f32
                        ))
                        .h_full()
                        .flex_shrink_0()
                        .bg(rgb(self.analysis_class_color(class))),
                )
            }));
        div()
            .w(px(content_width))
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(rgb(LINE))
            .child(
                button(SharedString::from(format!("analysis-day-{date}")))
                    .debug_selector(move || format!("analysis-day-{date}"))
                    .custom(crate::view::quiet_variant(cx))
                    .w_full()
                    .h(px(ROW_HEIGHT))
                    .p_0()
                    .rounded(px(0.))
                    .border_0()
                    .tooltip(if open {
                        format!("{} · 收起分类", date.format("%Y年%-m月%-d日"))
                    } else {
                        format!("{} · 展开分类", date.format("%Y年%-m月%-d日"))
                    })
                    .child(
                        div()
                            .debug_selector(move || format!("analysis-day-content-{date}"))
                            .w(px(content_width))
                            .h(px(ROW_HEIGHT))
                            .flex()
                            .items_center()
                            .gap(px(COLUMN_GAP))
                            .child(
                                div()
                                    .debug_selector(move || format!("analysis-day-date-{date}"))
                                    .w(px(DATE_WIDTH))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .when(today, |cell| {
                                        cell.child(
                                            div()
                                                .h(px(18.))
                                                .px(px(5.))
                                                .rounded(px(3.))
                                                .bg(rgb(SURFACE))
                                                .text_size(px(10.))
                                                .text_color(rgb(MUTED))
                                                .child("今天"),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(rgb(INK))
                                            .whitespace_nowrap()
                                            .child(date.format("%-m月%-d日").to_string()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(rgb(MUTED))
                                            .whitespace_nowrap()
                                            .child(weekday),
                                    ),
                            )
                            .child(
                                div()
                                    .debug_selector(move || format!("analysis-day-focus-{date}"))
                                    .w(px(FOCUS_WIDTH))
                                    .flex_shrink_0()
                                    .text_align(TextAlign::Right)
                                    .font(timer_font(cx))
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(INK))
                                    .whitespace_nowrap()
                                    .child(analysis_day_focus(day)),
                            )
                            .child(
                                div()
                                    .debug_selector(move || {
                                        format!("analysis-day-composition-{date}")
                                    })
                                    .w(px(composition_width))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .child(bar),
                            )
                            .child(
                                div()
                                    .debug_selector(move || format!("analysis-day-arrow-{date}"))
                                    .w(px(ROW_ACTION_WIDTH))
                                    .flex_shrink_0()
                                    .flex()
                                    .justify_end()
                                    .child(control_icon(
                                        Icon::new(if open {
                                            IconName::ChevronDown
                                        } else {
                                            IconName::ChevronRight
                                        })
                                        .size(px(12.)),
                                        MUTED,
                                    )),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_analysis_day(date, cx);
                    })),
            )
            .when(open, |row| {
                row.child(self.analysis_day_details(day, content_width, cx))
            })
    }

    fn analysis_day_details(
        &self,
        day: &AnalysisDay,
        content_width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let date = day.date;
        div()
            .debug_selector(move || format!("analysis-day-details-{date}"))
            .w(px(content_width))
            .flex()
            .flex_col()
            .gap(px(12.))
            .pt(px(2.))
            .pb(px(16.))
            .child(
                div().w_full().flex().items_start().gap(px(16.)).children(
                    CLASSES
                        .into_iter()
                        .enumerate()
                        .map(|(index, (class, label))| {
                            let seconds = day.values.class_seconds(class);
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.))
                                        .child(
                                            div()
                                                .size(px(7.))
                                                .rounded_full()
                                                .bg(rgb(self.analysis_class_color(class))),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(rgb(MUTED))
                                                .child(label),
                                        ),
                                )
                                .child(
                                    div()
                                        .debug_selector(move || {
                                            format!("analysis-day-class-{index}-{date}")
                                        })
                                        .font(timer_font(cx))
                                        .text_size(px(12.))
                                        .text_color(rgb(INK))
                                        .whitespace_nowrap()
                                        .child(if seconds == 0 {
                                            "—".to_owned()
                                        } else {
                                            table_duration(seconds)
                                        }),
                                )
                        }),
                ),
            )
            .child(
                button(SharedString::from(format!("analysis-day-open-{date}")))
                    .debug_selector(move || format!("analysis-day-open-{date}"))
                    .custom(crate::view::quiet_variant(cx))
                    .h(px(28.))
                    .px(px(6.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(control_label("查看当天记录", INK))
                            .child(control_icon(
                                Icon::new(IconName::ArrowRight).size(px(12.)),
                                MUTED,
                            )),
                    )
                    .tooltip(format!("打开 {} 的记录", date.format("%Y年%-m月%-d日")))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_analysis_day(date, window, cx);
                    })),
            )
    }
}

pub(crate) fn analysis_day_focus(day: &AnalysisDay) -> String {
    table_duration(day.values.focus_seconds)
}

pub(crate) fn table_duration(seconds: i64) -> String {
    let seconds = seconds.max(0);
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn short_axis(seconds: i64) -> String {
    if seconds >= 3600 {
        let hours = seconds as f64 / 3600.;
        if seconds % 3600 == 0 {
            format!("{hours:.0} 时")
        } else {
            format!("{hours:.1} 时")
        }
    } else if seconds >= 60 {
        format!("{} 分", seconds / 60)
    } else {
        format!("{seconds} 秒")
    }
}

fn chart_ceiling(peak: i64) -> i64 {
    let unit = if peak > 3600 { 3600 } else { 600 };
    peak.max(1).saturating_add(unit - 1) / unit * unit
}

/// Resolve an analysis class colour once for every surface: an explicit user
/// colour wins, while an unset or unreadable value falls back to the muted
/// chart defaults.
pub(crate) fn analysis_class_color_for(class: TagClass, custom: Option<&str>) -> u32 {
    crate::view::class_chart_color_for(class, custom)
}

#[cfg(test)]
mod chart_palette_tests {
    use super::analysis_class_color_for;
    use crate::view::{PAPER, contrast_ratio, default_class_chart_color};
    use force_core::TagClass;

    #[test]
    fn unset_classification_colors_fall_back_to_distinct_muted_chart_colors() {
        let colors = [
            default_class_chart_color(TagClass::Positive),
            default_class_chart_color(TagClass::Neutral),
            default_class_chart_color(TagClass::Negative),
            default_class_chart_color(TagClass::Leisure),
            default_class_chart_color(TagClass::Legacy),
        ];
        let mut unique = colors.to_vec();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), colors.len());
        for color in colors {
            let (r, g, b) = ((color >> 16) & 0xff, (color >> 8) & 0xff, color & 0xff);
            let spread = r.max(g).max(b) - r.min(g).min(b);
            assert!(spread > 0, "chart color #{color:06x} should not be gray");
            assert!(spread < 100, "chart color #{color:06x} should stay muted");
            assert!(
                contrast_ratio(color, PAPER) >= 3.,
                "default class chart color #{color:06x} needs 3:1 on white"
            );
        }
    }

    #[test]
    fn custom_class_color_wins_and_unset_or_invalid_colors_fall_back_to_defaults() {
        for class in [
            TagClass::Positive,
            TagClass::Neutral,
            TagClass::Negative,
            TagClass::Leisure,
            TagClass::Legacy,
        ] {
            assert_eq!(
                analysis_class_color_for(class, None),
                default_class_chart_color(class)
            );
            assert_eq!(
                analysis_class_color_for(class, Some("not-a-colour")),
                default_class_chart_color(class)
            );
        }
        assert_eq!(
            analysis_class_color_for(TagClass::Positive, Some("#6C9079")),
            0x6c9079
        );
        assert_eq!(
            analysis_class_color_for(TagClass::Leisure, Some("#123456")),
            0x123456
        );
    }
}
