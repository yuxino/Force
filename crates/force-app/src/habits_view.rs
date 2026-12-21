//! A focused page for daily check-in habits, reusing the life check-in store.

use chrono::{Datelike, Days, Local, NaiveDate};
use force_core::{LifeItem, LifeKind};
use gpui::{prelude::*, *};
use gpui_component::{Icon, IconName, button::ButtonVariants, tooltip::Tooltip};

use crate::{
    label::single_line,
    life_model::{LifeEdit, habit_summary_label},
    model::{ForceView, Page},
    view::{
        CONTROL_LINE, DESTRUCTIVE, HABIT_DONE_BOTTOM, HABIT_DONE_TOP, INK, LINE, MUTED, PAPER,
        button, control_icon, control_label, primary_button, quiet_variant, surface_gradient,
    },
};

impl ForceView {
    pub(crate) fn habits_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let today = Local::now().date_naive();
        let Some(board) = self.life.board.as_ref().filter(|_| !self.life.load_failed) else {
            return div()
                .debug_selector(|| "habits-panel".into())
                .w_full()
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(rgb(DESTRUCTIVE))
                        .child("无法读取坚持事项，请稍后重试。"),
                )
                .into_any_element();
        };
        let habits: Vec<&LifeItem> = board
            .items
            .iter()
            .filter(|item| item.kind == LifeKind::CheckIn)
            .collect();
        let done_today = habits
            .iter()
            .filter(|item| item.check_in_days().iter().any(|entry| entry.day == today))
            .count();
        let summary = if habits.is_empty() {
            None
        } else if done_today == habits.len() {
            Some((
                format!("今天已全部打卡  {done_today} / {}", habits.len()),
                HABIT_DONE_BOTTOM,
            ))
        } else {
            Some((
                format!(
                    "今天已打卡  {done_today} / {}    点击日期可补打卡或取消",
                    habits.len()
                ),
                MUTED,
            ))
        };
        let add = primary_button("habit-add")
            .debug_selector(|| "habit-add".into())
            .h(px(36.))
            .px(px(12.))
            .flex_shrink_0()
            .icon(control_icon(Icon::new(IconName::Plus).size(px(14.)), PAPER))
            .child(control_label("添加习惯", PAPER))
            .on_click(cx.listener(|this, _, window, cx| {
                this.begin_life_editor(LifeEdit::Add(None), window, cx)
            }));
        let header = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when_some(summary, |slot, (text, color)| {
                        slot.debug_selector(|| "habits-summary".into())
                            .text_size(px(13.))
                            .line_height(px(19.))
                            .text_color(rgb(color))
                            .child(text)
                    }),
            )
            .child(add);
        let body: AnyElement = if habits.is_empty() {
            div()
                .debug_selector(|| "habits-empty".into())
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
                        .child(control_icon(
                            Icon::new(IconName::CircleCheck).size(px(22.)),
                            INK,
                        )),
                )
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(INK))
                        .child("还没有坚持事项"),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(MUTED))
                        .child("比如早睡、喝水、阅读。"),
                )
                .into_any_element()
        } else {
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(10.))
                .children(
                    habits
                        .iter()
                        .enumerate()
                        .map(|(index, item)| self.habit_card(index, item, today, cx)),
                )
                .into_any_element()
        };
        div()
            .debug_selector(|| "habits-panel".into())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(header)
            .child(body)
            .into_any_element()
    }

    fn habit_card(
        &self,
        index: usize,
        item: &LifeItem,
        today: NaiveDate,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = item.id;
        let today_done = item.check_in_days().iter().any(|entry| entry.day == today);
        let mut days = Vec::with_capacity(7);
        for offset in (0..7).rev() {
            if let Some(day) = today.checked_sub_days(Days::new(offset)) {
                days.push(day);
            }
        }
        let mut day_pills = div().flex().items_center().gap(px(5.)).child(
            div()
                .debug_selector(move || format!("habit-week-label-{index}"))
                .w(px(46.))
                .flex_shrink_0()
                .whitespace_nowrap()
                .text_size(px(11.))
                .line_height(px(16.))
                .text_color(rgb(MUTED))
                .child("近 7 天"),
        );
        for (offset, day) in days.into_iter().enumerate() {
            let done = item.check_in_days().iter().any(|entry| entry.day == day);
            let is_today = day == today;
            let hint = format!(
                "{} · {}",
                day.format("%Y-%m-%d"),
                if done {
                    "点击取消打卡"
                } else {
                    "点击打卡"
                }
            );
            day_pills = day_pills.child(
                div()
                    .id(("habit-day", id as u64 * 16 + offset as u64))
                    .debug_selector(move || format!("habit-day-{index}-{offset}"))
                    .size(px(26.))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(if is_today && !done {
                        rgb(INK)
                    } else {
                        rgba(0x00000000)
                    })
                    .bg(if done {
                        surface_gradient(HABIT_DONE_TOP, HABIT_DONE_BOTTOM, 180.)
                    } else {
                        surface_gradient(0xf3f4f7, 0xebedf2, 180.)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .text_color(rgb(if done { PAPER } else { MUTED }))
                    .font_weight(if is_today {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .hover(|style| style.border_color(rgb(INK)))
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        if event.click_count() == 1 {
                            this.toggle_habit_day(id, day, cx);
                        }
                    }))
                    .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
                    .child(if is_today {
                        "今".to_owned()
                    } else {
                        day.day().to_string()
                    }),
            );
        }
        let detail = habit_summary_label(item, today);
        let today_action: AnyElement = if today_done {
            div()
                .flex_shrink_0()
                .h(px(32.))
                .px(px(10.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgba((HABIT_DONE_BOTTOM << 8) | 0x40))
                .bg(surface_gradient(0xeaf2f0, 0xdce9e5, 180.))
                .flex()
                .items_center()
                .gap(px(5.))
                .child(control_icon(
                    Icon::new(IconName::Check).size(px(13.)),
                    HABIT_DONE_BOTTOM,
                ))
                .child(control_label("今天已打卡", INK))
                .into_any_element()
        } else {
            button(("habit-check", id as u64))
                .debug_selector(move || format!("habit-check-{id}"))
                .custom(quiet_variant(cx))
                .h(px(32.))
                .px(px(10.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(CONTROL_LINE))
                .bg(surface_gradient(0xffffff, 0xf3f4f7, 180.))
                .child(control_label("今天做了", INK))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.check_in_habit_today(id, cx);
                }))
                .into_any_element()
        };
        let edit_item = item.clone();
        let backfill_item = item.clone();
        div()
            .debug_selector(move || format!("habit-row-{index}"))
            .w_full()
            .min_w_0()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(LINE))
            .bg(surface_gradient(0xffffff, 0xf7f8fb, 180.))
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .size(px(30.))
                            .flex_shrink_0()
                            .rounded(px(9.))
                            .bg(if today_done {
                                surface_gradient(0xeaf2f0, 0xdce9e5, 180.)
                            } else {
                                surface_gradient(0xedf0f5, 0xe0e5ee, 180.)
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(control_icon(
                                Icon::new(IconName::CircleCheck).size(px(15.)),
                                if today_done { HABIT_DONE_BOTTOM } else { INK },
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(
                                single_line(item.title.clone(), 16.)
                                    .id(("habit-name", id as u64))
                                    .tooltip({
                                        let title = item.title.clone();
                                        move |window, cx| {
                                            Tooltip::new(title.clone()).build(window, cx)
                                        }
                                    })
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(INK)),
                            )
                            .child(single_line(detail, 12.).text_color(rgb(MUTED))),
                    )
                    .child(today_action),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(day_pills)
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .child(
                                button(("habit-analysis", id as u64))
                                    .debug_selector(move || format!("habit-analysis-{id}"))
                                    .custom(quiet_variant(cx))
                                    .h(px(26.))
                                    .px(px(6.))
                                    .child(control_label("看统计", MUTED))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.navigate(Page::Analysis, window, cx);
                                        this.show_analysis_scope(
                                            crate::analysis_model::AnalysisScope::Habits,
                                            window,
                                            cx,
                                        );
                                        this.select_life_chart_item(id, cx);
                                    })),
                            )
                            .child(
                                button(("habit-backfill", id as u64))
                                    .debug_selector(move || format!("habit-backfill-{id}"))
                                    .custom(quiet_variant(cx))
                                    .h(px(26.))
                                    .px(px(6.))
                                    .child(control_label("补打卡", MUTED))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.begin_life_editor(
                                            LifeEdit::Record(backfill_item.clone(), None),
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                button(("habit-edit", id as u64))
                                    .debug_selector(move || format!("habit-edit-{id}"))
                                    .custom(quiet_variant(cx))
                                    .h(px(26.))
                                    .px(px(6.))
                                    .child(control_label("编辑", MUTED))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.begin_life_editor(
                                            LifeEdit::Edit(edit_item.clone()),
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            )
    }
}
