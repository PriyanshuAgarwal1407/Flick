//! The Settings page: appearance, accessibility, playback, subtitles, and setup,
//! plus the Keyboard Shortcuts page.

use super::{
    chrome_ui::{group, row, section_title},
    *,
};
use crate::i18n::{tr, trf};
use crate::player_prefs::{ControlsChoice, MAX_VOLUMES, ReplayGain, SEEK_STEPS, ScreenshotFormat};
use crate::{
    shortcuts::{Preset, Shortcut, display},
    theme::{
        ContrastChoice, Fonts, MotionChoice, SUBTITLE_POSITION, SUBTITLE_SCALE, SchemeChoice,
        SubtitleBackground, TEXT_SCALE, accents, subtitle_colors, subtitle_outlines,
    },
};
use gpui::AnyElement;

impl Flick {
    pub(super) fn settings_page(&self, cx: &Context<Self>) -> Div {
        let t = cx.theme().clone();
        let appearance = self.store.data.appearance.clone();
        let scheme = self.segmented(
            "scheme",
            &[
                (SchemeChoice::System, tr("Auto")),
                (SchemeChoice::Light, tr("Light")),
                (SchemeChoice::Dark, tr("Dark")),
            ],
            appearance.scheme,
            cx,
            |this, scheme, window, cx| this.set_appearance(|a| a.scheme = scheme, window, cx),
        );
        let style_accent = crate::theme::Theme::new(
            appearance.style.resolve(),
            t.dark,
            None,
            cx.global::<Fonts>(),
        )
        .accent;
        let mut dots = h_flex().gap_1p5();
        for (index, (name, color)) in std::iter::once((tr("Default"), None))
            .chain(accents().iter().map(|(name, color)| (*name, Some(*color))))
            .enumerate()
        {
            let selected = appearance.accent == color;
            let fill = color.map_or(style_accent, rgb);
            let id = ElementId::from(("accent", index));
            let dot = div()
                .id(id.clone())
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .size(px(26.))
                .rounded_full()
                .border_2()
                .border_color(if selected { fill } else { rgba(0x00000000) })
                .cursor_pointer()
                .tooltip(move |_, cx| cx.new(|_| Hint(name.into())).into())
                .a11y_click(
                    A11y::new(id.clone(), A11yRole::Tab, name)
                        .selected(selected)
                        .focus(self.control_handle(&id, cx)),
                    cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.set_appearance(|a| a.accent = color, window, cx)
                    }),
                )
                .child(
                    div()
                        .size(px(18.))
                        .rounded_full()
                        .bg(fill)
                        .border_1()
                        .border_color(rgba(0x00000026))
                        .when(color.is_none(), |d| {
                            d.flex()
                                .items_center()
                                .justify_center()
                                .child(div().size(px(6.)).rounded_full().bg(rgb(0xffffff)))
                        }),
                );
            dots = dots.child(self.focusable(dot, &id, Some(name.into()), 13., (0., 0.), cx));
        }
        let autohide = self.switch(
            "autohide",
            tr("Hide controls while playing"),
            appearance.autohide_controls,
            cx,
            |this, window, cx| {
                this.set_appearance(|a| a.autohide_controls = !a.autohide_controls, window, cx)
            },
        );
        let autoplay = self.switch(
            "autoplay-next",
            tr("Play the next video automatically"),
            appearance.autoplay_next,
            cx,
            |this, window, cx| {
                this.set_appearance(|a| a.autoplay_next = !a.autoplay_next, window, cx)
            },
        );
        let percent = |value: f32| format!("{}%", (value * 100.).round());
        let text_size = h_flex()
            .gap_3()
            .child(
                div()
                    .min_w(t.font(44.))
                    .whitespace_nowrap()
                    .text_right()
                    .text_color(t.muted)
                    .child(percent(appearance.text_scale)),
            )
            .child(self.slider(
                "text-scale",
                tr("Text size"),
                appearance.text_scale,
                TEXT_SCALE,
                0.05,
                160.,
                cx,
                |this, value, window, cx| this.set_appearance(|a| a.text_scale = value, window, cx),
            ));
        let contrast = self.segmented(
            "contrast",
            &[
                (ContrastChoice::System, tr("Auto")),
                (ContrastChoice::Standard, tr("Standard")),
                (ContrastChoice::High, tr("High")),
            ],
            appearance.contrast,
            cx,
            |this, contrast, window, cx| this.set_appearance(|a| a.contrast = contrast, window, cx),
        );
        let motion = self.segmented(
            "motion",
            &[
                (MotionChoice::System, tr("Auto")),
                (MotionChoice::Reduced, tr("On")),
                (MotionChoice::Full, tr("Off")),
            ],
            appearance.motion,
            cx,
            |this, motion, window, cx| this.set_appearance(|a| a.motion = motion, window, cx),
        );
        let labels = self.switch(
            "show-labels",
            tr("Show button labels"),
            appearance.show_labels,
            cx,
            |this, window, cx| this.set_appearance(|a| a.show_labels = !a.show_labels, window, cx),
        );
        let subtitles = appearance.subtitles.clone();
        let subtitle_size = h_flex()
            .gap_3()
            .child(
                div()
                    .min_w(t.font(44.))
                    .whitespace_nowrap()
                    .text_right()
                    .text_color(t.muted)
                    .child(percent(subtitles.scale)),
            )
            .child(self.slider(
                "subtitle-scale",
                tr("Subtitle size"),
                subtitles.scale,
                SUBTITLE_SCALE,
                0.05,
                160.,
                cx,
                |this, value, window, cx| {
                    this.set_appearance(|a| a.subtitles.scale = value, window, cx)
                },
            ));
        let mut subtitle_color_dots = h_flex().gap_1p5();
        for (index, (name, color)) in subtitle_colors().into_iter().enumerate() {
            let id = ElementId::from(("subtitle-color", index));
            let dot = div()
                .id(id.clone())
                .relative()
                .flex()
                .items_center()
                .justify_center()
                .size(px(26.))
                .rounded_full()
                .border_2()
                .border_color(if subtitles.color == color {
                    t.accent
                } else {
                    rgba(0x00000000)
                })
                .cursor_pointer()
                .tooltip(move |_, cx| cx.new(|_| Hint(name.into())).into())
                .a11y_click(
                    A11y::new(id.clone(), A11yRole::Tab, name)
                        .selected(subtitles.color == color)
                        .focus(self.control_handle(&id, cx)),
                    cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.set_appearance(|a| a.subtitles.color = color, window, cx)
                    }),
                )
                .child(
                    div()
                        .size(px(18.))
                        .rounded_full()
                        .bg(rgb(color))
                        .border_1()
                        .border_color(rgba(0x00000040)),
                );
            subtitle_color_dots = subtitle_color_dots.child(self.focusable(
                dot,
                &id,
                Some(name.into()),
                13.,
                (0., 0.),
                cx,
            ));
        }
        let subtitle_background = self.segmented(
            "subtitle-background",
            &[
                (SubtitleBackground::Outline, tr("Outline")),
                (SubtitleBackground::Box, tr("Box")),
            ],
            subtitles.background,
            cx,
            |this, background, window, cx| {
                this.set_appearance(|a| a.subtitles.background = background, window, cx)
            },
        );
        let subtitle_outline = self.segmented(
            "subtitle-outline",
            &subtitle_outlines(),
            subtitles.outline,
            cx,
            |this, outline, window, cx| {
                this.set_appearance(|a| a.subtitles.outline = outline, window, cx)
            },
        );
        let subtitle_shadow = self.switch(
            "subtitle-shadow",
            tr("Shadow"),
            subtitles.shadow,
            cx,
            |this, window, cx| {
                this.set_appearance(|a| a.subtitles.shadow = !a.subtitles.shadow, window, cx)
            },
        );
        let subtitle_override = self.switch(
            "subtitle-override",
            tr("Restyle styled subtitles"),
            subtitles.override_styled,
            cx,
            |this, window, cx| {
                this.set_appearance(
                    |a| a.subtitles.override_styled = !a.subtitles.override_styled,
                    window,
                    cx,
                )
            },
        );
        let raised = SUBTITLE_POSITION.1 - subtitles.position;
        let subtitle_position = h_flex()
            .gap_3()
            .child(
                div()
                    .min_w(t.font(64.))
                    .whitespace_nowrap()
                    .text_right()
                    .text_color(t.muted)
                    .child(if raised == 0 {
                        tr("Bottom").to_owned()
                    } else {
                        format!("{raised}% up")
                    }),
            )
            .child(self.slider(
                "subtitle-position",
                tr("Subtitle position"),
                raised as f32,
                (0., (SUBTITLE_POSITION.1 - SUBTITLE_POSITION.0) as f32),
                5.,
                160.,
                cx,
                |this, value, window, cx| {
                    let position = SUBTITLE_POSITION.1 - value.round() as u32;
                    this.set_appearance(|a| a.subtitles.position = position, window, cx)
                },
            ));
        v_flex()
            .w_full()
            .max_w(px(760.))
            .child(section_title(&t, tr("Appearance")))
            .child(group(
                &t,
                vec![
                    row(
                        &t,
                        Some("sun"),
                        tr("Color scheme"),
                        Some(tr("Auto follows your system setting").into()),
                        scheme,
                    )
                    .into_any_element(),
                    row(&t, Some("palette"), tr("Accent color"), None, dots).into_any_element(),
                ],
            ))
            .child(div().h(px(24.)))
            .child(section_title(&t, tr("Accessibility")))
            .child(group(
                &t,
                vec![
                    row(&t, Some("sun"), tr("Text size"), None, text_size).into_any_element(),
                    row(
                        &t,
                        Some("eye-off"),
                        tr("Contrast"),
                        Some(tr("Auto follows your system's increased-contrast setting").into()),
                        contrast,
                    )
                    .into_any_element(),
                    row(
                        &t,
                        Some("monitor"),
                        tr("Reduce motion"),
                        Some(tr("Shows player controls without fades. Auto follows your system").into()),
                        motion,
                    )
                    .into_any_element(),
                    row(
                        &t,
                        Some("info"),
                        tr("Show button labels"),
                        Some(tr("Toolbar buttons show text as well as icons").into()),
                        labels,
                    )
                    .into_any_element(),
                ],
            ))
            .child(div().h(px(24.)))
            .child(section_title(&t, tr("Playback")))
            .child(group(
                &t,
                [
                    row(
                        &t,
                        Some("eye-off"),
                        tr("Hide controls while playing"),
                        Some(tr("After 2.5 seconds without pointer movement").into()),
                        autohide,
                    )
                    .into_any_element(),
                    row(
                        &t,
                        Some("play"),
                        tr("Play the next video automatically"),
                        Some(tr("The next episode or queued video starts after an 8-second countdown").into()),
                        autoplay,
                    )
                    .into_any_element(),
                ]
                .into_iter()
                .chain(self.playback_rows(cx))
                .collect(),
            ))
            .child(div().h(px(24.)))
            .child(self.audio_settings(cx))
            .child(div().h(px(24.)))
            .child(self.screenshot_settings(cx))
            .child(div().h(px(24.)))
            .child(self.overlay_settings(cx))
            .child(div().h(px(24.)))
            .child(section_title(&t, tr("Subtitles")))
            .child(group(
                &t,
                vec![
                    row(&t, Some("captions"), tr("Size"), None, subtitle_size).into_any_element(),
                    row(&t, Some("palette"), tr("Color"), None, subtitle_color_dots).into_any_element(),
                    row(
                        &t,
                        Some("captions"),
                        tr("Background"),
                        Some(tr("Box draws a dark background behind each line").into()),
                        subtitle_background,
                    )
                    .into_any_element(),
                    row(
                        &t,
                        Some("captions"),
                        tr("Position"),
                        Some(tr("Subtitles still move above visible controls").into()),
                        subtitle_position,
                    )
                    .into_any_element(),
                    row(
                        &t,
                        Some("captions"),
                        tr("Font"),
                        Some(tr("A font family for plain subtitles; press Return to apply").into()),
                        div()
                            .w(px(240.))
                            .child(self.text_field(&self.preference_fields.subtitle_font, cx)),
                    )
                    .into_any_element(),
                    row(&t, Some("captions"), tr("Outline"), None, subtitle_outline).into_any_element(),
                    row(&t, Some("captions"), tr("Shadow"), None, subtitle_shadow).into_any_element(),
                    row(
                        &t,
                        Some("captions"),
                        tr("Restyle styled subtitles"),
                        Some(tr("Use these settings for ASS subtitles with their own fonts and colors").into()),
                        subtitle_override,
                    )
                    .into_any_element(),
                    row(
                        &t,
                        Some("captions"),
                        tr("Text encoding"),
                        Some(tr("For older subtitle files, such as cp1256 or big5; empty detects it").into()),
                        div()
                            .w(px(240.))
                            .child(self.text_field(&self.preference_fields.subtitle_encoding, cx)),
                    )
                    .into_any_element(),
                ],
            ))
    }

    /// Playback rows from the player preferences: seeking, the queue, and
    /// the controls' layout.
    fn playback_rows(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let t = cx.theme().clone();
        let player = self.store.data.player.clone();
        let queue = self.switch(
            "queue-folder",
            tr("Queue the rest of the folder"),
            player.queue_folder,
            cx,
            |this, _, cx| this.set_player(|p| p.queue_folder = !p.queue_folder, cx),
        );
        let steps: Vec<(u32, &'static str)> = SEEK_STEPS
            .into_iter()
            .zip(["5 s", "10 s", "15 s", "30 s"])
            .collect();
        let step = self.segmented(
            "seek-step",
            &steps,
            player.seek_step,
            cx,
            |this, step, _, cx| this.set_player(|p| p.seek_step = step, cx),
        );
        let exact = self.switch(
            "exact-seek",
            tr("Exact seeking"),
            player.exact_seek,
            cx,
            |this, _, cx| this.set_player(|p| p.exact_seek = !p.exact_seek, cx),
        );
        let float = self.switch(
            "float-while-playing",
            tr("Float on top while playing"),
            player.float_while_playing,
            cx,
            |this, _, cx| this.set_player(|p| p.float_while_playing = !p.float_while_playing, cx),
        );
        let quality = self.switch(
            "high-quality-video",
            tr("High-quality scaling"),
            player.high_quality_video,
            cx,
            |this, _, cx| this.set_player(|p| p.high_quality_video = !p.high_quality_video, cx),
        );
        let controls = self.segmented(
            "controls-layout",
            &[
                (ControlsChoice::Style, tr("Match Style")),
                (ControlsChoice::Floating, tr("Floating")),
                (ControlsChoice::Bar, tr("Bar")),
                (ControlsChoice::Compact, tr("Compact")),
            ],
            player.controls,
            cx,
            |this, controls, _, cx| this.set_player(|p| p.controls = controls, cx),
        );
        let mut rows = vec![
            row(
                &t,
                Some("film"),
                tr("Queue the rest of the folder"),
                Some(tr("A video outside a show plays on into the next one in its folder").into()),
                queue,
            )
            .into_any_element(),
            row(&t, Some("rotate-cw"), tr("Arrow keys seek"), None, step).into_any_element(),
            row(
                &t,
                Some("rotate-cw"),
                tr("Exact seeking"),
                Some(
                    tr("Off jumps to the nearest keyframe, which is faster on large files").into(),
                ),
                exact,
            )
            .into_any_element(),
        ];
        // Linux window managers offer no portable way to float.
        if !cfg!(target_os = "linux") {
            rows.push(
                row(
                    &t,
                    Some("picture-in-picture"),
                    tr("Float on top while playing"),
                    Some(tr("The window stays above others until the video pauses or ends").into()),
                    float,
                )
                .into_any_element(),
            );
        }
        if cfg!(target_os = "macos") {
            rows.push(
                row(
                    &t,
                    Some("monitor"),
                    tr("Play with macOS's video engine when possible"),
                    Some(
                        tr("H.264, HEVC, and ProRes videos without subtitles use a third of the power. Effects, subtitles, and audio effects switch to Flick's own engine in place")
                            .into(),
                    ),
                    self.switch("system-player", tr("Play with macOS's video engine when possible"), player.system_player, cx, |this, _, cx| {
                        this.set_player(|p| p.system_player = !p.system_player, cx)
                    }),
                )
                .into_any_element(),
            );
            rows.push(
                row(
                    &t,
                    Some("keyboard"),
                    tr("Control playback from any app"),
                    Some(crate::global_keys::description().into()),
                    self.switch(
                        "global-keys",
                        tr("Control playback from any app"),
                        player.global_keys,
                        cx,
                        |this, _, cx| this.set_player(|p| p.global_keys = !p.global_keys, cx),
                    ),
                )
                .into_any_element(),
            );
        }
        // Only the GPU renderer, on macOS, scales with libmpv's shaders.
        if cfg!(target_os = "macos") {
            rows.push(
                row(
                    &t,
                    Some("monitor"),
                    tr("High-quality scaling"),
                    Some(
                        tr("Sharper resizing with more GPU work. Off uses about half the power, as other players do")
                            .into(),
                    ),
                    quality,
                )
                .into_any_element(),
            );
        }
        rows.push(
            row(
                &t,
                Some("sliders"),
                tr("Player controls"),
                Some(tr("Match Style uses the controls of the interface style").into()),
                controls,
            )
            .into_any_element(),
        );
        rows
    }

    fn audio_settings(&self, cx: &Context<Self>) -> Div {
        let t = cx.theme().clone();
        let player = self.store.data.player.clone();
        let volumes: Vec<(u32, &'static str)> = MAX_VOLUMES
            .into_iter()
            .zip(["100%", "150%", "200%"])
            .collect();
        let max_volume = self.segmented(
            "max-volume",
            &volumes,
            player.max_volume,
            cx,
            |this, max, _, cx| this.set_player(|p| p.max_volume = max, cx),
        );
        let replaygain = self.segmented(
            "replaygain",
            &[
                (ReplayGain::Off, tr("Off")),
                (ReplayGain::Track, tr("Track")),
                (ReplayGain::Album, tr("Album")),
            ],
            player.replaygain,
            cx,
            |this, gain, _, cx| this.set_player(|p| p.replaygain = gain, cx),
        );
        let mut rows = vec![
            row(
                &t,
                Some("volume-2"),
                tr("Maximum volume"),
                Some(tr("Above 100% amplifies quiet videos and can distort loud ones").into()),
                max_volume,
            )
            .into_any_element(),
            row(
                &t,
                Some("audio-lines"),
                "ReplayGain",
                Some(tr("Evens out loudness using the file's ReplayGain tags").into()),
                replaygain,
            )
            .into_any_element(),
            row(
                &t,
                Some("audio-lines"),
                tr("Equalizer"),
                Some(
                    trf(
                        "{0} · Change it in the player's audio menu",
                        &[&(player
                            .equalizer_preset()
                            .map(crate::player_prefs::eq_preset_label)
                            .unwrap_or(tr("Custom")))],
                    )
                    .into(),
                ),
                div(),
            )
            .into_any_element(),
        ];
        let channels: Vec<(crate::player_prefs::Channels, &'static str)> =
            crate::player_prefs::Channels::ALL
                .into_iter()
                .map(|choice| (choice, choice.label()))
                .collect();
        let channels = self.segmented(
            "audio-channels",
            &channels,
            player.channels,
            cx,
            |this, channels, _, cx| this.set_player(|p| p.channels = channels, cx),
        );
        let passthrough = self.switch(
            "passthrough",
            tr("Pass surround sound through"),
            player.passthrough,
            cx,
            |this, _, cx| this.set_player(|p| p.passthrough = !p.passthrough, cx),
        );
        rows.push(
            row(
                &t,
                Some("volume-2"),
                tr("Output channels"),
                Some(
                    tr("Stereo or Mono mixes surround sound down; Auto follows the device").into(),
                ),
                channels,
            )
            .into_any_element(),
        );
        rows.push(
            row(
                &t,
                Some("audio-lines"),
                tr("Pass surround sound through"),
                Some(
                    tr("Sends Dolby and DTS untouched to a receiver over HDMI or optical, which decodes them")
                        .into(),
                ),
                passthrough,
            )
            .into_any_element(),
        );
        if cfg!(target_os = "macos") {
            let spatial = self.switch(
                "spatial-audio",
                tr("Spatial Audio"),
                player.spatial_audio,
                cx,
                |this, _, cx| this.set_player(|p| p.spatial_audio = !p.spatial_audio, cx),
            );
            rows.push(
                row(
                    &t,
                    Some("audio-lines"),
                    tr("Spatial Audio"),
                    Some(tr("Plays through AVFoundation, for Spatial Audio with AirPods").into()),
                    spatial,
                )
                .into_any_element(),
            );
        }
        v_flex()
            .child(section_title(&t, tr("Audio")))
            .child(group(&t, rows))
    }

    fn screenshot_settings(&self, cx: &Context<Self>) -> Div {
        let t = cx.theme().clone();
        let player = self.store.data.player.clone();
        let format = self.segmented(
            "screenshot-format",
            &[
                (ScreenshotFormat::Png, "PNG"),
                (ScreenshotFormat::Jpeg, "JPEG"),
            ],
            player.screenshot_format,
            cx,
            |this, format, _, cx| this.set_player(|p| p.screenshot_format = format, cx),
        );
        let subtitles = self.switch(
            "screenshot-subtitles",
            tr("Include subtitles"),
            player.screenshot_subtitles,
            cx,
            |this, _, cx| this.set_player(|p| p.screenshot_subtitles = !p.screenshot_subtitles, cx),
        );
        let button = self.switch(
            "screenshot-button",
            tr("Show screenshot button"),
            player.screenshot_button,
            cx,
            |this, _, cx| this.set_player(|p| p.screenshot_button = !p.screenshot_button, cx),
        );
        let folder = player
            .screenshot_folder
            .clone()
            .or_else(crate::screenshot::folder)
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        let custom = player.screenshot_folder.is_some();
        let chooser = h_flex()
            .gap_2()
            .child(self.button(
                "screenshot-folder",
                Some("folder-open"),
                tr("Choose…"),
                false,
                cx,
                |this, window, cx| this.choose_screenshot_folder(window, cx),
            ))
            .when(custom, |d| {
                d.child(self.button(
                    "screenshot-folder-default",
                    None,
                    tr("Use Default"),
                    false,
                    cx,
                    |this, _, cx| this.set_player(|p| p.screenshot_folder = None, cx),
                ))
            });
        v_flex()
            .child(section_title(&t, tr("Screenshots")))
            .child(group(
                &t,
                vec![
                    row(
                        &t,
                        Some("camera"),
                        tr("Show screenshot button"),
                        Some(tr("A camera button in the player controls saves the frame").into()),
                        button,
                    )
                    .into_any_element(),
                    row(&t, Some("camera"), tr("Format"), None, format).into_any_element(),
                    row(
                        &t,
                        Some("captions"),
                        tr("Include subtitles"),
                        None,
                        subtitles,
                    )
                    .into_any_element(),
                    row(
                        &t,
                        Some("folder-open"),
                        tr("Folder"),
                        Some(folder.into()),
                        chooser,
                    )
                    .into_any_element(),
                ],
            ))
    }

    fn choose_screenshot_folder(&mut self, window: &Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr("Save screenshots here").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, _, cx| {
                    this.set_player(|p| p.screenshot_folder = Some(path), cx)
                });
            }
        })
        .detach();
    }

    /// Player shortcuts with rebinding, plus the fixed keys.
    pub(super) fn shortcuts_page(&self, cx: &Context<Self>) -> Div {
        let t = cx.theme().clone();
        let bindings = &self.store.data.shortcuts;
        let key_pill = |text: String, active: bool| {
            div()
                .flex_none()
                .min_w(px(44.))
                .px_2()
                .py_0p5()
                .rounded(px(t.radius))
                .border_1()
                .border_color(if active { t.accent } else { t.border })
                .bg(t.control)
                .text_center()
                .text_size(t.font(12.))
                .text_color(if active { t.accent } else { t.text })
                .child(text)
        };
        let mut rows = Vec::new();
        for (index, shortcut) in Shortcut::ALL.into_iter().enumerate() {
            let capturing = self.capturing == Some(shortcut);
            let binding = bindings.binding(shortcut);
            let changed = binding != shortcut.default_binding();
            let mut trailing = h_flex()
                .gap_2()
                .child(key_pill(
                    if capturing {
                        tr("Press a key…").into()
                    } else {
                        display(binding)
                    },
                    capturing,
                ))
                .child(self.button(
                    ("change-shortcut", index),
                    None,
                    if capturing {
                        tr("Cancel")
                    } else {
                        tr("Change")
                    },
                    false,
                    cx,
                    move |this, _, cx| {
                        this.capturing = if this.capturing == Some(shortcut) {
                            None
                        } else {
                            Some(shortcut)
                        };
                        cx.notify();
                    },
                ));
            trailing = trailing.child(if changed {
                self.icon_button(
                    ("reset-shortcut", index),
                    "rotate-ccw",
                    trf("Restore {0}", &[&display(shortcut.default_binding())]),
                    cx,
                    move |this, _, cx| {
                        this.store.data.shortcuts.reset(shortcut);
                        this.persist();
                        cx.notify();
                    },
                )
                .into_any_element()
            } else {
                div().w(px(28.)).into_any_element()
            });
            rows.push(row(&t, None, shortcut.label(), None, trailing).into_any_element());
        }
        let command = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl+"
        };
        let fixed = [
            ("0 – 9".to_owned(), tr("Jump to 0–90% of the video")),
            (
                format!("{command}O"),
                tr("Add videos, or open a video in the player"),
            ),
            (format!("{command}L"), tr("Load subtitles")),
            (format!("{command}K"), tr("Search")),
            (format!("{command},"), tr("Settings")),
            ("Tab / Shift+Tab".to_owned(), tr("Move between controls")),
            (tr("Arrow keys").to_owned(), tr("Move between video cards")),
            (
                "Enter / Space".to_owned(),
                tr("Activate the focused control"),
            ),
            ("Escape".to_owned(), tr("Exit fullscreen or close a menu")),
        ]
        .into_iter()
        .map(|(key, action)| row(&t, None, action, None, key_pill(key, false)).into_any_element())
        .collect();
        v_flex()
            .w_full()
            .max_w(px(760.))
            .child(
                h_flex()
                    .mb_2()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .text_size(t.font(t.text_size - 1.))
                            .text_color(t.muted)
                            .child(tr("Choose Change, then press the new key. Escape cancels.")),
                    )
                    .when(!bindings.is_default(), |d| {
                        d.child(self.button(
                            "reset-shortcuts",
                            Some("rotate-ccw"),
                            tr("Restore Defaults"),
                            false,
                            cx,
                            |this, _, cx| {
                                this.store.data.shortcuts.reset_all();
                                this.capturing = None;
                                this.persist();
                                cx.notify();
                            },
                        ))
                    }),
            )
            .child(group(
                &t,
                vec![
                    row(
                        &t,
                        Some("keyboard"),
                        tr("Keys like"),
                        Some(
                            tr("Replaces every player key with that player's; change any afterwards")
                                .into(),
                        ),
                        self.segmented(
                            "key-preset",
                            &[
                                (Preset::Flick, "Flick"),
                                (Preset::Mpv, tr("mpv and IINA")),
                                (Preset::Vlc, "VLC"),
                            ],
                            Preset::of(bindings),
                            cx,
                            |this, preset, _, cx| {
                                this.store.data.shortcuts = preset.bindings();
                                this.capturing = None;
                                this.persist();
                                cx.notify();
                            },
                        ),
                    )
                    .into_any_element(),
                ],
            ))
            .child(div().h(px(16.)))
            .child(section_title(&t, tr("Player")))
            .child(group(&t, rows))
            .child(div().h(px(24.)))
            .child(section_title(&t, tr("Always Available")))
            .child(group(&t, fixed))
    }
}
