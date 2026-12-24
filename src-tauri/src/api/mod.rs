pub mod auth;
pub mod cash;
pub mod catalog;
pub mod config;
pub mod dashboard;
pub mod sales;
pub mod tables;

use axum::{
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::IntoResponse,
    Json,
};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::{Arc, Mutex}};

// ---------------------------------------------------------------------------
// Tipos compartidos
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct ApiContext {
    pub tenant_id: String,
    pub tenant_name: String,
    pub tenant_address: String,
    pub db_path: String,
    pub jwt_secret: String,
    pub clients: Arc<Mutex<HashMap<String, WsClientInfo>>>,
    pub broadcast_tx: tokio::sync::broadcast::Sender<String>,
    /// Clave de contexto activo al momento de construir este ApiContext.
    /// Formato: "tenantId:dbPath". Las sesiones web con un context_key diferente
    /// son automaticamente invalidas.
    pub context_key: String,
    /// Almacen de sesiones web compartido entre todas las requests.
    pub web_sessions: Arc<crate::web_session::WebSessionStore>,
    /// Rastreador de intentos fallidos de login (rate limiting por IP).
    pub login_attempts: Arc<crate::web_session::LoginAttemptTracker>,
}

#[derive(Clone, Serialize)]
pub struct WsClientInfo {
    pub ip: String,
    pub connected_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,
    pub username: String,
    pub role: String,
    pub tenant_id: String,
    pub exp: u64,
}

#[derive(Clone, Debug)]
pub struct AuthUser {
    pub user_id: String,
    pub username: String,
    /// Nombre para mostrar (display_name si existe, sino username). Usar esto en auditorias y logs.
    pub display_name: String,
    pub role: String,
    pub tenant_id: String,
    /// Permisos activos del usuario. Vacio para sesiones JWT mobile (usan logica de rol).
    pub permissions: Vec<String>,
    /// true si la request viene de una sesion web (cookie), false si es JWT mobile.
    pub is_web_session: bool,
}

pub const JWT_EXPIRY_SECS: u64 = 60 * 60 * 24 * 30;

// ---------------------------------------------------------------------------
// Auth middleware
// ---------------------------------------------------------------------------

pub async fn auth_middleware(
    State(context): State<ApiContext>,
    mut req: Request<axum::body::Body>,
    next: Next,
) -> impl IntoResponse {
    let token = req
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_string);

    let claims = match token.and_then(|t| verify_jwt(&t, &context.jwt_secret)) {
        Some(c) => c,
        None => return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Token invalido o expirado." })),
        ).into_response(),
    };

    // Si viene X-Device-Id, verificar que el dispositivo este aprobado
    if let Some(device_id) = req.headers().get("x-device-id").and_then(|v| v.to_str().ok()).map(str::to_string) {
        let db_path = context.db_path.clone();
        let tenant_id = claims.tenant_id.clone();
        let status = tokio::task::spawn_blocking(move || {
            let conn = crate::db::open(&db_path).ok()?;
            conn.query_row(
                "SELECT status FROM mobile_devices WHERE id=?1 AND tenant_id=?2 LIMIT 1",
                rusqlite::params![device_id, tenant_id],
                |r| r.get::<_, String>(0),
            ).optional().ok()?
        }).await.unwrap_or(None);

        match status.as_deref() {
            Some("approved") => {}
            Some("revoked") => return (
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({ "error": "Dispositivo revocado." })),
            ).into_response(),
            _ => return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "error": "Dispositivo no autorizado." })),
            ).into_response(),
        }
    }

    req.extensions_mut().insert(AuthUser {
        user_id: claims.sub,
        display_name: claims.username.clone(),
        username: claims.username,
        role: claims.role,
        tenant_id: claims.tenant_id,
        permissions: vec![],
        is_web_session: false,
    });
    next.run(req).await.into_response()
}

// ---------------------------------------------------------------------------
// JWT helpers
// ---------------------------------------------------------------------------

pub fn verify_jwt(token: &str, secret: &str) -> Option<JwtClaims> {
    let key = DecodingKey::from_secret(secret.as_bytes());
    decode::<JwtClaims>(token, &key, &Validation::default())
        .ok()
        .map(|d| d.claims)
}

pub fn make_jwt(claims: &JwtClaims, secret: &str) -> Option<String> {
    encode(
        &Header::default(),
        claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .ok()
}

// ---------------------------------------------------------------------------
// WS broadcast helper
// ---------------------------------------------------------------------------

/// Envia un evento JSON a todos los clientes WebSocket conectados.
/// Los 7 tipos de evento siguen el esquema Java WsEvent: { type, tableId, orderId, saleId }.
pub fn broadcast(context: &ApiContext, event: serde_json::Value) {
    let _ = context.broadcast_tx.send(event.to_string());
}

// ---------------------------------------------------------------------------
// Middleware de autenticacion para rutas web (cookie de sesion)
// ---------------------------------------------------------------------------

/// Middleware para rutas que aceptan tanto JWT (mobile) como sesion web (cookie).
///
/// Si el header tiene Bearer token valido -> usa AuthUser de JWT (como antes).
/// Si tiene cookie de sesion valida -> inyecta AuthUser desde WebSession.
/// Si no tiene ninguno de los dos -> 401.
///
/// Tambien inyecta la WebSession como Extension para que los handlers puedan
/// verificar permisos especificos con `require_web_permission`.
pub async fn web_or_jwt_middleware(
    State(context): State<ApiContext>,
    mut req: Request<axum::body::Body>,
    next: Next,
) -> impl IntoResponse {
    // Intentar JWT primero (mobile API existente)
    let jwt_user = req
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .and_then(|t| verify_jwt(t, &context.jwt_secret));

    if let Some(claims) = jwt_user {
        // JWT valido: flujo mobile existente, sin verificacion de permiso granular
        // (mobile ya tiene logica propia por rol)
        if let Some(device_id) = req.headers().get("x-device-id").and_then(|v| v.to_str().ok()).map(str::to_string) {
            let db_path = context.db_path.clone();
            let tenant_id = claims.tenant_id.clone();
            let status = tokio::task::spawn_blocking(move || {
                let conn = crate::db::open(&db_path).ok()?;
                conn.query_row(
                    "SELECT status FROM mobile_devices WHERE id=?1 AND tenant_id=?2 LIMIT 1",
                    rusqlite::params![device_id, tenant_id],
                    |r| r.get::<_, String>(0),
                ).optional().ok()?
            }).await.unwrap_or(None);

            match status.as_deref() {
                Some("approved") => {}
                Some("revoked") => return (
                    StatusCode::FORBIDDEN,
                    Json(serde_json::json!({ "error": "Dispositivo revocado." })),
                ).into_response(),
                _ => return (
                    StatusCode::UNAUTHORIZED,
                    Json(serde_json::json!({ "error": "Dispositivo no autorizado." })),
                ).into_response(),
            }
        }
        req.extensions_mut().insert(AuthUser {
            user_id: claims.sub,
            display_name: claims.username.clone(),
            username: claims.username,
            role: claims.role,
            tenant_id: claims.tenant_id,
            permissions: vec![],  // JWT mobile: permisos no evaluados aqui
            is_web_session: false,
        });
        return next.run(req).await.into_response();
    }

    // Intentar sesion web (cookie)
    let token = req
        .headers()
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .and_then(|cookie| {
            use crate::web_session::SESSION_COOKIE_NAME;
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

    if let Some(token) = token {
        if let Some(session) = context.web_sessions.touch_and_get(&token, &context.context_key) {
            let display = if session.display_name.is_empty() { session.username.clone() } else { session.display_name.clone() };
            req.extensions_mut().insert(AuthUser {
                user_id: session.user_id.clone(),
                display_name: display,
                username: session.username.clone(),
                role: session.role.clone(),
                tenant_id: session.tenant_id.clone(),
                permissions: session.permissions.clone(),
                is_web_session: true,
            });
            req.extensions_mut().insert(session);
            return next.run(req).await.into_response();
        }
    }

    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "error": "Token invalido o expirado." })),
    ).into_response()
}

// ---------------------------------------------------------------------------
// Stub para endpoints sin implementar
// ---------------------------------------------------------------------------

pub async fn not_implemented() -> impl IntoResponse {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(serde_json::json!({
            "error": "not_implemented",
            "message": "Este endpoint esta registrado, pero su servicio aun no esta disponible."
        })),
    )
}
