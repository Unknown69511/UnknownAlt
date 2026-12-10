//! Stateless MCP on loopback. Each app session issues its own bearer token.
use std::{convert::Infallible, sync::{Arc, Mutex}, time::Duration};

use http_body_util::{BodyExt, Full, Limited};
use hyper::{Method, Request, Response, StatusCode, body::{Bytes, Incoming}, server::conn::http1, service::service_fn};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, State};
use tokio::{net::TcpListener, sync::{Notify, Semaphore}};
use zeroize::Zeroizing;

use crate::{App, error::{AppError, Result}, model::LocalMcpMode};

#[derive(Default)]
pub struct Runtime {
    connection: Mutex<Option<Arc<Connection>>>,
    changed: Notify,
}

impl Runtime {
    pub fn changed(&self, mode: LocalMcpMode) {
        if mode == LocalMcpMode::Off {
            self.connection.lock().unwrap_or_else(|e| e.into_inner()).take();
        }
        self.changed.notify_one();
    }
}

struct Connection {
    port: u16,
    auth: Zeroizing<String>,
}

#[tauri::command]
pub fn local_mcp_connection(s: State<'_, App>) -> Result<String> {
    if s.vault.is_locked() { return Err(AppError::Locked); }
    if mode(&s) == LocalMcpMode::Off { return Err(AppError::Invalid("Enable local MCP first.".into())); }
    let entry = s.mcp.connection.lock().unwrap_or_else(|e| e.into_inner()).clone()
        .ok_or_else(|| AppError::Busy("Local MCP is still starting.".into()))?;
    Ok(json!({
        "url": format!("http://127.0.0.1:{}/mcp", entry.port),
        "headers": { "Authorization": entry.auth.as_str() }
    }).to_string())
}

fn mode(s: &App) -> LocalMcpMode {
    s.db.settings().map_or(LocalMcpMode::Off, |v| v.local_mcp)
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let s = app.state::<App>();
        loop {
            if mode(&s) != LocalMcpMode::Off {
                match serve(&app, &s).await {
                    Ok(()) => continue,
                    Err(error) => log::warn!("Local MCP listener could not start: {error}"),
                }
            }
            s.mcp.changed.notified().await;
        }
    });
}

async fn serve(app: &AppHandle, s: &App) -> std::io::Result<()> {
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
    let conn = Arc::new(Connection {
        port: listener.local_addr()?.port(),
        auth: Zeroizing::new(format!("Bearer {}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())),
    });
    *s.mcp.connection.lock().unwrap_or_else(|e| e.into_inner()) = Some(conn.clone());
    let limit = Arc::new(Semaphore::new(8));
    let result = loop {
        tokio::select! {
            _ = s.mcp.changed.notified() => {
                if mode(s) == LocalMcpMode::Off || s.mcp.connection.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
                    break Ok(());
                }
            }
            stream = listener.accept() => {
                let (stream, _) = match stream { Ok(s) => s, Err(e) => break Err(e) };
                let Ok(permit) = limit.clone().try_acquire_owned() else { continue; };
                let app = app.clone();
                let conn = conn.clone();
                tauri::async_runtime::spawn(async move {
                    let _permit = permit;
                    let _ = tokio::time::timeout(Duration::from_secs(6), http1::Builder::new()
                        .timer(TokioTimer::new()).header_read_timeout(Duration::from_secs(3)).keep_alive(false)
                        .serve_connection(TokioIo::new(stream), service_fn(move |request| {
                            let conn = conn.clone();
                            let app = app.clone();
                            async move { Ok::<_, Infallible>(dispatch(app, conn, request).await) }
                        }))).await;
                });
            }
        }
    };
    *s.mcp.connection.lock().unwrap_or_else(|e| e.into_inner()) = None;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authorization_requires_the_complete_bearer_value() {
        assert!(matches_token(b"Bearer fixture", b"Bearer fixture"));
        assert!(!matches_token(b"Bearer discarded", b"Bearer fixture"));
        assert!(!matches_token(b"Bearer fixturE", b"Bearer fixture"));
        assert!(!matches_token(b"fixture", b"Bearer fixture"));
    }
}

fn reply(status: StatusCode, value: Option<Value>) -> Response<Full<Bytes>> {
    let body = value.map_or_else(Bytes::new, |value| Bytes::from(value.to_string()));
    Response::builder().status(status).header("Content-Type", "application/json")
        .header("Cache-Control", "no-store").body(Full::new(body)).expect("known headers")
}

fn matches_token(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |different, (x,y)| different | (x ^ y)) == 0
}

async fn dispatch(app: AppHandle, conn: Arc<Connection>, request: Request<Incoming>) -> Response<Full<Bytes>> {
    let s = app.state::<App>();
    if request.uri().path() != "/mcp" || request.uri().query().is_some() { return reply(StatusCode::NOT_FOUND, None); }
    let headers = request.headers();
    let host = format!("127.0.0.1:{}", conn.port);
    if headers.contains_key("origin") || headers.get("host").and_then(|h| h.to_str().ok()) != Some(host.as_str()) {
        return reply(StatusCode::FORBIDDEN, None);
    }
    if !headers.get("authorization").is_some_and(|a| matches_token(a.as_bytes(), conn.auth.as_bytes())) {
        return reply(StatusCode::UNAUTHORIZED, None);
    }
    if request.method() != Method::POST { return reply(StatusCode::METHOD_NOT_ALLOWED, None); }
    let Ok(body) = Limited::new(request.into_body(), 16_384).collect().await else { return reply(StatusCode::PAYLOAD_TOO_LARGE, None); };
    let Ok(rpc) = serde_json::from_slice::<Value>(&body.to_bytes()) else {
        return reply(StatusCode::BAD_REQUEST, Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Invalid JSON"}})));
    };
    let value = {
        // Stop or rotate invalidates work from any previous connection.
        let entry = s.mcp.connection.lock().unwrap_or_else(|e| e.into_inner());
        if !entry.as_ref().is_some_and(|active| Arc::ptr_eq(active, &conn)) || s.vault.is_locked() || mode(&s) == LocalMcpMode::Off
            || crate::update_handoff::health_pending() || s.self_update.installing() {
            return reply(StatusCode::FORBIDDEN, None);
        }
        respond(&s, rpc)
    };
    if value.is_none() { reply(StatusCode::ACCEPTED, None) } else { reply(StatusCode::OK, value) }
}

fn respond(s: &App, rpc: Value) -> Option<Value> {
    let id = rpc.get("id").cloned().unwrap_or(Value::Null);
    let error = |code, message| Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}}));
    if rpc.get("jsonrpc").and_then(Value::as_str) != Some("2.0") { return error(-32600, "Invalid request"); }
    let Some(method) = rpc.get("method").and_then(Value::as_str) else { return error(-32600, "Missing method"); };
    if rpc.get("id").is_none() { return None; }
    let out = match method {
        "initialize" => {
            let protocol = rpc.pointer("/params/protocolVersion").and_then(Value::as_str);
            let protocol = match protocol { Some("2025-03-26") => "2025-03-26", Some("2025-06-18") => "2025-06-18", _ => "2025-11-25" };
            json!({"protocolVersion":protocol,"capabilities":{"tools":{}},"serverInfo":{"name":"UnknownALT","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => {
            let mut tools = vec![
                read_tool("accounts", "List account labels and sign-in status."),
                read_tool("clients", "List managed clients and their status."),
                read_tool("activity", "Read recent local activity."),
            ];
            if mode(s) == LocalMcpMode::Manage {
                tools.push(json!({"name":"client_window","description":"Focus, minimize or restore a managed window.",
                    "inputSchema":{"type":"object","additionalProperties":false,"required":["instanceId","action"],
                    "properties":{"instanceId":{"type":"string"},"action":{"enum":["focus","restore","minimize"]}}}}));
            }
            json!({"tools":tools})
        }
        "tools/call" => {
            let Some(name) = rpc.pointer("/params/name").and_then(Value::as_str) else { return error(-32602, "Missing tool name"); };
            let args = rpc.pointer("/params/arguments").unwrap_or(&Value::Null);
            if !matches!(name, "accounts" | "clients" | "activity" | "client_window") { return error(-32602, "Unknown tool"); }
            let result = call(s, name, args);
            log::info!("Local MCP: {name} {}", if result.is_ok() { "completed" } else { "refused or failed" });
            match result {
                Ok(value) => json!({"content":[{"type":"text","text":value.to_string()}]}),
                Err(_) => json!({"isError":true,"content":[{"type":"text","text":"Action unavailable in the current MCP mode or client state."}]}),
            }
        }
        _ => return error(-32601, "Method not found"),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":out}))
}

fn read_tool(name: &str, description: &str) -> Value {
    json!({"name":name,"description":description,"inputSchema":{"type":"object","additionalProperties":false},
        "annotations":{"readOnlyHint":true,"openWorldHint":false}})
}

fn call(s: &App, name: &str, args: &Value) -> Result<Value> {
    use crate::instances::{process, window::{self, Show}};
    match name {
        "accounts" => {
            let private = s.db.settings()?.streamer_mode;
            let rows: Vec<_> = s.db.accounts()?.into_iter().take(500).map(|a| {
                let label = if private { format!("Account {}", a.id) } else { crate::launcher::bulk::name_of(&a) };
                json!({"id":a.id,"label":label,"main":a.main,"status":a.status})
            }).collect();
            Ok(json!(rows))
        }
        "clients" => {
            let rows: Vec<_> = s.tracker.clients().into_iter().take(500).filter_map(|(id, ..)| s.tracker.get(&id)).map(|i|
                json!({"instanceId":i.id,"accountId":i.account_id,"status":i.state,"held":i.held})).collect();
            let v = s.db.settings()?;
            let main = s.db.main_account_id()?;
            let id = s.tracker.list().into_iter().find(|i| Some(i.account_id) == main && i.state == crate::model::InstanceState::InGame).map(|i| i.id);
            let frames = id.as_deref().and_then(|id| s.tuner.frames(id));
            Ok(json!({"clients":rows,"tuner":{"mode":v.tuner_mode,"target":v.tuner_target,
                "mainFps":frames.map(|f| f.fps),"activeStep":s.tuner.step(&v,id.as_deref())}}))
        }
        "activity" => {
            let rows: Vec<_> = s.db.activity_since(crate::commands::now_ms() - crate::activity::RETENTION_MS)?
                .into_iter().take(100).map(|e| json!({"accountId":e.account_id,"event":e.kind,"at":e.at})).collect();
            Ok(json!(rows))
        }
        "client_window" if mode(s) == LocalMcpMode::Manage => {
            let id = args.get("instanceId").and_then(Value::as_str).ok_or(AppError::NotFound)?;
            let what = match args.get("action").and_then(Value::as_str) {
                Some("focus") => Show::Focus, Some("restore") => Show::Restore, Some("minimize") => Show::Minimize,
                _ => return Err(AppError::NotFound),
            };
            let account = s.tracker.get(id).ok_or(AppError::NotFound)?.account_id;
            if what == Show::Minimize && s.db.main_account_id()? == Some(account) { return Err(AppError::NotFound); }
            let (_, pid, started, _) = s.tracker.clients().into_iter().find(|client| client.0 == id).ok_or(AppError::NotFound)?;
            if process::start_time(pid) != Some(started) { return Err(AppError::NotFound); }
            window::show(pid, what)?;
            Ok(json!({"ok":true}))
        }
        _ => Err(AppError::NotFound),
    }
}
