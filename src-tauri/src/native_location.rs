#[cfg(target_os = "windows")]
use crate::commands::AppState;
use nano_pray_core::config::AppConfig;
#[cfg(target_os = "windows")]
use nano_pray_core::location::{Coordinates, SavedLocation};
#[cfg(target_os = "windows")]
use nano_pray_core::time_zone::parse_timezone;
#[cfg(target_os = "windows")]
use tauri::Manager;

#[tauri::command]
pub async fn detect_location(app: tauri::AppHandle) -> Result<AppConfig, String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        Err("Automatic location is available on Windows. Choose a city to set prayer times.".into())
    }
    #[cfg(target_os = "windows")]
    {
        let coordinates = windows_position(&app).await?;
        let state = app.state::<AppState>();
        let city = state
            .city_db
            .lock()
            .map_err(|e| e.to_string())?
            .nearest(coordinates.latitude, coordinates.longitude, 1)
            .first()
            .filter(|city| distance_km(coordinates, city.coordinates) <= 40.0)
            .map(|city| (city.display_name(), city.timezone.clone()));
        let (name, timezone) = match city {
            Some((city, timezone)) => (format!("Near {city}"), timezone),
            None => (
                "Detected location".to_owned(),
                iana_time_zone::get_timezone().map_err(|_| {
                    "Windows did not return a time zone. Choose a city to set prayer times."
                })?,
            ),
        };
        if parse_timezone(&timezone).is_none() {
            return Err("The detected time zone is unsupported. Choose a nearby city.".into());
        }

        let mut current = state.config.lock().map_err(|e| e.to_string())?;
        let mut updated = current.clone();
        // Reuse a previous detection within 500 m with the same zone.
        let known = updated.locations.iter().position(|location| {
            location.notes.as_deref() == Some("detected-location")
                && location.timezone == timezone
                && distance_km(location.coordinates, coordinates) <= 0.5
        });
        if let Some(index) = known {
            updated.locations[index].coordinates = coordinates;
            updated.set_current_location(index);
        } else {
            let mut location = SavedLocation::new(name, coordinates, timezone);
            location.notes = Some("detected-location".into());
            updated.add_location(location);
            updated.set_current_location(updated.locations.len() - 1);
        }

        let updated = updated.save_edits(&current).map_err(|e| e.to_string())?;
        *current = updated.clone();
        drop(current);
        state.scheduler_wakeup.notify_one();
        Ok(updated)
    }
}

#[cfg(target_os = "windows")]
async fn windows_position(app: &tauri::AppHandle) -> Result<Coordinates, String> {
    use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator};
    use windows::Foundation::TimeSpan;

    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        // Windows requires requesting consent from the foreground UI thread.
        let _ = sender.send(Geolocator::RequestAccessAsync());
    })
    .map_err(|e| e.to_string())?;
    let access = receiver
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Windows could not request location access: {e}"))?;
    let access = tauri::async_runtime::spawn_blocking(move || access.get())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Windows could not check location access: {e}"))?;
    if access != GeolocationAccessStatus::Allowed {
        return Err(
            "Allow location access for desktop apps in Windows Settings, or choose a city.".into(),
        );
    }

    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        let result = Geolocator::new().and_then(|locator| {
            locator.GetGeopositionAsyncWithAgeAndTimeout(
                TimeSpan {
                    Duration: 120 * 10_000_000,
                },
                TimeSpan {
                    Duration: 12 * 10_000_000,
                },
            )
        });
        let _ = sender.send(result);
    })
    .map_err(|e| e.to_string())?;
    let position = receiver
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Windows could not start location detection: {e}"))?;
    let point = tauri::async_runtime::spawn_blocking(move || {
        position.get()?.Coordinate()?.Point()?.Position()
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("Windows did not return a location. Choose a city or try again. {e}"))?;
    let coordinates = Coordinates::new(point.Latitude, point.Longitude);
    if !coordinates.is_valid() {
        return Err("Windows returned invalid coordinates. Choose a city or try again.".into());
    }
    Ok(coordinates)
}

#[cfg(target_os = "windows")]
fn distance_km(a: Coordinates, b: Coordinates) -> f64 {
    let latitude = (b.latitude - a.latitude).to_radians();
    let longitude = (b.longitude - a.longitude).to_radians();
    let h = (latitude / 2.0).sin().powi(2)
        + a.latitude.to_radians().cos()
            * b.latitude.to_radians().cos()
            * (longitude / 2.0).sin().powi(2);
    12_742.0 * h.clamp(0.0, 1.0).sqrt().asin()
}
