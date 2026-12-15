//! Future-facing dates, kept separate from tasks, plans and measured time.

use chrono::{Datelike, NaiveDate, Utc};

use super::*;

pub const COUNTDOWN_TITLE_LIMIT: usize = 80;
pub const COUNTDOWN_NOTE_LIMIT: usize = 240;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Countdown {
    pub id: i64,
    pub title: String,
    pub target_date: NaiveDate,
    pub note: String,
    pub created_at: i64,
    pub updated_at: i64,
}

const SELECT_COUNTDOWN: &str =
    "SELECT id, title, target_date, note, created_at, updated_at FROM countdowns";

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS countdowns (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 80),
    target_date TEXT NOT NULL CHECK (length(target_date) = 10),
    note TEXT NOT NULL DEFAULT '' CHECK (length(note) <= 240),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL CHECK (updated_at >= created_at),
    deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
);
CREATE INDEX IF NOT EXISTS visible_countdowns ON countdowns(target_date, id) WHERE deleted = 0;
";

pub(super) fn migrate_v11(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
    match version {
        11 => {
            transaction.execute_batch(SCHEMA)?;
            transaction.prepare(SELECT_COUNTDOWN)?;
            transaction.pragma_update(None, "user_version", 12)?;
        }
        12..=SCHEMA_VERSION => (),
        _ => return Err(Error::UnsupportedSchema),
    }
    transaction.commit()?;
    Ok(())
}

impl Store {
    pub fn countdowns(&self) -> Result<Vec<Countdown>> {
        let mut statement = self.connection.prepare(&format!(
            "{SELECT_COUNTDOWN} WHERE deleted = 0 ORDER BY target_date, id"
        ))?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
            ))
        })?;
        rows.map(|row| {
            let (id, title, target_date, note, created_at, updated_at) = row?;
            Ok(Countdown {
                id,
                title,
                target_date: NaiveDate::parse_from_str(&target_date, "%Y-%m-%d")
                    .map_err(|_| Error::InvalidData)?,
                note,
                created_at,
                updated_at,
            })
        })
        .collect()
    }

    pub fn create_countdown(
        &mut self,
        title: &str,
        target_date: NaiveDate,
        note: &str,
        now: i64,
    ) -> Result<Countdown> {
        let title = valid_countdown_title(title)?;
        let note = valid_countdown_note(note)?;
        valid_countdown_date(target_date)?;
        valid_countdown_timestamp(now)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "INSERT INTO countdowns (title, target_date, note, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![title, target_date.to_string(), note, now],
        )?;
        let id = transaction.last_insert_rowid();
        let countdown = load_countdown(&transaction, id)?;
        transaction.commit()?;
        Ok(countdown)
    }

    pub fn update_countdown(
        &mut self,
        id: i64,
        title: &str,
        target_date: NaiveDate,
        note: &str,
        now: i64,
    ) -> Result<Countdown> {
        let title = valid_countdown_title(title)?;
        let note = valid_countdown_note(note)?;
        valid_countdown_date(target_date)?;
        valid_countdown_timestamp(now)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if transaction.execute(
            "UPDATE countdowns SET title = ?1, target_date = ?2, note = ?3, updated_at = MAX(updated_at, ?4) WHERE id = ?5 AND deleted = 0",
            params![title, target_date.to_string(), note, now, id],
        )? != 1
        {
            return Err(Error::NotFound);
        }
        let countdown = load_countdown(&transaction, id)?;
        transaction.commit()?;
        Ok(countdown)
    }

    pub fn delete_countdown(&mut self, id: i64) -> Result<()> {
        if self.connection.execute(
            "UPDATE countdowns SET deleted = 1 WHERE id = ?1 AND deleted = 0",
            [id],
        )? != 1
        {
            return Err(Error::NotFound);
        }
        Ok(())
    }
}

fn load_countdown(connection: &Connection, id: i64) -> Result<Countdown> {
    let (id, title, target_date, note, created_at, updated_at) = connection.query_row(
        &format!("{SELECT_COUNTDOWN} WHERE id = ?1 AND deleted = 0"),
        [id],
        |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
            ))
        },
    )?;
    Ok(Countdown {
        id,
        title,
        target_date: NaiveDate::parse_from_str(&target_date, "%Y-%m-%d")
            .map_err(|_| Error::InvalidData)?,
        note,
        created_at,
        updated_at,
    })
}

fn valid_countdown_title(value: &str) -> Result<&str> {
    let title = valid_text(
        value,
        COUNTDOWN_TITLE_LIMIT,
        "Enter a countdown title of 1–80 characters",
    )?;
    if title.chars().any(char::is_control) {
        return Err(Error::Validation(
            "Enter a countdown title of 1–80 characters",
        ));
    }
    Ok(title)
}

fn valid_countdown_note(value: &str) -> Result<&str> {
    let note = value.trim();
    if note.chars().count() > COUNTDOWN_NOTE_LIMIT || note.contains('\0') {
        return Err(Error::Validation(
            "Enter an optional note of up to 240 characters",
        ));
    }
    Ok(note)
}

fn valid_countdown_date(value: NaiveDate) -> Result<()> {
    if !(1..=9999).contains(&value.year()) {
        return Err(Error::Validation("Enter a valid target date"));
    }
    Ok(())
}

fn valid_countdown_timestamp(timestamp: i64) -> Result<()> {
    if DateTime::<Utc>::from_timestamp(timestamp, 0).is_none() {
        return Err(Error::Validation("Enter a valid countdown time"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    fn now() -> i64 {
        DateTime::parse_from_rfc3339("2026-12-15T04:00:00Z")
            .unwrap()
            .timestamp()
    }

    #[test]
    fn countdowns_round_trip_sorted_updated_and_deleted() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("force.sqlite3");
        let mut store = Store::open(&path).unwrap();
        let exam = store
            .create_countdown("示例考试（预计）", date(2027, 7, 10), "记得报名", now())
            .unwrap();
        let latest = store
            .create_countdown("示例答辩（预计）", date(2027, 8, 24), "", now())
            .unwrap();
        let earlier = store
            .create_countdown("示例旅行（预计）", date(2027, 6, 18), "", now())
            .unwrap();
        assert_eq!(
            store
                .countdowns()
                .unwrap()
                .iter()
                .map(|item| item.id)
                .collect::<Vec<_>>(),
            vec![earlier.id, exam.id, latest.id]
        );
        let updated = store
            .update_countdown(exam.id, "示例考试", date(2027, 7, 11), "已报名", now() + 10)
            .unwrap();
        assert_eq!(updated.title, "示例考试");
        assert_eq!(updated.target_date, date(2027, 7, 11));
        assert_eq!(updated.note, "已报名");
        assert_eq!(updated.updated_at, now() + 10);
        store.delete_countdown(earlier.id).unwrap();
        assert_eq!(
            store
                .countdowns()
                .unwrap()
                .iter()
                .map(|item| item.id)
                .collect::<Vec<_>>(),
            vec![exam.id, latest.id]
        );
        assert!(matches!(
            store.update_countdown(earlier.id, "x", date(2027, 1, 1), "", now()),
            Err(Error::NotFound)
        ));
        drop(store);
        let reopened = Store::open(&path).unwrap();
        let items = reopened.countdowns().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].note, "已报名");
    }

    #[test]
    fn countdown_validation_rejects_empty_titles_and_overlong_notes() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::open(directory.path().join("force.sqlite3")).unwrap();
        let target = date(2027, 7, 10);
        assert!(matches!(
            store.create_countdown("   ", target, "", now()),
            Err(Error::Validation(_))
        ));
        assert!(matches!(
            store.create_countdown(&"x".repeat(COUNTDOWN_TITLE_LIMIT + 1), target, "", now()),
            Err(Error::Validation(_))
        ));
        assert!(matches!(
            store.create_countdown("考试", target, &"x".repeat(COUNTDOWN_NOTE_LIMIT + 1), now()),
            Err(Error::Validation(_))
        ));
        assert!(store.countdowns().unwrap().is_empty());
    }

    #[test]
    fn v11_migration_adds_countdowns_without_touching_existing_data() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("force.sqlite3");
        let mut store = Store::open(&path).unwrap();
        store
            .create_countdown("保留", date(2027, 7, 10), "", now())
            .unwrap();
        drop(store);
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection
            .execute_batch("DROP TABLE countdowns; PRAGMA user_version = 11;")
            .unwrap();
        drop(connection);

        let mut migrated = Store::open(&path).unwrap();
        assert!(migrated.countdowns().unwrap().is_empty());
        migrated
            .create_countdown("新表", date(2027, 7, 10), "", now())
            .unwrap();
        assert_eq!(migrated.countdowns().unwrap()[0].title, "新表");
        assert_eq!(migrated.tags().unwrap().len(), 4);
    }
}
