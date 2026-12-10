//! Reminder scheduling module

use chrono::{DateTime, Duration, Local, NaiveTime};
use serde::{Deserialize, Serialize};

use crate::config::ReminderConfig;
use crate::prayer::{Prayer, PrayerTimes};

/// Reminder type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReminderType {
    Before,
    OnTime,
    After,
}

impl ReminderType {
    /// The desktop poller can catch up briefly, but a before alert must precede prayer.
    pub fn is_due(
        self,
        now: DateTime<chrono::Utc>,
        deadline: DateTime<chrono::Utc>,
        prayer_time: DateTime<chrono::Utc>,
    ) -> bool {
        now >= deadline
            && now - deadline < Duration::seconds(90)
            && (self != Self::Before || now < prayer_time)
    }
}

/// Enabled reminder phases and their signed offsets from the prayer, in minutes.
pub fn reminder_offsets(config: &ReminderConfig) -> impl Iterator<Item = (ReminderType, i32)> + '_ {
    let before = config.before_enabled && config.minutes_before > 0;
    let after = config.after_enabled && config.minutes_after > 0;
    [
        (
            ReminderType::Before,
            config.minutes_before.saturating_neg(),
            before,
            config.play_sound_before,
        ),
        (ReminderType::OnTime, 0, true, config.play_adhan),
        (
            ReminderType::After,
            config.minutes_after,
            after,
            config.play_sound_after,
        ),
    ]
    .into_iter()
    .filter(move |(_, _, enabled, sound)| {
        config.enabled && *enabled && (*sound || config.show_notification)
    })
    .map(|(phase, offset, _, _)| (phase, offset))
}

/// A scheduled reminder
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reminder {
    pub prayer: Prayer,
    pub reminder_type: ReminderType,
    pub scheduled_time: DateTime<Local>,
    pub minutes_offset: i32,
    pub triggered: bool,
}

impl Reminder {
    pub fn new(
        prayer: Prayer,
        reminder_type: ReminderType,
        scheduled_time: DateTime<Local>,
        minutes_offset: i32,
    ) -> Self {
        Self {
            prayer,
            reminder_type,
            scheduled_time,
            minutes_offset,
            triggered: false,
        }
    }

    pub fn before(prayer: Prayer, prayer_time: DateTime<Local>, minutes: i32) -> Self {
        Self::new(
            prayer,
            ReminderType::Before,
            prayer_time - Duration::minutes(minutes as i64),
            -minutes,
        )
    }

    pub fn on_time(prayer: Prayer, prayer_time: DateTime<Local>) -> Self {
        Self::new(prayer, ReminderType::OnTime, prayer_time, 0)
    }

    pub fn should_trigger(&self, now: DateTime<Local>) -> bool {
        let deadline = self.scheduled_time.to_utc();
        let prayer_time = deadline - Duration::minutes(i64::from(self.minutes_offset));
        !self.triggered
            && self
                .reminder_type
                .is_due(now.to_utc(), deadline, prayer_time)
    }
}

/// Reminder event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReminderEvent {
    pub reminder: Reminder,
    pub triggered_at: DateTime<Local>,
}

/// Reminder scheduler
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReminderScheduler {
    reminders: Vec<Reminder>,
    pub muted_until: Option<DateTime<Local>>,
    pub quiet_hours_enabled: bool,
    pub quiet_hours_start: NaiveTime,
    pub quiet_hours_end: NaiveTime,
}

impl Default for ReminderScheduler {
    fn default() -> Self {
        Self {
            reminders: Vec::new(),
            muted_until: None,
            quiet_hours_enabled: false,
            quiet_hours_start: NaiveTime::from_hms_opt(22, 0, 0).unwrap(),
            quiet_hours_end: NaiveTime::from_hms_opt(6, 0, 0).unwrap(),
        }
    }
}

impl ReminderScheduler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn schedule_for_day(
        &mut self,
        prayer_times: &PrayerTimes,
        config: &std::collections::HashMap<String, ReminderConfig>,
    ) {
        let previous = std::mem::take(&mut self.reminders);

        let default_config = ReminderConfig::default();

        for prayer_info in &prayer_times.prayers {
            let prayer_name = prayer_info.prayer.name().to_lowercase();
            let prayer_config = config.get(&prayer_name).unwrap_or(&default_config);

            let prayer_time = prayer_info.time_utc.with_timezone(&Local);
            for (phase, offset) in reminder_offsets(prayer_config) {
                let deadline = prayer_time + Duration::minutes(i64::from(offset));
                let mut reminder = Reminder::new(prayer_info.prayer, phase, deadline, offset);
                reminder.triggered = previous.iter().any(|old| {
                    old.triggered
                        && old.prayer == reminder.prayer
                        && old.scheduled_time == deadline
                        && old.minutes_offset == offset
                });
                self.reminders.push(reminder);
            }
        }

        self.reminders.sort_by_key(|r| r.scheduled_time);
    }

    pub fn next_reminder(&self) -> Option<&Reminder> {
        let now = Local::now();
        self.reminders
            .iter()
            .filter(|r| !r.triggered && r.scheduled_time > now)
            .min_by_key(|r| r.scheduled_time)
    }

    pub fn check_reminders(&mut self) -> Vec<ReminderEvent> {
        let now = Local::now();
        let mut events = Vec::new();

        if let Some(muted_until) = self.muted_until {
            if now < muted_until {
                return events;
            } else {
                self.muted_until = None;
            }
        }

        if self.quiet_hours_enabled && self.is_quiet_hours(now) {
            return events;
        }

        for reminder in &mut self.reminders {
            if reminder.should_trigger(now) {
                reminder.triggered = true;
                events.push(ReminderEvent {
                    reminder: reminder.clone(),
                    triggered_at: now,
                });
            }
        }

        events
    }

    fn is_quiet_hours(&self, now: DateTime<Local>) -> bool {
        is_quiet_hours_range(now.time(), self.quiet_hours_start, self.quiet_hours_end)
    }

    pub fn mute_for(&mut self, duration: Duration) {
        self.muted_until = Some(Local::now() + duration);
    }

    pub fn unmute(&mut self) {
        self.muted_until = None;
    }

    pub fn is_muted(&self) -> bool {
        self.muted_until.is_some_and(|until| Local::now() < until)
    }

    pub fn clear(&mut self) {
        self.reminders.clear();
    }
}

/// True when `current` falls in quiet hours `[start, end)`.
/// Supports ranges that wrap midnight (e.g. 22:00 → 06:00).
/// Equal start/end is treated as disabled (never quiet).
pub fn is_quiet_hours_range(current: NaiveTime, start: NaiveTime, end: NaiveTime) -> bool {
    if start == end {
        return false;
    }
    if start < end {
        current >= start && current < end
    } else {
        current >= start || current < end
    }
}

/// Adaptive poll interval: dense near prayer/reminder edges, sparse when idle.
/// Cuts idle CPU/disk while keeping on-time accuracy within a few seconds.
pub fn adaptive_scheduler_sleep_secs(seconds_to_next_event: Option<i64>) -> u64 {
    match seconds_to_next_event {
        Some(s) if s <= 120 => 5,
        Some(s) if s <= 900 => 15,
        Some(s) if s <= 3600 => 30,
        Some(s) => ((s / 2).clamp(60, 300)) as u64,
        None => 120,
    }
}

/// Quiet-hours check from whole-hour settings stored in `AppConfig.advanced`.
pub fn is_quiet_hour(hour: u8, start_hour: u8, end_hour: u8) -> bool {
    let hour = hour.min(23);
    let start_hour = start_hour.min(23);
    let end_hour = end_hour.min(23);
    let current = NaiveTime::from_hms_opt(hour as u32, 0, 0).unwrap_or(NaiveTime::MIN);
    let start = NaiveTime::from_hms_opt(start_hour as u32, 0, 0).unwrap_or(NaiveTime::MIN);
    let end = NaiveTime::from_hms_opt(end_hour as u32, 0, 0).unwrap_or(NaiveTime::MIN);
    is_quiet_hours_range(current, start, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reminder() {
        let time = Local::now() + Duration::hours(2);
        let reminder = Reminder::before(Prayer::Fajr, time, 15);
        assert_eq!(reminder.prayer, Prayer::Fajr);
    }

    #[test]
    fn day_schedule_uses_saved_switches_offsets_and_sound_only_alerts() {
        use crate::prayer::PrayerCalculator;
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let mut day = PrayerCalculator::default()
            .calculate(date, 21.4, 39.8, None)
            .unwrap();
        day.prayers.retain(|info| info.prayer == Prayer::Sunrise);
        let start = day.get_time(Prayer::Sunrise).unwrap().time_utc;
        let mut config = std::collections::HashMap::from([(
            "sunrise".to_owned(),
            ReminderConfig {
                before_enabled: false,
                minutes_before: 15,
                play_adhan: false,
                show_notification: false,
                after_enabled: true,
                minutes_after: 12,
                play_sound_after: true,
                ..Default::default()
            },
        )]);
        let mut scheduler = ReminderScheduler::new();
        scheduler.schedule_for_day(&day, &config);
        let [after] = scheduler.reminders.as_mut_slice() else {
            panic!("expected only the after alert")
        };
        let deadline = (start + Duration::minutes(12)).with_timezone(&Local);
        assert_eq!(after.scheduled_time, deadline);
        assert_eq!(after.reminder_type, ReminderType::After);
        assert!(!after.should_trigger(deadline - Duration::milliseconds(1)));
        assert!(after.should_trigger(deadline));
        assert!(!after.should_trigger(deadline + Duration::seconds(90)));
        after.triggered = true;
        scheduler.schedule_for_day(&day, &config);
        assert!(!scheduler.reminders[0].should_trigger(deadline));
        config.get_mut("sunrise").unwrap().minutes_after = 0;
        scheduler.schedule_for_day(&day, &config);
        assert!(scheduler.reminders.is_empty());
    }

    #[test]
    fn quiet_hours_same_day_range() {
        assert!(is_quiet_hour(14, 13, 17));
        assert!(!is_quiet_hour(12, 13, 17));
        assert!(!is_quiet_hour(17, 13, 17));
    }

    #[test]
    fn quiet_hours_wrap_midnight() {
        // 22:00–06:00
        assert!(is_quiet_hour(23, 22, 6));
        assert!(is_quiet_hour(0, 22, 6));
        assert!(is_quiet_hour(5, 22, 6));
        assert!(!is_quiet_hour(6, 22, 6));
        assert!(!is_quiet_hour(12, 22, 6));
        assert!(!is_quiet_hour(21, 22, 6));
    }

    #[test]
    fn quiet_hours_equal_start_end_is_never_quiet() {
        assert!(!is_quiet_hour(22, 22, 22));
        assert!(!is_quiet_hour(0, 0, 0));
    }

    #[test]
    fn quiet_hours_blocks_scheduler_events() {
        let mut scheduler = ReminderScheduler::default();
        scheduler.quiet_hours_enabled = true;
        scheduler.quiet_hours_start = NaiveTime::from_hms_opt(0, 0, 0).unwrap();
        scheduler.quiet_hours_end = NaiveTime::from_hms_opt(23, 59, 59).unwrap();
        let past = Local::now() - Duration::minutes(1);
        scheduler
            .reminders
            .push(Reminder::on_time(Prayer::Dhuhr, past));
        assert!(scheduler.check_reminders().is_empty());
    }

    #[test]
    fn adaptive_sleep_is_dense_near_events_and_sparse_when_far() {
        assert_eq!(adaptive_scheduler_sleep_secs(Some(30)), 5);
        assert_eq!(adaptive_scheduler_sleep_secs(Some(300)), 15);
        assert_eq!(adaptive_scheduler_sleep_secs(Some(1800)), 30);
        let far = adaptive_scheduler_sleep_secs(Some(7200));
        assert!((60..=300).contains(&far));
        assert_eq!(adaptive_scheduler_sleep_secs(None), 120);
    }
}
