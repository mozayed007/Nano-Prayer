use rodio::{Decoder, OutputStream, Sink};
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;
use tokio::sync::oneshot;

enum Source {
    File(PathBuf),
    Bundled(&'static [u8]),
}

type PreviewResult = oneshot::Sender<Result<(), String>>;

enum AudioCommand {
    Play(Source, f32, Option<PreviewResult>),
    Pause,
    Resume,
    StopPreview,
    Stop,
}

pub struct AudioPlayer {
    sender: Sender<AudioCommand>,
}

struct Playback {
    sink: Sink,
    _stream: OutputStream,
    preview: Option<PreviewResult>,
}

// A scheduled alert can replace a preview, but preview controls must never
// interrupt an alert that arrived while the settings window was open.
impl Drop for Playback {
    fn drop(&mut self) {
        if let Some(done) = self.preview.take() {
            let _ = done.send(Ok(()));
        }
    }
}

impl Playback {
    fn start<R>(reader: R, volume: f32, active: &mut Option<Self>) -> Result<Self, String>
    where
        R: Read + Seek + Send + Sync + 'static,
    {
        let source = Decoder::new(reader).map_err(|error| error.to_string())?;
        *active = None;
        let (stream, handle) = OutputStream::try_default().map_err(|error| error.to_string())?;
        let sink = Sink::try_new(&handle).map_err(|error| error.to_string())?;
        sink.set_volume(volume);
        sink.append(source);
        Ok(Self {
            sink,
            _stream: stream,
            preview: None,
        })
    }
}

impl AudioCommand {
    fn allowed_during_alert(&self) -> bool {
        matches!(self, Self::Play(_, _, None) | Self::Stop)
    }
}

impl AudioPlayer {
    pub fn new() -> Self {
        let (sender, receiver) = channel::<AudioCommand>();
        thread::spawn(move || {
            let mut active: Option<Playback> = None;
            loop {
                if active
                    .as_ref()
                    .is_some_and(|playback| playback.sink.empty())
                {
                    active = None;
                }

                let command = if active
                    .as_ref()
                    .is_some_and(|playback| !playback.sink.is_paused())
                {
                    match receiver.recv_timeout(Duration::from_millis(500)) {
                        Ok(command) => command,
                        Err(RecvTimeoutError::Timeout) => continue,
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                } else {
                    let Ok(command) = receiver.recv() else { break };
                    command
                };

                if !command.allowed_during_alert()
                    && active
                        .as_ref()
                        .is_some_and(|p| p.preview.is_none() && !p.sink.empty())
                {
                    if let AudioCommand::Play(_, _, Some(done)) = command {
                        let _ = done.send(Err("Wait for the active alert to finish.".into()));
                    }
                    continue;
                }

                match command {
                    AudioCommand::Play(source, volume, preview) => {
                        // Even an invalid replacement must release the previous preview.
                        if preview.is_some() {
                            active = None;
                        }
                        let result = match source {
                            Source::File(path) => File::open(&path)
                                .map_err(|error| format!("{}: {error}", path.display()))
                                .and_then(|file| {
                                    Playback::start(BufReader::new(file), volume, &mut active)
                                }),
                            Source::Bundled(bytes) => {
                                Playback::start(std::io::Cursor::new(bytes), volume, &mut active)
                            }
                        };
                        match result {
                            Ok(mut playback) => {
                                playback.preview = preview;
                                active = Some(playback);
                            }
                            Err(error) => {
                                tracing::error!("Failed to play audio: {error}");
                                if let Some(done) = preview {
                                    let _ = done.send(Err(error));
                                }
                            }
                        }
                    }
                    AudioCommand::Pause => {
                        if let Some(playback) = &active {
                            playback.sink.pause();
                        }
                    }
                    AudioCommand::Resume => {
                        if let Some(playback) = &active {
                            playback.sink.play();
                        }
                    }
                    AudioCommand::StopPreview | AudioCommand::Stop => active = None,
                }
            }
        });

        Self { sender }
    }

    pub fn play_scheduled_sound(
        &self,
        custom: Option<&Path>,
        bundled: &'static [u8],
        volume: f32,
    ) -> Result<(), String> {
        if let Some(path) = custom {
            if path.is_file() {
                return self.play_file(path.to_owned(), volume);
            }
            tracing::warn!(?path, "Custom audio unavailable, using bundled sound");
        }
        self.play_embedded(bundled, volume)
    }

    pub fn play_file(&self, path: PathBuf, volume: f32) -> Result<(), String> {
        self.send(AudioCommand::Play(Source::File(path), volume, None))
    }

    pub fn play_embedded(&self, bytes: &'static [u8], volume: f32) -> Result<(), String> {
        self.send(AudioCommand::Play(Source::Bundled(bytes), volume, None))
    }

    pub async fn preview(
        &self,
        custom: Option<PathBuf>,
        bundled: &'static [u8],
        volume: f32,
        wait_for_end: bool,
    ) -> Result<(), String> {
        let source = match custom {
            Some(path) => Source::File(path),
            None => Source::Bundled(bundled),
        };
        let (done, result) = oneshot::channel();
        self.send(AudioCommand::Play(source, volume, Some(done)))?;
        if wait_for_end {
            result
                .await
                .map_err(|_| "Audio thread stopped".to_string())?
        } else {
            Ok(())
        }
    }

    fn send(&self, command: AudioCommand) -> Result<(), String> {
        self.sender
            .send(command)
            .map_err(|_| "Audio thread stopped".to_string())
    }

    pub fn stop_preview(&self) -> Result<(), String> {
        self.send(AudioCommand::StopPreview)
    }

    pub fn stop(&self) {
        if let Err(error) = self.send(AudioCommand::Stop) {
            tracing::error!("Cannot stop audio: {error}");
        }
    }

    pub fn pause(&self) -> Result<(), String> {
        self.send(AudioCommand::Pause)
    }

    pub fn resume(&self) -> Result<(), String> {
        self.send(AudioCommand::Resume)
    }
}

/// Single source of truth for which bundled adhan plays when no custom file is set.
/// Fajr gets its own recording; every other prayer shares the standard one.
pub fn default_adhan_bytes(is_fajr: bool) -> &'static [u8] {
    if is_fajr {
        include_bytes!("../assets/adhan_fajr.mp3").as_slice()
    } else {
        include_bytes!("../assets/adhan.mp3").as_slice()
    }
}

pub const REMINDER_SOUND: &[u8] = include_bytes!("../assets/classic_alarm.mp3");

pub fn playback_volume(global: f32, prayer: f32) -> f32 {
    global.clamp(0.0, 1.0) * prayer.clamp(0.0, 1.0)
}

pub struct AudioState(pub std::sync::Arc<AudioPlayer>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alerts_take_priority_over_preview_commands() {
        let (done, _) = oneshot::channel();
        let preview = AudioCommand::Play(Source::Bundled(REMINDER_SOUND), 0.5, Some(done));
        assert!(!preview.allowed_during_alert());
        assert!(!AudioCommand::StopPreview.allowed_during_alert());
        assert!(!AudioCommand::Pause.allowed_during_alert());
        assert!(!AudioCommand::Resume.allowed_during_alert());
        assert!(
            AudioCommand::Play(Source::Bundled(REMINDER_SOUND), 0.5, None).allowed_during_alert()
        );
        assert!(AudioCommand::Stop.allowed_during_alert());
    }

    #[test]
    fn preview_reports_decode_failure_without_opening_a_device() {
        let player = AudioPlayer::new();
        assert!(
            tauri::async_runtime::block_on(player.preview(None, b"invalid audio", 0.0, true))
                .is_err()
        );
    }

    #[test]
    fn both_volume_controls_apply_and_either_can_silence_playback() {
        assert_eq!(playback_volume(0.5, 0.5), 0.25);
        assert_eq!(playback_volume(0.0, 1.0), 0.0);
        assert_eq!(playback_volume(1.0, 0.0), 0.0);
        assert_eq!(playback_volume(1.5, 0.25), 0.25);
    }

    #[test]
    fn separate_recordings_for_fajr_regular_adhan_and_reminders() {
        assert_eq!(
            default_adhan_bytes(true),
            include_bytes!("../assets/adhan_fajr.mp3").as_slice()
        );
        assert_eq!(
            default_adhan_bytes(false),
            include_bytes!("../assets/adhan.mp3").as_slice()
        );
        assert_ne!(default_adhan_bytes(true), default_adhan_bytes(false));
        assert_ne!(default_adhan_bytes(false), REMINDER_SOUND);
    }
}
