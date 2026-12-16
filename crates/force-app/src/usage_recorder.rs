//! Convert foreground-activity samples into persisted usage segments.
//!
//! Sampling runs on a background thread and may pause, sleep or miss a beat.
//! This recorder owns the small amount of state that keeps the resulting
//! intervals local to the device, monotonic and free of idle time.

use force_core::{Store, UsageSettings};

use crate::usage_tracker::UsageSample;

/// A missed sample beyond this gap is treated as sleep or suspension and is
/// never filled in. Normal polling is one sample per second.
const MAX_SAMPLE_GAP_SECONDS: i64 = 5;

#[derive(Clone, Debug)]
struct PendingSample {
    app_id: String,
    app_name: String,
    window_title: String,
    captured_at: i64,
}

#[derive(Clone, Debug)]
struct ActiveSegment {
    id: i64,
    app_id: String,
    app_name: String,
    window_title: String,
    last_captured_at: i64,
}

/// Records only while Force's Usage page has tracking enabled. A sample has
/// to be confirmed by the next sample before a segment is written, so short
/// app switches never leave zero-length rows behind.
#[derive(Default)]
pub(crate) struct UsageRecorder {
    active: Option<ActiveSegment>,
    pending: Option<PendingSample>,
}

impl UsageRecorder {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn ingest(
        &mut self,
        store: &mut Store,
        settings: &UsageSettings,
        samples: impl IntoIterator<Item = UsageSample>,
    ) -> force_core::Result<()> {
        for sample in samples {
            self.ingest_sample(store, settings, sample)?;
        }
        Ok(())
    }

    fn ingest_sample(
        &mut self,
        store: &mut Store,
        settings: &UsageSettings,
        sample: UsageSample,
    ) -> force_core::Result<()> {
        let usable = !sample.app_id.trim().is_empty()
            && !sample.app_name.trim().is_empty()
            && sample.captured_at >= 0
            && sample.idle_seconds < settings.idle_seconds;

        if !usable {
            return self.finish(store);
        }

        if let Some(mut active) = self.active.take() {
            let at = sample.captured_at.max(active.last_captured_at);
            let gap = at - active.last_captured_at;
            let same_activity = active.app_id == sample.app_id
                && active.app_name == sample.app_name
                && active.window_title == sample.window_title;
            if same_activity && gap <= MAX_SAMPLE_GAP_SECONDS {
                match store.extend_usage_segment(active.id, at) {
                    Ok(()) => {
                        active.last_captured_at = at;
                        self.active = Some(active);
                        return Ok(());
                    }
                    Err(force_core::Error::NotFound) => {
                        // The history was cleared while this segment was open.
                        // Fall through and begin a fresh segment from the next
                        // confirmed sample.
                    }
                    Err(error) => {
                        self.active = Some(active);
                        return Err(error);
                    }
                }
            } else {
                let ended_at = if gap > MAX_SAMPLE_GAP_SECONDS {
                    active.last_captured_at
                } else {
                    at
                };
                self.finish_active(store, active, ended_at)?;
                self.pending = Some(PendingSample::from(sample));
                return Ok(());
            }
        }

        if let Some(pending) = self.pending.take() {
            let at = sample.captured_at.max(pending.captured_at);
            let gap = at - pending.captured_at;
            let same_activity = pending.app_id == sample.app_id
                && pending.app_name == sample.app_name
                && pending.window_title == sample.window_title;
            if same_activity && gap <= MAX_SAMPLE_GAP_SECONDS {
                if at > pending.captured_at {
                    let id = store.start_usage_segment(
                        &pending.app_id,
                        &pending.app_name,
                        &pending.window_title,
                        pending.captured_at,
                    )?;
                    store.extend_usage_segment(id, at)?;
                    self.active = Some(ActiveSegment {
                        id,
                        app_id: pending.app_id,
                        app_name: pending.app_name,
                        window_title: pending.window_title,
                        last_captured_at: at,
                    });
                } else {
                    self.pending = Some(pending);
                }
            } else if gap > MAX_SAMPLE_GAP_SECONDS {
                // A long gap is sleep or suspension. Drop the old pending
                // sample and wait for a confirmed sample after the wake-up.
                self.pending = Some(PendingSample::from(sample));
            } else {
                // The activity changed within the polling cadence. The old
                // pending sample was confirmed by this sample's arrival.
                if at > pending.captured_at {
                    let id = store.start_usage_segment(
                        &pending.app_id,
                        &pending.app_name,
                        &pending.window_title,
                        pending.captured_at,
                    )?;
                    store.extend_usage_segment(id, at)?;
                }
                self.pending = Some(PendingSample::from(sample));
            }
        } else {
            self.pending = Some(PendingSample::from(sample));
        }
        Ok(())
    }

    fn finish_active(
        &mut self,
        store: &mut Store,
        active: ActiveSegment,
        ended_at: i64,
    ) -> force_core::Result<()> {
        match store.finish_usage_segment(active.id, ended_at) {
            Ok(()) | Err(force_core::Error::NotFound) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Close any open segment at its last confirmed sample. Pending samples
    /// were never written and are discarded.
    pub(crate) fn finish(&mut self, store: &mut Store) -> force_core::Result<()> {
        self.pending = None;
        let Some(active) = self.active.take() else {
            return Ok(());
        };
        let ended_at = active.last_captured_at;
        self.finish_active(store, active, ended_at)
    }
}

impl From<UsageSample> for PendingSample {
    fn from(sample: UsageSample) -> Self {
        Self {
            app_id: sample.app_id,
            app_name: sample.app_name,
            window_title: sample.window_title,
            captured_at: sample.captured_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use force_core::{UsageOverview, UsageSegment};

    fn store() -> (tempfile::TempDir, Store) {
        let directory = tempfile::tempdir().expect("temporary directory");
        let store = Store::open(directory.path().join("force.sqlite3")).expect("store");
        (directory, store)
    }

    fn sample(app_id: &str, app_name: &str, title: &str, idle: i64, at: i64) -> UsageSample {
        UsageSample {
            app_id: app_id.into(),
            app_name: app_name.into(),
            window_title: title.into(),
            idle_seconds: idle,
            captured_at: at,
        }
    }

    fn settings() -> UsageSettings {
        UsageSettings {
            enabled: true,
            idle_seconds: 300,
        }
    }

    fn segments(store: &Store) -> Vec<UsageSegment> {
        store.usage_segments().expect("usage segments")
    }

    fn overview(store: &Store) -> UsageOverview {
        store.usage_overview(0, 10_000).expect("usage overview")
    }

    #[test]
    fn same_activity_samples_are_merged_into_one_segment() {
        let (_directory, mut store) = store();
        let mut recorder = UsageRecorder::new();
        recorder
            .ingest(
                &mut store,
                &settings(),
                [100, 101, 102, 103]
                    .into_iter()
                    .map(|at| sample("app", "App", "Doc", 0, at)),
            )
            .unwrap();
        let rows = segments(&store);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].started_at, 100);
        assert_eq!(rows[0].ended_at, 103);
    }

    #[test]
    fn an_app_switch_closes_the_previous_activity_without_gaps() {
        let (_directory, mut store) = store();
        let mut recorder = UsageRecorder::new();
        recorder
            .ingest(
                &mut store,
                &settings(),
                [
                    sample("a", "Alpha", "", 0, 100),
                    sample("a", "Alpha", "", 0, 101),
                    sample("b", "Beta", "", 0, 102),
                    sample("b", "Beta", "", 0, 103),
                ],
            )
            .unwrap();
        let rows = segments(&store);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (
                rows[0].app_id.as_str(),
                rows[0].started_at,
                rows[0].ended_at
            ),
            ("a", 100, 102)
        );
        assert_eq!(
            (
                rows[1].app_id.as_str(),
                rows[1].started_at,
                rows[1].ended_at
            ),
            ("b", 102, 103)
        );
        assert_eq!(overview(&store).total_seconds, 3);
    }

    #[test]
    fn a_window_title_change_starts_another_segment() {
        let (_directory, mut store) = store();
        let mut recorder = UsageRecorder::new();
        recorder
            .ingest(
                &mut store,
                &settings(),
                [
                    sample("editor", "Editor", "one.txt", 0, 100),
                    sample("editor", "Editor", "one.txt", 0, 101),
                    sample("editor", "Editor", "two.txt", 0, 102),
                    sample("editor", "Editor", "two.txt", 0, 103),
                ],
            )
            .unwrap();
        let rows = segments(&store);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].window_title, "one.txt");
        assert_eq!(rows[1].window_title, "two.txt");
    }

    #[test]
    fn idle_samples_finish_the_active_segment_and_are_not_recorded() {
        let (_directory, mut store) = store();
        let mut recorder = UsageRecorder::new();
        recorder
            .ingest(
                &mut store,
                &settings(),
                [
                    sample("app", "App", "", 0, 100),
                    sample("app", "App", "", 0, 101),
                    sample("app", "App", "", 300, 102),
                    sample("app", "App", "", 301, 103),
                ],
            )
            .unwrap();
        let rows = segments(&store);
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].started_at, rows[0].ended_at), (100, 101));
        assert_eq!(overview(&store).total_seconds, 1);
    }

    #[test]
    fn a_long_gap_is_not_filled_in() {
        let (_directory, mut store) = store();
        let mut recorder = UsageRecorder::new();
        recorder
            .ingest(
                &mut store,
                &settings(),
                [
                    sample("app", "App", "", 0, 100),
                    sample("app", "App", "", 0, 101),
                    sample("app", "App", "", 0, 200),
                    sample("app", "App", "", 0, 201),
                ],
            )
            .unwrap();
        let rows = segments(&store);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].started_at, rows[0].ended_at), (100, 101));
        assert_eq!((rows[1].started_at, rows[1].ended_at), (200, 201));
        assert_eq!(overview(&store).total_seconds, 2);
    }

    #[test]
    fn clearing_history_restarts_the_open_segment_on_confirmation() {
        let (_directory, mut store) = store();
        let mut recorder = UsageRecorder::new();
        recorder
            .ingest(
                &mut store,
                &settings(),
                [
                    sample("app", "App", "", 0, 100),
                    sample("app", "App", "", 0, 101),
                ],
            )
            .unwrap();
        store.clear_usage_history().unwrap();
        recorder
            .ingest(
                &mut store,
                &settings(),
                [
                    sample("app", "App", "", 0, 102),
                    sample("app", "App", "", 0, 103),
                ],
            )
            .unwrap();
        let rows = segments(&store);
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].started_at, rows[0].ended_at), (102, 103));
    }

    #[test]
    fn finishing_discards_an_unconfirmed_sample() {
        let (_directory, mut store) = store();
        let mut recorder = UsageRecorder::new();
        recorder
            .ingest(&mut store, &settings(), [sample("app", "App", "", 0, 100)])
            .unwrap();
        recorder.finish(&mut store).unwrap();
        assert!(segments(&store).is_empty());
    }
}
