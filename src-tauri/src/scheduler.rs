use crate::audio::AudioState;
use crate::commands::AppState;
use crate::prayer_alert::{self, AlertKind, Occurrence};
use chrono::{DateTime, NaiveDate, Utc};
use nano_pray_core::config::{AppConfig, ReminderConfig};
use nano_pray_core::prayer::{Prayer, PrayerInfo, PrayerTimes, QiyamWindow};
use nano_pray_core::reminder::{adaptive_scheduler_sleep_secs, is_quiet_hour};
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

pub struct Scheduler {
    app: AppHandle,
    schedule: Option<PrayerSchedule>,
    fired_reminders: HashSet<(NaiveDate, Prayer, &'static str)>,
    last_reminder_signatures: HashMap<Prayer, ReminderSignature>,
    last_tooltip: Option<String>,
    fired_qiyam: HashSet<(NaiveDate, &'static str)>,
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

#[derive(Clone, PartialEq, Eq)]
struct ReminderSignature {
    enabled: bool,
    before_enabled: bool,
    minutes_before: i32,
    play_sound_before: bool,
    play_adhan: bool,
    after_enabled: bool,
    minutes_after: i32,
    play_sound_after: bool,
    custom_sound: Option<String>,
    custom_reminder_sound: Option<String>,
    volume_bits: u32,
    show_notification: bool,
}

impl ReminderSignature {
    fn from_config(config: &ReminderConfig) -> Self {
        Self {
            enabled: config.enabled,
            before_enabled: config.before_enabled,
            minutes_before: config.minutes_before,
            play_sound_before: config.play_sound_before,
            play_adhan: config.play_adhan,
            after_enabled: config.after_enabled,
            minutes_after: config.minutes_after,
            play_sound_after: config.play_sound_after,
            custom_sound: config
                .custom_sound
                .as_ref()
                .map(|path| path.to_string_lossy().to_string()),
            custom_reminder_sound: config
                .custom_reminder_sound
                .as_ref()
                .map(|path| path.to_string_lossy().to_string()),
            volume_bits: config.volume.to_bits(),
            show_notification: config.show_notification,
        }
    }
}

impl Scheduler {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            schedule: None,
            fired_reminders: HashSet::new(),
            last_reminder_signatures: HashMap::new(),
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
        let config = state.config.lock().map_err(|e| e.to_string())?.clone();

        let now = Utc::now();
        let agenda_edge = crate::agenda::tick(&self.app, &config, now);
        let today = crate::calendar::civil_today(&config, now);
        let mut schedule = self.schedule.take();
        if !schedule
            .as_ref()
            .is_some_and(|schedule| schedule.today == today)
        {
            let cutoff = today - chrono::Duration::days(2);
            self.fired_reminders.retain(|(date, _, _)| *date >= cutoff);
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
                    if let Some(event_in) = seconds_to_reminder_edge(prayer_info, &reminder, now) {
                        nearest_event_secs = nearest_event_secs.into_iter().chain([event_in]).min();
                    }
                    self.check_prayer(day.date, &reminder, prayer_info, now);
                }
            }

            let qiyam = config.reminder_for("qiyam");
            for (evening, window) in &schedule.qiyam {
                let edge = self.check_qiyam(*evening, window.start_utc, &qiyam, now);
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
                );
            }
        }

        let nearest_event_secs = nearest_event_secs
            .into_iter()
            .chain(next_repeat.map(|deadline| (deadline - now).num_seconds()))
            .min();
        adaptive_scheduler_sleep_secs(nearest_event_secs)
    }

    fn check_qiyam(
        &mut self,
        evening: NaiveDate,
        start: DateTime<Utc>,
        reminder: &ReminderConfig,
        now: DateTime<Utc>,
    ) -> Option<i64> {
        let mut next = None;
        let phases = [
            (
                "before",
                reminder.before_enabled && reminder.minutes_before > 0,
                -i64::from(reminder.minutes_before),
                reminder.play_sound_before,
                "Qiyam starts soon",
            ),
            ("on_time", true, 0, reminder.play_adhan, "Qiyam time begins"),
            (
                "after",
                reminder.after_enabled && reminder.minutes_after > 0,
                i64::from(reminder.minutes_after),
                reminder.play_sound_after,
                "Qiyam reminder",
            ),
        ];
        for (phase, enabled, offset, sound, message) in phases {
            if !enabled || (!sound && !reminder.show_notification) {
                continue;
            }
            let seconds = (start + chrono::Duration::minutes(offset) - now).num_seconds();
            if seconds > 0 {
                next = next.into_iter().chain([seconds]).min();
            } else if due_now(seconds) && self.fired_qiyam.insert((evening, phase)) {
                if reminder.show_notification {
                    let _ = self.send_notification("Qiyam", message);
                }
                if sound {
                    let file = if phase == "on_time" {
                        &reminder.custom_sound
                    } else {
                        &reminder.custom_reminder_sound
                    };
                    let state = self.app.state::<AudioState>();
                    if let Some(path) = file.as_ref().and_then(|p| p.canonicalize().ok()) {
                        let _ = state.0.play_file(path, reminder.volume);
                    } else {
                        let _ = state.0.play_embedded(
                            include_bytes!("../assets/classic_alarm.mp3"),
                            reminder.volume,
                        );
                    }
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
    ) {
        let signature = ReminderSignature::from_config(reminder_config);

        if self
            .last_reminder_signatures
            .get(&info.prayer)
            .is_some_and(|previous| previous != &signature)
        {
            self.fired_reminders
                .retain(|(_, prayer, _)| *prayer != info.prayer);
            tracing::info!("Reminder config updated for {}", info.prayer);
        }
        self.last_reminder_signatures.insert(info.prayer, signature);

        if !reminder_config.enabled {
            return;
        }

        // Absolute countdown from UTC (DST-safe); do not use wall-clock Local diffs.
        let occurrence = Occurrence {
            date,
            prayer: info.prayer,
        };
        let diff_secs = info.time_utc.signed_duration_since(now).num_seconds();
        let diff = diff_secs / 60; // minutes for message text

        // 1. "Before" reminder — fires once per prayer per day
        let before_window_secs = (reminder_config.minutes_before as i64).saturating_mul(60);
        if reminder_config.before_enabled
            && reminder_config.minutes_before > 0
            && diff_secs > 0
            && diff_secs <= before_window_secs
        {
            let key = (date, info.prayer, "before");
            if !self.fired_reminders.contains(&key) {
                let title = format!("{} Reminder", info.prayer);
                let body = format!(
                    "{} is in {} minutes at {}",
                    info.prayer,
                    diff,
                    info.time.format("%H:%M")
                );

                self.dispatch_alert(occurrence, AlertKind::Before, reminder_config, title, body);

                self.fired_reminders.insert(key);
            }
        }

        // 2. "On time" reminder — fires once per prayer per day.
        // Use a 90s window so adaptive polling (5s near edge) does not miss the moment.
        if due_now(diff_secs) && self.fired_reminders.insert((date, info.prayer, "on_time")) {
            let title = format!("Time for {}", info.prayer);
            let body = format!("It is now time for {}", info.prayer);

            self.dispatch_alert(occurrence, AlertKind::OnTime, reminder_config, title, body);

            // Also mark "before" as done so it doesn't fire if scheduler catches up
            self.fired_reminders.insert((date, info.prayer, "before"));
        }

        // 3. "After" reminder — fires once per prayer per day
        let after_delay_secs = i64::from(reminder_config.minutes_after) * 60;
        if reminder_config.after_enabled
            && reminder_config.minutes_after > 0
            && due_now(diff_secs + after_delay_secs)
        {
            let key = (date, info.prayer, "after");
            if !self.fired_reminders.contains(&key) {
                let past_minutes = -diff;
                let title = format!("{} Passed", info.prayer);
                let body = format!(
                    "{} was {} minutes ago at {}",
                    info.prayer,
                    past_minutes,
                    info.time.format("%H:%M")
                );

                self.dispatch_alert(occurrence, AlertKind::After, reminder_config, title, body);

                self.fired_reminders.insert(key);
            }
        }
    }

    fn dispatch_alert(
        &self,
        occurrence: Occurrence,
        kind: AlertKind,
        reminder: &ReminderConfig,
        title: String,
        body: String,
    ) {
        let state = self.app.state::<AppState>();
        let Ok(mut alerts) = state.alerts.lock() else {
            tracing::error!("Prayer alert state unavailable");
            return;
        };
        // A settings edit can clear fired phases while the original on-time window is still due.
        if matches!(kind, AlertKind::OnTime | AlertKind::After) && alerts.overrides_after(occurrence) {
            return;
        }
        let sound = match kind {
            AlertKind::OnTime if reminder.play_adhan => {
                self.trigger_adhan(occurrence.prayer, reminder)
            }
            AlertKind::Before if reminder.play_sound_before => {
                self.trigger_beep(occurrence.prayer, reminder)
            }
            AlertKind::After | AlertKind::Repeat if reminder.play_sound_after => {
                self.trigger_beep(occurrence.prayer, reminder)
            }
            _ => Ok(()),
        };
        if let Err(error) = sound {
            tracing::warn!("Could not play prayer alert audio: {error}");
        }
        if reminder.show_notification {
            let alert = alerts.open(occurrence, kind, title, body, Utc::now());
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

    /// Plays the adhan sound (for on-time prayer alerts).
    fn trigger_adhan(&self, prayer: Prayer, reminder: &ReminderConfig) -> Result<(), String> {
        let audio_state = self.app.state::<AudioState>();
        let mut played_custom = false;
        if let Some(path) = &reminder.custom_sound {
            match std::path::PathBuf::from(path).canonicalize() {
                Ok(path_buf) => {
                    let _ = audio_state.0.play_file(path_buf, reminder.volume);
                    played_custom = true;
                }
                Err(_) => {
                    tracing::warn!(
                        "Custom adhan sound '{:?}' not found for {}, falling back to default",
                        path,
                        prayer
                    );
                }
            }
        }
        if !played_custom {
            tracing::info!("Playing Default Adhan for {}", prayer);
            let bytes = crate::audio::default_adhan_bytes(prayer == Prayer::Fajr);
            let _ = audio_state.0.play_embedded(bytes, reminder.volume);
        }
        Ok(())
    }

    /// Plays a beep/alarm sound (for before/after reminders).
    fn trigger_beep(&self, prayer: Prayer, reminder: &ReminderConfig) -> Result<(), String> {
        let audio_state = self.app.state::<AudioState>();
        if let Some(path) = &reminder.custom_reminder_sound {
            if let Ok(path_buf) = std::path::PathBuf::from(path).canonicalize() {
                tracing::info!("Playing custom reminder sound for {}", prayer);
                let _ = audio_state.0.play_file(path_buf, reminder.volume);
            } else {
                tracing::warn!(
                    "Custom reminder sound not found for {}, falling back to classic alarm",
                    prayer
                );
                let bytes = include_bytes!("../assets/classic_alarm.mp3").as_slice();
                let _ = audio_state.0.play_embedded(bytes, reminder.volume);
            }
        } else {
            tracing::info!("Playing classic alarm reminder for {}", prayer);
            let bytes = include_bytes!("../assets/classic_alarm.mp3").as_slice();
            let _ = audio_state.0.play_embedded(bytes, reminder.volume);
        }
        Ok(())
    }
}

fn due_now(seconds_until: i64) -> bool {
    (-89..=0).contains(&seconds_until)
}

/// Seconds until the next before/on-time/after edge for this prayer (for adaptive sleep).
fn seconds_to_reminder_edge(
    info: &PrayerInfo,
    reminder: &ReminderConfig,
    now: DateTime<Utc>,
) -> Option<i64> {
    if !reminder.enabled {
        return None;
    }
    let diff_secs = info.time_utc.signed_duration_since(now).num_seconds();
    [
        Some(diff_secs),
        (reminder.before_enabled && reminder.minutes_before > 0)
            .then_some(diff_secs - i64::from(reminder.minutes_before) * 60),
        (reminder.after_enabled && reminder.minutes_after > 0)
            .then_some(diff_secs + i64::from(reminder.minutes_after) * 60),
    ]
    .into_iter()
    .flatten()
    .filter(|s| *s >= 0)
    .min()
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
    use super::{due_now, format_next_prayer_tooltip, PrayerSchedule};
    use chrono::{DateTime, Utc};
    use nano_pray_core::{config::AppConfig, prayer::Prayer};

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
        assert!(due_now(
            (late_isha.time_utc - (now + chrono::Duration::minutes(5))).num_seconds()
        ));
    }

    #[test]
    fn after_reminder_waits_for_its_delay() {
        let delay = 15 * 60;
        assert!(!due_now(-1 + delay));
        assert!(!due_now(-899 + delay));
        assert!(due_now(-900 + delay));
        assert!(due_now(-930 + delay));
        assert!(!due_now(-990 + delay));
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
