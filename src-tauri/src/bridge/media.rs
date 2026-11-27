use std::path::{Component, Path, PathBuf};

use axum::body::Body;
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

use crate::bridge::{add_cors_headers, check_token, BridgeCtx, TokenQuery};

fn guess_video_mime(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("mp4") | Some("m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mkv") => "video/x-matroska",
        Some("mov") => "video/quicktime",
        Some("avi") => "video/x-msvideo",
        _ => "application/octet-stream",
    }
}

fn parse_byte_range(header_val: &str, total_len: u64) -> Option<(u64, u64)> {
    let raw = header_val.strip_prefix("bytes=")?;
    let (start_str, end_str) = raw.split_once('-')?;
    if total_len == 0 {
        return None;
    }
    if start_str.is_empty() {
        let suffix = end_str.parse::<u64>().ok()?;
        let start = total_len.saturating_sub(suffix);
        return Some((start, total_len - 1));
    }
    let start = start_str.parse::<u64>().ok()?;
    if start >= total_len {
        return None;
    }
    let end = if end_str.is_empty() {
        total_len - 1
    } else {
        end_str.parse::<u64>().ok()?.min(total_len - 1)
    };
    if start <= end {
        Some((start, end))
    } else {
        None
    }
}

pub(super) async fn handle_local_video(
    State(ctx): State<BridgeCtx>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<TokenQuery>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    if let Err(resp) = check_token(&ctx, &query).await {
        return resp;
    }

    let path = {
        let map = ctx.state.local_videos.read().await;
        map.get(&id).cloned()
    };
    let Some(path) = path else {
        return (StatusCode::NOT_FOUND, "video not registered").into_response();
    };

    let Ok(meta) = tokio::fs::metadata(&path).await else {
        return (StatusCode::NOT_FOUND, "video file missing").into_response();
    };
    let total_len = meta.len();
    let mime = guess_video_mime(&path);

    let range_header = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    if let Some(range_str) = range_header {
        let Some((start, end)) = parse_byte_range(&range_str, total_len) else {
            return Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{total_len}"))
                .body(Body::empty())
                .unwrap_or_else(|_| StatusCode::RANGE_NOT_SATISFIABLE.into_response());
        };

        let chunk_len = end - start + 1;
        let Ok(mut file) = tokio::fs::File::open(&path).await else {
            return (StatusCode::INTERNAL_SERVER_ERROR, "open failed").into_response();
        };
        if file.seek(std::io::SeekFrom::Start(start)).await.is_err() {
            return (StatusCode::INTERNAL_SERVER_ERROR, "seek failed").into_response();
        }
        let limited = file.take(chunk_len);
        let stream = ReaderStream::new(limited);

        return Response::builder()
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_TYPE, mime)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_LENGTH, chunk_len.to_string())
            .header(
                header::CONTENT_RANGE,
                format!("bytes {start}-{end}/{total_len}"),
            )
            .body(if method == Method::HEAD {
                Body::empty()
            } else {
                Body::from_stream(stream)
            })
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }

    let Ok(file) = tokio::fs::File::open(&path).await else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "open failed").into_response();
    };
    let stream = ReaderStream::new(file);

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, total_len.to_string())
        .body(if method == Method::HEAD {
            Body::empty()
        } else {
            Body::from_stream(stream)
        })
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn is_safe_segment(seg: &str) -> bool {
    !seg.is_empty()
        && !seg.contains("..")
        && !seg.contains('/')
        && !seg.contains('\\')
        && Path::new(seg)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

pub(super) async fn handle_take_audio(
    State(ctx): State<BridgeCtx>,
    AxumPath((take_id, filename)): AxumPath<(String, String)>,
    Query(query): Query<TokenQuery>,
) -> Response {
    if let Err(resp) = check_token(&ctx, &query).await {
        return resp;
    }
    if !is_safe_segment(&take_id) || !is_safe_segment(&filename) {
        return (StatusCode::BAD_REQUEST, "invalid path segment").into_response();
    }

    let root = ctx.state.recordings_dir_path().await;
    let Some(take_dir) = crate::audio::exporter::find_take_dir_by_id(&root, &take_id) else {
        return (StatusCode::NOT_FOUND, "take not found").into_response();
    };

    let target = PathBuf::from(&take_dir).join(&filename);
    let Ok(canon_root) = tokio::fs::canonicalize(&root).await else {
        return (StatusCode::NOT_FOUND, "recordings root missing").into_response();
    };
    let Ok(canon_target) = tokio::fs::canonicalize(&target).await else {
        return (StatusCode::NOT_FOUND, "audio stem missing").into_response();
    };
    if !canon_target.starts_with(&canon_root) {
        return (StatusCode::FORBIDDEN, "path traversal blocked").into_response();
    }

    let Ok(meta) = tokio::fs::metadata(&canon_target).await else {
        return (StatusCode::NOT_FOUND, "audio stem missing").into_response();
    };
    let Ok(file) = tokio::fs::File::open(&canon_target).await else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "open failed").into_response();
    };

    let stream = ReaderStream::new(file);
    let mut resp = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "audio/wav")
        .header(header::CONTENT_LENGTH, meta.len().to_string())
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    add_cors_headers(resp.headers_mut());
    resp
}
