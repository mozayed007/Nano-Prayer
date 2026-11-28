use crate::{audio::AudioState, commands::AppState};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone, Utc};
use nano_pray_core::{
    config::AppConfig,
    hijri::HijriDate,
    prayer::{AsrMadhab, CalculationMethod, HighLatitudeRule, Prayer},
    reminder::is_quiet_hour,
    time_zone::{civil_date_at, hour_in_zone, parse_timezone},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_notification::NotificationExt;

const CATCH_UP_SECONDS: i64 = 120;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Event,
    Alarm,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Calendar {
    Gregorian,
    Hijri,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Recurrence {
    Once,
    Daily,
    Weekly,
    Yearly,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct AgendaItem {
    #[serde(default)]
    id: String,
    title: String,
    kind: Kind,
    calendar: Calendar,
    year: i32,
    month: u8,
    day: u8,
    time: Option<String>,
    recurrence: Recurrence,
    enabled: bool,
    #[serde(default)]
    play_sound: bool,
    sound_path: Option<String>,
    fajr_offset_minutes: Option<i16>,
}

impl AgendaItem {
    fn start_date(&self, hijri_offset: i32) -> Option<NaiveDate> {
        match self.calendar {
            Calendar::Gregorian => {
                NaiveDate::from_ymd_opt(self.year, self.month.into(), self.day.into())
            }
            Calendar::Hijri => {
                if !(1..=9999).contains(&self.year)
                    || !(1..=12).contains(&self.month)
                    || !(1..=30).contains(&self.day)
                {
                    return None;
                }
                let hijri = HijriDate::new(self.year, self.month, self.day);
                let nominal = hijri.to_gregorian();
                (HijriDate::from_gregorian(nominal) == hijri)
                    .then(|| nominal - Duration::days(hijri_offset.into()))
            }
        }
    }

    fn occurs_on(&self, date: NaiveDate, hijri_offset: i32) -> bool {
        let Some(start) = self.start_date(hijri_offset) else {
            return false;
        };
        if date < start {
            return false;
        }
        match self.recurrence {
            Recurrence::Once => date == start,
            Recurrence::Daily => true,
            Recurrence::Weekly => date.weekday() == start.weekday(),
            Recurrence::Yearly => match self.calendar {
                Calendar::Gregorian => {
                    date.month() == u32::from(self.month) && date.day() == u32::from(self.day)
                }
                Calendar::Hijri => {
                    let date =
                        HijriDate::from_gregorian(date + Duration::days(hijri_offset.into()));
                    date.month == self.month && date.day == self.day
                }
            },
        }
    }

    fn fixed_time(&self) -> Option<NaiveTime> {
        NaiveTime::parse_from_str(self.time.as_deref()?, "%H:%M").ok()
    }

    fn validate(&mut self) -> Result<(), String> {
        self.title = self.title.trim().to_owned();
        if self.title.is_empty() || self.title.chars().count() > 120 {
            return Err("Enter a title between 1 and 120 characters.".into());
        }
        if !(1..=9999).contains(&self.year) || self.start_date(0).is_none() {
            return Err("Enter a valid date for the selected calendar.".into());
        }
        if self.kind == Kind::Event {
            self.fajr_offset_minutes = None;
            self.play_sound = false;
            self.sound_path = None;
        }
        if let Some(offset) = self.fajr_offset_minutes {
            if !(-180..=0).contains(&offset) {
                return Err("Set a Fajr offset between -180 and 0 minutes.".into());
            }
            self.time = None;
        } else if self.time.is_some() || self.kind == Kind::Alarm {
            let time = self.fixed_time().ok_or("Enter a valid time using HH:MM.")?;
            self.time = Some(time.format("%H:%M").to_string());
        }
        if let Some(sound) = &self.sound_path {
            let path = Path::new(sound);
            let extension = path.extension().and_then(|value| value.to_str());
            if !path.is_absolute()
                || !extension.is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("mp3") || ext.eq_ignore_ascii_case("wav")
                })
            {
                return Err("Choose a local MP3 or WAV file.".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Deserialize, Serialize)]
struct Delivery {
    id: String,
    date: NaiveDate,
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct AgendaStore {
    next_id: u64,
    items: Vec<AgendaItem>,
    deliveries: Vec<Delivery>,
}

#[derive(PartialEq)]
struct ScheduleKey {
    today: NaiveDate,
    hijri_offset: i32,
    timezone: Option<String>,
    latitude: f64,
    longitude: f64,
    method: CalculationMethod,
    madhab: AsrMadhab,
    high_latitude_rule: HighLatitudeRule,
    fajr_adjustment: i32,
}

struct Occurrence {
    index: usize,
    date: NaiveDate,
    due: DateTime<Utc>,
}

struct Schedule {
    key: ScheduleKey,
    occurrences: Vec<Occurrence>,
}

#[derive(Default)]
struct Runtime {
    store: AgendaStore,
    schedule: Option<Schedule>,
}

pub struct AgendaState {
    path: PathBuf,
    runtime: Mutex<Result<Runtime, String>>,
}

impl AgendaState {
    pub fn load(app: &AppHandle) -> Result<Self, String> {
        let path = app
            .path()
            .app_config_dir()
            .map_err(|err| err.to_string())?
            .join("agenda.json");
        Ok(Self::load_path(path))
    }

    fn load_path(path: PathBuf) -> Self {
        let runtime = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(|store| Runtime {
                    store,
                    schedule: None,
                })
                .map_err(|err| format!("Can't read saved Agenda: {err}")),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(Runtime::default()),
            Err(err) => Err(format!("Can't read saved Agenda: {err}")),
        };
        if let Err(err) = &runtime {
            tracing::error!("Agenda is unavailable: {err}");
        }
        Self {
            path,
            runtime: Mutex::new(runtime),
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, Result<Runtime, String>>, String> {
        self.runtime.lock().map_err(|err| err.to_string())
    }

    fn save(&self, store: &AgendaStore) -> Result<(), String> {
        let raw = serde_json::to_vec(store).map_err(|err| err.to_string())?;
        write_store(&self.path, &raw).map_err(|err| format!("Can't save Agenda: {err}"))
    }

    pub fn day_counts(
        &self,
        offset: i32,
        first: NaiveDate,
        last: NaiveDate,
    ) -> Result<BTreeMap<String, usize>, String> {
        let guard = self.lock()?;
        let runtime = guard.as_ref().map_err(Clone::clone)?;
        let mut counts = BTreeMap::new();
        for date in first.iter_days().take_while(|date| *date <= last) {
            let count = runtime
                .store
                .items
                .iter()
                .filter(|item| item.enabled && item.occurs_on(date, offset))
                .count();
            if count > 0 {
                counts.insert(date.to_string(), count);
            }
        }
        Ok(counts)
    }
}

fn write_store(path: &Path, raw: &[u8]) -> std::io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| std::io::Error::other("Missing Agenda directory"))?;
    fs::create_dir_all(directory)?;
    let temp_path = path.with_extension("json.tmp");
    let mut file = File::create(&temp_path)?;
    file.write_all(raw)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp_path, path)
}

#[tauri::command]
pub fn get_agenda(agenda: State<'_, AgendaState>) -> Result<Vec<AgendaItem>, String> {
    let guard = agenda.lock()?;
    let runtime = guard.as_ref().map_err(Clone::clone)?;
    Ok(runtime.store.items.clone())
}

#[tauri::command]
pub fn get_agenda_for_day(
    date: String,
    agenda: State<'_, AgendaState>,
    app_state: State<'_, AppState>,
) -> Result<Vec<AgendaItem>, String> {
    let date = NaiveDate::parse_from_str(&date, "%Y-%m-%d")
        .map_err(|_| "Enter a valid Gregorian date.")?;
    let offset = app_state
        .config
        .lock()
        .map_err(|err| err.to_string())?
        .effective_hijri_offset();
    let guard = agenda.lock()?;
    let runtime = guard.as_ref().map_err(Clone::clone)?;
    Ok(runtime
        .store
        .items
        .iter()
        .filter(|item| item.enabled && item.occurs_on(date, offset))
        .cloned()
        .collect())
}

#[tauri::command]
pub fn save_agenda_item(
    mut item: AgendaItem,
    agenda: State<'_, AgendaState>,
    app_state: State<'_, AppState>,
) -> Result<AgendaItem, String> {
    item.validate()?;
    let mut guard = agenda.lock()?;
    let runtime = guard.as_mut().map_err(|err| err.clone())?;
    let mut store = runtime.store.clone();
    if item.id.is_empty() {
        store.next_id = store
            .next_id
            .checked_add(1)
            .ok_or("Agenda identifier limit reached.")?;
        item.id = format!("agenda-{}", store.next_id);
        store.items.push(item.clone());
    } else {
        let existing = store
            .items
            .iter_mut()
            .find(|existing| existing.id == item.id)
            .ok_or("Agenda item no longer exists.")?;
        *existing = item.clone();
    }
    agenda.save(&store)?;
    runtime.store = store;
    runtime.schedule = None;
    app_state.scheduler_wakeup.notify_one();
    Ok(item)
}

#[tauri::command]
pub fn delete_agenda_item(
    id: String,
    agenda: State<'_, AgendaState>,
    app_state: State<'_, AppState>,
) -> Result<(), String> {
    let mut guard = agenda.lock()?;
    let runtime = guard.as_mut().map_err(|err| err.clone())?;
    let mut store = runtime.store.clone();
    store.items.retain(|item| item.id != id);
    if store.items.len() != runtime.store.items.len() {
        store.deliveries.retain(|delivery| delivery.id != id);
        agenda.save(&store)?;
        runtime.store = store;
        runtime.schedule = None;
        app_state.scheduler_wakeup.notify_one();
    }
    Ok(())
}

fn resolve_wall_time(
    zone: &impl TimeZone,
    date: NaiveDate,
    time: NaiveTime,
) -> Option<DateTime<Utc>> {
    // The first occurrence wins when clocks repeat an hour. In a spring-forward gap,
    // use the first valid minute on the same day.
    let mut wall_time = date.and_time(time);
    while wall_time.date() == date {
        if let Some(resolved) = zone.from_local_datetime(&wall_time).earliest() {
            return Some(resolved.to_utc());
        }
        wall_time = wall_time.checked_add_signed(Duration::minutes(1))?;
    }
    None
}

fn build_schedule(key: ScheduleKey, items: &[AgendaItem], config: &AppConfig) -> Schedule {
    let timezone = key.timezone.as_deref().and_then(parse_timezone);
    let calc = crate::calendar::calculator(config);
    let mut fajr_times = HashMap::new();
    let mut occurrences = Vec::new();
    for (index, item) in items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.enabled && item.kind == Kind::Alarm)
    {
        // Yesterday covers late alarms after midnight. Tomorrow covers Suhoor when
        // an offset puts the alarm on the civil evening before Fajr.
        for date in [key.today.pred_opt(), Some(key.today), key.today.succ_opt()]
            .into_iter()
            .flatten()
        {
            if !item.occurs_on(date, key.hijri_offset) {
                continue;
            }
            let due = if let Some(offset) = item.fajr_offset_minutes {
                let fajr = fajr_times.entry(date).or_insert_with(|| {
                    calc.calculate(date, key.latitude, key.longitude, None)
                        .ok()
                        .and_then(|times| times.get_time(Prayer::Fajr).map(|fajr| fajr.time_utc))
                });
                fajr.map(|time| time + Duration::minutes(offset.into()))
            } else {
                item.fixed_time().and_then(|time| match timezone {
                    Some(zone) => resolve_wall_time(&zone, date, time),
                    None => resolve_wall_time(&Local, date, time),
                })
            };
            if let Some(due) = due {
                occurrences.push(Occurrence { index, date, due });
            }
        }
    }
    occurrences.sort_unstable_by_key(|occurrence| occurrence.due);
    Schedule { key, occurrences }
}

/// Run custom alarms on the native scheduler, even when there is no window.
pub fn tick(app: &AppHandle, config: &AppConfig, now: DateTime<Utc>) -> Option<i64> {
    let agenda = app.state::<AgendaState>();
    let (next_wake, due) = collect_due(&agenda, config, now)?;
    for item in due {
        deliver(app, config, item);
    }
    next_wake
}

fn collect_due(
    agenda: &AgendaState,
    config: &AppConfig,
    now: DateTime<Utc>,
) -> Option<(Option<i64>, Vec<AgendaItem>)> {
    let mut guard = agenda.lock().ok()?;
    let runtime = guard.as_mut().ok()?;
    if runtime.store.items.is_empty() {
        return None;
    }
    let timezone_name = config.effective_timezone().or_else(|| {
        config
            .current_location()
            .is_none()
            .then(|| "Asia/Riyadh".to_owned())
    });
    let timezone = timezone_name.as_deref().and_then(parse_timezone);
    let today = civil_date_at(now, timezone);
    let (latitude, longitude) = crate::calendar::coordinates(config);
    let key = ScheduleKey {
        today,
        hijri_offset: config.effective_hijri_offset(),
        timezone: timezone_name,
        latitude,
        longitude,
        method: config.effective_calculation_method(),
        madhab: config.asr_madhab,
        high_latitude_rule: config.high_latitude_rule,
        fajr_adjustment: config.prayer_adjustments.fajr,
    };
    if !runtime
        .schedule
        .as_ref()
        .is_some_and(|schedule| schedule.key == key)
    {
        runtime.schedule = Some(build_schedule(key, &runtime.store.items, config));
    }
    let schedule = runtime.schedule.as_ref()?;
    let cutoff = now - Duration::seconds(CATCH_UP_SECONDS);
    let recent_index = schedule
        .occurrences
        .partition_point(|occurrence| occurrence.due < cutoff);
    let upcoming = &schedule.occurrences[recent_index..];
    let future_index = upcoming.partition_point(|occurrence| occurrence.due <= now);
    let next_wake = upcoming
        .get(future_index)
        .map(|occurrence| (occurrence.due - now).num_seconds().max(1));
    let due = &upcoming[..future_index];
    if due.is_empty()
        || config.advanced.muted
        || (config.advanced.quiet_hours_enabled
            && is_quiet_hour(
                hour_in_zone(now, timezone) as u8,
                config.advanced.quiet_hours_start,
                config.advanced.quiet_hours_end,
            ))
    {
        return Some((next_wake, Vec::new()));
    }

    let mut pending = Vec::new();
    let mut deliveries = Vec::new();
    for occurrence in due {
        let item = &runtime.store.items[occurrence.index];
        if !runtime
            .store
            .deliveries
            .iter()
            .any(|delivery| delivery.id == item.id && delivery.date == occurrence.date)
        {
            pending.push(item.clone());
            deliveries.push(Delivery {
                id: item.id.clone(),
                date: occurrence.date,
            });
        }
    }
    if !pending.is_empty() {
        let mut store = runtime.store.clone();
        store
            .deliveries
            .retain(|entry| entry.date >= today - Duration::days(8));
        store.deliveries.extend(deliveries);
        if let Err(err) = agenda.save(&store) {
            tracing::error!("Failed to record Agenda delivery: {err}");
            return Some((Some(next_wake.map_or(30, |wake| wake.min(30))), Vec::new()));
        }
        runtime.store = store;
    }
    Some((next_wake, pending))
}

fn deliver(app: &AppHandle, config: &AppConfig, item: AgendaItem) {
    if config.notifications.enabled {
        if let Err(err) = app
            .notification()
            .builder()
            .title(&item.title)
            .body("NanoPrayer")
            .show()
        {
            tracing::warn!("Agenda notification could not be shown: {err}");
        }
    }
    if item.play_sound {
        let volume = config.audio.global_volume;
        let audio = app.state::<AudioState>();
        let result = match item.sound_path.map(PathBuf::from) {
            Some(path) => audio.0.play_file(path, volume),
            None => audio
                .0
                .play_embedded(include_bytes!("../assets/classic_alarm.mp3"), volume),
        };
        if let Err(err) = result {
            tracing::warn!("Agenda sound could not be played: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nano_pray_core::location::{Coordinates, SavedLocation};
    use nano_pray_core::prayer::PrayerCalculator;
    use serde_json::json;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    fn alarm() -> AgendaItem {
        serde_json::from_value(json!({
            "id": "agenda-1", "title": "Daily Quran reading", "kind": "alarm",
            "calendar": "gregorian", "year": 2024, "month": 3, "day": 10,
            "time": "02:30", "recurrence": "daily", "enabled": true
        }))
        .unwrap()
    }

    #[test]
    fn typed_calendar_dates_and_yearly_recurrence() {
        let mut item = alarm();
        item.calendar = Calendar::Hijri;
        item.year = 1445;
        item.month = 9;
        item.day = 1;
        item.recurrence = Recurrence::Yearly;
        item.validate().unwrap();
        let next_year = HijriDate::new(1446, 9, 1).to_gregorian() - Duration::days(1);
        assert!(item.occurs_on(next_year, 1));
        assert!(!item.occurs_on(next_year, 0));
        assert!(!item.occurs_on(HijriDate::new(1444, 9, 1).to_gregorian(), 0));
        item.month = 2;
        item.day = 30;
        assert!(item.validate().is_err());

        item.calendar = Calendar::Gregorian;
        item.year = 2024;
        item.month = 2;
        item.day = 29;
        item.validate().unwrap();
        assert!(item.occurs_on(date(2028, 2, 29), 0));
        assert!(!item.occurs_on(date(2025, 2, 28), 0));
        item.year = 2025;
        assert!(item.validate().is_err());
    }

    #[test]
    fn wall_time_uses_first_valid_minute_in_gap_and_first_hour_in_fold() {
        let timezone = parse_timezone("America/New_York").unwrap();
        let time = NaiveTime::from_hms_opt(2, 30, 0).unwrap();
        assert_eq!(
            resolve_wall_time(&timezone, date(2024, 3, 10), time),
            Utc.with_ymd_and_hms(2024, 3, 10, 7, 0, 0).single()
        );
        let time = NaiveTime::from_hms_opt(1, 30, 0).unwrap();
        assert_eq!(
            resolve_wall_time(&timezone, date(2024, 11, 3), time),
            Utc.with_ymd_and_hms(2024, 11, 3, 5, 30, 0).single()
        );
    }

    #[test]
    fn fajr_relative_alarm_uses_adjusted_prayer_time() {
        let mut item = alarm();
        item.fajr_offset_minutes = Some(-45);
        item.validate().unwrap();
        assert!(item.time.is_none());
        let today = date(2024, 3, 10);
        let mut config = AppConfig::default();
        config.calculation_method = CalculationMethod::Egyptian;
        config.prayer_adjustments.fajr = 8;
        config.add_location(SavedLocation::new(
            "Cairo".to_owned(),
            Coordinates::new(30.0444, 31.2357),
            "Africa/Cairo".to_owned(),
        ));
        let key = ScheduleKey {
            today,
            hijri_offset: 0,
            timezone: Some("Africa/Cairo".into()),
            latitude: 30.0444,
            longitude: 31.2357,
            method: CalculationMethod::Egyptian,
            madhab: AsrMadhab::Shafi,
            high_latitude_rule: HighLatitudeRule::MiddleOfTheNight,
            fajr_adjustment: config.prayer_adjustments.fajr,
        };
        let times = PrayerCalculator::new()
            .with_method(key.method)
            .calculate(today, key.latitude, key.longitude, None)
            .unwrap();
        let expected = times.get_time(Prayer::Fajr).unwrap().time_utc + Duration::minutes(8 - 45);
        let schedule = build_schedule(key, &[item], &config);
        let occurrence = schedule
            .occurrences
            .iter()
            .find(|occurrence| occurrence.date == today)
            .unwrap();
        assert_eq!(occurrence.due, expected);
    }

    #[test]
    fn persisted_alarm_is_not_delivered_again_after_reload() {
        let tag = Utc::now().timestamp_nanos_opt().unwrap();
        let directory = std::env::temp_dir().join(format!(
            "nanoprayer-agenda-test-{}-{tag}",
            std::process::id()
        ));
        let path = directory.join("agenda.json");
        let agenda = AgendaState::load_path(path.clone());
        agenda
            .save(&AgendaStore {
                next_id: 1,
                items: vec![alarm()],
                deliveries: Vec::new(),
            })
            .unwrap();
        let agenda = AgendaState::load_path(path.clone());
        let mut config = AppConfig::default();
        config.add_location(SavedLocation::new(
            "New York".to_owned(),
            Coordinates::new(40.71, -74.00),
            "America/New_York".to_owned(),
        ));
        let before = Utc.with_ymd_and_hms(2024, 3, 10, 6, 59, 57).unwrap();
        let (wake, due) = collect_due(&agenda, &config, before).unwrap();
        assert_eq!(wake, Some(3));
        assert!(due.is_empty());

        let trigger = before + Duration::seconds(3);
        assert_eq!(collect_due(&agenda, &config, trigger).unwrap().1.len(), 1);
        drop(agenda);
        let agenda = AgendaState::load_path(path.clone());
        assert!(
            collect_due(&agenda, &config, trigger + Duration::seconds(20))
                .unwrap()
                .1
                .is_empty()
        );
        let next_day = Utc.with_ymd_and_hms(2024, 3, 11, 6, 30, 0).unwrap();
        assert_eq!(collect_due(&agenda, &config, next_day).unwrap().1.len(), 1);
        assert_eq!(
            agenda
                .day_counts(0, date(2024, 3, 9), date(2024, 3, 11))
                .unwrap()
                .values()
                .sum::<usize>(),
            2
        );

        fs::remove_file(path).unwrap();
        fs::remove_dir(directory).unwrap();
    }
}
