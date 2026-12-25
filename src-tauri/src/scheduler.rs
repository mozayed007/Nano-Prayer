use crate::audio::{default_adhan_bytes, playback_volume, AudioState, REMINDER_SOUND};
use crate::commands::AppState;
use crate::prayer_alert::{self, AlertKind, Occurrence};
use chrono::{DateTime, NaiveDate, Utc};
use nano_pray_core::config::{AppConfig, ReminderConfig};
use nano_pray_core::prayer::{Prayer, PrayerInfo, PrayerTimes, QiyamWindow};
use nano_pray_core::reminder::{
    adaptive_scheduler_sleep_secs, is_quiet_hour, reminder_offsets, ReminderType,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

pub struct Scheduler {
    app: AppHandle,
    settings_path: Option<PathBuf>,
    settings_revision: Option<(SystemTime, u64)>,
    schedule: Option<PrayerSchedule>,
    fired_reminders: HashSet<((NaiveDate, Prayer), i32)>,
    last_tooltip: Option<String>,
    fired_qiyam: HashSet<(NaiveDate, i32)>,
}

struct PrayerSchedule {
    today: NaiveDate,
    days: Vec<PrayerTimes>,
    qiyam: Vec<(NaiveDate, QiyamWindow)>,
}

impl PrayerSchedule {
    fn new(config: &AppConfig, today: NaiveDate) -> Self {
        let (lat, lng) = crate::calendar::coordinates(config);
        let calc = crate::calendar::calculator(config);
        let dates = [today.pred_opt(), Some(today), today.succ_opt()];
        let days = dates
            .into_iter()
            .flatten()
            .filter_map(|date| match calc.calculate(date, lat, lng, None) {
                Ok(day) => Some(day),
                Err(error) => {
                    tracing::debug!("Prayer schedule unavailable for {date}: {error}");
                    None
                }
            })
            .collect();
        let mut qiyam = Vec::new();
        if config.reminder_for("qiyam").enabled {
            for evening in today.pred_opt().into_iter().chain([today]) {
                if let Ok(window) =
                    calc.qiyam_on(evening, lat, lng, config.qiyam_start_offset_minutes)
                {
                    qiyam.push((evening, window));
                }
            }
        }
        Self { today, days, qiyam }
    }
}

impl Scheduler {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            settings_path: AppConfig::configuration_path().ok(),
            settings_revision: None,
            schedule: None,
            fired_reminders: HashSet::new(),
            last_tooltip: None,
            fired_qiyam: HashSet::new(),
        }
    }

    pub async fn run(mut self) {
        let scheduler_wakeup = self.app.state::<AppState>().scheduler_wakeup.clone();

        loop {
            let sleep_secs = match self.check() {
                Ok(secs) => secs,
                Err(e) => {
                    tracing::error!("Scheduler error: {}", e);
                    30
                }
            };

            if tokio::time::timeout(Duration::from_secs(sleep_secs), scheduler_wakeup.notified())
                .await
                .is_ok()
            {
                self.schedule = None;
                tracing::debug!("Scheduler woken by a reminder action or settings change");
            }
        }
    }

    /// Runs one reminder pass using cached civil-day schedules.
    fn check(&mut self) -> Result<u64, String> {
        let state = self.app.state::<AppState>();
        let mut current = state.config.lock().map_err(|e| e.to_string())?;
        if let Some(path) = &self.settings_path {
            match read_changed_config(path, &mut self.settings_revision) {
                Ok(Some(updated)) => {
                    *current = updated;
                    self.schedule = None;
                }
                Ok(None) => {}
                Err(error) => tracing::warn!("Could not reload prayer settings: {error}"),
            }
        }
        let config = current.clone();
        drop(current);

        let now = Utc::now();
        let agenda_edge = crate::agenda::tick(&self.app, &config, now);
        let today = crate::calendar::civil_today(&config, now);
        let mut schedule = self.schedule.take();
        if !schedule
            .as_ref()
            .is_some_and(|schedule| schedule.today == today)
        {
            let cutoff = today - chrono::Duration::days(2);
            self.fired_reminders
                .retain(|((date, _), _)| *date >= cutoff);
            self.fired_qiyam.retain(|(date, _)| *date >= cutoff);
            schedule = Some(PrayerSchedule::new(&config, today));
        }
        let schedule = schedule.expect("schedule was populated");
        let sleep = self.check_schedule(&schedule, &config, now, agenda_edge);
        self.schedule = Some(schedule);
        Ok(sleep)
    }

    fn check_schedule(
        &mut self,
        schedule: &PrayerSchedule,
        config: &AppConfig,
        now: DateTime<Utc>,
        agenda_edge: Option<i64>,
    ) -> u64 {
        let next = schedule
            .days
            .iter()
            .flat_map(|day| &day.prayers)
            .filter(|prayer| prayer.time_utc >= now)
            .min_by_key(|prayer| prayer.time_utc);
        let next_seconds = next.map(|prayer| (prayer.time_utc - now).num_seconds());
        let tooltip = match next {
            Some(prayer) => format_next_prayer_tooltip(
                prayer.prayer.name(),
                next_seconds.map(|s| (s / 60) as i32),
            ),
            None => "Prayer times unavailable".into(),
        };
        if self.last_tooltip.as_deref() != Some(tooltip.as_str()) {
            if let Some(tray) = self.app.tray_by_id("tray") {
                match tray.set_tooltip(Some(&tooltip)) {
                    Ok(()) => self.last_tooltip = Some(tooltip),
                    Err(error) => tracing::warn!("Failed to update tray tooltip: {error}"),
                }
            }
        }

        let mut nearest_event_secs = next_seconds.into_iter().chain(agenda_edge).min();

        // Quiet hours in the *city* wall clock (DST/summer time aware).
        let quiet_hour = {
            use nano_pray_core::time_zone::{hour_in_zone, parse_timezone};
            let zone = config.effective_timezone();
            let tz = zone
                .as_deref()
                .or_else(|| config.current_location().is_none().then_some("Asia/Riyadh"))
                .and_then(parse_timezone);
            hour_in_zone(now, tz) as u8
        };
        let quiet = config.advanced.quiet_hours_enabled
            && is_quiet_hour(
                quiet_hour,
                config.advanced.quiet_hours_start,
                config.advanced.quiet_hours_end,
            );
        if quiet {
            tracing::debug!("Quiet hours active; skipping reminder alerts");
        }

        let muted = quiet || config.advanced.muted;
        if !muted {
            for day in &schedule.days {
                for prayer_info in &day.prayers {
                    let reminder = config.reminder_for(&prayer_info.prayer.name().to_lowercase());
                    let edge = self.check_prayer(
                        day.date,
                        &reminder,
                        prayer_info,
                        now,
                        config.audio.global_volume,
                    );
                    nearest_event_secs = nearest_event_secs.into_iter().chain(edge).min();
                }
            }

            let qiyam = config.reminder_for("qiyam");
            for (evening, window) in &schedule.qiyam {
                let edge = self.check_qiyam(
                    *evening,
                    window.start_utc,
                    &qiyam,
                    now,
                    config.audio.global_volume,
                );
                nearest_event_secs = nearest_event_secs.into_iter().chain(edge).min();
            }
        }

        let state = self.app.state::<AppState>();
        let (due_repeat, next_repeat) = state
            .alerts
            .lock()
            .map(|mut alerts| {
                let cutoff = schedule.today - chrono::Duration::days(2);
                let due = alerts.take_due_repeat(now, cutoff, muted);
                (due, alerts.next_repeat())
            })
            .unwrap_or_default();
        if let Some(occurrence) = due_repeat {
            let prayer = occurrence.prayer;
            let reminder = config.reminder_for(&prayer.name().to_lowercase());
            if reminder.enabled && reminder.show_notification {
                self.dispatch_alert(
                    occurrence,
                    AlertKind::Repeat,
                    &reminder,
                    format!("{prayer} Reminder"),
                    format!("You asked to be reminded about {prayer}."),
                    config.audio.global_volume,
                );
            }
        }

        let nearest_event_secs = nearest_event_secs
            .into_iter()
            .chain(next_repeat.map(|deadline| (deadline - now).num_seconds()))
            .min();
        // External settings writers cannot wake this process. Poll within the
        // 90-second delivery grace so a newly enabled reminder can still fire.
        adaptive_scheduler_sleep_secs(nearest_event_secs).min(60)
    }

    fn check_qiyam(
        &mut self,
        evening: NaiveDate,
        start: DateTime<Utc>,
        reminder: &ReminderConfig,
        now: DateTime<Utc>,
        global_volume: f32,
    ) -> Option<i64> {
        let (due, next) = due_reminders(&mut self.fired_qiyam, evening, start, reminder, now);
        for kind in due {
            let (sound, message) = match kind {
                ReminderType::Before => (reminder.play_sound_before, "Qiyam starts soon"),
                ReminderType::OnTime => (reminder.play_adhan, "Qiyam time begins"),
                ReminderType::After => (reminder.play_sound_after, "Qiyam reminder"),
            };
            if reminder.show_notification {
                let _ = self.send_notification("Qiyam", message);
            }
            if sound {
                let file = if kind == ReminderType::OnTime {
                    &reminder.custom_sound
                } else {
                    &reminder.custom_reminder_sound
                };
                let state = self.app.state::<AudioState>();
                if let Err(err) = state.0.play_scheduled_sound(
                    file.as_deref(),
                    REMINDER_SOUND,
                    playback_volume(global_volume, reminder.volume),
                    None,
                ) {
                    tracing::warn!("Could not play Qiyam reminder audio: {err}");
                }
            }
        }
        next
    }

    fn check_prayer(
        &mut self,
        date: NaiveDate,
        reminder_config: &ReminderConfig,
        info: &PrayerInfo,
        now: DateTime<Utc>,
        global_volume: f32,
    ) -> Option<i64> {
        let occurrence = Occurrence {
            date,
            prayer: info.prayer,
        };
        let (due, next) = due_reminders(
            &mut self.fired_reminders,
            (date, info.prayer),
            info.time_utc,
            reminder_config,
            now,
        );
        for phase in due {
            let (kind, title, body) = match phase {
                ReminderType::Before => (
                    AlertKind::Before,
                    format!("{} Reminder", info.prayer),
                    format!(
                        "{} is in {} minutes at {}",
                        info.prayer,
                        ((info.time_utc - now).num_seconds() + 59) / 60,
                        info.time.format("%H:%M")
                    ),
                ),
                ReminderType::OnTime => (
                    AlertKind::OnTime,
                    format!("Time for {}", info.prayer),
                    format!("It is now time for {}", info.prayer),
                ),
                ReminderType::After => (
                    AlertKind::After,
                    format!("{} Passed", info.prayer),
                    format!(
                        "{} was {} minutes ago at {}",
                        info.prayer,
                        (now - info.time_utc).num_minutes(),
                        info.time.format("%H:%M")
                    ),
                ),
            };
            self.dispatch_alert(
                occurrence,
                kind,
                reminder_config,
                title,
                body,
                global_volume,
            );
        }
        next
    }

    fn dispatch_alert(
        &self,
        occurrence: Occurrence,
        kind: AlertKind,
        reminder: &ReminderConfig,
        title: String,
        body: String,
        global_volume: f32,
    ) {
        let state = self.app.state::<AppState>();
        let Ok(mut alerts) = state.alerts.lock() else {
            tracing::error!("Prayer alert state unavailable");
            return;
        };
        if kind == AlertKind::After && alerts.overrides_after(occurrence) {
            return;
        }
        let sound = match kind {
            AlertKind::OnTime if reminder.play_adhan => Some((
                &reminder.custom_sound,
                default_adhan_bytes(occurrence.prayer == Prayer::Fajr),
            )),
            AlertKind::Before if reminder.play_sound_before => {
                Some((&reminder.custom_reminder_sound, REMINDER_SOUND))
            }
            AlertKind::After | AlertKind::Repeat if reminder.play_sound_after => {
                Some((&reminder.custom_reminder_sound, REMINDER_SOUND))
            }
            _ => None,
        };
        let mut playback = None;
        if let Some((custom, bundled)) = sound {
            if kind == AlertKind::OnTime && reminder.show_notification {
                playback = Some(crate::audio::PlaybackStatus::default());
            }
            let audio = self.app.state::<AudioState>();
            if let Err(error) = audio.0.play_scheduled_sound(
                custom.as_deref(),
                bundled,
                playback_volume(global_volume, reminder.volume),
                playback.clone(),
            ) {
                playback = None;
                tracing::warn!("Could not play prayer alert audio: {error}");
            }
        }
        if reminder.show_notification {
            let alert = alerts.open(occurrence, kind, title, body, Utc::now(), playback);
            drop(alerts);
            prayer_alert::present(&self.app, alert);
            tracing::info!(phase = ?kind, prayer = %occurrence.prayer, "Delivered prayer alert");
        }
    }

    fn send_notification(&self, title: &str, body: &str) -> Result<(), String> {
        self.app
            .notification()
            .builder()
            .title(title)
            .body(body)
            .show()
            .map_err(|e| e.to_string())
    }
}

fn read_changed_config(
    path: &Path,
    previous: &mut Option<(SystemTime, u64)>,
) -> nano_pray_core::error::Result<Option<AppConfig>> {
    let metadata = std::fs::metadata(path)?;
    let revision = (metadata.modified()?, metadata.len());
    if *previous == Some(revision) {
        return Ok(None);
    }
    let config = AppConfig::load_at(path)?;
    *previous = Some(revision);
    Ok(Some(config))
}

/// An occurrence and its signed minute offset identify a delivery. A volume or
/// sound edit cannot replay it. A new offset gets its own deadline.
fn due_reminders<K: Copy + Eq + std::hash::Hash>(
    fired: &mut HashSet<(K, i32)>,
    occurrence: K,
    prayer_time: DateTime<Utc>,
    reminder: &ReminderConfig,
    now: DateTime<Utc>,
) -> (Vec<ReminderType>, Option<i64>) {
    let mut due = Vec::new();
    let mut next = None;
    for (phase, offset) in reminder_offsets(reminder) {
        let deadline = prayer_time + chrono::Duration::minutes(i64::from(offset));
        if now < deadline {
            next = next
                .into_iter()
                .chain([(deadline - now).num_seconds()])
                .min();
        } else if phase.is_due(now, deadline, prayer_time) && fired.insert((occurrence, offset)) {
            due.push(phase);
        }
    }
    (due, next)
}

fn format_next_prayer_tooltip(next_prayer: &str, minutes_to_next: Option<i32>) -> String {
    let Some(minutes_to_next) = minutes_to_next else {
        return format!("Next: {}", next_prayer);
    };

    if minutes_to_next <= 0 {
        return format!("Now: {}", next_prayer);
    }

    let hours = minutes_to_next / 60;
    let minutes = minutes_to_next % 60;

    if hours > 0 && minutes > 0 {
        format!("{}h {}m till {}", hours, minutes, next_prayer)
    } else if hours > 0 {
        format!("{}h till {}", hours, next_prayer)
    } else {
        format!("{}m till {}", minutes, next_prayer)
    }
}

#[cfg(test)]
mod tests {
    use super::{due_reminders, format_next_prayer_tooltip, PrayerSchedule};
    use chrono::{DateTime, Utc};
    use nano_pray_core::{config::AppConfig, prayer::Prayer};
    use nano_pray_core::{config::ReminderConfig, reminder::ReminderType};
    use std::collections::HashSet;

    #[test]
    fn external_settings_reload_rebuilds_qiyam_for_the_same_civil_day() {
        use std::fs;
        let tag = Utc::now().timestamp_nanos_opt().unwrap();
        let directory =
            std::env::temp_dir().join(format!("nanoprayer-scheduler-{}-{tag}", std::process::id()));
        let path = directory.join("config.toml");
        AppConfig::load_at(&path).unwrap(); // Create a real isolated settings file.
        let mut revision = None;
        let initial = super::read_changed_config(&path, &mut revision)
            .unwrap()
            .unwrap();
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        assert!(PrayerSchedule::new(&initial, date).qiyam.is_empty());
        assert!(super::read_changed_config(&path, &mut revision)
            .unwrap()
            .is_none());
        let saved = fs::read_to_string(&path).unwrap();
        let (head, qiyam) = saved.split_once("[reminders.qiyam]").unwrap();
        let edited = format!(
            "{head}[reminders.qiyam]{}",
            qiyam.replacen("enabled = false", "enabled = true", 1)
        );
        assert_ne!(saved, edited);
        fs::write(&path, edited).unwrap();
        let updated = super::read_changed_config(&path, &mut revision)
            .unwrap()
            .unwrap();
        assert!(!PrayerSchedule::new(&updated, date).qiyam.is_empty());
        fs::remove_file(path.with_extension("lock")).unwrap();
        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn cached_previous_date_covers_isha_after_midnight() {
        let mut config = AppConfig::default();
        config.locations.clear();
        let now = "2026-11-27T21:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let today = crate::calendar::civil_today(&config, now);
        let yesterday = today.pred_opt().unwrap();
        let (lat, lng) = crate::calendar::coordinates(&config);
        let old_isha = crate::calendar::calculator(&config)
            .calculate(yesterday, lat, lng, None)
            .unwrap()
            .get_time(Prayer::Isha)
            .unwrap()
            .time_utc;
        config.prayer_adjustments.isha = (now - old_isha).num_minutes() as i32 + 5;
        let cached = PrayerSchedule::new(&config, today);
        let late_isha = cached
            .days
            .iter()
            .find(|day| day.date == yesterday)
            .unwrap()
            .get_time(Prayer::Isha)
            .unwrap();
        assert_eq!(late_isha.time_utc, now + chrono::Duration::minutes(5));
        let prayer_time = late_isha.time_utc;
        let occurrence = (yesterday, Prayer::Isha);
        let reminder = config.reminder_for("isha");
        assert_eq!(
            due_reminders(
                &mut HashSet::new(),
                occurrence,
                prayer_time,
                &reminder,
                prayer_time
            )
            .0,
            vec![ReminderType::OnTime]
        );
    }

    #[test]
    fn saved_phase_times_apply_once_without_rearming_other_phases() {
        use chrono::Duration;
        let start = "2026-12-01T23:57:00Z".parse::<DateTime<Utc>>().unwrap();
        let occurrence = (start.date_naive(), Prayer::Isha);
        let mut fired = HashSet::new();
        let mut reminder = ReminderConfig {
            minutes_before: 15,
            after_enabled: true,
            minutes_after: 10,
            ..Default::default()
        };
        let mut check =
            |at, cfg: &ReminderConfig| due_reminders(&mut fired, occurrence, start, cfg, at).0;

        let before = start - Duration::minutes(15);
        assert!(check(before - Duration::milliseconds(1), &reminder).is_empty());
        assert_eq!(check(before, &reminder), vec![ReminderType::Before]);
        reminder.volume = 0.1;
        assert!(check(before + Duration::seconds(1), &reminder).is_empty());
        reminder.minutes_before = 5;
        assert_eq!(
            check(start - Duration::minutes(5), &reminder),
            vec![ReminderType::Before]
        );
        assert_eq!(check(start, &reminder), vec![ReminderType::OnTime]);

        reminder.after_enabled = false;
        assert!(check(start + Duration::seconds(10), &reminder).is_empty());
        let after = start + Duration::minutes(10);
        assert!(check(after, &reminder).is_empty());
        reminder.after_enabled = true;
        assert!(check(after - Duration::milliseconds(1), &reminder).is_empty());
        assert_eq!(check(after, &reminder), vec![ReminderType::After]);
        assert!(check(after + Duration::seconds(89), &reminder).is_empty());
    }

    #[test]
    fn resume_skips_expired_phases_and_never_delivers_before_after_prayer_starts() {
        use chrono::Duration;
        let start = Utc::now();
        let mut reminder = ReminderConfig {
            minutes_before: 15,
            after_enabled: true,
            minutes_after: 10,
            ..Default::default()
        };
        let check = |at, cfg: &ReminderConfig| {
            due_reminders(&mut HashSet::new(), start.date_naive(), start, cfg, at).0
        };
        assert!(check(start - Duration::minutes(5), &reminder).is_empty());
        assert!(check(
            start + Duration::minutes(10) + Duration::seconds(90),
            &reminder
        )
        .is_empty());
        reminder.minutes_before = 1;
        assert_eq!(check(start, &reminder), vec![ReminderType::OnTime]);
    }

    #[test]
    fn tooltip_formats_hours_and_minutes() {
        assert_eq!(
            format_next_prayer_tooltip("Dhuhr", Some(75)),
            "1h 15m till Dhuhr"
        );
        assert_eq!(format_next_prayer_tooltip("Asr", Some(60)), "1h till Asr");
        assert_eq!(
            format_next_prayer_tooltip("Maghrib", Some(9)),
            "9m till Maghrib"
        );
        assert_eq!(format_next_prayer_tooltip("Isha", Some(0)), "Now: Isha");
        assert_eq!(format_next_prayer_tooltip("Fajr", None), "Next: Fajr");
    }
}
