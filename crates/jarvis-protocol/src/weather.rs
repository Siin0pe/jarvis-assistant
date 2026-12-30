//! The weather of the city the user typed (JAR-542): the weather plugin
//! pushes its latest reading, the core keeps it and the full screen shows it
//! under the date.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::units::Timestamp;

/// What the sky does, from the WMO weather code of a reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Sky {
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

/// The weather read at a place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct WeatherReading {
    /// The place the service found: an outside text, shown as it is, never
    /// logged. At most 300 characters once the core has it.
    pub place: String,
    /// The temperature, in whole degrees Celsius.
    pub temperature_c: i16,
    /// What the sky does.
    pub sky: Sky,
    /// When it was read, on the wall clock.
    pub read_at_ms: Timestamp,
}

/// Params of the MCP notification [`PLUGIN_WEATHER_METHOD`]. Needs the
/// `notify` permission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginWeather {
    /// The latest reading; a plugin with none sends nothing.
    pub reading: WeatherReading,
}

/// MCP notification a plugin sends to the core with a [`PluginWeather`].
pub const PLUGIN_WEATHER_METHOD: &str = "notifications/jarvis/weather";

#[cfg(test)]
mod tests {
    use super::{PLUGIN_WEATHER_METHOD, PluginWeather};

    #[test]
    fn a_pushed_reading_is_camel_case_and_refuses_unknown_fields() {
        let value = serde_json::json!({ "reading": {
            "place": "Lyon, France", "temperatureC": -3, "sky": "partly_cloudy", "readAtMs": 42
        } });
        let pushed: PluginWeather = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(&pushed).unwrap(), value);
        let mut extra = value.clone();
        extra["reading"]["extra"] = 1.into();
        assert!(serde_json::from_value::<PluginWeather>(extra).is_err());
        let mut extra = value;
        extra["extra"] = 1.into();
        assert!(serde_json::from_value::<PluginWeather>(extra).is_err());
        assert_eq!(PLUGIN_WEATHER_METHOD, "notifications/jarvis/weather");
    }
}
