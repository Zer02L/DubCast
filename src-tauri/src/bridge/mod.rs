mod media;
mod pages;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use tauri::{AppHandle, Emitter};
use tokio::net::TcpListener;

use crate::state::{AppState, BridgeInfo, VideoState};
use self::media::{handle_local_video, handle_take_audio};
use self::pages::{handle_local_player, handle_start_page};

#[derive(Clone)]
pub(super) struct BridgeCtx {
    pub(super) state: Arc<AppState>,
    pub(super) app: AppHandle,
}

#[derive(Deserialize)]
pub(super) struct TokenQuery {
    token: Option<String>,
}

#[derive(Deserialize)]
struct AdblockEventPayload {
    url: String,
    kind: Option<String>,
}

pub async fn start_bridge(state: Arc<AppState>, app: AppHandle) -> Result<BridgeInfo, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("failed to bind local bridge: {e}"))?;
    let addr: SocketAddr = listener
        .local_addr()
        .map_err(|e| format!("failed to get local bridge addr: {e}"))?;

    let token = state.bridge.read().await.token.clone();
    let info = BridgeInfo {
        port: addr.port(),
        token,
    };
    *state.bridge.write().await = info.clone();

    let ctx = BridgeCtx {
        state: Arc::clone(&state),
        app,
    };

    let router = Router::new()
        .route("/start", get(handle_start_page))
        .route(
            "/video-telemetry",
            post(handle_video_telemetry).options(handle_cors_preflight),
        )
        .route(
            "/adblock-event",
            post(handle_adblock_event).options(handle_cors_preflight),
        )
        .route("/local-player/{id}", get(handle_local_player))
        .route("/local-video/{id}", get(handle_local_video))
        .route(
            "/take-audio/{take_id}/{filename}",
            get(handle_take_audio).options(handle_cors_preflight),
        )
        .with_state(ctx);

    tokio::spawn(async move {
        if let Err(err) = axum::serve(listener, router).await {
            eprintln!("[dubcast-bridge] server stopped: {err}");
        }
    });

    Ok(info)
}

pub(super) async fn check_token(ctx: &BridgeCtx, query: &TokenQuery) -> Result<(), Response> {
    let expected = &ctx.state.bridge.read().await.token;
    if query.token.as_deref() == Some(expected.as_str()) {
        Ok(())
    } else {
        Err((StatusCode::FORBIDDEN, "forbidden").into_response())
    }
}

async fn handle_cors_preflight() -> Response {
    let mut resp = Response::new(Body::empty());
    *resp.status_mut() = StatusCode::NO_CONTENT;
    add_cors_headers(resp.headers_mut());
    resp
}

pub(super) fn add_cors_headers(headers: &mut HeaderMap) {
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, OPTIONS"),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("Content-Type"),
    );
}

pub(super) fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}


async fn handle_video_telemetry(
    State(ctx): State<BridgeCtx>,
    Query(query): Query<TokenQuery>,
    body: axum::body::Bytes,
) -> Response {
    if let Err(resp) = check_token(&ctx, &query).await {
        return resp;
    }

    if let Ok(parsed) = serde_json::from_slice::<VideoState>(&body) {
        *ctx.state.video_state.write().await = parsed.clone();
        let _ = ctx.app.emit("browser:video_state", &parsed);
    }

    let mut resp = Response::new(Body::empty());
    *resp.status_mut() = StatusCode::NO_CONTENT;
    add_cors_headers(resp.headers_mut());
    resp
}

async fn handle_adblock_event(
    State(ctx): State<BridgeCtx>,
    Query(query): Query<TokenQuery>,
    body: axum::body::Bytes,
) -> Response {
    if let Err(resp) = check_token(&ctx, &query).await {
        return resp;
    }

    if let Ok(payload) = serde_json::from_slice::<AdblockEventPayload>(&body) {
        let snap = {
            let mut ab = ctx.state.adblock.write().await;
            ab.record_external_block(
                &payload.url,
                payload.kind.as_deref().unwrap_or("network"),
                "",
            );
            ab.snapshot()
        };
        let _ = ctx.app.emit("adblock:snapshot", &snap);
    }

    let mut resp = Response::new(Body::empty());
    *resp.status_mut() = StatusCode::NO_CONTENT;
    add_cors_headers(resp.headers_mut());
    resp
}

