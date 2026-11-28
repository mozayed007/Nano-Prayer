use crate::agenda::AgendaState;
use crate::commands::{prayer_response, AppState, PrayerTimesResponse};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use nano_pray_core::config::AppConfig;
use nano_pray_core::hijri::{apply_offset, HijriDate};
use nano_pray_core::prayer::PrayerCalculator;
use nano_pray_core::time_zone::{civil_date_at, parse_timezone};
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub struct CalendarMonth {
    today: NaiveDate,
    days: Vec<CalendarDate>,
}

#[derive(Serialize)]
struct CalendarDate {
    date: NaiveDate,
    hijri: CalendarHijri,
    moon_phase: &'static str,
    observances: Vec<&'static str>,
    agenda_count: usize,
}

#[derive(Serialize)]
struct CalendarHijri {
    year: i32,
    month: u8,
    day: u8,
    month_name: &'static str,
    formatted: String,
    formatted_arabic: String,
}

#[derive(Serialize)]
pub struct CalendarDay {
    date: NaiveDate,
    prayers: Option<PrayerTimesResponse>,
    qiyam: Option<QiyamTime>,
}

#[derive(Serialize)]
pub struct TodayExtras {
    moon_phase: &'static str,
    qiyam: Option<QiyamTime>,
}

#[derive(Serialize)]
struct QiyamTime {
    start: String,
    end: String,
    end_utc: DateTime<Utc>,
}

pub(crate) fn calculator(config: &AppConfig) -> PrayerCalculator {
    PrayerCalculator::new()
        .with_method(config.effective_calculation_method())
        .with_madhab(config.asr_madhab)
        .with_high_latitude_rule(config.high_latitude_rule)
        .with_adjustments(config.prayer_adjustments)
        .with_timezone(config.effective_timezone().or_else(|| {
            config
                .current_location()
                .is_none()
                .then(|| "Asia/Riyadh".to_owned())
        }))
}

pub(crate) fn coordinates(config: &AppConfig) -> (f64, f64) {
    config.current_location().map_or((21.4225, 39.8262), |loc| {
        (loc.coordinates.latitude, loc.coordinates.longitude)
    })
}

pub(crate) fn civil_today(config: &AppConfig, now: DateTime<Utc>) -> NaiveDate {
    let timezone = config.effective_timezone();
    let zone = timezone
        .as_deref()
        .or_else(|| config.current_location().is_none().then_some("Asia/Riyadh"));
    civil_date_at(now, zone.and_then(parse_timezone))
}

fn snapshot(state: &AppState) -> Result<AppConfig, String> {
    state
        .config
        .lock()
        .map(|config| config.clone())
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_calendar_month(
    state: State<'_, AppState>,
    agenda: State<'_, AgendaState>,
    year: i32,
    month: u32,
) -> Result<CalendarMonth, String> {
    let config = snapshot(&state)?;
    let first = NaiveDate::from_ymd_opt(year, month, 1).ok_or("Invalid calendar month.")?;
    if !(1900..=2100).contains(&year) {
        return Err("Choose a year between 1900 and 2100.".into());
    }
    let next = first
        .checked_add_months(chrono::Months::new(1))
        .ok_or("Invalid calendar month.")?;
    let last = next.pred_opt().ok_or("Invalid calendar month.")?;
    let offset = config.effective_hijri_offset();
    let counts = agenda.day_counts(offset, first, last).unwrap_or_default();
    let days = first
        .iter_days()
        .take_while(|date| *date < next)
        .map(|date| {
            let hijri = apply_offset(HijriDate::from_gregorian(date), offset);
            CalendarDate {
                date,
                hijri: CalendarHijri {
                    year: hijri.year,
                    month: hijri.month,
                    day: hijri.day,
                    month_name: hijri.month_name_english(),
                    formatted: hijri.format(),
                    formatted_arabic: hijri.format_arabic(),
                },
                moon_phase: moon_phase(date.and_hms_opt(12, 0, 0).expect("valid noon").and_utc()),
                observances: observances(hijri).to_vec(),
                agenda_count: counts.get(&date.to_string()).copied().unwrap_or(0),
            }
        })
        .collect();
    Ok(CalendarMonth {
        today: civil_today(&config, Utc::now()),
        days,
    })
}

#[tauri::command]
pub fn get_calendar_day(state: State<'_, AppState>, date: String) -> Result<CalendarDay, String> {
    let date =
        NaiveDate::parse_from_str(&date, "%Y-%m-%d").map_err(|_| "Invalid calendar date.")?;
    if !(1900..=2100).contains(&date.year()) {
        return Err("Choose a year between 1900 and 2100.".into());
    }
    let config = snapshot(&state)?;
    let calc = calculator(&config);
    let (lat, lng) = coordinates(&config);
    let name = config.current_location().map(|loc| loc.name.clone());
    let prayers = calc
        .calculate(date, lat, lng, name)
        .map(|times| prayer_response(&calc, times));
    if let Err(ref error) = prayers {
        tracing::debug!("Prayer timetable unavailable for {date}: {error}");
    }
    Ok(CalendarDay {
        date,
        prayers: prayers.ok(),
        qiyam: qiyam_time(&config, &calc, date),
    })
}

#[tauri::command]
pub fn get_today_extras(state: State<'_, AppState>) -> Result<TodayExtras, String> {
    let config = snapshot(&state)?;
    let calc = calculator(&config);
    let now = Utc::now();
    let today = civil_today(&config, now);
    let previous = today
        .pred_opt()
        .and_then(|date| qiyam_time(&config, &calc, date));
    let qiyam = previous
        .filter(|time| time.end_utc > now)
        .or_else(|| qiyam_time(&config, &calc, today));
    Ok(TodayExtras {
        moon_phase: moon_phase(now),
        qiyam,
    })
}

fn qiyam_time(
    config: &AppConfig,
    calc: &PrayerCalculator,
    evening: NaiveDate,
) -> Option<QiyamTime> {
    let (lat, lng) = coordinates(config);
    let window = calc
        .qiyam_on(evening, lat, lng, config.qiyam_start_offset_minutes)
        .ok()?;
    Some(QiyamTime {
        start: calc.format_prayer_hm(window.start_utc),
        end: calc.format_prayer_hm(window.end_utc),
        end_utc: window.end_utc,
    })
}

fn moon_phase(instant: DateTime<Utc>) -> &'static str {
    const SYNODIC_CYCLE_DAYS: f64 = 29.530_588_853;
    const SECONDS_PER_DAY: f64 = 86_400.0;
    // Reference new moon: 2000-01-06 18:14 UTC.
    const NEW_MOON_EPOCH: i64 = 947_182_440;
    let cycles =
        (instant.timestamp() - NEW_MOON_EPOCH) as f64 / SECONDS_PER_DAY / SYNODIC_CYCLE_DAYS;
    const PHASES: [&str; 8] = [
        "New moon",
        "Waxing crescent",
        "First quarter",
        "Waxing gibbous",
        "Full moon",
        "Waning gibbous",
        "Last quarter",
        "Waning crescent",
    ];
    PHASES[(cycles.rem_euclid(1.0) * 8.0).round() as usize % PHASES.len()]
}

fn observances(hijri: HijriDate) -> &'static [&'static str] {
    match (hijri.month, hijri.day) {
        (1, 1) => &["Islamic New Year"],
        (1, 10) => &["Ashura"],
        (9, 1) => &["Ramadan begins"],
        (10, 1) => &["Eid al-Fitr"],
        (12, 9) => &["Day of Arafah"],
        (12, 10) => &["Eid al-Adha"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_match_reference_dates() {
        for (date, expected) in [
            ("2000-01-06T18:14:00Z", "New moon"),
            ("2026-06-15T08:00:00Z", "New moon"),
            ("2026-06-29T23:00:00Z", "Full moon"),
        ] {
            assert_eq!(moon_phase(date.parse().unwrap()), expected);
        }
    }

    #[test]
    fn default_calendar_day_follows_makkah_midnight() {
        let mut config = AppConfig::default();
        config.locations.clear();
        let utc = "2026-11-27T21:00:00Z".parse().unwrap();
        assert_eq!(civil_today(&config, utc).to_string(), "2026-11-28");
    }
}
