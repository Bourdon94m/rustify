//! The phone interface of Rustify, on the same `rust-glass` renderer as the desktop app.
//!
//! The music is made up and **playback is simulated**, see [`state`].

mod art;
mod bars;
mod kit;
pub mod sample;
mod screens;
pub mod state;

use rust_glass::input::Key;
use rust_glass::prelude::*;

use state::{Nav, Playback};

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
}

impl Default for Rustify {
    fn default() -> Self {
        Self::new()
    }
}

impl Rustify {
    /// Starts on Home, with a song loaded and paused.
    pub fn new() -> Self {
        let mut playback = Playback::default();
        playback.liked.extend([0, 5, 9, 17, 23]);
        for collection in [2, 8, 4, 6] {
            playback.play(collection, 0);
        }
        playback.playing = false;
        playback.seek(0.36);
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
        }
    }

    fn advance(&mut self, ctx: &mut Context) {
        let before = self.clock.replace(ctx.time).unwrap_or(ctx.time);
        self.playback.tick((ctx.time - before) as f32);
        if self.playback.playing {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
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
        self.art.load(ctx);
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
    if let Err(e) = rust_glass::run_android(app, options(), Rustify::new()) {
        eprintln!("rustify: {e}");
    }
}
