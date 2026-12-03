use crate::adblock::AdblockState;
use crate::state::BridgeInfo;
use super::rules::{ANIME_AD_PATH_RULES, ANIME_SITE_HOSTS};

impl AdblockState {
    pub fn build_injected_script(&self, bridge: &BridgeInfo) -> String {
        // Pass the vectors straight into the JSON payload: the old code
        // serialized them to a string only to parse them back immediately.
        let cfg_payload = serde_json::json!({
            "enabled": self.config.enabled,
            "popups": self.config.popups,
            "banners": self.config.banners,
            "videoAds": self.config.video_ads,
            "ruAnimeAds": self.config.ru_anime_ads,
            "domains": self.active_domain_substrings(),
            "whitelist": self.config.whitelist_domains,
            "adPaths": ANIME_AD_PATH_RULES.to_vec(),
            "animeHosts": ANIME_SITE_HOSTS.to_vec(),
        });
        let cfg_json = cfg_payload.to_string();
        let telemetry_url = format!("{}/video-telemetry?token={}", bridge.base_url(), bridge.token);
        let adblock_event_url = format!("{}/adblock-event?token={}", bridge.base_url(), bridge.token);

        format!(
            r#"(() => {{
  if (window.__dubcastInjected) return;
  window.__dubcastInjected = true;

  // WebKitGTK 2.54 aborts in FrameRenderer::graphicsLayerFactory() when a page
  // calls document.startViewTransition() inside a reparented multi-webview
  // window. Keep the API shape but apply the DOM update synchronously so sites
  // keep working without crashing the WebProcess.
  try {{
    Object.defineProperty(Document.prototype, 'startViewTransition', {{
      configurable: false,
      writable: false,
      value: function (updateCallback) {{
        let markUpdated;
        const updateCallbackDone = new Promise((resolve) => {{ markUpdated = resolve; }});
        try {{
          const result = typeof updateCallback === 'function' ? updateCallback() : undefined;
          Promise.resolve(result).then(markUpdated, markUpdated);
        }} catch (_) {{
          markUpdated();
        }}
        return {{
          ready: Promise.resolve(),
          updateCallbackDone,
          finished: updateCallbackDone.then(() => {{}})
        }};
      }}
    }});
  }} catch (_) {{}}

  let cfg = {cfg_json};
  const telemetryUrl = {telemetry_url_json};
  const reportUrl = {adblock_event_url_json};
  const nativeFetch = typeof window.fetch === 'function' ? window.fetch.bind(window) : null;

  const isWhitelisted = () => {{
    try {{
      const host = (location.hostname || '').toLowerCase();
      if (!host || host === '127.0.0.1' || host === 'localhost') return true;
      return (cfg.whitelist || []).some((d) => {{
        const c = String(d || '').trim().replace(/^\.+/, '').toLowerCase();
        return c && (host === c || host.endsWith('.' + c));
      }});
    }} catch (_) {{ return false; }}
  }};

  const isAnimeSite = () => {{
    try {{
      const host = (location.hostname || '').toLowerCase();
      return (cfg.animeHosts || []).some((h) => host === h || host.endsWith('.' + h));
    }} catch (_) {{ return false; }}
  }};

  const recentReports = new Map();
  let reportWindowStart = 0;
  let reportWindowCount = 0;

  const reportBlocked = (url, kind) => {{
    if (!nativeFetch || !reportUrl) return;
    const cleanUrl = String(url || '').slice(0, 300);
    if (!cleanUrl) return;
    const cleanKind = String(kind || 'network');
    const now = Date.now();
    const dedupKey = cleanKind + '|' + cleanUrl;
    const prevTs = recentReports.get(dedupKey);
    if (prevTs !== undefined && (now - prevTs) < 5000) return;
    if (recentReports.size >= 128) {{
      const oldestKey = recentReports.keys().next().value;
      if (oldestKey !== undefined) recentReports.delete(oldestKey);
    }}
    recentReports.set(dedupKey, now);

    if (now - reportWindowStart >= 1000) {{
      reportWindowStart = now;
      reportWindowCount = 0;
    }}
    if (reportWindowCount >= 15) return;
    reportWindowCount += 1;

    try {{
      nativeFetch(reportUrl, {{
        method: 'POST',
        headers: {{ 'Content-Type': 'text/plain;charset=UTF-8' }},
        body: JSON.stringify({{ url: cleanUrl, kind: cleanKind }})
      }}).catch(() => {{}});
    }} catch (_) {{}}
  }};

  const shouldBlockUrl = (raw, kind) => {{
    if (!cfg.enabled || isWhitelisted()) return false;
    const s = String(raw || '').toLowerCase();
    if (!s || s.startsWith('http://127.0.0.1') || s.startsWith('http://localhost') || s.startsWith('blob:') || s.startsWith('data:')) return false;
    let blocked = false;
    if (cfg.videoAds && (/(\/vast\.xml|vpaid.*\.js|preroll.*\.mp4|midroll.*\.mp4|imasdk\.googleapis\.com)/i.test(s))) blocked = true;
    if (!blocked && (cfg.domains || []).some((dom) => dom && s.includes(dom))) blocked = true;
    if (!blocked && isAnimeSite() && (cfg.adPaths || []).some((p) => p && s.includes(p))) blocked = true;
    if (blocked) reportBlocked(s, kind || 'network');
    return blocked;
  }};

  // 1. Popup shield
  const origOpen = window.open;
  window.open = function(url, target, features) {{
    if (cfg.enabled && cfg.popups && !isWhitelisted()) {{
      if (!url || shouldBlockUrl(url, 'popup')) {{
        return null;
      }}
    }}
    return origOpen ? origOpen.call(window, url, target, features) : null;
  }};

  // Ad links frequently open popunders through a plain <a target="_blank">.
  document.addEventListener('click', (e) => {{
    if (!cfg.enabled || !cfg.popups || isWhitelisted()) return;
    const target = e.target && e.target.closest ? e.target.closest('a') : null;
    if (!target) return;
    const href = target.href || target.getAttribute('href') || '';
    if (shouldBlockUrl(href, 'popup')) {{
      e.preventDefault();
      e.stopPropagation();
    }}
  }}, true);

  // 2. Fetch & XHR ad request blocking
  if (nativeFetch) {{
    window.fetch = function(input, init) {{
      try {{
        const reqUrl = typeof input === 'string' ? input : (input && input.url) || '';
        if (shouldBlockUrl(reqUrl)) {{
          return Promise.resolve(new Response('', {{ status: 204, statusText: 'Blocked by DubCast' }}));
        }}
      }} catch (_) {{}}
      return nativeFetch.apply(window, arguments);
    }};
  }}

  const origXhrOpen = XMLHttpRequest.prototype.open;
  const origXhrSend = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open = function(method, url) {{
    this.__dubcastBlocked = shouldBlockUrl(url);
    return origXhrOpen.apply(this, arguments);
  }};
  XMLHttpRequest.prototype.send = function() {{
    if (this.__dubcastBlocked) {{
      try {{
        Object.defineProperty(this, 'status', {{ value: 204 }});
        Object.defineProperty(this, 'readyState', {{ value: 4 }});
      }} catch (_) {{}}
      return;
    }}
    return origXhrSend.apply(this, arguments);
  }};

  // 3. Cosmetic CSS + click-hijack trap cleanup
  const STYLE_ID = 'dubcast-adblock-style';
  const COSMETIC_CSS = `
    ins.adsbygoogle, [id^="google_ads_"], [id*="adfox"], [class*="adfox"],
    .vast-blocker, .video-ads, .ytp-ad-module, .ad-overlay, .ads-banner,
    [class*="branding-bg"], [id*="teaser"], [class*="teaser-block"],
    [class*="anti-adblock"], [id*="anti-adblock"], [class*="adblock-modal"],
    iframe[src*="adfox"], iframe[src*="doubleclick"], iframe[src*="googlesyndication"],
    iframe[src*="popads"], iframe[src*="adsterra"], iframe[src*="mgid"],
    a[href*="1xbet"], a[href*="melbet"], a[href*="fonbet"], a[href*="vavada"], a[href*="mostbet"] {{
      display: none !important;
      visibility: hidden !important;
      pointer-events: none !important;
    }}
  `;

  // AnimeGO injects banner containers with generic "ad"/"banner" class names.
  // Match whole tokens so "download", "badge", "fade" etc. are not affected.
  const AD_NODE_RE = /(^|[\s_\-])(ad|ads|advert|advertisement|banner|promo|popunder|clickunder|reklam|rek)([\s_\-]|$)/i;
  let checkedAdNodes = new WeakSet();
  let checkedOverlayNodes = new WeakSet();

  const collectUniqueRoots = (roots) => {{
    if (!roots || !roots.length) return [];
    const unique = [];
    const seen = new Set();
    for (let i = 0; i < roots.length; i += 1) {{
      const node = roots[i];
      if (!node || node.nodeType !== 1 || !node.isConnected) continue;
      if (node === document.body || node === document.documentElement) {{
        return document.body ? [document.body] : [];
      }}
      if (!seen.has(node)) {{
        seen.add(node);
        unique.push(node);
        if (unique.length > 60) {{
          return document.body ? [document.body] : [];
        }}
      }}
    }}
    return unique;
  }};

  const hideAdNodes = (roots) => {{
    if (!cfg.enabled || !cfg.banners || isWhitelisted()) return;
    const candidates = [];
    const consider = (el) => {{
      if (!el || checkedAdNodes.has(el)) return;
      checkedAdNodes.add(el);
      if (!el.style) return;
      const tag = el.tagName;
      if (tag === 'VIDEO' || tag === 'BODY' || tag === 'HTML') return;
      const cls = typeof el.className === 'string' ? el.className : '';
      const id = el.id || '';
      if (!AD_NODE_RE.test(cls) && !AD_NODE_RE.test(id)) return;
      if (el.querySelector && el.querySelector('video')) return;
      candidates.push({{ el, label: (id || cls).slice(0, 80) }});
    }};

    for (let i = 0; i < roots.length; i += 1) {{
      const root = roots[i];
      consider(root);
      if (root.querySelectorAll) {{
        const list = root.querySelectorAll('[class], [id]');
        for (let j = 0; j < list.length; j += 1) {{
          consider(list[j]);
        }}
      }}
    }}

    if (!candidates.length) return;

    // Batch all layout reads before applying display:none writes.
    const vw = window.innerWidth || 1280;
    const vh = window.innerHeight || 720;
    const maxArea = vw * vh * 0.9;
    const toHide = [];
    for (let i = 0; i < candidates.length; i += 1) {{
      const item = candidates[i];
      const r = item.el.getBoundingClientRect();
      if (r.width * r.height <= maxArea) {{
        toHide.push(item);
      }}
    }}

    for (let i = 0; i < toHide.length; i += 1) {{
      const item = toHide[i];
      item.el.style.setProperty('display', 'none', 'important');
      reportBlocked('cosmetic:' + item.label, 'cosmetic');
    }}
  }};

  const hideClickHijacks = (roots) => {{
    if (!cfg.enabled || !cfg.popups || isWhitelisted()) return;
    const candidates = [];
    const consider = (el) => {{
      if (!el || checkedOverlayNodes.has(el)) return;
      checkedOverlayNodes.add(el);
      if (!el.style) return;
      const tag = el.tagName;
      if (tag !== 'DIV' && tag !== 'A') return;
      if ((el.textContent || '').trim().length >= 40) return;
      if (el.querySelector && el.querySelector('video, iframe')) return;
      candidates.push(el);
    }};

    for (let i = 0; i < roots.length; i += 1) {{
      const root = roots[i];
      consider(root);
      if (root.querySelectorAll) {{
        const list = root.querySelectorAll('div, a');
        for (let j = 0; j < list.length; j += 1) {{
          consider(list[j]);
        }}
      }}
    }}

    if (!candidates.length) return;

    // Batch getComputedStyle and getBoundingClientRect reads before style writes.
    const vw = window.innerWidth || 1280;
    const vh = window.innerHeight || 720;
    const minW = vw * 0.75;
    const minH = vh * 0.75;
    const toHide = [];
    for (let i = 0; i < candidates.length; i += 1) {{
      const el = candidates[i];
      const st = getComputedStyle(el);
      const z = parseInt(st.zIndex || '0', 10);
      if ((st.position === 'fixed' || st.position === 'absolute') && z >= 999) {{
        const transparent = parseFloat(st.opacity || '1') < 0.25 || st.backgroundColor === 'rgba(0, 0, 0, 0)';
        if (transparent) {{
          const r = el.getBoundingClientRect();
          if (r.width >= minW && r.height >= minH) {{
            toHide.push(el);
          }}
        }}
      }}
    }}

    for (let i = 0; i < toHide.length; i += 1) {{
      toHide[i].style.setProperty('display', 'none', 'important');
    }}
  }};

  const applyCosmetics = (roots) => {{
    const existing = document.getElementById(STYLE_ID);
    if (!cfg.enabled || isWhitelisted()) {{
      if (existing) existing.remove();
      return;
    }}
    if (!cfg.banners) {{
      if (existing) existing.remove();
    }} else if (!existing && document.head) {{
      const st = document.createElement('style');
      st.id = STYLE_ID;
      st.textContent = COSMETIC_CSS;
      document.head.appendChild(st);
    }}

    const effectiveRoots = roots
      ? collectUniqueRoots(roots)
      : (document.body ? [document.body] : []);
    if (!effectiveRoots.length) return;

    if (cfg.banners) hideAdNodes(effectiveRoots);
    if (cfg.popups) hideClickHijacks(effectiveRoots);
  }};

  window.__dubcastSetAdblockConfig = (next) => {{
    cfg = Object.assign(cfg, next || {{}});
    checkedAdNodes = new WeakSet();
    checkedOverlayNodes = new WeakSet();
    applyCosmetics();
  }};

  // 4. Video sync + ducking bridge
  let ducked = false;
  let savedVolume = null;
  let telemetryInFlight = false;
  let lastTelemetryKey = '';
  let lastTelemetryAt = 0;

  const findPrimaryVideo = () => {{
    const list = document.querySelectorAll('video');
    const len = list.length;
    if (len === 0) return null;
    if (len === 1) return list[0];
    let best = list[0];
    let bestArea = -1;
    for (let i = 0; i < len; i += 1) {{
      const el = list[i];
      const r = el.getBoundingClientRect();
      const area = r.width * r.height;
      if (area > bestArea) {{
        bestArea = area;
        best = el;
      }}
    }}
    return best;
  }};

  const sendTelemetry = (force = false) => {{
    if (!nativeFetch || !telemetryUrl) return;
    if (telemetryInFlight && !force) return;
    const v = findPrimaryVideo();
    const payload = v ? {{
      hasVideo: true,
      currentTime: Number.isFinite(v.currentTime) ? v.currentTime : 0,
      duration: Number.isFinite(v.duration) ? v.duration : 0,
      paused: Boolean(v.paused),
      playbackRate: Number.isFinite(v.playbackRate) ? v.playbackRate : 1,
      muted: Boolean(v.muted),
      volume: Number.isFinite(v.volume) ? v.volume : 1,
      pageTitle: document.title || '',
      ducked
    }} : {{
      hasVideo: false,
      currentTime: 0,
      duration: 0,
      paused: true,
      playbackRate: 1,
      muted: false,
      volume: 1,
      pageTitle: document.title || '',
      ducked
    }};

    const key = [
      payload.hasVideo ? 1 : 0,
      Math.round(payload.currentTime * 10),
      Math.round(payload.duration * 10),
      payload.paused ? 1 : 0,
      payload.playbackRate,
      payload.muted ? 1 : 0,
      Math.round(payload.volume * 100),
      payload.pageTitle,
      payload.ducked ? 1 : 0
    ].join('|');
    const now = Date.now();
    if (!force && key === lastTelemetryKey && (now - lastTelemetryAt) < 5000) return;

    lastTelemetryKey = key;
    lastTelemetryAt = now;
    telemetryInFlight = true;
    try {{
      nativeFetch(telemetryUrl, {{
        method: 'POST',
        headers: {{ 'Content-Type': 'text/plain;charset=UTF-8' }},
        body: JSON.stringify(payload)
      }}).catch(() => {{}}).finally(() => {{
        telemetryInFlight = false;
      }});
    }} catch (_) {{
      telemetryInFlight = false;
    }}
  }};

  window.__dubcastVideo = {{
    control(action, value) {{
      const v = findPrimaryVideo();
      if (!v) return false;
      if (action === 'play') {{ v.play().catch(() => {{}}); }}
      else if (action === 'pause') {{ v.pause(); }}
      else if (action === 'toggle') {{ if (v.paused) v.play().catch(() => {{}}); else v.pause(); }}
      else if (action === 'seek_delta') {{
        const next = Math.max(0, (v.currentTime || 0) + Number(value || 0));
        v.currentTime = Number.isFinite(v.duration) ? Math.min(v.duration, next) : next;
      }} else if (action === 'seek_to') {{
        v.currentTime = Math.max(0, Number(value || 0));
      }} else if (action === 'set_rate') {{
        v.playbackRate = Math.min(2.0, Math.max(0.5, Number(value || 1)));
      }} else if (action === 'duck_on') {{
        if (!ducked) {{
          savedVolume = Number.isFinite(v.volume) ? v.volume : 1;
          ducked = true;
        }}
        v.volume = Math.min(1, Math.max(0, Number(value ?? 0.22)));
      }} else if (action === 'duck_off') {{
        if (ducked) {{
          v.volume = savedVolume !== null ? savedVolume : 1;
          savedVolume = null;
          ducked = false;
        }}
      }}
      sendTelemetry(true);
      return true;
    }}
  }};

  const boot = () => {{
    applyCosmetics();
    sendTelemetry(true);

    const pendingRoots = new Set();
    let flushTimer = null;
    const scheduleFlush = () => {{
      if (flushTimer !== null) return;
      flushTimer = setTimeout(() => {{
        flushTimer = null;
        if (!pendingRoots.size) return;
        const batch = Array.from(pendingRoots);
        pendingRoots.clear();
        applyCosmetics(batch);
      }}, 180);
    }};

    const obs = new MutationObserver((records) => {{
      for (let i = 0; i < records.length; i += 1) {{
        const added = records[i].addedNodes;
        for (let j = 0; j < added.length; j += 1) {{
          const node = added[j];
          if (node && node.nodeType === 1 && node.id !== STYLE_ID) {{
            pendingRoots.add(node);
          }}
        }}
      }}
      if (pendingRoots.size > 80) {{
        pendingRoots.clear();
        if (document.body) pendingRoots.add(document.body);
      }}
      if (pendingRoots.size > 0) scheduleFlush();
    }});
    if (document.documentElement) {{
      obs.observe(document.documentElement, {{ childList: true, subtree: true }});
    }}
    setInterval(() => sendTelemetry(false), 400);
  }};

  if (document.readyState === 'loading') {{
    document.addEventListener('DOMContentLoaded', boot, {{ once: true }});
  }} else {{
    boot();
  }}
}})();"#,
            cfg_json = cfg_json,
            telemetry_url_json = serde_json::to_string(&telemetry_url).unwrap_or_else(|_| "\"\"".to_string()),
            adblock_event_url_json = serde_json::to_string(&adblock_event_url).unwrap_or_else(|_| "\"\"".to_string()),
        )
    }
}
