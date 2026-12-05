//! Opening archives and capture devices.

use super::*;
use crate::i18n::{tr, trf};
use std::path::Path;

/// Archive extensions libmpv opens through libarchive.
pub const ARCHIVES: &[&str] = &["zip", "rar", "7z", "tar", "tgz", "cbz", "cbr"];

pub fn is_archive(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        ARCHIVES
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    })
}

/// The videos and songs inside an archive, in natural order, as libmpv's
/// `archive://` addresses. Listed with the system's libarchive tool
/// (`bsdtar` on macOS, `tar` elsewhere), as libmpv reads them with
/// libarchive too.
pub fn archive_entries(archive: &Path) -> anyhow::Result<Vec<String>> {
    use anyhow::Context as _;
    let tool = if cfg!(target_os = "macos") {
        "bsdtar"
    } else {
        "tar"
    };
    let output = std::process::Command::new(tool)
        .arg("-tf")
        .arg(archive)
        .output()
        .with_context(|| trf("Run {0} to list the archive", &[&tool]))?;
    anyhow::ensure!(
        output.status.success(),
        trf(
            "Could not read the archive: {0}",
            &[&(String::from_utf8_lossy(&output.stderr).trim())]
        )
    );
    let base = archive.to_string_lossy();
    let mut entries: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|entry| !entry.ends_with('/'))
        .filter(|entry| {
            let path = Path::new(entry);
            flick_core::library::is_video(path) || flick_tags::is_audio(path)
        })
        .map(str::to_owned)
        .collect();
    entries.sort_by(|a, b| crate::queue::natural_order(Path::new(a), Path::new(b)));
    Ok(entries
        .into_iter()
        .map(|entry| format!("archive://{base}|/{}", entry.trim_start_matches('/')))
        .collect())
}

/// Device discovery is cached because the command center lists these
/// devices each time it draws.
#[cfg(target_os = "macos")]
pub fn capture_devices_cached() -> Vec<crate::capture_mac::Device> {
    use std::sync::Mutex;
    static CACHE: Mutex<Option<(Instant, Vec<crate::capture_mac::Device>)>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    match &*cache {
        Some((at, devices)) if at.elapsed() < Duration::from_secs(10) => devices.clone(),
        _ => {
            let devices = crate::capture_mac::devices();
            *cache = Some((Instant::now(), devices.clone()));
            devices
        }
    }
}

impl Flick {
    /// Plays the first video or song in an archive and queues the rest, as
    /// VLC opens files inside archives.
    pub(super) fn open_archive(
        &mut self,
        archive: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let entries = cx
                .background_executor()
                .spawn(async move { archive_entries(&archive) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match entries {
                Ok(entries) if !entries.is_empty() => {
                    let first = entries[0].clone();
                    let title = crate::streams::title(&first);
                    if this.open_titled_stream(first, title, player_ui::Origin::Pointer, window, cx)
                    {
                        for entry in &entries[1..] {
                            this.queue.add(Path::new(entry));
                        }
                    }
                }
                Ok(_) => {
                    this.error = Some(tr("There are no videos or songs in this archive.").into());
                    cx.notify();
                }
                Err(error) => {
                    this.error = Some(format!("{error:#}"));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    #[cfg(target_os = "macos")]
    pub(super) fn is_capturing(&self) -> bool {
        matches!(
            self.source(),
            Some(Source::Stream { url, .. }) if crate::capture_mac::is_capture(url)
        )
    }

    #[cfg(target_os = "macos")]
    pub(super) fn stop_capture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_capturing() {
            return;
        }
        self.stop_recording();
        let Some(stopped) = self.stop_current_playback(window, cx) else {
            return;
        };
        self.last_capture = None;
        cx.spawn(async move |this, cx| {
            if let Ok(Err(error)) = stopped.await {
                let _ = this.update(cx, |this, cx| {
                    this.error = Some(error);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    #[cfg(target_os = "macos")]
    pub(super) fn open_capture(
        &mut self,
        device: crate::capture_mac::Device,
        origin: player_ui::Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_generation = self.open_generation.wrapping_add(1);
        let request = self.open_generation;
        cx.spawn_in(window, async move |this, cx| {
            let authorized = device.authorize().await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.quitting || this.open_generation != request {
                    return;
                }
                match authorized {
                    Ok(()) => {
                        let url = crate::capture_mac::session_url();
                        let title = device.label.clone();
                        this.last_capture = Some((url.clone(), device.clone()));
                        this.open_stream_with(
                            StreamInput::Capture(url, device),
                            Some(title),
                            None,
                            origin,
                            window,
                            cx,
                        );
                    }
                    Err(error) => {
                        this.error = Some(error.to_string());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::*;

    #[cfg(unix)]
    fn touch(path: &Path, bytes: usize) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, vec![0u8; bytes]).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn archives_list_their_media_in_natural_order() {
        let root = tempfile::tempdir().unwrap();
        for name in ["Episode 10.mkv", "Episode 2.mkv", "notes.txt", "Song.flac"] {
            touch(&root.path().join("in").join(name), 4);
        }
        let archive = root.path().join("clips.tar");
        let tool = if cfg!(target_os = "macos") {
            "bsdtar"
        } else {
            "tar"
        };
        let made = std::process::Command::new(tool)
            .arg("-cf")
            .arg(&archive)
            .arg("-C")
            .arg(root.path().join("in"))
            .arg(".")
            .status();
        if !made.is_ok_and(|status| status.success()) {
            return;
        }
        let entries = archive_entries(&archive).unwrap();
        let names: Vec<_> = entries
            .iter()
            .map(|url| crate::streams::title(url))
            .collect();
        assert_eq!(names, ["Episode 2.mkv", "Episode 10.mkv", "Song.flac"]);
        assert!(entries[0].starts_with("archive://"));
        assert!(is_archive(&archive) && !is_archive(Path::new("a.mkv")));
    }
}
