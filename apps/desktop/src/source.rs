//! What the player is playing: a local file or a network stream handed to libmpv.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// A file from the library or opened from disk.
    Local(PathBuf),
    /// A network stream URL (RTSP, RTMP, FTP, and similar schemes libmpv supports).
    Stream { url: String, title: String },
}

impl Source {
    pub fn local_path(&self) -> Option<&Path> {
        match self {
            Source::Local(path) => Some(path),
            Source::Stream { .. } => None,
        }
    }

    /// The title shown in the title bar, the window title, and Now Playing.
    pub fn title(&self) -> String {
        match self {
            Source::Local(path) => crate::model::file_title(path),
            Source::Stream { title, .. } => title.clone(),
        }
    }
}
