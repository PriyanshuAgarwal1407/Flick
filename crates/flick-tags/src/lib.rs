//! Basic audio tags: detect audio files, read title/artist/album/cover, group albums.
//! Read-only — no tag editing.

mod library;

pub use library::{Album, AlbumTrack, albums_by_artist, artists, group_albums};

use std::fs::{self, File};
use std::io::{BufReader, Seek};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, ensure};
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, FileType, TaggedFile, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey, Tag};

/// File extensions that identify audio when scanning a library.
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "m4a", "m4b", "aac", "alac", "flac", "ogg", "oga", "opus", "wav", "aif", "aiff", "aifc",
    "wma", "ape", "wv", "mka", "dsf", "dff", "caf", "mpc", "tta",
];

/// Identify an audio file by its extension, without opening it.
pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            AUDIO_EXTENSIONS
                .iter()
                .any(|candidate| ext.eq_ignore_ascii_case(candidate))
        })
}

/// An embedded cover image.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cover {
    pub mime: String,
    pub bytes: Vec<u8>,
}

/// Basic tags used for Music library display.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Tags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<u32>,
    pub duration: Duration,
    pub cover: Option<Cover>,
}

/// Read basic tags and duration from a local media file.
pub fn read(path: &Path) -> Result<Tags> {
    let read_file = || -> Result<Tags> {
        ensure!(fs::metadata(path)?.is_file(), "Expected a media file");
        let mut file = File::open(path)?;
        let mut probe = Probe::new(BufReader::new(&mut file)).guess_file_type()?;
        if probe.file_type().is_none() && is_mp4_path(path) {
            probe = probe.set_file_type(FileType::Mp4);
        }
        let mp4 = probe.file_type() == Some(FileType::Mp4);
        let tagged = match lofty_call(|| Ok(probe.read()?)) {
            Err(_) if mp4 => {
                file.rewind()?;
                lofty_call(|| {
                    Ok(
                        Probe::with_file_type(BufReader::new(&mut file), FileType::Mp4)
                            .options(ParseOptions::new().read_properties(false))
                            .read()?,
                    )
                })?
            }
            result => result?,
        };
        Ok(read_tags(&tagged))
    };
    read_file().with_context(|| format!("Reading tags from {}", path.display()))
}

fn is_mp4_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["mp4", "m4v", "mov", "m4a", "m4b"]
                .iter()
                .any(|candidate| ext.eq_ignore_ascii_case(candidate))
        })
}

fn lofty_call<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(f))
        .map_err(|_| anyhow!("Lofty could not process the media file"))?
}

fn ordered_tags(file: &TaggedFile) -> impl Iterator<Item = &Tag> + Clone {
    let primary = file.primary_tag_type();
    file.primary_tag().into_iter().chain(
        file.tags()
            .iter()
            .filter(move |tag| tag.tag_type() != primary),
    )
}

fn preferred_picture(file: &TaggedFile) -> Option<&Picture> {
    let pictures = ordered_tags(file).flat_map(|tag| tag.pictures().iter());
    pictures
        .clone()
        .find(|picture| picture.pic_type() == PictureType::CoverFront)
        .or_else(|| pictures.into_iter().next())
}

fn read_tags(file: &TaggedFile) -> Tags {
    let tags = ordered_tags(file);
    let text = |key| {
        tags.clone()
            .filter_map(|tag| tag.get_string(key))
            .find(|value| !value.trim().is_empty())
            .map(str::to_owned)
    };
    let number =
        |value: fn(&Tag) -> Option<u32>| tags.clone().filter_map(value).find(|number| *number > 0);
    let properties = file.properties();
    Tags {
        title: text(ItemKey::TrackTitle),
        artist: text(ItemKey::TrackArtist),
        album: text(ItemKey::AlbumTitle),
        album_artist: text(ItemKey::AlbumArtist),
        track_number: number(Tag::track),
        disc_number: number(Tag::disk),
        year: tags
            .clone()
            .find_map(|tag| tag.date().map(|date| u32::from(date.year))),
        duration: properties.duration(),
        cover: preferred_picture(file).map(|picture| Cover {
            mime: picture
                .mime_type()
                .map_or("application/octet-stream", MimeType::as_str)
                .to_owned(),
            bytes: picture.data().to_vec(),
        }),
    }
}

#[cfg(test)]
mod tests;
