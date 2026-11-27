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

  let cfg = {cfg_json};
  const telemetryUrl = {telemetry_url_json};
  const reportUrl = {adblock_event_url_json};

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

  const reportBlocked = (url, kind) => {{
    try {{
      fetch(reportUrl + '&kind=' + encodeURIComponent(kind || 'network') +
            '&url=' + encodeURIComponent(String(url || '').slice(0, 300)),
            {{ method: 'POST', keepalive: true }}).catch(() => {{}});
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
  if (typeof window.fetch === 'function') {{
    const origFetch = window.fetch;
    window.fetch = function(input, init) {{
      try {{
        const reqUrl = typeof input === 'string' ? input : (input && input.url) || '';
        if (shouldBlockUrl(reqUrl)) {{
          return Promise.resolve(new Response('', {{ status: 204, statusText: 'Blocked by DubCast' }}));
        }}
      }} catch (_) {{}}
      return origFetch.apply(this, arguments);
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
  const hideAdNodes = () => {{
    if (!cfg.enabled || !cfg.banners || isWhitelisted()) return;
    const vw = window.innerWidth || 1280;
    const vh = window.innerHeight || 720;
    document.querySelectorAll('body *').forEach((el) => {{
      if (el.dataset && el.dataset.dubcastAdChecked) return;
      if (el.dataset) el.dataset.dubcastAdChecked = '1';
      if (!el.style) return;
      const cls = typeof el.className === 'string' ? el.className : '';
      const id = el.id || '';
      if (!AD_NODE_RE.test(cls) && !AD_NODE_RE.test(id)) return;
      if (el.tagName === 'VIDEO' || el.querySelector('video')) return;
      const r = el.getBoundingClientRect();
      if (r.width * r.height > vw * vh * 0.9) return;
      el.style.setProperty('display', 'none', 'important');
      reportBlocked('cosmetic:' + (id || cls).slice(0, 80), 'cosmetic');
    }});
  }};

  const applyCosmetics = () => {{
    const existing = document.getElementById(STYLE_ID);
    if (!cfg.enabled || !cfg.banners || isWhitelisted()) {{
      if (existing) existing.remove();
      return;
    }}
    if (!existing && document.head) {{
      const st = document.createElement('style');
      st.id = STYLE_ID;
      st.textContent = COSMETIC_CSS;
      document.head.appendChild(st);
    }}
    hideAdNodes();
    if (!cfg.popups) return;
    const vw = window.innerWidth || 1280;
    const vh = window.innerHeight || 720;
    document.querySelectorAll('div, a').forEach((el) => {{
      if (el.dataset && el.dataset.dubcastChecked) return;
      const st = getComputedStyle(el);
      const z = parseInt(st.zIndex || '0', 10);
      if ((st.position === 'fixed' || st.position === 'absolute') && z >= 999) {{
        const r = el.getBoundingClientRect();
        const coversScreen = r.width >= vw * 0.75 && r.height >= vh * 0.75;
        const hasVideo = el.querySelector('video, iframe');
        const txtLen = (el.innerText || '').trim().length;
        if (coversScreen && !hasVideo && txtLen < 40 && (parseFloat(st.opacity || '1') < 0.25 || st.backgroundColor === 'rgba(0, 0, 0, 0)')) {{
          el.style.setProperty('display', 'none', 'important');
        }}
      }}
      if (el.dataset) el.dataset.dubcastChecked = '1';
    }});
  }};

  window.__dubcastSetAdblockConfig = (next) => {{
    cfg = Object.assign(cfg, next || {{}});
    applyCosmetics();
  }};

  // 4. Video sync + ducking bridge
  let ducked = false;
  let savedVolume = null;

  const findPrimaryVideo = () => {{
    const list = Array.from(document.querySelectorAll('video'));
    if (!list.length) return null;
    return list.sort((a, b) => {{
      const ra = a.getBoundingClientRect();
      const rb = b.getBoundingClientRect();
      return (rb.width * rb.height) - (ra.width * ra.height);
    }})[0];
  }};

  const sendTelemetry = () => {{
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
    try {{
      fetch(telemetryUrl, {{
        method: 'POST',
        headers: {{ 'Content-Type': 'text/plain;charset=UTF-8' }},
        body: JSON.stringify(payload),
        keepalive: true
      }}).catch(() => {{}});
    }} catch (_) {{}}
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
      sendTelemetry();
      return true;
    }}
  }};

  const boot = () => {{
    applyCosmetics();
    sendTelemetry();
    const obs = new MutationObserver(() => applyCosmetics());
    if (document.documentElement) {{
      obs.observe(document.documentElement, {{ childList: true, subtree: true }});
    }}
    setInterval(sendTelemetry, 400);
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
