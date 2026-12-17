'use strict';

/*
 * Tetra — Shard Observatory client
 *
 * Static, dependency-free script. Everything is rendered with DOM APIs and
 * textContent (never innerHTML / insertAdjacentHTML), so live telemetry and
 * the local editorial files are treated as data only.
 *
 * Live data:      GET /api/status          (contract unchanged, 5 s poll)
 * Editorial data: GET data/dev-notes.json
 *                 GET data/changelog.json
 *
 * CSP notes: no inline styles, no inline scripts, no external requests.
 * SVG rings are driven through presentation attributes (stroke-dasharray /
 * stroke-opacity), which are not affected by `style-src 'self'`.
 */
(() => {
  const POLL_INTERVAL_MS = 5000;
  const WS_ENDPOINT = 'wss://tetra.falcontechnix.com/ws';
  const DATA_URLS = {
    notes: 'data/dev-notes.json',
    changelog: 'data/changelog.json',
  };
  const TAB_KEYS = ['citizens', 'npcs', 'ops', 'fallen'];
  const TONES = ['shipped', 'active', 'next', 'gap', 'warn', 'legacy', 'neutral'];
  const SVG_NS = 'http://www.w3.org/2000/svg';
  const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

  let autoPoll = true;
  let pollTimer = null;
  let freshTimer = null;
  let lastFetchOkAt = 0;
  let lastData = null;
  let activeTab = 'citizens';
  let inFlight = false;

  /* ------------------------------------------------------------------ */
  /* DOM & formatting helpers                                           */
  /* ------------------------------------------------------------------ */

  const $ = (id) => document.getElementById(id);

  function el(tag, className, text) {
    const node = document.createElement(tag);
    if (className) {
      node.className = className;
    }
    if (text !== undefined && text !== null) {
      node.textContent = String(text);
    }
    return node;
  }

  function svgEl(tag, attrs) {
    const node = document.createElementNS(SVG_NS, tag);
    Object.keys(attrs || {}).forEach((key) => node.setAttribute(key, attrs[key]));
    return node;
  }

  function clearNode(node) {
    while (node.firstChild) {
      node.removeChild(node.firstChild);
    }
  }

  function setText(idOrNode, text) {
    const node = typeof idOrNode === 'string' ? $(idOrNode) : idOrNode;
    if (node) {
      node.textContent = String(text);
    }
  }

  function num(value, fallback) {
    const n = Number(value);
    return Number.isFinite(n) ? n : fallback === undefined ? 0 : fallback;
  }

  function clamp(value, lo, hi) {
    return Math.min(hi, Math.max(lo, value));
  }

  function formatInt(value) {
    const n = Math.trunc(num(value, 0));
    const sign = n < 0 ? '-' : '';
    return sign + String(Math.abs(n)).replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  }

  function formatBytes(bytes) {
    const n = num(bytes, 0);
    if (n >= 1024 * 1024) {
      return `${(n / (1024 * 1024)).toFixed(1)} MB`;
    }
    if (n >= 1024) {
      return `${(n / 1024).toFixed(1)} KB`;
    }
    return `${n} B`;
  }

  function formatDuration(secs) {
    const s = Math.max(0, Math.floor(num(secs, 0)));
    const days = Math.floor(s / 86400);
    const hrs = Math.floor((s % 86400) / 3600);
    const mins = Math.floor((s % 3600) / 60);
    const rem = s % 60;
    if (days > 0) return `${days}d ${hrs}h`;
    if (hrs > 0) return `${hrs}h ${mins}m`;
    if (mins > 0) return `${mins}m ${rem}s`;
    return `${rem}s`;
  }

  function formatUnixDate(unixSecs) {
    const n = num(unixSecs, 0);
    if (!n) return '--';
    const d = new Date(n * 1000);
    if (Number.isNaN(d.getTime())) return '--';
    return `${d.toISOString().slice(0, 16).replace('T', ' ')} UTC`;
  }

  function formatTemp(celsius) {
    const c = num(celsius, 0);
    const shown = Math.abs(c).toFixed(1);
    if (c > 0) return `+${shown}\u00b0C`;
    if (c < 0) return `\u2212${shown}\u00b0C`;
    return `${shown}\u00b0C`;
  }

  function faceSlug(face) {
    const slug = String(face || '').toLowerCase().replace(/[^a-z0-9]+/g, '');
    return slug || 'unknown';
  }

  function acceptTone(tone) {
    return TONES.indexOf(tone) !== -1 ? tone : 'neutral';
  }

  function safeHref(value) {
    const href = String(value || '').trim();
    if (!href || /[\u0000-\u001f]/.test(href)) return '';
    if (/^https:\/\//i.test(href) || href.startsWith('/') || href.startsWith('#')) {
      return href;
    }
    return '';
  }

  function parseDateParts(dateStr) {
    const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(String(dateStr || ''));
    if (!match) return null;
    const monthIndex = Number(match[2]) - 1;
    if (monthIndex < 0 || monthIndex > 11) return null;
    return {
      year: match[1],
      day: match[3],
      month: MONTHS[monthIndex],
      label: `${match[3]} ${MONTHS[monthIndex]} ${match[1]}`,
    };
  }

  function emptyBox(title, message) {
    const box = el('div', 'empty-box');
    box.appendChild(el('div', 'empty-box-title', title));
    box.appendChild(el('div', 'empty-box-sub', message));
    return box;
  }

  function editorialError(tagName, title, message) {
    const box = el(tagName || 'div', 'editorial-error');
    box.appendChild(el('div', 'editorial-error-title', title));
    box.appendChild(el('div', 'editorial-error-body', message));
    return box;
  }

  /* ------------------------------------------------------------------ */
  /* Connection state                                                   */
  /* ------------------------------------------------------------------ */

  function setDot(node, mode) {
    if (!node) return;
    const safeMode = ['ok', 'warn', 'err', 'pending'].indexOf(mode) !== -1 ? mode : 'pending';
    node.className = `status-dot status-dot-${safeMode}`;
  }

  function setStatusState(mode, headlineText) {
    const safeMode = ['ok', 'warn', 'err', 'pending'].indexOf(mode) !== -1 ? mode : 'pending';
    const headline = $('status-headline');
    setDot($('status-dot'), safeMode);
    if (headline) {
      let cls = 'status-headline';
      if (safeMode === 'warn') cls += ' status-headline-warn';
      else if (safeMode === 'err') cls += ' status-headline-err';
      headline.className = cls;
      headline.textContent = headlineText;
    }
    setDot($('hero-dot'), safeMode);
    setText('hero-status', {
      ok: 'Live',
      warn: 'Reconnecting',
      err: 'Offline',
      pending: 'Connecting',
    }[safeMode] || 'Connecting');
  }

  function updateFreshnessLabel() {
    const out = $('status-updated');
    if (!out) return;
    if (!lastFetchOkAt) {
      out.textContent = 'Updated --';
      return;
    }
    const ageSecs = Math.max(0, Math.floor((Date.now() - lastFetchOkAt) / 1000));
    out.textContent = `Updated ${ageSecs}s ago`;
  }

  /* ------------------------------------------------------------------ */
  /* Rings, KPI cards and hero snapshot                                 */
  /* ------------------------------------------------------------------ */

  function setRing(id, percent) {
    const node = $(id);
    if (!node) return;
    const pct = clamp(num(percent, 0), 0, 100);
    node.setAttribute('stroke-dasharray', `${pct.toFixed(1)} 100`);
    node.setAttribute('stroke-opacity', pct > 0.05 ? '1' : '0');
  }

  function renderBuildBar(clientBuild) {
    const metaEl = $('build-meta');
    const shaEl = $('build-sha');
    const copyBtn = $('copy-sha-btn');
    if (!metaEl || !shaEl || !copyBtn) return;

    const sha = clientBuild && typeof clientBuild.sha256 === 'string' ? clientBuild.sha256.trim() : '';

    if (!clientBuild) {
      metaEl.textContent = 'Windows x64 binary check pending';
      shaEl.textContent = 'SHA-256 unavailable';
      copyBtn.disabled = true;
      copyBtn.dataset.sha = '';
      return;
    }

    metaEl.textContent = `${clientBuild.filename || 'Tetra.exe'} (${formatBytes(clientBuild.size_bytes)}) \u00b7 Built ${formatUnixDate(clientBuild.updated_at_unix)}`;

    if (!sha) {
      shaEl.textContent = 'SHA-256 unavailable';
      copyBtn.disabled = true;
      copyBtn.dataset.sha = '';
      return;
    }

    shaEl.textContent = `SHA-256: ${sha}`;
    copyBtn.disabled = false;
    copyBtn.dataset.sha = sha;
  }

  function renderHero(d) {
    const clk = d.clock || {};
    const wth = d.weather || {};
    const pop = d.population || {};
    const season = String(clk.season || '').trim() || 'Season';

    setText('hero-day-label', `${season} Day`);
    setText('hero-day', clk.day_of_year !== undefined && clk.day_of_year !== null ? formatInt(clk.day_of_year) : '--');
    setText('hero-year', `Year ${clk.tetra_year ?? '--'}`);
    setText('hero-clock', `Local ${clk.clock_hhmm || '--:--'}`);
    setText('hero-online', formatInt(pop.online_players));
    setText('hero-npcs', formatInt(pop.active_npcs));
    setText('hero-weather', wth.label || '--');
  }

  function renderTopAndKpis(d) {
    const srv = d.server || {};
    const clk = d.clock || {};
    const wth = d.weather || {};
    const pop = d.population || {};
    const ops = d.world_ops || {};

    /* Server chips */
    setText('status-version', `v${srv.version ?? '--'}`);
    setText('status-uptime', `Up ${formatDuration(srv.uptime_secs)}`);
    setText('status-seed', `Seed ${srv.world_seed ?? '--'}`);
    setText('status-cadence', `${num(srv.tick_rate_hz, 10)} Hz sim / ${num(srv.industrial_tick_secs, 12)} s VEGAB`);

    /* Calendar & season */
    const seasonName = String(clk.season || '').trim();
    const seasonPill = $('kpi-season-pill');
    if (seasonPill) {
      seasonPill.textContent = (seasonName || '--').toUpperCase();
      let cls = 'pill pill-season';
      if (seasonName === 'Bloom') cls += ' pill-season-bloom';
      else if (seasonName === 'Morker') cls += ' pill-season-morker';
      seasonPill.className = cls;
    }

    const dayOfYear = clk.day_of_year ?? '--';
    setText('kpi-clock-main', `Year ${clk.tetra_year ?? '--'} \u00b7 Day ${dayOfYear}`);
    const scale = clk.day_time_scale !== undefined && clk.day_time_scale !== null ? num(clk.day_time_scale).toFixed(1) : '--';
    setText('kpi-clock-sub', `Local ${clk.clock_hhmm || '--:--'} \u00b7 ${scale}\u00d7 day scale`);

    const sDay = clk.season_day !== undefined && clk.season_day !== null ? num(clk.season_day) : null;
    const sTotal = num(clk.season_total_days, 0);
    const seasonPct = sDay !== null && sTotal > 0 ? (sDay / sTotal) * 100 : 0;
    setRing('ring-season', seasonPct);
    const seasonRing = $('ring-season');
    if (seasonRing) {
      seasonRing.setAttribute('class', `ring-value ring-season${seasonName === 'Morker' ? ' ring-morker' : ''}`);
    }
    setText('kpi-ring-season-num', sDay !== null ? formatInt(sDay) : '--');
    setText('kpi-ring-season-total', `of ${sTotal > 0 ? formatInt(sTotal) : '--'}`);
    setText(
      'kpi-clock-foot',
      `Day ${dayOfYear} of ${clk.days_per_year ?? '--'} \u00b7 ${clk.days_until_season_shift ?? '--'} days until season shift`
    );

    /* Vilhaelmite reserve */
    const vilPct = clamp(num(d.global_vilhaelmite_pct, 0), 0, 100);
    setText('kpi-vil-pct', `${vilPct.toFixed(2)}%`);
    setRing('ring-vil', vilPct);
    const vilRing = $('ring-vil');
    if (vilRing) {
      vilRing.setAttribute('class', `ring-value ring-reserve${vilPct < 10 ? ' is-low' : ''}`);
    }
    const lightsPill = $('kpi-lights-pill');
    if (lightsPill) {
      const lightsOn = Boolean(clk.clunk_lights_on);
      lightsPill.textContent = lightsOn ? 'Clunk Lights ON' : 'Clunk Lights OFF';
      lightsPill.className = `pill pill-lights ${lightsOn ? 'is-on' : 'is-off'}`;
    }
    setText(
      'kpi-vil-foot',
      `${formatInt(ops.active_auto_miners)} auto-miners \u00b7 ${formatInt(ops.ore_refineries)} refineries \u00b7 ${formatInt(ops.active_generators)} generators`
    );

    /* Population */
    const online = num(pop.online_players, 0);
    const peak = num(pop.peak_online_session, 0);
    const npcs = num(pop.active_npcs, 0);
    const lanterns = num(pop.npc_lanterns_lit, 0);
    setText('kpi-pop-online', formatInt(online));
    setRing('ring-pop', peak > 0 ? (online / peak) * 100 : 0);
    setText('kpi-peak-pill', `Peak ${formatInt(peak)}`);
    setText('kpi-pop-sub', `${formatInt(pop.living_citizens)} living \u00b7 ${formatInt(pop.registered_accounts)} accounts`);
    setText('kpi-pop-fallen', formatInt(pop.fallen_citizens));
    setText('kpi-pop-npcs', formatInt(npcs));
    setText('kpi-pop-foot', `Peak ${formatInt(peak)} online \u00b7 lanterns lit ${formatInt(lanterns)} / ${formatInt(npcs)}`);

    /* Atmosphere & world */
    const holidayPill = $('kpi-holiday-pill');
    if (holidayPill) {
      holidayPill.textContent = clk.holiday || 'Standard Day';
      holidayPill.className = 'pill';
    }
    setText('kpi-weather-label', wth.label || '--');
    setText(
      'kpi-weather-sub',
      `Wind ${num(wth.wind_pct, 0)}% \u00b7 Sun ${num(wth.sun_mult, 0).toFixed(2)}\u00d7 \u00b7 Fog ${num(wth.fog_density, 0).toFixed(3)}`
    );
    setRing('ring-day', clamp(num(clk.time_of_day, 0), 0, 1) * 100);
    setText('kpi-weather-clock', clk.clock_hhmm || '--:--');
    setText('kpi-world-chunks', formatInt(ops.modified_chunks_total));
    setText('kpi-world-structs', formatInt(ops.structures_total));
    setText(
      'kpi-weather-foot',
      `Terrain edits: ${formatInt(ops.terrain_deforms_total)} \u00b7 Veins mined: ${formatInt(ops.mined_veins_total)}`
    );
  }

  /* ------------------------------------------------------------------ */
  /* Four faces                                                         */
  /* ------------------------------------------------------------------ */

  function makeFaceGlyph() {
    const svg = svgEl('svg', { viewBox: '0 0 24 28', 'aria-hidden': 'true', focusable: 'false' });
    svg.appendChild(svgEl('path', {
      d: 'M12 2 22 24H2L12 2Z',
      fill: 'none',
      stroke: 'currentColor',
      'stroke-width': '1.6',
      'stroke-linejoin': 'round',
    }));
    svg.appendChild(svgEl('path', {
      d: 'M12 2 8 24M12 2l6 12M2 24h20',
      fill: 'none',
      stroke: 'currentColor',
      'stroke-width': '0.8',
      opacity: '0.55',
      'stroke-linejoin': 'round',
    }));
    return svg;
  }

  function makeFaceMeter(label, valueText, value, ariaLabel) {
    const wrap = el('div', 'face-meter');
    const head = el('div', 'face-meter-head');
    head.appendChild(el('span', null, label));
    head.appendChild(el('strong', null, valueText));
    const prog = el('progress', 'bcu-progress progress-face');
    prog.max = 100;
    prog.value = clamp(num(value, 0), 0, 100);
    prog.setAttribute('aria-label', ariaLabel);
    wrap.append(head, prog);
    return wrap;
  }

  function renderFaces(faces) {
    const grid = $('faces-grid');
    if (!grid) return;
    clearNode(grid);

    const list = Array.isArray(faces) ? faces : [];
    if (list.length === 0) {
      grid.appendChild(emptyBox('No face telemetry yet', 'The shard has not reported surface conditions for the four faces.'));
      return;
    }

    const totalNpcs = list.reduce((sum, f) => sum + num(f.active_npcs, 0), 0);
    const totalChunks = list.reduce((sum, f) => sum + num(f.modified_chunks, 0), 0);

    list.forEach((f) => {
      const faceName = String(f.face || 'Unknown');
      const card = el('article', `face-card face-${faceSlug(faceName)}`);

      const top = el('div', 'face-top');
      const idBox = el('div', 'face-id');

      const glyph = el('span', 'face-glyph');
      glyph.setAttribute('aria-hidden', 'true');
      glyph.appendChild(makeFaceGlyph());

      const titles = el('div', 'face-titles');
      titles.appendChild(el('h3', 'face-name', faceName));
      titles.appendChild(el('span', 'face-hue', f.color_hint ? `${f.color_hint} face` : 'Face'));
      idBox.append(glyph, titles);

      const temp = num(f.ambient_temp_c, 0);
      const tempClass = temp >= 32 ? 'face-temp-hot' : temp <= 0 ? 'face-temp-cold' : 'face-temp-mild';
      top.append(idBox, el('span', `face-temp ${tempClass}`, formatTemp(temp)));
      card.appendChild(top);

      card.appendChild(el('div', 'face-weather', String(f.weather || '--')));

      const stats = el('div', 'face-stats');
      [
        ['Players', f.online_players],
        ['NPCs', f.active_npcs],
        ['Chunks', f.modified_chunks],
      ].forEach((pair) => {
        const stat = el('div', 'face-stat');
        stat.appendChild(el('span', 'face-stat-label', pair[0]));
        stat.appendChild(el('span', 'face-stat-val', formatInt(pair[1])));
        stats.appendChild(stat);
      });
      card.appendChild(stats);

      const npcs = num(f.active_npcs, 0);
      const chunks = num(f.modified_chunks, 0);
      const npcShare = totalNpcs > 0 ? (npcs / totalNpcs) * 100 : 0;
      const chunkShare = totalChunks > 0 ? (chunks / totalChunks) * 100 : 0;

      const meters = el('div', 'face-meters');
      meters.appendChild(makeFaceMeter('NPC share', `${Math.round(npcShare)}%`, npcShare, `${faceName}: share of active NPCs`));
      meters.appendChild(makeFaceMeter('Terrain edits', `${Math.round(chunkShare)}%`, chunkShare, `${faceName}: share of modified chunks`));
      card.appendChild(meters);

      grid.appendChild(card);
    });
  }

  /* ------------------------------------------------------------------ */
  /* Online players                                                     */
  /* ------------------------------------------------------------------ */

  function makeVitalRow(label, valueText, val, max, barClass) {
    const row = el('div', 'vital-row');
    const lbl = el('div', 'vital-label');
    lbl.appendChild(el('span', null, label));
    lbl.appendChild(el('strong', null, valueText));
    row.appendChild(lbl);

    const prog = el('progress', `bcu-progress ${barClass || ''}`.trim());
    prog.max = max;
    prog.value = clamp(num(val, 0), 0, max);
    prog.setAttribute('aria-label', label);
    row.appendChild(prog);
    return row;
  }

  function buildEmptyPlayers(srv) {
    const wrap = el('div', 'empty-players');
    const orbit = el('div', 'empty-orbit');
    orbit.setAttribute('aria-hidden', 'true');
    orbit.append(el('span'), el('span'));
    wrap.appendChild(orbit);

    wrap.appendChild(el('div', 'empty-state-title', '0 citizens currently connected'));

    const sub = el('p', 'empty-state-sub');
    sub.appendChild(document.createTextNode('The shard is live at '));
    sub.appendChild(el('code', null, WS_ENDPOINT));
    sub.appendChild(document.createTextNode(
      '. Open the legacy Bevy client (Tetra.exe or the browser player), or connect the Godot 4.8 dev client from source, to join.'
    ));
    wrap.appendChild(sub);

    wrap.appendChild(el(
      'p',
      'empty-state-meta',
      `Up ${formatDuration(srv.uptime_secs)} \u00b7 ${num(srv.tick_rate_hz, 10)} Hz sim \u00b7 ${num(srv.industrial_tick_secs, 12)} s VEGAB tick`
    ));
    return wrap;
  }

  function buildPlayerCard(p) {
    const alive = p.alive !== false;
    const card = el('article', `player-card${alive ? '' : ' is-dead'}`);

    const head = el('div', 'player-head');
    const idBox = el('div', 'player-id');

    const name = String(p.name || 'Unknown citizen');
    const avatar = el('span', 'player-avatar', Array.from(name.trim())[0] || '?');
    avatar.setAttribute('aria-hidden', 'true');

    const nameBox = el('div');
    nameBox.appendChild(el('div', 'player-name', name));
    nameBox.appendChild(el(
      'div',
      'player-identity',
      `Lv. ${p.level ?? '--'} \u00b7 ${p.social_class || '--'} \u00b7 ${p.saint || '--'} \u00b7 ${p.trade || '--'}`
    ));
    idBox.append(avatar, nameBox);
    head.appendChild(idBox);

    const badges = el('div', 'player-badges');
    badges.appendChild(el('span', `tag-chip ${alive ? 'tag-alive' : 'tag-dead'}`, alive ? (p.activity || 'Active') : 'Deceased'));
    if (p.vaagi && p.vaagi !== 'None') {
      badges.appendChild(el('span', 'tag-chip tag-vaagi', `Vaagi: ${p.vaagi}`));
    }
    badges.appendChild(el('span', 'tag-chip', `Session ${formatDuration(p.online_secs)}`));
    head.appendChild(badges);
    card.appendChild(head);

    const loc = el('div', 'player-location');
    loc.appendChild(el('span', null, `${p.face || '--'} / ${p.district || '--'}`));
    loc.appendChild(el(
      'span',
      null,
      `Slope ${num(p.slope_deg, 0).toFixed(1)}\u00b0 \u00b7 ${num(p.effective_g, 1).toFixed(2)}g`
    ));
    card.appendChild(loc);

    const vitals = el('div', 'vitals-grid');
    const health = num(p.health_pct, 0);
    const rad = num(p.radiation_msv, 0);
    const hpBar = health < 35 ? 'progress-danger' : 'progress-green';
    const radBar = rad > 150 ? 'progress-danger' : rad > 40 ? 'progress-warn' : 'progress-steel';
    const tempPct = ((num(p.core_temp_c, 37) - 32) / 10) * 100;

    vitals.appendChild(makeVitalRow('Health', `${health.toFixed(0)}%`, p.health_pct, 100, hpBar));
    vitals.appendChild(makeVitalRow('Hydration', `${num(p.hydration_pct, 0).toFixed(0)}%`, p.hydration_pct, 100, 'progress-steel'));
    vitals.appendChild(makeVitalRow('Stamina', `${num(p.stamina_pct, 0).toFixed(0)}%`, p.stamina_pct, 100, ''));
    vitals.appendChild(makeVitalRow(
      'Core Temp',
      `${num(p.core_temp_c, 37).toFixed(1)}\u00b0C${p.shivering ? ' (Shiver)' : ''}`,
      tempPct,
      100,
      p.shivering ? 'progress-steel' : 'progress-green'
    ));
    vitals.appendChild(makeVitalRow('Heart Rate', `${num(p.heart_rate_bpm, 68).toFixed(0)} bpm`, p.heart_rate_bpm, 180, ''));
    vitals.appendChild(makeVitalRow(
      'Radiation',
      `${rad.toFixed(1)} mSv (Stg ${p.achronia_stage ?? 0})`,
      Math.min(500, rad),
      500,
      radBar
    ));
    card.appendChild(vitals);

    if (Array.isArray(p.traits) && p.traits.length > 0) {
      const traitRow = el('div', 'player-traits');
      p.traits.forEach((tr) => traitRow.appendChild(el('span', 'tag-chip', String(tr))));
      card.appendChild(traitRow);
    }

    return card;
  }

  function renderOnlinePlayers(players, srv) {
    const container = $('online-players-body');
    if (!container) return;
    clearNode(container);

    const list = Array.isArray(players) ? players : [];
    setText('online-count-badge', String(list.length));

    if (list.length === 0) {
      container.appendChild(buildEmptyPlayers(srv || {}));
      return;
    }

    const grid = el('div', 'players-grid');
    list.forEach((p) => grid.appendChild(buildPlayerCard(p || {})));
    container.appendChild(grid);
  }

  /* ------------------------------------------------------------------ */
  /* Tables & registry tabs                                             */
  /* ------------------------------------------------------------------ */

  function buildTable(headers, rows, caption, sizeClass) {
    const wrap = el('div', 'table-wrap');
    wrap.setAttribute('tabindex', '0');
    wrap.setAttribute('role', 'region');
    wrap.setAttribute('aria-label', `${caption || 'Data table'} — scroll horizontally if needed`);

    const table = el('table', `data-table${sizeClass ? ` ${sizeClass}` : ''}`);
    if (caption) {
      table.setAttribute('aria-label', caption);
    }

    const thead = el('thead');
    const trHead = el('tr');
    headers.forEach((h) => trHead.appendChild(el('th', null, h)));
    thead.appendChild(trHead);
    table.appendChild(thead);

    const tbody = el('tbody');
    rows.forEach((cells) => {
      const tr = el('tr');
      cells.forEach((c) => {
        if (c instanceof Node) {
          const td = el('td');
          td.appendChild(c);
          tr.appendChild(td);
        } else if (c && typeof c === 'object' && c.node) {
          const td = el('td', c.wrap ? 'wrap-cell' : null);
          td.appendChild(c.node);
          tr.appendChild(td);
        } else {
          tr.appendChild(el('td', null, c === undefined || c === null ? '--' : String(c)));
        }
      });
      tbody.appendChild(tr);
    });
    table.appendChild(tbody);
    wrap.appendChild(table);
    return wrap;
  }

  function renderCitizensTab(citizens) {
    const panel = $('panel-citizens');
    if (!panel) return;
    clearNode(panel);
    const list = Array.isArray(citizens) ? citizens : [];
    setText('tab-count-citizens', String(list.length));

    if (list.length === 0) {
      panel.appendChild(emptyBox('No citizens registered yet', 'The shard database has no citizen records. New joins will appear here after their first session.'));
      return;
    }

    const rows = list.map((c) => {
      const item = c || {};
      const nameWrap = el('span', 'citizen-name');
      nameWrap.appendChild(el('span', `inline-dot ${item.online ? 'dot-online' : 'dot-offline'}`));
      nameWrap.appendChild(document.createTextNode(String(item.name || 'Unknown')));
      const statusWrap = el('span', `status-flag ${item.online ? 'is-online' : 'is-offline'}`, item.online ? 'Online' : 'Offline');
      return [
        nameWrap,
        statusWrap,
        `Lv. ${item.level ?? '--'}`,
        item.social_class || '--',
        item.saint || '--',
        item.trade || '--',
        `${item.face || '--'} / ${item.district || '--'}`,
        formatUnixDate(item.created_at_unix),
      ];
    });

    panel.appendChild(buildTable(
      ['Citizen', 'Status', 'Level', 'Class', 'Saint', 'Trade', 'Region', 'Registered'],
      rows,
      'Citizen registry',
      'table-wide'
    ));
  }

  function renderNpcsTab(npcs, pop) {
    const panel = $('panel-npcs');
    if (!panel) return;
    clearNode(panel);
    const list = Array.isArray(npcs) ? npcs : [];
    const summaryPop = pop || {};
    setText('tab-count-npcs', String(list.length));

    const summary = el('div', 'npc-summary-bar');
    summary.appendChild(el('span', 'npc-summary-label', 'NPC states'));
    const states = summaryPop.npc_states && typeof summaryPop.npc_states === 'object' ? summaryPop.npc_states : {};
    const stateKeys = Object.keys(states);
    if (stateKeys.length === 0) {
      summary.appendChild(el('span', 'meta-chip', 'No state data'));
    } else {
      stateKeys.forEach((key) => summary.appendChild(el('span', 'meta-chip', `${key}: ${formatInt(states[key])}`)));
    }
    summary.appendChild(el('span', 'meta-chip', `Lanterns lit: ${formatInt(summaryPop.npc_lanterns_lit)}`));
    panel.appendChild(summary);

    if (list.length === 0) {
      panel.appendChild(emptyBox('No autonomous NPCs active', 'NPC simulation counts will appear here once the shard tick has populated its roster.'));
      return;
    }

    const rows = list.map((n) => {
      const item = n || {};
      const lanternWrap = el('span', `lantern-flag ${item.lantern_on ? 'is-lit' : 'is-off'}`);
      lanternWrap.appendChild(el('span', `inline-dot ${item.lantern_on ? 'dot-lantern-on' : 'dot-lantern-off'}`));
      lanternWrap.appendChild(document.createTextNode(item.lantern_on ? 'Lit' : 'Off'));
      return [
        item.name || 'Unknown',
        item.role || '--',
        item.faction || '--',
        `${item.face || '--'} / ${item.district || '--'}`,
        item.state || '--',
        lanternWrap,
      ];
    });

    panel.appendChild(buildTable(
      ['Citizen NPC', 'Role', 'Faction', 'Sector', 'State', 'Lantern'],
      rows,
      'Autonomous NPC registry',
      'table-medium'
    ));
  }

  function renderOpsTab(ops) {
    const panel = $('panel-ops');
    if (!panel) return;
    clearNode(panel);
    const o = ops || {};

    const metrics = [
      {
        label: 'Modified Chunks',
        val: o.modified_chunks_total,
        sub: `Inn ${formatInt(o.chunks_innangaard)} \u00b7 Cha ${formatInt(o.chunks_chasma)} \u00b7 Per ${formatInt(o.chunks_perata)} \u00b7 Ned ${formatInt(o.chunks_neder)}`,
      },
      { label: 'Built Structures', val: o.structures_total, sub: 'Persisted player & VEGAB assets' },
      { label: 'Active Generators', val: o.active_generators, sub: 'Vilhaelmite thermal & light nodes' },
      { label: 'Auto-Miner Rigs', val: o.active_auto_miners, sub: '12 s automated extraction loop' },
      { label: 'Ore Refineries', val: o.ore_refineries, sub: 'Raw ore smelting units' },
      { label: 'Shelters & Lanterns', val: o.shelters_and_lanterns, sub: 'Morker survival infrastructure' },
      { label: 'Blueprints Open', val: o.blueprints_in_progress, sub: 'Ghost builds awaiting materials' },
      { label: 'Depleted Veins', val: o.mined_veins_total, sub: 'Extracted Vilhaelmite nodes' },
      { label: 'Terrain & Voxel Ops', val: o.terrain_deforms_total, sub: 'Caves, shafts, and packed mounds' },
      { label: 'Corpse Markers', val: o.corpse_markers_total, sub: 'Permadeath world memorials' },
    ];

    const grid = el('div', 'ops-grid');
    metrics.forEach((m) => {
      const card = el('div', 'ops-card');
      card.appendChild(el('span', 'ops-label', m.label));
      card.appendChild(el('span', 'ops-value', formatInt(m.val)));
      card.appendChild(el('span', 'ops-sub', m.sub));
      grid.appendChild(card);
    });
    panel.appendChild(grid);
  }

  function renderFallenTab(fallen) {
    const panel = $('panel-fallen');
    if (!panel) return;
    clearNode(panel);
    const list = Array.isArray(fallen) ? fallen : [];
    setText('tab-count-fallen', String(list.length));

    if (list.length === 0) {
      panel.appendChild(emptyBox('No fallen citizens recorded', 'No permadeath memorials yet. When a citizen falls, their name, saint, level, face and cause of death are recorded here.'));
      return;
    }

    const rows = list.map((f) => {
      const item = f || {};
      return [
        item.name || 'Unknown',
        item.saint || '--',
        `Lv. ${item.level ?? '--'}`,
        item.face || '--',
        { node: document.createTextNode(item.cause_of_death || 'Unknown'), wrap: true },
        formatUnixDate(item.died_at_unix),
      ];
    });

    panel.appendChild(buildTable(
      ['Citizen', 'Saint', 'Level', 'Face', 'Cause of Death', 'Recorded'],
      rows,
      'Fallen memorial',
      'table-medium'
    ));
  }

  /* ------------------------------------------------------------------ */
  /* Status fetch & render loop                                         */
  /* ------------------------------------------------------------------ */

  function renderAll(d) {
    lastData = d;
    renderBuildBar(d.client_build || null);
    renderHero(d);
    renderTopAndKpis(d);
    renderFaces(d.faces || []);
    renderOnlinePlayers(d.online_players || [], d.server || {});
    renderCitizensTab(d.recent_living || []);
    renderNpcsTab(d.npcs || [], d.population || {});
    renderOpsTab(d.world_ops || {});
    renderFallenTab(d.recent_fallen || []);
  }

  async function fetchStatus() {
    if (inFlight) return;
    inFlight = true;
    const t0 = performance.now();
    const alertBox = $('status-alert');

    try {
      const resp = await fetch('/api/status', { cache: 'no-cache' });
      if (!resp.ok) {
        throw new Error(`HTTP ${resp.status}`);
      }
      const data = await resp.json();
      if (!data || typeof data !== 'object') {
        throw new Error('Malformed telemetry payload');
      }
      const rtt = Math.max(1, Math.round(performance.now() - t0));

      lastFetchOkAt = Date.now();
      setText('status-rtt', `RTT ${rtt} ms`);
      setStatusState('ok', 'LIVE SHARD ONLINE');
      if (alertBox) {
        alertBox.hidden = true;
        alertBox.textContent = '';
      }

      renderAll(data);
      updateFreshnessLabel();
    } catch (_err) {
      if (alertBox) {
        alertBox.hidden = false;
        alertBox.textContent = lastData
          ? 'Live telemetry poll interrupted; showing the last confirmed snapshot. The page will retry automatically.'
          : 'Shard telemetry is currently unreachable. Use SOLO OFFLINE SEED inside Tetra.exe if needed. The page will retry automatically.';
      }
      if (lastData) {
        setStatusState('warn', 'RECONNECTING');
      } else {
        setStatusState('err', 'SHARD TELEMETRY UNAVAILABLE');
      }
    } finally {
      inFlight = false;
    }
  }

  /* ------------------------------------------------------------------ */
  /* Tabs, copy & polling controls                                      */
  /* ------------------------------------------------------------------ */

  function switchTab(tabKey, opts) {
    if (TAB_KEYS.indexOf(tabKey) === -1) return;
    activeTab = tabKey;
    TAB_KEYS.forEach((k) => {
      const btn = $(`tab-${k}`);
      const panel = $(`panel-${k}`);
      const isActive = k === activeTab;
      if (btn) {
        btn.setAttribute('aria-selected', isActive ? 'true' : 'false');
        btn.setAttribute('tabindex', isActive ? '0' : '-1');
        if (isActive && opts && opts.focus) {
          btn.focus();
        }
      }
      if (panel) {
        panel.hidden = !isActive;
      }
    });
  }

  function bindTabs() {
    TAB_KEYS.forEach((key, index) => {
      const btn = $(`tab-${key}`);
      if (!btn) return;
      btn.addEventListener('click', () => switchTab(key));
      btn.addEventListener('keydown', (ev) => {
        let next = null;
        if (ev.key === 'ArrowRight' || ev.key === 'ArrowDown') next = TAB_KEYS[(index + 1) % TAB_KEYS.length];
        else if (ev.key === 'ArrowLeft' || ev.key === 'ArrowUp') next = TAB_KEYS[(index - 1 + TAB_KEYS.length) % TAB_KEYS.length];
        else if (ev.key === 'Home') next = TAB_KEYS[0];
        else if (ev.key === 'End') next = TAB_KEYS[TAB_KEYS.length - 1];
        if (next) {
          ev.preventDefault();
          switchTab(next, { focus: true });
        }
      });
    });
  }

  function copyWithFeedback(btn, value) {
    if (!btn) return;
    const defaultLabel = btn.dataset.label || btn.textContent;

    const show = (text) => {
      btn.textContent = text;
      if (btn._copyTimer) clearTimeout(btn._copyTimer);
      btn._copyTimer = setTimeout(() => {
        btn.textContent = defaultLabel;
        btn._copyTimer = null;
      }, 1700);
    };

    if (!value) {
      show('Nothing to copy');
      return;
    }

    const fallback = () => {
      try {
        const proxy = document.createElement('textarea');
        proxy.value = value;
        proxy.setAttribute('readonly', '');
        proxy.className = 'clipboard-proxy';
        proxy.setAttribute('aria-hidden', 'true');
        proxy.setAttribute('tabindex', '-1');
        document.body.appendChild(proxy);
        proxy.select();
        const ok = document.execCommand('copy');
        document.body.removeChild(proxy);
        show(ok ? 'Copied' : 'Copy failed');
      } catch (_e) {
        show('Copy failed');
      }
    };

    if (navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
      navigator.clipboard.writeText(value).then(() => show('Copied')).catch(fallback);
    } else {
      fallback();
    }
  }

  function schedulePolls() {
    if (pollTimer) clearInterval(pollTimer);
    pollTimer = setInterval(() => {
      if (autoPoll && !document.hidden) {
        fetchStatus();
      }
    }, POLL_INTERVAL_MS);

    if (freshTimer) clearInterval(freshTimer);
    freshTimer = setInterval(updateFreshnessLabel, 1000);
  }

  /* ------------------------------------------------------------------ */
  /* Editorial content: dev notes + changelog                           */
  /* ------------------------------------------------------------------ */

  async function fetchJson(url) {
    const resp = await fetch(url, { cache: 'no-cache' });
    if (!resp.ok) {
      throw new Error(`HTTP ${resp.status}`);
    }
    return resp.json();
  }

  function appendLinks(container, links, className) {
    (Array.isArray(links) ? links : []).forEach((link) => {
      if (!link || !link.label) return;
      const href = safeHref(link.href);
      if (!href) return;
      const external = /^https:\/\//i.test(href);
      const anchor = el('a', className, String(link.label));
      anchor.href = href;
      if (external) {
        anchor.target = '_blank';
        anchor.rel = 'noopener noreferrer';
      }
      const arrow = el('span', null, external ? '\u2197' : '\u2192');
      arrow.setAttribute('aria-hidden', 'true');
      anchor.appendChild(document.createTextNode(' '));
      anchor.appendChild(arrow);
      container.appendChild(anchor);
    });
  }

  function renderDevNotes(data) {
    const list = $('dev-notes-list');
    if (!list) return;
    const notes = Array.isArray(data && data.notes) ? data.notes : [];
    clearNode(list);

    const updated = $('dev-notes-updated');
    if (updated) {
      if (data && data.updatedLabel) {
        updated.textContent = String(data.updatedLabel);
      } else if (data && data.updated) {
        updated.textContent = String(data.updated);
      }
      if (data && typeof data.updated === 'string' && parseDateParts(data.updated)) {
        updated.setAttribute('datetime', data.updated);
      }
    }

    if (notes.length === 0) {
      list.appendChild(editorialError('li', 'No dev notes yet', 'The local dev-notes file is empty. Add entries to web/data/dev-notes.json.'));
      return;
    }

    notes.forEach((raw, index) => {
      const note = raw || {};
      const tone = acceptTone(note.tone);
      const item = el('li', `note-card tone-${tone}`);

      const top = el('div', 'note-top');
      top.appendChild(el('span', 'note-index', String(index + 1).padStart(2, '0')));
      top.appendChild(el('span', 'note-area', note.area || 'Note'));
      top.appendChild(el('span', 'note-status', note.status || 'Note'));
      item.appendChild(top);

      item.appendChild(el('h3', 'note-title', note.title || 'Untitled note'));
      item.appendChild(el('p', 'note-body', note.body || ''));

      const links = el('div', 'note-links');
      appendLinks(links, note.links, 'note-link');
      if (links.childNodes.length > 0) {
        item.appendChild(links);
      }

      list.appendChild(item);
    });
  }

  function renderChangelog(data) {
    const list = $('changelog-list');
    if (!list) return;
    const entries = Array.isArray(data && data.entries) ? data.entries : [];
    clearNode(list);

    if (entries.length === 0) {
      list.appendChild(editorialError('li', 'No changelog entries yet', 'The local changelog file is empty. Add entries to web/data/changelog.json.'));
      return;
    }

    entries.forEach((raw) => {
      const entry = raw || {};
      const tone = acceptTone(entry.tone);
      const parts = parseDateParts(entry.date);
      const item = el('li', `timeline-item${entry.latest ? ' is-latest' : ''}`);

      const dateCol = el('div', 'timeline-date');
      if (parts) {
        const time = el('time');
        time.setAttribute('datetime', entry.date);
        time.appendChild(el('span', 'tl-day', parts.day));
        time.appendChild(el('span', 'tl-month', parts.month));
        time.appendChild(el('span', 'tl-year', parts.year));
        dateCol.appendChild(time);
      } else {
        dateCol.appendChild(el('span', 'tl-year', entry.date || 'Undated'));
      }
      item.appendChild(dateCol);

      const node = el('span', 'timeline-node');
      node.setAttribute('aria-hidden', 'true');
      item.appendChild(node);

      const card = el('article', 'timeline-card');
      const top = el('div', 'timeline-top');
      top.appendChild(el('span', `pill tone-${tone}`, entry.era || 'Milestone'));
      if (entry.latest) {
        top.appendChild(el('span', 'pill tone-active', 'Latest'));
      }
      top.appendChild(el('span', 'timeline-mobile-date', parts ? parts.label : String(entry.date || '')));
      card.appendChild(top);

      card.appendChild(el('h3', 'timeline-title', entry.title || 'Untitled milestone'));
      card.appendChild(el('p', 'timeline-summary', entry.summary || ''));

      const points = Array.isArray(entry.highlights) ? entry.highlights : [];
      if (points.length > 0) {
        const ul = el('ul', 'timeline-points');
        points.forEach((point) => ul.appendChild(el('li', null, String(point))));
        card.appendChild(ul);
      }

      const links = el('div', 'timeline-links');
      appendLinks(links, entry.links, 'text-link');
      if (links.childNodes.length > 0) {
        card.appendChild(links);
      }

      item.appendChild(card);
      list.appendChild(item);
    });
  }

  async function loadDevNotes() {
    const list = $('dev-notes-list');
    if (!list) return;
    try {
      renderDevNotes(await fetchJson(DATA_URLS.notes));
    } catch (_err) {
      clearNode(list);
      list.appendChild(editorialError(
        'li',
        'Dev notes could not be loaded',
        'The local editorial file web/data/dev-notes.json did not respond. Live telemetry above is unaffected. Read the engineering notes in docs/GODOT-ARCHITECTURE.md on GitHub.'
      ));
    }
  }

  async function loadChangelog() {
    const list = $('changelog-list');
    if (!list) return;
    try {
      renderChangelog(await fetchJson(DATA_URLS.changelog));
    } catch (_err) {
      clearNode(list);
      list.appendChild(editorialError(
        'li',
        'Changelog could not be loaded',
        'The local editorial file web/data/changelog.json did not respond. Live telemetry above is unaffected. Read the commit history at github.com/sworrl/tetra.'
      ));
    }
  }

  function loadEditorial() {
    loadDevNotes();
    loadChangelog();
  }

  /* ------------------------------------------------------------------ */
  /* Boot                                                               */
  /* ------------------------------------------------------------------ */

  document.addEventListener('DOMContentLoaded', () => {
    bindTabs();
    switchTab('citizens');

    const refreshBtn = $('refresh-btn');
    if (refreshBtn) {
      refreshBtn.addEventListener('click', () => fetchStatus());
    }

    const togglePollBtn = $('toggle-poll-btn');
    if (togglePollBtn) {
      togglePollBtn.addEventListener('click', (ev) => {
        autoPoll = !autoPoll;
        ev.currentTarget.setAttribute('aria-pressed', autoPoll ? 'true' : 'false');
        ev.currentTarget.textContent = autoPoll ? 'Auto 5s' : 'Paused';
        if (autoPoll) fetchStatus();
      });
    }

    const copyWsBtn = $('copy-ws-btn');
    if (copyWsBtn) {
      copyWsBtn.addEventListener('click', () => copyWithFeedback(copyWsBtn, WS_ENDPOINT));
    }

    const copyShaBtn = $('copy-sha-btn');
    if (copyShaBtn) {
      copyShaBtn.addEventListener('click', () => copyWithFeedback(copyShaBtn, copyShaBtn.dataset.sha || ''));
    }

    document.addEventListener('visibilitychange', () => {
      if (!document.hidden && autoPoll) {
        fetchStatus();
      }
    });

    schedulePolls();
    fetchStatus();
    loadEditorial();
  });
})();
