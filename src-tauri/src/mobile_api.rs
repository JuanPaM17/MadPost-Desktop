use axum::{
    extract::{connect_info::ConnectInfo, ws::{Message, WebSocket, WebSocketUpgrade}, Query, State},
    http::{Method, StatusCode, Uri},
    middleware,
    response::IntoResponse,
    routing::get,
    Router,
};
use mdns_sd::{ServiceDaemon, ServiceInfo};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, net::{SocketAddr, TcpListener, UdpSocket}, path::PathBuf, sync::{Arc, Mutex}};
use tokio::sync::{broadcast, oneshot};
use tower_http::{
    cors::{Any, CorsLayer},
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, COOKIE};
use axum::http::HeaderValue;

use crate::api::{web_or_jwt_middleware, verify_jwt, ApiContext, WsClientInfo};

const API_PORT: u16 = 8765;

// ---------------------------------------------------------------------------
// Maquina de estados del servidor
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiServerState {
    Disabled,
    WaitingContext,
    Starting,
    Active,
    Stopping,
    Error(String),
}

// ---------------------------------------------------------------------------
// Estado en memoria del servidor y mDNS
// ---------------------------------------------------------------------------

pub struct MobileRuntimeState {
    api: Mutex<Option<ApiHandle>>,
    mdns: Mutex<Option<MdnsHandle>>,
    clients: Arc<Mutex<HashMap<String, WsClientInfo>>>,
    jwt_secret: Mutex<Option<String>>,
    broadcast_tx: broadcast::Sender<String>,
    pub server_state: Mutex<ApiServerState>,
    // Clave de contexto activo: "tenantId:dbPath". Permite detectar cambios de DB (ej. demo vs real).
    active_context_key: Mutex<Option<String>>,
    // Ruta al directorio dist-web/ distribuido con el instalador. None si no esta disponible.
    pub web_dist_path: Mutex<Option<PathBuf>>,
    // Almacen de sesiones web. Persiste entre reinicios del servidor HTTP si el contexto no cambia.
    pub web_sessions: std::sync::Arc<crate::web_session::WebSessionStore>,
    // Rastreador de intentos fallidos de login (rate limiting).
    pub login_attempts: std::sync::Arc<crate::web_session::LoginAttemptTracker>,
}

impl Default for MobileRuntimeState {
    fn default() -> Self {
        let (broadcast_tx, _) = broadcast::channel(64);
        Self {
            api: Mutex::new(None),
            mdns: Mutex::new(None),
            clients: Arc::new(Mutex::new(HashMap::new())),
            jwt_secret: Mutex::new(None),
            broadcast_tx,
            server_state: Mutex::new(ApiServerState::Disabled),
            active_context_key: Mutex::new(None),
            web_dist_path: Mutex::new(None),
            web_sessions: std::sync::Arc::new(crate::web_session::WebSessionStore::default()),
            login_attempts: std::sync::Arc::new(crate::web_session::LoginAttemptTracker::default()),
        }
    }
}

struct ApiHandle { shutdown: oneshot::Sender<()> }
struct MdnsHandle { daemon: ServiceDaemon, fullname: String }

#[derive(Serialize)]
pub struct NativeResult { pub active: bool, pub message: String }

#[derive(Serialize)]
pub struct MobileApiStatus {
    pub active: bool,
    pub port: u16,
    pub local_ip: Option<String>,
    pub local_ips: Vec<String>,
    pub clients: Vec<WsClientInfo>,
    pub state: ApiServerState,
}

#[derive(Deserialize)]
struct WsQueryParams { token: Option<String> }

// ---------------------------------------------------------------------------
// Ciclo de vida del servidor
// ---------------------------------------------------------------------------

pub fn broadcast_table_updated(state: &MobileRuntimeState, table_id: String) {
    let _ = state.broadcast_tx.send(
        serde_json::json!({ "type": "TABLE_UPDATED", "tableId": table_id, "orderId": null, "saleId": null }).to_string()
    );
}

pub fn broadcast_catalog_changed(state: &MobileRuntimeState, kind: String) {
    let _ = state.broadcast_tx.send(
        serde_json::json!({ "type": "CATALOG_CHANGED", "kind": kind }).to_string()
    );
}

/// Inicia el servidor HTTP.
/// db_path: ruta absoluta al archivo SQLite que debe usar este servidor.
/// Si el servidor ya esta activo para el mismo contexto (tenant+db), retorna sin reiniciar.
/// Si el contexto cambio (ej. de DB real a DB demo), detiene el servidor anterior primero.
pub fn start_api(
    state: &MobileRuntimeState,
    tenant_id: String,
    tenant_name: String,
    tenant_address: String,
    db_path: String,
) -> NativeResult {
    let web_dist = state.web_dist_path.lock().ok().and_then(|p| p.clone());
    let context_key = format!("{}:{}", tenant_id, db_path);

    // Verificar si ya hay un servidor activo para este mismo contexto
    {
        let api = match state.api.lock() {
            Ok(v) => v,
            Err(_) => return NativeResult { active: false, message: "API state lock unavailable".to_string() },
        };
        if api.is_some() {
            let current_key = state.active_context_key.lock()
                .ok()
                .and_then(|k| k.clone());
            if current_key.as_deref() == Some(&context_key) {
                return NativeResult { active: true, message: format!("MadPost API already listening on 0.0.0.0:{API_PORT}") };
            }
            // Contexto diferente: invalidar sesiones del contexto anterior antes de detener.
            if let Some(ref old_key) = current_key {
                state.web_sessions.invalidate_context(old_key);
            }
            // Detener servidor anterior. Soltar el lock de api primero.
            drop(api);
            stop_api_internal(state);
            unpublish_mdns_internal(state);
        }
    }

    if let Ok(mut s) = state.server_state.lock() { *s = ApiServerState::Starting; }

    let jwt_secret = {
        let mut guard = match state.jwt_secret.lock() {
            Ok(v) => v,
            Err(_) => {
                if let Ok(mut s) = state.server_state.lock() { *s = ApiServerState::Error("JWT secret lock unavailable".to_string()); }
                return NativeResult { active: false, message: "JWT secret lock unavailable".to_string() };
            }
        };
        if guard.is_none() {
            let bytes: Vec<u8> = (0..32).map(|_| rand_byte()).collect();
            *guard = Some(hex_encode(&bytes));
        }
        guard.clone().unwrap()
    };

    let listener = match TcpListener::bind(("0.0.0.0", API_PORT)) {
        Ok(l) => l,
        Err(e) => {
            if let Ok(mut s) = state.server_state.lock() { *s = ApiServerState::Error(format!("Port {API_PORT} unavailable: {e}")); }
            return NativeResult { active: false, message: format!("MadPost API not started on port {API_PORT}: {e}") };
        }
    };
    if let Err(e) = listener.set_nonblocking(true) {
        if let Ok(mut s) = state.server_state.lock() { *s = ApiServerState::Error(format!("Socket setup failed: {e}")); }
        return NativeResult { active: false, message: format!("MadPost API socket setup failed: {e}") };
    }

    let (shutdown, receiver) = oneshot::channel::<()>();
    let context = ApiContext {
        tenant_id,
        tenant_name,
        tenant_address,
        db_path,
        jwt_secret,
        clients: Arc::clone(&state.clients),
        broadcast_tx: state.broadcast_tx.clone(),
        context_key: context_key.clone(),
        web_sessions: std::sync::Arc::clone(&state.web_sessions),
        login_attempts: std::sync::Arc::clone(&state.login_attempts),
    };

    tauri::async_runtime::spawn(async move {
        let listener = match tokio::net::TcpListener::from_std(listener) {
            Ok(l) => l,
            Err(e) => { eprintln!("MadPost API listener conversion failed: {e}"); return; }
        };
        if let Err(e) = axum::serve(
            listener,
            router(context, web_dist).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async { let _ = receiver.await; })
        .await
        {
            eprintln!("MadPost API server error: {e}");
        }
    });

    if let Ok(mut api) = state.api.lock() { *api = Some(ApiHandle { shutdown }); }
    if let Ok(mut k) = state.active_context_key.lock() { *k = Some(context_key); }
    if let Ok(mut s) = state.server_state.lock() { *s = ApiServerState::Active; }
    NativeResult { active: true, message: format!("MadPost API listening on http://0.0.0.0:{API_PORT}/") }
}

pub fn stop_api(state: &MobileRuntimeState) -> NativeResult {
    if let Ok(mut s) = state.server_state.lock() { *s = ApiServerState::Stopping; }
    let result = stop_api_internal(state);
    if let Ok(mut k) = state.active_context_key.lock() { *k = None; }
    if let Ok(mut s) = state.server_state.lock() {
        *s = if result.active { ApiServerState::Active } else { ApiServerState::Disabled };
    }
    result
}

/// Detiene el servidor HTTP y mDNS al cerrar la aplicacion.
/// Invocado desde el handler RunEvent::Exit en lib.rs.
/// Invalida todas las sesiones web activas para que el proximo inicio
/// requiera login nuevamente.
pub fn stop_api_on_exit(state: &MobileRuntimeState) {
    state.web_sessions.invalidate_all();
    stop_api_internal(state);
    unpublish_mdns_internal(state);
    if let Ok(mut k) = state.active_context_key.lock() { *k = None; }
    if let Ok(mut s) = state.server_state.lock() { *s = ApiServerState::Disabled; }
}

fn stop_api_internal(state: &MobileRuntimeState) -> NativeResult {
    let mut api = match state.api.lock() {
        Ok(v) => v,
        Err(_) => return NativeResult { active: false, message: "API state lock unavailable".to_string() },
    };
    if let Some(handle) = api.take() {
        let _ = handle.shutdown.send(());
        if let Ok(mut clients) = state.clients.lock() { clients.clear(); }
        NativeResult { active: false, message: "MadPost API stopped".to_string() }
    } else {
        NativeResult { active: false, message: "MadPost API was not running".to_string() }
    }
}

pub fn api_status(state: &MobileRuntimeState) -> MobileApiStatus {
    let handle_exists = state.api.lock().map(|a| a.is_some()).unwrap_or(false);
    // Solo hacer TCP probe si el handle existe (evita probes innecesarios cuando esta detenido)
    let tcp_ok = handle_exists && std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], API_PORT)),
        std::time::Duration::from_millis(500),
    ).is_ok();
    let active = handle_exists && tcp_ok;
    // Si el handle existe pero TCP falla -> el server cayo, limpiar para poder reiniciar
    if handle_exists && !tcp_ok {
        if let Ok(mut api) = state.api.lock() { *api = None; }
        if let Ok(mut k) = state.active_context_key.lock() { *k = None; }
        if let Ok(mut s) = state.server_state.lock() {
            if *s == ApiServerState::Active {
                *s = ApiServerState::Error("Server handle present but port unreachable".to_string());
            }
        }
    }
    let server_state = state.server_state.lock()
        .map(|s| s.clone())
        .unwrap_or(ApiServerState::Error("State lock unavailable".to_string()));
    let mut clients = state.clients.lock()
        .map(|c| c.values().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    clients.sort_by(|a, b| a.ip.cmp(&b.ip));
    let all_ips = local_ips();
    let primary_ip = all_ips.first().cloned().or_else(local_ipv4);
    MobileApiStatus { active, port: API_PORT, local_ip: primary_ip, local_ips: all_ips, clients, state: server_state }
}

// ---------------------------------------------------------------------------
// mDNS
// ---------------------------------------------------------------------------

pub fn publish_mdns(state: &MobileRuntimeState, tenant_id: String, tenant_name: String, tenant_address: String) -> NativeResult {
    let mut mdns = match state.mdns.lock() {
        Ok(v) => v,
        Err(_) => return NativeResult { active: false, message: "mDNS state lock unavailable".to_string() },
    };
    if mdns.is_some() {
        return NativeResult { active: true, message: "mDNS service already published".to_string() };
    }
    let daemon = match ServiceDaemon::new() {
        Ok(d) => d,
        Err(e) => return NativeResult { active: false, message: format!("mDNS not published: {e}") },
    };
    let safe_name: String = tenant_name.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let instance_name = format!("MadPost-{}", safe_name.trim_matches('-'));
    let mut properties = HashMap::new();
    properties.insert("version".to_string(), env!("CARGO_PKG_VERSION").to_string());
    properties.insert("tenantId".to_string(), tenant_id);
    properties.insert("tenantName".to_string(), tenant_name);
    properties.insert("tenantAddress".to_string(), tenant_address);
    let service = match ServiceInfo::new("_madpost._tcp.local.", &instance_name, "madpost.local.", "", API_PORT, properties) {
        Ok(s) => s,
        Err(e) => return NativeResult { active: false, message: format!("mDNS service configuration failed: {e}") },
    };
    let fullname = service.get_fullname().to_string();
    match daemon.register(service) {
        Ok(_) => {
            *mdns = Some(MdnsHandle { daemon, fullname });
            NativeResult { active: true, message: format!("mDNS published: {instance_name} on port {API_PORT}") }
        }
        Err(e) => NativeResult { active: false, message: format!("mDNS not published: {e}") },
    }
}

pub fn unpublish_mdns(state: &MobileRuntimeState) -> NativeResult {
    unpublish_mdns_internal(state)
}

fn unpublish_mdns_internal(state: &MobileRuntimeState) -> NativeResult {
    let mut mdns = match state.mdns.lock() {
        Ok(v) => v,
        Err(_) => return NativeResult { active: false, message: "mDNS state lock unavailable".to_string() },
    };
    if let Some(handle) = mdns.take() {
        let _ = handle.daemon.unregister(&handle.fullname);
        let _ = handle.daemon.shutdown();
        NativeResult { active: false, message: "mDNS unpublished".to_string() }
    } else {
        NativeResult { active: false, message: "mDNS was not published".to_string() }
    }
}

// ---------------------------------------------------------------------------
// Router principal
// ---------------------------------------------------------------------------

fn router(context: ApiContext, web_dist: Option<PathBuf>) -> Router {
    // CORS: solo el proxy Vite de desarrollo (puerto 1421) y el origen mismo servidor.
    // En produccion el frontend se sirve desde el mismo origen que la API (Axum ServeDir),
    // por lo que peticiones normales no van cross-origin y CORS no aplica.
    // El proxy Vite en dev necesita acceso desde localhost:1421 -> localhost:8765.
    // Any solo se mantiene para /madpost-discovery (endpoint de descubrimiento, no sensible).
    let cors_discovery = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET])
        .allow_headers(Any);

    let cors_api = CorsLayer::new()
        .allow_origin([
            "http://localhost:1421".parse::<HeaderValue>().unwrap_or(HeaderValue::from_static("http://localhost:1421")),
            "http://127.0.0.1:1421".parse::<HeaderValue>().unwrap_or(HeaderValue::from_static("http://127.0.0.1:1421")),
        ])
        .allow_methods([Method::GET, Method::POST, Method::PATCH, Method::DELETE, Method::PUT])
        .allow_headers([CONTENT_TYPE, AUTHORIZATION, COOKIE])
        .allow_credentials(true);

    // Cabeceras de seguridad para todas las respuestas.
    // X-Content-Type-Options: evita MIME sniffing.
    // X-Frame-Options: evita clickjacking.
    let sec_cto = SetResponseHeaderLayer::overriding(
        axum::http::header::HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    let sec_xfo = SetResponseHeaderLayer::overriding(
        axum::http::header::HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static("SAMEORIGIN"),
    );

    let public = crate::api::auth::public_router()
        .route("/ws", get(websocket))
        .layer(cors_api.clone());

    // /madpost-discovery con CORS abierto (no sensible, necesario para descubrimiento desde otros origenes)
    let discovery_route = axum::Router::new()
        .route("/madpost-discovery", get(discovery))
        .layer(cors_discovery);

    // Las rutas protegidas aceptan JWT (mobile) y sesion web (cookie).
    // web_or_jwt_middleware inyecta AuthUser con permisos para ambos casos.
    // Los handlers verifican permisos via user.permissions cuando is_web_session=true.
    let protected = crate::api::auth::protected_router()
        .merge(crate::api::catalog::router())
        .merge(crate::api::config::router())
        .merge(crate::api::cash::router())
        .merge(crate::api::dashboard::router())
        .merge(crate::api::sales::router())
        .merge(crate::api::tables::router())
        .layer(middleware::from_fn_with_state(context.clone(), web_or_jwt_middleware))
        .layer(cors_api);

    // Las rutas de API tienen prioridad absoluta sobre el ServeDir.
    let api_routes = public.merge(protected).merge(discovery_route).with_state(context);

    match web_dist {
        Some(dist_path) => {
            let index_path = dist_path.join("index.html");
            let serve_dir = ServeDir::new(&dist_path)
                .not_found_service(ServeFile::new(&index_path));
            api_routes
                .fallback_service(serve_dir)
                .layer(sec_xfo)
                .layer(sec_cto)
        }
        None => {
            api_routes
                .fallback(no_web_ui)
                .layer(sec_xfo)
                .layer(sec_cto)
        }
    }
}

// ---------------------------------------------------------------------------
// Discovery y fallback
// ---------------------------------------------------------------------------

async fn no_web_ui(_uri: Uri) -> impl IntoResponse {
    (StatusCode::SERVICE_UNAVAILABLE, "Web UI not available")
}

async fn discovery(State(context): State<ApiContext>) -> impl axum::response::IntoResponse {
    let ips = local_ips();
    axum::Json(serde_json::json!({
        "tenantId": context.tenant_id,
        "tenantName": context.tenant_name,
        "tenantAddress": context.tenant_address,
        "version": env!("CARGO_PKG_VERSION"),
        "port": API_PORT,
        "localIps": ips,
    }))
}

// ---------------------------------------------------------------------------
// WebSocket
// ---------------------------------------------------------------------------

async fn websocket(
    State(context): State<ApiContext>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
    Query(params): Query<WsQueryParams>,
    headers: axum::http::HeaderMap,
    upgrade: WebSocketUpgrade,
) -> impl IntoResponse {
    let from_loopback = address.ip().is_loopback();

    // JWT token valido (mobile)
    let jwt_valid = params.token
        .as_deref()
        .and_then(|t| verify_jwt(t, &context.jwt_secret))
        .is_some();

    // Cookie de sesion web valida
    let web_session_valid = {
        use crate::web_session::SESSION_COOKIE_NAME;
        let token = headers.get("cookie")
            .and_then(|v| v.to_str().ok())
            .and_then(|cookie| {
                for part in cookie.split(';') {
                    let part = part.trim();
                    if let Some(rest) = part.strip_prefix(SESSION_COOKIE_NAME) {
                        if let Some(value) = rest.strip_prefix('=') {
                            return Some(value.to_string());
                        }
                    }
                }
                None
            });
        token.and_then(|t| context.web_sessions.touch_and_get(&t, &context.context_key)).is_some()
    };

    let token_valid = from_loopback || jwt_valid || web_session_valid;

    if !token_valid {
        return (axum::http::StatusCode::UNAUTHORIZED, "Token invalido o expirado.").into_response();
    }

    upgrade.on_upgrade(move |socket| websocket_session(socket, context, address)).into_response()
}

async fn websocket_session(mut socket: WebSocket, context: ApiContext, address: SocketAddr) {
    let ip = address.ip().to_string();
    if let Ok(mut clients) = context.clients.lock() {
        clients.insert(ip.clone(), WsClientInfo { ip: ip.clone(), connected_at: chrono::Utc::now().to_rfc3339() });
    }

    let mut rx = context.broadcast_tx.subscribe();

    loop {
        tokio::select! {
            // Mensajes entrantes del cliente (solo para detectar desconexion)
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {}
                }
            }
            // Eventos del broadcast channel -> enviar al cliente
            event = rx.recv() => {
                match event {
                    Ok(text) => {
                        if socket.send(Message::Text(text.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
        }
    }

    if let Ok(mut clients) = context.clients.lock() { clients.remove(&ip); }
}

// ---------------------------------------------------------------------------
// Helpers internos
// ---------------------------------------------------------------------------

/// Devuelve la IP primaria de la red fisica (la misma que usa el sistema para salir a Internet).
/// Usa el truco UDP: conectar a 8.8.8.8 sin enviar paquetes, leer la IP local resultante.
fn local_ipv4() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    let addr = socket.local_addr().ok()?;
    let ip = addr.ip();
    if ip.is_ipv4() && !ip.is_loopback() { Some(ip.to_string()) } else { None }
}

/// Devuelve todas las IPs IPv4 de la maquina accesibles desde la LAN.
/// Filtra: loopback (127.x), link-local (169.254.x), y rangos tipicos de adaptadores
/// virtuales (Hyper-V / Docker / WSL en 172.16-31, VirtualBox host-only en 192.168.56.x).
fn local_ips() -> Vec<String> {
    let hostname = get_hostname().unwrap_or_default();
    let mut candidates: Vec<String> = if !hostname.is_empty() {
        use std::net::ToSocketAddrs;
        (hostname.as_str(), 0u16).to_socket_addrs()
            .map(|iter| {
                iter.filter_map(|sa| {
                    let ip = sa.ip();
                    if !ip.is_ipv4() || ip.is_loopback() || is_virtual_adapter(&ip) { return None; }
                    Some(ip.to_string())
                }).collect()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    // Poner la IP primaria primero; si no estaba en la lista, insertarla.
    if let Some(primary) = local_ipv4() {
        if let Some(pos) = candidates.iter().position(|ip| *ip == primary) {
            candidates.swap(0, pos);
        } else if !candidates.contains(&primary) {
            candidates.insert(0, primary);
        }
    }
    candidates.dedup();
    candidates
}

fn is_virtual_adapter(ip: &std::net::IpAddr) -> bool {
    if let std::net::IpAddr::V4(v4) = ip {
        let o = v4.octets();
        // Link-local: 169.254.x.x
        if o[0] == 169 && o[1] == 254 { return true; }
        // Hyper-V Default Switch / Docker / WSL: 172.16.0.0/12
        if o[0] == 172 && o[1] >= 16 && o[1] <= 31 { return true; }
        // VirtualBox host-only por defecto: 192.168.56.x
        if o[0] == 192 && o[1] == 168 && o[2] == 56 { return true; }
    }
    false
}

/// Obtiene el nombre del host sin crates externos.
/// Windows expone COMPUTERNAME; Linux/Mac expone HOSTNAME o /proc/sys/kernel/hostname.
fn get_hostname() -> Option<String> {
    if let Ok(name) = std::env::var("COMPUTERNAME") {
        if !name.is_empty() { return Some(name); }
    }
    if let Ok(name) = std::env::var("HOSTNAME") {
        if !name.is_empty() { return Some(name); }
    }
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn rand_byte() -> u8 {
    use std::time::{SystemTime, UNIX_EPOCH};
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().subsec_nanos();
    let c = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    ((t ^ (c as u32).wrapping_mul(0x9e3779b9)) & 0xff) as u8
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}
