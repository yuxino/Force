use chrono::{Days, Local};
use force_core::LifeKind;
use gpui::{TestAppContext, px};

use crate::{headless_ui_tests::ManagerHarness, model::Page};

fn settle(manager: &mut ManagerHarness) {
    manager.cx.update(|window, _| window.refresh());
    manager.cx.run_until_parked();
}

#[gpui::test]
fn countdown_page_adds_an_entry_with_validation(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Countdown);
    assert!(manager.cx.debug_bounds("countdown-empty").is_some());
    assert!(manager.page() == Page::Countdown);
    manager.click("countdown-add");
    assert!(manager.cx.debug_bounds("countdown-editor").is_some());
    manager.click("save-countdown");
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(view.countdown_editor.visible);
        assert!(view.countdown_editor.error.is_some());
        assert!(view.countdown_items.is_empty());
    });
    let target = Local::now().date_naive() + Days::new(12);
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.countdown_editor.title_input.update(cx, |input, cx| {
            input.set_value("示例考试（预计）", window, cx)
        });
        view.countdown_editor.date_input.update(cx, |input, cx| {
            input.set_value(target.format("%Y-%m-%d").to_string(), window, cx)
        });
        view.countdown_editor.note_input.update(cx, |input, cx| {
            input.set_value("记得打印准考证", window, cx)
        });
    });
    settle(&mut manager);
    manager.click("save-countdown");
    let id = manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.countdown_editor.visible);
        assert_eq!(view.countdown_items.len(), 1);
        let item = &view.countdown_items[0];
        assert_eq!(item.title, "示例考试（预计）");
        assert_eq!(item.target_date, target);
        assert_eq!(item.note, "记得打印准考证");
        item.id
    });
    settle(&mut manager);
    assert!(manager.cx.debug_bounds("countdown-card-0").is_some());
    let days_selector: &'static str = Box::leak(format!("countdown-days-{id}").into_boxed_str());
    assert!(manager.cx.debug_bounds(days_selector).is_some());
    let edit_selector: &'static str = Box::leak(format!("countdown-edit-{id}").into_boxed_str());
    manager.click(edit_selector);
    assert!(manager.cx.debug_bounds("countdown-editor").is_some());
    manager.view.update_in(&mut manager.cx, |view, window, cx| {
        view.countdown_editor
            .title_input
            .update(cx, |input, cx| input.set_value("示例考试", window, cx));
    });
    settle(&mut manager);
    manager.click("save-countdown");
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.countdown_items[0].title, "示例考试");
    });
}

#[gpui::test]
fn countdown_delete_uses_confirmation(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Countdown);
    let id = manager.view.update(&mut manager.cx, |view, cx| {
        let id = view
            .store
            .as_mut()
            .unwrap()
            .create_countdown(
                "示例旅行（预计）",
                Local::now().date_naive() + Days::new(30),
                "",
                view.now,
            )
            .unwrap()
            .id;
        view.refresh(cx);
        id
    });
    settle(&mut manager);
    let selector: &'static str = Box::leak(format!("countdown-delete-{id}").into_boxed_str());
    manager.click(selector);
    assert!(manager.cx.has_pending_prompt());
    manager.cx.simulate_prompt_answer("取消");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(view.countdown_items.len(), 1);
    });
    manager.click(selector);
    assert!(manager.cx.has_pending_prompt());
    manager.cx.simulate_prompt_answer("删除");
    settle(&mut manager);
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(view.countdown_items.is_empty());
        assert!(!view.countdown_editor.visible);
    });
}

#[gpui::test]
fn daily_prompt_asks_once_checks_a_habit_and_remembers_today(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Agenda);
    let (countdown_id, habit_id) = manager.view.update(&mut manager.cx, |view, cx| {
        let (countdown_id, habit_id) = {
            let store = view.store.as_mut().unwrap();
            let countdown = store
                .create_countdown(
                    "示例旅行（预计）",
                    Local::now().date_naive() + Days::new(95),
                    "",
                    view.now,
                )
                .unwrap();
            let habit = store.create_life_habit("阅读").unwrap();
            (countdown.id, habit)
        };
        view.refresh(cx);
        view.refresh_life(cx);
        (countdown_id, habit_id)
    });
    manager.view.update(&mut manager.cx, |view, cx| {
        view.maybe_show_daily_prompt(cx);
        assert!(view.daily_prompt.visible);
    });
    settle(&mut manager);
    assert!(manager.cx.debug_bounds("daily-prompt").is_some());
    let countdown_selector: &'static str =
        Box::leak(format!("daily-countdown-{countdown_id}").into_boxed_str());
    let habit_selector: &'static str =
        Box::leak(format!("daily-habit-{habit_id}").into_boxed_str());
    let check_selector: &'static str =
        Box::leak(format!("daily-habit-check-{habit_id}").into_boxed_str());
    assert!(manager.cx.debug_bounds(countdown_selector).is_some());
    assert!(manager.cx.debug_bounds(habit_selector).is_some());
    manager.click(check_selector);
    manager.view.read_with(&manager.cx, |view, _| {
        let today = Local::now().date_naive();
        let item = view
            .life
            .board
            .as_ref()
            .unwrap()
            .items
            .iter()
            .find(|item| item.id == habit_id)
            .unwrap();
        assert_eq!(item.kind, LifeKind::CheckIn);
        assert!(item.check_in_days().iter().any(|entry| entry.day == today));
        assert_eq!(item.check_in_summary(today).streak_days, 1);
        assert!(view.daily_prompt.visible);
    });
    manager.click("daily-prompt-close");
    manager.view.read_with(&manager.cx, |view, _| {
        assert!(!view.daily_prompt.visible);
    });
    let marker = manager
        .view
        .read_with(&manager.cx, |view, _| view.data_dir.clone())
        .join("daily_prompt.txt");
    assert_eq!(
        std::fs::read_to_string(marker).unwrap().trim(),
        Local::now().date_naive().format("%Y-%m-%d").to_string()
    );
    manager.view.update(&mut manager.cx, |view, cx| {
        view.maybe_show_daily_prompt(cx);
        assert!(!view.daily_prompt.visible);
    });
}

#[gpui::test]
fn habits_page_checks_in_today_and_exposes_history_actions(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Habits);
    let habit_id = manager.view.update(&mut manager.cx, |view, cx| {
        let id = view
            .store
            .as_mut()
            .unwrap()
            .create_life_habit("喝水")
            .unwrap();
        view.refresh(cx);
        view.refresh_life(cx);
        id
    });
    settle(&mut manager);
    assert!(manager.cx.debug_bounds("habits-panel").is_some());
    assert!(manager.cx.debug_bounds("habit-row-0").is_some());
    let check_selector: &'static str =
        Box::leak(format!("habit-check-{habit_id}").into_boxed_str());
    manager.click(check_selector);
    manager.view.read_with(&manager.cx, |view, _| {
        let today = Local::now().date_naive();
        let item = &view.life.board.as_ref().unwrap().items[0];
        assert!(item.check_in_days().iter().any(|entry| entry.day == today));
    });
    let edit_selector: &'static str = Box::leak(format!("habit-edit-{habit_id}").into_boxed_str());
    manager.click(edit_selector);
    assert!(manager.cx.debug_bounds("life-editor").is_some());
    manager.click("life-cancel");
    let backfill_selector: &'static str =
        Box::leak(format!("habit-backfill-{habit_id}").into_boxed_str());
    manager.click(backfill_selector);
    assert!(manager.cx.debug_bounds("life-editor").is_some());
    manager.click("life-cancel");
    manager.click("habit-add");
    assert!(manager.cx.debug_bounds("life-editor").is_some());
    manager.view.read_with(&manager.cx, |view, cx| {
        assert_eq!(view.life.name.read(cx).value(), "");
        assert!(view.life.add_kind == LifeKind::CheckIn);
    });
    manager.click("life-cancel");
    // The same check-in is visible on today's calendar cell.
    manager.click("agenda-tab");
    let today = Local::now().date_naive();
    let marker: &'static str =
        Box::leak(format!("agenda-month-check-in-{today}-{habit_id}").into_boxed_str());
    assert!(manager.cx.debug_bounds(marker).is_some());
}

#[gpui::test]
fn habit_week_label_stays_on_one_line_without_squeezing_the_day_pills(cx: &mut TestAppContext) {
    for (width, height) in [(1040., 780.), (780., 620.)] {
        let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Habits);
        manager.view.update(&mut manager.cx, |view, cx| {
            view.store
                .as_mut()
                .unwrap()
                .create_life_habit("喝水")
                .unwrap();
            view.refresh(cx);
            view.refresh_life(cx);
        });
        settle(&mut manager);
        let viewport = manager.bounds("manager-viewport");
        let row = manager.bounds("habit-row-0");
        let label = manager.bounds("habit-week-label-0");
        assert!(
            row.left() >= viewport.left() - px(1.),
            "{width}x{height}: {row:?}"
        );
        assert!(
            row.right() <= viewport.right() + px(1.),
            "{width}x{height}: {row:?}"
        );
        // One 16-point line; a wrapped label would be twice as tall.
        assert!(
            label.size.height <= px(17.),
            "{width}x{height}: label wrapped: {label:?}"
        );
        assert!(label.size.width >= px(34.), "{width}x{height}: {label:?}");
        let mut previous_right = label.right();
        for offset in 0..7 {
            let selector: &'static str =
                Box::leak(format!("habit-day-0-{offset}").into_boxed_str());
            let pill = manager.bounds(selector);
            assert_eq!(
                pill.size,
                gpui::size(px(26.), px(26.)),
                "{width}x{height}: {selector}"
            );
            assert!(
                previous_right <= pill.left(),
                "{width}x{height}: {selector} overlaps or is squeezed: {previous_right:?} > {:?}",
                pill.left()
            );
            previous_right = pill.right();
        }
        assert!(
            previous_right <= row.right(),
            "{width}x{height}: day pills overflow the card"
        );
    }
}

#[gpui::test]
fn daily_prompt_and_countdown_grid_fit_the_minimum_window(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    manager.view.update(&mut manager.cx, |view, cx| {
        let today = Local::now().date_naive();
        {
            let store = view.store.as_mut().unwrap();
            for (index, days) in [1_i64, 12, 130].into_iter().enumerate() {
                store
                    .create_countdown(
                        &format!("第 {} 个倒数日", index + 1),
                        today + Days::new(days as u64),
                        "",
                        view.now,
                    )
                    .unwrap();
            }
            for title in ["早睡", "喝水", "阅读", "拉伸"] {
                store.create_life_habit(title).unwrap();
            }
        }
        view.refresh(cx);
        view.refresh_life(cx);
        view.maybe_show_daily_prompt(cx);
        assert!(view.daily_prompt.visible);
    });
    settle(&mut manager);
    let prompt = manager.bounds("daily-prompt");
    assert!(prompt.top() >= px(0.));
    assert!(prompt.bottom() <= px(620.));
    let actions = manager.bounds("daily-prompt-actions");
    assert!(actions.bottom() <= prompt.bottom());
    assert!(manager.bounds("daily-prompt-moment").right() <= actions.right());
    manager.click("daily-prompt-close");
    manager.click("countdown-tab");
    let panel = manager.bounds("countdown-panel");
    let viewport = manager.bounds("manager-viewport");
    assert!(panel.left() >= viewport.left() - px(1.));
    assert!(panel.right() <= viewport.right() + px(1.));
    assert!(manager.cx.debug_bounds("countdown-card-0").is_some());
    assert!(manager.cx.debug_bounds("countdown-card-2").is_some());
}

#[gpui::test]
fn daily_prompt_scrolls_long_habit_list_and_keeps_offset_across_renders(cx: &mut TestAppContext) {
    for (width, height) in [(1040., 780.), (780., 620.)] {
        let mut manager = ManagerHarness::new_on_page(cx, width, height, Page::Agenda);
        let last_id = manager.view.update(&mut manager.cx, |view, cx| {
            let mut last_id = 0;
            {
                let store = view.store.as_mut().unwrap();
                for index in 0..8 {
                    last_id = store
                        .create_life_habit(&format!("示例习惯 {}", index + 1))
                        .unwrap();
                }
            }
            view.refresh(cx);
            view.refresh_life(cx);
            view.maybe_show_daily_prompt(cx);
            assert!(view.daily_prompt.visible);
            last_id
        });
        settle(&mut manager);
        let fields = manager.bounds("daily-prompt-fields");
        let prompt = manager.bounds("daily-prompt");
        let last_selector: &'static str =
            Box::leak(format!("daily-habit-{last_id}").into_boxed_str());
        let hidden = manager.bounds(last_selector);
        assert!(
            hidden.bottom() > fields.bottom() + px(1.),
            "{width}x{height}: the last habit should start below the scroll viewport: {hidden:?} vs {fields:?}"
        );
        assert_eq!(
            manager
                .view
                .read_with(&manager.cx, |view, _| view.daily_prompt.scroll.offset()),
            gpui::point(px(0.), px(0.))
        );

        manager.scroll("daily-prompt-fields", -120.);
        let offset = manager
            .view
            .read_with(&manager.cx, |view, _| view.daily_prompt.scroll.offset());
        assert!(
            offset.y < px(0.),
            "{width}x{height}: wheel input should move the habit list: {offset:?}"
        );
        let shifted = manager.bounds(last_selector);
        assert!(
            shifted.top() < hidden.top(),
            "{width}x{height}: rendered rows must follow the scroll offset: {shifted:?} vs {hidden:?}"
        );

        // Any other refresh re-renders the prompt. A handle recreated per
        // frame would drop the offset here and snap the list back to the top.
        settle(&mut manager);
        assert_eq!(
            manager
                .view
                .read_with(&manager.cx, |view, _| view.daily_prompt.scroll.offset()),
            offset
        );
        assert_eq!(manager.bounds(last_selector), shifted);

        manager.scroll("daily-prompt-fields", -2_000.);
        let (offset, max_offset) = manager.view.read_with(&manager.cx, |view, _| {
            (
                view.daily_prompt.scroll.offset(),
                view.daily_prompt.scroll.max_offset(),
            )
        });
        assert_eq!(offset.y, -max_offset.height, "{width}x{height}");
        let last = manager.bounds(last_selector);
        assert!(
            last.top() >= fields.top() - px(1.) && last.bottom() <= fields.bottom() + px(1.),
            "{width}x{height}: the last habit should be reachable: {last:?} vs {fields:?}"
        );
        let actions = manager.bounds("daily-prompt-actions");
        assert!(actions.bottom() <= prompt.bottom());
        assert!(prompt.bottom() <= px(height));
        manager.click("daily-prompt-close");
    }
}

#[gpui::test]
fn countdown_and_habit_cards_stay_compact(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Countdown);
    manager.view.update(&mut manager.cx, |view, cx| {
        let today = Local::now().date_naive();
        for (index, days) in [1_i64, 12, 94].into_iter().enumerate() {
            view.store
                .as_mut()
                .unwrap()
                .create_countdown(
                    &format!("示例倒数日 {}", index + 1),
                    today + Days::new(days as u64),
                    "",
                    view.now,
                )
                .unwrap();
        }
        view.refresh(cx);
    });
    settle(&mut manager);
    let panel = manager.bounds("countdown-panel");
    let header = manager.bounds("countdown-header");
    let add = manager.bounds("countdown-add");
    let summary = manager.bounds("countdown-summary");
    let card = manager.bounds("countdown-card-0");
    assert_eq!(header.right(), panel.right());
    assert!(summary.right() < add.left());
    assert_eq!(add.right(), panel.right());
    assert!(
        card.size.height <= px(130.),
        "compact countdown card: {card:?}"
    );

    let mut habits = ManagerHarness::new_on_page(cx, 1040., 780., Page::Habits);
    habits.view.update(&mut habits.cx, |view, cx| {
        view.store
            .as_mut()
            .unwrap()
            .create_life_habit("示例习惯")
            .unwrap();
        view.refresh(cx);
        view.refresh_life(cx);
    });
    settle(&mut habits);
    let habit_panel = habits.bounds("habits-panel");
    let row = habits.bounds("habit-row-0");
    let habit_summary = habits.bounds("habits-summary");
    let habit_add = habits.bounds("habit-add");
    assert!(habit_summary.right() < habit_add.left());
    assert_eq!(habit_add.right(), habit_panel.right());
    assert!(row.size.height <= px(120.), "compact habit row: {row:?}");
}

#[gpui::test]
fn habit_week_pills_toggle_check_ins_without_duplicating_records(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 1040., 780., Page::Habits);
    manager.view.update(&mut manager.cx, |view, cx| {
        view.store
            .as_mut()
            .unwrap()
            .create_life_habit("示例习惯")
            .unwrap();
        view.refresh(cx);
        view.refresh_life(cx);
    });
    settle(&mut manager);
    let today = Local::now().date_naive();

    manager.click("habit-day-0-6");
    manager.view.read_with(&manager.cx, |view, _| {
        let item = &view.life.board.as_ref().unwrap().items[0];
        assert!(
            item.check_in_days().iter().any(|entry| entry.day == today),
            "clicking today's pill should check it in"
        );
        assert_eq!(
            view.store
                .as_ref()
                .unwrap()
                .daily_entries(today)
                .unwrap()
                .len(),
            1
        );
    });
    settle(&mut manager);

    manager.click("habit-day-0-6");
    manager.view.read_with(&manager.cx, |view, _| {
        let item = &view.life.board.as_ref().unwrap().items[0];
        assert!(
            !item.check_in_days().iter().any(|entry| entry.day == today),
            "clicking a checked pill should uncheck it"
        );
        assert_eq!(
            view.store
                .as_ref()
                .unwrap()
                .daily_entries(today)
                .unwrap()
                .len(),
            1,
            "unchecking should keep the underlying daily record"
        );
    });
    settle(&mut manager);

    manager.click("habit-day-0-6");
    manager.view.read_with(&manager.cx, |view, _| {
        let item = &view.life.board.as_ref().unwrap().items[0];
        assert!(
            item.check_in_days().iter().any(|entry| entry.day == today),
            "clicking the pill again should recheck it"
        );
        assert_eq!(
            view.store
                .as_ref()
                .unwrap()
                .daily_entries(today)
                .unwrap()
                .len(),
            1,
            "rechecking should reuse the detached daily record"
        );
    });
}

#[gpui::test]
fn prompt_prioritizes_upcoming_dates_and_remembers_display_before_dismissal(
    cx: &mut TestAppContext,
) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    let (ids, marker) = manager.view.update_in(&mut manager.cx, |view, window, cx| {
        let today = Local::now().date_naive();
        let store = view.store.as_mut().unwrap();
        let ids: Vec<_> = (-5..=1)
            .map(|n| {
                store
                    .create_countdown("展览", today + chrono::Duration::days(n), "", view.now)
                    .unwrap()
                    .id
            })
            .collect();
        view.refresh(cx);
        view.hide_manager(window, cx);
        view.maybe_show_daily_prompt(cx);
        let marker = view.data_dir.join("daily_prompt.txt");
        assert!(!marker.exists());
        view.show_manager(window, cx);
        (ids, marker)
    });
    settle(&mut manager);
    assert!(marker.exists());
    for (index, id) in ids.iter().enumerate() {
        let selector = Box::leak(format!("daily-countdown-{id}").into_boxed_str());
        assert_eq!(manager.cx.debug_bounds(selector).is_some(), index >= 3);
    }
    manager.click("daily-open-countdowns");
    assert_eq!(manager.page(), Page::Countdown);
    manager
        .view
        .read_with(&manager.cx, |view, _| assert!(!view.daily_prompt.visible));
}

#[gpui::test]
fn mixed_prompt_has_visible_check_ins_and_direct_habit_analysis(cx: &mut TestAppContext) {
    let mut manager = ManagerHarness::new_on_page(cx, 780., 620., Page::Agenda);
    let id = manager.view.update(&mut manager.cx, |view, cx| {
        let store = view.store.as_mut().unwrap();
        for offset in 0..5 {
            store
                .create_countdown(
                    "展期",
                    Local::now().date_naive() + Days::new(offset),
                    "",
                    view.now,
                )
                .unwrap();
        }
        store.create_life_habit("练字").unwrap();
        let id = store.create_life_habit("速写").unwrap();
        view.refresh(cx);
        view.refresh_life(cx);
        view.maybe_show_daily_prompt(cx);
        id
    });
    settle(&mut manager);
    let check = Box::leak(format!("daily-habit-check-{id}").into_boxed_str());
    assert!(manager.bounds(check).bottom() <= manager.bounds("daily-prompt-fields").bottom());
    manager.click("daily-prompt-habits");
    let stats = Box::leak(format!("habit-analysis-{id}").into_boxed_str());
    assert!(manager.bounds(stats).left() > manager.bounds("habit-day-1-6").right());
    manager.click(stats);
    assert_eq!(manager.page(), Page::Analysis);
    manager.view.read_with(&manager.cx, |view, _| {
        assert_eq!(
            view.analysis.scope,
            crate::analysis_model::AnalysisScope::Habits
        );
        assert_eq!(view.life.board.as_ref().unwrap().chart_item, Some(id));
        assert!(
            view.life
                .board
                .as_ref()
                .unwrap()
                .items
                .iter()
                .all(|i| i.check_in_days().is_empty())
        );
    });
}
