//! What the plugin does at each of its turns: read the weather when the last
//! reading is old, and give what it has. The time is given to it.

use jarvis_protocol::Timestamp;

use crate::client::{OpenMeteo, ReadError};
use crate::forecast::{self, Place, Sky};

/// The age at which a reading is read again: Open-Meteo's current weather
/// comes from data by the quarter hour (<https://open-meteo.com/en/docs>).
const REFRESH_MS: u64 = 15 * 60 * 1_000;

/// The weather read at a place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reading {
    pub(crate) place: String,
    pub(crate) temperature_c: i16,
    pub(crate) sky: Sky,
    pub(crate) read_at_ms: Timestamp,
}

/// What a turn has to send.
#[derive(Debug, PartialEq)]
pub(crate) enum Turn {
    /// Nothing was ever read.
    Nothing,
    /// The latest reading, repeated at each turn.
    Reading(Reading),
    /// No place has the city's name: said once.
    UnknownCity,
    /// Several places have the city's name, as their labels: said once.
    SeveralCities(Vec<String>),
}

/// The weather of one city.
#[derive(Debug)]
pub(crate) struct Watch {
    open_meteo: OpenMeteo,
    city: String,
    /// Found once: the city does not change while the plugin runs.
    place: Option<Place>,
    reading: Option<Reading>,
    /// Nothing more is asked: the city is blank, names no place or names several.
    given_up: bool,
}

impl Watch {
    pub(crate) fn new(open_meteo: OpenMeteo, city: &str) -> Self {
        let city = city.trim().to_owned();
        Self {
            open_meteo,
            given_up: city.is_empty(),
            city,
            place: None,
            reading: None,
        }
    }

    /// Reads when due at `now`. A read that fails keeps the reading held,
    /// with its time, and is tried again at the next turn.
    pub(crate) async fn turn(&mut self, now: Timestamp) -> Turn {
        if self.given_up {
            return Turn::Nothing;
        }
        let due = self.reading.as_ref().is_none_or(|held| {
            // A clock set back reads again.
            now.get()
                .checked_sub(held.read_at_ms.get())
                .is_none_or(|age| age >= REFRESH_MS)
        });
        // Why a read failed is not kept: an error of the request quotes the
        // city or its coordinates.
        if due {
            match self.read(now).await {
                Ok(Read::NoPlace) => {
                    self.given_up = true;
                    return Turn::UnknownCity;
                }
                Ok(Read::Several(labels)) => {
                    self.given_up = true;
                    return Turn::SeveralCities(labels);
                }
                Ok(Read::Done) | Err(_) => {}
            }
        }
        // A copy: the reading is kept for the next turns.
        self.reading.clone().map_or(Turn::Nothing, Turn::Reading)
    }

    async fn read(&mut self, now: Timestamp) -> Result<Read, ReadError> {
        if self.place.is_none() {
            let found = self.open_meteo.places(&self.city).await?;
            let mut places = forecast::named(found, &self.city).into_iter();
            let Some(first) = places.next() else {
                return Ok(Read::NoPlace);
            };
            let rest: Vec<Place> = places.collect();
            if !rest.is_empty() {
                let labels = std::iter::once(first.label)
                    .chain(rest.into_iter().map(|place| place.label))
                    .collect();
                return Ok(Read::Several(labels));
            }
            self.place = Some(first);
        }
        let Some(place) = &self.place else {
            return Ok(Read::NoPlace);
        };
        if let Some((temperature_c, sky)) = self.open_meteo.current(place).await? {
            self.reading = Some(Reading {
                place: place.label.clone(),
                temperature_c,
                sky,
                read_at_ms: now,
            });
        }
        Ok(Read::Done)
    }
}

/// What a read that reached the service found.
enum Read {
    Done,
    NoPlace,
    Several(Vec<String>),
}

#[cfg(test)]
mod tests;
