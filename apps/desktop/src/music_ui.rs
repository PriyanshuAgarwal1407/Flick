use crate::a11y::{A11y, A11yClickExt, A11yScopeExt, Role as A11yRole};
use crate::i18n::tr;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    rc::Rc,
};

use flick_core::playlist::Entry;
use flick_tags::Album;
use gpui::{
    ClickEvent, Context, Div, ElementId, FontWeight, ObjectFit, Stateful,
    UniformListScrollHandle, Window, div, img, prelude::*, px, uniform_list,
};

use crate::{
    model::format_time,
    music::{Song, album_entries, albums},
    theme::ActiveTheme,
};

use super::{Control, Flick, chrome_ui::{h_flex, v_flex}, player_ui::Origin};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Albums,
    Artists,
    Songs,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SongSort {
    #[default]
    Title,
    Artist,
    Album,
    Duration,
}

#[derive(Default)]
pub(super) struct MusicView {
    albums: Vec<Album>,
    covers: Vec<Option<PathBuf>>,
    tracks: HashMap<PathBuf, (usize, usize)>,
    tab: Tab,
    artist: Option<String>,
    sort: SongSort,
    descending: bool,
    scroll: UniformListScrollHandle,
    results: Option<(String, Rc<[MusicRow]>)>,
}

#[derive(Clone)]
enum MusicRow {
    Album(usize),
    Artist(String),
    Song(usize, usize),
}

impl MusicView {
    pub(super) fn new(songs: &[Song]) -> Self {
        let mut view = Self::default();
        view.rebuild(songs);
        view
    }

    fn rebuild(&mut self, songs: &[Song]) {
        let covers: HashMap<_, _> = songs
            .iter()
            .filter_map(|song| Some((song.path.as_path(), song.poster.as_ref()?)))
            .collect();
        self.albums = albums(songs);
        self.covers =
            self.albums
                .iter()
                .map(|album| {
                    album.tracks.iter().find_map(|track| {
                        covers.get(track.path.as_path()).map(|path| (*path).clone())
                    })
                })
                .collect();
        self.tracks = self
            .albums
            .iter()
            .enumerate()
            .flat_map(|(album, group)| {
                group
                    .tracks
                    .iter()
                    .enumerate()
                    .map(move |(track, song)| (song.path.clone(), (album, track)))
            })
            .collect();
        if self.artist.as_ref().is_some_and(|artist| {
            flick_tags::albums_by_artist(&self.albums, artist)
                .next()
                .is_none()
        }) {
            self.artist = None;
        }
        self.results = None;
    }

    fn reset_results(&mut self) {
        self.results = None;
        self.scroll = UniformListScrollHandle::new();
    }

    fn filtered(&mut self, query: &str) -> Rc<[MusicRow]> {
        if let Some((cached, rows)) = &self.results
            && cached == query
        {
            return rows.clone();
        }
        self.scroll = UniformListScrollHandle::new();
        let normalized = query.to_lowercase();
        let words = normalized.split_whitespace().collect::<Vec<_>>();
        let matches = |fields: &[&str]| {
            let text = fields.join(" ").to_lowercase();
            words.iter().all(|word| text.contains(word))
        };
        let album_matches = |album: &Album| {
            let artist = album.artist.as_deref().unwrap_or(tr("Unknown Artist"));
            matches(&[&album.title, artist])
                || album.tracks.iter().any(|track| {
                    matches(&[
                        &track.title,
                        track.tags.artist.as_deref().unwrap_or(""),
                        &album.title,
                        artist,
                    ])
                })
        };
        let rows: Vec<MusicRow> = match self.tab {
            Tab::Albums => self
                .albums
                .iter()
                .enumerate()
                .filter(|(_, album)| words.is_empty() || album_matches(album))
                .map(|(index, _)| MusicRow::Album(index))
                .collect(),
            Tab::Artists if self.artist.is_some() => self
                .albums
                .iter()
                .enumerate()
                .filter(|(_, album)| {
                    album.artist == self.artist && (words.is_empty() || album_matches(album))
                })
                .map(|(index, _)| MusicRow::Album(index))
                .collect(),
            Tab::Artists => {
                let matching = (!words.is_empty()).then(|| {
                    self.albums
                        .iter()
                        .filter(|album| album_matches(album))
                        .filter_map(|album| album.artist.as_deref())
                        .collect::<HashSet<_>>()
                });
                flick_tags::artists(&self.albums)
                    .into_iter()
                    .filter(|artist| {
                        matching
                            .as_ref()
                            .is_none_or(|artists| artists.contains(artist))
                    })
                    .map(|artist| MusicRow::Artist(artist.to_owned()))
                    .collect()
            }
            Tab::Songs => {
                let mut songs = self
                    .albums
                    .iter()
                    .enumerate()
                    .flat_map(|(i, album)| {
                        let artist = album.artist.as_deref().unwrap_or(tr("Unknown Artist"));
                        let empty = words.is_empty();
                        album
                            .tracks
                            .iter()
                            .enumerate()
                            .filter_map(move |(j, track)| {
                                let performer = track.tags.artist.as_deref().unwrap_or(artist);
                                (empty || matches(&[&track.title, performer, &album.title, artist]))
                                    .then_some((
                                        i,
                                        j,
                                        &track.title,
                                        performer,
                                        &album.title,
                                        track.tags.duration,
                                    ))
                            })
                    })
                    .collect::<Vec<_>>();
                match self.sort {
                    SongSort::Title => songs.sort_by_cached_key(|song| song.2.to_lowercase()),
                    SongSort::Artist => songs.sort_by_cached_key(|song| song.3.to_lowercase()),
                    SongSort::Album => songs.sort_by_cached_key(|song| song.4.to_lowercase()),
                    SongSort::Duration => songs.sort_by_key(|song| song.5),
                }
                if self.descending {
                    songs.reverse();
                }
                songs
                    .into_iter()
                    .map(|(i, j, ..)| MusicRow::Song(i, j))
                    .collect()
            }
        };
        let rows: Rc<[MusicRow]> = Rc::from(rows);
        self.results = Some((query.to_owned(), rows.clone()));
        rows
    }
}

impl Flick {
    pub(super) fn rebuild_music(&mut self) {
        self.music.rebuild(&self.store.data.music);
    }

    pub(super) fn play_song(
        &mut self,
        path: &Path,
        origin: Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(&(album, track)) = self.music.tracks.get(path) {
            self.play_album(album, track, origin, window, cx);
        }
    }

    fn play_album(
        &mut self,
        album: usize,
        track: usize,
        origin: Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entries: Vec<Entry> = album_entries(&self.music.albums[album]);
        self.queue.replace_entries(entries);
        self.open_queue_item(track, origin, window, cx);
    }

    pub(super) fn music_page(&mut self, width: f32, cx: &Context<Self>) -> Div {
        let t = cx.theme();
        let mut tabs = h_flex().gap_2().pb_2();
        for (id, title, tab) in [
            ("music-albums", tr("Albums"), Tab::Albums),
            ("music-artists", tr("Artists"), Tab::Artists),
            ("music-songs", tr("Songs"), Tab::Songs),
        ] {
            tabs = tabs.child(self.button(
                id,
                None,
                title,
                self.music.tab == tab,
                cx,
                move |this, _, cx| {
                    this.music.tab = tab;
                    this.music.artist = None;
                    this.music.reset_results();
                    cx.notify();
                },
            ));
        }
        let mut page = v_flex().flex_1().min_h(px(0.)).child(tabs);
        if self.store.data.music.is_empty() {
            return page.child(self.import_empty_state(cx).unwrap_or_else(|| {
                super::library_ui::empty_state(
                    t,
                    "audio-lines",
                    tr("No music in your library"),
                    tr("Add songs or a folder of music."),
                )
                .child(
                    h_flex()
                        .justify_center()
                        .gap_2()
                        .child(self.button(
                            "music-empty-add",
                            Some("plus"),
                            tr("Add Files…"),
                            true,
                            cx,
                            |this, w, cx| this.handle(Control::AddVideos, w, cx),
                        ))
                        .child(self.button(
                            "music-empty-folder",
                            Some("folder-plus"),
                            tr("Add Folder…"),
                            false,
                            cx,
                            |this, w, cx| this.handle(Control::AddFolder, w, cx),
                        )),
                )
            }));
        }
        if let Some(artist) = &self.music.artist {
            page = page.child(
                h_flex()
                    .gap_2()
                    .pb_2()
                    .min_w(px(0.))
                    .child(self.button(
                        "music-back-artists",
                        Some("arrow-left"),
                        tr("All Artists"),
                        false,
                        cx,
                        |this, _, cx| {
                            this.music.artist = None;
                            this.music.reset_results();
                            cx.notify();
                        },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .child(artist.clone()),
                    ),
            );
        }
        let rows = self.music.filtered(self.query.trim());
        if rows.is_empty() {
            let (title, detail) = if self.query.trim().is_empty() {
                (
                    tr("No tagged artists"),
                    tr("Edit a song’s tags to add its artist."),
                )
            } else {
                (
                    tr("No music matches your search"),
                    tr("Try another title, artist, or album."),
                )
            };
            return page.child(super::library_ui::empty_state(
                t,
                "audio-lines",
                title,
                detail,
            ));
        }
        if self.music.tab == Tab::Songs {
            page = page.child(self.song_headings(cx));
        }
        let grid = self.music.tab == Tab::Albums || self.music.artist.is_some();
        let columns = if grid {
            ((width + 12.) / 152.).floor().max(1.) as usize
        } else {
            1
        };
        let cover = ((width - 12. * (columns - 1) as f32) / columns as f32).clamp(96., 184.);
        let entity = cx.entity().downgrade();
        let viewport = A11y::new("music-results", A11yRole::ScrollArea, tr("Music"))
            .scrolling(&self.music.scroll.0.borrow().base_handle);
        page.child(
            uniform_list(
                "music-results",
                rows.len().div_ceil(columns),
                move |range, _, cx| {
                    let Some(entity) = entity.upgrade() else {
                        return Vec::new();
                    };
                    entity.update(cx, |this, cx| {
                        range
                            .map(|row| {
                                let start = row * columns;
                                h_flex().w_full().items_start().gap(px(12.)).children(
                                    rows[start..(start + columns).min(rows.len())].iter().map(
                                        |item| match item {
                                            MusicRow::Album(index) => {
                                                this.album_card(*index, cover, cx)
                                            }
                                            MusicRow::Artist(artist) => this.artist_row(artist, cx),
                                            MusicRow::Song(album, track) => {
                                                this.song_row(*album, *track, cx)
                                            }
                                        },
                                    ),
                                )
                            })
                            .collect()
                    })
                },
            )
            .track_scroll(self.music.scroll.clone())
            .flex_1()
            .min_h(px(0.))
            .a11y_scope(viewport),
        )
    }

    fn album_card(&self, index: usize, size: f32, cx: &Context<Self>) -> Stateful<Div> {
        let t = cx.theme();
        let album = &self.music.albums[index];
        let first = album.tracks[0].path.clone();
        let id = ElementId::from(("music-album", gpui::hash(&(&album.title, &album.artist))));
        let card = v_flex()
            .id(id.clone())
            .w(px(size))
            .pb_3()
            .gap_1()
            .cursor_pointer()
            .rounded(px(t.card_radius))
            .hover(|d| d.bg(t.control_hover))
            .active(|d| d.bg(t.control))
            .a11y_click(
                A11y::new(id.clone(), A11yRole::Row, &album.title)
                    .help(album.artist.as_deref().unwrap_or_default())
                    .focus(self.control_handle(&id, cx)),
                cx.listener(move |this, event: &ClickEvent, window, cx| {
                    this.play_song(&first, Origin::of(event), window, cx);
                }),
            )
            .child(
                div()
                    .relative()
                    .size(px(size))
                    .rounded(px(t.card_radius))
                    .bg(t.control)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::assets::icon("audio-lines", 32., t.muted))
                    .when_some(self.music.covers[index].clone(), |d, path| {
                        d.child(
                            img(path)
                                .when_some(
                                    self.library_ui_state.posters.as_ref(),
                                    |image, cache| image.image_cache(cache),
                                )
                                .id("cover")
                                .absolute()
                                .inset_0()
                                .size_full()
                                .rounded(px(t.card_radius))
                                .object_fit(ObjectFit::Cover),
                        )
                    }),
            )
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(album.title.clone()),
            )
            .child(
                div().text_color(t.muted).truncate().child(
                    album
                        .artist
                        .as_deref()
                        .unwrap_or(tr("Unknown Artist"))
                        .to_owned(),
                ),
            );
        self.focusable(card, &id, None, t.card_radius, (-2., -2.), cx)
    }

    fn artist_row(&self, artist: &str, cx: &Context<Self>) -> Stateful<Div> {
        let t = cx.theme();
        let name = artist.to_owned();
        let id = ElementId::from(("music-artist", gpui::hash(&artist)));
        let row = h_flex()
            .id(id.clone())
            .cursor_pointer()
            .w_full()
            .h(t.font(38.))
            .gap_2()
            .px_2()
            .rounded(px(t.radius))
            .hover(|d| d.bg(t.control_hover))
            .active(|d| d.bg(t.control))
            .child(crate::assets::icon("audio-lines", 16., t.muted))
            .child(div().flex_1().min_w(px(0.)).truncate().child(name.clone()))
            .a11y_click(
                A11y::new(id.clone(), A11yRole::Row, artist).focus(self.control_handle(&id, cx)),
                cx.listener(move |this, _, _, cx| {
                    this.music.artist = Some(name.clone());
                    this.music.reset_results();
                    cx.notify();
                }),
            );
        self.focusable(row, &id, None, t.radius, (-2., -2.), cx)
    }

    fn song_headings(&self, cx: &Context<Self>) -> Div {
        let t = cx.theme();
        let mut row = h_flex()
            .w_full()
            .gap_1()
            .pb_1()
            .border_b_1()
            .border_color(t.border);
        for (index, (sort, title)) in [
            (SongSort::Title, tr("Title")),
            (SongSort::Artist, tr("Artist")),
            (SongSort::Album, tr("Album")),
            (SongSort::Duration, tr("Duration")),
        ]
        .into_iter()
        .enumerate()
        {
            let label = if self.music.sort == sort {
                format!("{title} {}", if self.music.descending { "↓" } else { "↑" })
            } else {
                title.to_owned()
            };
            row = row.child(song_column(
                div().child(self.button(
                    ("music-sort", index),
                    None,
                    label,
                    false,
                    cx,
                    move |this, _, cx| {
                        this.music.descending = this.music.sort == sort && !this.music.descending;
                        this.music.sort = sort;
                        this.music.reset_results();
                        cx.notify();
                    },
                )),
                sort,
                cx,
            ));
        }
        row.child(div().flex_none().w(t.font(32.)))
    }

    fn song_row(&self, album_index: usize, track: usize, cx: &Context<Self>) -> Stateful<Div> {
        let t = cx.theme();
        let album = &self.music.albums[album_index];
        let song = &album.tracks[track];
        let path = song.path.clone();
        let playing = path.clone();
        let id = ElementId::from(("music-song", gpui::hash(&path)));
        let artist = song
            .tags
            .artist
            .as_deref()
            .or(album.artist.as_deref())
            .unwrap_or(tr("Unknown Artist"));
        let duration = if song.tags.duration.is_zero() {
            "—".into()
        } else {
            format_time(song.tags.duration.as_secs_f64())
        };
        let row = h_flex()
            .id(id.clone())
            .w_full()
            .h(t.font(36.))
            .gap_1()
            .rounded(px(t.radius))
            .cursor_pointer()
            .hover(|d| d.bg(t.control_hover))
            .active(|d| d.bg(t.control))
            .a11y_click(
                A11y::new(id.clone(), A11yRole::Row, &song.title)
                    .help(format!("{artist} · {} · {duration}", album.title))
                    .focus(self.control_handle(&id, cx)),
                cx.listener(move |this, event: &ClickEvent, window, cx| {
                    this.play_song(&playing, Origin::of(event), window, cx);
                }),
            )
            .child(song_column(
                div().px_2().truncate().child(song.title.clone()),
                SongSort::Title,
                cx,
            ))
            .child(song_column(
                div()
                    .px_2()
                    .truncate()
                    .text_color(t.muted)
                    .child(artist.to_owned()),
                SongSort::Artist,
                cx,
            ))
            .child(song_column(
                div()
                    .px_2()
                    .truncate()
                    .text_color(t.muted)
                    .child(album.title.clone()),
                SongSort::Album,
                cx,
            ))
            .child(song_column(
                div().px_2().truncate().text_color(t.muted).child(duration),
                SongSort::Duration,
                cx,
            ))
            .child(
                self.icon_button(
                    ("music-song-more", gpui::hash(&path)),
                    "more-horizontal",
                    tr("More song actions"),
                    cx,
                    {
                        let path = path.clone();
                        let card = id.clone();
                        move |this, window, cx| {
                            let at = window.mouse_position();
                            this.open_card_menu(path.clone(), card.clone(), at, window, cx)
                        }
                    },
                )
                .w(t.font(32.)),
            );
        let bounds = self.focused_card.clone();
        let row = row.relative().when(self.keyboard_focused(&id, cx), |d| {
            d.child(
                gpui::canvas(move |rect, _, _| bounds.set(rect), |_, _, _, _| {})
                    .absolute()
                    .inset_0()
                    .size_full(),
            )
        });
        // Its id is `video_id("music-song", path)`, as the card menu expects.
        let row = self.with_card_menu(row, "music-song", path, cx);
        self.focusable(row, &id, None, t.radius, (-2., -2.), cx)
    }
}

fn song_column(cell: Div, column: SongSort, cx: &Context<Flick>) -> Div {
    match column {
        SongSort::Title => cell.flex_1().min_w(px(0.)),
        SongSort::Artist | SongSort::Album => cell.w(gpui::relative(0.22)).min_w(px(0.)),
        SongSort::Duration => cell.flex_none().w(cx.theme().font(88.)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_search_keeps_album_order_and_song_sort_is_independent() {
        let songs = [(1, "東京"), (2, "A song")].map(|(track, title)| Song {
            path: PathBuf::from(format!("track-{track}.flac")),
            title: Some(title.into()),
            artist: Some("Performer".into()),
            album: Some("Compilation".into()),
            album_artist: Some("Various Artists".into()),
            track: Some(track),
            ..Song::default()
        });
        let mut view = MusicView::new(&songs);
        let albums = view.filtered("東京 Performer");
        assert!(matches!(&*albums, [MusicRow::Album(0)]));
        view.tab = Tab::Songs;
        view.reset_results();
        let tracks = view.filtered("various compilation");
        assert!(matches!(
            &*tracks,
            [MusicRow::Song(0, 1), MusicRow::Song(0, 0)]
        ));
        view.tab = Tab::Artists;
        view.reset_results();
        let artists = view.filtered("東京");
        assert!(matches!(&*artists, [MusicRow::Artist(name)] if name == "Various Artists"));
        assert_eq!(view.albums[0].tracks[0].title, "東京");
    }
}

