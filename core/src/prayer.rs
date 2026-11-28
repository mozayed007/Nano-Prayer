//! Prayer time calculation module using the salah crate

use chrono::{DateTime, Duration, FixedOffset, NaiveDate, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::fmt;

use crate::time_zone::{civil_date_at, format_hm, parse_timezone, wall_time_from_utc};

pub use salah::{
    Configuration, Coordinates, Madhab, Method, Prayer as SalahPrayer, PrayerSchedule,
    PrayerTimes as SalahPrayerTimes,
};

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Prayer {
    Fajr,
    Sunrise,
    Dhuhr,
    Asr,
    Maghrib,
    Isha,
}

const DAILY_PRAYERS: [Prayer; 6] = [
    Prayer::Fajr,
    Prayer::Sunrise,
    Prayer::Dhuhr,
    Prayer::Asr,
    Prayer::Maghrib,
    Prayer::Isha,
];

impl Prayer {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().replace(['-', '_'], "").as_str() {
            "fajr" => Some(Self::Fajr),
            "sunrise" => Some(Self::Sunrise),
            "dhuhr" | "zuhr" => Some(Self::Dhuhr),
            "asr" => Some(Self::Asr),
            "maghrib" => Some(Self::Maghrib),
            "isha" | "ishaa" => Some(Self::Isha),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Prayer::Fajr => "Fajr",
            Prayer::Sunrise => "Sunrise",
            Prayer::Dhuhr => "Dhuhr",
            Prayer::Asr => "Asr",
            Prayer::Maghrib => "Maghrib",
            Prayer::Isha => "Isha",
        }
    }

    pub fn to_salah(&self) -> SalahPrayer {
        match self {
            Prayer::Fajr => SalahPrayer::Fajr,
            Prayer::Sunrise => SalahPrayer::Sunrise,
            Prayer::Dhuhr => SalahPrayer::Dhuhr,
            Prayer::Asr => SalahPrayer::Asr,
            Prayer::Maghrib => SalahPrayer::Maghrib,
            Prayer::Isha => SalahPrayer::Isha,
        }
    }
}

impl fmt::Display for Prayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CalculationMethod {
    #[default]
    MuslimWorldLeague,
    Egyptian,
    Karachi,
    UmmAlQura,
    Dubai,
    MoonsightingCommittee,
    NorthAmerica,
    Kuwait,
    Qatar,
    Singapore,
    Tehran,
    Turkey,
}

impl CalculationMethod {
    pub fn to_salah(&self) -> Method {
        match self {
            CalculationMethod::MuslimWorldLeague => Method::MuslimWorldLeague,
            CalculationMethod::Egyptian => Method::Egyptian,
            CalculationMethod::Karachi => Method::Karachi,
            CalculationMethod::UmmAlQura => Method::UmmAlQura,
            CalculationMethod::Dubai => Method::Dubai,
            CalculationMethod::MoonsightingCommittee => Method::MoonsightingCommittee,
            CalculationMethod::NorthAmerica => Method::NorthAmerica,
            CalculationMethod::Kuwait => Method::Kuwait,
            CalculationMethod::Qatar => Method::Qatar,
            CalculationMethod::Singapore => Method::Singapore,
            CalculationMethod::Tehran => Method::Tehran,
            CalculationMethod::Turkey => Method::Turkey,
        }
    }

    /// Parse common string names (settings / per-location override).
    pub fn from_name(name: &str) -> Option<Self> {
        match name
            .trim()
            .to_lowercase()
            .replace(['-', '_', ' '], "")
            .as_str()
        {
            "muslimworldleague" | "mwl" => Some(Self::MuslimWorldLeague),
            "egyptian" => Some(Self::Egyptian),
            "karachi" => Some(Self::Karachi),
            "ummalqura" | "makkah" => Some(Self::UmmAlQura),
            "dubai" => Some(Self::Dubai),
            "moonsightingcommittee" | "moonsighting" => Some(Self::MoonsightingCommittee),
            "northamerica" | "isna" => Some(Self::NorthAmerica),
            "kuwait" => Some(Self::Kuwait),
            "qatar" => Some(Self::Qatar),
            "singapore" => Some(Self::Singapore),
            "tehran" => Some(Self::Tehran),
            "turkey" | "diyanet" => Some(Self::Turkey),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AsrMadhab {
    #[default]
    Shafi,
    Hanafi,
}

impl AsrMadhab {
    pub fn to_salah(&self) -> Madhab {
        match self {
            AsrMadhab::Shafi => Madhab::Shafi,
            AsrMadhab::Hanafi => Madhab::Hanafi,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HighLatitudeRule {
    #[default]
    MiddleOfTheNight,
    SeventhOfTheNight,
    TwilightAngle,
}

impl HighLatitudeRule {
    fn to_salah(self) -> salah::HighLatitudeRule {
        match self {
            Self::MiddleOfTheNight => salah::HighLatitudeRule::MiddleOfTheNight,
            Self::SeventhOfTheNight => salah::HighLatitudeRule::SeventhOfTheNight,
            Self::TwilightAngle => salah::HighLatitudeRule::TwilightAngle,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct PrayerAdjustments {
    pub fajr: i32,
    pub sunrise: i32,
    pub dhuhr: i32,
    pub asr: i32,
    pub maghrib: i32,
    pub isha: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrayerInfo {
    pub prayer: Prayer,
    pub time: DateTime<FixedOffset>,
    pub time_utc: DateTime<Utc>,
    pub has_passed: bool,
    pub minutes_until: Option<i32>,
    /// Second-precision countdown for accurate on-time triggers (scheduler).
    #[serde(default)]
    pub seconds_until: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrayerTimes {
    pub date: NaiveDate,
    pub location_name: Option<String>,
    pub prayers: Vec<PrayerInfo>,
    pub current_prayer: Option<Prayer>,
    pub next_prayer: Option<Prayer>,
    #[serde(default)]
    pub next_prayer_time_utc: Option<DateTime<Utc>>,
    pub minutes_to_next: Option<i32>,
    /// Seconds until next prayer (more accurate than minutes for near-term triggers).
    #[serde(default)]
    pub seconds_to_next: Option<i64>,
}

/// The last-third Qiyam window for the night that starts on a given civil date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QiyamWindow {
    pub start_utc: DateTime<Utc>,
    pub end_utc: DateTime<Utc>,
}

impl PrayerTimes {
    pub fn get_time(&self, prayer: Prayer) -> Option<&PrayerInfo> {
        self.prayers.iter().find(|p| p.prayer == prayer)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PrayerCalculator {
    pub method: CalculationMethod,
    pub madhab: AsrMadhab,
    pub high_latitude_rule: HighLatitudeRule,
    pub adjustments: PrayerAdjustments,
    /// Optional IANA timezone for DST-aware civil day + display (e.g. Europe/London).
    #[serde(default)]
    pub timezone: Option<String>,
}

impl PrayerCalculator {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_method(mut self, m: CalculationMethod) -> Self {
        self.method = m;
        self
    }
    pub fn with_madhab(mut self, m: AsrMadhab) -> Self {
        self.madhab = m;
        self
    }
    pub fn with_high_latitude_rule(mut self, r: HighLatitudeRule) -> Self {
        self.high_latitude_rule = r;
        self
    }
    pub fn with_adjustments(mut self, a: PrayerAdjustments) -> Self {
        self.adjustments = a;
        self
    }
    pub fn with_timezone(mut self, tz: impl Into<Option<String>>) -> Self {
        self.timezone = tz.into();
        self
    }

    fn resolved_tz(&self) -> Option<Tz> {
        self.timezone.as_deref().and_then(parse_timezone)
    }

    pub fn calculate(
        &self,
        date: NaiveDate,
        lat: f64,
        lng: f64,
        name: Option<String>,
    ) -> Result<PrayerTimes> {
        self.calculate_at(date, lat, lng, name, Utc::now())
    }

    fn schedule(&self, date: NaiveDate, lat: f64, lng: f64) -> Result<SalahPrayerTimes> {
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lng) {
            return Err(Error::InvalidCoordinates { lat, long: lng });
        }
        let coords = Coordinates::new(lat, lng);
        let mut config = Configuration::with(self.method.to_salah(), self.madhab.to_salah());
        config.high_latitude_rule = self.high_latitude_rule.to_salah();
        let schedule_on = |date| {
            PrayerSchedule::new()
                .on(date)
                .for_location(coords)
                .with_configuration(config)
                .calculate()
                .map_err(Error::PrayerCalculation)
        };
        let schedule = schedule_on(date)?;
        if let Some(tz) = self.resolved_tz() {
            // Some civil zones, such as Pacific/Apia, use the opposite day
            // from their solar longitude. Align the midday prayer to the civil day.
            let solar_day = schedule
                .time(SalahPrayer::Dhuhr)
                .with_timezone(&tz)
                .date_naive();
            if solar_day != date {
                let anchor = date
                    .checked_sub_signed(solar_day - date)
                    .ok_or_else(|| Error::DateTime("Prayer day is out of range".into()))?;
                return schedule_on(anchor);
            }
        }
        Ok(schedule)
    }

    pub fn qiyam_on(
        &self,
        evening: NaiveDate,
        lat: f64,
        lng: f64,
        offset_minutes: i32,
    ) -> Result<QiyamWindow> {
        let schedule = self.schedule(evening, lat, lng)?;
        let sunset = schedule.sunset_utc();
        let end_utc = self.adjusted_time(Prayer::Fajr, schedule.time(SalahPrayer::FajrTomorrow))?;
        let night = end_utc.signed_duration_since(sunset);
        if night <= Duration::seconds(1) {
            return Err(Error::PrayerCalculation(
                "The following Fajr must be after sunset to calculate Qiyam".into(),
            ));
        }

        let start_after_sunset = night - night / 3 + Duration::minutes(i64::from(offset_minutes));
        let start_utc =
            sunset + start_after_sunset.clamp(Duration::zero(), night - Duration::seconds(1));
        Ok(QiyamWindow { start_utc, end_utc })
    }

    fn calculate_at(
        &self,
        date: NaiveDate,
        lat: f64,
        lng: f64,
        name: Option<String>,
        now_utc: DateTime<Utc>,
    ) -> Result<PrayerTimes> {
        let st = self.schedule(date, lat, lng)?;
        // Compare in UTC for absolute accuracy; display uses location TZ (DST-aware).
        let tz = self.resolved_tz();
        let prayers = DAILY_PRAYERS
            .into_iter()
            .map(|prayer| self.build_info(prayer, st.time(prayer.to_salah()), now_utc, tz))
            .collect::<Result<Vec<_>>>()?;
        let next = prayers
            .iter()
            .filter(|prayer| !prayer.has_passed)
            .min_by_key(|prayer| prayer.time_utc);
        let (next_prayer, next_prayer_time_utc) = match next {
            Some(prayer) => (Some(prayer.prayer), Some(prayer.time_utc)),
            None => {
                let fajr = self.adjusted_time(Prayer::Fajr, st.time(SalahPrayer::FajrTomorrow))?;
                (Some(Prayer::Fajr), (fajr > now_utc).then_some(fajr))
            }
        };
        let secs = next_prayer_time_utc.map(|time| (time - now_utc).num_seconds());
        let mins = secs.map(|seconds| (seconds / 60) as i32);

        let current = prayers
            .iter()
            .filter(|prayer| prayer.has_passed)
            .max_by_key(|prayer| prayer.time_utc)
            .map_or(Some(Prayer::Isha), |prayer| Some(prayer.prayer));

        Ok(PrayerTimes {
            date,
            location_name: name,
            prayers,
            current_prayer: current,
            next_prayer,
            next_prayer_time_utc,
            minutes_to_next: mins,
            seconds_to_next: secs,
        })
    }

    fn build_info(
        &self,
        prayer: Prayer,
        utc: DateTime<Utc>,
        now_utc: DateTime<Utc>,
        tz: Option<Tz>,
    ) -> Result<PrayerInfo> {
        let adjusted_utc = self.adjusted_time(prayer, utc)?;
        // Wall clock in location TZ (summer time applied); countdowns use time_utc only.
        let time = wall_time_from_utc(adjusted_utc, tz);
        let delta_secs = adjusted_utc.signed_duration_since(now_utc).num_seconds();
        let passed = adjusted_utc <= now_utc;
        Ok(PrayerInfo {
            prayer,
            time,
            time_utc: adjusted_utc,
            has_passed: passed,
            minutes_until: if passed {
                None
            } else {
                Some((delta_secs / 60) as i32)
            },
            seconds_until: if passed { None } else { Some(delta_secs) },
        })
    }

    fn adjusted_time(&self, prayer: Prayer, utc: DateTime<Utc>) -> Result<DateTime<Utc>> {
        let offset = match prayer {
            Prayer::Fajr => self.adjustments.fajr,
            Prayer::Sunrise => self.adjustments.sunrise,
            Prayer::Dhuhr => self.adjustments.dhuhr,
            Prayer::Asr => self.adjustments.asr,
            Prayer::Maghrib => self.adjustments.maghrib,
            Prayer::Isha => self.adjustments.isha,
        };
        utc.checked_add_signed(Duration::minutes(i64::from(offset)))
            .ok_or_else(|| Error::DateTime(format!("Adjusted {prayer} time is out of range")))
    }

    /// Today’s times using the **location civil date** (DST-aware), not system Local.
    pub fn calculate_today(&self, lat: f64, lng: f64, name: Option<String>) -> Result<PrayerTimes> {
        self.calculate_today_at(lat, lng, name, Utc::now())
    }

    fn calculate_today_at(
        &self,
        lat: f64,
        lng: f64,
        name: Option<String>,
        now_utc: DateTime<Utc>,
    ) -> Result<PrayerTimes> {
        let today = civil_date_at(now_utc, self.resolved_tz());
        let mut times = self.calculate_at(today, lat, lng, name, now_utc)?;
        let mut current = times
            .prayers
            .iter()
            .filter(|prayer| prayer.has_passed)
            .max_by_key(|prayer| prayer.time_utc)
            .map(|prayer| (prayer.prayer, prayer.time_utc));
        let mut next = times.next_prayer.zip(times.next_prayer_time_utc);

        // Keep the timetable on today's date. Adjacent schedules only supply instants
        // for the countdown, since late Isha or an offset can cross midnight.
        for date in [today.pred_opt(), today.succ_opt()].into_iter().flatten() {
            let Ok(schedule) = self.schedule(date, lat, lng) else {
                continue;
            };
            for prayer in DAILY_PRAYERS {
                let Ok(time) = self.adjusted_time(prayer, schedule.time(prayer.to_salah())) else {
                    continue;
                };
                if time <= now_utc {
                    if current.is_none_or(|(_, current_time)| time > current_time) {
                        current = Some((prayer, time));
                    }
                } else if next.is_none_or(|(_, next_time)| time < next_time) {
                    next = Some((prayer, time));
                }
            }
        }

        times.current_prayer = current.map(|(prayer, _)| prayer).or(times.current_prayer);
        if let Some((prayer, time)) = next {
            let seconds = (time - now_utc).num_seconds();
            times.next_prayer = Some(prayer);
            times.next_prayer_time_utc = Some(time);
            times.seconds_to_next = Some(seconds);
            times.minutes_to_next = Some((seconds / 60) as i32);
        }
        Ok(times)
    }

    /// Format a prayer UTC instant as HH:MM in this calculator’s timezone.
    pub fn format_prayer_hm(&self, utc: DateTime<Utc>) -> String {
        format_hm(utc, self.resolved_tz())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Timelike;

    #[test]
    fn t() {
        assert!(PrayerCalculator::new()
            .calculate_today(21.4, 39.8, None)
            .is_ok());
    }

    #[test]
    fn prayer_times_are_ordered_for_makkah() {
        let date = NaiveDate::from_ymd_opt(2024, 6, 15).expect("valid date");
        let times = PrayerCalculator::new()
            .with_timezone(Some("Asia/Riyadh".into()))
            .calculate(date, 21.4225, 39.8262, Some("Makkah".into()))
            .expect("prayer times");
        assert_eq!(times.prayers.len(), 6);
        for window in times.prayers.windows(2) {
            assert!(
                window[0].time < window[1].time,
                "{} should be before {}",
                window[0].prayer,
                window[1].prayer
            );
        }
        let fajr = times.get_time(Prayer::Fajr).unwrap().time;
        let dhuhr = times.get_time(Prayer::Dhuhr).unwrap().time;
        let maghrib = times.get_time(Prayer::Maghrib).unwrap().time;
        assert!(fajr.time().hour() < 12);
        assert!((11..=14).contains(&dhuhr.time().hour()));
        assert!(maghrib.time().hour() >= 17);
    }

    #[test]
    fn historical_day_does_not_report_negative_minutes_to_next() {
        let date = NaiveDate::from_ymd_opt(2020, 1, 1).expect("valid date");
        let times = PrayerCalculator::new()
            .calculate(date, 21.4225, 39.8262, None)
            .expect("times");
        if let Some(mins) = times.minutes_to_next {
            assert!(
                mins >= 0,
                "minutes_to_next must not be negative, got {mins}"
            );
        }
    }

    #[test]
    fn adjustments_shift_times_by_minutes() {
        let date = NaiveDate::from_ymd_opt(2024, 6, 15).expect("valid date");
        let base = PrayerCalculator::new()
            .calculate(date, 21.4225, 39.8262, None)
            .expect("base");
        let adjusted = PrayerCalculator::new()
            .with_adjustments(PrayerAdjustments {
                fajr: 5,
                sunrise: 0,
                dhuhr: 0,
                asr: 0,
                maghrib: 0,
                isha: 0,
            })
            .calculate(date, 21.4225, 39.8262, None)
            .expect("adjusted");
        let base_fajr = base.get_time(Prayer::Fajr).unwrap().time;
        let adj_fajr = adjusted.get_time(Prayer::Fajr).unwrap().time;
        assert_eq!(
            (adj_fajr - base_fajr).num_minutes(),
            5,
            "fajr adjustment should apply +5 minutes"
        );
    }

    #[test]
    fn prayer_parse_aliases() {
        assert_eq!(Prayer::parse("zuhr"), Some(Prayer::Dhuhr));
        assert_eq!(Prayer::parse("ISHA"), Some(Prayer::Isha));
        assert_eq!(Prayer::parse("nope"), None);
    }

    #[test]
    fn polar_day_returns_an_error_instead_of_panicking() {
        let date = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        assert!(matches!(
            PrayerCalculator::new().calculate(date, 69.6492, 18.9553, None),
            Err(Error::PrayerCalculation(_))
        ));
    }

    #[test]
    fn oslo_uses_configured_twilight_fallback_when_the_solar_angle_is_unavailable() {
        let date = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let times = |rule| {
            PrayerCalculator::new()
                .with_high_latitude_rule(rule)
                .with_timezone(Some("Europe/Oslo".into()))
                .calculate(date, 59.9139, 10.7522, None)
                .unwrap()
        };
        let middle = times(HighLatitudeRule::MiddleOfTheNight);
        let seventh = times(HighLatitudeRule::SeventhOfTheNight);
        assert!(
            middle.get_time(Prayer::Fajr).unwrap().time_utc
                < seventh.get_time(Prayer::Fajr).unwrap().time_utc
        );
        assert!(
            middle.get_time(Prayer::Isha).unwrap().time_utc
                > seventh.get_time(Prayer::Isha).unwrap().time_utc
        );
    }

    #[test]
    fn boston_calculations_cross_rounded_midnight_with_valid_order() {
        let date = NaiveDate::from_ymd_opt(2026, 9, 28).unwrap();
        for method in [CalculationMethod::Egyptian, CalculationMethod::Kuwait] {
            let times = PrayerCalculator::new()
                .with_method(method)
                .with_timezone(Some("America/New_York".into()))
                .calculate(date, 42.3601, -71.0589, None)
                .unwrap();
            assert!(times
                .prayers
                .windows(2)
                .all(|pair| pair[0].time_utc < pair[1].time_utc));
            let isha = times.get_time(Prayer::Isha).unwrap();
            assert_eq!(isha.time.date_naive(), date);
            assert_eq!(isha.time_utc.date_naive(), date.succ_opt().unwrap());
        }
    }

    #[test]
    fn today_counts_down_to_yesterdays_late_isha_after_midnight() {
        let (lat, lng) = (21.4225, 39.8262);
        let now = "2026-11-27T21:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let mut calculator = PrayerCalculator::new().with_timezone(Some("Asia/Riyadh".into()));
        let yesterday = now.date_naive();
        let isha = calculator
            .calculate(yesterday, lat, lng, None)
            .unwrap()
            .get_time(Prayer::Isha)
            .unwrap()
            .time_utc;
        calculator.adjustments.isha = (now - isha).num_minutes() as i32 + 5;

        let times = calculator.calculate_today_at(lat, lng, None, now).unwrap();
        assert_eq!(times.date, yesterday.succ_opt().unwrap());
        assert_eq!(times.current_prayer, Some(Prayer::Maghrib));
        assert_eq!(times.next_prayer, Some(Prayer::Isha));
        assert_eq!(times.next_prayer_time_utc, Some(now + Duration::minutes(5)));
        assert_eq!(times.minutes_to_next, Some(5));
        assert!(times.get_time(Prayer::Isha).unwrap().time_utc > now + Duration::hours(12));
    }

    #[test]
    fn countdown_uses_actual_order_when_offsets_reorder_prayers() {
        let (lat, lng) = (21.4225, 39.8262);
        let now = "2026-11-28T02:45:00Z".parse::<DateTime<Utc>>().unwrap();
        let calculator = PrayerCalculator::new()
            .with_timezone(Some("Asia/Riyadh".into()))
            .with_adjustments(PrayerAdjustments {
                fajr: 90,
                ..PrayerAdjustments::default()
            });

        let before_sunrise = calculator.calculate_today_at(lat, lng, None, now).unwrap();
        assert_eq!(before_sunrise.next_prayer, Some(Prayer::Sunrise));
        let sunrise = before_sunrise.next_prayer_time_utc.unwrap();
        let after_sunrise = calculator
            .calculate_today_at(lat, lng, None, sunrise + Duration::seconds(1))
            .unwrap();
        assert_eq!(after_sunrise.current_prayer, Some(Prayer::Sunrise));
        assert_eq!(after_sunrise.next_prayer, Some(Prayer::Fajr));
    }

    #[test]
    fn civil_calendar_day_stays_aligned_across_the_date_line() {
        let date = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let calculator = PrayerCalculator::new().with_timezone(Some("Pacific/Apia".into()));
        let (lat, lng) = (-13.8333, -171.75);
        let times = calculator.calculate(date, lat, lng, None).unwrap();
        for prayer in times.prayers {
            assert_eq!(prayer.time.date_naive(), date);
        }
        let next_day = date.succ_opt().unwrap();
        let tomorrow = calculator.calculate(next_day, lat, lng, None).unwrap();
        assert_eq!(
            calculator.qiyam_on(date, lat, lng, 0).unwrap().end_utc,
            tomorrow.get_time(Prayer::Fajr).unwrap().time_utc,
        );
    }

    #[test]
    fn qiyam_and_countdown_share_adjusted_fajr_across_dst() {
        let evening = NaiveDate::from_ymd_opt(2026, 10, 24).unwrap();
        let (lat, lng) = (51.5074, -0.1278);
        let calculator = PrayerCalculator::new()
            .with_timezone(Some("Europe/London".into()))
            .with_adjustments(PrayerAdjustments {
                fajr: 7,
                maghrib: 30,
                ..PrayerAdjustments::default()
            });
        let now = evening.and_hms_opt(22, 0, 0).unwrap().and_utc();
        let times = calculator
            .calculate_at(evening, lat, lng, None, now)
            .unwrap();
        let sunset = times.get_time(Prayer::Maghrib).unwrap().time_utc - Duration::minutes(30);
        let qiyam = calculator.qiyam_on(evening, lat, lng, 0).unwrap();
        let following_day = evening.succ_opt().unwrap();
        let tomorrow = calculator.calculate(following_day, lat, lng, None).unwrap();
        let next_fajr = tomorrow.get_time(Prayer::Fajr).unwrap();

        assert_eq!(times.next_prayer, Some(Prayer::Fajr));
        assert_eq!(times.next_prayer_time_utc, Some(next_fajr.time_utc));
        assert_eq!(
            times.seconds_to_next,
            Some((next_fajr.time_utc - now).num_seconds())
        );
        assert_eq!(qiyam.end_utc, next_fajr.time_utc);
        assert_eq!(
            qiyam.start_utc,
            next_fajr.time_utc - (next_fajr.time_utc - sunset) / 3
        );
        assert_eq!(
            times
                .get_time(Prayer::Maghrib)
                .unwrap()
                .time
                .offset()
                .local_minus_utc(),
            3600
        );
        assert_eq!(next_fajr.time.offset().local_minus_utc(), 0);
        assert_eq!(
            calculator
                .qiyam_on(evening, lat, lng, 15)
                .unwrap()
                .start_utc,
            qiyam.start_utc + Duration::minutes(15)
        );
    }
}
