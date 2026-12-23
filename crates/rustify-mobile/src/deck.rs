//! The sound of real files: one [`Player`] that follows what [`Playback`] says.
//!
//! Files are opened on a thread of their own. While paused there is no player and no audio
//! stream: playing again opens the file where it stopped.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use rustify_audio::{EqShared, Player, StreamDecoder};

use crate::state::Playback;

enum State {
    Opening(Receiver<Result<Player, String>>),
    Ready(Box<Player>),
}

struct Slot {
    path: PathBuf,
    state: State,
}

#[derive(Default)]
pub struct Deck {
    slot: Option<Slot>,
    eq: Arc<EqShared>,
    /// Songs in a row that could not be played.
    failures: usize,
    /// Another app wants the music quieter for a moment.
    pub duck: bool,
    /// The output went away: no new stream before this time.
    moving: Option<Instant>,
}

/// Android says that headphones are gone about when their stream dies. This long is left for
/// it to say so before the song goes on wherever the sound goes now.
const SETTLE: Duration = Duration::from_millis(700);

/// How loud the music stays while another app speaks.
const DUCKED: f32 = 0.25;

/// Opens `path` at `seconds`. The player comes paused, so that one that is no longer wanted
/// is never heard.
fn open(path: &Path, seconds: f32, eq: Arc<EqShared>) -> Receiver<Result<Player, String>> {
    let (send, receive) = channel();
    let path = path.to_owned();
    std::thread::spawn(move || {
        let made = StreamDecoder::file(&path).and_then(|reader| {
            let player = Player::play_decoder(reader, 0, None, eq, 1.0, "Rustify")?;
            player.pause();
            if seconds > 0.0 {
                player.seek_ms((seconds * 1000.0) as u64)?;
            }
            Ok(player)
        });
        // Nobody waits any more if the listener moved on.
        let _ = send.send(made);
    });
    receive
}

impl Deck {
    /// Whether an audio stream exists or is being made.
    pub fn is_open(&self) -> bool {
        self.slot.is_some()
    }

    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    /// Whether a file is being opened, so that the next look should be soon.
    pub fn is_opening(&self) -> bool {
        self.moving.is_some()
            || matches!(
                self.slot,
                Some(Slot {
                    state: State::Opening(_),
                    ..
                })
            )
    }

    /// Fades out and closes the stream, away from the thread that draws.
    fn release(&mut self) {
        if let Some(Slot {
            state: State::Ready(player),
            ..
        }) = self.slot.take()
        {
            std::thread::spawn(move || player.fade_out(Duration::from_millis(200)));
        }
    }

    /// Brings the sound and `playback` in line: what the listener did goes to the player, where
    /// the player is comes back. Returns what to tell the listener, if something went wrong.
    ///
    /// Call it often while something plays: it is also what starts the next song.
    pub fn sync(&mut self, playback: &mut Playback) -> Option<String> {
        let mut trouble = None;
        loop {
            let moved = std::mem::take(&mut playback.moved);
            let library = playback.library.clone();
            let track = playback.current().map(|t| &library.tracks[t]);
            let Some((track, path)) = track.and_then(|t| Some((t, t.path.as_ref()?))) else {
                self.release();
                return trouble;
            };
            if self.slot.as_ref().is_some_and(|s| &s.path != path) {
                self.release();
            }
            if !playback.playing {
                if let Some(Slot {
                    state: State::Ready(player),
                    ..
                }) = &self.slot
                    && !moved
                {
                    playback.position = player.position_ms() as f32 / 1000.0;
                }
                self.release();
                self.failures = 0;
                self.moving = None;
                return trouble;
            }
            let failed = match self.slot.as_mut().map(|s| &mut s.state) {
                None => {
                    if self.moving.is_some_and(|at| Instant::now() < at) {
                        return trouble;
                    }
                    self.start(path, playback.position);
                    return trouble;
                }
                Some(State::Opening(_)) if moved => {
                    self.start(path, playback.position);
                    return trouble;
                }
                Some(State::Opening(receive)) => match receive.try_recv() {
                    Err(TryRecvError::Empty) => return trouble,
                    Ok(Ok(player)) => {
                        player.set_volume(if self.duck { DUCKED } else { 1.0 });
                        player.resume();
                        self.moving = None;
                        self.failures = 0;
                        self.slot = Some(Slot {
                            path: path.clone(),
                            state: State::Ready(Box::new(player)),
                        });
                        return trouble;
                    }
                    Ok(Err(e)) => e,
                    Err(TryRecvError::Disconnected) => "the decoder stopped".into(),
                },
                Some(State::Ready(player)) => {
                    if moved {
                        match player.seek_ms((playback.position * 1000.0) as u64) {
                            Ok(()) => return trouble,
                            Err(e) => e,
                        }
                    } else if player.is_lost() {
                        // Headphones out, or in: the song moves to the new output. If they were
                        // pulled, Android says so and the pause comes before that.
                        playback.position = player.position_ms() as f32 / 1000.0;
                        self.slot = None;
                        self.moving = Some(Instant::now() + SETTLE);
                        return trouble;
                    } else if player.is_finished() {
                        match player.stream_error() {
                            Some(e) => e,
                            None => {
                                playback.finished();
                                continue;
                            }
                        }
                    } else {
                        player.set_volume(if self.duck { DUCKED } else { 1.0 });
                        let at = player.position_ms() as f32 / 1000.0;
                        playback.position = if track.seconds > 0.0 {
                            at.min(track.seconds)
                        } else {
                            at
                        };
                        return trouble;
                    }
                }
            };
            eprintln!("rustify: {}: {failed}", path.display());
            if self.moving.take().is_some() {
                // Not the song's fault: there is nowhere to play it.
                self.release();
                playback.pause();
                return Some("The audio output is not available. Playback is paused.".into());
            }
            trouble = Some(format!("Can't play \u{201c}{}\u{201d}", track.title));
            self.release();
            self.failures += 1;
            if self.failures >= playback.queue.len() {
                // Nothing in the queue can be played: stop instead of going round.
                playback.pause();
            } else {
                playback.next();
            }
        }
    }

    fn start(&mut self, path: &Path, seconds: f32) {
        self.slot = Some(Slot {
            path: path.to_owned(),
            state: State::Opening(open(path, seconds, self.eq.clone())),
        });
    }
}
