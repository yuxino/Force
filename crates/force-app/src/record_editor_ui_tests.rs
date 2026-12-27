//! Completed record editing never uses the user's real database.
use chrono::{Days, Local, TimeZone};
use force_core::{RecordIntervalEdit, Session};
use gpui::{Bounds, Focusable as _, Pixels, TestAppContext, point, px, size};

use crate::{
    headless_ui_tests::ManagerHarness,
    model::{Page, day_bounds},
};

fn settle(manager: &mut ManagerHarness) {
    manager.cx.update(|window, _| window.refresh());
    manager.cx.run_until_parked();
}

fn seed(manager: &mut ManagerHarness, segments: usize) -> Session {
    manager.view.update_in(&mut manager.cx, |view, _, cx| {
        let yesterday = Local::now()
            .date_naive()
            .checked_sub_days(Days::new(1))
            .unwrap();
        let start = day_bounds(yesterday).0 + 9 * 3600 + 17;
        let intervals: Vec<_> = (0..segments)
            .map(|index| RecordIntervalEdit {
                start: start + index as i64 * 3600,
                end: start + index as i64 * 3600 + 1200,
            })
            .collect();
        let record = view
            .store
            .as_mut()
            .unwrap()
            .create_completed_record("已有说明", 1, &intervals, view.now)
            .unwrap();
        view.record_date = yesterday;
        view.refresh(cx);
        record
    })
}

fn set_stamp(manager: &mut ManagerHarness, index: usize, end: bool, timestamp: i64) {
    let stamp = Local.timestamp_opt(timestamp, 0).single().unwrap();
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        let fields = &view.record_editor.intervals[index];
        let date = if end {
            &fields.end_date
        } else {
            &fields.start_date
        };
        let time = if end {
            &fields.end_time
        } else {
            &fields.start_time
        };
        date.update(cx, |input, cx| {
            input.set_value(stamp.format("%Y-%m-%d").to_string(), window, cx)
        });
        time.update(cx, |input, cx| {
            input.set_value(stamp.format("%H:%M:%S").to_string(), window, cx)
        });
    });
    settle(manager);
}

#[gpui::test]
fn record_editor_backfill_creates_completed_work_at_the_chosen_past_time(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Records);
    let yesterday = Local::now()
        .date_naive()
        .checked_sub_days(Days::new(1))
        .unwrap();
    let start = day_bounds(yesterday).0 + 12 * 3600 + 19;
    let end = start + 1800;
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.record_date = yesterday;
        view.begin_record_entry(window, cx);
        assert_eq!(view.record_editor.activity, 0);
        assert!(!view.save_record_editor(window, cx));
        view.record_editor.activity = 2;
    });
    set_stamp(&mut manager, 0, false, start);
    set_stamp(&mut manager, 0, true, end);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(view.save_record_editor(window, cx));
        assert!(view.active.is_empty());
        assert_eq!(view.history.len(), 1);
        assert_eq!(view.history[0].title, "学习");
        assert_eq!(view.history[0].started_at, start);
        assert_eq!(view.history[0].finished_at, Some(end));
        assert_eq!(view.tasks[0].completed_at, Some(end));
        assert_eq!(view.record_stats.focus_seconds, 1800);
        assert!(!view.record_editor.visible);
    });
}

#[gpui::test]
fn record_editor_metadata_preserves_seconds_pauses_and_archived_activity(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Records);
    let record = seed(&mut manager, 2);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.store
            .as_mut()
            .unwrap()
            .delete_tag(record.tag_id)
            .unwrap();
        view.refresh(cx);
        view.edit_record(record.clone(), window, cx);
        assert_eq!(view.record_editor.intervals.len(), 2);
        view.record_editor.description.update(cx, |input, cx| {
            input.set_value("只改说明，保留暂停", window, cx)
        });
        assert!(view.save_record_editor(window, cx));
        let saved = view
            .store
            .as_ref()
            .unwrap()
            .record_edit_snapshot(record.id)
            .unwrap()
            .session;
        assert_eq!(saved.intervals, record.intervals);
        assert_eq!(saved.started_at, record.started_at);
        assert_eq!(saved.finished_at, record.finished_at);
        assert_eq!(saved.tag_id, record.tag_id);
        assert_eq!(saved.tag_class, record.tag_class);
        assert_eq!(saved.paused_at(view.now), record.paused_at(view.now));
        assert_eq!(saved.title, "只改说明，保留暂停");
    });
}

#[gpui::test]
fn record_editor_rejects_future_overlap_and_stale_updates_without_losing_draft(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Records);
    let record = seed(&mut manager, 2);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.edit_record(record.clone(), window, cx)
    });
    set_stamp(&mut manager, 1, true, Local::now().timestamp() + 3600);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(!view.save_record_editor(window, cx));
        assert!(view.record_editor.error.as_ref().unwrap().contains("未来"));
        assert_eq!(
            view.store
                .as_ref()
                .unwrap()
                .record_edit_snapshot(record.id)
                .unwrap()
                .session,
            record
        );
    });
    set_stamp(&mut manager, 1, true, record.intervals[1].end.unwrap());
    set_stamp(&mut manager, 1, false, record.intervals[0].start + 1);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(!view.save_record_editor(window, cx));
        assert!(view.record_editor.error.as_ref().unwrap().contains("重叠"));
    });
    set_stamp(&mut manager, 1, false, record.intervals[1].start);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        let snapshot = view
            .store
            .as_ref()
            .unwrap()
            .record_edit_snapshot(record.id)
            .unwrap();
        let periods: Vec<_> = record
            .intervals
            .iter()
            .map(|interval| RecordIntervalEdit {
                start: interval.start,
                end: interval.end.unwrap(),
            })
            .collect();
        view.store
            .as_mut()
            .unwrap()
            .update_completed_record(&snapshot, "另一处修改", record.tag_id, &periods, view.now)
            .unwrap();
        view.record_editor
            .description
            .update(cx, |input, cx| input.set_value("保留我的草稿", window, cx));
        assert!(!view.save_record_editor(window, cx));
        assert!(view.record_editor.active && view.record_editor.visible);
        assert_eq!(
            view.record_editor.description.read(cx).value(),
            "保留我的草稿"
        );
        assert_eq!(
            view.store
                .as_ref()
                .unwrap()
                .record_edit_snapshot(record.id)
                .unwrap()
                .session
                .title,
            "另一处修改"
        );
        view.cancel_record_editor(window, cx);
        let running = view
            .store
            .as_mut()
            .unwrap()
            .start("Running", 1, view.now)
            .unwrap();
        view.edit_record(running, window, cx);
        assert!(!view.record_editor.visible);
    });
}

#[gpui::test]
fn record_editor_close_navigation_and_other_editors_suspend_without_saving(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Records);
    let record = seed(&mut manager, 1);
    let other = seed(&mut manager, 1);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.edit_record(record.clone(), window, cx);
        view.record_editor
            .description
            .update(cx, |input, cx| input.set_value("尚未保存", window, cx));
        view.close_panel(window, cx);
        assert!(!view.record_editor.visible && view.record_editor.active);
        view.edit_record(record.clone(), window, cx);
        assert_eq!(view.record_editor.description.read(cx).value(), "尚未保存");
        view.navigate(Page::Analysis, window, cx);
        assert!(!view.record_editor.visible && view.record_editor.active);
        view.edit_record(record.clone(), window, cx);
        view.hide_manager(window, cx);
        view.show_manager(window, cx);
        assert!(
            view.record_editor
                .description
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        );
        view.begin_moment(None, window, cx);
        assert!(!view.record_editor.visible && view.moments.visible);
        view.edit_record(record.clone(), window, cx);
        assert!(view.record_editor.visible && !view.moments.visible);
        view.edit_record(other.clone(), window, cx);
    });
    assert!(manager.cx.has_pending_prompt());
    manager.cx.simulate_prompt_answer("取消");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.record_editor.original.as_ref().unwrap().id, record.id);
        assert_eq!(view.record_editor.description.read(cx).value(), "尚未保存");
    });
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.edit_record(other.clone(), window, cx)
    });
    manager.cx.simulate_prompt_answer("保存");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.record_editor.original.as_ref().unwrap().id, other.id);
        assert_eq!(
            view.store
                .as_ref()
                .unwrap()
                .record_edit_snapshot(record.id)
                .unwrap()
                .session
                .title,
            "尚未保存"
        );
    });
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.record_editor
            .description
            .update(cx, |input, cx| input.set_value("丢弃此修改", window, cx));
        view.edit_record(record.clone(), window, cx);
    });
    manager.cx.simulate_prompt_answer("不保存");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(
            view.store
                .as_ref()
                .unwrap()
                .record_edit_snapshot(other.id)
                .unwrap()
                .session
                .title,
            other.title
        );
    });
}

#[gpui::test]
fn record_editor_new_entry_replaces_unchanged_edit_but_preserves_its_own_draft(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Records);
    let record = seed(&mut manager, 2);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.edit_record(record.clone(), window, cx);
        view.begin_record_entry(window, cx);
        assert!(view.record_editor.original.is_none());
        assert_eq!(view.record_editor.intervals.len(), 1);
        assert_eq!(view.record_editor.activity, 0);
        assert_eq!(view.record_editor.description.read(cx).value(), "");
        view.record_editor.activity = 2;
        view.record_editor.description.update(cx, |input, cx| {
            input.set_value("尚未保存的补记", window, cx)
        });
        view.suspend_record_editor(window, cx);
        view.begin_record_entry(window, cx);
        assert_eq!(view.record_editor.activity, 2);
        assert_eq!(
            view.record_editor.description.read(cx).value(),
            "尚未保存的补记"
        );
        assert_eq!(
            view.store
                .as_ref()
                .unwrap()
                .record_edit_snapshot(record.id)
                .unwrap()
                .session,
            record
        );
    });
    assert!(!manager.cx.has_pending_prompt());
}

#[gpui::test]
fn record_editor_new_entry_protects_dirty_record_before_starting_backfill(cx: &mut TestAppContext) {
    for choice in ["取消", "不保存", "保存"] {
        let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Records);
        let record = seed(&mut manager, 2);
        manager.view.update_in(&mut manager.cx, |view, window, cx| {
            view.edit_record(record.clone(), window, cx);
            view.record_editor.description.update(cx, |input, cx| {
                input.set_value("尚未保存的修正", window, cx)
            });
            view.suspend_record_editor(window, cx);
            view.begin_record_entry(window, cx);
        });
        assert!(manager.cx.has_pending_prompt());
        manager.cx.simulate_prompt_answer(choice);
        settle(&mut manager);
        manager.view.read_with(&manager.cx, |view, cx| {
            assert!(view.record_editor.active && view.record_editor.visible);
            let saved = view
                .store
                .as_ref()
                .unwrap()
                .record_edit_snapshot(record.id)
                .unwrap()
                .session;
            assert_eq!(saved.intervals, record.intervals);
            assert_eq!(
                saved.title,
                if choice == "保存" {
                    "尚未保存的修正"
                } else {
                    &record.title
                }
            );
            if choice == "取消" {
                assert_eq!(view.record_editor.original.as_ref().unwrap().id, record.id);
                assert_eq!(
                    view.record_editor.description.read(cx).value(),
                    "尚未保存的修正"
                );
            } else {
                assert!(view.record_editor.original.is_none());
                assert_eq!(view.record_editor.activity, 0);
                assert_eq!(view.record_editor.description.read(cx).value(), "");
            }
        });
    }
}

#[gpui::test]
fn record_editor_stale_new_entry_prompt_cannot_replace_a_suspended_draft(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Records);
    let record = seed(&mut manager, 1);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.edit_record(record.clone(), window, cx);
        view.record_editor
            .description
            .update(cx, |input, cx| input.set_value("保留修正", window, cx));
        view.begin_record_entry(window, cx);
        view.suspend_record_editor(window, cx);
    });
    assert!(manager.cx.has_pending_prompt());
    manager.cx.simulate_prompt_answer("不保存");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(view.record_editor.active && !view.record_editor.visible);
        assert_eq!(view.record_editor.original.as_ref().unwrap().id, record.id);
        assert_eq!(view.record_editor.description.read(cx).value(), "保留修正");
    });
}

fn inside(child: Bounds<Pixels>, outer: Bounds<Pixels>) {
    assert!(
        child.left() >= outer.left() - px(1.) && child.right() <= outer.right() + px(1.),
        "{child:?} outside {outer:?}"
    );
    assert!(
        child.top() >= outer.top() - px(1.) && child.bottom() <= outer.bottom() + px(1.),
        "{child:?} outside {outer:?}"
    );
}

#[gpui::test]
fn record_editor_multi_period_layout_and_error_actions_fit_both_window_sizes(
    cx: &mut TestAppContext,
) {
    for (width, height) in [(1040., 780.), (780., 620.)] {
        let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Records);
        let record = seed(&mut manager, 3);
        manager.view.update_in(&mut manager.cx, |view, window, cx| {
            view.edit_record(record.clone(), window, cx);
        });
        settle(&mut manager);
        set_stamp(&mut manager, 1, false, record.intervals[0].start + 1);
        manager.click("save-record-editor");
        manager.view.read_with(&manager.cx, |view, _| {
            assert!(view.record_editor.visible);
            assert!(view.record_editor.error.as_ref().unwrap().contains("重叠"));
            assert_eq!(
                view.store
                    .as_ref()
                    .unwrap()
                    .record_edit_snapshot(record.id)
                    .unwrap()
                    .session,
                record
            );
        });
        let viewport = Bounds::new(point(px(0.), px(0.)), size(px(width), px(height)));
        let editor = manager.bounds("record-editor");
        inside(editor, viewport);
        for selector in [
            "record-editor-activity",
            "record-editor-description",
            "save-record-editor",
            "cancel-record-editor",
            "close-record-editor",
            "record-editor-error",
        ] {
            inside(manager.bounds(selector), editor);
        }
        assert!(manager.bounds("record-editor-activity").size.height >= px(38.));
    }
}

#[gpui::test]
fn record_editor_shortcut_updates_completion_receipt_and_does_not_save_on_return(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Records);
    let record = seed(&mut manager, 1);
    let handle = manager.handle;
    manager.cx.update(|_, cx| {
        cx.bind_keys([gpui::KeyBinding::new(
            "secondary-enter",
            crate::SaveMoment,
            None,
        )]);
        cx.on_action(move |_: &crate::SaveMoment, cx| {
            crate::with_force(handle, cx, |view, window, cx| {
                view.save_record_editor(window, cx);
            });
        });
    });
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.completed = Some(record.clone());
        view.edit_record(record.clone(), window, cx);
    });
    settle(&mut manager);
    manager.cx.simulate_keystrokes("secondary-a");
    manager.cx.simulate_input("完成后的修正说明");
    manager.cx.simulate_keystrokes("enter");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(view.record_editor.visible);
        assert_eq!(
            view.record_editor.description.read(cx).value(),
            "完成后的修正说明"
        );
        assert_eq!(
            view.store
                .as_ref()
                .unwrap()
                .record_edit_snapshot(record.id)
                .unwrap()
                .session
                .title,
            record.title
        );
    });
    manager.cx.simulate_keystrokes("secondary-enter");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.record_editor.visible);
        assert_eq!(view.completed.as_ref().unwrap().title, "完成后的修正说明");
        assert_eq!(view.completed.as_ref().unwrap().intervals, record.intervals);
    });
    manager.cx.simulate_keystrokes("secondary-enter");
    settle(&mut manager);
    manager
        .view
        .read_with(&manager.cx, |view, _| assert_eq!(view.history.len(), 1));
}

#[gpui::test]
fn record_editor_existing_zero_second_round_can_keep_its_time_while_changing_description(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Records);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        let at = view.now - 100;
        let store = view.store.as_mut().unwrap();
        let running = store.start("Zero", 1, at).unwrap();
        let original = store.finish(running.id, at).unwrap();
        view.refresh(cx);
        view.edit_record(original.clone(), window, cx);
        view.record_editor
            .description
            .update(cx, |input, cx| input.set_value("补上说明", window, cx));
        assert!(view.save_record_editor(window, cx));
        let saved = view
            .store
            .as_ref()
            .unwrap()
            .record_edit_snapshot(original.id)
            .unwrap()
            .session;
        assert_eq!(saved.intervals, original.intervals);
        assert_eq!(saved.elapsed_at(view.now), 0);
        assert_eq!(saved.title, "补上说明");
    });
}

#[gpui::test]
fn deleting_a_record_clears_only_its_own_suspended_editor_and_saved_receipt(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Agenda);
    let record = seed(&mut manager, 2);
    let other = seed(&mut manager, 1);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.completed = Some(record.clone());
        view.edit_record(record.clone(), window, cx);
        view.record_editor.description.update(cx, |input, cx| {
            input.set_value("尚未保存的修改", window, cx)
        });
        view.suspend_record_editor(window, cx);
        view.delete_record(record.id, window, cx);
    });
    manager.cx.simulate_prompt_answer("取消");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(view.record_editor.active);
        assert_eq!(view.completed.as_ref().unwrap().id, record.id);
    });
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.delete_record(other.id, window, cx);
    });
    manager.cx.simulate_prompt_answer("删除");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(view.record_editor.active);
        assert_eq!(view.record_editor.original.as_ref().unwrap().id, record.id);
        assert_eq!(view.completed.as_ref().unwrap().id, record.id);
    });
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.delete_record(record.id, window, cx);
    });
    manager.cx.simulate_prompt_answer("删除");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.record_editor.active);
        assert!(!view.record_editor.visible);
        assert!(view.record_editor.original.is_none());
        assert!(view.completed.is_none());
        assert_eq!(view.page as u8, Page::Agenda as u8);
    });
}

#[gpui::test]
fn editing_focus_records_does_not_offer_new_rest_but_keeps_a_legacy_rest_activity(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Records);
    let record = seed(&mut manager, 1);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.edit_record(record, window, cx);
    });
    settle(&mut manager);
    manager.click("record-editor-activity");
    assert!(manager.cx.debug_bounds("focus-tag-option-4").is_none());
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.cancel_record_editor(window, cx);
        let store = view.store.as_mut().unwrap();
        let rest = store.start_break(4, view.now - 600, 300).unwrap();
        let rest = store.finish_exact_target(rest.id, view.now).unwrap();
        view.refresh(cx);
        view.edit_record(rest, window, cx);
    });
    settle(&mut manager);
    manager.click("record-editor-activity");
    assert!(manager.cx.debug_bounds("focus-tag-option-4").is_some());
}

#[gpui::test]
fn deleting_the_just_saved_round_restores_editable_task_setup(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Focus);
    let id = manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.new_task(window, cx);
        view.selected_tag = 2;
        view.start(window, cx);
        let id = view.selected_session.unwrap();
        view.finish(id, cx);
        assert!(view.completed.is_some());
        assert!(!view.preparing);
        view.navigate(Page::Agenda, window, cx);
        view.delete_record(id, window, cx);
        id
    });
    manager.cx.simulate_prompt_answer("删除");
    settle(&mut manager);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(
            view.store
                .as_ref()
                .unwrap()
                .record_edit_snapshot(id)
                .is_err()
        );
        assert!(view.preparing);
        assert!(view.page == Page::Agenda);
        view.navigate(Page::Focus, window, cx);
        view.task_input
            .update(cx, |input, cx| input.set_value("新的具体内容", window, cx));
        assert!(view.task_has_unsaved_changes(cx));
        assert!(view.save_task_changes(cx));
        view.start(window, cx);
        let running = view
            .active
            .iter()
            .find(|record| Some(record.id) == view.selected_session)
            .unwrap();
        assert_eq!(running.title, "新的具体内容");
    });
}

#[gpui::test]
fn moving_a_record_to_another_day_keeps_the_saved_record_visible_in_calendar(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Agenda);
    let record = seed(&mut manager, 1);
    let before = Local
        .timestamp_opt(record.started_at, 0)
        .single()
        .unwrap()
        .date_naive();
    let moved = before.checked_sub_days(Days::new(1)).unwrap();
    let end = day_bounds(moved).0 + 60;
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.open_agenda_day(before, window, cx);
        view.select_agenda_record(record.id, window, cx);
        view.edit_record(record.clone(), window, cx);
    });
    set_stamp(&mut manager, 0, false, end - 60);
    set_stamp(&mut manager, 0, true, end);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(view.save_record_editor(window, cx));
        assert!(view.page == Page::Agenda);
        assert_eq!(view.agenda.date, moved);
        assert_eq!(view.agenda.selected_record, Some(record.id));
        assert!(
            view.agenda
                .records
                .iter()
                .any(|entry| entry.id == record.id)
        );
        assert!(view.agenda.popup_open);
        assert!(!view.record_editor.active);
    });
}

#[gpui::test]
fn record_editor_creation_menu_opens_backfill_and_close_keeps_its_draft(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Records);
    manager.click("global-new-task");
    assert!(manager.cx.debug_bounds("creation-menu").is_some());
    manager.click("creation-menu-record");
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(view.record_editor.visible);
        assert!(view.record_editor.active);
        assert!(view.record_editor.original.is_none());
        assert!(!view.creation_menu_open);
        assert!(view.record_editor.description.read(cx).value().is_empty());
    });
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.record_editor.activity = 2;
        view.record_editor.description.update(cx, |input, cx| {
            input.set_value("菜单打开后保留的补记草稿", window, cx)
        });
    });
    manager.click("close-record-editor");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(!view.record_editor.visible);
        assert!(view.record_editor.active);
        assert_eq!(
            view.record_editor.description.read(cx).value(),
            "菜单打开后保留的补记草稿"
        );
    });
    manager.click("global-new-task");
    manager.click("creation-menu-record");
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(view.record_editor.visible);
        assert!(view.record_editor.original.is_none());
        assert_eq!(view.record_editor.activity, 2);
        assert_eq!(
            view.record_editor.description.read(cx).value(),
            "菜单打开后保留的补记草稿"
        );
    });
}

#[gpui::test]
fn saved_receipt_corrects_only_this_round_across_midnight(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new(cx, 780., 620.);
    let day = Local::now().date_naive().pred_opt().unwrap();
    let midnight = day_bounds(day).0;
    let start = midnight - 300 + 17;
    let previous = manager.view.update_in(&mut manager.cx, |view, window, cx| {
        let store = view.store.as_mut().unwrap();
        let task = store.create_task("Sample", 1, start - 600).unwrap();
        let first = store.start_task(task.id, start - 600, None).unwrap();
        let previous = store.finish(first.id, start - 540).unwrap();
        let second = store.start_task(task.id, start, None).unwrap();
        store.pause(second.id, start + 600).unwrap();
        view.record_date = day;
        view.refresh(cx);
        view.select_session(second.id, window, cx);
        previous
    });
    settle(&mut manager);
    manager.click("running-finish");
    let round = manager.view.read_with(&manager.cx, |view, _| {
        let record = view.completed.as_ref().unwrap();
        assert_eq!(record.elapsed_at(view.now), 600);
        record.clone()
    });
    let action = manager.bounds("edit-completed-record");
    inside(action, manager.bounds("focus-operation"));
    assert!(action.left() >= manager.bounds("focus-saved-duration").right());
    manager.click("edit-completed-record");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert_eq!(view.record_editor.original.as_ref(), Some(&round));
        assert!(
            view.record_editor.intervals[0]
                .end_time
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        );
    });
    set_stamp(&mut manager, 0, true, start + 420);
    manager.click("cancel-record-editor");
    manager.view.update_in(&mut manager.cx, |view, window, _| {
        assert!(view.focus_handle.is_focused(window));
        assert_eq!(view.completed.as_ref(), Some(&round));
        assert_eq!(
            view.store
                .as_ref()
                .unwrap()
                .record_edit_snapshot(round.id)
                .unwrap()
                .session,
            round
        );
    });

    manager.click("edit-completed-record");
    set_stamp(&mut manager, 0, true, start + 420);
    manager.click("save-record-editor");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(view.focus_handle.is_focused(window));
        let saved = view.completed.as_ref().unwrap();
        assert_eq!(saved.elapsed_at(view.now), 420);
        assert_eq!(saved.id, round.id);
        assert_eq!(view.history.as_slice(), std::slice::from_ref(saved));
        assert!(view.tasks[0].completed_at.is_none());
        let db = force_core::Store::open(view.data_dir.join("force.sqlite3")).unwrap();
        assert_eq!(db.record_edit_snapshot(round.id).unwrap().session, *saved);
        assert_eq!(
            db.record_edit_snapshot(previous.id).unwrap().session,
            previous
        );
        let csv = db.csv_export(view.now).unwrap();
        assert!(
            csv.lines()
                .any(|line| line.starts_with(&format!("\"{}\",", round.id))
                    && line.split(',').nth(7) == Some("\"420\""))
        );
        view.navigate(Page::Agenda, window, cx);
        for (date, seconds) in [(day.pred_opt().unwrap(), 60 + 283), (day, 137)] {
            view.select_agenda_date(date, window, cx);
            assert_eq!(view.agenda.stats.focus_seconds, seconds);
            assert!(view.agenda.records.iter().any(|r| r.id == round.id));
        }
    });
}

#[gpui::test]
fn receipt_correction_fits_long_clock_and_respects_multi_interval_and_rest(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new(cx, 780., 620.);
    let long =
        manager.view.update_in(&mut manager.cx, |view, _, cx| {
            let start = view.now - 125 * 3600;
            let record = view
            .store
            .as_mut()
            .unwrap()
            .create_completed_record(
                "Synthetic long description：一段较长的测试说明，用来检查最小窗口的完整计时回执",
                1,
                &[RecordIntervalEdit { start, end: start + 123 * 3600 + 47 }],
                view.now,
            )
            .unwrap();
            view.refresh(cx);
            view.completed = Some(record.clone());
            cx.notify();
            record
        });
    settle(&mut manager);
    let action = manager.bounds("edit-completed-record");
    let duration = manager.bounds("focus-saved-duration");
    assert_eq!(crate::view::clock(long.elapsed_at(i64::MAX)), "123:00:47");
    inside(action, manager.bounds("focus-operation"));
    assert!(action.left() >= duration.right());
    manager.click("edit-completed-record");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert_eq!(view.record_editor.original.as_ref(), Some(&long));
        assert!(
            view.record_editor.intervals[0]
                .end_time
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        );
    });
    manager.click("cancel-record-editor");

    let multi = seed(&mut manager, 2);
    manager.view.update_in(&mut manager.cx, |view, _, cx| {
        view.completed = Some(multi.clone());
        cx.notify();
    });
    settle(&mut manager);
    let multi_action = manager.bounds("edit-completed-record");
    manager.click("edit-completed-record");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert_eq!(view.record_editor.original.as_ref(), Some(&multi));
        assert_eq!(view.record_editor.intervals.len(), 2);
        assert!(
            view.record_editor
                .description
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        );
    });
    manager.click("cancel-record-editor");

    manager.view.update_in(&mut manager.cx, |view, _, cx| {
        let store = view.store.as_mut().unwrap();
        let rest = store.start_break(4, view.now - 600, 300).unwrap();
        view.completed = Some(store.finish_exact_target(rest.id, view.now).unwrap());
        view.refresh(cx);
        cx.notify();
    });
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(
            view.completed.as_ref().unwrap().tag_kind,
            force_core::TagKind::Rest
        );
        assert!(!view.record_editor.visible);
        assert_eq!(view.page, Page::Focus);
    });
    // GPUI 0.2.2 retains debug bounds across frames (but clears hitboxes).
    // Clicking the previous receipt action must not open a rest editor.
    manager
        .cx
        .simulate_click(multi_action.center(), gpui::Modifiers::default());
    settle(&mut manager);
    manager
        .view
        .read_with(&manager.cx, |view, _| assert!(!view.record_editor.visible));

    let mut rest_manager = ManagerHarness::new(cx, 780., 620.);
    rest_manager
        .view
        .update_in(&mut rest_manager.cx, |view, _, cx| {
            let store = view.store.as_mut().unwrap();
            let rest = store.start_break(4, view.now - 600, 300).unwrap();
            view.completed = Some(store.finish_exact_target(rest.id, view.now).unwrap());
            cx.notify();
        });
    settle(&mut rest_manager);
    assert!(rest_manager.cx.debug_bounds("focus-completed").is_some());
    assert!(
        rest_manager
            .cx
            .debug_bounds("edit-completed-record")
            .is_none()
    );
    assert!(rest_manager.cx.debug_bounds("continue-task").is_some());
}

#[gpui::test]
fn record_editor_clock_preserves_typed_seconds_during_receipt_correction(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new(cx, 780., 620.);
    let record = seed(&mut manager, 1);
    let stamp = |seconds| {
        Local
            .timestamp_opt(record.started_at + seconds, 0)
            .single()
            .unwrap()
            .format("%H:%M:%S")
            .to_string()
    };
    let seven = stamp(420);
    let six = stamp(360);
    manager.view.update_in(&mut manager.cx, |view, _, cx| {
        view.completed = Some(record.clone());
        cx.notify();
    });
    settle(&mut manager);
    manager.click("edit-completed-record");
    manager.cx.simulate_keystrokes("secondary-a");
    manager.cx.simulate_input(&seven);
    settle(&mut manager);
    let end_time = |manager: &ManagerHarness| {
        manager.view.read_with(&manager.cx, |view, cx| {
            view.record_editor.intervals[0]
                .end_time
                .read(cx)
                .value()
                .to_string()
        })
    };
    assert_eq!(end_time(&manager), seven);
    manager.click("record-editor-end-picker-0");
    manager.click("time-picker-confirm");
    assert_eq!(end_time(&manager), seven);
    manager.click("record-editor-end-picker-0");
    manager.click("time-picker-minute");
    manager.cx.simulate_keystrokes("left");
    manager.click("time-picker-confirm");
    assert_eq!(end_time(&manager), six);
    // A second picker opened on a minute-only field must not inherit seconds.
    manager.click("record-editor-start-picker-0");
    manager.click("time-picker-confirm");
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(
            view.record_editor.intervals[0]
                .start_time
                .read(cx)
                .value()
                .len(),
            5
        );
    });
    manager.click("save-record-editor");
    manager.view.read_with(&manager.cx, |view, _| {
        let saved = view.completed.as_ref().unwrap();
        assert_eq!(saved.id, record.id);
        assert_eq!(saved.elapsed_at(view.now), 360);
        assert_eq!(view.record_stats.focus_seconds, 360);
    });
}
