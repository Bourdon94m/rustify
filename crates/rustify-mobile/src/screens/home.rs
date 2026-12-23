//! Greeting, facets, shortcuts and shelves.

use rust_glass::prelude::*;

use super::{section, title};
use crate::Rustify;
use crate::kit::*;
use crate::library::Kind;

const FACETS: [&str; 3] = ["All", "Playlists", "Albums"];

impl Rustify {
    pub(super) fn home(&mut self, ui: &mut Ui) {
        title(ui, "Good evening");
        ui.space(4.0);
        if let Some(n) = chips(ui, &FACETS, self.facet) {
            self.facet = n;
            ui.ctx.request_relayout();
        }
        let facet = self.facet;
        let library = self.playback.library.clone();
        let is = |n: usize, kind| library.collections.get(n).is_some_and(|c| c.kind == kind);
        let wanted = |n: usize| match facet {
            1 => !is(n, Kind::Album),
            2 => is(n, Kind::Album),
            _ => true,
        };
        ui.space(12.0);
        let (liked, all) = (library.liked(), 0..library.collections.len());
        let shortcuts: Vec<usize> = if library.real {
            std::iter::once(liked).chain(all.clone()).collect()
        } else {
            vec![liked, 6, 2, 7, 5, 8, 0, 9, 3, 10, 1, 4]
        };
        let shortcuts: Vec<usize> = shortcuts
            .into_iter()
            .filter(|&n| wanted(n))
            .take(6)
            .collect();
        self.shortcuts(ui, &shortcuts);

        let albums: Vec<usize> = all.clone().filter(|&n| is(n, Kind::Album)).collect();
        // Nobody picks music out of the listener's own files.
        let shelves = if library.real {
            [("Albums", albums), ("", Vec::new())]
        } else {
            let playlists = all.filter(|&n| is(n, Kind::Playlist)).collect();
            [("Made for you", playlists), ("New releases", albums)]
        };
        let recent = ("Recently played", self.playback.recent.clone());
        for (heading, cards) in shelves.into_iter().chain([recent]) {
            let cards: Vec<usize> = cards.into_iter().filter(|&n| wanted(n)).collect();
            if !cards.is_empty() {
                section(ui, heading);
                self.shelf(ui, heading, &cards);
            }
        }
    }

    /// Two columns of small plates.
    fn shortcuts(&mut self, ui: &mut Ui, list: &[usize]) {
        const H: f32 = 58.0;
        const GAP: f32 = 8.0;
        let lines = list.len().div_ceil(2) as f32;
        let a = padded_row(ui, lines * (H + GAP) - GAP);
        let w = (a.width() - GAP) * 0.5;
        let library = self.playback.library.clone();
        for (i, &n) in list.iter().enumerate() {
            let b = sub(
                a,
                (i % 2) as f32 * (w + GAP),
                (i / 2) as f32 * (H + GAP),
                w,
                H,
            );
            let (tapped, down) = tap(ui, ("shortcut", n), b, library.name(n));
            plate(ui, b, 12.0, down);
            self.art
                .paint(ui, sub(b, 5.0, 5.0, H - 10.0, H - 10.0), n, 8.0);
            let on = self.playback.current().is_some() && self.playback.context == n;
            let label = sub(b, H + 3.0, 4.0, b.width() - H - 10.0, H - 8.0);
            wrapped(
                ui,
                label,
                library.name(n),
                13.5,
                Weight::Semibold,
                if on { ACCENT } else { WHITE },
            );
            if tapped {
                self.open(ui, n);
            }
        }
    }

    /// A row of covers that scrolls sideways, from edge to edge.
    fn shelf(&mut self, ui: &mut Ui, key: &str, cards: &[usize]) {
        // The third card peeks in, which says that there is more.
        let w = ((ui.available_width() - PAD - 24.0) / 2.35)
            .clamp(124.0, 168.0)
            .round();
        let a = row(ui, w + 50.0);
        if !a.intersects(&ui.clip) {
            return;
        }
        ui.in_rect(("shelf", key), a, |ui| {
            ScrollArea::horizontal().height(a.height()).show(ui, |ui| {
                ui.spacing = 0.0;
                ui.allocate(vec2(PAD, 1.0));
                for (i, &n) in cards.iter().enumerate() {
                    if i > 0 {
                        ui.allocate(vec2(12.0, 1.0));
                    }
                    self.card(ui, n, w);
                }
                ui.allocate(vec2(PAD, 1.0));
            });
        });
    }

    fn card(&mut self, ui: &mut Ui, n: usize, w: f32) {
        let library = self.playback.library.clone();
        let a = ui.allocate(vec2(w, w + 50.0));
        if !a.intersects(&ui.clip) {
            return;
        }
        let (tapped, down) = tap(ui, ("card", n), a, library.name(n));
        let art = sub(a, 0.0, 0.0, w, w);
        self.art.paint(ui, art.shrink(3.0 * down), n, 14.0);
        let on = self.playback.current().is_some() && self.playback.context == n;
        text(
            ui,
            sub(a, 2.0, w + 7.0, w - 4.0, 21.0),
            library.name(n),
            14.5,
            Weight::Semibold,
            if on { ACCENT } else { WHITE },
        );
        let by = library
            .collections
            .get(n)
            .map_or("Your favourites", |c| &c.by);
        text(
            ui,
            sub(a, 2.0, w + 29.0, w - 4.0, 19.0),
            by,
            13.0,
            Weight::Regular,
            MUTED,
        );
        if tapped {
            self.open(ui, n);
        }
    }
}
