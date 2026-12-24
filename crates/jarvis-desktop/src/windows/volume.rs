//! Windows: the default output's endpoint volume, through Core Audio.

#![expect(
    unsafe_code,
    reason = "Core Audio is an unsafe COM API: wasapi 0.28 hands out the raw device, with no safe volume, and volumecontrol 0.1 is new and little used (JAR-313)"
)]

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};

use crate::contract::VolumeControl;
use crate::error::DesktopError;
use crate::scalar;
use crate::volume::{Level, Volume};

/// A `COM` apartment, released when the call ends, errors and panics included.
struct Apartment;

impl Apartment {
    fn init() -> Result<Self, DesktopError> {
        // SAFETY: no reserved value, and the apartment is released by `Drop`.
        let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        initialized
            .ok()
            .map_err(DesktopError::system("COM could not start"))?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: this thread initialized COM once, and this balances it.
        unsafe { CoUninitialize() };
    }
}

/// The default output's volume control, used inside `work`.
fn with_volume<T>(
    work: impl FnOnce(&IAudioEndpointVolume) -> Result<T, DesktopError>,
) -> Result<T, DesktopError> {
    let _apartment = Apartment::init()?;
    // SAFETY: COM is initialized on this thread for the whole block, and
    // every interface is released before the apartment.
    let volume: IAudioEndpointVolume = unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(DesktopError::system("the sound devices could not be read"))?;
        let output = devices
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(DesktopError::system("no sound output"))?;
        output
            .Activate(CLSCTX_ALL, None)
            .map_err(DesktopError::system("the volume could not be reached"))?
    };
    work(&volume)
}

fn state(volume: &IAudioEndpointVolume) -> Result<Volume, DesktopError> {
    // SAFETY: `volume` is a live interface of this apartment.
    let (level, muted) = unsafe {
        let level = volume
            .GetMasterVolumeLevelScalar()
            .map_err(DesktopError::system("the volume could not be read"))?;
        let muted = volume
            .GetMute()
            .map_err(DesktopError::system("the mute could not be read"))?;
        (level, muted.as_bool())
    };
    Ok(scalar::to_volume(level, muted))
}

/// The system's volume.
pub(crate) struct SystemVolume;

impl VolumeControl for SystemVolume {
    fn read(&self) -> Result<Volume, DesktopError> {
        with_volume(state)
    }

    fn set(&self, level: Level) -> Result<Volume, DesktopError> {
        with_volume(|volume| {
            // SAFETY: `volume` is a live interface of this apartment; no event
            // context is given.
            unsafe {
                volume
                    .SetMasterVolumeLevelScalar(scalar::from_level(level), std::ptr::null())
                    .map_err(DesktopError::system("the volume could not be set"))?;
                if !level.is_silent() {
                    volume
                        .SetMute(false, std::ptr::null())
                        .map_err(DesktopError::system("the sound could not be unmuted"))?;
                }
            }
            state(volume)
        })
    }
}
