//! Everything the listener keeps, as a list.

use rust_glass::prelude::*;

use super::title;
use crate::Rustify;
use crate::kit::*;
use crate::sample::{COLLECTIONS, Kind, LIKED};

impl Rustify {
    pub(super) fn library(&mut self, ui: &mut Ui) {
        title(ui, "Your Library");
        ui.space(4.0);
        if let Some(n) = chips(ui, &["All", "Playlists", "Albums"], self.filter) {
            self.filter = n;
            ui.ctx.request_relayout();
        }
        ui.space(10.0);
        let filter = self.filter;
        let playlists = (0..COLLECTIONS.len())
            .filter(|&n| filter != 2 && COLLECTIONS[n].kind == Kind::Playlist);
        let albums =
            (0..COLLECTIONS.len()).filter(|&n| filter != 1 && COLLECTIONS[n].kind == Kind::Album);
        let liked = (filter != 2).then_some(LIKED);
        let list: Vec<usize> = liked.into_iter().chain(playlists).chain(albums).collect();
        for n in list {
            self.collection_row(ui, n);
        }
    }
}
