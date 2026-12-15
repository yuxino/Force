//! Unified Day / Week / Month / Year calendar state, batched week/year loading,
//! and drag-to-select time recording shared by the Day and Week timelines.

use std::{cell::Cell, collections::BTreeMap};

use chrono::{
    Datelike, Days, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, TimeZone, Timelike,
};
use force_core::{
    Moment, PlanDraft, PlanEntry, RecordIntervalEdit, Session, TagClass, TagKind, Task,
};
use gpui::{
    AppContext as _, Bounds, Context, Entity, Focusable as _, MouseMoveEvent, Pixels, Point,
    PromptButton, PromptLevel, ScrollHandle, Subscription, Window,
};
use gpui_component::input::{InputEvent, InputState};

use crate::{
    model::{ForceView, Page, day_bounds},
    view::short_time,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum CalendarScale {
    Day,
    Week,
    #[default]
    Month,
    Year,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum TimelineStep {
    #[default]
    HalfHour,
    QuarterHour,
}

impl TimelineStep {
    pub(crate) const fn minutes(self) -> u16 {
        match self {
            Self::HalfHour => 30,
            Self::QuarterHour => 15,
        }
    }

    pub(crate) const fn slots_per_hour(self) -> usize {
        match self {
            Self::HalfHour => 2,
            Self::QuarterHour => 4,
        }
    }

    pub(crate) const fn slot_count(self) -> usize {
        24 * self.slots_per_hour()
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::HalfHour => "30分",
            Self::QuarterHour => "15分",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TimelineSelection {
    pub(crate) date: NaiveDate,
    pub(crate) anchor_slot: usize,
    pub(crate) cursor_slot: usize,
    pub(crate) dragging: bool,
}

impl TimelineSelection {
    pub(crate) fn slot_range(self) -> (usize, usize) {
        (
            self.anchor_slot.min(self.cursor_slot),
            self.anchor_slot.max(self.cursor_slot),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum MonthBatchKind {
    #[default]
    Record,
    Plan,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MonthSelection {
    pub(crate) anchor: NaiveDate,
    pub(crate) cursor: NaiveDate,
    pub(crate) dragging: bool,
    pub(crate) dragged: bool,
    pub(crate) anchor_position: Point<Pixels>,
}

impl MonthSelection {
    pub(crate) fn date_range(self) -> (NaiveDate, NaiveDate) {
        if self.anchor <= self.cursor {
            (self.anchor, self.cursor)
        } else {
            (self.cursor, self.anchor)
        }
    }

    pub(crate) fn dates(self) -> Vec<NaiveDate> {
        let (mut day, end) = self.date_range();
        let mut out = Vec::new();
        while day <= end && out.len() < 42 {
            out.push(day);
            let Some(next) = day.succ_opt() else {
                break;
            };
            day = next;
        }
        out
    }

    pub(crate) fn has_multi_day(self) -> bool {
        self.dragged || self.anchor != self.cursor
    }
}

pub(crate) struct ActivitySummary {
    pub(crate) tag_id: i64,
    pub(crate) tag_name: String,
    pub(crate) tag_class: TagClass,
    pub(crate) tag_color: Option<String>,
    pub(crate) seconds: i64,
    pub(crate) count: usize,
}

pub(crate) struct CalendarViewState {
    pub(crate) scale: CalendarScale,
    pub(crate) step: TimelineStep,
    pub(crate) selection: Option<TimelineSelection>,
    pub(crate) month_selection: Option<MonthSelection>,
    pub(crate) month_batch_kind: MonthBatchKind,
    pub(crate) month_batch_minutes: u16,
    pub(crate) month_grid_bounds: Option<Bounds<Pixels>>,
    pub(crate) month_grid_meta: Option<(NaiveDate, u32)>,
    pub(crate) day_slots_bounds: Option<Bounds<Pixels>>,
    pub(crate) week_slots_bounds: Option<Bounds<Pixels>>,
    pub(crate) description: Entity<InputState>,
    pending_description_clear: bool,
    pub(crate) error: Option<String>,
    pub(crate) selection_scroll: ScrollHandle,
    pub(crate) week_scroll: ScrollHandle,
    pub(crate) week_scroll_target: Cell<Option<u16>>,
    pub(crate) week_start: NaiveDate,
    pub(crate) week_records: Vec<Session>,
    pub(crate) week_plans: Vec<PlanEntry>,
    pub(crate) week_moments: Vec<Moment>,
    pub(crate) week_completions: Vec<Task>,
    pub(crate) week_day_totals: [i64; 7],
    pub(crate) selected_week_record: Option<(NaiveDate, i64)>,
    pub(crate) selected_week_plan: Option<(NaiveDate, i64)>,
    pub(crate) year: i32,
    pub(crate) year_days: BTreeMap<NaiveDate, i64>,
    pub(crate) year_total_seconds: i64,
    pub(crate) year_active_days: usize,
    pub(crate) year_scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl CalendarViewState {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<ForceView>) -> Self {
        let description = cx.new(|cx| InputState::new(window, cx).placeholder("补充说明（可选）"));
        let description_subscription =
            cx.subscribe(&description, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.calendar.error = None;
                    cx.notify();
                }
            });
        let today = Local::now().date_naive();
        Self {
            scale: CalendarScale::Month,
            step: TimelineStep::HalfHour,
            selection: None,
            month_selection: None,
            month_batch_kind: MonthBatchKind::Record,
            month_batch_minutes: 60,
            month_grid_bounds: None,
            month_grid_meta: None,
            day_slots_bounds: None,
            week_slots_bounds: None,
            description,
            pending_description_clear: false,
            error: None,
            selection_scroll: ScrollHandle::default(),
            week_scroll: ScrollHandle::default(),
            week_scroll_target: Cell::new(None),
            week_start: monday_of(today),
            week_records: Vec::new(),
            week_plans: Vec::new(),
            week_moments: Vec::new(),
            week_completions: Vec::new(),
            week_day_totals: [0; 7],
            selected_week_record: None,
            selected_week_plan: None,
            year: today.year(),
            year_days: BTreeMap::new(),
            year_total_seconds: 0,
            year_active_days: 0,
            year_scroll: ScrollHandle::default(),
            _subscriptions: vec![description_subscription],
        }
    }

    pub(crate) fn has_selection(&self) -> bool {
        self.selection.is_some()
            || self
                .month_selection
                .is_some_and(MonthSelection::has_multi_day)
    }

    pub(crate) fn is_dragging(&self) -> bool {
        self.selection.is_some_and(|s| s.dragging)
            || self.month_selection.is_some_and(|s| s.dragging)
    }

    pub(crate) fn selected_timestamps(&self, now: i64) -> Option<(NaiveDate, i64, i64)> {
        let selection = self.selection?;
        let (first, last) = selection.slot_range();
        if last >= self.step.slot_count() {
            return None;
        }
        let (start, _) = slot_bounds(selection.date, first, self.step);
        let (_, raw_end) = slot_bounds(selection.date, last, self.step);
        let end = raw_end.min(now);
        (end > start).then_some((selection.date, start, end))
    }

    pub(crate) fn selection_truncated_to_now(&self, now: i64) -> bool {
        let Some(selection) = self.selection else {
            return false;
        };
        let (first, last) = selection.slot_range();
        if last >= self.step.slot_count() {
            return false;
        }
        let (start, _) = slot_bounds(selection.date, first, self.step);
        let (_, raw_end) = slot_bounds(selection.date, last, self.step);
        raw_end > now && now > start
    }

    pub(crate) fn clear_selection_state(&mut self) {
        self.selection = None;
        self.month_selection = None;
        self.pending_description_clear = true;
        self.error = None;
        self.selection_scroll
            .set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
    }

    pub(crate) fn clear_week_item_selection(&mut self) {
        self.selected_week_record = None;
        self.selected_week_plan = None;
    }
}

impl ForceView {
    pub(crate) fn set_calendar_scale(
        &mut self,
        scale: CalendarScale,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.suspend_agenda_popup(window, cx);
        self.calendar.scale = scale;
        self.agenda.month_overview = scale == CalendarScale::Month;
        self.agenda.popup_open = false;
        self.clear_timeline_selection(window, cx);
        self.calendar.clear_week_item_selection();
        if scale == CalendarScale::Year {
            self.calendar.year = self.agenda.date.year();
        } else if scale == CalendarScale::Week {
            self.calendar.week_start = monday_of(self.agenda.date);
            self.calendar
                .week_scroll_target
                .set(Some(default_scroll_minute(self.agenda.date)));
        } else if scale == CalendarScale::Day {
            self.agenda
                .calendar_scroll_target
                .set(Some(default_scroll_minute(self.agenda.date)));
        }
        self.page = Page::Agenda;
        self.refresh_agenda(cx);
        self.refresh_calendar_scale(cx);
        window.focus(&self.focus_handle);
        cx.notify();
    }

    pub(crate) fn effective_scale(&self) -> CalendarScale {
        if self.calendar.scale == CalendarScale::Month && !self.agenda.month_overview {
            CalendarScale::Day
        } else {
            self.calendar.scale
        }
    }

    pub(crate) fn step_calendar(
        &mut self,
        delta: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_timeline_selection(window, cx);
        self.calendar.clear_week_item_selection();
        match self.effective_scale() {
            CalendarScale::Day => {
                let target = if delta >= 0 {
                    self.agenda
                        .date
                        .checked_add_days(Days::new(delta.unsigned_abs() as u64))
                } else {
                    self.agenda
                        .date
                        .checked_sub_days(Days::new(delta.unsigned_abs() as u64))
                };
                if let Some(date) = target.filter(|date| (1..=9999).contains(&date.year())) {
                    self.select_agenda_date(date, window, cx);
                }
            }
            CalendarScale::Week => {
                let days = delta.unsigned_abs() as u64 * 7;
                let target = if delta >= 0 {
                    self.agenda.date.checked_add_days(Days::new(days))
                } else {
                    self.agenda.date.checked_sub_days(Days::new(days))
                };
                if let Some(date) = target.filter(|date| (1..=9999).contains(&date.year())) {
                    self.agenda.date = date;
                    self.agenda.month = date.with_day(1).unwrap_or(date);
                    self.calendar.week_start = monday_of(date);
                    self.refresh_agenda(cx);
                    self.refresh_calendar_scale(cx);
                }
            }
            CalendarScale::Month => {
                self.change_agenda_month(delta, window, cx);
            }
            CalendarScale::Year => {
                let target_year = self.calendar.year.saturating_add(delta);
                if (1..=9999).contains(&target_year) {
                    self.calendar.year = target_year;
                    if let Some(date) = NaiveDate::from_ymd_opt(
                        target_year,
                        self.agenda.date.month(),
                        self.agenda.date.day().min(28),
                    ) {
                        self.agenda.date = date;
                        self.agenda.month = date.with_day(1).unwrap_or(date);
                    }
                    self.refresh_calendar_scale(cx);
                }
            }
        }
    }

    pub(crate) fn jump_calendar_today(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_timeline_selection(window, cx);
        self.calendar.clear_week_item_selection();
        let today = Local::now().date_naive();
        self.calendar.year = today.year();
        self.calendar.week_start = monday_of(today);
        self.select_agenda_today(window, cx);
        if self.calendar.scale == CalendarScale::Week {
            self.calendar
                .week_scroll_target
                .set(Some(default_scroll_minute(today)));
        } else if self.calendar.scale == CalendarScale::Day {
            self.agenda
                .calendar_scroll_target
                .set(Some(default_scroll_minute(today)));
        }
        self.refresh_calendar_scale(cx);
    }

    pub(crate) fn open_calendar_day(
        &mut self,
        date: NaiveDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !(1..=9999).contains(&date.year()) {
            return;
        }
        self.suspend_agenda_popup(window, cx);
        self.calendar.scale = CalendarScale::Day;
        self.agenda.month_overview = false;
        self.agenda.popup_open = false;
        self.clear_timeline_selection(window, cx);
        self.calendar.clear_week_item_selection();
        self.select_agenda_date(date, window, cx);
        self.agenda
            .calendar_scroll_target
            .set(Some(default_scroll_minute(date)));
        self.page = Page::Agenda;
        window.focus(&self.focus_handle);
        cx.notify();
    }

    pub(crate) fn open_calendar_month(
        &mut self,
        year: i32,
        month: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else {
            return;
        };
        self.suspend_agenda_popup(window, cx);
        self.calendar.scale = CalendarScale::Month;
        self.agenda.month_overview = true;
        self.agenda.popup_open = false;
        self.agenda.month = first;
        if self.agenda.date.year() != year || self.agenda.date.month() != month {
            self.agenda.date = first;
        }
        self.clear_timeline_selection(window, cx);
        self.calendar.clear_week_item_selection();
        self.page = Page::Agenda;
        self.refresh_agenda(cx);
        window.focus(&self.agenda.calendar_focus);
        cx.notify();
    }

    pub(crate) fn refresh_calendar_scale(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.store.as_ref() else {
            return;
        };
        match self.calendar.scale {
            CalendarScale::Week => {
                let monday = monday_of(self.agenda.date);
                self.calendar.week_start = monday;
                let dates = week_dates(monday);
                let first_start = day_bounds(dates[0]).0;
                let last_end = day_bounds(dates[6]).1;
                let range_end = dates[6].succ_opt().unwrap_or(dates[6]);
                let ranges: Vec<_> = dates.iter().copied().map(day_bounds).collect();
                let result = (|| -> force_core::Result<_> {
                    let mut records =
                        store.sessions_overlapping(first_start, last_end, self.now)?;
                    merge_active_for_dates(&mut records, &self.active, &dates, self.now);
                    let plans = store.plans_between(dates[0], range_end)?;
                    let moments = store.moments_between(first_start, last_end)?;
                    let completions =
                        store.completed_tasks_between(first_start, last_end, self.now)?;
                    let totals = store.focus_totals_for_ranges(&ranges, self.now)?;
                    Ok((records, plans, moments, completions, totals))
                })();
                match result {
                    Ok((records, plans, moments, completions, totals)) => {
                        self.calendar.week_records = records;
                        self.calendar.week_plans = plans;
                        self.calendar.week_moments = moments;
                        self.calendar.week_completions = completions;
                        let mut day_totals = [0; 7];
                        for (slot, value) in day_totals.iter_mut().zip(totals) {
                            *slot = value;
                        }
                        self.calendar.week_day_totals = day_totals;
                        if let Some((_, id)) = self.calendar.selected_week_record
                            && !self.calendar.week_records.iter().any(|r| r.id == id)
                        {
                            self.calendar.selected_week_record = None;
                        }
                        if let Some((_, id)) = self.calendar.selected_week_plan
                            && !self.calendar.week_plans.iter().any(|p| p.id == id)
                        {
                            self.calendar.selected_week_plan = None;
                        }
                    }
                    Err(_) => {
                        self.storage_failed = true;
                        self.notify("读取周视图失败。已有记录已保留，请重试。", cx);
                    }
                }
            }
            CalendarScale::Year => {
                let year = self.calendar.year;
                let dates = year_dates(year);
                let ranges: Vec<_> = dates.iter().copied().map(day_bounds).collect();
                match store.focus_totals_for_ranges(&ranges, self.now) {
                    Ok(totals) => {
                        let mut map = BTreeMap::new();
                        let mut sum = 0_i64;
                        let mut active_days = 0_usize;
                        for (date, seconds) in dates.into_iter().zip(totals) {
                            if seconds > 0 {
                                sum = sum.saturating_add(seconds);
                                active_days += 1;
                            }
                            map.insert(date, seconds);
                        }
                        self.calendar.year_days = map;
                        self.calendar.year_total_seconds = sum;
                        self.calendar.year_active_days = active_days;
                    }
                    Err(_) => {
                        self.storage_failed = true;
                        self.notify("读取年视图失败。已有记录已保留，请重试。", cx);
                    }
                }
            }
            CalendarScale::Day | CalendarScale::Month => {}
        }
        cx.notify();
    }

    pub(crate) fn refresh_calendar_live(&mut self) {
        let today = Local::now().date_naive();
        match self.calendar.scale {
            CalendarScale::Week => {
                let dates = week_dates(self.calendar.week_start);
                if let Some(index) = dates.iter().position(|&day| day == today) {
                    merge_active_for_dates(
                        &mut self.calendar.week_records,
                        &self.active,
                        &[today],
                        self.now,
                    );
                    self.calendar.week_day_totals[index] = self.today.focus_seconds;
                }
            }
            CalendarScale::Year => {
                if self.calendar.year == today.year()
                    && let Some(entry) = self.calendar.year_days.get_mut(&today)
                {
                    let previous = *entry;
                    let current = self.today.focus_seconds;
                    if previous != current {
                        *entry = current;
                        self.calendar.year_total_seconds = self
                            .calendar
                            .year_total_seconds
                            .saturating_sub(previous)
                            .saturating_add(current);
                        if previous == 0 && current > 0 {
                            self.calendar.year_active_days += 1;
                        } else if previous > 0 && current == 0 {
                            self.calendar.year_active_days =
                                self.calendar.year_active_days.saturating_sub(1);
                        }
                    }
                }
            }
            CalendarScale::Day | CalendarScale::Month => {}
        }
    }

    pub(crate) fn set_timeline_step(&mut self, step: TimelineStep, cx: &mut Context<Self>) {
        if self.calendar.step == step {
            return;
        }
        let old_step = self.calendar.step;
        let mapped = self.calendar.selection.map(|sel| {
            let (first, last) = sel.slot_range();
            let start_min = first as u16 * old_step.minutes();
            let end_min = (last + 1) as u16 * old_step.minutes();
            let new_first = (start_min / step.minutes()) as usize;
            let new_last = (end_min.div_ceil(step.minutes()) as usize)
                .saturating_sub(1)
                .min(step.slot_count() - 1);
            (sel.date, new_first, new_last.max(new_first))
        });
        self.calendar.step = step;
        self.calendar.error = None;
        if let Some((date, first, last)) = mapped {
            if let Some(max_slot) = last_selectable_slot(date, step, self.now) {
                if first <= max_slot {
                    self.calendar.selection = Some(TimelineSelection {
                        date,
                        anchor_slot: first,
                        cursor_slot: last.min(max_slot),
                        dragging: false,
                    });
                } else {
                    self.calendar.clear_selection_state();
                }
            } else {
                self.calendar.clear_selection_state();
            }
        }
        cx.notify();
    }

    pub(crate) fn begin_timeline_drag(
        &mut self,
        date: NaiveDate,
        slot: usize,
        extend_from_anchor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.storage_failed {
            return;
        }
        if std::mem::take(&mut self.calendar.pending_description_clear)
            && !self.calendar.description.read(cx).value().is_empty()
        {
            self.calendar
                .description
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        let now = Local::now().timestamp().max(self.now);
        self.now = now;
        if slot_selectable_bounds(date, slot, self.calendar.step, now).is_none() {
            return;
        }
        self.clear_agenda_selection();
        self.calendar.clear_week_item_selection();
        let anchor_slot = if extend_from_anchor
            && let Some(existing) = self.calendar.selection
            && existing.date == date
        {
            existing.anchor_slot
        } else {
            slot
        };
        self.calendar.selection = Some(TimelineSelection {
            date,
            anchor_slot,
            cursor_slot: slot,
            dragging: true,
        });
        self.calendar.error = None;
        cx.notify();
    }

    pub(crate) fn extend_timeline_drag(&mut self, slot: usize, cx: &mut Context<Self>) {
        let Some(mut selection) = self.calendar.selection else {
            return;
        };
        if !selection.dragging {
            return;
        }
        let now = Local::now().timestamp().max(self.now);
        self.now = now;
        let Some(max_slot) = last_selectable_slot(selection.date, self.calendar.step, now) else {
            self.calendar.clear_selection_state();
            cx.notify();
            return;
        };
        let target = slot.min(max_slot);
        if selection.cursor_slot != target {
            selection.cursor_slot = target;
            self.calendar.selection = Some(selection);
            self.calendar.error = None;
            cx.notify();
        }
    }

    pub(crate) fn finish_timeline_drag(&mut self, cx: &mut Context<Self>) {
        if let Some(selection) = self.calendar.selection.as_mut()
            && selection.dragging
        {
            selection.dragging = false;
            cx.notify();
        }
    }

    pub(crate) fn clear_timeline_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let had_input_focus = self
            .calendar
            .description
            .focus_handle(cx)
            .is_focused(window);
        self.calendar.clear_selection_state();
        self.calendar.pending_description_clear = false;
        if !self.calendar.description.read(cx).value().is_empty() {
            self.calendar
                .description
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        if had_input_focus {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }

    pub(crate) fn select_week_record(
        &mut self,
        date: NaiveDate,
        id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_timeline_selection(window, cx);
        self.calendar.selected_week_plan = None;
        self.calendar.selected_week_record =
            if self.calendar.selected_week_record == Some((date, id)) {
                None
            } else {
                Some((date, id))
            };
        cx.notify();
    }

    pub(crate) fn select_week_plan(
        &mut self,
        date: NaiveDate,
        id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_timeline_selection(window, cx);
        self.calendar.selected_week_record = None;
        self.calendar.selected_week_plan = if self.calendar.selected_week_plan == Some((date, id)) {
            None
        } else {
            Some((date, id))
        };
        cx.notify();
    }

    pub(crate) fn save_timeline_for_activity(
        &mut self,
        tag_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.storage_failed {
            return false;
        }
        let Some(tag_name) = self
            .tags
            .iter()
            .find(|tag| tag.id == tag_id && tag.kind == TagKind::Focus)
            .map(|tag| tag.name.clone())
        else {
            self.calendar.error = Some("这个活动已变更，请重新选择。".to_owned());
            cx.notify();
            return false;
        };
        let now = Local::now().timestamp();
        self.now = now;
        let Some((date, start, end)) = self.calendar.selected_timestamps(now) else {
            self.calendar.error = Some("请选择有效的过去时间段。".to_owned());
            cx.notify();
            return false;
        };
        let description = self.calendar.description.read(cx).value().trim().to_owned();
        if description.chars().count() > 200 || description.contains('\0') {
            self.calendar.error = Some("说明最多 200 字，不能包含无效字符。".to_owned());
            cx.notify();
            return false;
        }
        let Some(store) = self.store.as_mut() else {
            self.calendar.error = Some("本地数据尚未打开，请重试。".to_owned());
            cx.notify();
            return false;
        };
        let interval = [RecordIntervalEdit { start, end }];
        match store.create_completed_record(&description, tag_id, &interval, now) {
            Ok(_) => {
                let range = format_time_range(start, end, date);
                let label = if description.is_empty() {
                    tag_name
                } else {
                    description
                };
                self.clear_timeline_selection(window, cx);
                self.refresh(cx);
                self.notify(
                    format!("已记录：{label}（{range}，{}）", short_time(end - start)),
                    cx,
                );
                true
            }
            Err(error) => {
                self.calendar.error = Some(match error {
                    force_core::Error::ArchivedTag => "这个活动已归档，请重新选择。".to_owned(),
                    force_core::Error::Validation(_) => {
                        "请选择有效的过去时间段，再重试。".to_owned()
                    }
                    _ => "保存失败，已有记录均已保留，请重试。".to_owned(),
                });
                cx.notify();
                false
            }
        }
    }

    pub(crate) fn open_record_editor_from_timeline(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let now = Local::now().timestamp();
        self.now = now;
        let Some((_, start, end)) = self.calendar.selected_timestamps(now) else {
            return;
        };
        let description = self.calendar.description.read(cx).value().trim().to_owned();
        self.begin_record_entry_with_range(start, end, description, window, cx);
    }

    pub(crate) fn begin_month_drag(
        &mut self,
        date: NaiveDate,
        position: Point<Pixels>,
        extend_from_anchor: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.storage_failed || self.agenda.popup_open {
            return;
        }
        if std::mem::take(&mut self.calendar.pending_description_clear)
            && !self.calendar.description.read(cx).value().is_empty()
        {
            self.calendar
                .description
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        let (anchor, dragged) =
            if extend_from_anchor && let Some(existing) = self.calendar.month_selection {
                (existing.anchor, existing.anchor != date)
            } else {
                (date, false)
            };
        self.calendar.month_selection = Some(MonthSelection {
            anchor,
            cursor: date,
            dragging: true,
            dragged,
            anchor_position: position,
        });
        self.calendar.error = None;
        cx.notify();
    }

    pub(crate) fn extend_month_drag(&mut self, date: NaiveDate, cx: &mut Context<Self>) {
        let Some(mut selection) = self.calendar.month_selection else {
            return;
        };
        if !selection.dragging {
            return;
        }
        if selection.cursor != date {
            selection.cursor = date;
            if date != selection.anchor {
                selection.dragged = true;
            }
            self.calendar.month_selection = Some(selection);
            self.calendar.error = None;
            cx.notify();
        }
    }

    pub(crate) fn finish_month_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut selection) = self.calendar.month_selection else {
            return;
        };
        if !selection.dragging {
            return;
        }
        selection.dragging = false;
        if !selection.has_multi_day() {
            // Single click on one date cell preserves normal day-detail inspection.
            self.calendar.month_selection = None;
            self.open_agenda_day_from_cell(selection.anchor, selection.anchor_position, window, cx);
            return;
        }
        let (_, end) = selection.date_range();
        let today = Local::now().date_naive();
        self.calendar.month_batch_kind = if end > today {
            MonthBatchKind::Plan
        } else {
            MonthBatchKind::Record
        };
        self.calendar.month_selection = Some(selection);
        cx.notify();
    }

    pub(crate) fn handle_calendar_pointer_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.calendar.is_dragging() {
            return;
        }
        if !event.dragging() {
            self.handle_calendar_pointer_up(window, cx);
            return;
        }
        if self.calendar.month_selection.is_some_and(|s| s.dragging) {
            if let (Some(bounds), Some((first, week_count))) = (
                self.calendar.month_grid_bounds,
                self.calendar.month_grid_meta,
            ) && let Some(date) = date_at_month_point(event.position, bounds, first, week_count)
            {
                self.extend_month_drag(date, cx);
            }
            return;
        }
        if self.calendar.selection.is_some_and(|s| s.dragging) {
            let bounds = match self.effective_scale() {
                CalendarScale::Day => self.calendar.day_slots_bounds,
                CalendarScale::Week => self.calendar.week_slots_bounds,
                _ => None,
            };
            if let Some(bounds) = bounds
                && let Some(slot) =
                    slot_at_timeline_point(event.position, bounds, self.calendar.step)
            {
                self.extend_timeline_drag(slot, cx);
            }
        }
    }

    pub(crate) fn handle_calendar_pointer_up(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.calendar.month_selection.is_some_and(|s| s.dragging) {
            self.finish_month_drag(window, cx);
        }
        if self.calendar.selection.is_some_and(|s| s.dragging) {
            self.finish_timeline_drag(cx);
        }
    }

    pub(crate) fn set_month_batch_kind(&mut self, kind: MonthBatchKind, cx: &mut Context<Self>) {
        if self.calendar.month_batch_kind == kind {
            return;
        }
        if kind == MonthBatchKind::Record
            && self
                .calendar
                .month_selection
                .is_some_and(|s| s.date_range().1 > Local::now().date_naive())
        {
            return;
        }
        self.calendar.month_batch_kind = kind;
        self.calendar.error = None;
        cx.notify();
    }

    pub(crate) fn set_month_batch_minutes(&mut self, minutes: u16, cx: &mut Context<Self>) {
        if self.calendar.month_batch_minutes != minutes {
            self.calendar.month_batch_minutes = minutes;
            self.calendar.error = None;
            cx.notify();
        }
    }

    pub(crate) fn save_month_range_for_activity(
        &mut self,
        tag_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.storage_failed {
            return false;
        }
        let Some(selection) = self.calendar.month_selection.filter(|s| s.has_multi_day()) else {
            return false;
        };
        let Some(tag_name) = self
            .tags
            .iter()
            .find(|tag| tag.id == tag_id && tag.kind == TagKind::Focus)
            .map(|tag| tag.name.clone())
        else {
            self.calendar.error = Some("这个活动已变更，请重新选择。".to_owned());
            cx.notify();
            return false;
        };
        let description = self.calendar.description.read(cx).value().trim().to_owned();
        if description.chars().count() > 200 || description.contains('\0') {
            self.calendar.error = Some("说明最多 200 字，不能包含无效字符。".to_owned());
            cx.notify();
            return false;
        }
        let dates = selection.dates();
        if dates.is_empty() {
            return false;
        }
        let now = Local::now().timestamp();
        self.now = now;
        let today = Local::now().date_naive();
        let minutes = self.calendar.month_batch_minutes.clamp(15, 12 * 60);
        let duration_secs = i64::from(minutes) * 60;
        let kind = if selection.date_range().1 > today {
            MonthBatchKind::Plan
        } else {
            self.calendar.month_batch_kind
        };
        let Some(store) = self.store.as_mut() else {
            self.calendar.error = Some("本地数据尚未打开，请重试。".to_owned());
            cx.notify();
            return false;
        };
        let title = if description.is_empty() {
            tag_name.clone()
        } else {
            description.clone()
        };
        let mut saved_count = 0usize;
        for &day in &dates {
            let result = match kind {
                MonthBatchKind::Record => {
                    let (day_start, day_end) = day_bounds(day);
                    let default_start = slot_timestamp(day, 9 * 60);
                    let default_end = (default_start + duration_secs).min(day_end);
                    let (start, end) = if day == today && default_end > now {
                        let clipped_end = now;
                        let clipped_start = (clipped_end - duration_secs).max(day_start);
                        (clipped_start, clipped_end)
                    } else {
                        (default_start, default_end)
                    };
                    if end <= start {
                        continue;
                    }
                    store
                        .create_completed_record(
                            &description,
                            tag_id,
                            &[RecordIntervalEdit { start, end }],
                            now,
                        )
                        .map(|_| ())
                }
                MonthBatchKind::Plan => store
                    .create_plan(
                        &PlanDraft {
                            task_id: None,
                            title: title.clone(),
                            tag_id,
                            day,
                            start_minute: 9 * 60,
                            end_minute: (9 * 60 + minutes).min(24 * 60),
                            note: String::new(),
                        },
                        now,
                    )
                    .map(|_| ()),
            };
            match result {
                Ok(()) => saved_count += 1,
                Err(_) => {
                    self.calendar.error = Some("部分日期保存失败，请检查后重试。".to_owned());
                    self.refresh(cx);
                    return false;
                }
            }
        }
        let (first, last) = selection.date_range();
        self.clear_timeline_selection(window, cx);
        self.refresh(cx);
        let verb = match kind {
            MonthBatchKind::Record => "已记录",
            MonthBatchKind::Plan => "已安排",
        };
        self.notify(
            format!(
                "{verb} {saved_count} 天：{title}（{} – {}，每日 {}）",
                first.format("%-m月%-d日"),
                last.format("%-m月%-d日"),
                short_time(duration_secs)
            ),
            cx,
        );
        true
    }

    pub(crate) fn completed_session_ids_in_range(&self, start: i64, end: i64) -> Vec<i64> {
        let Some(store) = self.store.as_ref() else {
            return Vec::new();
        };
        store
            .sessions_overlapping(start, end, self.now)
            .unwrap_or_default()
            .into_iter()
            .filter(|session| {
                session.finished_at.is_some()
                    && session.intervals.iter().all(|i| i.end.is_some())
                    && !self.active.iter().any(|a| a.id == session.id)
                    && session.elapsed_between(start, end, self.now) > 0
            })
            .map(|session| session.id)
            .collect()
    }

    pub(crate) fn plan_ids_in_dates(&self, first: NaiveDate, last: NaiveDate) -> Vec<i64> {
        let Some(store) = self.store.as_ref() else {
            return Vec::new();
        };
        let end_exclusive = last.succ_opt().unwrap_or(last);
        store
            .plans_between(first, end_exclusive)
            .unwrap_or_default()
            .into_iter()
            .filter(|plan| plan.day >= first && plan.day <= last)
            .map(|plan| plan.id)
            .collect()
    }

    pub(crate) fn delete_completed_records_batch(
        &mut self,
        ids: Vec<i64>,
        title: String,
        detail: String,
        clear_calendar_selection: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ids: Vec<i64> = ids
            .into_iter()
            .filter(|id| !self.active.iter().any(|s| s.id == *id))
            .collect();
        if ids.is_empty() {
            return;
        }
        let return_focus = window.focused(cx);
        let answer = window.prompt(
            PromptLevel::Warning,
            &title,
            Some(&detail),
            &[PromptButton::cancel("取消"), PromptButton::new("删除")],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let choice = answer.await;
            let _ = cx.update(|window, cx| {
                let _ = this.update(cx, |this, cx| {
                    if !this.compact {
                        window.activate_window();
                        if let Some(focus) = return_focus.as_ref() {
                            focus.focus(window);
                        }
                    }
                    if matches!(choice, Ok(1)) {
                        let mut removed = 0usize;
                        if this.write(
                            |store| {
                                removed = store.delete_completed_sessions(&ids, true)?;
                                Ok(())
                            },
                            cx,
                        ) {
                            if this
                                .record_editor
                                .original
                                .as_ref()
                                .is_some_and(|record| ids.contains(&record.id))
                            {
                                this.cancel_record_editor(window, cx);
                            }
                            if this
                                .completed
                                .as_ref()
                                .is_some_and(|record| ids.contains(&record.id))
                            {
                                this.completed = None;
                            }
                            if this.record_details.is_some_and(|id| ids.contains(&id)) {
                                this.record_details = None;
                            }
                            for id in &ids {
                                this.record_selected_ids.remove(id);
                            }
                            if this.record_selected_ids.is_empty() {
                                this.record_batch_mode = false;
                            }
                            if clear_calendar_selection {
                                this.clear_timeline_selection(window, cx);
                            }
                            this.notify(format!("已删除 {removed} 条计时记录。"), cx);
                        }
                    }
                });
            });
        })
        .detach();
    }

    pub(crate) fn delete_month_range_records(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(selection) = self
            .calendar
            .month_selection
            .filter(|s| !s.dragging && s.has_multi_day())
        else {
            return;
        };
        let (first, last) = selection.date_range();
        let ids = self.completed_session_ids_in_range(day_bounds(first).0, day_bounds(last).1);
        if ids.is_empty() {
            return;
        }
        let count = ids.len();
        self.delete_completed_records_batch(
            ids,
            format!("删除这 {} 天的 {count} 条计时记录？", selection.dates().len()),
            format!(
                "{} – {} 内已完成的计时记录将被永久删除，正在进行的计时和日历安排会保留。此操作无法撤销。",
                first.format("%-m月%-d日"),
                last.format("%-m月%-d日")
            ),
            true,
            window,
            cx,
        );
    }

    pub(crate) fn delete_month_range_plans(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(selection) = self
            .calendar
            .month_selection
            .filter(|s| !s.dragging && s.has_multi_day())
        else {
            return;
        };
        let (first, last) = selection.date_range();
        let ids = self.plan_ids_in_dates(first, last);
        if ids.is_empty() {
            return;
        }
        let count = ids.len();
        let return_focus = window.focused(cx);
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("删除这 {} 天的 {count} 条安排？", selection.dates().len()),
            Some(&format!(
                "{} – {} 内的安排将被删除，实际计时记录会保留。",
                first.format("%-m月%-d日"),
                last.format("%-m月%-d日")
            )),
            &[PromptButton::cancel("取消"), PromptButton::new("删除")],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let choice = answer.await;
            let _ = cx.update(|window, cx| {
                let _ = this.update(cx, |this, cx| {
                    if !this.compact {
                        window.activate_window();
                        if let Some(focus) = return_focus.as_ref() {
                            focus.focus(window);
                        }
                    }
                    if matches!(choice, Ok(1)) {
                        let mut removed = 0usize;
                        if this.write(
                            |store| {
                                removed = store.delete_plans(&ids)?;
                                Ok(())
                            },
                            cx,
                        ) {
                            this.clear_timeline_selection(window, cx);
                            this.notify(format!("已删除 {removed} 条安排。"), cx);
                        }
                    }
                });
            });
        })
        .detach();
    }

    pub(crate) fn delete_timeline_range_records(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((date, start, end)) = self.calendar.selected_timestamps(self.now) else {
            return;
        };
        let ids = self.completed_session_ids_in_range(start, end);
        if ids.is_empty() {
            return;
        }
        let count = ids.len();
        self.delete_completed_records_batch(
            ids,
            format!("删除所选时段的 {count} 条计时记录？"),
            format!(
                "{} {} 内已完成的计时记录将被永久删除，正在进行的计时会保留。此操作无法撤销。",
                date.format("%-m月%-d日"),
                format_time_range(start, end, date)
            ),
            true,
            window,
            cx,
        );
    }
}

pub(crate) fn date_at_month_point(
    position: Point<Pixels>,
    bounds: Bounds<Pixels>,
    first_day: NaiveDate,
    week_count: u32,
) -> Option<NaiveDate> {
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if width <= 0. || height <= 0. || week_count == 0 {
        return None;
    }
    let col =
        ((f32::from(position.x - bounds.origin.x) / (width / 7.)).floor()).clamp(0., 6.) as u64;
    let row = ((f32::from(position.y - bounds.origin.y) / (height / week_count as f32)).floor())
        .clamp(0., (week_count - 1) as f32) as u64;
    first_day
        .checked_add_days(Days::new(row * 7 + col))
        .filter(|day| (1..=9999).contains(&day.year()))
}

pub(crate) fn slot_at_timeline_point(
    position: Point<Pixels>,
    bounds: Bounds<Pixels>,
    step: TimelineStep,
) -> Option<usize> {
    let height = f32::from(bounds.size.height);
    if height <= 0. {
        return None;
    }
    let count = step.slot_count();
    let slot_height = height / count as f32;
    let slot = (f32::from(position.y - bounds.origin.y) / slot_height)
        .floor()
        .clamp(0., (count - 1) as f32) as usize;
    Some(slot)
}

pub(crate) fn monday_of(date: NaiveDate) -> NaiveDate {
    date.checked_sub_days(Days::new(u64::from(date.weekday().num_days_from_monday())))
        .unwrap_or(date)
}

pub(crate) fn week_dates(monday: NaiveDate) -> [NaiveDate; 7] {
    std::array::from_fn(|offset| {
        monday
            .checked_add_days(Days::new(offset as u64))
            .unwrap_or(monday)
    })
}

pub(crate) fn year_dates(year: i32) -> Vec<NaiveDate> {
    let Some(mut day) = NaiveDate::from_ymd_opt(year, 1, 1) else {
        return Vec::new();
    };
    let mut dates = Vec::with_capacity(366);
    while day.year() == year {
        dates.push(day);
        let Some(next) = day.succ_opt() else {
            break;
        };
        day = next;
    }
    dates
}

pub(crate) fn default_scroll_minute(date: NaiveDate) -> u16 {
    if date == Local::now().date_naive() {
        Local::now().hour().saturating_sub(2) as u16 * 60
    } else {
        8 * 60
    }
}

pub(crate) fn slot_timestamp(date: NaiveDate, minute: u16) -> i64 {
    if minute >= 1440 {
        return day_bounds(date).1;
    }
    let time = NaiveTime::from_hms_opt(u32::from(minute / 60), u32::from(minute % 60), 0)
        .unwrap_or(NaiveTime::MIN);
    let mut candidate = NaiveDateTime::new(date, time);
    loop {
        if let Some(local) = Local.from_local_datetime(&candidate).earliest() {
            return local.timestamp();
        }
        match candidate.checked_add_signed(TimeDelta::seconds(1)) {
            Some(next) => candidate = next,
            None => return candidate.and_utc().timestamp(),
        }
    }
}

pub(crate) fn slot_bounds(date: NaiveDate, slot: usize, step: TimelineStep) -> (i64, i64) {
    let start_minute = slot as u16 * step.minutes();
    let end_minute = (slot as u16 + 1) * step.minutes();
    (
        slot_timestamp(date, start_minute),
        slot_timestamp(date, end_minute),
    )
}

pub(crate) fn slot_selectable_bounds(
    date: NaiveDate,
    slot: usize,
    step: TimelineStep,
    now: i64,
) -> Option<(i64, i64)> {
    if slot >= step.slot_count() {
        return None;
    }
    let (start, end) = slot_bounds(date, slot, step);
    let clipped_end = end.min(now);
    (clipped_end > start).then_some((start, clipped_end))
}

pub(crate) fn last_selectable_slot(date: NaiveDate, step: TimelineStep, now: i64) -> Option<usize> {
    (0..step.slot_count())
        .rev()
        .find(|&slot| slot_selectable_bounds(date, slot, step, now).is_some())
}

pub(crate) fn format_time_point(timestamp: i64, date: NaiveDate, is_end: bool) -> String {
    if is_end && timestamp == day_bounds(date).1 {
        return "24:00".to_owned();
    }
    Local.timestamp_opt(timestamp, 0).single().map_or_else(
        || "--:--".to_owned(),
        |time| time.format("%H:%M").to_string(),
    )
}

pub(crate) fn format_time_range(start: i64, end: i64, date: NaiveDate) -> String {
    format!(
        "{} – {}",
        format_time_point(start, date, false),
        format_time_point(end, date, true)
    )
}

pub(crate) fn activity_summaries_for_day(
    sessions: &[Session],
    bounds: (i64, i64),
    now: i64,
) -> Vec<ActivitySummary> {
    let (day_start, day_end) = bounds;
    let mut map: BTreeMap<i64, ActivitySummary> = BTreeMap::new();
    for session in sessions {
        let seconds = session.elapsed_between(day_start, day_end, now);
        if seconds <= 0 {
            continue;
        }
        map.entry(session.tag_id)
            .and_modify(|summary| {
                summary.seconds = summary.seconds.saturating_add(seconds);
                summary.count += 1;
            })
            .or_insert_with(|| ActivitySummary {
                tag_id: session.tag_id,
                tag_name: session.tag_name.clone(),
                tag_class: session.tag_class,
                tag_color: session.tag_color.clone(),
                seconds,
                count: 1,
            });
    }
    let mut items: Vec<_> = map.into_values().collect();
    items.sort_by(|a, b| {
        b.seconds
            .cmp(&a.seconds)
            .then_with(|| a.tag_name.cmp(&b.tag_name))
    });
    items
}

fn merge_active_for_dates(
    records: &mut Vec<Session>,
    active: &[Session],
    dates: &[NaiveDate],
    now: i64,
) {
    for session in active {
        let relevant = dates.iter().any(|&day| {
            let (start, end) = day_bounds(day);
            session.elapsed_between(start, end, now) > 0
                || (session.started_at >= start && session.started_at < end)
        });
        if !relevant {
            continue;
        }
        if let Some(existing) = records.iter_mut().find(|item| item.id == session.id) {
            *existing = session.clone();
        } else {
            records.push(session.clone());
        }
    }
    records.sort_by(|a, b| {
        a.started_at
            .cmp(&b.started_at)
            .then_with(|| a.id.cmp(&b.id))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monday_and_week_dates_span_seven_days_from_monday() {
        let wednesday = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        let monday = monday_of(wednesday);
        assert_eq!(monday, NaiveDate::from_ymd_opt(2026, 12, 7).unwrap());
        let dates = week_dates(monday);
        assert_eq!(dates[0], monday);
        assert_eq!(dates[6], NaiveDate::from_ymd_opt(2026, 12, 13).unwrap());
    }

    #[test]
    fn year_dates_handle_common_and_leap_years() {
        assert_eq!(year_dates(2026).len(), 365);
        assert_eq!(year_dates(2024).len(), 366);
    }

    #[test]
    fn slot_bounds_cover_full_day_and_clip_future() {
        let date = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        let (day_start, day_end) = day_bounds(date);
        for step in [TimelineStep::HalfHour, TimelineStep::QuarterHour] {
            let (first_start, _) = slot_bounds(date, 0, step);
            let (_, last_end) = slot_bounds(date, step.slot_count() - 1, step);
            assert_eq!(first_start, day_start);
            assert_eq!(last_end, day_end);
        }
        let (slot_start, _) = slot_bounds(date, 18, TimelineStep::HalfHour);
        let mid_now = slot_start + 12 * 60;
        assert_eq!(
            slot_selectable_bounds(date, 18, TimelineStep::HalfHour, mid_now),
            Some((slot_start, mid_now))
        );
        assert_eq!(
            slot_selectable_bounds(date, 19, TimelineStep::HalfHour, mid_now),
            None
        );
        assert_eq!(
            last_selectable_slot(date, TimelineStep::HalfHour, mid_now),
            Some(18)
        );
        let (last_start, last_end) = slot_bounds(date, 47, TimelineStep::HalfHour);
        assert_eq!(
            format_time_range(last_start, last_end, date),
            "23:30 – 24:00"
        );
    }
}
