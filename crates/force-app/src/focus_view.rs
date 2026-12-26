use chrono::{Local, TimeZone};
use force_core::{Session, TagKind};
use gpui::{prelude::*, *};
use gpui_component::{
    IconName,
    button::ButtonVariants,
    scroll::{Scrollbar, ScrollbarShow},
    tooltip::Tooltip,
};

use crate::{
    label::single_line,
    model::ForceView,
    view::{
        CHART_BLUE, CONTROL_LINE, ControlState, DESTRUCTIVE, INK, LINE, MUTED, PAPER, SURFACE,
        TASK_SIDEBAR_WIDTH, TASK_TAG_WIDTH, action_icon, button, choice_button, clock,
        compact_time, control_icon, control_label, field, field_label, outlined_button,
        page_heading, primary_button, section_heading, selection_button, short_time,
        surface_gradient, task_heading, timer_font,
    },
};

impl ForceView {
    fn today_overview(&self, compact: bool, cx: &App) -> Div {
        let fraction =
            (self.today.focus_seconds as f32 / (self.goal.max(1) as f32 * 60.)).clamp(0., 1.);
        let total = compact_time(self.today.focus_seconds);
        let goal = compact_time(i64::from(self.goal) * 60);
        let remaining = i64::from(self.goal) * 60 - self.today.focus_seconds;
        let progress = if remaining <= 0 {
            "今日目标已达成".to_owned()
        } else {
            format!("还差 {}", short_time(remaining))
        };
        let summary = format!("今日专注 {total}，每日目标 {goal}，{progress}");
        div()
            .debug_selector(|| "focus-summary".into())
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .pb(px(if compact { 16. } else { 24. }))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .gap(px(32.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_baseline()
                            .gap(px(12.))
                            .child(section_heading("今日专注").text_size(px(15.)))
                            .child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(
                                if remaining <= 0 {
                                    progress
                                } else {
                                    Local::now().format("%-m月%-d日").to_string()
                                },
                            )),
                    )
                    .child(
                        div()
                            .id("focus-goal")
                            .debug_selector(|| "focus-goal".into())
                            .max_w(px(300.))
                            .flex_shrink_0()
                            .flex()
                            .items_baseline()
                            .gap(px(8.))
                            .tooltip(move |window, cx| {
                                Tooltip::new(summary.clone()).build(window, cx)
                            })
                            .child(
                                div()
                                    .debug_selector(|| "focus-day-total".into())
                                    .font(timer_font(cx))
                                    .text_size(px(22.))
                                    .line_height(relative(1.2))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(total),
                            )
                            .child(
                                div()
                                    .debug_selector(|| "focus-day-target".into())
                                    .font(timer_font(cx))
                                    .text_size(px(13.))
                                    .text_color(rgb(MUTED))
                                    .child(format!("/ {goal}")),
                            ),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "focus-day-progress".into())
                    .h(px(4.))
                    .w_full()
                    .rounded_full()
                    .overflow_hidden()
                    .bg(rgb(LINE))
                    .child(
                        div()
                            .h_full()
                            .w(relative(fraction))
                            .bg(surface_gradient(0x1d1d1f, 0x55555b, 90.)),
                    ),
            )
    }

    pub(crate) fn storage_notice(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p_3()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(DESTRUCTIVE))
                    .child("无法读写本地数据。原文件已保留。"),
            )
            .child(
                outlined_button("retry-storage")
                    .debug_selector(|| "retry-storage".into())
                    .child(control_label("重试", INK))
                    .on_click(cx.listener(|this, _, window, cx| {
                        let preserve_goal_draft = this.goal_has_unsaved_changes(cx);
                        this.open_store(cx);
                        if !this.storage_failed && !preserve_goal_draft {
                            let goal = this.goal.to_string();
                            this.goal_input
                                .update(cx, |input, cx| input.set_value(goal, window, cx));
                        }
                    })),
            )
    }

    pub(crate) fn focus_panel(
        &self,
        compact: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        // Summary and task navigation stay in place while only the operation
        // changes between preparing, running and the last round's receipt.
        div()
            .debug_selector(|| "manager-content".into())
            .flex_1()
            .min_h_0()
            .w_full()
            .max_w(px(crate::view::CONTENT_MAX_WIDTH))
            .mx_auto()
            .px(px(crate::view::shell_gutter(window)))
            .pt(px(if compact { 18. } else { 22. }))
            .pb(px(if compact { 16. } else { 28. }))
            .flex()
            .flex_col()
            .child(self.today_overview(compact, cx))
            .when(self.storage_failed, |body| {
                body.child(self.storage_notice(cx))
            })
            .when(!self.storage_failed, |body| {
                body.child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .gap(px(32.))
                        .child(
                            div()
                                .debug_selector(|| "focus-operation-viewport".into())
                                .relative()
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .child(
                                    div()
                                        .id("focus-operation")
                                        .debug_selector(|| "focus-operation".into())
                                        .size_full()
                                        .overflow_y_scroll()
                                        .track_scroll(&self.panel_scroll[0])
                                        .pr(px(4.))
                                        .pb(px(8.))
                                        .child(if let Some(session) = &self.completed {
                                            self.completed_panel(session, cx).into_any_element()
                                        } else if !self.preparing
                                            && let Some(session) = self.current_session()
                                        {
                                            self.running_panel(session, compact, cx)
                                                .into_any_element()
                                        } else {
                                            self.prepare_panel(compact, cx).into_any_element()
                                        }),
                                )
                                .child(scroll_rail(
                                    "focus-operation-scrollbar",
                                    &self.panel_scroll[0],
                                )),
                        )
                        .child(self.task_list(cx)),
                )
            })
    }

    fn prepare_panel(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let no_focus_tags = !self.tags.iter().any(|tag| tag.kind == TagKind::Focus);
        let disabled = !self.can_start_task(cx);
        // An unselected new form is incomplete, not an error. Removed
        // activities retain their nonzero identity and still need a warning.
        let activity_error = self
            .task_tag_error()
            .filter(|_| !self.is_new_task_form() || self.selected_tag != 0);
        let duration_error = self
            .timer_duration_error(cx)
            .filter(|_| !self.timer_input.read(cx).value().trim().is_empty());
        div()
            .debug_selector(|| "focus-form".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(if compact { 10. } else { 12. }))
            .child(
                div()
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        page_heading(if self.selected_task.is_some() {
                            "任务详情"
                        } else {
                            "新任务"
                        })
                        .text_size(px(24.)),
                    )
                    .when(self.task_has_unsaved_changes(cx), |row| {
                        row.child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(
                                    button("reset-task")
                                        .debug_selector(|| "reset-task".into())
                                        .custom(crate::view::quiet_variant(cx))
                                        .h(px(32.))
                                        .child(control_label("撤销", MUTED))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.reset_task_changes(window, cx)
                                        })),
                                )
                                .child(
                                    outlined_button("save-task")
                                        .debug_selector(|| "save-task".into())
                                        .h(px(32.))
                                        .unavailable(!self.can_save_task(cx))
                                        .child(control_label(
                                            "保存",
                                            if self.can_save_task(cx) { INK } else { MUTED },
                                        ))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.save_task_changes(cx);
                                        })),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .debug_selector(|| "task-tag-field".into())
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child({
                        let recent = if !no_focus_tags && self.selected_task.is_none() {
                            self.recent_focus_tags(3)
                        } else {
                            Vec::new()
                        };
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(field_label("活动"))
                            .when_some(
                                crate::tag_picker::recent_chips_row(
                                    "focus-recent-tag",
                                    &recent,
                                    self.selected_tag,
                                    cx,
                                    |this, id, window, cx| {
                                        if this
                                            .tags
                                            .iter()
                                            .any(|tag| tag.id == id && tag.kind == TagKind::Focus)
                                        {
                                            this.selected_tag = id;
                                            if this.task_input.read(cx).value().trim().is_empty() {
                                                this.task_input.update(cx, |input, cx| {
                                                    input.focus(window, cx)
                                                });
                                            }
                                            cx.notify();
                                        }
                                    },
                                ),
                                |header, row| header.child(row),
                            )
                    })
                    .when(no_focus_tags, |body| {
                        body.child(
                            div()
                                .id("empty-activity-entry")
                                .track_focus(&self.tag_picker.focus_handle(cx))
                                .tab_stop(false)
                                .w_full()
                                .h(px(40.))
                                .rounded(px(6.))
                                .border_1()
                                .border_color(rgb(CONTROL_LINE))
                                .focus(|style| style.border_color(rgb(INK)))
                                .on_key_down(cx.listener(
                                    |this, event: &KeyDownEvent, window, cx| {
                                        if this.tag_picker.focus_handle(cx).is_focused(window)
                                            && !event.keystroke.modifiers.platform
                                            && !event.keystroke.modifiers.control
                                            && !event.keystroke.modifiers.alt
                                            && matches!(
                                                event.keystroke.key.as_str(),
                                                "enter" | "space" | " "
                                            )
                                        {
                                            this.open_tag_settings(window, cx);
                                            cx.stop_propagation();
                                        }
                                    },
                                ))
                                .child(
                                    outlined_button("add-focus-tag")
                                        .debug_selector(|| "add-focus-tag".into())
                                        .w_full()
                                        .h(px(38.))
                                        .border_0()
                                        .icon(control_icon(IconName::Plus, INK))
                                        .child(control_label("添加活动", INK))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.open_tag_settings(window, cx)
                                        })),
                                ),
                        )
                    })
                    .when(!no_focus_tags, |body| {
                        body.child(
                            div()
                                .id("task-tag-picker")
                                .w_full()
                                .h(px(40.))
                                .child(self.tag_picker.clone()),
                        )
                    })
                    .when_some(activity_error, |body, message| {
                        body.child(
                            div()
                                .debug_selector(|| "task-tag-error".into())
                                .text_size(px(13.))
                                .text_color(rgb(DESTRUCTIVE))
                                .child(message),
                        )
                    }),
            )
            .child(
                div()
                    .debug_selector(|| "task-description-field".into())
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(field_label("说明（可选）"))
                    .child(field(&self.task_input).text_size(px(14.)))
                    .when_some(self.task_title_error(cx), |body, message| {
                        body.child(
                            div()
                                .debug_selector(|| "task-title-error".into())
                                .text_size(px(13.))
                                .text_color(rgb(DESTRUCTIVE))
                                .child(message),
                        )
                    }),
            )
            .child(
                div()
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .debug_selector(|| "task-mode-field".into())
                            .h(px(36.))
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(field_label("计时方式").w(px(80.)).flex_shrink_0())
                            .child(
                                div()
                                    .w(px(TASK_TAG_WIDTH))
                                    .h(px(36.))
                                    .p(px(2.))
                                    .rounded(px(6.))
                                    .bg(rgb(SURFACE))
                                    .flex()
                                    .children(
                                        [(false, "正计时"), (true, "倒计时")].into_iter().map(
                                            |(countdown, label)| {
                                                let selected = self.countdown == countdown;
                                                selection_button(
                                                    if countdown {
                                                        "duration-custom"
                                                    } else {
                                                        "duration-0"
                                                    },
                                                    selected,
                                                    cx,
                                                )
                                                .debug_selector(move || {
                                                    if countdown {
                                                        "duration-custom".into()
                                                    } else {
                                                        "duration-0".into()
                                                    }
                                                })
                                                .h(px(32.))
                                                .flex_1()
                                                .px(px(8.))
                                                .tooltip(if countdown {
                                                    "设定时长，到时自动结束"
                                                } else {
                                                    "从零开始累计，手动结束计时"
                                                })
                                                .child(control_label(
                                                    label,
                                                    if selected { INK } else { MUTED },
                                                ))
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        if countdown {
                                                            this.choose_custom_duration(window, cx);
                                                        } else {
                                                            this.choose_timer_preset(0, window, cx);
                                                        }
                                                    },
                                                ))
                                            },
                                        ),
                                    ),
                            ),
                    )
                    .when(self.countdown, |body| {
                        body.child(
                            div()
                                .debug_selector(|| "timer-setup".into())
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .h(px(40.))
                                        .flex()
                                        .items_center()
                                        .gap(px(12.))
                                        .child(field_label("本轮时长").w(px(80.)).flex_shrink_0())
                                        .child(
                                            div()
                                                .debug_selector(|| "duration-input".into())
                                                .w(px(88.))
                                                .flex_shrink_0()
                                                .child(field(&self.timer_input).text_size(px(16.))),
                                        )
                                        .child(control_label("分钟", MUTED).flex_shrink_0())
                                        .child(div().flex().flex_shrink_0().gap(px(6.)).children(
                                            [25, 45, 60].into_iter().map(|minutes| {
                                                let selected = self
                                                    .timer_input
                                                    .read(cx)
                                                    .value()
                                                    .trim()
                                                    .parse::<u32>()
                                                    .ok()
                                                    == Some(minutes);
                                                selection_button(
                                                    ("duration", minutes as u64),
                                                    selected,
                                                    cx,
                                                )
                                                .debug_selector(move || {
                                                    format!("duration-{minutes}")
                                                })
                                                .h(px(30.))
                                                .w(px(44.))
                                                .px(px(4.))
                                                .bg(rgb(PAPER))
                                                .border_color(rgb(if selected {
                                                    INK
                                                } else {
                                                    CONTROL_LINE
                                                }))
                                                .tooltip(format!("倒计时 {minutes} 分钟"))
                                                .child(control_label(
                                                    minutes.to_string(),
                                                    if selected { INK } else { MUTED },
                                                ))
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.choose_timer_preset(
                                                            minutes, window, cx,
                                                        )
                                                    },
                                                ))
                                            }),
                                        )),
                                )
                                .child(
                                    div()
                                        .debug_selector(|| "timer-duration-feedback".into())
                                        .ml(px(92.))
                                        .h(px(20.))
                                        .flex_shrink_0()
                                        .when_some(duration_error, |body, message| {
                                            body.child(
                                                div()
                                                    .debug_selector(|| {
                                                        "timer-duration-error".into()
                                                    })
                                                    .text_size(px(13.))
                                                    .text_color(rgb(DESTRUCTIVE))
                                                    .child(message),
                                            )
                                        }),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .debug_selector(|| "prepare-actions".into())
                    .pt(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        crate::control_style::start_button(
                            "start-focus",
                            if self.browsing_other_timer() {
                                "切换并开始".to_owned()
                            } else {
                                "开始计时".to_owned()
                            },
                            action_icon("play").size(px(14.)),
                            disabled,
                        )
                        .debug_selector(|| "start-focus".into())
                        .tooltip(if self.task_tag_error().is_some() {
                            "先选择活动"
                        } else if self.task_has_unsaved_changes(cx) {
                            "先保存或撤销修改"
                        } else if self.browsing_other_timer() {
                            "暂停当前计时或结束当前休息，再开始所选任务；已计时间保留"
                        } else {
                            "开始所选任务的本次计时"
                        })
                        .h(px(44.))
                        .w(px(144.))
                        .on_click(cx.listener(|this, _, window, cx| this.start(window, cx))),
                    )
                    .when(self.selected_task.is_none(), |row| {
                        row.child(
                            outlined_button("save-new-task")
                                .debug_selector(|| "save-new-task".into())
                                .h(px(44.))
                                .w(px(94.))
                                .bg(rgb(PAPER))
                                .border_color(rgb(if self.can_save_task(cx) {
                                    CONTROL_LINE
                                } else {
                                    LINE
                                }))
                                .unavailable(!self.can_save_task(cx))
                                .child(control_label(
                                    "保存任务",
                                    if self.can_save_task(cx) { INK } else { MUTED },
                                ))
                                .tooltip("加入任务列表，稍后再开始计时")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_task_changes(cx);
                                })),
                        )
                    }),
            )
            .when_some(
                self.selected_task.filter(|id| {
                    !self
                        .active
                        .iter()
                        .any(|session| session.task_id == Some(*id))
                }),
                |body, _id| {
                    body.child(
                        button("complete-task")
                            .debug_selector(|| "complete-task".into())
                            .custom(crate::view::quiet_variant(cx))
                            .h(px(36.))
                            .w(px(112.))
                            .child(control_label("完成任务", MUTED))
                            .tooltip(if self.task_has_unsaved_changes(cx) {
                                "先保存或撤销修改"
                            } else {
                                "从任务列表移出，保留全部计时记录"
                            })
                            .unavailable(self.task_has_unsaved_changes(cx))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.complete_current_task(window, cx)
                            })),
                    )
                },
            )
    }

    fn task_list(&self, cx: &mut Context<Self>) -> Div {
        self.task_list_sized(TASK_SIDEBAR_WIDTH, cx)
    }

    fn task_list_sized(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let tasks: Vec<_> = self
            .tasks
            .iter()
            .filter(|task| task.completed_at.is_none())
            .collect();
        let standalone: Vec<_> = self
            .active
            .iter()
            .filter(|session| session.task_id.is_none())
            .collect();
        let text_width = (width - 26.).max(0.);
        div()
            .debug_selector(|| "focus-tasks".into())
            .w(px(width))
            .flex_shrink_0()
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .debug_selector(|| "task-list-heading".into())
                    .h(px(32.))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(8.))
                            .child(section_heading("任务").text_size(px(14.)))
                            .child(
                                div()
                                    .debug_selector(|| "task-count".into())
                                    .text_size(px(13.))
                                    .text_color(rgb(MUTED))
                                    .child((tasks.len() + standalone.len()).to_string()),
                            ),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "task-list-viewport".into())
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("task-list-scroll")
                            .debug_selector(|| "task-list-scroll".into())
                            .size_full()
                            .track_scroll(&self.task_scroll)
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .when(tasks.is_empty() && standalone.is_empty(), |list| {
                                list.child(
                                    crate::view::empty_hint(
                                        "选好活动后，就可以保存任务或直接计时。",
                                    )
                                    .line_height(px(20.)),
                                )
                            })
                            .children(tasks.into_iter().map(|task| {
                                let id = task.id;
                                let selected = self.selected_task == Some(id);
                                let active = self
                                    .active
                                    .iter()
                                    .find(|session| session.task_id == Some(id));
                                let running = active.is_some_and(Session::is_running);
                                let status = active.map_or_else(
                                    || {
                                        if task.total_seconds == 0 {
                                            "未开始".to_owned()
                                        } else {
                                            format!("累计 {}", compact_time(task.total_seconds))
                                        }
                                    },
                                    |session| {
                                        format!(
                                            "{} · {}",
                                            if session.is_running() {
                                                "计时中"
                                            } else {
                                                "已暂停"
                                            },
                                            compact_time(session.elapsed_at(self.now))
                                        )
                                    },
                                );
                                let status = activity_status(&task.tag_name, &task.title, &status);
                                let help = format!(
                                    "{}\n{}",
                                    activity_title(&task.tag_name, &task.title),
                                    status
                                );
                                choice_button(("task-row", id as u64), selected, SURFACE, cx)
                                    .debug_selector(move || format!("task-row-{id}"))
                                    .w_full()
                                    .h(px(64.))
                                    .px(px(12.))
                                    .rounded(px(9.))
                                    .border_0()
                                    .when(selected, |row| {
                                        row.bg(surface_gradient(0xeff1f6, 0xe5e8ef, 180.))
                                    })
                                    .justify_start()
                                    .flex_shrink_0()
                                    .tooltip(help)
                                    .child(
                                        div()
                                            .debug_selector(move || format!("task-column-{id}"))
                                            .w(px(text_width))
                                            .relative()
                                            .flex_shrink_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .when(selected, |column| {
                                                column.child(
                                                    div()
                                                        .absolute()
                                                        .left(px(-9.))
                                                        .rounded_full()
                                                        .top(px(4.))
                                                        .bottom(px(4.))
                                                        .w(px(2.))
                                                        .bg(rgb(INK)),
                                                )
                                            })
                                            .child(
                                                single_line(task.title.clone(), 14.)
                                                    .debug_selector(move || {
                                                        format!("task-title-{id}")
                                                    })
                                                    .font_weight(if selected {
                                                        FontWeight::MEDIUM
                                                    } else {
                                                        FontWeight::NORMAL
                                                    })
                                                    .text_color(rgb(INK)),
                                            )
                                            .child(
                                                single_line(status, 13.)
                                                    .debug_selector(move || {
                                                        format!("task-status-{id}")
                                                    })
                                                    .text_color(rgb(if running {
                                                        INK
                                                    } else {
                                                        MUTED
                                                    }))
                                                    .when(running, |line| {
                                                        line.font_weight(FontWeight::MEDIUM)
                                                    }),
                                            ),
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.select_task(id, window, cx)
                                    }))
                            }))
                            .children(standalone.into_iter().map(|session| {
                                let id = session.id;
                                let selected = self.selected_session == Some(id);
                                let state = if session.is_running() {
                                    "计时中"
                                } else {
                                    "已暂停"
                                };
                                let status = activity_status(
                                    &session.tag_name,
                                    &session.title,
                                    &format!(
                                        "{} · {}",
                                        state,
                                        compact_time(session.elapsed_at(self.now))
                                    ),
                                );
                                let help = format!(
                                    "{}\n{}",
                                    activity_title(&session.tag_name, &session.title),
                                    status
                                );
                                choice_button(("standalone-task", id as u64), selected, SURFACE, cx)
                                    .w_full()
                                    .h(px(64.))
                                    .px(px(12.))
                                    .rounded(px(9.))
                                    .border_0()
                                    .when(selected, |row| {
                                        row.bg(surface_gradient(0xeff1f6, 0xe5e8ef, 180.))
                                    })
                                    .justify_start()
                                    .flex_shrink_0()
                                    .tooltip(help)
                                    .child(
                                        div()
                                            .w(px(text_width))
                                            .relative()
                                            .flex_shrink_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .when(selected, |column| {
                                                column.child(
                                                    div()
                                                        .absolute()
                                                        .left(px(-9.))
                                                        .rounded_full()
                                                        .top(px(4.))
                                                        .bottom(px(4.))
                                                        .w(px(2.))
                                                        .bg(rgb(INK)),
                                                )
                                            })
                                            .child(
                                                single_line(session.title.clone(), 14.)
                                                    .font_weight(if selected {
                                                        FontWeight::MEDIUM
                                                    } else {
                                                        FontWeight::NORMAL
                                                    })
                                                    .text_color(rgb(INK)),
                                            )
                                            .child(
                                                single_line(status, 13.)
                                                    .text_color(rgb(if session.is_running() {
                                                        INK
                                                    } else {
                                                        MUTED
                                                    }))
                                                    .when(session.is_running(), |line| {
                                                        line.font_weight(FontWeight::MEDIUM)
                                                    }),
                                            ),
                                    )
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.select_session(id, window, cx)
                                    }))
                            })),
                    )
                    .child(scroll_rail("task-list-scrollbar", &self.task_scroll)),
            )
    }

    fn running_panel(
        &self,
        session: &Session,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let elapsed = session.elapsed_at(self.now);
        let rest = session.tag_kind == TagKind::Rest;
        let paused = session.is_paused();
        let remaining = session
            .target_seconds
            .unwrap_or(0)
            .saturating_sub(elapsed)
            .max(0);
        let end = Local
            .timestamp_opt(self.now.saturating_add(remaining), 0)
            .single();
        let caption = if session.target_seconds.is_none() {
            "已用时间"
        } else {
            "剩余时间"
        };
        let detail = session.target_seconds.map(|target| {
            if paused {
                format!("已用 {} / 共 {}", short_time(elapsed), short_time(target))
            } else {
                format!(
                    "预计 {} 结束",
                    end.map_or(String::new(), |end| end.format("%H:%M").to_string())
                )
            }
        });
        div()
            .debug_selector(|| "focus-running".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(24.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(field_label(if paused {
                        "已暂停"
                    } else if rest {
                        "休息中"
                    } else {
                        "计时中"
                    }))
                    .child(task_heading(&session.tag_name))
                    .when(session.tag_name.trim() != session.title.trim(), |body| {
                        let name = session.title.clone();
                        body.child(
                            div()
                                .id("focus-session-tag")
                                .debug_selector(|| "focus-session-description".into())
                                .tooltip(move |window, cx| {
                                    Tooltip::new(name.clone()).build(window, cx)
                                })
                                .child(
                                    div()
                                        .text_size(px(14.))
                                        .line_height(relative(1.5))
                                        .line_clamp(2)
                                        .text_color(rgb(MUTED))
                                        .child(session.title.clone()),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(13.))
                            .text_color(rgb(MUTED))
                            .child(caption)
                            .when(!rest && self.editing_duration != Some(session.id), |row| {
                                let id = session.id;
                                row.child(
                                    button("edit-duration")
                                        .debug_selector(|| "edit-duration".into())
                                        .custom(crate::view::quiet_variant(cx))
                                        .h(px(24.))
                                        .px(px(8.))
                                        .flex_shrink_0()
                                        .child(control_label("调整时长", MUTED))
                                        .tooltip("调整本次计时的总时长，保留已用时间")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.begin_duration_edit(id, window, cx)
                                        })),
                                )
                            }),
                    )
                    .child(timer_readout(
                        if session.target_seconds.is_some() {
                            remaining
                        } else {
                            elapsed
                        },
                        compact,
                        cx,
                    ))
                    .when_some(detail, |body, detail| body.child(field_label(&detail))),
            )
            .when(!rest && self.editing_duration == Some(session.id), |body| {
                body.child(self.session_duration_control(session, cx))
            })
            .when_some(
                session.target_seconds.filter(|target| *target > 0),
                |body, target| body.child(countdown_progress(elapsed, target)),
            )
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .flex_wrap()
                    .when(rest, |row| {
                        row.child(
                            primary_button("return-from-rest")
                                .debug_selector(|| "return-from-rest".into())
                                .w(px(144.))
                                .h(px(44.))
                                .child(control_label(
                                    if self.return_focus_task().is_some() {
                                        "继续任务"
                                    } else {
                                        "结束休息"
                                    },
                                    crate::control_style::START_FOREGROUND,
                                ))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.return_to_task(window, cx)
                                })),
                        )
                    })
                    .child(
                        (if rest {
                            outlined_button("running-pause")
                        } else {
                            primary_button("running-pause")
                        })
                        .debug_selector(|| "running-pause".into())
                        .w(px(144.))
                        .h(px(44.))
                        .icon(control_icon(
                            action_icon(if paused { "play" } else { "pause" }).size(px(14.)),
                            if rest {
                                INK
                            } else {
                                crate::control_style::START_FOREGROUND
                            },
                        ))
                        .child(control_label(
                            if paused {
                                if self.browsing_other_timer() {
                                    "切换并继续"
                                } else {
                                    "继续"
                                }
                            } else {
                                "暂停"
                            },
                            if rest {
                                INK
                            } else {
                                crate::control_style::START_FOREGROUND
                            },
                        ))
                        .on_click({
                            let id = session.id;
                            cx.listener(move |this, event: &ClickEvent, _, cx| {
                                if event.click_count() == 1 {
                                    this.toggle_pause(id, cx);
                                }
                            })
                        }),
                    )
                    .when(!rest, |row| {
                        row.child(
                            outlined_button("running-finish")
                                .debug_selector(|| "running-finish".into())
                                .w(px(116.))
                                .h(px(44.))
                                .child(control_label("结束计时", INK))
                                .tooltip("保存本次计时；任务保留，可再次开始计时")
                                .on_click({
                                    let id = session.id;
                                    cx.listener(move |this, _, _, cx| this.finish(id, cx))
                                }),
                        )
                    }),
            )
    }

    fn session_duration_control(&self, session: &Session, cx: &mut Context<Self>) -> Div {
        let id = session.id;
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .when(self.editing_duration == Some(id), |body| {
                body.child(
                    div()
                        .debug_selector(|| "session-duration-editor".into())
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.))
                        .child(control_label("总时长", INK))
                        .child(
                            div()
                                .debug_selector(|| "session-duration-input".into())
                                .w(px(88.))
                                .child(gpui::Styled::h(field(&self.duration_input), px(40.))),
                        )
                        .child(control_label("分钟", MUTED))
                        .child(
                            outlined_button("save-duration")
                                .debug_selector(|| "save-duration".into())
                                .h(px(40.))
                                .child(control_label(
                                    "保存",
                                    if self.can_save_duration(cx) {
                                        INK
                                    } else {
                                        MUTED
                                    },
                                ))
                                .unavailable(!self.can_save_duration(cx))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_duration(window, cx)
                                })),
                        )
                        .child(
                            button("cancel-duration")
                                .debug_selector(|| "cancel-duration".into())
                                .custom(crate::view::quiet_variant(cx))
                                .h(px(40.))
                                .child(control_label("取消", MUTED))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.cancel_duration_edit(window, cx)
                                })),
                        ),
                )
                .when_some(self.duration_error(cx), |body, message| {
                    body.child(
                        div()
                            .debug_selector(|| "duration-error".into())
                            .text_size(px(14.))
                            .text_color(rgb(DESTRUCTIVE))
                            .child(message),
                    )
                })
            })
    }

    fn completed_panel(&self, session: &Session, cx: &mut Context<Self>) -> impl IntoElement {
        let rest = session.tag_kind == TagKind::Rest;
        let return_task = self.return_focus_task();
        div()
            .debug_selector(|| "focus-completed".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(24.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(task_heading(&session.tag_name))
                    .when(session.tag_name.trim() != session.title.trim(), |body| {
                        let name = session.title.clone();
                        body.child(
                            div()
                                .id("focus-session-tag")
                                .debug_selector(|| "focus-session-description".into())
                                .tooltip(move |window, cx| {
                                    Tooltip::new(name.clone()).build(window, cx)
                                })
                                .child(
                                    div()
                                        .text_size(px(14.))
                                        .line_height(relative(1.5))
                                        .line_clamp(2)
                                        .text_color(rgb(MUTED))
                                        .child(session.title.clone()),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .debug_selector(|| "focus-saved-state".into())
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .child(field_label("已保存 ·"))
                    .child(
                        div()
                            .debug_selector(|| "focus-saved-duration".into())
                            .font(timer_font(cx))
                            .text_size(px(16.))
                            .text_color(rgb(INK))
                            .child(clock(session.elapsed_at(self.now))),
                    )
                    .when(!rest, |row| {
                        let id = session.id;
                        row.child(
                            button("edit-completed-record")
                                .debug_selector(|| "edit-completed-record".into())
                                .custom(crate::view::quiet_variant(cx))
                                .w(px(112.))
                                .h(px(32.))
                                .child(control_label("修正本次记录", MUTED))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if let Some(record) = &this.completed
                                        && record.id == id
                                    {
                                        this.edit_record(record.clone(), window, cx);
                                    }
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .flex_wrap()
                    .child(
                        primary_button("continue-task")
                            .debug_selector(|| "continue-task".into())
                            .w(px(144.))
                            .h(px(44.))
                            .rounded(px(6.))
                            .child(control_label(
                                if rest {
                                    if return_task.is_some() {
                                        "继续任务"
                                    } else {
                                        "新建任务"
                                    }
                                } else {
                                    "再计一次"
                                },
                                crate::control_style::START_FOREGROUND,
                            ))
                            .tooltip(if rest {
                                return_task.map_or_else(
                                    || "新建一个计时任务".to_owned(),
                                    |task| format!("继续：{}", task.title),
                                )
                            } else {
                                "开始新的计时，已保存的记录保留".to_owned()
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if rest {
                                    this.return_to_task(window, cx);
                                } else {
                                    this.repeat_completed(window, cx);
                                }
                            })),
                    )
                    .when(!rest && session.task_id.is_some(), |row| {
                        row.child(
                            button("complete-task")
                                .debug_selector(|| "complete-task".into())
                                .w(px(112.))
                                .custom(crate::view::quiet_variant(cx))
                                .h(px(44.))
                                .child(control_label("完成任务", MUTED))
                                .tooltip("从任务列表移出，保留全部计时记录")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.complete_current_task(window, cx)
                                })),
                        )
                    }),
            )
    }
}

/// Fit the complete time to its final column width; hours are never truncated.
fn timer_readout(seconds: i64, compact: bool, cx: &App) -> Div {
    let value: SharedString = clock(seconds).into();
    let font_size = if compact { 66. } else { 82. };
    let line_height = px(font_size * 1.1);
    div()
        .debug_selector(|| "focus-timer".into())
        .w_full()
        .min_w_0()
        .h(line_height)
        .font(timer_font(cx))
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(font_size))
        .line_height(relative(1.1))
        .child(
            canvas(
                move |bounds, window, _| {
                    let style = window.text_style();
                    let font_size = style.font_size.to_pixels(window.rem_size());
                    shape_timer(
                        value,
                        bounds.size.width,
                        &style,
                        font_size,
                        window.text_system(),
                    )
                },
                move |bounds, line, window, cx| {
                    let _ = line.paint(bounds.origin, line_height, window, cx);
                },
            )
            .size_full(),
        )
}

/// Measure the full time before scaling, keeping every digit at any width.
pub(crate) fn shape_timer(
    value: SharedString,
    width: Pixels,
    style: &TextStyle,
    font_size: Pixels,
    text_system: &WindowTextSystem,
) -> ShapedLine {
    // Never reuse truncated runs from an earlier narrow layout. Both passes
    // start with the complete UTF-8 byte coverage of the original value.
    let shape = |font_size| {
        text_system.shape_line(value.clone(), font_size, &[style.to_run(value.len())], None)
    };
    let line = shape(font_size);
    let width = width.max(px(1.));
    if line.width > width {
        shape(font_size * (f32::from(width) / f32::from(line.width)) * 0.995)
    } else {
        line
    }
}

/// A ruler for actual countdown progress, including rounds ended early.
fn countdown_progress(elapsed: i64, target: i64) -> Div {
    let fraction = (elapsed.max(0) as f64 / target.max(1) as f64).clamp(0., 1.) as f32;
    div()
        .debug_selector(|| "countdown-progress".into())
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .debug_selector(|| "countdown-progress-track".into())
                .relative()
                .mx(px(1.))
                .h(px(14.))
                .flex()
                .items_center()
                .justify_between()
                .children((0..=25).map(|index| {
                    div()
                        .debug_selector(move || format!("countdown-tick-{index}"))
                        .w(px(1.))
                        .h(px(if index % 5 == 0 { 10. } else { 6. }))
                        .flex_shrink_0()
                        .bg(rgb(if index as f32 / 25. <= fraction {
                            CHART_BLUE
                        } else {
                            LINE
                        }))
                }))
                .child(
                    div()
                        .debug_selector(|| "countdown-progress-current".into())
                        .absolute()
                        .left(relative(fraction))
                        .ml(px(-1.))
                        .top_0()
                        .w(px(2.))
                        .h_full()
                        .bg(rgb(CHART_BLUE)),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(13.))
                .text_color(rgb(MUTED))
                .child("0")
                .child(
                    div()
                        .debug_selector(|| "countdown-progress-goal".into())
                        .child(short_time(target)),
                ),
        )
}

#[cfg(all(test, feature = "ui-test-support"))]
mod tests {
    use super::shape_timer;
    use gpui::{SharedString, TestAppContext, TextStyle, px};

    #[gpui::test]
    fn timer_keeps_every_digit_when_fitting_and_restores_wide_layout(cx: &mut TestAppContext) {
        cx.add_empty_window().update(|window, _| {
            let style = TextStyle::default();
            for value in ["100:05:07", "12345:59:59", "2562047788015215:30:07"] {
                let value: SharedString = value.into();
                for font_size in [20., 80., 104.] {
                    let original = shape_timer(
                        value.clone(),
                        px(2_000.),
                        &style,
                        px(font_size),
                        window.text_system(),
                    );
                    for width in [800., 424., 150., 800., 2_000.] {
                        let line = shape_timer(
                            value.clone(),
                            px(width),
                            &style,
                            px(font_size),
                            window.text_system(),
                        );
                        assert_eq!(line.text, value);
                        assert_eq!(line.len(), value.len());
                        assert!(line.width <= px(width), "{value} overflows {width} pt");
                        assert!(line.font_size <= px(font_size));
                        if width >= f32::from(original.width) {
                            assert_eq!(line.font_size, original.font_size);
                            assert_eq!(line.width, original.width);
                        } else {
                            assert!(line.font_size < original.font_size);
                        }
                    }
                }
            }
            window.remove_window();
        });
    }
}

// Keep the activity first while retaining the distinct description on old tasks.
fn activity_title(activity: &str, description: &str) -> String {
    if description.trim().is_empty() || activity.trim() == description.trim() {
        activity.to_owned()
    } else {
        format!("{activity} · {description}")
    }
}

fn activity_status(activity: &str, description: &str, status: &str) -> String {
    if activity.trim() == description.trim() || activity.trim().is_empty() {
        status.to_owned()
    } else {
        // Keep running/paused visible even when the activity name is long.
        format!("{status} · {activity}")
    }
}

// Keep each rail in the existing column gutter, outside the moving content.
// The sidebar retains its full text width and its heading stays fixed.
fn scroll_rail(selector: &'static str, handle: &ScrollHandle) -> Stateful<Div> {
    div()
        .id(selector)
        .debug_selector(move || selector.into())
        .absolute()
        .top_0()
        .bottom_0()
        .left_0()
        .right(px(-12.))
        .child(Scrollbar::vertical(handle).scrollbar_show(ScrollbarShow::Hover))
}
