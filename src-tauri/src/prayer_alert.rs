use crate::{
    audio::{AudioState, PlaybackEnd, PlaybackStatus},
    commands::{self, AppState},
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use nano_pray_core::prayer::Prayer;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

const REPEAT_MINUTES: i64 = 5;
const MAX_REPEATS: u8 = 6;
pub(crate) const DISPLAY_SECONDS: i64 = 60;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct Occurrence {
    pub date: NaiveDate,
    pub prayer: Prayer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AlertKind {
    Before,
    OnTime,
    After,
    Repeat,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ActiveAlert {
    pub id: u64,
    pub prayer: Prayer,
    pub alert_type: AlertKind,
    pub title: String,
    pub body: String,
    pub can_remind: bool,
    pub expires_at: Option<DateTime<Utc>>,
    #[serde(skip)]
    pub date: NaiveDate,
    #[serde(skip)]
    pub display_until: DateTime<Utc>,
    #[serde(skip)]
    playback: Option<PlaybackStatus>,
}

impl ActiveAlert {
    fn occurrence(&self) -> Occurrence {
        Occurrence {
            date: self.date,
            prayer: self.prayer,
        }
    }

    pub(crate) fn display_pending(&self, now: DateTime<Utc>) -> bool {
        match &self.playback {
            Some(status) => match status.get() {
                None => true,
                Some(PlaybackEnd::Finished) => false,
                Some(PlaybackEnd::Failed) => now < self.display_until,
            },
            None => now < self.display_until,
        }
    }

    pub(crate) fn is_active_at(&self, now: DateTime<Utc>) -> bool {
        self.expires_at.is_none_or(|deadline| now < deadline)
    }
}

#[derive(Debug, Default)]
pub(crate) struct AlertState {
    active: Option<Arc<ActiveAlert>>,
    next_id: u64,
    repeats: HashMap<Occurrence, RepeatState>,
}

#[derive(Debug, Default)]
struct RepeatState {
    count: u8,
    deadline: Option<DateTime<Utc>>,
}

impl AlertState {
    pub(crate) fn overrides_after(&self, occurrence: Occurrence) -> bool {
        self.repeats.contains_key(&occurrence)
    }

    pub(crate) fn open(
        &mut self,
        occurrence: Occurrence,
        kind: AlertKind,
        title: String,
        body: String,
        now: DateTime<Utc>,
        playback: Option<PlaybackStatus>,
    ) -> Arc<ActiveAlert> {
        self.next_id += 1;
        let count = self
            .repeats
            .get(&occurrence)
            .map_or(0, |repeat| repeat.count);
        let display_until = now + Duration::seconds(DISPLAY_SECONDS);
        let alert = Arc::new(ActiveAlert {
            id: self.next_id,
            prayer: occurrence.prayer,
            date: occurrence.date,
            alert_type: kind,
            title,
            body,
            can_remind: matches!(kind, AlertKind::OnTime | AlertKind::Repeat)
                && count < MAX_REPEATS,
            expires_at: (kind != AlertKind::OnTime).then_some(display_until),
            display_until,
            playback,
        });
        self.active = Some(Arc::clone(&alert));
        alert
    }

    pub(crate) fn active(&self, now: DateTime<Utc>) -> Option<&Arc<ActiveAlert>> {
        self.active.as_ref().filter(|alert| alert.is_active_at(now))
    }

    fn defer(&mut self, alert: &ActiveAlert, now: DateTime<Utc>) -> Result<(), String> {
        if !alert.can_remind {
            return Err("No more repeats are available for this alert".into());
        }
        let repeat = self.repeats.entry(alert.occurrence()).or_default();
        repeat.count += 1;
        repeat.deadline = Some(now + Duration::minutes(REPEAT_MINUTES));
        Ok(())
    }

    fn end_repeat(&mut self, occurrence: Occurrence) {
        if let Some(repeat) = self.repeats.get_mut(&occurrence) {
            repeat.deadline = None;
        }
    }

    fn respond(
        &mut self,
        id: u64,
        action: AlertAction,
        now: DateTime<Utc>,
        record_prayer: impl FnOnce(&ActiveAlert) -> Result<(), String>,
    ) -> Result<bool, String> {
        let Some(alert) = self.active(now).filter(|alert| alert.id == id).cloned() else {
            return Ok(false);
        };
        match action {
            AlertAction::Remind => self.defer(&alert, now)?,
            AlertAction::Dismiss => self.end_repeat(alert.occurrence()),
            AlertAction::Prayed => {
                record_prayer(&alert)?;
                self.end_repeat(alert.occurrence());
            }
        }
        self.active = None;
        Ok(true)
    }

    pub(crate) fn take_due_repeat(
        &mut self,
        now: DateTime<Utc>,
        cutoff: NaiveDate,
        muted: bool,
    ) -> Option<Occurrence> {
        // Keep the override for the occurrence even after its last repeat is delivered.
        self.repeats
            .retain(|occurrence, _| occurrence.date >= cutoff);
        for repeat in self.repeats.values_mut() {
            if repeat.deadline.is_some_and(|deadline| {
                now >= deadline + Duration::seconds(90) || (muted && now >= deadline)
            }) {
                repeat.deadline = None;
            }
        }
        // Give a simultaneous scheduled prayer alert its usual display time.
        if self
            .active
            .as_ref()
            .is_some_and(|alert| alert.display_pending(now))
        {
            return None;
        }
        let (occurrence, repeat) = self
            .repeats
            .iter_mut()
            .filter(|(_, repeat)| repeat.deadline.is_some_and(|deadline| deadline <= now))
            .min_by_key(|(occurrence, repeat)| {
                (repeat.deadline, occurrence.date, occurrence.prayer.name())
            })?;
        repeat.deadline = None;
        Some(*occurrence)
    }

    pub(crate) fn next_repeat(&self) -> Option<DateTime<Utc>> {
        self.repeats
            .values()
            .filter_map(|repeat| repeat.deadline)
            .min()
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AlertAction {
    Remind,
    Dismiss,
    Prayed,
}

#[tauri::command]
pub(crate) fn get_active_alert(state: State<'_, AppState>) -> Result<Option<ActiveAlert>, String> {
    let alerts = state.alerts.lock().map_err(|error| error.to_string())?;
    Ok(alerts.active(Utc::now()).map(|alert| (**alert).clone()))
}

#[tauri::command]
pub(crate) async fn respond_to_prayer_alert(
    app: AppHandle,
    alert_id: u64,
    action: AlertAction,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || respond(&app, alert_id, action))
        .await
        .map_err(|error| error.to_string())?
}

pub(crate) fn respond(app: &AppHandle, alert_id: u64, action: AlertAction) -> Result<(), String> {
    let state = app.state::<AppState>();
    let now = Utc::now();
    let mut alerts = state.alerts.lock().map_err(|error| error.to_string())?;
    if !alerts.respond(alert_id, action, now, |alert| {
        commands::record_prayer_completion(&state, alert.date, alert.prayer)
    })? {
        return Ok(());
    }
    app.state::<AudioState>().0.stop();
    drop(alerts);

    state.scheduler_wakeup.notify_one();
    if matches!(action, AlertAction::Prayed) {
        let _ = app.emit("statistics-updated", ());
    }
    #[cfg(windows)]
    crate::prayer_popup::close(app, alert_id);
    notify_main(app);
    Ok(())
}

pub(crate) fn present(app: &AppHandle, alert: Arc<ActiveAlert>) {
    notify_main(app);
    #[cfg(windows)]
    crate::prayer_popup::show(app, alert);
    #[cfg(not(windows))]
    if let Err(error) =
        commands::send_notification(app.clone(), alert.title.clone(), alert.body.clone())
    {
        tracing::warn!("Failed to show system prayer notification: {error}");
    }
}

fn notify_main(app: &AppHandle) {
    // The renderer reads the current snapshot, so notifications can arrive out of order.
    if app.state::<crate::gpu_idle::MainWebviewIdle>().is_idle() {
        return;
    }
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.emit("prayer-alert-changed", ());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_time() -> (Occurrence, DateTime<Utc>) {
        let now = "2026-12-01T23:57:00Z".parse::<DateTime<Utc>>().unwrap();
        (
            Occurrence {
                date: now.date_naive(),
                prayer: Prayer::Isha,
            },
            now,
        )
    }

    fn open_alert(
        state: &mut AlertState,
        occurrence: Occurrence,
        kind: AlertKind,
        now: DateTime<Utc>,
    ) -> Arc<ActiveAlert> {
        state.open(occurrence, kind, String::new(), String::new(), now, None)
    }

    #[test]
    fn standalone_card_follows_short_and_long_adhan_and_falls_back_on_failure() {
        let (occurrence, now) = test_time();
        for seconds in [5, 185, 222] {
            let status = PlaybackStatus::default();
            let alert = AlertState::default().open(
                occurrence,
                AlertKind::OnTime,
                String::new(),
                String::new(),
                now,
                Some(status.clone()),
            );
            let end = now + Duration::seconds(seconds);
            assert!(alert.display_pending(end));
            status.set(PlaybackEnd::Finished).unwrap();
            assert!(!alert.display_pending(end));
            assert!(alert.is_active_at(end));
        }
        let failed = PlaybackStatus::default();
        failed.set(PlaybackEnd::Failed).unwrap();
        let alert = AlertState::default().open(
            occurrence,
            AlertKind::OnTime,
            String::new(),
            String::new(),
            now,
            Some(failed),
        );
        assert!(alert.display_pending(now));
        assert!(!alert.display_pending(alert.display_until));
    }

    fn unused_log(_: &ActiveAlert) -> Result<(), String> {
        panic!("Only I Prayed should write to the prayer log");
    }

    #[test]
    fn six_repeats_replace_only_this_occurrences_after_alert() {
        let (occurrence, mut now) = test_time();
        let mut state = AlertState::default();
        let mut alert = open_alert(&mut state, occurrence, AlertKind::OnTime, now);
        assert!(!state.overrides_after(occurrence));

        for _ in 0..6 {
            assert!(alert.can_remind);
            assert!(state
                .respond(alert.id, AlertAction::Remind, now, unused_log)
                .unwrap());
            assert!(!state
                .respond(alert.id, AlertAction::Remind, now, unused_log)
                .unwrap());
            let deadline = now + Duration::minutes(5);
            assert_eq!(state.next_repeat(), Some(deadline));
            assert_eq!(
                state.take_due_repeat(deadline - Duration::milliseconds(1), occurrence.date, false),
                None
            );
            assert_eq!(
                state.take_due_repeat(deadline, occurrence.date, false),
                Some(occurrence)
            );
            assert_eq!(
                state.take_due_repeat(deadline, occurrence.date, false),
                None
            );
            now = deadline;
            alert = open_alert(&mut state, occurrence, AlertKind::Repeat, now);
        }

        assert_eq!(now.date_naive(), occurrence.date.succ_opt().unwrap());
        assert!(!alert.can_remind);
        assert!(state
            .respond(alert.id, AlertAction::Remind, now, unused_log)
            .is_err());
        assert!(state.overrides_after(occurrence));
        assert!(state.next_repeat().is_none());
        let next_occurrence = Occurrence {
            date: now.date_naive(),
            ..occurrence
        };
        assert!(!state.overrides_after(next_occurrence));
        assert!(open_alert(&mut state, next_occurrence, AlertKind::OnTime, now).can_remind);
    }

    #[test]
    fn before_and_configured_after_alerts_cannot_start_a_repeat() {
        let (occurrence, now) = test_time();
        let mut state = AlertState::default();
        let before = open_alert(&mut state, occurrence, AlertKind::Before, now);
        let after = open_alert(&mut state, occurrence, AlertKind::After, now);
        assert!(!before.can_remind && !after.can_remind);
        assert!(!state
            .respond(before.id, AlertAction::Dismiss, now, unused_log)
            .unwrap());
        assert!(state
            .respond(after.id, AlertAction::Remind, now, unused_log)
            .is_err());
        assert_eq!(state.active(now).unwrap().id, after.id);
        assert!(state.next_repeat().is_none());
    }

    #[test]
    fn mark_prayed_keeps_the_original_date_and_dismissal_keeps_the_override() {
        let (occurrence, now) = test_time();
        for action in [AlertAction::Dismiss, AlertAction::Prayed] {
            let mut state = AlertState::default();
            let alert = open_alert(&mut state, occurrence, AlertKind::OnTime, now);
            state
                .respond(alert.id, AlertAction::Remind, now, unused_log)
                .unwrap();
            let deadline = state.next_repeat().unwrap();
            assert_eq!(
                state.take_due_repeat(deadline, occurrence.date, false),
                Some(occurrence)
            );
            let repeat = open_alert(&mut state, occurrence, AlertKind::Repeat, deadline);
            if matches!(action, AlertAction::Prayed) {
                assert!(state
                    .respond(repeat.id, action, deadline, |_| Err("save failed".into()))
                    .is_err());
                assert_eq!(state.active(deadline).unwrap().id, repeat.id);
            }
            let mut recorded = false;
            assert!(state
                .respond(repeat.id, action, deadline, |alert| {
                    assert_eq!(alert.date, occurrence.date);
                    recorded = true;
                    Ok(())
                })
                .unwrap());
            assert_eq!(recorded, matches!(action, AlertAction::Prayed));
            assert!(state.active(deadline).is_none());
            assert!(state.next_repeat().is_none());
            assert!(state.overrides_after(occurrence));
        }
    }

    #[test]
    fn ignoring_a_repeat_does_not_schedule_another() {
        let (occurrence, now) = test_time();
        let mut state = AlertState::default();
        let alert = open_alert(&mut state, occurrence, AlertKind::OnTime, now);
        state
            .respond(alert.id, AlertAction::Remind, now, unused_log)
            .unwrap();
        let deadline = state.next_repeat().unwrap();
        assert_eq!(
            state.take_due_repeat(deadline, occurrence.date, false),
            Some(occurrence)
        );
        let repeat = open_alert(&mut state, occurrence, AlertKind::Repeat, deadline);
        let expired = deadline + Duration::seconds(DISPLAY_SECONDS);
        assert!(state.active(expired).is_none());
        assert!(!state
            .respond(repeat.id, AlertAction::Remind, expired, unused_log)
            .unwrap());
        assert!(state.next_repeat().is_none());
    }

    #[test]
    fn a_simultaneous_prayer_alert_does_not_consume_a_repeat() {
        let (occurrence, now) = test_time();
        let mut state = AlertState::default();
        let alert = open_alert(&mut state, occurrence, AlertKind::OnTime, now);
        state
            .respond(alert.id, AlertAction::Remind, now, unused_log)
            .unwrap();
        let deadline = state.next_repeat().unwrap();
        let next_prayer = Occurrence {
            date: deadline.date_naive(),
            prayer: Prayer::Fajr,
        };
        let other = open_alert(&mut state, next_prayer, AlertKind::OnTime, deadline);
        assert_eq!(
            state.take_due_repeat(deadline, occurrence.date, false),
            None
        );
        assert_eq!(state.next_repeat(), Some(deadline));
        assert_eq!(
            state.take_due_repeat(other.display_until, occurrence.date, false),
            Some(occurrence)
        );
    }

    #[test]
    fn a_repeat_due_while_muted_is_consumed_without_delivery() {
        let (occurrence, now) = test_time();
        let mut state = AlertState::default();
        let alert = open_alert(&mut state, occurrence, AlertKind::OnTime, now);
        state
            .respond(alert.id, AlertAction::Remind, now, unused_log)
            .unwrap();
        let deadline = state.next_repeat().unwrap();
        assert_eq!(state.take_due_repeat(deadline, occurrence.date, true), None);
        assert_eq!(
            state.take_due_repeat(deadline, occurrence.date, false),
            None
        );
        assert!(state.overrides_after(occurrence));
    }
}
