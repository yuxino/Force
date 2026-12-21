//! Once-per-day prompt that surfaces countdowns and asks about check-in habits.

use std::{
    fs::{self, OpenOptions},
    io::Write as _,
    path::Path,
};

use chrono::{Local, NaiveDate};
use force_core::LifeKind;
use gpui::{Context, FocusHandle, MouseDownEvent, Window, prelude::*, *};
use gpui_component::{Icon, IconName, button::ButtonVariants};

use crate::{
    countdown::{countdown_label, countdown_text_accent},
    editor_dialog,
    label::single_line,
    model::{ForceView, Page},
    view::{
        CONTROL_LINE, INK, LINE, MUTED, PAPER, button, control_icon, control_label, primary_button,
        quiet_variant, section_heading, surface_gradient,
    },
};

const PROMPT_FILE: &str = "daily_prompt.txt";

pub(crate) struct DailyPromptState {
    pub(crate) visible: bool,
    pub(crate) scroll: ScrollHandle,
    last_shown_on: Option<NaiveDate>,
    pub(crate) focus_handle: FocusHandle,
}

impl DailyPromptState {
    pub(crate) fn new(cx: &mut Context<ForceView>, data_dir: &Path) -> Self {
        Self {
            visible: false,
            scroll: ScrollHandle::new(),
            last_shown_on: read_prompt_day(data_dir),
            focus_handle: cx.focus_handle(),
        }
    }
}

fn read_prompt_day(data_dir: &Path) -> Option<NaiveDate> {
    fs::read_to_string(data_dir.join(PROMPT_FILE))
        .ok()
        .and_then(|value| NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").ok())
}

fn write_prompt_day(data_dir: &Path, day: NaiveDate) {
    let _ = fs::create_dir_all(data_dir);
    let path = data_dir.join(PROMPT_FILE);
    let mut options = OpenOptions::new();
    options.create(true).write(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    if let Ok(mut file) = options.open(&path) {
        let _ = writeln!(file, "{}", day.format("%Y-%m-%d"));
    }
}

impl ForceView {
    pub(crate) fn maybe_show_daily_prompt(&mut self, cx: &mut Context<Self>) {
        if self.daily_prompt.visible || self.storage_failed {
            return;
        }
        let today = Local::now().date_naive();
        if self.daily_prompt.last_shown_on == Some(today) {
            return;
        }
        let has_habits = self.life.board.as_ref().is_some_and(|board| {
            board
                .items
                .iter()
                .any(|item| item.kind == LifeKind::CheckIn)
        });
        if self.countdown_items.is_empty() && !has_habits {
            return;
        }
        // A new day reuses this state, so reopen the prompt at the top.
        self.daily_prompt.scroll.set_offset(point(px(0.), px(0.)));
        self.daily_prompt.visible = true;
        self.remember_visible_prompt();
        cx.notify();
    }

    // A hidden manager may prepare the prompt at midnight. Count it once
    // the window opens, even if the user quits without pressing Close.
    pub(crate) fn remember_visible_prompt(&mut self) {
        if !self.compact && self.daily_prompt.visible {
            let today = Local::now().date_naive();
            if self.daily_prompt.last_shown_on != Some(today) {
                self.daily_prompt.last_shown_on = Some(today);
                write_prompt_day(&self.data_dir, today);
            }
        }
    }

    pub(crate) fn dismiss_daily_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.daily_prompt.visible {
            return;
        }
        self.daily_prompt.visible = false;
        window.focus(&self.focus_handle);
        cx.notify();
    }

    fn daily_prompt_moment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_daily_prompt(window, cx);
        self.begin_moment(None, window, cx);
    }

    fn daily_prompt_habits(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_daily_prompt(window, cx);
        self.navigate(Page::Habits, window, cx);
    }

    pub(crate) fn daily_prompt_layer(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let today = Local::now().date_naive();
        let habits: Vec<_> = self
            .life
            .board
            .as_ref()
            .map(|board| {
                board
                    .items
                    .iter()
                    .filter(|item| item.kind == LifeKind::CheckIn)
                    .collect()
            })
            .unwrap_or_default();
        // Leave room for check-in actions above the fold in a mixed prompt.
        let countdowns = self
            .countdowns_by_priority(today)
            .take(if habits.is_empty() { 4 } else { 2 });
        let title = if habits.is_empty() {
            "别忘了这些日子"
        } else {
            "今天做了吗？"
        };
        let close = button("close-daily-prompt")
            .debug_selector(|| "close-daily-prompt".into())
            .custom(quiet_variant(cx))
            .size(px(28.))
            .icon(control_icon(IconName::Close, MUTED))
            .tooltip("关闭（Esc）")
            .on_click(cx.listener(|this, _, window, cx| this.dismiss_daily_prompt(window, cx)));
        // Keep one handle for the prompt's lifetime. A handle created per render
        // would reset the wheel offset on every frame and the list could not scroll.
        let mut content =
            editor_dialog::fields("daily-prompt-fields", &self.daily_prompt.scroll).max_h(px(430.));
        if !self.countdown_items.is_empty() {
            let count = self.countdown_items.len();
            let heading = div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .flex_shrink_0()
                .child(section_heading("倒数日"))
                .child(
                    button("daily-open-countdowns")
                        .debug_selector(|| "daily-open-countdowns".into())
                        .custom(quiet_variant(cx))
                        .h(px(28.))
                        .px(px(8.))
                        .child(control_label(format!("查看全部（{count}）"), MUTED))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.navigate(Page::Countdown, window, cx)
                        })),
                );
            content = content.child(heading).child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(countdowns.map(|item| {
                        let days = (item.target_date - today).num_days();
                        let accent = countdown_text_accent(days);
                        div()
                            .debug_selector({
                                let id = item.id;
                                move || format!("daily-countdown-{id}")
                            })
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .px(px(12.))
                            .py(px(9.))
                            .rounded(px(12.))
                            .border_1()
                            .border_color(rgb(LINE))
                            .bg(surface_gradient(0xffffff, 0xf6f7fa, 180.))
                            .child(
                                div()
                                    .size(px(30.))
                                    .flex_shrink_0()
                                    .rounded(px(9.))
                                    .bg(surface_gradient(0xedf0f5, 0xe0e5ee, 180.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(control_icon(
                                        Icon::new(IconName::Bell).size(px(14.)),
                                        INK,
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
                                        single_line(item.title.clone(), 14.)
                                            .id(("daily-countdown-name", item.id as u64))
                                            .tooltip({
                                                let title = item.title.clone();
                                                move |window, cx| {
                                                    gpui_component::tooltip::Tooltip::new(
                                                        title.clone(),
                                                    )
                                                    .build(window, cx)
                                                }
                                            })
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(INK)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .line_height(px(17.))
                                            .text_color(rgb(MUTED))
                                            .child(item.target_date.format("%Y-%m-%d").to_string()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(accent))
                                    .child(countdown_label(days)),
                            )
                    })),
            );
        }
        if !habits.is_empty() {
            let done = habits
                .iter()
                .filter(|item| item.check_in_days().iter().any(|entry| entry.day == today))
                .count();
            let heading = div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .flex_shrink_0()
                .child(section_heading("每天坚持"))
                .child(
                    div()
                        .debug_selector(|| "daily-habit-progress".into())
                        .text_size(px(13.))
                        .text_color(rgb(MUTED))
                        .child(format!("已打卡  {done} / {}", habits.len())),
                );
            content = content.child(heading).child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(habits.iter().map(|item| {
                        let id = item.id;
                        let done_today =
                            item.check_in_days().iter().any(|entry| entry.day == today);
                        let detail = crate::life_model::habit_summary_label(item, today);
                        let action: AnyElement = if done_today {
                            div()
                                .flex_shrink_0()
                                .h(px(34.))
                                .px(px(12.))
                                .rounded(px(9.))
                                .border_1()
                                .border_color(rgb(CONTROL_LINE))
                                .bg(surface_gradient(0xe9eaef, 0xdddfe6, 180.))
                                .flex()
                                .items_center()
                                .gap(px(5.))
                                .child(control_icon(Icon::new(IconName::Check).size(px(13.)), INK))
                                .child(control_label("已打卡", INK))
                                .into_any_element()
                        } else {
                            button(("daily-habit-check", id as u64))
                                .debug_selector(move || format!("daily-habit-check-{id}"))
                                .custom(quiet_variant(cx))
                                .h(px(34.))
                                .px(px(12.))
                                .rounded(px(9.))
                                .border_1()
                                .border_color(rgb(CONTROL_LINE))
                                .bg(surface_gradient(0xffffff, 0xf3f4f7, 180.))
                                .child(control_label("今天做了", INK))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.check_in_habit_today(id, cx);
                                }))
                                .into_any_element()
                        };
                        div()
                            .debug_selector(move || format!("daily-habit-{id}"))
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .px(px(12.))
                            .py(px(9.))
                            .rounded(px(12.))
                            .border_1()
                            .border_color(rgb(LINE))
                            .bg(if done_today {
                                surface_gradient(0xf4f5f8, 0xebeef3, 180.)
                            } else {
                                surface_gradient(0xffffff, 0xf6f7fa, 180.)
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        single_line(item.title.clone(), 14.)
                                            .id(("daily-title", item.id as u64))
                                            .tooltip({
                                                let title = item.title.clone();
                                                move |window, cx| {
                                                    gpui_component::tooltip::Tooltip::new(
                                                        title.clone(),
                                                    )
                                                    .build(window, cx)
                                                }
                                            })
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(INK)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .line_height(px(17.))
                                            .text_color(rgb(MUTED))
                                            .child(detail),
                                    ),
                            )
                            .child(action)
                    })),
            );
        }
        let footer = editor_dialog::footer("daily-prompt-actions")
            .child(
                button("daily-prompt-moment")
                    .debug_selector(|| "daily-prompt-moment".into())
                    .custom(quiet_variant(cx))
                    .h(px(36.))
                    .child(control_label("记下今天的一件事", MUTED))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.daily_prompt_moment(window, cx)),
                    ),
            )
            .child(div().flex_1())
            .when(!habits.is_empty(), |footer| {
                footer.child(
                    button("daily-prompt-habits")
                        .debug_selector(|| "daily-prompt-habits".into())
                        .custom(quiet_variant(cx))
                        .h(px(36.))
                        .child(control_label("查看习惯", INK))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.daily_prompt_habits(window, cx)),
                        ),
                )
            })
            .child(
                primary_button("daily-prompt-close")
                    .debug_selector(|| "daily-prompt-close".into())
                    .h(px(36.))
                    .child(control_label("知道了", PAPER))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.dismiss_daily_prompt(window, cx)),
                    ),
            );
        let panel = editor_dialog::panel("daily-prompt", window)
            .track_focus(&self.daily_prompt.focus_handle)
            .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.dismiss_daily_prompt(window, cx);
            }))
            .child(editor_dialog::heading(title, close))
            .child(content)
            .child(footer);
        editor_dialog::overlay("daily-prompt-overlay", window, panel)
    }
}
