//! Greeting, facets, shortcuts and shelves.

use rust_glass::prelude::*;

use super::{name, section, title};
use crate::Rustify;
use crate::kit::*;
use crate::sample::{COLLECTIONS, Kind, LIKED};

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
        let wanted = move |n: usize| match facet {
            1 => COLLECTIONS.get(n).is_none_or(|c| c.kind == Kind::Playlist),
            2 => COLLECTIONS.get(n).is_some_and(|c| c.kind == Kind::Album),
            _ => true,
        };
        ui.space(12.0);
        let shortcuts: Vec<usize> = [LIKED, 6, 2, 7, 5, 8, 0, 9, 3, 10, 1, 4]
            .into_iter()
            .filter(|&n| wanted(n))
            .take(6)
            .collect();
        self.shortcuts(ui, &shortcuts);

        let playlists: Vec<usize> = (0..COLLECTIONS.len())
            .filter(|&n| COLLECTIONS[n].kind == Kind::Playlist)
            .collect();
        let albums: Vec<usize> = (0..COLLECTIONS.len())
            .filter(|&n| COLLECTIONS[n].kind == Kind::Album)
            .collect();
        let recent: Vec<usize> = self.playback.recent.clone();
        for (heading, cards) in [
            ("Made for you", playlists),
            ("New releases", albums),
            ("Recently played", recent),
        ] {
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
        for (i, &n) in list.iter().enumerate() {
            let b = sub(
                a,
                (i % 2) as f32 * (w + GAP),
                (i / 2) as f32 * (H + GAP),
                w,
                H,
            );
            let (tapped, down) = tap(ui, ("shortcut", n), b, name(n));
            plate(ui, b, 12.0, down);
            self.art
                .paint(ui, sub(b, 5.0, 5.0, H - 10.0, H - 10.0), n, 8.0);
            let on = self.playback.current().is_some() && self.playback.context == n;
            let label = sub(b, H + 3.0, 4.0, b.width() - H - 10.0, H - 8.0);
            wrapped(
                ui,
                label,
                name(n),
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
        let a = ui.allocate(vec2(w, w + 50.0));
        if !a.intersects(&ui.clip) {
            return;
        }
        let (tapped, down) = tap(ui, ("card", n), a, name(n));
        let art = sub(a, 0.0, 0.0, w, w);
        self.art.paint(ui, art.shrink(3.0 * down), n, 14.0);
        let on = self.playback.current().is_some() && self.playback.context == n;
        text(
            ui,
            sub(a, 2.0, w + 7.0, w - 4.0, 21.0),
            name(n),
            14.5,
            Weight::Semibold,
            if on { ACCENT } else { WHITE },
        );
        let by = COLLECTIONS.get(n).map_or("Your favourites", |c| c.by);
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
