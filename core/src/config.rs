//! Configuration and settings module
//!
//! Manages application configuration with persistence.

use crate::error::Result;
use crate::location::SavedLocation;
use crate::prayer::{AsrMadhab, CalculationMethod, HighLatitudeRule, PrayerAdjustments};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

/// Theme preference
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

/// Clock format preference
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ClockFormat {
    #[default]
    Hour12,
    Hour24,
}

/// Reminder settings for a single prayer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReminderConfig {
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub before_enabled: bool,
    pub minutes_before: i32,
    #[serde(default)]
    pub play_sound_before: bool,
    pub play_adhan: bool,
    #[serde(default = "default_true")]
    pub after_enabled: bool,
    #[serde(default)]
    pub minutes_after: i32,
    #[serde(default)]
    pub play_sound_after: bool,
    /// Adhan audio file (played on-time)
    pub custom_sound: Option<PathBuf>,
    /// Beep/alarm audio file for before/after reminders (None = embedded beep)
    #[serde(default)]
    pub custom_reminder_sound: Option<PathBuf>,
    pub volume: f32,
    pub show_notification: bool,
}

impl Default for ReminderConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            before_enabled: true,
            minutes_before: 15,
            play_sound_before: false,
            play_adhan: true,
            after_enabled: false,
            minutes_after: 5,
            play_sound_after: false,
            custom_sound: None,
            custom_reminder_sound: None,
            volume: 0.7,
            show_notification: true,
        }
    }
}

fn default_true() -> bool {
    true
}

/// Older profiles can point a daytime prayer at NanoPrayer's bundled Fajr asset.
/// Recognize the source checkout and the installed app's asset directory.
pub fn normalized_adhan_file(is_fajr: bool, path: Option<PathBuf>) -> Option<PathBuf> {
    path.filter(|path| {
        if is_fajr {
            return true;
        }
        let normalized = path
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase();
        let Some(root) = normalized.strip_suffix("/assets/adhan_fajr.mp3") else {
            return true;
        };
        if root.ends_with("/nanoprayer/src-tauri")
            || root.ends_with("/nano-prayer/src-tauri")
            || root.ends_with("/nanoprayreminder")
        {
            return false;
        }
        !std::env::current_exe().ok().is_some_and(|exe| {
            exe.parent().is_some_and(|dir| {
                dir.to_string_lossy()
                    .replace('\\', "/")
                    .eq_ignore_ascii_case(root)
            })
        })
    })
}

fn deserialize_reminders<'de, D>(
    deserializer: D,
) -> std::result::Result<HashMap<String, ReminderConfig>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let mut reminders = HashMap::<String, ReminderConfig>::deserialize(deserializer)?;
    for (prayer, reminder) in &mut reminders {
        reminder.custom_sound = normalized_adhan_file(
            prayer.eq_ignore_ascii_case("fajr"),
            reminder.custom_sound.take(),
        );
    }
    Ok(reminders)
}

/// Audio settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioSettings {
    pub global_volume: f32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self { global_volume: 0.7 }
    }
}

/// Notification settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationSettings {
    pub enabled: bool,
    pub show_time: bool,
    pub show_countdown: bool,
    pub play_sound: bool,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            show_time: true,
            show_countdown: true,
            play_sound: true,
        }
    }
}

/// Open-window compositor profile. Missing on old configs so they get Performance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum VisualMode {
    #[default]
    Performance,
    Glass,
}

/// Appearance settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppearanceSettings {
    pub theme: Theme,
    #[serde(default = "default_language")]
    pub language: String,
    pub accent_color: String,
    #[serde(default)]
    pub panel_gradient: Option<PanelGradient>,
    pub clock_format: ClockFormat,
    pub show_arabic: bool,
    #[serde(default)]
    pub animations_enabled: bool,
    #[serde(default)]
    pub visual_mode: VisualMode,
    pub font_scale: f32,
}

fn default_language() -> String {
    "en".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanelGradient {
    pub enabled: bool,
    pub start_color: String,
    pub end_color: String,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            language: default_language(),
            accent_color: "#7891df".to_string(),
            panel_gradient: None,
            clock_format: ClockFormat::default(),
            show_arabic: true,
            animations_enabled: false,
            visual_mode: VisualMode::Performance,
            font_scale: 1.0,
        }
    }
}

/// Advanced settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvancedSettings {
    pub auto_start: bool,
    pub start_minimized: bool,
    pub minimize_to_tray: bool,
    pub auto_update_check: bool,
    pub time_sync_detection: bool,
    pub quiet_hours_enabled: bool,
    pub quiet_hours_start: u8,
    pub quiet_hours_end: u8,
    #[serde(default)]
    pub muted: bool,
}

impl Default for AdvancedSettings {
    fn default() -> Self {
        Self {
            auto_start: false,
            start_minimized: false,
            minimize_to_tray: true,
            auto_update_check: true,
            time_sync_detection: true,
            quiet_hours_enabled: false,
            quiet_hours_start: 22,
            quiet_hours_end: 6,
            muted: false,
        }
    }
}

/// Complete application configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub locations: Vec<SavedLocation>,
    pub current_location_index: usize,
    pub calculation_method: CalculationMethod,
    pub asr_madhab: AsrMadhab,
    #[serde(default)]
    pub high_latitude_rule: HighLatitudeRule,

    pub prayer_adjustments: PrayerAdjustments,
    #[serde(default)]
    pub qiyam_start_offset_minutes: i32,
    pub hijri_offset: i32,
    pub show_hijri: bool,
    #[serde(deserialize_with = "deserialize_reminders")]
    pub reminders: HashMap<String, ReminderConfig>,
    pub audio: AudioSettings,
    pub notifications: NotificationSettings,
    pub appearance: AppearanceSettings,
    pub advanced: AdvancedSettings,
    pub last_backup_path: Option<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut reminders = HashMap::new();
        reminders.insert("fajr".to_string(), ReminderConfig::default());
        reminders.insert("sunrise".to_string(), ReminderConfig::default());
        reminders.insert("dhuhr".to_string(), ReminderConfig::default());
        reminders.insert("asr".to_string(), ReminderConfig::default());
        reminders.insert("maghrib".to_string(), ReminderConfig::default());
        reminders.insert("isha".to_string(), ReminderConfig::default());
        reminders.insert("qiyam".to_string(), Self::default_reminder_for("qiyam"));

        Self {
            locations: Vec::new(),
            current_location_index: 0,
            calculation_method: CalculationMethod::default(),
            asr_madhab: AsrMadhab::default(),
            high_latitude_rule: HighLatitudeRule::default(),

            prayer_adjustments: PrayerAdjustments::default(),
            qiyam_start_offset_minutes: 0,
            hijri_offset: 0,
            show_hijri: true,
            reminders,
            audio: AudioSettings::default(),
            notifications: NotificationSettings::default(),
            appearance: AppearanceSettings::default(),
            advanced: AdvancedSettings::default(),
            last_backup_path: None,
        }
    }
}

impl AppConfig {
    pub fn configuration_path() -> Result<PathBuf> {
        Ok(confy::get_configuration_file_path(
            "nano-pray-reminder",
            "config",
        )?)
    }

    pub fn load() -> Result<Self> {
        Self::load_at(&Self::configuration_path()?)
    }

    pub fn load_at(path: &Path) -> Result<Self> {
        let _lock = lock_config(path)?;
        read_config(path)
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::configuration_path()?;
        let _lock = lock_config(&path)?;
        store_config(&path, self)
    }

    /// Apply only fields changed since the caller read its settings. Both the desktop
    /// and standalone tools can have an older snapshot when the user presses Save.
    pub fn save_edits(&self, baseline: &Self) -> Result<Self> {
        let path = Self::configuration_path()?;
        self.save_edits_at(&path, baseline)
    }

    fn save_edits_at(&self, path: &Path, baseline: &Self) -> Result<Self> {
        let _lock = lock_config(path)?;
        let current = read_config(path)?;
        let mut merged = serde_json::to_value(current)?;
        apply_edits(
            &mut merged,
            &serde_json::to_value(baseline)?,
            serde_json::to_value(self)?,
        );
        let updated = serde_json::from_value(merged)?;
        store_config(path, &updated)?;
        Ok(updated)
    }

    pub fn current_location(&self) -> Option<&SavedLocation> {
        self.locations.get(self.current_location_index)
    }

    /// Hijri day shift: per-location moon alignment overrides global setting.
    pub fn effective_hijri_offset(&self) -> i32 {
        self.current_location()
            .and_then(|loc| loc.hijri_offset)
            .unwrap_or(self.hijri_offset)
            .clamp(-3, 3)
    }

    /// Calculation method: per-location override when set and parseable.
    pub fn effective_calculation_method(&self) -> crate::prayer::CalculationMethod {
        if let Some(loc) = self.current_location() {
            if let Some(ref name) = loc.calculation_method {
                if let Some(parsed) = crate::prayer::CalculationMethod::from_name(name) {
                    return parsed;
                }
            }
        }
        self.calculation_method
    }

    /// IANA timezone for the active location (DST / summer time rules apply).
    pub fn effective_timezone(&self) -> Option<String> {
        self.current_location()
            .map(|loc| loc.timezone.clone())
            .filter(|z| !z.trim().is_empty())
    }

    pub fn set_current_location(&mut self, index: usize) {
        if index < self.locations.len() {
            self.current_location_index = index;
        }
    }

    pub fn add_location(&mut self, location: SavedLocation) {
        self.locations.push(location);
        if self.locations.len() == 1 {
            self.current_location_index = 0;
        }
    }

    pub fn remove_location(&mut self, index: usize) {
        if index < self.locations.len() {
            self.locations.remove(index);
            if self.current_location_index >= self.locations.len() && !self.locations.is_empty() {
                self.current_location_index = self.locations.len() - 1;
            }
        }
    }

    pub fn reminder_for(&self, prayer: &str) -> ReminderConfig {
        self.reminders
            .get(prayer)
            .cloned()
            .unwrap_or_else(|| Self::default_reminder_for(prayer))
    }

    fn default_reminder_for(prayer: &str) -> ReminderConfig {
        if prayer == "qiyam" {
            return ReminderConfig {
                enabled: false,
                before_enabled: false,
                play_adhan: false,
                after_enabled: false,
                ..ReminderConfig::default()
            };
        }
        ReminderConfig::default()
    }

    pub fn set_reminder(&mut self, prayer: &str, config: ReminderConfig) {
        self.reminders.insert(prayer.to_string(), config);
    }

    pub fn export_json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn import_json(json: &str) -> Result<Self> {
        let config: Self = serde_json::from_str(json)?;
        Ok(config)
    }
}

fn read_config(path: &Path) -> Result<AppConfig> {
    let mut config: AppConfig = confy::load_path(path)?;
    for name in [
        "fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha", "qiyam",
    ] {
        config
            .reminders
            .entry(name.to_string())
            .or_insert_with(|| AppConfig::default_reminder_for(name));
    }
    // Older profiles represent an inactive phase with a zero offset, even
    // when its enable flag is set. Preserve positive offsets for disabled phases.
    for reminder in config.reminders.values_mut() {
        if reminder.minutes_before <= 0 {
            reminder.before_enabled = false;
            reminder.minutes_before = 0;
        }
        if reminder.minutes_after <= 0 {
            reminder.after_enabled = false;
            reminder.minutes_after = 0;
        }
    }
    Ok(config)
}

fn lock_config(path: &Path) -> Result<File> {
    let dir = path
        .parent()
        .ok_or_else(|| crate::Error::Config("Missing settings directory".into()))?;
    fs::create_dir_all(dir)?;
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("lock"))?;
    lock.lock()?;
    Ok(lock)
}

fn store_config(path: &Path, config: &AppConfig) -> Result<()> {
    // The lock serializes writers. Rename a complete sibling file so a failed
    // write or interrupted process leaves the previous profile readable.
    let temporary = path.with_extension("toml.tmp");
    confy::store_path(&temporary, config)?;
    fs::rename(temporary, path)?;
    Ok(())
}

fn apply_edits(
    current: &mut serde_json::Value,
    baseline: &serde_json::Value,
    edited: serde_json::Value,
) {
    use serde_json::Value;
    if baseline == &edited {
        return;
    }
    match (current, baseline, edited) {
        (Value::Object(current), Value::Object(base), Value::Object(edited)) => {
            for key in base.keys().filter(|k| !edited.contains_key(*k)) {
                current.remove(key);
            }
            for (key, value) in edited {
                match (base.get(&key), current.get_mut(&key)) {
                    (Some(previous), _) if previous == &value => {}
                    (Some(previous), Some(field)) => apply_edits(field, previous, value),
                    _ => {
                        current.insert(key, value);
                    }
                }
            }
        }
        (current, _, edited) => *current = edited,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = AppConfig::default();
        assert!(config.locations.is_empty());
        assert_eq!(config.calculation_method, CalculationMethod::default());
    }

    #[test]
    fn test_reminder_config() {
        let config = AppConfig::default();
        let fajr_reminder = config.reminder_for("fajr");
        assert!(fajr_reminder.enabled);
        assert_eq!(fajr_reminder.minutes_before, 15);
    }

    #[test]
    fn legacy_fajr_override_only_resets_the_bundled_file_for_other_prayers() {
        let bundled = r"F:\projects\NanoPrayer\src-tauri\assets\adhan_fajr.mp3";
        let installed = "C:/Program Files/NanoPrayReminder/assets/Adhan_Fajr.mp3";
        let custom = "C:/Music/assets/adhan_fajr.mp3";
        let mut json = serde_json::to_value(AppConfig::default()).unwrap();
        for (prayer, file) in [
            ("fajr", bundled),
            ("asr", bundled),
            ("isha", installed),
            ("dhuhr", custom),
        ] {
            json["reminders"][prayer]["custom_sound"] = serde_json::json!(file);
        }
        let config: AppConfig = serde_json::from_value(json).unwrap();
        assert_eq!(
            config.reminder_for("fajr").custom_sound.as_deref(),
            Some(Path::new(bundled))
        );
        assert_eq!(config.reminder_for("asr").custom_sound, None);
        assert_eq!(config.reminder_for("isha").custom_sound, None);
        assert_eq!(
            config.reminder_for("dhuhr").custom_sound.as_deref(),
            Some(Path::new(custom))
        );
        let installed = std::env::current_exe()
            .unwrap()
            .with_file_name("assets")
            .join("adhan_fajr.mp3");
        assert_eq!(normalized_adhan_file(false, Some(installed)), None);
    }

    #[test]
    fn qiyam_alert_is_disabled_for_new_and_existing_configs() {
        let config = AppConfig::default();
        assert!(!config.reminder_for("qiyam").enabled);

        let mut legacy = serde_json::to_value(config).unwrap();
        legacy
            .as_object_mut()
            .unwrap()
            .remove("qiyam_start_offset_minutes");
        legacy["reminders"].as_object_mut().unwrap().remove("qiyam");
        let migrated: AppConfig = serde_json::from_value(legacy).unwrap();

        assert_eq!(migrated.qiyam_start_offset_minutes, 0);
        assert!(!migrated.reminder_for("qiyam").enabled);
    }

    #[test]
    fn overlapping_profile_edits_preserve_other_prayers_and_disabled_phase_settings() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let path = directory.join("config.toml");
        fs::create_dir(&directory).unwrap();
        let mut legacy = AppConfig::default();
        let asr = legacy.reminders.get_mut("asr").unwrap();
        asr.after_enabled = true;
        asr.minutes_after = 0;
        legacy.reminders.remove("qiyam");
        confy::store_path(&path, &legacy).unwrap();

        let base = AppConfig::load_at(&path).unwrap();
        assert!(base.reminders.contains_key("qiyam"));
        assert!(!base.reminders["asr"].after_enabled);
        let mut before_edit = base.clone();
        let before = before_edit.reminders.get_mut("asr").unwrap();
        before.before_enabled = false;
        before.minutes_before = 27;
        before.play_sound_before = true;
        let mut after_edit = base.clone();
        let after = after_edit.reminders.get_mut("asr").unwrap();
        after.after_enabled = true;
        after.minutes_after = 4;
        after_edit.reminders.get_mut("fajr").unwrap().volume = 0.25;
        after_edit.advanced.muted = true;
        std::thread::scope(|scope| {
            scope.spawn(|| before_edit.save_edits_at(&path, &base).unwrap());
            scope.spawn(|| after_edit.save_edits_at(&path, &base).unwrap());
        });

        let saved = AppConfig::load_at(&path).unwrap();
        let asr = &saved.reminders["asr"];
        assert!(!asr.before_enabled && asr.play_sound_before);
        assert_eq!(asr.minutes_before, 27);
        assert!(asr.after_enabled);
        assert_eq!(asr.minutes_after, 4);
        assert_eq!(saved.reminders["fajr"].volume, 0.25);
        assert!(saved.advanced.muted);

        fs::write(&path, "invalid toml").unwrap();
        assert!(after_edit.save_edits_at(&path, &base).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "invalid toml");
        fs::remove_file(&path).unwrap();
        fs::remove_file(path.with_extension("lock")).unwrap();
        fs::remove_dir(directory).unwrap();
    }
}
