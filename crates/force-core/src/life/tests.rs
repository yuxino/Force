use super::*;

fn fixture() -> (tempfile::TempDir, Store) {
    let directory = tempfile::tempdir().unwrap();
    let store = Store::open(directory.path().join("force.sqlite3")).unwrap();
    (directory, store)
}

#[test]
fn life_counts_full_elapsed_days_in_each_interval() {
    let (_directory, mut store) = fixture();
    let start = 23 * 3_600;
    store.create_life_item("喝茶", start, start).unwrap();
    let first = store.life_board().unwrap().items.remove(0);
    assert_eq!(first.elapsed_at(start - 1), 0);
    assert_eq!(first.cumulative_days(start + 7_200), 0);
    assert_eq!(first.cumulative_days(start + SECONDS_PER_DAY - 1), 0);
    assert_eq!(first.cumulative_days(start + SECONDS_PER_DAY), 1);

    let second = start + 2 * SECONDS_PER_DAY - 60;
    store
        .record_life_occurrence(&first, second, second)
        .unwrap();
    let item = store.life_board().unwrap().items.remove(0);
    let now = second + SECONDS_PER_DAY + 120;
    assert_eq!(item.elapsed_at(now), SECONDS_PER_DAY + 120);
    assert_eq!(item.cumulative_days(now), 2);
    assert_eq!(
        item.recent_spans(now, 8),
        [
            LifeSpan {
                start: LifeOccurrence::Exact(start),
                end: Some(LifeOccurrence::Exact(second)),
                seconds: second - start,
            },
            LifeSpan {
                start: LifeOccurrence::Exact(second),
                end: None,
                seconds: now - second,
            },
        ]
    );
    assert_eq!(item.recent_spans(now, 1), item.recent_spans(now, 8)[1..]);
}

#[test]
fn life_rejects_future_and_stale_edits_and_persists_preferences() {
    let (directory, mut store) = fixture();
    assert!(matches!(
        store.create_life_item("运动", 101, 100),
        Err(Error::Validation(_))
    ));
    assert!(store.life_board().unwrap().items.is_empty());

    let id = store.create_life_item("  看短视频  ", 80, 100).unwrap();
    let original = store.life_board().unwrap().items.remove(0);
    assert_eq!(original.title, "看短视频");
    let mut other = Store::open(directory.path().join("force.sqlite3")).unwrap();
    other.record_life_occurrence(&original, 90, 100).unwrap();
    assert!(matches!(
        store.edit_life_item(&original, "刷短视频", 85, 100),
        Err(Error::InvalidTransition)
    ));
    let latest = store.life_board().unwrap().items.remove(0);
    assert_eq!(latest.title, original.title);
    assert!(matches!(
        store.edit_life_item(&latest, "刷短视频", 80, 100),
        Err(Error::Validation(_))
    ));
    store.edit_life_item(&latest, "刷短视频", 88, 100).unwrap();
    store.set_life_module(LifeModule::Table, false).unwrap();
    other.set_life_module(LifeModule::Total, false).unwrap();
    store.set_life_chart_item(id).unwrap();
    drop(store);
    drop(other);

    let mut reopened = Store::open(directory.path().join("force.sqlite3")).unwrap();
    let board = reopened.life_board().unwrap();
    assert!(!board.shows(LifeModule::Table));
    assert!(board.shows(LifeModule::Trend));
    assert!(!board.shows(LifeModule::Total));
    assert_eq!(board.chart_item, Some(id));
    assert_eq!(board.items[0].title, "刷短视频");
    assert_eq!(
        board.items[0].occurrences,
        [LifeOccurrence::Exact(80), LifeOccurrence::Exact(88)]
    );
    reopened.delete_life_item(&board.items[0]).unwrap();
    let board = reopened.life_board().unwrap();
    assert_eq!(board.chart_item, None);
    assert!(board.items.is_empty());
}

#[test]
fn life_v8_upgrade_preserves_timer_and_preferences() {
    let (directory, mut store) = fixture();
    let session = store.start("阅读", 3, 100).unwrap();
    store.pause(session.id, 160).unwrap();
    store.set_goal_minutes(240).unwrap();
    store
        .connection
        .execute_batch(
            "DROP TABLE life_check_ins;
             DROP TABLE life_habits;
             DROP TABLE life_board;
             DROP TABLE life_occurrences;
             DROP TABLE life_day_occurrences;
             DROP TABLE daily_entries;
             DROP TABLE life_items;
             PRAGMA user_version = 8;",
        )
        .unwrap();
    drop(store);

    let store = Store::open(directory.path().join("force.sqlite3")).unwrap();
    let saved = &store.active_sessions().unwrap()[0];
    assert_eq!(saved.id, session.id);
    assert!(saved.is_paused());
    assert_eq!(saved.elapsed_at(900), 60);
    assert_eq!(store.goal_minutes().unwrap(), 240);
    let board = store.life_board().unwrap();
    assert!(board.items.is_empty());
    assert!(board.shows(LifeModule::Table));
    assert!(board.shows(LifeModule::Trend));
    assert!(board.shows(LifeModule::Total));
}

#[test]
fn date_only_occurrences_keep_uncertainty_when_mixed_with_exact_records() {
    let (directory, mut store) = fixture();
    let date = NaiveDate::from_ymd_opt(2026, 2, 2).unwrap();
    let start = 10 * SECONDS_PER_DAY;
    let only_date = LifeOccurrence::Day {
        date,
        earliest: start,
        latest: start + SECONDS_PER_DAY,
    };
    let now = start + 2 * SECONDS_PER_DAY + 3_600;
    store.create_life_item("阅读", only_date, now).unwrap();
    let item = store.life_board().unwrap().items.remove(0);
    assert_eq!(item.last_occurrence(), Some(only_date));
    assert!(item.recent_spans(now, 1)[0].is_estimated());
    assert_eq!(item.cumulative_days(now), 1);
    store.record_life_occurrence(&item, now, now).unwrap();
    drop(store);

    let store = Store::open(directory.path().join("force.sqlite3")).unwrap();
    let item = store.life_board().unwrap().items.remove(0);
    assert_eq!(item.last_occurrence(), Some(LifeOccurrence::Exact(now)));
    assert_eq!(item.cumulative_days(now), 1);
    assert!(item.has_date_only_entries());
    assert!(item.recent_spans(now, 2)[0].is_estimated());
    assert!(!item.recent_spans(now, 1)[0].is_estimated());
}

#[test]
fn habit_counts_check_ins_separately_from_calendar_days_and_preserves_notes() {
    let (directory, mut store) = fixture();
    let today = NaiveDate::from_ymd_opt(2026, 2, 3).unwrap();
    let yesterday = today.pred_opt().unwrap();
    store.create_life_item("喝茶", 100, 200).unwrap();
    store
        .create_daily_entry(yesterday, "拉伸", Some(40), today)
        .unwrap();
    store
        .create_daily_entry(today, "拉伸", Some(20), today)
        .unwrap();
    store
        .connection
        .execute_batch(
            "DROP TABLE life_check_ins; DROP TABLE life_habits; PRAGMA user_version = 10;",
        )
        .unwrap();
    drop(store);

    let mut store = Store::open(directory.path().join("force.sqlite3")).unwrap();
    let old = store.life_board().unwrap().items.remove(0);
    assert_eq!(old.kind, LifeKind::Abstain);
    assert_eq!(old.last_occurrence(), Some(LifeOccurrence::Exact(100)));
    let id = store.create_life_habit("拉伸").unwrap();
    assert!(store.create_life_habit("拉伸").is_err());
    let mut habit = store.life_board().unwrap().items.remove(1);
    assert_eq!(habit.id, id);
    assert_eq!(habit.check_in_summary(today).streak_days, 2);
    store
        .record_life_check_in(&habit, today, None, today)
        .unwrap();
    store
        .create_daily_entry(today, "拉伸", Some(15), today)
        .unwrap();
    habit = store.life_board().unwrap().items.remove(1);
    assert_eq!(
        habit.check_in_summary(today),
        CheckInSummary {
            streak_days: 2,
            total_days: 2,
            count: 4,
            minutes: Some(75),
        }
    );
    let tomorrow = today.succ_opt().unwrap();
    assert_eq!(habit.check_in_summary(tomorrow).streak_days, 2);
    assert_eq!(
        habit
            .check_in_summary(tomorrow.succ_opt().unwrap())
            .streak_days,
        0
    );
    store.delete_life_item(&habit).unwrap();
    assert_eq!(store.daily_entries(yesterday).unwrap().len(), 1);
    assert_eq!(store.daily_entries(today).unwrap().len(), 3);
}

#[test]
fn toggling_a_habit_day_relinks_records_without_duplicating_them() {
    let (_directory, mut store) = fixture();
    let today = NaiveDate::from_ymd_opt(2026, 12, 16).unwrap();
    store.create_life_habit("喝水").unwrap();
    let mut habit = store.life_board().unwrap().items.remove(0);

    assert!(store.toggle_life_check_in(&habit, today, today).unwrap());
    assert_eq!(store.daily_entries(today).unwrap().len(), 1);
    habit = store.life_board().unwrap().items.remove(0);
    assert_eq!(habit.check_in_summary(today).total_days, 1);

    assert!(!store.toggle_life_check_in(&habit, today, today).unwrap());
    habit = store.life_board().unwrap().items.remove(0);
    assert_eq!(habit.check_in_summary(today).total_days, 0);
    assert_eq!(
        store.daily_entries(today).unwrap().len(),
        1,
        "unchecking must keep the underlying daily record"
    );

    assert!(store.toggle_life_check_in(&habit, today, today).unwrap());
    habit = store.life_board().unwrap().items.remove(0);
    assert_eq!(
        habit.check_in_summary(today),
        CheckInSummary {
            streak_days: 1,
            total_days: 1,
            count: 1,
            minutes: None,
        }
    );
    assert_eq!(
        store.daily_entries(today).unwrap().len(),
        1,
        "rechecking must reuse the detached daily record"
    );

    let tomorrow = today.succ_opt().unwrap();
    assert!(matches!(
        store.toggle_life_check_in(&habit, tomorrow, today),
        Err(Error::Validation("Choose a date on or before today"))
    ));
}

#[test]
fn rechecking_a_day_restores_all_matching_minutes_and_counts_without_copying_entries() {
    let (_directory, mut store) = fixture();
    let today = NaiveDate::from_ymd_opt(2030, 4, 2).unwrap();
    let yesterday = today.pred_opt().unwrap();
    store.create_life_habit("Fixture A").unwrap();
    for minutes in [Some(12), None, Some(18)] {
        store
            .create_daily_entry(today, "Fixture A", minutes, today)
            .unwrap();
    }
    store
        .create_daily_entry(today, "Fixture B", Some(90), today)
        .unwrap();
    store
        .create_daily_entry(yesterday, "Fixture A", Some(60), today)
        .unwrap();
    let saved = store.daily_entries(today).unwrap();
    let original = store.life_board().unwrap().items.remove(0);
    assert_eq!(original.check_in_summary(today).minutes, Some(90));
    assert!(
        !store
            .toggle_life_check_in(&original, yesterday, today)
            .unwrap()
    );

    for _ in 0..2 {
        let checked = store.life_board().unwrap().items.remove(0);
        assert!(!store.toggle_life_check_in(&checked, today, today).unwrap());
        let unchecked = store.life_board().unwrap().items.remove(0);
        assert!(unchecked.check_in_days().is_empty());
        assert!(
            store
                .toggle_life_check_in(&unchecked, today, today)
                .unwrap()
        );
        let restored = store.life_board().unwrap().items.remove(0);
        assert_eq!(
            restored.check_in_summary(today),
            CheckInSummary {
                total_days: 1,
                streak_days: 1,
                count: 3,
                minutes: Some(30),
            }
        );
        assert_eq!(store.daily_entries(today).unwrap(), saved);
    }
}

#[test]
fn concurrent_habit_upgrade_accepts_completed_intermediate_versions() {
    let (directory, mut first) = fixture();
    let mut second = Connection::open(directory.path().join("force.sqlite3")).unwrap();
    first
        .connection
        .execute_batch(
            "DROP TABLE usage_segments; DROP TABLE usage_settings; DROP TABLE countdowns;
             DROP TABLE life_check_ins; DROP TABLE life_habits; PRAGMA user_version = 10;",
        )
        .unwrap();
    let version = |db: &Connection| {
        db.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(version(&second), 10);

    // The first opener can advance the schema before the second gets the lock.
    migrate_v10(&mut first.connection).unwrap();
    first.create_life_habit("Sample habit").unwrap();
    let saved = first.life_board().unwrap();
    let mut check = |current| {
        migrate_v10(&mut second).unwrap();
        assert_eq!(version(&second), current);
    };
    check(11);
    crate::countdown::migrate_v11(&mut first.connection).unwrap();
    check(12);
    crate::usage::migrate_v12(&mut first.connection).unwrap();
    check(13);
    assert_eq!(first.life_board().unwrap(), saved);
    first
        .connection
        .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    assert!(matches!(
        migrate_v10(&mut second),
        Err(Error::UnsupportedSchema)
    ));
}
