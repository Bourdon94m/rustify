//! The phone interface of Rustify, on the same `rust-glass` renderer as the desktop app.
//!
//! On a phone, and in the preview given a folder, it plays real files. Without one it shows
//! made-up music and **playback is simulated**.

mod art;
mod bars;
mod deck;
mod device;
mod kit;
pub mod library;
#[cfg(target_os = "android")]
mod platform;
mod sample;
mod saved;
mod screens;
#[cfg(target_os = "android")]
mod service;
pub mod session;
pub mod state;
pub mod streaming;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rust_glass::input::Key;
use rust_glass::prelude::*;

pub use device::{Access, Gate};
use library::Library;
use state::{Nav, Playback};
use streaming::Streaming;

/// The parts of the screen the system keeps for itself, in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Insets {
    /// What a phone roughly has, for the preview: a status bar and a gesture bar.
    pub const PREVIEW: Insets = Insets {
        top: 32.0,
        right: 0.0,
        bottom: 20.0,
        left: 0.0,
    };
}

pub struct Rustify {
    pub nav: Nav,
    pub playback: Playback,
    /// What is typed into the search field.
    pub query: String,
    pub insets: Insets,
    /// The screen is wider than it is tall, as a phone on its side.
    wide: bool,
    /// The choice on Home, and the one in the library.
    facet: usize,
    filter: usize,
    /// Where the finger holds the seek bar, from 0 to 1.
    seek: Option<f32>,
    /// When the simulated clock was last moved on.
    clock: Option<f64>,
    art: art::Art,
    deck: deck::Deck,
    /// Where real music comes from. `None` with the made-up music.
    device: Option<device::Device>,
    /// The last thing that went wrong.
    pub notice: Option<String>,
    /// The listener was not shown it yet.
    unsaid: bool,
    /// Since when it is on the screen.
    said: Option<f64>,
    /// Another app has the sound for a while.
    interrupted: bool,
    /// What is kept between runs. `None` keeps nothing.
    keeper: Option<session::Keeper>,
    streaming: Option<Arc<Streaming>>,
}

impl Default for Rustify {
    fn default() -> Self {
        Self::new()
    }
}

impl Rustify {
    fn with(playback: Playback, device: Option<device::Device>) -> Self {
        Self {
            nav: Nav::default(),
            playback,
            query: String::new(),
            insets: Insets::PREVIEW,
            wide: false,
            facet: 0,
            filter: 0,
            seek: None,
            clock: None,
            art: art::Art::default(),
            deck: deck::Deck::default(),
            device,
            notice: None,
            unsaid: false,
            said: None,
            interrupted: false,
            keeper: None,
            streaming: None,
        }
    }

    /// The made-up music, on Home, with a song loaded and paused.
    pub fn new() -> Self {
        let mut playback = Playback::new(Arc::new(Library::sample()));
        playback.liked.extend([0, 5, 9, 17, 23]);
        for collection in [2, 8, 4, 6] {
            playback.play(collection, 0);
        }
        playback.playing = false;
        playback.seek(0.36);
        Self::with(playback, None)
    }

    /// The audio files in `folder`, which the interface calls `label`. `access` is what has
    /// to allow reading them.
    pub fn with_folder(folder: PathBuf, label: String, access: Option<Box<dyn Access>>) -> Self {
        let device = device::Device::new(folder, label, access);
        Self::with(Playback::new(Arc::default()), Some(device))
    }

    /// What stands in the way of the music.
    pub fn gate(&self) -> Gate {
        self.device
            .as_ref()
            .map_or(Gate::Open, |d| d.gate(&self.playback.library))
    }

    pub fn init_streaming(&mut self, data_dir: PathBuf) {
        let s = Arc::new(Streaming::new(data_dir));
        self.deck.streaming = Some(s.clone());
        self.streaming = Some(s);
    }

    /// Whether there is an audio stream, or one on its way.
    pub fn has_audio_stream(&self) -> bool {
        self.deck.is_open()
    }

    /// Lets go of what belonged to a window that is gone, before another is set up.
    pub fn window_opened(&mut self) {
        self.art = art::Art::default();
        self.clock = None;
        self.said = None;
        self.seek = None;
        if let Some(device) = &mut self.device {
            device.reopen();
        }
    }

    /// Brings the sound and the state in line, as [`deck::Deck::sync`] does.
    pub fn sync_sound(&mut self) {
        // Playing again, by whatever means, ends an interruption.
        self.interrupted &= !self.playback.playing;
        if let Some(trouble) = self.deck.sync(&mut self.playback) {
            self.notice = Some(trouble);
            self.unsaid = true;
        }
    }

    fn advance(&mut self, ctx: &mut Context) {
        let before = self.clock.replace(ctx.time).unwrap_or(ctx.time);
        if let Some(device) = &mut self.device {
            device.watch(ctx.time, ctx.input.focused);
            let new = device.scanned();
            if device.waiting() {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            if let Some(new) = new {
                self.art.load(ctx, new.library.liked(), new.pictures);
                self.playback
                    .set_library(Arc::new(new.library), &mut self.nav);
                self.restore_queue();
                ctx.request_relayout();
            }
        } else {
            self.playback.tick((ctx.time - before) as f32);
        }
        self.sync_sound();
    }

    /// At the first page there is nowhere left to go: a phone leaves the app
    /// running behind, and the preview does nothing.
    fn back(&mut self, ctx: &mut Context) {
        if self.nav.back() {
            ctx.request_relayout();
        } else {
            ctx.move_to_background();
        }
    }
}

impl App for Rustify {
    fn setup(&mut self, ctx: &mut Context) {
        ctx.theme.dark = true;
        ctx.theme.accent = kit::ACCENT;
        ctx.theme.body_size = 16.0;
        ctx.theme.control_height = 48.0;
        ctx.theme.scroll_bars = false;
        // The glass of the desktop app.
        ctx.theme.thick.blur = 28.0;
        ctx.theme.regular.blur = 21.0;
        ctx.theme.glass_tint = 0.22;
        let library = &self.playback.library;
        self.art.load(ctx, library.liked(), art::drawn(library));
    }

    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        #[cfg(target_os = "android")]
        {
            let a = ctx.safe_area();
            self.insets = Insets {
                top: a.top,
                right: a.right,
                bottom: a.bottom,
                left: a.left,
            };
        }
        // The back gesture of a phone, or Escape in the preview.
        if ctx.input.take_key(Key::Escape) || ctx.input.take_back() {
            self.back(ctx);
        }
        self.advance(ctx);
        self.screens(ctx);
        // What was just tapped is heard without waiting for the next frame.
        self.sync_sound();
        self.show_notice(ctx);
        if self.playback.playing {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    // On a Xiaomi 13T Pro (Mali, 120 Hz) a frame handed over while the GPU still draws the one
    // before now and then holds everything up for 130 ms. At 60 a second they do not meet.
    #[cfg(target_os = "android")]
    fn frame_limit(&self) -> Option<Duration> {
        Some(Duration::from_nanos(16_666_667))
    }

    // With the window gone there are no frames, but the next song still has to start. On
    // Android a thread of its own does this, see `service`.
    fn minimized_interval(&self) -> Option<Duration> {
        (self.device.is_some() && self.playback.playing).then_some(Duration::from_millis(200))
    }

    fn minimized_update(&mut self) {
        self.sync_sound();
    }
}

/// How the window or activity is opened.
pub fn options() -> Options {
    Options {
        title: "Rustify mobile preview".into(),
        size: (412.0, 915.0),
        min_size: (320.0, 360.0),
        ..Default::default()
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: rust_glass::AndroidApp) {
    service::run(app);
}
