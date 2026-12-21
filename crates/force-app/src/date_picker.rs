//! A shared calendar for form drafts and record navigation. Only confirmation changes the target.
use chrono::{Datelike, Days, Local, Months, NaiveDate};
use gpui::{prelude::*, *};
use gpui_component::{
    IconName,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    input::InputState,
};

use crate::{
    label::single_line,
    view::{
        CONTROL_LINE, ControlState, HOVER, INK, LINE, MUTED, PAPER, PRESSED, SURFACE, button,
        control_icon, control_label, primary_button, quiet_variant,
    },
};

actions!(date_picker, [NextField, PreviousField]);

enum Target {
    Input(Entity<InputState>, String),
    Records,
}

pub(crate) struct RecordDateSelected(pub(crate) NaiveDate);
impl EventEmitter<RecordDateSelected> for DatePicker {}

pub(crate) struct DatePicker {
    target: Option<Target>,
    title: &'static str,
    selected: NaiveDate,
    month: NaiveDate,
    allow_future: bool,
    focus: FocusHandle,
    return_focus: Option<FocusHandle>,
}

impl DatePicker {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        cx.bind_keys([
            KeyBinding::new("tab", NextField, Some("DatePicker")),
            KeyBinding::new("shift-tab", PreviousField, Some("DatePicker")),
        ]);
        let today = Local::now().date_naive();
        Self {
            target: None,
            title: "日期",
            selected: today,
            month: month_start(today),
            allow_future: true,
            focus: cx.focus_handle().tab_stop(false),
            return_focus: None,
        }
    }

    pub(crate) fn open_for(
        &mut self,
        input: Entity<InputState>,
        title: &'static str,
        allow_future: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let today = Local::now().date_naive();
        let original = input.read(cx).value().to_string();
        let parsed = parse_date(&original).unwrap_or(today);
        let selected = if allow_future {
            parsed
        } else {
            parsed.min(today)
        };
        self.return_focus = Some(input.focus_handle(cx));
        self.target = Some(Target::Input(input, original));
        self.open(selected, title, allow_future, window, cx);
    }

    pub(crate) fn open_records(
        &mut self,
        day: NaiveDate,
        focus: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.return_focus = Some(focus);
        self.target = Some(Target::Records);
        self.open(
            day.min(Local::now().date_naive()),
            "查看记录",
            false,
            window,
            cx,
        );
    }

    fn open(
        &mut self,
        selected: NaiveDate,
        title: &'static str,
        allow_future: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.title = title;
        self.selected = selected;
        self.month = month_start(selected);
        self.allow_future = allow_future;
        self.focus.focus(window);
        cx.notify();
    }

    pub(crate) fn is_open(&self) -> bool {
        self.target.is_some()
    }

    pub(crate) fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let owned_focus = self.focus.contains_focused(window, cx);
        self.target = None;
        if let Some(focus) = self.return_focus.take().filter(|_| owned_focus) {
            focus.focus(window);
        }
        cx.notify();
    }

    fn confirm_date(&mut self, date: NaiveDate, window: &mut Window, cx: &mut Context<Self>) {
        let today = Local::now().date_naive();
        if !self.allow_future && date > today {
            return;
        }
        match self.target.take() {
            Some(Target::Records) => cx.emit(RecordDateSelected(date)),
            Some(Target::Input(target, original)) => {
                // A changed parent draft must never receive an old picker result.
                if target.read(cx).value().as_ref() == original {
                    let value = date.format("%Y-%m-%d").to_string();
                    target.update(cx, |input, cx| input.set_value(value, window, cx));
                }
            }
            None => return,
        }
        self.dismiss(window, cx);
    }

    fn shift_month(&mut self, delta: i32, cx: &mut Context<Self>) {
        let next = if delta >= 0 {
            self.month.checked_add_months(Months::new(delta as u32))
        } else {
            self.month
                .checked_sub_months(Months::new(delta.unsigned_abs()))
        };
        let Some(next) = next.filter(|day| (1..=9999).contains(&day.year())) else {
            return;
        };
        if !self.allow_future && next > month_start(Local::now().date_naive()) {
            return;
        }
        self.month = month_start(next);
        cx.notify();
    }

    fn adjust_days(&mut self, delta: i64, cx: &mut Context<Self>) {
        let today = Local::now().date_naive();
        let next = if delta >= 0 {
            self.selected.checked_add_days(Days::new(delta as u64))
        } else {
            self.selected
                .checked_sub_days(Days::new(delta.unsigned_abs()))
        };
        let Some(mut next) = next.filter(|day| (1..=9999).contains(&day.year())) else {
            return;
        };
        if !self.allow_future && next > today {
            next = today;
        }
        if next != self.selected {
            self.selected = next;
            self.month = month_start(next);
            cx.notify();
        }
    }

    fn cycle_focus(&self, backwards: bool, window: &mut Window, cx: &mut Context<Self>) {
        let first = window.focused(cx);
        loop {
            if backwards {
                window.focus_prev();
            } else {
                window.focus_next();
            }
            if self.focus.contains_focused(window, cx) {
                break;
            }
            if window.focused(cx) == first {
                self.focus.focus(window);
                break;
            }
        }
        cx.stop_propagation();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_open()
            || event.keystroke.modifiers.platform
            || event.keystroke.modifiers.control
            || event.keystroke.modifiers.alt
        {
            return;
        }
        match event.keystroke.key.as_str() {
            "left" => self.adjust_days(-1, cx),
            "right" => self.adjust_days(1, cx),
            "up" => self.adjust_days(-7, cx),
            "down" => self.adjust_days(7, cx),
            "escape" => self.dismiss(window, cx),
            "enter" if self.focus.is_focused(window) => {
                self.confirm_date(self.selected, window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Focusable for DatePicker {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for DatePicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.is_open() {
            return div().into_any_element();
        }
        let today = Local::now().date_naive();
        let yesterday = today.checked_sub_days(Days::new(1));
        let tomorrow = today.checked_add_days(Days::new(1));
        let month = self.month;
        let next_month_disabled = !self.allow_future && month >= month_start(today);
        let offset = u64::from(month.weekday().num_days_from_monday());
        let first = month.checked_sub_days(Days::new(offset)).unwrap_or(month);

        let mut weeks = Vec::with_capacity(6);
        for week in 0..6_u64 {
            let mut row = Vec::with_capacity(7);
            for weekday in 0..7_u64 {
                let Some(day) = first
                    .checked_add_days(Days::new(week * 7 + weekday))
                    .filter(|day| (1..=9999).contains(&day.year()))
                else {
                    row.push(div().flex_1().h(px(30.)).into_any_element());
                    continue;
                };
                let disabled = !self.allow_future && day > today;
                let selected = day == self.selected;
                let is_today = day == today;
                let in_month = day.month() == month.month();
                let foreground = if selected {
                    PAPER
                } else if disabled {
                    0xb5b5b5
                } else if in_month {
                    INK
                } else {
                    MUTED
                };
                row.push(
                    div()
                        .flex_1()
                        .flex()
                        .justify_center()
                        .child(
                            button(SharedString::from(format!("date-picker-day-{day}")))
                                .debug_selector(move || format!("date-picker-day-{day}"))
                                .custom(
                                    ButtonCustomVariant::new(cx)
                                        .color(if selected {
                                            rgb(INK).into()
                                        } else {
                                            rgba(0x00000000).into()
                                        })
                                        .foreground(rgb(foreground).into())
                                        .border(if is_today && !selected {
                                            rgb(INK).into()
                                        } else {
                                            rgba(0x00000000).into()
                                        })
                                        .hover(
                                            rgb(if selected {
                                                0x2e2e2e
                                            } else if disabled {
                                                PAPER
                                            } else {
                                                HOVER
                                            })
                                            .into(),
                                        )
                                        .active(rgb(if selected { INK } else { PRESSED }).into()),
                                )
                                .size(px(32.))
                                .p_0()
                                .rounded(px(5.))
                                .unavailable(disabled)
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(if selected || is_today {
                                            FontWeight::MEDIUM
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(rgb(foreground))
                                        .child(day.day().to_string()),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.confirm_date(day, window, cx);
                                })),
                        )
                        .into_any_element(),
                );
            }
            weeks.push(div().w_full().flex().gap(px(2.)).children(row));
        }

        let quick_choices: Vec<(&'static str, &'static str, NaiveDate)> = [
            yesterday.map(|day| ("date-picker-yesterday", "昨天", day)),
            Some(("date-picker-today", "今天", today)),
            self.allow_future
                .then_some(tomorrow)
                .flatten()
                .map(|day| ("date-picker-tomorrow", "明天", day)),
        ]
        .into_iter()
        .flatten()
        .collect();

        let panel =
            div()
                .id("date-picker")
                .debug_selector(|| "date-picker".into())
                .track_focus(&self.focus)
                .key_context("DatePicker")
                .on_action(cx.listener(|this, _: &NextField, window, cx| {
                    this.cycle_focus(false, window, cx)
                }))
                .on_action(cx.listener(|this, _: &PreviousField, window, cx| {
                    this.cycle_focus(true, window, cx)
                }))
                .capture_action(cx.listener(|this, _: &crate::SaveMoment, window, cx| {
                    this.confirm_date(this.selected, window, cx);
                    cx.stop_propagation();
                }))
                .on_key_down(cx.listener(Self::on_key_down))
                .on_mouse_down_out(cx.listener(|_, _, window, cx| {
                    // Keep the parent editor protected for the whole pointer dispatch.
                    cx.defer_in(window, |this, window, cx| this.dismiss(window, cx));
                }))
                .w(px(304.))
                .p(px(16.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(CONTROL_LINE))
                .bg(rgb(PAPER))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            single_line(self.title, 14.)
                                .w(px(110.))
                                .font_weight(FontWeight::MEDIUM),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.))
                                .child(
                                    button("date-picker-prev-month")
                                        .debug_selector(|| "date-picker-prev-month".into())
                                        .custom(quiet_variant(cx))
                                        .size(px(28.))
                                        .icon(control_icon(IconName::ChevronLeft, INK))
                                        .tooltip("上个月")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.shift_month(-1, cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .debug_selector(|| "date-picker-month".into())
                                        .w(px(82.))
                                        .text_center()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(month.format("%Y年%-m月").to_string()),
                                )
                                .child(
                                    button("date-picker-next-month")
                                        .debug_selector(|| "date-picker-next-month".into())
                                        .custom(quiet_variant(cx))
                                        .size(px(28.))
                                        .icon(control_icon(
                                            IconName::ChevronRight,
                                            if next_month_disabled { MUTED } else { INK },
                                        ))
                                        .tooltip("下个月")
                                        .unavailable(next_month_disabled)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.shift_month(1, cx);
                                        })),
                                ),
                        ),
                )
                .child(div().flex().items_center().gap(px(6.)).children(
                    quick_choices.into_iter().map(|(id, label, day)| {
                        let active = self.selected == day;
                        button(id)
                            .debug_selector(move || id.into())
                            .custom(
                                ButtonCustomVariant::new(cx)
                                    .color(rgb(if active { SURFACE } else { PAPER }).into())
                                    .foreground(rgb(if active { INK } else { MUTED }).into())
                                    .border(rgb(if active { CONTROL_LINE } else { LINE }).into())
                                    .hover(rgb(HOVER).into())
                                    .active(rgb(PRESSED).into()),
                            )
                            .h(px(26.))
                            .px(px(10.))
                            .child(control_label(label, if active { INK } else { MUTED }))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.confirm_date(day, window, cx);
                            }))
                    }),
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(div().w_full().flex().gap(px(2.)).pb(px(2.)).children(
                            ["一", "二", "三", "四", "五", "六", "日"].map(|weekday| {
                                div()
                                    .flex_1()
                                    .text_center()
                                    .text_size(px(12.))
                                    .text_color(rgb(MUTED))
                                    .child(weekday)
                            }),
                        ))
                        .children(weeks),
                )
                .child(
                    div()
                        .pt(px(8.))
                        .border_t_1()
                        .border_color(rgb(LINE))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            single_line("方向键微调", 12.)
                                .w(px(112.))
                                .text_color(rgb(MUTED)),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(
                                    button("date-picker-cancel")
                                        .debug_selector(|| "date-picker-cancel".into())
                                        .custom(quiet_variant(cx))
                                        .h(px(32.))
                                        .child(control_label("取消", MUTED))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.dismiss(window, cx)
                                        })),
                                )
                                .child(
                                    primary_button("date-picker-confirm")
                                        .debug_selector(|| "date-picker-confirm".into())
                                        .h(px(32.))
                                        .child(control_label("确定", PAPER))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.confirm_date(this.selected, window, cx)
                                        })),
                                ),
                        ),
                );

        div()
            .id("date-picker-overlay")
            .debug_selector(|| "date-picker-overlay".into())
            .absolute()
            .inset_0()
            .size_full()
            .occlude()
            .bg(rgba(0x00000010))
            .flex()
            .items_center()
            .justify_center()
            .child(panel)
            .into_any_element()
    }
}

/// Calendar trigger matches the quiet feedback and weight of the clock trigger.
pub(crate) fn trigger(
    id: impl Into<ElementId>,
    selector: impl Into<SharedString>,
    cx: &App,
) -> Button {
    let selector = selector.into();
    button(id)
        .debug_selector(move || selector.clone().into())
        .custom(quiet_variant(cx))
        .size(px(32.))
        .p_0()
        .tooltip("选择日期")
        .child(
            div()
                .relative()
                .size(px(16.))
                .rounded(px(3.))
                .border_1()
                .border_color(rgb(MUTED))
                .child(
                    div()
                        .absolute()
                        .left(px(3.))
                        .top(px(-2.))
                        .w(px(1.))
                        .h(px(3.))
                        .bg(rgb(MUTED)),
                )
                .child(
                    div()
                        .absolute()
                        .right(px(3.))
                        .top(px(-2.))
                        .w(px(1.))
                        .h(px(3.))
                        .bg(rgb(MUTED)),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(4.))
                        .h(px(1.))
                        .bg(rgb(MUTED)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(3.))
                        .top(px(7.))
                        .size(px(2.))
                        .rounded_full()
                        .bg(rgb(MUTED)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(6.))
                        .top(px(7.))
                        .size(px(2.))
                        .rounded_full()
                        .bg(rgb(MUTED)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(9.))
                        .top(px(7.))
                        .size(px(2.))
                        .rounded_full()
                        .bg(rgb(MUTED)),
                ),
        )
}

fn month_start(date: NaiveDate) -> NaiveDate {
    date.with_day(1).unwrap_or(date)
}

fn parse_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").ok()
}

#[cfg(test)]
mod tests {
    use super::parse_date;
    use chrono::NaiveDate;

    #[test]
    fn date_picker_parses_iso_dates_and_ignores_incomplete_input() {
        assert_eq!(
            parse_date(" 2026-11-25 "),
            NaiveDate::from_ymd_opt(2026, 11, 25)
        );
        assert_eq!(parse_date("2026-02-30"), None);
        assert_eq!(parse_date("unfinished"), None);
    }
}
