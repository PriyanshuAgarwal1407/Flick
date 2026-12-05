(() => {
  "use strict";

  const $ = (id) => document.getElementById(id);
  const toastHost = $("toasts");

  const toast = (msg, ms = 2200) => {
    if (!toastHost) return;
    const el = document.createElement("div");
    el.className = "toast";
    el.textContent = msg;
    toastHost.appendChild(el);
    setTimeout(() => {
      el.style.opacity = "0";
      el.style.transition = "opacity .2s";
      setTimeout(() => el.remove(), 220);
    }, ms);
  };

  // —— chrome ——
  const header = $("header");
  const progress = $("scrollProgress");
  const menuBtn = $("menuBtn");
  const mobileNav = $("mobileNav");

  const onScroll = () => {
    const y = window.scrollY || 0;
    header?.classList.toggle("is-scrolled", y > 10);
    if (progress) {
      const max = document.documentElement.scrollHeight - window.innerHeight;
      progress.style.width = `${max > 0 ? (y / max) * 100 : 0}%`;
    }
  };
  window.addEventListener("scroll", onScroll, { passive: true });
  onScroll();

  const closeMobileNav = () => {
    if (!mobileNav) return;
    mobileNav.hidden = true;
    menuBtn?.setAttribute("aria-expanded", "false");
  };

  menuBtn?.addEventListener("click", () => {
    if (!mobileNav) return;
    const open = mobileNav.hidden;
    mobileNav.hidden = !open;
    menuBtn.setAttribute("aria-expanded", String(open));
  });
  mobileNav?.querySelectorAll("a").forEach((a) => a.addEventListener("click", closeMobileNav));

  if ("IntersectionObserver" in window) {
    const io = new IntersectionObserver(
      (entries) => {
        entries.forEach((e) => {
          if (e.isIntersecting) {
            e.target.classList.add("is-in");
            io.unobserve(e.target);
          }
        });
      },
      { threshold: 0.1 }
    );
    document.querySelectorAll(".reveal").forEach((el) => io.observe(el));

    const navLinks = document.querySelectorAll(".nav a[data-nav]");
    const spy = new IntersectionObserver(
      (entries) => {
        entries.forEach((e) => {
          if (!e.isIntersecting) return;
          navLinks.forEach((a) => a.classList.toggle("active", a.dataset.nav === e.target.id));
        });
      },
      { rootMargin: "-35% 0px -55% 0px" }
    );
    ["studio", "features", "install", "shortcuts", "download", "faq"].forEach((id) => {
      const el = document.getElementById(id);
      if (el) spy.observe(el);
    });
  } else {
    document.querySelectorAll(".reveal").forEach((el) => el.classList.add("is-in"));
  }

  // —— install tabs + copy ——
  $("installTabs")?.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-tab]");
    if (!btn) return;
    const target = btn.dataset.tab;
    $("installTabs").querySelectorAll("[data-tab]").forEach((b) => {
      const on = b === btn;
      b.classList.toggle("active", on);
      b.setAttribute("aria-selected", String(on));
    });
    document.querySelectorAll(".install-panel").forEach((panel) => {
      panel.classList.toggle("hidden", panel.dataset.panel !== target);
    });
  });

  document.querySelectorAll(".copy-btn").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const text = btn.dataset.copy || "";
      try {
        await navigator.clipboard.writeText(text);
        toast("Copied to clipboard");
      } catch {
        toast("Copy failed");
      }
    });
  });

  // —— studio ——
  const sources = {
    sintel: {
      title: "Sintel Trailer · HD",
      url: "https://media.w3.org/2010/05/sintel/trailer_hd.mp4",
    },
    flower: {
      title: "MDN Flower · demo",
      url: "https://interactive-examples.mdn.mozilla.net/media/cc0-videos/flower.mp4",
    },
    bunny: {
      title: "Big Buck Bunny · clip",
      url: "https://www.w3schools.com/html/mov_bbb.mp4",
    },
  };

  const video = $("video");
  const player = $("player");
  const stage = $("stage");
  const homeView = $("homeView");
  const mediaTitle = $("mediaTitle");
  const osdEl = $("osd");
  const clipSelect = $("clipSelect");
  const fileInput = $("fileInput");
  const seek = $("seek");
  const seekFill = $("seekFill");
  const seekBuf = $("seekBuf");
  const seekThumb = $("seekThumb");
  const seekTip = $("seekTip");
  const abRange = $("abRange");
  const bookmarkLayer = $("bookmarkLayer");
  const vol = $("vol");
  const volFill = $("volFill");
  const volThumb = $("volThumb");
  const timeCur = $("timeCur");
  const timeDur = $("timeDur");
  const playBtn = $("playBtn");
  const menuPanel = $("menuPanel");
  const menuToggle = $("menuToggle");
  const ctxMenu = $("ctxMenu");
  const dragOverlay = $("dragOverlay");
  const aspectBadge = $("aspectBadge");
  const loopBadge = $("loopBadge");
  const bookmarkCountBadge = $("bookmarkCountBadge");
  const shortcutBoard = $("shortcutBoard");
  const stageLoading = $("stageLoading");
  const statsOverlay = $("statsOverlay");
  const studioStatusText = $("studioStatusText");
  const speedCycleBtn = $("speedCycleBtn");
  const muteBtn = $("muteBtn");

  let activeKey = "sintel";
  let localUrl = null;
  let scrubbing = false;
  let audioCtx = null;
  let eqFilters = [];
  let eqBypassed = false;
  let abPointA = null;
  let abPointB = null;
  let bookmarks = [];
  let keymap = "flick";
  let frameCount = 0;
  let lastFrameTs = performance.now();
  let fps = 0;
  const clipKeys = ["sintel", "flower", "bunny"];
  const speedSteps = [0.5, 0.75, 1, 1.25, 1.5, 2];

  const KEYMAPS = {
    flick: [
      { key: "space", label: "Space", desc: "Play / Pause" },
      { key: "arrowleft", label: "←", desc: "Seek −5s" },
      { key: "arrowright", label: "→", desc: "Seek +5s" },
      { key: "z", label: "Z", desc: "−10s" },
      { key: "x", label: "X", desc: "+10s" },
      { key: "s", label: "S", desc: "Slower" },
      { key: "d", label: "D", desc: "Faster" },
      { key: "g", label: "G", desc: "2× boost" },
      { key: "b", label: "B", desc: "Bookmark" },
      { key: "m", label: "M", desc: "Mute" },
      { key: "f", label: "F", desc: "Fullscreen" },
      { key: "i", label: "I", desc: "Stats" },
    ],
    mpv: [
      { key: "space", label: "Space", desc: "Play / Pause" },
      { key: "arrowleft", label: "←", desc: "Seek −5s" },
      { key: "arrowright", label: "→", desc: "Seek +5s" },
      { key: "[", label: "[", desc: "Mark A" },
      { key: "]", label: "]", desc: "Mark B" },
      { key: "s", label: "S", desc: "Slower" },
      { key: "d", label: "D", desc: "Faster" },
      { key: "g", label: "G", desc: "2× boost" },
      { key: "b", label: "B", desc: "Bookmark" },
      { key: "m", label: "M", desc: "Mute" },
      { key: "f", label: "F", desc: "Fullscreen" },
      { key: "i", label: "I", desc: "Stats" },
    ],
    vlc: [
      { key: "space", label: "Space", desc: "Play / Pause" },
      { key: "arrowleft", label: "←", desc: "Seek −10s" },
      { key: "arrowright", label: "→", desc: "Seek +10s" },
      { key: "z", label: "Z", desc: "−10s" },
      { key: "x", label: "X", desc: "+10s" },
      { key: "[", label: "[", desc: "Slower" },
      { key: "]", label: "]", desc: "Faster" },
      { key: "g", label: "G", desc: "2× boost" },
      { key: "b", label: "B", desc: "Bookmark" },
      { key: "m", label: "M", desc: "Mute" },
      { key: "f", label: "F", desc: "Fullscreen" },
      { key: "i", label: "I", desc: "Stats" },
    ],
  };

  const SHORTCUT_HELP = [
    ["Play / Pause", "Space"],
    ["Seek ±5s", "← →"],
    ["Seek ±10s", "Z X"],
    ["Speed ±0.1", "S D"],
    ["Reset 1×", "R"],
    ["Toggle 2×", "G"],
    ["A–B mark / clear", "[ ] \\"],
    ["Bookmark", "B"],
    ["Next bookmark", "Ctrl+J"],
    ["Mute", "M"],
    ["PiP", "P"],
    ["Stats", "I"],
    ["Fullscreen", "F"],
    ["Command palette", "Ctrl+K"],
    ["Frame step (paused)", ", ."],
  ];

  const fmt = (s) => {
    if (!s || Number.isNaN(s)) return "00:00";
    const m = Math.floor(s / 60);
    const sec = Math.floor(s % 60);
    return `${String(m).padStart(2, "0")}:${String(sec).padStart(2, "0")}`;
  };

  const setStatus = (text) => {
    if (studioStatusText) studioStatusText.textContent = text;
  };

  const osd = (text) => {
    if (!osdEl) return;
    osdEl.textContent = text;
    osdEl.classList.add("show");
    clearTimeout(osd._t);
    osd._t = setTimeout(() => osdEl.classList.remove("show"), 1100);
  };

  const pulseKey = (key) => {
    const card = shortcutBoard?.querySelector(`[data-key="${key}"]`);
    if (!card) return;
    card.classList.add("is-hot");
    clearTimeout(card._t);
    card._t = setTimeout(() => card.classList.remove("is-hot"), 450);
  };

  const setLoading = (on) => {
    stageLoading?.classList.toggle("hidden", !on);
    player?.classList.toggle("is-loading", on);
  };

  const setPlayingUi = (playing) => {
    player?.classList.toggle("is-paused", !playing);
    document.querySelectorAll(".icon-play").forEach((el) => el.classList.toggle("hidden", playing));
    document.querySelectorAll(".icon-pause").forEach((el) => el.classList.toggle("hidden", !playing));
  };

  const hideHome = () => homeView?.classList.add("hidden");
  const showHome = () => {
    homeView?.classList.remove("hidden");
    setLoading(false);
    video?.pause();
    if (mediaTitle) mediaTitle.textContent = "Welcome to Flick";
    setPlayingUi(false);
    setStatus(`Ready · ${keymap} keymap`);
  };

  const updateAbUi = () => {
    const active = abPointA != null && abPointB != null && video?.duration;
    loopBadge?.classList.toggle("hidden", !active);
    abRange?.classList.toggle("hidden", !active);
    if (active) {
      const a = Math.min(abPointA, abPointB);
      const b = Math.max(abPointA, abPointB);
      const dur = video.duration || 1;
      abRange.style.left = `${(a / dur) * 100}%`;
      abRange.style.width = `${((b - a) / dur) * 100}%`;
      $("stLoop") && ($("stLoop").textContent = `${fmt(a)} → ${fmt(b)}`);
    } else if ($("stLoop")) {
      $("stLoop").textContent = abPointA != null ? `A @ ${fmt(abPointA)}` : "Off";
    }
  };

  const renderBookmarks = () => {
    if (!bookmarkLayer) return;
    bookmarkLayer.innerHTML = "";
    const dur = video?.duration || 0;
    bookmarks.forEach((t, i) => {
      if (!dur) return;
      const mark = document.createElement("button");
      mark.type = "button";
      mark.className = "bm-tick";
      mark.style.left = `${(t / dur) * 100}%`;
      mark.style.pointerEvents = "auto";
      mark.title = `Bookmark ${i + 1} · ${fmt(t)}`;
      mark.addEventListener("click", (e) => {
        e.stopPropagation();
        video.currentTime = t;
        osd(`BM ${i + 1}`);
      });
      bookmarkLayer.appendChild(mark);
    });
    const n = bookmarks.length;
    bookmarkCountBadge?.classList.toggle("hidden", n === 0);
    if (bookmarkCountBadge) bookmarkCountBadge.textContent = `${n} BM`;
    if ($("stBookmarks")) $("stBookmarks").textContent = String(n);
  };

  const addBookmark = () => {
    if (!video?.duration) return;
    const t = video.currentTime;
    if (bookmarks.some((b) => Math.abs(b - t) < 0.35)) {
      toast("Bookmark already nearby");
      return;
    }
    bookmarks.push(t);
    bookmarks.sort((a, b) => a - b);
    renderBookmarks();
    osd(`Bookmark · ${fmt(t)}`);
    pulseKey("b");
  };

  const clearBookmarks = () => {
    bookmarks = [];
    renderBookmarks();
    toast("Bookmarks cleared");
  };

  const jumpBookmark = (dir) => {
    if (!bookmarks.length || !video) return;
    const t = video.currentTime;
    let next = null;
    if (dir > 0) next = bookmarks.find((b) => b > t + 0.2);
    else {
      for (let i = bookmarks.length - 1; i >= 0; i--) {
        if (bookmarks[i] < t - 0.2) {
          next = bookmarks[i];
          break;
        }
      }
    }
    if (next == null) next = dir > 0 ? bookmarks[0] : bookmarks[bookmarks.length - 1];
    video.currentTime = next;
    osd(`Bookmark · ${fmt(next)}`);
  };

  const setAbA = () => {
    if (!video) return;
    abPointA = video.currentTime;
    if (abPointB != null && abPointB <= abPointA) abPointB = null;
    updateAbUi();
    osd(`A · ${fmt(abPointA)}`);
    pulseKey("[");
  };

  const setAbB = () => {
    if (!video) return;
    if (abPointA == null) {
      abPointA = 0;
    }
    abPointB = Math.max(video.currentTime, abPointA + 0.25);
    updateAbUi();
    osd(`B · ${fmt(abPointB)}`);
    pulseKey("]");
    setStatus("A–B loop armed");
  };

  const clearAb = () => {
    abPointA = null;
    abPointB = null;
    updateAbUi();
    osd("A–B cleared");
    setStatus(`Ready · ${keymap} keymap`);
  };

  const cycleAb = () => {
    if (abPointA == null) setAbA();
    else if (abPointB == null) setAbB();
    else clearAb();
  };

  const updateStats = () => {
    if (!video || statsOverlay?.classList.contains("hidden")) return;
    const src = sources[activeKey]?.title || mediaTitle?.textContent || "—";
    if ($("stSource")) $("stSource").textContent = src;
    if ($("stRes")) {
      $("stRes").textContent =
        video.videoWidth && video.videoHeight ? `${video.videoWidth}×${video.videoHeight}` : "—";
    }
    if ($("stSpeed")) {
      $("stSpeed").textContent = `${video.playbackRate.toFixed(2)}× · ${Math.round(video.volume * 100)}%`;
    }
    if ($("stBuf") && video.buffered?.length && video.duration) {
      const end = video.buffered.end(video.buffered.length - 1);
      $("stBuf").textContent = `${Math.round((end / video.duration) * 100)}%`;
    }
    if ($("stFrames")) $("stFrames").textContent = `${Math.round(fps)} fps · #${frameCount}`;
    if ($("stPipe")) $("stPipe").textContent = "HTML5 · CSS Filter · WebAudio EQ";
  };

  const toggleStats = (force) => {
    if (!statsOverlay) return;
    const show = force ?? statsOverlay.classList.contains("hidden");
    statsOverlay.classList.toggle("hidden", !show);
    $("statsBtn")?.classList.toggle("is-on", show);
    if (show) updateStats();
    osd(show ? "Stats on" : "Stats off");
    pulseKey("i");
  };

  const loadClip = (key, { quiet = false, autoplay = false } = {}) => {
    if (localUrl && key !== "custom") {
      URL.revokeObjectURL(localUrl);
      localUrl = null;
    }
    activeKey = key;
    const data = sources[key];
    if (!data || !video) return;
    hideHome();
    setLoading(true);
    bookmarks = [];
    abPointA = null;
    abPointB = null;
    updateAbUi();
    renderBookmarks();
    if (mediaTitle) mediaTitle.textContent = data.title;
    video.src = data.url;
    video.load();
    if (clipSelect && key !== "custom") clipSelect.value = key;
    if (!quiet) toast(`Loaded ${data.title.split("·")[0].trim()}`);
    setStatus(`Loaded · ${data.title.split("·")[0].trim()}`);
    if (autoplay) video.play().catch(() => setPlayingUi(false));
  };

  const loadFile = (file) => {
    if (!file) return;
    if (localUrl) URL.revokeObjectURL(localUrl);
    localUrl = URL.createObjectURL(file);
    sources.custom = { title: `${file.name} · local`, url: localUrl };
    if (clipSelect) clipSelect.value = "custom";
    loadClip("custom", { autoplay: true });
  };

  const togglePlay = () => {
    if (!video) return;
    hideHome();
    if (video.paused) {
      video.play().catch(() => {});
      osd("Play");
    } else {
      video.pause();
      osd("Pause");
    }
    pulseKey("space");
  };

  const stepClip = (delta) => {
    const i = clipKeys.indexOf(activeKey === "custom" ? "sintel" : activeKey);
    const next = clipKeys[(i + delta + clipKeys.length) % clipKeys.length];
    loadClip(next, { autoplay: true });
  };

  const setSpeed = (rate) => {
    if (!video) return;
    const r = Math.round(rate * 100) / 100;
    video.playbackRate = r;
    document.querySelectorAll("#speedPills button").forEach((b) => {
      b.classList.toggle("active", Number(b.dataset.speed) === r);
    });
    if (speedCycleBtn) {
      speedCycleBtn.textContent = `${r.toFixed(1)}×`;
      speedCycleBtn.classList.toggle("is-boost", r >= 1.5);
    }
    osd(`Speed ${r.toFixed(1)}×`);
  };

  const cycleSpeed = () => {
    if (!video) return;
    const i = speedSteps.findIndex((s) => Math.abs(s - video.playbackRate) < 0.05);
    setSpeed(speedSteps[(i + 1) % speedSteps.length]);
  };

  const setAspect = (aspect) => {
    if (!video) return;
    video.className = `stage-video aspect-${aspect}`;
    const label = aspect.replace("-", ":").toUpperCase();
    if (aspectBadge) aspectBadge.textContent = label === "FILL" ? "FILL" : label;
    document.querySelectorAll("#aspectPills button").forEach((b) => {
      b.classList.toggle("active", b.dataset.aspect === aspect);
    });
    osd(`Aspect ${label}`);
  };

  const updateProgress = () => {
    if (!video || scrubbing) return;
    const dur = video.duration || 1;
    const pct = ((video.currentTime || 0) / dur) * 100;
    if (seekFill) seekFill.style.width = `${pct}%`;
    if (seekThumb) seekThumb.style.left = `${pct}%`;
    if (timeCur) timeCur.textContent = fmt(video.currentTime);
    if (timeDur) timeDur.textContent = fmt(video.duration);
    seek?.setAttribute("aria-valuenow", String(Math.round(pct)));

    if (abPointA != null && abPointB != null && !video.paused) {
      const a = Math.min(abPointA, abPointB);
      const b = Math.max(abPointA, abPointB);
      if (video.currentTime >= b) video.currentTime = a;
    }
    updateStats();
  };

  const bindSlider = (el, onRatio, opts = {}) => {
    if (!el) return;
    let active = false;
    const ratioFromEvent = (e) => {
      const rect = el.getBoundingClientRect();
      return Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    };
    el.addEventListener("pointerdown", (e) => {
      if (e.target.closest(".bm-tick")) return;
      active = true;
      el.classList.add("is-scrub");
      el.setPointerCapture(e.pointerId);
      if (opts.onStart) opts.onStart();
      onRatio(ratioFromEvent(e), e);
    });
    el.addEventListener("pointermove", (e) => {
      if (opts.onMove) opts.onMove(ratioFromEvent(e), e);
      if (!active) return;
      onRatio(ratioFromEvent(e), e);
    });
    const stop = (e) => {
      if (!active) return;
      active = false;
      el.classList.remove("is-scrub");
      try {
        el.releasePointerCapture(e.pointerId);
      } catch (_) {}
      if (opts.onEnd) opts.onEnd();
    };
    el.addEventListener("pointerup", stop);
    el.addEventListener("pointercancel", stop);
  };

  bindSlider(
    seek,
    (r) => {
      if (!video?.duration) return;
      video.currentTime = r * video.duration;
      if (seekFill) seekFill.style.width = `${r * 100}%`;
      if (seekThumb) seekThumb.style.left = `${r * 100}%`;
      if (timeCur) timeCur.textContent = fmt(video.currentTime);
    },
    {
      onStart: () => {
        scrubbing = true;
      },
      onEnd: () => {
        scrubbing = false;
      },
      onMove: (r) => {
        if (seekTip && video?.duration) {
          seekTip.style.left = `${r * seek.getBoundingClientRect().width}px`;
          seekTip.textContent = fmt(r * video.duration);
        }
      },
    }
  );

  const setVolume = (v) => {
    if (!video) return;
    video.volume = Math.max(0, Math.min(1, v));
    video.muted = video.volume === 0;
    if (volFill) volFill.style.width = `${video.volume * 100}%`;
    if (volThumb) volThumb.style.left = `${video.volume * 100}%`;
    vol?.setAttribute("aria-valuenow", String(Math.round(video.volume * 100)));
    const muted = video.muted || video.volume === 0;
    muteBtn?.classList.toggle("is-muted", muted);
    muteBtn?.setAttribute("aria-label", muted ? "Unmute" : "Mute");
    muteBtn?.querySelector(".icon-vol")?.classList.toggle("hidden", muted);
    muteBtn?.querySelector(".icon-muted")?.classList.toggle("hidden", !muted);
  };
  setVolume(0.85);
  bindSlider(vol, setVolume);

  const toggleFs = () => {
    if (!document.fullscreenElement) {
      player?.requestFullscreen?.().catch(() => {});
      osd("Fullscreen");
    } else {
      document.exitFullscreen?.().catch(() => {});
      osd("Exit fullscreen");
    }
    pulseKey("f");
  };

  const togglePip = async () => {
    if (!video) return;
    try {
      if (document.pictureInPictureElement) {
        await document.exitPictureInPicture();
        osd("PiP off");
      } else {
        await video.requestPictureInPicture();
        osd("PiP on");
      }
    } catch {
      toast("Picture-in-Picture unavailable");
    }
  };

  const ripple = (el) => {
    if (!el) return;
    el.classList.add("on");
    setTimeout(() => el.classList.remove("on"), 380);
  };

  const stepFrame = (dir) => {
    if (!video || !video.paused) return;
    video.currentTime = Math.max(0, Math.min(video.duration || 0, video.currentTime + dir * (1 / 24)));
    osd(dir < 0 ? "Frame −" : "Frame +");
  };

  // playback events
  video?.addEventListener("play", () => {
    setPlayingUi(true);
    setLoading(false);
    setStatus("Playing");
  });
  video?.addEventListener("pause", () => {
    setPlayingUi(false);
    setStatus("Paused");
  });
  video?.addEventListener("waiting", () => setLoading(true));
  video?.addEventListener("playing", () => setLoading(false));
  video?.addEventListener("canplay", () => setLoading(false));
  video?.addEventListener("timeupdate", updateProgress);
  video?.addEventListener("loadedmetadata", () => {
    updateProgress();
    renderBookmarks();
    updateStats();
  });
  video?.addEventListener("error", () => {
    setLoading(false);
    toast("Couldn’t load this clip — try another or open a local file");
  });
  video?.addEventListener("progress", () => {
    if (!video?.buffered?.length || !video.duration) return;
    const end = video.buffered.end(video.buffered.length - 1);
    if (seekBuf) seekBuf.style.width = `${Math.min(100, (end / video.duration) * 100)}%`;
  });

  const tickFps = () => {
    frameCount += 1;
    const now = performance.now();
    if (now - lastFrameTs >= 1000) {
      fps = frameCount / ((now - lastFrameTs) / 1000);
      frameCount = 0;
      lastFrameTs = now;
      updateStats();
    }
    if (!video?.paused) requestAnimationFrame(tickFps);
  };
  video?.addEventListener("play", () => requestAnimationFrame(tickFps));

  // controls
  playBtn?.addEventListener("click", togglePlay);
  $("prevBtn")?.addEventListener("click", () => stepClip(-1));
  $("nextBtn")?.addEventListener("click", () => stepClip(1));
  $("fsBtn")?.addEventListener("click", toggleFs);
  $("fsCtlBtn")?.addEventListener("click", toggleFs);
  $("pipBtn")?.addEventListener("click", togglePip);
  $("speedCycleBtn")?.addEventListener("click", cycleSpeed);
  $("abBtn")?.addEventListener("click", cycleAb);
  $("bookmarkBtn")?.addEventListener("click", addBookmark);
  $("statsBtn")?.addEventListener("click", () => toggleStats());
  $("closeStatsBtn")?.addEventListener("click", () => toggleStats(false));

  muteBtn?.addEventListener("click", () => {
    if (!video) return;
    if (video.muted || video.volume === 0) setVolume(0.85);
    else setVolume(0);
    osd(video.muted || video.volume === 0 ? "Mute" : "Unmute");
    pulseKey("m");
  });

  $("loadFileBtn")?.addEventListener("click", () => fileInput?.click());
  $("homeFileBtn")?.addEventListener("click", () => fileInput?.click());
  $("homePlayBtn")?.addEventListener("click", () => {
    loadClip("sintel", { quiet: true, autoplay: true });
    osd("Play");
    toast("Playing Sintel trailer");
  });
  $("homeBtn")?.addEventListener("click", showHome);
  fileInput?.addEventListener("change", (e) => loadFile(e.target.files?.[0]));
  clipSelect?.addEventListener("change", (e) => {
    if (e.target.value === "custom") fileInput?.click();
    else loadClip(e.target.value, { autoplay: true });
  });
  document.querySelectorAll(".recent-list button").forEach((btn) => {
    btn.addEventListener("click", () => loadClip(btn.dataset.clip, { autoplay: true }));
  });

  // menus
  const closeMenus = () => {
    menuPanel?.classList.add("hidden");
    menuToggle?.classList.remove("is-on");
    menuToggle?.setAttribute("aria-expanded", "false");
    ctxMenu?.classList.add("hidden");
  };

  menuToggle?.addEventListener("click", (e) => {
    e.stopPropagation();
    const open = menuPanel?.classList.toggle("hidden") === false;
    menuToggle.classList.toggle("is-on", open);
    menuToggle.setAttribute("aria-expanded", String(open));
  });

  document.addEventListener("click", (e) => {
    if (!e.target.closest("#menuPanel") && !e.target.closest("#menuToggle")) {
      menuPanel?.classList.add("hidden");
      menuToggle?.classList.remove("is-on");
      menuToggle?.setAttribute("aria-expanded", "false");
    }
    if (!e.target.closest("#ctxMenu")) ctxMenu?.classList.add("hidden");
  });

  const openModal = (id) => {
    closeMenus();
    if (id === "eqModal") initEq();
    if (id === "shortcutsModal") renderShortcutsModal();
    $(id)?.classList.remove("hidden");
  };

  menuPanel?.addEventListener("click", (e) => {
    const item = e.target.closest("[data-action],[data-speed],[data-aspect]");
    if (!item) return;
    if (item.dataset.speed) setSpeed(Number(item.dataset.speed));
    if (item.dataset.aspect) setAspect(item.dataset.aspect);
    const a = item.dataset.action;
    if (a === "open-file") fileInput?.click();
    if (a === "home") showHome();
    if (a === "eq") openModal("eqModal");
    if (a === "adjust") openModal("adjustModal");
    if (a === "shortcuts") openModal("shortcutsModal");
    if (a === "stats") toggleStats(true);
    if (a === "palette") openPalette();
    if (a === "clear-bookmarks") clearBookmarks();
    if (a) closeMenus();
  });

  $("eqBtn")?.addEventListener("click", () => openModal("eqModal"));
  $("adjustBtn")?.addEventListener("click", () => openModal("adjustModal"));

  document.querySelectorAll("[data-close]").forEach((btn) => {
    btn.addEventListener("click", () => $(btn.dataset.close)?.classList.add("hidden"));
  });
  document.querySelectorAll(".modal").forEach((modal) => {
    modal.addEventListener("click", (e) => {
      if (e.target === modal) modal.classList.add("hidden");
    });
  });

  // stage gestures
  let clickTimer = null;
  stage?.addEventListener("click", (e) => {
    if (e.target.closest("button, .menu-panel, .modal, .ctx-menu, .stats-overlay, .home-view")) return;
    if (clickTimer) {
      clearTimeout(clickTimer);
      clickTimer = null;
      const rect = stage.getBoundingClientRect();
      const x = e.clientX - rect.left;
      if (x < rect.width * 0.35) {
        video.currentTime = Math.max(0, video.currentTime - 5);
        ripple($("rippleLeft"));
        osd("−5s");
        pulseKey("arrowleft");
      } else if (x > rect.width * 0.65) {
        video.currentTime = Math.min(video.duration || 0, video.currentTime + 5);
        ripple($("rippleRight"));
        osd("+5s");
        pulseKey("arrowright");
      } else toggleFs();
    } else {
      clickTimer = setTimeout(() => {
        clickTimer = null;
        togglePlay();
      }, 220);
    }
  });

  stage?.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    if (!ctxMenu) return;
    const rect = stage.getBoundingClientRect();
    ctxMenu.style.left = `${Math.min(e.clientX - rect.left, rect.width - 220)}px`;
    ctxMenu.style.top = `${Math.min(e.clientY - rect.top, rect.height - 280)}px`;
    ctxMenu.classList.remove("hidden");
  });

  ctxMenu?.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-ctx]");
    if (!btn) return;
    const a = btn.dataset.ctx;
    if (a === "play") togglePlay();
    if (a === "back") {
      video.currentTime = Math.max(0, video.currentTime - 10);
      osd("−10s");
    }
    if (a === "fwd") {
      video.currentTime = Math.min(video.duration || 0, video.currentTime + 10);
      osd("+10s");
    }
    if (a === "loop") cycleAb();
    if (a === "bookmark") addBookmark();
    if (a === "pip") togglePip();
    if (a === "eq") openModal("eqModal");
    if (a === "adjust") openModal("adjustModal");
    if (a === "stats") toggleStats(true);
    if (a === "fs") toggleFs();
    ctxMenu.classList.add("hidden");
  });

  // drag drop
  ["dragenter", "dragover"].forEach((ev) => {
    stage?.addEventListener(ev, (e) => {
      e.preventDefault();
      dragOverlay?.classList.remove("hidden");
    });
  });
  ["dragleave", "drop"].forEach((ev) => {
    stage?.addEventListener(ev, (e) => {
      e.preventDefault();
      dragOverlay?.classList.add("hidden");
    });
  });
  stage?.addEventListener("drop", (e) => {
    const file = e.dataTransfer?.files?.[0];
    if (file?.type.startsWith("video/")) loadFile(file);
    else if (file) toast(`Unsupported: ${file.name}`);
  });

  // EQ
  const freqs = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
  const presets = {
    Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    Bass: [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
    Vocal: [-2, -1, 0, 2, 4, 4, 3, 1, 0, -1],
    Movie: [3, 2, 1, 0, -1, 0, 1, 2, 3, 3],
    LateNight: [4, 3, 2, 1, 0, -1, -2, -3, -4, -5],
  };
  const eqGrid = $("eqGrid");
  if (eqGrid && !eqGrid.children.length) {
    freqs.forEach((f, i) => {
      const col = document.createElement("div");
      col.className = "eq-col";
      col.innerHTML = `<small id="eqV${i}">0dB</small><input type="range" min="-12" max="12" value="0" data-band="${i}"><small>${f < 1000 ? f + "Hz" : f / 1000 + "k"}</small>`;
      eqGrid.appendChild(col);
    });
  }

  const initEq = () => {
    if (audioCtx || !video) return;
    try {
      const AC = window.AudioContext || window.webkitAudioContext;
      audioCtx = new AC();
      const src = audioCtx.createMediaElementSource(video);
      let prev = src;
      eqFilters = freqs.map((f, i) => {
        const filter = audioCtx.createBiquadFilter();
        filter.type = i === 0 ? "lowshelf" : i === freqs.length - 1 ? "highshelf" : "peaking";
        filter.frequency.value = f;
        filter.Q.value = 1.1;
        filter.gain.value = 0;
        prev.connect(filter);
        prev = filter;
        return filter;
      });
      prev.connect(audioCtx.destination);
      eqGrid?.querySelectorAll("input").forEach((input) => {
        input.addEventListener("input", () => {
          const i = Number(input.dataset.band);
          const g = Number(input.value);
          if (eqFilters[i] && !eqBypassed) eqFilters[i].gain.value = g;
          const label = $(`eqV${i}`);
          if (label) label.textContent = `${g > 0 ? "+" : ""}${g}dB`;
        });
      });
      audioCtx.resume?.();
    } catch (err) {
      console.warn("Web Audio unavailable", err);
      toast("Equalizer needs a secure context / supported browser");
    }
  };

  const applyPreset = (name) => {
    initEq();
    const gains = presets[name] || presets.Flat;
    gains.forEach((g, i) => {
      const input = eqGrid?.querySelector(`input[data-band="${i}"]`);
      if (input) {
        input.value = String(g);
        input.dispatchEvent(new Event("input"));
      }
    });
    document.querySelectorAll("#eqPresets button").forEach((b) => {
      b.classList.toggle("active", b.dataset.preset === name);
    });
    toast(`Preset: ${name}`);
  };

  $("eqPresets")?.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-preset]");
    if (btn) applyPreset(btn.dataset.preset);
  });

  $("eqBypassBtn")?.addEventListener("click", () => {
    eqBypassed = !eqBypassed;
    const btn = $("eqBypassBtn");
    btn?.setAttribute("aria-pressed", String(eqBypassed));
    if (btn) btn.textContent = eqBypassed ? "Bypass: On" : "Bypass: Off";
    eqFilters.forEach((f, i) => {
      const input = eqGrid?.querySelector(`input[data-band="${i}"]`);
      f.gain.value = eqBypassed ? 0 : Number(input?.value || 0);
    });
    osd(eqBypassed ? "EQ bypassed" : "EQ active");
  });

  // video adjust
  const adjPresets = {
    Default: { b: 100, c: 100, s: 100 },
    Cinema: { b: 95, c: 110, s: 90 },
    Vivid: { b: 105, c: 115, s: 130 },
    Night: { b: 85, c: 105, s: 80 },
  };

  const applyFilters = () => {
    const b = $("adjB")?.value || 100;
    const c = $("adjC")?.value || 100;
    const s = $("adjS")?.value || 100;
    if ($("adjBV")) $("adjBV").textContent = `${b}%`;
    if ($("adjCV")) $("adjCV").textContent = `${c}%`;
    if ($("adjSV")) $("adjSV").textContent = `${s}%`;
    if (video) video.style.filter = `brightness(${b}%) contrast(${c}%) saturate(${s}%)`;
  };
  ["adjB", "adjC", "adjS"].forEach((id) => $(id)?.addEventListener("input", applyFilters));
  $("adjReset")?.addEventListener("click", () => {
    ["adjB", "adjC", "adjS"].forEach((id) => {
      if ($(id)) $(id).value = "100";
    });
    document.querySelectorAll("#adjPresets button").forEach((b) => {
      b.classList.toggle("active", b.dataset.adj === "Default");
    });
    applyFilters();
    toast("Filters reset");
  });
  $("adjPresets")?.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-adj]");
    if (!btn) return;
    const p = adjPresets[btn.dataset.adj];
    if (!p) return;
    if ($("adjB")) $("adjB").value = String(p.b);
    if ($("adjC")) $("adjC").value = String(p.c);
    if ($("adjS")) $("adjS").value = String(p.s);
    document.querySelectorAll("#adjPresets button").forEach((b) => {
      b.classList.toggle("active", b === btn);
    });
    applyFilters();
    toast(`Look: ${btn.dataset.adj}`);
  });

  // keymaps / shortcut board
  const renderShortcutBoard = () => {
    if (!shortcutBoard) return;
    const items = KEYMAPS[keymap] || KEYMAPS.flick;
    shortcutBoard.innerHTML = items
      .map(
        (item) =>
          `<button type="button" class="key-card" data-key="${item.key}"><kbd>${item.label}</kbd><span>${item.desc}</span></button>`
      )
      .join("");
    setStatus(`Ready · ${keymap} keymap`);
    if ($("shortcutsModalSub")) $("shortcutsModalSub").textContent = `Active preset: ${keymap}`;
  };

  const renderShortcutsModal = () => {
    const grid = $("shortcutsModalGrid");
    if (!grid) return;
    grid.innerHTML = SHORTCUT_HELP.map(
      ([label, keys]) =>
        `<div><span>${label}</span><span>${keys
          .split(" ")
          .map((k) => `<kbd>${k}</kbd>`)
          .join("")}</span></div>`
    ).join("");
    if ($("shortcutsModalSub")) $("shortcutsModalSub").textContent = `Active preset: ${keymap}`;
  };

  $("keymapTabs")?.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-keymap]");
    if (!btn) return;
    keymap = btn.dataset.keymap;
    $("keymapTabs").querySelectorAll("[data-keymap]").forEach((b) => {
      const on = b === btn;
      b.classList.toggle("active", on);
      b.setAttribute("aria-selected", String(on));
    });
    renderShortcutBoard();
    toast(`Keymap: ${keymap}`);
  });

  const runBoardAction = (key) => {
    const seekAmt = keymap === "vlc" ? 10 : 5;
    const map = {
      space: () => togglePlay(),
      arrowleft: () => {
        video.currentTime = Math.max(0, video.currentTime - seekAmt);
        osd(`−${seekAmt}s`);
      },
      arrowright: () => {
        video.currentTime = Math.min(video.duration || 0, video.currentTime + seekAmt);
        osd(`+${seekAmt}s`);
      },
      z: () => {
        video.currentTime = Math.max(0, video.currentTime - 10);
        osd("−10s");
      },
      x: () => {
        video.currentTime = Math.min(video.duration || 0, video.currentTime + 10);
        osd("+10s");
      },
      s: () => setSpeed(Math.max(0.2, video.playbackRate - 0.1)),
      d: () => setSpeed(Math.min(3, video.playbackRate + 0.1)),
      g: () => setSpeed(video.playbackRate === 2 ? 1 : 2),
      b: () => addBookmark(),
      m: () => {
        if (video.muted || video.volume === 0) setVolume(0.85);
        else setVolume(0);
      },
      f: () => toggleFs(),
      i: () => toggleStats(),
      "[": () => (keymap === "vlc" ? setSpeed(Math.max(0.2, video.playbackRate - 0.1)) : setAbA()),
      "]": () => (keymap === "vlc" ? setSpeed(Math.min(3, video.playbackRate + 0.1)) : setAbB()),
    };
    map[key]?.();
    pulseKey(key);
    stage?.focus();
  };

  shortcutBoard?.addEventListener("click", (e) => {
    const card = e.target.closest(".key-card");
    if (!card) return;
    runBoardAction(card.dataset.key);
  });

  // command palette
  const paletteBackdrop = $("paletteBackdrop");
  const paletteInput = $("paletteInput");
  const paletteList = $("paletteList");
  let paletteIndex = 0;
  let paletteItems = [];

  const paletteCommands = () => [
    { id: "play", label: "Play / Pause", hint: "Space", run: togglePlay },
    { id: "sintel", label: "Play Sintel Trailer", hint: "Clip", run: () => loadClip("sintel", { autoplay: true }) },
    { id: "flower", label: "Play MDN Flower", hint: "Clip", run: () => loadClip("flower", { autoplay: true }) },
    { id: "bunny", label: "Play Big Buck Bunny", hint: "Clip", run: () => loadClip("bunny", { autoplay: true }) },
    { id: "open", label: "Open local file…", hint: "Ctrl+O", run: () => fileInput?.click() },
    { id: "home", label: "Back to start", hint: "Home", run: showHome },
    { id: "eq", label: "Open equalizer", hint: "EQ", run: () => openModal("eqModal") },
    { id: "adjust", label: "Video adjust", hint: "Picture", run: () => openModal("adjustModal") },
    { id: "stats", label: "Toggle stats overlay", hint: "I", run: () => toggleStats() },
    { id: "ab", label: "Cycle A–B loop", hint: "[ ]", run: cycleAb },
    { id: "bm", label: "Add bookmark", hint: "B", run: addBookmark },
    { id: "clear-bm", label: "Clear bookmarks", hint: "", run: clearBookmarks },
    { id: "pip", label: "Picture-in-Picture", hint: "P", run: togglePip },
    { id: "fs", label: "Toggle fullscreen", hint: "F", run: toggleFs },
    { id: "mute", label: "Toggle mute", hint: "M", run: () => (video.muted || video.volume === 0 ? setVolume(0.85) : setVolume(0)) },
    { id: "2x", label: "Toggle 2× speed", hint: "G", run: () => setSpeed(video.playbackRate === 2 ? 1 : 2) },
    { id: "shortcuts", label: "Show shortcuts", hint: "?", run: () => openModal("shortcutsModal") },
    { id: "download", label: "Go to Download", hint: "Nav", run: () => { location.hash = "download"; } },
    { id: "features", label: "Go to Features", hint: "Nav", run: () => { location.hash = "features"; } },
  ];

  const renderPalette = (query = "") => {
    if (!paletteList) return;
    const q = query.trim().toLowerCase();
    paletteItems = paletteCommands().filter(
      (c) => !q || c.label.toLowerCase().includes(q) || c.hint.toLowerCase().includes(q)
    );
    paletteIndex = 0;
    if (!paletteItems.length) {
      paletteList.innerHTML = `<div class="palette-empty">No matching commands</div>`;
      return;
    }
    paletteList.innerHTML = paletteItems
      .map(
        (c, i) =>
          `<button type="button" class="palette-item${i === 0 ? " is-selected" : ""}" data-i="${i}" role="option"><span>${c.label}</span><small>${c.hint}</small></button>`
      )
      .join("");
  };

  const openPalette = () => {
    closeMenus();
    closeMobileNav();
    paletteBackdrop?.classList.remove("hidden");
    renderPalette("");
    if (paletteInput) {
      paletteInput.value = "";
      paletteInput.focus();
    }
  };

  const closePalette = () => {
    paletteBackdrop?.classList.add("hidden");
  };

  const runPalette = (i = paletteIndex) => {
    const item = paletteItems[i];
    if (!item) return;
    closePalette();
    item.run();
  };

  $("cmdTrigger")?.addEventListener("click", openPalette);
  $("cmdTitleBtn")?.addEventListener("click", openPalette);
  $("mobileCmdBtn")?.addEventListener("click", () => {
    closeMobileNav();
    openPalette();
  });
  paletteBackdrop?.addEventListener("click", (e) => {
    if (e.target === paletteBackdrop) closePalette();
  });
  paletteInput?.addEventListener("input", () => renderPalette(paletteInput.value));
  paletteList?.addEventListener("click", (e) => {
    const item = e.target.closest("[data-i]");
    if (!item) return;
    runPalette(Number(item.dataset.i));
  });

  document.querySelectorAll("[data-hero-action]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const a = btn.dataset.heroAction;
      if (a === "palette") openPalette();
      if (a === "play-demo") {
        location.hash = "studio";
        loadClip("sintel", { quiet: true, autoplay: true });
        toast("Playing Sintel trailer");
      }
      if (a === "stats") {
        location.hash = "studio";
        hideHome();
        toggleStats(true);
      }
    });
  });

  // keyboard
  window.addEventListener("keydown", (e) => {
    const tag = document.activeElement?.tagName;
    const inPalette = paletteBackdrop && !paletteBackdrop.classList.contains("hidden");

    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      if (inPalette) closePalette();
      else openPalette();
      return;
    }

    if (inPalette) {
      if (e.key === "Escape") {
        e.preventDefault();
        closePalette();
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        paletteIndex = Math.min(paletteItems.length - 1, paletteIndex + 1);
        renderPalette(paletteInput?.value || "");
        paletteList?.querySelectorAll(".palette-item").forEach((el, i) => {
          el.classList.toggle("is-selected", i === paletteIndex);
        });
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        paletteIndex = Math.max(0, paletteIndex - 1);
        paletteList?.querySelectorAll(".palette-item").forEach((el, i) => {
          el.classList.toggle("is-selected", i === paletteIndex);
        });
      } else if (e.key === "Enter") {
        e.preventDefault();
        runPalette();
      }
      return;
    }

    if (["INPUT", "SELECT", "TEXTAREA"].includes(tag)) return;

    const key = e.key.toLowerCase();

    if ((e.ctrlKey || e.metaKey) && key === "o") {
      e.preventDefault();
      fileInput?.click();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && key === "j") {
      e.preventDefault();
      jumpBookmark(1);
      return;
    }

    if (key === " " || (key === "k" && !e.ctrlKey && !e.metaKey)) {
      e.preventDefault();
      togglePlay();
    } else if (key === "arrowleft") {
      e.preventDefault();
      const amt = e.shiftKey ? 30 : keymap === "vlc" ? 10 : 5;
      video.currentTime = Math.max(0, video.currentTime - amt);
      osd(`−${amt}s`);
      pulseKey("arrowleft");
    } else if (key === "arrowright") {
      e.preventDefault();
      const amt = e.shiftKey ? 30 : keymap === "vlc" ? 10 : 5;
      video.currentTime = Math.min(video.duration || 0, video.currentTime + amt);
      osd(`+${amt}s`);
      pulseKey("arrowright");
    } else if (key === "z") {
      video.currentTime = Math.max(0, video.currentTime - 10);
      osd("−10s");
      pulseKey("z");
    } else if (key === "x") {
      video.currentTime = Math.min(video.duration || 0, video.currentTime + 10);
      osd("+10s");
      pulseKey("x");
    } else if (key === "s") {
      setSpeed(Math.max(0.2, video.playbackRate - 0.1));
      pulseKey("s");
    } else if (key === "d") {
      setSpeed(Math.min(3, video.playbackRate + 0.1));
      pulseKey("d");
    } else if (key === "r") {
      setSpeed(1);
    } else if (key === "g") {
      setSpeed(video.playbackRate === 2 ? 1 : 2);
      pulseKey("g");
    } else if (key === "[") {
      if (keymap === "vlc") setSpeed(Math.max(0.2, video.playbackRate - 0.1));
      else setAbA();
    } else if (key === "]") {
      if (keymap === "vlc") setSpeed(Math.min(3, video.playbackRate + 0.1));
      else setAbB();
    } else if (key === "\\") {
      clearAb();
    } else if (key === "b") {
      addBookmark();
    } else if (key === "m") {
      if (video.muted || video.volume === 0) setVolume(0.85);
      else setVolume(0);
      pulseKey("m");
    } else if (key === "p") {
      togglePip();
    } else if (key === "i") {
      toggleStats();
    } else if (key === "f") {
      e.preventDefault();
      toggleFs();
    } else if (key === ",") {
      stepFrame(-1);
    } else if (key === ".") {
      stepFrame(1);
    } else if (key === "?" || (e.shiftKey && key === "/")) {
      openModal("shortcutsModal");
    } else if (key === "escape") {
      document.querySelectorAll(".modal").forEach((m) => m.classList.add("hidden"));
      if (statsOverlay && !statsOverlay.classList.contains("hidden")) toggleStats(false);
      closeMenus();
      closePalette();
    }
  });

  // boot
  renderShortcutBoard();
  setPlayingUi(false);
  loadClip("sintel", { quiet: true });
  showHome();
})();
