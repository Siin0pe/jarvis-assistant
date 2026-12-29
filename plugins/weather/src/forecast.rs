//! Open-Meteo's two answers: the place found for a city, and the current
//! weather there. A field the plugin does not read is left aside.

use jarvis_protocol::Sky;
use serde::Deserialize;

/// A place the geocoding found.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Place {
    pub(crate) latitude: f64,
    pub(crate) longitude: f64,
    /// Its name, region and country, as shown.
    pub(crate) label: String,
}

#[derive(Deserialize)]
struct Found {
    /// Absent when no place matches.
    #[serde(default)]
    results: Vec<Match>,
}

#[derive(Deserialize)]
struct Match {
    name: String,
    latitude: f64,
    longitude: f64,
    admin1: Option<String>,
    country: Option<String>,
}

#[derive(Deserialize)]
struct Forecast {
    current: Current,
}

#[derive(Deserialize)]
struct Current {
    temperature_2m: f64,
    weather_code: u8,
}

/// The first place of a geocoding answer; `None` when there is none.
pub(crate) fn place(body: &[u8]) -> Result<Option<Place>, serde_json::Error> {
    let found: Found = serde_json::from_slice(body)?;
    Ok(found.results.into_iter().next().map(|first| {
        let mut label = first.name;
        for part in [first.admin1, first.country].into_iter().flatten() {
            // A city that names its region is written once.
            if !label.split(", ").any(|written| written == part) {
                label.push_str(", ");
                label.push_str(&part);
            }
        }
        Place {
            latitude: first.latitude,
            longitude: first.longitude,
            label,
        }
    }))
}

/// The temperature, in whole degrees Celsius, and the sky of a forecast
/// answer; `None` for a weather code the WMO table does not hold, so nothing
/// is made up.
pub(crate) fn current(body: &[u8]) -> Result<Option<(i16, Sky)>, serde_json::Error> {
    let Forecast { current } = serde_json::from_slice(body)?;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a rounded air temperature; a float past i16 saturates"
    )]
    let degrees = current.temperature_2m.round() as i16;
    Ok(sky(current.weather_code).map(|sky| (degrees, sky)))
}

/// The WMO weather code (<https://open-meteo.com/en/docs>, « WMO Weather
/// interpretation codes »).
fn sky(code: u8) -> Option<Sky> {
    Some(match code {
        0 | 1 => Sky::Clear,
        2 => Sky::PartlyCloudy,
        3 => Sky::Overcast,
        45 | 48 => Sky::Fog,
        51 | 53 | 55 | 56 | 57 => Sky::Drizzle,
        61 | 63 | 65 | 66 | 67 => Sky::Rain,
        71 | 73 | 75 | 77 | 85 | 86 => Sky::Snow,
        80..=82 => Sky::Showers,
        95 | 96 | 99 => Sky::Thunderstorm,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{Sky, current, place};

    #[test]
    fn reads_the_first_place_with_its_region_and_country() {
        let body = r#"{"results":[{"id":1,"name":"Lyon","latitude":45.7,"longitude":4.8,
            "admin1":"Auvergne-Rhône-Alpes","country":"France"}]}"#;
        assert_eq!(
            place(body.as_bytes()).unwrap().unwrap().label,
            "Lyon, Auvergne-Rhône-Alpes, France"
        );
        let body = br#"{"results":[{"name":"Paris","latitude":48.8,"longitude":2.3,
            "admin1":"Paris"}]}"#;
        assert_eq!(place(body).unwrap().unwrap().label, "Paris");
        assert_eq!(place(br#"{"generationtime_ms":0.1}"#).unwrap(), None);
        assert!(place(b"<html>").is_err());
    }

    #[test]
    fn reads_the_current_weather_and_makes_nothing_up() {
        let body =
            br#"{"current":{"time":"2026-12-01T09:00","temperature_2m":-2.6,"weather_code":73}}"#;
        assert_eq!(current(body).unwrap(), Some((-3, Sky::Snow)));
        let body = br#"{"current":{"temperature_2m":4.0,"weather_code":42}}"#;
        assert_eq!(current(body).unwrap(), None);
        assert!(current(br#"{"current":{"weather_code":0}}"#).is_err());
    }
}
