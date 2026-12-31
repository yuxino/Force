use chrono::{Days, Local, TimeZone};
use force_core::{Session, TagClass, TagKind};
use gpui::{prelude::*, *};
use gpui_component::{Icon, IconName, button::ButtonVariants, tooltip::Tooltip};

use crate::{
    label::single_line,
    model::{ForceView, day_bounds},
    view::{
        ControlState, DESTRUCTIVE, INK, LINE, MUTED, PAPER, SURFACE, button, choice_button, clock,
        compact_time, control_icon, control_label, field, record_detail, record_timestamp,
        section_heading, session_times, short_time, timer_font,
    },
};

const DURATION_WIDTH: f32 = 112.;
const ACTION_WIDTH: f32 = 80.;

impl ForceView {
    fn record_date_controls(&self, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "record-date-controls".into())
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(6.))
            .child(
                button("previous-day")
                    .debug_selector(|| "previous-day".into())
                    .custom(crate::view::quiet_variant(cx))
                    .size(px(32.))
                    .icon(control_icon(IconName::ChevronLeft, INK))
                    .tooltip("前一天")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(date) = this.record_date.checked_sub_days(Days::new(1)) {
                            this.select_record_date(date, cx);
                        }
                    })),
            )
            .child(
                button("record-date-label")
                    .debug_selector(|| "record-date-label".into())
                    .custom(crate::view::quiet_variant(cx))
                    .h(px(34.))
                    .px(px(5.))
                    .gap(px(6.))
                    .tooltip("选择日期")
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.record_date.format("%Y年%-m月%-d日").to_string()),
                    )
                    .child(control_icon(
                        Icon::new(IconName::ChevronDown).size(px(13.)),
                        MUTED,
                    ))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.date_picker.update(cx, |picker, cx| {
                            picker.open_records(
                                this.record_date,
                                this.focus_handle.clone(),
                                window,
                                cx,
                            );
                        });
                    })),
            )
            .child(
                button("next-day")
                    .debug_selector(|| "next-day".into())
                    .custom(crate::view::quiet_variant(cx))
                    .size(px(32.))
                    .icon(control_icon(
                        IconName::ChevronRight,
                        if self.record_date >= Local::now().date_naive() {
                            MUTED
                        } else {
                            INK
                        },
                    ))
                    .tooltip("后一天")
                    .unavailable(self.record_date >= Local::now().date_naive())
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(date) = this.record_date.checked_add_days(Days::new(1)) {
                            this.select_record_date(date, cx);
                        }
                    })),
            )
            .when(self.record_date != Local::now().date_naive(), |row| {
                row.child(
                    button("record-today")
                        .custom(crate::view::quiet_variant(cx))
                        .h(px(32.))
                        .px(px(10.))
                        .child(control_label("今天", INK))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.select_record_date(Local::now().date_naive(), cx)
                        })),
                )
            })
    }

    pub(crate) fn find_records(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.storage_failed
            || self.daily_prompt.visible
            || self.smart_entry.visible
            || self.countdown_editor.visible
            || self.record_editor.visible
            || self.moments.visible
            || self.completion_editor.visible
            || self.life_editor_active()
            || self.agenda.popup_open
            || self.date_picker.read(cx).is_open()
            || self.time_picker.read(cx).is_open()
        {
            return;
        }
        self.close_creation_menu(window, cx);
        if self.page != crate::model::Page::Records || self.compact {
            self.navigate(crate::model::Page::Records, window, cx);
        }
        self.panel_scroll[1].set_offset(Point::default());
        self.record_search
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub(crate) fn clear_record_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.record_search.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.refresh_record_search(cx);
    }

    pub(crate) fn records_panel(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let query = self.record_search.read(cx).value().trim().to_lowercase();
        let searching = !query.is_empty();
        let history_source: &[Session] = if searching {
            &self.search_history
        } else {
            &self.history
        };
        let filterable_sessions: Vec<(i64, TagClass)> = history_source
            .iter()
            .map(|session| (session.id, session.tag_class))
            .collect();
        let records: Vec<_> = history_source
            .iter()
            .filter(|session| {
                self.record_class_filter
                    .is_none_or(|class| session.tag_class == class)
                    && (query.is_empty()
                        || session.title.to_lowercase().contains(&query)
                        || session.tag_name.to_lowercase().contains(&query))
            })
            .collect();
        let daily_source: &[force_core::DailyEntry] = if searching {
            &self.search_daily_entries
        } else {
            &self.record_daily_entries
        };
        let entries: Vec<_> = daily_source
            .iter()
            .filter(|entry| query.is_empty() || entry.content.to_lowercase().contains(&query))
            .collect();
        let moment_source: &[force_core::Moment] = if searching {
            &self.search_moments
        } else {
            &self.record_moments
        };
        let moments: Vec<_> = moment_source
            .iter()
            .filter(|moment| query.is_empty() || moment.content.to_lowercase().contains(&query))
            .collect();
        let total = records.len() + entries.len() + moments.len();
        let summary = if searching && !self.record_batch_mode {
            format!("找到 {total} 条记录")
        } else if searching || self.record_class_filter.is_some() {
            format!("匹配 {} 条计时记录", records.len())
        } else {
            format!("{} 条计时记录", records.len())
        };
        // Day rows clip the selected day; global search rows use their own day.
        let bounds = day_bounds(self.record_date);
        let deletable_ids: Vec<i64> = records
            .iter()
            .filter(|s| s.finished_at.is_some() && !self.active.iter().any(|a| a.id == s.id))
            .map(|s| s.id)
            .collect();
        let selected_count = deletable_ids
            .iter()
            .filter(|id| self.record_selected_ids.contains(id))
            .count();
        let all_selected = !deletable_ids.is_empty() && selected_count == deletable_ids.len();
        let content_width = crate::view::shell_content_width(window);
        // The toolbar shares its row with the batch controls; let the search
        // field give up width before the narrowest column can overflow.
        let search_width = if self.record_batch_mode {
            (content_width - 420.).clamp(140., 240.)
        } else {
            (content_width - 300.).clamp(160., 240.)
        };

        div()
            .debug_selector(|| "records-content".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .debug_selector(|| "record-day-summary".into())
                    .pb(px(12.))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(24.))
                    .child(self.record_date_controls(cx))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .flex_shrink_0()
                            .gap(px(8.))
                            .child(
                                div().debug_selector(|| "record-total".into())
                                    .font(timer_font(cx)).text_size(px(22.))
                                    .line_height(relative(1.2)).font_weight(FontWeight::MEDIUM)
                                    .text_align(TextAlign::Right)
                                    .child(compact_time(self.record_stats.focus_seconds)),
                            )
                            .child(div().text_size(px(13.)).text_color(rgb(MUTED)).child("专注时长"))
                            .child(
                                choice_button("record-help", self.record_help_open, SURFACE, cx)
                                    .size(px(24.))
                                    .icon(control_icon(Icon::new(IconName::Info).size(px(13.)), MUTED))
                                    .tooltip("统计说明")
                                    .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                                        if event.click_count() == 1 {
                                            this.record_help_open = !this.record_help_open;
                                            cx.notify();
                                        }
                                    })),
                            ),
                    ),
            )
            .when(self.record_help_open, |body| body.child(
                div().pl(px(12.)).border_l_2().border_color(rgb(LINE))
                    .text_size(px(13.)).text_color(rgb(MUTED)).whitespace_normal()
                    .child("专注活动的正向、负向及原有未分类记录计入专注；休息、中性和休闲不计入。暂停不计时，重叠时段只计一次，跨日按天统计。搜索和分类只筛选列表。"),
            ))
            .child(
                div().flex().flex_col()
                    .child(
                        div().debug_selector(|| "record-list-toolbar".into())
                            .pb(px(8.)).border_b_1().border_color(rgb(LINE))
                            .flex().items_center().justify_between().gap(px(16.))
                            .child(div().flex_1().min_w_0().flex().items_center().flex_wrap().gap(px(12.))
                                .child(div().min_w_0().text_size(px(14.)).text_color(rgb(MUTED))
                                    .child(summary))
                                .when(!deletable_ids.is_empty() && !self.record_batch_mode, |row| {
                                    row.child(
                                        button("record-batch-toggle")
                                            .debug_selector(|| "record-batch-toggle".into())
                                            .custom(crate::view::quiet_variant(cx))
                                            .h(px(30.))
                                            .px(px(8.))
                                            .child(control_label("批量选择", MUTED))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.record_batch_mode = true;
                                                this.record_selected_ids.clear();
                                                cx.notify();
                                            })),
                                    )
                                })
                                .when(self.record_batch_mode, |row| {
                                    let all_ids = deletable_ids.clone();
                                    let delete_ids: Vec<i64> = deletable_ids
                                        .iter()
                                        .copied()
                                        .filter(|id| self.record_selected_ids.contains(id))
                                        .collect();
                                    row.child(
                                        button("record-batch-select-all")
                                            .debug_selector(|| "record-batch-select-all".into())
                                            .custom(crate::view::quiet_variant(cx))
                                            .h(px(30.))
                                            .px(px(8.))
                                            .child(control_label(
                                                if all_selected { "取消全选" } else { "全选" },
                                                INK,
                                            ))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if all_selected {
                                                    this.record_selected_ids.clear();
                                                } else {
                                                    this.record_selected_ids =
                                                        all_ids.iter().copied().collect();
                                                }
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        button("record-batch-delete")
                                            .debug_selector(|| "record-batch-delete".into())
                                            .custom(crate::view::quiet_variant(cx))
                                            .h(px(30.))
                                            .px(px(8.))
                                            .unavailable(delete_ids.is_empty())
                                            .child(control_label(
                                                format!("删除所选（{selected_count}）"),
                                                if delete_ids.is_empty() {
                                                    MUTED
                                                } else {
                                                    DESTRUCTIVE
                                                },
                                            ))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                let count = delete_ids.len();
                                                this.delete_completed_records_batch(
                                                    delete_ids.clone(),
                                                    format!("删除选中的 {count} 条计时记录？"),
                                                    "这些已完成的计时记录（包括跨日部分）将被永久删除，统计会更新。此操作无法撤销。".to_owned(),
                                                    false,
                                                    window,
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        button("record-batch-done")
                                            .debug_selector(|| "record-batch-done".into())
                                            .custom(crate::view::quiet_variant(cx))
                                            .h(px(30.))
                                            .px(px(8.))
                                            .child(control_label("完成", MUTED))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.record_batch_mode = false;
                                                this.record_selected_ids.clear();
                                                cx.notify();
                                            })),
                                    )
                                }))
                            .child(
                                div().flex().items_center().justify_end().gap(px(8.)).flex_shrink_0()
                                    .child(
                                        div().w(px(search_width)).flex_shrink_0()
                                            .child(field(&self.record_search)
                                                .prefix(Icon::new(IconName::Search).size(px(14.)).text_color(rgb(MUTED)))
                                                .when(!query.is_empty(), |input| input.suffix(
                                                    button("clear-record-search")
                                                        .debug_selector(|| "clear-record-search".into())
                                                        .custom(crate::view::quiet_variant(cx)).size(px(24.))
                                                        .icon(control_icon(Icon::new(IconName::Close).size(px(13.)), MUTED))
                                                        .tooltip("清空搜索")
                                                        .on_click(cx.listener(|this, _, window, cx| this.clear_record_search(window, cx))),
                                                ))),
                                    ),
                            ),
                    )
                    .child(div().debug_selector(|| "record-class-filters".into()).flex().flex_wrap().gap(px(6.)).py(px(8.))
                        .children([
                            (None, "全部", "all"),
                            (Some(TagClass::Positive), "正向", "positive"),
                            (Some(TagClass::Neutral), "中性", "neutral"),
                            (Some(TagClass::Negative), "负向", "negative"),
                            (Some(TagClass::Leisure), "休闲", "leisure"),
                            (Some(TagClass::Legacy), "未分类", "legacy"),
                        ].into_iter().enumerate().map(|(index, (class, label, key))| {
                            let selected = self.record_class_filter == class;
                            let filterable_sessions = filterable_sessions.clone();
                            choice_button(("record-class-filter", index as u64), selected, SURFACE, cx)
                                .debug_selector(move || format!("record-filter-{key}"))
                                .h(px(32.)).px(px(10.))
                                .child(control_label(label, if selected { INK } else { MUTED }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.record_class_filter = class;
                                    if this.record_details.is_some_and(|id| {
                                        !filterable_sessions.iter().any(|(session_id, session_class)| {
                                            *session_id == id
                                                && class.is_none_or(|class| *session_class == class)
                                        })
                                    }) {
                                        this.record_details = None;
                                    }
                                    cx.notify();
                                }))
                        })))
                    .children(records.iter().map(|session| self.record_row(session, bounds, searching, cx)))
                    .when(records.is_empty() && (!searching || total == 0 || self.record_batch_mode), |body| body.child(
                        div().debug_selector(|| "record-empty-state".into()).py(px(32.))
                            .flex().items_center().gap(px(12.))
                            .text_size(px(14.)).text_color(rgb(MUTED))
                            .child(if query.is_empty() && self.record_class_filter.is_none() { "当天没有计时记录" } else if searching && !self.record_batch_mode { "没有匹配的记录" } else { "没有匹配的计时记录" })
                            .when(query.is_empty() && self.record_class_filter.is_none() && !self.record_batch_mode, |row| row.child(
                                button("record-empty-backfill")
                                    .debug_selector(|| "record-empty-backfill".into())
                                    .custom(crate::view::quiet_variant(cx)).h(px(32.)).px(px(8.))
                                    .icon(control_icon(IconName::Undo2, INK))
                                    .child(control_label("补记时间", INK))
                                    .on_click(cx.listener(|this, _, window, cx| this.begin_record_entry(window, cx))),
                            ))
                            .when(self.record_class_filter.is_some(), |row| row.child(
                                button("clear-empty-record-search")
                                    .debug_selector(|| "clear-empty-record-search".into())
                                    .custom(crate::view::quiet_variant(cx)).h(px(32.)).px(px(8.))
                                    .child(control_label("清除分类", INK))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.record_class_filter = None;
                                        this.record_details = None;
                                        cx.notify();
                                    })),
                            ))
                            .when(!query.is_empty(), |row| {
                                // Keep the rendered selector identical to the button id.
                                let selector = if self.record_class_filter.is_some() {
                                    "clear-empty-record-query"
                                } else {
                                    "clear-empty-record-search"
                                };
                                row.child(
                                button(selector)
                                    .debug_selector(move || selector.into())
                                    .custom(crate::view::quiet_variant(cx)).h(px(32.)).px(px(8.))
                                    .child(control_label("清空搜索", INK))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.clear_record_search(window, cx);
                                    })),
                                )
                            }),
                    ))
                    .when(!entries.is_empty(), |body| body.child(self.record_daily_section(entries, searching, cx)))
                    .when(!moments.is_empty(), |body| body.child(self.record_moment_section(moments, searching, cx))),
            )
    }

    fn record_daily_section(
        &self,
        entries: Vec<&force_core::DailyEntry>,
        show_date: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .debug_selector(|| "record-daily-entries".into())
            .py(px(8.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(section_heading("按日记录"))
            .children(entries.into_iter().map(|entry| {
                let id = entry.id;
                let original = entry.clone();
                div()
                    .debug_selector(move || format!("record-daily-entry-{id}"))
                    .min_h(px(44.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .when(show_date, |row| {
                        row.child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(12.))
                                .text_color(rgb(MUTED))
                                .child(entry.day.format("%Y/%m/%d").to_string()),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_normal()
                            .child(entry.content.clone()),
                    )
                    .when_some(entry.duration_minutes, |row, minutes| {
                        row.child(
                            div()
                                .flex_shrink_0()
                                .text_color(rgb(MUTED))
                                .child(short_time(i64::from(minutes) * 60)),
                        )
                    })
                    .child(
                        button(("record-edit-daily", id as u64))
                            .debug_selector(move || format!("record-edit-daily-{id}"))
                            .custom(crate::view::quiet_variant(cx))
                            .h(px(32.))
                            .child(control_label("编辑", MUTED))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.edit_daily_entry(original.clone(), window, cx);
                            })),
                    )
            }))
    }

    fn record_moment_section(
        &self,
        moments: Vec<&force_core::Moment>,
        show_date: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .debug_selector(|| "record-moments".into())
            .py(px(8.))
            .border_b_1()
            .border_color(rgb(LINE))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .debug_selector(|| "record-moments-header".into())
                    .min_h(px(32.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(section_heading("随手记"))
                    .child(
                        div()
                            .debug_selector(|| "record-moment-count".into())
                            .text_size(px(13.))
                            .text_color(rgb(MUTED))
                            .child(format!("{} 条", moments.len())),
                    ),
            )
            .children(
                moments
                    .into_iter()
                    .map(|moment| self.moment_row_with_date(moment, show_date, cx)),
            )
    }

    fn record_row(
        &self,
        session: &Session,
        bounds: (i64, i64),
        show_date: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = session.id;
        let editable_record = session.clone();
        let filter_key = self
            .record_class_filter
            .map_or("all", crate::settings_view::tag_class_key);
        let expanded = self.record_details == Some(id);
        let help_title = session.title.clone();
        let (start, end) = if show_date {
            Local
                .timestamp_opt(session.started_at, 0)
                .single()
                .map_or(bounds, |stamp| day_bounds(stamp.date_naive()))
        } else {
            bounds
        };
        let day_seconds = session.elapsed_between(start, end, self.now);
        let total_seconds = session.elapsed_at(self.now);
        let mut metadata = if expanded || session.title == session.tag_name {
            session_times(session)
        } else {
            format!("{} · {}", session_times(session), session.tag_name)
        };
        if show_date && let Some(stamp) = Local.timestamp_opt(session.started_at, 0).single() {
            metadata = format!("{} · {metadata}", stamp.format("%Y/%m/%d"));
        }
        let status = match (
            session.tag_kind,
            session.finished_at.is_some(),
            session.is_running(),
        ) {
            (TagKind::Rest, true, _) => Some("休息"),
            (TagKind::Rest, false, true) => Some("休息中"),
            (TagKind::Rest, false, false) => Some("休息 · 已暂停"),
            _ => None,
        };

        div()
            .debug_selector(move || format!("record-row-{id}"))
            .py(px(16.))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(20.))
                    .child(
                        div()
                            .debug_selector(move || format!("record-title-column-{id}"))
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_start()
                            .gap(px(8.))
                            .when(
                                self.record_batch_mode && session.finished_at.is_some(),
                                |row| {
                                    let checked = self.record_selected_ids.contains(&id);
                                    row.child(
                                        button(("record-select", id as u64))
                                            .debug_selector(move || format!("record-select-{id}"))
                                            .custom(crate::view::quiet_variant(cx))
                                            .size(px(28.))
                                            .flex_shrink_0()
                                            .child(
                                                div()
                                                    .size(px(16.))
                                                    .rounded(px(4.))
                                                    .border_1()
                                                    .border_color(rgb(if checked {
                                                        INK
                                                    } else {
                                                        MUTED
                                                    }))
                                                    .bg(rgb(if checked { INK } else { PAPER }))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .when(checked, |box_el| {
                                                        box_el.child(control_icon(
                                                            Icon::new(IconName::Check)
                                                                .size(px(11.)),
                                                            PAPER,
                                                        ))
                                                    }),
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if !this.record_selected_ids.remove(&id) {
                                                    this.record_selected_ids.insert(id);
                                                }
                                                cx.notify();
                                            })),
                                    )
                                },
                            )
                            .child(
                                choice_button(("record-details", id as u64), expanded, SURFACE, cx)
                                    .debug_selector(move || format!("record-details-{id}"))
                                    .size(px(28.))
                                    .flex_shrink_0()
                                    .icon(control_icon(
                                        Icon::new(if expanded {
                                            IconName::ChevronDown
                                        } else {
                                            IconName::ChevronRight
                                        })
                                        .size(px(14.)),
                                        MUTED,
                                    ))
                                    .tooltip(if expanded {
                                        "收起详情"
                                    } else {
                                        "查看完整记录"
                                    })
                                    .on_click(cx.listener(
                                        move |this, event: &ClickEvent, _, cx| {
                                            if event.click_count() == 1 {
                                                this.record_details =
                                                    if this.record_details == Some(id) {
                                                        None
                                                    } else {
                                                        Some(id)
                                                    };
                                                cx.notify();
                                            }
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .pt(px(3.))
                                    .child(if expanded {
                                        div()
                                            .w_full()
                                            .whitespace_normal()
                                            .text_size(px(15.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(session.title.clone())
                                            .id(("record-title", id as u64))
                                    } else {
                                        single_line(session.title.clone(), 15.)
                                            .font_weight(FontWeight::MEDIUM)
                                            .id(("record-title", id as u64))
                                            .tooltip(move |window, cx| {
                                                Tooltip::new(help_title.clone()).build(window, cx)
                                            })
                                    })
                                    .child(
                                        div()
                                            .debug_selector(move || {
                                                format!("record-visible-{filter_key}-{id}")
                                            })
                                            .mt(px(5.))
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .debug_selector(move || {
                                                        format!("record-dot-{filter_key}-{id}")
                                                    })
                                                    .size(px(8.))
                                                    .flex_shrink_0()
                                                    .rounded_full()
                                                    .bg(rgb(self.display_mark_color(
                                                        Some(session.tag_id),
                                                        session.tag_class,
                                                        session.tag_color.as_deref(),
                                                    ))),
                                            )
                                            .child(
                                                single_line(
                                                    if expanded {
                                                        metadata
                                                    } else {
                                                        format!(
                                                            "{} · {}",
                                                            metadata,
                                                            crate::settings_view::tag_class_label(
                                                                session.tag_class
                                                            )
                                                        )
                                                    },
                                                    13.,
                                                )
                                                .min_w_0()
                                                .text_color(rgb(MUTED)),
                                            ),
                                    )
                                    .when_some(status, |body, status| {
                                        body.child(
                                            div()
                                                .mt(px(5.))
                                                .text_size(px(13.))
                                                .text_color(rgb(if session.is_running() {
                                                    INK
                                                } else {
                                                    MUTED
                                                }))
                                                .child(status),
                                        )
                                    })
                                    .when(!expanded && session.timing_estimated, |body| {
                                        body.child(
                                            div()
                                                .debug_selector(move || {
                                                    format!("record-estimated-{id}")
                                                })
                                                .mt(px(5.))
                                                .text_size(px(12.))
                                                .text_color(rgb(MUTED))
                                                .child("时段为估算"),
                                        )
                                    })
                                    .when(
                                        !expanded
                                            && session.timing_adjusted
                                            && !session.timing_estimated,
                                        |body| {
                                            body.child(
                                                div()
                                                    .debug_selector(move || {
                                                        format!("record-rounded-{id}")
                                                    })
                                                    .mt(px(5.))
                                                    .text_size(px(12.))
                                                    .text_color(rgb(MUTED))
                                                    .child("时间按秒取整"),
                                            )
                                        },
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .debug_selector(move || format!("record-duration-column-{id}"))
                            .w(px(DURATION_WIDTH))
                            .flex_shrink_0()
                            .pt(px(3.))
                            .flex()
                            .flex_col()
                            .items_end()
                            .gap(px(5.))
                            .text_align(TextAlign::Right)
                            .child(
                                div()
                                    .debug_selector(move || format!("record-day-time-{id}"))
                                    .w_full()
                                    .whitespace_normal()
                                    .font(timer_font(cx))
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(if show_date {
                                        clock(total_seconds)
                                    } else {
                                        format!("当日 {}", clock(day_seconds))
                                    }),
                            )
                            .when(!show_date && day_seconds != total_seconds, |body| {
                                body.child(
                                    div()
                                        .w_full()
                                        .whitespace_normal()
                                        .text_size(px(13.))
                                        .text_color(rgb(MUTED))
                                        .child(format!("整段 {}", clock(total_seconds))),
                                )
                            }),
                    )
                    .child(
                        div()
                            .debug_selector(move || format!("record-action-column-{id}"))
                            .w(px(ACTION_WIDTH))
                            .flex_shrink_0()
                            .min_h(px(32.))
                            .flex()
                            .justify_end()
                            .when(session.finished_at.is_some(), |actions| {
                                actions
                                    .child(
                                        button(("edit-record", id as u64))
                                            .debug_selector(move || format!("edit-record-{id}"))
                                            .custom(crate::view::quiet_variant(cx))
                                            .size(px(28.))
                                            .icon(control_icon(
                                                crate::view::action_icon("pencil"),
                                                MUTED,
                                            ))
                                            .tooltip("编辑记录")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.edit_record(
                                                    editable_record.clone(),
                                                    window,
                                                    cx,
                                                )
                                            })),
                                    )
                                    .child(
                                        button(("delete-record", id as u64))
                                            .custom(crate::view::quiet_variant(cx))
                                            .size(px(28.))
                                            .icon(control_icon(
                                                crate::view::action_icon("trash"),
                                                MUTED,
                                            ))
                                            .debug_selector(move || format!("delete-record-{id}"))
                                            .tooltip("删除整段记录（包括所有日期）")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.delete_record(id, window, cx)
                                            })),
                                    )
                            })
                            .when(session.finished_at.is_none(), |actions| {
                                actions.child(
                                    button(("open-record-timer", id as u64))
                                        .custom(crate::view::quiet_variant(cx))
                                        .h(px(32.))
                                        .px(px(8.))
                                        .tooltip("请先结束计时，再编辑记录")
                                        .child(control_label("查看计时", INK))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.select_session(id, window, cx)
                                        })),
                                )
                            }),
                    ),
            )
            .when(expanded, |row| {
                row.child(
                    div()
                        .pt(px(16.))
                        .pb(px(4.))
                        .pl(px(36.))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            record_detail("活动", session.tag_name.clone())
                                .debug_selector(move || format!("record-detail-tag-{id}")),
                        )
                        .child(record_detail(
                            "分类",
                            crate::settings_view::tag_class_label(session.tag_class).to_owned(),
                        ))
                        .when(session.timing_estimated, |body| {
                            body.child(record_detail("时间", "时段为估算".to_owned()))
                        })
                        .when(
                            session.timing_adjusted && !session.timing_estimated,
                            |body| body.child(record_detail("时间", "按秒取整".to_owned())),
                        )
                        .when(
                            !session.timing_estimated
                                && !session.timing_adjusted
                                && session.paused_at(self.now) > 0,
                            |body| {
                                body.child(
                                    record_detail("暂停", clock(session.paused_at(self.now)))
                                        .debug_selector(move || {
                                            format!("record-detail-pause-{id}")
                                        }),
                                )
                            },
                        )
                        .child(record_detail("开始", record_timestamp(session.started_at)))
                        .child(record_detail(
                            "结束",
                            session.finished_at.map_or_else(
                                || {
                                    if session.is_running() {
                                        "计时中".to_owned()
                                    } else {
                                        "已暂停".to_owned()
                                    }
                                },
                                record_timestamp,
                            ),
                        ))
                        .child(record_detail(
                            "方式",
                            session.target_seconds.map_or_else(
                                || "不限时".to_owned(),
                                |seconds| format!("{}倒计时", short_time(seconds)),
                            ),
                        )),
                )
            })
    }
}
