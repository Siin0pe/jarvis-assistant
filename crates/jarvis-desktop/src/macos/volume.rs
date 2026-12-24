//! macOS: the default output's volume, through Core Audio.

#![expect(
    unsafe_code,
    reason = "Core Audio is a C interface that fills a buffer it is given; coreaudio-rs has no volume, and volumecontrol 0.1 is new and little used (JAR-529)"
)]

use std::ptr::{self, NonNull};

use objc2_audio_toolbox::kAudioHardwareServiceDeviceProperty_VirtualMainVolume;
use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectHasProperty, AudioObjectID, AudioObjectPropertyAddress,
    AudioObjectPropertyScope, AudioObjectPropertySelector, AudioObjectSetPropertyData,
    kAudioDevicePropertyMute, kAudioHardwarePropertyDefaultOutputDevice,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject, kAudioObjectUnknown,
};

use crate::contract::VolumeControl;
use crate::error::DesktopError;
use crate::scalar;
use crate::volume::{Level, Volume};

/// The size of every property read here: a `UInt32`, a `Float32` or an
/// `AudioObjectID`.
const VALUE_SIZE: u32 = 4;

/// Core Audio's code for a call that worked.
const NO_ERROR: i32 = 0;

fn address(
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}

fn check(status: i32, what: &'static str) -> Result<(), DesktopError> {
    if status == NO_ERROR {
        return Ok(());
    }
    Err(DesktopError::System {
        what,
        message: format!("Core Audio error {status}"),
    })
}

/// The four bytes of a property of `object`.
fn get(
    object: AudioObjectID,
    mut address: AudioObjectPropertyAddress,
    what: &'static str,
) -> Result<[u8; 4], DesktopError> {
    let mut value = [0_u8; 4];
    let mut size = VALUE_SIZE;
    // SAFETY: every pointer is to a local that outlives the call, no
    // qualifier is given, and `size` is the size of `value`.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    check(status, what)?;
    if size != VALUE_SIZE {
        return Err(DesktopError::System {
            what,
            message: format!("{size} bytes given for {VALUE_SIZE}"),
        });
    }
    Ok(value)
}

/// Writes the four bytes of a property of `object`.
fn set(
    object: AudioObjectID,
    mut address: AudioObjectPropertyAddress,
    mut value: [u8; 4],
    what: &'static str,
) -> Result<(), DesktopError> {
    // SAFETY: every pointer is to a local that outlives the call, no
    // qualifier is given, and the size given is the size of `value`.
    let status = unsafe {
        AudioObjectSetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            ptr::null(),
            VALUE_SIZE,
            NonNull::from(&mut value).cast(),
        )
    };
    check(status, what)
}

/// The device the sound comes out of.
struct Output(AudioObjectID);

impl Output {
    fn default_one() -> Result<Self, DesktopError> {
        const WHAT: &str = "no sound output";
        let system = AudioObjectID::try_from(kAudioObjectSystemObject)
            .map_err(DesktopError::system(WHAT))?;
        let device = AudioObjectID::from_ne_bytes(get(
            system,
            address(
                kAudioHardwarePropertyDefaultOutputDevice,
                kAudioObjectPropertyScopeGlobal,
            ),
            WHAT,
        )?);
        if device == kAudioObjectUnknown {
            return Err(DesktopError::Unavailable("a sound output"));
        }
        Ok(Self(device))
    }

    /// The volume the system's own slider moves: every channel at once, on a
    /// device with a main volume or with one per channel.
    ///
    /// # Errors
    ///
    /// The output has none: a screen over HDMI often leaves it to its buttons.
    fn volume_address(&self) -> Result<AudioObjectPropertyAddress, DesktopError> {
        self.having(address(
            kAudioHardwareServiceDeviceProperty_VirtualMainVolume,
            kAudioObjectPropertyScopeOutput,
        ))
        .ok_or(DesktopError::Unavailable("the volume of this sound output"))
    }

    /// The mute's address, `None` on an output that has none.
    fn mute_address(&self) -> Option<AudioObjectPropertyAddress> {
        self.having(address(
            kAudioDevicePropertyMute,
            kAudioObjectPropertyScopeOutput,
        ))
    }

    /// `address` when this output has the property there.
    fn having(
        &self,
        mut address: AudioObjectPropertyAddress,
    ) -> Option<AudioObjectPropertyAddress> {
        // SAFETY: the address is a local that outlives the call.
        unsafe { AudioObjectHasProperty(self.0, NonNull::from(&mut address)) }.then_some(address)
    }

    fn volume(&self) -> Result<Volume, DesktopError> {
        let read = f32::from_ne_bytes(get(
            self.0,
            self.volume_address()?,
            "the volume could not be read",
        )?);
        let muted = match self.mute_address() {
            Some(mute) => u32::from_ne_bytes(get(self.0, mute, "the mute could not be read")?) != 0,
            None => false,
        };
        Ok(scalar::to_volume(read, muted))
    }

    fn set_volume(&self, level: Level) -> Result<(), DesktopError> {
        set(
            self.0,
            self.volume_address()?,
            scalar::from_level(level).to_ne_bytes(),
            "the volume could not be set",
        )?;
        if level.is_silent() {
            return Ok(());
        }
        match self.mute_address() {
            Some(mute) => set(
                self.0,
                mute,
                0_u32.to_ne_bytes(),
                "the sound could not be unmuted",
            ),
            None => Ok(()),
        }
    }
}

/// The system's volume.
pub(crate) struct SystemVolume;

impl VolumeControl for SystemVolume {
    fn read(&self) -> Result<Volume, DesktopError> {
        Output::default_one()?.volume()
    }

    fn set(&self, level: Level) -> Result<Volume, DesktopError> {
        let output = Output::default_one()?;
        output.set_volume(level)?;
        output.volume()
    }
}
