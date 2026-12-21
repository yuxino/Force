//! Countdown dates and their editor state.

use chrono::{Datelike, Local, NaiveDate};
use force_core::{Countdown, Error};
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, PromptButton, PromptLevel,
    ScrollHandle, Window,
};
use gpui_component::input::InputState;

use crate::model::{ForceView, Page};
use crate::view::{CHART_BLUE, CHART_BLUE_TEXT, DESTRUCTIVE};

/// Same red as destructive controls: one shared token instead of a second hex.
pub(crate) const COUNTDOWN_RED: u32 = DESTRUCTIVE;
/// Text-safe deep amber for small status copy; the lighter [`crate::view::CHART_AMBER`]
/// is a non-text chart mark and must not be reused for text on white.
pub(crate) const COUNTDOWN_AMBER: u32 = 0x9a5a13;

/// A neutral, human-readable urgency label for a date relative to today.
pub(crate) fn countdown_label(days: i64) -> String {
    match days {
        days if days < 0 => format!("已过 {} 天", -days),
        0 => "就是今天".to_owned(),
        1..=7 => format!("只剩 {days} 天"),
        days => format!("还有 {days} 天"),
    }
}

/// Red for today/overdue/next week, warm amber for the coming month, calm muted
/// blue otherwise. The card uses this for its large figure, bell and progress
/// bar; small status copy uses [`countdown_text_accent`].
pub(crate) fn countdown_accent(days: i64) -> u32 {
    match days {
        days if days <= 7 => COUNTDOWN_RED,
        days if days <= 30 => COUNTDOWN_AMBER,
        _ => CHART_BLUE,
    }
}

/// Text-sized copy keeps the same urgency ramp but uses the text-safe blue for
/// far-away dates so 13px labels clear 4.5:1 on the card's light stops.
pub(crate) fn countdown_text_accent(days: i64) -> u32 {
    match days {
        days if days <= 7 => COUNTDOWN_RED,
        days if days <= 30 => COUNTDOWN_AMBER,
        _ => CHART_BLUE_TEXT,
    }
}

pub(crate) fn countdown_is_urgent(days: i64) -> bool {
    days <= 7
}

/// Warm the card surface for the approaching month, leaving far-away dates
/// calm and letting red/amber urgency read at a glance.
pub(crate) fn countdown_is_soon(days: i64) -> bool {
    (8..=30).contains(&days)
}

pub(crate) struct CountdownState {
    pub(crate) visible: bool,
    pub(crate) editing_id: Option<i64>,
    pub(crate) title_input: Entity<InputState>,
    pub(crate) date_input: Entity<InputState>,
    pub(crate) note_input: Entity<InputState>,
    pub(crate) error: Option<String>,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) scroll: ScrollHandle,
}

impl CountdownState {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<ForceView>) -> Self {
        Self {
            visible: false,
            editing_id: None,
            title_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("例如 期末考试（预计）")),
            date_input: cx.new(|cx| InputState::new(window, cx).placeholder("YYYY-MM-DD")),
            note_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("可选，比如报名截止、考场提醒")),
            error: None,
            focus_handle: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        }
    }
}

impl ForceView {
    /// The store orders dates ascending. Surface upcoming dates first, then
    /// past events starting with the most recent, without reordering storage.
    pub(crate) fn countdowns_by_priority(
        &self,
        today: NaiveDate,
    ) -> impl Iterator<Item = &Countdown> {
        let split = self
            .countdown_items
            .partition_point(|item| item.target_date < today);
        let (past, upcoming) = self.countdown_items.split_at(split);
        upcoming.iter().chain(past.iter().rev())
    }

    pub(crate) fn begin_countdown_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_countdown_editor(None, window, cx);
    }

    pub(crate) fn begin_countdown_edit(
        &mut self,
        id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.countdown_items.iter().any(|item| item.id == id) {
            return;
        }
        self.open_countdown_editor(Some(id), window, cx);
    }

    fn open_countdown_editor(
        &mut self,
        id: Option<i64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = id.and_then(|id| self.countdown_items.iter().find(|item| item.id == id));
        let (title, date, note) = source
            .map(|item| {
                (
                    item.title.clone(),
                    item.target_date.format("%Y-%m-%d").to_string(),
                    item.note.clone(),
                )
            })
            .unwrap_or_else(|| {
                (
                    String::new(),
                    Local::now()
                        .date_naive()
                        .succ_opt()
                        .map(|date| date.format("%Y-%m-%d").to_string())
                        .unwrap_or_default(),
                    String::new(),
                )
            });
        self.smart_entry.visible = false;
        self.countdown_editor.editing_id = id;
        self.countdown_editor.error = None;
        self.countdown_editor.visible = true;
        self.countdown_editor
            .scroll
            .set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
        self.countdown_editor
            .title_input
            .update(cx, |input, cx| input.set_value(title, window, cx));
        self.countdown_editor
            .date_input
            .update(cx, |input, cx| input.set_value(date, window, cx));
        self.countdown_editor
            .note_input
            .update(cx, |input, cx| input.set_value(note, window, cx));
        self.show_manager(window, cx);
        self.countdown_editor
            .title_input
            .read(cx)
            .focus_handle(cx)
            .focus(window);
        cx.notify();
    }

    pub(crate) fn close_countdown_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.countdown_editor.visible {
            self.countdown_editor.visible = false;
            self.countdown_editor.error = None;
            window.focus(&self.focus_handle);
            cx.notify();
        }
    }

    pub(crate) fn save_countdown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.countdown_editor.visible || self.compact || self.storage_failed {
            return;
        }
        let title = self
            .countdown_editor
            .title_input
            .read(cx)
            .value()
            .to_string();
        let date = self
            .countdown_editor
            .date_input
            .read(cx)
            .value()
            .to_string();
        let note = self
            .countdown_editor
            .note_input
            .read(cx)
            .value()
            .to_string();
        let title = title.trim();
        if title.is_empty() {
            self.countdown_editor.error = Some("请输入倒数日的标题。".to_owned());
            cx.notify();
            return;
        }
        if title.chars().count() > 80 {
            self.countdown_editor.error = Some("标题最多 80 字。".to_owned());
            cx.notify();
            return;
        }
        let target_date = match NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d") {
            Ok(date) if (1..=9999).contains(&date.year()) => date,
            _ => {
                self.countdown_editor.error =
                    Some("日期格式应为 YYYY-MM-DD，比如 2028-01-01。".to_owned());
                cx.notify();
                return;
            }
        };
        if note.trim().chars().count() > 240 {
            self.countdown_editor.error = Some("备注最多 240 字。".to_owned());
            cx.notify();
            return;
        }
        let now = Local::now().timestamp();
        let editing_id = self.countdown_editor.editing_id;
        let result = {
            let Some(store) = self.store.as_mut() else {
                self.countdown_editor.error = Some("本地数据尚未打开，请重试。".to_owned());
                cx.notify();
                return;
            };
            match editing_id {
                Some(id) => store.update_countdown(id, title, target_date, &note, now),
                None => store.create_countdown(title, target_date, &note, now),
            }
        };
        match result {
            Ok(_) => {
                self.countdown_editor.visible = false;
                self.countdown_editor.error = None;
                self.notify(
                    if editing_id.is_some() {
                        "已更新倒数日。"
                    } else {
                        "已添加倒数日。"
                    },
                    cx,
                );
                self.refresh(cx);
                window.focus(&self.focus_handle);
                if self.page == Page::Countdown {
                    cx.notify();
                }
            }
            Err(error) => {
                self.countdown_editor.error = Some(countdown_error(&error).to_owned());
                cx.notify();
            }
        }
    }

    pub(crate) fn delete_countdown(
        &mut self,
        id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self
            .countdown_items
            .iter()
            .find(|item| item.id == id)
            .cloned()
        else {
            return;
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            "删除这个倒数日？",
            Some(&format!(
                "「{}」将从倒数日中移除，其他数据不受影响。",
                item.title
            )),
            &[PromptButton::cancel("取消"), PromptButton::new("删除")],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let choice = answer.await;
            let _ = cx.update(|_window, cx| {
                let _ = this.update(cx, |this, cx| {
                    if choice.ok() != Some(1) {
                        return;
                    }
                    let result = {
                        let Some(store) = this.store.as_mut() else {
                            return;
                        };
                        store.delete_countdown(id)
                    };
                    match result {
                        Ok(()) => {
                            this.notify("已删除倒数日。", cx);
                            this.refresh(cx);
                            cx.notify();
                        }
                        Err(error) => {
                            let message = countdown_error(&error).to_owned();
                            this.notify(message, cx);
                        }
                    }
                });
            });
        })
        .detach();
    }

    pub(crate) fn dismiss_countdown_editor(&mut self) {
        if self.countdown_editor.visible {
            self.countdown_editor.visible = false;
            self.countdown_editor.error = None;
        }
    }
}

fn countdown_error(error: &Error) -> &'static str {
    match error {
        Error::Validation(message) if message.contains("title") => "请输入 1–80 字的标题。",
        Error::Validation(message) if message.contains("note") => "备注最多 240 字。",
        Error::Validation(message) if message.contains("target date") => "请输入有效的目标日期。",
        Error::NotFound => "这个倒数日已不存在。",
        Error::Validation(_) => "请检查标题、日期和备注。",
        _ => "保存倒数日失败，请稍后重试。",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        COUNTDOWN_AMBER, COUNTDOWN_RED, countdown_accent, countdown_is_soon, countdown_is_urgent,
        countdown_label, countdown_text_accent,
    };
    use crate::view::{CHART_BLUE, CHART_BLUE_TEXT, PAPER, contrast_ratio};

    #[test]
    fn urgency_labels_and_colors_escalate_without_flashing_every_card() {
        assert_eq!(countdown_label(-2), "已过 2 天");
        assert_eq!(countdown_label(0), "就是今天");
        assert_eq!(countdown_label(7), "只剩 7 天");
        assert_eq!(countdown_label(8), "还有 8 天");
        assert_eq!(countdown_label(31), "还有 31 天");
        assert_eq!(countdown_accent(-1), COUNTDOWN_RED);
        assert_eq!(countdown_accent(0), COUNTDOWN_RED);
        assert_eq!(countdown_accent(7), COUNTDOWN_RED);
        assert_eq!(countdown_accent(8), COUNTDOWN_AMBER);
        assert_eq!(countdown_accent(30), COUNTDOWN_AMBER);
        assert_eq!(countdown_accent(31), CHART_BLUE);
        assert!(countdown_is_urgent(7));
        assert!(!countdown_is_urgent(8));
        assert!(countdown_is_soon(8));
        assert!(countdown_is_soon(30));
        assert!(!countdown_is_soon(7));
        assert!(!countdown_is_soon(31));
    }

    #[test]
    fn far_away_status_copy_uses_a_text_safe_blue_on_light_cards() {
        assert_eq!(countdown_text_accent(7), COUNTDOWN_RED);
        assert_eq!(countdown_text_accent(30), COUNTDOWN_AMBER);
        assert_eq!(countdown_text_accent(31), CHART_BLUE_TEXT);
        assert!(
            contrast_ratio(CHART_BLUE_TEXT, 0xf7f8fb) >= 4.5,
            "13px far-away countdown copy needs 4.5:1 on the card's #f7f8fb stop"
        );
        assert!(contrast_ratio(CHART_BLUE_TEXT, PAPER) >= 4.5);
        assert!(
            contrast_ratio(CHART_BLUE, PAPER) >= 3.,
            "the large countdown figure may keep the lighter graphic blue"
        );
        assert!(contrast_ratio(COUNTDOWN_AMBER, 0xf7f8fb) >= 4.5);
    }
}
