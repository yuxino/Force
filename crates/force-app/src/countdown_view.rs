use chrono::{Datelike, Local, NaiveDate, TimeZone};
use force_core::Countdown;
use gpui::{prelude::*, *};
use gpui_component::{Icon, IconName, button::ButtonVariants, tooltip::Tooltip};

use crate::{
    countdown::{
        COUNTDOWN_AMBER, countdown_accent, countdown_is_soon, countdown_is_urgent,
        countdown_text_accent,
    },
    editor_dialog,
    label::single_line,
    model::ForceView,
    view::{
        DESTRUCTIVE, INK, LINE, MUTED, PAPER, button, control_icon, control_label, field,
        field_label, primary_button, quiet_variant, surface_gradient,
    },
};

const CARD_GAP: f32 = 14.;

impl ForceView {
    pub(crate) fn countdown_panel(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let today = Local::now().date_naive();
        let content_width = crate::view::shell_content_width(window);
        let two_columns = content_width >= 620.;
        let card_width = if two_columns {
            (content_width - CARD_GAP) / 2.
        } else {
            content_width
        };
        let summary = if self.countdown_items.is_empty() {
            None
        } else {
            let upcoming = self
                .countdown_items
                .iter()
                .filter(|item| (0..=7).contains(&(item.target_date - today).num_days()))
                .count();
            let total = self.countdown_items.len();
            Some(if upcoming > 0 {
                format!("{total} 个倒数日 · 一周内有 {upcoming} 个")
            } else {
                format!("{total} 个倒数日")
            })
        };
        let header = div()
            .debug_selector(|| "countdown-header".into())
            .w(px(content_width))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(div().flex_1().min_w_0().when_some(summary, |slot, text| {
                slot.debug_selector(|| "countdown-summary".into())
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .text_color(rgb(MUTED))
                    .child(text)
            }))
            .child(
                primary_button("countdown-add")
                    .debug_selector(|| "countdown-add".into())
                    .h(px(36.))
                    .px(px(12.))
                    .flex_shrink_0()
                    .icon(control_icon(Icon::new(IconName::Plus).size(px(14.)), PAPER))
                    .child(control_label("添加倒数日", PAPER))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.begin_countdown_entry(window, cx)),
                    ),
            );

        let body =
            if self.countdown_items.is_empty() {
                div()
                    .debug_selector(|| "countdown-empty".into())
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
                            .child(control_icon(Icon::new(IconName::Bell).size(px(22.)), INK)),
                    )
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(INK))
                            .child("还没有倒数日"),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(MUTED))
                            .child("把考试、旅行或截止日记下来。"),
                    )
                    .into_any_element()
            } else {
                div()
                    .debug_selector(|| "countdown-grid".into())
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .gap(px(CARD_GAP))
                    .children(self.countdowns_by_priority(today).enumerate().map(
                        |(index, item)| self.countdown_card(index, item, today, card_width, cx),
                    ))
                    .into_any_element()
            };
        div()
            .debug_selector(|| "countdown-panel".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(header)
            .child(body)
            .into_any_element()
    }

    fn countdown_card(
        &self,
        index: usize,
        item: &Countdown,
        today: NaiveDate,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let days = (item.target_date - today).num_days();
        let accent = countdown_accent(days);
        let urgent = countdown_is_urgent(days);
        let soon = countdown_is_soon(days);
        let count = if days < 0 { -days } else { days };
        let (lead, tail) = if days < 0 {
            ("已过", "天")
        } else if days == 0 {
            ("", "今天")
        } else if days <= 7 {
            ("只剩", "天")
        } else {
            ("还有", "天")
        };
        let weekday = match item.target_date.weekday() {
            chrono::Weekday::Mon => "周一",
            chrono::Weekday::Tue => "周二",
            chrono::Weekday::Wed => "周三",
            chrono::Weekday::Thu => "周四",
            chrono::Weekday::Fri => "周五",
            chrono::Weekday::Sat => "周六",
            chrono::Weekday::Sun => "周日",
        };
        let date_label = format!("{} · {weekday}", item.target_date.format("%Y-%m-%d"));
        let created_date = Local
            .timestamp_opt(item.created_at, 0)
            .single()
            .map(|time| time.date_naive())
            .unwrap_or(today);
        let total_days = (item.target_date - created_date).num_days().max(1);
        let elapsed_days = (today - created_date).num_days().clamp(0, total_days);
        let progress = (elapsed_days as f32 / total_days as f32).clamp(0., 1.);

        let border = if urgent {
            rgba((DESTRUCTIVE << 8) | 0x40)
        } else if soon {
            rgba((COUNTDOWN_AMBER << 8) | 0x40)
        } else {
            rgba(0x00000014)
        };
        let background = surface_gradient(0xffffff, 0xf7f8fb, 180.);
        let icon_background = if urgent {
            surface_gradient(0xfce8e2, 0xf7d6ce, 180.)
        } else if soon {
            surface_gradient(0xf9ead2, 0xf3dcc0, 180.)
        } else {
            surface_gradient(0xedf0f5, 0xe0e5ee, 180.)
        };
        let edit = button(("countdown-edit", item.id as u64))
            .debug_selector({
                let id = item.id;
                move || format!("countdown-edit-{id}")
            })
            .custom(quiet_variant(cx))
            .h(px(26.))
            .px(px(4.))
            .child(control_label("编辑", MUTED))
            .on_click(cx.listener({
                let id = item.id;
                move |this, _, window, cx| this.begin_countdown_edit(id, window, cx)
            }));
        let delete = button(("countdown-delete", item.id as u64))
            .debug_selector({
                let id = item.id;
                move || format!("countdown-delete-{id}")
            })
            .custom(quiet_variant(cx))
            .h(px(26.))
            .px(px(4.))
            .tooltip("删除倒数日，需确认")
            .child(control_label("删除", DESTRUCTIVE))
            .on_click(cx.listener({
                let id = item.id;
                move |this, _, window, cx| this.delete_countdown(id, window, cx)
            }));
        let meta = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(single_line(date_label, 12.).text_color(rgb(MUTED)))
            .when(!item.note.trim().is_empty(), |column| {
                column.child(
                    single_line(item.note.clone(), 12.)
                        .id(("countdown-note", item.id as u64))
                        .tooltip({
                            let note = item.note.clone();
                            move |window, cx| Tooltip::new(note.clone()).build(window, cx)
                        })
                        .text_color(rgb(MUTED)),
                )
            })
            .child(
                div()
                    .w_full()
                    .h(px(4.))
                    .rounded(px(2.))
                    .bg(rgba(0x1d1d1f14))
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(relative(progress))
                            .rounded(px(2.))
                            .bg(rgb(accent)),
                    ),
            );
        div()
            .debug_selector(move || format!("countdown-card-{index}"))
            .w(px(width))
            .flex_shrink_0()
            .rounded(px(14.))
            .border_1()
            .border_color(border)
            .bg(background)
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .size(px(28.))
                            .flex_shrink_0()
                            .rounded(px(8.))
                            .bg(icon_background)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(control_icon(
                                Icon::new(IconName::Bell).size(px(14.)),
                                accent,
                            )),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            single_line(item.title.clone(), 16.)
                                .id(("countdown-name", item.id as u64))
                                .tooltip({
                                    let title = item.title.clone();
                                    move |window, cx| Tooltip::new(title.clone()).build(window, cx)
                                })
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(INK)),
                        ),
                    )
                    .child(edit)
                    .child(delete),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .debug_selector({
                                let id = item.id;
                                move || format!("countdown-days-{id}")
                            })
                            .flex_shrink_0()
                            .flex()
                            .items_end()
                            .gap(px(5.))
                            .when(!lead.is_empty(), |row| {
                                row.child(
                                    div()
                                        .pb(px(8.))
                                        .text_size(px(13.))
                                        .line_height(px(18.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(countdown_text_accent(days)))
                                        .child(lead),
                                )
                            })
                            .child(
                                div()
                                    .text_size(px(if days == 0 {
                                        36.
                                    } else if count >= 10000 {
                                        26.
                                    } else if count >= 1000 {
                                        36.
                                    } else {
                                        50.
                                    }))
                                    .line_height(px(if days == 0 { 42. } else { 56. }))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(accent))
                                    .child(if days == 0 {
                                        "今天".to_owned()
                                    } else {
                                        count.to_string()
                                    }),
                            )
                            .when(days != 0, |row| {
                                row.child(
                                    div()
                                        .pb(px(8.))
                                        .text_size(px(14.))
                                        .line_height(px(20.))
                                        .text_color(rgb(MUTED))
                                        .child(tail),
                                )
                            }),
                    )
                    .child(meta),
            )
    }

    pub(crate) fn countdown_editor(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let editing = self.countdown_editor.editing_id.is_some();
        let close = button("close-countdown-editor")
            .debug_selector(|| "close-countdown-editor".into())
            .custom(quiet_variant(cx))
            .size(px(28.))
            .icon(control_icon(IconName::Close, MUTED))
            .tooltip("关闭")
            .on_click(cx.listener(|this, _, window, cx| this.close_countdown_editor(window, cx)));
        let title = if editing {
            "编辑倒数日"
        } else {
            "新建倒数日"
        };
        let fields =
            editor_dialog::fields("countdown-editor-fields", &self.countdown_editor.scroll)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(field_label("标题"))
                        .child(field(&self.countdown_editor.title_input)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(field_label("目标日期"))
                        .child(
                            div()
                                .debug_selector(|| "countdown-date-input".into())
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(field(&self.countdown_editor.date_input)),
                                )
                                .child(
                                    crate::date_picker::trigger(
                                        "countdown-date-picker",
                                        "countdown-date-picker",
                                        cx,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, window, cx| {
                                            let input = this.countdown_editor.date_input.clone();
                                            this.date_picker.update(cx, |picker, cx| {
                                                picker.open_for(
                                                    input,
                                                    "目标日期",
                                                    false,
                                                    window,
                                                    cx,
                                                )
                                            });
                                        },
                                    )),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(field_label("备注（可选）"))
                        .child(field(&self.countdown_editor.note_input)),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(rgb(MUTED))
                        .child("每天打开 Force 时提醒，不计入专注时长。"),
                );
        let footer = editor_dialog::footer("countdown-editor-actions")
            .child(
                button("countdown-cancel")
                    .debug_selector(|| "countdown-cancel".into())
                    .custom(quiet_variant(cx))
                    .h(px(36.))
                    .child(control_label("取消", MUTED))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.close_countdown_editor(window, cx)),
                    ),
            )
            .child(
                primary_button("save-countdown")
                    .debug_selector(|| "save-countdown".into())
                    .tooltip(crate::view::shortcut("保存", "Enter", "Enter"))
                    .h(px(36.))
                    .child(control_label("保存", PAPER))
                    .on_click(cx.listener(|this, _, window, cx| this.save_countdown(window, cx))),
            );
        let panel = editor_dialog::panel("countdown-editor", window)
            .track_focus(&self.countdown_editor.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key.as_str() == "escape" && !this.date_picker.read(cx).is_open()
                {
                    cx.stop_propagation();
                    this.close_countdown_editor(window, cx);
                }
            }))
            .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, window, cx| {
                if !this.date_picker.read(cx).is_open() {
                    this.close_countdown_editor(window, cx);
                }
            }))
            .child(editor_dialog::heading(title, close))
            .child(fields)
            .child(editor_dialog::validation(
                "countdown-editor-error",
                self.countdown_editor.error.as_deref(),
            ))
            .child(footer);
        editor_dialog::overlay("countdown-editor-overlay", window, panel)
    }
}
