use cpui_icons::IconName;
use gpui::{AssetSource, Hsla, SharedString, Styled, Svg, px, svg};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Maps Flick's icon names to the CPUI icon set (https://cpui.io/icons/).
fn cpui_icon_name(name: &str) -> Option<IconName> {
    Some(match name {
        "arrow-left" => IconName::ArrowLeft,
        "audio-lines" => IconName::MusicNote,
        "camera" => IconName::Camera,
        "captions" => IconName::Type,
        "check" => IconName::Check,
        "chevron-down" => IconName::ChevronDown,
        "chevron-up" => IconName::ChevronUp,
        "circle-alert" => IconName::Alert,
        "copy" => IconName::Copy,
        "download" => IconName::Download,
        "eye-off" => IconName::EyeOff,
        "film" => IconName::Film,
        "folder-open" => IconName::FolderOpen,
        "folder-plus" => IconName::FolderPlus,
        "history" => IconName::History,
        "house" => IconName::Home,
        "info" => IconName::Info,
        "keyboard" => IconName::Keyboard,
        "library" => IconName::Folders,
        "list" => IconName::List,
        "loader" => IconName::Loader,
        "magnet" => IconName::Link,
        "maximize" => IconName::Expand,
        "minimize" => IconName::Shrink,
        "minus" => IconName::Minus,
        "monitor" => IconName::Monitor,
        "more-horizontal" => IconName::More,
        "palette" => IconName::Palette,
        "pause" => IconName::Pause,
        "picture-in-picture" => IconName::FloatingWindow,
        "play" => IconName::Play,
        "plus" => IconName::Plus,
        "repeat" => IconName::Repeat,
        "rotate-ccw" => IconName::RotateCcw,
        "rotate-cw" => IconName::Refresh,
        "search" => IconName::Search,
        "seek-back" => IconName::Rewind,
        "seek-forward" => IconName::FastForward,
        "share-2" => IconName::Share,
        "sliders" => IconName::Settings,
        "square" => IconName::Stop,
        "sun" => IconName::Sun,
        "upload" => IconName::Upload,
        "volume-2" => IconName::VolumeHigh,
        "volume-x" => IconName::VolumeOff,
        "x" => IconName::Close,
        _ => return None,
    })
}

const ALL_ICONS: &[&str] = &[
    "arrow-left",
    "audio-lines",
    "camera",
    "captions",
    "check",
    "chevron-down",
    "chevron-up",
    "circle-alert",
    "copy",
    "download",
    "eye-off",
    "film",
    "folder-open",
    "folder-plus",
    "history",
    "house",
    "info",
    "keyboard",
    "library",
    "list",
    "loader",
    "magnet",
    "maximize",
    "minimize",
    "minus",
    "monitor",
    "more-horizontal",
    "palette",
    "pause",
    "picture-in-picture",
    "play",
    "plus",
    "repeat",
    "rotate-ccw",
    "rotate-cw",
    "search",
    "seek-back",
    "seek-forward",
    "share-2",
    "sliders",
    "square",
    "sun",
    "upload",
    "volume-2",
    "volume-x",
    "x",
];

static ICON_CACHE: LazyLock<HashMap<&'static str, &'static [u8]>> = LazyLock::new(|| {
    ALL_ICONS
        .iter()
        .map(|&name| {
            let icon = cpui_icon_name(name)
                .unwrap_or_else(|| panic!("{name} needs a CPUI mapping (https://cpui.io/icons/)"));
            let bytes: &'static [u8] = Box::leak(icon.to_svg().into_bytes().into_boxed_slice());
            (name, bytes)
        })
        .collect()
});

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let name = path
            .rsplit('/')
            .next()
            .and_then(|file| file.strip_suffix(".svg"));
        Ok(name
            .and_then(|n| ICON_CACHE.get(n).copied())
            .map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(ALL_ICONS
            .iter()
            .map(|name| format!("icons/{name}.svg"))
            .filter(|full| full.starts_with(path))
            .map(Into::into)
            .collect())
    }
}

pub fn icon(name: &'static str, size: f32, color: impl Into<Hsla>) -> Svg {
    let icon = svg()
        .path(format!("icons/{name}.svg"))
        .size(px(size))
        .text_color(color);
    // A mirrored layout points "back" to the right, as the reading order
    // runs. Media controls keep their direction.
    if name == "arrow-left" && gpui::mirrored_layout() {
        icon.with_transformation(gpui::Transformation::scale(gpui::size(-1., 1.)))
    } else {
        icon
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_maps_to_cpui() {
        for name in ALL_ICONS {
            assert!(
                cpui_icon_name(name).is_some(),
                "{name} needs a CPUI mapping (https://cpui.io/icons/)"
            );
        }
    }

    #[test]
    fn every_icon_loads() {
        for name in ALL_ICONS {
            let path = format!("icons/{name}.svg");
            let bytes = Assets.load(&path).unwrap();
            assert!(bytes.is_some_and(|b| b.starts_with(b"<svg")), "{path}");
        }
    }
}
