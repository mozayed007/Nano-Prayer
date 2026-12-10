use rodio::{Decoder, OutputStream, Sink};
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, RecvTimeoutError, Sender},
    Arc,
};
use std::thread;
use std::time::Duration;

pub enum AudioCommand {
    Play(PathBuf, f32),
    PlayEmbedded(&'static [u8], f32),
    Pause,
    Resume,
    Stop,
}

pub struct AudioPlayer {
    sender: Sender<AudioCommand>,
    alive: Arc<AtomicBool>,
}

struct Playback {
    sink: Sink,
    _stream: OutputStream,
}

impl Playback {
    fn start<R>(reader: R, volume: f32, active: &mut Option<Self>) -> Result<(), String>
    where
        R: Read + Seek + Send + Sync + 'static,
    {
        let source = Decoder::new(reader).map_err(|error| error.to_string())?;
        *active = None;
        let (stream, handle) = OutputStream::try_default().map_err(|error| error.to_string())?;
        let sink = Sink::try_new(&handle).map_err(|error| error.to_string())?;
        sink.set_volume(volume);
        sink.append(source);
        *active = Some(Self {
            sink,
            _stream: stream,
        });
        Ok(())
    }
}

impl AudioPlayer {
    pub fn new() -> Self {
        let (sender, receiver) = channel();
        let alive = Arc::new(AtomicBool::new(true));
        let alive_clone = Arc::clone(&alive);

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

                match command {
                    AudioCommand::Play(path, volume) => {
                        let result = File::open(path)
                            .map_err(|error| error.to_string())
                            .and_then(|file| {
                                Playback::start(BufReader::new(file), volume, &mut active)
                            });
                        if let Err(error) = result {
                            tracing::error!("Failed to play audio file: {error}");
                        }
                    }
                    AudioCommand::PlayEmbedded(bytes, volume) => {
                        if let Err(error) =
                            Playback::start(std::io::Cursor::new(bytes), volume, &mut active)
                        {
                            tracing::error!("Failed to play bundled audio: {error}");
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
                    AudioCommand::Stop => active = None,
                }
            }

            alive_clone.store(false, Ordering::SeqCst);
        });

        Self { sender, alive }
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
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
        if !self.is_alive() {
            tracing::error!("Cannot play file: audio thread is not alive");
            return Err("Audio thread is not alive".to_string());
        }
        self.sender
            .send(AudioCommand::Play(path, volume))
            .map_err(|e| {
                tracing::error!("Failed to send Play command to audio thread: {}", e);
                e.to_string()
            })
    }

    pub fn play_embedded(&self, bytes: &'static [u8], volume: f32) -> Result<(), String> {
        if !self.is_alive() {
            tracing::error!("Cannot play embedded audio: audio thread is not alive");
            return Err("Audio thread is not alive".to_string());
        }
        self.sender
            .send(AudioCommand::PlayEmbedded(bytes, volume))
            .map_err(|e| {
                tracing::error!("Failed to send PlayEmbedded command to audio thread: {}", e);
                e.to_string()
            })
    }

    pub fn stop(&self) {
        if !self.is_alive() {
            tracing::warn!("Cannot stop audio: audio thread is not alive");
            return;
        }
        if let Err(e) = self.sender.send(AudioCommand::Stop) {
            tracing::error!("Failed to send Stop command to audio thread: {}", e);
        }
    }

    pub fn pause(&self) {
        if !self.is_alive() {
            tracing::warn!("Cannot pause audio: audio thread is not alive");
            return;
        }
        if let Err(e) = self.sender.send(AudioCommand::Pause) {
            tracing::error!("Failed to send Pause command to audio thread: {}", e);
        }
    }

    pub fn resume(&self) {
        if !self.is_alive() {
            tracing::warn!("Cannot resume audio: audio thread is not alive");
            return;
        }
        if let Err(e) = self.sender.send(AudioCommand::Resume) {
            tracing::error!("Failed to send Resume command to audio thread: {}", e);
        }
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
