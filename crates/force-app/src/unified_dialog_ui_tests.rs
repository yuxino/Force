//! Header creation menu and standalone creation forms use disposable data.
//! Bounds and event dispatch do not establish native pixels or IME behavior.
use chrono::{Local, TimeZone};
use gpui::{
    Bounds, Focusable as _, KeyBinding, Modifiers, Pixels, Point, TestAppContext, px, size,
};

use crate::{headless_ui_tests::ManagerHarness, model::Page};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Editor {
    Task,
    Moment,
    Arrangement,
    Record,
}

impl Editor {
    fn menu_selector(self) -> &'static str {
        match self {
            Editor::Task => "creation-menu-task",
            Editor::Moment => "creation-menu-moment",
            Editor::Arrangement => "creation-menu-plan",
            Editor::Record => "creation-menu-record",
        }
    }
}

fn settle(manager: &mut ManagerHarness) {
    manager.cx.update(|window, _| window.refresh());
    manager.cx.run_until_parked();
}

fn bind_actions(manager: &mut ManagerHarness) {
    let handle = manager.handle;
    manager.cx.update(|_, cx| {
        cx.bind_keys([
            KeyBinding::new("escape", crate::ClosePanel, Some("Force")),
            KeyBinding::new("secondary-n", crate::NewTask, None),
            KeyBinding::new("secondary-f", crate::FindRecords, Some("Force")),
            KeyBinding::new("secondary-enter", crate::SaveMoment, None),
            KeyBinding::new("secondary-1", crate::CreateTaskTab, Some("Force")),
            KeyBinding::new("secondary-2", crate::CreatePlanTab, Some("Force")),
            KeyBinding::new("secondary-3", crate::CreateRecordTab, Some("Force")),
            KeyBinding::new("secondary-4", crate::CreateMomentTab, Some("Force")),
        ]);
        cx.on_action(move |_: &crate::ClosePanel, cx| {
            crate::with_force(handle, cx, |view, window, cx| view.close_panel(window, cx));
        });
        cx.on_action(move |_: &crate::FindRecords, cx| {
            crate::with_force(handle, cx, crate::model::ForceView::find_records);
        });
        cx.on_action(move |_: &crate::SaveMoment, cx| {
            crate::with_force(handle, cx, crate::model::ForceView::submit_visible_form);
        });
        cx.on_action(move |_: &crate::NewTask, cx| {
            crate::with_force(handle, cx, |view, window, cx| view.new_task(window, cx));
        });
        cx.on_action(move |_: &crate::CreateTaskTab, cx| {
            crate::with_force(handle, cx, |view, window, cx| view.new_task(window, cx));
        });
        cx.on_action(move |_: &crate::CreatePlanTab, cx| {
            crate::with_force(handle, cx, |view, window, cx| {
                view.begin_today_plan(window, cx)
            });
        });
        cx.on_action(move |_: &crate::CreateRecordTab, cx| {
            crate::with_force(handle, cx, |view, window, cx| {
                view.begin_record_entry(window, cx)
            });
        });
        cx.on_action(move |_: &crate::CreateMomentTab, cx| {
            crate::with_force(handle, cx, |view, window, cx| {
                view.begin_moment(None, window, cx)
            });
        });
    });
}

fn close_open_editor(manager: &mut ManagerHarness) {
    let (agenda, record, moment) = manager.view.read_with(&manager.cx, |view, _| {
        (
            view.agenda.editor_visible,
            view.record_editor.visible,
            view.moments.visible,
        )
    });
    if agenda {
        manager.click("agenda-popover-close");
    } else if record {
        manager.click("close-record-editor");
    } else if moment {
        manager.click("close-moment");
    }
}

fn open(manager: &mut ManagerHarness, editor: Editor) {
    close_open_editor(manager);
    manager.click("global-new-task");
    assert!(manager.cx.debug_bounds("creation-menu").is_some());
    manager.click(editor.menu_selector());
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.creation_menu_open);
        assert_eq!(view.moments.visible, editor == Editor::Moment);
        assert_eq!(view.agenda.editor_visible, editor == Editor::Arrangement);
        assert_eq!(view.record_editor.visible, editor == Editor::Record);
        if editor == Editor::Task {
            assert_eq!(view.page, Page::Focus);
            assert!(view.is_new_task_form());
        }
    });
}

fn assert_inside(child: Bounds<Pixels>, parent: Bounds<Pixels>) {
    let tolerance = px(1.);
    assert!(
        child.left() >= parent.left() - tolerance,
        "{child:?} outside {parent:?}"
    );
    assert!(
        child.right() <= parent.right() + tolerance,
        "{child:?} outside {parent:?}"
    );
    assert!(
        child.top() >= parent.top() - tolerance,
        "{child:?} outside {parent:?}"
    );
    assert!(
        child.bottom() <= parent.bottom() + tolerance,
        "{child:?} outside {parent:?}"
    );
}

fn assert_same_bounds(actual: Bounds<Pixels>, expected: Bounds<Pixels>) {
    for (actual, expected) in [
        (actual.left(), expected.left()),
        (actual.top(), expected.top()),
        (actual.size.width, expected.size.width),
        (actual.size.height, expected.size.height),
    ] {
        assert!(
            (actual - expected).abs() <= px(1.),
            "{actual:?} != {expected:?}"
        );
    }
}

fn fill_draft(manager: &mut ManagerHarness, editor: Editor) {
    manager
        .view
        .update_in(&mut manager.cx, |view, window, cx| match editor {
            Editor::Task => {
                view.selected_tag = 2;
                view.countdown = true;
                view.task_input.update(cx, |input, cx| {
                    input.set_value("Keep task draft", window, cx)
                });
                view.timer_input
                    .update(cx, |input, cx| input.set_value("0", window, cx));
            }
            Editor::Moment => {
                view.moments.content.update(cx, |input, cx| {
                    input.set_value("Keep note draft\nSecond line", window, cx)
                });
                view.moments
                    .date
                    .update(cx, |input, cx| input.set_value("2026-02-30", window, cx));
                view.moments
                    .time
                    .update(cx, |input, cx| input.set_value("09:15", window, cx));
            }
            Editor::Record => {
                view.record_editor.activity = 1;
                view.record_editor.description.update(cx, |input, cx| {
                    input.set_value("Keep record draft", window, cx)
                });
                view.record_editor.intervals[0]
                    .start_time
                    .update(cx, |input, cx| input.set_value("invalid", window, cx));
            }
            Editor::Arrangement => {
                view.agenda.title_input.update(cx, |input, cx| {
                    input.set_value("Keep arrangement draft", window, cx)
                });
                view.agenda.note_input.update(cx, |input, cx| {
                    input.set_value("Keep arrangement note", window, cx)
                });
            }
        });
    settle(manager);
}

fn assert_all_drafts(manager: &ManagerHarness) {
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.task_input.read(cx).value(), "Keep task draft");
        assert_eq!(view.selected_tag, 2);
        assert!(view.countdown);
        assert_eq!(view.timer_input.read(cx).value(), "0");
        assert_eq!(
            view.moments.content.read(cx).value(),
            "Keep note draft\nSecond line"
        );
        assert_eq!(view.moments.date.read(cx).value(), "2026-02-30");
        assert_eq!(view.moments.time.read(cx).value(), "09:15");
        assert_eq!(
            view.agenda.title_input.read(cx).value(),
            "Keep arrangement draft"
        );
        assert_eq!(
            view.agenda.note_input.read(cx).value(),
            "Keep arrangement note"
        );
        assert_eq!(
            view.record_editor.description.read(cx).value(),
            "Keep record draft"
        );
        assert_eq!(view.record_editor.activity, 1);
        assert_eq!(
            view.record_editor.intervals[0].start_time.read(cx).value(),
            "invalid"
        );
        assert!(view.tasks.is_empty() && view.active.is_empty() && view.history.is_empty());
        assert!(view.record_moments.is_empty() && view.agenda.plans.is_empty());
    });
}

#[gpui::test]
fn creation_menu_aligns_all_five_intents_with_the_trigger_and_closes_with_escape(
    cx: &mut TestAppContext,
) {
    for (page, width) in [
        (Page::Agenda, 780.),
        (Page::Records, 780.),
        (Page::Analysis, 780.),
        (Page::Focus, 780.),
        (Page::Usage, 1040.),
        (Page::Habits, 1040.),
        (Page::Countdown, 1440.),
    ] {
        let mut manager = ManagerHarness::new_on_page(cx, width, 620., page);
        bind_actions(&mut manager);
        let header = manager.bounds("manager-header");
        let sidebar = manager.bounds("manager-sidebar");
        assert_inside(manager.bounds("global-new-task"), header);
        for removed in [
            "global-new-moment",
            "agenda-overview-add",
            "record-add-entry",
        ] {
            assert!(
                manager.cx.debug_bounds(removed).is_none(),
                "obsolete entry: {removed}"
            );
        }
        manager.click("global-new-task");
        let menu = manager.bounds("creation-menu");
        let viewport = Bounds::new(Point::default(), size(px(width), px(620.)));
        assert_inside(menu, viewport);
        assert!((menu.size.width - px(252.)).abs() <= px(1.), "{menu:?}");
        assert!(
            (manager.bounds("global-new-task").right() - menu.right()).abs() <= px(1.),
            "{menu:?}"
        );
        assert!((menu.top() - px(54.)).abs() <= px(1.), "{menu:?}");
        assert!(menu.left() > sidebar.right(), "{menu:?} overlaps sidebar");
        let center = manager.bounds("manager-workspace");
        assert!(menu.center().x > center.left());
        for selector in [
            "creation-menu-task",
            "creation-menu-plan",
            "creation-menu-record",
            "creation-menu-moment",
            "creation-menu-ai",
        ] {
            let item = manager.bounds(selector);
            assert_inside(item, menu);
            assert!(item.size.height >= px(40.));
        }
        for tab in [
            "creation-type-task",
            "creation-type-plan",
            "creation-type-record",
            "creation-type-moment",
            "task-editor-overlay",
        ] {
            assert!(
                manager.cx.debug_bounds(tab).is_none(),
                "obsolete creation UI: {tab}"
            );
        }
        manager.view.read_with(&manager.cx, |view, _| {
            assert!(view.creation_menu_open);
            assert_eq!(view.page, page);
            assert!(view.tasks.is_empty() && view.active.is_empty());
        });
        manager.cx.simulate_keystrokes("escape");
        settle(&mut manager);
        manager.view.read_with(&manager.cx, |view, _| {
            assert!(!view.creation_menu_open);
            assert_eq!(view.page, page);
        });
    }
}

#[gpui::test]
fn settings_page_hides_new_button_but_shortcut_opens_inline_task(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Settings);
    bind_actions(&mut manager);
    assert_eq!(manager.page(), Page::Settings);
    manager.cx.simulate_keystrokes("secondary-n");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.page, Page::Focus);
        assert!(view.is_new_task_form());
        assert!(!view.creation_menu_open);
    });
    assert!(manager.cx.debug_bounds("focus-form").is_some());
}

#[gpui::test]
fn creation_menu_items_are_keyboard_focusable_and_activate_with_enter(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    manager.click("global-new-task");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(view.creation_menu_focus[0].is_focused(window));
        assert!(!view.creation_menu_focus[1].is_focused(window));
        let _ = cx;
    });
    for expected in [1_usize, 2, 3] {
        manager.cx.simulate_keystrokes("tab");
        settle(&mut manager);
        let focused = manager.view.update_in(&mut manager.cx, |view, window, _| {
            view.creation_menu_focus
                .iter()
                .position(|handle| handle.is_focused(window))
        });
        assert_eq!(
            focused,
            Some(expected),
            "Tab should focus menu item {expected}"
        );
    }
    manager.cx.simulate_keystrokes("shift-tab");
    settle(&mut manager);
    let back = manager.view.update_in(&mut manager.cx, |view, window, _| {
        (
            view.creation_menu_focus
                .iter()
                .position(|handle| handle.is_focused(window)),
            view.creation_menu_open,
        )
    });
    assert_eq!(back, (Some(2), true));
    manager.cx.simulate_keystrokes("tab");
    settle(&mut manager);
    manager.cx.simulate_keystrokes("enter");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.creation_menu_open);
        assert!(view.moments.visible);
    });
    let content_focused = manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.moments
            .content
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
    });
    assert!(content_focused);
}

#[gpui::test]
fn closing_intents_keeps_each_own_draft_without_cross_type_seeding(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    for (editor, close) in [
        (Editor::Arrangement, "agenda-popover-close"),
        (Editor::Moment, "close-moment"),
        (Editor::Record, "close-record-editor"),
    ] {
        open(&mut manager, editor);
        fill_draft(&mut manager, editor);
        manager.click(close);
    }
    open(&mut manager, Editor::Task);
    fill_draft(&mut manager, Editor::Task);
    settle(&mut manager);
    assert_all_drafts(&manager);
    for editor in [
        Editor::Arrangement,
        Editor::Moment,
        Editor::Record,
        Editor::Task,
    ] {
        open(&mut manager, editor);
        assert_all_drafts(&manager);
    }
    assert!(!manager.cx.has_pending_prompt());
}

#[gpui::test]
fn creation_menu_closes_on_outside_click_navigation_and_editor_entry(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    manager.click("global-new-task");
    assert!(manager.cx.debug_bounds("creation-menu").is_some());
    manager
        .cx
        .simulate_click(Point::new(px(300.), px(400.)), Modifiers::default());
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.creation_menu_open);
    });

    manager.click("global-new-task");
    assert!(manager.cx.debug_bounds("creation-menu").is_some());
    manager.click("global-new-task");
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.creation_menu_open);
    });

    manager.click("global-new-task");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.navigate(Page::Records, window, cx);
    });
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.creation_menu_open);
        assert_eq!(view.page, Page::Records);
    });

    manager.click("global-new-task");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.begin_moment(None, window, cx);
    });
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.creation_menu_open);
        assert!(view.moments.visible);
    });

    close_open_editor(&mut manager);
    manager.click("global-new-task");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.hide_manager(window, cx);
    });
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.creation_menu_open);
        assert!(view.compact);
    });
}

#[gpui::test]
fn creation_menu_opens_intent_forms_without_cross_type_drafts(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Agenda);
    open(&mut manager, Editor::Task);
    assert!(manager.cx.debug_bounds("focus-form").is_some());
    assert!(manager.cx.debug_bounds("task-editor-overlay").is_none());
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.selected_tag = 2;
        view.task_input.update(cx, |input, cx| {
            input.set_value("Discrete mathematics", window, cx)
        });
        view.countdown = true;
        view.timer_input
            .update(cx, |input, cx| input.set_value("17", window, cx));
    });
    settle(&mut manager);

    open(&mut manager, Editor::Arrangement);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(view.agenda.title_input.read(cx).value().is_empty());
        assert!(view.agenda.note_input.read(cx).value().is_empty());
        view.agenda.title_input.update(cx, |input, cx| {
            input.set_value("Plan retained independently", window, cx)
        });
        view.agenda
            .note_input
            .update(cx, |input, cx| input.set_value("Plan note", window, cx));
    });
    settle(&mut manager);

    open(&mut manager, Editor::Record);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(view.record_editor.original.is_none());
        assert_eq!(view.record_editor.activity, 0);
        assert!(view.record_editor.description.read(cx).value().is_empty());
        view.record_editor.activity = 2;
        view.record_editor.description.update(cx, |input, cx| {
            input.set_value("Record retained independently", window, cx)
        });
    });
    settle(&mut manager);

    open(&mut manager, Editor::Moment);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(view.moments.content.read(cx).value().is_empty());
        view.moments
            .content
            .update(cx, |input, cx| input.set_value("Note retained", window, cx));
    });
    settle(&mut manager);

    open(&mut manager, Editor::Task);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(view.is_new_task_form());
        assert_eq!(view.selected_tag, 2);
        assert_eq!(view.task_input.read(cx).value(), "Discrete mathematics");
        assert!(view.countdown);
        assert_eq!(view.timer_input.read(cx).value(), "17");
    });

    open(&mut manager, Editor::Arrangement);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(
            view.agenda.title_input.read(cx).value(),
            "Plan retained independently"
        );
        assert_eq!(view.agenda.note_input.read(cx).value(), "Plan note");
    });

    open(&mut manager, Editor::Record);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.record_editor.activity, 2);
        assert_eq!(
            view.record_editor.description.read(cx).value(),
            "Record retained independently"
        );
        assert!(view.tasks.is_empty() && view.active.is_empty() && view.history.is_empty());
        assert!(view.agenda.plans.is_empty() && view.record_moments.is_empty());
    });

    open(&mut manager, Editor::Moment);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.moments.content.read(cx).value(), "Note retained");
    });
}

#[gpui::test]
fn creation_dialogs_share_chrome_without_forcing_equal_heights(cx: &mut TestAppContext) {
    for (width, height) in [(1040., 780.), (780., 620.)] {
        let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Agenda);
        let viewport = Bounds::new(Point::default(), size(px(width), px(height)));
        let month = manager.bounds("agenda-overview-grid");
        let mut reference = None;
        for (editor, panel, fields, footer, cancel, save) in [
            (
                Editor::Arrangement,
                "agenda-popover",
                "agenda-editor-fields",
                "agenda-editor-actions",
                "agenda-cancel",
                "agenda-save",
            ),
            (
                Editor::Moment,
                "moment-editor",
                "moment-editor-fields",
                "moment-editor-actions",
                "cancel-moment",
                "save-moment",
            ),
            (
                Editor::Record,
                "record-editor",
                "record-editor-scroll",
                "record-editor-actions",
                "cancel-record-editor",
                "save-record-editor",
            ),
        ] {
            open(&mut manager, editor);
            let panel = manager.bounds(panel);
            let heading = manager.bounds("editor-dialog-heading");
            let footer = manager.bounds(footer);
            let cancel = manager.bounds(cancel);
            let save = manager.bounds(save);
            for bounds in [panel, heading, manager.bounds(fields), footer, cancel, save] {
                assert_inside(bounds, viewport);
                if bounds != panel {
                    assert_inside(bounds, panel);
                }
            }
            assert!(panel.size.width >= px(500.));
            assert!((panel.center().x - viewport.center().x).abs() <= px(1.));
            assert!((panel.center().y - viewport.center().y).abs() <= px(1.));
            assert!(panel.top() > px(24.));
            assert!(panel.bottom() < viewport.bottom() - px(24.));
            assert!(cancel.right() <= save.left() + px(1.));
            assert!((cancel.top() - save.top()).abs() <= px(1.));
            assert!((save.right() - footer.right()).abs() <= px(1.));
            for tab in [
                "creation-type-task",
                "creation-type-plan",
                "creation-type-record",
                "creation-type-moment",
            ] {
                assert!(manager.cx.debug_bounds(tab).is_none());
            }
            let chrome = [
                panel.left(),
                panel.size.width,
                heading.left() - panel.left(),
                heading.top() - panel.top(),
                heading.size.width,
                heading.size.height,
                footer.size.width,
                footer.size.height,
                panel.bottom() - footer.bottom(),
            ];
            if let Some(expected) = reference {
                for (actual, expected) in chrome.into_iter().zip(expected) {
                    assert!((actual - expected).abs() <= px(1.));
                }
            } else {
                reference = Some(chrome);
            }
            manager.click(match editor {
                Editor::Arrangement => "agenda-cancel",
                Editor::Moment => "cancel-moment",
                Editor::Task => unreachable!(),
                Editor::Record => "cancel-record-editor",
            });
            assert_same_bounds(manager.bounds("agenda-overview-grid"), month);
        }
    }
}

#[gpui::test]
fn inline_new_task_saves_without_starting_and_keeps_the_current_round_running(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    let running = manager.view.update_in(&mut manager.cx, |view, _, cx| {
        let session = view
            .store
            .as_mut()
            .unwrap()
            .create_and_start_task("Current round", 1, view.now - 60, Some(1500))
            .unwrap();
        view.refresh(cx);
        session
    });
    settle(&mut manager);
    open(&mut manager, Editor::Task);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.selected_tag = 2;
        view.countdown = true;
        view.task_input.update(cx, |input, cx| {
            input.set_value("Save for later", window, cx)
        });
        view.timer_input
            .update(cx, |input, cx| input.set_value("0", window, cx));
    });
    settle(&mut manager);
    manager.click("save-new-task");
    manager.view.read_with(&manager.cx, |view, cx| {
        let saved = view
            .tasks
            .iter()
            .find(|task| task.title == "Save for later")
            .unwrap();
        assert_eq!(view.selected_task, Some(saved.id));
        assert_eq!(saved.total_seconds, 0);
        assert_eq!(saved.tag_id, 2);
        assert_eq!(view.timer_input.read(cx).value(), "0");
        assert!(view.countdown);
        assert!(!view.can_start_task(cx));
        assert!(view.timer_duration_error(cx).is_some());
        assert_eq!(view.active, vec![running.clone()]);
        assert_eq!(
            view.store.as_ref().unwrap().active_sessions().unwrap(),
            vec![running]
        );
        assert!(view.agenda.plans.is_empty());
    });

    open(&mut manager, Editor::Task);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(view.is_new_task_form());
        assert_eq!(view.selected_task, None);
        assert_eq!(view.selected_tag, 0);
        assert!(view.task_input.read(cx).value().is_empty());
        assert!(!view.countdown);
        assert_eq!(view.timer_input.read(cx).value(), "25");
    });
}

#[gpui::test]
fn inline_new_task_activity_picker_and_enter_start_without_a_task_modal(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    bind_actions(&mut manager);
    open(&mut manager, Editor::Task);
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.selected_tag, 0);
        assert!(view.tasks.is_empty() && view.active.is_empty());
    });
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(view.tag_picker.read(cx).focus_handle(cx).is_focused(window));
    });
    manager.click("focus-tag-picker");
    assert!(
        manager
            .view
            .read_with(&manager.cx, |view, cx| view.tag_picker.read(cx).is_open())
    );
    manager.click("focus-tag-option-2");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert_eq!(view.selected_tag, 2);
        assert!(!view.tag_picker.read(cx).is_open());
        view.task_input.update(cx, |input, cx| {
            input.set_value("Save on Return", window, cx);
            input.focus(window, cx);
        });
    });
    settle(&mut manager);
    manager.cx.simulate_keystrokes("enter");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.page, Page::Focus);
        assert_eq!(view.tasks.len(), 1);
        assert_eq!(view.tasks[0].title, "Save on Return");
        assert_eq!(view.tasks[0].tag_id, 2);
        assert_eq!(view.selected_task, Some(view.tasks[0].id));
        assert_eq!(view.active.len(), 1);
        assert!(view.active[0].is_running());
        assert_eq!(view.active[0].title, "Save on Return");
        assert!(view.agenda.plans.is_empty());
        assert!(!view.task_has_unsaved_changes(cx));
    });
    assert!(manager.cx.debug_bounds("task-editor-overlay").is_none());
}

#[gpui::test]
fn creation_dialog_tab_cycle_stays_inside_the_active_editor(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.task_input.update(cx, |input, cx| {
            input.set_value("Keep the background field", window, cx)
        });
    });
    settle(&mut manager);
    for editor in [Editor::Moment, Editor::Arrangement, Editor::Record] {
        open(&mut manager, editor);
        for key in ["tab", "shift-tab"] {
            for _ in 0..12 {
                manager.cx.simulate_keystrokes(key);
                settle(&mut manager);
                manager.view.update_in(&mut manager.cx, |view, window, cx| {
                    let focus = match editor {
                        Editor::Task => unreachable!(),
                        Editor::Moment => &view.moments.focus,
                        Editor::Arrangement => &view.agenda.editor_focus,
                        Editor::Record => &view.record_editor.focus,
                    };
                    assert!(
                        focus.contains_focused(window, cx),
                        "{editor:?} focus escaped after {key}"
                    );
                    assert_eq!(
                        view.task_input.read(cx).value(),
                        "Keep the background field"
                    );
                    assert!(
                        view.tasks.is_empty()
                            && view.active.is_empty()
                            && view.agenda.plans.is_empty()
                    );
                });
            }
        }
    }
}

#[gpui::test]
fn unified_creation_backfill_records_real_work_without_changing_the_running_timer(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Records);
    let day = Local::now().date_naive().pred_opt().unwrap();
    let start = crate::model::day_bounds(day).0 + 9 * 3600;
    let end = start + 25 * 60;
    let running = manager.view.update_in(&mut manager.cx, |view, _, cx| {
        let session = view
            .store
            .as_mut()
            .unwrap()
            .create_and_start_task("Current work", 1, view.now - 60, None)
            .unwrap();
        view.record_date = day;
        view.refresh(cx);
        session
    });
    settle(&mut manager);
    open(&mut manager, Editor::Record);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.record_editor.activity = 2;
        view.record_editor
            .description
            .update(cx, |input, cx| input.set_value("Earlier study", window, cx));
        let interval = &view.record_editor.intervals[0];
        for (date, time, stamp) in [
            (&interval.start_date, &interval.start_time, start),
            (&interval.end_date, &interval.end_time, end),
        ] {
            let stamp = Local.timestamp_opt(stamp, 0).single().unwrap();
            date.update(cx, |input, cx| {
                input.set_value(stamp.format("%Y-%m-%d").to_string(), window, cx)
            });
            time.update(cx, |input, cx| {
                input.set_value(stamp.format("%H:%M").to_string(), window, cx)
            });
        }
        assert_eq!(view.active, vec![running.clone()]);
    });
    settle(&mut manager);
    manager.click("save-record-editor");
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.record_editor.visible);
        assert_eq!(view.active, vec![running.clone()]);
        assert_eq!(
            view.store.as_ref().unwrap().active_sessions().unwrap(),
            vec![running]
        );
        assert_eq!(view.record_date, day);
        assert_eq!(view.record_stats.focus_seconds, 25 * 60);
        let record = view
            .history
            .iter()
            .find(|record| record.title == "Earlier study")
            .unwrap();
        assert_eq!(record.tag_id, 2);
        assert_eq!(record.started_at, start);
        assert_eq!(record.finished_at, Some(end));
        let completed = view
            .tasks
            .iter()
            .find(|task| Some(task.id) == record.task_id)
            .unwrap();
        assert_eq!(completed.completed_at, Some(end));
        assert!(view.agenda.plans.is_empty());
    });
}

#[gpui::test]
fn unified_creation_backfill_without_activities_cannot_create_an_unclassified_record(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Records);
    manager.view.update_in(&mut manager.cx, |view, _, cx| {
        let ids: Vec<_> = view
            .tags
            .iter()
            .filter(|tag| tag.kind == force_core::TagKind::Focus)
            .map(|tag| tag.id)
            .collect();
        for id in ids {
            view.store.as_mut().unwrap().delete_tag(id).unwrap();
        }
        view.refresh(cx);
    });
    settle(&mut manager);
    open(&mut manager, Editor::Record);
    let panel = manager.bounds("record-editor");
    assert_inside(manager.bounds("record-editor-add-activity"), panel);
    manager.click("save-record-editor");
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(view.record_editor.visible);
        assert!(view.tasks.is_empty() && view.history.is_empty() && view.active.is_empty());
    });
    manager.click("record-editor-add-activity");
    assert_eq!(manager.page(), Page::Settings);
}

#[gpui::test]
fn existing_edits_do_not_offer_creation_type_switches(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Records);
    let day = Local::now().date_naive().pred_opt().unwrap();
    let start = crate::model::day_bounds(day).0 + 9 * 3600;
    let (record, moment) = manager.view.update_in(&mut manager.cx, |view, _, cx| {
        let store = view.store.as_mut().unwrap();
        let record = store
            .create_completed_record(
                "Saved work",
                1,
                &[force_core::RecordIntervalEdit {
                    start,
                    end: start + 1800,
                }],
                view.now,
            )
            .unwrap();
        let moment = store.create_moment("Saved note", start, view.now).unwrap();
        view.record_date = day;
        view.refresh(cx);
        (record, moment)
    });
    for record_editor in [true, false] {
        manager.view.update_in(&mut manager.cx, |view, window, cx| {
            if record_editor {
                view.edit_record(record.clone(), window, cx);
            } else {
                view.edit_moment(moment.clone(), window, cx);
            }
        });
        settle(&mut manager);
        for selector in [
            "creation-type-task",
            "creation-type-plan",
            "creation-type-record",
            "creation-type-moment",
        ] {
            assert!(manager.cx.debug_bounds(selector).is_none());
        }
        close_open_editor(&mut manager);
    }
}

#[gpui::test]
fn creation_shortcuts_open_their_own_intents_directly_and_preserve_drafts(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    bind_actions(&mut manager);
    open(&mut manager, Editor::Moment);
    manager.cx.simulate_input("Keep this note");
    settle(&mut manager);
    manager.cx.simulate_keystrokes("secondary-n");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.page, Page::Focus);
        assert!(view.is_new_task_form());
        assert!(!view.moments.visible);
        assert_eq!(view.moments.content.read(cx).value(), "Keep this note");
        assert!(view.tasks.is_empty() && view.active.is_empty());
    });

    manager.cx.simulate_keystrokes("secondary-4");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(view.moments.visible);
        assert_eq!(view.moments.content.read(cx).value(), "Keep this note");
        assert!(view.is_new_task_form());
    });

    manager.cx.simulate_keystrokes("secondary-2");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.page, Page::Agenda);
        assert!(view.agenda.editor_visible);
        assert!(!view.moments.visible);
        assert!(view.agenda.title_input.read(cx).value().is_empty());
    });

    manager.cx.simulate_keystrokes("secondary-3");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.page, Page::Agenda);
        assert!(view.record_editor.visible);
        assert!(!view.agenda.editor_visible);
        assert_eq!(view.record_editor.activity, 0);
        assert!(view.record_editor.description.read(cx).value().is_empty());
    });

    manager.cx.simulate_keystrokes("secondary-1");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.page, Page::Focus);
        assert!(view.is_new_task_form());
        assert_eq!(view.selected_tag, 0);
        assert!(view.task_input.read(cx).value().is_empty());
        assert!(!view.record_editor.visible);
        assert!(view.tasks.is_empty() && view.active.is_empty());
    });

    manager.cx.simulate_keystrokes("secondary-n");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.page, Page::Focus);
        assert!(view.is_new_task_form());
    });
}

#[gpui::test]
fn unified_creation_resuming_then_saving_a_note_does_not_seed_the_next_quick_note(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.selected_tag = 2;
        view.task_input
            .update(cx, |input, cx| input.set_value("Task A", window, cx));
    });
    open(&mut manager, Editor::Moment);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.moments
            .content
            .update(cx, |input, cx| input.set_value("Note B", window, cx));
    });
    settle(&mut manager);
    manager.click("save-moment");
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(!view.moments.active);
        assert!(!view.moments.visible);
        assert_eq!(view.record_moments.len(), 1);
        assert_eq!(view.record_moments[0].content, "Note B");
        // Cmd/Ctrl+Shift+N calls this model entry directly.
        view.begin_moment(None, window, cx);
        assert!(view.moments.content.read(cx).value().is_empty());
        assert_eq!(view.task_input.read(cx).value(), "Task A");
        assert!(view.tasks.is_empty() && view.active.is_empty());
    });
}

#[gpui::test]
fn record_and_moment_use_their_own_date_context(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    let today = Local::now().date_naive();
    let day = today.pred_opt().unwrap();
    manager.view.update_in(&mut manager.cx, |view, _, cx| {
        view.record_date = day;
        view.refresh(cx);
    });
    settle(&mut manager);
    open(&mut manager, Editor::Record);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.record_date, day);
        assert_eq!(
            view.record_editor.intervals[0].start_date.read(cx).value(),
            day.to_string()
        );
        assert_eq!(
            view.record_editor.intervals[0].end_date.read(cx).value(),
            day.to_string()
        );
    });
    open(&mut manager, Editor::Moment);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.moments.date.read(cx).value(), today.to_string());
        assert!(view.tasks.is_empty() && view.active.is_empty() && view.history.is_empty());
        assert!(view.agenda.plans.is_empty() && view.record_moments.is_empty());
    });
}

#[gpui::test]
fn creation_arrows_wrap_and_unconfigured_smart_entry_reaches_settings(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    manager.click("global-new-task");
    for (key, index) in [("up", 4), ("down", 0), ("down", 1), ("home", 0), ("end", 4)] {
        manager.cx.simulate_keystrokes(key);
        settle(&mut manager);
        manager.view.update_in(&mut manager.cx, |view, window, _| {
            assert!(view.creation_menu_focus[index].is_focused(window), "{key}");
        });
    }
    manager.cx.simulate_keystrokes("enter");
    settle(&mut manager);
    manager.click("smart-open-settings");
    settle(&mut manager);
    assert_eq!(manager.page(), Page::Settings);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(!view.smart_entry.visible);
        assert!(
            view.smart_entry
                .endpoint_input
                .focus_handle(cx)
                .is_focused(window)
        );
    });
    let endpoint = manager.cx.debug_bounds("ai-endpoint-input").unwrap();
    assert!(
        endpoint.top() >= px(56.) && endpoint.bottom() <= px(620.),
        "{endpoint:?}"
    );
}

#[gpui::test]
fn search_shortcut_focuses_records_and_escape_keeps_manager_open(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    bind_actions(&mut manager);
    manager.cx.simulate_keystrokes("secondary-f");
    settle(&mut manager);
    assert_eq!(manager.page(), Page::Records);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        assert!(view.record_search.focus_handle(cx).is_focused(window));
        view.record_search
            .update(cx, |input, cx| input.set_value("synthetic", window, cx));
    });
    settle(&mut manager);
    assert!(
        manager
            .cx
            .debug_bounds("clear-empty-record-search")
            .is_some()
    );
    manager.cx.simulate_keystrokes("escape");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(!view.compact && view.record_search.read(cx).value().is_empty());
    });
    manager.click("record-empty-backfill");
    manager
        .view
        .read_with(&manager.cx, |view, _| assert!(view.record_editor.visible));
}

#[gpui::test]
fn submit_targets_the_note_above_a_prepared_task(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Focus);
    bind_actions(&mut manager);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.selected_tag = 2;
        view.begin_moment(None, window, cx);
        view.moments
            .content
            .update(cx, |input, cx| input.set_value("纸张样本", window, cx));
    });
    settle(&mut manager);
    manager.cx.simulate_keystrokes("secondary-f");
    settle(&mut manager);
    assert_eq!(manager.page(), Page::Focus);
    manager.cx.simulate_keystrokes("secondary-enter");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.moments.visible);
        assert!(view.active.is_empty());
        assert_eq!(view.record_moments[0].content, "纸张样本");
    });
}
