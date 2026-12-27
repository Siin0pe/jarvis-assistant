//! Linux: the default output of the sound server, `PulseAudio` or `PipeWire`,
//! which answers the same protocol.

use std::ffi::CString;
use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use pulseaudio::protocol::{
    self, AuthParams, AuthReply, ChannelVolume, Command, CommandReply, GetSinkInfo, Prop, Props,
    SetClientNameReply, SetDeviceMuteParams, SetDeviceVolumeParams, SinkInfo,
    Volume as ServerVolume,
};

use crate::contract::VolumeControl;
use crate::error::DesktopError;
use crate::volume::{Level, Volume};

/// How long the sound server may take to answer, proposed: it runs on this
/// computer and answers in a few milliseconds.
const ANSWER_MAX: Duration = Duration::from_secs(2);

/// The output `PulseAudio` and `PipeWire` make up when there is none: it plays
/// nowhere.
const NO_OUTPUT: &[u8] = b"auto_null";

/// A connection to the sound server, closed when dropped.
struct Server {
    socket: BufReader<UnixStream>,
    version: u16,
    sent: u32,
}

impl Server {
    fn connect() -> Result<Self, DesktopError> {
        const WHAT: &str = "the sound server could not be reached";
        let path = pulseaudio::socket_path_from_env()
            .ok_or(DesktopError::Unavailable("the sound server"))?;
        let socket = UnixStream::connect(path).map_err(DesktopError::system(WHAT))?;
        for bound in [UnixStream::set_read_timeout, UnixStream::set_write_timeout] {
            bound(&socket, Some(ANSWER_MAX)).map_err(DesktopError::system(WHAT))?;
        }
        let mut server = Self {
            socket: BufReader::new(socket),
            version: protocol::MAX_VERSION,
            sent: 0,
        };
        // A server that knows this user by the socket asks for no cookie.
        let cookie = pulseaudio::cookie_path_from_env()
            .and_then(|path| std::fs::read(path).ok())
            .unwrap_or_default();
        let auth: AuthReply = server.ask(
            &Command::Auth(AuthParams {
                version: protocol::MAX_VERSION,
                supports_shm: false,
                supports_memfd: false,
                cookie,
            }),
            WHAT,
        )?;
        server.version = protocol::MAX_VERSION.min(auth.version);
        let mut props = Props::new();
        props.set(Prop::ApplicationName, c"Jarvis");
        let _: SetClientNameReply = server.ask(&Command::SetClientName(props), WHAT)?;
        Ok(server)
    }

    fn send(&mut self, command: &Command, what: &'static str) -> Result<(), DesktopError> {
        let sequence = self.sent;
        self.sent += 1;
        protocol::write_command_message(self.socket.get_mut(), sequence, command, self.version)
            .map_err(DesktopError::system(what))
    }

    /// Sends `command` and reads what it answers.
    fn ask<T: CommandReply>(
        &mut self,
        command: &Command,
        what: &'static str,
    ) -> Result<T, DesktopError> {
        self.send(command, what)?;
        protocol::read_reply_message(&mut self.socket, self.version)
            .map(|(_, reply)| reply)
            .map_err(DesktopError::system(what))
    }

    /// Sends `command`, which only answers that it is done.
    fn tell(&mut self, command: &Command, what: &'static str) -> Result<(), DesktopError> {
        self.send(command, what)?;
        protocol::read_ack_message(&mut self.socket)
            .map(|_| ())
            .map_err(DesktopError::system(what))
    }

    /// The output the sound comes out of.
    fn output(&mut self) -> Result<SinkInfo, DesktopError> {
        let output: SinkInfo = self.ask(
            &Command::GetSinkInfo(GetSinkInfo {
                index: None,
                name: Some(protocol::DEFAULT_SINK.to_owned()),
            }),
            "the volume could not be read",
        )?;
        if output.name.as_bytes() == NO_OUTPUT {
            return Err(DesktopError::Unavailable("a sound output"));
        }
        Ok(output)
    }

    /// Sets the volume of the output named `name`, and unmutes it when
    /// `level` is above 0.
    fn set_output(
        &mut self,
        name: CString,
        channels: &ChannelVolume,
        level: Level,
    ) -> Result<(), DesktopError> {
        self.tell(
            &Command::SetSinkVolume(SetDeviceVolumeParams {
                device_index: None,
                device_name: Some(name.clone()),
                volume: at(channels, level),
            }),
            "the volume could not be set",
        )?;
        if level.is_silent() {
            return Ok(());
        }
        self.tell(
            &Command::SetSinkMute(SetDeviceMuteParams {
                device_index: None,
                device_name: Some(name),
                mute: false,
            }),
            "the sound could not be unmuted",
        )
    }
}

/// The volume of `channels`: its loudest one, as the desktops' sliders show.
fn volume(channels: &ChannelVolume, muted: bool) -> Volume {
    let norm = u64::from(ServerVolume::NORM.as_u32());
    let percent = (u64::from(loudest(channels)) * 100 + norm / 2) / norm;
    Volume {
        level: u32::try_from(percent).unwrap_or(u32::MAX),
        muted,
    }
}

fn loudest(channels: &ChannelVolume) -> u32 {
    let raw = channels.channels().iter().map(ServerVolume::as_u32);
    raw.max().unwrap_or_default()
}

/// `channels` with its loudest one at `level`, the others keeping their
/// balance with it.
fn at(channels: &ChannelVolume, level: Level) -> ChannelVolume {
    let target = u64::from(ServerVolume::NORM.as_u32()) * u64::from(level.percent()) / 100;
    let loudest = u64::from(loudest(channels));
    let mut set = ChannelVolume::empty();
    for channel in channels.channels() {
        // All silent: no balance is left to keep.
        let raw = (u64::from(channel.as_u32()) * target)
            .checked_div(loudest)
            .unwrap_or(target);
        // Never above `target`, at most 100 %.
        set.push(ServerVolume::from_u32_clamped(
            u32::try_from(raw).unwrap_or(u32::MAX),
        ));
    }
    set
}

/// The system's volume.
pub(crate) struct SystemVolume;

impl VolumeControl for SystemVolume {
    fn read(&self) -> Result<Volume, DesktopError> {
        let output = Server::connect()?.output()?;
        Ok(volume(&output.cvolume, output.muted))
    }

    fn set(&self, level: Level) -> Result<Volume, DesktopError> {
        let mut server = Server::connect()?;
        let output = server.output()?;
        server.set_output(output.name, &output.cvolume, level)?;
        let output = server.output()?;
        Ok(volume(&output.cvolume, output.muted))
    }
}

#[cfg(test)]
mod tests {
    use super::{ChannelVolume, Level, ServerVolume, at, volume};

    fn channels(raw: &[u32]) -> ChannelVolume {
        let mut channels = ChannelVolume::empty();
        for raw in raw {
            channels.push(ServerVolume::from_u32_clamped(*raw));
        }
        channels
    }

    fn level(percent: u32) -> Level {
        Level::new(percent).expect("a level")
    }

    #[test]
    fn every_level_is_read_back_as_it_was_set() {
        for percent in 0..=100 {
            let set = at(&channels(&[0x8000, 0x8000]), level(percent));
            assert_eq!(volume(&set, false).level, percent);
        }
        // A desktop lets the sound go over 100 %: it is told as it is.
        assert_eq!(volume(&channels(&[0x1_8000]), false).level, 150);
    }

    #[test]
    fn the_balance_is_kept_and_a_silent_output_comes_back_even() {
        let set = at(&channels(&[0x8000, 0x4000]), level(100));
        assert_eq!(set, channels(&[0x1_0000, 0x8000]));
        let set = at(&channels(&[0, 0]), level(50));
        assert_eq!(set, channels(&[0x8000, 0x8000]));
    }
}
