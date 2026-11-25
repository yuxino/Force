//! Day details stay contextual; arrangement editing uses a roomy centered dialog.
use chrono::Local;
use force_core::TagKind;
use gpui::{prelude::*, *};
use gpui_component::{IconName, button::ButtonVariants};

use crate::{
    label::single_line,
    model::{ForceView, day_bounds},
    settings_view::{tag_color_rgb, tag_text_color},
    view::{
        ControlState, INK, LINE, MUTED, button, control_icon, control_label, field, field_label,
        primary_button, short_time,
    },
};

impl ForceView {
    pub(crate) fn agenda_popover(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if self.agenda.editor_visible {
            return self.agenda_editor_dialog(window, cx);
        }
        let size = window.viewport_size();
        let width = 360_f32.min(f32::from(size.width) - 24.);
        let max_height = (f32::from(size.height) - 100.).max(240.);
        // The calendar can scroll; use the actual activated cell position.
        let anchor = self
            .agenda
            .popup_anchor
            .unwrap_or(point(size.width / 2., px(176.)));
        let right = f32::from(anchor.x) + 16.;
        let left = if right + width <= f32::from(size.width) - 12. {
            right
        } else {
            f32::from(anchor.x) - width - 16.
        }
        .clamp(12., f32::from(size.width) - width - 12.);
        let top = f32::from(anchor.y).clamp(80., f32::from(size.height) - 100.);
        let selected_detail = self.agenda.selected_plan.is_some()
            || self.agenda.selected_record.is_some()
            || self.agenda.selected_completion.is_some();
        let picking_check_in = self.agenda.check_in_picker_open;
        let body_limit = (max_height - 142.).max(100.);
        let popup = div()
            .id("agenda-popover")
            .debug_selector(|| "agenda-popover".into())
            .w(px(width))
            .max_h(px(max_height))
            .p(px(18.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(crate::view::CONTROL_LINE))
            .bg(rgb(0xffffff))
            .occlude()
            .flex()
            .flex_col()
            .gap(px(12.))
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                this.suspend_agenda_popup(window, cx);
            }))
            .child(
                div()
                    .h(px(28.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        single_line(self.agenda.date.format("%-m月%-d日").to_string(), 16.)
                            .flex_1()
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(
                        button("agenda-popover-close")
                            .debug_selector(|| "agenda-popover-close".into())
                            .custom(crate::view::quiet_variant(cx))
                            .size(px(28.))
                            .icon(control_icon(IconName::Close, MUTED))
                            .tooltip("关闭")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.suspend_agenda_popup(window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .id("agenda-popup-scroll")
                    .max_h(px(body_limit))
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.agenda.inspector_scroll)
                    .when(picking_check_in, |body| {
                        body.child(self.life_day_picker(self.agenda.date, cx))
                    })
                    .when(!picking_check_in && selected_detail, |body| {
                        body.when_some(self.agenda_selected_detail(cx), |body, detail| {
                            body.child(detail)
                        })
                    })
                    .when(!picking_check_in && !selected_detail, |body| {
                        body.child(self.agenda_day_summary(cx))
                    }),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .when(picking_check_in, |footer| {
                        footer.child(
                            button("agenda-check-in-back")
                                .custom(crate::view::quiet_variant(cx))
                                .h(px(34.))
                                .child(control_label("返回当天", MUTED))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.agenda.check_in_picker_open = false;
                                    cx.notify();
                                })),
                        )
                    })
                    .when(!picking_check_in, |footer| {
                        footer
                            .child(
                                button("agenda-popover-timeline")
                                    .debug_selector(|| "agenda-popover-timeline".into())
                                    .custom(crate::view::quiet_variant(cx))
                                    .h(px(34.))
                                    .child(control_label("展开时间轴", MUTED))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_agenda_timeline(window, cx)
                                    })),
                            )
                            .child(if selected_detail {
                                button("agenda-popover-day")
                                    .custom(crate::view::quiet_variant(cx))
                                    .h(px(34.))
                                    .child(control_label("当天概览", INK))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_agenda_day(this.agenda.date, window, cx)
                                    }))
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .when(
                                        self.agenda.date <= Local::now().date_naive(),
                                        |actions| {
                                            actions.child(
                                                button("agenda-check-in")
                                                    .debug_selector(|| "agenda-check-in".into())
                                                    .custom(crate::view::quiet_variant(cx))
                                                    .h(px(34.))
                                                    .unavailable(self.storage_failed)
                                                    .child(control_label(
                                                        if self.life.edit.is_some() {
                                                            "继续编辑"
                                                        } else {
                                                            "打卡"
                                                        },
                                                        INK,
                                                    ))
                                                    .on_click(cx.listener(
                                                        |this, _, window, cx| {
                                                            if this.life.edit.is_some() {
                                                                this.suspend_agenda_popup(
                                                                    window, cx,
                                                                );
                                                                this.resume_life_editor(window, cx);
                                                            } else {
                                                                this.agenda.check_in_picker_open =
                                                                    true;
                                                                this.agenda
                                                                    .inspector_scroll
                                                                    .set_offset(point(
                                                                        px(0.),
                                                                        px(0.),
                                                                    ));
                                                                cx.notify();
                                                            }
                                                        },
                                                    )),
                                            )
                                        },
                                    )
                                    .child(
                                        crate::view::outlined_button("agenda-add")
                                            .debug_selector(|| "agenda-add".into())
                                            .h(px(34.))
                                            .unavailable(self.storage_failed)
                                            .child(control_label("新建", INK))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.begin_plan(None, window, cx)
                                            })),
                                    )
                                    .into_any_element()
                            })
                    }),
            );
        anchored()
            .position(point(px(left), px(top)))
            .snap_to_window_with_margin(px(12.))
            .child(popup)
            .into_any_element()
    }

    fn agenda_editor_dialog(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let heading = if self.agenda.edit_id.is_some() {
            "修改安排"
        } else {
            "新建"
        };
        let close = button("agenda-popover-close")
            .debug_selector(|| "agenda-popover-close".into())
            .custom(crate::view::quiet_variant(cx))
            .size(px(28.))
            .icon(control_icon(IconName::Close, MUTED))
            .tooltip("关闭并保留草稿")
            .on_click(cx.listener(|this, _, window, cx| this.suspend_agenda_popup(window, cx)));
        let panel = crate::editor_dialog::panel("agenda-popover", window)
            .track_focus(&self.agenda.editor_focus)
            .key_context("AgendaEditor")
            // Single-line inputs emit PressEnter and propagate the action. Stop
            // that bubble so a rejected save cannot insert a native newline.
            // The multiline note consumes ordinary Enter inside InputState.
            .on_action(
                cx.listener(|this, action: &gpui_component::input::Enter, window, cx| {
                    if action.secondary {
                        this.save_plan(window, cx);
                    }
                    cx.stop_propagation();
                }),
            )
            .on_action(
                cx.listener(|this, _: &crate::agenda_model::NextField, window, cx| {
                    this.cycle_agenda_editor_focus(false, window, cx);
                }),
            )
            .on_action(
                cx.listener(|this, _: &crate::agenda_model::PreviousField, window, cx| {
                    this.cycle_agenda_editor_focus(true, window, cx);
                }),
            )
            .capture_action(cx.listener(
                |this, _: &gpui_component::input::IndentInline, window, cx| {
                    this.cycle_agenda_editor_focus(false, window, cx);
                    cx.stop_propagation();
                },
            ))
            .capture_action(cx.listener(
                |this, _: &gpui_component::input::OutdentInline, window, cx| {
                    this.cycle_agenda_editor_focus(true, window, cx);
                    cx.stop_propagation();
                },
            ))
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                if event.position.y < px(68.) {
                    return;
                }
                if !this.agenda.tag_picker.read(cx).is_open()
                    && !this.time_picker.read(cx).is_open()
                    && !this.date_picker.read(cx).is_open()
                {
                    this.suspend_agenda_popup(window, cx);
                }
            }))
            .child(crate::editor_dialog::heading(heading, close))
            .when(self.agenda.edit_id.is_none(), |panel| {
                panel.child(self.creation_tabs(crate::creation::CreationKind::Plan, cx))
            })
            .child(
                div()
                    .debug_selector(|| "agenda-editor".into())
                    .flex_initial()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(self.agenda_compact_editor(cx))
                    .child(self.agenda_validation())
                    .child(self.agenda_editor_actions(cx)),
            );
        crate::editor_dialog::overlay("agenda-editor-overlay", window, panel)
    }

    fn agenda_compact_editor(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let completed_task = self
            .agenda
            .draft_task
            .and_then(|id| self.tasks.iter().find(|task| task.id == id))
            .is_some_and(|task| task.completed_at.is_some());
        crate::editor_dialog::fields("agenda-editor-scroll", &self.agenda.editor_scroll)
            .debug_selector(|| "agenda-editor-fields".into())
            .child({
                let label = if completed_task {
                    "活动（任务已完成）"
                } else {
                    "活动"
                };
                let recent = if self.agenda.draft_task.is_none() && self.agenda_activity_editable()
                {
                    self.recent_focus_tags(3)
                } else {
                    Vec::new()
                };
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(field_label(label))
                            .when_some(
                                crate::tag_picker::recent_chips_row(
                                    "agenda-recent-tag",
                                    &recent,
                                    self.agenda.draft_tag,
                                    cx,
                                    ForceView::select_agenda_tag,
                                ),
                                |header, row| header.child(row),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(40.))
                            .child(self.agenda.tag_picker.clone()),
                    )
            })
            .child(editor_field("安排名称").child(
                div().debug_selector(|| "agenda-title-input".into()).child(
                    field(&self.agenda.title_input).disabled(self.agenda.draft_task.is_some()),
                ),
            ))
            .child(
                editor_field("日期").child(
                    div()
                        .debug_selector(|| "agenda-date-input".into())
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(div().flex_1().min_w_0().child(field(&self.agenda.date_input)))
                        .child(
                            crate::date_picker::trigger(
                                "agenda-date-picker",
                                "agenda-date-picker",
                                cx,
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                let input = this.agenda.date_input.clone();
                                this.date_picker.update(cx, |picker, cx| {
                                    picker.open_for(input, "安排日期", true, window, cx)
                                });
                            })),
                        ),
                ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .child(
                        editor_field("开始时间").flex_1().min_w_0().child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .debug_selector(|| "agenda-start-input".into())
                                        .flex_1()
                                        .min_w_0()
                                        .child(field(&self.agenda.start_input)),
                                )
                                .child(
                                    crate::time_picker::trigger("agenda-start-picker", cx)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            let input = this.agenda.start_input.clone();
                                            this.time_picker.update(cx, |picker, cx| {
                                                picker.open_for(
                                                    input,
                                                    "开始时间",
                                                    false,
                                                    window,
                                                    cx,
                                                )
                                            });
                                        })),
                                ),
                        ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(4.))
                                    .child(field_label("结束时间"))
                                    .child(
                                        div()
                                            .debug_selector(|| "agenda-duration-shortcuts".into())
                                            .flex()
                                            .items_center()
                                            .gap(px(2.))
                                            .children(
                                                [(30_u16, "+30分"), (60, "+1时"), (120, "+2时")]
                                                    .into_iter()
                                                    .map(|(minutes, label)| {
                                                        let id = SharedString::from(format!(
                                                            "agenda-duration-{minutes}"
                                                        ));
                                                        let selector = id.clone();
                                                        button(id)
                                                            .debug_selector(move || {
                                                                selector.clone().into()
                                                            })
                                                            .custom(crate::view::quiet_variant(cx))
                                                            .h(px(20.))
                                                            .px(px(5.))
                                                            .tooltip(format!(
                                                                "从开始时间顺延 {minutes} 分钟"
                                                            ))
                                                            .child(
                                                                div()
                                                                    .text_size(px(11.))
                                                                    .text_color(rgb(MUTED))
                                                                    .child(label),
                                                            )
                                                            .on_click(cx.listener(
                                                                move |this, _, window, cx| {
                                                                    let start_text = this
                                                                        .agenda
                                                                        .start_input
                                                                        .read(cx)
                                                                        .value();
                                                                    let Some(start) =
                                                                        crate::time_picker::parse_time(
                                                                            start_text.as_ref(),
                                                                            false,
                                                                        )
                                                                    else {
                                                                        return;
                                                                    };
                                                                    let end =
                                                                        (start + minutes).min(1440);
                                                                    let formatted = format!(
                                                                        "{:02}:{:02}",
                                                                        end / 60,
                                                                        end % 60
                                                                    );
                                                                    this.agenda.end_input.update(
                                                                        cx,
                                                                        |input, cx| {
                                                                            input.set_value(
                                                                                formatted, window,
                                                                                cx,
                                                                            )
                                                                        },
                                                                    );
                                                                    this.agenda.error = None;
                                                                    cx.notify();
                                                                },
                                                            ))
                                                    }),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .debug_selector(|| "agenda-end-input".into())
                                            .flex_1()
                                            .min_w_0()
                                            .child(field(&self.agenda.end_input)),
                                    )
                                    .child(
                                        crate::time_picker::trigger("agenda-end-picker", cx)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                let input = this.agenda.end_input.clone();
                                                this.time_picker.update(cx, |picker, cx| {
                                                    picker.open_for(
                                                        input, "结束时间", true, window, cx,
                                                    )
                                                });
                                            })),
                                    ),
                            ),
                    ),
            )
            .child(
                button("agenda-note-toggle")
                    .debug_selector(|| "agenda-note-toggle".into())
                    .custom(crate::view::quiet_variant(cx))
                    .h(px(28.))
                    .flex_shrink_0()
                    .px(px(0.))
                    .justify_start()
                    .icon(control_icon(
                        if self.agenda.note_expanded {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        },
                        MUTED,
                    ))
                    .child(control_label("备注", MUTED))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_agenda_note(window, cx);
                    })),
            )
            .when(self.agenda.note_expanded, |body| {
                body.child(
                    div()
                        .debug_selector(|| "agenda-note-input".into())
                        .flex_shrink_0()
                        .child(Styled::h(
                            field(&self.agenda.note_input).h(px(76.)),
                            px(76.),
                        )),
                )
            })
    }

    fn agenda_validation(&self) -> Div {
        crate::editor_dialog::validation("agenda-validation-slot", None).when_some(
            self.agenda.error.as_ref(),
            |slot, message| {
                slot.child(
                    div()
                        .debug_selector(|| "agenda-error".into())
                        .child(message.clone()),
                )
            },
        )
    }

    fn agenda_editor_actions(&self, cx: &mut Context<Self>) -> Div {
        crate::editor_dialog::footer("agenda-editor-actions")
            .child(
                button("agenda-cancel")
                    .debug_selector(|| "agenda-cancel".into())
                    .custom(crate::view::quiet_variant(cx))
                    .h(px(36.))
                    .child(control_label("取消", MUTED))
                    .on_click(cx.listener(|this, _, window, cx| this.cancel_plan_edit(window, cx))),
            )
            .child(
                primary_button("agenda-save")
                    .debug_selector(|| "agenda-save".into())
                    .h(px(36.))
                    .unavailable(self.storage_failed)
                    .child(control_label(
                        "保存",
                        if self.storage_failed { MUTED } else { 0xffffff },
                    ))
                    .on_click(cx.listener(|this, _, window, cx| this.save_plan(window, cx))),
            )
    }

    fn agenda_day_summary(&self, cx: &mut Context<Self>) -> Div {
        let (start, end) = day_bounds(self.agenda.date);
        let mut rows = Vec::new();
        for plan in &self.agenda.plans {
            let id = plan.id;
            let state = self.agenda_plan_status(plan).description(true);
            let color = self.agenda_task_color(plan.task_id);
            rows.push(
                summary_row(
                    cx,
                    format!("agenda-summary-plan-{id}"),
                    &plan.title,
                    color,
                    format!(
                        "{state} · {:02}:{:02}–{:02}:{:02}",
                        plan.start_minute / 60,
                        plan.start_minute % 60,
                        plan.end_minute / 60,
                        plan.end_minute % 60
                    ),
                )
                .on_click(cx.listener(move |this, _, window, cx| this.select_plan(id, window, cx))),
            );
        }
        for record in &self.agenda.records {
            let id = record.id;
            let seconds = record.elapsed_between(start, end, self.now);
            rows.push(
                summary_row(
                    cx,
                    format!("agenda-summary-record-{id}"),
                    &record.title,
                    self.display_session_color(record),
                    format!(
                        "{} · {}{}",
                        self.agenda_record_status(record).description(false),
                        if record.tag_kind == TagKind::Rest {
                            "休息 · "
                        } else {
                            ""
                        },
                        if seconds > 0 {
                            short_time(seconds)
                        } else {
                            "尚未计时".to_owned()
                        }
                    ),
                )
                .on_click(
                    cx.listener(move |this, _, window, cx| {
                        this.select_agenda_record(id, window, cx)
                    }),
                ),
            );
        }
        for task in self.agenda_unplanned_completions() {
            let id = task.id;
            rows.push(
                summary_row(
                    cx,
                    format!("agenda-summary-completion-{id}"),
                    &task.title,
                    self.display_color(Some(task.tag_id), force_core::TagClass::Legacy, None),
                    "已完成 · 当天未计时".to_owned(),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select_agenda_completion(id, window, cx)
                })),
            );
        }
        let check_ins = self.life_day_records(self.agenda.date, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .when(
                rows.is_empty() && self.agenda.day_moments.is_empty() && check_ins.is_none(),
                |body| {
                    body.child(
                        div()
                            .py(px(12.))
                            .text_size(px(14.))
                            .text_color(rgb(MUTED))
                            .child("这一天还没有安排或记录。"),
                    )
                },
            )
            .when_some(check_ins, |body, check_ins| body.child(check_ins))
            .children(rows)
            .children(
                self.agenda
                    .day_moments
                    .iter()
                    .map(|moment| self.moment_row(moment, cx)),
            )
    }
}

fn editor_field(label: &str) -> Div {
    div()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(field_label(label))
}

fn summary_row(
    cx: &App,
    id: String,
    title: &str,
    color: Option<&str>,
    detail: String,
) -> gpui_component::button::Button {
    let selector = id.clone();
    button(SharedString::from(id))
        .debug_selector(move || selector.clone())
        .custom(crate::view::quiet_variant(cx))
        .w_full()
        .h(px(56.))
        .px(px(4.))
        .rounded(px(0.))
        .border_0()
        .border_b_1()
        .border_color(rgb(LINE))
        .tooltip(format!("{title}\n{detail}"))
        .child(
            div()
                .w(px(310.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .w(px(310.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .w(px(3.))
                                .h(px(14.))
                                .flex_shrink_0()
                                .rounded(px(1.))
                                .bg(rgb(color.and_then(tag_color_rgb).unwrap_or(LINE))),
                        )
                        .child(
                            single_line(title.to_owned(), 14.)
                                .w(px(301.))
                                .flex_shrink_0()
                                .text_color(rgb(color.and_then(tag_text_color).unwrap_or(INK))),
                        ),
                )
                .child(single_line(detail, 13.).w(px(310.)).text_color(rgb(MUTED))),
        )
}
