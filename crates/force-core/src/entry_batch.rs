//! A confirmed set of manually reviewed entries has one atomic commit.
//! Reuse the individual writer implementations and their validation.
use super::*;

pub enum EntryDraft {
    Record {
        title: String,
        tag_id: i64,
        intervals: Vec<RecordIntervalEdit>,
    },
    Plan(PlanDraft),
    Task {
        title: String,
        tag_id: i64,
    },
    Moment {
        content: String,
        occurred_at: i64,
    },
}

impl Store {
    /// Writes the confirmed entries together. On any error, nothing in the
    /// batch persists, so retrying a corrected selection cannot duplicate it.
    pub fn create_entries(&mut self, entries: &[EntryDraft], now: i64) -> Result<usize> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for entry in entries {
            match entry {
                EntryDraft::Record {
                    title,
                    tag_id,
                    intervals,
                } => {
                    record_edit::create_completed_record_in_transaction(
                        &transaction,
                        title,
                        *tag_id,
                        intervals,
                        now,
                    )?;
                }
                EntryDraft::Plan(draft) => {
                    agenda::create_plan_entry_in_transaction(&transaction, draft, now)?;
                }
                EntryDraft::Task { title, tag_id } => {
                    task::create_task_in_transaction(&transaction, title, *tag_id, now)?;
                }
                EntryDraft::Moment {
                    content,
                    occurred_at,
                } => {
                    moment::create_moment_in_transaction(&transaction, content, *occurred_at, now)?;
                }
            }
        }
        transaction.commit()?;
        Ok(entries.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn all_entry_types_roll_back_on_database_failure_and_retry_without_duplicates() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::open(directory.path().join("force.sqlite3")).unwrap();
        let tag = store
            .create_tag("Synthetic QA activity", TagKind::Focus)
            .unwrap();
        let now = 1_800_000_000;
        let prior = store
            .create_task("Existing synthetic task", tag.id, now - 300)
            .unwrap();
        let date = NaiveDate::from_ymd_opt(2027, 1, 16).unwrap();
        let rows = [
            EntryDraft::Record {
                title: "Synthetic record".into(),
                tag_id: tag.id,
                intervals: vec![RecordIntervalEdit {
                    start: now - 120,
                    end: now - 60,
                }],
            },
            EntryDraft::Plan(PlanDraft {
                task_id: None,
                title: "Synthetic plan".into(),
                tag_id: tag.id,
                day: date,
                start_minute: 600,
                end_minute: 660,
                note: String::new(),
            }),
            EntryDraft::Task {
                title: "Synthetic task".into(),
                tag_id: tag.id,
            },
            EntryDraft::Moment {
                content: "Synthetic moment".into(),
                occurred_at: now - 60,
            },
        ];
        let counts = |store: &Store| -> Vec<i64> {
            [
                "tasks",
                "sessions",
                "intervals",
                "agenda_entries",
                "moments",
            ]
            .iter()
            .map(|table| {
                store
                    .connection
                    .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                        row.get(0)
                    })
                    .unwrap()
            })
            .collect()
        };
        let before = counts(&store);
        store
            .connection
            .execute_batch(
                "CREATE TRIGGER reject_batch_moment BEFORE INSERT ON moments BEGIN
             SELECT RAISE(ABORT, 'synthetic failure'); END;",
            )
            .unwrap();
        assert!(store.create_entries(&rows, now).is_err());
        assert_eq!(counts(&store), before);
        assert_eq!(store.tasks(now).unwrap(), vec![prior.clone()]);
        store
            .connection
            .execute_batch("DROP TRIGGER reject_batch_moment;")
            .unwrap();
        assert_eq!(store.create_entries(&rows, now).unwrap(), 4);
        assert_eq!(
            counts(&store),
            vec![
                before[0] + 3,
                before[1] + 1,
                before[2] + 1,
                before[3] + 1,
                before[4] + 1
            ]
        );
    }
}
