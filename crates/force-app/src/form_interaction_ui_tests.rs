//! Headless UI acceptance for DatePicker, TimePicker ergonomics, activity quick-select/search,
//! creation tab shortcuts, primary-action Enter alignment, and completion editor consistency.
use chrono::{Days, Local};
use force_core::{RecordIntervalEdit, TagClass, TagKind};
use gpui::{Focusable as _, KeyBinding, Modifiers, Pixels, Point, TestAppContext, point, px};

use crate::{
    headless_ui_tests::ManagerHarness,
    model::{Page, day_bounds},
};

fn settle(manager: &mut ManagerHarness) {
    manager.cx.update(|window, _| window.refresh());
    manager.cx.run_until_parked();
}

fn bind_creation_shortcuts(manager: &mut ManagerHarness) {
    let handle = manager.handle;
    manager.cx.update(|_, cx| {
        cx.bind_keys([
            KeyBinding::new("escape", crate::ClosePanel, Some("Force")),
            KeyBinding::new("secondary-enter", crate::SaveMoment, None),
            KeyBinding::new("secondary-1", crate::CreateTaskTab, Some("Force")),
            KeyBinding::new("secondary-2", crate::CreatePlanTab, Some("Force")),
            KeyBinding::new("secondary-3", crate::CreateRecordTab, Some("Force")),
            KeyBinding::new("secondary-4", crate::CreateMomentTab, Some("Force")),
        ]);
        cx.on_action(move |_: &crate::ClosePanel, cx| {
            crate::with_force(handle, cx, |view, window, cx| view.close_panel(window, cx));
        });
        cx.on_action(move |_: &crate::SaveMoment, cx| {
            crate::with_force(handle, cx, |view, window, cx| {
                if view.date_picker.read(cx).is_open() || view.time_picker.read(cx).is_open() {
                    return;
                }
                if view.task_editor.visible {
                    view.start_task_dialog(window, cx);
                } else if view.completion_editor.visible {
                    view.save_completion_editor(window, cx);
                } else if view.record_editor.visible {
                    view.save_record_editor(window, cx);
                } else if view.agenda.editor_visible {
                    view.save_plan(window, cx);
                } else if view.life_editor_active() {
                    view.save_life_item(window, cx);
                } else {
                    view.save_moment(window, cx);
                }
            });
        });
        cx.on_action(move |_: &crate::CreateTaskTab, cx| {
            crate::with_force(handle, cx, |view, window, cx| {
                view.switch_creation_shortcut(crate::creation::CreationKind::Task, window, cx);
            });
        });
        cx.on_action(move |_: &crate::CreatePlanTab, cx| {
            crate::with_force(handle, cx, |view, window, cx| {
                view.switch_creation_shortcut(crate::creation::CreationKind::Plan, window, cx);
            });
        });
        cx.on_action(move |_: &crate::CreateRecordTab, cx| {
            crate::with_force(handle, cx, |view, window, cx| {
                view.switch_creation_shortcut(crate::creation::CreationKind::Record, window, cx);
            });
        });
        cx.on_action(move |_: &crate::CreateMomentTab, cx| {
            crate::with_force(handle, cx, |view, window, cx| {
                view.switch_creation_shortcut(crate::creation::CreationKind::Moment, window, cx);
            });
        });
    });
}

#[gpui::test]
fn date_picker_supports_future_for_plans_and_blocks_future_for_records_while_protecting_drafts(
    cx: &mut TestAppContext,
) {
    let today = Local::now().date_naive();
    let yesterday = today.checked_sub_days(Days::new(1)).unwrap();
    let tomorrow = today.checked_add_days(Days::new(1)).unwrap();

    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    bind_creation_shortcuts(&mut manager);

    // Record date picker disallows future dates (no tomorrow shortcut, right arrow stays at today).
    manager.click("global-new-task");
    manager.click("creation-type-record");
    manager.click("record-editor-start-date-picker-0");
    assert!(manager.cx.debug_bounds("date-picker-tomorrow").is_none());
    manager.cx.simulate_keystrokes("right");
    settle(&mut manager);
    manager.click("date-picker-confirm");
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(!view.date_picker.read(cx).is_open());
        assert!(view.record_editor.visible);
        assert_eq!(
            view.record_editor.intervals[0].start_date.read(cx).value(),
            today.format("%Y-%m-%d").to_string()
        );
    });
    manager.click("record-editor-start-date-picker-0");
    manager.click("date-picker-yesterday");
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(
            view.record_editor.intervals[0].start_date.read(cx).value(),
            yesterday.format("%Y-%m-%d").to_string()
        );
    });

    // Plan date picker allows future dates (tomorrow) and keyboard arrow navigation.
    manager.click("creation-type-plan");
    manager.click("agenda-date-picker");
    assert!(manager.cx.debug_bounds("date-picker-tomorrow").is_some());
    manager.click("date-picker-tomorrow");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(!view.date_picker.read(cx).is_open());
        assert!(view.agenda.editor_visible);
        assert_eq!(
            view.agenda.date_input.read(cx).value(),
            tomorrow.format("%Y-%m-%d").to_string()
        );
        assert!(view.agenda.date_input.focus_handle(cx).is_focused(window));
    });

    // Outside click dismisses date picker without closing the parent plan dialog.
    manager.click("agenda-date-picker");
    manager.cx.simulate_keystrokes("left");
    settle(&mut manager);
    manager
        .cx
        .simulate_click(Point::new(px(4.), px(4.)), Modifiers::default());
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(!view.date_picker.read(cx).is_open());
        assert!(view.agenda.editor_visible);
        assert_eq!(
            view.agenda.date_input.read(cx).value(),
            tomorrow.format("%Y-%m-%d").to_string()
        );
    });
}

#[gpui::test]
fn time_picker_auto_advances_to_minutes_and_plan_duration_shortcuts_adjust_end(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Agenda);
    manager.click("global-new-task");
    manager.click("creation-type-plan");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.agenda
            .start_input
            .update(cx, |input, cx| input.set_value("09:00", window, cx));
        view.agenda
            .end_input
            .update(cx, |input, cx| input.set_value("10:00", window, cx));
    });
    settle(&mut manager);

    // Clicking an hour on the dial auto-advances to minutes without manual toggle.
    manager.click("agenda-start-picker");
    let center = manager.bounds("time-picker-dial").center();
    // 12 o'clock on 24h dial is 00, 6 o'clock (0, +82) is 12 hours.
    manager
        .cx
        .simulate_click(center + point(px(0.), px(82.)), Modifiers::default());
    settle(&mut manager);
    // Now in minute mode: clicking 3 o'clock (+82, 0) sets 15 minutes, then Shift+Right adds 5 -> 20.
    manager
        .cx
        .simulate_click(center + point(px(82.), px(0.)), Modifiers::default());
    settle(&mut manager);
    manager.cx.simulate_keystrokes("shift-right");
    settle(&mut manager);
    manager.click("time-picker-confirm");
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.agenda.start_input.read(cx).value(), "12:20");
    });

    // Duration shortcut +30m updates end time from start time.
    manager.click("agenda-duration-30");
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.agenda.end_input.read(cx).value(), "12:50");
    });
    manager.click("agenda-duration-120");
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.agenda.end_input.read(cx).value(), "14:20");
    });
}

#[gpui::test]
fn recent_activity_chips_focus_empty_description_and_secondary_enter_starts_task(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Agenda);
    bind_creation_shortcuts(&mut manager);

    // Create real history so recent activities are derived from actual usage.
    manager.view.update_in(&mut manager.cx, |view, _, cx| {
        view.store
            .as_mut()
            .unwrap()
            .create_task("最近任务", 2, view.now - 10)
            .unwrap();
        view.refresh(cx);
    });
    settle(&mut manager);

    manager.click("global-new-task");
    // Activity is never preselected, even when recent chips are shown.
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.task_editor.selected_tag, 0);
    });
    assert!(manager.cx.debug_bounds("task-recent-tag-2").is_some());
    manager.click("task-recent-tag-2");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert_eq!(view.task_editor.selected_tag, 2);
        assert!(
            view.task_editor
                .title_input
                .focus_handle(cx)
                .is_focused(window)
        );
    });

    // Creation tab shortcuts switch tabs cleanly and return to Task with draft intact.
    manager.cx.simulate_keystrokes("secondary-2");
    settle(&mut manager);
    manager
        .view
        .read_with(&manager.cx, |view, _| assert!(view.agenda.editor_visible));
    manager.cx.simulate_keystrokes("secondary-3");
    settle(&mut manager);
    manager
        .view
        .read_with(&manager.cx, |view, _| assert!(view.record_editor.visible));
    manager.cx.simulate_keystrokes("secondary-4");
    settle(&mut manager);
    manager
        .view
        .read_with(&manager.cx, |view, _| assert!(view.moments.visible));
    manager.cx.simulate_keystrokes("secondary-1");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(view.task_editor.visible);
        assert_eq!(view.task_editor.selected_tag, 2);
    });

    // Cmd/Ctrl+Enter starts the timer immediately (primary action).
    manager.cx.simulate_input("立即开始的任务");
    settle(&mut manager);
    manager.cx.simulate_keystrokes("secondary-enter");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.task_editor.visible);
        assert_eq!(view.active.len(), 1);
        assert_eq!(view.active[0].title, "立即开始的任务");
        assert!(view.active[0].is_running());
    });
}

#[gpui::test]
fn tag_picker_enables_search_filter_when_many_activities_exist(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Agenda);
    let target_id = manager.view.update_in(&mut manager.cx, |view, _, cx| {
        let store = view.store.as_mut().unwrap();
        let mut last = 0;
        for name in [
            "系统架构",
            "算法练习",
            "英语口语",
            "产品设计",
            "钢琴练习",
            "阅读历史",
            "写作整理",
            "体能训练",
        ] {
            last = store
                .create_tag_with_details(name, TagKind::Focus, TagClass::Positive, None)
                .unwrap()
                .id;
        }
        view.refresh(cx);
        last
    });
    settle(&mut manager);

    manager.click("global-new-task");
    manager.click("focus-tag-picker");
    assert!(
        manager
            .cx
            .debug_bounds("focus-tag-search-dropdown")
            .is_some()
    );
    manager.cx.simulate_input("体能");
    settle(&mut manager);
    let target_selector: &'static str =
        Box::leak(format!("focus-tag-option-{target_id}").into_boxed_str());
    assert!(manager.cx.debug_bounds(target_selector).is_some());
    manager.cx.simulate_keystrokes("enter");
    settle(&mut manager);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert_eq!(view.task_editor.selected_tag, target_id);
        assert!(!view.task_editor.tag_picker.read(cx).is_open());
        assert!(
            view.task_editor
                .title_input
                .focus_handle(cx)
                .is_focused(window)
        );
    });
}

#[gpui::test]
fn completion_editor_matches_cancel_before_save_and_uses_date_picker(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Agenda);
    let yesterday = Local::now()
        .date_naive()
        .checked_sub_days(Days::new(1))
        .unwrap();
    let task_id = manager.view.update_in(&mut manager.cx, |view, window, cx| {
        let start = day_bounds(yesterday).0 + 9 * 3600;
        let record = view
            .store
            .as_mut()
            .unwrap()
            .create_completed_record(
                "完成事项测试",
                1,
                &[RecordIntervalEdit {
                    start,
                    end: start + 1800,
                }],
                view.now,
            )
            .unwrap();
        view.refresh(cx);
        let id = record.task_id.unwrap();
        view.edit_completion(id, window, cx);
        id
    });
    settle(&mut manager);

    let cancel = manager.bounds("cancel-completion-editor");
    let save = manager.bounds("save-completion-editor");
    let delete = manager.bounds("delete-completion-editor");
    assert!(delete.right() < cancel.left());
    assert!(cancel.right() <= save.left() + Pixels::from(1.));

    manager.click("completion-date-picker");
    assert!(manager.cx.debug_bounds("date-picker-tomorrow").is_none());
    manager.click("date-picker-today");
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(
            view.completion_editor.date.read(cx).value(),
            Local::now().date_naive().format("%Y-%m-%d").to_string()
        );
        assert_eq!(
            view.completion_editor.original.as_ref().unwrap().id,
            task_id
        );
    });
}

#[gpui::test]
fn settings_tag_form_uses_the_standard_field_height(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1512., 865., Page::Settings);
    manager.click("new-tag");
    let input = manager.bounds("tag-input");
    // The name field follows the shared 40px field geometry.
    assert_eq!(input.size.height, px(40.));
    // The color row stays compact beside its 28px swatches.
    let colors = manager.bounds("tag-color-options");
    assert!(colors.size.height <= px(36.));
    let form = manager.bounds("settings-form");
    assert!(form.size.height <= px(240.));
}
