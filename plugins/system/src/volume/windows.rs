//! Windows: the default output's endpoint volume, through Core Audio.

#![expect(
    unsafe_code,
    reason = "Core Audio is an unsafe COM API: wasapi 0.28 hands out the raw device, with no safe volume, and volumecontrol 0.1 is new and little used (JAR-313)"
)]

use std::fmt::Display;

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};

use super::contract::VolumeControl;
use super::level::Volume;
use crate::error::SystemError;

/// A `COM` apartment, released when the call ends, errors and panics included.
struct Apartment;

impl Apartment {
    fn init() -> Result<Self, SystemError> {
        // SAFETY: no reserved value, and the apartment is released by `Drop`.
        let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        initialized.ok().map_err(failed("COM could not start"))?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: this thread initialized COM once, and this balances it.
        unsafe { CoUninitialize() };
    }
}

fn failed<E: Display>(what: &'static str) -> impl FnOnce(E) -> SystemError {
    move |error| SystemError::System {
        what,
        message: error.to_string(),
    }
}

/// The default output's volume control, used inside `work`.
fn with_volume<T>(
    work: impl FnOnce(&IAudioEndpointVolume) -> Result<T, SystemError>,
) -> Result<T, SystemError> {
    let _apartment = Apartment::init()?;
    // SAFETY: COM is initialized on this thread for the whole block, and
    // every interface is released before the apartment.
    let volume: IAudioEndpointVolume = unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(failed("the sound devices could not be read"))?;
        let output = devices
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(failed("no sound output"))?;
        output
            .Activate(CLSCTX_ALL, None)
            .map_err(failed("the volume could not be reached"))?
    };
    work(&volume)
}

fn state(volume: &IAudioEndpointVolume) -> Result<Volume, SystemError> {
    // SAFETY: `volume` is a live interface of this apartment.
    let (scalar, muted) = unsafe {
        let scalar = volume
            .GetMasterVolumeLevelScalar()
            .map_err(failed("the volume could not be read"))?;
        let muted = volume
            .GetMute()
            .map_err(failed("the mute could not be read"))?;
        (scalar, muted.as_bool())
    };
    Ok(Volume {
        level: percent(scalar),
        muted,
    })
}

/// A scalar from 0.0 to 1.0 as a whole percent.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0..=100 before the cast"
)]
fn percent(scalar: f32) -> u32 {
    (scalar.clamp(0.0, 1.0) * 100.0).round() as u32
}

/// The system's volume.
pub(super) struct SystemVolume;

impl VolumeControl for SystemVolume {
    fn read(&self) -> Result<Volume, SystemError> {
        with_volume(state)
    }

    fn set(&self, level: u32) -> Result<Volume, SystemError> {
        with_volume(|volume| {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a level from 0 to 100 is exact in an f32"
            )]
            let scalar = level as f32 / 100.0;
            // SAFETY: `volume` is a live interface of this apartment; no event
            // context is given.
            unsafe {
                volume
                    .SetMasterVolumeLevelScalar(scalar, std::ptr::null())
                    .map_err(failed("the volume could not be set"))?;
                if level > 0 {
                    volume
                        .SetMute(false, std::ptr::null())
                        .map_err(failed("the sound could not be unmuted"))?;
                }
            }
            state(volume)
        })
    }
}
