//! Optional local computer-use tracking: app/window time segments and settings.
//!
//! Tracking is disabled by default. The store only receives metadata supplied by
//! the caller; nothing in this module reads the screen, keyboard or OS APIs.
//! Timestamps are Unix seconds.

use super::*;

const USAGE_APP_ID_LIMIT: usize = 200;
const USAGE_APP_NAME_LIMIT: usize = 200;
const USAGE_WINDOW_TITLE_LIMIT: usize = 500;
const USAGE_IDLE_SECONDS_MIN: i64 = 30;
const USAGE_IDLE_SECONDS_MAX: i64 = 3600;
const DEFAULT_USAGE_IDLE_SECONDS: i64 = 300;

const USAGE_APP_ID_MESSAGE: &str = "Enter an app identifier of 1–200 characters on one line";
const USAGE_APP_NAME_MESSAGE: &str = "Enter an app name of 1–200 characters on one line";
const USAGE_WINDOW_TITLE_MESSAGE: &str = "Enter a window title of up to 500 characters on one line";
const USAGE_IDLE_MESSAGE: &str = "Idle time must be between 30 and 3600 seconds";
const USAGE_TIME_MESSAGE: &str = "Usage times must be non-negative";
const USAGE_END_BEFORE_START_MESSAGE: &str = "A usage segment cannot end before it starts";
const USAGE_RANGE_MESSAGE: &str = "The end cannot be before the start";

const SELECT_USAGE_SEGMENT: &str =
    "SELECT id, app_id, app_name, window_title, started_at, ended_at FROM usage_segments";
const SELECT_USAGE_SETTINGS: &str = "SELECT enabled, idle_seconds FROM usage_settings WHERE id = 1";

/// Privacy-first tracking preferences. Tracking starts disabled.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UsageSettings {
    pub enabled: bool,
    pub idle_seconds: i64,
}

impl Default for UsageSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            idle_seconds: DEFAULT_USAGE_IDLE_SECONDS,
        }
    }
}

/// One app/window stretch, clipped by callers through
/// [`Store::usage_overview`]. `ended_at` is at least `started_at`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsageSegment {
    pub id: i64,
    pub app_id: String,
    pub app_name: String,
    pub window_title: String,
    pub started_at: i64,
    pub ended_at: i64,
}

/// Total clipped seconds for one `(app_id, app_name)` pair.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsageAppTotal {
    pub app_id: String,
    pub app_name: String,
    pub seconds: i64,
}

/// Total clipped seconds for one `(app_id, app_name, window_title)` window.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsageWindowTotal {
    pub app_id: String,
    pub app_name: String,
    pub window_title: String,
    pub seconds: i64,
}

/// Snapshot of usage inside a half-open `[start, end)` range. Rows only include
/// positive clipped time; `total_seconds` is the sum of those clipped seconds.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct UsageOverview {
    pub total_seconds: i64,
    pub apps: Vec<UsageAppTotal>,
    pub windows: Vec<UsageWindowTotal>,
}

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS usage_segments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    app_id TEXT NOT NULL,
    app_name TEXT NOT NULL,
    window_title TEXT NOT NULL DEFAULT '',
    started_at INTEGER NOT NULL,
    ended_at INTEGER NOT NULL,
    CHECK(ended_at >= started_at)
);
CREATE INDEX IF NOT EXISTS usage_segments_time_window ON usage_segments(started_at, ended_at);
CREATE TABLE IF NOT EXISTS usage_settings (
    id INTEGER PRIMARY KEY CHECK(id = 1),
    enabled INTEGER NOT NULL DEFAULT 0 CHECK(enabled IN (0, 1)),
    idle_seconds INTEGER NOT NULL DEFAULT 300 CHECK(idle_seconds BETWEEN 30 AND 3600)
);
INSERT OR IGNORE INTO usage_settings (id, enabled, idle_seconds) VALUES (1, 0, 300);
";

pub(super) fn migrate_v12(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
    match version {
        12 => {
            transaction.execute_batch(SCHEMA)?;
            // Verify the new tables are usable before advancing the version.
            transaction.prepare(SELECT_USAGE_SEGMENT)?;
            load_usage_settings(&transaction)?;
            transaction.pragma_update(None, "user_version", 13)?;
        }
        13..=SCHEMA_VERSION => (),
        _ => return Err(Error::UnsupportedSchema),
    }
    transaction.commit()?;
    Ok(())
}

impl Store {
    pub fn usage_settings(&self) -> Result<UsageSettings> {
        load_usage_settings(&self.connection)
    }

    pub fn set_usage_enabled(&mut self, enabled: bool) -> Result<()> {
        let transaction = self.connection.transaction()?;
        if transaction.execute(
            "UPDATE usage_settings SET enabled = ?1 WHERE id = 1",
            [enabled],
        )? != 1
        {
            return Err(Error::InvalidData);
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn set_usage_idle_seconds(&mut self, seconds: i64) -> Result<()> {
        if !(USAGE_IDLE_SECONDS_MIN..=USAGE_IDLE_SECONDS_MAX).contains(&seconds) {
            return Err(Error::Validation(USAGE_IDLE_MESSAGE));
        }
        let transaction = self.connection.transaction()?;
        if transaction.execute(
            "UPDATE usage_settings SET idle_seconds = ?1 WHERE id = 1",
            [seconds],
        )? != 1
        {
            return Err(Error::InvalidData);
        }
        transaction.commit()?;
        Ok(())
    }

    /// Starts a zero-length segment at `started_at` and returns its id.
    ///
    /// App id, app name and window title are trimmed. The app id and app name
    /// must be non-empty; the window title may be empty. Control characters are
    /// rejected, and lengths are limited to 200/200/500 characters.
    pub fn start_usage_segment(
        &mut self,
        app_id: &str,
        app_name: &str,
        window_title: &str,
        started_at: i64,
    ) -> Result<i64> {
        let app_id = clean_usage_text(app_id, USAGE_APP_ID_LIMIT, false, USAGE_APP_ID_MESSAGE)?;
        let app_name = clean_usage_text(
            app_name,
            USAGE_APP_NAME_LIMIT,
            false,
            USAGE_APP_NAME_MESSAGE,
        )?;
        let window_title = clean_usage_text(
            window_title,
            USAGE_WINDOW_TITLE_LIMIT,
            true,
            USAGE_WINDOW_TITLE_MESSAGE,
        )?;
        validate_usage_timestamp(started_at)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "INSERT INTO usage_segments (app_id, app_name, window_title, started_at, ended_at)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            params![app_id, app_name, window_title, started_at],
        )?;
        let id = transaction.last_insert_rowid();
        transaction.commit()?;
        Ok(id)
    }

    /// Moves a segment's end to `ended_at`, never backwards.
    ///
    /// `ended_at` earlier than `started_at` is rejected; an `ended_at` between
    /// `started_at` and the stored end leaves the stored (larger) end untouched.
    /// A missing id returns [`Error::NotFound`].
    pub fn extend_usage_segment(&mut self, id: i64, ended_at: i64) -> Result<()> {
        reach_usage_segment(&mut self.connection, id, ended_at)
    }

    /// Finishes a segment. It shares [`Store::extend_usage_segment`]'s monotonic
    /// clamping and validation: an earlier timestamp never shrinks the segment.
    pub fn finish_usage_segment(&mut self, id: i64, ended_at: i64) -> Result<()> {
        reach_usage_segment(&mut self.connection, id, ended_at)
    }

    /// Aggregates usage clipped to the half-open range `[start, end)`.
    ///
    /// Each segment contributes
    /// `max(0, min(ended_at, end) - max(started_at, start))` seconds. Only
    /// positive contributions are listed. Apps are grouped by
    /// `(app_id, app_name)` and windows by `(app_id, app_name, window_title)`;
    /// both are ordered by seconds descending, then app name, app id and (for
    /// windows) window title ascending. `total_seconds` sums the clipped time.
    /// An empty range returns an empty overview; a reversed range or negative
    /// timestamp returns [`Error::Validation`].
    pub fn usage_overview(&self, start: i64, end: i64) -> Result<UsageOverview> {
        if start < 0 || end < 0 {
            return Err(Error::Validation(USAGE_TIME_MESSAGE));
        }
        if end < start {
            return Err(Error::Validation(USAGE_RANGE_MESSAGE));
        }
        if end == start {
            return Ok(UsageOverview::default());
        }

        let apps = {
            let mut statement = self.connection.prepare(
                "SELECT app_id, app_name,
                        SUM(MIN(ended_at, ?2) - MAX(started_at, ?1)) AS seconds
                 FROM usage_segments
                 WHERE started_at < ?2 AND ended_at > ?1
                   AND MIN(ended_at, ?2) > MAX(started_at, ?1)
                 GROUP BY app_id, app_name
                 ORDER BY seconds DESC, app_name COLLATE BINARY ASC, app_id COLLATE BINARY ASC",
            )?;
            statement
                .query_map(params![start, end], |row| {
                    Ok(UsageAppTotal {
                        app_id: row.get(0)?,
                        app_name: row.get(1)?,
                        seconds: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };
        let windows = {
            let mut statement = self.connection.prepare(
                "SELECT app_id, app_name, window_title,
                        SUM(MIN(ended_at, ?2) - MAX(started_at, ?1)) AS seconds
                 FROM usage_segments
                 WHERE started_at < ?2 AND ended_at > ?1
                   AND MIN(ended_at, ?2) > MAX(started_at, ?1)
                 GROUP BY app_id, app_name, window_title
                 ORDER BY seconds DESC, app_name COLLATE BINARY ASC, app_id COLLATE BINARY ASC,
                          window_title COLLATE BINARY ASC",
            )?;
            statement
                .query_map(params![start, end], |row| {
                    Ok(UsageWindowTotal {
                        app_id: row.get(0)?,
                        app_name: row.get(1)?,
                        window_title: row.get(2)?,
                        seconds: row.get(3)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };

        let total_seconds = apps.iter().try_fold(0i64, |total, app| {
            total.checked_add(app.seconds).ok_or(Error::InvalidData)
        })?;
        Ok(UsageOverview {
            total_seconds,
            apps,
            windows,
        })
    }

    /// Includes history outside the dashboard's date ranges and zero-length rows.
    pub fn has_usage_history(&self) -> Result<bool> {
        Ok(self
            .connection
            .query_row("SELECT EXISTS(SELECT 1 FROM usage_segments)", [], |row| {
                row.get(0)
            })?)
    }

    /// Deletes every recorded segment while preserving tracking preferences.
    pub fn clear_usage_history(&mut self) -> Result<()> {
        self.connection.execute("DELETE FROM usage_segments", [])?;
        Ok(())
    }

    /// Raw segments overlapping the half-open range `[start, end)`, ordered by
    /// `(started_at, id)`. Rows are not clipped: callers compute their own
    /// overlap so a timeline can keep the original segment boundaries. A
    /// zero-length segment never overlaps. An empty range returns no rows; a
    /// reversed range or negative timestamp returns [`Error::Validation`].
    pub fn usage_segments_overlapping(&self, start: i64, end: i64) -> Result<Vec<UsageSegment>> {
        if start < 0 || end < 0 {
            return Err(Error::Validation(USAGE_TIME_MESSAGE));
        }
        if end < start {
            return Err(Error::Validation(USAGE_RANGE_MESSAGE));
        }
        if end == start {
            return Ok(Vec::new());
        }
        let mut statement = self.connection.prepare(&format!(
            "{SELECT_USAGE_SEGMENT} WHERE started_at < ?2 AND ended_at > ?1 \
             AND ended_at > started_at \
             ORDER BY started_at, id"
        ))?;
        statement
            .query_map(params![start, end], read_usage_segment)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(Error::from)
    }

    /// Every stored segment, ordered by `(started_at, id)`.
    pub fn usage_segments(&self) -> Result<Vec<UsageSegment>> {
        let mut statement = self
            .connection
            .prepare(&format!("{SELECT_USAGE_SEGMENT} ORDER BY started_at, id"))?;
        statement
            .query_map([], read_usage_segment)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(Error::from)
    }
}

fn load_usage_settings(connection: &Connection) -> Result<UsageSettings> {
    let (enabled, idle_seconds) = connection
        .query_row(SELECT_USAGE_SETTINGS, [], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })
        .optional()?
        .ok_or(Error::InvalidData)?;
    let enabled = match enabled {
        0 => false,
        1 => true,
        _ => return Err(Error::InvalidData),
    };
    if !(USAGE_IDLE_SECONDS_MIN..=USAGE_IDLE_SECONDS_MAX).contains(&idle_seconds) {
        return Err(Error::InvalidData);
    }
    Ok(UsageSettings {
        enabled,
        idle_seconds,
    })
}

fn clean_usage_text<'a>(
    value: &'a str,
    limit: usize,
    allow_empty: bool,
    message: &'static str,
) -> Result<&'a str> {
    let value = value.trim();
    if (!allow_empty && value.is_empty())
        || value.chars().count() > limit
        || value.chars().any(char::is_control)
    {
        return Err(Error::Validation(message));
    }
    Ok(value)
}

fn validate_usage_timestamp(value: i64) -> Result<()> {
    if value < 0 {
        return Err(Error::Validation(USAGE_TIME_MESSAGE));
    }
    Ok(())
}

fn reach_usage_segment(connection: &mut Connection, id: i64, ended_at: i64) -> Result<()> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (started_at, current_end) = transaction
        .query_row(
            "SELECT started_at, ended_at FROM usage_segments WHERE id = ?1",
            [id],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?
        .ok_or(Error::NotFound)?;
    validate_usage_timestamp(ended_at)?;
    if ended_at < started_at {
        return Err(Error::Validation(USAGE_END_BEFORE_START_MESSAGE));
    }
    if ended_at > current_end {
        transaction.execute(
            "UPDATE usage_segments SET ended_at = ?1 WHERE id = ?2",
            params![ended_at, id],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

fn read_usage_segment(row: &rusqlite::Row<'_>) -> rusqlite::Result<UsageSegment> {
    Ok(UsageSegment {
        id: row.get(0)?,
        app_id: row.get(1)?,
        app_name: row.get(2)?,
        window_title: row.get(3)?,
        started_at: row.get(4)?,
        ended_at: row.get(5)?,
    })
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;

    fn path_in(directory: &tempfile::TempDir) -> std::path::PathBuf {
        directory.path().join("force.sqlite3")
    }

    fn open(directory: &tempfile::TempDir) -> Store {
        Store::open(path_in(directory)).unwrap()
    }

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    fn add(
        store: &mut Store,
        app_id: &str,
        app_name: &str,
        window_title: &str,
        started_at: i64,
        ended_at: i64,
    ) -> i64 {
        let id = store
            .start_usage_segment(app_id, app_name, window_title, started_at)
            .unwrap();
        store.finish_usage_segment(id, ended_at).unwrap();
        id
    }

    fn app(app_id: &str, app_name: &str, seconds: i64) -> UsageAppTotal {
        UsageAppTotal {
            app_id: app_id.into(),
            app_name: app_name.into(),
            seconds,
        }
    }

    fn window(app_id: &str, app_name: &str, window_title: &str, seconds: i64) -> UsageWindowTotal {
        UsageWindowTotal {
            app_id: app_id.into(),
            app_name: app_name.into(),
            window_title: window_title.into(),
            seconds,
        }
    }

    #[test]
    fn usage_settings_default_to_disabled_and_round_trip() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = open(&directory);
        assert_eq!(
            store.usage_settings().unwrap(),
            UsageSettings {
                enabled: false,
                idle_seconds: 300,
            }
        );
        assert_eq!(
            UsageSettings::default(),
            UsageSettings {
                enabled: false,
                idle_seconds: 300,
            }
        );
        let (id, enabled, idle_seconds): (i64, i64, i64) = store
            .connection
            .query_row(
                "SELECT id, enabled, idle_seconds FROM usage_settings",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!((id, enabled, idle_seconds), (1, 0, 300));

        store.set_usage_enabled(true).unwrap();
        assert_eq!(
            store.usage_settings().unwrap(),
            UsageSettings {
                enabled: true,
                idle_seconds: 300,
            }
        );
        store.set_usage_idle_seconds(45).unwrap();
        assert_eq!(
            store.usage_settings().unwrap(),
            UsageSettings {
                enabled: true,
                idle_seconds: 45,
            }
        );
        store.set_usage_enabled(false).unwrap();
        assert_eq!(
            store.usage_settings().unwrap(),
            UsageSettings {
                enabled: false,
                idle_seconds: 45,
            }
        );
        drop(store);
        let reopened = Store::open(path_in(&directory)).unwrap();
        assert_eq!(
            reopened.usage_settings().unwrap(),
            UsageSettings {
                enabled: false,
                idle_seconds: 45,
            }
        );
    }

    #[test]
    fn usage_segments_start_extend_finish_clamp_and_reopen() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = open(&directory);
        let first = store
            .start_usage_segment("com.example.editor", "Editor", "Draft — Day 1", 1_000)
            .unwrap();
        assert_eq!(
            store.usage_segments().unwrap(),
            vec![UsageSegment {
                id: first,
                app_id: "com.example.editor".into(),
                app_name: "Editor".into(),
                window_title: "Draft — Day 1".into(),
                started_at: 1_000,
                ended_at: 1_000,
            }]
        );

        store.extend_usage_segment(first, 1_060).unwrap();
        store.extend_usage_segment(first, 1_050).unwrap();
        store.extend_usage_segment(first, 1_060).unwrap();
        assert_eq!(store.usage_segments().unwrap()[0].ended_at, 1_060);
        store.finish_usage_segment(first, 1_100).unwrap();
        store.finish_usage_segment(first, 1_080).unwrap();
        assert_eq!(store.usage_segments().unwrap()[0].ended_at, 1_100);

        let second = store
            .start_usage_segment("com.example.browser", "Browser", "", 500)
            .unwrap();
        store.finish_usage_segment(second, 500).unwrap();
        let third = store
            .start_usage_segment("com.example.clock", "Clock", "   ", 1_500)
            .unwrap();
        let expected = vec![
            UsageSegment {
                id: second,
                app_id: "com.example.browser".into(),
                app_name: "Browser".into(),
                window_title: String::new(),
                started_at: 500,
                ended_at: 500,
            },
            UsageSegment {
                id: first,
                app_id: "com.example.editor".into(),
                app_name: "Editor".into(),
                window_title: "Draft — Day 1".into(),
                started_at: 1_000,
                ended_at: 1_100,
            },
            UsageSegment {
                id: third,
                app_id: "com.example.clock".into(),
                app_name: "Clock".into(),
                window_title: String::new(),
                started_at: 1_500,
                ended_at: 1_500,
            },
        ];
        assert_eq!(store.usage_segments().unwrap(), expected);
        drop(store);

        let reopened = Store::open(path_in(&directory)).unwrap();
        assert_eq!(reopened.usage_segments().unwrap(), expected);
        assert_eq!(
            reopened.usage_settings().unwrap(),
            UsageSettings {
                enabled: false,
                idle_seconds: 300,
            }
        );
    }

    #[test]
    fn usage_overview_clips_segments_to_half_open_ranges() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = open(&directory);
        // Alpha / "Alpha Home": [100, 200)
        add(&mut store, "com.alpha", "Alpha", "Alpha Home", 100, 200);
        // Alpha / "Alpha Docs": [150, 260)
        add(&mut store, "com.alpha", "Alpha", "Alpha Docs", 150, 260);
        // Beta / "": [200, 400)
        add(&mut store, "com.beta", "Beta", "", 200, 400);
        // Same app_id with another display name: [300, 350)
        add(
            &mut store,
            "com.alpha",
            "Alpha Legacy",
            "Alpha Home",
            300,
            350,
        );

        let full = store.usage_overview(0, 1_000).unwrap();
        assert_eq!(full.total_seconds, 460);
        assert_eq!(
            full.apps,
            vec![
                app("com.alpha", "Alpha", 210),
                app("com.beta", "Beta", 200),
                app("com.alpha", "Alpha Legacy", 50),
            ]
        );
        assert_eq!(
            full.windows,
            vec![
                window("com.beta", "Beta", "", 200),
                window("com.alpha", "Alpha", "Alpha Docs", 110),
                window("com.alpha", "Alpha", "Alpha Home", 100),
                window("com.alpha", "Alpha Legacy", "Alpha Home", 50),
            ]
        );
        assert_eq!(
            full.apps.iter().map(|row| row.seconds).sum::<i64>(),
            full.total_seconds
        );
        assert_eq!(
            full.windows.iter().map(|row| row.seconds).sum::<i64>(),
            full.total_seconds
        );

        // Segments that only touch the range boundaries contribute nothing.
        assert_eq!(
            store.usage_overview(0, 100).unwrap(),
            UsageOverview::default()
        );
        assert_eq!(
            store.usage_overview(50, 100).unwrap(),
            UsageOverview::default()
        );
        assert_eq!(
            store.usage_overview(400, 500).unwrap(),
            UsageOverview::default()
        );
        assert_eq!(
            store.usage_overview(200, 200).unwrap(),
            UsageOverview::default()
        );

        let middle = store.usage_overview(200, 300).unwrap();
        assert_eq!(middle.total_seconds, 160);
        assert_eq!(
            middle.apps,
            vec![app("com.beta", "Beta", 100), app("com.alpha", "Alpha", 60)]
        );
        assert_eq!(
            middle.windows,
            vec![
                window("com.beta", "Beta", "", 100),
                window("com.alpha", "Alpha", "Alpha Docs", 60),
            ]
        );

        // Every segment crossing a boundary is clipped on both sides.
        let crossing = store.usage_overview(180, 220).unwrap();
        assert_eq!(crossing.total_seconds, 20 + 40 + 20);
        assert_eq!(
            crossing.apps,
            vec![app("com.alpha", "Alpha", 60), app("com.beta", "Beta", 20)]
        );
        assert_eq!(
            crossing.windows,
            vec![
                window("com.alpha", "Alpha", "Alpha Docs", 40),
                window("com.alpha", "Alpha", "Alpha Home", 20),
                window("com.beta", "Beta", "", 20),
            ]
        );

        assert!(matches!(
            store.usage_overview(200, 199),
            Err(Error::Validation(_))
        ));
        assert!(matches!(
            store.usage_overview(-1, 200),
            Err(Error::Validation(_))
        ));
    }

    #[test]
    fn usage_segments_overlapping_returns_raw_rows_and_validates_ranges() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = open(&directory);
        let first = add(&mut store, "com.alpha", "Alpha", "Alpha Home", 100, 200);
        let second = add(&mut store, "com.beta", "Beta", "", 200, 400);
        add(&mut store, "com.gamma", "Gamma", "Zero", 250, 250);
        let fourth = add(&mut store, "com.alpha", "Alpha", "Alpha Docs", 150, 260);

        // Only rows with a positive overlap are returned, and they keep their
        // original boundaries instead of being clipped to the query range.
        let rows = store.usage_segments_overlapping(180, 220).unwrap();
        assert_eq!(
            rows.iter().map(|row| row.id).collect::<Vec<_>>(),
            vec![first, fourth, second]
        );
        assert_eq!(
            rows,
            vec![
                UsageSegment {
                    id: first,
                    app_id: "com.alpha".into(),
                    app_name: "Alpha".into(),
                    window_title: "Alpha Home".into(),
                    started_at: 100,
                    ended_at: 200,
                },
                UsageSegment {
                    id: fourth,
                    app_id: "com.alpha".into(),
                    app_name: "Alpha".into(),
                    window_title: "Alpha Docs".into(),
                    started_at: 150,
                    ended_at: 260,
                },
                UsageSegment {
                    id: second,
                    app_id: "com.beta".into(),
                    app_name: "Beta".into(),
                    window_title: "".into(),
                    started_at: 200,
                    ended_at: 400,
                },
            ]
        );

        // Touching a boundary is not an overlap; zero-length rows never match.
        assert!(store.usage_segments_overlapping(0, 100).unwrap().is_empty());
        assert!(
            store
                .usage_segments_overlapping(400, 500)
                .unwrap()
                .is_empty()
        );
        assert!(
            store
                .usage_segments_overlapping(200, 200)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            store
                .usage_segments_overlapping(250, 251)
                .unwrap()
                .iter()
                .map(|row| row.id)
                .collect::<Vec<_>>(),
            vec![fourth, second]
        );
        assert_eq!(
            store
                .usage_segments_overlapping(0, 1_000)
                .unwrap()
                .iter()
                .map(|row| row.id)
                .collect::<Vec<_>>(),
            vec![first, fourth, second]
        );

        // Clipping the raw rows reproduces the overview total and only lists
        // positive contributions.
        for (start, end) in [(0, 1_000), (180, 220), (0, 100), (200, 300)] {
            let clipped: i64 = store
                .usage_segments_overlapping(start, end)
                .unwrap()
                .iter()
                .map(|row| (row.ended_at.min(end) - row.started_at.max(start)).max(0))
                .sum();
            assert_eq!(
                clipped,
                store.usage_overview(start, end).unwrap().total_seconds
            );
        }

        assert!(matches!(
            store.usage_segments_overlapping(200, 199),
            Err(Error::Validation(_))
        ));
        assert!(matches!(
            store.usage_segments_overlapping(-1, 200),
            Err(Error::Validation(_))
        ));
        assert!(matches!(
            store.usage_segments_overlapping(100, -1),
            Err(Error::Validation(_))
        ));
    }

    #[test]
    fn usage_overview_sorts_by_seconds_then_name_and_id() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = open(&directory);
        add(&mut store, "z.app", "Zeta", "Zeta One", 0, 60);
        add(&mut store, "a.app", "Alpha", "Alpha One", 100, 160);
        add(&mut store, "m.app", "Mid", "Mid One", 200, 320);
        add(&mut store, "a.app", "Alpha", "Alpha Two", 400, 460);
        add(&mut store, "b.app", "Beta", "", 500, 560);
        // These start exactly at 600, so the [0, 600) range excludes them.
        add(&mut store, "same-b", "Same", "Same Window", 600, 620);
        add(&mut store, "same-a", "Same", "Same Window", 700, 720);

        let overview = store.usage_overview(0, 600).unwrap();
        assert_eq!(overview.total_seconds, 120 + 120 + 60 + 60);
        assert_eq!(
            overview.apps,
            vec![
                app("a.app", "Alpha", 120),
                app("m.app", "Mid", 120),
                app("b.app", "Beta", 60),
                app("z.app", "Zeta", 60),
            ]
        );
        assert_eq!(
            overview.windows,
            vec![
                window("m.app", "Mid", "Mid One", 120),
                window("a.app", "Alpha", "Alpha One", 60),
                window("a.app", "Alpha", "Alpha Two", 60),
                window("b.app", "Beta", "", 60),
                window("z.app", "Zeta", "Zeta One", 60),
            ]
        );

        // One app name across two ids: app_id ascending breaks the tie.
        let tied = store.usage_overview(600, 800).unwrap();
        assert_eq!(tied.total_seconds, 40);
        assert_eq!(
            tied.apps,
            vec![app("same-a", "Same", 20), app("same-b", "Same", 20)]
        );
        assert_eq!(
            tied.windows,
            vec![
                window("same-a", "Same", "Same Window", 20),
                window("same-b", "Same", "Same Window", 20),
            ]
        );
    }

    #[test]
    fn clear_usage_history_keeps_settings_and_does_not_reuse_ids() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = open(&directory);
        store.set_usage_enabled(true).unwrap();
        store.set_usage_idle_seconds(120).unwrap();
        assert!(!store.has_usage_history().unwrap());
        let first = add(&mut store, "com.alpha", "Alpha", "Alpha Home", 100, 200);
        assert!(store.has_usage_history().unwrap());
        let second = add(&mut store, "com.beta", "Beta", "", 200, 300);
        assert_eq!(store.usage_segments().unwrap().len(), 2);

        store.clear_usage_history().unwrap();
        assert!(!store.has_usage_history().unwrap());
        assert!(store.usage_segments().unwrap().is_empty());
        assert_eq!(
            store.usage_settings().unwrap(),
            UsageSettings {
                enabled: true,
                idle_seconds: 120,
            }
        );
        assert_eq!(
            store.usage_overview(0, 1_000).unwrap(),
            UsageOverview::default()
        );

        let third = store
            .start_usage_segment("com.gamma", "Gamma", "Gamma Home", 1_000)
            .unwrap();
        assert!(third > second && third > first);
        assert!(store.has_usage_history().unwrap());
        drop(store);

        let reopened = Store::open(path_in(&directory)).unwrap();
        assert_eq!(
            reopened.usage_settings().unwrap(),
            UsageSettings {
                enabled: true,
                idle_seconds: 120,
            }
        );
        assert_eq!(
            reopened
                .usage_segments()
                .unwrap()
                .iter()
                .map(|segment| segment.id)
                .collect::<Vec<_>>(),
            vec![third]
        );
    }

    #[test]
    fn usage_segments_trim_and_validate_text_limits_and_timestamps() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = open(&directory);

        let max_id = "i".repeat(200);
        let max_name = "n".repeat(200);
        let max_title = "t".repeat(500);
        let padded_id = format!("  {max_id}  ");
        let padded_name = format!("  {max_name}  ");
        let padded_title = format!("  {max_title}  ");
        let first = store
            .start_usage_segment(&padded_id, &padded_name, &padded_title, 0)
            .unwrap();
        store.finish_usage_segment(first, 0).unwrap();
        let stored = &store.usage_segments().unwrap()[0];
        assert_eq!(stored.app_id, max_id);
        assert_eq!(stored.app_name, max_name);
        assert_eq!(stored.window_title, max_title);
        assert_eq!(stored.started_at, 0);

        // Leading/trailing whitespace (including tabs and newlines) is trimmed;
        // control characters inside the stored value are rejected.
        let second = store
            .start_usage_segment("  com.example  ", "  Example  ", " \n\tTitle\n\t ", 10)
            .unwrap();
        assert_eq!(
            store.usage_segments().unwrap()[1],
            UsageSegment {
                id: second,
                app_id: "com.example".into(),
                app_name: "Example".into(),
                window_title: "Title".into(),
                started_at: 10,
                ended_at: 10,
            }
        );

        let long_id = "i".repeat(201);
        let long_name = "n".repeat(201);
        let long_title = "t".repeat(501);
        let invalid = [
            ("", "App", "", 20),
            ("   ", "App", "", 20),
            ("com.app", "", "", 20),
            ("com.app", "   ", "", 20),
            ("com.app", "  \t\n ", "", 20),
            ("com.app", "App\0Name", "", 20),
            ("com.app\0", "App", "", 20),
            ("com.app", "App\u{0007}", "", 20),
            ("com.app", "App", "Title\0Break", 20),
            ("com.app", "App", "Title\nBreak", 20),
        ];
        for (app_id, app_name, window_title, started_at) in invalid {
            assert!(
                matches!(
                    store.start_usage_segment(app_id, app_name, window_title, started_at),
                    Err(Error::Validation(_))
                ),
                "expected invalid segment ({app_id:?}, {app_name:?}, {window_title:?}) to be rejected"
            );
        }
        assert!(matches!(
            store.start_usage_segment(&long_id, "App", "", 20),
            Err(Error::Validation(_))
        ));
        assert!(matches!(
            store.start_usage_segment("com.app", &long_name, "", 20),
            Err(Error::Validation(_))
        ));
        assert!(matches!(
            store.start_usage_segment("com.app", "App", &long_title, 20),
            Err(Error::Validation(_))
        ));
        assert!(matches!(
            store.start_usage_segment("com.app", "App", "", -1),
            Err(Error::Validation(_))
        ));

        // Limits count characters, not UTF-8 bytes.
        let chinese_id = "应".repeat(200);
        let chinese_name = "用".repeat(200);
        let chinese_title = "窗".repeat(500);
        let third = store
            .start_usage_segment(&chinese_id, &chinese_name, &chinese_title, 20)
            .unwrap();
        assert!(matches!(
            store.start_usage_segment(&"应".repeat(201), "App", "", 20),
            Err(Error::Validation(_))
        ));
        assert!(matches!(
            store.start_usage_segment("com.app", &"用".repeat(201), "", 20),
            Err(Error::Validation(_))
        ));
        assert!(matches!(
            store.start_usage_segment("com.app", "App", &"窗".repeat(501), 20),
            Err(Error::Validation(_))
        ));

        let segments = store.usage_segments().unwrap();
        assert_eq!(
            segments
                .iter()
                .map(|segment| segment.id)
                .collect::<Vec<_>>(),
            vec![first, second, third]
        );
        let stored_third = segments.last().unwrap();
        assert_eq!(stored_third.app_id, chinese_id);
        assert_eq!(stored_third.app_name, chinese_name);
        assert_eq!(stored_third.window_title, chinese_title);
    }

    #[test]
    fn usage_idle_seconds_accepts_only_thirty_to_thirty_six_hundred() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = open(&directory);
        for invalid in [-1, 0, 29, 3601, i64::MAX] {
            assert!(
                matches!(
                    store.set_usage_idle_seconds(invalid),
                    Err(Error::Validation(_))
                ),
                "expected idle_seconds {invalid} to be rejected"
            );
        }
        assert_eq!(
            store.usage_settings().unwrap(),
            UsageSettings {
                enabled: false,
                idle_seconds: 300,
            }
        );

        store.set_usage_idle_seconds(30).unwrap();
        assert_eq!(store.usage_settings().unwrap().idle_seconds, 30);
        store.set_usage_idle_seconds(3600).unwrap();
        assert_eq!(store.usage_settings().unwrap().idle_seconds, 3600);
        store.set_usage_enabled(true).unwrap();
        assert!(matches!(
            store.set_usage_idle_seconds(29),
            Err(Error::Validation(_))
        ));
        assert_eq!(
            store.usage_settings().unwrap(),
            UsageSettings {
                enabled: true,
                idle_seconds: 3600,
            }
        );
    }

    #[test]
    fn usage_extend_and_finish_reject_missing_ids_and_earlier_ends() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = open(&directory);
        assert!(matches!(
            store.extend_usage_segment(404, 100),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            store.finish_usage_segment(404, 100),
            Err(Error::NotFound)
        ));
        assert!(matches!(
            store.finish_usage_segment(-1, 100),
            Err(Error::NotFound)
        ));

        let id = store
            .start_usage_segment("com.example.app", "Example", "Example", 1_000)
            .unwrap();
        for invalid in [999, -5] {
            assert!(matches!(
                store.extend_usage_segment(id, invalid),
                Err(Error::Validation(_))
            ));
            assert!(matches!(
                store.finish_usage_segment(id, invalid),
                Err(Error::Validation(_))
            ));
        }
        assert_eq!(store.usage_segments().unwrap()[0].ended_at, 1_000);

        store.extend_usage_segment(id, 1_000).unwrap();
        store.extend_usage_segment(id, 1_200).unwrap();
        store.extend_usage_segment(id, 1_100).unwrap();
        store.finish_usage_segment(id, 1_150).unwrap();
        assert_eq!(store.usage_segments().unwrap()[0].ended_at, 1_200);
        store.finish_usage_segment(id, 1_300).unwrap();
        assert_eq!(store.usage_segments().unwrap()[0].ended_at, 1_300);

        // A segment started but not extended has zero length: stored and
        // inspectable, yet it contributes no time to an overview.
        let zero = store
            .start_usage_segment("com.example.zero", "Zero", "Zero Window", 2_000)
            .unwrap();
        assert_eq!(store.usage_segments().unwrap().last().unwrap().id, zero);
        let before = store.usage_overview(1_000, 3_000).unwrap();
        assert_eq!(before.total_seconds, 300);
        assert_eq!(before.apps, vec![app("com.example.app", "Example", 300)]);
        assert_eq!(
            store.usage_overview(2_000, 2_001).unwrap(),
            UsageOverview::default()
        );

        store.finish_usage_segment(zero, 2_004).unwrap();
        let after = store.usage_overview(2_000, 2_001).unwrap();
        assert_eq!(after.total_seconds, 1);
        assert_eq!(after.apps, vec![app("com.example.zero", "Zero", 1)]);
        assert_eq!(
            after.windows,
            vec![window("com.example.zero", "Zero", "Zero Window", 1)]
        );
    }

    #[test]
    fn v12_database_migrates_to_v13_and_keeps_existing_data() {
        let directory = tempfile::tempdir().unwrap();
        let path = path_in(&directory);
        let mut store = Store::open(&path).unwrap();
        let moment = store
            .create_moment("Synthetic note kept across migration", 1_000, 1_000)
            .unwrap();
        let countdown = store
            .create_countdown(
                "Synthetic date kept across migration",
                date(2030, 1, 2),
                "",
                1_000,
            )
            .unwrap();
        let tag = store.create_tag("Synthetic tag", TagKind::Focus).unwrap();
        drop(store);

        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "DROP TABLE usage_segments;
                 DROP TABLE usage_settings;
                 PRAGMA user_version = 12;",
            )
            .unwrap();
        drop(connection);

        let version_before_usage: i64 = {
            let connection = Connection::open(&path).unwrap();
            connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .unwrap()
        };
        assert_eq!(version_before_usage, 12);

        let mut migrated = Store::open(&path).unwrap();
        assert_eq!(SCHEMA_VERSION, 13);
        let version: i64 = migrated
            .connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        assert_eq!(migrated.moments_between(0, 2_000).unwrap(), vec![moment]);
        assert_eq!(migrated.countdowns().unwrap(), vec![countdown.clone()]);
        assert!(
            migrated
                .tags()
                .unwrap()
                .iter()
                .any(|existing| existing.id == tag.id && existing.name == tag.name)
        );
        assert_eq!(migrated.usage_settings().unwrap(), UsageSettings::default());
        assert!(migrated.usage_segments().unwrap().is_empty());
        let (settings_id, enabled, idle_seconds): (i64, i64, i64) = migrated
            .connection
            .query_row(
                "SELECT id, enabled, idle_seconds FROM usage_settings",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!((settings_id, enabled, idle_seconds), (1, 0, 300));

        migrated.set_usage_enabled(true).unwrap();
        migrated.set_usage_idle_seconds(90).unwrap();
        let segment = migrated
            .start_usage_segment(
                "com.example.migrated",
                "Migrated",
                "Synthetic Window",
                1_000,
            )
            .unwrap();
        migrated.finish_usage_segment(segment, 1_030).unwrap();
        assert_eq!(
            migrated.usage_overview(1_000, 1_030).unwrap().total_seconds,
            30
        );
        drop(migrated);

        let reopened = Store::open(&path).unwrap();
        assert_eq!(
            reopened.usage_settings().unwrap(),
            UsageSettings {
                enabled: true,
                idle_seconds: 90,
            }
        );
        assert_eq!(
            reopened.usage_segments().unwrap()[0].app_id,
            "com.example.migrated"
        );
        assert_eq!(
            reopened.usage_overview(1_000, 1_030).unwrap().total_seconds,
            30
        );
        assert_eq!(reopened.countdowns().unwrap(), vec![countdown]);
    }

    #[test]
    fn malformed_usage_schema_aborts_migration_and_preserves_existing_data() {
        let directory = tempfile::tempdir().unwrap();
        let path = path_in(&directory);
        let mut store = Store::open(&path).unwrap();
        let moment = store
            .create_moment("Synthetic note before failed migration", 1_000, 1_000)
            .unwrap();
        drop(store);

        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "DROP TABLE usage_segments;
                 DROP TABLE usage_settings;
                 CREATE TABLE usage_segments (id INTEGER PRIMARY KEY, broken TEXT);
                 CREATE TABLE usage_settings (id INTEGER PRIMARY KEY, enabled INTEGER, idle_seconds INTEGER);
                 PRAGMA user_version = 12;",
            )
            .unwrap();
        drop(connection);

        assert!(matches!(Store::open(&path), Err(Error::Database(_))));

        let connection = Connection::open(&path).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 12);
        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM moments", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
        let content: String = connection
            .query_row("SELECT content FROM moments", [], |row| row.get(0))
            .unwrap();
        assert_eq!(content, moment.content);
        // The rolled-back attempt did not add columns to the malformed table.
        let broken_columns: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('usage_segments')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(broken_columns, 2);
        assert_eq!(
            connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE name = 'usage_settings'",
                    [],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap(),
            1
        );
        drop(connection);

        // Removing the damaged tables lets the same v12 database upgrade.
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch("DROP TABLE usage_segments; DROP TABLE usage_settings;")
            .unwrap();
        drop(connection);

        let migrated = Store::open(&path).unwrap();
        let version: i64 = migrated
            .connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        assert_eq!(migrated.usage_settings().unwrap(), UsageSettings::default());
        assert_eq!(migrated.moments_between(0, 2_000).unwrap(), vec![moment]);
    }
}
