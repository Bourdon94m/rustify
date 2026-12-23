//! The search field, tiles to browse, and what the sample music has to offer for a query.

use rust_glass::prelude::*;

use super::{nothing, section, title};
use crate::Rustify;
use crate::kit::*;
use crate::sample::{COLLECTIONS, GENRES, TRACKS, genre};

/// Tracks whose title, artist or genre contain `query`, and collections whose name or artist do.
fn matches(query: &str) -> (Vec<usize>, Vec<usize>) {
    let q = query.trim().to_lowercase();
    let has = |s: &str| s.to_lowercase().contains(&q);
    let tracks = (0..TRACKS.len())
        .filter(|&t| has(TRACKS[t].title) || has(TRACKS[t].artist) || has(genre(TRACKS[t].album)))
        .collect();
    let collections = (0..COLLECTIONS.len())
        .filter(|&n| has(COLLECTIONS[n].name) || has(COLLECTIONS[n].by))
        .collect();
    (tracks, collections)
}

impl Rustify {
    pub(super) fn search(&mut self, ui: &mut Ui) {
        title(ui, "Search");
        ui.space(8.0);
        let a = padded_row(ui, 48.0);
        let typed = !self.query.is_empty();
        let field = ui.in_rect("field", a, |ui| {
            ui.search_field(&mut self.query, "Songs, artists, albums")
        });
        if field.changed() {
            ui.ctx.request_relayout();
        }
        // The cross of the field is small: give it a target a finger can hit.
        if typed {
            let cross = sub(a, a.width() - 46.0, 2.0, TOUCH, TOUCH);
            if tap(ui, "clear", cross, "Clear search").0 {
                self.query.clear();
                ui.ctx.request_relayout();
            }
        }
        if self.query.trim().is_empty() {
            section(ui, "Browse all");
            self.genre_tiles(ui);
            return;
        }
        let (tracks, collections) = matches(&self.query);
        if tracks.is_empty() && collections.is_empty() {
            ui.space(24.0);
            nothing(
                ui,
                Icon::Search,
                "No results",
                "Try a song, an artist or a genre.",
            );
            return;
        }
        if !tracks.is_empty() {
            section(ui, "Songs");
            for t in tracks {
                // A song found on its own plays on within its album.
                let album = TRACKS[t].album;
                let at = COLLECTIONS[album]
                    .tracks
                    .iter()
                    .position(|&n| n == t)
                    .unwrap_or(0);
                self.track_row(ui, album, at, t);
            }
        }
        if !collections.is_empty() {
            section(ui, "Albums and playlists");
            for n in collections {
                self.collection_row(ui, n);
            }
        }
    }

    fn genre_tiles(&mut self, ui: &mut Ui) {
        const H: f32 = 96.0;
        const GAP: f32 = 10.0;
        let lines = GENRES.len().div_ceil(2) as f32;
        let a = padded_row(ui, lines * (H + GAP) - GAP);
        let w = (a.width() - GAP) * 0.5;
        for (i, &(label, color)) in GENRES.iter().enumerate() {
            let b = sub(
                a,
                (i % 2) as f32 * (w + GAP),
                (i / 2) as f32 * (H + GAP),
                w,
                H,
            );
            let (tapped, down) = tap(ui, ("genre", label), b, label);
            let color = Color::hex(color);
            let b = b.shrink(2.0 * down);
            ui.painter()
                .gradient(b, 18.0, color, color.lerp(INK, 0.6), vec2(0.6, 1.0));
            // The cover of an album of this genre, in the corner.
            if let Some(n) = (0..6).find(|&n| genre(n) == label) {
                let art = Rect::from_min_size(b.max - vec2(62.0, 62.0), vec2(52.0, 52.0));
                ui.painter().shadow(art, 8.0, 10.0, Color::black(0.35));
                self.art.paint(ui, art, n, 8.0);
            }
            text(
                ui,
                sub(b, 14.0, 10.0, b.width() - 24.0, 24.0),
                label,
                17.0,
                Weight::Bold,
                WHITE,
            );
            if tapped {
                self.query = label.into();
                ui.ctx.request_relayout();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_finds_songs_and_collections_without_regard_to_case() {
        let (tracks, collections) = matches("  NOVA ");
        assert_eq!(tracks, vec![0, 1, 2, 3]);
        assert_eq!(collections, vec![0]);
        assert!(!matches("jazz").0.is_empty());
        assert_eq!(matches("zzz"), (vec![], vec![]));
        assert_eq!(COLLECTIONS[collections[0]].name, "Lighthouse Frequencies");
    }
}
