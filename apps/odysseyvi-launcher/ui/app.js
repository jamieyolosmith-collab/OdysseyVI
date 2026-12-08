// OdysseyVI Launcher
// - Working Performance / Balanced / High Quality / 4K Native modes (DLSS & native fallback)
// - GTA VI PC Native Controls Menu + Scaleform vector keyboard glyphs (live reload in <=1 s)
// - Win+Alt+V global In-Game Menu with Live vs Requires-Restart enforcement
"use strict";

(function () {
  const S = window.STR;
  const fmt = window.fmt;
  const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
  const requiredConsole = {
    performance: "series-s",
    "high-quality": "series-x",
    "native-4k": "series-x",
  };

  function h(tag, attrs, ...kids) {
    const el = document.createElement(tag);
    if (attrs) {
      for (const [k, v] of Object.entries(attrs)) {
        if (v == null || v === false) continue;
        if (k === "class") el.className = v;
        else if (k === "text") el.textContent = v;
        else if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
        else el.setAttribute(k, v === true ? "" : v);
      }
    }
    for (const kid of kids.flat()) {
      if (kid == null || kid === false) continue;
      el.append(kid instanceof Node ? kid : document.createTextNode(String(kid)));
    }
    return el;
  }

  const ICONS = {
    play: ["M7 4.5v15l12-7.5z", true],
    stop: ["M6.5 6.5h11v11h-11z", true],
    graphics: ["M3 5h18v12H3z M8 21h8 M12 17v4"],
    trainer: ["M12 3l7 3v6c0 4-3 7.5-7 9-4-1.5-7-5-7-9V6z M9 12l2 2 4-4"],
    multiplayer: ["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z M3.5 9h17 M3.5 15h17 M12 3c-2.6 2.6-3.8 5.7-3.8 9s1.2 6.4 3.8 9 M12 3c2.6 2.6 3.8 5.7 3.8 9s-1.2 6.4-3.8 9"],
    easy: ["M4 7h10 M18 7h2 M16 5v4 M4 12h4 M12 12h8 M10 10v4 M4 17h12 M20 17h0 M18 15v4"],
    controls: ["M3 7h18v10H3z M7 10.5h.01 M10.5 10.5h.01 M14 10.5h.01 M17.5 10.5h.01 M7 14h10"],
    engine: ["M4 17a8 8 0 1 1 16 0 M12 17l4.5-5.5 M7 17h.01 M17 17h.01"],
    cache: ["M13 2.5L4.5 14H11l-1 7.5L19 10h-6.5z"],
    advanced: ["M12 9a3 3 0 1 0 0 6a3 3 0 1 0 0-6 M12 2.5v3 M12 18.5v3 M2.5 12h3 M18.5 12h3"],
    community: ["M8 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6z M16 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6z M2.5 19.5c.8-3 3-4.5 5.5-4.5s4.7 1.5 5.5 4.5 M13.5 15.2c.8-.2 1.6-.2 2.5-.2 2.5 0 4.7 1.5 5.5 4.5"],
    check: ["M5 12.5l4.5 4.5L19 7.5"],
    warn: ["M12 3.5l9.5 16.5h-19z M12 10v4.5 M12 17.2h.01"],
    info: ["M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18 M12 11v5.5 M12 7.7h.01"],
    refresh: ["M20 11a8 8 0 0 0-14.3-4.9L4 8 M4 4v4h4 M4 13a8 8 0 0 0 14.3 4.9L20 16 M20 20v-4h-4"],
    captures: ["M4 8.5h3l1.5-2.5h7L17 8.5h3v10H4z M12 11a3 3 0 1 0 0 6a3 3 0 1 0 0-6"],
    activity: ["M3.5 12h4l2.5-6 4 12 2.5-6h4"],
    profile: ["M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8z M4.5 20.5c1.2-3.6 4.1-5.5 7.5-5.5s6.3 1.9 7.5 5.5"],
    portwatch: ["M4 20V10 M10 20V4 M16 20v-7 M21 20H3"],
    changelog: ["M6 3.5h9l3 3v14H6z M9 9.5h6 M9 13h6 M9 16.5h4"],
    bench: ["M4 19.5h16 M6.5 16V11 M11 16V6.5 M15.5 16v-7 M20 16V9.5"],
    help: ["M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18 M9.6 9.3a2.5 2.5 0 1 1 3.4 2.3c-.7.3-1 .8-1 1.5v.6 M12 16.8h.01"],
    plus: ["M12 5v14 M5 12h14"],
    folder: ["M3 6.5h6l2 2h10V19H3z"],
    bolt: ["M13 2.5L4.5 14H11l-1 7.5L19 10h-6.5z"],
    gear: ["M12 8.5a3.5 3.5 0 1 0 0 7a3.5 3.5 0 1 0 0-7 M19.4 13.5l1.6 1.2-2 3.4-1.9-.7a7 7 0 0 1-2 1.2L14.8 21h-4l-.3-2.4a7 7 0 0 1-2-1.2l-1.9.7-2-3.4 1.6-1.2a7 7 0 0 1 0-2.4L4.6 9.9l2-3.4 1.9.7a7 7 0 0 1 2-1.2L10.8 3h4l.3 2.4a7 7 0 0 1 2 1.2l1.9-.7 2 3.4-1.6 1.2a7 7 0 0 1 0 2.4z"],
    sound: ["M4 9.5h4l5-4v13l-5-4H4z M16.5 9a4 4 0 0 1 0 6 M19 6.5a7.5 7.5 0 0 1 0 11"],
    muted: ["M4 9.5h4l5-4v13l-5-4H4z M16.5 9.5l5 5 M21.5 9.5l-5 5"],
    back: ["M15 5l-7 7 7 7"],
    market: ["M4 9.5l1.5-5h13L20 9.5 M4 9.5h16v10.5H4z M4 9.5c0 1.7 1.8 3 4 3s4-1.3 4-3c0 1.7 1.8 3 4 3s4-1.3 4-3 M10 20v-4.5h4V20"],
    download: ["M12 4v11 M7 10.5l5 5 5-5 M4.5 19.5h15"],
    link: ["M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1 M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"],
    spark: ["M12 3v4 M12 17v4 M3 12h4 M17 12h4 M6 6l2.5 2.5 M15.5 15.5L18 18 M6 18l2.5-2.5 M15.5 8.5L18 6"],
  };

  function icon(name, width) {
    const [d, filled] = ICONS[name] || ICONS.info;
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("fill", filled ? "currentColor" : "none");
    svg.setAttribute("stroke", filled ? "none" : "currentColor");
    svg.setAttribute("stroke-width", width || "1.9");
    svg.setAttribute("stroke-linecap", "round");
    svg.setAttribute("stroke-linejoin", "round");
    svg.setAttribute("aria-hidden", "true");
    const path = document.createElementNS(ns, "path");
    path.setAttribute("d", d);
    svg.append(path);
    return svg;
  }

  function tip(text) {
    if (!text) return null;
    return h("button", { class: "tip", type: "button", "aria-label": text, "data-tip": text, "data-sfx": "none" }, "i");
  }

  const $ = (sel) => document.querySelector(sel);
  const gb = (mb) => fmt(S.common.gb, { v: (mb / 1024).toFixed(1) });
  const gbWhole = (mb) => fmt(S.common.gb, { v: Math.round(mb / 1024) });
  const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
  const baseName = (p) => String(p).split(/[\\/]/).pop();
  const dirName = (p) => String(p).replace(/[\\/][^\\/]*$/, "");

  function time(secs) {
    const hh = Math.floor(secs / 3600);
    const m = Math.floor((secs % 3600) / 60);
    const s = secs % 60;
    const pad = (n) => String(n).padStart(2, "0");
    return hh ? `${hh}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
  }

  let toastTimer = null;
  function toast(text, bad) {
    const el = $("#toast");
    el.textContent = text;
    el.className = "toast" + (bad ? " bad" : "");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.add("hidden"), bad ? 6500 : 3400);
    if (bad) sound.sfx("error");
  }

  function errText(e) {
    const code = String(e);
    const known = {
      no_game: S.common.noGame,
      no_victory: S.home.engineNone,
      busy: S.common.busy,
      missing: S.common.missing,
    };
    return known[code] || fmt(S.common.error, { e: code });
  }

  // ------------------------------------------------------------------ state

  const st = {
    settingsOpen: false,
    ingameOverlay: false,
    page: "graphics",
    start: null,
    profile: null,
    launchedProfileSnapshot: null,
    restartNeeded: false,
    restartPromptShownForThisChange: false,
    victory: null,
    dlssAvailable: false,
    gdkx: { installed: false, xg_dll: null, version: null, source: "none" },
    paths: null,
    hotkey: { spec: "Win+Alt+V", error: null },
    system: null,
    nativeControls: null,
    nativeControlsSaved: null,
    controlsCategory: "All",
    controlsSearch: "",
    controlsBoundOnly: true,
    controlsFocusIdx: -1,
    cacheInfo: null,
    lossless: null,
    tune: null,
    doctor: null,
    doctorBusy: false,
    logSize: -1,
    run: null,
    capture: null,
    startAfterPrebuild: false,
    sessionMute: false,
  };

  const logEl = h("div", { class: "log", role: "log", "aria-live": "off" });

  function isGameRunning() {
    return !!(st.run && st.run.running && st.run.kind === "play");
  }

  async function saveNow(isRestartSetting = false) {
    clearTimeout(saveTimer);
    syncMpName();
    const r = await invoke("save_profile", { profile: st.profile });
    players.remember(st.profile);
    st.victory = r.victory;
    st.dlssAvailable = r.dlss_available;
    st.gdkx = r.gdkx || st.gdkx;
    if (!st.gdkx.installed) st.profile.use_gdkx = false;
    st.paths = r.paths;
    st.restartNeeded = r.restart_needed;
    updateIngameBar();
    if (isRestartSetting && isGameRunning() && r.restart_needed) {
      promptRestartIfRunning();
    }
    return r;
  }

  let saveTimer = null;
  function changed(rerender = true, isRestartSetting = false) {
    clearTimeout(saveTimer);
    if (isRestartSetting && isGameRunning()) {
      // Save immediately and prompt user about restart cleanly.
      saveNow(true).catch((e) => toast(errText(e), true));
    } else {
      saveTimer = setTimeout(() => saveNow(false).catch((e) => toast(errText(e), true)), 220);
    }
    if (rerender) render();
  }

  function promptRestartIfRunning() {
    if (!isGameRunning() || st.capture) return;
    choose({
      iconName: "warn",
      title: S.ingame.restartTitle,
      lines: [S.ingame.restartBody],
      choices: [
        [S.ingame.saveAndRestart, true, async () => {
          try {
            await saveNow(false);
            toast("Restarting game with new settings…");
            await invoke("restart_game");
            st.restartNeeded = false;
            st.launchedProfileSnapshot = JSON.stringify(st.profile);
            updateIngameBar();
            render();
          } catch (e) {
            toast(errText(e), true);
          }
        }],
        [S.ingame.saveNextLaunch, false, () => {
          toast("Saved for next launch.");
          updateIngameBar();
          render();
        }],
        [S.ingame.discard, false, async () => {
          if (st.launchedProfileSnapshot) {
            st.profile = JSON.parse(st.launchedProfileSnapshot);
            await saveNow(false);
            st.restartNeeded = false;
            toast("Changes discarded.");
            render();
          }
        }],
      ],
    });
  }

  // ------------------------------------------------------------------ sound

  const ASSET = (name) => "assets/" + name;
  const sound = {
    music: null, fade: null, lastHover: 0,
    off() { return !st.profile || st.profile.muted || st.sessionMute; },
    level() { return st.profile ? clamp(st.profile.music_volume, 0, 100) / 100 : 0.35; },
    init() {
      try {
        const m = new Audio(ASSET("lobby-theme.mp3"));
        m.loop = true; m.preload = "auto"; m.volume = 0;
        m.addEventListener("error", () => { this.music = null; });
        this.music = m;
      } catch { this.music = null; }
    },
    fadeTo(target, ms, then) {
      const m = this.music;
      if (!m) return;
      clearInterval(this.fade);
      const from = m.volume, t0 = performance.now();
      this.fade = setInterval(() => {
        const k = clamp((performance.now() - t0) / ms, 0, 1);
        m.volume = clamp(from + (target - from) * k, 0, 1);
        if (k >= 1) { clearInterval(this.fade); if (then) then(); }
      }, 40);
    },
    play() {
      const m = this.music;
      if (!m || this.off() || document.body.classList.contains("game-on")) return;
      if (!m.paused) { this.fadeTo(this.level(), 300); return; }
      m.volume = 0;
      m.play().then(() => this.fadeTo(this.level(), 1400)).catch(() => {
        const once = () => { window.removeEventListener("pointerdown", once, true); this.play(); };
        window.addEventListener("pointerdown", once, true);
      });
    },
    pause(ms) {
      const m = this.music;
      if (!m || m.paused) return;
      this.fadeTo(0, ms || 400, () => m.pause());
    },
    setLevel() {
      const m = this.music;
      if (!m) return;
      clearInterval(this.fade);
      if (this.off()) this.pause(200);
      else if (m.paused) this.play();
      else m.volume = this.level();
    },
    sfx(name, gain) {
      if (this.off() || document.body.classList.contains("game-on")) return;
      const v = clamp(this.level() * 0.6 * (gain || 1), 0, 1);
      if (v <= 0) return;
      try { const a = new Audio(ASSET(name + ".mp3")); a.volume = v; a.play().catch(() => {}); } catch {}
    },
  };

  document.addEventListener("pointerover", (e) => {
    const t = e.target.closest && e.target.closest("button:not(:disabled), .tile, .mode-card");
    if (!t || t.contains(e.relatedTarget) || t.dataset.sfx === "none") return;
    const now = performance.now();
    if (now - sound.lastHover < 70) return;
    sound.lastHover = now;
    sound.sfx("hover", 0.35);
  });
  document.addEventListener("click", (e) => {
    const b = e.target.closest && e.target.closest("button");
    if (!b || b.disabled) return;
    let kind = b.dataset.sfx || "click";
    if (b.classList.contains("switch")) kind = b.getAttribute("aria-checked") === "true" ? "click" : "toggle";
    if (kind !== "none") sound.sfx(kind, kind === "click" ? 0.7 : 1);
  }, true);

  function renderAudio() {
    const p = st.profile;
    const mute = $("#mute");
    const off = p.muted || st.sessionMute;
    mute.replaceChildren(icon(off ? "muted" : "sound"));
    mute.setAttribute("aria-label", off ? S.home.unmute : S.home.mute);
    const vol = $("#volume");
    vol.value = p.music_volume;
    vol.style.setProperty("--fill", p.music_volume + "%");
  }

  // ---------------------------------------------------------------- tooltip

  function showTip(el) {
    const box = $("#tooltip");
    box.textContent = el.dataset.tip;
    box.classList.remove("hidden");
    const r = el.getBoundingClientRect();
    const bw = box.offsetWidth, bh = box.offsetHeight;
    let x = r.left + r.width / 2 - 24;
    let y = r.bottom + 8;
    if (x + bw > window.innerWidth - 10) x = window.innerWidth - bw - 10;
    if (y + bh > window.innerHeight - 10) y = r.top - bh - 8;
    box.style.left = Math.max(10, x) + "px";
    box.style.top = Math.max(10, y) + "px";
  }
  const hideTip = () => $("#tooltip").classList.add("hidden");
  document.addEventListener("mouseover", (e) => { const t = e.target.closest && e.target.closest("[data-tip]"); if (t) showTip(t); });
  document.addEventListener("mouseout", (e) => { const t = e.target.closest && e.target.closest("[data-tip]"); if (t && !t.contains(e.relatedTarget)) hideTip(); });

  // ------------------------------------------------------------- UI helpers

  const liveBadge = () => h("span", { class: "badge live-pill" }, S.ingame.liveBadge);
  const restartBadge = () => isGameRunning() ? h("span", { class: "badge restart-pill" }, S.ingame.restartBadge) : null;

  function head(title, lead, badge) {
    return h("div", { class: "page-head" }, h("h1", null, title, badge), lead && h("p", { class: "lead", text: lead }));
  }

  function card(title, tipText, ...kids) {
    return h("section", { class: "card" }, title && h("h2", null, title, tip(tipText)), ...kids);
  }

  function notice(kind, text) {
    const ic = kind === "ok" ? "check" : kind === "warn" || kind === "bad" ? "warn" : "info";
    return h("div", { class: "notice " + (kind || "") }, icon(ic), h("div", { text }));
  }

  function tiles(options, value, onPick, cls) {
    return h(
      "div",
      { class: "tiles " + (cls || "") },
      options.map((o) =>
        h(
          "button",
          {
            class: "tile" + (o.value === value ? " on" : ""),
            "aria-pressed": o.value === value ? "true" : "false",
            disabled: o.disabled,
            onclick: () => onPick(o.value),
          },
          h("div", { class: "tile-title" }, o.title, o.badge && h("span", { class: "badge " + (o.badgeKind || "") }, o.badge)),
          o.text && h("div", { class: "tile-text", text: o.text }),
        ),
      ),
    );
  }

  function toggle(on, onChange, label, disabled) {
    return h(
      "button",
      {
        class: "switch" + (on ? " on" : ""),
        role: "switch",
        "aria-checked": on ? "true" : "false",
        "aria-label": label,
        disabled,
        onclick: () => onChange(!on),
      },
      h("span", { class: "track" }),
      h("span", { class: "knob" }),
    );
  }

  function seg(options) {
    return h(
      "div",
      { class: "seg", role: "group" },
      options.map(([label, on, act, disabled]) => h("button", { class: on ? "on" : "", onclick: act, disabled, "aria-pressed": on ? "true" : "false" }, label)),
    );
  }

  function settingRow(triple, badges, control) {
    const [label, line, more] = triple;
    return h(
      "div",
      { class: "setting" },
      h("div", null, h("div", { class: "setting-label" }, label, tip(more), badges), line && h("div", { class: "setting-desc", text: line })),
      h("div", { class: "setting-control" }, control),
    );
  }

  function sliderRow({ triple, value, min, max, step, unit, badges, onInput, onCommit }) {
    const valueEl = h("span", { class: "value" });
    const range = h("input", { type: "range", min, max, step, "aria-label": triple[0] });
    range.value = clamp(value, min, max);
    const show = (v) => {
      valueEl.textContent = fmt(unit, { v: step < 1 ? Number(v).toFixed(2) : Math.round(v) });
      range.style.setProperty("--fill", ((v - min) / (max - min)) * 100 + "%");
    };
    show(Number(range.value));
    range.addEventListener("input", () => {
      const v = Number(range.value);
      show(v);
      if (onInput) onInput(v);
    });
    range.addEventListener("change", () => {
      if (onCommit) onCommit(Number(range.value));
    });
    return settingRow(triple, badges, h("div", { class: "slider-row" }, range, valueEl));
  }

  function boolSetting(triple, on, onChange, badges) {
    return settingRow(triple, badges, h("div", { class: "row end" }, toggle(on, onChange, triple[0])));
  }

  function updateIngameBar() {
    const bar = $("#ingame-bar");
    const running = isGameRunning();
    const show = st.ingameOverlay || running;
    bar.classList.toggle("hidden", !show);
    document.body.classList.toggle("ingame-open", show);
    if (!show) return;
    const r = st.run;
    $("#ingame-fps").textContent = r && r.fps != null ? `${Math.round(r.fps)} fps · ${r.ms != null ? r.ms.toFixed(0) + " ms" : ""}` : "Game Running";
    $("#ingame-hint").textContent = fmt(S.ingame.hint, { key: st.hotkey.spec || "Win+Alt+V" });
    $("#resume-game-btn").textContent = S.ingame.resume;
    const restartBtn = $("#ingame-restart-btn");
    restartBtn.textContent = S.ingame.restartNow;
    restartBtn.classList.toggle("hidden", !st.restartNeeded);
  }

  // ------------------------------------------------------------------- home

  async function applyMode(modeKey) {
    try {
      st.profile = await invoke("apply_preset", { preset: modeKey });
      await saveNow(true);
      const label = S.home.modes[modeKey].title;
      if (!isGameRunning()) toast(`${label} mode active.`);
      render();
    } catch (e) {
      toast(errText(e), true);
    }
  }

  function renderHome() {
    const p = st.profile;
    const H = S.home;
    const run = st.run;
    const running = !!(run && run.running);
    const v = st.victory || { path: null, how: "none" };

    const game = h(
      "div",
      { class: "field" },
      h("div", { class: "label" }, H.game, tip(H.gameTip)),
      h(
        "div",
        { class: "game-row" + (p.game_exe ? "" : " empty") },
        h(
          "div",
          { class: "game-text selectable", title: p.game_exe || "" },
          h("div", { class: "game-name" }, p.game_exe ? baseName(p.game_exe) : H.gameNone),
          p.game_exe && h("div", { class: "game-dir" }, dirName(p.game_exe)),
        ),
        h("button", { class: "btn glass small", disabled: running, onclick: pickGame }, icon("folder"), p.game_exe ? H.change : H.choose),
      ),
    );

    const modeKeys = ["performance", "balanced", "high-quality", "native-4k"];
    const modeField = h(
      "div",
      { class: "field" },
      h("div", { class: "label" }, H.mode, tip(H.modeTip), restartBadge()),
      h(
        "div",
        { class: "mode-grid" },
        modeKeys.map((mk) => {
          const base = H.modes[mk];
          const best = recommendedMode();
          const m = {
            ...base,
            badge: mk === best ? H.side.bestForPc : null,
            desc: st.dlssAvailable ? base.desc : base.desc.replace("DLSS Quality", "Game upscaler"),
          };
          const on = p.preset === mk;
          return h(
            "button",
            {
              class: "mode-card" + (on ? " on" : ""),
              "aria-pressed": on ? "true" : "false",
              onclick: () => applyMode(mk),
            },
            h("div", { class: "t" }, m.title, m.badge && h("span", { class: "badge ok" }, m.badge)),
            h("div", { class: "s", text: m.desc }),
            h("div", { class: "fps-tag", text: m.fps }),
          );
        }),
      ),
    );

    const consoleField = h(
      "div",
      { class: "field" },
      h("div", { class: "label" }, H.console, tip(H.consoleTip), restartBadge()),
      h(
        "div",
        { class: "console-pick", role: "group", "aria-label": H.console },
        ["series-x", "series-s"].map((ck) => {
          const opt = H.consoleOpts[ck];
          const on = p.console === ck;
          const locked = requiredConsole[p.preset];
          return h(
            "button",
            {
              class: "console-opt" + (on ? " on" : ""),
              "aria-pressed": on ? "true" : "false",
              disabled: locked && locked !== ck,
              onclick: () => {
                if (p.console === ck) return;
                p.console = ck;
                changed(true, true);
                if (!isGameRunning()) toast(`${opt.title} profile selected.`);
              },
            },
            h("div", { class: "t" }, opt.title, on && h("span", { class: "badge ok" }, "Active")),
            h("div", { class: "s", text: opt.desc }),
          );
        }),
      ),
    );

    const gdkx = st.gdkx || { installed: false, xg_dll: null, version: null, source: "none" };
    const gdkxOn = !!(p.use_gdkx && gdkx.installed);
    const gdkxBadgeText = gdkx.installed ? H.gdkxInstalled : H.gdkxNotInstalled;
    const gdkxSub = gdkx.installed
      ? (gdkxOn ? H.gdkxActiveDesc : H.gdkxReadyDesc)
      : H.gdkxMissingDesc;
    const gdkxHover = gdkx.xg_dll
      ? (gdkx.version ? `${gdkx.xg_dll} (Edition ${gdkx.version})` : gdkx.xg_dll)
      : "";

    const gdkxField = h(
      "div",
      { class: "field" },
      h(
        "div",
        { class: "gdkx-row" + (gdkx.installed ? (gdkxOn ? " on" : "") : " missing") },
        h(
          "div",
          { class: "gdkx-info" },
          h(
            "div",
            { class: "gdkx-head" },
            h("span", { class: "gdkx-title" }, H.gdkx),
            tip(H.gdkxTip),
            h("span", { class: "badge " + (gdkx.installed ? "ok" : ""), title: gdkxHover }, gdkxBadgeText),
          ),
          h("div", { class: "gdkx-desc", title: gdkxHover }, gdkxSub),
        ),
        h(
          "div",
          { class: "gdkx-actions" },
          h("button", { class: "btn glass small", disabled: running, onclick: pickGdkxFolder }, icon("folder"), H.gdkxLocate),
          h("button", { class: "btn ghost small", disabled: running, onclick: recheckGdkx }, H.gdkxRecheck),
          toggle(
            gdkxOn,
            (next) => {
              if (!gdkx.installed) {
                toast(H.gdkxNeedInstall, true);
                return;
              }
              p.use_gdkx = next;
              changed(true, true);
              if (!isGameRunning()) toast(next ? "GDKX (xg_xs.dll) enabled." : "GDKX disabled (using built-in tiling).");
            },
            H.gdkx,
            !gdkx.installed,
          ),
        ),
      ),
    );

    let startBtn;
    if (running && run.kind === "prebuild") {
      startBtn = st.startAfterPrebuild
        ? h("button", { class: "start waiting", onclick: () => { st.startAfterPrebuild = false; render(); } }, icon("play"), H.playWhenReadyOn)
        : h("button", { class: "start", onclick: () => { st.startAfterPrebuild = true; toast(H.playWhenReadyToast); render(); } }, icon("play"), H.playWhenReady);
    } else if (running) {
      startBtn = h("button", { class: "start stop", onclick: stopRun }, icon("stop"), run.kind === "play" ? H.stop : H.stopPrebuild);
    } else {
      startBtn = h("button", { class: "start", "data-sfx": "start", disabled: !v.path, onclick: () => startFlow(false) }, icon("play"), H.start);
    }

    const status = h(
      "div",
      { class: "status", id: "status" },
      h("span", { class: "dot" }),
      h("span", { id: "live-state" }),
      h("span", { class: "num", id: "live-fps" }),
      h("span", { id: "live-time" }),
    );

    const hotkeyPill = h(
      "div",
      { class: "hotkey-pill" },
      icon("controls"),
      h("span", null, "Controls: "),
      h("kbd", null, "F1"),
      h("span", { class: "sep" }, "·"),
      h("span", null, "Stats: "),
      h("kbd", null, "F10"),
      h("span", { class: "sep" }, "·"),
      h("span", null, "Menu: "),
      h("kbd", null, st.hotkey.spec || "Win+Alt+V"),
      st.hotkey.error && h("span", { class: "badge warn", title: st.hotkey.error }, "Hotkey conflict"),
    );

    const engine = h(
      "div",
      { class: "engine-line" + (v.path ? "" : " missing") },
      h("span", null, H.engine + ":"),
      h("span", { class: "p", title: v.path || "" }, v.path ? baseName(v.path) : H.engineNone),
      tip(H.engineTip),
      h("button", { class: "link-btn", disabled: running, onclick: pickEngine }, H.change),
    );

    const hasLog = st.logSize > 0 || (run && run.kind);
    const showLog = (on) => {
      p.show_log = on;
      changed(true, false);
      if (on) setTimeout(() => { logEl.scrollTop = logEl.scrollHeight; }, 0);
    };
    let log = null;
    if (hasLog && p.show_log) {
      log = h(
        "div",
        { class: "log-panel" },
        h("div", { class: "log-head" }, h("span", null, H.logTitle), h("span", null, h("button", { class: "link-btn", onclick: () => openPlace("log") }, H.openLog), h("button", { class: "link-btn", onclick: () => showLog(false) }, H.hideLog))),
        logEl,
      );
    } else if (hasLog) {
      log = h("div", { class: "log-toggle" }, h("button", { class: "link-btn", onclick: () => showLog(true) }, H.showLog));
    }

    // OdysseyVI: a game launcher's front page. Title, Play, which port and how it
    // looks; the setup lives in a drawer.
    const name = S.app.name.replace(/(\d+|VI)$/, "");
    const build = (S.app.name.match(/(\d+|VI)$/) || [""])[0];
    const hero = h("div", { class: "hero-title" },
      h("h1", { class: "hero-name" }, name, build && h("span", { class: "hero-build" }, build)),
      h("p", { class: "hero-sub" }, p.game_exe ? H.heroReady : H.heroNoGame));
    const modeSeg = h("div", { class: "mode-seg", role: "group", "aria-label": H.mode },
      modeKeys.map((mk) => {
        const m = H.modes[mk];
        const on = p.preset === mk;
        return h("button", { class: "seg" + (on ? " on" : ""), type: "button", "aria-pressed": on ? "true" : "false",
          title: m.desc + " · " + m.fps, onclick: () => applyMode(mk) },
          m.title, mk === recommendedMode() && h("span", { class: "seg-best", title: H.side.bestForPc }, "★"));
      }));
    const side = renderSide();
    const drawer = h("details", { class: "drawer", open: st.drawerOpen ? "" : null,
      ontoggle: (ev) => { st.drawerOpen = ev.target.open; } },
      h("summary", null, icon("folder"), H.drawer, !p.game_exe && h("span", { class: "badge warn" }, H.gameNone)),
      h("div", { class: "drawer-body" }, game, consoleField, gdkxField, engine, hotkeyPill, ...(st.sideExtras || []), log || ""));
    if (!st.introDone) { st.introDone = true; $("#home").classList.add("intro"); setTimeout(() => $("#home").classList.remove("intro"), 1200); }
    $("#home").replaceChildren(
      h("div", { class: "home-main" },
        hero,
        h("div", { class: "play-row" }, startBtn, h("div", { class: "play-meta" }, status, modeSeg)),
        renderPorts(running),
        drawer),
      side,
    );
    updateLive();
  }

  /// OdysseyVI: the mode that fits this PC's graphics card (by its memory).
  function recommendedMode() {
    const g = st.system && st.system.gpu;
    if (!g || !g.vram_mb) return "balanced";
    const gb = g.vram_mb / 1024;
    if (gb < 10.5) return "performance";
    if (gb < 15) return "balanced";
    return "high-quality";
  }

  /// OdysseyVI: the right-hand column of the home page: this PC, what to do before
  /// driving off, and the keys.
  // ---- OdysseyVI: Setup card (what this PC needs, one-click installs) ----
  function refreshSetup() {
    st.setupChecking = true;
    invoke("setup_status", { victoryExe: (st.profile && st.profile.victory_exe) || "" })
      .then((s) => { st.setup = s; })
      .catch(() => {})
      .finally(() => { st.setupChecking = false; if (!st.settingsOpen) render(); });
  }

  function renderSetup() {
    const T = S.setup;
    const s = st.setup;
    if (!s && !st.setupAsked) { st.setupAsked = true; refreshSetup(); }
    const install = (id) => invoke("setup_install", { id, victoryExe: (st.profile && st.profile.victory_exe) || "" })
      .then(() => toast(T.started))
      .catch((e) => toast(errText(e), true));
    const row = (it) => h("div", { class: "setup-row" + (it.needed_to_play && !it.installed ? " need" : "") },
      h("div", { class: "setup-text" },
        h("span", { class: "setup-name" }, T.names[it.id]),
        h("span", { class: "setup-sub" }, it.detail || T.why[it.id])),
      it.installed
        ? h("span", { class: "badge ok" }, T.installed)
        : h("button", { class: "btn small" + (it.needed_to_play ? " primary" : ""), type: "button", onclick: () => install(it.id) }, icon("download"), T.install));
    const buildMissing = s && s.items.filter((i) => !i.needed_to_play && !i.installed && i.id !== "d3d12").length > 1;
    return h("div", { class: "dash-card setup-card" },
      h("div", { class: "dash-title" }, icon("bolt"), T.title),
      !s ? h("div", { class: "dash-muted" }, T.checking)
        : [
            s.windows_10 && h("div", { class: "setup-note" }, T.win10),
            ...s.items.filter((i) => i.id === "d3d12").map(row),
            h("div", { class: "setup-sub-title" }, T.forBuilding),
            ...s.items.filter((i) => i.id !== "d3d12").map(row),
            !s.has_winget && h("div", { class: "setup-note" }, T.noWinget),
          ],
      h("div", { class: "news-foot" },
        h("button", { class: "link-btn", type: "button", onclick: refreshSetup }, st.setupChecking ? T.checking : T.check),
        buildMissing && h("button", { class: "link-btn", type: "button", onclick: () => install("build-all") }, T.installAll)));
  }

  function renderSide() {
    const D = S.home.side;
    const sys = st.system;
    const g = sys && sys.gpu;
    const row = (k, v, cls) => h("div", { class: "dash-row" + (cls ? " " + cls : "") }, h("span", { class: "k" }, k), h("span", { class: "v", title: v }, v));
    const ramGb = sys ? Math.round(sys.ram_mb / 1024) : 0;
    const pc = h(
      "div",
      { class: "dash-card" },
      h("div", { class: "dash-title" }, icon("engine"), D.pcTitle),
      sys
        ? [
            row(D.gpu, g ? `${g.name.replace(/^NVIDIA GeForce /, "")} · ${Math.round(g.vram_mb / 1024)} GB` : D.unknown),
            row(D.cpu, `${sys.cpu_name.replace(/ \d+-Core Processor$/, "").replace(/^AMD /, "")} · ${sys.cpu_threads} threads`),
            row(D.ram, ramGb < 30 ? `${ramGb} GB · ${D.ramLow}` : `${ramGb} GB`, ramGb < 30 ? "warn" : "ok"),
            row(D.display, `${sys.display_width}×${sys.display_height} · ${sys.display_hz} Hz`),
          ]
        : h("div", { class: "dash-muted" }, D.reading),
    );
    const steps = h(
      "div",
      { class: "dash-card" },
      h("div", { class: "dash-title" }, icon("bolt"), D.beforeTitle),
      h(
        "ol",
        { class: "dash-steps" },
        D.steps.map((t) => h("li", null, t)),
      ),
    );
    const keys = h(
      "div",
      { class: "dash-card" },
      h("div", { class: "dash-title" }, icon("controls"), D.keysTitle),
      h(
        "div",
        { class: "dash-keys" },
        D.keys.map(([k, t]) => h("div", { class: "dash-key" }, h("kbd", null, k), h("span", null, t))),
      ),
    );
    const feed = st.news;
    const news = h(
      "div",
      { class: "dash-card news-card" },
      h("div", { class: "dash-title" }, icon("info"), D.newsTitle),
      !feed ? h("div", { class: "dash-muted" }, D.newsLoading)
        : !feed.items.length ? h("div", { class: "dash-muted" }, D.newsError)
        : h("ul", { class: "news-list" }, feed.items.slice(0, 3).map((n) =>
            h("li", null,
              h("button", { class: "news-item", type: "button", title: n.dek, onclick: () => invoke("open_link", { url: n.url }).catch(() => {}) },
                h("span", { class: "news-meta" }, h("span", { class: "news-cat" + (/takedown/i.test(n.category) ? " bad" : "") }, n.category), " · ", n.date),
                h("span", { class: "news-title" }, n.title))))),
      h("div", { class: "news-foot" },
        h("button", { class: "link-btn", type: "button", onclick: () => invoke("open_link", { url: "https://portwatch-vi.xyz/" }).catch(() => {}) }, D.newsAll),
        h("button", { class: "link-btn", type: "button", onclick: () => invoke("open_link", { url: "https://x.com/intent/user?user_id=1132278337295069184" }).catch(() => {}) }, "𝕏 ", D.newsX)),
    );
    const setupCard = renderSetup();
    const urgent = st.setup && st.setup.items.some((i) => i.needed_to_play && !i.installed);
    // OdysseyVI: the right column is the news (and Setup only when this PC can't play
    // without it); the rest is in the Game files & options drawer.
    st.sideExtras = [];
    return h("aside", { class: "home-side" }, urgent ? setupCard : null, pc, news, steps, keys, urgent ? null : setupCard);
  }

  async function pickGame() {
    const f = await invoke("pick_exe", { label: S.common.exeFilter });
    if (f) { st.profile.game_exe = f; changed(true, true); }
  }

  // ---- OdysseyVI: switch between ports (this build, Market downloads, saved builds) ----
  function refreshPorts() {
    invoke("ports_list").then((l) => { st.ports = l || []; if (!st.settingsOpen) renderHome(); }).catch(() => {});
  }

  /// A small cover for a port: two letters on a colour made from its name.
  function cover(name) {
    let hsh = 0;
    for (const c of name) hsh = (hsh * 31 + c.charCodeAt(0)) >>> 0;
    const hue = hsh % 360;
    const letters = (name.replace(/[^A-Za-z0-9]/g, " ").trim().split(/\s+|(?=[A-Z][a-z])/).map((w) => w[0]).join("") || "?").slice(0, 2).toUpperCase();
    const cover = h("span", { class: "port-cover" }, letters);
    cover.style.background = `linear-gradient(140deg, hsl(${hue} 70% 58%), hsl(${(hue + 40) % 360} 65% 32%))`;
    return cover;
  }

  function renderPorts(running) {
    const P = S.ports;
    const p = st.profile;
    if (!st.ports && !st.portsAsked) { st.portsAsked = true; refreshPorts(); }
    const list = st.ports || [];
    const current = (p.victory_exe || "").toLowerCase();
    const use = async (exe) => {
      // Each port remembers its own settings: keep this one's, bring back the next one's.
      const all = JSON.parse(store.get("portSettings") || "{}");
      all[(p.victory_exe || "").toLowerCase()] = portSettings(p);
      const mine = all[exe.toLowerCase()];
      store.set("portSettings", JSON.stringify(all));
      if (mine) Object.assign(p, mine);
      p.victory_exe = exe;
      await saveNow(true).catch((e) => toast(errText(e), true));
      render();
    };
    const play = async (exe) => { await use(exe); if (!isGameRunning()) startFlow(false); };
    const when = (t) => (t ? new Date(t * 1000).toLocaleDateString(undefined, { day: "numeric", month: "short" }) : "");
    const chip = (key, name, sub, exe, extra) => {
      const on = exe.toLowerCase() === current;
      return h("div", { class: "port" + (on ? " on" : ""), role: "button", tabindex: 0, title: exe || P.thisBuildTip,
        onclick: () => { if (!running && !on) use(exe); } },
        h("span", { class: "port-dot" }),
        cover(name),
        h("span", { class: "port-text" }, h("span", { class: "port-name" }, name), h("span", { class: "port-sub" }, sub)),
        h("button", { class: "port-play", type: "button", title: P.playThis, disabled: running,
          onclick: (ev) => { ev.stopPropagation(); play(exe); } }, icon("play")),
        extra || null);
    };
    const chips = [chip("odyssey", S.app.name, P.thisBuild, "")];
    for (const port of list) {
      const sub = (port.kind === "market" ? port.repo.split("/")[0] : P.saved) + (port.built ? " · " + when(port.built) : "");
      const forget = port.kind === "saved" && h("button", { class: "port-x", type: "button", title: P.forget,
        onclick: async (ev) => { ev.stopPropagation(); await invoke("ports_forget", { exe: port.exe }).catch(() => {}); if (port.exe.toLowerCase() === current) await use(""); refreshPorts(); } }, "✕");
      chips.push(chip(port.exe, port.name, sub, port.exe, forget));
    }
    if (current && !list.some((x) => x.exe.toLowerCase() === current)) {
      chips.push(chip("custom", baseName(p.victory_exe), P.custom, p.victory_exe));
    }
    const add = h("button", { class: "port add", type: "button", disabled: running, title: P.addTip, onclick: async () => {
      const f = await invoke("pick_exe", { label: S.common.exeFilter });
      if (!f) return;
      try { await invoke("ports_save", { name: "", exe: f }); await use(f); refreshPorts(); toast(P.added); } catch (e) { toast(errText(e), true); }
    } }, icon("plus"), P.add);
    return h("div", { class: "ports" },
      h("div", { class: "ports-head" }, h("span", null, P.title), tip(P.tip),
        h("button", { class: "link-btn", type: "button", onclick: () => openSettings("market") }, P.getMore)),
      h("div", { class: "ports-row" }, chips, add));
  }

  async function pickEngine() {
    const f = await invoke("pick_exe", { label: S.common.exeFilter });
    if (!f) return;
    st.profile.victory_exe = f;
    await saveNow(true).catch((e) => toast(errText(e), true));
    render();
  }

  async function pickGdkxFolder() {
    const dir = await invoke("pick_folder");
    if (!dir) return;
    st.profile.gdkx_path = dir;
    const r = await saveNow(true).catch((e) => { toast(errText(e), true); return null; });
    if (r && r.gdkx) {
      if (r.gdkx.installed) toast(`GDKX verified: ${r.gdkx.xg_dll}`);
      else toast("No xg_xs.dll found in that folder. Select an installed GDKX root or gxdk\\bin folder.", true);
    }
    render();
  }

  async function pickGdkxDll() {
    const file = await invoke("pick_dll", { label: S.common.dllFilter });
    if (!file) return;
    st.profile.gdkx_path = file;
    const r = await saveNow(true).catch((e) => { toast(errText(e), true); return null; });
    if (r && r.gdkx) {
      if (r.gdkx.installed) toast(`GDKX verified: ${r.gdkx.xg_dll}`);
      else toast("Selected file is not xg_xs.dll.", true);
    }
    render();
  }

  async function recheckGdkx() {
    try {
      st.gdkx = await invoke("check_gdkx");
      if (!st.gdkx.installed && st.profile.use_gdkx) {
        st.profile.use_gdkx = false;
        await saveNow(false);
      }
      if (st.gdkx.installed) toast(`GDKX detected: ${st.gdkx.xg_dll}`);
      else toast(S.home.gdkxNeedInstall, true);
      render();
    } catch (e) {
      toast(errText(e), true);
    }
  }

  // ------------------------------------------------------------- settings

  function openSettings(page) {
    if (page) st.page = page;
    st.settingsOpen = true;
    $("#settings").classList.remove("hidden");
    if (st.page === "graphics") refreshLossless();
    if (st.page === "controls") loadNativeControls();
    if (st.page === "cache") refreshCache();
    if (st.page === "advanced") refreshLossless();
    if (st.page === "market") loadMarket(false);
    if ((st.page === "graphics" || st.page === "easy") && !st.lossless) refreshLossless().then(render);
    if (st.page === "captures") loadCaptures();
    render();
  }

  function guardUnsavedControls(proceed) {
    const dirty = controlsDirtyCount();
    if (st.page !== "controls" || dirty === 0) {
      proceed();
      return;
    }
    const C = S.controls;
    showModal(
      h(
        "div",
        { class: "modal-box", role: "dialog", "aria-modal": "true" },
        h("h3", null, C.unsavedNavTitle),
        h("p", { class: "muted" }, fmt(C.unsavedNavBody, { n: dirty })),
        h(
          "div",
          { class: "actions" },
          h("button", {
            class: "btn primary",
            onclick: async () => {
              hideModal();
              await applyNativeControls();
              proceed();
            },
          }, C.apply),
          h("button", {
            class: "btn warn-btn",
            onclick: () => {
              hideModal();
              cancelNativeControls(true);
              proceed();
            },
          }, C.discard),
          h("button", { class: "btn ghost", onclick: hideModal }, "Keep Editing"),
        ),
      ),
    );
  }

  function closeSettings() {
    guardUnsavedControls(() => {
      if (st.ingameOverlay && isGameRunning()) {
        invoke("resume_game");
        return;
      }
      st.settingsOpen = false;
      $("#settings").classList.add("hidden");
      hideTip();
      render();
    });
  }

  function go(page) {
    if (page === st.page) return;
    guardUnsavedControls(() => {
      st.page = page;
      $("#set-main").scrollTop = 0;
      if (page === "graphics" || page === "easy") refreshLossless().then(render);
      if (page === "controls") loadNativeControls();
      if (page === "cache") refreshCache();
      if (page === "advanced") refreshLossless();
      if (page === "market") loadMarket(false);
      render();
    });
  }

  // ------------------------------------------------------------- Graphics

  // OdysseyVI 1.1: everything for low-end PCs in one card, each with its own switch.
  function lowEndCard() {
    const p = st.profile;
    const L = S.lowend;
    const rb = restartBadge();
    const own = p.own_upscaler || "fallback";
    const cap = p.fps_cap || 0;
    return card(
      L.title,
      L.tip,
      verdictBlock(st.system),
      pcTipsBlock(),
      h("div", { class: "row" }, h("button", { class: "btn", onclick: tuneForPc }, L.tune)),
      boolSetting(L.lite, !!p.lite_mode, (v) => { p.lite_mode = v; changed(true, true); }, rb),
      settingRow(L.upTitle, rb, seg(["off", "fallback", "always"].map((k) => [L.upOpts[k], own === k, () => { p.own_upscaler = k; changed(true, true); }]))),
      own !== "off" && sliderRow({
        triple: L.sharp,
        value: p.upscale_sharp == null ? 40 : p.upscale_sharp,
        min: 0, max: 100, step: 5, unit: "{v}%",
        badges: rb,
        onCommit: (v) => { p.upscale_sharp = v; changed(true, true); },
      }),
      boolSetting(L.fg, !!p.frame_gen, (v) => { p.frame_gen = v; changed(true, true); }, [h("span", { class: "badge" }, L.fgBadge), rb]),
      settingRow(L.cap, rb, seg([0, 30, 40, 60, 1000].map((k) => [L.capOpts[k], cap === k || (k === 1000 && cap >= 240), () => { p.fps_cap = k === 1000 ? 240 : k; changed(true, true); }]))),
    );
  }

  // Picks settings from the graphics card's memory and the PC's RAM.
  function tuneForPc() {
    const p = st.profile;
    const L = S.lowend;
    const sys = st.system;
    const g = sys && sys.gpu;
    if (!g || !g.vram_mb) { toast(L.tuneNone, true); return; }
    const vram = Math.round(g.vram_mb / 1024);
    const ram = Math.round((sys.ram_mb || 0) / 1024);
    let tier;
    if (vram <= 4 || ram <= 12) {
      tier = "t4";
      Object.assign(p, { lite_mode: true, own_upscaler: "fallback", output_resolution: "1920x1080", render_scale: 0.58, upscale_sharp: 40, fps_cap: 30, low_memory: true });
    } else if (vram <= 6 || ram <= 16) {
      tier = "t6";
      Object.assign(p, { lite_mode: true, own_upscaler: "fallback", output_resolution: "1920x1080", render_scale: 0.6667, upscale_sharp: 40, fps_cap: 30, low_memory: true });
    } else if (vram <= 10) {
      tier = "t8";
      Object.assign(p, { lite_mode: false, own_upscaler: "fallback", output_resolution: "1920x1080", render_scale: 0.6667, upscale_sharp: 40, fps_cap: 0, low_memory: ram <= 24 });
    } else {
      tier = "t12";
      Object.assign(p, { lite_mode: false, own_upscaler: "fallback", output_resolution: "2560x1440", upscale_sharp: 35, fps_cap: 0, low_memory: ram <= 24 });
    }
    changed(true, true);
    toast(fmt(L.tuneDone, { gpu: g.name.replace(/^NVIDIA GeForce /, ""), vram, ram, tier: L.tiers[tier] }));
  }

  function pageGraphics() {
    const p = st.profile;
    const G = S.graphics;
    const locked = requiredConsole[p.preset];
    const rb = restartBadge();

    const modeOpts = ["performance", "balanced", "high-quality", "native-4k"].map((k) => ({
      value: k,
      title: S.home.modes[k].title,
      text: S.home.modes[k].desc + " · " + S.home.modes[k].fps,
      badge: S.home.modes[k].badge,
      badgeKind: "ok",
    }));

    const resOpts = [
      { value: "1280x720", title: "1280×720", text: "720p (grainy without DLSS)" },
      { value: "1664x936", title: "1664×936", text: "936p (grainy without DLSS)" },
      { value: "1920x1080", title: "1920×1080", text: "1080p (Performance)" },
      { value: "2560x1440", title: "2560×1440", text: "1440p (Monitor Native)", badge: "Native", badgeKind: "ok" },
      { value: "3840x2160", title: "3840×2160", text: "4K (Series X max)" },
    ];

    const dlssOpts = ["off", "quality", "balanced", "performance", "dlaa"].map((k) => ({
      value: k,
      title: G.dlssOpts[k][0],
      text: k === "performance" && p.console === "series-s"
        ? G.dlssPerformanceSeriesS
        : G.dlssOpts[k][1],
      disabled: k !== "off" && !st.dlssAvailable,
    }));

    const biasVal = p.lod_bias != null ? p.lod_bias : (p.dlss === "quality" ? -0.58 : p.dlss === "balanced" ? -0.79 : p.dlss === "performance" ? -1.0 : 0.0);
    const scaleVal = p.render_scale != null ? p.render_scale : (p.preset === "high-quality" || p.preset === "native-4k" ? 1.0 : 0.6667);
    const dlssActive = p.dlss !== "off" && st.dlssAvailable;
    const fgVal = p.dlss_fg || "off";
    const fgOpts = ["off", "x2", "x3", "x4", "x6"].map((k) => ({
      value: k,
      title: G.fgDlssOpts[k][0],
      text: G.fgDlssOpts[k][1],
    }));
    const ls = st.lossless;
    const lsInstalled = !!(ls && ls.installed);
    const lsActiveMult = p.lossless && p.lossless.start_with_game && lsInstalled ? (p.lossless.multiplier || 2) : 0;

    return h(
      "div",
      { class: "page" },
      head(S.nav.graphics, G.lead, rb),
      st.restartNeeded && notice("warn", S.ingame.pendingBanner),
      card(G.modeTitle, G.modeTip, tiles(modeOpts, p.preset, (v) => applyMode(v))),
      lowEndCard(),
      card(G.resTitle, G.resTip, tiles(resOpts, p.output_resolution, (v) => { p.output_resolution = v; changed(true, true); })),
      card(
        G.dlssTitle,
        G.dlssTip,
        !st.dlssAvailable && notice("warn", G.dlssMissing),
        tiles(dlssOpts, p.dlss, (v) => { p.dlss = v; p.lod_bias = null; changed(true, true); }),
        !dlssActive && settingRow(
          G.renderScale,
          rb,
          seg([
            ["58%", Math.abs(scaleVal - 0.58) < 0.02, () => { p.render_scale = 0.58; changed(true, true); }],
            ["67% (Default)", Math.abs(scaleVal - 0.6667) < 0.02, () => { p.render_scale = 0.6667; changed(true, true); }],
            ["85%", Math.abs(scaleVal - 0.85) < 0.02, () => { p.render_scale = 0.85; changed(true, true); }],
            ["100% Native", scaleVal >= 0.99, () => { p.render_scale = 1.0; changed(true, true); }],
          ]),
        ),
        sliderRow({
          triple: G.lodBias,
          value: biasVal,
          min: -2.0,
          max: 0.5,
          step: 0.05,
          unit: "{v}",
          badges: rb,
          onInput: (v) => { p.lod_bias = v; },
          onCommit: (v) => { p.lod_bias = v; changed(true, true); },
        }),
      ),
      card(
        G.fgTitle,
        G.fgTip,
        h("div", { class: "row" },
          h("span", { class: "setting-label" }, G.fgDlssLabel),
          h("span", { class: "badge warn" }, "Engine Hook In Progress"),
          rb,
        ),
        tiles(fgOpts, fgVal, (v) => { p.dlss_fg = v; changed(true, true); }),
        notice("info", G.fgDlssNote),
        settingRow(
          G.fgLosslessRow,
          lsInstalled ? h("span", { class: "badge ok" }, "Ready") : h("span", { class: "badge later" }, "Not Installed"),
          seg([
            ["Off", lsActiveMult === 0, () => { p.lossless.start_with_game = false; changed(true, false); }],
            ...[2, 4, 6, 8].map((mult) => [
              `${mult}×`,
              lsActiveMult === mult,
              async () => {
                p.lossless.multiplier = mult;
                p.lossless.start_with_game = true;
                await saveNow(false);
                if (ls && ls.settings_exists && !ls.running) {
                  try {
                    await invoke("lossless_write");
                    toast(`Lossless Scaling ${mult}× profile applied.`);
                  } catch (e) { toast(errText(e), true); }
                } else {
                  toast(`Lossless Scaling set to ${mult}×.`);
                }
                render();
              },
              !lsInstalled,
            ]),
          ]),
        ),
        !lsInstalled && h("p", { class: "muted small" }, G.fgLosslessMissing),
        !lsInstalled && h("div", { class: "row" },
          h("button", { class: "btn primary small", type: "button", onclick: () => invoke("open_link", { url: "https://store.steampowered.com/app/993090" }).catch(() => {}) }, S.fg.getIt),
          h("button", { class: "btn ghost small", type: "button", onclick: () => { st.lossless = null; refreshLossless().then(render); } }, S.fg.recheck)),
        lsInstalled && notice("info", S.fg.howTo),
      ),
      card(
        G.displayCard,
        null,
        boolSetting(G.fullscreen, p.fullscreen, (v) => { p.fullscreen = v; changed(true, true); }, rb),
        boolSetting(G.perfPanel, p.perf_panel, (v) => { p.perf_panel = v; changed(true, true); }, rb),
        settingRow(
          G.consoleTitle,
          rb,
          seg([
            ["Series X", p.console === "series-x", () => { p.console = "series-x"; changed(true, true); }, locked === "series-s"],
            ["Series S", p.console === "series-s", () => { p.console = "series-s"; changed(true, true); }, locked === "series-x"],
          ]),
        ),
      ),
      (() => {
        const rtVal = p.bvh_ray_tracing ? "bvh" : p.reflections ? "miss" : "off";
        const dxrTier = st.system && st.system.gpu && st.system.gpu.dxr_tier;
        const dxrLabel = dxrTier === 12 ? "GPU DXR Tier 1.2"
          : dxrTier === 11 ? "GPU DXR Tier 1.1"
          : dxrTier === 10 ? "GPU DXR Tier 1.0"
          : dxrTier === 0 ? "No Hardware DXR" : null;
        const rtOpts = ["off", "bvh", "miss"].map((k) => ({
          value: k,
          title: G.rtModes[k][0],
          text: G.rtModes[k][1],
          badge: k === "bvh" ? S.common.experimental : k === "miss" ? "Legacy" : null,
          badgeKind: k === "bvh" ? "warn" : "later",
        }));
        return card(
          G.rtCard,
          G.rtTip,
          dxrLabel && notice("info", `${dxrLabel} detected. OdysseyVI translates Xbox BVH ray-intersection into compute shaders; test BVH Builder on Series X Balanced (1440p) with forced misses off.`),
          tiles(rtOpts, rtVal, (v) => {
            p.bvh_ray_tracing = v === "bvh";
            p.reflections = v === "miss";
            if (!p.bvh_ray_tracing) p.bvh_quarantine = false;
            changed(true, true);
          }),
          p.bvh_ray_tracing && boolSetting(
            G.bvhQuarantine,
            !!p.bvh_quarantine,
            (v) => { p.bvh_quarantine = v; changed(true, true); },
            [h("span", { class: "badge warn" }, "Safety"), rb],
          ),
        );
      })(),
    );
  }

  // ------------------------------------------------------------- Easy graphics

  // OdysseyVI 1.1.3B6: the main picture settings in plain words, GTA V style. Each row is the
  // same profile field the Graphics, Engine and low-end cards change, so they show each other's
  // choice; texture quality (`texture_max`) is set here alone.
  function pageEasy() {
    const p = st.profile;
    const E = S.easy;
    const rb = restartBadge();
    const locked = requiredConsole[p.preset];
    const dlssOn = !!st.dlssAvailable;
    const set = (fn) => () => { fn(); changed(true, true); };
    const near = (a, b) => a != null && b != null && Math.abs(a - b) < 0.02;
    const scaleVal = p.render_scale != null ? p.render_scale : (p.preset === "high-quality" || p.preset === "native-4k" ? 1.0 : 0.6667);
    const tex = p.texture_max || 0;
    // The LOD bias in force: the profile's, else the DLSS mode's own (settings.rs default_lod_bias).
    const modeBias = { quality: -0.58, balanced: -0.79, performance: -1.0, dlaa: 0 };
    const biasNow = p.lod_bias != null ? p.lod_bias : (dlssOn ? (modeBias[p.dlss] != null ? modeBias[p.dlss] : null) : null);
    // 1.1.3B9: a DLSS mode picked here keeps the bias in force (written down when it was the mode's
    // own), so the pipelines, which carry it in their samplers, stay as they are.
    const keepBias = () => { if (p.lod_bias == null && biasNow != null) p.lod_bias = biasNow; };

    // Resolution: DLSS modes with DLSS, the render scale without.
    const resolution = dlssOn
      ? [["dlaa", 1], ["quality", 0.6667], ["balanced", 0.58], ["performance", 0.5]].map(([k]) => [E.resOpts[k], p.dlss === k, set(() => { keepBias(); p.dlss = k; })])
      : [[1.0, "dlaa"], [0.85, "quality"], [0.6667, "balanced"], [0.58, "performance"]].map(([v, k]) => [E.resOpts[k], near(scaleVal, v) || (v === 1.0 && scaleVal >= 0.99), set(() => { p.render_scale = v; })]);

    // Overall: what each level sets. (Console, ray tracing and texture sharpness are left to
    // their own rows: 1.1.3B8, sharpness is in every pipeline's samplers, so changing it makes
    // them all again once, a black screen while they're made.)
    const levels = {
      low: { tex: 512, dlss: "performance", scale: 0.58 },
      medium: { tex: 1024, dlss: "balanced", scale: 0.6667 },
      high: { tex: 2048, dlss: "quality", scale: 0.85 },
      ultra: { tex: 16384, dlss: "dlaa", scale: 1.0 },
    };
    const matches = (l) => tex === l.tex && (dlssOn ? p.dlss === l.dlss : near(scaleVal, l.scale));
    // (A DLSS mode keeps the sharpness the player chose: null stays DLSS's own.)
    const apply = (l) => set(() => {
      p.texture_max = l.tex;
      if (dlssOn) { keepBias(); p.dlss = l.dlss; } else p.render_scale = l.scale;
    });

    // Sharp is -0.58 (DLSS Quality's own, what most caches were made with), whatever the mode.
    const bias = biasNow;
    const sharpness = [
      [E.sharpOpts.sharp, near(bias, -0.58), set(() => { p.lod_bias = -0.58; })],
      [E.sharpOpts.normal, near(bias, 0), set(() => { p.lod_bias = 0; })],
      [E.sharpOpts.soft, near(bias, 0.5), set(() => { p.lod_bias = 0.5; })],
    ];
    const rtOn = !!p.bvh_ray_tracing || !!p.reflections;
    const cap = p.fps_cap || 0;
    // Frame generation's amount (1.1.3B21): Off, Low (FSR 3), Medium (FSR 3 waiting for every
    // frame's depth and motion), High and Extreme (Lossless Scaling 4x and 8x, FSR 3 off: the two
    // don't go together).
    p.community = p.community || {};
    p.lossless = p.lossless || { multiplier: 2, start_with_game: false };
    const lsReady = !!(st.lossless && st.lossless.installed);
    const lsOn = !!(p.lossless.start_with_game && lsReady);
    const fgNow = lsOn ? ((p.lossless.multiplier || 2) >= 6 ? "extreme" : "high")
      : !p.frame_gen ? "off" : p.community.fg_wait ? "medium" : "low";
    const fgLevels = [["off", true], ["low", true], ["medium", true], ["high", lsReady], ["extreme", lsReady]];
    const fgApply = (k) => {
      const ls = k === "high" || k === "extreme";
      p.frame_gen = k === "low" || k === "medium";
      p.community.fg_wait = k === "medium";
      p.lossless.start_with_game = ls;
      if (ls) {
        p.lossless.multiplier = k === "extreme" ? 8 : 4;
        // Written once the profile with the new multiplier is saved.
        setTimeout(() => { saveNow(false).then(() => invoke("lossless_write")).catch(() => {}); }, 0);
      }
    };

    return h(
      "div",
      { class: "page" },
      head(S.nav.easy, E.lead, rb),
      st.restartNeeded && notice("warn", S.ingame.pendingBanner),
      card(
        E.overallTitle,
        E.overallTip,
        settingRow(E.overall, null, seg(["low", "medium", "high", "ultra"].map((k) => [E.levels[k], matches(levels[k]), apply(levels[k])]))),
      ),
      card(
        E.texCard,
        null,
        settingRow(E.texture, rb, seg([0, 512, 1024, 2048, 16384].map((k) => [E.texOpts[k], tex === k, set(() => { p.texture_max = k; })]))),
        settingRow(E.sharpness, [h("span", { class: "badge warn" }, E.rebuildBadge), rb], seg(sharpness)),
        bias != null && !near(bias, -0.58) && !near(bias, 0) && !near(bias, 0.5) && h("p", { class: "muted small" }, fmt(E.sharpCustom, { v: Number(bias).toFixed(2) })),
      ),
      card(
        E.pictureCard,
        null,
        settingRow(dlssOn ? E.resolution : E.resolutionScale, rb, seg(resolution)),
        settingRow(E.console, rb, seg([
          [E.consoleOpts["series-s"], p.console === "series-s", set(() => { p.console = "series-s"; }), locked === "series-x"],
          [E.consoleOpts["series-x"], p.console === "series-x", set(() => { p.console = "series-x"; }), locked === "series-s"],
        ])),
        locked && h("p", { class: "muted small" }, fmt(E.consoleLocked, { mode: S.home.modes[p.preset] ? S.home.modes[p.preset].title : p.preset })),
        settingRow(E.rt, rb, seg([
          [E.rtOpts.off, !rtOn, set(() => { p.bvh_ray_tracing = false; p.reflections = false; p.bvh_quarantine = false; })],
          [E.rtOpts.on, !!p.bvh_ray_tracing, set(() => { p.bvh_ray_tracing = true; p.reflections = false; })],
        ])),
        // 1.1.3B11: the light shaded places get (settings.rs SHADOW_LIGHT).
        settingRow(E.shadows, rb, seg([0, 1, 2].map((k) => [E.shadowOpts[k], (p.shadow_light || 0) === k, set(() => { p.shadow_light = k; })]))),
        rtOn && h("p", { class: "muted small" }, E.shadowsRt),
      ),
      card(
        E.smoothCard,
        null,
        // 1.1.3B21: frame generation by amount, low to extreme (FSR 3 makes one picture a frame
        // at most; three and four a frame are Lossless Scaling's, which must be installed).
        settingRow(E.fgAmount, rb, seg(fgLevels.map(([k, ok]) => [E.fgOpts[k], fgNow === k, set(() => fgApply(k)), !ok]))),
        fgNow === "high" || fgNow === "extreme" ? (lsReady ? h("p", { class: "muted small" }, E.fgLossless) : notice("warn", E.fgNoLossless)) : null,
        !lsReady && h("p", { class: "muted small" }, E.fgNoLosslessTip),
        boolSetting(S.lowend.fg, !!p.frame_gen, (v) => { p.frame_gen = v; changed(true, true); }, rb),
        settingRow(S.lowend.cap, rb, seg([0, 30, 40, 60, 1000].map((k) => [S.lowend.capOpts[k], cap === k || (k === 1000 && cap >= 240), set(() => { p.fps_cap = k === 1000 ? 240 : k; })]))),
      ),
      notice("info", E.cant),
    );
  }

  // ------------------------------------------------------------- Controls

  function cloneControls(data) {
    return data ? JSON.parse(JSON.stringify(data)) : null;
  }

  function keysEqual(a, b) {
    if (!a && !b) return true;
    if (!a || !b || a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
    return true;
  }

  function controlsDirtyCount() {
    if (!st.nativeControls || !st.nativeControlsSaved) return 0;
    const savedById = new Map(st.nativeControlsSaved.actions.map((a) => [a.id, a.keys]));
    let n = 0;
    for (const a of st.nativeControls.actions) {
      if (!keysEqual(a.keys, savedById.get(a.id) || [])) n++;
    }
    if (Math.abs((st.nativeControls.mouse_sensitivity || 1) - (st.nativeControlsSaved.mouse_sensitivity || 1)) > 0.005) n++;
    if (!!st.nativeControls.mouse_invert_y !== !!st.nativeControlsSaved.mouse_invert_y) n++;
    return n;
  }

  async function loadNativeControls() {
    try {
      const data = await invoke("read_native_keys");
      st.nativeControls = cloneControls(data);
      st.nativeControlsSaved = cloneControls(data);
      st.controlsFocusIdx = -1;
    } catch (e) {
      toast(errText(e), true);
    }
    if (st.settingsOpen && st.page === "controls") render();
  }

  async function applyNativeControls() {
    if (!st.nativeControls) return;
    try {
      const path = await invoke("write_native_keys", { actions: st.nativeControls.actions });
      await invoke("write_mouse_live", {
        sensitivity: st.nativeControls.mouse_sensitivity,
        invertY: !!st.nativeControls.mouse_invert_y,
      });
      st.nativeControls.path = path;
      st.nativeControls.exists = true;
      st.profile.mouse_sensitivity = st.nativeControls.mouse_sensitivity;
      st.profile.mouse_invert_y = !!st.nativeControls.mouse_invert_y;
      st.nativeControls.prompt_preview = await invoke("preview_prompt_glyphs", {
        actions: st.nativeControls.actions,
      });
      st.nativeControlsSaved = cloneControls(st.nativeControls);
      toast(S.controls.savedLive);
      sound.sfx("success");
      render();
    } catch (e) {
      toast(errText(e), true);
    }
  }

  function cancelNativeControls(silent = false) {
    if (!st.nativeControlsSaved) return;
    st.nativeControls = cloneControls(st.nativeControlsSaved);
    if (!silent) toast(S.controls.discarded);
    render();
  }

  function computeDraftPromptPreview(actions) {
    const firstKey = (ids, fb) => {
      for (const id of ids) {
        const a = actions.find((x) => x.id === id);
        if (a && a.keys && a.keys.length) return a.keys[0];
      }
      return fb;
    };
    const move = [
      firstKey(["INPUT_MOVE_UP_ONLY"], "W"),
      firstKey(["INPUT_MOVE_LEFT_ONLY"], "A"),
      firstKey(["INPUT_MOVE_DOWN_ONLY"], "S"),
      firstKey(["INPUT_MOVE_RIGHT_ONLY"], "D"),
    ].join(" ");
    return [
      { control: "A", title: "Jump / Confirm", key: firstKey(["INPUT_JUMP", "INPUT_FRONTEND_ACCEPT"], "Space") },
      { control: "B", title: "Crouch / Back", key: firstKey(["INPUT_DUCK", "INPUT_FRONTEND_CANCEL"], "Ctrl") },
      { control: "X", title: "Reload / Melee", key: firstKey(["INPUT_RELOAD", "INPUT_MELEE_ATTACK_LIGHT"], "R") },
      { control: "Y", title: "Enter / Exit", key: firstKey(["INPUT_ENTER", "INPUT_VEH_EXIT"], "F") },
      { control: "LB", title: "Weapon Wheel", key: firstKey(["INPUT_OPEN_WHEEL_MENU"], "Tab") },
      { control: "RB", title: "Take Cover", key: firstKey(["INPUT_COVER"], "Q") },
      { control: "LT", title: "Aim", key: firstKey(["INPUT_AIM"], "RightClick") },
      { control: "RT", title: "Shoot", key: firstKey(["INPUT_ATTACK"], "LeftClick") },
      { control: "L3", title: "Sprint", key: firstKey(["INPUT_SPRINT"], "Shift") },
      { control: "R3", title: "Look Behind", key: firstKey(["INPUT_LOOK_BEHIND"], "C") },
      { control: "DRight", title: "Context", key: firstKey(["INPUT_CONTEXT"], "E") },
      { control: "DUp", title: "Phone", key: firstKey(["INPUT_PHONE"], "ArrowUp") },
      { control: "Menu", title: "Pause", key: firstKey(["INPUT_FRONTEND_PAUSE"], "Esc") },
      { control: "View", title: "Map", key: firstKey(["INPUT_MAP", "INPUT_FRONTEND_SELECT"], "M") },
      { control: "LS", title: "Move", key: move },
      { control: "RS", title: "Camera", key: "Mouse" },
    ];
  }

  // Contextual Keyboard & Mouse Visual Glyph Renderer (matches Scaleform vector key caps)
  function mouseGlyphSvg(press) {
    const svgNS = "http://www.w3.org/2000/svg";
    const el = document.createElementNS(svgNS, "svg");
    el.setAttribute("viewBox", "0 0 18 24");
    el.setAttribute("aria-hidden", "true");
    const add = (tag, attrs) => {
      const n = document.createElementNS(svgNS, tag);
      for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, String(v));
      el.appendChild(n);
    };
    add("rect", { x: 2, y: 1.5, width: 14, height: 21, rx: 7, fill: "none", stroke: "#11131a", "stroke-width": 1.8 });
    add("line", { x1: 2.5, y1: 10.5, x2: 15.5, y2: 10.5, stroke: "#11131a", "stroke-width": 1.4 });
    add("line", { x1: 9, y1: 2, x2: 9, y2: 10.5, stroke: "#11131a", "stroke-width": 1.4 });
    if (press === "left") add("path", { d: "M3 10V8.5A6 6 0 0 1 8.4 2.5V10Z", fill: "#11131a" });
    if (press === "right") add("path", { d: "M9.6 2.5A6 6 0 0 1 15 8.5V10H9.6Z", fill: "#11131a" });
    add("rect", {
      x: 7.4, y: 4.3, width: 3.2, height: 4.6, rx: 1.6,
      fill: (press === "wheel" || press === "wheelup" || press === "wheeldown") ? "#11131a" : "#f4f5f8",
      stroke: "#11131a", "stroke-width": 1.2,
    });
    if (press === "wheelup") add("path", { d: "M9 13L12 17H6Z", fill: "#11131a" });
    if (press === "wheeldown") add("path", { d: "M9 19L6 15H12Z", fill: "#11131a" });
    return el;
  }

  const GLYPH_SHORT = {
    Enter: "↵", Backspace: "⌫", Esc: "Esc", Tab: "Tab", Space: "Space", CapsLock: "Caps",
    Shift: "Shift", RightShift: "RShf", Ctrl: "Ctrl", RightCtrl: "RCtrl", Alt: "Alt", RightAlt: "RAlt",
    ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→",
    Insert: "Ins", Delete: "Del", Home: "Home", End: "End", PageUp: "PgUp", PageDown: "PgDn",
    Comma: ",", Period: ".", Minus: "-", Equals: "=", LeftBracket: "[", RightBracket: "]",
    Semicolon: ";", Quote: "'", Slash: "/", Backslash: "\\", Backquote: "`",
    Mouse4: "MB4", Mouse5: "MB5",
    NumpadAdd: "N+", NumpadSub: "N-", NumpadMul: "N*", NumpadDiv: "N/", NumpadDecimal: "N.",
  };
  for (let i = 0; i <= 9; i++) GLYPH_SHORT["Numpad" + i] = "N" + i;

  function renderSingleGlyph(token, isMod = false) {
    const low = token.toLowerCase();
    if (low === "leftclick") return h("span", { class: "keycap-box mouse", title: "Left Click" }, mouseGlyphSvg("left"));
    if (low === "rightclick") return h("span", { class: "keycap-box mouse", title: "Right Click" }, mouseGlyphSvg("right"));
    if (low === "middleclick") return h("span", { class: "keycap-box mouse", title: "Middle Click" }, mouseGlyphSvg("wheel"));
    if (low === "wheelup") return h("span", { class: "keycap-box mouse", title: "Wheel Up" }, mouseGlyphSvg("wheelup"));
    if (low === "wheeldown") return h("span", { class: "keycap-box mouse", title: "Wheel Down" }, mouseGlyphSvg("wheeldown"));
    if (low === "mouse") return h("span", { class: "keycap-box mouse", title: "Mouse Look" }, mouseGlyphSvg("move"));
    const label = GLYPH_SHORT[token] || token;
    return h("span", { class: "keycap-box" + (isMod ? " mod" : ""), title: token }, label);
  }

  function renderKeyGlyph(keySpec) {
    if (!keySpec) return h("span", { class: "keycap-glyph" });
    // Multi-cap cluster like "W A S D"
    if (keySpec.includes(" ")) {
      const caps = keySpec.split(/\s+/).filter(Boolean).map((k) => renderSingleGlyph(k));
      return h("span", { class: "keycap-glyph" }, caps);
    }
    const parts = keySpec.split("+").filter(Boolean);
    if (parts.length <= 1) {
      return h("span", { class: "keycap-glyph" }, renderSingleGlyph(keySpec));
    }
    const nodes = [];
    parts.forEach((p, idx) => {
      if (idx > 0) nodes.push(h("span", { class: "keycap-plus" }, "+"));
      nodes.push(renderSingleGlyph(p, idx < parts.length - 1));
    });
    return h("span", { class: "keycap-glyph", title: keySpec }, nodes);
  }

  function findConflictsForKey(actions, targetAction, keyName) {
    return actions.filter(
      (a) =>
        a.id !== targetAction.id &&
        a.category === targetAction.category &&
        a.is_menu === targetAction.is_menu &&
        a.label !== targetAction.label &&
        a.keys.includes(keyName),
    );
  }

  function findControlsConflicts(actions) {
    const conflicts = [];
    const byCatKey = new Map();
    for (const a of actions) {
      for (const k of a.keys) {
        const ck = `${a.category}::${a.is_menu ? "M" : "P"}::${k}`;
        if (!byCatKey.has(ck)) byCatKey.set(ck, []);
        byCatKey.get(ck).push(a);
      }
    }
    const marked = new Set();
    for (const [ck, list] of byCatKey.entries()) {
      if (list.length > 1) {
        const distinct = list.filter((x, i, arr) => arr.findIndex((y) => y.label === x.label) === i);
        if (distinct.length > 1) {
          marked.add(ck);
          if (conflicts.length < 4) {
            conflicts.push(fmt(S.controls.conflict, {
              cat: distinct[0].category,
              key: ck.split("::")[2],
              a: distinct[0].label,
              b: distinct[1].label,
            }));
          }
        }
      }
    }
    return { conflicts, marked };
  }

  const CONTROLS_CATEGORIES = [
    "All", "On Foot", "Combat & Weapons", "Vehicle", "Aircraft",
    "Boat / Sub", "Bicycle", "Parachute", "Phone", "Menus & Map", "Other",
  ];

  function getFilteredControls() {
    if (!st.nativeControls) return [];
    const q = st.controlsSearch.trim().toLowerCase();
    return st.nativeControls.actions.filter((a) => {
      if (st.controlsCategory !== "All" && a.category !== st.controlsCategory) return false;
      if (st.controlsBoundOnly && a.keys.length === 0) return false;
      if (q) {
        const hay = `${a.label} ${a.id} ${a.category} ${a.keys.join(" ")}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }

  function pageControls() {
    const C = S.controls;
    const p = st.profile;
    const nc = st.nativeControls;
    const sens = nc ? nc.mouse_sensitivity : (p.mouse_sensitivity || 1.0);
    const invY = nc ? nc.mouse_invert_y : !!p.mouse_invert_y;
    const dirty = controlsDirtyCount();

    const hotkeyChoices = ["Win+Alt+V", "Win+Shift+V", "Win+F1", "Win+Backquote"];
    const hotkeySel = h(
      "select",
      {
        "aria-label": C.hotkey[0],
        onchange: async (e) => {
          try {
            st.hotkey = await invoke("set_ingame_hotkey", { spec: e.target.value });
            p.ingame_hotkey = st.hotkey.spec;
            toast(`In-Game Menu hotkey set to ${st.hotkey.spec}`);
            updateIngameBar();
            render();
          } catch (err) {
            toast(errText(err), true);
          }
        },
      },
      hotkeyChoices.map((k) => h("option", { value: k }, k)),
    );
    hotkeySel.value = hotkeyChoices.includes(st.hotkey.spec) ? st.hotkey.spec : "Win+Alt+V";

    const promptModeCur = p.prompt_glyphs || "auto";
    const promptSeg = seg([
      ["Auto (KB + Pad)", promptModeCur === "auto", () => { p.prompt_glyphs = "auto"; changed(true, true); render(); }],
      ["Keyboard Caps", promptModeCur === "keys", () => { p.prompt_glyphs = "keys"; changed(true, true); render(); }],
      ["Xbox Icons", promptModeCur === "gamepad", () => { p.prompt_glyphs = "gamepad"; changed(true, true); render(); }],
    ]);

    const mouseCard = card(
      C.mouseCard,
      null,
      sliderRow({
        triple: C.sens,
        value: sens,
        min: 0.1,
        max: 4.0,
        step: 0.05,
        unit: "{v}x",
        badges: liveBadge(),
        onInput: (v) => { if (nc) nc.mouse_sensitivity = v; },
        onCommit: (v) => { if (nc) { nc.mouse_sensitivity = v; render(); } },
      }),
      boolSetting(C.invertY, invY, (v) => { if (nc) { nc.mouse_invert_y = v; render(); } }, liveBadge()),
      settingRow(C.promptMode, restartBadge(), promptSeg),
      settingRow(C.hotkey, liveBadge(), hotkeySel),
      st.hotkey.error && notice("warn", st.hotkey.error),
      boolSetting(C.nativeMode, p.native_controls, (v) => { p.native_controls = v; changed(true, true); }, restartBadge()),
    );

    if (!nc) {
      return h("div", { class: "page" }, head(S.nav.controls, C.lead, liveBadge()), mouseCard, card(C.bindingsCard, null, h("p", { class: "muted", text: "Loading native-keys.txt…" })));
    }

    const filtered = getFilteredControls();
    if (st.controlsFocusIdx >= filtered.length) st.controlsFocusIdx = filtered.length - 1;
    const { conflicts, marked } = findControlsConflicts(nc.actions);
    const previewItems = computeDraftPromptPreview(nc.actions);

    const promptPreviewCard = card(
      C.promptPreviewTitle,
      C.promptPreviewDesc,
      h(
        "div",
        { class: "prompt-preview" },
        previewItems.map((it) =>
          h(
            "div",
            { class: "prompt-item" },
            renderKeyGlyph(it.key),
            h(
              "div",
              { class: "prompt-item-info" },
              h("div", { class: "prompt-item-title" }, it.title),
              h("div", { class: "prompt-item-pad" }, it.control + " → " + it.key),
            ),
          ),
        ),
      ),
    );

    const searchInput = h("input", {
      class: "search-input",
      type: "search",
      placeholder: C.searchPlaceholder,
      value: st.controlsSearch,
      oninput: (e) => {
        st.controlsSearch = e.target.value;
        st.controlsFocusIdx = 0;
        const pos = e.target.selectionStart;
        render();
        const again = document.querySelector(".search-input");
        if (again) { again.focus(); again.setSelectionRange(pos, pos); }
      },
    });

    const bindRows = filtered.map((a, rowIdx) => {
      const isModified = !keysEqual(a.keys, a.default_keys || []);
      const isFocused = rowIdx === st.controlsFocusIdx;
      const chips = a.keys.length
        ? a.keys.map((k, idx) =>
            h(
              "span",
              { class: "key" + (marked.has(`${a.category}::${a.is_menu ? "M" : "P"}::${k}`) ? " clash" : "") },
              renderKeyGlyph(k),
              h("button", {
                class: "x",
                title: `Remove ${k}`,
                onclick: (ev) => {
                  ev.stopPropagation();
                  a.keys.splice(idx, 1);
                  render();
                },
              }, "×"),
            ),
          )
        : [h("span", { class: "key none" }, C.none)];

      return h(
        "div",
        {
          class: "bind" + (isFocused ? " focused" : "") + (isModified ? " modified" : ""),
          "data-row-idx": String(rowIdx),
          onclick: () => { st.controlsFocusIdx = rowIdx; render(); },
        },
        h(
          "div",
          null,
          h("div", { class: "bind-name" }, a.label, " ", h("span", { class: "badge later" }, a.category)),
          h("div", { class: "bind-meta" }, a.id + (a.is_menu ? " · menu context" : "")),
        ),
        h(
          "div",
          { class: "bind-keys" },
          chips,
          h("button", { class: "link-btn", onclick: (ev) => { ev.stopPropagation(); startCapture(a, "replace"); } }, C.change),
          h("button", { class: "icon-btn", title: C.add, onclick: (ev) => { ev.stopPropagation(); startCapture(a, "add"); } }, icon("plus", "2.4")),
          isModified && h("button", {
            class: "icon-btn",
            title: C.resetOne,
            onclick: (ev) => {
              ev.stopPropagation();
              a.keys = [...(a.default_keys || [])];
              toast(`Reset "${a.label}" to default.`);
              render();
            },
          }, "↺"),
        ),
      );
    });

    const applyBar = dirty > 0 && h(
      "div",
      { class: "apply-bar" },
      h("span", { class: "apply-bar-text" }, fmt(C.unsavedBanner, { n: dirty })),
      h("button", { class: "btn ghost small", onclick: () => cancelNativeControls(false) }, C.discard),
      h("button", { class: "btn primary small", onclick: applyNativeControls }, C.apply),
    );

    const bindingsCard = card(
      C.bindingsCard,
      null,
      h(
        "div",
        { class: "controls-toolbar" },
        searchInput,
        h("label", { class: "row small muted pointer" },
          toggle(st.controlsBoundOnly, (v) => { st.controlsBoundOnly = v; st.controlsFocusIdx = -1; render(); }, C.boundOnly),
          C.boundOnly,
        ),
        h("button", {
          class: "btn small",
          onclick: () => {
            showModal(
              h(
                "div",
                { class: "modal-box", role: "dialog", "aria-modal": "true" },
                h("h3", null, C.resetConfirmTitle),
                h("p", { class: "muted" }, C.resetConfirmBody),
                h(
                  "div",
                  { class: "actions" },
                  h("button", {
                    class: "btn warn-btn",
                    onclick: () => {
                      hideModal();
                      for (const a of nc.actions) a.keys = [...(a.default_keys || [])];
                      nc.mouse_sensitivity = 1.0;
                      nc.mouse_invert_y = false;
                      toast(C.resetDone);
                      render();
                    },
                  }, C.reset),
                  h("button", { class: "btn ghost", onclick: hideModal }, C.cancel),
                ),
              ),
            );
          },
        }, C.reset),
      ),
      h(
        "div",
        { class: "cat-pills" },
        CONTROLS_CATEGORIES.map((cat) =>
          h("button", {
            class: "cat-pill" + (st.controlsCategory === cat ? " on" : ""),
            onclick: () => { st.controlsCategory = cat; st.controlsFocusIdx = 0; render(); },
          }, cat),
        ),
      ),
      h("div", { class: "nav-hint" }, C.navHint),
      conflicts.length > 0 && conflicts.map((c) => notice("warn", c)),
      h("div", { class: "controls-list binds", id: "controls-list" }, bindRows.length ? bindRows : h("p", { class: "muted", text: "No actions match your filter. Turn off 'Bound only' to see all actions." })),
      applyBar,
      h(
        "div",
        { class: "row spacer-top" },
        h("span", { class: "faint selectable", text: fmt(C.fileAt, { path: nc.path }) + ` (${filtered.length} shown)` }),
        h("div", { class: "spacer" }),
        h("button", { class: "btn ghost small", onclick: () => openPlace("keys-folder") }, icon("folder"), C.openFolder),
      ),
    );

    return h("div", { class: "page" }, head(S.nav.controls, C.lead, liveBadge()), mouseCard, promptPreviewCard, bindingsCard);
  }

  // Key / Modifier Combo / Mouse / Scroll Wheel Capture for Native Controls
  const CODE_NAMES = {
    ShiftLeft: "Shift", ShiftRight: "RightShift", ControlLeft: "Ctrl", ControlRight: "RightCtrl",
    AltLeft: "Alt", AltRight: "RightAlt", Space: "Space", Enter: "Enter", NumpadEnter: "Enter",
    Escape: "Esc", Tab: "Tab", CapsLock: "CapsLock", Backspace: "Backspace",
    Insert: "Insert", Delete: "Delete", Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown",
    ArrowUp: "ArrowUp", ArrowDown: "ArrowDown", ArrowLeft: "ArrowLeft", ArrowRight: "ArrowRight",
    Semicolon: "Semicolon", Quote: "Quote", Comma: "Comma", Minus: "Minus", Equal: "Equals",
    Period: "Period", Slash: "Slash", Backslash: "Backslash", Backquote: "Backquote",
    BracketLeft: "LeftBracket", BracketRight: "RightBracket",
    NumpadAdd: "NumpadAdd", NumpadSubtract: "NumpadSub", NumpadMultiply: "NumpadMul",
    NumpadDivide: "NumpadDiv", NumpadDecimal: "NumpadDecimal",
  };
  for (let i = 1; i <= 12; i++) CODE_NAMES["F" + i] = "F" + i;
  for (let i = 0; i <= 9; i++) CODE_NAMES["Numpad" + i] = "Numpad" + i;
  const MOUSE_NAMES = ["LeftClick", "MiddleClick", "RightClick", "Mouse4", "Mouse5"];
  const MOD_CODES = new Set(["ShiftLeft", "ShiftRight", "ControlLeft", "ControlRight", "AltLeft", "AltRight"]);

  function nameOfKey(e) {
    if (e.code && /^Key([A-Z])$/.test(e.code)) return e.code.slice(3);
    if (e.code && /^Digit(\d)$/.test(e.code)) return e.code.slice(5);
    if (e.key && e.key.length === 1 && /[a-z0-9]/i.test(e.key)) return e.key.toUpperCase();
    return CODE_NAMES[e.code] || null;
  }

  function buildComboName(mods, baseName) {
    const parts = [];
    if (mods.ctrl) parts.push("Ctrl");
    if (mods.shift) parts.push("Shift");
    if (mods.alt) parts.push("Alt");
    parts.push(baseName);
    return parts.join("+");
  }

  function updateCapturePreview() {
    const c = st.capture;
    if (!c || !c.preview) return;
    c.preview.innerHTML = "";
    const parts = [];
    if (c.mods.ctrl) parts.push("Ctrl");
    if (c.mods.shift) parts.push("Shift");
    if (c.mods.alt) parts.push("Alt");
    if (parts.length) {
      parts.forEach((m, i) => {
        if (i > 0) c.preview.appendChild(h("span", { class: "keycap-plus" }, "+"));
        c.preview.appendChild(renderSingleGlyph(m, true));
      });
      c.preview.appendChild(h("span", { class: "keycap-plus" }, "+ …"));
    } else {
      c.preview.appendChild(h("span", { class: "faint" }, "Waiting for input…"));
    }
  }

  function startCapture(action, mode) {
    const msg = h("div", { class: "modal-msg" });
    const preview = h("div", { class: "capture-preview" });
    st.capture = {
      action,
      mode,
      msg,
      preview,
      mods: { ctrl: false, shift: false, alt: false },
      soloMod: null,
      sawNonMod: false,
    };
    showModal(
      h(
        "div",
        { class: "modal-box", role: "dialog", "aria-modal": "true" },
        h("div", { class: "pulse" }, icon("controls")),
        h("h3", null, S.controls.captureTitle),
        h("p", { class: "muted" }, fmt(S.controls.captureFor, { action: action.label })),
        preview,
        h("p", { class: "faint" }, S.controls.captureNote),
        msg,
        h("button", { class: "btn cancel", onclick: endCapture }, S.controls.cancel),
      ),
    );
    updateCapturePreview();
  }

  function endCapture() {
    st.capture = null;
    hideModal();
    render();
  }

  function applyBindingCommit(action, mode, keyName) {
    if (mode === "replace") action.keys = [keyName];
    else if (!action.keys.includes(keyName)) action.keys.push(keyName);
    render();
  }

  function commitCaptured(keyName) {
    const c = st.capture;
    if (!c) return;
    const { action, mode } = c;
    const oldPrimary = action.keys[0] || null;
    st.capture = null;
    hideModal();

    const clashes = st.nativeControls ? findConflictsForKey(st.nativeControls.actions, action, keyName) : [];
    if (clashes.length === 0) {
      applyBindingCommit(action, mode, keyName);
      return;
    }

    // Interactive Conflict Resolution Modal
    const C = S.controls;
    const canSwap = mode === "replace" && oldPrimary && oldPrimary !== keyName;
    showModal(
      h(
        "div",
        { class: "modal-box", role: "dialog", "aria-modal": "true" },
        h("h3", null, C.conflictTitle),
        h("div", { class: "capture-preview" }, renderKeyGlyph(keyName)),
        h("p", { class: "muted" }, fmt(C.conflictBody, {
          key: keyName,
          cat: action.category,
          others: clashes.map((x) => x.label).join(", "),
        })),
        h(
          "div",
          { class: "actions" },
          canSwap && h("button", {
            class: "btn primary",
            onclick: () => {
              hideModal();
              for (const other of clashes) {
                other.keys = other.keys.map((k) => (k === keyName ? oldPrimary : k));
              }
              applyBindingCommit(action, mode, keyName);
            },
          }, `${C.conflictSwap} (${oldPrimary} ⇄ ${keyName})`),
          h("button", {
            class: canSwap ? "btn" : "btn primary",
            onclick: () => {
              hideModal();
              for (const other of clashes) {
                other.keys = other.keys.filter((k) => k !== keyName);
              }
              applyBindingCommit(action, mode, keyName);
            },
          }, C.conflictReplace),
          h("button", {
            class: "btn ghost",
            onclick: () => {
              hideModal();
              applyBindingCommit(action, mode, keyName);
            },
          }, C.conflictKeepBoth),
          h("button", { class: "btn ghost", onclick: () => { hideModal(); render(); } }, C.cancel),
        ),
      ),
    );
  }

  window.addEventListener("keydown", (e) => {
    if (st.capture) {
      e.preventDefault(); e.stopPropagation();
      if (e.repeat) return;
      const c = st.capture;
      if (e.code === "Escape" && !c.mods.ctrl && !c.mods.shift && !c.mods.alt) {
        endCapture();
        return;
      }
      if (MOD_CODES.has(e.code)) {
        if (e.code.startsWith("Control")) c.mods.ctrl = true;
        if (e.code.startsWith("Shift")) c.mods.shift = true;
        if (e.code.startsWith("Alt")) c.mods.alt = true;
        if (!c.sawNonMod) c.soloMod = CODE_NAMES[e.code];
        updateCapturePreview();
        return;
      }
      const base = nameOfKey(e);
      if (base) {
        c.sawNonMod = true;
        const full = (c.mods.ctrl || c.mods.shift || c.mods.alt) ? buildComboName(c.mods, base) : base;
        commitCaptured(full);
      } else {
        c.msg.textContent = "Unsupported key — try letters, digits, F1–F12, arrows, numpad, modifiers, mouse buttons, or wheel.";
      }
      return;
    }

    // Keyboard navigation on the Controls Settings page
    if (st.settingsOpen && st.page === "controls" && !modalCancel) {
      const inSearch = document.activeElement && document.activeElement.classList.contains("search-input");
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        if (controlsDirtyCount() > 0) applyNativeControls();
        return;
      }
      if (!inSearch && st.nativeControls) {
        const filtered = getFilteredControls();
        if (e.key === "ArrowDown" && filtered.length) {
          e.preventDefault();
          st.controlsFocusIdx = Math.min(filtered.length - 1, st.controlsFocusIdx + 1);
          render();
          document.querySelector(`.bind[data-row-idx="${st.controlsFocusIdx}"]`)?.scrollIntoView({ block: "nearest" });
          return;
        }
        if (e.key === "ArrowUp" && filtered.length) {
          e.preventDefault();
          st.controlsFocusIdx = Math.max(0, st.controlsFocusIdx <= 0 ? 0 : st.controlsFocusIdx - 1);
          render();
          document.querySelector(`.bind[data-row-idx="${st.controlsFocusIdx}"]`)?.scrollIntoView({ block: "nearest" });
          return;
        }
        if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
          e.preventDefault();
          const idx = CONTROLS_CATEGORIES.indexOf(st.controlsCategory);
          const next = (idx + (e.key === "ArrowRight" ? 1 : -1) + CONTROLS_CATEGORIES.length) % CONTROLS_CATEGORIES.length;
          st.controlsCategory = CONTROLS_CATEGORIES[next];
          st.controlsFocusIdx = 0;
          render();
          return;
        }
        if (e.key === "Enter" && st.controlsFocusIdx >= 0 && filtered[st.controlsFocusIdx]) {
          e.preventDefault();
          startCapture(filtered[st.controlsFocusIdx], e.shiftKey ? "add" : "replace");
          return;
        }
        if ((e.key === "Delete" || e.key === "Backspace") && st.controlsFocusIdx >= 0 && filtered[st.controlsFocusIdx]) {
          e.preventDefault();
          const a = filtered[st.controlsFocusIdx];
          a.keys = [...(a.default_keys || [])];
          toast(`Reset "${a.label}" to default.`);
          render();
          return;
        }
      }
    }

    if (e.key === "Escape") {
      if (modalCancel) modalCancel();
      else if (st.settingsOpen) closeSettings();
    }
    if (e.key === "F5" || e.key === "F7" || ((e.ctrlKey || e.metaKey) && "rRpfgu".includes(e.key))) e.preventDefault();
  }, true);

  window.addEventListener("keyup", (e) => {
    const c = st.capture;
    if (!c || !MOD_CODES.has(e.code)) return;
    e.preventDefault(); e.stopPropagation();
    if (!c.sawNonMod && c.soloMod) {
      commitCaptured(c.soloMod);
      return;
    }
    if (e.code.startsWith("Control")) c.mods.ctrl = false;
    if (e.code.startsWith("Shift")) c.mods.shift = false;
    if (e.code.startsWith("Alt")) c.mods.alt = false;
    updateCapturePreview();
  }, true);

  window.addEventListener("mousedown", (e) => {
    if (!st.capture) return;
    if (e.target.closest && e.target.closest(".cancel")) return;
    e.preventDefault();
    const name = MOUSE_NAMES[e.button];
    if (name) {
      const c = st.capture;
      c.sawNonMod = true;
      const full = (c.mods.ctrl || c.mods.shift || c.mods.alt) ? buildComboName(c.mods, name) : name;
      commitCaptured(full);
    }
  }, true);

  window.addEventListener("wheel", (e) => {
    if (!st.capture) return;
    e.preventDefault();
    const base = e.deltaY < 0 ? "WheelUp" : e.deltaY > 0 ? "WheelDown" : null;
    if (base) {
      const c = st.capture;
      c.sawNonMod = true;
      const full = (c.mods.ctrl || c.mods.shift || c.mods.alt) ? buildComboName(c.mods, base) : base;
      commitCaptured(full);
    }
  }, { passive: false, capture: true });

  window.addEventListener("contextmenu", (e) => {
    if (!(e.target instanceof HTMLInputElement) && !(e.target.closest && e.target.closest(".selectable, pre, .log"))) e.preventDefault();
  });

  // ------------------------------------------------------------- Engine & Textures

  // ---- OdysseyVI: texture cache on disk ----
  function refreshCacheInfo() {
    invoke("texture_cache_info", { profile: st.profile }).then((i) => { st.texInfo = i; if (st.settingsOpen && st.page === "engine") render(); }).catch(() => {});
  }

  function cacheCard() {
    const p = st.profile;
    const C = S.engine.cache;
    const rb = restartBadge();
    const info = st.texInfo;
    if (!info && !st.cacheAsked) { st.cacheAsked = true; refreshCacheInfo(); }
    const gb = (b) => (b / 1073741824).toFixed(b >= 10737418240 ? 0 : 1) + " GB";
    return card(C.title, C.tip,
      boolSetting(C.on, p.texture_cache !== false, (v) => { p.texture_cache = v; changed(true, true); refreshCacheInfo(); }, [h("span", { class: "badge ok" }, C.badge), rb]),
      settingRow(C.folder, null, h("div", { class: "row end" },
        h("code", { class: "cache-dir" }, info ? info.dir : "…"),
        h("button", { class: "btn small", onclick: async () => { const d = await invoke("pick_folder").catch(() => null); if (d) {
          const root = d.replace(/[\\/]+$/, "");
          p.texture_cache_dir = root + "\\OdysseyCache\\textures";
          // OdysseyVI 1.1.2: a folder that already holds a shader & pipeline cache (one moved
          // over whole) takes that cache too, so both caches move together.
          const both = await invoke("has_shader_cache", { dir: d }).catch(() => false);
          if (both && (p.cache_dir || "").replace(/[\\/]+$/, "").toLowerCase() !== root.toLowerCase()) { p.cache_dir = root; toast(fmt(C.movedToo, { dir: root })); }
          changed(true, true); refreshCacheInfo();
        } } }, icon("folder"), C.change),
        p.texture_cache_dir && h("button", { class: "btn ghost small", onclick: () => { p.texture_cache_dir = ""; changed(true, true); refreshCacheInfo(); } }, C.auto))),
      sliderRow({
        triple: C.size,
        value: p.texture_cache_limit_gb || 200,
        min: 10, max: 400, step: 10, unit: "{v} GB",
        badges: rb,
        onInput: (v) => { p.texture_cache_limit_gb = v; },
        onCommit: (v) => { p.texture_cache_limit_gb = v; changed(true, true); },
      }),
      info && notice("info", fmt(C.status, { used: gb(info.bytes), files: Math.max(0, info.files - 1), free: info.free_bytes != null ? gb(info.free_bytes) : "?" })),
      h("div", { class: "row" },
        h("button", { class: "btn ghost small", onclick: refreshCacheInfo }, C.refresh),
        h("button", { class: "btn ghost small", disabled: isGameRunning(), onclick: () => choose({
          iconName: "warn", title: C.clearTitle, lines: [C.clearBody],
          choices: [[C.clear, true, async () => { const freed = await invoke("texture_cache_clear", { profile: p }).catch(() => 0); toast(fmt(C.cleared, { gb: gb(freed) })); refreshCacheInfo(); }], [S.market.cancel, false, () => {}]],
        }) }, C.clear)));
  }

  function pageEngine() {
    const p = st.profile;
    const E = S.engine;
    const rb = restartBadge();

    return h(
      "div",
      { class: "page" },
      head(S.nav.engine, E.lead, rb),
      st.restartNeeded && notice("warn", S.ingame.pendingBanner),
      card(S.engine.lowMem.title, S.engine.lowMem.tip,
        boolSetting(S.engine.lowMem.row, st.profile.low_memory !== false, (v) => { st.profile.low_memory = v; changed(true, true); }, [st.system && st.system.ram_mb <= 25000 ? h("span", { class: "badge ok" }, S.engine.lowMem.badge) : null, restartBadge()])),
      cacheCard(),
      card(
        E.texCard,
        null,
        boolSetting(E.honestMem, p.honest_title_memory, (v) => { p.honest_title_memory = v; changed(true, true); }, [h("span", { class: "badge ok" }, "Fixes blurry textures"), rb]),
        sliderRow({
          triple: E.partialFrames,
          value: p.texture_partial_frames,
          min: 1, max: 30, step: 1, unit: S.common.frames,
          badges: rb,
          onInput: (v) => { p.texture_partial_frames = v; },
          onCommit: (v) => { p.texture_partial_frames = v; changed(true, true); },
        }),
        sliderRow({
          triple: E.stageMs,
          value: p.texture_stage_ms || 16,
          min: 4, max: 40, step: 2, unit: S.common.ms,
          badges: rb,
          onInput: (v) => { p.texture_stage_ms = v; },
          onCommit: (v) => { p.texture_stage_ms = v; changed(true, true); },
        }),
        sliderRow({
          triple: E.poolSpares,
          value: p.texture_pool_spares,
          min: 2, max: 32, step: 2, unit: "{v} blocks",
          badges: rb,
          onInput: (v) => { p.texture_pool_spares = v; },
          onCommit: (v) => { p.texture_pool_spares = v; changed(true, true); },
        }),
        sliderRow({
          triple: E.roomPercent,
          value: p.texture_room_percent,
          min: 70, max: 97, step: 1, unit: S.common.percent,
          badges: rb,
          onInput: (v) => { p.texture_room_percent = v; },
          onCommit: (v) => { p.texture_room_percent = v; changed(true, true); },
        }),
      ),
      card(
        E.perfCard,
        null,
        settingRow(
          E.submitFrames,
          [h("span", { class: "badge ok" }, "-10 ms stall"), rb],
          seg([1, 2, 3].map((n) => [String(n), p.submit_frames === n, () => { p.submit_frames = n; changed(true, true); }])),
        ),
        boolSetting(E.joinBarriers, p.join_barriers !== false, (v) => { p.join_barriers = v; changed(true, true); }, [h("span", { class: "badge ok" }, "-2.4 ms"), rb]),
        boolSetting(E.wideCopy, p.wide_copy, (v) => { p.wide_copy = v; changed(true, true); }, rb),
        boolSetting(E.portJournal, p.port_journal, (v) => { p.port_journal = v; changed(true, true); }, rb),
        boolSetting(E.dredLight, p.dred_light !== false, (v) => { p.dred_light = v; changed(true, true); }, rb),
      ),
      card(
        E.vramCard,
        null,
        sliderRow({
          triple: E.cardBuffers,
          value: p.card_buffers_mb,
          min: 256, max: 3072, step: 128, unit: S.common.mb,
          badges: rb,
          onInput: (v) => { p.card_buffers_mb = v; },
          onCommit: (v) => { p.card_buffers_mb = v; changed(true, true); },
        }),
        sliderRow({
          triple: E.cardWindows,
          value: p.card_windows_mb,
          min: 256, max: 2048, step: 128, unit: S.common.mb,
          badges: rb,
          onInput: (v) => { p.card_windows_mb = v; },
          onCommit: (v) => { p.card_windows_mb = v; changed(true, true); },
        }),
      ),
    );
  }

  // ------------------------------------------------------------- Shaders & Auto Tune

  /** OdysseyVI 1.1.2: the shader & pipeline cache's folder, chosen here or in Advanced: saved
   * at once, then the card above reads the new folder. */
  async function pickShaderCache(p) {
    const f = await invoke("pick_folder").catch(() => null);
    if (!f) return;
    p.cache_dir = f;
    // OdysseyVI 1.1.3B7: one cache folder. The texture cache goes along to <folder>\OdysseyCache\textures
    // (the layout the Texture cache card makes), unless the player keeps it where it is.
    const root = f.replace(/[\\/]+$/, "");
    const texTo = root + "\\OdysseyCache\\textures";
    const texNow = (p.texture_cache_dir || "").replace(/[\\/]+$/, "");
    const finish = async () => {
      changed(true, true);
      await saveNow(false).catch((e) => toast(errText(e), true));
      await refreshCache();
      refreshCacheInfo();
    };
    if (texNow.toLowerCase() === texTo.toLowerCase()) return finish();
    const K = S.cache;
    choose({
      iconName: "folder",
      title: K.bothTitle,
      lines: [fmt(K.bothLine, { dir: texTo, now: texNow || K.bothAuto })],
      choices: [
        [K.bothYes, true, () => { p.texture_cache_dir = texTo; finish(); }],
        [K.bothNo, false, () => { finish(); }],
      ],
    });
  }

  async function refreshCache() {
    try { st.cacheInfo = await invoke("cache_check"); } catch { st.cacheInfo = null; }
    if (st.settingsOpen && st.page === "cache") render();
  }

  function pageCache() {
    const p = st.profile;
    const K = S.cache;
    const v = st.victory || { path: null };
    const running = !!(st.run && st.run.running);
    const ci = st.cacheInfo;
    const r = st.tune;
    const sys = st.system;

    const reasonText = (x) => fmt(K.reasons[x.code] || x.code, x.args);
    const list = (items, cls, ic) => h("ul", { class: "reasons" }, items.map((x) => h("li", { class: cls }, icon(ic), h("span", null, reasonText(x)))));

    return h(
      "div",
      { class: "page" },
      head(S.nav.cache, K.lead),
      shaderPackCard(),
      card(
        K.cacheCard,
        null,
        ci && notice(ci.cold ? "warn" : "ok", fmt(K.cacheInfo, { dir: ci.dir, mb: ci.pipelines_mb, warmed: ci.warmed_pipelines, known: ci.known_pipelines })),
        h("div", { class: "row" },
          h("button", { class: "btn small", disabled: running, onclick: () => pickShaderCache(st.profile) }, icon("folder"), K.changeFolder),
          tip(K.changeFolderTip)),
        h(
          "div",
          { class: "row" },
          h("button", { class: "btn primary", disabled: running || !v.path, onclick: () => startRun("prebuild") }, icon("bolt"), K.warmBtn),
          tip(K.warmTip),
          h("button", { class: "btn", disabled: running || !v.path, onclick: () => startRun("shaders") }, icon("spark"), K.shadersBtn),
          tip(K.shadersTip),
          h("button", {
            class: "btn ghost",
            disabled: running,
            onclick: () => {
              choose({
                iconName: "warn",
                title: K.clearConfirmTitle,
                lines: [K.clearConfirmBody],
                choices: [
                  [K.clearBtn, true, async () => {
                    try {
                      const n = await invoke("clear_shader_cache");
                      toast(n > 0 ? K.clearDone : K.clearEmpty);
                      await refreshCache();
                    } catch (e) { toast(errText(e), true); }
                  }],
                  [S.controls.cancel, false, () => {}],
                ],
              });
            },
          }, K.clearBtn),
          tip(K.clearTip),
        ),
        boolSetting(K.warmAll, p.prebuild_all, (x) => { p.prebuild_all = x; changed(true, false); }),
      ),
      card(
        K.tuneCard,
        null,
        sys && sys.gpu && h("p", { class: "muted small", text: `${sys.gpu.name} (${gb(sys.gpu.vram_mb)} VRAM) · ${sys.cpu_name} (${sys.cpu_threads} threads) · ${gbWhole(sys.ram_mb)} RAM · ${sys.display_width}×${sys.display_height}` }),
        h(
          "div",
          { class: "row spacer-top" },
          h("button", {
            class: "btn primary",
            onclick: async () => {
              try {
                st.system = await invoke("get_system");
                st.tune = await invoke("auto_tune");
                render();
              } catch (e) { toast(errText(e), true); }
            },
          }, icon("spark"), K.tuneBtn),
        ),
        r && h(
          "div",
          { class: "spacer-top" },
          list(r.picks, "pick", "check"),
          r.warnings.length > 0 && list(r.warnings, "warn", "warn"),
          r.notes.length > 0 && list(r.notes, "note", "info"),
          h("div", { class: "row end spacer-top" }, h("button", {
            class: "btn primary",
            onclick: async () => {
              st.profile = r.profile;
              await saveNow(true);
              toast(K.tuneApplied);
              sound.sfx("success");
              render();
            },
          }, K.tuneApply)),
        ),
      ),
    );
  }

  // ------------------------------------------------------------- Advanced

  async function refreshLossless() {
    try { st.lossless = await invoke("lossless_status"); } catch { st.lossless = null; }
    if (st.settingsOpen && (st.page === "advanced" || st.page === "graphics" || st.page === "easy")) render();
  }


  function pageAdvanced() {
    const A = S.advanced;
    const p = st.profile;
    const v = st.victory || { path: null, how: "none" };
    const paths = st.paths || st.start.paths;
    const ls = st.lossless;
    const cmdBox = h("pre", { class: "box selectable" }, "...");
    invoke("command_preview").then((c) => { cmdBox.textContent = c; }).catch(() => {});

    const folderRow = (triple, key, folder) =>
      settingRow(
        triple,
        restartBadge(),
        [
          h("div", { class: "path selectable", title: folder.path }, folder.path),
          h("div", { class: "row" },
            h("div", { class: "spacer" }),
            p[key] && h("button", { class: "btn ghost small", onclick: async () => { p[key] = ""; changed(true, true); if (key === "cache_dir") { await saveNow(false).catch(() => {}); refreshCache(); } } }, S.common.useDefault),
            h("button", { class: "btn small", onclick: async () => {
              if (key === "cache_dir") return pickShaderCache(p);
              const f = await invoke("pick_folder"); if (f) { p[key] = f; changed(true, true); }
            } }, icon("folder"), S.common.browse),
          ),
        ],
      );

    return h(
      "div",
      { class: "page" },
      head(S.nav.advanced, A.lead),
      card(
        A.victoryTitle,
        null,
        h("div", { class: "row" },
          h("div", { class: "path selectable" + (v.path ? "" : " empty") }, v.path || S.home.engineNone),
          h("button", { class: "btn small", onclick: pickEngine }, icon("folder"), S.common.browse),
          p.victory_exe && h("button", { class: "btn ghost small", onclick: async () => { p.victory_exe = ""; await saveNow(true); render(); } }, A.victoryAuto),
        ),
      ),
      (() => {
        const gdkx = st.gdkx || { installed: false, xg_dll: null, version: null, source: "none" };
        const badgeText = gdkx.installed ? S.home.gdkxInstalled : S.home.gdkxNotInstalled;
        const badgeTip = gdkx.installed && gdkx.version ? `Edition ${gdkx.version} (${gdkx.source})` : "";
        return card(
          A.gdkxTitle,
          A.gdkxTip,
          h("div", { class: "row" },
            h("span", { class: "badge " + (gdkx.installed ? "ok" : "warn"), title: badgeTip }, badgeText),
            h("div", { class: "path selectable" + (gdkx.xg_dll ? "" : " empty"), title: gdkx.xg_dll || "" }, gdkx.xg_dll || S.home.gdkxMissingDesc),
          ),
          h("div", { class: "row spacer-top" },
            h("button", { class: "btn small", onclick: pickGdkxFolder }, icon("folder"), A.gdkxFolder),
            h("button", { class: "btn small", onclick: pickGdkxDll }, icon("folder"), A.gdkxDll),
            h("button", { class: "btn ghost small", onclick: recheckGdkx }, A.gdkxRecheck),
            p.gdkx_path && h("button", { class: "btn ghost small", onclick: async () => { p.gdkx_path = ""; await saveNow(true); render(); } }, A.gdkxAuto),
          ),
          settingRow(
            A.gdkxToggle,
            restartBadge(),
            h("div", { class: "row end" }, toggle(
              !!(p.use_gdkx && gdkx.installed),
              (next) => {
                if (!gdkx.installed) { toast(S.home.gdkxNeedInstall, true); return; }
                p.use_gdkx = next;
                changed(true, true);
              },
              A.gdkxToggle[0],
              !gdkx.installed,
            )),
          ),
        );
      })(),
      card(A.foldersTitle, null, folderRow(A.cache, "cache_dir", paths.cache), folderRow(A.data, "data_dir", paths.data)),
      card(
        A.losslessTitle,
        null,
        ls && (ls.installed ? h("span", { class: "badge ok" }, "Lossless Scaling Installed") : h("span", { class: "badge later" }, "Not installed")),
        boolSetting(A.losslessStart, p.lossless.start_with_game && !!(ls && ls.installed), (x) => { p.lossless.start_with_game = x; changed(true, false); }),
        h("div", { class: "row spacer-top" },
          h("button", {
            class: "btn small",
            disabled: !(ls && ls.settings_exists) || (ls && ls.running),
            onclick: async () => {
              try {
                await saveNow(false);
                await invoke("lossless_write");
                toast("Lossless Scaling profile updated.");
                refreshLossless();
              } catch (e) { toast(errText(e), true); }
            },
          }, A.losslessWrite),
        ),
      ),
      card(
        A.doctorTitle,
        null,
        h("div", { class: "row" },
          h("button", {
            class: "btn",
            disabled: st.doctorBusy || !v.path,
            onclick: async () => {
              st.doctorBusy = true; render();
              try { st.doctor = await invoke("doctor"); } catch (e) { st.doctor = { ok: false, text: errText(e) }; }
              st.doctorBusy = false; render();
            },
          }, st.doctorBusy ? "Checking…" : A.doctorBtn),
          h("button", { class: "btn ghost small", onclick: () => openPlace("log") }, A.openLog),
          h("button", { class: "btn ghost small", onclick: () => openPlace("keys-folder") }, A.openData),
          h("button", { class: "btn ghost small", onclick: () => openPlace("launcher-folder") }, A.openLauncher),
        ),
        st.doctor && h("pre", { class: "box selectable spacer-top" }, st.doctor.text),
      ),
      card(A.commandTitle, null, cmdBox),
    );
  }

  // ------------------------------------------------------- modal & best

  let modalCancel = null;
  function showModal(box) {
    const modal = $("#modal");
    modal.replaceChildren(box);
    modal.classList.remove("hidden");
  }
  function hideModal() {
    $("#modal").classList.add("hidden");
    $("#modal").replaceChildren();
  }

  function choose({ iconName, title, lines, choices, countdown }) {
    let timer = null;
    const close = () => { clearInterval(timer); modalCancel = null; hideModal(); };
    const buttons = choices.map(([label, primary, act]) => h("button", { class: "btn " + (primary ? "primary" : "ghost"), onclick: () => { close(); act(); } }, label));
    const countEl = countdown ? h("p", { class: "faint" }) : null;
    showModal(
      h(
        "div",
        { class: "modal-box", role: "dialog", "aria-modal": "true" },
        h("div", { class: "pulse" }, icon(iconName)),
        h("h3", null, title),
        lines.filter(Boolean).map((l, i) => h("p", { class: i ? "faint" : "muted" }, l)),
        h("div", { class: "actions" }, buttons),
        countEl,
      ),
    );
    modalCancel = close;
    const def = buttons.find((b) => b.classList.contains("primary")) || buttons[0];
    setTimeout(() => def.focus(), 30);
    if (countdown) {
      let left = countdown;
      const tick = () => { countEl.textContent = left + " s"; if (left-- <= 0) def.click(); };
      tick();
      timer = setInterval(tick, 1000);
    }
  }

  async function optimise() {
    try {
      st.profile = await invoke("best_apply");
      await saveNow(true);
      toast(S.best.done);
      sound.sfx("success");
      render();
    } catch (e) { toast(errText(e), true); }
  }

  async function offerBest() {
    let offer;
    try { offer = await invoke("best_offer"); } catch { return; }
    if (offer.problem) toast(fmt(S.best.problem, { e: offer.problem }), true);
    if (!offer.due) return;
    const e = offer.pick.entry;
    choose({
      iconName: "spark",
      title: S.best.title,
      lines: [fmt(e.measured.fps_median > 0 ? S.best.line : S.best.lineUnmeasured, { pc: e.pc, fps: e.measured.fps_median, note: e.measured.note }), offer.pick.exact ? S.best.exact : S.best.guess],
      choices: [
        [S.best.use, true, optimise],
        [S.best.keep, false, async () => { try { st.profile = await invoke("best_decline"); } catch {} }],
      ],
    });
  }

  // ------------------------------------------------------------------ runs

  // ---- OdysseyVI 1.0.0: checks before Play ----
  // OdysseyVI 1.1: sessions and benchmark results belong to the player who is signed in.
  const PER_PLAYER = ["sessions", "bench"];
  const rawGet = (k) => { try { return localStorage.getItem("odyssey." + k); } catch { return null; } };
  const rawSet = (k, v) => { try { localStorage.setItem("odyssey." + k, v); } catch {} };
  const keyFor = (k) => { const id = rawGet("player"); return id && PER_PLAYER.includes(k) ? `p.${id}.${k}` : k; };
  const store = {
    get(k) { return rawGet(keyFor(k)); },
    set(k, v) { rawSet(keyFor(k), v); },
  };

  // ---- OdysseyVI 1.1: player profiles (saved on this PC; a name and a picture, no password) ----
  // Settings that stay with the PC, not the player.
  const PC_FIELDS = ["victory_exe", "game_exe", "cache_dir", "data_dir", "texture_cache_dir", "dlss_sdk_dir", "use_gdkx", "gdkx_path", "version", "best_seen"];
  const AVATARS = [
    ["#ff5d8f", "#ffb45e"], ["#7b5cff", "#ff5d8f"], ["#1fc8db", "#2cb5e8"], ["#ff8a4c", "#ffd36e"],
    ["#22c55e", "#14b8a6"], ["#f43f5e", "#7c3aed"], ["#0ea5e9", "#a855f7"], ["#facc15", "#fb7185"],
  ];
  const players = {
    list() { try { return JSON.parse(rawGet("players") || "[]"); } catch { return []; } },
    save(list) { rawSet("players", JSON.stringify(list)); },
    current() { const id = rawGet("player"); return this.list().find((x) => x.id === id) || null; },
    snapshot(profile) {
      const out = {};
      for (const [k, v] of Object.entries(profile || {})) if (!PC_FIELDS.includes(k)) out[k] = v;
      return out;
    },
    remember(profile) {
      const id = rawGet("player");
      if (!id) return;
      const list = this.list();
      const me = list.find((x) => x.id === id);
      if (!me) return;
      me.settings = this.snapshot(profile);
      this.save(list);
    },
    create(name, avatar) {
      const list = this.list();
      const id = Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
      const first = list.length === 0;
      list.push({ id, name: name.trim().slice(0, 24), avatar, created: Date.now(), settings: st.profile ? this.snapshot(st.profile) : null });
      this.save(list);
      if (first) {
        // The first player keeps the play history made before profiles existed.
        for (const k of PER_PLAYER) { const old = rawGet(k); if (old) rawSet(`p.${id}.${k}`, old); }
      }
      rawSet("player", id);
      return id;
    },
    async switchTo(id) {
      if (id === rawGet("player")) return;
      this.remember(st.profile);
      rawSet("player", id);
      const me = this.current();
      if (me && me.settings) {
        Object.assign(st.profile, me.settings);
        await saveNow(false).catch((e) => toast(errText(e), true));
      }
      renderPlayerChip();
      render();
      toast(fmt(S.player.switched, { name: me ? me.name : "" }));
    },
    remove(id) {
      const list = this.list().filter((x) => x.id !== id);
      this.save(list);
      for (const k of PER_PLAYER) { try { localStorage.removeItem(`odyssey.p.${id}.${k}`); } catch {} }
      if (rawGet("player") === id) rawSet("player", list[0] ? list[0].id : "");
    },
  };

  function avatarEl(player, size) {
    const sz = size || 34;
    const box = h("span", { class: "avatar" });
    box.style.width = sz + "px";
    box.style.height = sz + "px";
    box.style.fontSize = Math.round(sz * 0.42) + "px";
    const a = player && player.avatar;
    if (a && a.startsWith("data:image/")) {
      box.append(h("img", { src: a, alt: "" }));
    } else {
      const [c1, c2] = AVATARS[Number(a) || 0] || AVATARS[0];
      box.style.background = `linear-gradient(135deg, ${c1}, ${c2})`;
      const name = (player && player.name) || "?";
      box.textContent = name.split(/\s+/).map((w) => w[0]).join("").slice(0, 2).toUpperCase();
    }
    return box;
  }

  // A picture of the player's own, made small (160 px square) so it keeps well.
  function pickAvatarFile() {
    return new Promise((resolve) => {
      const input = h("input", { type: "file", accept: "image/*" });
      input.addEventListener("change", () => {
        const f = input.files && input.files[0];
        if (!f) return resolve(null);
        const r = new FileReader();
        r.onload = () => {
          const img = new Image();
          img.onload = () => {
            const c = document.createElement("canvas");
            c.width = c.height = 160;
            const side = Math.min(img.width, img.height);
            c.getContext("2d").drawImage(img, (img.width - side) / 2, (img.height - side) / 2, side, side, 0, 0, 160, 160);
            resolve(c.toDataURL("image/jpeg", 0.85));
          };
          img.onerror = () => resolve(null);
          img.src = r.result;
        };
        r.readAsDataURL(f);
      });
      input.click();
    });
  }

  function renderPlayerChip() {
    const chip = document.getElementById("player-chip");
    if (!chip) return;
    const me = players.current();
    chip.replaceChildren(avatarEl(me, 28), h("span", { class: "player-name" }, me ? me.name : S.player.create));
    chip.title = me ? fmt(S.player.welcome, { name: me.name }) : S.player.create;
  }

  // Making a profile: on first run, and from the profile page.
  function profileDialog(onDone) {
    const P = S.player;
    let el = document.getElementById("onboard-player");
    if (!el) { el = h("div", { class: "onboard", id: "onboard-player", role: "dialog", "aria-modal": "true" }); document.body.append(el); }
    const d = st.newPlayer || (st.newPlayer = { name: "", avatar: String(Math.floor(Math.random() * AVATARS.length)) });
    const nameIn = h("input", { class: "mk-input player-input", type: "text", maxlength: "24", placeholder: P.namePh, value: d.name, "aria-label": P.nameLabel });
    nameIn.addEventListener("input", () => { d.name = nameIn.value; create.disabled = !d.name.trim(); preview.replaceChildren(avatarEl({ name: d.name || "?", avatar: d.avatar }, 88)); });
    const preview = h("div", { class: "player-preview" }, avatarEl({ name: d.name || "?", avatar: d.avatar }, 88));
    const pick = (a) => { d.avatar = a; profileDialog(onDone); };
    const create = h("button", { class: "btn primary", type: "button", disabled: !d.name.trim(), onclick: () => {
      players.create(d.name, d.avatar);
      st.newPlayer = null;
      el.remove();
      renderPlayerChip();
      render();
      toast(fmt(P.welcome, { name: players.current().name }));
      if (onDone) onDone();
    } }, P.createBtn);
    const canClose = players.list().length > 0;
    el.replaceChildren(h("div", { class: "onb-box" },
      h("div", { class: "onb-top" }, h("img", { src: "assets/logo-v-256.png", alt: "" }), S.app.name),
      h("h2", null, P.dialogTitle),
      h("p", null, P.dialogText),
      h("div", { class: "player-make" },
        preview,
        h("div", { class: "player-fields" },
          h("label", { class: "setting-label" }, P.nameLabel), nameIn,
          h("div", { class: "setting-label" }, P.pictureLabel),
          h("div", { class: "avatar-picks" },
            AVATARS.map((_, i) => h("button", { class: "avatar-pick" + (d.avatar === String(i) ? " on" : ""), type: "button", "aria-label": fmt(P.colourN, { n: i + 1 }), onclick: () => pick(String(i)) }, avatarEl({ name: d.name || "?", avatar: String(i) }, 34))),
            h("button", { class: "btn ghost small", type: "button", onclick: async () => { const a = await pickAvatarFile(); if (a) pick(a); } }, icon("folder"), P.ownPicture)))),
      h("div", { class: "onb-actions" },
        canClose && h("button", { class: "btn ghost", type: "button", onclick: () => { st.newPlayer = null; el.remove(); } }, S.common.cancel || "Cancel"),
        create)));
    setTimeout(() => nameIn.focus(), 30);
  }

  function pageProfile() {
    const P = S.player;
    const me = players.current();
    if (!me) {
      return h("div", { class: "page" }, head(P.title, P.lead),
        card(null, null, h("p", null, P.none), h("div", { class: "row" }, h("button", { class: "btn primary", type: "button", onclick: () => profileDialog() }, P.create))));
    }
    const sessions = JSON.parse(store.get("sessions") || "[]");
    const bench = JSON.parse(store.get("bench") || "[]");
    const total = sessions.reduce((a, x) => a + (x.seconds || 0), 0);
    const withFps = sessions.filter((x) => x.avg);
    const avg = withFps.length ? withFps.reduce((a, x) => a + x.avg, 0) / withFps.length : null;
    const best = bench.reduce((m, x) => Math.max(m, x.avg || 0), 0);
    const shots = st.captures ? st.captures.length : null;
    if (!st.captures && !st.capturesBusy) loadCaptures();
    const nameIn = h("input", { class: "mk-input player-input", type: "text", maxlength: "24", value: me.name, "aria-label": P.nameLabel });
    nameIn.addEventListener("change", () => {
      const v = nameIn.value.trim();
      if (!v) { nameIn.value = me.name; return; }
      const list = players.list();
      const x = list.find((y) => y.id === me.id);
      x.name = v.slice(0, 24);
      players.save(list);
      // OdysseyVI 1.1.3B52: the multiplayer name follows.
      if (syncMpName()) changed(false, true);
      renderPlayerChip();
      render();
    });
    const setAvatar = (a) => { const list = players.list(); list.find((y) => y.id === me.id).avatar = a; players.save(list); renderPlayerChip(); render(); };
    const others = players.list().filter((x) => x.id !== me.id);
    return h("div", { class: "page" },
      head(P.title, P.lead),
      h("section", { class: "card player-card" },
        avatarEl(me, 96),
        h("div", { class: "player-card-main" },
          h("div", { class: "player-card-name" }, me.name),
          h("div", { class: "faint" }, fmt(P.since, { date: new Date(me.created).toLocaleDateString(undefined, { day: "numeric", month: "long", year: "numeric" }) })),
          h("div", { class: "stat-row" },
            [[P.statHours, total ? dur(total) : "–"], [P.statSessions, String(sessions.length)], [P.statFps, avg ? avg.toFixed(0) : "–"], [P.statBest, best ? best.toFixed(0) + " fps" : "–"], [P.statShots, shots == null ? "…" : String(shots)], [P.statVersion, S.app.version]]
              .map(([k, v]) => h("div", { class: "stat" }, h("div", { class: "stat-v" }, v), h("div", { class: "stat-k" }, k)))))),
      card(P.editTitle, null,
        settingRow([P.nameLabel, P.nameLine], null, nameIn),
        settingRow([P.pictureLabel, P.pictureLine], null, h("div", { class: "avatar-picks" },
          AVATARS.map((_, i) => h("button", { class: "avatar-pick" + (me.avatar === String(i) ? " on" : ""), type: "button", "aria-label": fmt(P.colourN, { n: i + 1 }), onclick: () => setAvatar(String(i)) }, avatarEl({ name: me.name, avatar: String(i) }, 30))),
          h("button", { class: "btn ghost small", type: "button", onclick: async () => { const a = await pickAvatarFile(); if (a) setAvatar(a); } }, icon("folder"), P.ownPicture)))),
      card(P.othersTitle, P.othersTip,
        others.length === 0 && h("p", { class: "faint" }, P.onlyYou),
        others.map((x) => h("div", { class: "setting" },
          h("div", { class: "row" }, avatarEl(x, 34), h("div", { class: "setting-label" }, x.name)),
          h("div", { class: "setting-control row end" },
            h("button", { class: "btn small", type: "button", disabled: isGameRunning(), onclick: () => players.switchTo(x.id) }, P.switchBtn),
            h("button", { class: "btn ghost small", type: "button", onclick: () => { if (confirmDelete(x.name)) { players.remove(x.id); render(); } } }, P.deleteBtn)))),
        h("div", { class: "row" }, h("button", { class: "btn", type: "button", onclick: () => profileDialog() }, icon("spark"), P.addBtn))),
    );
  }
  function confirmDelete(name) {
    // A second press within 4 s confirms (no browser dialogs).
    const now = Date.now();
    if (st.delAsk && st.delAsk.name === name && now - st.delAsk.at < 4000) { st.delAsk = null; return true; }
    st.delAsk = { name, at: now };
    toast(fmt(S.player.deleteAgain, { name }));
    return false;
  }

  async function startFlow(fromCommandLine) {
    if (st.run && st.run.running) return;
    st.userStopped = false;
    // OdysseyVI 1.1.3B59: a game folder that isn't complete (a download not finished, a file missing or
    // the wrong size) is said plainly, rather than the game stopping itself a second in.
    if (!fromCommandLine && st.profile && st.profile.game_exe && !st.gameFilesOk) {
      let problems = [];
      try { problems = await invoke("game_files", { gameExe: st.profile.game_exe }); } catch {}
      if (problems.length) {
        const G = S.gameFiles;
        const shown = problems.slice(0, 8).map((x) => "• " + x);
        if (problems.length > 8) shown.push(fmt(G.more, { n: problems.length - 8 }));
        choose({
          iconName: "warn",
          title: G.title,
          lines: [G.lead, ...shown, G.then],
          choices: [
            [G.cancel, true, () => {}],
            [G.playAnyway, false, () => { st.gameFilesOk = true; startFlow(fromCommandLine); }],
          ],
        });
        return;
      }
    }
    if (fromCommandLine || store.get("skipChecks") === "1") return startFlowInner(fromCommandLine);
    const R = S.ready;
    const p = st.profile;
    const paths = [p.game_exe, st.victory && st.victory.path, st.cacheInfo && st.cacheInfo.dir, st.texInfo && st.texInfo.dir].filter(Boolean);
    let pf = null;
    try { pf = await invoke("preflight", { paths }); } catch {}
    const issues = [];
    const d3d = st.setup && st.setup.items.find((i) => i.id === "d3d12");
    if (d3d && d3d.needed_to_play && !d3d.installed) issues.push(R.win10);
    const tempish = (x) => /\\(appdata\\local\\temp|windows\\temp)\\|\\rar\$/i.test(x || "");
    if ((pf && pf.launcher_in_temp) || paths.some(tempish)) issues.push(R.temp);
    if (pf && pf.total_ram_mb > 0 && pf.free_ram_mb < 6144) {
      const hogs = (pf.hogs || []).map((x) => `${x.name} (${(x.mb / 1024).toFixed(1)} GB)`).join(", ");
      issues.push(fmt(R.ram, { free: (pf.free_ram_mb / 1024).toFixed(1) }) + (hogs ? " " + fmt(R.hogs, { list: hogs }) : ""));
    }
    if (pf && pf.gpu_apps && pf.gpu_apps.length) issues.push(fmt(R.gpuApps, { list: pf.gpu_apps.join(", ") }));
    // OdysseyVI 1.1.3B7: the game or a cache on a hard drive (the streaming then waits on it).
    const slow = [...new Set(((pf && pf.hard_drives) || []).map((x) => x.slice(0, 2).toUpperCase()))];
    if (slow.length) issues.push(fmt(R.hdd, { drives: slow.join(", ") }));
    for (const [path, mb] of (pf && pf.free_disk_mb) || []) {
      if (mb < 4096) issues.push(fmt(R.disk, { drive: path.slice(0, 2), free: (mb / 1024).toFixed(1) }));
    }
    if (!issues.length) return startFlowInner(fromCommandLine);
    const choices = [
      [R.playAnyway, false, () => startFlowInner(fromCommandLine)],
      [R.cancel, true, () => {}],
      [R.dontCheck, false, () => { store.set("skipChecks", "1"); startFlowInner(fromCommandLine); }],
    ];
    if (d3d && d3d.needed_to_play && !d3d.installed) choices.unshift([R.fixWin10, true, () => invoke("setup_install", { id: "d3d12", victoryExe: p.victory_exe || "" }).then(() => toast(S.setup.started)).catch((e) => toast(errText(e), true))]);
    choose({ iconName: "warn", title: R.title, lines: [R.lead, ...issues.map((x) => "• " + x)], choices });
  }

  async function startFlowInner(fromCommandLine) {
    if (st.run && st.run.running) return;
    let check = null;
    try { await saveNow(false); check = await invoke("cache_check"); } catch {}
    if (check && check.cold && check.known_pipelines > 0) {
      const C = S.cold;
      const line = check.cold === "missing" ? C.missing : check.cold === "small" ? fmt(C.small, { mb: check.pipelines_mb, warmed: check.warmed_pipelines }) : C.old;
      choose({
        iconName: "bolt",
        title: C.title,
        lines: [line, C.then],
        countdown: fromCommandLine ? 10 : 0,
        choices: [
          [C.prebuild, true, () => { st.startAfterPrebuild = true; startRun("prebuild"); }],
          [C.anyway, false, () => startRun("play")],
        ],
      });
      return;
    }
    // A graphics mode not warmed yet (switched since the last warm): warm it, then play.
    let needWarm = false;
    try { needWarm = await invoke("warm_needed"); } catch {}
    if (needWarm) {
      const mode = (S.home.modes[st.profile.preset] || {}).title || st.profile.preset;
      toast(fmt(S.cold.modeChanged, { mode }));
      st.startAfterPrebuild = true;
      startRun("prebuild");
      return;
    }
    startRun("play");
  }

  async function startRun(kind) {
    try {
      await saveNow(false);
      const cmd = kind === "play" ? "start_play" : kind === "shaders" ? "start_translate_shaders" : "start_prebuild";
      const r = await invoke(cmd);
      if (kind === "play") {
        st.launchedProfileSnapshot = JSON.stringify(st.profile);
        st.restartNeeded = false;
      }
      st.logSize = -1;
      logEl.replaceChildren();
      if (r.lossless_error) toast(fmt(S.common.losslessFailed, { e: r.lossless_error }), true);
      await poll();
      render();
    } catch (e) {
      st.startAfterPrebuild = false;
      toast(errText(e), true);
    }
  }

  // ---- OdysseyVI 1.0.5: the PortWatch race, scored the way portwatch-vi.xyz scores it ----
  // (Their assets/js/scoring.js: a ladder to Playable at 50%, then four tracks to 100%.)
  const PW = (() => {
    const MILESTONES = [["groundwork", "Groundwork", 0], ["loads", "Exe runs", 10], ["boots", "First frame", 20], ["menu", "Main menu", 30], ["world", "In the world", 40], ["playable", "Playable", 50], ["complete", "Complete", 100]];
    const TICK = Object.fromEntries(MILESTONES.map(([k, , at]) => [k, at]));
    const LADDER = ["loads", "boots", "menu", "world", "playable"];
    const GROUND = [["loader", 0.2], ["shaders", 0.28], ["graphics", 0.32], ["proven", 0.2]];
    const TRACKS = [["story", 0.35], ["render", 0.25], ["perf", 0.2], ["stability", 0.2]];
    const STAB = { unknown: 0, constant: 0, often: 0.25, sometimes: 0.55, rarely: 0.8, stable: 1 };
    const c01 = (v) => (Number.isFinite(+v) ? Math.min(1, Math.max(0, +v)) : 0);
    const lad = (v) => (v === true ? 1 : v === false || v == null ? 0 : c01(v));
    function score(e) {
      const gw = GROUND.reduce((a, [k, w]) => a + w * c01(e.groundwork && e.groundwork[k]), 0);
      const g = e.gta || {};
      let sc = TICK.loads * gw, reached = "groundwork", prev = sc;
      for (const k of LADDER) {
        const v = lad(g[k]);
        if (v >= 1) { sc = TICK[k]; prev = sc; reached = k; continue; }
        if (v > 0) sc = Math.max(sc, prev + v * (TICK[k] - prev));
        break;
      }
      const tr = { story: c01(g.story), render: c01(g.render), perf: c01((+g.fps || 0) / 30), stability: typeof g.stability === "number" ? c01(g.stability) : (STAB[g.stability] || 0) };
      const q = TRACKS.reduce((a, [k, w]) => a + w * tr[k], 0);
      if (reached === "playable") { sc = TICK.playable + q * (TICK.complete - TICK.playable); if (q >= 1) reached = "complete"; }
      if (Number.isFinite(e.manualScore)) sc = Math.min(100, Math.max(0, e.manualScore));
      return { score: Math.round(sc * 10) / 10, reached, label: MILESTONES.find(([k]) => k === reached)[1], tracks: tr };
    }
    const isPrivate = (e) => !(typeof e.repo === "string" && e.repo.includes("/"));
    const counts = (e) => !e.nuked || (e.nuked && e.nuked.keepScore === true);
    function race(efforts) {
      const ranked = efforts.filter(counts).map((e) => ({ e, ...score(e) }))
        .sort((a, b) => b.score - a.score || ((b.e.stats && b.e.stats.stars) || 0) - ((a.e.stats && a.e.stats.stars) || 0));
      const top = ranked.slice(0, 3);
      const furthest = ranked.reduce((m, r) => Math.max(m, MILESTONES.findIndex(([k]) => k === r.reached)), 0);
      return { ranked, leader: ranked[0] || null, top3: top.length ? Math.round(top.reduce((a, r) => a + r.score, 0) / top.length * 10) / 10 : 0, furthest: MILESTONES[furthest][1] };
    }
    return { race, score, MILESTONES, isPrivate };
  })();

  async function loadBoard(refresh) {
    st.boardBusy = true;
    try { st.board = await invoke("portwatch_board", { refresh: !!refresh }); st.boardError = null; }
    catch (e) { st.boardError = errText(e); }
    st.boardBusy = false;
    if (st.settingsOpen && st.page === "portwatch") render();
  }

  /// OdysseyVI's own place, estimated with PortWatch's rules from this PC's sessions and
  /// benchmarks: playable (it reaches the world and drives); performance from the recent
  /// average frame rate; stability from how many recent sessions crashed; story and rendering
  /// are fixed estimates (no measure of them here).
  function ourEstimate() {
    const P = S.portwatch;
    const sessions = JSON.parse(store.get("sessions") || "[]").slice(0, 20);
    const bench = JSON.parse(store.get("bench") || "[]").slice(0, 5);
    const fpsOf = bench.length ? bench.map((x) => x.avg) : sessions.filter((x) => x.avg).map((x) => x.avg);
    const fps = fpsOf.length ? fpsOf.reduce((a, x) => a + x, 0) / fpsOf.length : null;
    const crashes = sessions.filter((x) => x.crashed).length;
    const stability = sessions.length >= 3 ? Math.max(0, 1 - 2.5 * crashes / sessions.length) : "sometimes";
    const e = { gta: { loads: true, boots: true, menu: true, world: true, playable: true, story: 0.3, render: 0.65, fps: fps == null ? 18 : fps, stability } };
    const sc = PW.score(e);
    const basis = fps == null
      ? P.usBasisNone
      : fmt(P.usBasis, { fps: fps.toFixed(0), from: bench.length ? P.usFromBench : fmt(P.usFromSessions, { n: fpsOf.length }), crashes, n: sessions.length });
    return { score: sc.score, basis };
  }

  // ---- OdysseyVI 1.1.1B14: PortWatch Lab (since 2026-11-30 the site's main bar and race) ----
  /// The Lab's scale and rules, as the site's lab-engine.js has them: the ladder squeezed into 0-30%
  /// (Playable at 30), then frame rate (40%), graphical fidelity (40%, in full from 20 fps) and memory
  /// use (20%: 60% video memory, 40% RAM). A build needs 25 testers in one ray-tracing mode for a rank.
  const LAB = (() => {
    const SHARE = 30, FULL_FPS = 20, MIN_TESTERS = 25;
    const STEPS = [["loads", "Exe runs", 6], ["boots", "First frame", 12], ["menu", "Main menu", 18], ["world", "In the world", 24], ["playable", "Playable", 30], ["complete", "Complete", 100]];
    const MEM = { vram: [[8, 1], [10, 0.8], [12, 0.6], [16, 0.3], [20, 0.1], [24, 0]], ram: [[16, 1], [24, 0.7], [32, 0.4], [48, 0.1], [64, 0]] };
    const slide = (pts, x) => {
      if (x <= pts[0][0]) return pts[0][1];
      for (let i = 1; i < pts.length; i++) if (x <= pts[i][0]) return pts[i - 1][1] + ((x - pts[i - 1][0]) / (pts[i][0] - pts[i - 1][0])) * (pts[i][1] - pts[i - 1][1]);
      return pts[pts.length - 1][1];
    };
    const cl = (v) => Math.min(1, Math.max(0, +v || 0));
    // A playable build's score from its frame rate, fidelity and memory (the ladder is all reached).
    function score({ fps, render, vramGb, ramGb }) {
      const perf = cl(fps / 30), counted = cl(render) * cl(fps / FULL_FPS);
      const memory = 0.6 * slide(MEM.vram, vramGb) + 0.4 * slide(MEM.ram, ramGb);
      return Math.round((SHARE + (100 - SHARE) * (0.4 * perf + 0.4 * counted + 0.2 * memory)) * 10) / 10;
    }
    // One build in one mode, testers counting that mode only (the site's modeView).
    function view(id, b, mode) {
      const m = b.modes && b.modes[mode];
      if (b.rt === mode) return { ...b, id, testers: (m && m.testers) || b.testers };
      if (!(m && m.testers > 0) || !m.lab) return null;
      return { ...b, ...m, id, rt: mode };
    }
    function race(lab) {
      const ranked = [], waiting = [];
      for (const [id, b] of Object.entries((lab && lab.builds) || {})) {
        if ((b.status || "testing") !== "testing") continue;
        const views = ["on", "off"].map((m) => view(id, b, m)).filter((v) => v && v.lab && Number.isFinite(+v.lab.score));
        const best = views.filter((v) => v.testers >= MIN_TESTERS).sort((a, c) => c.lab.score - a.lab.score || c.testers - a.testers)[0];
        if (best) ranked.push(best);
        else waiting.push({ ...b, id, testers: Math.max(0, ...views.map((v) => v.testers)) });
      }
      ranked.sort((a, c) => c.lab.score - a.lab.score || c.testers - a.testers);
      waiting.sort((a, c) => c.testers - a.testers || String(a.name).localeCompare(String(c.name)));
      return { ranked, waiting };
    }
    const step = (b) => [...STEPS].slice(0, 5).reverse().find(([k]) => (+(b.gta && b.gta[k]) || 0) >= 1);
    return { score, race, STEPS, MIN_TESTERS, step, reached: (b) => (b.lab && b.lab.reached === "complete" ? "Complete" : (step(b) || [null, "Groundwork"])[1]) };
  })();

  /// OdysseyVI on this PC by the Lab's rules, estimated: playable; this PC's frame rate turned into
  /// the Lab's test (1440p rendered, upscaled to 4K) by how many pixels this PC renders; fidelity a
  /// fixed estimate; memory as it runs here (an 8 GB card full at 1080p, about 12 GB at 4K, and a
  /// 24 GB PC's RAM all but full).
  // OdysseyVI 1.1.3B7: graphics cards' speed next to the Lab's RTX 4070 (1.0), roughly, from
  // published 1440p averages; the first name found in the card's name counts.
  const CARD_SPEED = [
    ["5090", 2.5], ["5080", 1.8], ["5070 ti", 1.55], ["5070", 1.2], ["5060 ti", 0.85], ["5060", 0.72],
    ["4090", 1.95], ["4080", 1.6], ["4070 ti super", 1.35], ["4070 ti", 1.25], ["4070 super", 1.15], ["4070", 1.0], ["4060 ti", 0.78], ["4060", 0.66],
    ["3090 ti", 1.12], ["3090", 1.03], ["3080 ti", 1.0], ["3080", 0.95], ["3070 ti", 0.86], ["3070", 0.8], ["3060 ti", 0.7], ["3060", 0.55], ["2080 ti", 0.75], ["2080", 0.62], ["2070", 0.52], ["2060", 0.45],
    ["9070 xt", 1.5], ["9070", 1.3], ["7900 xtx", 1.6], ["7900 xt", 1.4], ["7900 gre", 1.15], ["7800 xt", 1.1], ["7700 xt", 0.95], ["7600", 0.65],
    ["6950 xt", 1.2], ["6900 xt", 1.12], ["6800 xt", 1.08], ["6800", 0.95], ["6750 xt", 0.82], ["6700 xt", 0.78], ["6650 xt", 0.65], ["6600", 0.58],
    ["b580", 0.7], ["a770", 0.6], ["a750", 0.55],
  ];
  // OdysseyVI 1.1.3B35: processors' game speed next to the Lab's Ryzen 7 7700X (1.0), roughly, from
  // published gaming averages (this compatibility layer leans on the processor as much as the card).
  const CPU_SPEED = [
    ["9800x3d", 1.25], ["9950x3d", 1.22], ["9900x3d", 1.18], ["7800x3d", 1.15], ["7950x3d", 1.15], ["7900x3d", 1.1],
    ["9950x", 1.12], ["9900x", 1.1], ["9700x", 1.08], ["9600x", 1.05], ["7950x", 1.03], ["7900x", 1.01], ["7700x", 1.0], ["7600x", 0.97],
    ["7900", 0.98], ["7700", 0.97], ["7600", 0.94], ["5800x3d", 0.92], ["5700x3d", 0.88], ["5950x", 0.82], ["5900x", 0.82], ["5800x", 0.8],
    ["5700x", 0.77], ["5600x", 0.76], ["5800", 0.78], ["5700", 0.74], ["5600", 0.74], ["5500", 0.68], ["3900x", 0.64], ["3700x", 0.62], ["3600", 0.58],
    ["285k", 1.05], ["265k", 1.0], ["245k", 0.93], ["14900k", 1.08], ["14700k", 1.04], ["14600k", 0.98], ["14400", 0.86],
    ["13900k", 1.06], ["13700k", 1.0], ["13600k", 0.95], ["13400", 0.83], ["12900k", 0.93], ["12700k", 0.9], ["12600k", 0.86], ["12400", 0.78],
    ["11900k", 0.78], ["11700k", 0.75], ["11400", 0.68], ["10900k", 0.72], ["10700k", 0.7], ["10600k", 0.67], ["10400", 0.6], ["9900k", 0.66], ["9700k", 0.63],
  ];
  function cpuSpeed() {
    const name = ((st.system && st.system.cpu_name) || "").toLowerCase().replace(/\s+/g, "");
    const hit = CPU_SPEED.find(([k]) => name.includes(k));
    return hit ? hit[1] : null;
  }

  function cardSpeed() {
    const name = ((st.system && st.system.gpu && st.system.gpu.name) || "").toLowerCase();
    const hit = CARD_SPEED.find(([k]) => name.includes(k));
    return hit ? hit[1] : null;
  }

  function ourLabEstimate() {
    const P = S.portwatch;
    const sessions = JSON.parse(store.get("sessions") || "[]").slice(0, 20);
    const bench = JSON.parse(store.get("bench") || "[]").slice(0, 5);
    // Frame rate in the world (the after-session summary's), else the whole session's.
    const world = sessions.filter((x) => x.world);
    const fpsOf = bench.length ? bench.map((x) => x.avg) : world.length ? world.map((x) => x.world) : sessions.filter((x) => x.avg).map((x) => x.avg);
    const fps = fpsOf.length ? fpsOf.reduce((a, x) => a + x, 0) / fpsOf.length : null;
    const speed = cardSpeed();
    const p = st.profile || {};
    const [w, hgt] = String(p.output_resolution || "1920x1080").split("x").map(Number);
    const scale = p.dlss && p.dlss !== "off" ? (p.dlss === "dlaa" ? 1 : p.dlss === "quality" ? 0.667 : 0.58) : 1;
    const pixels = (w || 1920) * (hgt || 1080) * scale * scale;
    // OdysseyVI 1.1.3B35: the frame rate follows the pixels drawn much less than a native game's does
    // (the processor's work, translating the console's, doesn't shrink with the picture), so fewer pixels
    // than the Lab's 1440p count for less (and more count for more), within 0.4 to 1.5.
    const factor = Math.min(1.5, Math.max(0.4, Math.pow(pixels / (2560 * 1440), 0.35)));
    // On the Lab's PC (RTX 4070, Ryzen 7 7700X) this PC's frame rate would be about fps / speed: the card
    // and the processor counted half each when both are known, else the one that is.
    const cpu = cpuSpeed();
    const onCard = speed && cpu ? 1 / Math.sqrt(speed * cpu) : speed ? 1 / speed : cpu ? 1 / cpu : 1;
    const labFps = (fps == null ? 18 : fps) * onCard * factor;
    // Memory: what this PC has is at most what it needs (it runs here).
    const sys = st.system || {};
    const vram = sys.gpu && sys.gpu.vram_mb ? sys.gpu.vram_mb / 1024 : null;
    const ram = sys.ram_mb ? sys.ram_mb / 1024 : null;
    const score = LAB.score({ fps: labFps, render: 0.55, vramGb: vram ? Math.min(12, vram) : 12, ramGb: ram ? Math.min(24, ram) : 24 });
    const basis = fps == null ? P.labUsBasisNone : fmt(P.labUsBasis2, {
      fps: fps.toFixed(1),
      where: bench.length ? P.labWhereBench : world.length ? P.labWhereWorld : P.labWhereAll,
      card: speed || cpu ? fmt(P.labSpecs, { x: onCard.toFixed(2), what: speed && cpu ? P.labSpecsBoth : speed ? P.labSpecsCard : P.labSpecsCpu }) : P.labCardUnknown,
      px: factor.toFixed(2),
      lab: labFps.toFixed(1),
    });
    return { score, basis };
  }

  function pagePortwatch() {
    const P = S.portwatch;
    const b = st.board;
    if (b && b.lab && b.lab.builds) return pageLab(b);
    // A board saved by an older launcher has no Lab part: fetched again once.
    if (b && b.lab === undefined && !st.labAsked && !st.boardBusy) { st.labAsked = true; loadBoard(true); }
    return pagePortwatchTracker();
  }

  function pageLab(b) {
    const P = S.portwatch;
    const L = b.lab;
    const site = (path) => () => invoke("open_link", { url: "https://portwatch-vi.xyz/" + (path || "") }).catch(() => {});
    const { ranked, waiting } = LAB.race(L);
    const top = ranked[0];
    const us = ourLabEstimate();
    const usRank = ranked.filter((x) => x.lab.score > us.score).length + 1;
    const sized = (el, prop, pct) => { el.style[prop] = Math.max(0, Math.min(100, +pct || 0)).toFixed(1) + "%"; return el; };
    const fill = (pct) => sized(h("span"), "width", pct);
    const furthest = ranked.reduce((m, x) => Math.max(m, LAB.STEPS.findIndex(([, label]) => label === LAB.reached(x))), -1);
    const top3 = ranked.slice(0, 3);
    let lastAt = -100;
    const ticks = LAB.STEPS.filter(([, , at]) => { const keep = at - lastAt >= 9 || at === 30; if (keep) lastAt = at; return keep; });
    const ladder = h("div", { class: "pw-ladder" },
      h("div", { class: "pw-ladder-bar lab" }, fill(top ? top.lab.score : 0)),
      sized(h("span", { class: "pw-us-mark", title: fmt(P.usMarkTip, { pct: us.score.toFixed(0) }) }, h("span", null, P.usShort)), "left", us.score),
      h("div", { class: "pw-ticks" }, ticks.map(([k, label, at], i) => sized(h("span", { class: "pw-tick" + (i <= furthest ? " on" : "") }, label), "left", at))),
      sized(h("span", { class: "pw-zone" }, P.labZone), "left", 65));
    const rt = (x) => x.rt ? h("span", { class: "badge" }, x.rt === "on" ? P.rtOn : P.rtOff) : null;
    const vendors = (x) => Object.keys(x.byVendor || {}).map((g) => h("span", { class: "badge" }, g));
    const row = (x, i) => h("div", { class: "pw-row lab" + (i === 0 ? " lead" : "") },
      h("span", { class: "pw-rank" }, String(i + 1)),
      h("div", { class: "pw-main" },
        h("div", { class: "pw-name" }, x.name, rt(x), ...vendors(x)),
        h("div", { class: "pw-bar lab" }, fill(x.lab.score)),
        h("div", { class: "pw-sub" }, [LAB.reached(x),
          x.gta && x.gta.fps != null ? `${(+x.gta.fps).toFixed(0)} fps` : null,
          fmt(P.testers, { n: x.testers }),
          x.crashesPerHour != null ? fmt(P.crashes, { n: (+x.crashesPerHour).toFixed(1) }) : null].filter(Boolean).join(" · "))),
      h("span", { class: "pw-score" }, (+x.lab.score).toFixed(1) + "%"),
      typeof x.repo === "string" && x.repo.includes("/")
        ? h("button", { class: "btn ghost small", type: "button", onclick: () => invoke("open_link", { url: "https://github.com/" + x.repo }).catch(() => {}) }, P.github)
        : h("span", { class: "pw-gap" }));
    const ghost = h("div", { class: "pw-row pw-row-us" },
      h("span", { class: "pw-rank" }, String(usRank)),
      h("div", { class: "pw-main" },
        h("div", { class: "pw-name" }, S.app.name, h("span", { class: "badge" }, P.usBadge)),
        h("div", { class: "pw-bar" }, fill(us.score)),
        h("div", { class: "pw-sub" }, P.usRowSub)),
      h("span", { class: "pw-score" }, "≈ " + us.score.toFixed(0) + "%"),
      h("span", { class: "pw-gap" }));
    const rows = ranked.map(row);
    rows.splice(Math.min(usRank - 1, rows.length), 0, ghost);
    const exe = b.exe && b.exe.status ? notice(b.exe.status === "released" ? "ok" : "info", fmt(P.exe, { status: b.exe.status, by: b.exe.by || "?" })) : null;
    const totals = L.totals || {};
    return h("div", { class: "page" },
      head(P.title, P.labLead),
      h("div", { class: "pw-hero" },
        h("div", { class: "pw-big" },
          h("div", { class: "pw-pct lab" }, top ? top.lab.score.toFixed(1) : "–", h("span", null, "%")),
          h("div", { class: "pw-who" }, top ? fmt(P.leader, { name: top.name }) : P.noLeader, top && top.rt ? " " : null, top ? rt(top) : null),
          h("div", { class: "pw-what" }, top ? fmt(P.reached, { m: LAB.reached(top) }) : "")),
        h("div", { class: "pw-facts four" },
          [[P.furthest, furthest >= 0 ? LAB.STEPS[furthest][1] : "–"], [P.top3, top3.length ? (top3.reduce((a, x) => a + x.lab.score, 0) / top3.length).toFixed(1) + "%" : "–"],
           [P.labTesters, totals.testers != null ? Number(totals.testers).toLocaleString() : "–"], [P.labRanked, String(ranked.length)]]
            .map(([k, v]) => h("div", { class: "stat" }, h("div", { class: "stat-v" }, v), h("div", { class: "stat-k" }, k))))),
      ladder,
      h("div", { class: "pw-labfoot" },
        h("span", { class: "pw-rule" }, P.labRule),
        totals.reports ? h("span", { class: "faint" }, fmt(P.labFoot, { n: Number(totals.reports).toLocaleString() })) : null,
        h("button", { class: "btn small primary", type: "button", onclick: site("lab/") }, P.labTest)),
      exe,
      h("div", { class: "pw-us" },
        h("div", { class: "pw-us-pct" }, "≈ " + us.score.toFixed(0), h("span", null, "%")),
        h("div", { class: "pw-us-main" },
          h("div", { class: "pw-us-title" }, fmt(P.usTitle, { rank: usRank, of: ranked.length + 1 })),
          h("div", { class: "pw-bar" }, fill(us.score)),
          h("div", { class: "pw-sub" }, us.basis))),
      card(P.raceTitle, P.labRaceTip, h("div", { class: "pw-list" }, rows)),
      waiting.length > 0 && card(P.labWaiting, fmt(P.labWaitingTip, { n: LAB.MIN_TESTERS }),
        h("div", { class: "pw-wait" }, waiting.map((x) => h("div", { class: "pw-wait-row" },
          h("span", { class: "pw-wait-name" }, x.name),
          h("div", { class: "pw-bar small" }, fill(100 * Math.min(1, x.testers / LAB.MIN_TESTERS))),
          h("span", { class: "faint" }, `${x.testers} / ${LAB.MIN_TESTERS}`))))),
      (b.headlines || []).length > 0 && card(P.headlines, null, h("ul", { class: "news-list" }, b.headlines.map((x) =>
        h("li", null, h("button", { class: "news-item", type: "button", onclick: () => /^https:\/\//.test(x.link || "") && invoke("open_link", { url: x.link }).catch(() => toast(P.linkBlocked)) },
          h("span", { class: "news-meta" }, x.outlet || "", x.date ? " · " + String(x.date).slice(0, 10) : ""), h("span", { class: "news-title" }, x.title)))))),
      h("div", { class: "row" },
        h("button", { class: "btn", type: "button", onclick: site("") }, icon("link"), P.open),
        h("button", { class: "btn ghost", type: "button", disabled: !!st.boardBusy, onclick: () => loadBoard(true) }, st.boardBusy ? P.loading : P.refresh),
        h("span", { class: "faint" }, L.updated ? fmt(P.labUpdated, { when: new Date(L.updated).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }) }) : "")));
  }

  function pagePortwatchTracker() {
    const P = S.portwatch;
    const b = st.board;
    if (!b && !st.boardBusy && !st.boardError) loadBoard(false);
    const site = (path) => () => invoke("open_link", { url: "https://portwatch-vi.xyz/" + (path || "") }).catch(() => {});
    if (!b) return h("div", { class: "page" }, head(P.title, P.lead), h("p", { class: "faint" }, st.boardError || P.loading));
    const r = PW.race(b.efforts || []);
    const L = r.leader;
    const us = ourEstimate();
    // Where we would rank among the efforts PortWatch counts.
    const usRank = r.ranked.filter((x) => x.score > us.score).length + 1;
    const hist = (b.history || []).filter((x) => Number.isFinite(+x.leader));
    // The headline's history as a small line (leader % by day).
    let spark = null;
    if (hist.length > 1) {
      const W = 260, Hh = 56, max = 100;
      const pts = hist.map((x, i) => `${(i / (hist.length - 1) * W).toFixed(1)},${(Hh - (+x.leader / max) * Hh).toFixed(1)}`).join(" ");
      spark = h("div", { class: "pw-spark", title: P.sparkTip },
        (() => { const d = document.createElement("div"); d.innerHTML = `<svg viewBox="0 0 ${W} ${Hh}" width="100%" height="${Hh}" preserveAspectRatio="none"><polyline points="${pts}" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linejoin="round" stroke-linecap="round"/></svg>`; return d; })(),
        h("div", { class: "pw-spark-k" }, fmt(P.sparkLabel, { from: hist[0].date, n: hist.length })));
    }
    // Widths and positions are set through the element's style object: the page's security
    // policy ignores inline style attributes (every bar showed full and every label at 0).
    const sized = (el, prop, pct) => { el.style[prop] = Math.max(0, Math.min(100, +pct || 0)).toFixed(1) + "%"; return el; };
    const fill = (pct) => sized(h("span"), "width", pct);
    // Labels nearer than this many points to the one before are left out (they overlapped).
    let lastAt = -100;
    const ticks = PW.MILESTONES.filter(([k]) => k !== "groundwork").filter(([, , at]) => { const keep = at - lastAt >= 9; if (keep) lastAt = at; return keep; });
    const ladder = h("div", { class: "pw-ladder" },
      h("div", { class: "pw-ladder-bar" }, fill(L ? L.score : 0)),
      sized(h("span", { class: "pw-us-mark", title: fmt(P.usMarkTip, { pct: us.score.toFixed(0) }) }, h("span", null, P.usShort)), "left", us.score),
      h("div", { class: "pw-ticks" }, ticks.map(([k, label, at]) => sized(h("span", { class: "pw-tick" + (L && at <= L.score ? " on" : "") }, label), "left", at))));
    const exe = b.exe && b.exe.status ? notice(b.exe.status === "released" ? "ok" : "info", fmt(P.exe, { status: b.exe.status, by: b.exe.by || "?" })) : null;
    const gpuTag = (g) => h("span", { class: "badge" }, g);
    // Every effort ranked by score (the headline's leader is #1); private and taken-down
    // builds keep their badges.
    const ranks = r.ranked.map((_, i) => i + 1);
    const row = (x, i) => h("div", { class: "pw-row" + (i === 0 ? " lead" : "") },
      h("span", { class: "pw-rank" }, ranks[i] == null ? "–" : String(ranks[i])),
      h("div", { class: "pw-main" },
        h("div", { class: "pw-name" }, x.e.name, x.e.nuked ? h("span", { class: "badge warn" }, P.nuked) : null, PW.isPrivate(x.e) ? h("span", { class: "badge" }, P.private) : null, ...(x.e.gpu || []).map(gpuTag)),
        h("div", { class: "pw-bar" }, fill(x.score)),
        h("div", { class: "pw-sub" }, x.label, x.e.gta && x.e.gta.fps ? ` · ${x.e.gta.fps} fps` : "", x.e.approach ? ` · ${x.e.approach}` : "", x.e.stats && x.e.stats.stars ? ` · ★ ${x.e.stats.stars}` : "")),
      h("span", { class: "pw-score" }, x.score.toFixed(1) + "%"),
      typeof x.e.repo === "string" && x.e.repo.includes("/")
        ? h("button", { class: "btn ghost small", type: "button", onclick: () => invoke("open_link", { url: "https://github.com/" + x.e.repo }).catch(() => {}) }, P.github)
        : h("span", { class: "pw-gap" }));
    return h("div", { class: "page" },
      head(P.title, P.lead),
      h("div", { class: "pw-hero" },
        h("div", { class: "pw-big" },
          h("div", { class: "pw-pct" }, L ? L.score.toFixed(1) : "–", h("span", null, "%")),
          h("div", { class: "pw-who" }, L ? fmt(P.leader, { name: L.e.name }) : P.noLeader),
          h("div", { class: "pw-what" }, L ? fmt(P.reached, { m: L.label }) : "")),
        h("div", { class: "pw-facts" },
          [[P.top3, r.top3.toFixed(1) + "%"], [P.furthest, r.furthest], [P.tracked, String((b.efforts || []).length)]]
            .map(([k, v]) => h("div", { class: "stat" }, h("div", { class: "stat-v" }, v), h("div", { class: "stat-k" }, k))),
          spark)),
      ladder,
      exe,
      h("div", { class: "pw-us" },
        h("div", { class: "pw-us-pct" }, "≈ " + us.score.toFixed(0), h("span", null, "%")),
        h("div", { class: "pw-us-main" },
          h("div", { class: "pw-us-title" }, fmt(P.usTitle, { rank: usRank, of: r.ranked.length + 1 })),
          h("div", { class: "pw-bar" }, fill(us.score)),
          h("div", { class: "pw-sub" }, us.basis))),
      card(P.raceTitle, P.raceTip, h("div", { class: "pw-list" }, (() => {
        const rows = r.ranked.slice(0, 25).map(row);
        const ghost = h("div", { class: "pw-row pw-row-us" },
          h("span", { class: "pw-rank" }, String(usRank)),
          h("div", { class: "pw-main" },
            h("div", { class: "pw-name" }, S.app.name, h("span", { class: "badge" }, P.usBadge)),
            h("div", { class: "pw-bar" }, fill(us.score)),
            h("div", { class: "pw-sub" }, P.usRowSub)),
          h("span", { class: "pw-score" }, "≈ " + us.score.toFixed(0) + "%"),
          h("span", { class: "pw-gap" }));
        if (usRank - 1 <= rows.length) rows.splice(usRank - 1, 0, ghost);
        return rows;
      })())),
      ...(b.teamBars || []).map((t) => card(fmt(P.teamTitle, { name: t.name }), null,
        h("p", { class: "muted" }, t.summary || ""),
        ...(t.parts || []).map((pt) => {
          const v = pt.value != null ? c01(pt.value) : pt.target ? Math.min(1, (pt.current || 0) / pt.target) : 0;
          return h("div", { class: "pw-part" }, h("div", { class: "pw-part-k" }, pt.label, h("span", null, pt.value != null ? Math.round(v * 100) + "%" : `${pt.current} / ${pt.target} ${pt.unit || ""}`)), h("div", { class: "pw-bar" }, fill(v * 100)));
        }))),
      (b.headlines || []).length > 0 && card(P.headlines, null, h("ul", { class: "news-list" }, b.headlines.map((x) =>
        h("li", null, h("button", { class: "news-item", type: "button", onclick: () => /^https:\/\//.test(x.link || "") && invoke("open_link", { url: x.link }).catch(() => toast(P.linkBlocked)) },
          h("span", { class: "news-meta" }, x.outlet || "", x.date ? " · " + String(x.date).slice(0, 10) : ""), h("span", { class: "news-title" }, x.title)))))),
      h("div", { class: "row" },
        h("button", { class: "btn", type: "button", onclick: site("") }, icon("link"), P.open),
        h("button", { class: "btn ghost", type: "button", disabled: !!st.boardBusy, onclick: () => loadBoard(true) }, st.boardBusy ? P.loading : P.refresh),
        h("span", { class: "faint" }, b.updated ? fmt(P.updated, { when: new Date(b.updated).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }) }) : "")));
  }
  const c01 = (v) => (Number.isFinite(+v) ? Math.min(1, Math.max(0, +v)) : 0);

  // ---- OdysseyVI 1.0.4: updates (from the GitHub releases) and going back ----
  async function checkUpdates(byHand, quiet) {
    const U = S.updates;
    let u = null;
    try { u = await invoke("update_check"); } catch (e) { if (byHand) toast(errText(e), true); return; }
    st.updates = u;
    if (u.last_result) {
      const ok = u.last_result.startsWith("ok ");
      toast(ok ? fmt(U.updatedTo, { v: u.last_result.slice(3) }) : fmt(U.failed, { why: u.last_result.slice(7) }), !ok);
    }
    if (st.settingsOpen && st.page === "help") render();
    if (quiet) return;
    if (!u.update) { if (byHand) toast(fmt(U.upToDate, { v: S.app.version })); return; }
    const v = u.update.tag;
    if (!byHand && store.get("skipVersion") === v) return;
    if (isGameRunning()) { if (byHand) toast(U.notWhilePlaying, true); return; }
    choose({
      iconName: "download",
      title: fmt(u.update.beta ? U.readyBetaTitle : U.readyTitle, { v }),
      lines: [fmt(U.readyBody, { current: S.app.version, v }), U.safe],
      choices: [
        [U.now, true, () => installUpdate(u.update)],
        [U.later, false, () => {}],
        [U.skip, false, () => store.set("skipVersion", v)],
      ],
    });
  }
  async function installUpdate(rel) {
    const U = S.updates;
    if (isGameRunning()) { toast(U.notWhilePlaying, true); return; }
    showModal(h("div", { class: "modal-box", role: "dialog", "aria-modal": "true" },
      h("div", { class: "pulse" }, icon("download")),
      h("h3", null, fmt(U.downloading, { v: rel.tag })),
      h("p", { class: "muted" }, U.downloadingBody)));
    try { await invoke("update_install", { url: rel.asset_url, version: rel.tag }); }
    catch (e) { hideModal(); toast(errText(e), true); }
  }
  const isBetaVersion = (v) => /\d+\.\d+\.\d+B\d*/i.test(v || "");
  /// The beta menu: every beta release, newest first, each with its notes and Install.
  function betaMenu() {
    const U = S.updates;
    const u = st.updates;
    const betas = ((u && u.releases) || []).filter((r) => r.beta);
    const when = (iso) => (iso ? new Date(iso).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" }) : "");
    const close = () => { modalCancel = null; hideModal(); };
    const rows = betas.length === 0
      ? [h("p", { class: "muted" }, U.noBetas)]
      : betas.map((r) => h("div", { class: "beta-row" + (r.tag === S.app.version ? " current" : "") },
          h("div", { class: "beta-head" },
            h("span", { class: "beta-tag" }, r.tag),
            h("span", { class: "beta-when" }, when(r.published)),
            r.tag === S.app.version
              ? h("span", { class: "badge ok" }, U.youHaveThis)
              : h("button", { class: "btn small primary", type: "button", disabled: isGameRunning(), onclick: () => { close(); installUpdate(r); } }, icon("download"), fmt(U.installThis, { v: r.tag }))),
          r.notes && h("details", { class: "beta-notes" }, h("summary", null, U.whatsIn), h("pre", null, r.notes.split("\n").slice(0, 30).join("\n")))));
    showModal(h("div", { class: "modal-box beta-box", role: "dialog", "aria-modal": "true" },
      h("h3", null, U.betaTitle),
      h("p", { class: "muted" }, U.betaLead),
      h("div", { class: "beta-list" }, rows),
      h("div", { class: "actions" }, h("button", { class: "btn ghost", type: "button", onclick: close }, U.close))));
    modalCancel = close;
  }

  async function setBeta(on) {
    const U = S.updates;
    try { await invoke("update_beta", { on }); } catch (e) { toast(errText(e), true); return; }
    toast(on ? U.betaOn : U.betaOff);
    await checkUpdates(false, true);
    if (on) betaMenu();
    render();
  }

  function updatesCard() {
    const U = S.updates;
    const u = st.updates;
    const onBeta = !!(u && u.beta);
    return card(U.title, U.tip,
      h("p", null, fmt(U.current, { v: S.app.version }), isBetaVersion(S.app.version) ? h("span", { class: "badge pw beta-badge" }, U.betaBadge) : null),
      boolSetting(U.betaRow, onBeta, (v) => setBeta(v)),
      onBeta && h("div", { class: "row" }, h("button", { class: "btn", type: "button", onclick: betaMenu }, U.seeBetas)),
      u && u.update && notice("ok", fmt(U.available, { v: u.update.tag })),
      h("div", { class: "row" },
        u && u.update
          ? h("button", { class: "btn primary", type: "button", onclick: () => installUpdate(u.update) }, icon("download"), fmt(U.installNow, { v: u.update.tag }))
          : h("button", { class: "btn", type: "button", onclick: () => checkUpdates(true) }, U.check),
        u && u.previous && h("button", { class: "btn ghost", type: "button", disabled: isGameRunning(), onclick: () => choose({
          iconName: "back", title: fmt(U.backTitle, { v: u.previous }), lines: [U.backBody],
          choices: [[fmt(U.backBtn, { v: u.previous }), true, () => invoke("update_roll_back").catch((e) => toast(errText(e), true))], [S.market.cancel, false, () => {}]],
        }) }, icon("back"), fmt(U.backBtn, { v: u.previous })),
        h("button", { class: "btn ghost", type: "button", onclick: () => invoke("open_link", { url: `https://github.com/${(u && u.repo) || "jamieyolosmith-collab/OdysseyVI"}/releases` }).catch(() => {}) }, icon("link"), U.notes)));
  }

  // ---- OdysseyVI 1.0.2: session history and Discord status ----
  function trackSession(s) {
    const x = st.sess || (st.sess = { start: Date.now(), sum: 0, n: 0, lastDiscord: 0 });
    if (s.fps != null && s.fps > 0 && s.window_seen) { x.sum += s.fps; x.n += 1; }
    if (store.get("discordOn") === "1" && Date.now() - x.lastDiscord > 15000) {
      x.lastDiscord = Date.now();
      const mode = (S.home.modes[st.profile.preset] || {}).title || "";
      const fps = s.fps != null ? ` · ${Math.round(s.fps)} fps` : "";
      invoke("discord_set", { clientId: store.get("discordId") || "", details: fmt(S.activity.discordPlaying, { v: S.app.version }), state: s.window_seen ? mode + fps : S.activity.discordLoading, start: Math.floor(x.start / 1000) }).catch(() => {});
    }
  }
  function endSession(prev, s) {
    const x = st.sess;
    st.sess = null;
    const p = st.profile;
    const port = (st.ports || []).find((y) => y.exe.toLowerCase() === (p.victory_exe || "").toLowerCase());
    const list = JSON.parse(store.get("sessions") || "[]");
    list.unshift({
      at: x ? x.start : Date.now(), seconds: prev.seconds || 0, avg: x && x.n ? +(x.sum / x.n).toFixed(1) : null,
      crashed: (prev.seconds || 0) < 90 && !st.userStopped && s.exit_code !== 0, code: s.exit_code,
      port: port ? port.name : S.app.name, version: S.app.version, mode: p.preset,
    });
    store.set("sessions", JSON.stringify(list.slice(0, 200)));
    if (store.get("discordOn") === "1") invoke("discord_clear").catch(() => {});
    if (!list[0].crashed && (prev.seconds || 0) >= 120) sessionSummary(list[0].at);
  }

  // OdysseyVI 1.1.3B7: after a run, what it was like in the world (from its log, on this PC):
  // kept with the session (the PortWatch estimate uses its frame rate) and shown once.
  async function sessionSummary(at) {
    let m = null;
    try { m = await invoke("session_summary"); } catch {}
    if (!m || !m.avg_fps || m.minutes < 1) return;
    const list = JSON.parse(store.get("sessions") || "[]");
    const it = list.find((x) => x.at === at);
    if (it) { it.world = +m.avg_fps.toFixed(1); it.worldMin = +m.minutes.toFixed(1); store.set("sessions", JSON.stringify(list)); }
    if (store.get("noSummary") === "1") return;
    const U = S.summary;
    const lines = [fmt(U.world, { min: Math.round(m.minutes), avg: m.avg_fps.toFixed(1), low: m.low_fps != null ? m.low_fps.toFixed(0) : "?" })];
    if (m.over_vram_pct != null && m.vram_peak) lines.push(fmt(U.vram, { pct: Math.round(m.over_vram_pct), used: m.vram_peak[0].toFixed(1), budget: m.vram_peak[1].toFixed(1) }));
    if (m.textures_waiting_most) lines.push(fmt(U.textures, { n: m.textures_waiting_most.toLocaleString() }));
    if (m.ram_free_low != null) lines.push(fmt(U.ram, { free: m.ram_free_low.toFixed(1) }));
    const tips = [];
    // 1.1.3B11: a step down from the texture quality set now (it said Medium even on Low); on
    // Low, the card memory fixes not yet on.
    if ((m.over_vram_pct || 0) >= 20 || (m.textures_waiting_most || 0) >= 2000) {
      const tex = (st.profile && st.profile.texture_max) || 0;
      const lower = tex === 1024 ? 512 : tex === 512 ? 0 : 1024;
      const fixes = ["empty_blocks", "sweep_fast", "squeeze_old"];
      if (lower) tips.push(fmt(U.tipTextures, { level: S.easy.texOpts[lower] }));
      else if (!fixes.every((k) => st.profile && st.profile.community && st.profile.community[k])) tips.push(U.tipVram);
    }
    if (m.ram_free_low != null && m.ram_free_low < 2) tips.push(U.tipRam);
    choose({
      iconName: "info",
      title: U.title,
      lines: [...lines.map((x) => "• " + x), ...tips],
      choices: [
        [U.close, true, () => {}],
        [U.easy, false, () => openSettings("easy")],
        [U.never, false, () => store.set("noSummary", "1")],
      ],
    });
  }
  const dur = (sec) => sec >= 3600 ? `${Math.floor(sec / 3600)} h ${Math.floor((sec % 3600) / 60)} m` : `${Math.max(1, Math.round(sec / 60))} m`;
  // ---- OdysseyVI 1.1.1B13: What's new (the change log built into the launcher) ----
  /// Text with **bold** and `code` as elements (never as HTML).
  function inlineMd(text) {
    const out = [];
    const re = /\*\*(.+?)\*\*|`([^`]+)`/g;
    let at = 0, m;
    while ((m = re.exec(text))) {
      if (m.index > at) out.push(text.slice(at, m.index));
      out.push(m[1] != null ? h("strong", null, m[1]) : h("code", null, m[2]));
      at = re.lastIndex;
    }
    if (at < text.length) out.push(text.slice(at));
    return out;
  }
  /// One version's notes: "- " bullets (with indented continuation lines), "## " subheadings, paragraphs.
  function notesMd(lines) {
    const blocks = [];
    let list = null, item = null, para = null;
    const flush = () => { if (para) { blocks.push(h("p", null, ...inlineMd(para))); para = null; } };
    for (const raw of lines) {
      const line = raw.replace(/\s+$/, "");
      if (!line.trim()) { flush(); item = null; continue; }
      if (/^##+\s/.test(line)) { flush(); list = null; item = null; blocks.push(h("h4", null, ...inlineMd(line.replace(/^##+\s*/, "")))); continue; }
      const bullet = line.match(/^(\s*)[-*]\s+(.*)$/);
      if (bullet) {
        flush();
        if (!list) { list = h("ul"); blocks.push(list); }
        item = { text: bullet[2], el: h("li") };
        list.append(item.el);
        item.el.textContent = "";
        item.el.dataset.raw = item.text;
        continue;
      }
      if (item && /^\s+/.test(raw)) { item.el.dataset.raw += " " + line.trim(); continue; }
      list = null; item = null;
      para = para ? para + " " + line.trim() : line.trim();
    }
    flush();
    for (const b of blocks) {
      if (b.tagName === "UL") for (const li of b.children) { li.append(...inlineMd(li.dataset.raw || "")); delete li.dataset.raw; }
    }
    return blocks;
  }
  function pageChangelog() {
    const C = S.changelog;
    if (st.changelog == null) {
      st.changelog = "";
      invoke("changelog").then((t) => { st.changelog = t || ""; if (st.settingsOpen && st.page === "changelog") render(); }).catch(() => {});
    }
    // Sections "# OdysseyVI <version>" only (the file goes on with older notes after them).
    const versions = [];
    let cur = null;
    for (const line of (st.changelog || "").split(/\r?\n/)) {
      if (/^# /.test(line)) {
        const m = line.match(/^# OdysseyVI (\d[\w.]*)/);
        cur = m ? { tag: m[1], beta: /B\d/i.test(m[1]), lines: [] } : null;
        if (cur) versions.push(cur);
        continue;
      }
      if (cur) cur.lines.push(line);
    }
    const u = st.updates;
    const newer = u && u.update;
    const card1 = newer && h("div", { class: "cl-new" },
      h("div", null, h("div", { class: "cl-new-title" }, fmt(C.newer, { v: newer.tag })), h("div", { class: "muted" }, C.newerSub)),
      h("button", { class: "btn primary", type: "button", disabled: isGameRunning(), onclick: () => installUpdate(newer) }, icon("download"), fmt(C.install, { v: newer.tag })));
    const entry = (v, open) => {
      const head = h("summary", { class: "cl-head" },
        h("span", { class: "cl-tag" }, v.tag),
        v.beta ? h("span", { class: "badge" }, C.beta) : h("span", { class: "badge ok" }, C.release),
        v.tag === S.app.version ? h("span", { class: "badge live-pill" }, C.yours) : null);
      const d = h("details", { class: "cl-entry" }, head, h("div", { class: "cl-body" }, ...notesMd(v.lines)));
      d.open = open;
      return d;
    };
    return h("div", { class: "page" },
      head(C.title, fmt(C.lead, { v: S.app.version })),
      card1,
      versions.length === 0
        ? h("p", { class: "faint" }, C.loading)
        : h("div", { class: "cl-list" }, versions.map((v, i) => entry(v, i < 3))));
  }

  function pageActivity() {
    const A = S.activity;
    const list = JSON.parse(store.get("sessions") || "[]");
    const total = list.reduce((a, x) => a + (x.seconds || 0), 0);
    const crashes = list.filter((x) => x.crashed).length;
    const withFps = list.filter((x) => x.avg);
    const avg = withFps.length ? withFps.reduce((a, x) => a + x.avg, 0) / withFps.length : null;
    const week = list.filter((x) => Date.now() - x.at < 7 * 864e5).reduce((a, x) => a + (x.seconds || 0), 0);
    const modeName = (k) => (S.home.modes[k] && S.home.modes[k].title) || k;
    const idIn = h("input", { class: "mk-input", type: "text", placeholder: A.discordIdPh, value: store.get("discordId") || "" });
    const discordOn = store.get("discordOn") === "1";
    return h("div", { class: "page" },
      head(A.title, A.lead),
      h("div", { class: "stat-row" },
        [[A.statTotal, total ? dur(total) : "–"], [A.statWeek, week ? dur(week) : "–"], [A.statSessions, String(list.length)], [A.statFps, avg ? avg.toFixed(0) : "–"], [A.statCrashes, String(crashes)]]
          .map(([k, v]) => h("div", { class: "stat" }, h("div", { class: "stat-v" }, v), h("div", { class: "stat-k" }, k)))),
      card(A.historyTitle, null,
        list.length === 0 ? h("p", { class: "faint" }, A.none) :
        h("table", { class: "bench-table" },
          h("thead", null, h("tr", null, [A.colWhen, A.colLength, A.colFps, A.colPort, A.colMode, A.colEnd].map((c) => h("th", null, c)))),
          h("tbody", null, list.slice(0, 60).map((x) => h("tr", { class: x.crashed ? "crashed" : "" },
            h("td", null, new Date(x.at).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })),
            h("td", { class: "num" }, dur(x.seconds || 0)),
            h("td", { class: "num" }, x.avg != null ? x.avg.toFixed(0) : "–"),
            h("td", null, `${x.port} ${x.version || ""}`),
            h("td", null, modeName(x.mode)),
            h("td", null, x.crashed ? A.endCrash : A.endOk))))),
        list.length > 0 && h("div", { class: "row" }, h("button", { class: "btn ghost small", type: "button", onclick: () => { store.set("sessions", "[]"); render(); } }, A.clear))),
      card(A.discordTitle, A.discordTip,
        boolSetting(A.discordRow, discordOn, (v) => { store.set("discordOn", v ? "1" : "0"); if (!v) invoke("discord_clear").catch(() => {}); render(); }),
        h("div", { class: "row" }, idIn,
          h("button", { class: "btn", type: "button", onclick: async () => {
            store.set("discordId", idIn.value.trim());
            try { await invoke("discord_set", { clientId: idIn.value.trim(), details: A.discordTestDetails, state: A.discordTestState, start: 0 }); toast(A.discordOk); }
            catch (e) { toast(errText(e), true); }
          } }, A.discordTest),
          h("button", { class: "btn ghost", type: "button", onclick: () => invoke("open_link", { url: "https://discord.com/developers/applications" }).catch(() => {}) }, A.discordMake)),
        h("ol", { class: "bench-steps" }, A.discordSteps.map((x) => h("li", null, x)))));
  }

  // ---- OdysseyVI 1.0.2: screenshots ----
  async function loadCaptures() {
    st.capturesBusy = true;
    try { st.captures = await invoke("captures_list"); } catch { st.captures = []; }
    st.capturesBusy = false;
    if (st.settingsOpen && st.page === "captures") render();
  }
  async function takeScreenshot() {
    try {
      if (isGameRunning()) { await invoke("resume_game").catch(() => {}); await new Promise((r) => setTimeout(r, 700)); }
      const f = await invoke("capture_take");
      toast(fmt(S.captures.taken, { file: f }));
      st.captures = null;
    } catch (e) { toast(errText(e), true); }
  }
  function pageCaptures() {
    const C = S.captures;
    const list = st.captures;
    if (!list && !st.capturesBusy) loadCaptures();
    const when = (t) => new Date(t * 1000).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
    return h("div", { class: "page" },
      head(C.title, C.lead),
      h("div", { class: "row" },
        h("button", { class: "btn primary", type: "button", onclick: takeScreenshot }, icon("spark"), C.take),
        h("button", { class: "btn ghost", type: "button", onclick: () => invoke("captures_folder").catch((e) => toast(errText(e), true)) }, icon("folder"), C.folder),
        h("button", { class: "btn ghost", type: "button", onclick: () => { st.captures = null; render(); } }, C.refresh)),
      h("p", { class: "faint" }, C.tip),
      !list ? h("p", { class: "faint" }, C.loading)
        : list.length === 0 ? h("p", { class: "faint" }, C.none)
        : h("div", { class: "shots" }, list.map((x) => h("figure", { class: "shot" },
            h("button", { class: "shot-img", type: "button", title: C.open, onclick: () => invoke("capture_open", { path: x.path }).catch(() => {}) },
              x.thumb ? h("img", { src: x.thumb, alt: x.name, loading: "lazy" }) : h("span", { class: "faint" }, x.name)),
            h("figcaption", null,
              h("span", { class: "shot-when" }, when(x.at), x.ours ? "" : " · " + C.windows),
              h("span", { class: "shot-acts" },
                h("button", { class: "link-btn", type: "button", onclick: () => invoke("capture_copy", { path: x.path }).then(() => toast(C.copied)).catch((e) => toast(errText(e), true)) }, C.copy),
                h("button", { class: "link-btn", type: "button", onclick: () => invoke("capture_delete", { path: x.path }).then(() => { st.captures = list.filter((y) => y !== x); render(); }).catch((e) => toast(errText(e), true)) }, C.del)))))));
  }

  // ---- OdysseyVI 1.0.1: settings per port ----
  const SHARED = ["game_exe", "victory_exe", "gdkx_path", "use_gdkx", "native_keys", "cache_dir", "data_dir", "texture_cache_dir", "texture_cache", "texture_cache_limit_gb", "show_log", "volume", "muted", "extra_env", "perf_panel", "lossless", "hotkey"];
  function portSettings(p) {
    const out = {};
    for (const [k, v] of Object.entries(p)) if (!SHARED.includes(k)) out[k] = JSON.parse(JSON.stringify(v));
    return out;
  }

  // ---- OdysseyVI 1.0.1: after an update, prepare graphics in the background ----
  async function autoPrepare() {
    const was = store.get("lastVersion");
    store.set("lastVersion", S.app.version);
    if (was === S.app.version || !st.profile.game_exe || isGameRunning()) return;
    let check = null;
    try { check = await invoke("cache_check"); } catch { return; }
    if (check && check.cold && check.known_pipelines > 0 && !(st.run && st.run.running)) {
      toast(fmt(S.home.preparing, { v: S.app.version }));
      startRun("prebuild");
    }
  }

  // ---- OdysseyVI 1.0.1: benchmark ----
  const BENCH_SECS = 60;
  function benchSample() {
    const b = st.bench;
    const r = st.run;
    if (!r || !r.running || r.kind !== "play") { b.running = false; b.error = S.bench.stopped; render(); return; }
    if (r.fps != null && r.fps > 0) b.samples.push(r.fps);
    b.elapsed = (Date.now() - b.started) / 1000;
    if (b.elapsed >= BENCH_SECS) benchFinish();
    else if (st.settingsOpen && st.page === "bench") { const bar = document.querySelector(".bench-bar > span"); if (bar) bar.style.width = (100 * b.elapsed / BENCH_SECS).toFixed(1) + "%"; const t = document.querySelector(".bench-left"); if (t) t.textContent = fmt(S.bench.left, { s: Math.ceil(BENCH_SECS - b.elapsed) }); }
  }
  function benchFinish() {
    const b = st.bench;
    b.running = false;
    const xs = b.samples.slice().sort((x, y) => x - y);
    if (xs.length < 10) { b.error = S.bench.tooFew; render(); return; }
    const avg = xs.reduce((a, x) => a + x, 0) / xs.length;
    const lowN = Math.max(1, Math.floor(xs.length * 0.05));
    const low = xs.slice(0, lowN).reduce((a, x) => a + x, 0) / lowN;
    const p = st.profile;
    const port = (st.ports || []).find((x) => x.exe.toLowerCase() === (p.victory_exe || "").toLowerCase());
    const result = {
      at: Date.now(), version: S.app.version, port: port ? port.name : S.app.name, mode: p.preset, console: p.console,
      avg: +avg.toFixed(1), low: +low.toFixed(1), min: +xs[0].toFixed(1), samples: xs.length, note: b.note || "",
    };
    const list = JSON.parse(store.get("bench") || "[]");
    list.unshift(result);
    store.set("bench", JSON.stringify(list.slice(0, 50)));
    b.last = result;
    sound.sfx && sound.sfx("success");
    toast(fmt(S.bench.done, { avg: result.avg, low: result.low }));
    if (st.autotune && st.autotune.active) autotuneStep(result);
    render();
  }
  function pageBench() {
    const B = S.bench;
    const b = st.bench || (st.bench = { running: false, samples: [] });
    const r = st.run;
    const playing = !!(r && r.running && r.kind === "play" && r.window_seen);
    const list = JSON.parse(store.get("bench") || "[]");
    const best = list.reduce((m, x) => Math.max(m, x.avg), 0);
    const start = () => { Object.assign(b, { running: true, samples: [], started: Date.now(), elapsed: 0, error: null, last: null }); render(); };
    const modeName = (k) => (S.home.modes[k] && S.home.modes[k].title) || k;
    return h("div", { class: "page" },
      head(B.title, B.lead),
      card(B.runTitle, null,
        h("ol", { class: "bench-steps" }, B.steps.map((x) => h("li", null, x))),
        b.running
          ? h("div", { class: "bench-live" }, h("div", { class: "bench-bar" }, (() => { const x = h("span"); x.style.width = (100 * (b.elapsed || 0) / BENCH_SECS).toFixed(1) + "%"; return x; })()), h("span", { class: "bench-left" }, fmt(B.left, { s: Math.ceil(BENCH_SECS - (b.elapsed || 0)) })),
              h("button", { class: "btn ghost small", type: "button", onclick: () => { b.running = false; b.error = B.cancelled; render(); } }, B.cancel))
          : h("div", { class: "row" },
              h("input", { class: "mk-input", type: "text", placeholder: B.notePh, value: b.note || "", oninput: (ev) => { b.note = ev.target.value; } }),
              h("button", { class: "btn primary", type: "button", disabled: !playing, onclick: start }, icon("play"), B.start)),
        !playing && !b.running && h("p", { class: "faint" }, B.needGame),
        b.error && notice("warn", b.error),
        b.last && notice("ok", fmt(B.result, { avg: b.last.avg, low: b.last.low, min: b.last.min }))),
      autotuneCard(playing, start),
      card(B.historyTitle, B.historyTip,
        list.length === 0 ? h("p", { class: "faint" }, B.none) :
        h("table", { class: "bench-table" },
          h("thead", null, h("tr", null, [B.colWhen, B.colPort, B.colMode, B.colAvg, B.colLow, B.colNote].map((c) => h("th", null, c)))),
          h("tbody", null, list.map((x) => h("tr", { class: x.avg === best ? "best" : "" },
            h("td", null, new Date(x.at).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })),
            h("td", null, x.port + " " + (x.version || "")),
            h("td", null, modeName(x.mode) + (x.console ? " · " + (x.console === "series-s" ? "S" : "X") : "")),
            h("td", { class: "num" }, x.avg.toFixed(1)),
            h("td", { class: "num" }, x.low.toFixed(1)),
            h("td", null, x.note || ""))))),
        list.length > 0 && h("div", { class: "row" }, h("button", { class: "btn ghost small", type: "button", onclick: () => { store.set("bench", "[]"); render(); } }, B.clear))));
  }

  // ---- OdysseyVI 1.1: community fixes (from other projects), each with a switch ----
  const COMMUNITY_KEYS = ["wc_bar", "inplace_readonly", "windows_bar", "buffer_pool", "ram_saver", "fast_textures", "decoded_cache", "card_batch", "terrain_fix", "sand_draws_off", "water_fix", "shader_upgrades", "map_group", "budget_low", "pressure_skip", "fresh_first", "shrink", "defrag", "oom_retry", "residency_priority", "bcpack_fixes", "early_exposure", "srgb_view_cast", "xma_priority", "stats_file", "stream_record", "timed_shots", "timeline", "empty_blocks", "sweep_fast", "squeeze_old", "neutral_slots", "smooth_steer", "mouse_with_pads", "full_copy_back", "mash_r", "precise_sticks", "alias_textures", "fg_wait"];
  function pageCommunity() {
    const C = S.community;
    const p = st.profile;
    p.community = p.community || {};
    const rb = restartBadge();
    const set = (k, v) => { p.community[k] = v; changed(true, k !== "timed_shots"); };
    const groups = [["memory", ["wc_bar", "inplace_readonly", "windows_bar"]], ["vram", ["empty_blocks", "sweep_fast", "squeeze_old"]], ["freezes", ["buffer_pool", "ram_saver", "map_group", "budget_low"]], ["textures", ["fast_textures", "decoded_cache", "pressure_skip", "fresh_first", "shrink", "defrag", "oom_retry", "residency_priority", "bcpack_fixes"]], ["picture", ["alias_textures", "neutral_slots", "full_copy_back", "terrain_fix", "sand_draws_off", "water_fix", "early_exposure", "srgb_view_cast"]], ["smooth", ["fg_wait", "precise_sticks", "mash_r", "smooth_steer", "mouse_with_pads", "card_batch", "shader_upgrades", "xma_priority"]], ["tools", ["stats_file", "stream_record", "timed_shots", "timeline"]]];
    const allOn = COMMUNITY_KEYS.every((k) => p.community[k]);
    return h("div", { class: "page" },
      head(S.nav.community, C.lead),
      h("div", { class: "row" },
        h("button", { class: "btn", type: "button", onclick: () => { for (const k of COMMUNITY_KEYS) p.community[k] = !allOn; changed(true, true); } }, allOn ? C.allOff : C.allOn)),
      groups.map(([g, keys]) => card(C.groups[g], null, keys.map((k) => boolSetting(C.items[k], !!p.community[k], (v) => set(k, v), [h("span", { class: "badge" }, C.from[k]), k === "timed_shots" ? null : rb])))),
      card(C.laterTitle, C.laterTip, h("ul", { class: "later-list" }, C.later.map((x) => h("li", null, x)))),
    );
  }
  // Timed screenshots while the game runs (community: timed_shots), every 30 s.
  setInterval(() => {
    const p = st.profile;
    if (!p || !p.community || !p.community.timed_shots || !isGameRunning()) return;
    invoke("capture_take").then(() => { st.captures = null; }).catch(() => {});
  }, 30000);

  // ---- OdysseyVI 1.1: benchmark auto-tune ----
  // Each step lowers one thing; the first that already holds is skipped.
  const TUNE_STEPS = [
    ["scale", (p) => p.dlss === "off" && (p.render_scale == null || p.render_scale > 0.6) && (p.render_scale = 0.58)],
    ["lite", (p) => !p.lite_mode && (p.lite_mode = true)],
  ];
  function autotuneStep(result) {
    const t = st.autotune;
    t.results.push({ avg: result.avg, low: result.low, change: t.lastChange || null });
    if (result.avg >= t.target) { t.active = false; t.done = fmt(S.autotune.reached, { avg: result.avg, target: t.target }); return; }
    const p = st.profile;
    while (t.next < TUNE_STEPS.length) {
      const [name, step] = TUNE_STEPS[t.next++];
      if (step(p)) {
        t.lastChange = name;
        t.waiting = true;
        changed(false, false);
        saveNow(false).then(() => invoke("restart_game")).then(() => {
          st.restartNeeded = false;
          st.launchedProfileSnapshot = JSON.stringify(st.profile);
          render();
        }).catch((e) => toast(errText(e), true));
        return;
      }
    }
    t.active = false;
    t.done = fmt(S.autotune.lowest, { avg: result.avg });
  }
  function autotuneCard(playing, startBench) {
    const T = S.autotune;
    const t = st.autotune;
    const begin = (target) => { st.autotune = { active: true, target, next: 0, results: [], lastChange: null, waiting: false }; startBench(); };
    const cont = () => { t.waiting = false; startBench(); };
    return card(T.title, T.tip,
      !t || (!t.active && !t.waiting)
        ? [h("p", { class: "faint" }, T.lead),
           h("div", { class: "row" }, [30, 40, 60].map((n) => h("button", { class: "btn", type: "button", disabled: !playing, onclick: () => begin(n) }, fmt(T.startN, { n }))))]
        : t.waiting
          ? [notice("info", fmt(T.restarted, { change: T.changes[t.lastChange] || "" })),
             h("div", { class: "row" },
               h("button", { class: "btn primary", type: "button", disabled: !playing, onclick: cont }, icon("play"), T.cont),
               h("button", { class: "btn ghost", type: "button", onclick: () => { t.active = false; t.waiting = false; t.done = T.stopped; render(); } }, T.stop))]
          : [h("p", { class: "faint" }, fmt(T.running, { target: t.target, step: t.results.length + 1 })),
             h("div", { class: "row" }, h("button", { class: "btn ghost", type: "button", onclick: () => { t.active = false; t.waiting = false; t.done = T.stopped; if (st.bench) st.bench.running = false; render(); } }, T.stop))],
      t && t.results.length > 0 && h("ol", { class: "tune-steps" }, t.results.map((x) => h("li", null, fmt(T.resultLine, { avg: x.avg, low: x.low, change: x.change ? T.changes[x.change] : T.changes.start })))),
      t && t.done && !t.active && notice("ok", t.done));
  }

  // ---- OdysseyVI 1.1: can this PC run it? A rough guide from the card, RAM and processor ----
  function pcVerdict(sys) {
    const V = S.verdict;
    if (!sys) return null;
    const vram = sys.gpu && sys.gpu.vram_mb ? sys.gpu.vram_mb / 1024 : 0;
    const ram = (sys.ram_mb || 0) / 1024;
    const threads = sys.cpu_threads || 0;
    const notes = [];
    if (ram < 15) notes.push(V.ramLow);
    else if (ram < 23) notes.push(V.ram16);
    if (threads && threads < 8) notes.push(V.cpuLow);
    if (sys.avx2 === false) return { level: "bad", title: V.no, text: V.noAvx2, notes };
    if (!vram) return { level: "info", title: V.unknown, text: V.unknownText, notes };
    if (vram < 3.5) return { level: "bad", title: V.unlikely, text: V.under4, notes };
    if (vram < 5) return { level: "warn", title: V.low, text: V.t4, notes };
    if (vram < 7) return { level: "warn", title: V.ok, text: V.t6, notes };
    if (vram < 11) return { level: ram < 15 || (threads && threads < 8) ? "warn" : "ok", title: V.good, text: V.t8, notes };
    return { level: ram < 15 ? "warn" : "ok", title: V.great, text: V.t12, notes };
  }
  function verdictBlock(sys) {
    const v = pcVerdict(sys);
    if (!v) return null;
    return h("div", { class: "verdict " + v.level },
      h("div", { class: "verdict-title" }, icon(v.level === "ok" ? "check" : v.level === "info" ? "info" : "warn"), v.title),
      h("p", null, v.text),
      v.notes.length > 0 && h("ul", null, v.notes.map((n) => h("li", null, n))),
      h("p", { class: "faint small" }, S.verdict.rough));
  }

  // ---- OdysseyVI 1.1: Windows and hardware settings worth checking ----
  function pcTipsBlock() {
    const T = S.pcTips;
    if (st.pcTips === undefined) {
      st.pcTips = null;
      invoke("pc_tips").then((x) => { st.pcTips = x || {}; render(); }).catch(() => { st.pcTips = {}; render(); });
    }
    const t = st.pcTips;
    if (!t) return h("p", { class: "faint" }, T.checking);
    const rows = [];
    const add = (ok, label, fix) => rows.push(h("li", { class: ok ? "ok" : "warn" }, icon(ok ? "check" : "warn"), h("span", null, h("b", null, label), ok ? "" : " – " + fix)));
    if (t.hags != null) add(t.hags, T.hags, T.hagsFix);
    if (t.bar_mb != null) add(t.bar_mb > 256, t.bar_mb > 256 ? T.barOn : T.barOff, T.barFix);
    if (t.ram_ddr && t.ram_mts) {
      const slow = t.ram_ddr === 5 ? t.ram_mts <= 4800 : t.ram_mts <= 2666;
      add(!slow, fmt(T.ram, { ddr: t.ram_ddr, mts: t.ram_mts }), T.ramFix);
    }
    if (t.pagefile_auto != null) add(t.pagefile_auto, T.pagefile, T.pagefileFix);
    if (!rows.length) return null;
    return h("div", { class: "pc-tips" }, h("div", { class: "setting-label" }, T.title), h("ul", null, rows));
  }

  // ---- OdysseyVI 1.1: shader packs ----
  function shaderPackCard() {
    const K = S.packs;
    const info = st.packInfo;
    if (!info && !st.packBusy) {
      st.packBusy = true;
      invoke("shader_pack_info", { online: true }).then((x) => { st.packInfo = x; }).catch(() => { st.packInfo = { files: 0, mb: 0, published: null }; }).finally(() => { st.packBusy = false; render(); });
    }
    const running = isGameRunning();
    const busy = st.packWorking;
    const act = (label, fn) => async () => {
      st.packWorking = label; render();
      try { await fn(); } catch (e) { toast(errText(e), true); }
      st.packWorking = null; st.packInfo = null; render();
    };
    const pub = info && info.published;
    return card(K.title, K.tip,
      h("p", null, info ? fmt(K.here, { n: info.files.toLocaleString(), mb: info.mb.toLocaleString() }) : K.checking),
      pub ? h("p", { class: "faint" }, fmt(K.published, { name: pub.tag, mb: pub.mb, date: new Date(pub.published).toLocaleDateString() })) : info && h("p", { class: "faint" }, K.nonePublished),
      busy && notice("info", busy),
      h("div", { class: "row" },
        h("button", { class: "btn primary", type: "button", disabled: !pub || running || !!busy, onclick: act(K.downloading, async () => { const n = await invoke("shader_pack_download"); toast(fmt(K.added, { n: n.toLocaleString() })); }) }, icon("download"), K.download),
        h("button", { class: "btn", type: "button", disabled: running || !!busy, onclick: act(K.importing, async () => { const f = await invoke("pick_zip", { label: K.zipFilter }); if (!f) return; const n = await invoke("shader_pack_import", { path: f }); toast(fmt(K.added, { n: n.toLocaleString() })); }) }, icon("folder"), K.importBtn),
        h("button", { class: "btn ghost", type: "button", disabled: !info || !info.files || !!busy, onclick: act(K.making, async () => { const z = await invoke("shader_pack_export"); toast(fmt(K.made, { file: z })); }) }, K.exportBtn)),
      running && h("p", { class: "faint" }, K.closeGame));
  }

  // ---- OdysseyVI 1.0.0: first-run guide (until the game is set) ----
  function onboarding() {
    const O = S.onboard;
    let el = document.getElementById("onboard");
    if (!el) { el = h("div", { class: "onboard", id: "onboard", role: "dialog", "aria-modal": "true" }); document.body.append(el); }
    const step = st.onbStep || 0;
    const p = st.profile;
    const next = () => { st.onbStep = step + 1; onboarding(); };
    const done = () => { store.set("onboarded", "1"); el.remove(); render(); if (players.list().length === 0) profileDialog(); };
    const dots = h("div", { class: "onb-dots" }, [0, 1, 2].map((i) => h("span", { class: i === step ? "on" : i < step ? "done" : "" })));
    let body;
    if (step === 0) {
      body = [h("h2", null, O.s1), h("p", null, O.s1Text),
        h("div", { class: "onb-pick" }, h("div", { class: "onb-path" }, p.game_exe || O.noGame),
          h("button", { class: "btn", type: "button", onclick: async () => { await pickGame(); setTimeout(onboarding, 300); } }, icon("folder"), p.game_exe ? S.home.change : O.choose)),
        h("div", { class: "onb-actions" }, h("button", { class: "btn primary", type: "button", disabled: !p.game_exe, onclick: next }, O.next))];
    } else if (step === 1) {
      const s = st.setup;
      if (!s) { refreshSetup(); setTimeout(onboarding, 1200); }
      const d3d = s && s.items.find((i) => i.id === "d3d12");
      const need = d3d && d3d.needed_to_play && !d3d.installed;
      const sys = st.system;
      body = [h("h2", null, O.s2), h("p", null, O.s2Text),
        h("ul", { class: "onb-checks" },
          h("li", { class: s ? "ok" : "" }, s ? (s.windows_10 ? O.win10 : O.win11) : O.checking),
          need && h("li", { class: "bad" }, O.needRuntime, " ", h("button", { class: "btn small primary", type: "button", onclick: () => invoke("setup_install", { id: "d3d12", victoryExe: p.victory_exe || "" }).then(() => toast(S.setup.started)).catch((e) => toast(errText(e), true)) }, S.setup.install)),
          sys && h("li", { class: sys.avx2 === false ? "bad" : "ok" }, sys.avx2 === false ? O.noAvx2 : fmt(O.pc, { gpu: (sys.gpu && sys.gpu.name) || "", ram: Math.round((sys.ram_mb || 0) / 1024) }))),
        verdictBlock(sys),
        h("div", { class: "onb-actions" }, h("button", { class: "btn ghost", type: "button", onclick: () => { st.onbStep = 0; onboarding(); } }, O.back), h("button", { class: "btn primary", type: "button", onclick: next }, need ? O.later : O.next))];
    } else {
      const best = recommendedMode();
      body = [h("h2", null, O.s3), h("p", null, O.s3Text),
        h("div", { class: "mode-seg onb-modes" }, ["performance", "balanced", "high-quality", "native-4k"].map((mk) =>
          h("button", { class: "seg" + (p.preset === mk ? " on" : ""), type: "button", onclick: () => { applyMode(mk); setTimeout(onboarding, 200); } }, S.home.modes[mk].title, mk === best && h("span", { class: "seg-best" }, "★")))),
        h("p", { class: "faint" }, O.tip),
        h("div", { class: "onb-actions" }, h("button", { class: "btn ghost", type: "button", onclick: () => { st.onbStep = 1; onboarding(); } }, O.back), h("button", { class: "btn primary", type: "button", onclick: done }, O.finish))];
    }
    el.replaceChildren(h("div", { class: "onb-box" }, h("div", { class: "onb-top" }, h("img", { src: "assets/logo-v-256.png", alt: "" }), h("span", null, O.welcome), dots), ...body));
  }

  async function crashCatcher(seconds, code) {
    const C = S.crash;
    let d = { codes: [], last_error: "" };
    try { d = await invoke("diagnose_last_run"); } catch {}
    const lines = d.codes.length ? d.codes.map((c) => C.codes[c]).filter(Boolean) : [C.unknown, d.last_error && fmt(C.lastError, { line: d.last_error })];
    const about = [
      `${S.app.name} ${S.app.version}`,
      `Engine: ${(st.victory && st.victory.path) || "?"}`,
      `Game: ${st.profile.game_exe || "?"}`,
      `Mode: ${st.profile.preset} · console ${st.profile.console}`,
      st.system ? `PC: ${JSON.stringify(st.system)}` : "",
      `Ended after ${seconds} s, code ${code}`,
      `Diagnosis: ${d.codes.join(", ") || "none"}`,
    ].join("\n");
    choose({
      iconName: "warn",
      title: fmt(C.title, { s: seconds }),
      lines: [C.lead, ...lines.filter(Boolean).map((x) => "• " + x)],
      choices: [
        [C.report, true, () => invoke("make_report", { about }).then((f) => toast(fmt(C.reportSaved, { file: f }))).catch((e) => toast(errText(e), true))],
        [C.help, false, () => openSettings("help")],
        [C.close, false, () => {}],
      ],
    });
  }

  async function stopRun() {
    st.userStopped = true;
    st.startAfterPrebuild = false;
    try { await invoke("stop_run"); } catch (e) { toast(errText(e), true); }
    setTimeout(poll, 300);
  }

  async function openPlace(what) {
    try { await invoke("open_place", { what }); } catch (e) { toast(errText(e), true); }
  }

  function showLog(lines) {
    const atBottom = logEl.scrollHeight - logEl.scrollTop - logEl.clientHeight < 30;
    const frag = document.createDocumentFragment();
    for (const line of lines) {
      const cls = /\bERROR\b/.test(line) ? "e" : /\bWARN\b/.test(line) ? "w" : null;
      frag.append(h("div", { class: cls }, line));
    }
    logEl.replaceChildren(frag);
    if (atBottom || logEl.scrollTop === 0) logEl.scrollTop = logEl.scrollHeight;
  }

  function updateLive() {
    const r = st.run;
    const set = (id, v) => { const el = document.getElementById(id); if (el) el.textContent = v; };
    const statusEl = document.getElementById("status");
    if (!statusEl) return;
    statusEl.className = "status";
    const T = S.state;
    if (!r || (!r.running && r.kind == null)) {
      const last = Number(store.get("lastSession") || 0);
      set("live-state", T.idle); set("live-fps", last > 60 ? fmt(S.home.lastSession, { t: time(last) }) : ""); set("live-time", "");
      return;
    }
    let state;
    if (r.running) {
      statusEl.classList.add(r.kind === "play" && r.fps != null ? "live" : "busy");
      state = r.kind === "prebuild" ? T.prebuilding : r.kind === "translate-shaders" ? T.translating : r.window_seen ? T.playing : T.loading;
    } else if (r.exit_code === 0) state = T.endedOk;
    else if ((r.exit_code >>> 0) === 0xc0000094) state = T.divideByZero;
    else if (r.exit_code != null) state = fmt(T.ended, { code: r.exit_code });
    else state = T.endedNoCode;
    set("live-state", state);
    set("live-fps", r.running && r.fps != null ? fmt(T.fps, { fps: Math.round(r.fps) }) + (r.ms != null ? " · " + fmt(T.ms, { ms: r.ms.toFixed(0) }) : "") : "");
    set("live-time", time(r.seconds));
    updateIngameBar();
  }

  function setGameOn(on) {
    const was = document.body.classList.contains("game-on");
    if (on === was) return;
    document.body.classList.toggle("game-on", on);
    if (on) sound.pause(600);
    else {
      st.ingameOverlay = false;
      st.restartNeeded = false;
      updateIngameBar();
      sound.play();
    }
  }

  async function poll() {
    try {
      const s = await invoke("run_status", { since: Math.max(0, st.logSize) });
      const prev = st.run;
      const wasRunning = !!(prev && prev.running);
      st.run = s;
      if (s.lines) {
        const hadLog = st.logSize > 0;
        st.logSize = s.log_size;
        showLog(s.lines);
        if (!hadLog && s.log_size > 0) renderHome();
      }
      setGameOn(s.running && s.kind === "play");
      if (s.running && s.kind === "play") trackSession(s);
      if (wasRunning && !s.running && prev.kind === "play") {
        endSession(prev, s);
        store.set("lastSession", String(prev.seconds || 0));
        if ((prev.seconds || 0) < 90 && !st.userStopped && s.exit_code !== 0) crashCatcher(prev.seconds || 0, s.exit_code);
      }
      if (wasRunning !== s.running) {
        if (wasRunning && !s.running && prev.kind === "prebuild") {
          if (s.exit_code === 0) {
            sound.sfx("success");
            if (st.startAfterPrebuild) { st.startAfterPrebuild = false; startRun("play"); }
          } else if (st.startAfterPrebuild) {
            st.startAfterPrebuild = false;
            toast(fmt(S.cold.failed, { code: s.exit_code == null ? "?" : s.exit_code }), true);
          }
        }
        render();
      } else updateLive();
    } catch {}
    if (st.bench && st.bench.running) benchSample();
    setTimeout(poll, st.bench && st.bench.running ? 400 : isGameRunning() ? 1200 : 700);
  }

  async function takeLaunch() {
    let l = null;
    try { l = await invoke("take_launch"); } catch { return false; }
    if (!l) return false;
    if (l.error) { toast(fmt(S.launch.error, { e: l.error }), true); return true; }
    if (l.applied) {
      const s = await invoke("get_start");
      st.start = s; st.profile = s.profile; st.victory = s.victory; st.paths = s.paths; st.dlssAvailable = s.dlss_available; st.gdkx = s.gdkx || st.gdkx;
      toast(fmt(S.launch.applied, { list: l.notes.join(", ") }));
    }
    if (l.no_music) { st.sessionMute = true; sound.setLevel(); renderAudio(); }
    render();
    if (l.prebuild) { st.startAfterPrebuild = !!l.start; startRun("prebuild"); }
    else if (l.start) startFlow(true);
    return l.applied || l.start || l.prebuild;
  }

  // ------------------------------------------------------------- shell

  // ---- OdysseyVI: Market (community forks) ----
  async function loadMarket(refresh) {
    if (st.marketBusy) return;
    st.marketBusy = "list";
    if (st.settingsOpen && st.page === "market") render();
    try { st.market = await invoke("market_list", { refresh }); st.marketError = null; }
    catch (e) { st.marketError = errText(e); }
    st.marketBusy = null;
    if (st.settingsOpen && st.page === "market") render();
  }

  async function marketDo(repo, what, fn) {
    st.marketBusy = repo + ":" + what;
    render();
    try { await fn(); } catch (e) { toast(errText(e), true); }
    st.marketBusy = null;
    await loadMarket(false);
    refreshPorts();
  }

  function ago(iso) {
    if (!iso) return "";
    const d = (Date.now() - Date.parse(iso)) / 864e5;
    if (!(d >= 0)) return "";
    if (d < 1) return S.market.today;
    if (d < 60) return fmt(S.market.daysAgo, { n: Math.floor(d) });
    return fmt(S.market.monthsAgo, { n: Math.floor(d / 30) });
  }

  function pageMarket() {
    const M = S.market;
    const m = st.market;
    const p = st.profile;
    const busy = st.marketBusy;
    const running = !!(st.run && st.run.running);
    const current = (p.victory_exe || "").toLowerCase();
    const usingFork = m && m.entries.find((e) => e.installed && e.installed.exe && e.installed.exe.toLowerCase() === current);
    const q = (st.marketFilter || "").toLowerCase();

    const useEngine = (e) => choose({
      iconName: "warn",
      title: fmt(M.useTitle, { repo: e.repo }),
      lines: [M.useBody, M.useBody2],
      choices: [
        [M.useBtn, true, async () => { p.victory_exe = e.installed.exe; await saveNow(true); toast(fmt(M.usingNow, { repo: e.repo })); render(); }],
        [M.cancel, false, () => {}],
      ],
    });
    const getFork = (e) => choose({
      iconName: "warn",
      title: fmt(M.getTitle, { repo: e.repo }),
      lines: [M.getBody, e.release && e.release.asset_url ? fmt(M.getRelease, { tag: e.release.tag, file: e.release.asset_name }) : M.getSource],
      choices: [
        [M.getBtn, true, () => marketDo(e.repo, "get", async () => { await invoke("market_get", { repo: e.repo }); toast(fmt(M.gotIt, { repo: e.repo })); })],
        [M.cancel, false, () => {}],
      ],
    });

    const tile = (e) => {
      const inst = e.installed;
      const isUsed = inst && inst.exe && inst.exe.toLowerCase() === current;
      const b = (what) => busy === e.repo + ":" + what;
      const tags = [
        e.source === "discovered" ? h("span", { class: "badge" }, M.discovered) : null,
        e.source === "portwatch" ? h("span", { class: "badge pw" }, "PortWatch #" + e.issue) : null,
        e.release ? h("span", { class: "badge ok" }, fmt(M.release, { tag: e.release.tag })) : null,
        isUsed ? h("span", { class: "badge live-pill" }, M.inUse) : inst && inst.exe ? h("span", { class: "badge ok" }, M.ready) : inst ? h("span", { class: "badge warn" }, M.needsBuild) : null,
      ];
      return h("article", { class: "mk-tile" + (isUsed ? " used" : "") },
        h("div", { class: "mk-top" },
          h("div", { class: "mk-name" }, h("span", { class: "mk-owner" }, e.repo.split("/")[0] + " / "), e.repo.split("/")[1]),
          h("div", { class: "mk-meta" }, e.source === "portwatch" ? fmt(M.submitted, { when: ago(e.pushed) }) : ["★ " + (e.stars || 0), e.pushed ? " · " + fmt(M.updated, { when: ago(e.pushed) }) : ""])),
        h("div", { class: "mk-tags" }, tags),
        e.error ? h("p", { class: "faint" }, e.error) : h("p", { class: "mk-desc" }, e.description || e.issue_title || M.noDescription),
        e.fork_of ? h("p", { class: "mk-forkof" }, fmt(M.forkOf, { repo: e.fork_of })) : null,
        e.commits && e.commits.length ? h("ul", { class: "mk-commits" }, e.commits.slice(0, 3).map((c) => h("li", null, c))) : null,
        h("div", { class: "mk-actions" },
          !inst && h("button", { class: "btn primary small", disabled: !!busy, onclick: () => getFork(e) }, icon("download"), b("get") ? M.getting : M.get),
          inst && inst.buildable && !inst.exe && h("button", { class: "btn primary small", disabled: !!busy, onclick: () => marketDo(e.repo, "build", async () => { await invoke("market_build", { repo: e.repo }); toast(M.buildStarted); }) }, icon("bolt"), M.build),
          inst && inst.exe && !isUsed && h("button", { class: "btn primary small", disabled: !!busy || running, onclick: () => useEngine(e) }, icon("play"), M.use),
          inst && inst.buildable && inst.exe && h("button", { class: "btn ghost small", disabled: !!busy, onclick: () => marketDo(e.repo, "build", async () => { await invoke("market_build", { repo: e.repo }); toast(M.buildStarted); }) }, M.rebuild),
          inst && h("button", { class: "btn ghost small", disabled: !!busy, onclick: () => getFork(e) }, b("get") ? M.getting : M.update),
          inst && h("button", { class: "btn ghost small", onclick: () => invoke("open_folder", { path: inst.dir }).catch(() => {}) }, icon("folder"), M.folder),
          h("button", { class: "btn ghost small", onclick: () => invoke("open_link", { url: e.url || "https://github.com/" + e.repo }).catch(() => {}) }, icon("link"), M.github),
          inst && !isUsed && h("button", { class: "btn ghost small", disabled: !!busy, onclick: () => marketDo(e.repo, "remove", () => invoke("market_remove", { repo: e.repo })) }, M.remove),
          e.source === "portwatch" && h("button", { class: "btn ghost small", onclick: () => invoke("open_link", { url: "https://github.com/4lwayz/portwatch-vi/issues/" + e.issue }).catch(() => {}) }, M.submission),
          e.source !== "listed" && h("button", { class: "btn ghost small", onclick: async () => { try { await invoke("market_add", { repo: e.repo }); toast(fmt(M.added, { repo: e.repo })); await loadMarket(true); } catch (err) { toast(errText(err), true); } } }, icon("plus"), M.addToList),
          e.source === "listed" && !inst && h("button", { class: "btn ghost small", onclick: () => marketDo(e.repo, "forget", () => invoke("market_forget", { repo: e.repo })) }, M.hide),
        ),
      );
    };

    const text = (e) => (e.repo + " " + (e.description || "") + " " + (e.issue_title || "") + " " + (e.commits || []).join(" ")).toLowerCase();
    const FILTERS = {
      all: () => true,
      nvidia: (e) => /nvidia|rtx|dlss/.test(text(e)),
      amd: (e) => /\bamd\b|radeon|rdna|fsr|7900/.test(text(e)),
      release: (e) => !!e.release,
      mine: (e) => !!e.installed,
      fresh: (e) => e.pushed && Date.now() - Date.parse(e.pushed) < 7 * 864e5,
      portwatch: (e) => e.source === "portwatch",
    };
    const filter = FILTERS[st.marketChip] ? st.marketChip : "all";
    const SORTS = {
      updated: (a, b) => (b.pushed || "").localeCompare(a.pushed || ""),
      stars: (a, b) => (b.stars || 0) - (a.stars || 0),
      name: (a, b) => a.repo.localeCompare(b.repo),
    };
    const sort = SORTS[st.marketSort] ? st.marketSort : "updated";
    const all = m ? m.entries : [];
    const entries = all.filter((e) => (!q || text(e).includes(q)) && FILTERS[filter](e)).sort(SORTS[sort]);
    const chips = h("div", { class: "mk-chips" },
      Object.keys(FILTERS).map((k) => h("button", { class: "mk-chip" + (k === filter ? " on" : ""), type: "button", onclick: () => { st.marketChip = k; render(); } },
        M.chips[k], h("span", { class: "mk-count" }, String(all.filter(FILTERS[k]).length)))),
      h("select", { class: "mk-sort", onchange: (ev) => { st.marketSort = ev.target.value; render(); } },
        Object.keys(SORTS).map((k) => h("option", { value: k, selected: k === sort }, M.sorts[k]))));
    const listed = entries.filter((e) => e.source === "listed");
    const found = entries.filter((e) => e.source === "discovered");
    const submitted = entries.filter((e) => e.source === "portwatch");
    const addInput = h("input", { class: "mk-input", placeholder: M.addPlaceholder, type: "text" });
    const tokInput = h("input", { class: "mk-input", placeholder: m && m.has_token ? M.tokenSet : M.tokenPlaceholder, type: "password", autocomplete: "off" });
    const updInput = h("input", { class: "mk-input", placeholder: M.updatesPlaceholder, type: "text", value: (m && m.updates_repo) || "" });

    return h("div", { class: "page" },
      head(M.title, M.lead),
      m && m.update && card(M.updateTitle, null,
        notice("ok", fmt(M.updateBody, { name: m.update.name || m.update.tag })),
        h("div", { class: "row" },
          m.update.asset_url && h("button", { class: "btn primary", onclick: async () => { try { const f = await invoke("market_get_update", { url: m.update.asset_url, name: m.update.asset_name }); toast(fmt(M.updateSaved, { file: f })); } catch (e) { toast(errText(e), true); } } }, icon("download"), M.updateGet),
          h("button", { class: "btn ghost", onclick: () => invoke("open_link", { url: m.update.page }).catch(() => {}) }, icon("link"), M.updatePage))),
      notice(usingFork ? "warn" : "info", usingFork ? fmt(M.usingFork, { repo: usingFork.repo }) : M.safety),
      h("div", { class: "row mk-bar" },
        h("input", { class: "mk-input", type: "search", placeholder: M.search, value: st.marketFilter || "", oninput: (ev) => { st.marketFilter = ev.target.value; const pos = ev.target.selectionStart; render(); const el = document.querySelector(".mk-bar .mk-input"); if (el) { el.focus(); el.setSelectionRange(pos, pos); } } }),
        h("button", { class: "btn", disabled: !!busy, onclick: () => loadMarket(true) }, icon("spark"), busy === "list" ? M.loading : M.refresh),
        p.victory_exe && h("button", { class: "btn ghost", disabled: running, onclick: async () => { p.victory_exe = ""; await saveNow(true); toast(M.backDone); render(); } }, icon("back"), M.backToOdyssey),
      ),
      chips,
      st.marketError && notice("warn", st.marketError),
      m && m.error && notice("warn", m.error),
      !m && h("p", { class: "faint" }, busy ? M.loading : M.empty),
      listed.length > 0 && h("h3", { class: "mk-section" }, M.listed),
      h("div", { class: "mk-grid" }, listed.map(tile)),
      submitted.length > 0 && h("h3", { class: "mk-section" }, fmt(M.portwatchTitle, { n: submitted.length })),
      submitted.length > 0 && h("p", { class: "faint" }, M.portwatchLead),
      h("div", { class: "mk-grid" }, submitted.map(tile)),
      found.length > 0 && h("h3", { class: "mk-section" }, M.discoveredTitle),
      found.length > 0 && h("p", { class: "faint" }, m && m.has_token ? M.discoveredLeadToken : M.discoveredLead),
      m && entries.length === 0 && h("p", { class: "faint" }, M.noMatch),
      h("div", { class: "mk-grid" }, found.map(tile)),
      card(M.addTitle, M.addTip,
        h("div", { class: "row" }, addInput,
          h("button", { class: "btn", onclick: async () => { try { const r = await invoke("market_add", { repo: addInput.value }); toast(fmt(M.added, { repo: r })); await loadMarket(true); } catch (e) { toast(errText(e), true); } } }, icon("plus"), M.add))),
      card(M.updatesTitle, M.updatesTip,
        h("div", { class: "row" }, updInput,
          h("button", { class: "btn", onclick: async () => { try { await invoke("market_updates_repo", { repo: updInput.value }); toast(M.updatesSaved); await loadMarket(true); } catch (e) { toast(errText(e), true); } } }, M.save))),
      card(M.tokenTitle, M.tokenTip,
        notice(m && m.has_token ? "ok" : "info", m && m.has_token ? M.tokenOn : M.tokenOff),
        h("div", { class: "row" }, tokInput,
          h("button", { class: "btn", onclick: async () => { try { const on = await invoke("market_token", { token: tokInput.value }); toast(on ? M.tokenSaved : M.tokenCleared); await loadMarket(true); } catch (e) { toast(errText(e), true); } } }, M.save),
          m && m.has_token && h("button", { class: "btn ghost", onclick: async () => { await invoke("market_token", { token: "" }); toast(M.tokenCleared); await loadMarket(false); } }, M.remove),
          h("button", { class: "btn ghost", onclick: () => invoke("open_link", { url: "https://github.com/settings/personal-access-tokens/new" }).catch(() => {}) }, icon("link"), M.tokenMake))),
      m && m.fetched ? h("p", { class: "faint" }, fmt(M.fetched, { when: new Date(m.fetched * 1000).toLocaleTimeString(), every: (m.every_secs || 2100) >= 120 ? Math.round((m.every_secs || 2100) / 60) + " min" : "1 min" })) : null,
    );
  }

  // ---- OdysseyVI: Help (common problems, each opens to its fix) ----
  function pageHelp() {
    const Hp = S.help;
    const q = (st.helpFilter || "").toLowerCase();
    const actions = {
      log: [Hp.actOpenLog, () => openPlace("log")],
      launcherFolder: [Hp.actLauncherFolder, () => openPlace("launcher-folder")],
      engine: [Hp.actEngine, () => go("engine")],
      market: [Hp.actMarket, () => go("market")],
      controls: [Hp.actControls, () => go("controls")],
      home: [Hp.actHome, () => { closeSettings(); st.drawerOpen = true; renderHome(); }],
      graphics: [Hp.actGraphics, () => go("graphics")],
    };
    const item = (it, i) => {
      const id = it.q;
      const open = (st.helpOpen || {})[id];
      return h("div", { class: "faq" + (open ? " open" : "") },
        h("button", { class: "faq-q", type: "button", "aria-expanded": open ? "true" : "false",
          onclick: () => { st.helpOpen = { ...(st.helpOpen || {}), [id]: !open }; render(); } },
          h("span", { class: "faq-tag" }, Hp.tags[it.tag] || it.tag), h("span", { class: "faq-title" }, it.q), h("span", { class: "faq-chev" }, open ? "−" : "+")),
        open && h("div", { class: "faq-a" },
          it.why && h("p", { class: "faq-why" }, it.why),
          h("ol", null, it.fix.map((f) => h("li", null, f))),
          it.act && it.act.length > 0 && h("div", { class: "row faq-acts" },
            it.act.map((a) => actions[a] && h("button", { class: "btn small", type: "button", onclick: actions[a][1] }, actions[a][0])))));
    };
    const items = Hp.items.filter((it) => !q || (it.q + " " + (it.why || "") + " " + it.fix.join(" ")).toLowerCase().includes(q));
    const search = h("input", { class: "mk-input", type: "search", placeholder: Hp.search, value: st.helpFilter || "",
      oninput: (ev) => { st.helpFilter = ev.target.value; const pos = ev.target.selectionStart; render(); const el = document.querySelector(".faq-search .mk-input"); if (el) { el.focus(); el.setSelectionRange(pos, pos); } } });
    return h("div", { class: "page" },
      head(Hp.title, Hp.lead),
      h("div", { class: "row faq-search" }, search,
        h("button", { class: "btn ghost", type: "button", onclick: () => { st.helpOpen = {}; render(); } }, Hp.collapse)),
      updatesCard(),
      h("div", { class: "faq-list" }, items.map(item)),
      items.length === 0 && h("p", { class: "faint" }, Hp.none),
      card(Hp.stillTitle, null, h("p", { class: "faint" }, Hp.still),
        h("div", { class: "row" },
          h("button", { class: "btn", type: "button", onclick: () => openPlace("log") }, icon("folder"), Hp.actOpenLog),
          h("button", { class: "btn ghost", type: "button", onclick: () => invoke("open_link", { url: "https://portwatch-vi.xyz/" }).catch(() => {}) }, Hp.portwatch))));
  }

  // OdysseyVI 1.1.3B52: the player's launcher profile name is their multiplayer name (kept in the engine's
  // settings for the trainer); rooms are gone. Whether that changed anything.
  function syncMpName() {
    if (!st.profile) return false;
    let me = null;
    try { me = players.current(); } catch { return false; }
    const name = me && me.name ? me.name.trim().slice(0, 24) : "";
    st.profile.extra_env = st.profile.extra_env || {};
    const env = st.profile.extra_env;
    const before = JSON.stringify([env.VICTORY_MP_NAME || "", env.VICTORY_MP_ROOM || ""]);
    if (name) env.VICTORY_MP_NAME = name; else delete env.VICTORY_MP_NAME;
    delete env.VICTORY_MP_ROOM;
    return before !== JSON.stringify([env.VICTORY_MP_NAME || "", ""]);
  }

  // OdysseyVI 1.1.3B52: the multiplayer page: every OdysseyVI server on the server list and the home
  // network, each with its name, players and delay, joined with one click.
  const mpStore = {
    extra() { try { const v = JSON.parse(rawGet("mpExtra") || "[]"); return Array.isArray(v) ? v.slice(0, 16) : []; } catch { return []; } },
    setExtra(list) { rawSet("mpExtra", JSON.stringify(list.slice(0, 16))); },
    joinedName() { return rawGet("mpJoinedName") || ""; },
    setJoinedName(n) { rawSet("mpJoinedName", n || ""); },
  };

  async function refreshServers() {
    if (st.servers && st.servers.busy) return;
    st.servers = Object.assign(st.servers || { list: [] }, { busy: true, error: "" });
    render();
    try {
      const joined = (st.profile.extra_env || {}).VICTORY_MP_SERVER;
      const extra = mpStore.extra();
      if (joined && !extra.includes(joined)) extra.push(joined);
      st.servers.list = await invoke("mp_servers", { extra });
      st.servers.at = Date.now();
    } catch (e) {
      st.servers.error = errText(e);
    }
    st.servers.busy = false;
    render();
  }

  function pageMultiplayer() {
    const M = S.multiplayer;
    const p = st.profile;
    p.extra_env = p.extra_env || {};
    if (!st.servers) refreshServers();
    const sv = st.servers || { list: [], busy: true };
    const joined = p.extra_env.VICTORY_MP_SERVER || "";
    const me = players.current();
    const trainerOn = !!(p.community && p.community.trainer);
    // OdysseyVI 1.1.3B54: Join picks the server and starts the game on it (or, with the game running,
    // offers to restart it there).
    const join = async (address, name, password) => {
      if (!trainerOn) {
        toast(M.needTrainer, true);
        return;
      }
      // OdysseyVI 1.1.3B64: multiplayer needs No traffic and No pedestrians (the shared world comes from
      // the players), so joining with either still on asks first, with a button that turns both off.
      if (!p.community.trainer_no_traffic || !p.community.trainer_no_people) {
        choose({
          iconName: "warn",
          title: M.worldOffTitle,
          lines: [M.worldOffBody, M.worldOffNote],
          choices: [
            [M.worldOffYes, true, () => {
              p.community.trainer_no_traffic = true;
              p.community.trainer_no_people = true;
              changed(true, true);
              join(address, name, password);
            }],
            [M.worldOffNo, false, () => {}],
          ],
        });
        return;
      }
      const label = name || address;
      p.extra_env.VICTORY_MP_SERVER = address;
      // OdysseyVI 1.1.3B59: a server's password goes to the trainer with it (none: none).
      if (password) p.extra_env.VICTORY_MP_PASSWORD = password; else delete p.extra_env.VICTORY_MP_PASSWORD;
      mpStore.setJoinedName(label);
      syncMpName();
      if (isGameRunning()) {
        changed(true, true);
        toast(fmt(M.joinedToast, { name: label }));
        return;
      }
      try {
        await saveNow(false);
      } catch (e) {
        toast(errText(e), true);
        return;
      }
      if (st.run && st.run.running) {
        // Something else is running (a shader build): it plays once that's done.
        toast(fmt(M.joinedToast, { name: label }));
        render();
        return;
      }
      toast(fmt(M.joiningToast, { name: label }));
      closeSettings();
      startFlow(false);
    };
    const leave = () => {
      delete p.extra_env.VICTORY_MP_SERVER;
      delete p.extra_env.VICTORY_MP_PASSWORD;
      mpStore.setJoinedName("");
      changed(true, true);
      toast(M.leftToast);
    };
    const row = (srv) => {
      const on = srv.address === joined;
      const full = srv.players >= srv.max;
      const ping = srv.ping == null ? M.noAnswer : fmt(M.ms, { n: srv.ping });
      // OdysseyVI 1.1.3B59: a server with a password asks for it beside Join.
      const pw = srv.locked && !on ? h("input", { class: "mk-input srv-pw", type: "password", maxlength: "24", placeholder: M.passwordPlaceholder, "aria-label": M.passwordPlaceholder }) : null;
      const go = () => {
        const v = pw ? pw.value.trim() : "";
        if (pw && !v) { toast(M.passwordNeeded, true); pw.focus(); return; }
        join(srv.address, srv.name, v);
      };
      if (pw) pw.addEventListener("keydown", (e) => { if (e.key === "Enter") go(); });
      return h("div", { class: "srv" + (on ? " on" : "") + (pw ? " has-pw" : "") },
        h("div", { class: "srv-main" },
          h("div", { class: "srv-name" }, srv.name, srv.lan ? h("span", { class: "badge later" }, M.lan) : null, srv.locked ? h("span", { class: "badge warn" }, M.locked) : null, on ? h("span", { class: "badge ok" }, M.yours) : null),
          h("div", { class: "srv-addr mono" }, srv.address)),
        pw,
        h("div", { class: "srv-players" + (full ? " full" : "") }, fmt(M.players, { n: srv.players, max: srv.max })),
        h("div", { class: "srv-ping" + (srv.ping == null ? " none" : srv.ping > 150 ? " slow" : "") }, ping),
        on
          ? h("button", { class: "btn small", type: "button", onclick: leave }, M.leave)
          : h("button", { class: "btn small primary", type: "button", disabled: full, onclick: go }, full ? M.full : M.join));
    };
    // A joined server that isn't in the list (not answering, or added by hand) still shows, to leave it.
    const list = sv.list.slice();
    if (joined && !list.some((x) => x.address === joined)) {
      list.unshift({ name: mpStore.joinedName() || joined, address: joined, players: 0, max: 32, ping: null, lan: false });
    }
    const addIn = h("input", { class: "mk-input", type: "text", maxlength: "64", placeholder: M.addPlaceholder, "aria-label": M.addLabel });
    const add = () => {
      const v = addIn.value.trim();
      if (!v) return;
      const extra = mpStore.extra().filter((x) => x !== v);
      extra.unshift(v);
      mpStore.setExtra(extra);
      join(v, v);
      addIn.value = "";
      refreshServers();
    };
    addIn.addEventListener("keydown", (e) => { if (e.key === "Enter") add(); });
    const status = sv.busy ? M.looking : sv.error ? fmt(M.failed, { why: sv.error }) : fmt(list.length === 1 ? M.foundOne : M.found, { n: list.length });
    return h("div", null,
      head(M.title, M.lead),
      !trainerOn ? notice("warn", M.needTrainer) : null,
      card(M.serversCard, M.serversTip,
        h("div", { class: "row" },
          h("button", { class: "btn", type: "button", disabled: sv.busy, onclick: refreshServers }, icon("refresh"), sv.busy ? M.refreshing : M.refresh),
          h("span", { class: "muted small" }, status),
          h("span", { class: "spacer" }),
          joined ? h("span", { class: "muted small" }, fmt(M.playingOn, { name: mpStore.joinedName() || joined })) : h("span", { class: "muted small" }, M.off),
          restartBadge()),
        list.length
          ? h("div", { class: "srv-list" }, ...list.map(row))
          : !sv.busy ? h("p", { class: "faint" }, M.none) : null),
      card(M.youCard, null,
        h("div", { class: "setting" },
          h("div", null, h("div", { class: "setting-label" }, M.nameLabel), h("div", { class: "setting-desc" }, M.nameDesc)),
          h("div", { class: "setting-control" },
            h("div", { class: "row" }, avatarEl(me, 28), h("strong", null, (me && me.name) || "Player"),
              h("span", { class: "spacer" }),
              h("button", { class: "link-btn", type: "button", onclick: () => go("profile") }, M.nameChange)))),
        h("div", { class: "setting" },
          h("div", null, h("div", { class: "setting-label" }, M.addLabel), h("div", { class: "setting-desc" }, M.addDesc)),
          h("div", { class: "setting-control" },
            h("div", { class: "row" }, addIn, h("button", { class: "btn small", type: "button", onclick: add }, M.add))))),
      card(M.hostCard, null, ...M.host.map((line) => h("p", { class: "faint" }, line))),
      card(M.aboutCard, null, ...S.trainer.mpNotes.map((line) => h("p", { class: "faint" }, line))));
  }

  // OdysseyVI 1.1.3B23: the trainer: its engine downloaded from this build's release, switched
  // on and off, with its keys and how to use the script hook.
  function pageTrainer() {
    const T = S.trainer;
    const p = st.profile;
    p.community = p.community || {};
    if (!st.trainer) {
      st.trainer = { busy: false };
      invoke("trainer_info").then((i) => { Object.assign(st.trainer, i); render(); }).catch(() => { st.trainer.none = true; render(); });
    }
    const t = st.trainer;
    const get = async () => {
      t.busy = true; render();
      try {
        await invoke("trainer_download");
        Object.assign(t, await invoke("trainer_info"));
        p.community.trainer = true;
        changed(true, true);
        toast(T.got);
      } catch (e) { toast(errText(e), true); }
      t.busy = false; render();
    };
    const on = !!p.community.trainer && !!t.installed;
    const keyRow = ([k, what]) => h("div", { class: "setting" }, h("div", null, h("div", { class: "setting-label" }, k)), h("div", { class: "setting-control faint" }, what));
    return h("div", null,
      head(T.title, T.lead),
      card(T.engineCard, null,
        t.none ? notice("warn", T.noEngine)
          : !t.installed ? notice("info", T.notYet)
          : !t.current ? notice("warn", fmt(T.old, { v: t.version || "?" }))
          : notice("ok", T.ready),
        h("div", { class: "row" },
          h("button", { class: "btn primary", type: "button", disabled: t.busy || t.none, onclick: get }, icon("trainer"),
            t.busy ? T.getting : t.installed ? T.getAgain : T.get)),
        h("p", { class: "muted small" }, T.getNote),
        boolSetting(T.use, on, (v) => {
          if (v && !t.installed) { toast(T.getFirst, true); return; }
          p.community.trainer = v; changed(true, true); render();
        }, restartBadge()),
        boolSetting(T.noTraffic, !!p.community.trainer_no_traffic, (v) => { p.community.trainer_no_traffic = v; changed(true, true); render(); }, restartBadge()),
        boolSetting(T.noPeople, !!p.community.trainer_no_people, (v) => { p.community.trainer_no_people = v; changed(true, true); render(); }, restartBadge()),
        boolSetting(T.record, !!p.community.trainer_record, (v) => { p.community.trainer_record = v; changed(true, true); render(); }, restartBadge()),
        boolSetting(T.scriptOff, !!p.community.trainer_script_off, (v) => { p.community.trainer_script_off = v; changed(true, true); render(); }, restartBadge()),
        boolSetting(T.empty, !!p.community.trainer_empty, (v) => { p.community.trainer_empty = v; changed(true, true); render(); }, restartBadge())),
      card(T.menuCard, null,
        h("p", { class: "faint" }, T.menuLead),
        ...T.menuKeys.map(keyRow),
        h("p", { class: "faint" }, T.menuWhat)),
      // OdysseyVI 1.1.3B52: multiplayer has its own page, with the server list.
      card(T.mpCard, null,
        h("p", { class: "faint" }, T.mpMoved),
        h("div", { class: "row spacer-top" },
          h("button", { class: "btn", type: "button", onclick: () => go("multiplayer") }, icon("multiplayer"), T.mpOpen))),
      card(T.moneyCard, null, ...T.money.map((line) => h("p", { class: "faint" }, line))),
      card(T.keysCard, null,
        h("p", { class: "faint" }, T.keysLead),
        ...T.keys.map(keyRow)),
      card(T.hookCard, null,
        ...T.hook.map((line) => h("p", { class: "faint" }, line)),
        h("div", { class: "row" },
          h("button", { class: "btn", type: "button", onclick: () => openPlace("trainer-folder") }, icon("folder"), T.openFolder))),
      card(T.safeCard, null, ...T.safe.map((line) => h("p", { class: "faint" }, line))));
  }

  const PAGES = {
    trainer: pageTrainer,
    multiplayer: pageMultiplayer,
    easy: pageEasy,
    graphics: pageGraphics,
    controls: pageControls,
    engine: pageEngine,
    cache: pageCache,
    advanced: pageAdvanced,
    community: pageCommunity,
    market: pageMarket,
    help: pageHelp,
    bench: pageBench,
    activity: pageActivity,
    changelog: pageChangelog,
    portwatch: pagePortwatch,
    captures: pageCaptures,
    profile: pageProfile,
  };

  function render() {
    if (!st.profile) return;
    updateIngameBar();
    renderHome();
    if (!st.settingsOpen) return;
    const main = $("#set-main");
    const top = main.scrollTop;
    main.replaceChildren(PAGES[st.page]());
    main.scrollTop = top;
    for (const b of document.querySelectorAll(".nav-item")) {
      const on = b.dataset.page === st.page;
      b.classList.toggle("active", on);
      if (on) b.setAttribute("aria-current", "page");
      else b.removeAttribute("aria-current");
    }
  }

  async function init() {
    S.app.version = await invoke("release_version");
    $("#brand-name").replaceChildren(S.app.name, h("span", { class: "brand-ver" }, S.app.version));
    document.title = `${S.app.name} ${S.app.version}`;
    $("#brand-tag").textContent = S.app.tagline;
    const ctrlBtn = $("#open-controls");
    ctrlBtn.append(icon("controls"), S.home.controls);
    ctrlBtn.addEventListener("click", () => openSettings("controls"));
    const pwBtn = $("#open-portwatch");
    if (pwBtn) { pwBtn.append(icon("portwatch"), S.portwatch.tab); pwBtn.addEventListener("click", () => openSettings("portwatch")); }
    const helpBtn = $("#open-help");
    helpBtn.append(icon("help"), S.help.button);
    helpBtn.addEventListener("click", () => openSettings("help"));
    const marketBtn = $("#open-market");
    marketBtn.append(icon("market"), S.market.button);
    marketBtn.addEventListener("click", () => openSettings("market"));
    const marketTick = () => invoke("market_list", { refresh: false }).then((m) => {
      st.market = m;
      marketBtn.classList.toggle("has-update", !!(m && m.update));
      if (st.settingsOpen && st.page === "market" && !st.marketBusy && !document.querySelector(".mk-input:focus")) render();
    }).catch(() => {});
    marketTick();
    // The engine side only asks GitHub when the listing is older than its refresh time
    // (35 min without a token, 1 min with one); this just picks up each new listing.
    setInterval(marketTick, 60 * 1000);
    // PortWatch news on the home screen: the engine side asks at most every 10 minutes.
    const newsTick = () => invoke("portwatch_news", { refresh: false }).then((f) => {
      const changed = JSON.stringify(f && f.items) !== JSON.stringify(st.news && st.news.items);
      st.news = f;
      if (changed && !st.settingsOpen) render();
    }).catch(() => {});
    newsTick();
    setInterval(newsTick, 5 * 60 * 1000);
    const chip = $("#player-chip");
    if (chip) chip.addEventListener("click", () => (players.current() ? openSettings("profile") : profileDialog()));
    renderPlayerChip();
    const openBtn = $("#open-settings");
    openBtn.append(icon("gear"), S.home.settings);
    openBtn.addEventListener("click", () => openSettings("graphics"));
    const closeBtn = $("#close-settings");
    closeBtn.append(icon("back"), S.settings.back);
    closeBtn.addEventListener("click", closeSettings);
    $("#resume-game-btn").addEventListener("click", () => invoke("resume_game"));
    const shotBtn = $("#ingame-shot-btn");
    if (shotBtn) { shotBtn.textContent = S.captures.takeShort; shotBtn.addEventListener("click", takeScreenshot); }
    $("#ingame-restart-btn").addEventListener("click", () => promptRestartIfRunning());
    $("#settings-title").textContent = S.settings.title;

    const nav = $("#nav");
    const GROUPS = [["game", ["easy", "graphics", "controls", "trainer", "multiplayer", "bench", "help", "changelog"]], ["library", ["profile", "portwatch", "market", "captures", "activity"]], ["advanced", ["community", "engine", "cache", "advanced"]]];
    for (const [group, pages] of GROUPS) {
      nav.append(h("div", { class: "nav-group" }, S.navGroups[group]));
      for (const page of pages) {
        if (!PAGES[page]) continue;
        const badge = page === "controls" ? h("span", { class: "badge live-pill nav-badge" }, "Live") : null;
        nav.append(h("button", { class: "nav-item", "data-page": page, "data-sfx": "page", onclick: () => go(page) }, icon(page), S.nav[page], badge));
      }
    }
    $("#set-foot").append(
      h("button", { class: "btn primary", onclick: optimise }, icon("spark"), S.best.optimise),
      tip(S.best.optimiseTip),
    );
    $("#mute").addEventListener("click", () => {
      if (st.sessionMute) st.sessionMute = false;
      else st.profile.muted = !st.profile.muted;
      sound.setLevel(); renderAudio(); changed(false, false);
    });
    $("#volume").addEventListener("input", (e) => {
      st.profile.music_volume = Number(e.target.value);
      e.target.style.setProperty("--fill", e.target.value + "%");
      sound.setLevel(); changed(false, false);
    });

    try {
      st.start = await invoke("get_start");
      st.profile = st.start.profile;
      st.victory = st.start.victory;
      st.dlssAvailable = st.start.dlss_available;
      st.gdkx = st.start.gdkx || st.gdkx;
      st.paths = st.start.paths;
      st.hotkey = st.start.hotkey || st.hotkey;
    } catch (e) {
      $("#home").replaceChildren(notice("bad", errText(e)));
      return;
    }

    // OdysseyVI 1.1.3B52: the multiplayer name is the profile's (saved now if it wasn't).
    if (syncMpName()) saveNow(false).catch(() => {});

    sound.init();
    renderAudio();
    render();
    sound.play();

    invoke("get_system").then((s) => { st.system = s; render(); }).catch(() => {});
    poll();
    // OdysseyVI 1.1.0B6: the betas before it could set our upscaler to Always or 720p without
    // DLSS (Tune for this PC, auto-tune, frame generation), which skips the game's smoothing and
    // looks grainy. Once: back to the clean settings.
    if (store.get("grainFixed") !== "1") {
      store.set("grainFixed", "1");
      const p = st.profile;
      let fixed = false;
      if (p.own_upscaler === "always") { p.own_upscaler = "fallback"; fixed = true; }
      if (p.dlss === "off" && (p.output_resolution === "1280x720" || p.output_resolution === "1664x936")) { p.output_resolution = "1920x1080"; fixed = true; }
      if (fixed) { changed(true, true); toast(S.lowend.grainFixed); }
    }
    if (store.get("onboarded") !== "1" || !st.profile.game_exe) onboarding();
    else if (players.list().length === 0) profileDialog();
    autoPrepare();
    checkUpdates(false);
    // OdysseyVI 1.1.1B12: a new release is looked for once a minute (the releases feed, no
    // API limit). Each new version is announced once: in a dialog, or after the game closes
    // if it is running; "Later" waits for the next version, "Skip" as before.
    const announced = new Set();
    setInterval(async () => {
      let tag = null;
      try { tag = await invoke("update_poll"); } catch { return; }
      if (!tag || announced.has(tag) || store.get("skipVersion") === tag) return;
      if (isGameRunning() || document.getElementById("onboard") || !document.getElementById("modal").classList.contains("hidden")) return;
      announced.add(tag);
      sound.sfx && sound.sfx("success");
      await checkUpdates(false);
    }, 60_000);
    // For the controller (below): Play and Back.
    window.__odyssey = {
      play: () => { if (!isGameRunning() && !st.settingsOpen) startFlow(false); },
      back: () => {
        if (document.getElementById("onboard")) return;
        if (!document.getElementById("modal").classList.contains("hidden") && modalCancel) { modalCancel(); return; }
        if (st.settingsOpen) closeSettings();
      },
      busy: () => isGameRunning(),
    };
    const fromLine = await takeLaunch();
    if (!fromLine) offerBest();

    window.__TAURI__.event.listen("launch", () => takeLaunch());
    window.__TAURI__.event.listen("ingame-overlay", (ev) => {
      const open = !!(ev.payload && ev.payload.open);
      st.ingameOverlay = open;
      if (open) {
        // Open straight into live Controls when pulled up from inside the game!
        openSettings("controls");
      }
      updateIngameBar();
      render();
    });
  }

  init();
})();

// OdysseyVI: the background picture. Your own (Change background, saved as
// %LOCALAPPDATA%\\OdysseyVI\\background.*) or the built-in sunset.
(() => {
  const inv = (c, a) => window.__TAURI__.core.invoke(c, a);
  const DEFAULT = "assets/default-bg.jpg";
  const show = (url) => {
    const bg = document.querySelector(".bg"); if (!bg) return;
    let ph = bg.querySelector(".bg-photo");
    if (!ph) { ph = document.createElement("div"); ph.className = "bg-photo"; bg.prepend(ph); }
    ph.style.backgroundImage = `url("${url || DEFAULT}")`;
    document.body.classList.add("has-photo");
    bar.querySelector('[data-a="clear"]').hidden = !url;
  };
  const T = (window.STR && window.STR.home && window.STR.home.side) || {};
  const bar = document.createElement("div"); bar.className = "bg-pick";
  bar.innerHTML = '<button type="button" data-a="pick"></button><button type="button" data-a="clear"></button>';
  bar.querySelector('[data-a="pick"]').textContent = "🖼  " + (T.bgChoose || "Change background");
  bar.querySelector('[data-a="clear"]').textContent = T.bgDefault || "Default background";
  bar.addEventListener("click", async (e) => {
    const a = e.target.closest("button")?.dataset.a;
    try {
      if (a === "pick") { const u = await inv("pick_background"); if (u) show(u); }
      if (a === "clear") { await inv("clear_background"); show(null); }
    } catch (err) { console.warn(err); }
  });
  const start = () => {
    document.body.appendChild(bar);
    show(null);
    inv("get_background").then((u) => { if (u) show(u); }).catch(() => {});
  };
  document.readyState === "loading" ? document.addEventListener("DOMContentLoaded", start) : start();
})();

// OdysseyVI 1.0.1: use the launcher with a controller. D-pad or left stick moves
// between buttons, A presses, B goes back, Start (Menu) plays, LB/RB scroll.
// It stays out of the way while the game runs (the game has the controller then).
(() => {
  const FOCUSABLE = 'button:not([disabled]), [role="button"], input, select, summary, a[href], [tabindex]:not([tabindex="-1"])';
  const visible = (el) => {
    const r = el.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) return false;
    const st = getComputedStyle(el);
    return st.visibility !== "hidden" && st.display !== "none" && r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth;
  };
  const scope = () => document.getElementById("onboard")
    || (!document.getElementById("modal").classList.contains("hidden") && document.getElementById("modal"))
    || (!document.getElementById("settings").classList.contains("hidden") && document.getElementById("settings"))
    || document.body;
  function move(dx, dy) {
    document.body.classList.add("pad-nav");
    const items = [...scope().querySelectorAll(FOCUSABLE)].filter(visible);
    if (!items.length) return;
    const cur = document.activeElement && items.includes(document.activeElement) ? document.activeElement : null;
    if (!cur) { (document.querySelector(".play-row .start") || items[0]).focus(); return; }
    const a = cur.getBoundingClientRect();
    const ax = a.left + a.width / 2, ay = a.top + a.height / 2;
    let best = null, bestScore = Infinity;
    for (const el of items) {
      if (el === cur) continue;
      const b = el.getBoundingClientRect();
      const bx = b.left + b.width / 2, by = b.top + b.height / 2;
      const along = (bx - ax) * dx + (by - ay) * dy;
      if (along <= 4) continue;
      const across = Math.abs((bx - ax) * dy) + Math.abs((by - ay) * dx);
      const score = along + across * 2.2;
      if (score < bestScore) { bestScore = score; best = el; }
    }
    if (best) { best.focus(); best.scrollIntoView({ block: "nearest", inline: "nearest" }); }
  }
  const held = {};
  const pressed = (pad, i) => !!(pad.buttons[i] && pad.buttons[i].pressed);
  let repeatAt = 0;
  function tick(t) {
    const pads = navigator.getGamepads ? [...navigator.getGamepads()].filter(Boolean) : [];
    const o = window.__odyssey;
    if (pads.length && document.hasFocus() && !(o && o.busy())) {
      const pad = pads[0];
      const ax = pad.axes[0] || 0, ay = pad.axes[1] || 0;
      const dir = pressed(pad, 12) || ay < -0.6 ? [0, -1] : pressed(pad, 13) || ay > 0.6 ? [0, 1] : pressed(pad, 14) || ax < -0.6 ? [-1, 0] : pressed(pad, 15) || ax > 0.6 ? [1, 0] : null;
      if (dir) {
        if (!held.dir || t >= repeatAt) { move(dir[0], dir[1]); repeatAt = t + (held.dir ? 140 : 380); }
        held.dir = true;
      } else held.dir = false;
      const edge = (i, fn) => { const p = pressed(pad, i); if (p && !held[i]) fn(); held[i] = p; };
      edge(0, () => { const el = document.activeElement; if (el && el !== document.body) el.click(); else move(0, 1); });
      edge(1, () => o && o.back());
      edge(9, () => o && o.play());
      edge(4, () => scope().querySelector(".set-main, .home")?.scrollBy({ top: -300, behavior: "smooth" }));
      edge(5, () => scope().querySelector(".set-main, .home")?.scrollBy({ top: 300, behavior: "smooth" }));
    }
    requestAnimationFrame(tick);
  }
  addEventListener("mousemove", () => document.body.classList.remove("pad-nav"), { passive: true });
  requestAnimationFrame(tick);
})();
