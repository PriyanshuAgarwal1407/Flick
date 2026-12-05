use crate::a11y::{
    A11y, A11yClickExt, A11yExt, A11yScopeExt, Request as A11yRequest, Role as A11yRole,
};
use crate::i18n::{tr, trf};
#[path = "chrome_ui.rs"]
mod chrome_ui;
#[path = "engine_ui.rs"]
mod engine_ui;
#[path = "library_files_ui.rs"]
mod library_files_ui;
#[path = "library_ui.rs"]
mod library_ui;
#[path = "media_open.rs"]
mod media_open;
#[path = "music_ui.rs"]
mod music_ui;
#[path = "overlay_ui.rs"]
mod overlay_ui;
#[path = "overlays_ui.rs"]
mod overlays_ui;
#[path = "palette_ui.rs"]
mod palette_ui;
#[path = "pip_ui.rs"]
mod pip_ui;
#[path = "player_extras.rs"]
mod player_extras;
#[path = "player_ui.rs"]
mod player_ui;
#[path = "playlist_ui.rs"]
mod playlist_ui;
#[path = "settings_ui.rs"]
mod settings_ui;
#[path = "subtitle_overlay_ui.rs"]
mod subtitle_overlay_ui;

use crate::{
    assets::icon,
    input::{InputEvent, TextInput},
    model::{format_time, seek_target},
    playback::{PlaybackSnapshot, PlayerEvent},
    playback_actor::PlayerProxy as Player,
    services::Services,
    shortcuts::Shortcut,
    source::Source,
    store::Store,
    theme::{ActiveTheme, Appearance, Style, Theme},
    video_frame_ui::VideoFrameView,
};
use chrome_ui::{h_flex, v_flex};
use gpui::{
    AnyWindowHandle, App, Bounds, ClickEvent, Context, Div, ElementId, Entity,
    ExternalPaths, FocusHandle, Focusable, KeyDownEvent, KeyUpEvent, MouseButton, ObjectFit,
    PathPromptOptions, Pixels, RenderImage, SharedString, Stateful, Window, canvas, div, img,
    prelude::*, px, relative, rgb, rgba, transparent_black,
};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

enum StreamInput {
    Url(String),
    #[cfg(target_os = "macos")]
    Capture(String, crate::capture_mac::Device),
}

impl StreamInput {
    /// The address libmpv opens.
    fn url(&self) -> &String {
        match self {
            Self::Url(url) => url,
            #[cfg(target_os = "macos")]
            Self::Capture(url, _) => url,
        }
    }
}

/// How long playback controls stay visible without pointer movement.
const CONTROLS_TIMEOUT: Duration = Duration::from_millis(2500);

/// Clicks that open a video can finish as a double-click on the new video
/// surface. Ignore video double-clicks this soon after entering the player.
const DOUBLE_CLICK_GRACE: Duration = Duration::from_millis(500);

/// How long a status message's toast stays.
const STATUS_TIMEOUT: Duration = Duration::from_millis(1500);

/// How long the next episode waits before starting.
const UP_NEXT_DELAY: Duration = Duration::from_secs(8);

/// Playback speeds stepped through by the shuttle-forward key.
const SHUTTLE_SPEEDS: [f64; 4] = [1., 1.5, 2., 4.];

/// Speeds in the speed menu, and the steps of the faster and slower keys.
const SPEEDS: [f64; 12] = [0.25, 0.5, 0.75, 1., 1.25, 1.5, 1.75, 2., 3., 4., 8., 16.];

#[derive(Clone, Copy, PartialEq)]
enum View {
    Library,
    Player,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Home,
    Videos,
    Music,
    History,
    Shows,
    Settings,
    Shortcuts,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Home => tr("Home"),
            Self::Videos => tr("All Videos"),
            Self::Music => tr("Music"),
            Self::History => tr("History"),
            Self::Shows => tr("Shows"),
            Self::Settings => tr("Settings"),
            Self::Shortcuts => tr("Keyboard Shortcuts"),
        }
    }

    /// One line under the title, in styles whose pages describe themselves.
    fn description(self) -> &'static str {
        match self {
            Self::Home => tr("Pick up where you left off, and see what was added."),
            Self::Videos => tr("Every video in your library."),
            Self::Music => tr("Albums, artists, and songs in your library."),
            Self::History => tr("What you have watched, newest first."),
            Self::Shows => tr("Episodes grouped into series and seasons."),
            Self::Settings => tr("Appearance and playback."),
            Self::Shortcuts => tr("Keys for the player and the library."),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum VideoFilter {
    All,
    Unwatched,
    InProgress,
}

/// The context menu for a video card or history row.
struct CardMenu {
    path: PathBuf,
    #[allow(dead_code)] // Held so focus can return when the menu closes.
    restore_focus: FocusHandle,
    /// The card or row it was opened from, whose More button stays shown
    /// while it is open. The same video can be on two cards.
    card: ElementId,
    position: gpui::Point<Pixels>,
    /// Shown in Continue Watching, so it can be removed from there.
    continuing: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Menu {
    Tracks,
    Speed,
    /// Codecs, sizes, bitrates, dropped frames, and the cache.
    Info,
    /// The audio equalizer, reached from Tracks.
    Equalizer,
    /// The queue and chapters.
    Queue,
    /// Picture adjustments: aspect ratio, rotation, color.
    Video,
    Keys,
    /// Audio effects, stereo mode, and visualizations, reached from Tracks.
    AudioEffects,
    /// The sleep timer.
    SleepTimer,
    /// Bookmarks in the playing video.
    Bookmarks,
}

/// Settings text fields that save as they change and apply on Return.
struct PreferenceFields {
    subtitle_font: Entity<TextInput>,
    subtitle_encoding: Entity<TextInput>,
    marquee: Entity<TextInput>,
}

impl PreferenceFields {
    fn new(data: &crate::store::Settings, cx: &mut Context<Flick>) -> Self {
        let player = &data.player;
        let subtitles = &data.appearance.subtitles;
        Self {
            subtitle_font: preference_field(
                cx,
                tr("Default"),
                &subtitles.font,
                |data, value| data.appearance.subtitles.font = value,
                |this, _| this.apply_subtitle_style(),
            ),
            subtitle_encoding: preference_field(
                cx,
                tr("Detect"),
                &subtitles.encoding,
                |data, value| data.appearance.subtitles.encoding = value,
                |this, _| this.apply_subtitle_style(),
            ),
            // Shown as typed: `follow_overlays_on_video` reads it each tick.
            marquee: preference_field(
                cx,
                tr("None, or text such as $t · $H"),
                &player.marquee,
                |data, value| data.player.marquee = value,
                |_, cx| cx.notify(),
            ),
        }
    }

    fn all(&self) -> [&Entity<TextInput>; 3] {
        [&self.subtitle_font, &self.subtitle_encoding, &self.marquee]
    }
}

fn preference_field(
    cx: &mut Context<Flick>,
    placeholder: &'static str,
    value: &str,
    save: fn(&mut crate::store::Settings, String),
    apply: fn(&mut Flick, &mut Context<Flick>),
) -> Entity<TextInput> {
    let value = value.to_owned();
    let field = cx.new(|cx| {
        let mut field = TextInput::with_placeholder(cx, placeholder);
        field.set_value(value, cx);
        field
    });
    cx.subscribe(&field, move |this, input, event, cx| {
        save(
            &mut this.store.data,
            input.read(cx).value().trim().to_owned(),
        );
        this.persist();
        if matches!(event, InputEvent::Submit) {
            apply(this, cx);
        }
    })
    .detach();
    field
}

/// What a screenshot is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shot {
    Save,
    CopyImage,
}

/// What a file picker in the player is for.
#[derive(Clone, Copy)]
enum Pick {
    Video,
    Subtitles,
    Audio,
}

#[derive(Clone, Copy)]
enum Control {
    /// A rebindable player action.
    Shortcut(Shortcut),
    /// Seek to this fraction of the video.
    SeekFraction(f64),
    Open,
    Play,
    Back,
    Forward,
    Mute,
    Quieter,
    Louder,
    /// Keep the window above others.
    FloatOnTop,
    /// Size the window to this multiple of the video; 0 fits the screen.
    WindowSize(f32),
    /// Open the speed menu.
    Speed,
    Info,
    Equalizer,
    Queue,
    SetSpeed(f64),
    Fullscreen,
    Pip,
    Tracks,
    Video,
    Subtitle,
    /// Load an audio file as another audio track.
    AudioFile,
    /// Go to this many seconds into the video.
    SeekTo(f64),
    /// Move this many seconds, back when negative.
    SeekBy(f64),
    /// Start or stop recording the stream.
    Record,
    SleepTimer,
    Bookmarks,
    AddBookmark,
    Keys,
    DismissError,
    Library,
    AddVideos,
    AddFolder,
}

pub struct Flick {
    a11y: crate::a11y::Tree,
    player: Option<Player>,
    snapshot: PlaybackSnapshot,
    store: Store,
    /// The local file of [`Self::source`], kept in sync by `set_source` for
    /// sub-modules that read it directly. `library_files_ui` clears it when
    /// it releases a deleted file; [`Self::source`] then reports nothing.
    path: Option<PathBuf>,
    /// What is playing. Read through [`Self::source`], set through
    /// [`Self::set_source`].
    source: Option<Source>,
    frame: Option<Arc<RenderImage>>,
    video_frame: Entity<VideoFrameView>,
    /// The GPU presentation surface, where the platform has one. Frames
    /// then go to it rather than to [`Self::frame`].
    native_video: Option<std::rc::Rc<crate::native_video_ui::NativeVideo>>,
    /// The surface shows this load's picture.
    native_picture: bool,
    /// The frame view paints this load's picture from a texture on the GPU
    /// (on X11; see `x11_video`).
    texture_picture: bool,
    library_ui_state: library_ui::LibraryUiState,
    library_files_state: library_files_ui::LibraryFilesUiState,
    error: Option<String>,
    menu: Option<Menu>,
    focus: FocusHandle,
    timeline: Rc<Cell<Bounds<Pixels>>>,
    video_bounds: Rc<Cell<Bounds<Pixels>>>,
    volume_bounds: Rc<Cell<Bounds<Pixels>>>,
    scrubbing: bool,
    changing_volume: bool,
    last_snapshot: Instant,
    last_saved: Instant,
    opened_at: Option<Instant>,
    pending_resume: f64,
    file_loaded: bool,
    view: View,
    page: Page,
    video_filter: VideoFilter,
    /// GNOME shows search in a bar below the header bar while open.
    search_open: bool,
    /// The menu of results under the search field is open.
    search_menu: bool,
    /// Why the last online search failed, shown in the search menu.
    search_error: Option<String>,
    search_input: Entity<TextInput>,
    /// The command center, while open, and its search field.
    palette: Option<palette_ui::Palette>,
    palette_input: Entity<TextInput>,
    /// Settings fields for filters, mpv options, and subtitle text.
    preference_fields: PreferenceFields,
    query: String,
    services: Services,
    /// Adding videos to the library, and what the last import found.
    import: library_ui::Import,
    /// The switch the pointer last toggled, which slides its knob.
    switch_slide: Option<chrome_ui::SwitchSlide>,
    /// Set when a control inside a title bar is pressed, so the title bar
    /// does not start a window move.
    control_pressed: bool,
    /// The last press inside a title bar landed on the bar, not a control.
    titlebar_pressed: bool,
    should_move: bool,
    pointer_moved_at: Instant,
    /// When the player view last opened, for [`DOUBLE_CLICK_GRACE`].
    entered_player: Instant,
    controls_shown: bool,
    /// mpv `sub-pos`, raised so subtitles stay above visible controls.
    subtitle_position: u32,
    subtitles: subtitle_overlay_ui::SubtitleOverlay,
    /// Set by Tab and arrow navigation, cleared by the mouse. Focus rings
    /// and focus tooltips show only while navigating by keyboard.
    keyboard_nav: bool,
    /// Stable focus handles that put controls in the Tab order.
    control_focus: RefCell<HashMap<ElementId, FocusHandle>>,
    /// The focused element when this frame was rendered.
    focused: Option<FocusHandle>,
    /// A shortcut waiting for its new key on the shortcuts page.
    capturing: Option<Shortcut>,
    /// A short status message, shown as a toast over every view.
    status: Option<(SharedString, Instant)>,
    /// How long [`Self::status`] stays.
    status_for: Duration,
    /// [`Self::status`] only repeats what screen readers hear another way:
    /// the volume or mute, spoken once it settles (see `announce`), or the
    /// value of the slider they just moved.
    quiet_status: bool,
    /// The speed before shuttling faster, restored by shuttle-pause.
    shuttle_base: Option<f64>,
    /// The speed before a preferred-speed boost (`G`), restored by a second press.
    boost_base: Option<f64>,
    /// Holding play/pause or the video to play at 2×; see `player_input`.
    speed_hold: crate::player_input::SpeedHold,
    /// The "2×" pill's opacity: there at once, fading out when let go.
    speed_hold_fade: crate::motion::Fade,
    /// Double-click seek ripple: left side, seconds sought, fade.
    seek_ripple: Option<(bool, u32)>,
    seek_ripple_fade: crate::motion::Fade,
    /// Seeks by the arrow keys that build on each other.
    seek_run: crate::player_input::SeekRun,
    /// Picture adjustments for the playing video.
    video_adjust: crate::video_adjust::VideoAdjust,
    /// The subtitle file's frame rate, libmpv's `sub-fps`; 0 is the video's.
    sub_fps: f64,
    /// Subtitle sync by marking, as in VLC: when a line was heard, and when
    /// it was shown, in seconds of playback.
    sub_sync: (Option<f64>, Option<f64>),
    /// The `lavfi-complex` sent for a visualization; empty for none.
    visualization_sent: String,
    /// The file the stream is being recorded into.
    recording: Option<PathBuf>,
    /// The command line's options have been applied to the first video.
    launch_applied: bool,
    /// Where a drag that looks around a 360° video last was.
    look_drag: Option<gpui::Point<Pixels>>,
    /// Whether this file was checked for being a 360° video.
    view360_checked: bool,
    sleep: Option<player_extras::Sleep>,
    sleep_action: player_extras::SleepAction,
    /// The marquee and logo last sent to libmpv.
    video_overlays: overlay_ui::Overlays,
    /// Spoken feedback for screen readers; see `announce`.
    announcer: crate::announce::Announcer,
    #[cfg(target_os = "macos")]
    last_capture: Option<(String, crate::capture_mac::Device)>,
    /// A video AVFoundation handed to libmpv, which plays it from now on.
    force_libmpv: Option<PathBuf>,
    /// Where AVFoundation left off, for libmpv once it loads.
    native_resume: Option<crate::av_engine::Fallback>,
    /// The song queued in libmpv to follow this one without a gap: its
    /// path in the queue, and the source libmpv got.
    gapless_next: Option<(PathBuf, String)>,
    /// libmpv went on to the queued song, which is opening.
    gapless_adopting: bool,
    /// Whether the playing video is standard dynamic range in BT.601 or
    /// BT.709 color, once libmpv reports it; see `follow_video_color`.
    sdr_video: Option<bool>,
    /// Whether libmpv decodes the playing video in software, learned with
    /// its color; see `follow_video_color`.
    software_decoding: Option<bool>,
    /// Clockwise rotation in the playing video's metadata, applied as a
    /// filter because every player runs with `video-rotate=no`.
    file_rotation: u16,
    /// The picture filter properties last sent to mpv.
    picture_sent: Vec<(&'static str, String)>,
    /// The audio filter chain and its AVFoundation equivalent, when available.
    audio_sent: Option<(String, Option<crate::player_prefs::AudioEffects>)>,
    /// Holds the display awake while a video plays.
    awake: crate::awake::DisplayAwake,
    /// The `ao` Flick set for Spatial Audio; None leaves mpv's choice.
    audio_output: Option<&'static str>,
    /// What plays next.
    queue: crate::queue::Queue,
    music: music_ui::MusicView,
    /// Float on Top is on.
    floating: bool,
    /// Whether the window floats now: Float on Top, or Settings' float
    /// while playing.
    floated: bool,
    /// This system cannot float the window; set once asking fails.
    float_unsupported: bool,
    /// Media keys and the system's Now Playing controls.
    now_playing: crate::now_playing::NowPlaying,
    /// Scrolling on the video not yet turned into volume or seeking: whether
    /// it was horizontal, and its pixels.
    scroll_pending: (bool, f32),
    /// Measured slider tracks, keyed by slider ID.
    slider_bounds: RefCell<HashMap<&'static str, Rc<Cell<Bounds<Pixels>>>>>,
    /// The slider being dragged.
    dragging_slider: Option<&'static str>,
    card_menu: Option<CardMenu>,
    /// Whether the window was fullscreen when this frame began. macOS hides
    /// the traffic lights there, so titlebars stop leaving room for them.
    fullscreen: bool,
    /// What the window shows behind Flick's drawing, as last set on the
    /// window. Chosen each frame by `Theme::backdrop`.
    pub(crate) backdrop: Option<crate::theme::Backdrop>,
    /// Whether the window is the active one, as of this frame. The glass
    /// sidebar turns solid while it isn't, as Finder's does.
    window_active: bool,
    /// The show whose episodes the Shows page lists, by show key.
    selected_show: Option<String>,
    /// The next episode, counting down after the current one ends.
    up_next: Option<(PathBuf, Instant)>,
    /// Whether the last snapshot was at the end, to notice new endings.
    was_eof: bool,
    thumbnails: crate::thumbnails::Thumbnails,
    /// Videos already sent to the thumbnail worker this session.
    poster_requests: HashSet<PathBuf>,
    poster_queue: VecDeque<PathBuf>,
    poster_viewport: HashSet<PathBuf>,
    posters_dirty: bool,
    incomplete_files: HashSet<PathBuf>,
    /// Poster results not yet saved to settings.
    posters_unsaved: bool,
    /// Started on the first timeline hover.
    previews: Option<crate::thumbnails::Previews>,
    /// The timeline preview's requests, and which answer may be shown.
    preview_requests: player_ui::PreviewRequests,
    /// The pointer over the timeline, and the preview card it brings up.
    timeline_hover: player_ui::TimelineHover,
    preview_image: Option<Arc<RenderImage>>,
    /// Bounds of the keyboard-focused card, where its menu opens.
    focused_card: Rc<Cell<Bounds<Pixels>>>,
    /// The picture-in-picture window while it is open.
    pip: Option<pip_ui::PipHandle>,
    main_window: Option<AnyWindowHandle>,
    /// Frames presented since the last debug report.
    presented: (u32, Instant),
    /// The player controls' opacity, following `controls_shown`; see
    /// [`Self::follow_controls`].
    controls_fade: crate::motion::Fade,
    /// The open the player shows until its first picture.
    open_state: player_ui::OpenState,
    /// Counts waits for a first picture; see [`player_ui::Opening`].
    open_attempts: u64,
    /// The failure a Try Again in flight retries, which its card keeps
    /// showing.
    retry_reason: String,
    /// How the menu item or button whose action is running was chosen;
    /// [`player_ui::Origin::Pointer`] outside those actions. What it opens
    /// passes this on, so a keyboard choice opens without an entrance.
    chosen_by: player_ui::Origin,
    /// Render errors in a row before the first picture; see
    /// [`player_ui::FrameErrors`].
    frame_errors: player_ui::FrameErrors,
    /// Set while the player's bars are built on their way out: every
    /// control in them is drawn without click, hover, tooltip, focus, or
    /// window-control handlers. Only `player_frame` sets it, and only
    /// around building the bars.
    hud_inert: Cell<bool>,
    /// Holds back "Opening …" so fast opens never flash it.
    open_delay: crate::motion::Delayed,
    /// Buffering, with hysteresis so mpv's flickering `paused-for-cache`
    /// doesn't blink the pill, and the pill's fade.
    buffering_delay: crate::motion::Delayed,
    buffering_fade: crate::motion::Fade,
    /// Toasts, overlay entrances, closing dialogs, and the last input.
    overlays: overlays_ui::Overlays,
    /// Whether saved transfers have reported their files.
    library_removal_epoch: u64,
    removal_generations: HashMap<PathBuf, u64>,
    quitting: bool,
    open_generation: u64,
    /// A video to open once transfers are known.
    back_started: Option<Instant>,
    saved_position: Option<(PathBuf, f64, bool)>,
    scrub_target: Option<f64>,
    /// Playing a torrent file that is still downloading.
    streaming: bool,
    /// When the playback position last moved, to notice a stream waiting
    /// for pieces.
    position_moved: (f64, Instant),
}

impl Flick {
    pub(crate) fn prepare_quit(&mut self) {
        if self.quitting {
            return;
        }
        self.persist();
        self.quitting = true;
        self.services.begin_shutdown();
        self.up_next = None;
        self.open_generation = self.open_generation.wrapping_add(1);
        // Register the playback worker before the quit coordinator waits.
        drop(self.player.take());
        self.snapshot.paused = true;
        self.awake.set(false);
    }

    pub fn new(path: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = Store::load();
        crate::theme::apply(cx, &store.data.appearance);
        let search_input = cx.new(|cx| TextInput::with_placeholder(cx, tr("Search library")));
        let palette_input = cx.new(|cx| {
            TextInput::with_placeholder(cx, tr("Search library"))
                .with_size(17.)
        });
        cx.subscribe_in(
            &palette_input,
            window,
            |this, _, event, window, cx| match event {
                InputEvent::Changed => this.palette_changed(cx),
                InputEvent::Submit => this.palette_submit(window, cx),
            },
        )
        .detach();
        let services = Services::start(&store.data.transfers);
        let preference_fields = PreferenceFields::new(&store.data, cx);
        cx.subscribe(&search_input, |this, input, event, cx| {
            match event {
                InputEvent::Changed => {
                    let value = input.read(cx).value();
                    if value == this.query {
                        return;
                    }
                    this.query = value.to_owned();
                    this.search_error = None;
                    // Results open under the field; the page stays put.
                    this.search_menu = this.page != Page::Music && !this.query.trim().is_empty();
                }
                InputEvent::Submit => {
                    this.search_menu = this.page != Page::Music && !this.query.trim().is_empty();
                    if this.page != Page::Music {
                        this.search(cx);
                    }
                }
            }
            cx.notify();
        })
        .detach();
        cx.observe_window_appearance(window, |this, window, cx| {
            crate::theme::apply(cx, &this.store.data.appearance);
            window.refresh();
        })
        .detach();
        // Reading OS accessibility settings can start a helper process.
        cx.spawn_in(window, async move |this, cx| {
            let preferences = cx
                .background_executor()
                .spawn(async { crate::theme::SystemPreferences::detect() })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                cx.set_global(crate::theme::SystemPreferences {
                    reduce_transparency: crate::theme::system_reduce_transparency(),
                    ..preferences
                });
                crate::theme::apply(cx, &this.store.data.appearance);
                window.refresh();
            });
        })
        .detach();
        // Reduce transparency can change while Flick is in the background,
        // in System Settings, so it is read again whenever Flick comes back.
        cx.observe_window_activation(window, |this, window, cx| {
            // The glass sidebar is solid while the window is inactive.
            cx.notify();
            if !window.is_window_active() {
                // The held key or button comes up in another window, if at
                // all, so a hold ends here.
                this.interrupt_speed_hold(cx);
                return;
            }
            let reduce = crate::theme::system_reduce_transparency();
            let mut preferences = cx
                .try_global::<crate::theme::SystemPreferences>()
                .copied()
                .unwrap_or_default();
            if preferences.reduce_transparency != reduce {
                preferences.reduce_transparency = reduce;
                cx.set_global(preferences);
                crate::theme::apply(cx, &this.store.data.appearance);
                window.refresh();
            }
        })
        .detach();
        let streams = services.streams.clone();
        let opener: Arc<crate::playback::StreamOpener> = Arc::new(move |uri: &str| {
            streams
                .open(uri)
                .map(|_| {
                    unreachable!("torrent streaming was removed")
                })
                .map_err(|error| std::io::Error::other(format!("{error:#}")))
        });
        let native_video = crate::native_video_ui::NativeVideo::new(window).map(std::rc::Rc::new);
        if let Some(native) = &native_video {
            native.attach(window);
        }
        let layer = native_video.as_ref().map(|native| native.layer());
        // On X11 the video goes through textures GPUI paints instead.
        #[cfg(target_os = "linux")]
        let layer = layer.or_else(|| crate::x11_video::layer(window));
        let (player, frames, error) = match Player::start(opener, layer) {
            Ok((player, frames)) => (Some(player), Some(frames), None),
            Err(error) => (
                None,
                None,
                Some(trf(
                    "Playback is unavailable. {0}",
                    &[&format_args!("{:#}", error)],
                )),
            ),
        };
        let video_frame = cx.new(|_| VideoFrameView::default());
        let focus = cx.focus_handle();
        focus.focus(window);
        let music = music_ui::MusicView::new(&store.data.music);
        let incomplete_files = store
            .data
            .unverified_torrent_files
            .iter()
            .map(|file| file.path.clone())
            .collect();
        let mut this = Self {
            a11y: Default::default(),
            player,
            snapshot: PlaybackSnapshot::default(),
            store,
            path: None,
            source: None,
            frame: None,
            video_frame,
            native_video,
            native_picture: false,
            texture_picture: false,
            library_ui_state: library_ui::LibraryUiState::new(cx),
            library_files_state: library_files_ui::LibraryFilesUiState::default(),
            error,
            menu: None,
            focus,
            timeline: Rc::new(Cell::new(Bounds::default())),
            video_bounds: Rc::new(Cell::new(Bounds::default())),
            volume_bounds: Rc::new(Cell::new(Bounds::default())),
            scrubbing: false,
            changing_volume: false,
            last_snapshot: Instant::now() - Duration::from_secs(1),
            last_saved: Instant::now(),
            opened_at: None,
            pending_resume: 0.,
            file_loaded: false,
            view: View::Library,
            page: Page::Home,
            video_filter: VideoFilter::All,
            search_open: false,
            search_menu: false,
            search_error: None,
            search_input,
            palette: None,
            palette_input,
            preference_fields,
            query: String::new(),
            services,
            import: Default::default(),
            switch_slide: None,
            control_pressed: false,
            titlebar_pressed: false,
            should_move: false,
            pointer_moved_at: Instant::now(),
            entered_player: Instant::now(),
            controls_shown: true,
            subtitle_position: 100,
            subtitles: Default::default(),
            keyboard_nav: false,
            control_focus: RefCell::default(),
            focused: None,
            capturing: None,
            status: None,
            status_for: STATUS_TIMEOUT,
            quiet_status: false,
            shuttle_base: None,
            boost_base: None,
            speed_hold: Default::default(),
            speed_hold_fade: crate::motion::Fade::at(0.),
            seek_ripple: None,
            seek_ripple_fade: crate::motion::Fade::at(0.),
            seek_run: Default::default(),
            video_adjust: Default::default(),
            sub_fps: 0.,
            sub_sync: (None, None),
            visualization_sent: String::new(),
            recording: None,
            look_drag: None,
            launch_applied: false,
            view360_checked: false,
            sleep: None,
            sleep_action: Default::default(),
            video_overlays: Default::default(),
            gapless_next: None,
            announcer: Default::default(),
            #[cfg(target_os = "macos")]
            last_capture: None,
            force_libmpv: None,
            native_resume: None,
            gapless_adopting: false,
            sdr_video: None,
            software_decoding: None,
            file_rotation: 0,
            // Nothing sent yet: the first video sends every property.
            picture_sent: Vec::new(),
            audio_sent: None,
            awake: Default::default(),
            audio_output: None,
            scroll_pending: (false, 0.),
            queue: Default::default(),
            music,
            floating: false,
            floated: false,
            float_unsupported: false,
            now_playing: crate::now_playing::NowPlaying::new(crate::window_ext::win32_handle(
                window,
            )),
            slider_bounds: RefCell::default(),
            dragging_slider: None,
            card_menu: None,
            fullscreen: false,
            backdrop: None,
            window_active: true,
            focused_card: Rc::default(),
            selected_show: None,
            up_next: None,
            was_eof: false,
            thumbnails: crate::thumbnails::Thumbnails::start(thumbnail_cache()),
            poster_requests: HashSet::new(),
            poster_queue: VecDeque::new(),
            poster_viewport: HashSet::new(),
            posters_dirty: true,
            incomplete_files,
            posters_unsaved: false,
            previews: None,
            preview_requests: player_ui::PreviewRequests::default(),
            timeline_hover: player_ui::TimelineHover::default(),
            preview_image: None,
            pip: None,
            main_window: Some(window.window_handle()),
            presented: (0, Instant::now()),
            controls_fade: crate::motion::Fade::at(1.),
            open_state: player_ui::OpenState::Idle,
            open_attempts: 0,
            retry_reason: String::new(),
            chosen_by: player_ui::Origin::Pointer,
            frame_errors: player_ui::FrameErrors::default(),
            hud_inert: Cell::new(false),
            open_delay: crate::motion::Delayed::default(),
            buffering_delay: crate::motion::Delayed::default(),
            buffering_fade: crate::motion::Fade::at(0.),
            overlays: overlays_ui::Overlays::new(window, cx),
            library_removal_epoch: 0,
            removal_generations: HashMap::new(),
            quitting: false,
            open_generation: 0,
            back_started: None,
            saved_position: None,
            scrub_target: None,
            streaming: false,
            position_moved: (0., Instant::now()),
        };
        this.init_library_files(window, cx);
        this.apply_preferences(cx);
        cx.on_release(|this, cx| {
            if let Err(error) = this.store.shutdown() {
                tracing::warn!(%error, "Could not flush viewing preferences on exit");
            }
            if let Some(pip) = this.pip.take() {
                let _ = pip.update(cx, |_, window, _| window.remove_window());
            }
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            let mut delay = Duration::from_millis(100);
            loop {
                cx.background_executor().timer(delay).await;
                match this.update_in(cx, |this, window, cx| this.tick(window, cx)) {
                    Ok(next) => delay = next,
                    Err(_) => break,
                }
            }
        })
        .detach();
        if let Some(frames) = frames {
            cx.spawn_in(window, async move |this, cx| {
                let mut frames = match frames.await {
                    Ok(Ok(frames)) => frames,
                    result => {
                        let message = match result {
                            Ok(Err(error)) => error,
                            _ => tr("Playback worker stopped during startup").into(),
                        };
                        let _ = this.update_in(cx, |this, _, cx| {
                            this.error = Some(message);
                            cx.notify();
                        });
                        return;
                    }
                };
                while let Some(mut message) = frames.recv().await {
                    // Present only the newest of any frames that queued up.
                    while let Ok(newer) = frames.try_recv() {
                        message = newer;
                    }
                    if this
                        .update_in(cx, |this, window, cx| this.present(message, window, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
        }
        if let Some(path) = path {
            this.open(path, player_ui::Origin::Pointer, window, cx);
        }
        this.refresh_recent_menu(cx);
        this
    }

    /// Shows a frame from the render thread, unless it belongs to a file
    /// that has since been replaced.
    fn present(
        &mut self,
        (generation, frame): (u64, Result<crate::playback::VideoFrame, String>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A final in-flight frame can arrive after Back idles the render target.
        if self.quitting || (self.view == View::Library && self.pip.is_none()) {
            return;
        }
        let Some(player) = &self.player else {
            return;
        };
        if generation != player.frame_generation() {
            return;
        }
        let frame = match frame {
            Ok(frame) => {
                self.frame_errors.clear();
                frame
            }
            Err(error) => {
                self.frame_failed(trf("Could not display this video. {0}", &[&error]), cx);
                return;
            }
        };
        // Until libmpv decodes a picture for this load, a render (forced by
        // a resize, say) draws only a black fill: "Opening …" stays up.
        if !frame.picture {
            return;
        }
        let first = !self.picture_shown();
        if frame.native {
            // The picture is already on the GPU layer; only the player's
            // state changes, so its view lets the layer show through.
            self.native_picture = true;
            cx.notify();
        } else if let Some(texture) = frame.texture {
            // The picture is in a texture on the GPU: the frame view paints
            // it, with no copy and no upload.
            self.texture_picture = true;
            self.video_frame.update(cx, |view, cx| {
                view.texture = Some(texture);
                cx.notify();
            });
        } else {
            let Some(buffer) = image::RgbaImage::from_raw(frame.width, frame.height, frame.pixels)
            else {
                return;
            };
            let next = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
            self.video_frame.update(cx, |view, cx| {
                view.frame = Some(next.clone());
                cx.notify();
            });
            if let Some(old) = self.frame.replace(next) {
                self.drop_pip_image(&old, cx);
                let _ = window.drop_image(old);
            }
        }
        // The first picture replaces "Opening …" at once.
        if self.open_state != player_ui::OpenState::Shown {
            if let Some(error) = self.open_state.shown() {
                self.error = Some(error);
            }
            cx.notify();
        }
        if let Some(started) = self.opened_at.take() {
            tracing::info!(
                elapsed_ms = started.elapsed().as_millis(),
                hardware_decoder = ?player.hardware_decoder(),
                "First video presentation submitted"
            );
        }
        self.presented.0 += 1;
        if self.presented.1.elapsed() >= Duration::from_secs(5) {
            tracing::debug!(
                frames = self.presented.0,
                seconds = self.presented.1.elapsed().as_secs_f32(),
                dropped_total = ?player.dropped_frames(),
                "Presented video frames"
            );
            self.presented = (0, Instant::now());
        }
        if first && self.view == View::Player && self.pip.is_none() {
            cx.notify();
        }
    }

    fn apply_preferences(&mut self, cx: &mut Context<Self>) {
        self.apply_player_preferences(cx);
        if let Some(player) = &self.player {
            let _ = player.set_property("volume", &self.store.data.volume.to_string());
            let _ = player.set_property("mute", if self.store.data.muted { "yes" } else { "no" });
            let _ = player.set_property("speed", &self.store.data.speed.to_string());
            self.snapshot = player.snapshot();
        }
        self.apply_subtitle_style();
    }

    /// Applies the subtitle appearance. Properties a libmpv build lacks are
    /// skipped; `sub-pos` follows the controls in [`Self::tick`].
    fn apply_subtitle_style(&mut self) {
        let Some(player) = &self.player else {
            return;
        };
        for (name, value) in self.store.data.appearance.subtitles.properties() {
            if let Err(error) = player.set_optional_property(name, &value) {
                tracing::debug!(%error, name, "Subtitle style not supported by this libmpv");
            }
        }
        // Force tick to reapply the base position.
        self.subtitle_position = 0;
    }

    /// Changes appearance preferences, applies them immediately, and saves.
    fn set_appearance(
        &mut self,
        change: impl FnOnce(&mut Appearance),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let subtitles = self.store.data.appearance.subtitles.clone();
        change(&mut self.store.data.appearance);
        self.store.data.appearance.sanitize();
        crate::theme::apply(cx, &self.store.data.appearance);
        if self.store.data.appearance.subtitles != subtitles {
            self.apply_subtitle_style();
        }
        self.persist();
        window.refresh();
        cx.notify();
    }

    /// File › Open Recent, from the history.
    fn refresh_recent_menu(&self, cx: &mut App) {
        let titles: Vec<String> = self
            .store
            .data
            .recent
            .iter()
            .take(10)
            .map(|file| file.title.clone())
            .collect();
        crate::menus::set_recent(cx, &titles);
    }

    fn persist(&mut self) {
        if let Some(player) = &self.player {
            let s = player.snapshot();
            self.store.data.volume = s.volume;
            self.store.data.muted = s.muted;
            // A hold's 2× is never remembered as the speed to start at.
            self.store.data.speed = self.speed_hold.remembered(s.speed);
            if self.file_loaded
                && self.pending_resume == 0.
                && s.duration > 0.
                && let Some(path) = &self.path
                && !playlist_ui::is_playlist(path)
                && self
                    .queue
                    .playing()
                    .is_none_or(|item| item.entry.start.is_none())
            {
                self.store.remember(path, s.position, s.duration);
            }
        }
        if let Err(error) = self.store.queue_save() {
            tracing::warn!(%error, "Could not save viewing preferences");
        }
        self.last_saved = Instant::now();
        self.saved_position = self.source().map(|_| {
            (
                self.path.clone().unwrap_or_default(),
                self.snapshot.position,
                self.snapshot.paused,
            )
        });
    }

    /// What is playing. A local source counts while `path` still names it.
    fn source(&self) -> Option<&Source> {
        match &self.source {
            Some(Source::Local(path)) if self.path.as_ref() != Some(path) => None,
            source => source.as_ref(),
        }
    }

    fn set_source(&mut self, source: Option<Source>) {
        self.path = source
            .as_ref()
            .and_then(Source::local_path)
            .map(PathBuf::from);
        self.source = source;
    }

    fn library_changed(&mut self, cx: &mut Context<Self>) {
        self.store.data.invalidate();
        self.library_ui_state.invalidate();
        self.posters_dirty = true;
        self.library_files_changed(cx);
        cx.notify();
    }

    /// Whether the player shows this load's picture, as an image or on the
    /// GPU layer.
    pub(super) fn picture_shown(&self) -> bool {
        self.frame.is_some() || self.native_picture || self.texture_picture
    }

    /// Whether the GPU layer shows the picture, so the player paints
    /// nothing opaque over the video area.
    pub(super) fn native_picture_shown(&self) -> bool {
        self.native_picture && self.native_video.is_some()
    }

    /// Shows or hides the GPU layer to match the player: shown wherever this
    /// load's picture is on it, in the player or picture in picture.
    fn sync_native_video(&self) {
        if let Some(native) = &self.native_video {
            native.set_visible(
                !self.quitting
                    && self.native_picture
                    && (self.pip.is_some() || self.view == View::Player),
            );
        }
    }

    pub(super) fn place_native_picture(
        &self,
        native: &crate::native_video_ui::NativeVideo,
        bounds: Bounds<Pixels>,
        window: &Window,
    ) {
        native.place(bounds, window.scale_factor());
        if let Some(player) = &self.player {
            player.place_native_picture(window.scale_factor());
        }
    }

    fn clear_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.native_picture = false;
        self.texture_picture = false;
        self.sync_native_video();
        self.video_frame.update(cx, |view, cx| {
            view.frame = None;
            view.texture = None;
            cx.notify();
        });
        if let Some(old) = self.frame.take() {
            self.drop_pip_image(&old, cx);
            let _ = window.drop_image(old);
        }
    }

    /// Opens a local file, or a torrent or magnet link. `origin` is what
    /// started it; a keyboard-started open shows "Opening …" without an
    /// entrance.
    fn open(
        &mut self,
        path: PathBuf,
        origin: player_ui::Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.quitting {
            return;
        }
        if media_open::is_archive(&path) {
            self.open_archive(path, window, cx);
            return;
        }
        // A stream address or a web link, from the command line or a
        // playlist.
        if let Some(url) = path.to_str().and_then(crate::streams::network_stream) {
            self.open_stream(url.to_owned(), origin, window, cx);
            return;
        }
        self.open_local(
            playlist_ui::OpenFile { path, queued: None },
            origin,
            window,
            cx,
        );
    }

    fn open_local(
        &mut self,
        mut file: playlist_ui::OpenFile,
        origin: player_ui::Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.up_next = None;
        self.open_generation = self.open_generation.wrapping_add(1);
        let generation = self.open_generation;
        let was_removed = self.store.data.is_removed(&file.path);
        cx.spawn_in(window, async move |this, cx| {
            let (path, is_file) = cx
                .background_executor()
                .spawn(async move {
                    let path = file.path.canonicalize().unwrap_or(file.path);
                    let is_file = path.is_file();
                    (path, is_file)
                })
                .await;
            file.path = path;
            let _ = this.update_in(cx, |this, window, cx| {
                file.path = known_form(&this.store.data, std::mem::take(&mut file.path));
                if generation != this.open_generation
                    || (!was_removed && this.store.data.is_removed(&file.path))
                {
                    return;
                }
                this.open_prepared(file, is_file, origin, window, cx);
            });
        })
        .detach();
    }

    fn open_prepared(
        &mut self,
        file: playlist_ui::OpenFile,
        is_file: bool,
        origin: player_ui::Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = &file.path;
        let requested = Source::Local(path.clone());
        let playlist = file.queued.is_none() && playlist_ui::is_playlist(path);
        if self.incomplete_files.contains(path)
            || self.store.data.unverified_torrent_file(path).is_some()
        {
            self.open_refused(
                &requested,
                tr("This file is not verified yet and cannot be played.").into(),
            );
            cx.notify();
            return;
        }
        if !is_file {
            self.open_refused(
                &requested,
                trf("This file could not be opened: {0}", &[&path.display()]),
            );
            cx.notify();
            return;
        }
        if playlist {
            self.open_playlist(path.clone(), origin, window, cx);
            return;
        }
        let Some(path_str) = path.to_str() else {
            self.open_refused(
                &requested,
                tr("The file path contains unsupported characters. Try renaming the file.").into(),
            );
            cx.notify();
            return;
        };
        let source = path_str.to_owned();
        let queued = file
            .queued
            .and_then(|id| self.queue.items().iter().find(|item| item.id == id));
        if file.queued.is_some() && queued.is_none() {
            return;
        }
        let resume = queued.and_then(|item| item.entry.start).unwrap_or_else(|| {
            if flick_tags::is_audio(path) {
                0.
            } else {
                self.store.resume_position(path)
            }
        });
        // A hand-over from AVFoundation goes on where it was.
        if self.force_libmpv.as_deref() != Some(path.as_path()) {
            self.force_libmpv = None;
            self.native_resume = None;
        }
        let resume = self
            .native_resume
            .as_ref()
            .map_or(resume, |fallback| fallback.position);
        self.persist();
        let Some(player) = &self.player else {
            cx.notify();
            return;
        };
        let _ = player.set_optional_property("demuxer-lavf-o", "");
        let native = self.plays_natively(path);
        let Some(player) = &self.player else {
            return;
        };
        tracing::info!(
            engine = if native { "AVFoundation" } else { "libmpv" },
            "Playing a local file"
        );
        let loaded = if native {
            player
                .load_native(path, &self.store.data.player)
                .or_else(|error| {
                    tracing::warn!(%error, "Retrying local playback with libmpv");
                    player.load(&source)
                })
        } else {
            player.load(&source)
        };
        match loaded {
            Ok(()) => {
                self.begin_playback(
                    Source::Local(file.path),
                    playlist_ui::PlaybackStart {
                        resume,
                        streaming: false,
                        queued: file.queued,
                    },
                    origin,
                    window,
                    cx,
                );
            }
            Err(error) => self.open_refused(
                &requested,
                trf(
                    "Could not play this file. {0}",
                    &[&format_args!("{:#}", error)],
                ),
            ),
        }
        cx.notify();
    }

    /// Plays a network stream URL through libmpv.
    fn open_stream(
        &mut self,
        url: String,
        origin: player_ui::Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = if crate::streams::network_stream(&url).is_some() {
            crate::streams::title(&url)
        } else {
            url.clone()
        };
        self.open_titled_stream(url, title, origin, window, cx);
    }

    /// Plays `url` through libmpv without downloading it, titled `title`.
    /// Returns whether libmpv took it.
    fn open_titled_stream(
        &mut self,
        url: String,
        title: String,
        origin: player_ui::Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.open_stream_with(StreamInput::Url(url), Some(title), None, origin, window, cx)
    }

    /// Plays a queued playlist entry's stream, from its start time.
    fn open_stream_entry(
        &mut self,
        url: String,
        item: Option<&crate::queue::Item>,
        origin: player_ui::Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_stream_with(StreamInput::Url(url), None, item, origin, window, cx);
    }

    fn open_stream_with(
        &mut self,
        input: StreamInput,
        title: Option<String>,
        item: Option<&crate::queue::Item>,
        origin: player_ui::Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.quitting {
            return false;
        }
        let url = input.url();
        // Opens still on their way, local or remote, must not replace this.
        self.open_generation = self.open_generation.wrapping_add(1);
        self.up_next = None;
        let title = item
            .and_then(|item| item.entry.title.clone())
            .or(title)
            .unwrap_or_else(|| {
                if crate::streams::network_stream(url).is_some() {
                    crate::streams::title(url)
                } else {
                    url.clone()
                }
            });
        self.persist();
        let load_url = url.clone();
        let Some(player) = &self.player else {
            return false;
        };
        let _ = player.set_optional_property("demuxer-lavf-o", "");
        if url.starts_with("av://avfoundation:") {
            // Screens and most cameras offer NV12, not FFmpeg's default
            // yuv420p; 30 frames a second suits both.
            let _ = player.set_optional_property(
                "demuxer-lavf-o",
                "pixel_format=nv12,framerate=30,capture_cursor=1",
            );
        }
        let url = url.clone();
        let result = match input {
            StreamInput::Url(_) => player.load(&load_url),
            #[cfg(target_os = "macos")]
            StreamInput::Capture(_, device) => player.load_capture(&load_url, device),
        };
        let source = Source::Stream { url, title };
        let opened = match result {
            Ok(()) => {
                self.begin_playback(
                    source,
                    playlist_ui::PlaybackStart {
                        resume: item.and_then(|item| item.entry.start).unwrap_or_default(),
                        streaming: true,
                        queued: item.map(|item| item.id),
                    },
                    origin,
                    window,
                    cx,
                );
                if item.is_none() {
                    self.show_status(tr("Streaming; nothing is saved"));
                }
                true
            }
            Err(error) => {
                self.open_refused(
                    &source,
                    trf(
                        "Could not play this link. {0}",
                        &[&format_args!("{:#}", error)],
                    ),
                );
                false
            }
        };
        cx.notify();
        opened
    }

    /// Player state for a source `player.load` accepted. `origin` is what
    /// started the open.
    fn begin_playback(
        &mut self,
        source: Source,
        start: playlist_ui::PlaybackStart,
        origin: player_ui::Origin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.refresh_recent_menu(cx);
        // Another file plays at the speed from before any hold.
        self.interrupt_speed_hold(cx);
        self.seek_run.reset();
        self.thumbnails.idle_close();
        self.poster_requests.clear();
        self.poster_queue.clear();
        self.posters_dirty = true;
        if let Some(previews) = &self.previews {
            previews.idle_close();
        }
        self.pending_resume = start.resume;
        self.file_loaded = false;
        // Loading replaced libmpv's playlist, or took over the queued song.
        self.gapless_next = None;
        self.gapless_adopting = false;
        self.sdr_video = None;
        self.software_decoding = None;
        self.streaming = start.streaming;
        // Repeat, subtitle timing, and picture adjustments belong to one
        // video. Reloading the same one, as a quality switch does, keeps them.
        let same = self
            .source()
            .is_some_and(|playing| same_video(playing, &source));
        if !same {
            self.reset_video_settings(cx);
        }
        let local = source.local_path().map(PathBuf::from);
        self.set_source(Some(source));
        if let Some(path) = &local
            && !flick_tags::is_audio(path)
            && !playlist_ui::is_playlist(path)
        {
            self.library_files_restored([path]);
            self.store.data.restore_video(path);
        }
        if let Some(id) = start.queued {
            self.queue.select_id(id);
        } else if let Some(path) = &local {
            self.follow_queue(path, cx);
        } else {
            self.queue.clear();
        }
        let title = self.playing_title();
        self.library_changed(cx);
        if self.view != View::Player {
            self.entered_player = Instant::now();
        }
        self.view = View::Player;
        // The load a Try Again waits for keeps focus on its card's control.
        if !(same && self.open_state.retrying()) {
            self.focus.focus(window);
        }
        self.snapshot = PlaybackSnapshot::default();
        self.subtitles = Default::default();
        self.error = None;
        self.menu = None;
        self.opened_at = Some(Instant::now());
        self.up_next = None;
        self.was_eof = false;
        self.timeline_hover.clear();
        self.preview_requests.reset();
        if let Some(old) = self.preview_image.take() {
            let _ = window.drop_image(old);
        }
        self.frame_errors.clear();
        // A wait for this load's first picture; the load a Try Again was
        // waiting for carries that wait on.
        self.open_attempts += 1;
        let next = player_ui::Opening::new(self.open_attempts, origin);
        if self.open_state.begin(next, same) {
            self.start_open_delay(cx);
        }
        self.buffering_delay.reset();
        self.buffering_fade = crate::motion::Fade::at(0.);
        self.pointer_moved_at = Instant::now();
        self.controls_shown = true;
        self.clear_frame(window, cx);
        window.set_window_title(&format!("{title} — Flick"));
        if let Some(path) = &local {
            tracing::info!(path = %path.display(), "Opening video");
        }
    }

    /// Unloads playback and returns the acknowledgement from its owner.
    fn stop_current_playback(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<tokio::sync::oneshot::Receiver<Result<(), String>>> {
        let leaving_player = self.view == View::Player;
        self.open_generation = self.open_generation.wrapping_add(1);
        self.interrupt_speed_hold(cx);
        self.seek_run.reset();
        let stopped = self.player.as_ref().map(|player| player.stop_and_release());
        self.set_source(None);
        self.file_loaded = false;
        self.pending_resume = 0.;
        self.opened_at = None;
        self.up_next = None;
        self.was_eof = false;
        self.streaming = false;
        self.scrubbing = false;
        self.scrub_target = None;
        self.timeline_hover.clear();
        self.open_state = player_ui::OpenState::Idle;
        self.open_delay.reset();
        self.buffering_delay.reset();
        self.buffering_fade = crate::motion::Fade::at(0.);
        self.preview_requests.reset();
        if let Some(previews) = &self.previews {
            previews.idle_close();
        }
        if let Some(image) = self.preview_image.take() {
            let _ = window.drop_image(image);
        }
        self.close_pip(false, cx);
        self.clear_frame(window, cx);
        self.snapshot = PlaybackSnapshot::default();
        self.view = View::Library;
        self.menu = None;
        window.set_window_title("Flick");
        // As Back does: focus leaves the player with it, so shortcuts reach
        // the library.
        if leaving_player {
            self.focus.focus(window);
        }
        stopped
    }

    /// Turns off repeat, subtitle delay, and picture adjustments for the
    /// next video. mpv keeps them from one file to the next otherwise.
    fn reset_video_settings(&mut self, cx: &mut Context<Self>) {
        self.video_adjust = Default::default();
        self.file_rotation = 0;
        self.view360_checked = false;
        self.sub_fps = 0.;
        self.sub_sync = (None, None);
        self.stop_recording();
        // The stream was of the last file.
        // A visualization drawn for the last file would hide the next
        // file's own picture.
        self.visualization_sent.clear();
        if let Some(player) = &self.player {
            for (name, value) in [
                ("loop-file", "no"),
                ("sub-delay", "0"),
                ("sub-fps", "0"),
                ("secondary-sid", "no"),
                ("lavfi-complex", ""),
            ] {
                if let Err(error) = player.set_optional_property(name, value) {
                    tracing::debug!(%error, name, "Could not reset a playback setting");
                }
            }
        }
        self.apply_picture(cx);
    }

    /// Changes the picture adjustments and sends mpv what changed.
    fn adjust_video(
        &mut self,
        change: impl FnOnce(&mut crate::video_adjust::VideoAdjust),
        cx: &mut Context<Self>,
    ) {
        change(&mut self.video_adjust);
        self.apply_picture(cx);
        cx.notify();
    }

    /// The media information panel's rows, read by the playback worker.
    fn player_media_rows(&self) -> Vec<(&'static str, String)> {
        self.player
            .as_ref()
            .map(|player| player.media_rows())
            .unwrap_or_default()
    }

    /// Audio outputs and the one in use, read by the playback worker.
    fn player_audio_devices(&self) -> (Vec<crate::playback::AudioDevice>, String) {
        self.player
            .as_ref()
            .map(|player| player.audio_devices())
            .unwrap_or_default()
    }

    /// Floats the window while Float on Top is on, or while a video plays
    /// with Settings › Playback › Float on top while playing.
    fn float_window(&mut self, window: &mut Window) {
        let wanted = self.floating
            || (self.store.data.player.float_while_playing
                && self.view == View::Player
                && self.playing());
        if wanted == self.floated || self.float_unsupported {
            return;
        }
        match crate::window_ext::set_floating(window, wanted) {
            Ok(()) => self.floated = wanted,
            Err(error) => {
                // Unsupported here: say so once and stop asking.
                self.float_unsupported = true;
                self.floating = false;
                self.error = Some(format!("{error:#}"));
            }
        }
    }

    /// Runs media key and Now Playing commands, and shows the playing video
    /// there.
    fn follow_media_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::now_playing::RemoteCommand as R;
        let watching = self.file_loaded && (self.view == View::Player || self.pip.is_some());
        for shortcut in crate::global_keys::take() {
            if watching {
                self.shortcut(shortcut, window, cx);
            }
        }
        for command in self.now_playing.take() {
            if !watching {
                break;
            }
            match command {
                R::Play if !self.playing() => self.handle(Control::Play, window, cx),
                R::Pause if self.playing() => self.handle(Control::Play, window, cx),
                R::Play | R::Pause => {}
                R::TogglePlayPause => self.handle(Control::Play, window, cx),
                R::Next => self.shortcut(Shortcut::NextEpisode, window, cx),
                R::Previous => self.shortcut(Shortcut::PreviousEpisode, window, cx),
                R::SeekTo(seconds) => self.handle(Control::SeekTo(seconds), window, cx),
                R::SeekBy(delta) => {
                    let target = seek_target(self.snapshot.position, delta, self.snapshot.duration);
                    self.handle(Control::SeekTo(target), window, cx);
                }
            }
        }
        let info = (watching && self.source().is_some()).then(|| crate::now_playing::Info {
            title: self.playing_title(),
            duration: self.snapshot.duration,
            position: self.snapshot.position,
            speed: self.snapshot.speed,
            playing: self.playing(),
        });
        self.now_playing.update(info);
    }

    /// Sizes the window to `factor` of the video's own size, or to fit the
    /// screen with 0, as IINA's Half, Actual, and Double Size do.
    fn size_window(&mut self, factor: f32, window: &mut Window, cx: &mut Context<Self>) {
        if window.is_fullscreen() {
            self.show_status(tr("Leave fullscreen to resize the window"));
            cx.notify();
            return;
        }
        let Some(video) = self
            .player
            .as_ref()
            .and_then(|player| player.display_size())
        else {
            self.show_status(tr("Play a video to size the window to it"));
            cx.notify();
            return;
        };
        let room = window
            .display(cx)
            .map(|display| {
                let size = display.bounds().size;
                (f32::from(size.width) * 0.9, f32::from(size.height) * 0.85)
            })
            .unwrap_or((1280., 720.));
        let (width, height) = crate::window_ext::window_size(
            video,
            factor,
            window.scale_factor(),
            room,
            (760., 500.),
        );
        window.resize(gpui::size(px(width), px(height)));
        cx.notify();
    }

    /// A menu bar command. Panels open in the player, returning to it from
    /// the library while a video is loaded.
    pub(crate) fn menu_command(
        &mut self,
        command: crate::menus::Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::menus::Command as M;
        if self.quitting {
            return;
        }
        if let Some(index) = crate::menus::recent_index(command) {
            if let Some(path) = self
                .store
                .data
                .recent
                .get(index)
                .map(|file| file.path.clone())
            {
                self.persist();
                self.open(path, player_ui::Origin::Keyboard, window, cx);
            }
            return;
        }
        if command == M::OpenCapture {
            if self.palette.is_none() {
                self.toggle_palette(window, cx);
            }
            self.palette_input
                .update(cx, |input, cx| input.set_value(tr("Capture from"), cx));
            self.palette_changed(cx);
            return;
        }
        let panel = matches!(
            command,
            M::ShowQueue
                | M::VideoAdjustments
                | M::SleepTimer
                | M::Bookmarks
                | M::MediaInfo
                | M::Equalizer
                | M::AudioTracks
                | M::SubtitleTracks
        );
        if panel && self.view != View::Player && self.source().is_some() {
            self.entered_player = Instant::now();
            self.view = View::Player;
        }
        let control = match command {
            M::OpenVideo => Control::Open,
            M::AddVideos => Control::AddVideos,
            M::AddFolder => Control::AddFolder,
            M::PasteLink => return,
            M::PlayPause => Control::Play,
            M::SeekBack => Control::Back,
            M::SeekForward => Control::Forward,
            M::Slower => Control::Shortcut(Shortcut::SpeedDown),
            M::Faster => Control::Shortcut(Shortcut::SpeedUp),
            M::NormalSpeed => Control::Shortcut(Shortcut::SpeedReset),
            M::PreviousChapter => Control::Shortcut(Shortcut::PreviousChapter),
            M::NextChapter => Control::Shortcut(Shortcut::NextChapter),
            M::PreviousVideo => Control::Shortcut(Shortcut::PreviousEpisode),
            M::NextVideo => Control::Shortcut(Shortcut::NextEpisode),
            M::Repeat => Control::Shortcut(Shortcut::LoopFile),
            M::AbLoop => Control::Shortcut(Shortcut::LoopAb),
            M::ShowQueue => Control::Queue,
            M::Fullscreen => Control::Fullscreen,
            M::PictureInPicture => Control::Pip,
            M::FloatOnTop => Control::FloatOnTop,
            M::HalfSize => Control::WindowSize(0.5),
            M::ActualSize => Control::WindowSize(1.),
            M::DoubleSize => Control::WindowSize(2.),
            M::FitToScreen => Control::WindowSize(0.),
            M::VideoAdjustments => Control::Video,
            M::Record => Control::Record,
            M::SleepTimer => Control::SleepTimer,
            M::Bookmarks => Control::Bookmarks,
            M::AddBookmark => Control::AddBookmark,
            // Handled above.
            M::OpenCapture
            | M::OpenRecent0
            | M::OpenRecent1
            | M::OpenRecent2
            | M::OpenRecent3
            | M::OpenRecent4
            | M::OpenRecent5
            | M::OpenRecent6
            | M::OpenRecent7
            | M::OpenRecent8
            | M::OpenRecent9 => return,
            M::Screenshot => Control::Shortcut(Shortcut::Screenshot),
            M::CopyFrame => Control::Shortcut(Shortcut::CopyScreenshot),
            M::MediaInfo => Control::Info,
            M::PreviousFrame => Control::Shortcut(Shortcut::FrameBack),
            M::NextFrame => Control::Shortcut(Shortcut::FrameForward),
            M::Mute => Control::Mute,
            M::VolumeUp => Control::Louder,
            M::VolumeDown => Control::Quieter,
            M::AudioEarlier => Control::Shortcut(Shortcut::AudioDelayDown),
            M::AudioLater => Control::Shortcut(Shortcut::AudioDelayUp),
            M::LoadAudio => Control::AudioFile,
            M::Equalizer => Control::Equalizer,
            M::AudioTracks | M::SubtitleTracks => Control::Tracks,
            M::LoadSubtitles => Control::Subtitle,
            M::SubtitlesEarlier => Control::Shortcut(Shortcut::SubtitleDelayDown),
            M::SubtitlesLater => Control::Shortcut(Shortcut::SubtitleDelayUp),
            M::Settings => return self.show_page(Page::Settings, window, cx),
            M::OpenUrl | M::GoToTime => {
                if self.palette.is_none() {
                    self.toggle_palette(window, cx);
                }
                self.show_status(if command == M::GoToTime {
                    tr("Type a time, such as 12:34")
                } else {
                    tr("Paste a network stream URL to play it")
                });
                return;
            }
            M::KeyboardShortcuts if self.view != View::Player => {
                return self.show_page(Page::Shortcuts, window, cx);
            }
            M::KeyboardShortcuts => Control::Keys,
        };
        self.handle(control, window, cx);
    }

    fn set_player(
        &mut self,
        change: impl FnOnce(&mut crate::player_prefs::PlayerPreferences),
        cx: &mut Context<Self>,
    ) {
        change(&mut self.store.data.player);
        self.store.data.player.sanitize();
        self.persist();
        self.apply_player_preferences(cx);
    }

    /// The aspect ratio, deinterlacing, and picture filters for the playing
    /// video, including the file's rotation and the filters from Settings.
    fn picture_properties(&self) -> Vec<(&'static str, String)> {
        let preferences = &self.store.data.player;
        let gpu = self
            .player
            .as_ref()
            .is_some_and(|player| player.gpu_presentation());
        let size = self
            .snapshot
            .tracks
            .iter()
            .find(|track| track.kind == "video" && track.selected)
            .map(|track| (track.width, track.height))
            .filter(|(width, height)| *width > 0 && *height > 0);
        let area = self.video_bounds.get().size;
        let target = crate::video_adjust::Target {
            gpu,
            file_rotation: self.file_rotation,
            size,
            // Rounded, so a resize resends it only when the shape changes.
            area_aspect: (f32::from(area.height) > 0.)
                .then(|| (f32::from(area.width) / f32::from(area.height) * 100.).round() / 100.),
            software_decoding: self.software_decoding == Some(true),
        };
        let shader_list = self.video_adjust.shaders();
        // libmpv's single-pass renderer draws straight to the screen, with
        // no intermediate passes: about half the GPU time and less CPU.
        // It has no tone mapping, gamut mapping, user shaders, or fine
        // scalers, so HDR, BT.2020, effects, and high quality keep the
        // full pipeline.
        let single_pass = !preferences.high_quality_video
            && self.sdr_video == Some(true)
            && shader_list.is_empty()
            && !self
                .video_adjust
                .effect(crate::video_adjust::Effect::Deband);
        let shaders = gpu.then(|| {
            [
                ("glsl-shaders", shader_files(&shader_list)),
                (
                    "gpu-dumb-mode",
                    if single_pass { "yes" } else { "auto" }.to_owned(),
                ),
            ]
        });
        self.video_adjust
            .properties(target)
            .into_iter()
            .chain(shaders.into_iter().flatten())
            .collect()
    }

    /// Learns from libmpv's color facts whether the video is standard
    /// dynamic range, which lets it draw in one pass, and whether it
    /// decodes in software, which moves automatic deinterlacing to frames
    /// in memory; see `picture_properties`.
    fn follow_video_color(&mut self, cx: &mut Context<Self>) {
        if self.sdr_video.is_some() {
            return;
        }
        let Some(player) = &self.player else {
            return;
        };
        let rows = player.media_rows();
        let row = |wanted: &str| {
            rows.iter()
                .find(|(name, _)| *name == wanted)
                .map(|(_, value)| value.as_str())
        };
        let Some(sdr) = row("Color").map(standard_range) else {
            return;
        };
        self.sdr_video = Some(sdr);
        // Color facts come with the first decoded frame, by when libmpv has
        // settled on its decoder.
        self.software_decoding = row("Decoder").map(|decoder| decoder == "Software");
        self.apply_picture(cx);
    }

    /// Turns the 360° view on for a video that is a 2:1 panorama named as
    /// 360°, the way such videos are published; the Video panel turns it
    /// on or off for any other. libmpv doesn't report spherical metadata.
    fn detect_view360(&mut self, cx: &mut Context<Self>) {
        if self.view360_checked {
            return;
        }
        let Some((width, height)) = self
            .snapshot
            .tracks
            .iter()
            .find(|track| track.kind == "video" && track.selected && !track.albumart)
            .map(|track| (track.width, track.height))
            .filter(|(width, height)| *width > 0 && *height > 0)
        else {
            return;
        };
        self.view360_checked = true;
        let title = self
            .source()
            .map(Source::title)
            .unwrap_or_default()
            .to_lowercase();
        let named = ["360", "vr", "equirect", "spherical"]
            .iter()
            .any(|word| title.contains(word));
        if width == height * 2 && named && self.video_adjust.view360.is_none() {
            self.adjust_video(|v| v.toggle_view360(), cx);
            self.show_status(tr("360° video: drag to look around"));
        }
    }

    /// Draws the chosen visualization for a file with sound but no
    /// picture of its own, cover art aside, as VLC does; the cover art
    /// otherwise. Sent only when it changes, since libmpv rebuilds its
    /// decoders for a new `lavfi-complex`.
    fn apply_visualization(&mut self, cx: &mut Context<Self>) {
        let tracks = &self.snapshot.tracks;
        let has_audio = tracks.iter().any(|track| track.kind == "audio");
        let has_picture = tracks
            .iter()
            .any(|track| track.kind == "video" && !track.albumart);
        let wanted = if has_audio && !has_picture {
            self.store
                .data
                .player
                .visualization
                .graph()
                .unwrap_or_default()
        } else {
            String::new()
        };
        if wanted != self.visualization_sent {
            self.visualization_sent = wanted.clone();
            self.property("lavfi-complex", &wanted, cx);
        }
    }

    /// Sends mpv the picture and filter properties that changed.
    fn apply_picture(&mut self, cx: &mut Context<Self>) {
        // Flick lays out AVPlayer's picture and applies Core Image filters.
        // libmpv gets the same adjustments for a possible handover.
        if let Some(player) = &self.player {
            player.set_native_picture(
                self.video_adjust.geometry(),
                self.video_adjust.layer_filters(),
            );
        }
        let wanted = self.picture_properties();
        for (name, value) in &wanted {
            if !self.picture_sent.contains(&(*name, value.clone())) {
                self.apply_property(name, value, true, cx);
            }
        }
        self.picture_sent = wanted;
    }

    /// Applies Settings › Player and Advanced: the volume ceiling,
    /// ReplayGain, the audio output, filters, and extra mpv options.
    fn apply_player_preferences(&mut self, cx: &mut Context<Self>) {
        if let Some(player) = &self.player {
            let preferences = &self.store.data.player;
            let audio = (
                preferences.audio_filter_chain(),
                preferences.native_audio_effects(),
            );
            if self.audio_sent.as_ref() != Some(&audio) {
                match player.set_audio_filters(&audio.0, audio.1) {
                    Ok(()) => self.audio_sent = Some(audio),
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
            for (name, value) in preferences.properties() {
                if let Err(error) = player.set_optional_property(name, &value) {
                    tracing::debug!(%error, name, "Player preference not supported by this libmpv");
                }
            }
            crate::global_keys::set_enabled(preferences.global_keys);
        }
        self.apply_audio_output(cx);
        self.apply_picture(cx);
        cx.notify();
    }

    /// Switches mpv's audio output for Spatial Audio, reloading it so the
    /// change takes effect now.
    fn apply_audio_output(&mut self, cx: &mut Context<Self>) {
        let wanted = self.store.data.player.audio_output();
        if wanted == self.audio_output {
            return;
        }
        let previous = std::mem::replace(&mut self.audio_output, wanted);
        let Some(player) = &self.player else {
            return;
        };
        // Back to mpv's own choice, or the null output tests ask for.
        let value = wanted.unwrap_or_else(|| {
            if std::env::var("FLICK_AUDIO").as_deref() == Ok("null") {
                "null"
            } else {
                ""
            }
        });
        if let Err(error) = player.set_optional_property("ao", value) {
            tracing::debug!(%error, "Audio output not supported by this libmpv");
            self.audio_output = previous;
            return;
        }
        let _ = player.command(&["ao-reload"]);
        cx.notify();
    }

    /// Saves the frame on screen at the video's own size, with subtitles
    /// unless Settings say otherwise, to the screenshot folder, or copies it
    /// as a PNG. Folders are made and files read off the UI thread.
    fn screenshot(&mut self, shot: Shot, cx: &mut Context<Self>) {
        let clipboard = shot != Shot::Save;
        let preferences = &self.store.data.player;
        let folder = if clipboard {
            Some(std::env::temp_dir().join("flick-screenshots"))
        } else {
            preferences
                .screenshot_folder
                .clone()
                .or_else(crate::screenshot::folder)
        };
        let Some(folder) = folder else {
            self.error =
                Some(tr("There is no Pictures or home folder to save screenshots in.").into());
            return;
        };
        let extension = if clipboard {
            "png"
        } else {
            preferences.screenshot_format.extension()
        };
        let mode = if preferences.screenshot_subtitles {
            "subtitles"
        } else {
            "video"
        };
        // A file name's extension is not part of the title.
        let title = match self.source() {
            Some(Source::Local(path)) => path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default(),
            Some(source) => source.title(),
            None => return,
        };
        let position = self.snapshot.position;
        let generation = self.open_generation;
        cx.spawn(async move |this, cx| {
            let background = cx.background_executor().clone();
            let saved = background
                .spawn(async move {
                    std::fs::create_dir_all(&folder).map_err(|error| {
                        trf("Could not create {0}: {1}", &[&folder.display(), &error])
                    })?;
                    let path = crate::screenshot::path(&folder, &title, position, extension, |p| {
                        p.exists()
                    });
                    path.to_str().map(str::to_owned).ok_or_else(|| {
                        tr("The screenshot folder's path contains unsupported characters.")
                            .to_owned()
                    })
                })
                .await;
            let path = match saved {
                Ok(path) => path,
                Err(error) => {
                    let _ = this.update(cx, |this, cx| {
                        this.error = Some(error);
                        cx.notify();
                    });
                    return;
                }
            };
            let sent = this
                .update(cx, |this, cx| {
                    if generation != this.open_generation {
                        return false;
                    }
                    this.command(&["screenshot-to-file", &path, mode], cx);
                    if !clipboard {
                        // "Pictures/Flick/Sintel at 12.34.png"
                        let shown = std::path::Path::new(&path)
                            .iter()
                            .rev()
                            .take(3)
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .collect::<PathBuf>();
                        this.show_status_for(
                            trf("Saved {0}", &[&shown.display()]),
                            Duration::from_secs(3),
                        );
                    }
                    true
                })
                .unwrap_or(false);
            if !clipboard || !sent {
                return;
            }
            // libmpv writes the file after the command returns; wait for a
            // whole PNG, then copy it, or its text, and remove the file.
            let mut bytes = None;
            for _ in 0..100 {
                background.timer(Duration::from_millis(50)).await;
                let file = path.clone();
                let read = background
                    .spawn(async move { std::fs::read(&file).ok() })
                    .await;
                if let Some(read) = read.filter(|read| crate::screenshot::complete_png(read)) {
                    bytes = Some(read);
                    break;
                }
            }
            let file = std::path::PathBuf::from(&path);
            background
                .spawn(async move {
                    let _ = std::fs::remove_file(file);
                })
                .detach();
            let _ = this.update(cx, |this, cx| {
                match bytes {
                    None => this.error = Some(tr("The frame could not be copied.").into()),
                    Some(bytes) => {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_image(
                            &gpui::Image::from_bytes(gpui::ImageFormat::Png, bytes),
                        ));
                        this.show_status(tr("Copied the frame"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Scrolling on the video: up and down change the volume, left and right
    /// seek, one percent or second for every few pixels, as in IINA.
    fn scroll_video(&mut self, event: &gpui::ScrollWheelEvent, cx: &mut Context<Self>) {
        if self.source().is_none() || !self.file_loaded || self.pip.is_some() {
            return;
        }
        let delta = event.delta.pixel_delta(px(crate::model::SCROLL_LINE));
        let (x, y) = (f32::from(delta.x), f32::from(delta.y));
        let horizontal = x.abs() > y.abs();
        if horizontal != self.scroll_pending.0
            || matches!(event.touch_phase, gpui::TouchPhase::Started)
        {
            self.scroll_pending = (horizontal, 0.);
        }
        let (units, rest) =
            crate::model::scroll_units(self.scroll_pending.1, if horizontal { x } else { y });
        self.scroll_pending.1 = rest;
        if units == 0 {
            return;
        }
        if horizontal {
            // Content moving left reveals what comes later.
            let target = seek_target(
                self.snapshot.position,
                -f64::from(units),
                self.snapshot.duration,
            );
            let flags = self.store.data.player.seek_flags();
            self.command(&["seek", &target.to_string(), flags], cx);
            self.snapshot.position = target;
            self.show_status(format!(
                "{} / {}",
                format_time(target),
                format_time(self.snapshot.duration)
            ));
        } else {
            let max = self.playback_volume_limit();
            let volume = (self.snapshot.volume + f64::from(units)).clamp(0., max);
            self.property("volume", &volume.to_string(), cx);
            self.show_volume_status(crate::player_input::volume_message(
                volume,
                self.snapshot.muted,
            ));
        }
    }

    fn incomplete_torrent_file(&self, _path: &std::path::Path) -> Option<(String, usize)> {
        None
    }

    /// Whether a text field has keyboard focus, so typing must reach it.
    fn text_focused(&self, window: &Window, cx: &Context<Self>) -> bool {
        [&self.search_input, &self.palette_input]
        .into_iter()
        .chain(self.preference_fields.all())
        .any(|input| input.read(cx).focused(window))
    }

    /// Whether a video double-click should toggle fullscreen.
    fn accepts_video_double_click(&self) -> bool {
        self.entered_player.elapsed() >= DOUBLE_CLICK_GRACE
    }

    /// Waiting for data: mpv's cache says so, or a torrent stream that
    /// should be playing has not advanced for a second.
    fn buffering(&self) -> bool {
        self.snapshot.buffering
            || (self.streaming
                && self.file_loaded
                && self.playing()
                && self.position_moved.1.elapsed() > Duration::from_secs(1))
    }

    fn playing(&self) -> bool {
        self.source().is_some() && !self.snapshot.paused && !self.snapshot.eof
    }

    /// Player controls hide while video plays and the pointer is still,
    /// unless a screen reader is on, whose users move among them.
    fn controls_wanted(&mut self) -> bool {
        self.view != View::Player
            || !self.file_loaded
            || !self.playing()
            || !self.store.data.appearance.autohide_controls
            || self.announcer.listening()
            || self.menu.is_some()
            || self.scrubbing
            || self.changing_volume
            || (self.keyboard_nav && self.control_has_focus())
            || self.pointer_moved_at.elapsed() < CONTROLS_TIMEOUT
    }

    /// Admit a bounded backlog when idle; never rescan the library per frame.
    fn update_posters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let invalidations = self.thumbnails.take_cache_invalidations();
        if invalidations.rescan_required {
            self.reconcile_library_files();
        }
        if !invalidations.paths.is_empty() {
            let evicted: HashSet<_> = invalidations.paths.into_iter().collect();
            for poster in &evicted {
                self.evict_library_poster(poster, window, cx);
            }
            for video in &mut self.store.data.library {
                if video
                    .poster
                    .as_ref()
                    .is_some_and(|poster| evicted.contains(poster))
                {
                    video.poster = None;
                    self.poster_requests.remove(&video.path);
                    self.posters_dirty = true;
                }
            }
            let mut covers_evicted = false;
            for song in &mut self.store.data.music {
                if song
                    .poster
                    .as_ref()
                    .is_some_and(|poster| evicted.contains(poster))
                {
                    song.poster = None;
                    covers_evicted = true;
                }
            }
            if covers_evicted {
                self.rebuild_music();
                self.posters_unsaved = true;
            }
            self.store.data.invalidate_metadata();
            self.library_ui_state.invalidate();
            cx.notify();
        }
        let mut changed = false;
        for poster in self.thumbnails.drain().collect::<Vec<_>>() {
            let Some(video) = self
                .store
                .data
                .library
                .iter_mut()
                .find(|v| v.path == poster.video)
            else {
                continue;
            };
            match poster.result {
                Ok((image, details)) => {
                    video.poster = Some(image);
                    video.duration = details.duration;
                    video.width = details.width;
                    video.height = details.height;
                    changed = true;
                }
                Err(error) => tracing::debug!(path = %poster.video.display(), %error, "No poster"),
            }
        }
        if changed {
            self.store.data.invalidate_metadata();
            self.library_ui_state.invalidate();
            self.posters_unsaved = true;
            cx.notify();
        }
        if self.posters_unsaved && self.last_saved.elapsed() > Duration::from_secs(2) {
            self.posters_unsaved = false;
            self.persist();
        }
        if self.view == View::Player || (self.playing() && self.pip.is_some()) {
            return;
        }
        if self
            .library_ui_state
            .visible_posters_changed(&self.poster_viewport)
        {
            let visible = self.library_ui_state.visible_poster_paths();
            for path in self.poster_viewport.difference(&visible) {
                self.thumbnails.cancel(path);
                self.poster_requests.remove(path);
            }
            self.poster_viewport = visible;
            self.posters_dirty = true;
        }
        if self.posters_dirty {
            // Offscreen work must not feed an eviction/regeneration loop once
            // the library is larger than the disk poster quota.
            self.poster_queue =
                visible_poster_candidates(&self.store.data, &self.poster_viewport, |path| {
                    self.poster_requests.contains(path)
                        || self.incomplete_files.contains(path)
                        || self.library_file_unavailable(path)
                });
            self.posters_dirty = false;
        }
        while let Some(path) = self.poster_queue.front() {
            if !self.thumbnails.try_request(path.clone()) {
                break;
            }
            self.poster_requests.insert(path.clone());
            self.poster_queue.pop_front();
        }
    }

    /// Shows the frame under the pointer while hovering the timeline.
    fn hover_timeline(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let bounds = self.timeline.get();
        let duration = self.snapshot.duration;
        // Previews decode the local file; remote videos have none.
        let Some(path) = self.path.clone() else {
            return;
        };
        if self.streaming || self.incomplete_files.contains(&path) {
            return;
        }
        if duration <= 0. || bounds.size.width <= px(0.) {
            return;
        }
        let fraction =
            (f32::from(x - bounds.origin.x) / f32::from(bounds.size.width)).clamp(0., 1.);
        let time = f64::from(fraction) * duration;
        self.timeline_hover.point(fraction, time, bounds);
        self.request_preview(time);
        cx.notify();
    }

    /// Asks for the frame at `time` for the timeline preview, unless the
    /// last request was for the same spot (about a pixel's worth of time).
    pub(super) fn request_preview(&mut self, time: f64) {
        let Some(path) = self.path.clone() else {
            return;
        };
        if self.streaming || self.incomplete_files.contains(&path) {
            return;
        }
        let step = player_ui::preview_step(self.snapshot.duration, self.timeline.get().size.width);
        if let Some(generation) = self.preview_requests.ask(time, step) {
            self.previews
                .get_or_insert_with(crate::thumbnails::Previews::start)
                .request(crate::thumbnails::PreviewRequest {
                    video: path,
                    time,
                    generation,
                });
        }
    }

    /// Cancels the timeline preview being decoded. The same spot decodes
    /// again next time, and a late answer is dropped.
    pub(super) fn cancel_preview(&mut self) {
        if let Some(previews) = &self.previews {
            previews.cancel();
        }
        self.preview_requests.cancel();
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Duration {
        if self.quitting {
            return Duration::from_millis(500);
        }
        self.poll_library_files(window, cx);
        let streams =
            std::mem::take(&mut *STREAM_REQUESTS.lock().unwrap_or_else(|e| e.into_inner()));
        if let Some(url) = streams.into_iter().last() {
            self.open_stream(url, player_ui::Origin::Pointer, window, cx);
        }
        let requested =
            std::mem::take(&mut *OPEN_REQUESTS.lock().unwrap_or_else(|e| e.into_inner()));
        let mut requested = requested.into_iter();
        if let Some(first) = requested.next() {
            // Open the first; add the rest to the library.
            self.import_paths(requested.collect(), window, cx);
            self.open(first, player_ui::Origin::Pointer, window, cx);
        }
        self.update_posters(window, cx);
        // A preview for another video, from before it opened, is dropped.
        if let Some(preview) = self.previews.as_ref().and_then(|p| p.latest())
            && self
                .preview_requests
                .answer(preview.generation, preview.time)
            && let Some(buffer) = image::RgbaImage::from_raw(
                preview.frame.width,
                preview.frame.height,
                preview.frame.pixels,
            )
        {
            let next = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
            if let Some(old) = self.preview_image.replace(next) {
                let _ = window.drop_image(old);
            }
            cx.notify();
        }
        if self
            .status
            .as_ref()
            .is_some_and(|(_, shown)| shown.elapsed() >= self.status_for)
        {
            self.status = None;
            cx.notify();
        }
        // A hold lasts only while its video plays here; a reload or the
        // library ends it even if nothing else did.
        if self.speed_hold.holding() && (self.view != View::Player || !self.file_loaded) {
            self.interrupt_speed_hold(cx);
        }
        let shown = self.controls_wanted();
        if shown != self.controls_shown {
            self.set_controls_shown(shown);
            cx.notify();
        }
        self.follow_controls(cx.theme().reduce_motion);
        let height = f32::from(self.video_bounds.get().size.height);
        let base = self.store.data.appearance.subtitles.position;
        // Subtitles stay lifted until the controls have finished fading out,
        // so they never sit under a fading bar.
        let lifted = self.controls_shown || self.controls_fade.visible();
        let subtitle_position = if self.view == View::Player && lifted && height > 0. {
            let covered = player_ui::controls_height(self.controls_style(cx)) + 8.;
            (((1. - covered / height) * 100.).clamp(50., 100.).round() as u32).min(base)
        } else {
            base
        };
        if subtitle_position != self.subtitle_position
            && let Some(player) = &self.player
            && player
                .set_property("sub-pos", &subtitle_position.to_string())
                .is_ok()
        {
            self.subtitle_position = subtitle_position;
        }
        let Some(player) = &self.player else {
            return Duration::from_millis(500);
        };
        let mut changed = false;
        let mut errors = Vec::new();
        let mut ended = None;
        let mut advanced = None;
        let mut loaded_now = false;
        // Once a remote file has loaded or failed, libmpv no longer needs
        // the token for new requests.
        for event in player.poll_events() {
            changed = true;
            match event {
                PlayerEvent::FileLoaded => {
                    self.file_loaded = true;
                    if self.pending_resume > 0. {
                        if let Err(error) = player.command(&[
                            "seek",
                            &self.pending_resume.to_string(),
                            "absolute+exact",
                        ]) {
                            tracing::warn!(%error, "Could not restore playback position");
                        }
                        self.pending_resume = 0.;
                    }
                    loaded_now = true;
                }
                PlayerEvent::EndFile(reason) => ended = Some(reason),
                PlayerEvent::Advanced(source) => advanced = Some(source),
                PlayerEvent::OperationCompleted { .. } => {}
                PlayerEvent::Error(error) => errors.push((error, false)),
                PlayerEvent::Failed(error) => {
                    let error = match error.strip_prefix("Playback failed: ") {
                        Some(detail) => trf("Playback failed: {0}", &[&detail]),
                        None => error,
                    };
                    errors.push((error, true));
                }
            }
        }
        let clip_end = self.queue.playing().and_then(|item| item.entry.end);
        if self.last_snapshot.elapsed() >= Duration::from_millis(200)
            || changed
            || clip_end.is_some()
        {
            let mut next = player.snapshot();
            // The decoder may land on an earlier keyframe during a drag. Keep
            // the thumb at the pointer until release sends the exact seek.
            if self.scrubbing
                && let Some(target) = self.scrub_target
            {
                next.position = target;
            }
            // The position is drawn only on the controls and in panels, so
            // with both hidden a playing video's interface stays as it is:
            // the video itself is on its own layer (see `gpu_present`), and
            // GPUI need not lay out and paint the window five times a second.
            let position_shown = self.view == View::Player
                && (self.controls_fade.visible() || self.menu.is_some() || self.scrubbing);
            changed |= (position_shown && (self.snapshot.position - next.position).abs() > 0.01)
                || self.snapshot.paused != next.paused
                || self.snapshot.duration != next.duration;
            if (next.position - self.position_moved.0).abs() > 0.01 || next.paused {
                self.position_moved = (next.position, Instant::now());
            }
            self.snapshot = next;
            self.last_snapshot = Instant::now();
        }
        // The display stays awake while a video plays, here or in picture
        // in picture, and may sleep once it pauses or ends.
        let watching = self.file_loaded && (self.view == View::Player || self.pip.is_some());
        self.awake.set(watching && self.playing());
        let pip_target = self.pip_target(cx);
        if self.pip.is_some() && pip_target.is_none() {
            // The window was closed some other way.
            self.pip = None;
            if let Some(native) = &self.native_video {
                native.attach(window);
            }
            changed = true;
        }
        // Frames arrive from the render thread; see `present`.
        let target = if self.file_loaded && (self.view == View::Player || pip_target.is_some()) {
            let bounds = self.video_bounds.get();
            let width = f32::from(bounds.size.width).max(1.);
            let height = f32::from(bounds.size.height).max(1.);
            pip_target.unwrap_or_else(|| {
                flick_core::presentation::target_size(width, height, window.scale_factor())
            })
        } else {
            (0, 0)
        };
        player.set_render_target(target.0, target.1);
        // A phone video's rotation metadata, turned by a filter once its
        // tracks are known.
        let rotation = self
            .snapshot
            .tracks
            .iter()
            .find(|track| track.kind == "video" && track.selected)
            .map_or(0, |track| track.rotation);
        if self.file_loaded && rotation != self.file_rotation {
            self.file_rotation = rotation;
            self.apply_picture(cx);
        }
        if self.file_loaded && !self.launch_applied {
            self.launch_applied = true;
            self.apply_launch(window, cx);
        }
        if self.file_loaded {
            self.follow_video_color(cx);
            self.follow_overlays_on_video(target, cx);
            self.apply_visualization(cx);
            self.detect_view360(cx);
            if self.video_adjust.view360.is_some() {
                // The window's shape, after a resize.
                self.apply_picture(cx);
            }
        }
        if loaded_now {
            self.finish_native_handover(cx);
        }
        self.refresh_subtitles(cx);
        self.follow_native_engine(window, cx);
        if let Some(source) = advanced {
            self.gapless_advanced(source, window, cx);
        }
        self.follow_gapless();
        for (reason, fatal) in errors {
            self.playback_error(reason, fatal);
        }
        changed |= self.follow_open_and_buffering(cx);
        // After the audio-only check, so a file that plays sound ends as
        // played, not as a failed open.
        if let Some(reason) = ended {
            self.playback_ended(reason);
        }
        self.follow_media_keys(window, cx);
        changed |= self.follow_announcements();
        self.float_window(window);
        let at_clip_end = clip_end.is_some_and(|end| self.snapshot.position >= end);
        let ended = self.file_loaded && (self.snapshot.eof || at_clip_end);
        let just_ended = ended && !self.was_eof;
        if self.follow_sleep_timer(just_ended, cx) {
            self.was_eof |= ended;
            changed = true;
        } else if just_ended {
            self.was_eof = true;
            if self.queue.continuous || self.path.as_deref().is_some_and(flick_tags::is_audio) {
                if (self.view == View::Player || self.pip.is_some())
                    && let Some(next) = self.queue.next()
                {
                    self.open_queue_item(next, player_ui::Origin::Pointer, window, cx);
                    return Duration::from_millis(16);
                }
                if at_clip_end && !self.snapshot.eof {
                    self.property("pause", "yes", cx);
                }
            } else if self.store.data.appearance.autoplay_next {
                self.up_next = self.next_video().map(|path| (path, Instant::now()));
                changed |= self.up_next.is_some();
            }
        } else if !ended {
            self.was_eof = false;
            if self.up_next.take().is_some() {
                changed = true;
            }
        }
        if let Some((path, started)) = &self.up_next
            && started.elapsed() >= UP_NEXT_DELAY
            && self.view == View::Player
        {
            let path = path.clone();
            self.open(path, player_ui::Origin::Pointer, window, cx);
            return Duration::from_millis(16);
        }
        if self.up_next.is_some() {
            // Refresh the countdown text.
            changed = true;
        }
        if self.playing()
            && (self.view == View::Player || self.pip.is_some())
            && self.last_saved.elapsed() > Duration::from_secs(5)
            && self
                .saved_position
                .as_ref()
                .is_none_or(|(_, position, _)| (self.snapshot.position - *position).abs() >= 1.)
        {
            self.persist();
        }
        if let Some(error) = self.store.take_save_error() {
            self.error = Some(trf("Could not save viewing preferences: {0}", &[&error]));
            changed = true;
        }
        if changed {
            cx.notify();
        }
        // Frames no longer depend on this poll; it only follows playback
        // state, controls, and the timeline.
        if self.playing() || self.open_delay.pending() || self.buffering_delay.pending() {
            Duration::from_millis(50)
        } else if self.view == View::Player {
            Duration::from_millis(150)
        } else {
            Duration::from_millis(500)
        }
    }

    pub(super) fn playback_volume_limit(&self) -> f64 {
        f64::from(self.store.data.player.max_volume)
    }

    fn command(&mut self, args: &[&str], cx: &mut Context<Self>) {
        if moves_playback(args) {
            self.seek_run.reset();
        }
        if self.quitting {
            return;
        }
        if let Some(player) = &self.player {
            if let Err(error) = player.command(args) {
                self.error = Some(error.to_string());
            }
            self.snapshot = player.snapshot();
        }
        self.refresh_subtitles(cx);
        cx.notify();
    }

    fn property(&mut self, name: &str, value: &str, cx: &mut Context<Self>) {
        self.apply_property(name, value, false, cx);
    }

    fn apply_property(&mut self, name: &str, value: &str, picture: bool, cx: &mut Context<Self>) {
        if self.quitting {
            return;
        }
        if let Some(player) = &self.player {
            let result = if picture {
                player.set_picture_property(name, value)
            } else {
                player.set_property(name, value)
            };
            if let Err(error) = result {
                self.error = Some(error.to_string());
            }
            self.snapshot = player.snapshot();
        }
        self.refresh_subtitles(cx);
        cx.notify();
    }

    fn pick(&mut self, kind: Pick, window: &Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                match kind {
                    Pick::Video => tr("Open media or playlist"),
                    Pick::Subtitles => tr("Load subtitles"),
                    Pick::Audio => tr("Load audio track"),
                }
                .into(),
            ),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = receiver.await;
            let _ = this.update_in(cx, |this, window, cx| {
                match result {
                    Ok(Ok(Some(paths))) => if let Some(path) = paths.into_iter().next() {
                        match kind {
                            Pick::Video => this.open(path, player_ui::Origin::Pointer, window, cx),
                            Pick::Subtitles => if let Some(s) = path.to_str() { this.command(&["sub-add", s, "select"], cx); },
                            Pick::Audio => if let Some(s) = path.to_str() { this.command(&["audio-add", s, "select"], cx); },
                        }
                    },
                    Ok(Ok(None)) => {},
                    _ => { this.error = Some(tr("The file picker could not open. Drop a file into Flick or launch it with a file path.").into()); cx.notify(); }
                }
            });
        }).detach();
    }

    fn show_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        tracing::debug!(?page, "Showing a library page");
        if self.view == View::Player {
            self.handle(Control::Library, window, cx);
        }
        if page == Page::Shows {
            self.selected_show = None;
        }
        self.set_page(page);
        self.search_menu = false;
        self.close_menus();
        cx.notify();
    }

    fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view == View::Player {
            self.handle(Control::Library, window, cx);
        }
        // macOS and Windows show search on every page; GNOME only on these.
        if cx.theme().style == crate::theme::Style::Gnome
            && !matches!(self.page, Page::Home | Page::Videos | Page::Music)
        {
            self.set_page(Page::Home);
        }
        self.search_menu = self.page != Page::Music && !self.query.trim().is_empty();
        self.search_open = true;
        self.search_input.focus_handle(cx).focus(window);
        cx.notify();
    }

    fn handle(&mut self, control: Control, window: &mut Window, cx: &mut Context<Self>) {
        if self.quitting {
            return;
        }
        match control {
            Control::Library => {
                self.interrupt_speed_hold(cx);
                self.open_generation = self.open_generation.wrapping_add(1);
                self.back_started = Some(Instant::now());
                self.view = View::Library;
                self.up_next = None;
                self.timeline_hover.clear();
                // Picture in picture keeps showing the video, its buffering
                // pill included. Otherwise going back abandons a wait; see
                // `OpenState::leave`.
                self.open_state.leave(self.pip.is_some());
                if self.pip.is_none() {
                    self.open_delay.reset();
                    self.buffering_delay.reset();
                    self.buffering_fade = crate::motion::Fade::at(0.);
                }
                self.scrubbing = false;
                self.scrub_target = None;
                self.preview_requests.reset();
                if let Some(previews) = &self.previews {
                    previews.idle_close();
                }
                if let Some(image) = self.preview_image.take() {
                    let _ = window.drop_image(image);
                }
                self.persist();
                // Picture in picture keeps playing while the library is used.
                if self.pip.is_none() {
                    self.property("pause", "yes", cx);
                    if let Some(player) = &self.player {
                        player.set_render_target(0, 0);
                    }
                    self.clear_frame(window, cx);
                }
                self.view = View::Library;
                self.menu = None;
                self.posters_dirty = true;
                window.set_window_title("Flick");
                self.focus.focus(window);
                cx.notify();
            }
            Control::AddVideos => self.pick_library(false, false, window, cx),
            Control::AddFolder => self.pick_library(true, false, window, cx),
            Control::Open => self.pick(Pick::Video, window, cx),
            Control::Subtitle => self.pick(Pick::Subtitles, window, cx),
            Control::AudioFile => self.pick(Pick::Audio, window, cx),
            Control::Play if self.source().is_some() => {
                if (self.snapshot.eof || self.was_eof)
                    && let Some(index) = self.queue.current()
                    && self.queue.items()[index].entry.start.is_some()
                {
                    self.open_queue_item(index, player_ui::Origin::Keyboard, window, cx);
                } else if self.snapshot.eof {
                    self.command(&["seek", "0", "absolute+exact"], cx);
                    self.property("pause", "no", cx);
                } else {
                    self.command(&["cycle", "pause"], cx);
                }
                self.pointer_moved_at = Instant::now();
            }
            Control::Back | Control::Forward | Control::SeekBy(_) if self.source().is_some() => {
                let step = f64::from(self.store.data.player.seek_step);
                let delta = match control {
                    Control::Back => -step,
                    Control::SeekBy(delta) => delta,
                    _ => step,
                };
                // Quick presses build on where the last one was going, since
                // libmpv reports the new position only once a seek lands.
                // Taken out while seeking: `command` ends a run for any
                // other seek, but this one goes on.
                let mut run = std::mem::take(&mut self.seek_run);
                let step = run.step(
                    self.snapshot.position,
                    delta,
                    self.snapshot.duration,
                    Instant::now(),
                );
                let flags = self.store.data.player.seek_flags();
                self.command(&["seek", &step.target.to_string(), flags], cx);
                self.seek_run = run;
                self.show_status(format!(
                    "{} · {}",
                    crate::player_input::seek_total_label(step.total),
                    format_time(step.target)
                ));
            }
            Control::Mute => {
                // Set rather than cycled, so quick presses see their own
                // result and the message matches what plays.
                let muted = !self.snapshot.muted;
                self.property("mute", if muted { "yes" } else { "no" }, cx);
                self.show_volume_status(crate::player_input::mute_message(
                    self.snapshot.volume,
                    muted,
                ));
            }
            Control::Quieter | Control::Louder => {
                let delta = if matches!(control, Control::Quieter) {
                    -5.
                } else {
                    5.
                };
                let max = self.playback_volume_limit();
                let volume = (self.snapshot.volume + delta).clamp(0., max);
                self.property("volume", &volume.to_string(), cx);
                // Every step shows the level, whether or not the controls are.
                self.show_volume_status(crate::player_input::volume_message(
                    volume,
                    self.snapshot.muted,
                ));
            }
            Control::SetSpeed(speed) => {
                let speed = speed.clamp(crate::store::MIN_SPEED, crate::store::MAX_SPEED);
                self.shuttle_base = None;
                self.boost_base = None;
                self.speed_chosen(cx);
                self.property("speed", &speed.to_string(), cx);
                self.show_status(format!("{speed}×"));
            }
            Control::Fullscreen => window.toggle_fullscreen(),
            Control::FloatOnTop => {
                if self.float_unsupported {
                    self.error =
                        Some(tr("This system does not let Flick keep its window on top.").into());
                    cx.notify();
                    return;
                }
                self.floating = !self.floating;
                self.float_window(window);
                if self.error.is_none() {
                    self.show_status(if self.floating {
                        tr("Floating on top")
                    } else {
                        tr("Not floating")
                    });
                }
                cx.notify();
            }
            Control::WindowSize(factor) => self.size_window(factor, window, cx),
            Control::Pip => self.toggle_pip(window, cx),
            Control::DismissError => {
                self.error = None;
                cx.notify();
            }
            Control::Tracks
            | Control::Video
            | Control::Speed
            | Control::Info
            | Control::Equalizer
            | Control::Queue
            | Control::SleepTimer
            | Control::Bookmarks
            | Control::Keys => {
                let menu = match control {
                    Control::Tracks => Menu::Tracks,
                    Control::Video => Menu::Video,
                    Control::Speed => Menu::Speed,
                    Control::Info => Menu::Info,
                    Control::Equalizer => Menu::Equalizer,
                    Control::Queue => Menu::Queue,
                    Control::SleepTimer => Menu::SleepTimer,
                    Control::Bookmarks => Menu::Bookmarks,
                    _ => Menu::Keys,
                };
                self.menu = if self.menu == Some(menu) {
                    None
                } else {
                    Some(menu)
                };
                cx.notify();
            }
            Control::Record => self.toggle_record(cx),
            Control::AddBookmark => self.add_bookmark(),
            Control::SeekFraction(fraction) if self.snapshot.duration > 0. => {
                let target = fraction * self.snapshot.duration;
                self.command(&["seek", &target.to_string(), "absolute+exact"], cx);
                self.show_status(format!("{}%", (fraction * 100.).round()));
            }
            Control::SeekTo(seconds) if self.source().is_some() && self.file_loaded => {
                let target = seek_target(seconds, 0., self.snapshot.duration);
                self.command(&["seek", &target.to_string(), "absolute+exact"], cx);
                self.show_status(format_time(target));
            }
            Control::Shortcut(shortcut) => self.shortcut(shortcut, window, cx),
            _ => {}
        }
    }

    /// The next local video for the countdown.
    fn next_video(&self) -> Option<PathBuf> {
        self.queue
            .next()
            .and_then(|index| self.queue.items()[index].path().map(PathBuf::from))
            .or_else(|| self.store.data.adjacent_episode(self.path.as_deref()?, 1))
    }

    /// Plays `path` from the queue, or starts a queue for it: its show's
    /// episodes in order, the rest of its folder (read off the UI thread),
    /// or just this video.
    fn follow_queue(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        if self.queue.select(path) {
            return;
        }
        let seed = getrandom::u64().unwrap_or(0x9e37_79b9_7f4a_7c15);
        if flick_tags::is_audio(path) {
            self.queue.replace(Vec::new(), path, seed);
            return;
        }
        let episodes = self.show_episodes(path);
        if episodes.len() > 1 || !self.store.data.player.queue_folder {
            self.queue.replace(episodes, path, seed);
            return;
        }
        self.queue.replace(Vec::new(), path, seed);
        let Some(folder) = path.parent().map(PathBuf::from) else {
            return;
        };
        let playing = path.to_path_buf();
        let generation = self.open_generation;
        cx.spawn(async move |this, cx| {
            let videos = cx
                .background_executor()
                .spawn(async move {
                    let mut videos: Vec<PathBuf> = std::fs::read_dir(&folder)
                        .into_iter()
                        .flatten()
                        .flatten()
                        .map(|entry| entry.path())
                        .filter(|path| flick_core::library::is_video(path) && path.is_file())
                        .collect();
                    videos.sort_by(|a, b| crate::queue::natural_order(a, b));
                    videos
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                // Only for the same video, and a queue nobody changed.
                if generation == this.open_generation
                    && this.path.as_deref() == Some(playing.as_path())
                    && this.queue.items().len() == 1
                {
                    this.queue.replace(videos, &playing, seed);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The episodes of `path`'s show in order, one copy each, or just it.
    fn show_episodes(&self, path: &std::path::Path) -> Vec<PathBuf> {
        let data = &self.store.data;
        let mut before = Vec::new();
        let mut at = path.to_path_buf();
        while let Some(previous) = data.adjacent_episode(&at, -1) {
            if previous == path || before.contains(&previous) {
                break;
            }
            before.push(previous.clone());
            at = previous;
        }
        before.reverse();
        let mut after = Vec::new();
        let mut at = path.to_path_buf();
        while let Some(next) = data.adjacent_episode(&at, 1) {
            if next == path || after.contains(&next) || before.contains(&next) {
                break;
            }
            after.push(next.clone());
            at = next;
        }
        before
            .into_iter()
            .chain([path.to_path_buf()])
            .chain(after)
            .collect()
    }

    fn show_status(&mut self, text: impl Into<SharedString>) {
        self.show_status_for(text, STATUS_TIMEOUT);
    }

    /// A status message that stays longer than a keyboard action's.
    fn show_status_for(&mut self, text: impl Into<SharedString>, duration: Duration) {
        self.status = Some((text.into(), Instant::now()));
        self.status_for = duration;
        self.quiet_status = false;
    }

    /// The volume or mute message, shown for every step. Screen readers
    /// hear the level once it settles instead (see `announce`), so this
    /// toast isn't spoken as well.
    fn show_volume_status(&mut self, text: String) {
        self.show_status(text);
        self.quiet_status = true;
    }

    /// Speaks what changed on screen, while a screen reader listens. True
    /// when something was said: Windows and Linux say it with the next frame.
    fn follow_announcements(&mut self) -> bool {
        if !self.announcer.listening() {
            return false;
        }
        let shown = crate::announce::Shown {
            page: (self.view == View::Library).then(|| self.page.title().to_owned()),
            title: self.file_loaded.then(|| self.playing_title().to_string()),
            paused: self.snapshot.paused,
            volume: (!self.snapshot.muted).then(|| self.snapshot.volume.round().max(0.) as u32),
            status: self.status.as_ref().map(|(text, _)| text.to_string()),
            quiet_status: self.quiet_status,
            error: self.error.clone(),
        };
        let said = self.announcer.changes(shown);
        for text in &said {
            self.a11y.announce(text);
        }
        !said.is_empty()
    }

    /// Moves the opening and buffering indicators along: "Opening …" once
    /// an open has waited [`crate::motion::OPEN_DELAY`], and the buffering
    /// pill with hysteresis on both edges. Returns whether either changed,
    /// so a change in buffering alone redraws.
    fn follow_open_and_buffering(&mut self, cx: &App) -> bool {
        use crate::motion::{BUFFERING_HIDE, BUFFERING_SHOW, NOTICE_IN, NOTICE_OUT, OPEN_DELAY};
        let mut changed = false;
        // A file with no video track never sends a picture, nor does one
        // whose video track libmpv left unselected (its decoder is
        // unavailable): it is open once the selected tracks say so.
        if self.open_state != player_ui::OpenState::Shown
            && self.view == View::Player
            && self.file_loaded
            && player_ui::audio_only(&self.snapshot.tracks)
        {
            if let Some(error) = self.open_state.audio_only() {
                self.error = Some(error);
            }
            changed = true;
        }
        let was_loading = self.open_delay.visible();
        changed |= self
            .open_delay
            .update_after(self.open_state.opening(), OPEN_DELAY)
            != was_loading;
        // Buffering belongs to a video that is showing; before the first
        // frame, "Opening …" covers the wait.
        let buffering = self.open_state == player_ui::OpenState::Shown && self.buffering();
        let was_buffering = self.buffering_delay.visible();
        let buffering = self
            .buffering_delay
            .update_with(buffering, BUFFERING_SHOW, BUFFERING_HIDE);
        if buffering != was_buffering {
            let (to, duration) = if buffering {
                (1., NOTICE_IN)
            } else {
                (0., NOTICE_OUT)
            };
            self.buffering_fade
                .retarget(to, duration, cx.theme().reduce_motion);
            changed = true;
        }
        changed
    }

    /// Shows or hides the player controls. Their fade follows in
    /// [`Self::follow_controls`], from wherever it is.
    fn set_controls_shown(&mut self, shown: bool) {
        self.controls_shown = shown;
        // A title-bar panel hangs under its buttons, so they show at once
        // whichever runs first after it opens: the controls tick or the frame.
        if shown
            && self.view == View::Player
            && self.menu.is_some_and(overlays_ui::panel_from_titlebar)
        {
            self.controls_fade.retarget(1., crate::motion::HUD_IN, true);
        }
        if !shown {
            // The timeline goes with them, and GPUI never reports the
            // pointer leaving an element that unmounts: drop the hover now,
            // or its preview would come back with the controls.
            self.timeline_hover.leave();
            self.cancel_preview();
        }
    }

    /// An error from libmpv about the loaded video; see
    /// [`player_ui::OpenState::error`]. A `fatal` one (libmpv ended the
    /// file with an error, refused to load it, or playback stopped) before
    /// the first picture fails that open, which the player shows in place
    /// with Try Again and Back whatever the banner does; the banner carries
    /// it too while the player isn't on screen (the library, or picture in
    /// picture). Every other error goes to the banner.
    ///
    /// Failures before libmpv accepts a load go to [`Self::open_refused`].
    /// An end without an error goes to [`Self::playback_ended`].
    fn playback_error(&mut self, reason: String, fatal: bool) {
        let on_screen = self.view == View::Player && self.pip.is_none();
        match self.open_state.error(reason.clone(), fatal) {
            Some(reason) => self.error = Some(reason),
            None if !on_screen => self.error = Some(reason),
            None => {}
        }
    }

    /// A request failed before libmpv took its load: a missing file or a
    /// load libmpv refused. The banner says why. If it was a Try Again for
    /// the video on screen, its card says why too; any other request never
    /// became the player's video.
    fn open_refused(&mut self, source: &Source, reason: String) {
        if self
            .source()
            .is_some_and(|playing| same_video(playing, source))
        {
            self.open_state.refused(&reason);
        }
        self.error = Some(reason);
    }

    /// libmpv ended the loaded file. An end without an error before the
    /// first picture (the file ended, playback stopped, or it was a
    /// playlist) fails the open with a reason that fits, as an error does;
    /// see [`player_ui::ended_early`]. The banner says so too while the
    /// player isn't on screen.
    fn playback_ended(&mut self, reason: crate::playback::EndReason) {
        let Some(reason) = player_ui::ended_early(reason) else {
            return;
        };
        let on_screen = self.view == View::Player && self.pip.is_none();
        if self.open_state.ended(reason.clone()) && !on_screen {
            self.error = Some(reason);
        }
    }

    /// A frame failed to draw with `message`. Before the first picture, the
    /// same error on several frames in a row ([`player_ui::FrameErrors`])
    /// fails the open in place. Otherwise the banner says so once and the
    /// open goes on waiting; a failed open's card already explains.
    fn frame_failed(&mut self, message: String, cx: &mut Context<Self>) {
        let on_screen = self.view == View::Player && self.pip.is_none();
        if self.open_state.opening() && self.frame_errors.failed(&message) {
            if on_screen && self.error.as_deref() == Some(message.as_str()) {
                self.error = None;
            } else if !on_screen {
                self.error = Some(message.clone());
            }
            self.open_state.fail(message);
            cx.notify();
            return;
        }
        if self.error.is_none() && !matches!(self.open_state, player_ui::OpenState::Failed(_)) {
            self.error = Some(message);
            cx.notify();
        }
    }

    /// Try Again on a failed open: opens the same video the same way, as
    /// the keyboard or pointer chose. The card turns to "Retrying …" in
    /// place at once, with no delay or entrance and focus kept on Try
    /// Again, and further presses do nothing until the retry settles. The
    /// banner's old refusal goes, since the card says what is happening.
    fn retry_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = self.source().cloned() else {
            return;
        };
        let player_ui::OpenState::Failed(reason) = &self.open_state else {
            return;
        };
        let reason = reason.clone();
        self.open_attempts += 1;
        if !self.open_state.retry(self.open_attempts) {
            return;
        }
        self.retry_reason = reason;
        self.error = None;
        cx.notify();
        let origin = self.chosen_by;
        if self.queue.continuous
            && let Some(index) = self.queue.current()
        {
            self.open_queue_item(index, origin, window, cx);
            return;
        }
        match source {
            Source::Local(path) => self.open(path, origin, window, cx),
            Source::Stream { url, title } => {
                #[cfg(target_os = "macos")]
                if let Some((_, device)) =
                    self.last_capture.as_ref().filter(|(last, _)| *last == url)
                {
                    self.open_capture(device.clone(), origin, window, cx);
                    return;
                }
                self.open_titled_stream(url, title, origin, window, cx);
            }
        }
    }

    /// Starts the delay before "Opening …" for the wait now in
    /// `open_state`. A timer checks it when it ends, since the tick may
    /// still be on the library's slow cadence.
    fn start_open_delay(&mut self, cx: &mut Context<Self>) {
        let player_ui::OpenState::Opening(open) = self.open_state else {
            return;
        };
        self.open_delay.reset();
        self.open_delay
            .update_after(true, crate::motion::OPEN_DELAY);
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(crate::motion::OPEN_DELAY + Duration::from_millis(5))
                .await;
            let _ = this.update(cx, |this, cx| {
                let waiting = matches!(
                    this.open_state,
                    player_ui::OpenState::Opening(now) if now.attempt == open.attempt
                );
                if waiting && this.follow_open_and_buffering(cx) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn shortcut(&mut self, shortcut: Shortcut, window: &mut Window, cx: &mut Context<Self>) {
        let loaded = self.source().is_some() && self.file_loaded;
        match shortcut {
            Shortcut::PlayPause => self.handle(Control::Play, window, cx),
            Shortcut::SeekBack => self.handle(Control::Back, window, cx),
            Shortcut::SeekForward => self.handle(Control::Forward, window, cx),
            Shortcut::VolumeUp => self.handle(Control::Louder, window, cx),
            Shortcut::VolumeDown => self.handle(Control::Quieter, window, cx),
            Shortcut::Mute => self.handle(Control::Mute, window, cx),
            Shortcut::Fullscreen => self.handle(Control::Fullscreen, window, cx),
            Shortcut::PictureInPicture => self.handle(Control::Pip, window, cx),
            Shortcut::ShowShortcuts => self.handle(Control::Keys, window, cx),
            _ if !loaded => {}
            Shortcut::FrameBack => self.command(&["frame-back-step"], cx),
            Shortcut::FrameForward => self.command(&["frame-step"], cx),
            Shortcut::ShuttleForward => {
                if self.snapshot.paused || self.snapshot.eof {
                    self.handle(Control::Play, window, cx);
                } else {
                    // During a hold, what shuttle-pause comes back to is the
                    // speed from before it.
                    let before = self.speed_hold.remembered(self.snapshot.speed);
                    let base = *self.shuttle_base.get_or_insert(before);
                    let next = SHUTTLE_SPEEDS
                        .into_iter()
                        .find(|speed| *speed > self.snapshot.speed.max(base) + 0.01)
                        .unwrap_or(SHUTTLE_SPEEDS[SHUTTLE_SPEEDS.len() - 1]);
                    self.speed_chosen(cx);
                    self.property("speed", &next.to_string(), cx);
                    self.show_status(format!("{next}×"));
                }
            }
            Shortcut::ShuttleBack => match self.shuttle_base {
                Some(base) if self.snapshot.speed > base + 0.01 => {
                    let next = SHUTTLE_SPEEDS
                        .into_iter()
                        .rev()
                        .find(|speed| *speed < self.snapshot.speed - 0.01)
                        .unwrap_or(base)
                        .max(base);
                    if (next - base).abs() < 0.01 {
                        self.shuttle_base = None;
                    }
                    self.speed_chosen(cx);
                    self.property("speed", &next.to_string(), cx);
                    self.show_status(format!("{next}×"));
                }
                _ => self.handle(Control::Back, window, cx),
            },
            Shortcut::ShuttlePause => {
                if let Some(base) = self.shuttle_base.take() {
                    self.speed_chosen(cx);
                    self.property("speed", &base.to_string(), cx);
                }
                self.handle(Control::Play, window, cx);
            }
            Shortcut::PreviousChapter | Shortcut::NextChapter => {
                if self.snapshot.chapters.is_empty() {
                    self.show_status(tr("No chapters"));
                } else {
                    let step = if shortcut == Shortcut::NextChapter {
                        "1"
                    } else {
                        "-1"
                    };
                    self.command(&["add", "chapter", step], cx);
                }
            }
            Shortcut::PreviousEpisode | Shortcut::NextEpisode => {
                let step = if shortcut == Shortcut::NextEpisode {
                    1
                } else {
                    -1
                };
                let queued = if step > 0 {
                    self.queue.next()
                } else {
                    self.queue.previous()
                };
                if let Some(index) = queued {
                    self.open_queue_item(index, player_ui::Origin::Keyboard, window, cx);
                } else if !self.queue.continuous
                    && let Some(path) = self.path.as_deref()
                    && !flick_tags::is_audio(path)
                    && let Some(adjacent) = self.store.data.adjacent_episode(path, step)
                {
                    self.open(adjacent, player_ui::Origin::Keyboard, window, cx);
                } else {
                    self.show_status(if step > 0 {
                        tr("Nothing up next")
                    } else {
                        tr("Nothing before this")
                    });
                }
            }
            Shortcut::LoopAb => {
                let s = &self.snapshot;
                let text = match loop_step(s.loop_start, s.loop_end, s.position) {
                    LoopStep::Start(a) => {
                        self.property("ab-loop-a", &a.to_string(), cx);
                        trf("Loop from {0}", &[&format_time(a)])
                    }
                    LoopStep::Span(a, b) => {
                        self.property("ab-loop-a", &a.to_string(), cx);
                        self.property("ab-loop-b", &b.to_string(), cx);
                        trf("Loop {0}–{1}", &[&format_time(a), &format_time(b)])
                    }
                    LoopStep::Clear => {
                        self.property("ab-loop-a", "no", cx);
                        self.property("ab-loop-b", "no", cx);
                        tr("Loop off").into()
                    }
                };
                self.show_status(text);
            }
            Shortcut::AudioDelayDown | Shortcut::AudioDelayUp => {
                let step = if shortcut == Shortcut::AudioDelayUp {
                    "0.05"
                } else {
                    "-0.05"
                };
                self.command(&["add", "audio-delay", step], cx);
                self.show_status(trf(
                    "Audio delay {0} ms",
                    &[&format_args!("{:+.0}", self.snapshot.audio_delay * 1000.)],
                ));
            }
            Shortcut::SubtitleDelayDown | Shortcut::SubtitleDelayUp => {
                let step = if shortcut == Shortcut::SubtitleDelayUp {
                    "0.1"
                } else {
                    "-0.1"
                };
                self.command(&["add", "sub-delay", step], cx);
                self.show_status(trf(
                    "Subtitle delay {0} ms",
                    &[&format_args!("{:+.0}", self.snapshot.sub_delay * 1000.)],
                ));
            }
            Shortcut::LoopFile => {
                let repeat = !self.snapshot.loop_file;
                self.property("loop-file", if repeat { "inf" } else { "no" }, cx);
                // A repeating video never ends, so nothing is up next.
                if repeat {
                    self.up_next = None;
                }
                self.show_status(if repeat {
                    tr("Repeating this video")
                } else {
                    tr("Repeat off")
                });
            }
            Shortcut::Screenshot => self.screenshot(Shot::Save, cx),
            Shortcut::CopyScreenshot => self.screenshot(Shot::CopyImage, cx),
            Shortcut::SpeedDown | Shortcut::SpeedUp => {
                let speed = self.snapshot.speed;
                let next = if shortcut == Shortcut::SpeedUp {
                    SPEEDS.into_iter().find(|s| *s > speed + 0.01)
                } else {
                    SPEEDS.into_iter().rev().find(|s| *s < speed - 0.01)
                };
                match next {
                    Some(next) => self.handle(Control::SetSpeed(next), window, cx),
                    None => self.show_status(format!("{speed}×")),
                }
            }
            Shortcut::SpeedReset => self.handle(Control::SetSpeed(1.), window, cx),
            Shortcut::MediaInfo => self.handle(Control::Info, window, cx),
            Shortcut::JumpBackShort => self.handle(Control::SeekBy(-3.), window, cx),
            Shortcut::JumpForwardShort => self.handle(Control::SeekBy(3.), window, cx),
            Shortcut::JumpBackLong => self.handle(Control::SeekBy(-60.), window, cx),
            Shortcut::JumpForwardLong => self.handle(Control::SeekBy(60.), window, cx),
            Shortcut::JumpBackHuge => self.handle(Control::SeekBy(-300.), window, cx),
            Shortcut::JumpForwardHuge => self.handle(Control::SeekBy(300.), window, cx),
            _ if !loaded => {}
            // In a 360° video, zoom and pan look around instead.
            Shortcut::ZoomIn if self.video_adjust.view360.is_some() => {
                self.adjust_video(|v| v.zoom_view360(10), cx)
            }
            Shortcut::ZoomOut if self.video_adjust.view360.is_some() => {
                self.adjust_video(|v| v.zoom_view360(-10), cx)
            }
            Shortcut::PanLeft if self.video_adjust.view360.is_some() => {
                self.adjust_video(|v| v.look(-15, 0), cx)
            }
            Shortcut::PanRight if self.video_adjust.view360.is_some() => {
                self.adjust_video(|v| v.look(15, 0), cx)
            }
            Shortcut::PanUp if self.video_adjust.view360.is_some() => {
                self.adjust_video(|v| v.look(0, 15), cx)
            }
            Shortcut::PanDown if self.video_adjust.view360.is_some() => {
                self.adjust_video(|v| v.look(0, -15), cx)
            }
            Shortcut::ZoomIn => self.adjust_video(|v| v.step_zoom(1), cx),
            Shortcut::ZoomOut => self.adjust_video(|v| v.step_zoom(-1), cx),
            Shortcut::ZoomReset => self.adjust_video(|v| v.reset_zoom(), cx),
            Shortcut::PanLeft => self.adjust_video(|v| v.step_pan(-1, 0), cx),
            Shortcut::PanRight => self.adjust_video(|v| v.step_pan(1, 0), cx),
            Shortcut::PanUp => self.adjust_video(|v| v.step_pan(0, -1), cx),
            Shortcut::PanDown => self.adjust_video(|v| v.step_pan(0, 1), cx),
            Shortcut::CycleZoom => {
                use crate::video_adjust::Zoom;
                let next = Zoom::ALL[(Zoom::ALL
                    .iter()
                    .position(|zoom| *zoom == self.video_adjust.zoom)
                    .unwrap_or(0)
                    + 1)
                    % Zoom::ALL.len()];
                self.adjust_video(
                    |v| {
                        v.reset_zoom();
                        v.zoom = next;
                    },
                    cx,
                );
                self.show_status(trf("Zoom: {0}", &[&next.label()]));
            }
            Shortcut::CycleAspect => {
                use crate::video_adjust::ASPECTS;
                let next = (self.video_adjust.aspect + 1) % ASPECTS.len();
                self.adjust_video(|v| v.aspect = next, cx);
                self.show_status(trf(
                    "Aspect ratio: {0}",
                    &[&crate::video_adjust::aspect_label(next)],
                ));
            }
            Shortcut::CycleCrop => {
                use crate::video_adjust::CROPS;
                let next = (self.video_adjust.crop + 1) % CROPS.len();
                self.adjust_video(|v| v.crop = next, cx);
                self.show_status(trf("Crop: {0}", &[&crate::video_adjust::crop_label(next)]));
            }
            Shortcut::CycleDeinterlace => {
                use crate::video_adjust::Deinterlace;
                let gpu = self.player.as_ref().is_some_and(|p| p.gpu_presentation());
                let modes: Vec<_> = Deinterlace::ALL
                    .into_iter()
                    .filter(|mode| gpu || *mode != Deinterlace::Gpu)
                    .collect();
                let next = modes[(modes
                    .iter()
                    .position(|mode| *mode == self.video_adjust.deinterlace)
                    .unwrap_or(0)
                    + 1)
                    % modes.len()];
                self.adjust_video(|v| v.deinterlace = next, cx);
                self.show_status(trf("Deinterlace: {0}", &[&next.label()]));
            }
            Shortcut::Rotate => {
                self.adjust_video(|v| v.rotate(), cx);
                self.show_status(trf("Rotation: {0}°", &[&self.video_adjust.rotation]));
            }
            Shortcut::SubSyncMarkAudio => {
                self.sub_sync.0 = Some(self.snapshot.position);
                self.show_status(tr("Heard the line. Now press when it is shown."));
            }
            Shortcut::SubSyncMarkSubtitle => {
                self.sub_sync.1 = Some(self.snapshot.position);
                self.show_status(tr("Saw the line. Line them up to apply."));
            }
            Shortcut::SubSyncApply => match self.sub_sync {
                (Some(heard), Some(shown)) => {
                    // A line shown after it was heard needs an earlier delay.
                    let delay = self.snapshot.sub_delay + heard - shown;
                    self.property("sub-delay", &format!("{delay:.3}"), cx);
                    self.sub_sync = (None, None);
                    self.show_status(trf(
                        "Subtitle delay {0} ms",
                        &[&format_args!("{:+.0}", delay * 1000.)],
                    ));
                }
                _ => self.show_status(tr(
                    "Mark when a line is heard, and when it is shown, first.",
                )),
            },
            Shortcut::SubSyncReset => {
                self.sub_sync = (None, None);
                self.property("sub-delay", "0", cx);
                self.show_status(tr("Subtitle delay reset"));
            }
            Shortcut::Record => self.handle(Control::Record, window, cx),
            Shortcut::AddBookmark => self.handle(Control::AddBookmark, window, cx),
            Shortcut::NextBookmark => match self.next_bookmark_time() {
                Some(time) => self.handle(Control::SeekTo(time), window, cx),
                None => self.show_status(tr("No bookmarks")),
            },
            Shortcut::SpeedBoost => {
                use crate::player_input::HOLD_SPEED;
                if let Some(base) = self.boost_base.take() {
                    self.speed_chosen(cx);
                    self.property("speed", &base.to_string(), cx);
                    self.show_status(format!("{base}×"));
                } else if (self.snapshot.speed - HOLD_SPEED).abs() < 0.05 {
                    self.handle(Control::SetSpeed(1.), window, cx);
                } else {
                    let before = self.speed_hold.remembered(self.snapshot.speed);
                    self.boost_base = Some(before);
                    self.shuttle_base = None;
                    self.speed_chosen(cx);
                    self.property("speed", &HOLD_SPEED.to_string(), cx);
                    self.show_status(format!("{HOLD_SPEED}×"));
                }
            }
            Shortcut::PitchDown | Shortcut::PitchUp => {
                let step = if shortcut == Shortcut::PitchUp { 1 } else { -1 };
                self.set_player(|p| p.pitch = (p.pitch + step).clamp(-12, 12), cx);
                self.show_status(trf(
                    "Pitch {0} semitones",
                    &[&format_args!("{:+}", self.store.data.player.pitch)],
                ));
            }
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.quitting {
            return;
        }
        if self.handle_library_delete_key(event, window, cx) {
            return;
        }
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        let command = modifiers.control || modifiers.platform;
        let binding = crate::shortcuts::normalize(&event.keystroke);
        if let Some(shortcut) = self.capturing.take() {
            cx.stop_propagation();
            if key != "escape" {
                match self.store.data.shortcuts.assign(shortcut, &binding) {
                    Ok(Some(displaced)) => {
                        self.error = Some(trf(
                            "{0} is now unassigned; {1} uses {2}.",
                            &[
                                &displaced.label(),
                                &shortcut.label(),
                                &crate::shortcuts::display(&binding),
                            ],
                        ))
                    }
                    Ok(None) => self.error = None,
                    Err(error) => self.error = Some(error),
                }
                self.persist();
            }
            cx.notify();
            return;
        }
        // A held play/pause key repeats. The press or hold it started owns
        // the repeats, which neither wake the controls nor do anything else.
        if event.is_held && self.speed_hold.holds_key(key) {
            cx.stop_propagation();
            return;
        }
        if self.view == View::Player {
            // A key press shows hidden controls at once, with no fade.
            self.wake_controls(true, cx);
        }
        if command && key == "o" {
            self.handle(
                if self.view == View::Library {
                    Control::AddVideos
                } else {
                    Control::Open
                },
                window,
                cx,
            );
            cx.stop_propagation();
            return;
        }
        if command && key == "k" {
            self.toggle_palette(window, cx);
            cx.stop_propagation();
            return;
        }
        if command && key == "f" && self.view == View::Library {
            self.focus_search(window, cx);
            cx.stop_propagation();
            return;
        }
        if command && key == "," {
            self.show_page(Page::Settings, window, cx);
            cx.stop_propagation();
            return;
        }
        if key == "tab" && !command {
            if modifiers.shift {
                window.focus_prev();
            } else {
                window.focus_next();
            }
            self.keyboard_nav = true;
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // A focused control activates with Enter or Space on key release.
        if matches!(key, "space" | "enter")
            && !command
            && window
                .focused(cx)
                .is_some_and(|focused| self.is_control_handle(&focused))
        {
            return;
        }
        if key == "escape" && self.close_menus() {
            self.focus.focus(window);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if key == "escape" && self.search_menu {
            self.search_menu = false;
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // Down from the search field moves into its menu.
        if key == "down" && self.search_menu && self.search_input.read(cx).focused(window) {
            let count = self.library_ui_state.search_menu_rows.borrow().len();
            self.step_search_menu(1, count, window, cx);
            cx.stop_propagation();
            return;
        }
        if key == "escape" {
            if window.is_fullscreen() {
                window.toggle_fullscreen();
            } else if self.menu.is_none() && self.view == View::Library && self.search_open {
                self.search_open = false;
                self.focus.focus(window);
            }
            self.menu = None;
            cx.notify();
            return;
        }
        if self.text_focused(window, cx) {
            return;
        }
        let shortcut = self.store.data.shortcuts.lookup(&binding);
        if self.view == View::Library {
            if shortcut == Some(Shortcut::ShowShortcuts) {
                cx.stop_propagation();
                self.show_page(Page::Shortcuts, window, cx);
            }
            return;
        }
        if shortcut == Some(Shortcut::PlayPause) {
            // Holding it must not flicker between playing and paused.
            if event.is_held {
                cx.stop_propagation();
                return;
            }
            // While a video plays, a tap pauses on release, so holding the
            // key can play at 2× instead. ⌘ (or Super) combinations act at
            // once: macOS may never send their key-up.
            if !modifiers.platform
                && self.speed_hold_allowed()
                && self.press_speed_hold(crate::player_input::HoldInput::Key(key.to_owned()), cx)
            {
                cx.stop_propagation();
                return;
            }
        }
        let control = if command && key == "l" {
            Some(Control::Subtitle)
        } else if let Some(fraction) = crate::shortcuts::percent_key(&binding) {
            Some(Control::SeekFraction(fraction))
        } else {
            shortcut.map(Control::Shortcut)
        };
        if let Some(control) = control {
            cx.stop_propagation();
            self.handle(control, window, cx);
        }
    }

    /// A key let go: the end of a play/pause tap or hold.
    fn key_up(&mut self, event: &KeyUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let release = self.speed_hold.release_key(&event.keystroke.key);
        if release != crate::player_input::Release::Nothing {
            cx.stop_propagation();
            self.finish_speed_hold(release, window, cx);
        }
    }

    fn seek_at(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let bounds = self.timeline.get();
        if self.snapshot.duration > 0. && bounds.size.width > px(0.) {
            let ratio = f32::from(x - bounds.origin.x) / f32::from(bounds.size.width);
            let target = ratio.clamp(0., 1.) as f64 * self.snapshot.duration;
            self.scrub_target = Some(target);
            self.seek_run.reset();
            if let Some(player) = &self.player {
                if let Err(error) = player.seek(target, false) {
                    self.error = Some(error.to_string());
                }
                self.snapshot.position = target;
            }
            self.refresh_subtitles(cx);
            cx.notify();
        }
    }

    fn finish_scrub(&mut self, cx: &mut Context<Self>) {
        self.scrubbing = false;
        if let Some(target) = self.scrub_target.take()
            && let Some(player) = &self.player
            && let Err(error) = player.seek(target, true)
        {
            self.error = Some(error.to_string());
        }
        self.cancel_preview();
        self.refresh_subtitles(cx);
        cx.notify();
    }

    fn volume_at(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let bounds = self.volume_bounds.get();
        if bounds.size.width > px(0.) {
            let value =
                (f32::from(x - bounds.origin.x) / f32::from(bounds.size.width)).clamp(0., 1.);
            let max = self.playback_volume_limit() as f32;
            self.property("volume", &(value * max).round().to_string(), cx);
        }
    }
}

/// Whether an mpv command moves playback elsewhere, so a run of arrow seeks
/// must not build on its old target.
fn moves_playback(args: &[&str]) -> bool {
    match args {
        [name, ..]
            if matches!(
                *name,
                "seek" | "revert-seek" | "frame-step" | "frame-back-step"
            ) =>
        {
            true
        }
        ["add" | "set" | "cycle", "chapter", ..] => true,
        _ => false,
    }
}

/// Admission follows the viewport, so quota eviction of offscreen posters cannot
/// generate another whole-library extraction pass.
fn visible_poster_candidates(
    data: &crate::store::Settings,
    visible: &HashSet<PathBuf>,
    blocked: impl Fn(&std::path::Path) -> bool,
) -> VecDeque<PathBuf> {
    visible
        .iter()
        .filter(|path| {
            data.video(path).is_some_and(|video| video.poster.is_none()) && !blocked(path)
        })
        .cloned()
        .collect()
}

/// Files the operating system asked Flick to open, such as from Finder's
/// Open With, waiting for the window.
static OPEN_REQUESTS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

static STREAM_REQUESTS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Queues paths, links, and stream addresses from another launch of Flick
/// (see `cli`), as files opened from Finder are.
pub fn queue_open_paths(paths: Vec<PathBuf>) {
    OPEN_REQUESTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .extend(paths);
}

/// Queues `file://` URLs (and magnet links) from the platform, and web
/// links to play from `flick://open?url=` links.
pub fn queue_open_urls(urls: Vec<String>) {
    let (streams, files): (Vec<_>, Vec<_>) = urls
        .into_iter()
        .partition(|url| url.to_ascii_lowercase().starts_with("flick:"));
    STREAM_REQUESTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .extend(streams.iter().filter_map(|url| stream_url(url)));
    OPEN_REQUESTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .extend(files.iter().filter_map(|url| url_path(url)));
}

/// The web link in `flick://open?url=<link>`, from a browser bookmarklet or
/// another app, as IINA's `iina://` links work. Only `http` and `https`
/// links are played, and only by loading them; nothing else is accepted.
fn stream_url(url: &str) -> Option<String> {
    let rest = url.strip_prefix("flick://open?")?;
    rest.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == "url").then(|| value.to_owned())
    })
    .filter(|link| link.starts_with("http://") || link.starts_with("https://"))
}

fn url_path(url: &str) -> Option<PathBuf> {
    if url.starts_with("magnet:") {
        return None;
    }
    let path = url.strip_prefix("file://")?;
    // Drop an optional host, keeping the absolute path.
    let path = &path[path.find('/')?..];
    let mut bytes = Vec::with_capacity(path.len());
    let mut chars = path.bytes();
    while let Some(byte) = chars.next() {
        if byte == b'%' {
            let hex = [chars.next()?, chars.next()?];
            bytes.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    Some(PathBuf::from(String::from_utf8(bytes).ok()?))
}

/// Where posters are cached: beside other data with `FLICK_DATA_DIR`, else
/// in the platform cache directory.
fn thumbnail_cache() -> Option<PathBuf> {
    std::env::var_os("FLICK_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            directories::ProjectDirs::from("app", "Flick", "Flick")
                .map(|dirs| dirs.cache_dir().to_owned())
        })
        .map(|base| base.join("thumbnails"))
}

/// What the A–B loop key does next.
#[derive(Debug, PartialEq)]
enum LoopStep {
    Start(f64),
    /// Start and end, in order.
    Span(f64, f64),
    Clear,
}

/// Whether two sources are one video, such as a remote video at two
/// quality tiers.
fn same_video(a: &Source, b: &Source) -> bool {
    match (a, b) {
        (Source::Local(a), Source::Local(b)) => a == b,
        (Source::Stream { url: a, .. }, Source::Stream { url: b, .. }) => a == b,
        _ => false,
    }
}

/// Sets the loop start, then the end (swapping so the loop runs forward),
/// then clears the loop. An end too close to the start is ignored.
fn loop_step(start: Option<f64>, end: Option<f64>, position: f64) -> LoopStep {
    match (start, end) {
        (None, _) => LoopStep::Start(position),
        (Some(a), None) if (position - a).abs() < 0.1 => LoopStep::Start(a),
        (Some(a), None) => LoopStep::Span(a.min(position), a.max(position)),
        (Some(_), Some(_)) => LoopStep::Clear,
    }
}

struct Hint(SharedString);
impl Render for Hint {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        hint_box(cx.theme(), self.0.clone())
    }
}

/// A tooltip's appearance, shared by hover and keyboard-focus tooltips.
fn hint_box(t: &Theme, text: SharedString) -> Div {
    let tip = div()
        .px_2()
        .py_1()
        .rounded(px(t.radius))
        .font_family(t.font.clone())
        .text_size(t.font(12.))
        .whitespace_nowrap()
        .child(t.case(text));
    match t.style {
        // Geist's Tooltip and PostHog's are inverted: gray-1000 or dark gray
        // with light text.
        Style::Vercel => tip
            .rounded(px(6.))
            .bg(t.text)
            .text_color(t.window)
            .text_size(t.font(13.)),
        Style::PostHog => tip
            .rounded(px(6.))
            .bg(if t.dark { rgb(0x3b3d45) } else { rgb(0x23242a) })
            .text_color(rgb(0xffffff))
            .text_size(t.font(13.)),
        // Kumo's Tooltip: rounded-md, base fill, text-sm, an outline.
        Style::Cloudflare => tip
            .px_2p5()
            .py_1p5()
            .rounded(px(6.))
            .bg(t.surface)
            .text_color(t.text)
            .text_size(t.font(13.))
            .border_1()
            .border_color(t.border)
            .shadow_md(),
        _ => tip
            .border_1()
            .border_color(if t.style == Style::Linear && t.dark {
                rgba(0xffffff14)
            } else {
                t.border
            })
            .bg(t.popover)
            .text_color(t.text)
            .shadow_md(),
    }
}

/// Whether the media panel's Color row (pixel format · matrix · transfer)
/// describes standard dynamic range in BT.601 or BT.709 color.
fn standard_range(color: &str) -> bool {
    color.split(" · ").all(|part| {
        let part = part.to_ascii_lowercase();
        !(part == "pq"
            || part == "hlg"
            || part.contains("bt.2020")
            || part.contains("bt.2100")
            || part.contains("log"))
    })
}

/// Writes libmpv user shaders where libmpv can read them, named by their
/// content so a changed shader is a new file, and returns their paths as
/// libmpv's `glsl-shaders` list. A shader that can't be written is left
/// out, with a warning.
fn shader_files(shaders: &[(&'static str, String)]) -> String {
    use std::hash::{Hash, Hasher};
    let folder = crate::store::default_data_dir().join("shaders");
    if !shaders.is_empty()
        && let Err(error) = std::fs::create_dir_all(&folder)
    {
        tracing::warn!(%error, "Could not make the video effects folder");
        return String::new();
    }
    let separator = if cfg!(windows) { ";" } else { ":" };
    shaders
        .iter()
        .filter_map(|(name, source)| {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            source.hash(&mut hasher);
            let path = folder.join(format!("{name}-{:016x}.glsl", hasher.finish()));
            if !path.exists()
                && let Err(error) = std::fs::write(&path, source)
            {
                tracing::warn!(%error, name, "Could not write a video effect");
                return None;
            }
            path.to_str().map(str::to_owned)
        })
        .collect::<Vec<_>>()
        .join(separator)
}

impl Render for Flick {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.a11y.begin(window, cx);
        self.fullscreen = window.is_fullscreen();
        if self.quitting {
            let t = cx.theme();
            return self.window_frame(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(t.window)
                    .text_color(t.text)
                    .child(tr("Closing…"))
                    .into_any_element(),
                window,
                cx,
            );
        }
        self.library_ui_state.begin_poster_frame(window, cx);
        tracing::trace!(
            view = if self.view == View::Library {
                "library"
            } else {
                "player"
            },
            "Root view rendered"
        );
        self.follow_overlays(window, cx);
        let t = cx.theme().clone();
        // Only the library's macOS sidebar shows the desktop through it. The
        // player and onboarding are opaque, so nothing translucent ever sits
        // behind a video.
        let backdrop = t.backdrop(self.view == View::Library);
        if self.backdrop != Some(backdrop) {
            crate::window_ext::set_backdrop(window, backdrop);
            self.backdrop = Some(backdrop);
        }
        self.window_active = window.is_window_active();
        self.focused = window.focused(cx);
        let content = match self.view {
            View::Library => {
                let started = Instant::now();
                let content = self.library_frame(window, cx);
                if let Some(back) = self.back_started.take() {
                    tracing::info!(
                        elapsed_ms = back.elapsed().as_secs_f64() * 1000.,
                        library_build_ms = started.elapsed().as_secs_f64() * 1000.,
                        "Back library tree submitted"
                    );
                    window.on_next_frame(move |_, _| {
                        tracing::info!(
                            elapsed_ms = back.elapsed().as_secs_f64() * 1000.,
                            "Back library frame rendered"
                        );
                    });
                }
                content
            }
            View::Player => self.player_frame(window, cx),
        };
        self.sync_native_video();
        let root = div()
            .id("flick")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .when(
                !(self.view == View::Player && self.native_picture_shown() && self.pip.is_none()),
                |d| {
                    d.bg(match (self.view, backdrop) {
                        (View::Player, _) => rgb(0x000000),
                        // The page and toolbar paint their own opaque fills; the
                        // sidebar leaves the material showing.
                        (_, crate::theme::Backdrop::SidebarGlass) => transparent_black().into(),
                        _ => t.window,
                    })
                },
            )
            .text_color(t.text)
            .font_family(t.font.clone())
            .text_size(t.font(t.text_size))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_key_up(cx.listener(Self::key_up))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.control_pressed = false;
                    if std::mem::take(&mut this.keyboard_nav) {
                        cx.notify();
                    }
                    // A press over the player brings its controls back, as
                    // movement does, even onto bars on their way out.
                    if this.view == View::Player {
                        this.wake_controls(false, cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, _, _, cx| this.wake_controls(false, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.scrubbing {
                        this.finish_scrub(cx);
                    }
                    this.changing_volume = false;
                    this.should_move = false;
                    this.dragging_slider = None;
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.scrubbing {
                        this.finish_scrub(cx);
                    }
                    this.changing_volume = false;
                    this.should_move = false;
                    this.dragging_slider = None;
                }),
            )
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                let paths = paths.paths();
                if this.drop_adds_to_library() {
                    if let Some(playlist) = paths.iter().find(|path| playlist_ui::is_playlist(path))
                    {
                        this.open(playlist.clone(), player_ui::Origin::Pointer, window, cx);
                    }
                    this.import_paths(
                        paths
                            .iter()
                            .filter(|path| !playlist_ui::is_playlist(path))
                            .cloned()
                            .collect(),
                        window,
                        cx,
                    );
                } else if let Some(path) = paths.first() {
                    this.open(path.clone(), player_ui::Origin::Pointer, window, cx);
                }
            }))
            // First, so nothing sits between the root's hit area and this.
            .children(self.drop_probe(cx))
            .child(content)
            // Which input came last decides whether what it opens animates.
            .child(self.pointer_watch())
            .children(self.toast_host(window, cx))
            .children(self.drop_target(cx))
            .children(self.card_menu_panel(cx))
            .children(self.palette_view(window, cx))
            .children(self.dialog_layers(cx));
        self.window_frame(root.into_any_element(), window, cx)
    }
}

/// The form of a canonical path the library already knows. On Windows,
/// canonicalize() adds the verbatim prefix (`\\?\D:\…`), which imported
/// files carry but paths from elsewhere don't, so a file known by its plain
/// path wasn't found by its canonical one: its title, position, and history
/// were missed. Elsewhere the two forms are the same.
fn known_form(store: &crate::store::Settings, canonical: PathBuf) -> PathBuf {
    let known =
        |path: &std::path::Path| store.video(path).is_some() || store.recent_file(path).is_some();
    if known(&canonical) {
        return canonical;
    }
    let plain = dunce::simplified(&canonical);
    if plain != canonical.as_path() && known(plain) {
        return plain.to_owned();
    }
    canonical
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_standard_range_video_draws_in_one_pass() {
        assert!(standard_range("videotoolbox[nv12] · bt.709 · bt.1886"));
        assert!(standard_range("yuv420p · bt.601 · srgb"));
        assert!(!standard_range("videotoolbox[p010] · bt.2020-ncl · pq"));
        assert!(!standard_range("yuv420p10 · bt.2020-ncl · hlg"));
        assert!(!standard_range("yuv420p10 · bt.2020-ncl · bt.1886"));
        assert!(!standard_range("yuv420p10 · bt.709 · v-log"));
    }

    #[test]
    fn offscreen_quota_eviction_never_requeues_the_library() {
        let mut data = crate::store::Settings::default();
        data.restore_videos((0..5000).map(|i| PathBuf::from(format!("generated-{i}.mp4"))));
        let visible = data
            .library
            .iter()
            .take(12)
            .map(|video| video.path.clone())
            .collect::<HashSet<_>>();
        let jobs = visible_poster_candidates(&data, &visible, |_| false);
        assert_eq!(jobs.len(), 12);
        assert!(jobs.iter().all(|path| visible.contains(path)));
        for video in data.library.iter_mut().take(12) {
            video.poster = Some("generated-poster.png".into());
        }
        data.invalidate_metadata();
        // 4,988 missing/evicted offscreen artifacts do not start work while idle.
        assert!(visible_poster_candidates(&data, &visible, |_| false).is_empty());
        let next = data
            .library
            .iter()
            .skip(12)
            .take(12)
            .map(|video| video.path.clone())
            .collect::<HashSet<_>>();
        let unavailable = next.iter().next().unwrap().clone();
        let jobs = visible_poster_candidates(&data, &next, |path| path == unavailable);
        assert_eq!(jobs.len(), 11);
        assert!(
            jobs.iter()
                .all(|path| next.contains(path) && path != &unavailable)
        );
    }

    #[test]
    fn opened_urls_become_paths() {
        assert_eq!(
            url_path("file:///Users/me/My%20Movies/Caf%C3%A9.mp4"),
            Some(PathBuf::from("/Users/me/My Movies/Café.mp4"))
        );
        assert_eq!(
            url_path("file://localhost/tmp/a.mkv"),
            Some(PathBuf::from("/tmp/a.mkv"))
        );
        assert_eq!(
            url_path("magnet:?xt=urn:btih:abc"),
            Some(PathBuf::from("magnet:?xt=urn:btih:abc"))
        );
        assert_eq!(url_path("https://example.com/a.mp4"), None);
        assert_eq!(url_path("file:///bad%2"), None);
    }

    #[test]
    fn flick_links_play_only_web_links() {
        assert_eq!(
            stream_url("flick://open?url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3Dabc"),
            Some("https://www.youtube.com/watch?v=abc".to_owned())
        );
        assert_eq!(
            stream_url("flick://open?url=http://example.com/a.mp4"),
            Some("http://example.com/a.mp4".to_owned())
        );
        for refused in [
            "flick://open?url=file:///etc/passwd",
            "flick://open?url=av://lavfi:anullsrc",
            "flick://open?url=",
            "flick://open",
            "flick://delete?url=https://example.com",
            "https://example.com",
            "flick://open?url=not a url",
        ] {
            assert_eq!(stream_url(refused), None, "{refused}");
        }
    }

    #[test]
    fn loop_key_sets_start_then_ordered_end_then_clears() {
        assert_eq!(loop_step(None, None, 4.), LoopStep::Start(4.));
        assert_eq!(loop_step(Some(4.), None, 9.), LoopStep::Span(4., 9.));
        assert_eq!(loop_step(Some(4.), None, 1.), LoopStep::Span(1., 4.));
        assert_eq!(loop_step(Some(4.), None, 4.05), LoopStep::Start(4.));
        assert_eq!(loop_step(Some(1.), Some(4.), 2.), LoopStep::Clear);
        // A stray end without a start starts over.
        assert_eq!(loop_step(None, Some(4.), 2.), LoopStep::Start(2.));
    }
}
