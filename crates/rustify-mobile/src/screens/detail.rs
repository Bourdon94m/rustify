//! One album or playlist.

use rust_glass::prelude::*;

use super::{kind, nothing, songs};
use crate::Rustify;
use crate::kit::*;

impl Rustify {
    pub(super) fn detail(&mut self, ui: &mut Ui, n: usize) {
        let library = self.playback.library.clone();
        let tracks = self.playback.tracks(n);
        // Upright, the cover sits over the name and the buttons. On its side they stand beside
        // it, so that the cover does not fill the screen.
        ui.space(12.0);
        let (art, name_at, by_at, actions) = if self.wide {
            let a = padded_row(ui, 152.0);
            // Past the back button, which floats at the left.
            let art = sub(a, 52.0, 0.0, 152.0, 152.0);
            let x = art.max.x + 20.0 - a.min.x;
            let line = |y, h| sub(a, x, y, a.width() - x, h);
            (art, line(16.0, 34.0), line(50.0, 22.0), line(80.0, 64.0))
        } else {
            let z = (ui.available_width() * 0.56).min(232.0).round();
            let a = row(ui, z);
            let art = Rect::from_center_size(a.center(), Vec2::splat(z));
            ui.space(16.0);
            (
                art,
                padded_row(ui, 34.0),
                padded_row(ui, 22.0),
                padded_row(ui, 64.0),
            )
        };
        ui.painter().shadow(art, 18.0, 30.0, Color::black(0.45));
        self.art.paint(ui, art, n, 18.0);

        text(ui, name_at, library.name(n), 26.0, Weight::Bold, WHITE);
        let by = library
            .collections
            .get(n)
            .map_or("The songs you liked", |c| &c.by);
        text(ui, by_at, by, 15.0, Weight::Semibold, WHITE);

        // Facts on the left, shuffle and play on the right.
        let a = actions;
        let seconds: f32 = tracks.iter().map(|&t| library.tracks[t].seconds).sum();
        let minutes = (seconds / 60.0).ceil() as u32;
        let count = songs(tracks.len());
        let facts = format!("{} · {count} · {minutes} min", kind(&library, n));
        text(
            ui,
            sub(a, 0.0, 0.0, a.width() - 130.0, 64.0),
            &facts,
            13.5,
            Weight::Regular,
            MUTED,
        );
        if tracks.is_empty() {
            ui.space(12.0);
            nothing(
                ui,
                Icon::Heart,
                "No liked songs yet",
                "Tap the heart next to a song.",
            );
            return;
        }
        let here = self.playback.context == n && self.playback.current().is_some();
        let playing = here && self.playback.playing;
        let shuffle = sub(a, a.width() - 120.0, 8.0, 48.0, 48.0);
        if mode_button(
            ui,
            "shuffle",
            shuffle,
            Icon::Shuffle,
            here && self.playback.shuffle,
            "Shuffle",
        ) {
            if here {
                let on = !self.playback.shuffle;
                self.playback.set_shuffle(on);
            } else {
                self.playback.play_shuffled(n);
            }
            ui.ctx.request_relayout();
        }
        if play_button(
            ui,
            "play",
            sub(a, a.width() - 60.0, 2.0, 60.0, 60.0),
            playing,
        ) {
            if here {
                self.playback.toggle();
            } else {
                self.playback.play(n, 0);
            }
            ui.ctx.request_relayout();
        }
        ui.space(4.0);
        for (at, t) in tracks.into_iter().enumerate() {
            self.track_row(ui, n, at, t);
        }
    }

    /// Floats over the page, so that it stays at hand while the list scrolls.
    pub(super) fn back_button(&mut self, ctx: &mut Context, n: usize) {
        let at = rect(
            ctx.screen.min.x + self.insets.left + 12.0,
            self.insets.top + 6.0,
            TOUCH,
            TOUCH,
        );
        let material = ctx.theme.regular;
        Panel::new(("back", n), at)
            .corner(Corner::Capsule)
            .material(material)
            .padding(0.0)
            .show(ctx, |ui| {
                if icon_button(ui, "back", at, Icon::ChevronLeft, 24.0, WHITE, "Back") {
                    self.back(ui.ctx);
                }
            });
    }
}
