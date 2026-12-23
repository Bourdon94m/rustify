//! Everything the listener keeps, as a list.

use rust_glass::prelude::*;

use super::title;
use crate::Rustify;
use crate::kit::*;
use crate::library::Kind;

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
        let library = self.playback.library.clone();
        let collections = &library.collections;
        let of = |kind| (0..collections.len()).filter(move |&n| collections[n].kind == kind);
        let playlists = of(Kind::Playlist).filter(|_| filter != 2);
        let albums = of(Kind::Album).filter(|_| filter != 1);
        let liked = (filter != 2).then_some(library.liked());
        let list: Vec<usize> = liked.into_iter().chain(playlists).chain(albums).collect();
        for n in list {
            self.collection_row(ui, n);
        }
    }
}
