//! Unified macOS Calendar-inspired Day / Week / Month / Year views with
//! drag-to-select time recording on Day and Week timelines.

use chrono::{Datelike, Local, NaiveDate, TimeZone, Timelike};
use force_core::{PlanEntry, Session, TagKind};
use gpui::{prelude::*, *};
use gpui_component::{
    IconName,
    button::{ButtonCustomVariant, ButtonVariants},
    scroll::{Scrollbar, ScrollbarShow},
};

use crate::{
    calendar_timeline::{
        CalendarScale, MonthBatchKind, TimelineStep, activity_summaries_for_day, format_time_range,
        slot_bounds, slot_selectable_bounds, week_dates,
    },
    label::single_line,
    model::{ForceView, day_bounds},
    settings_view::{tag_color_rgb, tag_text_color},
    view::{
        CHROME, CONTROL_LINE, DESTRUCTIVE, HOVER, INK, LINE, MUTED, PAPER, PRESSED, SURFACE,
        action_icon, button, choice_button, clock, compact_time, control_icon, control_label,
        field, outlined_button, quiet_variant, section_heading, session_times, short_time,
        timer_font,
    },
};

const DAY_HOUR_HEIGHT: f32 = 60.;
const WEEK_HOUR_HEIGHT: f32 = 52.;
const TIME_GUTTER: f32 = 48.;
const DAY_SIDEBAR_WIDTH: f32 = 276.;
const MIN_EVENT_HEIGHT: f32 = 22.;
const DEFAULT_BLOCK_RGB: u32 = 0x787878;
const WEEKDAYS: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
const WEEKDAYS_FULL: [&str; 7] = [
    "星期一",
    "星期二",
    "星期三",
    "星期四",
    "星期五",
    "星期六",
    "星期日",
];
const WEEKDAYS_SHORT: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];
const HEAT_COLORS: [u32; 5] = [PAPER, 0xf2f2f2, 0xe0e0e0, 0xc2c2c2, 0x525252];
const WEEKEND_TEXT: u32 = 0x8a8a8a;
const FUTURE_DAY_TEXT: u32 = 0xc4c4c4;

fn blend_with_paper(color: u32, ratio: f32) -> u32 {
    let r = ((color >> 16) & 0xff) as f32;
    let g = ((color >> 8) & 0xff) as f32;
    let b = (color & 0xff) as f32;
    let mix = |channel: f32| -> u32 {
        (channel * ratio + 255. * (1. - ratio))
            .round()
            .clamp(0., 255.) as u32
    };
    (mix(r) << 16) | (mix(g) << 8) | mix(b)
}

fn heat_level(seconds: i64) -> usize {
    if seconds <= 0 {
        0
    } else if seconds < 60 * 60 {
        1
    } else if seconds < 3 * 60 * 60 {
        2
    } else if seconds < 6 * 60 * 60 {
        3
    } else {
        4
    }
}

fn minute_clock(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

fn timestamp_clock_label(timestamp: i64) -> String {
    Local.timestamp_opt(timestamp, 0).single().map_or_else(
        || "--:--".to_owned(),
        |time| time.format("%H:%M").to_string(),
    )
}

fn local_clock_minute(date: NaiveDate, timestamp: i64) -> f32 {
    let (day_start, day_end) = day_bounds(date);
    if timestamp <= day_start {
        return 0.;
    }
    if timestamp >= day_end {
        return 1440.;
    }
    let span = (day_end - day_start).max(1) as f32;
    ((timestamp - day_start) as f32 / span * 1440.).clamp(0., 1440.)
}

#[derive(Clone, Copy)]
enum TimelineTarget {
    Record(i64),
    Plan(i64),
    Completion(i64),
    Moment(i64),
}

struct TimelineBlock {
    target: TimelineTarget,
    title: String,
    subtitle: String,
    tooltip: String,
    start: f32,
    end: f32,
    color: Option<String>,
    actual: bool,
    selected: bool,
    lane: usize,
    lane_count: usize,
}

impl TimelineBlock {
    fn visual_start(&self, hour_height: f32) -> f32 {
        if matches!(self.target, TimelineTarget::Moment(_)) {
            self.start - MIN_EVENT_HEIGHT / hour_height * 30.
        } else {
            self.start
        }
    }

    fn visual_end(&self, hour_height: f32) -> f32 {
        if matches!(self.target, TimelineTarget::Moment(_)) {
            self.start + MIN_EVENT_HEIGHT / hour_height * 30.
        } else {
            self.end
                .max(self.start + MIN_EVENT_HEIGHT / hour_height * 60.)
        }
    }
}

fn layout_lanes(blocks: &mut [TimelineBlock], hour_height: f32) -> usize {
    blocks.sort_by(|a, b| {
        a.visual_start(hour_height)
            .total_cmp(&b.visual_start(hour_height))
            .then_with(|| {
                a.visual_end(hour_height)
                    .total_cmp(&b.visual_end(hour_height))
            })
    });
    let mut group_start = 0;
    let mut max_lanes = 1;
    while group_start < blocks.len() {
        let mut group_end = group_start;
        let mut furthest_end = f32::NEG_INFINITY;
        let mut lane_ends: Vec<f32> = Vec::new();
        while let Some(block) = blocks.get_mut(group_end) {
            let visible_start = block.visual_start(hour_height);
            if group_end > group_start && visible_start >= furthest_end {
                break;
            }
            let visible_end = block.visual_end(hour_height);
            let lane = lane_ends
                .iter()
                .position(|end| *end <= visible_start)
                .unwrap_or(lane_ends.len());
            if lane == lane_ends.len() {
                lane_ends.push(visible_end);
            } else {
                lane_ends[lane] = visible_end;
            }
            block.lane = lane;
            furthest_end = furthest_end.max(visible_end);
            group_end += 1;
        }
        let lane_count = lane_ends.len().max(1);
        max_lanes = max_lanes.max(lane_count);
        for block in &mut blocks[group_start..group_end] {
            block.lane_count = lane_count;
        }
        group_start = group_end;
    }
    max_lanes
}

impl ForceView {
    /// Unified Apple Calendar-style toolbar shared across Day, Week, Month and Year views.
    pub(crate) fn calendar_toolbar(&self, cx: &mut Context<Self>) -> Div {
        let scale = self.effective_scale();
        let today = Local::now().date_naive();
        let (title, subtitle) = match scale {
            CalendarScale::Day => {
                let date = self.agenda.date;
                let weekday = WEEKDAYS_FULL[date.weekday().num_days_from_monday() as usize];
                let title = if date == today {
                    "今天".to_owned()
                } else if date.year() == today.year() {
                    date.format("%-m月%-d日").to_string()
                } else {
                    date.format("%Y年%-m月%-d日").to_string()
                };
                let focus = if self.agenda.stats.focus_seconds > 0 {
                    format!(" · 专注 {}", compact_time(self.agenda.stats.focus_seconds))
                } else {
                    String::new()
                };
                let date_desc = if date == today {
                    format!("{} {weekday}{focus}", date.format("%-m月%-d日"))
                } else {
                    format!("{weekday}{focus}")
                };
                (title, date_desc)
            }
            CalendarScale::Week => {
                let days = week_dates(self.calendar.week_start);
                let title = days[0].format("%Y年%-m月").to_string();
                let range = if days[0].month() == days[6].month() {
                    format!("{} – {}日", days[0].format("%-m月%-d日"), days[6].day())
                } else {
                    format!(
                        "{} – {}",
                        days[0].format("%-m月%-d日"),
                        days[6].format("%-m月%-d日")
                    )
                };
                let week_total: i64 = self.calendar.week_day_totals.iter().sum();
                let subtitle = if week_total > 0 {
                    format!("{range} · 专注 {}", compact_time(week_total))
                } else {
                    range
                };
                (title, subtitle)
            }
            CalendarScale::Month => (
                self.agenda.month.format("%Y年%-m月").to_string(),
                String::new(),
            ),
            CalendarScale::Year => {
                let subtitle = if self.calendar.year_total_seconds > 0 {
                    format!(
                        "专注 {} · {} 天",
                        compact_time(self.calendar.year_total_seconds),
                        self.calendar.year_active_days
                    )
                } else {
                    String::new()
                };
                (format!("{}年", self.calendar.year), subtitle)
            }
        };

        let (prev_tip, next_tip) = match scale {
            CalendarScale::Day => ("前一天", "后一天"),
            CalendarScale::Week => ("上一周", "下一周"),
            CalendarScale::Month => ("上个月", "下个月"),
            CalendarScale::Year => ("上一年", "下一年"),
        };

        div()
            .debug_selector(|| "agenda-overview-header".into())
            .h(px(40.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap(px(10.))
                    .child(
                        div()
                            .debug_selector(|| "calendar-toolbar-title".into())
                            .flex_shrink_0()
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(INK))
                            .child(title),
                    )
                    .when(!subtitle.is_empty(), |row| {
                        row.child(
                            div()
                                .min_w_0()
                                .text_size(px(13.))
                                .text_color(rgb(MUTED))
                                .child(subtitle),
                        )
                    }),
            )
            .child(
                div()
                    .debug_selector(|| "calendar-scale-picker".into())
                    .flex_shrink_0()
                    .h(px(32.))
                    .p(px(2.))
                    .rounded(px(7.))
                    .bg(rgb(SURFACE))
                    .border_1()
                    .border_color(rgb(LINE))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .children(
                        [
                            (CalendarScale::Day, "日", "calendar-scale-day"),
                            (CalendarScale::Week, "周", "calendar-scale-week"),
                            (CalendarScale::Month, "月", "calendar-scale-month"),
                            (CalendarScale::Year, "年", "calendar-scale-year"),
                        ]
                        .into_iter()
                        .map(|(option, label, id)| {
                            let active = scale == option;
                            button(id)
                                .debug_selector(move || id.into())
                                .custom(
                                    ButtonCustomVariant::new(cx)
                                        .color(if active {
                                            rgb(PAPER).into()
                                        } else {
                                            rgba(0x00000000).into()
                                        })
                                        .foreground(rgb(if active { INK } else { MUTED }).into())
                                        .border(if active {
                                            rgb(LINE).into()
                                        } else {
                                            rgba(0x00000000).into()
                                        })
                                        .hover(rgb(if active { PAPER } else { HOVER }).into())
                                        .active(rgb(PRESSED).into()),
                                )
                                .h(px(26.))
                                .px(px(14.))
                                .rounded(px(5.))
                                .when(active, |b| b.font_weight(FontWeight::MEDIUM))
                                .child(control_label(label, if active { INK } else { MUTED }))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.set_calendar_scale(option, window, cx);
                                }))
                        }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(6.))
                    .when(
                        matches!(scale, CalendarScale::Day | CalendarScale::Week),
                        |row| {
                            row.child(
                                div().flex().items_center().gap(px(2.)).children(
                                    [TimelineStep::HalfHour, TimelineStep::QuarterHour]
                                        .into_iter()
                                        .map(|option| {
                                            let selected = self.calendar.step == option;
                                            let id = match option {
                                                TimelineStep::HalfHour => "timeline-step-30",
                                                TimelineStep::QuarterHour => "timeline-step-15",
                                            };
                                            choice_button(id, selected, SURFACE, cx)
                                                .debug_selector(move || id.into())
                                                .h(px(28.))
                                                .px(px(7.))
                                                .tooltip(format!(
                                                    "拖动吸附粒度：{} 分钟",
                                                    option.minutes()
                                                ))
                                                .child(control_label(
                                                    option.label(),
                                                    if selected { INK } else { MUTED },
                                                ))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_timeline_step(option, cx);
                                                }))
                                        }),
                                ),
                            )
                        },
                    )
                    .when(self.agenda_has_suspended_draft(cx), |row| {
                        row.child(
                            button("agenda-resume-draft")
                                .debug_selector(|| "agenda-resume-draft".into())
                                .custom(quiet_variant(cx))
                                .h(px(30.))
                                .px(px(8.))
                                .child(control_label("继续草稿", MUTED))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.resume_agenda_draft(window, cx);
                                })),
                        )
                    })
                    .when_some(self.strip_session(), |row, session| {
                        let id = session.id;
                        row.child(
                            button("agenda-overview-timer")
                                .debug_selector(|| "agenda-overview-timer".into())
                                .custom(quiet_variant(cx))
                                .h(px(30.))
                                .px(px(8.))
                                .tooltip(format!("返回计时：{}", session.title))
                                .child(control_label("返回计时", INK))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.select_session(id, window, cx);
                                })),
                        )
                    })
                    .child(
                        div()
                            .h(px(30.))
                            .rounded(px(7.))
                            .border_1()
                            .border_color(rgb(LINE))
                            .bg(rgb(PAPER))
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .child(
                                button("agenda-overview-previous")
                                    .debug_selector(|| "agenda-overview-previous".into())
                                    .custom(quiet_variant(cx))
                                    .size(px(28.))
                                    .rounded(px(0.))
                                    .icon(control_icon(IconName::ChevronLeft, INK))
                                    .tooltip(prev_tip)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.step_calendar(-1, window, cx);
                                    })),
                            )
                            .child(div().w(px(1.)).h(px(14.)).bg(rgb(LINE)))
                            .child(
                                button("agenda-overview-today")
                                    .debug_selector(|| "agenda-overview-today".into())
                                    .custom(quiet_variant(cx))
                                    .h(px(28.))
                                    .px(px(10.))
                                    .rounded(px(0.))
                                    .child(control_label("今天", INK))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.jump_calendar_today(window, cx);
                                    })),
                            )
                            .child(div().w(px(1.)).h(px(14.)).bg(rgb(LINE)))
                            .child(
                                button("agenda-overview-next")
                                    .debug_selector(|| "agenda-overview-next".into())
                                    .custom(quiet_variant(cx))
                                    .size(px(28.))
                                    .rounded(px(0.))
                                    .icon(control_icon(IconName::ChevronRight, INK))
                                    .tooltip(next_tip)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.step_calendar(1, window, cx);
                                    })),
                            ),
                    ),
            )
    }

    pub(crate) fn calendar_day_view(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if !self.agenda.editor_visible
            && let Some(minute) = self.agenda.calendar_scroll_target.take()
        {
            let scroll = self.agenda.calendar_scroll.clone();
            window.on_next_frame(move |window, _| {
                scroll.set_offset(point(
                    px(0.),
                    px(-f32::from(minute) / 60. * DAY_HOUR_HEIGHT),
                ));
                window.refresh();
            });
        }
        let wide = window.viewport_size().width >= px(880.);
        let content_width = (f32::from(window.viewport_size().width).min(1200.) - 56.).max(400.);
        let timeline_width = if wide {
            (content_width - DAY_SIDEBAR_WIDTH - 24.).max(320.)
        } else {
            content_width
        };
        let date = self.agenda.date;
        let selected_range = self
            .calendar
            .selection
            .filter(|sel| !sel.dragging && sel.date == date)
            .and_then(|_| self.calendar.selected_timestamps(self.now));
        let sidebar_range = self
            .calendar
            .selected_timestamps(self.now)
            .filter(|(sel_date, _, _)| *sel_date == date);

        div()
            .debug_selector(|| "manager-content".into())
            .flex_1()
            .min_h_0()
            .w_full()
            .max_w(px(1200.))
            .mx_auto()
            .px(px(28.))
            .py(px(20.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(self.calendar_toolbar(cx))
            .when(self.storage_failed, |body| {
                body.child(self.storage_notice(cx))
            })
            .when(!self.storage_failed, |body| {
                body.child(
                    div()
                        .debug_selector(|| "calendar-day-body".into())
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .flex()
                        .when(!wide, |layout| layout.flex_col())
                        .gap(px(20.))
                        .child(self.day_timeline_canvas(date, timeline_width, cx))
                        .when(wide, |layout| {
                            layout.child(self.day_inspector_sidebar(date, sidebar_range, cx))
                        })
                        .when(!wide && selected_range.is_none(), |layout| {
                            layout.when_some(self.agenda_selected_detail(cx), |l, detail| {
                                l.child(detail)
                            })
                        }),
                )
            })
            .when(!wide, |body| {
                body.when_some(selected_range, |body, (sel_date, start, end)| {
                    body.child(self.timeline_quick_record_dialog(sel_date, start, end, window, cx))
                })
            })
    }

    fn day_timeline_canvas(&self, date: NaiveDate, width: f32, cx: &mut Context<Self>) -> Div {
        let step = self.calendar.step;
        let slots_per_hour = step.slots_per_hour();
        let slot_height = DAY_HOUR_HEIGHT / slots_per_hour as f32;
        let now_local = Local.timestamp_opt(self.now, 0).single();
        let current_minute = now_local
            .filter(|t| t.date_naive() == date)
            .map(|t| t.hour() as f32 * 60. + t.minute() as f32 + t.second() as f32 / 60.);

        let mut blocks = self.day_timeline_blocks(
            date,
            &self.agenda.records,
            &self.agenda.plans,
            &self.agenda.day_moments,
            &self.agenda_unplanned_completions(),
            self.agenda.selected_record,
            self.agenda.selected_plan,
            self.agenda.selected_completion,
        );
        let max_lanes = layout_lanes(&mut blocks, DAY_HOUR_HEIGHT);
        let canvas_width = width.max(TIME_GUTTER + max_lanes as f32 * 140.);

        let selection_overlay = self
            .calendar
            .selection
            .filter(|sel| sel.date == date)
            .and_then(|sel| {
                let (first, last) = sel.slot_range();
                let (start_ts, _) = slot_bounds(date, first, step);
                let (_, raw_end) = slot_bounds(date, last, step);
                let end_ts = raw_end.min(self.now);
                (end_ts > start_ts).then(|| {
                    let start_min = local_clock_minute(date, start_ts);
                    let end_min = local_clock_minute(date, end_ts);
                    (start_ts, end_ts, start_min, end_min)
                })
            });

        div()
            .debug_selector(|| "agenda-day-viewport".into())
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .border_1()
            .border_color(rgb(LINE))
            .rounded(px(8.))
            .bg(rgb(PAPER))
            .overflow_hidden()
            .child(
                div()
                    .id("agenda-day-scroll")
                    .debug_selector(|| "agenda-day-grid".into())
                    .size_full()
                    .overflow_y_scroll()
                    .overflow_x_scroll()
                    .track_scroll(&self.agenda.calendar_scroll)
                    .child(
                        div()
                            .id("day-timeline-canvas")
                            .debug_selector(|| "agenda-time-canvas".into())
                            .relative()
                            .w(px(canvas_width))
                            .h(px(24. * DAY_HOUR_HEIGHT + 16.))
                            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                                if this.calendar.selection.is_some_and(|s| s.dragging)
                                    && !event.dragging()
                                {
                                    this.finish_timeline_drag(cx);
                                }
                            }))
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.finish_timeline_drag(cx)),
                            )
                            .on_mouse_up_out(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.finish_timeline_drag(cx)),
                            )
                            // Left hour labels
                            .children((0..24).map(|hour| {
                                div()
                                    .absolute()
                                    .top(px(hour as f32 * DAY_HOUR_HEIGHT + 2.))
                                    .left_0()
                                    .w(px(TIME_GUTTER - 8.))
                                    .text_right()
                                    .font(timer_font(cx))
                                    .text_size(px(11.))
                                    .text_color(rgb(MUTED))
                                    .child(format!("{hour:02}:00"))
                            }))
                            // Interactive draggable time slots
                            .child({
                                let view = cx.entity().downgrade();
                                div()
                                    .absolute()
                                    .top(px(8.))
                                    .left(px(TIME_GUTTER))
                                    .right_0()
                                    .h(px(24. * DAY_HOUR_HEIGHT))
                                    .border_l_1()
                                    .border_color(rgb(LINE))
                                    .child(
                                        canvas(
                                            move |bounds, _, cx| {
                                                let _ = view.update(cx, |this, _| {
                                                    this.calendar.day_slots_bounds = Some(bounds);
                                                });
                                            },
                                            |_, _, _, _| {},
                                        )
                                        .absolute()
                                        .inset_0()
                                        .size_full(),
                                    )
                                    .children((0..step.slot_count()).map(|slot| {
                                        let selectable =
                                            slot_selectable_bounds(date, slot, step, self.now)
                                                .is_some();
                                        let is_hour = slot.is_multiple_of(slots_per_hour);
                                        div()
                                            .id(("day-slot", slot))
                                            .debug_selector(move || format!("day-slot-{slot}"))
                                            .w_full()
                                            .h(px(slot_height))
                                            .border_t_1()
                                            .border_color(rgb(if is_hour {
                                                LINE
                                            } else {
                                                0xf4f4f4
                                            }))
                                            .bg(rgb(if selectable { PAPER } else { CHROME }))
                                            .when(selectable, |cell| {
                                                cell.cursor_pointer()
                                                    .hover(|s| s.bg(rgb(SURFACE)))
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(
                                                            move |this,
                                                                  event: &MouseDownEvent,
                                                                  window,
                                                                  cx| {
                                                                this.begin_timeline_drag(
                                                                    date,
                                                                    slot,
                                                                    event.modifiers.shift,
                                                                    window,
                                                                    cx,
                                                                );
                                                            },
                                                        ),
                                                    )
                                            })
                                            .on_mouse_move(cx.listener(
                                                move |this, event: &MouseMoveEvent, _, cx| {
                                                    if this
                                                        .calendar
                                                        .selection
                                                        .is_some_and(|s| s.dragging)
                                                    {
                                                        if event.dragging() {
                                                            this.extend_timeline_drag(slot, cx);
                                                        } else {
                                                            this.finish_timeline_drag(cx);
                                                        }
                                                    }
                                                },
                                            ))
                                            .on_mouse_up(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.finish_timeline_drag(cx);
                                                }),
                                            )
                                    }))
                            })
                            // Drag selection highlight block
                            .when_some(
                                selection_overlay,
                                |canvas, (start_ts, end_ts, start_min, end_min)| {
                                    let top = start_min / 60. * DAY_HOUR_HEIGHT + 8.;
                                    let height =
                                        ((end_min - start_min) / 60. * DAY_HOUR_HEIGHT).max(18.);
                                    canvas.child(
                                        div()
                                            .debug_selector(|| "day-drag-selection".into())
                                            .absolute()
                                            .top(px(top))
                                            .left(px(TIME_GUTTER + 4.))
                                            .right(px(8.))
                                            .h(px(height))
                                            .rounded(px(6.))
                                            .bg(rgba(0x14141414))
                                            .border_1()
                                            .border_color(rgb(INK))
                                            .px(px(8.))
                                            .py(px(3.))
                                            .child(
                                                div()
                                                    .font(timer_font(cx))
                                                    .text_size(px(12.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(INK))
                                                    .child(format!(
                                                        "{} · {}",
                                                        format_time_range(start_ts, end_ts, date),
                                                        short_time(end_ts - start_ts)
                                                    )),
                                            ),
                                    )
                                },
                            )
                            // Current time indicator
                            .when_some(current_minute, |canvas, minute| {
                                canvas.child(
                                    div()
                                        .absolute()
                                        .top(px(minute / 60. * DAY_HOUR_HEIGHT + 8.))
                                        .left(px(TIME_GUTTER - 3.))
                                        .right_0()
                                        .h(px(1.))
                                        .bg(rgb(INK))
                                        .child(
                                            div()
                                                .absolute()
                                                .left_0()
                                                .top(px(-3.))
                                                .size(px(7.))
                                                .rounded_full()
                                                .bg(rgb(INK)),
                                        ),
                                )
                            })
                            // Recorded & planned blocks
                            .child(
                                div()
                                    .absolute()
                                    .top(px(8.))
                                    .left(px(TIME_GUTTER + 4.))
                                    .right(px(8.))
                                    .h(px(24. * DAY_HOUR_HEIGHT))
                                    .children(blocks.iter().enumerate().map(|(index, block)| {
                                        self.render_timeline_block(
                                            block,
                                            index,
                                            date,
                                            DAY_HOUR_HEIGHT,
                                            (canvas_width - TIME_GUTTER - 16.).max(160.),
                                            false,
                                            cx,
                                        )
                                    })),
                            ),
                    ),
            )
            .child(
                div().absolute().inset_0().child(
                    Scrollbar::new(&self.agenda.calendar_scroll)
                        .id("agenda-day-scrollbar")
                        .scrollbar_show(ScrollbarShow::Hover),
                ),
            )
    }

    fn day_inspector_sidebar(
        &self,
        date: NaiveDate,
        selected_range: Option<(NaiveDate, i64, i64)>,
        cx: &mut Context<Self>,
    ) -> Div {
        let bounds = day_bounds(date);
        div()
            .debug_selector(|| "calendar-day-sidebar".into())
            .w(px(DAY_SIDEBAR_WIDTH))
            .flex_shrink_0()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(14.))
            .when_some(selected_range, |side, (sel_date, start, end)| {
                side.child(self.timeline_quick_record_panel(sel_date, start, end, cx))
            })
            .when(selected_range.is_none(), |side| {
                if let Some(detail) = self.agenda_selected_detail(cx) {
                    side.child(detail)
                } else {
                    let summaries =
                        activity_summaries_for_day(&self.agenda.records, bounds, self.now);
                    side.child(
                        div()
                            .p(px(16.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(rgb(LINE))
                            .bg(rgb(PAPER))
                            .flex()
                            .flex_col()
                            .gap(px(14.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(rgb(MUTED))
                                            .child("当日专注"),
                                    )
                                    .child(
                                        div()
                                            .font(timer_font(cx))
                                            .text_size(px(28.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(INK))
                                            .child(compact_time(self.agenda.stats.focus_seconds)),
                                    ),
                            )
                            .when(!summaries.is_empty(), |card| {
                                card.child(
                                    div()
                                        .pt(px(12.))
                                        .border_t_1()
                                        .border_color(rgb(LINE))
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.))
                                        .child(section_heading("活动分布"))
                                        .children(summaries.into_iter().map(|summary| {
                                            let dot = self
                                                .display_color(
                                                    Some(summary.tag_id),
                                                    summary.tag_class,
                                                    summary.tag_color.as_deref(),
                                                )
                                                .and_then(tag_color_rgb)
                                                .unwrap_or(DEFAULT_BLOCK_RGB);
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(8.))
                                                .child(
                                                    div()
                                                        .min_w_0()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(8.))
                                                        .child(
                                                            div()
                                                                .size(px(8.))
                                                                .flex_shrink_0()
                                                                .rounded_full()
                                                                .bg(rgb(dot)),
                                                        )
                                                        .child(
                                                            single_line(summary.tag_name, 13.)
                                                                .w(px(140.))
                                                                .text_color(rgb(INK)),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .font(timer_font(cx))
                                                        .text_size(px(12.))
                                                        .text_color(rgb(MUTED))
                                                        .child(short_time(summary.seconds)),
                                                )
                                        })),
                                )
                            })
                            .child(
                                div()
                                    .pt(px(10.))
                                    .border_t_1()
                                    .border_color(rgb(LINE))
                                    .text_size(px(12.))
                                    .text_color(rgb(MUTED))
                                    .whitespace_normal()
                                    .child(
                                        "在左侧时间轴按住上下拖动，即可连选时段并一键记录活动。",
                                    ),
                            ),
                    )
                }
            })
    }

    pub(crate) fn calendar_week_view(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if let Some(minute) = self.calendar.week_scroll_target.take() {
            let scroll = self.calendar.week_scroll.clone();
            window.on_next_frame(move |window, _| {
                scroll.set_offset(point(
                    px(0.),
                    px(-f32::from(minute) / 60. * WEEK_HOUR_HEIGHT),
                ));
                window.refresh();
            });
        }

        let dates = week_dates(self.calendar.week_start);
        let today = Local::now().date_naive();
        let step = self.calendar.step;
        let slots_per_hour = step.slots_per_hour();
        let slot_height = WEEK_HOUR_HEIGHT / slots_per_hour as f32;
        let content_width = (f32::from(window.viewport_size().width).min(1360.) - 48.).max(640.);
        let col_width = ((content_width - TIME_GUTTER - 4.) / 7.).max(72.);
        let now_local = Local.timestamp_opt(self.now, 0).single();
        let current_minute =
            now_local.map(|t| t.hour() as f32 * 60. + t.minute() as f32 + t.second() as f32 / 60.);
        let selected_range = self
            .calendar
            .selection
            .filter(|sel| !sel.dragging)
            .and_then(|_| self.calendar.selected_timestamps(self.now));

        div()
            .debug_selector(|| "manager-content".into())
            .flex_1()
            .min_h_0()
            .w_full()
            .max_w(px(1360.))
            .mx_auto()
            .px(px(24.))
            .py(px(20.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(self.calendar_toolbar(cx))
            .when(self.storage_failed, |body| {
                body.child(self.storage_notice(cx))
            })
            .when(!self.storage_failed, |body| {
                body.child(
                    div()
                        .debug_selector(|| "calendar-week-container".into())
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .border_1()
                        .border_color(rgb(LINE))
                        .rounded(px(8.))
                        .bg(rgb(PAPER))
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        // Fixed 7-day header strip
                        .child(
                            div()
                                .debug_selector(|| "calendar-week-header".into())
                                .h(px(52.))
                                .flex_shrink_0()
                                .border_b_1()
                                .border_color(rgb(LINE))
                                .bg(rgb(CHROME))
                                .flex()
                                .items_center()
                                .child(div().w(px(TIME_GUTTER)).flex_shrink_0())
                                .children(dates.iter().enumerate().map(|(col, &day)| {
                                    let is_today = day == today;
                                    let total = self.calendar.week_day_totals[col];
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .h_full()
                                        .border_l_1()
                                        .border_color(rgb(LINE))
                                        .child(
                                            button(("week-col-header", col))
                                                .debug_selector(move || {
                                                    format!("week-col-header-{day}")
                                                })
                                                .custom(quiet_variant(cx))
                                                .size_full()
                                                .rounded(px(0.))
                                                .p_0()
                                                .tooltip(format!(
                                                    "查看 {} 日视图",
                                                    day.format("%-m月%-d日")
                                                ))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .items_center()
                                                        .justify_center()
                                                        .gap(px(2.))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(5.))
                                                                .child(
                                                                    div()
                                                                        .text_size(px(12.))
                                                                        .text_color(rgb(MUTED))
                                                                        .child(WEEKDAYS[col]),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .size(px(22.))
                                                                        .rounded_full()
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .text_size(px(12.))
                                                                        .font_weight(
                                                                            FontWeight::MEDIUM,
                                                                        )
                                                                        .text_color(rgb(
                                                                            if is_today {
                                                                                PAPER
                                                                            } else {
                                                                                INK
                                                                            },
                                                                        ))
                                                                        .when(is_today, |badge| {
                                                                            badge.bg(rgb(INK))
                                                                        })
                                                                        .child(
                                                                            day.day().to_string(),
                                                                        ),
                                                                ),
                                                        )
                                                        .when(total > 0, |header| {
                                                            header.child(
                                                                div()
                                                                    .font(timer_font(cx))
                                                                    .text_size(px(10.))
                                                                    .text_color(rgb(MUTED))
                                                                    .child(compact_time(total)),
                                                            )
                                                        }),
                                                )
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.open_calendar_day(day, window, cx);
                                                    },
                                                )),
                                        )
                                })),
                        )
                        // Scrollable 24h × 7-day grid
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .child(
                                    div()
                                        .id("calendar-week-scroll")
                                        .debug_selector(|| "calendar-week-grid".into())
                                        .size_full()
                                        .overflow_y_scroll()
                                        .track_scroll(&self.calendar.week_scroll)
                                        .child(
                                            div()
                                                .id("week-timeline-canvas")
                                                .relative()
                                                .w_full()
                                                .h(px(24. * WEEK_HOUR_HEIGHT + 12.))
                                                .flex()
                                                .on_mouse_move(cx.listener(
                                                    |this, event: &MouseMoveEvent, _, cx| {
                                                        if this
                                                            .calendar
                                                            .selection
                                                            .is_some_and(|s| s.dragging)
                                                            && !event.dragging()
                                                        {
                                                            this.finish_timeline_drag(cx);
                                                        }
                                                    },
                                                ))
                                                .on_mouse_up(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.finish_timeline_drag(cx);
                                                    }),
                                                )
                                                .on_mouse_up_out(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.finish_timeline_drag(cx);
                                                    }),
                                                )
                                                // Time gutter
                                                .child(
                                                    div()
                                                        .relative()
                                                        .w(px(TIME_GUTTER))
                                                        .flex_shrink_0()
                                                        .h(px(24. * WEEK_HOUR_HEIGHT))
                                                        .children((0..24).map(|hour| {
                                                            div()
                                                                .absolute()
                                                                .top(px(hour as f32
                                                                    * WEEK_HOUR_HEIGHT
                                                                    + 1.))
                                                                .left_0()
                                                                .w(px(TIME_GUTTER - 8.))
                                                                .text_right()
                                                                .font(timer_font(cx))
                                                                .text_size(px(11.))
                                                                .text_color(rgb(MUTED))
                                                                .child(format!("{hour:02}:00"))
                                                        })),
                                                )
                                                // 7 day columns
                                                .child({
                                                    let view = cx.entity().downgrade();
                                                    div()
                                                        .relative()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .h(px(24. * WEEK_HOUR_HEIGHT))
                                                        .flex()
                                                        .child(
                                                            canvas(
                                                                move |bounds, _, cx| {
                                                                    let _ = view.update(
                                                                        cx,
                                                                        |this, _| {
                                                                            this.calendar
                                                                                .week_slots_bounds =
                                                                                Some(bounds);
                                                                        },
                                                                    );
                                                                },
                                                                |_, _, _, _| {},
                                                            )
                                                            .absolute()
                                                            .inset_0()
                                                            .size_full(),
                                                        )
                                                        .children(dates.iter().enumerate().map(
                                                            |(col, &day)| {
                                                                self.week_day_column(
                                                                    col,
                                                                    day,
                                                                    day == today,
                                                                    current_minute,
                                                                    step,
                                                                    slot_height,
                                                                    col_width,
                                                                    cx,
                                                                )
                                                            },
                                                        ))
                                                }),
                                        ),
                                )
                                .child(
                                    div().absolute().inset_0().child(
                                        Scrollbar::new(&self.calendar.week_scroll)
                                            .id("calendar-week-scrollbar")
                                            .scrollbar_show(ScrollbarShow::Hover),
                                    ),
                                ),
                        ),
                )
            })
            .when_some(selected_range, |body, (sel_date, start, end)| {
                body.child(self.timeline_quick_record_dialog(sel_date, start, end, window, cx))
            })
            .when(selected_range.is_none(), |body| {
                body.when_some(self.week_selected_detail_dialog(window, cx), |b, dialog| {
                    b.child(dialog)
                })
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn week_day_column(
        &self,
        col: usize,
        day: NaiveDate,
        is_today: bool,
        current_minute: Option<f32>,
        step: TimelineStep,
        slot_height: f32,
        col_width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let slots_per_hour = step.slots_per_hour();
        let (day_start, day_end) = day_bounds(day);
        let day_records: Vec<_> = self
            .calendar
            .week_records
            .iter()
            .filter(|session| {
                session.elapsed_between(day_start, day_end, self.now) > 0
                    || (session.started_at >= day_start && session.started_at < day_end)
            })
            .cloned()
            .collect();
        let day_plans: Vec<_> = self
            .calendar
            .week_plans
            .iter()
            .filter(|plan| plan.day == day && plan.moved_to.is_none())
            .cloned()
            .collect();
        let day_moments: Vec<_> = self
            .calendar
            .week_moments
            .iter()
            .filter(|m| m.occurred_at >= day_start && m.occurred_at < day_end)
            .cloned()
            .collect();
        let selected_record = self
            .calendar
            .selected_week_record
            .filter(|(d, _)| *d == day)
            .map(|(_, id)| id);
        let selected_plan = self
            .calendar
            .selected_week_plan
            .filter(|(d, _)| *d == day)
            .map(|(_, id)| id);
        let mut blocks = self.day_timeline_blocks(
            day,
            &day_records,
            &day_plans,
            &day_moments,
            &[],
            selected_record,
            selected_plan,
            None,
        );
        layout_lanes(&mut blocks, WEEK_HOUR_HEIGHT);

        let selection_overlay = self
            .calendar
            .selection
            .filter(|sel| sel.date == day)
            .and_then(|sel| {
                let (first, last) = sel.slot_range();
                let (start_ts, _) = slot_bounds(day, first, step);
                let (_, raw_end) = slot_bounds(day, last, step);
                let end_ts = raw_end.min(self.now);
                (end_ts > start_ts).then(|| {
                    let start_min = local_clock_minute(day, start_ts);
                    let end_min = local_clock_minute(day, end_ts);
                    (start_ts, end_ts, start_min, end_min)
                })
            });

        div()
            .debug_selector(move || format!("week-day-col-{day}"))
            .relative()
            .flex_1()
            .min_w_0()
            .h(px(24. * WEEK_HOUR_HEIGHT))
            .border_l_1()
            .border_color(rgb(LINE))
            // Draggable slots for this day column
            .children((0..step.slot_count()).map(|slot| {
                let selectable = slot_selectable_bounds(day, slot, step, self.now).is_some();
                let is_hour = slot.is_multiple_of(slots_per_hour);
                div()
                    .id(("week-slot", col * 100 + slot))
                    .debug_selector(move || format!("week-slot-{day}-{slot}"))
                    .w_full()
                    .h(px(slot_height))
                    .border_t_1()
                    .border_color(rgb(if is_hour { LINE } else { 0xf5f5f5 }))
                    .bg(rgb(if selectable { PAPER } else { CHROME }))
                    .when(selectable, |cell| {
                        cell.cursor_pointer()
                            .hover(|s| s.bg(rgb(SURFACE)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                    this.begin_timeline_drag(
                                        day,
                                        slot,
                                        event.modifiers.shift,
                                        window,
                                        cx,
                                    );
                                }),
                            )
                    })
                    .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                        if this.calendar.selection.is_some_and(|s| s.dragging) {
                            if event.dragging() {
                                // Lock to the drag's origin date so slight horizontal
                                // pointer drift keeps vertical selection smooth.
                                this.extend_timeline_drag(slot, cx);
                            } else {
                                this.finish_timeline_drag(cx);
                            }
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.finish_timeline_drag(cx)),
                    )
            }))
            // Selection preview overlay
            .when_some(
                selection_overlay,
                |column, (start_ts, end_ts, start_min, end_min)| {
                    let top = start_min / 60. * WEEK_HOUR_HEIGHT;
                    let height = ((end_min - start_min) / 60. * WEEK_HOUR_HEIGHT).max(18.);
                    column.child(
                        div()
                            .debug_selector(move || format!("week-drag-selection-{day}"))
                            .absolute()
                            .top(px(top))
                            .left(px(2.))
                            .right(px(2.))
                            .h(px(height))
                            .rounded(px(5.))
                            .bg(rgba(0x14141414))
                            .border_1()
                            .border_color(rgb(INK))
                            .px(px(5.))
                            .py(px(2.))
                            .overflow_hidden()
                            .child(
                                div()
                                    .font(timer_font(cx))
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(INK))
                                    .child(format_time_range(start_ts, end_ts, day)),
                            ),
                    )
                },
            )
            // Current time line on today's column
            .when(is_today, |column| {
                column.when_some(current_minute, |column, minute| {
                    column.child(
                        div()
                            .absolute()
                            .top(px(minute / 60. * WEEK_HOUR_HEIGHT))
                            .left_0()
                            .right_0()
                            .h(px(1.5))
                            .bg(rgb(INK))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(-3.))
                                    .top(px(-2.5))
                                    .size(px(6.))
                                    .rounded_full()
                                    .bg(rgb(INK)),
                            ),
                    )
                })
            })
            // Event blocks layer
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .px(px(2.))
                    .children(blocks.iter().enumerate().map(|(index, block)| {
                        self.render_timeline_block(
                            block,
                            col * 1000 + index,
                            day,
                            WEEK_HOUR_HEIGHT,
                            (col_width - 8.).max(48.),
                            true,
                            cx,
                        )
                    })),
            )
    }

    pub(crate) fn calendar_year_view(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let year = self.calendar.year;
        let today = Local::now().date_naive();
        let columns = if window.viewport_size().width >= px(920.) {
            4
        } else {
            3
        };
        let months: Vec<u32> = (1..=12).collect();

        div()
            .debug_selector(|| "manager-content".into())
            .flex_1()
            .min_h_0()
            .w_full()
            .max_w(px(1200.))
            .mx_auto()
            .px(px(28.))
            .pt(px(18.))
            .pb(px(14.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(self.calendar_toolbar(cx))
            .when(self.storage_failed, |body| {
                body.child(self.storage_notice(cx))
            })
            .when(!self.storage_failed, |body| {
                body.child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(
                            div()
                                .id("calendar-year-scroll")
                                .debug_selector(|| "calendar-year-grid".into())
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(&self.calendar.year_scroll)
                                .child(
                                    div()
                                        .w_full()
                                        .pr(px(12.))
                                        .pb(px(6.))
                                        .flex()
                                        .flex_col()
                                        .gap(px(16.))
                                        .children(months.chunks(columns).map(|row_months| {
                                            div().w_full().flex().gap(px(28.)).children(
                                                row_months.iter().copied().map(|month| {
                                                    self.year_month_card(year, month, today, cx)
                                                }),
                                            )
                                        }))
                                        .child(
                                            div()
                                                .pt(px(10.))
                                                .border_t_1()
                                                .border_color(rgb(0xf0f0f0))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_size(px(11.))
                                                        .text_color(rgb(WEEKEND_TEXT))
                                                        .child("点日期查看当日，点月份进入月历"),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(5.))
                                                        .text_size(px(11.))
                                                        .text_color(rgb(WEEKEND_TEXT))
                                                        .child("少")
                                                        .children(HEAT_COLORS.into_iter().map(
                                                            |color| {
                                                                div()
                                                                    .size(px(10.))
                                                                    .rounded_full()
                                                                    .when(color == PAPER, |d| {
                                                                        d.border_1()
                                                                            .border_color(rgb(LINE))
                                                                    })
                                                                    .bg(rgb(color))
                                                            },
                                                        ))
                                                        .child("多"),
                                                ),
                                        ),
                                ),
                        )
                        .child(
                            div().absolute().inset_0().child(
                                Scrollbar::new(&self.calendar.year_scroll)
                                    .id("calendar-year-scrollbar")
                                    .scrollbar_show(ScrollbarShow::Hover),
                            ),
                        ),
                )
            })
    }

    fn year_month_card(
        &self,
        year: i32,
        month: u32,
        today: NaiveDate,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else {
            return div().flex_1();
        };
        let leading = first.weekday().num_days_from_monday() as usize;
        let next_month = if month == 12 {
            NaiveDate::from_ymd_opt(year + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(year, month + 1, 1)
        };
        let days_in_month = next_month
            .and_then(|d| d.pred_opt())
            .map_or(30, |d| d.day()) as usize;
        // Pad every month to a uniform 6 rows (42 cells) so all 4 columns stay aligned.
        let mut cells: Vec<Option<NaiveDate>> = vec![None; leading];
        for day in 1..=days_in_month {
            cells.push(NaiveDate::from_ymd_opt(year, month, day as u32));
        }
        while cells.len() < 42 {
            cells.push(None);
        }

        let month_seconds: i64 = (1..=days_in_month)
            .filter_map(|day| NaiveDate::from_ymd_opt(year, month, day as u32))
            .map(|date| self.calendar.year_days.get(&date).copied().unwrap_or(0))
            .sum();

        div()
            .debug_selector(move || format!("year-month-{year}-{month:02}"))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .h(px(22.))
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .child(
                        button(("year-month-title", month as usize))
                            .debug_selector(move || format!("year-month-open-{month}"))
                            .custom(quiet_variant(cx))
                            .h(px(22.))
                            .px(px(2.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(control_label(format!("{month}月"), INK))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_calendar_month(year, month, window, cx);
                            })),
                    )
                    .when(month_seconds > 0, |row| {
                        row.child(
                            div()
                                .font(timer_font(cx))
                                .text_size(px(11.))
                                .text_color(rgb(WEEKEND_TEXT))
                                .child(compact_time(month_seconds)),
                        )
                    }),
            )
            .child(
                div()
                    .pb(px(3.))
                    .border_b_1()
                    .border_color(rgb(0xf0f0f0))
                    .flex()
                    .w_full()
                    .children(WEEKDAYS_SHORT.into_iter().enumerate().map(|(index, w)| {
                        div()
                            .flex_1()
                            .text_center()
                            .text_size(px(10.))
                            .text_color(rgb(if index >= 5 { 0xa8a8a8 } else { WEEKEND_TEXT }))
                            .child(w)
                    })),
            )
            .children(cells.chunks(7).map(|week| {
                div().flex().w_full().h(px(22.)).items_center().children(
                    week.iter().enumerate().map(|(col, cell)| {
                        let Some(date) = *cell else {
                            return div().flex_1().h(px(22.)).into_any_element();
                        };
                        let seconds = self.calendar.year_days.get(&date).copied().unwrap_or(0);
                        let level = heat_level(seconds);
                        let is_today = date == today;
                        let future = date > today;
                        let weekend = col >= 5;
                        let bg = if is_today {
                            INK
                        } else if future {
                            PAPER
                        } else {
                            HEAT_COLORS[level]
                        };
                        let fg = if is_today || level == 4 {
                            PAPER
                        } else if future {
                            FUTURE_DAY_TEXT
                        } else if weekend && level == 0 {
                            WEEKEND_TEXT
                        } else {
                            INK
                        };
                        let hover_bg = if is_today {
                            0x2d2d2d
                        } else if level == 4 {
                            0x3d3d3d
                        } else if level > 0 {
                            blend_with_paper(bg, 0.85)
                        } else {
                            HOVER
                        };
                        let help = if seconds > 0 {
                            format!(
                                "{}\n专注 {}",
                                date.format("%Y年%-m月%-d日"),
                                compact_time(seconds)
                            )
                        } else {
                            date.format("%Y年%-m月%-d日").to_string()
                        };
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                button(SharedString::from(format!("year-day-{date}")))
                                    .debug_selector(move || format!("year-day-{date}"))
                                    .custom(
                                        ButtonCustomVariant::new(cx)
                                            .color(if is_today || level > 0 {
                                                rgb(bg).into()
                                            } else {
                                                rgba(0x00000000).into()
                                            })
                                            .foreground(rgb(fg).into())
                                            .border(rgba(0x00000000).into())
                                            .hover(rgb(hover_bg).into())
                                            .active(rgb(PRESSED).into()),
                                    )
                                    .size(px(21.))
                                    .p_0()
                                    .rounded_full()
                                    .tooltip(help)
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .font_weight(if is_today {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(rgb(fg))
                                            .child(date.day().to_string()),
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_calendar_day(date, window, cx);
                                    })),
                            )
                            .into_any_element()
                    }),
                )
            }))
    }

    #[allow(clippy::too_many_arguments)]
    fn day_timeline_blocks(
        &self,
        date: NaiveDate,
        records: &[Session],
        plans: &[PlanEntry],
        moments: &[force_core::Moment],
        completions: &[&force_core::Task],
        selected_record: Option<i64>,
        selected_plan: Option<i64>,
        selected_completion: Option<i64>,
    ) -> Vec<TimelineBlock> {
        let mut blocks = Vec::new();
        let (day_start, day_end) = day_bounds(date);
        // Real recorded intervals are the hero on the timeline.
        for session in records {
            for interval in &session.intervals {
                let start = interval.start.max(day_start);
                let end = interval.end.unwrap_or(self.now).min(day_end).min(self.now);
                if end <= start {
                    continue;
                }
                let start_min = local_clock_minute(date, start);
                let end_min = local_clock_minute(date, end)
                    .max(start_min + 0.1)
                    .min(1440.);
                blocks.push(TimelineBlock {
                    target: TimelineTarget::Record(session.id),
                    title: if session.tag_kind == TagKind::Rest && session.title != "休息" {
                        format!("休息 · {}", session.title)
                    } else {
                        session.title.clone()
                    },
                    subtitle: format!(
                        "{}–{} · {}",
                        timestamp_clock_label(start),
                        timestamp_clock_label(end),
                        short_time(end - start)
                    ),
                    tooltip: format!(
                        "{}\n{}–{} · {}",
                        session.title,
                        timestamp_clock_label(start),
                        timestamp_clock_label(end),
                        short_time(end - start)
                    ),
                    start: start_min,
                    end: end_min,
                    color: self.display_session_color(session).map(str::to_owned),
                    actual: true,
                    selected: selected_record == Some(session.id),
                    lane: 0,
                    lane_count: 1,
                });
            }
        }
        // Plans remain visible in a quieter outline style so actual work leads visually.
        for plan in plans {
            if plan.moved_to.is_some() {
                continue;
            }
            blocks.push(TimelineBlock {
                target: TimelineTarget::Plan(plan.id),
                title: plan.title.clone(),
                subtitle: format!(
                    "安排 {}–{}",
                    minute_clock(plan.start_minute),
                    minute_clock(plan.end_minute)
                ),
                tooltip: format!(
                    "{}\n安排 {}–{}",
                    plan.title,
                    minute_clock(plan.start_minute),
                    minute_clock(plan.end_minute)
                ),
                start: f32::from(plan.start_minute),
                end: f32::from(plan.end_minute),
                color: self.agenda_task_color(plan.task_id).map(str::to_owned),
                actual: false,
                selected: selected_plan == Some(plan.id),
                lane: 0,
                lane_count: 1,
            });
        }
        for task in completions {
            let minute = local_clock_minute(date, task.completed_at.unwrap_or(self.now)).min(1439.);
            blocks.push(TimelineBlock {
                target: TimelineTarget::Completion(task.id),
                title: task.title.clone(),
                subtitle: "已完成".to_owned(),
                tooltip: format!("{} · 已完成", task.title),
                start: minute,
                end: minute + 1.,
                color: self
                    .display_color(Some(task.tag_id), force_core::TagClass::Legacy, None)
                    .map(str::to_owned),
                actual: true,
                selected: selected_completion == Some(task.id),
                lane: 0,
                lane_count: 1,
            });
        }
        for moment in moments {
            let minute = local_clock_minute(date, moment.occurred_at).min(1439.99);
            blocks.push(TimelineBlock {
                target: TimelineTarget::Moment(moment.id),
                title: moment.content.lines().next().unwrap_or_default().to_owned(),
                subtitle: timestamp_clock_label(moment.occurred_at),
                tooltip: format!(
                    "{} · {}",
                    timestamp_clock_label(moment.occurred_at),
                    moment.content
                ),
                start: minute,
                end: minute,
                color: None,
                actual: false,
                selected: false,
                lane: 0,
                lane_count: 1,
            });
        }
        blocks
    }

    #[allow(clippy::too_many_arguments)]
    fn render_timeline_block(
        &self,
        block: &TimelineBlock,
        index: usize,
        date: NaiveDate,
        hour_height: f32,
        area_width: f32,
        week_mode: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        if let TimelineTarget::Moment(id) = block.target {
            let marker_height = if week_mode { 20. } else { 28. };
            let top = (block.start / 60. * hour_height - marker_height / 2.).max(0.);
            return div()
                .block_mouse_except_scroll()
                .absolute()
                .left(relative(block.lane as f32 / block.lane_count as f32))
                .top(px(top))
                .w(relative(1. / block.lane_count as f32))
                .h(px(marker_height))
                .child(
                    button(("timeline-moment", index))
                        .debug_selector(move || format!("agenda-moment-{id}"))
                        .custom(quiet_variant(cx))
                        .size_full()
                        .px(px(4.))
                        .justify_start()
                        .tooltip(block.tooltip.clone())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .size(px(5.))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(rgb(MUTED)),
                                )
                                .child(
                                    single_line(block.title.clone(), 11.)
                                        .debug_selector(move || format!("agenda-moment-title-{id}"))
                                        .w(
                                            px((area_width / block.lane_count as f32 - 18.)
                                                .max(24.)),
                                        )
                                        .text_color(rgb(MUTED)),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let moment = if week_mode {
                                this.calendar
                                    .week_moments
                                    .iter()
                                    .find(|m| m.id == id)
                                    .cloned()
                            } else {
                                this.agenda.day_moments.iter().find(|m| m.id == id).cloned()
                            };
                            if let Some(moment) = moment {
                                this.edit_moment(moment, window, cx);
                            }
                        })),
                );
        }

        let top = block.start / 60. * hour_height;
        let height = ((block.end - block.start) / 60. * hour_height).max(MIN_EVENT_HEIGHT);
        let target = block.target;
        let accent = block
            .color
            .as_deref()
            .and_then(tag_color_rgb)
            .unwrap_or(DEFAULT_BLOCK_RGB);
        let text_color = if block.actual {
            block
                .color
                .as_deref()
                .and_then(tag_text_color)
                .unwrap_or(INK)
        } else {
            MUTED
        };
        let bg = if block.selected {
            if block.actual {
                blend_with_paper(accent, 0.24)
            } else {
                SURFACE
            }
        } else if block.actual {
            blend_with_paper(accent, 0.14)
        } else {
            PAPER
        };
        let border = if block.selected {
            INK
        } else if block.actual {
            blend_with_paper(accent, 0.34)
        } else {
            LINE
        };
        let text_width = (area_width / block.lane_count as f32 - 16.).max(24.);

        div()
            .block_mouse_except_scroll()
            .absolute()
            .left(relative(block.lane as f32 / block.lane_count as f32))
            .top(px(top))
            .w(relative(1. / block.lane_count as f32))
            .h(px(height))
            .px(px(1.))
            .py(px(1.))
            .child(
                button(("timeline-event", index))
                    .debug_selector(move || match target {
                        TimelineTarget::Record(id) => {
                            if week_mode {
                                format!("week-record-{date}-{id}")
                            } else {
                                format!("agenda-record-{id}")
                            }
                        }
                        TimelineTarget::Plan(id) => {
                            if week_mode {
                                format!("week-plan-{date}-{id}")
                            } else {
                                format!("agenda-plan-{id}")
                            }
                        }
                        TimelineTarget::Completion(id) => format!("agenda-completion-{id}"),
                        TimelineTarget::Moment(id) => format!("agenda-moment-{id}"),
                    })
                    .custom(
                        ButtonCustomVariant::new(cx)
                            .color(rgb(bg).into())
                            .foreground(rgb(text_color).into())
                            .border(rgb(border).into())
                            .hover(
                                rgb(if block.actual {
                                    blend_with_paper(accent, 0.22)
                                } else {
                                    HOVER
                                })
                                .into(),
                            )
                            .active(rgb(PRESSED).into()),
                    )
                    .size_full()
                    .p_0()
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(border))
                    .overflow_hidden()
                    .justify_start()
                    .tooltip(block.tooltip.clone())
                    .child(
                        div()
                            .size_full()
                            .flex()
                            .items_start()
                            .when(block.actual, |row| {
                                row.child(div().w(px(3.)).h_full().flex_shrink_0().bg(rgb(accent)))
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .px(px(5.))
                                    .py(px(2.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .child(
                                        single_line(
                                            block.title.clone(),
                                            if week_mode { 11. } else { 13. },
                                        )
                                        .w(px(text_width))
                                        .text_color(rgb(text_color))
                                        .font_weight(
                                            if block.actual {
                                                FontWeight::MEDIUM
                                            } else {
                                                FontWeight::NORMAL
                                            },
                                        ),
                                    )
                                    .when(height >= 40., |col| {
                                        col.child(
                                            single_line(
                                                block.subtitle.clone(),
                                                if week_mode { 10. } else { 11. },
                                            )
                                            .w(px(text_width))
                                            .text_color(rgb(MUTED)),
                                        )
                                    }),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| match target {
                        TimelineTarget::Record(id) => {
                            if week_mode {
                                this.select_week_record(date, id, window, cx);
                            } else {
                                this.select_agenda_record(id, window, cx);
                            }
                        }
                        TimelineTarget::Plan(id) => {
                            if week_mode {
                                this.select_week_plan(date, id, window, cx);
                            } else {
                                this.select_plan(id, window, cx);
                            }
                        }
                        TimelineTarget::Completion(id) => {
                            this.select_agenda_completion(id, window, cx);
                        }
                        TimelineTarget::Moment(_) => {}
                    })),
            )
    }

    fn timeline_quick_record_panel(
        &self,
        date: NaiveDate,
        start: i64,
        end: i64,
        cx: &mut Context<Self>,
    ) -> Div {
        let truncated = self.calendar.selection_truncated_to_now(self.now);
        let focus_tags: Vec<_> = self
            .tags
            .iter()
            .filter(|tag| tag.kind == TagKind::Focus)
            .collect();
        let existing_record_count = self.completed_session_ids_in_range(start, end).len();
        div()
            .debug_selector(|| "calendar-quick-record-bar".into())
            .p(px(14.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(CONTROL_LINE))
            .bg(rgb(PAPER))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section_heading("记录这段时间"))
                    .child(
                        button("timeline-clear-selection")
                            .debug_selector(|| "timeline-clear-selection".into())
                            .custom(quiet_variant(cx))
                            .h(px(26.))
                            .px(px(6.))
                            .child(control_label("取消", MUTED))
                            .tooltip("取消选中（Esc）")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_timeline_selection(window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .debug_selector(|| "timeline-selection-range".into())
                            .font(timer_font(cx))
                            .text_size(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(INK))
                            .child(format_time_range(start, end, date)),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child(if truncated {
                                format!("{} · 已截断至当前时刻", short_time(end - start))
                            } else {
                                format!(
                                    "{} · {}",
                                    date.format("%-m月%-d日"),
                                    short_time(end - start)
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "timeline-description".into())
                    .w_full()
                    .child(field(&self.calendar.description)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child("点选活动立即记录"),
                    )
                    .child(self.timeline_activity_chips(&focus_tags, cx)),
            )
            .when_some(self.calendar.error.as_ref(), |card, error| {
                card.child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(DESTRUCTIVE))
                        .child(error.clone()),
                )
            })
            .child(
                div()
                    .pt(px(8.))
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .child(if existing_record_count > 0 {
                        button("timeline-delete-records")
                            .debug_selector(|| "timeline-delete-records".into())
                            .custom(quiet_variant(cx))
                            .h(px(28.))
                            .px(px(8.))
                            .icon(control_icon(action_icon("trash"), DESTRUCTIVE))
                            .child(control_label(
                                format!("删除 {existing_record_count} 条记录"),
                                DESTRUCTIVE,
                            ))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.delete_timeline_range_records(window, cx);
                            }))
                            .into_any_element()
                    } else {
                        div().into_any_element()
                    })
                    .child(
                        button("timeline-fine-tune")
                            .debug_selector(|| "timeline-fine-tune".into())
                            .custom(quiet_variant(cx))
                            .h(px(28.))
                            .px(px(8.))
                            .child(control_label("微调精确分钟", MUTED))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_record_editor_from_timeline(window, cx);
                            })),
                    ),
            )
    }

    fn timeline_quick_record_dialog(
        &self,
        date: NaiveDate,
        start: i64,
        end: i64,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let truncated = self.calendar.selection_truncated_to_now(self.now);
        let focus_tags: Vec<_> = self
            .tags
            .iter()
            .filter(|tag| tag.kind == TagKind::Focus)
            .collect();
        let existing_record_count = self.completed_session_ids_in_range(start, end).len();
        let panel_width = 460.0_f32.min(f32::from(window.viewport_size().width) - 48.);
        let panel = div()
            .id("calendar-quick-record-bar")
            .debug_selector(|| "calendar-quick-record-bar".into())
            .w(px(panel_width))
            .p(px(20.))
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(CONTROL_LINE))
            .bg(rgb(PAPER))
            .occlude()
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                if event.position.y >= px(68.) {
                    this.clear_timeline_selection(window, cx);
                }
            }))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(crate::editor_dialog::heading(
                format!(
                    "{} · {}",
                    date.format("%-m月%-d日"),
                    format_time_range(start, end, date)
                ),
                button("timeline-clear-selection")
                    .debug_selector(|| "timeline-clear-selection".into())
                    .custom(quiet_variant(cx))
                    .size(px(26.))
                    .icon(control_icon(IconName::Close, MUTED))
                    .tooltip("取消（Esc）")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.clear_timeline_selection(window, cx);
                    })),
            ))
            .child(
                div()
                    .debug_selector(|| "timeline-selection-range".into())
                    .text_size(px(13.))
                    .text_color(rgb(MUTED))
                    .child(if truncated {
                        format!("时长 {} · 已截断至当前时刻", short_time(end - start))
                    } else {
                        format!("时长 {}", short_time(end - start))
                    }),
            )
            .child(
                div()
                    .debug_selector(|| "timeline-description".into())
                    .w_full()
                    .child(field(&self.calendar.description)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child("选择活动立即记录"),
                    )
                    .child(self.timeline_activity_chips(&focus_tags, cx)),
            )
            .when_some(self.calendar.error.as_ref(), |card, error| {
                card.child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(DESTRUCTIVE))
                        .child(error.clone()),
                )
            })
            .child(
                div()
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                button("timeline-fine-tune")
                                    .debug_selector(|| "timeline-fine-tune".into())
                                    .custom(quiet_variant(cx))
                                    .h(px(30.))
                                    .px(px(8.))
                                    .child(control_label("微调精确分钟", MUTED))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_record_editor_from_timeline(window, cx);
                                    })),
                            )
                            .when(existing_record_count > 0, |row| {
                                row.child(
                                    button("timeline-delete-records")
                                        .debug_selector(|| "timeline-delete-records".into())
                                        .custom(quiet_variant(cx))
                                        .h(px(30.))
                                        .px(px(8.))
                                        .icon(control_icon(action_icon("trash"), DESTRUCTIVE))
                                        .child(control_label(
                                            format!("删除 {existing_record_count} 条记录"),
                                            DESTRUCTIVE,
                                        ))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.delete_timeline_range_records(window, cx);
                                        })),
                                )
                            }),
                    )
                    .child(
                        button("timeline-cancel-footer")
                            .custom(quiet_variant(cx))
                            .h(px(30.))
                            .px(px(10.))
                            .child(control_label("取消", MUTED))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_timeline_selection(window, cx);
                            })),
                    ),
            );
        crate::editor_dialog::overlay("timeline-quick-record-overlay", window, panel)
    }

    fn timeline_activity_chips(
        &self,
        focus_tags: &[&force_core::Tag],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if focus_tags.is_empty() {
            return outlined_button("timeline-add-activity")
                .h(px(30.))
                .px(px(10.))
                .child(control_label("添加活动", INK))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_tag_settings(window, cx);
                }))
                .into_any_element();
        }
        div()
            .debug_selector(|| "timeline-activity-chips".into())
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(focus_tags.iter().map(|tag| {
                let id = tag.id;
                let name = tag.name.clone();
                let dot = self
                    .display_tag_color(tag)
                    .and_then(tag_color_rgb)
                    .unwrap_or(DEFAULT_BLOCK_RGB);
                outlined_button(("timeline-activity", id as u64))
                    .debug_selector(move || format!("timeline-activity-{id}"))
                    .h(px(32.))
                    .px(px(12.))
                    .tooltip(format!("记录为「{name}」"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .size(px(8.))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(rgb(dot)),
                            )
                            .child(control_label(name, INK)),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.save_timeline_for_activity(id, window, cx);
                    }))
            }))
            .into_any_element()
    }

    fn week_selected_detail_dialog(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let panel_width = 420.0_f32.min(f32::from(window.viewport_size().width) - 48.);
        if let Some((day, id)) = self.calendar.selected_week_record
            && let Some(session) = self.calendar.week_records.iter().find(|r| r.id == id)
        {
            let editable =
                session.finished_at.is_some() && session.intervals.iter().all(|i| i.end.is_some());
            let edit = session.clone();
            let dot = self
                .display_session_color(session)
                .and_then(tag_color_rgb)
                .unwrap_or(DEFAULT_BLOCK_RGB);
            let (start, end) = day_bounds(day);
            let day_seconds = session.elapsed_between(start, end, self.now);
            let panel = div()
                .id("week-selected-detail")
                .debug_selector(|| "week-selected-detail".into())
                .w(px(panel_width))
                .p(px(20.))
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(CONTROL_LINE))
                .bg(rgb(PAPER))
                .occlude()
                .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    if event.position.y >= px(68.) {
                        this.calendar.clear_week_item_selection();
                        cx.notify();
                    }
                }))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(crate::editor_dialog::heading(
                    session.title.clone(),
                    button("week-close-detail")
                        .custom(quiet_variant(cx))
                        .size(px(26.))
                        .icon(control_icon(IconName::Close, MUTED))
                        .tooltip("关闭（Esc）")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.calendar.clear_week_item_selection();
                            cx.notify();
                        })),
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .text_color(rgb(MUTED))
                        .child(
                            div()
                                .size(px(8.))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(rgb(dot)),
                        )
                        .child(session.tag_name.clone())
                        .child("·")
                        .child(session_times(session))
                        .child("·")
                        .child(clock(day_seconds)),
                )
                .child(
                    div()
                        .pt(px(12.))
                        .border_t_1()
                        .border_color(rgb(LINE))
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(6.))
                        .when(editable, |actions| {
                            actions
                                .child(
                                    button("week-delete-record")
                                        .debug_selector(|| "week-delete-record".into())
                                        .custom(quiet_variant(cx))
                                        .h(px(32.))
                                        .px(px(10.))
                                        .icon(control_icon(action_icon("trash"), MUTED))
                                        .child(control_label("删除", MUTED))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.calendar.clear_week_item_selection();
                                            this.delete_record(id, window, cx);
                                        })),
                                )
                                .child(
                                    outlined_button("week-edit-record")
                                        .debug_selector(|| "week-edit-record".into())
                                        .h(px(32.))
                                        .px(px(12.))
                                        .icon(control_icon(action_icon("pencil"), INK))
                                        .child(control_label("编辑记录", INK))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.calendar.clear_week_item_selection();
                                            this.edit_record(edit.clone(), window, cx);
                                        })),
                                )
                        })
                        .when(!editable, |actions| {
                            actions.child(
                                outlined_button("week-open-timer")
                                    .h(px(32.))
                                    .px(px(12.))
                                    .child(control_label("查看计时", INK))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.calendar.clear_week_item_selection();
                                        this.select_session(id, window, cx);
                                    })),
                            )
                        }),
                );
            return Some(crate::editor_dialog::overlay(
                "week-selected-detail-overlay",
                window,
                panel,
            ));
        }
        if let Some((_, id)) = self.calendar.selected_week_plan
            && let Some(plan) = self.calendar.week_plans.iter().find(|p| p.id == id)
        {
            let panel = div()
                .id("week-selected-detail")
                .debug_selector(|| "week-selected-detail".into())
                .w(px(panel_width))
                .p(px(20.))
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(CONTROL_LINE))
                .bg(rgb(PAPER))
                .occlude()
                .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    if event.position.y >= px(68.) {
                        this.calendar.clear_week_item_selection();
                        cx.notify();
                    }
                }))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(crate::editor_dialog::heading(
                    plan.title.clone(),
                    button("week-close-plan-detail")
                        .custom(quiet_variant(cx))
                        .size(px(26.))
                        .icon(control_icon(IconName::Close, MUTED))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.calendar.clear_week_item_selection();
                            cx.notify();
                        })),
                ))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(MUTED))
                        .child(format!(
                            "安排 · {}–{}",
                            minute_clock(plan.start_minute),
                            minute_clock(plan.end_minute)
                        )),
                )
                .child(
                    div()
                        .pt(px(12.))
                        .border_t_1()
                        .border_color(rgb(LINE))
                        .flex()
                        .justify_end()
                        .child(
                            outlined_button("week-open-plan-day")
                                .h(px(32.))
                                .px(px(12.))
                                .child(control_label("打开编辑", INK))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.calendar.clear_week_item_selection();
                                    this.edit_plan(id, window, cx);
                                })),
                        ),
                );
            return Some(crate::editor_dialog::overlay(
                "week-selected-detail-overlay",
                window,
                panel,
            ));
        }
        None
    }

    pub(crate) fn month_range_record_dialog(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let selection = self
            .calendar
            .month_selection
            .filter(|sel| !sel.dragging && sel.has_multi_day())?;
        let (first, last) = selection.date_range();
        let day_count = selection.dates().len();
        let today = Local::now().date_naive();
        let has_future = last > today;
        let kind = if has_future {
            MonthBatchKind::Plan
        } else {
            self.calendar.month_batch_kind
        };
        let minutes = self.calendar.month_batch_minutes;
        let focus_tags: Vec<_> = self
            .tags
            .iter()
            .filter(|tag| tag.kind == TagKind::Focus)
            .collect();
        let existing_records = self
            .completed_session_ids_in_range(day_bounds(first).0, day_bounds(last).1)
            .len();
        let existing_plans = self.plan_ids_in_dates(first, last).len();
        let panel_width = 480.0_f32.min(f32::from(window.viewport_size().width) - 48.);

        let panel = div()
            .id("month-range-record-bar")
            .debug_selector(|| "month-range-record-bar".into())
            .w(px(panel_width))
            .p(px(20.))
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(CONTROL_LINE))
            .bg(rgb(PAPER))
            .occlude()
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                if event.position.y >= px(68.) {
                    this.clear_timeline_selection(window, cx);
                }
            }))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(crate::editor_dialog::heading(
                format!(
                    "{} – {} · 共 {} 天",
                    first.format("%-m月%-d日"),
                    last.format("%-m月%-d日"),
                    day_count
                ),
                button("month-range-clear")
                    .debug_selector(|| "month-range-clear".into())
                    .custom(quiet_variant(cx))
                    .size(px(26.))
                    .icon(control_icon(IconName::Close, MUTED))
                    .tooltip("取消（Esc）")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.clear_timeline_selection(window, cx);
                    })),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(12.))
                    .when(!has_future, |row| {
                        row.child(
                            div()
                                .p(px(2.))
                                .rounded(px(6.))
                                .bg(rgb(SURFACE))
                                .flex()
                                .items_center()
                                .gap(px(2.))
                                .children(
                                    [
                                        (MonthBatchKind::Record, "记录", "month-batch-record"),
                                        (MonthBatchKind::Plan, "安排", "month-batch-plan"),
                                    ]
                                    .into_iter()
                                    .map(
                                        |(option, label, id)| {
                                            let active = kind == option;
                                            choice_button(id, active, PAPER, cx)
                                                .debug_selector(move || id.into())
                                                .h(px(26.))
                                                .px(px(10.))
                                                .child(control_label(
                                                    label,
                                                    if active { INK } else { MUTED },
                                                ))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_month_batch_kind(option, cx);
                                                }))
                                        },
                                    ),
                                ),
                        )
                    })
                    .when(has_future, |row| {
                        row.child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(MUTED))
                                .child("含未来日期 · 设为安排"),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(MUTED))
                                    .mr(px(2.))
                                    .child("每日"),
                            )
                            .children(
                                [
                                    (30u16, "30分"),
                                    (60, "1小时"),
                                    (120, "2小时"),
                                    (240, "4小时"),
                                    (480, "8小时"),
                                ]
                                .into_iter()
                                .map(|(mins, label)| {
                                    let active = minutes == mins;
                                    choice_button(
                                        ("month-batch-dur", u64::from(mins)),
                                        active,
                                        SURFACE,
                                        cx,
                                    )
                                    .debug_selector(move || format!("month-batch-dur-{mins}"))
                                    .h(px(26.))
                                    .px(px(8.))
                                    .child(control_label(label, if active { INK } else { MUTED }))
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.set_month_batch_minutes(mins, cx);
                                        },
                                    ))
                                }),
                            ),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "month-range-description".into())
                    .w_full()
                    .child(field(&self.calendar.description)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child(match kind {
                                MonthBatchKind::Record => "选择活动立即记录这几天",
                                MonthBatchKind::Plan => "选择活动立即安排这几天",
                            }),
                    )
                    .child(div().flex().flex_wrap().gap(px(6.)).children(
                        focus_tags.into_iter().map(|tag| {
                            let id = tag.id;
                            let name = tag.name.clone();
                            let dot = self
                                .display_tag_color(tag)
                                .and_then(tag_color_rgb)
                                .unwrap_or(DEFAULT_BLOCK_RGB);
                            outlined_button(("month-range-activity", id as u64))
                                .debug_selector(move || format!("month-range-activity-{id}"))
                                .h(px(32.))
                                .px(px(12.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .size(px(8.))
                                                .flex_shrink_0()
                                                .rounded_full()
                                                .bg(rgb(dot)),
                                        )
                                        .child(control_label(name, INK)),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.save_month_range_for_activity(id, window, cx);
                                }))
                        }),
                    )),
            )
            .when_some(self.calendar.error.as_ref(), |card, error| {
                card.child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(DESTRUCTIVE))
                        .child(error.clone()),
                )
            })
            .child(
                div()
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap(px(6.))
                            .when(existing_records > 0, |row| {
                                row.child(
                                    button("month-range-delete-records")
                                        .debug_selector(|| "month-range-delete-records".into())
                                        .custom(quiet_variant(cx))
                                        .h(px(30.))
                                        .px(px(8.))
                                        .icon(control_icon(action_icon("trash"), DESTRUCTIVE))
                                        .child(control_label(
                                            format!("删除 {existing_records} 条记录"),
                                            DESTRUCTIVE,
                                        ))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.delete_month_range_records(window, cx);
                                        })),
                                )
                            })
                            .when(existing_plans > 0, |row| {
                                row.child(
                                    button("month-range-delete-plans")
                                        .debug_selector(|| "month-range-delete-plans".into())
                                        .custom(quiet_variant(cx))
                                        .h(px(30.))
                                        .px(px(8.))
                                        .icon(control_icon(action_icon("trash"), DESTRUCTIVE))
                                        .child(control_label(
                                            format!("删除 {existing_plans} 条安排"),
                                            DESTRUCTIVE,
                                        ))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.delete_month_range_plans(window, cx);
                                        })),
                                )
                            }),
                    )
                    .child(
                        button("month-range-cancel-footer")
                            .custom(quiet_variant(cx))
                            .h(px(30.))
                            .px(px(12.))
                            .child(control_label("取消", MUTED))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_timeline_selection(window, cx);
                            })),
                    ),
            );

        Some(crate::editor_dialog::overlay(
            "month-range-record-overlay",
            window,
            panel,
        ))
    }
}
