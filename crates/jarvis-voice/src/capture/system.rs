//! The system's microphones through cpal: WASAPI on Windows, ALSA on Linux,
//! Core Audio on macOS. cpal picks the system's host, so no code here names
//! a system (ADR-0234).

use std::str::FromStr as _;

use cpal::traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _};
use cpal::{DeviceId, ErrorKind, FromSample, I24, SampleFormat, SizedSample, U24};
use jarvis_protocol::AudioDevice;

use super::backend::{AudioBackend, InputDevice, SampleSink, StreamFormat};
use super::error::CaptureError;

/// Words of the names under which the known noise suppressors offer their
/// virtual microphone, lower case: « Microphone (NVIDIA Broadcast) »,
/// « Microphone (NVIDIA RTX Voice) », « Microphone (Krisp Microphone) »,
/// « Microphone (Voicemod Virtual Audio Device (WDM)) ».
const SUPPRESSORS: [&str; 4] = ["nvidia broadcast", "rtx voice", "krisp", "voicemod"];

/// Whether `name` is the virtual microphone of a known noise suppressor,
/// which reshapes the voice before Jarvis reads it: the HUD then offers the
/// direct microphone (`AudioDevice::processed`).
fn processed_by_name(name: &str) -> bool {
    let name = name.to_lowercase();
    SUPPRESSORS.iter().any(|word| name.contains(word))
}

/// The system's microphones, through its default audio host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SystemAudio;

impl AudioBackend for SystemAudio {
    fn input_devices(&self) -> Result<Vec<AudioDevice>, CaptureError> {
        let host = cpal::default_host();
        let default_id = default_id(&host);
        let devices = host
            .input_devices()
            .map_err(|e| backend("listing microphones", &e))?;
        Ok(devices
            .filter_map(|device| {
                // A device without an id could never be chosen again in the
                // settings: it is left out of the list, with a warning.
                let id = device
                    .id()
                    .inspect_err(|error| tracing::warn!(%error, "microphone without an id skipped"))
                    .ok()?;
                Some(describe(&device, &id, default_id.as_ref()))
            })
            .collect())
    }

    fn open_input(&self, id: Option<&str>) -> Result<Box<dyn InputDevice>, CaptureError> {
        let host = cpal::default_host();
        let default_id = default_id(&host);
        let (device, device_id) = match id {
            None => {
                let device = host.default_input_device().ok_or(CaptureError::NoDevice)?;
                let id = device
                    .id()
                    .map_err(|e| classify("reading the microphone id", &e))?;
                (device, id)
            }
            Some(id) => find(&host, id)?,
        };
        let config = device
            .default_input_config()
            .map_err(|e| classify("reading the microphone format", &e))?;
        Ok(Box::new(CpalInput {
            info: describe(&device, &device_id, default_id.as_ref()),
            device,
            config,
        }))
    }
}

/// The microphone whose id is `id`. An id that does not parse is a broken
/// setting, and a failure to list the microphones is the audio system's:
/// neither is reported as a missing microphone.
fn find(host: &cpal::Host, id: &str) -> Result<(cpal::Device, DeviceId), CaptureError> {
    let wanted = DeviceId::from_str(id).map_err(|error| CaptureError::InvalidSettings {
        reason: format!("microphone id {id:?}: {error}"),
    })?;
    for device in host
        .input_devices()
        .map_err(|e| backend("listing microphones", &e))?
    {
        if device.id().is_ok_and(|found| found == wanted) {
            return Ok((device, wanted));
        }
    }
    Err(CaptureError::DeviceNotFound { id: id.to_owned() })
}

/// The id of the system default microphone, if there is one.
fn default_id(host: &cpal::Host) -> Option<DeviceId> {
    let device = host.default_input_device()?;
    device
        .id()
        .inspect_err(|error| {
            tracing::warn!(%error, "no id for the default microphone: none is marked default");
        })
        .ok()
}

/// The protocol's description of a microphone. Its name is the id when the
/// system gives none; a known suppressor's name marks it processed.
fn describe(device: &cpal::Device, id: &DeviceId, default_id: Option<&DeviceId>) -> AudioDevice {
    let name = device.description().map_or_else(
        |error| {
            tracing::warn!(%error, "microphone without a name: its id is shown");
            id.to_string()
        },
        |d| d.name().to_owned(),
    );
    AudioDevice {
        processed: processed_by_name(&name),
        name,
        is_default: default_id == Some(id),
        id: id.to_string(),
    }
}

fn backend(action: &str, error: &cpal::Error) -> CaptureError {
    CaptureError::Backend {
        reason: format!("{action}: {error}"),
    }
}

/// What a cpal error means for the capture, opening or running: only a
/// vanished device is [`CaptureError::DeviceLost`], and a stream
/// invalidated by a new system default is [`CaptureError::Interrupted`];
/// a busy device, refused access or a missing audio service is the audio
/// system's failure.
fn classify(action: &str, error: &cpal::Error) -> CaptureError {
    let reason = format!("{action}: {error}");
    match error.kind() {
        ErrorKind::DeviceNotAvailable => CaptureError::DeviceLost { reason },
        // WASAPI says so when the default it follows changed (cpal 0.18).
        ErrorKind::StreamInvalidated => CaptureError::Interrupted { reason },
        _ => CaptureError::Backend { reason },
    }
}

/// Whether a stream error leaves the stream running: an overrun, a
/// reroute or a refused real-time priority. The loudspeaker uses it too.
pub(crate) fn is_glitch(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied
    )
}

struct CpalInput {
    info: AudioDevice,
    device: cpal::Device,
    config: cpal::SupportedStreamConfig,
}

impl InputDevice for CpalInput {
    fn device(&self) -> &AudioDevice {
        &self.info
    }

    fn format(&self) -> StreamFormat {
        StreamFormat {
            sample_rate: self.config.sample_rate(),
            channels: self.config.channels(),
        }
    }

    fn start(self: Box<Self>, sink: SampleSink) -> Result<Box<dyn Send>, CaptureError> {
        let stream = match self.config.sample_format() {
            SampleFormat::F32 => self.build::<f32>(sink),
            SampleFormat::F64 => self.build::<f64>(sink),
            SampleFormat::I8 => self.build::<i8>(sink),
            SampleFormat::I16 => self.build::<i16>(sink),
            SampleFormat::I24 => self.build::<I24>(sink),
            SampleFormat::I32 => self.build::<i32>(sink),
            SampleFormat::I64 => self.build::<i64>(sink),
            SampleFormat::U8 => self.build::<u8>(sink),
            SampleFormat::U16 => self.build::<u16>(sink),
            SampleFormat::U24 => self.build::<U24>(sink),
            SampleFormat::U32 => self.build::<u32>(sink),
            SampleFormat::U64 => self.build::<u64>(sink),
            other => Err(CaptureError::Backend {
                reason: format!("unsupported microphone sample format {other}"),
            }),
        }?;
        stream
            .play()
            .map_err(|e| classify("starting the microphone", &e))?;
        Ok(Box::new(stream))
    }
}

impl CpalInput {
    fn build<T>(&self, mut sink: SampleSink) -> Result<cpal::Stream, CaptureError>
    where
        T: SizedSample + Send + 'static,
        f32: FromSample<T>,
    {
        let stops = sink.stop_reporter();
        // The data callback only converts and copies into the ring: no lock,
        // no allocation, no log.
        let on_data = move |data: &[T], _: &cpal::InputCallbackInfo| {
            sink.push_interleaved(data, f32::from_sample_);
        };
        let on_error = move |error: cpal::Error| {
            if is_glitch(error.kind()) {
                tracing::debug!(%error, "microphone stream glitch");
            } else {
                stops.stop(classify("capturing", &error));
            }
        };
        self.device
            .build_input_stream::<T, _, _>(self.config.config(), on_data, on_error, None)
            .map_err(|e| classify("opening the microphone", &e))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AudioBackend, CaptureError, ErrorKind, SystemAudio, classify, is_glitch, processed_by_name,
    };

    #[test]
    fn the_known_suppressors_are_found_by_their_name() {
        for name in [
            "Microphone (NVIDIA Broadcast)",
            "Microphone (NVIDIA RTX Voice)",
            "Microphone (Krisp Microphone)",
            "Microphone (Voicemod Virtual Audio Device (WDM))",
        ] {
            assert!(processed_by_name(name), "{name}");
        }
        for name in ["Microphone (Realtek(R) Audio)", "Yeti Stereo Microphone"] {
            assert!(!processed_by_name(name), "{name}");
        }
    }

    #[test]
    fn glitches_leave_the_stream_running() {
        for kind in [
            ErrorKind::Xrun,
            ErrorKind::DeviceChanged,
            ErrorKind::RealtimeDenied,
        ] {
            assert!(is_glitch(kind), "{kind:?}");
        }
        assert!(!is_glitch(ErrorKind::DeviceNotAvailable));
    }

    #[test]
    fn only_a_vanished_device_is_lost_and_a_new_default_interrupts() {
        let classified = |kind| classify("capturing", &cpal::Error::new(kind));
        assert!(matches!(
            classified(ErrorKind::DeviceNotAvailable),
            CaptureError::DeviceLost { .. }
        ));
        assert!(matches!(
            classified(ErrorKind::StreamInvalidated),
            CaptureError::Interrupted { .. }
        ));
        for kind in [
            ErrorKind::DeviceBusy,
            ErrorKind::PermissionDenied,
            ErrorKind::HostUnavailable,
            ErrorKind::UnsupportedConfig,
            ErrorKind::BackendError,
        ] {
            assert!(
                matches!(classified(kind), CaptureError::Backend { .. }),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn an_id_that_does_not_parse_is_a_broken_setting() {
        let error = SystemAudio.open_input(Some("no-such-host:mic")).err();
        assert!(
            matches!(error, Some(CaptureError::InvalidSettings { .. })),
            "{error:?}"
        );
    }
}
