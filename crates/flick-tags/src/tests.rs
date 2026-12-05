use std::path::{Path, PathBuf};
use std::time::Duration;

use lofty::config::WriteOptions;
use lofty::tag::{ItemKey, Tag, TagExt, TagType};

use super::*;

fn wav() -> Vec<u8> {
    const RATE: u32 = 8_000;
    const DATA_LEN: u32 = 1_600;
    let mut bytes = Vec::new();
    bytes.extend(b"RIFF");
    bytes.extend((36 + DATA_LEN).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(RATE.to_le_bytes());
    bytes.extend((RATE * 2).to_le_bytes());
    bytes.extend(2_u16.to_le_bytes());
    bytes.extend(16_u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(DATA_LEN.to_le_bytes());
    bytes.resize(bytes.len() + DATA_LEN as usize, 0);
    bytes
}

#[test]
fn recognizes_audio_extensions_case_insensitively() {
    for extension in AUDIO_EXTENSIONS {
        assert!(is_audio(Path::new(&format!(
            "song.{}",
            extension.to_ascii_uppercase()
        ))));
    }
    assert!(is_audio(Path::new("unsupported-by-lofty.wma")));
    assert!(!is_audio(Path::new("movie.mp4")));
    assert!(!is_audio(Path::new("no-extension")));
}

#[test]
fn reads_basic_wav_tags_and_duration() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.wav");
    fs::write(&path, wav()).unwrap();
    let mut tag = Tag::new(TagType::Id3v2);
    assert!(tag.insert_text(ItemKey::TrackTitle, "Hello".into()));
    assert!(tag.insert_text(ItemKey::TrackArtist, "Artist".into()));
    assert!(tag.insert_text(ItemKey::AlbumTitle, "Album".into()));
    tag.save_to_path(&path, WriteOptions::default()).unwrap();

    let tags = read(&path).unwrap();
    assert_eq!(tags.title.as_deref(), Some("Hello"));
    assert_eq!(tags.artist.as_deref(), Some("Artist"));
    assert_eq!(tags.album.as_deref(), Some("Album"));
    assert_eq!(tags.duration, Duration::from_millis(100));
    assert!(tags.cover.is_none());
}

#[test]
fn groups_tracks_into_albums_by_title() {
    let albums = group_albums([
        (
            PathBuf::from("a/one.mp3"),
            Tags {
                title: Some("One".into()),
                album: Some("Same".into()),
                artist: Some("A".into()),
                track_number: Some(1),
                ..Tags::default()
            },
        ),
        (
            PathBuf::from("a/two.mp3"),
            Tags {
                title: Some("Two".into()),
                album: Some("Same".into()),
                artist: Some("A".into()),
                track_number: Some(2),
                ..Tags::default()
            },
        ),
    ]);
    assert_eq!(albums.len(), 1);
    assert_eq!(albums[0].title, "Same");
    assert_eq!(
        albums[0]
            .tracks
            .iter()
            .map(|track| track.title.as_str())
            .collect::<Vec<_>>(),
        ["One", "Two"]
    );
}
