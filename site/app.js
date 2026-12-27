/* ControllVibes — catalogue, studio de packs custom et génération .mechpack (100 % navigateur). */

(function () {
  "use strict";

  const DATA = window.MVPS5_DATA || { packs: [], app: {}, defaultBindings: {} };
  const PACKS = DATA.packs || [];
  const packById = {};
  PACKS.forEach((p) => { packById[p.id] = p; });

  const GROUPS = ["keys", "space", "enter", "mouse"];
  const GROUP_LONG = { keys: "Touches (aléatoire)", space: "Espace", enter: "Entrée", mouse: "Clic souris" };
  const GROUP_SHORT = { keys: "Touches", space: "Espace", enter: "Entrée", mouse: "Souris" };
  const PACK_DOT = {
    "wob-rainy75-pro": "#c08a3e",
    "aula-f75-max": "#5c6b3a",
    "aula-f75": "#6f7d4e",
    "aula-f75-reaper": "#5c6b3a",
    "hyperx-alloy-mx-blue": "#4d6b8a",
    "keychron-q3": "#b0532c",
    "orange-deluxe": "#c46a2e",
    "wooting-60he-v2": "#4d6b8a",
    "wooting-60he-lekker-l60": "#3f5f7e",
    "gravastar-v60-pro": "#7a5140",
    "creamy-keyboard": "#b98a3e",
    "leobog-hi75": "#8a6f4a",
    "epomaker-creamy-jade": "#6b8a7a",
    "zoom-tkl-morandi": "#7a6a8a",
    "mchose-k99": "#4a5a4a",
    "rainy75-violet": "#6b4f7a",
    "apex-pro-tkl": "#b98a3e",
    "classic": "#b0532c",
    "cherrymx-black-abs": "#2b2622",
    "cherrymx-black-pbt": "#3a332d",
    "cherrymx-blue-abs": "#4d6b8a",
    "cherrymx-blue-pbt": "#3f5f7e",
    "cherrymx-brown-abs": "#7a5140",
    "cherrymx-brown-pbt": "#6a4536",
    "cherrymx-red-abs": "#b0532c",
    "eg-crystal-purple": "#7a5a8a",
    "eg-oreo": "#4a4038",
    "eg-oreo-classic": "#6b5a4a",
    "topre-purple-hybrid-pbt": "#6b5a7a",
  };

  const $ = (sel, root) => (root || document).querySelector(sel);
  const $$ = (sel, root) => Array.from((root || document).querySelectorAll(sel));

  function esc(value) {
    return String(value == null ? "" : value)
      .replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;").replace(/'/g, "&#39;");
  }

  function b64ToBytes(b64) {
    const bin = atob(b64);
    const arr = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) arr[i] = bin.charCodeAt(i);
    return arr;
  }

  function humanSize(bytes) {
    const kb = bytes / 1024;
    if (kb < 1024) return Math.round(kb) + " Ko";
    return (kb / 1024).toFixed(1).replace(".", ",") + " Mo";
  }

  function slugify(text) {
    const s = String(text || "").toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "")
      .replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 40);
    return s || "mon-pack";
  }

  /* ------------------------------------------------------------------ header */

  const header = $(".site-header");
  function onScroll() { if (header) header.classList.toggle("scrolled", window.scrollY > 8); }
  window.addEventListener("scroll", onScroll, { passive: true });
  onScroll();

  let audioCtx = null;
  function getAudioCtx() {
    if (!audioCtx) {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (AC) { try { audioCtx = new AC(); } catch (e) { audioCtx = null; } }
    }
    if (audioCtx && audioCtx.state === "suspended") audioCtx.resume().catch(() => {});
    return audioCtx;
  }

  function playUrl(url) {
    try {
      const a = new Audio(url);
      a.play().catch(() => {});
      return a;
    } catch (e) { return null; }
  }

  /* ------------------------------------------------------------------ catalogue */

  let activeFilter = "Tous";
  let preview = null;

  function families() {
    const order = ["Communauté", "HMX", "APEX", "Cherry MX", "Topre", "EG", "Mechvibes"];
    const present = Array.from(new Set(PACKS.map((p) => p.family || "Autre")));
    const sorted = order.filter((f) => present.includes(f)).concat(present.filter((f) => !order.includes(f)));
    return ["Tous"].concat(sorted);
  }

  function renderFilters() {
    const host = $("#pack-filters");
    if (!host) return;
    host.innerHTML = families().map((f) =>
      `<button type="button" class="filter-btn${f === activeFilter ? " active" : ""}" data-filter="${esc(f)}" role="tab" aria-selected="${f === activeFilter}">${esc(f)}</button>`
    ).join("");
  }

  function renderPackList() {
    const host = $("#pack-list");
    if (!host) return;
    const rows = PACKS.filter((p) => activeFilter === "Tous" || (p.family || "Autre") === activeFilter);
    host.innerHTML = rows.map((p) => {
      const num = String(PACKS.indexOf(p) + 1).padStart(2, "0");
      const tags = [p.family, p.switch, p.caps && p.caps !== "—" ? p.caps : ""].filter(Boolean)
        .map((t) => `<span>${esc(t)}</span>`).join("");
      const dot = PACK_DOT[p.id] || "#5c6b3a";
      return `<li class="pack-row" data-pack="${esc(p.id)}">
        <span class="pack-num">${num}</span>
        <span class="pack-dot" style="--dot:${dot}"></span>
        <div class="pack-title">
          <h3>${esc(p.name)}</h3>
          <div class="pack-tags">${tags}</div>
        </div>
        <p class="pack-desc">${esc(p.desc)}</p>
        <div class="pack-actions">
          <button type="button" class="listen-btn" data-listen="${esc(p.id)}" aria-label="Écouter un extrait de ${esc(p.name)}">
            <span class="eq" aria-hidden="true"><i></i><i></i><i></i><i></i></span>
            <span class="listen-label">Écouter</span>
          </button>
          <a class="dl-link" href="${esc(p.download)}" download>Télécharger ↓<small>${esc(p.downloadSize)} · .mechpack</small></a>
        </div>
      </li>`;
    }).join("");
    if (!rows.length) {
      host.innerHTML = `<li class="pack-row"><p class="pack-desc">Aucun pack dans cette famille.</p></li>`;
    }
  }

  function stopPreview() {
    if (!preview) return;
    preview.timers.forEach((t) => clearTimeout(t));
    if (preview.audio) { try { preview.audio.pause(); } catch (e) { /* ignore */ } }
    const row = document.querySelector(`.pack-row[data-pack="${preview.id}"]`);
    if (row) {
      row.classList.remove("playing");
      const lbl = row.querySelector(".listen-label");
      if (lbl) lbl.textContent = "Écouter";
    }
    preview = null;
  }

  function previewPack(id) {
    if (preview && preview.id === id) { stopPreview(); return; }
    stopPreview();
    const p = packById[id];
    if (!p || !p.studio) return;
    const s = p.studio;
    const keys = (s.keys && s.keys.press) || [];
    if (!keys.length) return;
    const shuffled = keys.slice().sort(() => Math.random() - 0.5);
    const k = (i) => shuffled[i % shuffled.length];
    const special = (group) => {
      const g = s[group];
      return g && g.press && g.press.length ? g.press[0] : null;
    };
    const seq = [k(0), k(1), k(2), special("space") || k(3), k(4), k(5), special("enter") || k(6)];
    if (special("mouse")) seq.push(special("mouse"));

    const row = document.querySelector(`.pack-row[data-pack="${id}"]`);
    if (row) {
      row.classList.add("playing");
      const lbl = row.querySelector(".listen-label");
      if (lbl) lbl.textContent = "Lecture…";
    }
    preview = { id, timers: [], audio: null };
    seq.forEach((b64, index) => {
      const t = setTimeout(() => {
        if (!preview || preview.id !== id) return;
        const a = playUrl("data:audio/wav;base64," + b64);
        preview.audio = a;
        if (index === seq.length - 1) {
          const end = setTimeout(() => { if (preview && preview.id === id) stopPreview(); }, 480);
          preview.timers.push(end);
        }
      }, index * 215);
      preview.timers.push(t);
    });
  }

  function initCatalog() {
    renderFilters();
    renderPackList();
    const filters = $("#pack-filters");
    if (filters) {
      filters.addEventListener("click", (event) => {
        const btn = event.target.closest("[data-filter]");
        if (!btn) return;
        activeFilter = btn.dataset.filter;
        stopPreview();
        renderFilters();
        renderPackList();
      });
    }
    const list = $("#pack-list");
    if (list) {
      list.addEventListener("click", (event) => {
        const btn = event.target.closest("[data-listen]");
        if (btn) previewPack(btn.dataset.listen);
      });
    }
  }

  /* ------------------------------------------------------------------ studio */

  const BRANDS = [
    { id: "ps", label: "PlayStation" },
    { id: "xbox", label: "Xbox" },
    { id: "switch", label: "Switch" },
    { id: "generic", label: "Générique" },
  ];

  const BUTTONS = [
    { id: "cross", glyphs: { ps: "✕", xbox: "A", switch: "B", generic: "1" }, names: { ps: "Croix", xbox: "Bas", switch: "Bas", generic: "Bouton 1" } },
    { id: "circle", glyphs: { ps: "○", xbox: "B", switch: "A", generic: "2" }, names: { ps: "Cercle", xbox: "Droite", switch: "Droite", generic: "Bouton 2" } },
    { id: "square", glyphs: { ps: "□", xbox: "X", switch: "Y", generic: "3" }, names: { ps: "Carré", xbox: "Gauche", switch: "Gauche", generic: "Bouton 3" } },
    { id: "triangle", glyphs: { ps: "△", xbox: "Y", switch: "X", generic: "4" }, names: { ps: "Triangle", xbox: "Haut", switch: "Haut", generic: "Bouton 4" } },
    { id: "l1", glyphs: { all: "L1" }, names: { ps: "L1", xbox: "LB", switch: "L", generic: "L1" } },
    { id: "r1", glyphs: { all: "R1" }, names: { ps: "R1", xbox: "RB", switch: "R", generic: "R1" } },
    { id: "l2", glyphs: { all: "L2" }, names: { ps: "L2", xbox: "LT", switch: "ZL", generic: "L2" } },
    { id: "r2", glyphs: { all: "R2" }, names: { ps: "R2", xbox: "RT", switch: "ZR", generic: "R2" } },
    { id: "l3", glyphs: { all: "L3" }, names: { all: "L3" } },
    { id: "r3", glyphs: { all: "R3" }, names: { all: "R3" } },
    { id: "dpad_up", glyphs: { all: "↑" }, names: { all: "Croix haut" } },
    { id: "dpad_down", glyphs: { all: "↓" }, names: { all: "Croix bas" } },
    { id: "dpad_left", glyphs: { all: "←" }, names: { all: "Croix gauche" } },
    { id: "dpad_right", glyphs: { all: "→" }, names: { all: "Croix droite" } },
    { id: "create", glyphs: { all: "⧉" }, names: { ps: "Create", xbox: "View", switch: "−", generic: "Select" } },
    { id: "options", glyphs: { all: "≡" }, names: { ps: "Options", xbox: "Menu", switch: "+", generic: "Start" } },
    { id: "ps", glyphs: { all: "PS" }, names: { ps: "PS", xbox: "Guide", switch: "Home", generic: "Guide" } },
    { id: "touchpad", glyphs: { ps: "▭", xbox: "▣", switch: "◉", generic: "＋" }, names: { ps: "Touchpad", xbox: "Share", switch: "Capture", generic: "Extra" } },
    { id: "mute", glyphs: { all: "M" }, names: { all: "Mute" } },
  ];

  const BUTTON_BY_ID = {};
  BUTTONS.forEach((b) => { BUTTON_BY_ID[b.id] = b; });

  function glyphFor(button, brand) {
    return button.glyphs[brand] || button.glyphs.all || button.glyphs.ps;
  }
  function nameFor(button, brand) {
    return button.names[brand] || button.names.all || button.names.ps;
  }

  function emptyGroups() {
    return { keys: { press: [], release: [] }, space: { press: [], release: [] }, enter: { press: [], release: [] }, mouse: { press: [], release: [] } };
  }

  const studio = {
    baseId: null,
    brand: "ps",
    activeGroup: "keys",
    clipSeq: 0,
    uploadTag: "press",
    groups: emptyGroups(),
    bindings: Object.assign({}, DATA.defaultBindings || {}),
  };

  function groupSize(group) {
    const g = studio.groups[group];
    return g ? g.press.length + g.release.length : 0;
  }

  function findClip(id) {
    for (const group of GROUPS) {
      for (const tag of ["press", "release"]) {
        const idx = studio.groups[group][tag].findIndex((c) => c.id === id);
        if (idx !== -1) return { group, tag, index: idx, clip: studio.groups[group][tag][idx] };
      }
    }
    return null;
  }

  function clipBytes(clip) {
    if (clip.bytes) return clip.bytes;
    if (clip.url && clip.url.indexOf("data:") === 0) {
      clip.bytes = b64ToBytes(clip.url.split(",")[1]);
      return clip.bytes;
    }
    return new Uint8Array(0);
  }

  function clipsFromBasePack(pack) {
    const groups = emptyGroups();
    GROUPS.forEach((group) => {
      const spec = pack.studio && pack.studio[group];
      if (!spec) return;
      (spec.press || []).forEach((b64, i) => {
        groups[group].press.push({
          id: ++studio.clipSeq,
          name: `${GROUP_SHORT[group]} ${String(i + 1).padStart(2, "0")}`,
          tag: "press",
          url: "data:audio/wav;base64," + b64,
          bytes: null,
        });
      });
      (spec.release || []).forEach((b64, i) => {
        groups[group].release.push({
          id: ++studio.clipSeq,
          name: `${GROUP_SHORT[group]} relâch. ${String(i + 1).padStart(2, "0")}`,
          tag: "release",
          url: "data:audio/wav;base64," + b64,
          bytes: null,
        });
      });
    });
    return groups;
  }

  function totalClipsInBase(pack) {
    let n = 0;
    GROUPS.forEach((g) => {
      const spec = pack.studio && pack.studio[g];
      if (!spec) return;
      n += (spec.press || []).length + (spec.release || []).length;
    });
    return n;
  }

  function loadBase(packId) {
    studio.baseId = packId || null;
    const nameInput = $("#pack-name");
    if (packId && packById[packId]) {
      const pack = packById[packId];
      studio.groups = clipsFromBasePack(pack);
      studio.bindings = Object.assign({}, DATA.defaultBindings || {});
      if (nameInput) nameInput.value = `${pack.name} — custom`.slice(0, 48);
    } else {
      studio.groups = emptyGroups();
      studio.bindings = Object.assign({}, DATA.defaultBindings || {});
      if (nameInput) nameInput.value = "Mon pack";
    }
    clearGenStatus();
    renderStudio();
  }

  function renderBase() {
    const blank = $("#base-blank");
    const select = $("#base-select");
    const hint = $("#base-hint");
    if (blank) blank.classList.toggle("active", !studio.baseId);
    if (select) select.value = studio.baseId || "";
    if (hint) {
      if (studio.baseId && packById[studio.baseId]) {
        const pack = packById[studio.baseId];
        hint.textContent = `Base : ${pack.name} — ${totalClipsInBase(pack)} sons chargés (appuis et relâchements). Tu peux en supprimer ou en ajouter d'autres.`;
      } else {
        hint.textContent = "Vierge : ajoute tes propres sons à l'étape B. Choisir un pack charge ses touches, espace, entrée et clic souris.";
      }
    }
  }

  function renderGroupTabs() {
    const host = $("#group-tabs");
    if (!host) return;
    host.innerHTML = GROUPS.map((g) => {
      const n = groupSize(g);
      return `<button type="button" class="gtab${g === studio.activeGroup ? " active" : ""}" data-group="${g}" role="tab" aria-selected="${g === studio.activeGroup}">${GROUP_SHORT[g]} <span class="count">${n}</span></button>`;
    }).join("");
  }

  const GROUP_HINTS = {
    keys: "Toutes les touches de ce groupe sont piochées au hasard à chaque appui : boutons ✕ ○ □ △, L1/R1, croix directionnelle et Create (selon le mapping).",
    space: "Joué par les gâchettes L2 / R2 et le Touchpad (selon le mapping).",
    enter: "Joué par Options et PS (selon le mapping).",
    mouse: "Joué par L3, R3 et Mute (selon le mapping).",
  };

  function renderClips() {
    const host = $("#clip-list");
    const hint = $("#group-hint");
    if (!host) return;
    const group = studio.activeGroup;
    if (hint) {
      hint.textContent = GROUP_HINTS[group] + " Les relâchements (pointillés) sont optionnels : ils sonnent quand le bouton remonte.";
    }
    const clips = studio.groups[group].press.concat(studio.groups[group].release);
    if (!clips.length) {
      host.innerHTML = `<li class="empty"><span class="empty-hint">Aucun son pour ${esc(GROUP_LONG[group])} pour l'instant — ajoute des fichiers ou charge une base.</span></li>`;
      return;
    }
    host.innerHTML = clips.map((clip) =>
      `<li><span class="clip-chip ${clip.tag === "release" ? "release" : ""}">
        <button type="button" class="clip-play" data-play="${clip.id}" aria-label="Écouter ${esc(clip.name)}">▶</button>
        <span class="clip-name">${esc(clip.name)}</span>
        <span class="clip-tag">${clip.tag === "release" ? "relâch." : "appui"}</span>
        <button type="button" class="clip-del" data-del="${clip.id}" aria-label="Supprimer ${esc(clip.name)}">×</button>
      </span></li>`
    ).join("");
  }

  function renderBrandTabs() {
    const host = $("#brand-tabs");
    if (!host) return;
    host.innerHTML = BRANDS.map((b) =>
      `<button type="button" class="seg-btn${b.id === studio.brand ? " active" : ""}" data-brand="${b.id}" role="tab" aria-selected="${b.id === studio.brand}">${esc(b.label)}</button>`
    ).join("");
  }

  function renderMapping() {
    const host = $("#mapping-grid");
    if (!host) return;
    const options = [["keys", "Touches"], ["space", "Espace"], ["enter", "Entrée"], ["mouse", "Souris"], ["", "Muet"]];
    host.innerHTML = BUTTONS.map((b) => {
      const bound = studio.bindings[b.id] || "";
      const canPlay = bound && groupSize(bound) > 0;
      const opts = options.map(([value, label]) =>
        `<option value="${value}"${value === bound ? " selected" : ""}>${label}</option>`).join("");
      return `<div class="map-row${bound ? "" : " is-muted"}" data-row="${b.id}">
        <span class="map-glyph">${esc(glyphFor(b, studio.brand))}</span>
        <span class="map-name">${esc(nameFor(b, studio.brand))}</span>
        <select data-bind="${b.id}" aria-label="Son pour ${esc(nameFor(b, studio.brand))}">${opts}</select>
        <button type="button" class="map-play" data-test="${b.id}"${canPlay ? "" : " disabled"} aria-label="Écouter ${esc(nameFor(b, studio.brand))}">▶</button>
      </div>`;
    }).join("");
  }

  function renderSummary() {
    const host = $("#gen-summary");
    if (!host) return;
    let clips = 0;
    let bytes = 0;
    GROUPS.forEach((g) => {
      ["press", "release"].forEach((tag) => {
        studio.groups[g][tag].forEach((clip) => {
          clips++;
          bytes += clip.bytes ? clip.bytes.length : Math.max(0, Math.round((clip.url.length - 22) * 0.75));
        });
      });
    });
    const mapped = BUTTONS.filter((b) => studio.bindings[b.id]).length;
    const estimate = bytes + 900 + clips * 160;
    host.innerHTML = `<div><small>Sons</small>${clips}</div>
      <div><small>Boutons actifs</small>${mapped} / ${BUTTONS.length}</div>
      <div><small>Taille estimée</small>${clips ? "~" + humanSize(estimate) : "—"}</div>`;
  }

  function renderStudio() {
    renderBase();
    renderGroupTabs();
    renderClips();
    renderBrandTabs();
    renderMapping();
    renderSummary();
  }

  function clearGenStatus() {
    const status = $("#gen-status");
    if (status) { status.textContent = ""; status.className = "gen-status"; }
  }

  /* ---------- upload & conversion audio ---------- */

  function wavBytesFromPcm(pcm, rate) {
    const dataSize = pcm.length * 2;
    const buf = new ArrayBuffer(44 + dataSize);
    const dv = new DataView(buf);
    const writeStr = (off, s) => { for (let i = 0; i < s.length; i++) dv.setUint8(off + i, s.charCodeAt(i)); };
    writeStr(0, "RIFF"); dv.setUint32(4, 36 + dataSize, true); writeStr(8, "WAVE");
    writeStr(12, "fmt "); dv.setUint32(16, 16, true); dv.setUint16(20, 1, true); dv.setUint16(22, 1, true);
    dv.setUint32(24, rate, true); dv.setUint32(28, rate * 2, true); dv.setUint16(32, 2, true); dv.setUint16(34, 16, true);
    writeStr(36, "data"); dv.setUint32(40, dataSize, true);
    new Int16Array(buf, 44, pcm.length).set(pcm);
    return new Uint8Array(buf);
  }

  async function decodeAudioFile(file) {
    const ctx = getAudioCtx();
    if (!ctx) throw new Error("AudioContext indisponible");
    const raw = await file.arrayBuffer();
    const audioBuf = await new Promise((resolve, reject) => {
      const maybe = ctx.decodeAudioData(raw, resolve, reject);
      if (maybe && typeof maybe.then === "function") maybe.then(resolve, reject);
    });
    const sr = audioBuf.sampleRate;
    const maxFrames = Math.min(audioBuf.length, Math.floor(sr * 2.0));
    const channels = audioBuf.numberOfChannels;
    const mono = new Float32Array(maxFrames);
    for (let c = 0; c < channels; c++) {
      const data = audioBuf.getChannelData(c);
      for (let i = 0; i < maxFrames; i++) mono[i] += data[i] / channels;
    }
    const fade = Math.min(maxFrames, Math.floor(sr * 0.006));
    for (let i = 0; i < fade; i++) mono[maxFrames - 1 - i] *= i / fade;
    const outRate = 44100;
    const outLen = Math.max(1, Math.round(maxFrames * outRate / sr));
    const pcm = new Int16Array(outLen);
    for (let i = 0; i < outLen; i++) {
      const x = (i * sr) / outRate;
      const i0 = Math.floor(x);
      const i1 = Math.min(maxFrames - 1, i0 + 1);
      const f = x - i0;
      let s = (mono[i0] || 0) * (1 - f) + (mono[i1] || 0) * f;
      s = Math.max(-1, Math.min(1, s));
      pcm[i] = s < 0 ? Math.round(s * 0x8000) : Math.round(s * 0x7FFF);
    }
    const bytes = wavBytesFromPcm(pcm, outRate);
    return { bytes, url: URL.createObjectURL(new Blob([bytes], { type: "audio/wav" })), duration: maxFrames / sr };
  }

  /* ---------- zip (store) ---------- */

  let CRC_TABLE = null;
  function crc32(bytes) {
    if (!CRC_TABLE) {
      CRC_TABLE = new Uint32Array(256);
      for (let n = 0; n < 256; n++) {
        let c = n;
        for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1;
        CRC_TABLE[n] = c >>> 0;
      }
    }
    let crc = 0xFFFFFFFF;
    for (let i = 0; i < bytes.length; i++) crc = CRC_TABLE[(crc ^ bytes[i]) & 0xFF] ^ (crc >>> 8);
    return (crc ^ 0xFFFFFFFF) >>> 0;
  }

  function makeZip(files) {
    const enc = new TextEncoder();
    const now = new Date();
    const dosTime = ((now.getHours() & 31) << 11) | ((now.getMinutes() & 63) << 5) | ((now.getSeconds() >> 1) & 31);
    const dosDate = (((now.getFullYear() - 1980) & 127) << 9) | (((now.getMonth() + 1) & 15) << 5) | (now.getDate() & 31);
    const parts = [];
    const central = [];
    let offset = 0;
    files.forEach((file) => {
      const nameBytes = enc.encode(file.name);
      const data = file.bytes;
      const crc = crc32(data);
      const local = new Uint8Array(30 + nameBytes.length);
      const lv = new DataView(local.buffer);
      lv.setUint32(0, 0x04034b50, true); lv.setUint16(4, 20, true); lv.setUint16(6, 0x0800, true); lv.setUint16(8, 0, true);
      lv.setUint16(10, dosTime, true); lv.setUint16(12, dosDate, true); lv.setUint32(14, crc, true);
      lv.setUint32(18, data.length, true); lv.setUint32(22, data.length, true);
      lv.setUint16(26, nameBytes.length, true); lv.setUint16(28, 0, true);
      local.set(nameBytes, 30);
      parts.push(local, data);
      const cd = new Uint8Array(46 + nameBytes.length);
      const cv = new DataView(cd.buffer);
      cv.setUint32(0, 0x02014b50, true); cv.setUint16(4, 20, true); cv.setUint16(6, 20, true); cv.setUint16(8, 0x0800, true);
      cv.setUint16(10, 0, true); cv.setUint16(12, dosTime, true); cv.setUint16(14, dosDate, true); cv.setUint32(16, crc, true);
      cv.setUint32(20, data.length, true); cv.setUint32(24, data.length, true); cv.setUint16(28, nameBytes.length, true);
      cv.setUint16(30, 0, true); cv.setUint16(32, 0, true); cv.setUint16(34, 0, true); cv.setUint16(36, 0, true);
      cv.setUint32(38, 0, true); cv.setUint32(42, offset, true);
      cd.set(nameBytes, 46);
      central.push(cd);
      offset += local.length + data.length;
    });
    let cdSize = 0;
    central.forEach((c) => { cdSize += c.length; });
    const eocd = new Uint8Array(22);
    const ev = new DataView(eocd.buffer);
    ev.setUint32(0, 0x06054b50, true); ev.setUint16(4, 0, true); ev.setUint16(6, 0, true);
    ev.setUint16(8, central.length, true); ev.setUint16(10, central.length, true);
    ev.setUint32(12, cdSize, true); ev.setUint32(16, offset, true); ev.setUint16(20, 0, true);
    return new Blob(parts.concat(central, [eocd]), { type: "application/zip" });
  }

  /* ---------- génération ---------- */

  function generatePack() {
    const status = $("#gen-status");
    if (!status) return;
    status.className = "gen-status";
    const name = (($("#pack-name") && $("#pack-name").value) || "").trim() || "Mon pack";
    const author = (($("#pack-author") && $("#pack-author").value) || "").trim() || "Anonyme";
    const totalPress = GROUPS.reduce((n, g) => n + studio.groups[g].press.length, 0);
    if (totalPress === 0) {
      status.classList.add("err");
      status.textContent = "Ajoute au moins un son d'appui (étape B) avant de générer le pack.";
      return;
    }
    const files = [];
    const packJson = {
      format: "mechvibes-ps5-pack",
      version: 1,
      id: slugify(name),
      name,
      author,
      description: "Pack custom créé dans le studio ControllVibes",
      volume: 1.0,
      bindings: {},
      groups: {},
    };
    BUTTONS.forEach((b) => {
      const g = studio.bindings[b.id];
      if (g && groupSize(g) > 0) packJson.bindings[b.id] = g;
    });
    GROUPS.forEach((group) => {
      const grp = studio.groups[group];
      if (!grp.press.length && !grp.release.length) return;
      const entry = { press: [], release: [] };
      grp.press.forEach((clip, i) => {
        const path = `sounds/${group}/press_${String(i + 1).padStart(2, "0")}.wav`;
        files.push({ name: path, bytes: clipBytes(clip) });
        entry.press.push(path);
      });
      grp.release.forEach((clip, i) => {
        const path = `sounds/${group}/release_${String(i + 1).padStart(2, "0")}.wav`;
        files.push({ name: path, bytes: clipBytes(clip) });
        entry.release.push(path);
      });
      packJson.groups[group] = entry;
    });
    files.unshift({ name: "pack.json", bytes: new TextEncoder().encode(JSON.stringify(packJson, null, 2) + "\n") });
    const zipBlob = makeZip(files);
    const filename = packJson.id + ".mechpack";
    const url = URL.createObjectURL(zipBlob);
    const link = document.createElement("a");
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    link.remove();
    setTimeout(() => URL.revokeObjectURL(url), 5000);
    status.classList.add("ok");
    status.textContent = `${filename} téléchargé (${humanSize(zipBlob.size)}). Dans l'app : « ＋ Importer un .mechpack ».`;
  }

  function initStudio() {
    const baseSelect = $("#base-select");
    if (baseSelect) {
      baseSelect.innerHTML = `<option value="">Partir d'un pack existant…</option>` +
        PACKS.map((p) => `<option value="${esc(p.id)}">${esc(p.name)}</option>`).join("");
      baseSelect.addEventListener("change", () => { loadBase(baseSelect.value || null); });
    }
    const blankBtn = $("#base-blank");
    if (blankBtn) blankBtn.addEventListener("click", () => loadBase(null));

    const groupTabs = $("#group-tabs");
    if (groupTabs) {
      groupTabs.addEventListener("click", (event) => {
        const btn = event.target.closest("[data-group]");
        if (!btn) return;
        studio.activeGroup = btn.dataset.group;
        clearGenStatus();
        renderGroupTabs();
        renderClips();
      });
    }

    const clipsHost = $("#clip-list");
    if (clipsHost) {
      clipsHost.addEventListener("click", (event) => {
        const playBtn = event.target.closest("[data-play]");
        if (playBtn) {
          const found = findClip(Number(playBtn.dataset.play));
          if (found) getAudioCtx();
          if (found) playUrl(found.clip.url);
          return;
        }
        const delBtn = event.target.closest("[data-del]");
        if (delBtn) {
          const found = findClip(Number(delBtn.dataset.del));
          if (found) {
            studio.groups[found.group][found.tag].splice(found.index, 1);
            clearGenStatus();
            renderStudio();
          }
        }
      });
    }

    const fileInput = $("#file-input");
    const uploadStatus = $("#upload-status");
    const pressBtn = $("#upload-press");
    const releaseBtn = $("#upload-release");
    if (pressBtn) pressBtn.addEventListener("click", () => {
      getAudioCtx();
      studio.uploadTag = "press";
      if (fileInput) { fileInput.value = ""; fileInput.click(); }
    });
    if (releaseBtn) releaseBtn.addEventListener("click", () => {
      getAudioCtx();
      studio.uploadTag = "release";
      if (fileInput) { fileInput.value = ""; fileInput.click(); }
    });
    if (fileInput) {
      fileInput.addEventListener("change", async () => {
        const files = Array.from(fileInput.files || []);
        if (!files.length) return;
        const tag = studio.uploadTag;
        const group = studio.activeGroup;
        if (uploadStatus) uploadStatus.textContent = `Conversion de ${files.length} fichier(s)…`;
        let ok = 0;
        let failed = 0;
        for (const file of files) {
          try {
            const res = await decodeAudioFile(file);
            studio.groups[group][tag].push({
              id: ++studio.clipSeq,
              name: file.name.replace(/\.[^.]+$/, "") || "son",
              tag,
              url: res.url,
              bytes: res.bytes,
            });
            ok++;
          } catch (err) {
            failed++;
          }
        }
        if (uploadStatus) {
          uploadStatus.textContent = failed
            ? `${ok} ajouté(s), ${failed} illisible(s)`
            : `${ok} son(s) ajouté(s) dans ${GROUP_SHORT[group]}`;
          setTimeout(() => { if (uploadStatus.textContent) uploadStatus.textContent = ""; }, 4500);
        }
        clearGenStatus();
        renderStudio();
      });
    }

    const brandTabs = $("#brand-tabs");
    if (brandTabs) {
      brandTabs.addEventListener("click", (event) => {
        const btn = event.target.closest("[data-brand]");
        if (!btn) return;
        studio.brand = btn.dataset.brand;
        renderBrandTabs();
        renderMapping();
      });
    }

    const mapping = $("#mapping-grid");
    if (mapping) {
      mapping.addEventListener("change", (event) => {
        const sel = event.target.closest("[data-bind]");
        if (!sel) return;
        if (sel.value) studio.bindings[sel.dataset.bind] = sel.value;
        else delete studio.bindings[sel.dataset.bind];
        clearGenStatus();
        renderMapping();
        renderSummary();
      });
      mapping.addEventListener("click", (event) => {
        const btn = event.target.closest("[data-test]");
        if (!btn || btn.disabled) return;
        const group = studio.bindings[btn.dataset.test];
        if (!group) return;
        const clips = studio.groups[group].press;
        if (!clips.length) return;
        const clip = clips[Math.floor(Math.random() * clips.length)];
        playUrl(clip.url);
      });
    }

    $$("[data-preset]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const preset = btn.dataset.preset;
        if (preset === "default") studio.bindings = Object.assign({}, DATA.defaultBindings || {});
        else if (preset === "all-keys") {
          studio.bindings = {};
          BUTTONS.forEach((b) => { studio.bindings[b.id] = "keys"; });
        } else if (preset === "mute") studio.bindings = {};
        clearGenStatus();
        renderMapping();
        renderSummary();
      });
    });

    const nameInput = $("#pack-name");
    const authorInput = $("#pack-author");
    if (nameInput) nameInput.addEventListener("input", clearGenStatus);
    if (authorInput) authorInput.addEventListener("input", clearGenStatus);

    const genBtn = $("#generate-btn");
    if (genBtn) genBtn.addEventListener("click", generatePack);

    loadBase(packById["eg-oreo"] ? "eg-oreo" : null);
  }

  /* ------------------------------------------------------------------ download */

  function initDownload() {
    const app = DATA.app || {};
    const meta = $("#dl-meta");
    const version = $("#dl-version");
    if (version && app.version) version.textContent = "v" + app.version;
    if (meta && app.exeSize) {
      meta.textContent = `${app.os || "Windows"} · .exe autonome · ${String(app.exeSize).replace(".", ",")} Mo`;
    }
  }

  /* ------------------------------------------------------------------ boot */

  initCatalog();
  initStudio();
  initDownload();
})();
