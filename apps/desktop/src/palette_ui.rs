//! The command center. ⌘K or Ctrl+K opens one large search field over any
//! view. It finds library videos and runs commands. Arrow keys choose,
//! Enter runs the choice, and Escape or a click outside closes it.

use super::*;
use crate::i18n::{tr, trf};
use gpui::{AnyElement, FontWeight, ScrollHandle, deferred};

/// Library videos listed for typed text, before the command rows.
const LIBRARY_MATCHES: usize = 6;
/// Videos listed under Continue Watching before anything is typed.
const RECENT_VIDEOS: usize = 4;

pub(super) struct Palette {
    selected: usize,
    scroll: ScrollHandle,
    /// Bring the selection into view on the next render, after arrow keys.
    reveal: Cell<bool>,
}

#[derive(Clone)]
enum Action {
    Play(PathBuf),
    /// Play the typed web link without downloading it.
    Stream,
    Player,
    Page(Page),
    Control(Control),
    /// Play what this AVFoundation device captures.
    #[cfg(target_os = "macos")]
    Capture(crate::capture_mac::Device),
    #[cfg(target_os = "macos")]
    StopCapture,
    Quit,
}

struct Item {
    section: &'static str,
    icon: &'static str,
    title: SharedString,
    detail: Option<SharedString>,
    /// A keyboard shortcut for the same thing, shown on the right.
    keys: Option<SharedString>,
    /// What Enter does, shown in the footer.
    verb: &'static str,
    action: Action,
}

#[cfg(target_os = "macos")]
fn capture_items() -> impl Iterator<Item = Item> {
    super::media_open::capture_devices_cached()
        .into_iter()
        .map(|device| Item {
            section: tr("Commands"),
            icon: "camera",
            title: trf("Capture from {0}", &[&device.label]).into(),
            detail: device.detail.clone().map(Into::into),
            keys: None,
            verb: tr("Play"),
            action: Action::Capture(device),
        })
}

impl Flick {
    /// Opens the command center, or closes it if it is open.
    pub(super) fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
            return;
        }
        self.menu = None;
        self.close_menus();
        self.search_menu = false;
        self.palette = Some(Palette {
            selected: 0,
            scroll: ScrollHandle::new(),
            reveal: Cell::new(false),
        });
        self.palette_input
            .update(cx, |input, cx| input.set_value("", cx));
        self.palette_input.focus_handle(cx).focus(window);
        cx.notify();
    }

    pub(super) fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.take().is_some() {
            self.focus.focus(window);
            cx.notify();
        }
    }

    /// The field changed: start again at the first row.
    pub(super) fn palette_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(palette) = &mut self.palette {
            palette.selected = 0;
            palette.reveal.set(true);
        }
        cx.notify();
    }

    /// Runs the selected row, as Enter does: whatever it opens, it opens
    /// from the keyboard.
    pub(super) fn palette_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.palette.as_ref().map(|palette| palette.selected) {
            self.run_palette(index, palette_choice(None), window, cx);
        }
    }

    fn palette_query(&self, cx: &App) -> String {
        self.palette_input.read(cx).value().trim().to_owned()
    }

    fn palette_items(&self, cx: &App) -> Vec<Item> {
        let query = self.palette_query(cx);
        #[cfg(target_os = "macos")]
        if query == tr("Capture from") {
            return capture_items().collect();
        }
        let mut items = Vec::new();
        if let Some(url) = crate::streams::network_stream(&query) {
            items.push(Item {
                section: tr("Play"),
                icon: "play",
                title: tr("Play network stream").into(),
                detail: Some(crate::streams::title(url).into()),
                keys: None,
                verb: tr("Play"),
                action: Action::Stream,
            });
            return items;
        }
        // A time such as 12:34 goes there in the playing video.
        if self.view == View::Player
            && self.file_loaded
            && let Some(seconds) = crate::model::parse_time(&query)
        {
            items.push(Item {
                section: tr("Player"),
                icon: "history",
                title: trf("Go to {0}", &[&format_time(seconds)]).into(),
                detail: (self.snapshot.duration > 0.)
                    .then(|| format!("of {}", format_time(self.snapshot.duration)).into()),
                keys: None,
                verb: tr("Go"),
                action: Action::Control(Control::SeekTo(seconds)),
            });
        }
        let words = query
            .to_lowercase()
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let matches = |text: &str| {
            let text = text.to_lowercase();
            words.iter().all(|word| text.contains(word))
        };
        let (section, videos) = if query.is_empty() {
            (
                tr("Continue Watching"),
                self.store
                    .data
                    .continue_watching()
                    .take(RECENT_VIDEOS)
                    .map(|file| (file.path.clone(), file.title.clone()))
                    .collect::<Vec<_>>(),
            )
        } else {
            (
                tr("Library"),
                self.store
                    .data
                    .library
                    .iter()
                    .rev()
                    .filter(|video| {
                        let title = self.store.data.normalized_title(&video.path).unwrap_or("");
                        words.iter().all(|word| title.contains(word))
                    })
                    .take(LIBRARY_MATCHES)
                    .map(|video| (video.path.clone(), video.title.clone()))
                    .collect(),
            )
        };
        for (path, title) in videos {
            let (_, detail) = self.video_detail(&path);
            items.push(Item {
                section,
                icon: "play",
                title: title.into(),
                detail: Some(detail.into()),
                keys: None,
                verb: tr("Play"),
                action: Action::Play(path),
            });
        }
        #[cfg(target_os = "macos")]
        items.extend(capture_items().filter(|item| {
            matches(&item.title) || item.detail.as_ref().is_some_and(|detail| matches(detail))
        }));
        #[cfg(target_os = "macos")]
        if self.is_capturing() && matches(tr("Stop Capture")) {
            items.push(Item {
                section: tr("Commands"),
                icon: "x",
                title: tr("Stop Capture").into(),
                detail: None,
                keys: None,
                verb: tr("Stop"),
                action: Action::StopCapture,
            });
        }
        items.extend(
            self.palette_commands()
                .into_iter()
                .filter(|item| matches(&item.title)),
        );
        items
    }

    fn palette_commands(&self) -> Vec<Item> {
        let command = |icon, title: &'static str, keys: Option<String>, action| Item {
            section: tr("Commands"),
            icon,
            title: title.into(),
            detail: None,
            keys: keys.map(Into::into),
            verb: tr("Run"),
            action,
        };
        let key = |key: &str| Some(crate::shortcuts::command(key));
        let shortcut = |shortcut: Shortcut| {
            let binding = self.store.data.shortcuts.binding(shortcut);
            (!binding.is_empty()).then(|| crate::shortcuts::display(binding))
        };
        let mut items = Vec::new();
        if self.view == View::Library && self.source().is_some() {
            items.push(command(
                "play",
                tr("Return to Player"),
                None,
                Action::Player,
            ));
        }
        if self.view == View::Player && self.file_loaded {
            items.extend([
                command(
                    "maximize",
                    tr("Toggle Fullscreen"),
                    shortcut(Shortcut::Fullscreen),
                    Action::Control(Control::Fullscreen),
                ),
                command(
                    "picture-in-picture",
                    tr("Picture in Picture"),
                    shortcut(Shortcut::PictureInPicture),
                    Action::Control(Control::Pip),
                ),
                command(
                    "captions",
                    tr("Load Subtitle File…"),
                    key("l"),
                    Action::Control(Control::Subtitle),
                ),
                command(
                    "audio-lines",
                    tr("Load Audio File…"),
                    None,
                    Action::Control(Control::AudioFile),
                ),
                command(
                    "sliders",
                    tr("Video Adjustments"),
                    None,
                    Action::Control(Control::Video),
                ),
                command(
                    "list",
                    tr("Queue and Chapters"),
                    None,
                    Action::Control(Control::Queue),
                ),
                command(
                    "camera",
                    if self.recording.is_some() {
                        tr("Stop Recording")
                    } else {
                        tr("Record the Stream")
                    },
                    shortcut(Shortcut::Record),
                    Action::Control(Control::Record),
                ),
                command(
                    "plus",
                    tr("Add Bookmark"),
                    shortcut(Shortcut::AddBookmark),
                    Action::Control(Control::AddBookmark),
                ),
                command(
                    "list",
                    tr("Next Bookmark"),
                    shortcut(Shortcut::NextBookmark),
                    Action::Control(Control::Shortcut(Shortcut::NextBookmark)),
                ),
                command(
                    "list",
                    tr("Bookmarks"),
                    None,
                    Action::Control(Control::Bookmarks),
                ),
                command(
                    "history",
                    tr("Sleep Timer"),
                    None,
                    Action::Control(Control::SleepTimer),
                ),
                command(
                    "info",
                    tr("Media Information"),
                    shortcut(Shortcut::MediaInfo),
                    Action::Control(Control::Info),
                ),
                command(
                    "audio-lines",
                    tr("Audio Equalizer"),
                    None,
                    Action::Control(Control::Equalizer),
                ),
                command(
                    "play",
                    tr("Playback Speed"),
                    None,
                    Action::Control(Control::Speed),
                ),
                command(
                    "seek-forward",
                    tr("Preferred Speed (2×)"),
                    shortcut(Shortcut::SpeedBoost),
                    Action::Control(Control::Shortcut(Shortcut::SpeedBoost)),
                ),
                command(
                    "camera",
                    tr("Save a Screenshot"),
                    shortcut(Shortcut::Screenshot),
                    Action::Control(Control::Shortcut(Shortcut::Screenshot)),
                ),
                command(
                    "copy",
                    tr("Copy the Frame"),
                    shortcut(Shortcut::CopyScreenshot),
                    Action::Control(Control::Shortcut(Shortcut::CopyScreenshot)),
                ),
                command(
                    "repeat",
                    if self.snapshot.loop_file {
                        tr("Stop Repeating")
                    } else {
                        tr("Repeat This Video")
                    },
                    shortcut(Shortcut::LoopFile),
                    Action::Control(Control::Shortcut(Shortcut::LoopFile)),
                ),
            ]);
        }
        items.extend([
            command(
                "folder-open",
                tr("Open File…"),
                None,
                Action::Control(Control::Open),
            ),
            command(
                "plus",
                tr("Add Videos to Library…"),
                (self.view == View::Library).then(|| crate::shortcuts::command("o")),
                Action::Control(Control::AddVideos),
            ),
            command(
                "folder-plus",
                tr("Add Folder to Library…"),
                None,
                Action::Control(Control::AddFolder),
            ),
        ]);
        items.extend([
            command("house", tr("Go to Home"), None, Action::Page(Page::Home)),
            command(
                "film",
                tr("Go to All Videos"),
                None,
                Action::Page(Page::Videos),
            ),
            command(
                "library",
                tr("Go to Shows"),
                None,
                Action::Page(Page::Shows),
            ),
            command(
                "audio-lines",
                tr("Go to Music"),
                None,
                Action::Page(Page::Music),
            ),
            command(
                "history",
                tr("Go to History"),
                None,
                Action::Page(Page::History),
            ),
            command(
                "palette",
                tr("Open Settings"),
                key(","),
                Action::Page(Page::Settings),
            ),
            command(
                "keyboard",
                tr("Keyboard Shortcuts"),
                shortcut(Shortcut::ShowShortcuts),
                Action::Page(Page::Shortcuts),
            ),
            command("x", tr("Quit Flick"), key("q"), Action::Quit),
        ]);
        items
    }

    /// Runs row `index`, chosen as `origin` says.
    fn run_palette(
        &mut self,
        index: usize,
        origin: player_ui::Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.palette_items(cx).into_iter().nth(index) else {
            return;
        };
        let query = self.palette_query(cx);
        // Any other choice acts now.
        self.search_menu = false;
        self.close_palette(window, cx);
        match item.action {
            Action::Play(path) => self.open(path, origin, window, cx),
            Action::Stream => self.open_stream(query.clone(), origin, window, cx),
            Action::Player => {
                if self.source().is_some() {
                    self.entered_player = Instant::now();
                    self.view = View::Player;
                }
            }
            Action::Page(page) => self.show_page(page, window, cx),
            Action::Control(control) => self.handle(control, window, cx),
            Action::Quit => cx.defer(crate::shutdown::request),
            #[cfg(target_os = "macos")]
            Action::Capture(device) => self.open_capture(device, origin, window, cx),
            #[cfg(target_os = "macos")]
            Action::StopCapture => self.stop_capture(window, cx),
        }
        cx.notify();
    }

    fn move_palette_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.palette_items(cx).len();
        if let Some(palette) = &mut self.palette
            && count > 0
        {
            palette.selected =
                (palette.selected as isize + step).rem_euclid(count as isize) as usize;
            palette.reveal.set(true);
            cx.notify();
        }
    }

    pub(super) fn palette_view(&self, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let palette = self.palette.as_ref()?;
        let t = cx.theme().clone();
        let items = self.palette_items(cx);
        let selected = palette.selected.min(items.len().saturating_sub(1));
        let viewport = window.viewport_size();
        let width = (f32::from(viewport.width) - 48.).clamp(320., 680.);
        // A fixed height keeps the centered panel still while results change.
        let list_height = (f32::from(viewport.height) * 0.55).clamp(140., 480.);

        let heading = |text: &'static str| {
            div()
                .px_2()
                .pt_2()
                .pb_1()
                .text_size(t.font(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.muted)
                .child(text)
        };
        let keycap = |text: SharedString| {
            div()
                .flex_none()
                .px_1p5()
                .rounded(px(4.))
                .border_1()
                .border_color(t.border)
                .text_size(t.font(11.))
                .text_color(t.muted)
                .child(text)
        };

        let mut list = v_flex()
            .id("palette-list")
            .track_scroll(&palette.scroll)
            .overflow_y_scroll()
            .h(px(list_height))
            .px_2()
            .py_1p5();
        let mut child = 0;
        let mut section = None;
        for (index, item) in items.iter().enumerate() {
            if section != Some(item.section) {
                section = Some(item.section);
                list = list.child(heading(item.section));
                child += 1;
            }
            if index == selected && palette.reveal.take() {
                palette.scroll.scroll_to_item(child);
            }
            let leading = match &item.action {
                Action::Play(path) => self.poster(path, &item.title, 48., 27., 4., cx),
                _ => div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(28.))
                    .rounded(px(6.))
                    .bg(t.control)
                    .child(icon(item.icon, 16., t.text)),
            };
            let row = h_flex()
                .id(("palette-item", index))
                .gap_3()
                .px_2()
                .min_h(px(44.))
                .py_1()
                .rounded(px(8.))
                .cursor_pointer()
                .when(index == selected, |d| d.bg(t.selection))
                .on_mouse_move(cx.listener(move |this, _, _, cx| {
                    if let Some(palette) = &mut this.palette
                        && palette.selected != index
                    {
                        palette.selected = index;
                        cx.notify();
                    }
                }))
                .a11y_click(
                    A11y::new(("palette-item", index), A11yRole::MenuItem, &item.title)
                        .selected(index == selected),
                    cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.run_palette(index, palette_choice(Some(event)), window, cx)
                    }),
                )
                .child(leading)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(item.title.clone()),
                        )
                        .when_some(item.detail.clone(), |d, detail| {
                            d.child(
                                div()
                                    .text_size(t.font(12.))
                                    .text_color(t.muted)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(detail),
                            )
                        }),
                )
                .children(item.keys.clone().map(keycap));
            list = list.child(row);
            child += 1;
        }
        if items.is_empty() {
            list = list.child(
                div()
                    .px_2()
                    .py_4()
                    .text_color(t.muted)
                    .child(tr("No matches. Try a different search.")),
            );
        }

        let field = h_flex()
            .gap_3()
            .px_4()
            .h(px(56.))
            .border_b_1()
            .border_color(t.border)
            .child(icon("search", 20., t.muted))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(self.palette_input.clone()),
            )
            .child(keycap("esc".into()));
        let verb = items.get(selected).map_or("", |item| item.verb);
        let footer = h_flex()
            .gap_3()
            .px_4()
            .h(px(36.))
            .border_t_1()
            .border_color(t.border)
            .text_size(t.font(12.))
            .text_color(t.muted)
            .child(div().flex_1().child("Flick"))
            .child(tr("↑↓ Choose"))
            .when(!verb.is_empty(), |d| {
                d.child(h_flex().gap_1().child(verb).child(keycap("↵".into())))
            });
        let panel = v_flex()
            .id("palette")
            .occlude()
            .w(px(width))
            .bg(t.popover)
            .border_1()
            .border_color(if t.style == Style::Linear && t.dark {
                rgba(0xffffff14)
            } else {
                t.border
            })
            .rounded(px(match t.style {
                Style::PostHog => 10.,
                Style::Cloudflare | Style::Vercel | Style::Linear => 12.,
                _ => 14.,
            }))
            .shadow_lg()
            .overflow_hidden()
            .text_color(t.text)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let shift = event.keystroke.modifiers.shift;
                match event.keystroke.key.as_str() {
                    "down" => this.move_palette_selection(1, cx),
                    "up" => this.move_palette_selection(-1, cx),
                    "tab" => this.move_palette_selection(if shift { -1 } else { 1 }, cx),
                    "escape" => this.close_palette(window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(field)
            .child(list)
            .child(footer);
        Some(
            deferred(
                div()
                    .id("palette-backdrop")
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgba(0x00000059))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| this.close_palette(window, cx)),
                    )
                    .child(A11y::new("palette", A11yRole::Dialog, tr("Commands")).scope(panel)),
            )
            .with_priority(4)
            .into_any_element(),
        )
    }
}

/// How a palette row was chosen: Enter in the search field (`None`) is the
/// keyboard, whichever row it runs, a stream included; a click on a row is
/// whatever made it.
fn palette_choice(click: Option<&ClickEvent>) -> player_ui::Origin {
    click.map_or(player_ui::Origin::Keyboard, player_ui::Origin::of)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{LOADING_DELAY, LOADING_MIN};
    use gpui::{KeyboardClickEvent, MouseClickEvent};

    #[test]
    fn enter_in_the_palette_opens_from_the_keyboard() {
        // Enter runs the selected row, a Stream row included: the open it
        // starts shows "Opening …" without an entrance.
        assert_eq!(palette_choice(None), player_ui::Origin::Keyboard);
        assert!(player_ui::Opening::new(1, palette_choice(None)).instant);
        // A row clicked with the pointer is the pointer's.
        let click = ClickEvent::Mouse(MouseClickEvent::default());
        assert_eq!(palette_choice(Some(&click)), player_ui::Origin::Pointer);
        let key = ClickEvent::Keyboard(KeyboardClickEvent::default());
        assert_eq!(palette_choice(Some(&key)), player_ui::Origin::Keyboard);
    }

}
