//! UI regressions for unified Day / Week / Month / Year calendar views
//! and drag-to-select time recording.
use chrono::{Datelike, Days, Local};
use force_core::TagKind;
use gpui::{KeyBinding, Modifiers, MouseButton, TestAppContext, px};

use crate::{
    calendar_timeline::{CalendarScale, TimelineSelection, TimelineStep, monday_of, slot_bounds},
    headless_ui_tests::ManagerHarness,
    model::Page,
};

fn settle(manager: &mut ManagerHarness) {
    manager.cx.update(|window, _| window.refresh());
    manager.cx.run_until_parked();
}

fn selector(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

#[gpui::test]
fn calendar_switches_between_day_week_month_year_and_year_jumps_to_day(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Agenda);
    let today = Local::now().date_naive();
    let yesterday = today.checked_sub_days(Days::new(1)).unwrap();
    let tag_id = manager.view.read_with(&manager.cx, |view, _| {
        view.tags
            .iter()
            .find(|tag| tag.kind == TagKind::Focus)
            .unwrap()
            .id
    });
    manager.view.update(&mut manager.cx, |view, cx| {
        let (start, end) = slot_bounds(yesterday, 18, TimelineStep::HalfHour);
        let store = view.store.as_mut().unwrap();
        store
            .create_completed_record(
                "昨日专注",
                tag_id,
                &[force_core::RecordIntervalEdit { start, end }],
                Local::now().timestamp(),
            )
            .unwrap();
        view.refresh(cx);
    });
    settle(&mut manager);

    // Default starts on Month with unified scale picker visible.
    assert!(manager.cx.debug_bounds("calendar-scale-picker").is_some());
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.calendar.scale, CalendarScale::Month);
    });

    // Switch to Week -> 7-day grid visible.
    manager.click("calendar-scale-week");
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.calendar.scale, CalendarScale::Week);
        assert_eq!(view.calendar.week_start, monday_of(today));
    });
    assert!(manager.cx.debug_bounds("calendar-week-grid").is_some());

    // Switch to Year -> 12 months rendered with batched yearly totals.
    manager.click("calendar-scale-year");
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.calendar.scale, CalendarScale::Year);
        assert_eq!(view.calendar.year, today.year());
        if yesterday.year() == today.year() {
            assert_eq!(view.calendar.year_days.get(&yesterday), Some(&1800));
            assert!(view.calendar.year_total_seconds >= 1800);
        }
    });
    assert!(manager.cx.debug_bounds("calendar-year-grid").is_some());

    // Clicking a month title in Year opens Month view for that month.
    manager.click("year-month-open-1");
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.calendar.scale, CalendarScale::Month);
        assert_eq!(view.agenda.month.month(), 1);
    });

    // Back to Year, click Jan 2 -> jumps straight to Day view for Jan 2.
    manager.click("calendar-scale-year");
    let target_day = chrono::NaiveDate::from_ymd_opt(today.year(), 1, 2).unwrap();
    manager.click(selector(format!("year-day-{target_day}")));
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.calendar.scale, CalendarScale::Day);
        assert_eq!(view.agenda.date, target_day);
    });
    assert!(manager.cx.debug_bounds("agenda-day-grid").is_some());
}

#[gpui::test]
fn week_view_drag_select_records_activity_without_interrupting_running_timer(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 1120., 780., Page::Agenda);
    let handle = manager.handle;
    manager.cx.update(|_, cx| {
        cx.bind_keys([KeyBinding::new("escape", crate::ClosePanel, Some("Force"))]);
        cx.on_action(move |_: &crate::ClosePanel, cx| {
            crate::with_force(handle, cx, |this, window, cx| this.close_panel(window, cx));
        });
    });

    let today = Local::now().date_naive();
    let target_day = today.checked_sub_days(Days::new(7)).unwrap();
    let tag_id = manager.view.read_with(&manager.cx, |view, _| {
        view.tags
            .iter()
            .find(|tag| tag.kind == TagKind::Focus)
            .unwrap()
            .id
    });

    // Start a running timer first, then switch to last week so all 7 columns are in the past.
    let running_id = manager.view.update(&mut manager.cx, |view, cx| {
        let now = Local::now().timestamp();
        let store = view.store.as_mut().unwrap();
        let session = store.start("运行中任务", tag_id, now - 300).unwrap();
        view.refresh(cx);
        session.id
    });
    settle(&mut manager);

    manager.click("calendar-scale-week");
    manager.click("agenda-overview-previous");
    manager.view.update(&mut manager.cx, |view, _| {
        view.calendar
            .week_scroll
            .set_offset(gpui::point(px(0.), px(-400.)));
    });
    settle(&mut manager);

    // Drag vertically on `target_day` column from 09:00 (slot 18) to 11:00 (slot 21) => 09:00–11:00 (2h).
    // Even if the pointer drifts horizontally onto an adjacent day column mid-drag, selection stays locked to `target_day`.
    let neighbor_day = if target_day == monday_of(target_day) {
        target_day.succ_opt().unwrap()
    } else {
        target_day.pred_opt().unwrap()
    };
    let start_pos = manager
        .bounds(selector(format!("week-slot-{target_day}-18")))
        .center();
    let drifted_mid = manager
        .bounds(selector(format!("week-slot-{neighbor_day}-20")))
        .center();
    let end_pos = manager
        .bounds(selector(format!("week-slot-{target_day}-21")))
        .center();
    manager
        .cx
        .simulate_mouse_down(start_pos, MouseButton::Left, Modifiers::default());
    settle(&mut manager);
    manager
        .cx
        .simulate_mouse_move(drifted_mid, Some(MouseButton::Left), Modifiers::default());
    settle(&mut manager);
    manager
        .cx
        .simulate_mouse_move(end_pos, Some(MouseButton::Left), Modifiers::default());
    settle(&mut manager);
    manager
        .cx
        .simulate_mouse_up(end_pos, MouseButton::Left, Modifiers::default());
    settle(&mut manager);

    manager.view.read_with(&manager.cx, |view, _| {
        let sel = view.calendar.selection.expect("week selection");
        assert_eq!(sel.date, target_day);
        assert_eq!(sel.slot_range(), (18, 21));
        assert!(!sel.dragging);
    });
    assert!(
        manager
            .cx
            .debug_bounds("calendar-quick-record-bar")
            .is_some()
    );

    // Enter description and click activity chip -> immediately writes record and updates week totals.
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.calendar.description.update(cx, |input, cx| {
            input.set_value("周视图滑选开发".to_owned(), window, cx);
        });
    });
    settle(&mut manager);
    manager.click(selector(format!("timeline-activity-{tag_id}")));

    let (expected_start, _) = slot_bounds(target_day, 18, TimelineStep::HalfHour);
    let (_, expected_end) = slot_bounds(target_day, 21, TimelineStep::HalfHour);
    let saved_id = manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.calendar.has_selection());
        let saved = view
            .calendar
            .week_records
            .iter()
            .find(|r| r.title == "周视图滑选开发")
            .expect("saved record in week view");
        assert_eq!(saved.started_at, expected_start);
        assert_eq!(saved.finished_at, Some(expected_end));
        let col = target_day.weekday().num_days_from_monday() as usize;
        assert_eq!(
            view.calendar.week_day_totals[col],
            expected_end - expected_start
        );
        assert!(
            view.active
                .iter()
                .any(|s| s.id == running_id && s.is_running())
        );
        saved.id
    });

    // Clicking the saved block opens the compact week detail bar with edit/delete actions.
    manager.click(selector(format!("week-record-{target_day}-{saved_id}")));
    assert!(manager.cx.debug_bounds("week-selected-detail").is_some());
    assert!(manager.cx.debug_bounds("week-edit-record").is_some());

    // Press Escape clears the week detail selection without closing management.
    manager.view.update_in(&mut manager.cx, |view, window, _| {
        window.focus(&view.focus_handle);
    });
    settle(&mut manager);
    manager.cx.simulate_keystrokes("escape");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(view.calendar.selected_week_record.is_none());
        assert!(!view.compact);
    });
}

#[gpui::test]
fn day_view_drag_select_step_switch_and_fine_tune_to_record_editor(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Agenda);
    let yesterday = Local::now()
        .date_naive()
        .checked_sub_days(Days::new(1))
        .unwrap();
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.open_calendar_day(yesterday, window, cx);
        view.agenda
            .calendar_scroll
            .set_offset(gpui::point(px(0.), px(-480.)));
    });
    settle(&mut manager);

    // Drag backwards from 10:30 (slot 21) to 09:00 (slot 18) => 09:00–11:00.
    let start_pos = manager.bounds("day-slot-21").center();
    let end_pos = manager.bounds("day-slot-18").center();
    manager
        .cx
        .simulate_mouse_down(start_pos, MouseButton::Left, Modifiers::default());
    settle(&mut manager);
    manager
        .cx
        .simulate_mouse_move(end_pos, Some(MouseButton::Left), Modifiers::default());
    settle(&mut manager);
    manager
        .cx
        .simulate_mouse_up(end_pos, MouseButton::Left, Modifiers::default());
    settle(&mut manager);

    // Switch granularity to 15-min -> preserves exact 09:00–11:00 range (slots 36..=43).
    manager.click("timeline-step-15");
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.calendar.step, TimelineStep::QuarterHour);
        assert_eq!(
            view.calendar.selection.map(|s| s.slot_range()),
            Some((36, 43))
        );
    });

    // Fine-tune opens the full record editor prefilled with 09:00–11:00.
    manager.click("timeline-fine-tune");
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(view.record_editor.visible);
        assert!(!view.calendar.has_selection());
        assert_eq!(
            view.record_editor.intervals[0].start_time.read(cx).value(),
            "09:00"
        );
        assert_eq!(
            view.record_editor.intervals[0].end_time.read(cx).value(),
            "11:00"
        );
    });
}

#[gpui::test]
fn month_view_drag_across_days_records_past_range_and_plans_future_range(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Agenda);
    // Navigate to previous month so all days are safely in the past.
    manager.click("agenda-overview-previous");
    let month = manager
        .view
        .read_with(&manager.cx, |view, _| view.agenda.month);
    let day_start = chrono::NaiveDate::from_ymd_opt(month.year(), month.month(), 3).unwrap();
    let day_mid = chrono::NaiveDate::from_ymd_opt(month.year(), month.month(), 4).unwrap();
    let day_end = chrono::NaiveDate::from_ymd_opt(month.year(), month.month(), 5).unwrap();

    let start_pos = manager
        .bounds(selector(format!("agenda-month-day-{day_start}")))
        .center();
    let mid_pos = manager
        .bounds(selector(format!("agenda-month-day-{day_mid}")))
        .center();
    let end_pos = manager
        .bounds(selector(format!("agenda-month-day-{day_end}")))
        .center();

    manager
        .cx
        .simulate_mouse_down(start_pos, MouseButton::Left, Modifiers::default());
    settle(&mut manager);
    manager
        .cx
        .simulate_mouse_move(mid_pos, Some(MouseButton::Left), Modifiers::default());
    settle(&mut manager);
    manager
        .cx
        .simulate_mouse_move(end_pos, Some(MouseButton::Left), Modifiers::default());
    settle(&mut manager);
    manager
        .cx
        .simulate_mouse_up(end_pos, MouseButton::Left, Modifiers::default());
    settle(&mut manager);

    manager.view.read_with(&manager.cx, |view, _| {
        assert!(
            !view.agenda.popup_open,
            "drag across days must not open single-day popup"
        );
        let sel = view.calendar.month_selection.expect("month selection");
        assert_eq!(sel.date_range(), (day_start, day_end));
        assert!(!sel.dragging);
        assert_eq!(
            view.calendar.month_batch_kind,
            crate::calendar_timeline::MonthBatchKind::Record
        );
    });
    assert!(manager.cx.debug_bounds("month-range-record-bar").is_some());

    // Choose 2 hours per day, enter description, click an activity -> creates 3 real records.
    manager.click("month-batch-dur-120");
    let tag_id = manager.view.read_with(&manager.cx, |view, _| {
        view.tags
            .iter()
            .find(|tag| tag.kind == TagKind::Focus)
            .unwrap()
            .id
    });
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.calendar.description.update(cx, |input, cx| {
            input.set_value("连续三天冲刺".to_owned(), window, cx);
        });
    });
    settle(&mut manager);
    manager.click(selector(format!("month-range-activity-{tag_id}")));

    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.calendar.has_selection());
        let sessions = view.store.as_ref().unwrap().sessions().unwrap();
        assert_eq!(sessions.len(), 3);
        for session in &sessions {
            assert_eq!(session.title, "连续三天冲刺");
            assert_eq!(session.elapsed_at(view.now), 7200);
        }
    });

    // Single click on one date cell still opens the day summary popup normally.
    let single_day = chrono::NaiveDate::from_ymd_opt(month.year(), month.month(), 6).unwrap();
    manager.click(selector(format!("agenda-month-day-{single_day}")));
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(view.agenda.popup_open);
        assert_eq!(view.agenda.date, single_day);
    });

    // Close day popup, drag across day_start..day_end again, and batch-delete all 3 records at once.
    manager.click("agenda-popover-close");
    manager
        .cx
        .simulate_mouse_down(start_pos, MouseButton::Left, Modifiers::default());
    settle(&mut manager);
    manager
        .cx
        .simulate_mouse_move(end_pos, Some(MouseButton::Left), Modifiers::default());
    settle(&mut manager);
    manager
        .cx
        .simulate_mouse_up(end_pos, MouseButton::Left, Modifiers::default());
    settle(&mut manager);
    assert!(
        manager
            .cx
            .debug_bounds("month-range-delete-records")
            .is_some()
    );
    manager.click("month-range-delete-records");
    assert!(manager.cx.has_pending_prompt());
    manager.cx.simulate_prompt_answer("删除");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.calendar.has_selection());
        assert!(view.store.as_ref().unwrap().sessions().unwrap().is_empty());
        assert!(
            view.agenda
                .month_days
                .get(&day_start)
                .is_none_or(Vec::is_empty)
        );
    });
}

#[gpui::test]
fn records_list_batch_select_deletes_multiple_completed_records(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Records);
    let yesterday = Local::now()
        .date_naive()
        .checked_sub_days(Days::new(1))
        .unwrap();
    let tag_id = manager.view.read_with(&manager.cx, |view, _| {
        view.tags
            .iter()
            .find(|tag| tag.kind == TagKind::Focus)
            .unwrap()
            .id
    });
    manager.view.update(&mut manager.cx, |view, cx| {
        let now = Local::now().timestamp();
        let store = view.store.as_mut().unwrap();
        let (s1, e1) = slot_bounds(yesterday, 18, TimelineStep::HalfHour);
        let (s2, e2) = slot_bounds(yesterday, 20, TimelineStep::HalfHour);
        store
            .create_completed_record(
                "记录一",
                tag_id,
                &[force_core::RecordIntervalEdit { start: s1, end: e1 }],
                now,
            )
            .unwrap();
        store
            .create_completed_record(
                "记录二",
                tag_id,
                &[force_core::RecordIntervalEdit { start: s2, end: e2 }],
                now,
            )
            .unwrap();
        view.select_record_date(yesterday, cx);
    });
    settle(&mut manager);

    manager.click("record-batch-toggle");
    manager.click("record-batch-select-all");
    manager.click("record-batch-delete");
    assert!(manager.cx.has_pending_prompt());
    manager.cx.simulate_prompt_answer("删除");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(view.history.is_empty());
        assert!(!view.record_batch_mode);
    });
}

fn assert_inside(child: gpui::Bounds<gpui::Pixels>, parent: gpui::Bounds<gpui::Pixels>) {
    assert!(
        child.left() >= parent.left() - px(1.),
        "{child:?} outside {parent:?}"
    );
    assert!(
        child.right() <= parent.right() + px(1.),
        "{child:?} outside {parent:?}"
    );
    assert!(
        child.top() >= parent.top() - px(1.),
        "{child:?} outside {parent:?}"
    );
    assert!(
        child.bottom() <= parent.bottom() + px(1.),
        "{child:?} outside {parent:?}"
    );
}

#[gpui::test]
fn selection_tray_scrolls_overflow_without_blocking_calendar_controls(cx: &mut TestAppContext) {
    for (width, height) in [(1040., 780.), (780., 620.)] {
        let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Agenda);
        let yesterday = Local::now()
            .date_naive()
            .checked_sub_days(Days::new(1))
            .unwrap();
        manager.view.update_in(&mut manager.cx, |view, window, cx| {
            for index in 0..18 {
                view.store
                    .as_mut()
                    .unwrap()
                    .create_tag(&format!("很长的活动名称 {index} 用于换行"), TagKind::Focus)
                    .unwrap();
            }
            view.refresh(cx);
            view.open_calendar_day(yesterday, window, cx);
            view.calendar.selection = Some(TimelineSelection {
                date: yesterday,
                anchor_slot: 18,
                cursor_slot: 21,
                dragging: false,
            });
            view.calendar.error = Some("保存失败，已有记录均已保留，请重试。".to_owned());
            cx.notify();
        });
        settle(&mut manager);

        let viewport = gpui::Bounds::new(gpui::Point::default(), gpui::size(px(width), px(height)));
        let tray = manager.bounds("calendar-quick-record-bar");
        assert_inside(tray, viewport);
        for selector in [
            "timeline-clear-selection",
            "timeline-description",
            "timeline-fine-tune",
            "timeline-plan-from-selection",
        ] {
            let control = manager.bounds(selector);
            assert_inside(control, tray);
            assert_inside(control, viewport);
        }
        let max_scroll = manager.view.read_with(&manager.cx, |view, _| {
            view.calendar.selection_scroll.max_offset().height
        });
        if height <= 620. {
            assert!(
                max_scroll > px(0.),
                "wrapped activities and the error must produce a bounded scroll area at {width}×{height}"
            );
        }

        let close_before = manager.bounds("timeline-clear-selection");
        let actions_before = manager.bounds("timeline-plan-from-selection");
        manager.scroll("timeline-selection-fields", -120.);
        if max_scroll > px(0.) {
            assert!(
                manager.view.read_with(&manager.cx, |view, _| view
                    .calendar
                    .selection_scroll
                    .offset()
                    .y)
                    < px(0.)
            );
        }
        assert_eq!(manager.bounds("timeline-clear-selection"), close_before);
        assert_eq!(
            manager.bounds("timeline-plan-from-selection"),
            actions_before
        );

        // The tray is non-modal: the existing granularity control still works.
        manager.click("timeline-step-15");
        manager.view.read_with(&manager.cx, |view, _| {
            assert_eq!(view.calendar.step, TimelineStep::QuarterHour);
            assert_eq!(
                view.calendar.selection.map(|s| s.slot_range()),
                Some((36, 43))
            );
        });
    }
}

#[gpui::test]
fn selection_tray_plan_prefills_time_and_preserves_an_existing_draft(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    let yesterday = Local::now()
        .date_naive()
        .checked_sub_days(Days::new(1))
        .unwrap();
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.open_calendar_day(yesterday, window, cx);
        view.calendar.selection = Some(TimelineSelection {
            date: yesterday,
            anchor_slot: 18,
            cursor_slot: 21,
            dragging: false,
        });
        cx.notify();
    });
    settle(&mut manager);
    manager.click("timeline-plan-from-selection");
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(view.agenda.editor_visible);
        assert!(!view.calendar.has_selection());
        assert_eq!(
            view.agenda.date_input.read(cx).value(),
            yesterday.to_string()
        );
        assert_eq!(view.agenda.start_input.read(cx).value(), "09:00");
        assert_eq!(view.agenda.end_input.read(cx).value(), "11:00");
        assert!(view.store.as_ref().unwrap().sessions().unwrap().is_empty());
    });

    // A later selection must not silently replace a draft the user already edited.
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.agenda.title_input.update(cx, |input, cx| {
            input.set_value("已经修改的安排", window, cx)
        });
        view.suspend_agenda_popup(window, cx);
        view.open_calendar_day(yesterday, window, cx);
        view.calendar.selection = Some(TimelineSelection {
            date: yesterday,
            anchor_slot: 26,
            cursor_slot: 29,
            dragging: false,
        });
        cx.notify();
    });
    settle(&mut manager);
    manager.click("timeline-plan-from-selection");
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(view.agenda.editor_visible);
        assert!(!view.calendar.has_selection());
        assert_eq!(view.agenda.title_input.read(cx).value(), "已经修改的安排");
        assert_eq!(view.agenda.start_input.read(cx).value(), "09:00");
        assert_eq!(view.agenda.end_input.read(cx).value(), "11:00");
    });
}
