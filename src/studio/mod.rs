mod api;
mod workspace;

use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Request, State},
    http::{HeaderValue, Method, StatusCode, Uri, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use std::{error::Error, io::Write, net::Ipv4Addr, path::PathBuf, process::Command, sync::Arc};
use tokio::net::TcpListener;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub fn run(args: &[String]) -> Result<()> {
    let mut port = 0;
    let mut open = false;
    let mut directory = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => port = args.next().ok_or("expected port number")?.parse()?,
            "--open" => open = true,
            name if directory.is_none() && !name.starts_with('-') => {
                directory = Some(PathBuf::from(name))
            }
            _ => return Err("usage: jade-facet studio [DIR] [--port PORT] [--open]".into()),
        }
    }
    let root = directory.unwrap_or_else(|| PathBuf::from("facet-data"));
    workspace::initialize(&root)?;
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(4)
        .enable_all()
        .build()?
        .block_on(serve(root, port, open))
}

async fn serve(root: PathBuf, port: u16, open: bool) -> Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    let host = listener.local_addr()?.to_string();
    let url = format!("http://{host}/");
    let app = Router::new()
        .route("/api", post(dispatch))
        .route(
            "/import/{format}",
            post(import).layer(DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .fallback(get(asset))
        .layer(DefaultBodyLimit::max(64 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(host, local_only))
        .with_state(Arc::new(root));
    println!("{url}");
    std::io::stdout().flush()?;
    if open {
        open_browser(&url);
    }
    axum::serve(listener, app).await?;
    Ok(())
}

fn open_browser(url: &str) {
    #[cfg(target_os = "macos")]
    let mut cmd = Command::new("open");
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut cmd = Command::new("xdg-open");
    if let Err(error) = cmd.arg(url).status() {
        eprintln!("ブラウザで {url} を開いてください。{error}");
    }
}

async fn local_only(State(host): State<String>, req: Request, next: Next) -> Response {
    let headers = req.headers();
    if headers.get(header::HOST).and_then(|h| h.to_str().ok()) != Some(&host)
        || (req.method() == Method::POST
            && (headers.get(header::ORIGIN).and_then(|h| h.to_str().ok())
                != Some(&format!("http://{host}"))
                || headers.get("x-facet").and_then(|h| h.to_str().ok()) != Some("studio")))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CONTENT_SECURITY_POLICY,HeaderValue::from_static(
        "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'; object-src 'none'; base-uri 'none'; form-action 'none'"));
    response
}

async fn dispatch(State(root): State<Arc<PathBuf>>, body: Bytes) -> Response {
    blocking(move || api::handle(&root, &body)).await
}

async fn import(Path(format): Path<String>, body: Bytes) -> Response {
    blocking(move || {
        let sheets = facet_formats::read(&format!("upload.{format}"), &body)?;
        json(&sheets)
    })
    .await
}

async fn blocking(f: impl FnOnce() -> Result<Response> + Send + 'static) -> Response {
    tokio::task::spawn_blocking(move || {
        f().unwrap_or_else(|error| {
            let message = error.to_string();
            let status = if message.starts_with("expected revision ") {
                StatusCode::CONFLICT
            } else {
                StatusCode::UNPROCESSABLE_ENTITY
            };
            (status, message).into_response()
        })
    })
    .await
    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn json(value: &impl serde::Serialize) -> Result<Response> {
    Ok(content("application/json", serde_json::to_vec(value)?))
}

fn content(kind: &'static str, bytes: impl IntoResponse) -> Response {
    ([(header::CONTENT_TYPE, kind)], bytes).into_response()
}

async fn asset(uri: Uri) -> Response {
    let (kind, body) = match uri.path() {
        "/" => (
            "text/html; charset=utf-8",
            include_str!("../../web/index.html"),
        ),
        "/style.css" => (
            "text/css; charset=utf-8",
            include_str!("../../web/style.css"),
        ),
        "/icon.svg" => ("image/svg+xml", include_str!("../../web/icon.svg")),
        "/allocation.js" => ("text/javascript", include_str!("../../web/allocation.js")),
        "/app.js" => ("text/javascript", include_str!("../../web/app.js")),
        "/common.js" => ("text/javascript", include_str!("../../web/common.js")),
        "/shell.js" => ("text/javascript", include_str!("../../web/shell.js")),
        "/selection.mjs" => ("text/javascript", include_str!("../../web/selection.mjs")),
        "/match.js" => ("text/javascript", include_str!("../../web/match.js")),
        "/books.js" => ("text/javascript", include_str!("../../web/books.js")),
        "/data.js" => ("text/javascript", include_str!("../../web/data.js")),
        "/refresh.mjs" => ("text/javascript", include_str!("../../web/refresh.mjs")),
        "/report.js" => ("text/javascript", include_str!("../../web/report.js")),
        "/rules.js" => ("text/javascript", include_str!("../../web/rules.js")),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    content(kind, body)
}
