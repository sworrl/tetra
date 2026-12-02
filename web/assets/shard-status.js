'use strict';

(() => {
  const POLL_INTERVAL_MS = 5000;
  const WS_ENDPOINT = 'wss://tetra.falcontechnix.com/ws';

  let autoPoll = true;
  let pollTimer = null;
  let freshTimer = null;
  let lastFetchOkAt = 0;
  let lastData = null;
  let activeTab = 'citizens';
  let inFlight = false;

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

  function clearNode(node) {
    while (node.firstChild) {
      node.removeChild(node.firstChild);
    }
  }

  function formatBytes(bytes) {
    const n = Number(bytes || 0);
    if (n >= 1024 * 1024) {
      return `${(n / (1024 * 1024)).toFixed(1)} MB`;
    }
    if (n >= 1024) {
      return `${(n / 1024).toFixed(1)} KB`;
    }
    return `${n} B`;
  }

  function formatDuration(secs) {
    const s = Math.max(0, Math.floor(Number(secs || 0)));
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
    if (!unixSecs) return '--';
    const d = new Date(Number(unixSecs) * 1000);
    if (Number.isNaN(d.getTime())) return '--';
    return d.toISOString().slice(0, 16).replace('T', ' ') + ' UTC';
  }

  function setStatusState(mode, headlineText) {
    const dot = $('status-dot');
    const headline = $('status-headline');
    dot.className = 'status-dot';
    headline.className = 'status-headline';

    if (mode === 'ok') {
      dot.classList.add('status-dot-ok');
    } else if (mode === 'warn') {
      dot.classList.add('status-dot-warn');
      headline.classList.add('status-headline-warn');
    } else if (mode === 'err') {
      dot.classList.add('status-dot-err');
      headline.classList.add('status-headline-err');
    } else {
      dot.classList.add('status-dot-pending');
    }
    headline.textContent = headlineText;
  }

  function updateFreshnessLabel() {
    const out = $('status-updated');
    if (!lastFetchOkAt) {
      out.textContent = 'Updated --';
      return;
    }
    const ageSecs = Math.max(0, Math.floor((Date.now() - lastFetchOkAt) / 1000));
    out.textContent = `Updated ${ageSecs}s ago`;
  }

  function renderBuildBar(clientBuild) {
    const metaEl = $('build-meta');
    const shaEl = $('build-sha');
    const copyBtn = $('copy-sha-btn');

    if (!clientBuild) {
      metaEl.textContent = 'Windows x64 binary check pending';
      shaEl.textContent = 'SHA-256 unavailable';
      copyBtn.disabled = true;
      copyBtn.dataset.sha = '';
      return;
    }

    metaEl.textContent = `${clientBuild.filename} (${formatBytes(clientBuild.size_bytes)}) \u00b7 Built ${formatUnixDate(clientBuild.updated_at_unix)}`;
    shaEl.textContent = `SHA-256: ${clientBuild.sha256}`;
    copyBtn.disabled = false;
    copyBtn.dataset.sha = clientBuild.sha256;
  }

  function renderTopAndKpis(d) {
    const srv = d.server || {};
    const clk = d.clock || {};
    const wth = d.weather || {};
    const pop = d.population || {};
    const ops = d.world_ops || {};

    $('status-version').textContent = `v${srv.version || '--'}`;
    $('status-uptime').textContent = `Up ${formatDuration(srv.uptime_secs)}`;
    $('status-seed').textContent = `Seed ${srv.world_seed ?? '--'}`;
    $('status-cadence').textContent = `${srv.tick_rate_hz || 10} Hz sim / ${srv.industrial_tick_secs || 12}s VEGAB`;

    const seasonPill = $('kpi-season-pill');
    const seasonName = clk.season || '--';
    seasonPill.textContent = seasonName.toUpperCase();
    seasonPill.className = 'season-pill';
    if (seasonName === 'Bloom') {
      seasonPill.classList.add('season-bloom');
    } else if (seasonName === 'Morker') {
      seasonPill.classList.add('season-morker');
    }

    $('kpi-clock-main').textContent = `Year ${clk.tetra_year ?? '--'} \u00b7 Day ${clk.day_of_year ?? '--'} / ${clk.days_per_year ?? '--'}`;
    const scaleStr = clk.day_time_scale !== undefined ? Number(clk.day_time_scale).toFixed(1) : '--';
    $('kpi-clock-sub').textContent = `Local ${clk.clock_hhmm || '--:--'} \u00b7 ${scaleStr}x scale`;

    const seasonProg = $('kpi-season-progress');
    const sDay = Number(clk.season_day || 0);
    const sTotal = Math.max(1, Number(clk.season_total_days || 1));
    seasonProg.max = sTotal;
    seasonProg.value = Math.min(sDay, sTotal);
    seasonProg.className = seasonName === 'Morker' ? 'bcu-progress progress-steel' : 'bcu-progress';
    $('kpi-clock-foot').textContent = `Season Day ${sDay}/${sTotal} \u00b7 ${clk.days_until_season_shift ?? '--'}d until shift`;

    const vilPct = Number(d.global_vilhaelmite_pct ?? 0);
    $('kpi-lights-pill').textContent = clk.clunk_lights_on ? 'Clunk Lights ON' : 'Clunk Lights OFF';
    $('kpi-vil-pct').textContent = `${vilPct.toFixed(2)}%`;
    const vilProg = $('kpi-vil-progress');
    vilProg.value = Math.max(0, Math.min(100, vilPct));
    vilProg.className = vilPct < 10 ? 'bcu-progress progress-warn' : 'bcu-progress progress-green';
    $('kpi-vil-foot').textContent = `${ops.active_auto_miners ?? 0} miners \u00b7 ${ops.ore_refineries ?? 0} refineries \u00b7 ${ops.active_generators ?? 0} gens`;

    $('kpi-peak-pill').textContent = `Peak ${pop.peak_online_session ?? 0}`;
    $('kpi-pop-online').textContent = `${pop.online_players ?? 0} Online`;
    $('kpi-pop-sub').textContent = `${pop.living_citizens ?? 0} living \u00b7 ${pop.registered_accounts ?? 0} accounts`;
    $('kpi-pop-fallen').textContent = String(pop.fallen_citizens ?? 0);
    $('kpi-pop-npcs').textContent = String(pop.active_npcs ?? 0);
    $('kpi-pop-foot').textContent = `NPC lanterns lit: ${pop.npc_lanterns_lit ?? 0} / ${pop.active_npcs ?? 0}`;

    $('kpi-holiday-pill').textContent = clk.holiday || 'Standard Day';
    $('kpi-weather-label').textContent = wth.label || '--';
    $('kpi-weather-sub').textContent = `Wind ${wth.wind_pct ?? 0}% \u00b7 Sun ${Number(wth.sun_mult ?? 0).toFixed(2)}x \u00b7 Fog ${Number(wth.fog_density ?? 0).toFixed(3)}`;
    $('kpi-world-chunks').textContent = String(ops.modified_chunks_total ?? 0);
    $('kpi-world-structs').textContent = String(ops.structures_total ?? 0);
    $('kpi-weather-foot').textContent = `Terrain edits: ${ops.terrain_deforms_total ?? 0} \u00b7 Veins mined: ${ops.mined_veins_total ?? 0}`;
  }

  function renderFaces(faces) {
    const grid = $('faces-grid');
    clearNode(grid);

    (faces || []).forEach((f) => {
      const card = el('article', `face-card face-${String(f.face || '').toLowerCase()}`);

      const head = el('div', 'face-head');
      head.appendChild(el('span', 'face-name', f.face));
      head.appendChild(el('span', 'face-temp', `${Number(f.ambient_temp_c ?? 0).toFixed(1)}\u00b0C`));
      card.appendChild(head);

      card.appendChild(el('div', 'face-weather', f.weather || '--'));

      const stats = el('div', 'face-stats');
      const s1 = el('div');
      s1.appendChild(el('span', 'face-stat-label', 'Players'));
      s1.appendChild(el('span', 'face-stat-val', String(f.online_players ?? 0)));
      const s2 = el('div');
      s2.appendChild(el('span', 'face-stat-label', 'NPCs'));
      s2.appendChild(el('span', 'face-stat-val', String(f.active_npcs ?? 0)));
      const s3 = el('div');
      s3.appendChild(el('span', 'face-stat-label', 'Chunks'));
      s3.appendChild(el('span', 'face-stat-val', String(f.modified_chunks ?? 0)));
      stats.append(s1, s2, s3);
      card.appendChild(stats);

      grid.appendChild(card);
    });
  }

  function makeVitalRow(label, valueText, val, max, barClass) {
    const row = el('div', 'vital-row');
    const lbl = el('div', 'vital-label');
    lbl.appendChild(el('span', null, label));
    lbl.appendChild(el('strong', null, valueText));
    row.appendChild(lbl);

    const prog = el('progress', `bcu-progress ${barClass || ''}`);
    prog.max = max;
    prog.value = Math.max(0, Math.min(max, Number(val || 0)));
    row.appendChild(prog);
    return row;
  }

  function renderOnlinePlayers(players, srv) {
    const container = $('online-players-body');
    clearNode(container);

    const list = players || [];
    $('online-count-badge').textContent = String(list.length);

    if (list.length === 0) {
      const empty = el('div', 'empty-state');
      const left = el('div');
      left.appendChild(el('div', 'empty-state-title', '0 citizens currently connected'));
      left.appendChild(
        el(
          'div',
          'empty-state-sub',
          `Shard live at ${WS_ENDPOINT} (Up ${formatDuration(srv?.uptime_secs)} \u00b7 ${srv?.tick_rate_hz || 10} Hz). Launch Tetra.exe to join.`
        )
      );
      empty.appendChild(left);
      container.appendChild(empty);
      return;
    }

    const grid = el('div', 'players-grid');
    list.forEach((p) => {
      const card = el('article', 'player-card');

      const head = el('div', 'player-head');
      const idBox = el('div');
      idBox.appendChild(el('div', 'player-name', p.name));
      idBox.appendChild(
        el(
          'div',
          'player-identity',
          `Lv. ${p.level} \u00b7 ${p.social_class} \u00b7 ${p.saint} \u00b7 ${p.trade}`
        )
      );
      head.appendChild(idBox);

      const badges = el('div', 'player-badges');
      badges.appendChild(
        el('span', `tag-chip ${p.alive ? 'tag-alive' : 'tag-dead'}`, p.alive ? p.activity : 'Deceased')
      );
      if (p.vaagi && p.vaagi !== 'None') {
        badges.appendChild(el('span', 'tag-chip tag-vaagi', `Vaagi: ${p.vaagi}`));
      }
      badges.appendChild(el('span', 'tag-chip', `Session ${formatDuration(p.online_secs)}`));
      head.appendChild(badges);
      card.appendChild(head);

      const loc = el('div', 'player-location');
      loc.appendChild(el('span', null, `${p.face} / ${p.district}`));
      loc.appendChild(
        el('span', null, `Slope ${Number(p.slope_deg ?? 0).toFixed(1)}\u00b0 \u00b7 ${Number(p.effective_g ?? 1).toFixed(2)}g`)
      );
      card.appendChild(loc);

      const vitals = el('div', 'vitals-grid');
      const hpBar = p.health_pct < 35 ? 'progress-danger' : 'progress-green';
      const radBar = p.radiation_msv > 150 ? 'progress-danger' : p.radiation_msv > 40 ? 'progress-warn' : 'progress-steel';
      const tempPct = ((Number(p.core_temp_c ?? 37) - 32) / 10) * 100;

      vitals.appendChild(makeVitalRow('Health', `${Number(p.health_pct ?? 0).toFixed(0)}%`, p.health_pct, 100, hpBar));
      vitals.appendChild(makeVitalRow('Hydration', `${Number(p.hydration_pct ?? 0).toFixed(0)}%`, p.hydration_pct, 100, 'progress-steel'));
      vitals.appendChild(makeVitalRow('Stamina', `${Number(p.stamina_pct ?? 0).toFixed(0)}%`, p.stamina_pct, 100, ''));
      vitals.appendChild(
        makeVitalRow(
          'Core Temp',
          `${Number(p.core_temp_c ?? 37).toFixed(1)}\u00b0C${p.shivering ? ' (Shiver)' : ''}`,
          tempPct,
          100,
          p.shivering ? 'progress-steel' : 'progress-green'
        )
      );
      vitals.appendChild(
        makeVitalRow('Heart Rate', `${Number(p.heart_rate_bpm ?? 68).toFixed(0)} bpm`, p.heart_rate_bpm, 180, '')
      );
      vitals.appendChild(
        makeVitalRow(
          'Radiation',
          `${Number(p.radiation_msv ?? 0).toFixed(1)} mSv (Stg ${p.achronia_stage ?? 0})`,
          Math.min(500, Number(p.radiation_msv ?? 0)),
          500,
          radBar
        )
      );
      card.appendChild(vitals);

      if (Array.isArray(p.traits) && p.traits.length > 0) {
        const traitRow = el('div', 'player-traits');
        p.traits.forEach((tr) => {
          traitRow.appendChild(el('span', 'tag-chip', tr));
        });
        card.appendChild(traitRow);
      }

      grid.appendChild(card);
    });

    container.appendChild(grid);
  }

  function buildTable(headers, rows, emptyMsg) {
    if (!rows || rows.length === 0) {
      const empty = el('div', 'empty-state');
      empty.appendChild(el('div', 'empty-state-sub', emptyMsg));
      return empty;
    }
    const table = el('table', 'data-table');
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
          tr.appendChild(el('td', null, c));
        }
      });
      tbody.appendChild(tr);
    });
    table.appendChild(tbody);
    return table;
  }

  function renderCitizensTab(citizens) {
    const panel = $('panel-citizens');
    clearNode(panel);
    const list = citizens || [];
    $('tab-count-citizens').textContent = String(list.length);

    const rows = list.map((c) => {
      const nameWrap = el('span');
      nameWrap.appendChild(el('span', `inline-dot ${c.online ? 'dot-online' : 'dot-offline'}`));
      nameWrap.appendChild(document.createTextNode(c.name));
      return [
        nameWrap,
        c.online ? 'Online' : 'Offline',
        `Lv. ${c.level}`,
        c.social_class,
        c.saint,
        c.trade,
        `${c.face} / ${c.district}`,
        formatUnixDate(c.created_at_unix),
      ];
    });

    panel.appendChild(
      buildTable(
        ['Citizen', 'Status', 'Level', 'Class', 'Saint', 'Trade', 'Region', 'Registered'],
        rows,
        'No citizens registered in the shard database yet.'
      )
    );
  }

  function renderNpcsTab(npcs, pop) {
    const panel = $('panel-npcs');
    clearNode(panel);
    const list = npcs || [];
    $('tab-count-npcs').textContent = String(list.length);

    const summary = el('div', 'npc-summary-bar');
    const states = (pop && pop.npc_states) || {};
    Object.keys(states).forEach((k) => {
      summary.appendChild(el('span', 'meta-chip', `${k}: ${states[k]}`));
    });
    summary.appendChild(el('span', 'meta-chip', `Lanterns lit: ${pop?.npc_lanterns_lit ?? 0}`));
    panel.appendChild(summary);

    const rows = list.map((n) => {
      const lanternWrap = el('span');
      lanternWrap.appendChild(el('span', `inline-dot ${n.lantern_on ? 'dot-lantern-on' : 'dot-lantern-off'}`));
      lanternWrap.appendChild(document.createTextNode(n.lantern_on ? 'Lit' : 'Off'));
      return [
        n.name,
        n.role,
        n.faction,
        `${n.face} / ${n.district}`,
        n.state,
        lanternWrap,
      ];
    });

    panel.appendChild(
      buildTable(
        ['Citizen NPC', 'Role', 'Faction', 'Sector', 'State', 'Lantern'],
        rows,
        'No autonomous NPCs active.'
      )
    );
  }

  function renderOpsTab(ops) {
    const panel = $('panel-ops');
    clearNode(panel);
    const o = ops || {};

    const metrics = [
      {
        label: 'Modified Chunks',
        val: o.modified_chunks_total ?? 0,
        sub: `Inn ${o.chunks_innangaard ?? 0} \u00b7 Cha ${o.chunks_chasma ?? 0} \u00b7 Per ${o.chunks_perata ?? 0} \u00b7 Ned ${o.chunks_neder ?? 0}`,
      },
      { label: 'Built Structures', val: o.structures_total ?? 0, sub: 'Persisted player & VEGAB assets' },
      { label: 'Active Generators', val: o.active_generators ?? 0, sub: 'Vilhaelmite thermal & light nodes' },
      { label: 'Auto-Miner Rigs', val: o.active_auto_miners ?? 0, sub: '12s automated extraction loop' },
      { label: 'Ore Refineries', val: o.ore_refineries ?? 0, sub: 'Raw ore smelting units' },
      { label: 'Shelters & Lanterns', val: o.shelters_and_lanterns ?? 0, sub: 'Morker survival infrastructure' },
      { label: 'Blueprints Open', val: o.blueprints_in_progress ?? 0, sub: 'Ghost builds awaiting materials' },
      { label: 'Depleted Veins', val: o.mined_veins_total ?? 0, sub: 'Extracted Vilhaelmite nodes' },
      { label: 'Terrain & Voxel Ops', val: o.terrain_deforms_total ?? 0, sub: 'Caves, shafts, and packed mounds' },
      { label: 'Corpse Markers', val: o.corpse_markers_total ?? 0, sub: 'Permadeath world memorials' },
    ];

    const grid = el('div', 'ops-grid');
    metrics.forEach((m) => {
      const card = el('div', 'ops-card');
      card.appendChild(el('span', 'ops-label', m.label));
      card.appendChild(el('span', 'ops-value', String(m.val)));
      card.appendChild(el('span', 'ops-sub', m.sub));
      grid.appendChild(card);
    });
    panel.appendChild(grid);
  }

  function renderFallenTab(fallen) {
    const panel = $('panel-fallen');
    clearNode(panel);
    const list = fallen || [];
    $('tab-count-fallen').textContent = String(list.length);

    const rows = list.map((f) => [
      f.name,
      f.saint,
      `Lv. ${f.level}`,
      f.face,
      { node: document.createTextNode(f.cause_of_death || 'Unknown'), wrap: true },
      formatUnixDate(f.died_at_unix),
    ]);

    panel.appendChild(
      buildTable(
        ['Citizen', 'Saint', 'Level', 'Face', 'Cause of Death', 'Recorded'],
        rows,
        'No fallen citizens recorded yet.'
      )
    );
  }

  function renderAll(d) {
    lastData = d;
    renderBuildBar(d.client_build || null);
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
      const rtt = Math.max(1, Math.round(performance.now() - t0));

      lastFetchOkAt = Date.now();
      $('status-rtt').textContent = `RTT ${rtt} ms`;
      setStatusState('ok', 'LIVE SHARD ONLINE');
      alertBox.hidden = true;
      alertBox.textContent = '';

      renderAll(data);
      updateFreshnessLabel();
    } catch (_err) {
      if (lastData) {
        setStatusState('warn', 'RECONNECTING');
        alertBox.hidden = false;
        alertBox.textContent = 'Live telemetry poll interrupted; showing last confirmed snapshot.';
      } else {
        setStatusState('err', 'SHARD TELEMETRY UNAVAILABLE');
        alertBox.hidden = false;
        alertBox.textContent = 'Shard telemetry is currently unreachable. Use SOLO OFFLINE SEED inside Tetra.exe if needed.';
      }
    } finally {
      inFlight = false;
    }
  }

  function switchTab(tabKey) {
    activeTab = tabKey;
    const keys = ['citizens', 'npcs', 'ops', 'fallen'];
    keys.forEach((k) => {
      const btn = $(`tab-${k}`);
      const panel = $(`panel-${k}`);
      const isActive = k === activeTab;
      btn.setAttribute('aria-selected', isActive ? 'true' : 'false');
      panel.hidden = !isActive;
    });
  }

  function copyWithFeedback(btn, value, defaultLabel) {
    if (!value || !navigator.clipboard) return;
    navigator.clipboard.writeText(value).then(() => {
      btn.textContent = 'Copied';
      setTimeout(() => {
        btn.textContent = defaultLabel;
      }, 1600);
    }).catch(() => {});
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

  document.addEventListener('DOMContentLoaded', () => {
    ['citizens', 'npcs', 'ops', 'fallen'].forEach((k) => {
      $(`tab-${k}`).addEventListener('click', () => switchTab(k));
    });

    $('refresh-btn').addEventListener('click', () => fetchStatus());

    $('toggle-poll-btn').addEventListener('click', (ev) => {
      autoPoll = !autoPoll;
      ev.currentTarget.setAttribute('aria-pressed', autoPoll ? 'true' : 'false');
      ev.currentTarget.textContent = autoPoll ? 'Auto 5s' : 'Paused';
      if (autoPoll) fetchStatus();
    });

    $('copy-ws-btn').addEventListener('click', (ev) => {
      copyWithFeedback(ev.currentTarget, WS_ENDPOINT, 'Copy WS URL');
    });

    $('copy-sha-btn').addEventListener('click', (ev) => {
      copyWithFeedback(ev.currentTarget, ev.currentTarget.dataset.sha || '', 'Copy SHA-256');
    });

    document.addEventListener('visibilitychange', () => {
      if (!document.hidden && autoPoll) {
        fetchStatus();
      }
    });

    schedulePolls();
    fetchStatus();
  });
})();
