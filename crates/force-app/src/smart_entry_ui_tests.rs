use crate::{
    headless_ui_tests::ManagerHarness,
    model::Page,
    smart_entry::{SmartDraft, SmartDraftKind},
};
use chrono::{Duration, Local};
use force_core::TagKind;
use gpui::{TestAppContext, point, px};
use std::path::Path;

fn assert_horizontally_inside(
    child: gpui::Bounds<gpui::Pixels>,
    parent: gpui::Bounds<gpui::Pixels>,
) {
    let tolerance = px(1.);
    assert!(
        child.left() >= parent.left() - tolerance,
        "{child:?} outside {parent:?}"
    );
    assert!(
        child.right() <= parent.right() + tolerance,
        "{child:?} outside {parent:?}"
    );
}

#[gpui::test]
fn smart_entry_menu_opens_and_missing_config_is_inline(cx: &mut TestAppContext) {
    for (width, height) in [(1040., 780.), (780., 620.)] {
        let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Agenda);
        manager.click("global-new-task");
        let menu = manager.bounds("creation-menu");
        let entry = manager.bounds("creation-menu-ai");
        assert_horizontally_inside(entry, menu);
        assert!(entry.bottom() <= menu.bottom() + px(1.));
        manager.click("creation-menu-ai");
        manager.view.read_with(&manager.cx, |view, _| {
            assert!(view.smart_entry.visible);
            assert!(!view.smart_entry.loading);
        });
        assert!(manager.cx.debug_bounds("smart-entry-sheet").is_some());
        assert_horizontally_inside(
            manager.bounds("smart-entry-prompt"),
            manager.bounds("smart-entry-sheet"),
        );
        // A trimmed empty prompt is an inline validation error, not a network request.
        manager.click("smart-entry-parse");
        manager.view.read_with(&manager.cx, |view, _| {
            assert!(!view.smart_entry.loading);
            assert!(view.smart_entry.error.is_some());
            assert!(view.smart_entry.drafts.is_empty());
        });
        assert!(manager.cx.debug_bounds("smart-entry-error").is_some());
        manager.view.update_in(&mut manager.cx, |view, window, cx| {
            view.smart_entry.prompt.update(cx, |input, cx| {
                input.set_value("昨天下午 2 点到 3 点半写论文", window, cx)
            });
        });
        manager.cx.update(|window, _| window.refresh());
        manager.cx.run_until_parked();
        manager.click("smart-entry-parse");
        manager.view.read_with(&manager.cx, |view, _| {
            assert!(!view.smart_entry.loading);
            assert!(
                view.smart_entry
                    .error
                    .as_deref()
                    .is_some_and(|error| error.contains("设置"))
            );
            assert!(view.smart_entry.drafts.is_empty());
        });
        manager.click("close-smart-entry");
        manager.view.read_with(&manager.cx, |view, _| {
            assert!(!view.smart_entry.visible);
        });
        manager.click("global-new-task");
        manager.click("creation-menu-ai");
        manager.view.read_with(&manager.cx, |view, cx| {
            assert!(view.smart_entry.visible);
            assert_eq!(view.smart_entry.prompt.read(cx).value().as_ref(), "");
            assert!(view.smart_entry.drafts.is_empty());
        });
        manager.click("close-smart-entry");
    }
}

#[gpui::test]
fn smart_entry_preview_requires_explicit_selection_before_writing(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Records);
    manager.click("global-new-task");
    manager.click("creation-menu-ai");
    let (tag_id, tag_name, date) = manager.view.read_with(&manager.cx, |view, _| {
        let tag = view
            .tags
            .iter()
            .find(|tag| tag.kind == TagKind::Focus)
            .unwrap();
        (
            tag.id,
            tag.name.clone(),
            Local::now().date_naive() - Duration::days(1),
        )
    });
    manager.view.update_in(&mut manager.cx, |view, _, cx| {
        view.smart_entry.drafts = vec![
            SmartDraft {
                selected: true,
                kind: SmartDraftKind::Record,
                title: "AI 补记".into(),
                activity: tag_name.clone(),
                tag_id,
                date,
                start_minute: 14 * 60,
                end_minute: 15 * 60 + 30,
                note: String::new(),
            },
            SmartDraft {
                selected: true,
                kind: SmartDraftKind::Task,
                title: "AI 待办".into(),
                activity: tag_name.clone(),
                tag_id,
                date,
                start_minute: 0,
                end_minute: 0,
                note: String::new(),
            },
        ];
        view.smart_entry.notice = None;
        cx.notify();
    });
    manager.cx.update(|window, _| window.refresh());
    manager.cx.run_until_parked();
    let sheet = manager.bounds("smart-entry-sheet");
    let row = manager.bounds("smart-entry-draft-0");
    let title = manager.bounds("smart-entry-title-0");
    let summary = manager.bounds("smart-entry-summary-0");
    assert_horizontally_inside(row, sheet);
    assert_horizontally_inside(title, row);
    assert_horizontally_inside(summary, row);
    assert!(
        title.size.width > px(160.),
        "draft title must not collapse inside the button content wrapper: {title:?}"
    );
    assert!(summary.size.width > px(160.));
    manager.click("smart-entry-toggle-1");
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(view.smart_entry.drafts[0].selected);
        assert!(!view.smart_entry.drafts[1].selected);
    });
    manager.click("smart-entry-save");
    manager.view.read_with(&manager.cx, |view, cx| {
        assert!(!view.smart_entry.visible);
        assert_eq!(view.smart_entry.prompt.read(cx).value().as_ref(), "");
        assert!(view.tasks.iter().any(|task| task.title == "AI 补记"));
        assert!(!view.tasks.iter().any(|task| task.title == "AI 待办"));
        assert!(!view.store.as_ref().unwrap().sessions().unwrap().is_empty());
        assert!(
            view.toast
                .as_ref()
                .is_some_and(|(message, _)| message.contains("1 项"))
        );
    });
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.tasks.len(), 1);
        assert!(!manager.cx.has_pending_prompt());
    });
}

#[gpui::test]
fn editing_the_prompt_invalidates_stale_preview_and_escape_closes(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Agenda);
    manager.click("global-new-task");
    manager.click("creation-menu-ai");
    manager.view.update_in(&mut manager.cx, |view, _, cx| {
        view.smart_entry.drafts = vec![SmartDraft {
            selected: true,
            kind: SmartDraftKind::Task,
            title: "stale".into(),
            activity: "工作".into(),
            tag_id: 1,
            date: Local::now().date_naive(),
            start_minute: 0,
            end_minute: 0,
            note: String::new(),
        }];
        cx.notify();
    });
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.smart_entry
            .prompt
            .update(cx, |input, cx| input.set_value("新的输入", window, cx));
    });
    manager.cx.update(|window, _| window.refresh());
    manager.cx.run_until_parked();
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(view.smart_entry.drafts.is_empty());
        assert!(view.smart_entry.visible);
    });
    manager.cx.simulate_keystrokes("escape");
    manager.cx.update(|window, _| window.refresh());
    manager.cx.run_until_parked();
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.smart_entry.visible);
    });
}

#[gpui::test]
fn ai_settings_fit_the_content_column_and_save_configuration(cx: &mut TestAppContext) {
    for (width, height) in [(1040., 780.), (780., 620.)] {
        let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Settings);
        let content = manager.bounds("manager-content");
        assert_horizontally_inside(manager.bounds("settings-ai"), content);
        manager.view.update(&mut manager.cx, |view, cx| {
            let max = view.panel_scroll[2].max_offset().height;
            view.panel_scroll[2].set_offset(point(px(0.), -max));
            cx.notify();
        });
        manager.cx.update(|window, _| window.refresh());
        manager.cx.run_until_parked();
        for selector in [
            "ai-endpoint-input",
            "ai-model-input",
            "ai-key-input",
            "save-ai-config",
        ] {
            assert_horizontally_inside(manager.bounds(selector), content);
        }
        manager.view.update_in(&mut manager.cx, |view, window, cx| {
            for (input, value) in [
                (&view.smart_entry.endpoint_input, "https://example.com/v1"),
                (&view.smart_entry.model_input, "test-model"),
                (&view.smart_entry.api_key_input, "test-key"),
            ] {
                input.update(cx, |input, cx| input.set_value(value, window, cx));
            }
            assert!(view.smart_entry.config_is_dirty(cx));
            view.save_smart_config(cx);
            assert_eq!(view.smart_entry.config.endpoint, "https://example.com/v1");
            assert_eq!(view.smart_entry.config.model, "test-model");
            assert_eq!(view.smart_entry.config.api_key, "test-key");
            assert!(view.smart_entry.config_error.is_none());
            assert!(Path::new(&view.data_dir).join("ai.json").is_file());
        });
        manager.view.update_in(&mut manager.cx, |view, window, cx| {
            view.smart_entry
                .api_key_input
                .update(cx, |input, cx| input.set_value("", window, cx));
            assert!(view.smart_entry.config_is_dirty(cx));
            view.save_smart_config(cx);
            assert!(view.smart_entry.config_error.is_some());
            // Failed validation keeps the previously saved config.
            assert_eq!(view.smart_entry.config.api_key, "test-key");
        });
    }
}

#[gpui::test]
fn smart_entry_loading_shows_the_light_sweep_and_aura(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Agenda);
    manager.click("global-new-task");
    manager.click("creation-menu-ai");
    manager.view.update_in(&mut manager.cx, |view, _, cx| {
        view.smart_entry.loading = true;
        view.smart_entry.generation = view.smart_entry.generation.wrapping_add(1);
        view.smart_entry.error = None;
        view.smart_entry.notice = None;
        cx.notify();
    });
    manager.cx.update(|window, _| window.refresh());
    manager.cx.run_until_parked();
    assert!(manager.cx.debug_bounds("smart-entry-aura").is_some());
    assert!(manager.cx.debug_bounds("smart-entry-sheen").is_some());
    manager.view.update_in(&mut manager.cx, |view, _, cx| {
        view.smart_entry.loading = false;
        cx.notify();
    });
    manager.cx.update(|window, _| window.refresh());
    manager.cx.run_until_parked();
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.smart_entry.loading);
    });
}
