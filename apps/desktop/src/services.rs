//! Shutdown registration and torrent-protocol stubs for the local-only player.

use crate::i18n::tr;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
};
use tokio_util::sync::CancellationToken;

static SHUTDOWN_WORKERS: ShutdownWorkers = ShutdownWorkers::new();

struct ShutdownWorkers {
    workers: Mutex<Vec<thread::JoinHandle<()>>>,
    joining: Mutex<()>,
}

impl ShutdownWorkers {
    const fn new() -> Self {
        Self {
            workers: Mutex::new(Vec::new()),
            joining: Mutex::new(()),
        }
    }

    fn register(&self, worker: thread::JoinHandle<()>) {
        self.workers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(worker);
    }

    fn finish(&self) {
        let _joining = self.joining.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let workers =
                std::mem::take(&mut *self.workers.lock().unwrap_or_else(|e| e.into_inner()));
            if workers.is_empty() {
                return;
            }
            for worker in workers {
                let _ = worker.join();
            }
        }
    }
}

pub fn register_shutdown_worker(worker: thread::JoinHandle<()>) {
    SHUTDOWN_WORKERS.register(worker);
}

pub fn finish_shutdown() {
    SHUTDOWN_WORKERS.finish();
}

#[derive(Default)]
pub struct StreamSource;

impl StreamSource {
    pub fn open(&self, _uri: &str) -> anyhow::Result<()> {
        anyhow::bail!(tr("Torrent streaming was removed in the local-only player"))
    }
}

pub const STREAM_PROTOCOL: &str = "flicktorrent";

pub struct Services {
    shutdown: CancellationToken,
    pub streams: Arc<StreamSource>,
}

impl Services {
    pub fn start(_preferences: &crate::store::TransferPreferences) -> Self {
        Self {
            shutdown: CancellationToken::new(),
            streams: Arc::new(StreamSource::default()),
        }
    }

    pub fn begin_shutdown(&mut self) {
        self.shutdown.cancel();
    }
}

/// Default folder for save dialogs (playlists, exports).
pub fn default_save_dir() -> PathBuf {
    std::env::var_os("FLICK_DOWNLOAD_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                directories::UserDirs::new()
                    .and_then(|d| d.download_dir().map(PathBuf::from))
                .map(|dir| dir.join("Flick"))
        })
        .unwrap_or_else(|| {
            std::env::var_os("FLICK_DATA_DIR")
                .map(PathBuf::from)
                .or_else(|| {
                    directories::ProjectDirs::from("app", "Flick", "Flick")
                        .map(|d| d.data_local_dir().to_owned())
                })
                .unwrap_or_else(|| std::env::temp_dir().join("flick"))
        })
}