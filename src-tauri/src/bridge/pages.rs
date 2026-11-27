use axum::extract::{Path as AxumPath, Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};

use crate::bridge::{check_token, html_escape, BridgeCtx, TokenQuery};

pub(super) async fn handle_start_page(
    State(ctx): State<BridgeCtx>,
    Query(query): Query<TokenQuery>,
) -> Response {
    if let Err(resp) = check_token(&ctx, &query).await {
        return resp;
    }

    let cfg = ctx.state.config.read().await;
    let bookmarks_html: String = cfg
        .bookmarks
        .iter()
        .map(|b| {
            format!(
                r#"<a class="card" href="{url}">
  <div class="card-title">{title}</div>
  <div class="card-url">{url_text}</div>
  <div class="card-note">{note}</div>
</a>"#,
                url = html_escape(&b.url),
                title = html_escape(&b.title),
                url_text = html_escape(&b.url),
                note = html_escape(&b.note),
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    let blocked_count = ctx.state.adblock.read().await.blocked_total;

    let html = format!(
        r#"<!doctype html>
<html lang="ru">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>Старт — DubCast</title>
<style>
  :root {{
    color-scheme: dark;
    --bg: #0b0f14;
    --panel: #121821;
    --surface: #18202c;
    --border: #263142;
    --text: #e6edf5;
    --muted: #8b9bb0;
    --accent: #22d3ee;
    --ok: #34d399;
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    min-height: 100vh;
    background: var(--bg);
    color: var(--text);
    font-family: Inter, system-ui, -apple-system, sans-serif;
    padding: 40px 28px;
  }}
  .wrap {{ max-width: 820px; margin: 0 auto; }}
  .head {{ display: flex; justify-content: space-between; align-items: baseline; gap: 16px; margin-bottom: 24px; }}
  h1 {{ margin: 0; font-size: 22px; font-weight: 600; letter-spacing: -0.02em; }}
  .badge {{
    font-size: 12px;
    color: var(--ok);
    background: rgba(52, 211, 153, 0.12);
    border: 1px solid rgba(52, 211, 153, 0.3);
    padding: 4px 10px;
    border-radius: 6px;
    font-variant-numeric: tabular-nums;
  }}
  .subtitle {{ margin: 6px 0 0; color: var(--muted); font-size: 14px; }}
  .search-row {{
    display: flex;
    gap: 10px;
    margin-bottom: 28px;
  }}
  input {{
    flex: 1;
    background: var(--panel);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 11px 14px;
    font-size: 14px;
    outline: none;
  }}
  input:focus {{ border-color: var(--accent); }}
  button {{
    background: var(--accent);
    color: #071018;
    border: 0;
    border-radius: 6px;
    padding: 0 18px;
    font-weight: 600;
    font-size: 14px;
    cursor: pointer;
  }}
  .section-title {{
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--muted);
    margin-bottom: 12px;
  }}
  .grid {{
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 12px;
    margin-bottom: 28px;
  }}
  .card {{
    display: block;
    text-decoration: none;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 14px;
    transition: border-color 0.15s ease, background-color 0.15s ease;
  }}
  .card:hover {{ border-color: var(--accent); background: var(--surface); }}
  .card-title {{ color: var(--text); font-weight: 600; font-size: 15px; margin-bottom: 4px; }}
  .card-url {{ color: var(--accent); font-size: 12px; font-family: ui-monospace, monospace; margin-bottom: 6px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }}
  .card-note {{ color: var(--muted); font-size: 12px; line-height: 1.4; }}
  .tips {{
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 14px 16px;
    font-size: 13px;
    color: var(--muted);
    line-height: 1.55;
  }}
  .tips strong {{ color: var(--text); }}
</style>
</head>
<body>
  <div class="wrap">
    <div class="head">
      <div>
        <h1>DubCast — Браузер для озвучки аниме</h1>
        <p class="subtitle">Встроенный AdBlock очищает сайты от видеорекламы, попапов и баннеров перед записью.</p>
      </div>
      <div class="badge">AdBlock активен · Заблокировано: {blocked_count}</div>
    </div>

    <form class="search-row" id="navForm">
      <input id="urlInput" type="text" placeholder="Введите адрес сайта с аниме (например, anilibria.top или animego.org)" autofocus />
      <button type="submit">Открыть</button>
    </form>

    <div class="section-title">Быстрые закладки</div>
    <div class="grid">
      {bookmarks_html}
    </div>

    <div class="tips">
      <strong>Подсказка по работе:</strong> откройте серию в этом окне или загрузите локальный видеофайл кнопкой <strong>Файл</strong> в верхней панели.
      При нажатии <strong>Запись (REC)</strong> видео автоматически стартует и приглушается, а каждый участник голосового канала Discord пишется на отдельную дорожку WAV.
    </div>
  </div>
  <script>
    document.getElementById('navForm').addEventListener('submit', function(e) {{
      e.preventDefault();
      var raw = document.getElementById('urlInput').value.trim();
      if (!raw) return;
      if (!/^https?:\/\//i.test(raw)) raw = 'https://' + raw;
      window.location.href = raw;
    }});
  </script>
</body>
</html>"#
    );

    Html(html).into_response()
}


pub(super) async fn handle_local_player(
    State(ctx): State<BridgeCtx>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<TokenQuery>,
) -> Response {
    if let Err(resp) = check_token(&ctx, &query).await {
        return resp;
    }

    let path = {
        let map = ctx.state.local_videos.read().await;
        map.get(&id).cloned()
    };
    let Some(path) = path else {
        return (StatusCode::NOT_FOUND, "Локальное видео не найдено").into_response();
    };

    let filename = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "video.mp4".to_string());
    let video_src = ctx.state.bridge.read().await.local_video_url(&id);

    let html = format!(
        r#"<!doctype html>
<html lang="ru">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>{filename} — DubCast Player</title>
<style>
  :root {{ color-scheme: dark; }}
  body {{
    margin: 0;
    background: #070a0e;
    color: #e6edf5;
    font-family: Inter, system-ui, sans-serif;
    display: flex;
    flex-direction: column;
    height: 100vh;
    overflow: hidden;
  }}
  .bar {{
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 14px;
    background: #10161f;
    border-bottom: 1px solid #222d3d;
    font-size: 12px;
    color: #93a4b8;
  }}
  .bar strong {{ color: #e6edf5; font-weight: 600; }}
  .stage {{
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 0;
    background: #000;
  }}
  video {{
    width: 100%;
    height: 100%;
    max-height: 100%;
    object-fit: contain;
    outline: none;
  }}
</style>
</head>
<body>
  <div class="bar">
    <span>Локальное видео: <strong>{filename}</strong></span>
    <span>Пробел — пауза · ←/→ ±5с · [ / ] скорость</span>
  </div>
  <div class="stage">
    <video id="dubVideo" src="{video_src}" controls preload="metadata"></video>
  </div>
  <script>
    const v = document.getElementById('dubVideo');
    window.addEventListener('keydown', (e) => {{
      if (e.target && (e.target.tagName === 'INPUT' || e.target.tagName === 'TEXTAREA')) return;
      if (e.code === 'Space') {{
        e.preventDefault();
        if (v.paused) v.play(); else v.pause();
      }} else if (e.code === 'ArrowLeft') {{
        e.preventDefault();
        v.currentTime = Math.max(0, v.currentTime - 5);
      }} else if (e.code === 'ArrowRight') {{
        e.preventDefault();
        v.currentTime = Math.min(v.duration || v.currentTime + 5, v.currentTime + 5);
      }} else if (e.key === '[') {{
        v.playbackRate = Math.max(0.5, Number((v.playbackRate - 0.1).toFixed(2)));
      }} else if (e.key === ']') {{
        v.playbackRate = Math.min(2.0, Number((v.playbackRate + 0.1).toFixed(2)));
      }}
    }});
  </script>
</body>
</html>"#,
        filename = html_escape(&filename),
        video_src = html_escape(&video_src)
    );

    Html(html).into_response()
}

