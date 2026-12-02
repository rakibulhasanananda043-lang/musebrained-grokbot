//! botd: the server. Owns Bots, chats, memory files, and routines; runs each Bot
//! on its harness (Claude Code, Codex, or Pi); serves the web app and its API.

mod adapters;
mod cron;
mod db;
mod runner;
mod screen;

use axum::extract::ws::{Message as WsMessage, WebSocketUpgrade};
use axum::extract::{FromRequest, Path, Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, delete, get, patch, post};
use axum::{Json, Router};
use db::{BotPatch, Db};
use runner::{App, Config};
use serde_json::{json, Value};
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt;

type AppState = Arc<App>;

static PASSWORD: OnceLock<String> = OnceLock::new();
static WEB_DIR: OnceLock<Option<PathBuf>> = OnceLock::new();

const COLORS: [&str; 12] = ["#171717", "#906032", "#e61336", "#e85217", "#e68719", "#21d165", "#21c193", "#1e7bf2", "#7e3ff2", "#e61388", "#6a6a6a", "#ffffff"];
const SHAPES: [&str; 8] = ["circle", "pebble", "squircle", "capsule", "triangle", "hexagon", "cloud", "droplet"];
const EXPRESSIONS: [&str; 16] = ["neutral", "attentive", "surprised", "excited", "happy", "laughing", "angry", "sad", "scared", "suspicious", "confused", "curious", "proud", "shy", "unimpressed", "sleepy"];

fn env(key: &str, default: &str) -> String {
    std::env::var(key).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| default.into())
}

pub fn random_bytes(n: usize) -> Vec<u8> {
    use std::io::Read;
    let mut b = vec![0u8; n];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).expect("read /dev/urandom");
    b
}

pub fn short_id() -> String {
    random_bytes(4).iter().map(|x| format!("{x:02x}")).collect()
}

fn pick<'a>(a: &[&'a str]) -> &'a str {
    a[random_bytes(1)[0] as usize % a.len()]
}

#[tokio::main]
async fn main() {
    let port: u16 = env("PORT", "3000").parse().expect("PORT must be a number");
    let host = env("HOST", "127.0.0.1");
    let password = env("AUTH_PASSWORD", "");
    let default_harness = env("DEFAULT_HARNESS", "claude");
    if password.is_empty() && !["127.0.0.1", "localhost", "::1"].contains(&host.as_str()) {
        eprintln!("Refusing to listen on a public address without AUTH_PASSWORD.");
        std::process::exit(1);
    }
    if adapters::get(&default_harness).is_none() {
        eprintln!("DEFAULT_HARNESS must be one of: {}", adapters::NAMES.join(", "));
        std::process::exit(1);
    }
    PASSWORD.set(password).unwrap();
    WEB_DIR.set(std::env::var("WEB_DIR").ok().map(PathBuf::from)).unwrap();

    let abs = |p: String| std::path::absolute(p).expect("bad path");
    let data_dir = abs(env("DATA_DIR", "data"));
    let workspace = abs(env("WORKSPACE_DIR", "workspace"));
    std::fs::create_dir_all(&data_dir).expect("create DATA_DIR");
    std::fs::create_dir_all(&workspace).expect("create WORKSPACE_DIR");
    let db = Db::open(&data_dir.join("app.sqlite")).expect("open database");

    let screens = screen::Screens::from_env(data_dir.join("screens"));
    let app = App::new(db, Config {
        data_dir,
        workspace,
        user_name: env("USER_NAME", "the user"),
        // `botctl` ships next to `botd`.
        bin_dir: std::env::current_exe().unwrap().parent().unwrap().to_path_buf(),
        api_url: format!("http://127.0.0.1:{port}"),
        bot_token: random_bytes(24).iter().map(|x| format!("{x:02x}")).collect(),
        run_timeout: Duration::from_secs(60 * env("RUN_TIMEOUT_MINUTES", "60").parse::<u64>().unwrap_or(60)),
        default_harness,
    }, screens);

    // First start: create the primary Bot.
    if app.db.bots().is_empty() {
        let name = env("PRIMARY_BOT_NAME", "Assistant");
        let bot = app.db.create_bot(&name, "#171717", "circle", "neutral", &app.cfg.default_harness, None, true);
        app.init_bot_files(&bot);
    }
    // The primary Bot starts with every connected app; other Bots are granted per Bot.
    if let Some(primary) = app.db.bots().into_iter().find(|b| b.primary)
        && primary.apps.is_empty()
    {
        app.db.update_bot(&primary.id, db::BotPatch { apps: Some(APPS.iter().map(|s| s.to_string()).collect()), ..Default::default() });
    }

    let api = Router::new()
        .route("/state", get(state))
        .route("/events", get(events))
        .route("/harnesses/{name}/models", get(list_models))
        .route("/bots", get(list_bots).post(create_bot))
        .route("/bots/{id}", patch(update_bot).delete(delete_bot))
        .route("/bots/{id}/messages", get(list_messages).post(send_message))
        .route("/bots/{id}/read", post(mark_read))
        .route("/bots/{id}/stop", post(stop_bot))
        .route("/bots/{id}/routines", get(list_routines).post(create_routine))
        .route("/routines/{id}", patch(update_routine).delete(delete_routine))
        .route("/bots/{id}/screen", get(screen_info))
        .route("/bots/{id}/avatar-file", get(avatar_file))
        .route("/bots/{id}/library", get(list_library))
        .route("/bots/{id}/library/{name}", get(get_library_file))
        .route("/uploads", post(upload).layer(axum::extract::DefaultBodyLimit::max(25 * 1024 * 1024)))
        .route("/uploads/{name}", get(get_upload))
        .route("/messages/{id}/react", post(react))
        .route("/bots/{id}/feedback", post(feedback))
        .route("/apps", get(list_apps))
        .route("/apps/connected", get(list_connected_apps))
        .route("/groups", get(list_groups).post(create_group))
        .route("/groups/{id}", delete(delete_group))
        .route("/groups/{id}/messages", get(list_group_messages).post(send_group_message))
        .route("/groups/{id}/read", post(mark_group_read))
        .route("/settings", get(get_settings).patch(patch_setting))
        .route("/stats", get(stats))
        .route("/vault", get(list_vault).post(create_vault_item))
        .route("/vault/{id}", patch(update_vault_item).delete(delete_vault_item))
        .route("/ask", post(ask))
        .route("/handoff", post(handoff));
    let router = Router::new()
        .nest("/api", api)
        .route("/screen/{port}", any(screen_proxy))
        .route("/screen/{port}/", any(screen_proxy))
        .route("/screen/{port}/{*rest}", any(screen_proxy))
        .fallback(get(web))
        .layer(middleware::from_fn_with_state(app.clone(), auth))
        .route("/healthz", get(|| async { Json(json!({ "ok": true })) }))
        // Install files stay public: Chrome checks installability without
        // sending the login, and none of these hold private data.
        .route("/manifest.webmanifest", get(web))
        .route("/sw.js", get(web))
        .route("/icon-192.png", get(web))
        .route("/icon-512.png", get(web))
        .route("/icon-180.png", get(web))
        .with_state(app.clone());

    app.recover();
    cron::start(app.clone());
    // Warm the connected-apps cache so the first page and Bot run don't wait on it.
    tokio::task::spawn_blocking(connected_apps);
    if app.screens.is_some() {
        let app = app.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(60)).await;
                app.screens.as_ref().unwrap().reap(|id| app.is_running(id)).await;
            }
        });
    }

    let listener = tokio::net::TcpListener::bind((host.as_str(), port)).await.expect("bind");
    println!("Listening on http://{host}:{port}");
    println!("Harnesses on PATH: {}. Default: {}.", adapters::installed().join(", "), app.cfg.default_harness);
    println!("Screens: {}.", if app.screens.is_some() { "on" } else { "off (install Xvfb and openbox to turn them on)" });

    // On SIGTERM/SIGINT: stop agents (queued work runs after restart), then exit.
    let shutdown_app = app.clone();
    tokio::spawn(async move {
        use tokio::signal::unix::{signal, SignalKind};
        let (mut term, mut int) = (signal(SignalKind::terminate()).unwrap(), signal(SignalKind::interrupt()).unwrap());
        tokio::select! { _ = term.recv() => {}, _ = int.recv() => {} }
        shutdown_app.shutdown();
        for _ in 0..60 {
            if shutdown_app.is_idle() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        std::process::exit(0);
    });

    axum::serve(listener, router).await.unwrap();
}

// Errors

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

fn bad(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg.into())
}

fn not_found(what: &str) -> ApiError {
    ApiError(StatusCode::NOT_FOUND, format!("{what} not found"))
}

type Res<T = Json<Value>> = Result<T, ApiError>;

// Auth: browser login with AUTH_PASSWORD (any username), or the Bots' token for `botctl`.

async fn auth(State(app): State<AppState>, req: Request, next: Next) -> Response {
    let h = req.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).unwrap_or("");
    let password = PASSWORD.get().unwrap();
    let ok = password.is_empty()
        || h.strip_prefix("Bearer ").is_some_and(|t| same(t.as_bytes(), app.cfg.bot_token.as_bytes()))
        || h.strip_prefix("Basic ").and_then(base64_decode).is_some_and(|creds| {
            let pass = creds.splitn(2, |b| *b == b':').nth(1).unwrap_or_default();
            same(pass, password.as_bytes())
        });
    if ok {
        next.run(req).await
    } else {
        (StatusCode::UNAUTHORIZED, [(header::WWW_AUTHENTICATE, "Basic realm=\"Bots\"")], "Login required").into_response()
    }
}

/// Constant-time comparison.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut out, mut buf, mut bits) = (Vec::new(), 0u32, 0);
    for c in s.trim().bytes().filter(|c| *c != b'=') {
        buf = (buf << 6) | T.iter().position(|x| *x == c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

// Web app: embedded in the binary. Set WEB_DIR to serve from disk while editing it.

async fn web(uri: axum::http::Uri) -> Response {
    let path = uri.path();
    let file = match path {
        "/" | "/index.html" => "index.html",
        "/app.js" => "app.js",
        "/sw.js" => "sw.js",
        "/styles.css" => "styles.css",
        "/manifest.webmanifest" => "manifest.webmanifest",
        "/icon-192.png" => "icon-192.png",
        "/icon-512.png" => "icon-512.png",
        "/icon-180.png" => "icon-180.png",
        _ => return (StatusCode::NOT_FOUND, "Not found").into_response(),
    };
    let kind = match file.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("webmanifest") => "application/manifest+json; charset=utf-8",
        Some("png") => "image/png",
        _ => "text/css; charset=utf-8",
    };
    let body: Vec<u8> = match WEB_DIR.get().unwrap() {
        Some(dir) => std::fs::read(dir.join(file)).unwrap_or_default(),
        None => match file {
            "index.html" => include_bytes!("../../web/index.html").to_vec(),
            "app.js" => include_bytes!("../../web/app.js").to_vec(),
            "sw.js" => include_bytes!("../../web/sw.js").to_vec(),
            "manifest.webmanifest" => include_bytes!("../../web/manifest.webmanifest").to_vec(),
            "icon-192.png" => include_bytes!("../../web/icon-192.png").to_vec(),
            "icon-512.png" => include_bytes!("../../web/icon-512.png").to_vec(),
            "icon-180.png" => include_bytes!("../../web/icon-180.png").to_vec(),
            _ => include_bytes!("../../web/styles.css").to_vec(),
        },
    };
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "no-cache")], body).into_response()
}

// Live updates: one Server-Sent Events stream with everything.

async fn events(State(app): State<AppState>) -> impl IntoResponse {
    let stream = BroadcastStream::new(app.tx.subscribe()).map(|r| {
        // A slow client that missed events is told to reload its state.
        Ok::<_, Infallible>(Event::default().data(r.unwrap_or_else(|_| r#"{"type":"resync"}"#.into())))
    });
    ([("x-accel-buffering", "no")], Sse::new(stream).keep_alive(KeepAlive::default()))
}

// Bots

/// Apps the user has connected to Muse on this computer. Each Bot is
/// granted a subset in its panel; the grant is what its prompt allows.
pub const APPS: [&str; 19] = [
    "Gmail", "Google Calendar", "Google Drive", "Google Docs", "Google Contacts", "Google Tasks",
    "Google Forms", "Notion", "Canva", "Zoom", "Dropbox", "Spotify", "Facebook", "Instagram",
    "Messenger", "Threads", "GitHub", "vidIQ", "Meta Business Manager",
];

async fn state(State(app): State<AppState>) -> Json<Value> {
    let bots: Vec<Value> = app.db.bots().iter().map(|b| app.bot_view(b)).collect();
    let groups: Vec<Value> = app.db.chats().iter().map(|c| app.chat_view(c)).collect();
    let me_name = app.db.setting("me_name").and_then(|s| serde_json::from_str::<String>(&s).ok()).unwrap_or_else(|| env("USER_NAME", "You"));
    Json(json!({
        "me": { "name": me_name },
        "harnesses": adapters::installed(),
        "defaultHarness": app.cfg.default_harness,
        "bots": bots,
        "groups": groups,
    }))
}

async fn list_apps() -> Json<Value> {
    Json(json!(APPS))
}

/// Apps that are really connected: the Claude CLI's connectors (e.g. from the
/// user's claude.ai account) that report "Connected". Cached for 10 minutes,
/// because checking them takes a few seconds. Blocking.
pub fn connected_apps() -> Vec<String> {
    use std::sync::Mutex;
    use std::time::Instant;
    static CACHE: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);
    if let Some((at, list)) = CACHE.lock().unwrap().as_ref()
        && at.elapsed() < Duration::from_secs(600)
    {
        return list.clone();
    }
    let list: Vec<String> = adapters::output("claude", &["mcp", "list"])
        .lines()
        .filter(|l| l.contains("✔ Connected"))
        .filter_map(|l| l.split_once(": ").map(|(name, _)| name.trim().trim_start_matches("claude.ai ").trim().to_string()))
        .filter(|n| !n.is_empty())
        .collect();
    *CACHE.lock().unwrap() = Some((Instant::now(), list.clone()));
    list
}

async fn list_connected_apps() -> Json<Value> {
    Json(json!(tokio::task::spawn_blocking(connected_apps).await.unwrap_or_default()))
}

/// Models and reasoning efforts the harness offers on this server.
async fn list_models(Path(name): Path<String>) -> Res {
    if adapters::get(&name).is_none() {
        return Err(not_found("Harness"));
    }
    let list = tokio::task::spawn_blocking(move || adapters::models(&name)).await.unwrap_or_default();
    Ok(Json(json!(list)))
}

async fn list_bots(State(app): State<AppState>) -> Json<Value> {
    Json(app.db.bots().iter().map(|b| app.bot_view(b)).collect())
}

fn need_bot(app: &App, id: &str) -> Res<db::Bot> {
    app.db.bot(id).ok_or_else(|| not_found("Bot"))
}

fn bot_patch(v: &Value) -> Res<BotPatch> {
    let mut p = BotPatch::default();
    if let Some(n) = v["name"].as_str().map(str::trim).filter(|n| !n.is_empty()) {
        p.name = Some(n.chars().take(60).collect());
    }
    if let Some(c) = v["color"].as_str().filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())) {
        p.color = Some(c.into());
    }
    if let Some(s) = v["shape"].as_str().filter(|s| SHAPES.contains(s)) {
        p.shape = Some(s.into());
    }
    if let Some(e) = v["expression"].as_str().filter(|e| EXPRESSIONS.contains(e)) {
        p.expression = Some(e.into());
    }
    if let Some(s) = v["voice"].as_str() {
        p.voice = Some(s.chars().take(40).collect());
    }
    if let Some(s) = v["language"].as_str() {
        p.language = Some(s.chars().take(40).collect());
    }
    // A custom avatar is a data URL from the browser; cap it so the DB stays small.
    if let Some(s) = v["avatarImage"].as_str().filter(|s| s.is_empty() || (s.starts_with("data:image/") && s.len() < 2_800_000)) {
        p.avatar_image = Some(s.into());
    }
    if let Some(h) = v["hidden"].as_bool() {
        p.hidden = Some(h);
    }
    match &v["model"] {
        Value::Null if v.get("model").is_some() => p.model = Some(None),
        Value::String(m) => p.model = Some(Some(m.trim().to_string()).filter(|m| !m.is_empty())),
        _ => {}
    }
    // Effort words like "high" or "xhigh". Null = the harness default.
    match &v["effort"] {
        Value::Null if v.get("effort").is_some() => p.effort = Some(None),
        Value::String(e) if e.is_empty() => p.effort = Some(None),
        Value::String(e) if e.len() <= 20 && e.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') => {
            p.effort = Some(Some(e.clone()))
        }
        Value::String(_) => return Err(bad("Invalid effort")),
        _ => {}
    }
    if let Some(h) = v.get("harness") {
        let h = h.as_str().filter(|h| adapters::get(h).is_some());
        let h = h.ok_or_else(|| bad(format!("Harness must be one of: {}", adapters::NAMES.join(", "))))?;
        p.harness = Some(h.into());
    }
    if let Some(list) = v["apps"].as_array() {
        let mut apps = Vec::new();
        for a in list {
            let name = a.as_str().ok_or_else(|| bad("Invalid app"))?;
            if !APPS.contains(&name) {
                return Err(bad(format!("Unknown app: {name}")));
            }
            if !apps.contains(&name.to_string()) {
                apps.push(name.to_string());
            }
        }
        p.apps = Some(apps);
    }
    Ok(p)
}

async fn create_bot(State(app): State<AppState>, Json(v): Json<Value>) -> Res<(StatusCode, Json<Value>)> {
    let p = bot_patch(&v)?;
    let name = p.name.ok_or_else(|| bad("Name is required"))?;
    let harness = p.harness.unwrap_or_else(|| app.cfg.default_harness.clone());
    let bot = app.db.create_bot(
        &name,
        p.color.as_deref().unwrap_or(pick(&COLORS)),
        p.shape.as_deref().unwrap_or(pick(&SHAPES)),
        p.expression.as_deref().unwrap_or("neutral"),
        &harness,
        p.model.flatten().as_deref(),
        false,
    );
    app.init_bot_files(&bot);
    // A template's instructions become the new Bot's job.
    if let Some(ins) = v["instructions"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        let mem = app.bot_dir(&bot.id).join("MEMORY.md");
        if let Ok(text) = std::fs::read_to_string(&mem) {
            let _ = std::fs::write(&mem, text.replace("Not set yet. Ask the user.", ins));
        }
    }
    app.push_bot(&bot.id);
    Ok((StatusCode::CREATED, Json(app.bot_view(&bot))))
}

async fn update_bot(State(app): State<AppState>, Path(id): Path<String>, Json(v): Json<Value>) -> Res {
    let bot = need_bot(&app, &id)?;
    let mut p = bot_patch(&v)?;
    let renamed = p.name.as_ref().filter(|n| **n != bot.name).cloned();
    if p.harness.as_ref().is_some_and(|h| *h != bot.harness) {
        p.session_id = Some(None); // sessions don't carry across harnesses
    }
    app.db.update_bot(&id, p);
    app.push_bot(&id);
    if let Some(name) = renamed {
        let msg = app.db.add_message(&id, "system", &format!("Renamed to {name}"), None, false, None);
        app.push_message(&msg);
    }
    Ok(Json(app.bot_view(&need_bot(&app, &id)?)))
}

async fn delete_bot(State(app): State<AppState>, Path(id): Path<String>) -> Res {
    if need_bot(&app, &id)?.primary {
        return Err(bad("The primary Bot can't be deleted"));
    }
    app.stop(&id);
    if let Some(screens) = &app.screens {
        screens.remove(&id).await;
    }
    app.db.delete_bot(&id);
    app.send(json!({ "type": "botDeleted", "botId": id }));
    Ok(Json(json!({ "ok": true })))
}

async fn mark_read(State(app): State<AppState>, Path(id): Path<String>) -> Res {
    need_bot(&app, &id)?;
    app.db.update_bot(&id, BotPatch { unread: Some(false), ..Default::default() });
    app.push_bot(&id);
    Ok(Json(json!({ "ok": true })))
}

async fn stop_bot(State(app): State<AppState>, Path(id): Path<String>) -> Res {
    need_bot(&app, &id)?;
    app.stop(&id);
    Ok(Json(json!({ "ok": true })))
}

// Messages

async fn list_messages(State(app): State<AppState>, Path(id): Path<String>) -> Res {
    need_bot(&app, &id)?;
    Ok(Json(json!(app.db.messages(&id, 200))))
}

async fn send_message(State(app): State<AppState>, Path(id): Path<String>, Json(v): Json<Value>) -> Res<(StatusCode, Json<Value>)> {
    need_bot(&app, &id)?;
    let text = v["text"].as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| bad("Text is required"))?;
    let text: String = text.chars().take(100_000).collect();
    // Answering a choice card: remember what was picked (one option, several, or free text).
    if let Some(mid) = v["answer"]["messageId"].as_i64() {
        if let Some(mut q) = app.db.message(mid).filter(|m| m.bot_id == id).and_then(|m| m.question.clone()) {
            if let Some(opt) = v["answer"]["option"].as_u64() {
                q["picked"] = json!(opt);
            }
            if let Some(opts) = v["answer"]["options"].as_array() {
                q["picks"] = json!(opts.iter().filter_map(Value::as_u64).collect::<Vec<_>>());
            }
            if let Some(t) = v["answer"]["text"].as_str().filter(|t| !t.trim().is_empty()) {
                q["answerText"] = json!(t);
            }
            app.db.set_question(mid, &q);
            if let Some(m) = app.db.message(mid) {
                app.push_message(&m);
            }
        }
    }
    // Answering a handoff card the Bot is still waiting on: hand the answer to it directly.
    if let Some(tx) = v["answer"]["messageId"].as_i64().and_then(|mid| app.take_handoff(mid)) {
        let msg = app.db.add_message(&id, "user", &text, None, false, Some("done"));
        app.push_message(&msg);
        let _ = tx.send(text);
        return Ok((StatusCode::ACCEPTED, Json(json!(msg))));
    }
    let msg = app.db.add_message(&id, "user", &text, None, false, Some("queued"));
    app.push_message(&msg);
    app.enqueue(msg.clone());
    Ok((StatusCode::ACCEPTED, Json(json!(msg))))
}

// Bot to Bot: `botctl ask`. Waits for the reply and returns it as plain text.

async fn ask(State(app): State<AppState>, Json(v): Json<Value>) -> Result<String, ApiError> {
    let from = v["from"].as_str().and_then(|id| app.db.bot(id)).ok_or_else(|| bad("Unknown asking Bot (BOT_ID)"))?;
    let to_key = v["to"].as_str().map(str::trim).unwrap_or("");
    let bots = app.db.bots();
    let to = bots
        .iter()
        .find(|b| b.id == to_key)
        .or_else(|| bots.iter().find(|b| b.name.eq_ignore_ascii_case(to_key)))
        .ok_or_else(|| bad(format!("No Bot named \"{to_key}\". Run `botctl bots` to list them.")))?;
    if to.id == from.id {
        return Err(bad("You can't ask yourself"));
    }
    let text = v["text"].as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| bad("Message is required"))?;
    let wait = Duration::from_secs(9 * 60); // under the 10 minute max most harnesses allow a command
    Ok(match app.ask(&from, to, text, wait).await {
        Some(reply) => reply,
        None => format!("{} is still working on it. Their reply will arrive later as a new message.", to.name),
    })
}

// Screens: the live view of a Bot's screen. Opening it starts the screen.

async fn screen_info(State(app): State<AppState>, Path(id): Path<String>) -> Res {
    need_bot(&app, &id)?;
    let off = || ApiError(StatusCode::NOT_FOUND, "Screens are off on this server. Install Xvfb, openbox, and voxl.".into());
    let screens = app.screens.as_ref().filter(|_| screen::on_path("voxl")).ok_or_else(off)?;
    let info = screens.ensure(&id, |b| app.is_running(b)).await;
    let info = info.ok_or_else(|| ApiError(StatusCode::SERVICE_UNAVAILABLE, "All screens are in use. Try again when a Bot finishes.".into()))?;
    // The proxy in front serves /screen/<port>/ from that local voxl port.
    Ok(Json(json!({ "url": format!("/screen/{}/?token={}", info.port, info.token) })))
}

/// Proxies /screen/<port>/... to the voxl server on that local port, so the web
/// app (and any tunnel in front of botd) only ever talks to botd. Plain HTTP is
/// forwarded; the stream's WebSocket is bridged both ways.
async fn screen_proxy(req: Request) -> Response {
    let path = req.uri().path().to_string();
    let Some(tail) = path.strip_prefix("/screen/") else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };
    let (port_s, rest) = match tail.split_once('/') {
        Some((p, r)) => (p, r.to_string()),
        None => (tail, String::new()),
    };
    let Ok(port) = port_s.parse::<u16>() else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };
    // voxl ports are 6800 + SCREEN_BASE (100) + slot (1..=50).
    if !(6901..=6959).contains(&port) {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    }
    let query = req.uri().query().map(str::to_string);
    let is_ws = req
        .headers()
        .get(header::UPGRADE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("websocket"));
    if is_ws {
        return match WebSocketUpgrade::from_request(req, &()).await {
            Ok(ws) => ws.on_upgrade(move |socket| bridge_screen_ws(socket, port, rest, query)),
            Err(e) => e.into_response(),
        };
    }
    proxy_screen_http(port, &rest, query.as_deref(), req).await
}

async fn proxy_screen_http(port: u16, rest: &str, query: Option<&str>, req: Request) -> Response {
    use http_body_util::BodyExt;
    let uri = format!("http://127.0.0.1:{port}/{rest}") + &query.map(|q| format!("?{q}")).unwrap_or_default();
    let (parts, body) = req.into_parts();
    let Ok(collected) = body.collect().await else {
        return (StatusCode::BAD_GATEWAY, "Screen proxy error").into_response();
    };
    let mut builder = hyper::Request::builder().method(parts.method).uri(&uri);
    for (k, v) in parts.headers.iter() {
        if ["host", "connection", "content-length", "transfer-encoding"].contains(&k.as_str()) {
            continue;
        }
        builder = builder.header(k, v);
    }
    let Ok(upstream) = builder.body(http_body_util::Full::new(collected.to_bytes())) else {
        return (StatusCode::BAD_GATEWAY, "Screen proxy error").into_response();
    };
    let client = hyper_util::client::legacy::Client::builder(hyper_util::rt::TokioExecutor::new()).build_http();
    match client.request(upstream).await {
        Ok(res) => {
            let (parts, body) = res.into_parts();
            let bytes = body.collect().await.map(|c| c.to_bytes()).unwrap_or_default();
            let mut rb = Response::builder().status(parts.status);
            for (k, v) in parts.headers.iter() {
                if ["connection", "content-length", "transfer-encoding"].contains(&k.as_str()) {
                    continue;
                }
                rb = rb.header(k, v);
            }
            rb.body(axum::body::Body::from(bytes)).unwrap_or_else(|_| (StatusCode::BAD_GATEWAY, "Screen proxy error").into_response())
        }
        Err(_) => (StatusCode::BAD_GATEWAY, "Screen is not running").into_response(),
    }
}

async fn bridge_screen_ws(socket: axum::extract::ws::WebSocket, port: u16, rest: String, query: Option<String>) {
    use futures_util::{SinkExt, StreamExt};
    let url = format!("ws://127.0.0.1:{port}/{rest}") + &query.map(|q| format!("?{q}")).unwrap_or_default();
    let Ok((up, _)) = tokio_tungstenite::connect_async(&url).await else { return };
    let (mut web_tx, mut web_rx) = socket.split();
    let (mut up_tx, mut up_rx) = up.split();
    let to_up = async move {
        while let Some(Ok(m)) = futures_util::StreamExt::next(&mut web_rx).await {
            let msg = match m {
                WsMessage::Text(t) => tokio_tungstenite::tungstenite::Message::Text(t.to_string().into()),
                WsMessage::Binary(b) => tokio_tungstenite::tungstenite::Message::Binary(b.to_vec().into()),
                WsMessage::Ping(b) => tokio_tungstenite::tungstenite::Message::Ping(b.to_vec().into()),
                WsMessage::Pong(b) => tokio_tungstenite::tungstenite::Message::Pong(b.to_vec().into()),
                WsMessage::Close(_) => tokio_tungstenite::tungstenite::Message::Close(None),
            };
            if up_tx.send(msg).await.is_err() {
                break;
            }
        }
    };
    let to_web = async move {
        while let Some(Ok(m)) = futures_util::StreamExt::next(&mut up_rx).await {
            use tokio_tungstenite::tungstenite::Message as TM;
            let msg = match m {
                TM::Text(t) => WsMessage::Text(t.to_string().into()),
                TM::Binary(b) => WsMessage::Binary(b.to_vec().into()),
                TM::Ping(b) => WsMessage::Ping(b.to_vec().into()),
                TM::Pong(b) => WsMessage::Pong(b.to_vec().into()),
                TM::Close(_) => WsMessage::Close(None),
                TM::Frame(_) => continue,
            };
            if web_tx.send(msg).await.is_err() {
                break;
            }
        }
    };
    tokio::select! { _ = to_up => {}, _ = to_web => {} }
}

// A Bot hands its screen to the user: `botctl handoff`. Waits for "Done".

async fn handoff(State(app): State<AppState>, Json(v): Json<Value>) -> Result<String, ApiError> {
    let bot = v["from"].as_str().and_then(|id| app.db.bot(id)).ok_or_else(|| bad("Unknown Bot (BOT_ID)"))?;
    let text = v["text"].as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| bad("Say what you need"))?;
    let text: String = text.chars().take(300).collect();
    let wait = Duration::from_secs(9 * 60); // under the 10 minute max most harnesses allow a command
    Ok(match app.handoff(&bot, &text, wait).await {
        Some(answer) => format!("The user answered: {answer}"),
        None => "The user hasn't answered yet. Stop here and tell them in one line what you need. You'll get their answer as a new message.".into(),
    })
}

// Routines

async fn list_routines(State(app): State<AppState>, Path(id): Path<String>) -> Res {
    need_bot(&app, &id)?;
    Ok(Json(json!(app.db.routines(Some(&id)))))
}

async fn create_routine(State(app): State<AppState>, Path(id): Path<String>, Json(v): Json<Value>) -> Res<(StatusCode, Json<Value>)> {
    need_bot(&app, &id)?;
    let field = |k: &str| v[k].as_str().map(str::trim).filter(|s| !s.is_empty());
    let (Some(name), Some(cron_expr), Some(instruction)) = (field("name"), field("cron"), field("instruction")) else {
        return Err(bad("name, cron, and instruction are required"));
    };
    cron::parse(cron_expr).map_err(bad)?;
    let routine = app.db.add_routine(&id, name, cron_expr, instruction);
    let msg = app.db.add_message(&id, "system", &format!("Created routine · {name}"), None, false, None);
    app.push_message(&msg);
    Ok((StatusCode::CREATED, Json(json!(routine))))
}

async fn update_routine(State(app): State<AppState>, Path(id): Path<String>, Json(v): Json<Value>) -> Res {
    let old = app.db.routine(&id).ok_or_else(|| not_found("Routine"))?;
    let cron_expr = v["cron"].as_str();
    if let Some(c) = cron_expr {
        cron::parse(c).map_err(bad)?;
    }
    app.db.update_routine(&id, v["name"].as_str(), cron_expr, v["instruction"].as_str(), v["enabled"].as_bool());
    let new = app.db.routine(&id);
    // Log content changes (not on/off toggles) as a system line in the Bot's chat.
    let changed = new.as_ref().is_some_and(|n| {
        n.name != old.name || n.cron != old.cron || n.instruction != old.instruction
    });
    if changed {
        let n = new.as_ref().unwrap();
        let msg = app.db.add_message(&old.bot_id, "system", &format!("Updated routine · {}", n.name), None, false, None);
        app.push_message(&msg);
    }
    Ok(Json(json!(new)))
}

async fn delete_routine(State(app): State<AppState>, Path(id): Path<String>) -> Res {
    app.db.routine(&id).ok_or_else(|| not_found("Routine"))?;
    app.db.delete_routine(&id);
    Ok(Json(json!({ "ok": true })))
}

// Reactions

async fn react(State(app): State<AppState>, Path(id): Path<i64>, Json(v): Json<Value>) -> Res {
    let emoji = v["emoji"].as_str().map(str::trim).filter(|e| !e.is_empty() && e.chars().count() <= 4).ok_or_else(|| bad("Emoji is required"))?;
    let msg = app.db.toggle_reaction(id, emoji).ok_or_else(|| not_found("Message"))?;
    app.push_message(&msg);
    Ok(Json(json!(msg)))
}

// A Bot's self-made avatar file (avatar.png or avatar.svg in its folder).

async fn avatar_file(State(app): State<AppState>, Path(id): Path<String>) -> Result<axum::response::Response, ApiError> {
    need_bot(&app, &id)?;
    let dir = app.bot_dir(&id);
    for (name, kind) in [("avatar.png", "image/png"), ("avatar.svg", "image/svg+xml"), ("avatar.jpg", "image/jpeg")] {
        if let Ok(bytes) = std::fs::read(dir.join(name)) {
            return Ok(([(header::CONTENT_TYPE, kind)], bytes).into_response());
        }
    }
    Err(not_found("Avatar"))
}

// Library: files a Bot saved into its own library folder.

async fn list_library(State(app): State<AppState>, Path(id): Path<String>) -> Res {
    need_bot(&app, &id)?;
    let dir = app.bot_dir(&id).join("library");
    let mut items = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() { continue; }
            let meta = e.metadata().ok();
            items.push(json!({
                "name": e.file_name().to_string_lossy(),
                "size": meta.as_ref().map(|m| m.len()).unwrap_or(0),
                "modifiedAt": meta.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0),
            }));
        }
    }
    items.sort_by(|a, b| b["modifiedAt"].as_i64().cmp(&a["modifiedAt"].as_i64()));
    Ok(Json(json!(items)))
}

async fn get_library_file(State(app): State<AppState>, Path((id, name)): Path<(String, String)>) -> Result<axum::response::Response, ApiError> {
    need_bot(&app, &id)?;
    if name.contains('/') || name.contains('\\') || name.starts_with('.') {
        return Err(not_found("File"));
    }
    let path = app.bot_dir(&id).join("library").join(&name);
    let bytes = std::fs::read(&path).map_err(|_| not_found("File"))?;
    let kind = match name.rsplit('.').next().unwrap_or("") {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "html" | "htm" => "text/html; charset=utf-8",
        "md" | "txt" | "csv" | "json" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    };
    Ok(([(header::CONTENT_TYPE, kind)], bytes).into_response())
}

// Uploads: files attached in the composer. Saved in the shared workspace so
// every Bot's harness can open them by path.

fn uploads_dir(app: &AppState) -> PathBuf {
    app.cfg.workspace.join("uploads")
}

fn content_type(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "md" | "txt" | "csv" | "json" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

async fn upload(
    State(app): State<AppState>,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
    body: axum::body::Bytes,
) -> Res {
    if body.is_empty() {
        return Err(bad("Empty file"));
    }
    let raw = q.get("name").map(String::as_str).unwrap_or("file");
    let clean: String = raw.chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect();
    let clean = clean.trim_start_matches('.');
    let clean: String = if clean.is_empty() { "file".into() } else { clean.chars().rev().take(80).collect::<Vec<_>>().into_iter().rev().collect() };
    let tag: String = random_bytes(4).iter().map(|x| format!("{x:02x}")).collect();
    let name = format!("{}-{tag}-{clean}", chrono::Local::now().format("%Y%m%d-%H%M%S"));
    let dir = uploads_dir(&app);
    std::fs::create_dir_all(&dir).map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let path = dir.join(&name);
    std::fs::write(&path, &body).map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "name": name, "path": path.display().to_string(), "size": body.len(), "type": content_type(&name) })))
}

async fn get_upload(State(app): State<AppState>, Path(name): Path<String>) -> Result<Response, ApiError> {
    if name.contains('/') || name.contains('\\') || name.starts_with('.') {
        return Err(not_found("File"));
    }
    let bytes = std::fs::read(uploads_dir(&app).join(&name)).map_err(|_| not_found("File"))?;
    // Raster images display inline; everything else (SVG included, which can
    // carry scripts) downloads instead of running inside the app's origin.
    let kind = content_type(&name);
    let inline = matches!(kind, "image/png" | "image/jpeg" | "image/gif" | "image/webp");
    let disposition = if inline { "inline" } else { "attachment" };
    Ok(([(header::CONTENT_TYPE, kind), (header::CONTENT_DISPOSITION, disposition), (header::X_CONTENT_TYPE_OPTIONS, "nosniff")], bytes).into_response())
}

async fn stats(State(app): State<AppState>) -> Json<Value> {
    let (messages, routines, vault) = app.db.counts();
    Json(json!({
        "bots": app.db.bots().len(), "messages": messages, "routines": routines, "vaultItems": vault,
    }))
}

// Group chats

fn need_chat(app: &App, id: &str) -> Res<db::Chat> {
    app.db.chat(id).ok_or_else(|| not_found("Group chat"))
}

async fn list_groups(State(app): State<AppState>) -> Json<Value> {
    Json(app.db.chats().iter().map(|c| app.chat_view(c)).collect())
}

async fn create_group(State(app): State<AppState>, Json(v): Json<Value>) -> Res<(StatusCode, Json<Value>)> {
    let mut members: Vec<String> = Vec::new();
    if let Some(list) = v["botIds"].as_array() {
        for id in list {
            let id = id.as_str().ok_or_else(|| bad("Invalid bot id"))?;
            need_bot(&app, id)?;
            if !members.contains(&id.to_string()) {
                members.push(id.to_string());
            }
        }
    }
    if members.len() < 2 {
        return Err(bad("Pick at least two Bots"));
    }
    let name = v["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map(|n| n.chars().take(60).collect::<String>()).unwrap_or_else(|| {
        members.iter().filter_map(|id| app.db.bot(id)).map(|b| b.name).collect::<Vec<_>>().join(", ")
    });
    let chat = app.db.create_chat(&name, &members);
    app.push_chat(&chat.id);
    Ok((StatusCode::CREATED, Json(app.chat_view(&chat))))
}

async fn delete_group(State(app): State<AppState>, Path(id): Path<String>) -> Res<Json<Value>> {
    need_chat(&app, &id)?;
    app.db.delete_chat(&id);
    app.send(json!({ "type": "group-deleted", "chatId": id }));
    Ok(Json(json!({ "ok": true })))
}

async fn list_group_messages(State(app): State<AppState>, Path(id): Path<String>) -> Res<Json<Value>> {
    need_chat(&app, &id)?;
    Ok(Json(json!(app.db.group_messages(&id, 200))))
}

async fn send_group_message(State(app): State<AppState>, Path(id): Path<String>, Json(v): Json<Value>) -> Res<(StatusCode, Json<Value>)> {
    let chat = need_chat(&app, &id)?;
    let text = v["text"].as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| bad("Text is required"))?;
    let first = chat.members.first().cloned().ok_or_else(|| bad("The group has no Bots"))?;
    let m = app.db.add_group_message(&id, &first, "user", text, None, false, None);
    app.db.set_chat_unread(&id, false);
    app.push_group_message(&m);
    tokio::spawn(app.clone().group_turn(id));
    Ok((StatusCode::ACCEPTED, Json(json!(m))))
}

async fn mark_group_read(State(app): State<AppState>, Path(id): Path<String>) -> Res<Json<Value>> {
    need_chat(&app, &id)?;
    app.db.set_chat_unread(&id, false);
    app.push_chat(&id);
    Ok(Json(json!({ "ok": true })))
}

// Feedback: a thumbs up/down on a Bot's work becomes a dated lesson in its memory.

async fn feedback(State(app): State<AppState>, Path(id): Path<String>, Json(v): Json<Value>) -> Res<Json<Value>> {
    let bot = need_bot(&app, &id)?;
    app.init_bot_files(&bot);
    let good = v["rating"].as_str() == Some("good");
    let note = v["note"].as_str().map(str::trim).filter(|n| !n.is_empty());
    let text = v["text"].as_str().map(str::trim).filter(|t| !t.is_empty());
    let detail = match (note, text) {
        (Some(n), _) => n.chars().take(300).collect::<String>(),
        (None, Some(t)) => format!("on: \"{}\"", t.chars().take(140).collect::<String>()),
        (None, None) => String::new(),
    };
    let line = format!("- {} {} {}\n", chrono::Local::now().format("%Y-%m-%d"), if good { "👍" } else { "👎" }, detail);
    let mem = app.bot_dir(&id).join("MEMORY.md");
    let mut content = std::fs::read_to_string(&mem).unwrap_or_default();
    if !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str(&line);
    std::fs::write(&mem, content).map_err(|e| bad(e.to_string()))?;
    Ok(Json(json!({ "ok": true })))
}

// Settings (key/value JSON)

async fn get_settings(State(app): State<AppState>) -> Json<Value> {
    let mut out = json!({});
    for (k, v) in app.db.settings() {
        out[k] = serde_json::from_str(&v).unwrap_or(json!(v));
    }
    Json(out)
}

async fn patch_setting(State(app): State<AppState>, Json(v): Json<Value>) -> Res {
    let key = v["key"].as_str().map(str::trim).filter(|k| !k.is_empty() && k.len() <= 60).ok_or_else(|| bad("Key is required"))?;
    app.db.set_setting(key, &v["value"].to_string());
    Ok(Json(json!({ "ok": true })))
}

// Vault: items the user stores for Bots. The fields JSON is encrypted at rest
// with AES-256-GCM; the key lives in a local file next to the database.

fn vault_key(data_dir: &std::path::Path) -> [u8; 32] {
    use std::io::Read;
    let path = data_dir.join("vault.key");
    if let Ok(bytes) = std::fs::read(&path) && bytes.len() == 32 {
        let mut k = [0u8; 32];
        k.copy_from_slice(&bytes);
        return k;
    }
    let mut k = [0u8; 32];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut k)).expect("read /dev/urandom");
    let _ = std::fs::write(&path, k);
    // Owner-only: anyone who can read this file can decrypt the vault.
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    k
}

fn vault_encrypt(key: &[u8; 32], plain: &str) -> String {
    use aes_gcm::aead::{Aead, KeyInit, Payload};
    use aes_gcm::{Aes256Gcm, Nonce};
    use std::io::Read;
    let mut nonce = [0u8; 12];
    let _ = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut nonce));
    let cipher = Aes256Gcm::new_from_slice(key).expect("key");
    let ct = cipher.encrypt(Nonce::from_slice(&nonce), Payload::from(plain.as_bytes())).expect("encrypt");
    let mut blob = nonce.to_vec();
    blob.extend_from_slice(&ct);
    format!("v1:{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, blob))
}

fn vault_decrypt(key: &[u8; 32], stored: &str) -> String {
    use aes_gcm::aead::{Aead, KeyInit, Payload};
    use aes_gcm::{Aes256Gcm, Nonce};
    let Some(b64) = stored.strip_prefix("v1:") else { return stored.to_string() };
    let Ok(blob) = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64) else { return String::new() };
    if blob.len() < 13 { return String::new(); }
    let cipher = Aes256Gcm::new_from_slice(key).expect("key");
    cipher
        .decrypt(Nonce::from_slice(&blob[..12]), Payload::from(&blob[12..]))
        .ok()
        .and_then(|pt| String::from_utf8(pt).ok())
        .unwrap_or_default()
}

fn vault_view(app: &App, item: &Value) -> Value {
    let key = vault_key(&app.cfg.data_dir);
    let fields: Value = serde_json::from_str(&vault_decrypt(&key, item["fields"].as_str().unwrap_or("{}"))).unwrap_or(json!({}));
    json!({
        "id": item["id"], "type": item["type"], "title": item["title"], "subtitle": item["subtitle"],
        "fields": fields, "hints": item["hints"], "createdAt": item["createdAt"],
    })
}

async fn list_vault(State(app): State<AppState>) -> Json<Value> {
    Json(json!(app.db.vault_items().iter().map(|i| vault_view(&app, i)).collect::<Vec<_>>()))
}

async fn create_vault_item(State(app): State<AppState>, Json(v): Json<Value>) -> Res<(StatusCode, Json<Value>)> {
    let kind = v["type"].as_str().filter(|t| ["login", "card", "contact"].contains(t)).ok_or_else(|| bad("Type must be login, card, or contact"))?;
    let title = v["title"].as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| bad("Title is required"))?;
    let subtitle = v["subtitle"].as_str().unwrap_or("");
    let hints = v["hints"].as_str().unwrap_or("");
    let fields = v["fields"].to_string();
    let key = vault_key(&app.cfg.data_dir);
    let id = app.db.add_vault_item(kind, title, subtitle, &vault_encrypt(&key, &fields), hints);
    let item = app.db.vault_items().into_iter().find(|i| i["id"] == json!(id)).ok_or_else(|| not_found("Item"))?;
    Ok((StatusCode::CREATED, Json(vault_view(&app, &item))))
}

async fn update_vault_item(State(app): State<AppState>, Path(id): Path<i64>, Json(v): Json<Value>) -> Res {
    let title = v["title"].as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| bad("Title is required"))?;
    let subtitle = v["subtitle"].as_str().unwrap_or("");
    let hints = v["hints"].as_str().unwrap_or("");
    let key = vault_key(&app.cfg.data_dir);
    app.db.update_vault_item(id, title, subtitle, &vault_encrypt(&key, &v["fields"].to_string()), hints);
    let item = app.db.vault_items().into_iter().find(|i| i["id"] == json!(id)).ok_or_else(|| not_found("Item"))?;
    Ok(Json(vault_view(&app, &item)))
}

async fn delete_vault_item(State(app): State<AppState>, Path(id): Path<i64>) -> Res {
    app.db.delete_vault_item(id);
    Ok(Json(json!({ "ok": true })))
}
