//! Open-Meteo's two answers: the places found for a city, and the current
//! weather there. A field the plugin does not read is left aside.

use serde::Deserialize;

/// What the sky does, from the WMO weather code of a reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Sky {
    /// Clear or mainly clear.
    Clear,
    /// Partly cloudy.
    PartlyCloudy,
    /// Overcast.
    Overcast,
    /// Fog.
    Fog,
    /// Drizzle, freezing or not.
    Drizzle,
    /// Rain, freezing or not.
    Rain,
    /// Snow, snow grains and snow showers.
    Snow,
    /// Rain showers.
    Showers,
    /// Thunderstorm.
    Thunderstorm,
}

/// The most places one geocoding answer is asked for and listed.
pub(crate) const PLACES_MAX: usize = 5;

/// A place the geocoding found.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Place {
    name: String,
    /// The second-level region, which the label leaves out.
    department: Option<String>,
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
    admin2: Option<String>,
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

/// The places of a geocoding answer, each with its region and country.
pub(crate) fn places(body: &[u8]) -> Result<Vec<Place>, serde_json::Error> {
    let found: Found = serde_json::from_slice(body)?;
    Ok(found
        .results
        .into_iter()
        .take(PLACES_MAX)
        .map(|found| {
            let mut label = found.name.clone();
            for part in [found.admin1, found.country]
                .into_iter()
                .flatten()
                .filter(|part| !part.trim().is_empty())
            {
                // A city that names its region is written once.
                if !label.split(", ").any(|written| written == part) {
                    label.push_str(", ");
                    label.push_str(&part);
                }
            }
            Place {
                name: found.name,
                department: found.admin2,
                latitude: found.latitude,
                longitude: found.longitude,
                label,
            }
        })
        .collect())
}

/// The places `city` names, a town and its airport once. When some answers
/// bear its name, written before any comma, the longer names holding it go
/// (« Lyons », « Parisot » for « Paris »). A region or country after the comma,
/// which the geocoding has already applied, leaves that name alone (no
/// district). Without one, another name stays: « Londres » answers « London ».
pub(crate) fn named(mut places: Vec<Place>, city: &str) -> Vec<Place> {
    let (name, qualified) = city
        .split_once(',')
        .map_or((city, false), |(name, _)| (name, true));
    let name = name.trim().to_lowercase();
    if places.iter().any(|place| place.name.to_lowercase() == name) {
        places.retain(|place| {
            let other = place.name.to_lowercase();
            other == name || (!qualified && !other.contains(&name))
        });
    }
    let mut seen = Vec::new();
    places.retain(|place| {
        let key = (place.label.clone(), place.department.clone());
        let new = !seen.contains(&key);
        seen.push(key);
        new
    });
    places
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
    use super::{PLACES_MAX, Sky, current, named, places};

    #[test]
    fn reads_every_place_with_its_region_and_country() {
        let body = r#"{"results":[
            {"id":1,"name":"Saint-Denis","latitude":-20.9,"longitude":55.5,
             "admin1":"La Réunion","country":"France"},
            {"id":2,"name":"Saint-Denis","latitude":48.9,"longitude":2.3,
             "admin1":"Île-de-France","country":"France"}
        ]}"#;
        let labels: Vec<String> = places(body.as_bytes())
            .unwrap()
            .into_iter()
            .map(|place| place.label)
            .collect();
        assert_eq!(
            labels,
            [
                "Saint-Denis, La Réunion, France".to_owned(),
                "Saint-Denis, Île-de-France, France".to_owned()
            ]
        );
        let body = br#"{"results":[{"name":"Paris","latitude":48.8,"longitude":2.3,
            "admin1":"Paris"}]}"#;
        assert_eq!(places(body).unwrap()[0].label, "Paris");
        let none = places(br#"{"generationtime_ms":0.1}"#).unwrap();
        assert_eq!(none, Vec::new());
        assert!(places(b"<html>").is_err());
        let many = format!(
            "{{\"results\":[{}]}}",
            (0..=PLACES_MAX)
                .map(|index| format!(r#"{{"name":"P{index}","latitude":0,"longitude":0}}"#))
                .collect::<Vec<_>>()
                .join(",")
        );
        assert_eq!(places(many.as_bytes()).unwrap().len(), PLACES_MAX);
    }

    #[test]
    fn a_city_keeps_the_places_of_its_name_each_once() {
        let body = r#"{"results":[
            {"name":"Lyon","latitude":45.7,"longitude":4.8,"admin2":"Rhône","country":"France"},
            {"name":"Lyon","latitude":45.7,"longitude":5.0,"admin2":"Rhône","country":"France"},
            {"name":"Lyon 3eme","latitude":45.7,"longitude":4.8,"country":"France"},
            {"name":"Lyon","latitude":34.2,"longitude":-90.5,"admin1":"Mississippi"}
        ]}"#;
        let found = places(body.as_bytes()).unwrap();
        let labels = |city: &str| -> Vec<String> {
            named(found.clone(), city)
                .into_iter()
                .map(|place| place.label)
                .collect()
        };
        assert_eq!(
            labels("lyon , France"),
            ["Lyon, France", "Lyon, Mississippi"]
        );
        let body = r#"{"results":[
            {"name":"Londres","latitude":51.5,"longitude":-0.1},
            {"name":"London","latitude":43.0,"longitude":-81.2},
            {"name":"London Beach","latitude":51.0,"longitude":0.7}
        ]}"#;
        let london = named(places(body.as_bytes()).unwrap(), "London");
        assert_eq!(london.len(), 2);
        assert_eq!(london[0].label, "Londres");
        let canada = named(places(body.as_bytes()).unwrap(), "London, Canada");
        assert_eq!(canada.len(), 1);
        assert_eq!(canada[0].label, "London");
        // No place bears the name as written: every answer stays.
        assert_eq!(labels("Lugdunum").len(), 3);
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
