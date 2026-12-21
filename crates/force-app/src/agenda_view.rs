use chrono::{Datelike, Days, Local};
use force_core::{PlanEntry, TagKind};
use gpui::{prelude::*, *};
use gpui_component::{Icon, IconName, button::ButtonVariants, tooltip::Tooltip};

use crate::{
    agenda_model::AgendaItemStatus,
    label::single_line,
    model::{ForceView, Page, day_bounds},
    settings_view::tag_text_color,
    view::{
        CHROME, ControlState, DESTRUCTIVE, HOVER, INK, LINE, MUTED, PAPER, action_icon, button,
        compact_time, control_icon, control_label, field_label, short_time,
    },
};

impl ForceView {
    pub(crate) fn agenda_panel(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let effective_scale = if self.calendar.scale
            == crate::calendar_timeline::CalendarScale::Month
            && !self.agenda.month_overview
        {
            crate::calendar_timeline::CalendarScale::Day
        } else {
            self.calendar.scale
        };
        match effective_scale {
            crate::calendar_timeline::CalendarScale::Day => self.calendar_day_view(window, cx),
            crate::calendar_timeline::CalendarScale::Week => self.calendar_week_view(window, cx),
            crate::calendar_timeline::CalendarScale::Month => {
                self.agenda_month_overview(window, cx)
            }
            crate::calendar_timeline::CalendarScale::Year => self.calendar_year_view(window, cx),
        }
    }

    fn agenda_month_overview(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let month = self.agenda.month;
        let first = month
            .checked_sub_days(Days::new(u64::from(month.weekday().num_days_from_monday())))
            .unwrap_or(month);
        let last = month
            .checked_add_days(Days::new(31))
            .and_then(|day| day.with_day(1))
            .and_then(|day| day.pred_opt())
            .unwrap_or(month);
        let week_count = (month.weekday().num_days_from_monday() + last.day()).div_ceil(7);
        let width = crate::view::shell_content_width(window);
        let cell_width = width / 7.;
        let cell_height = (f32::from(window.bounds().size.height) - 188.) / week_count as f32;
        let available_rows = ((cell_height - 28.) / 21.).floor().max(1.) as usize;
        let today = Local::now().date_naive();
        let mut weeks = Vec::new();
        for week in 0..week_count {
            let mut cells = Vec::new();
            for weekday in 0..7 {
                let Some(date) = first
                    .checked_add_days(Days::new(u64::from(week * 7 + weekday)))
                    .filter(|day| (1..=9999).contains(&day.year()))
                else {
                    cells.push(div().flex_1().min_w_0().h_full());
                    continue;
                };
                let items = self
                    .agenda
                    .month_days
                    .get(&date)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let check_ins: Vec<_> = self.life.check_ins_on(date).collect();
                let item_count = items.len() + check_ins.len();
                let item_limit = if item_count > available_rows {
                    available_rows.saturating_sub(1).max(1)
                } else {
                    available_rows
                };
                let invested = items
                    .iter()
                    .filter(|item| !item.planned && !item.moved && !item.rest)
                    .fold(0_i64, |total, item| total.saturating_add(item.seconds));
                let visible_check_ins = item_limit.saturating_sub(items.len());
                let hidden_check_ins: u64 = check_ins
                    .iter()
                    .skip(visible_check_ins)
                    .map(|(_, entry)| entry.count)
                    .sum();
                let in_month = date.month() == month.month();
                let foreground = if in_month && weekday < 5 { INK } else { MUTED };
                let mut content = div()
                    .debug_selector(move || format!("agenda-month-cell-content-{date}"))
                    .w(px((cell_width - 18.).max(0.)))
                    // Button's centered content wrapper cannot resolve a 100%
                    // height. Size this inner column explicitly so dates align
                    // at the top regardless of how many entries a day has.
                    .h(px((cell_height - 2.).max(0.)))
                    .py(px(3.))
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(1.))
                    .child(
                        div()
                            .debug_selector(move || format!("agenda-month-date-header-{date}"))
                            .w_full()
                            .h(px(20.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .child(
                                div()
                                    .size(px(20.))
                                    .rounded_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(if date == today { PAPER } else { foreground }))
                                    .when(date == today, |label| label.bg(rgb(INK)))
                                    .child(date.day().to_string()),
                            )
                            .when(hidden_check_ins > 0, |header| {
                                header.child(
                                    div()
                                        .id(SharedString::from(format!("agenda-check-in-{date}")))
                                        .debug_selector(move || format!("agenda-check-in-{date}"))
                                        .flex_shrink_0()
                                        .tooltip(move |window, cx| {
                                            Tooltip::new(format!("还有 {hidden_check_ins} 次打卡"))
                                                .build(window, cx)
                                        })
                                        .child(control_icon(
                                            Icon::new(IconName::Check).size(px(12.)),
                                            MUTED,
                                        )),
                                )
                            })
                            .when(invested > 0, |header| {
                                header.child(
                                    div()
                                        .debug_selector(move || {
                                            format!("agenda-month-invested-{date}")
                                        })
                                        .flex_1()
                                        .min_w_0()
                                        .text_right()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(MUTED))
                                        .child(compact_time(invested)),
                                )
                            }),
                    );
                for (index, item) in items.iter().enumerate() {
                    if index < item_limit {
                        let color = self.display_color(
                            item.tag_id,
                            item.tag_class,
                            item.tag_color.as_deref(),
                        );
                        let title_color = color.and_then(tag_text_color).unwrap_or(foreground);
                        // Moments stay neutral time markers; activity bullets use
                        // the live tag/class colour, defaulting to chart hues.
                        let indicator_color = if item.status == AgendaItemStatus::Moment {
                            MUTED
                        } else {
                            self.display_mark_color(
                                item.tag_id,
                                item.tag_class,
                                item.tag_color.as_deref(),
                            )
                        };
                        // A note already starts with its time and a dot. Reclaim the
                        // status column so even narrow days show HH:MM and some text.
                        let note = item.status == AgendaItemStatus::Moment;
                        let status_space = if note { 0. } else { 28. };
                        let text_width = (cell_width - 18. - 7. - status_space).max(0.);
                        let help = format!(
                            "{}\n{}{}",
                            item.title,
                            item.status.description(item.planned),
                            if item.rest { " · 休息" } else { "" }
                        );
                        content = content.child(
                            div()
                                .id(SharedString::from(format!(
                                    "agenda-month-item-{date}-{index}"
                                )))
                                .debug_selector(move || format!("agenda-month-item-{date}-{index}"))
                                .w_full()
                                .h(px(20.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .when(!self.agenda.popup_open, |row| {
                                    row.tooltip(move |window, cx| {
                                        Tooltip::new(help.clone()).build(window, cx)
                                    })
                                })
                                .child(
                                    div()
                                        .debug_selector(move || {
                                            format!("agenda-month-color-{date}-{index}")
                                        })
                                        .w(px(3.))
                                        .h(px(12.))
                                        .flex_shrink_0()
                                        .rounded(px(1.))
                                        .bg(rgb(indicator_color))
                                        .when(item.status == AgendaItemStatus::Moment, |mark| {
                                            mark.h(px(3.)).rounded_full()
                                        }),
                                )
                                .child(
                                    single_line(item.title.clone(), if note { 12. } else { 13. })
                                        .debug_selector(move || {
                                            format!("agenda-month-title-{date}-{index}")
                                        })
                                        .w(px(text_width))
                                        .flex_shrink_0()
                                        .text_color(rgb(title_color))
                                        .font_weight(if item.planned || item.moved {
                                            FontWeight::NORMAL
                                        } else {
                                            FontWeight::MEDIUM
                                        }),
                                )
                                .when(!note, |row| {
                                    row.child(
                                        single_line(item.status.label(), 11.)
                                            .debug_selector(move || {
                                                format!("agenda-month-status-{date}-{index}")
                                            })
                                            .w(px(24.))
                                            .flex_shrink_0()
                                            .text_right()
                                            .text_color(rgb(
                                                if item.status == AgendaItemStatus::Running {
                                                    INK
                                                } else {
                                                    MUTED
                                                },
                                            ))
                                            .font_weight(
                                                if item.status == AgendaItemStatus::Running {
                                                    FontWeight::MEDIUM
                                                } else {
                                                    FontWeight::NORMAL
                                                },
                                            ),
                                    )
                                }),
                        );
                    }
                }
                for (item, entry) in check_ins.into_iter().take(visible_check_ins) {
                    let id = item.id;
                    let detail = match entry.minutes {
                        Some(minutes) => format!(
                            "{}\n打卡 {} 次 · {}",
                            item.title,
                            entry.count,
                            crate::life_view::check_in_duration(minutes)
                        ),
                        None => format!("{}\n打卡 {} 次", item.title, entry.count),
                    };
                    content = content.child(
                        div()
                            .id(SharedString::from(format!(
                                "agenda-month-check-in-{date}-{id}"
                            )))
                            .debug_selector(move || format!("agenda-month-check-in-{date}-{id}"))
                            .w_full()
                            .h(px(20.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .when(!self.agenda.popup_open, |row| {
                                row.tooltip(move |window, cx| {
                                    Tooltip::new(detail.clone()).build(window, cx)
                                })
                            })
                            .child(control_icon(
                                Icon::new(IconName::Check).size(px(11.)),
                                MUTED,
                            ))
                            .child(
                                single_line(item.title.clone(), 13.)
                                    .w(px((cell_width - 33.).max(0.)))
                                    .flex_shrink_0()
                                    .text_color(rgb(foreground)),
                            ),
                    );
                }
                if item_count > item_limit {
                    content = content.child(
                        div()
                            .debug_selector(move || format!("agenda-month-more-{date}"))
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child(format!("另 {} 项", item_count - item_limit)),
                    );
                }
                let month_selected = self
                    .calendar
                    .month_selection
                    .filter(|sel| sel.has_multi_day() || sel.dragging)
                    .is_some_and(|sel| {
                        let (start, end) = sel.date_range();
                        date >= start && date <= end
                    });
                let cell_bg = if month_selected {
                    crate::view::SELECTED
                } else if date == today {
                    0xeff1f5
                } else if in_month && weekday >= 5 {
                    0xf9fafc
                } else if in_month {
                    PAPER
                } else {
                    CHROME
                };
                cells.push(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .border_r_1()
                        .border_b_1()
                        .border_color(rgb(LINE))
                        .child(
                            div()
                                .id(SharedString::from(format!("agenda-month-day-{date}")))
                                .debug_selector(move || {
                                    if month_selected {
                                        format!("agenda-month-day-selected-{date}")
                                    } else {
                                        format!("agenda-month-day-{date}")
                                    }
                                })
                                .relative()
                                .size_full()
                                .px(px(9.))
                                .bg(rgb(cell_bg))
                                .cursor_pointer()
                                .when(!month_selected, |cell| cell.hover(|s| s.bg(rgb(HOVER))))
                                .overflow_hidden()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                        this.begin_month_drag(
                                            date,
                                            event.position,
                                            event.modifiers.shift,
                                            window,
                                            cx,
                                        );
                                    }),
                                )
                                .on_mouse_move(cx.listener(
                                    move |this, event: &MouseMoveEvent, _, cx| {
                                        if this.calendar.month_selection.is_some_and(|s| s.dragging)
                                            && event.dragging()
                                        {
                                            this.extend_month_drag(date, cx);
                                        }
                                    },
                                ))
                                .when(month_selected, |cell| {
                                    cell.child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .left_0()
                                            .right_0()
                                            .h(px(2.))
                                            .bg(rgb(INK)),
                                    )
                                })
                                .child(content),
                        ),
                );
            }
            weeks.push(div().flex_1().min_h_0().w_full().flex().children(cells));
        }
        div()
            .debug_selector(|| "manager-content".into())
            .track_focus(&self.agenda.calendar_focus)
            .tab_stop(false)
            .flex_1()
            .min_h_0()
            .w_full()
            .max_w(px(crate::view::CONTENT_MAX_WIDTH))
            .mx_auto()
            .px(px(crate::view::shell_gutter(window)))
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
                        .debug_selector(|| "agenda-overview-grid".into())
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .child(div().h(px(28.)).flex_shrink_0().flex().children(
                            ["周一", "周二", "周三", "周四", "周五", "周六", "周日"].map(|day| {
                                div()
                                    .flex_1()
                                    .pl(px(9.))
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(if day == "周六" || day == "周日" {
                                        MUTED
                                    } else {
                                        INK
                                    }))
                                    .child(day)
                            }),
                        ))
                        .child({
                            let view = cx.entity().downgrade();
                            div()
                                .relative()
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .border_t_1()
                                .border_l_1()
                                .border_color(rgb(LINE))
                                .child(
                                    canvas(
                                        move |bounds, _, cx| {
                                            let _ = view.update(cx, |this, _| {
                                                this.calendar.month_grid_bounds = Some(bounds);
                                                this.calendar.month_grid_meta =
                                                    Some((first, week_count));
                                            });
                                        },
                                        |_, _, _, _| {},
                                    )
                                    .absolute()
                                    .inset_0()
                                    .size_full(),
                                )
                                .children(weeks)
                        }),
                )
            })
            .when_some(
                self.month_range_record_dialog(window, cx),
                |body, dialog| body.child(dialog),
            )
            .when(
                self.agenda.popup_open && (self.agenda.editor_visible || !self.storage_failed),
                |body| body.child(self.agenda_popover(window, cx)),
            )
    }

    pub(crate) fn agenda_selected_detail(&self, cx: &mut Context<Self>) -> Option<Div> {
        if let Some(plan) = self
            .agenda
            .plans
            .iter()
            .find(|plan| Some(plan.id) == self.agenda.selected_plan)
        {
            return Some(self.agenda_plan_detail(plan, cx));
        }
        if let Some(session) = self
            .agenda
            .records
            .iter()
            .find(|record| Some(record.id) == self.agenda.selected_record)
        {
            let id = session.id;
            let editable = session.finished_at.is_some()
                && session
                    .intervals
                    .iter()
                    .all(|interval| interval.end.is_some());
            let edit = session.clone();
            let date = self.agenda.date;
            let (start, end) = day_bounds(date);
            return Some(
                detail_section()
                    .debug_selector(|| "agenda-record-detail".into())
                    .child(detail_title("agenda-record-title", &session.title))
                    .child(field_label(&format!(
                        "{} · 当天{} {}",
                        self.agenda_record_status(session).description(false),
                        if session.tag_kind == TagKind::Rest {
                            "休息"
                        } else {
                            "计时"
                        },
                        short_time(session.elapsed_between(start, end, self.now))
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .when(editable, |row| {
                                row.child(
                                    crate::view::outlined_button("agenda-record-edit")
                                        .debug_selector(|| "agenda-record-edit".into())
                                        .h(px(36.))
                                        .unavailable(self.storage_failed)
                                        .child(control_label("编辑", INK))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.edit_record(edit.clone(), window, cx)
                                        })),
                                )
                                .child(
                                    button("agenda-record-delete")
                                        .debug_selector(|| "agenda-record-delete".into())
                                        .custom(crate::view::quiet_variant(cx))
                                        .h(px(36.))
                                        .unavailable(self.storage_failed)
                                        .child(control_label("删除计时记录", DESTRUCTIVE))
                                        .on_click(cx.listener(
                                            move |this, event: &ClickEvent, window, cx| {
                                                if event.click_count() == 1 {
                                                    this.delete_record(id, window, cx)
                                                }
                                            },
                                        )),
                                )
                            })
                            .when(session.finished_at.is_none(), |row| {
                                row.child(
                                    crate::view::outlined_button("agenda-record-timer")
                                        .debug_selector(|| "agenda-record-timer".into())
                                        .h(px(36.))
                                        .child(control_label("返回计时", INK))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.select_session(id, window, cx)
                                        })),
                                )
                            })
                            .child(
                                button("agenda-record-open")
                                    .custom(crate::view::quiet_variant(cx))
                                    .h(px(36.))
                                    .child(control_label("查看记录", INK))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.select_record_date(date, cx);
                                        this.navigate(Page::Records, window, cx);
                                        this.record_details = Some(id);
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }
        self.agenda
            .completed_tasks
            .iter()
            .find(|task| Some(task.id) == self.agenda.selected_completion)
            .map(|task| {
                let id = task.id;
                detail_section()
                    .debug_selector(|| "agenda-completion-detail".into())
                    .child(detail_title("agenda-completion-title", &task.title))
                    .child(field_label("已完成 · 当天未计时"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(
                                crate::view::outlined_button("agenda-completion-edit")
                                    .debug_selector(|| "agenda-completion-edit".into())
                                    .h(px(36.))
                                    .unavailable(self.storage_failed)
                                    .child(control_label("编辑", INK))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.edit_completion(id, window, cx)
                                    })),
                            )
                            .child(
                                button("agenda-completion-delete")
                                    .debug_selector(|| "agenda-completion-delete".into())
                                    .custom(crate::view::quiet_variant(cx))
                                    .h(px(36.))
                                    .unavailable(self.storage_failed)
                                    .child(control_label("删除完成事项", DESTRUCTIVE))
                                    .on_click(cx.listener(
                                        move |this, event: &ClickEvent, window, cx| {
                                            if event.click_count() == 1 {
                                                this.delete_completion(id, window, cx)
                                            }
                                        },
                                    )),
                            ),
                    )
            })
    }

    fn agenda_plan_detail(&self, plan: &PlanEntry, cx: &mut Context<Self>) -> Div {
        let id = plan.id;
        let done = self.agenda_plan_is_done(plan);
        let task_completed = self
            .agenda
            .completed_tasks
            .iter()
            .any(|task| task.id == plan.task_id);
        let moved = plan.moved_to.is_some();
        let task_open = self
            .tasks
            .iter()
            .any(|task| task.id == plan.task_id && task.completed_at.is_none());
        let can_start =
            !done && !moved && task_open && self.agenda.date == Local::now().date_naive();
        let actuals = self.agenda_plan_actuals(id);
        let (start, end) = day_bounds(self.agenda.date);
        let seconds: i64 = actuals
            .iter()
            .map(|record| record.elapsed_between(start, end, self.now))
            .sum();
        detail_section()
            .debug_selector(|| "agenda-plan-detail".into())
            .child(detail_title("agenda-plan-title", &plan.title))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(MUTED))
                    .whitespace_normal()
                    .child(format!(
                        "计划 {}–{}{}{}",
                        minute_label(plan.start_minute),
                        minute_label(plan.end_minute),
                        if moved {
                            " · 已移到其他日期"
                        } else {
                            ""
                        },
                        if seconds > 0 {
                            format!(" · 任务今日累计 {}", short_time(seconds))
                        } else {
                            String::new()
                        }
                    )),
            )
            .when(!plan.note.is_empty(), |detail| {
                detail.child(
                    div()
                        .id("agenda-detail-note-scroll")
                        .max_h(px(56.))
                        .overflow_y_scroll()
                        .text_size(px(14.))
                        .whitespace_normal()
                        .child(plan.note.clone()),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .when(!moved, |row| {
                        row.child(
                            crate::control_style::start_button(
                                "agenda-plan-start",
                                "开始计时",
                                action_icon("play").size(px(14.)),
                                !can_start || self.storage_failed,
                            )
                            .debug_selector(|| "agenda-plan-start".into())
                            .h(px(36.))
                            .tooltip(if self.agenda.date != Local::now().date_naive() {
                                "只能开始今天的安排"
                            } else if done {
                                "这次安排已完成"
                            } else if !task_open {
                                "对应任务已完成，请添加新的安排"
                            } else {
                                "开始此任务计时，已有暂停轮次会继续"
                            })
                            .on_click(cx.listener(
                                move |this, event: &ClickEvent, window, cx| {
                                    if event.click_count() == 1 {
                                        this.start_plan_timer(id, window, cx)
                                    }
                                },
                            )),
                        )
                        .child(
                            crate::view::outlined_button("agenda-plan-done")
                                .debug_selector(|| "agenda-plan-done".into())
                                .h(px(36.))
                                .unavailable(self.storage_failed || task_completed)
                                .child(control_label(
                                    if task_completed {
                                        "任务已完成"
                                    } else if done {
                                        "撤销完成"
                                    } else {
                                        "标记完成"
                                    },
                                    if task_completed { MUTED } else { INK },
                                ))
                                .tooltip(if task_completed {
                                    "对应任务已完成，实际记录会保留"
                                } else {
                                    "只更改这次安排的勾选状态，计时和任务记录保留"
                                })
                                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                                    if event.click_count() == 1 {
                                        this.toggle_plan_done(id, cx)
                                    }
                                })),
                        )
                        .child(
                            button("agenda-plan-edit")
                                .debug_selector(|| "agenda-plan-edit".into())
                                .custom(crate::view::quiet_variant(cx))
                                .h(px(36.))
                                .unavailable(self.storage_failed)
                                .child(control_label("编辑", MUTED))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.edit_plan(id, window, cx)
                                })),
                        )
                    })
                    .when(!done && !moved, |row| {
                        row.child(
                            button("agenda-plan-tomorrow")
                                .debug_selector(|| "agenda-plan-tomorrow".into())
                                .custom(crate::view::quiet_variant(cx))
                                .h(px(36.))
                                .unavailable(self.storage_failed)
                                .child(control_label("移到明天", MUTED))
                                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                                    if event.click_count() == 1 {
                                        this.move_plan_tomorrow(id, cx)
                                    }
                                })),
                        )
                    })
                    .child(
                        button("agenda-plan-delete")
                            .debug_selector(|| "agenda-plan-delete".into())
                            .custom(crate::view::quiet_variant(cx))
                            .size(px(36.))
                            .ml(px(8.))
                            .unavailable(self.storage_failed)
                            .icon(control_icon(
                                action_icon("trash").size(px(14.)),
                                DESTRUCTIVE,
                            ))
                            .tooltip("删除安排，任务与实际记录保留")
                            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                                if event.click_count() == 1 {
                                    this.delete_plan(id, window, cx)
                                }
                            })),
                    ),
            )
    }
}

fn detail_title(selector: &'static str, title: &str) -> Div {
    div()
        .debug_selector(move || selector.into())
        .flex_shrink_0()
        .text_size(px(17.))
        .text_color(rgb(INK))
        .whitespace_normal()
        .child(title.to_owned())
}

fn detail_section() -> Div {
    div()
        .flex_shrink_0()
        .border_t_1()
        .border_color(rgb(LINE))
        .pt(px(14.))
        .flex()
        .flex_col()
        .gap(px(8.))
}

fn minute_label(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}
