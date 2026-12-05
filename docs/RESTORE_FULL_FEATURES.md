# Restoring torrents, downloads, and online features

The `main` branch is a **local-only** media player (library + libmpv). The full desktop app—with BitTorrent transfers, yt-dlp/link downloads, torrent search, and OpenSubtitles online search—is preserved on the archive branch.

To restore the full app:

```sh
git switch archive/full-features
```

That branch points at commit `05c4176` and includes `flick-torrent`, `flick-fetch`, and the Downloads UI. Switch back to `main` anytime for the slim local player.

On `main`, torrent/fetch crates and download UI have been removed from the tree; only the archive branch still builds them.
