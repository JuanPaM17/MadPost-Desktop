use axum::{extract::{ConnectInfo, Path, State}, http::{header, StatusCode}, response::IntoResponse, routing::{get, patch, post}, Extension, Json, Router};
use axum::http::HeaderValue;
use std::net::SocketAddr;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use super::{ApiContext, AuthUser, JwtClaims, JWT_EXPIRY_SECS, make_jwt};
use crate::web_session::{WebSession, SESSION_COOKIE_NAME, SESSION_MAX_SECS};

#[derive(Deserialize)]
struct LoginBody {
    username: String,
    password: String,
    #[serde(rename = "deviceId")]
    device_id: Option<String>,
}

#[derive(Deserialize)]
struct PatchDeviceBody {
    alias: Option<String>,
    status: Option<String>,
}

#[derive(Serialize)]
struct DeviceRow {
    id: String,
    alias: String,
    status: String,
    last_ip: Option<String>,
    last_seen_at: Option<String>,
    registered_at: String,
}

#[derive(Deserialize)]
struct UpdateProfileBody {
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    username: Option<String>,
    #[serde(rename = "currentPassword")]
    current_password: Option<String>,
    #[serde(rename = "newPassword")]
    new_password: Option<String>,
}

pub fn public_router() -> Router<ApiContext> {
    Router::new()
        .route("/api/v1/auth/ping", get(ping))
        .route("/api/v1/auth/login", post(login))
        .route("/api/v1/auth/device-status", get(device_status))
        .route("/api/v1/auth/web-login", post(web_login))
        .route("/api/v1/auth/web-logout", post(web_logout))
        .route("/api/v1/auth/web-me", get(web_me))
}

pub fn protected_router() -> Router<ApiContext> {
    Router::new()
        .route("/api/v1/auth/profile", get(get_profile).patch(update_profile))
        .route("/api/v1/devices", get(list_devices))
        .route("/api/v1/devices/{id}", patch(patch_device).delete(delete_device))
}

async fn ping() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "ok": true, "version": env!("CARGO_PKG_VERSION") }))
}

async fn login(
    State(context): State<ApiContext>,
    Json(body): Json<LoginBody>,
) -> impl IntoResponse {
    let username = body.username.trim().to_lowercase();
    let password = body.password.clone();
    let device_id = body.device_id.clone();

    let result = tokio::task::spawn_blocking(move || {
        let conn = crate::db::open(&context.db_path)?;

        // Si viene deviceId, verificar/registrar el dispositivo antes de validar credenciales
        if let Some(ref did) = device_id {
            let did = did.trim().to_string();
            if did.is_empty() {
                return Err("deviceId invalido.".to_string());
            }
            let status: Option<String> = conn.query_row(
                "SELECT status FROM mobile_devices WHERE id=?1 AND tenant_id=?2 LIMIT 1",
                rusqlite::params![did, context.tenant_id],
                |r| r.get(0),
            ).optional().map_err(|e| e.to_string())?;

            match status.as_deref() {
                None => {
                    // Primer intento — registrar como pending
                    let now = chrono::Utc::now().to_rfc3339();
                    conn.execute(
                        "INSERT INTO mobile_devices(id, tenant_id, status, registered_at) VALUES(?1, ?2, 'pending', ?3)",
                        rusqlite::params![did, context.tenant_id, now],
                    ).map_err(|e| e.to_string())?;
                    return Ok(serde_json::json!({ "requiresApproval": true }));
                }
                Some("pending") => {
                    return Ok(serde_json::json!({ "requiresApproval": true }));
                }
                Some("revoked") => {
                    return Err("Este dispositivo ha sido revocado.".to_string());
                }
                _ => {} // approved — continuar con login normal
            }
        }

        let mut stmt = conn.prepare(
            "SELECT id, username, password_hash, display_name, role FROM users \
             WHERE tenant_id=?1 AND LOWER(username)=?2 AND active=1 LIMIT 1",
        ).map_err(|e| e.to_string())?;
        let row = stmt.query_row(
            rusqlite::params![context.tenant_id, username],
            |row| Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
            )),
        ).optional().map_err(|e| e.to_string())?;

        let (user_id, uname, pw_hash, display_name, role) = match row {
            Some(r) => r,
            None => return Err("Usuario o contrasena incorrectos.".to_string()),
        };

        if !bcrypt::verify(&password, &pw_hash).unwrap_or(false) {
            return Err("Usuario o contrasena incorrectos.".to_string());
        }

        // Actualizar last_seen_at del dispositivo si aplica
        if let Some(ref did) = device_id {
            let now = chrono::Utc::now().to_rfc3339();
            let _ = conn.execute(
                "UPDATE mobile_devices SET last_seen_at=?1 WHERE id=?2 AND tenant_id=?3",
                rusqlite::params![now, did, context.tenant_id],
            );
        }

        let exp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() + JWT_EXPIRY_SECS;

        let claims = JwtClaims {
            sub: user_id.clone(),
            username: uname.clone(),
            role: role.clone(),
            tenant_id: context.tenant_id.clone(),
            exp,
        };

        let token = make_jwt(&claims, &context.jwt_secret)
            .ok_or_else(|| "No fue posible generar el token.".to_string())?;

        Ok(serde_json::json!({
            "token": token,
            "userId": user_id,
            "username": uname,
            "displayName": display_name.unwrap_or_else(|| uname.clone()),
            "role": role,
            "tenantId": context.tenant_id,
        }))
    }).await;

    match result {
        Ok(Ok(payload)) => {
            if payload.get("requiresApproval").and_then(|v| v.as_bool()).unwrap_or(false) {
                (StatusCode::ACCEPTED, Json(payload)).into_response()
            } else {
                (StatusCode::OK, Json(payload)).into_response()
            }
        }
        Ok(Err(msg)) => {
            let status = if msg.contains("revocado") { StatusCode::FORBIDDEN } else { StatusCode::UNAUTHORIZED };
            (status, Json(serde_json::json!({ "error": msg }))).into_response()
        }
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Error interno." }))).into_response(),
    }
}

// ---------------------------------------------------------------------------
// GET /api/v1/auth/device-status?deviceId=xxx  (publico)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct DeviceStatusQuery { #[serde(rename = "deviceId")] device_id: String }

async fn device_status(
    State(context): State<ApiContext>,
    axum::extract::Query(query): axum::extract::Query<DeviceStatusQuery>,
) -> impl IntoResponse {
    let device_id = query.device_id.clone();
    let result = tokio::task::spawn_blocking(move || {
        let conn = crate::db::open(&context.db_path)?;
        let status: Option<String> = conn.query_row(
            "SELECT status FROM mobile_devices WHERE id=?1 AND tenant_id=?2 LIMIT 1",
            rusqlite::params![device_id, context.tenant_id],
            |r| r.get(0),
        ).optional().map_err(|e| e.to_string())?;
        Ok::<String, String>(status.unwrap_or_else(|| "unknown".to_string()))
    }).await;
    match result {
        Ok(Ok(status)) => (StatusCode::OK, Json(serde_json::json!({ "status": status }))).into_response(),
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e }))).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Error interno." }))).into_response(),
    }
}

// ---------------------------------------------------------------------------
// GET /api/v1/devices  (admin)
// ---------------------------------------------------------------------------

async fn list_devices(
    State(context): State<ApiContext>,
    Extension(user): Extension<AuthUser>,
) -> impl IntoResponse {
    if user.role != "ADMIN" && user.role != "SUPERADMIN" {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({ "error": "Sin permiso." }))).into_response();
    }
    let tenant_id = user.tenant_id.clone();
    let result = tokio::task::spawn_blocking(move || {
        let conn = crate::db::open(&context.db_path)?;
        let mut stmt = conn.prepare(
            "SELECT id, alias, status, last_ip, last_seen_at, registered_at FROM mobile_devices WHERE tenant_id=?1 ORDER BY registered_at DESC",
        ).map_err(|e| e.to_string())?;
        let rows = stmt.query_map(rusqlite::params![tenant_id], |r| Ok(DeviceRow {
            id: r.get(0)?,
            alias: r.get(1)?,
            status: r.get(2)?,
            last_ip: r.get(3)?,
            last_seen_at: r.get(4)?,
            registered_at: r.get(5)?,
        })).map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect::<Vec<_>>();
        Ok::<Vec<DeviceRow>, String>(rows)
    }).await;
    match result {
        Ok(Ok(rows)) => (StatusCode::OK, Json(serde_json::json!(rows))).into_response(),
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e }))).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Error interno." }))).into_response(),
    }
}

// ---------------------------------------------------------------------------
// PATCH /api/v1/devices/:id  (admin)
// ---------------------------------------------------------------------------

async fn patch_device(
    State(context): State<ApiContext>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<String>,
    Json(body): Json<PatchDeviceBody>,
) -> impl IntoResponse {
    if user.role != "ADMIN" && user.role != "SUPERADMIN" {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({ "error": "Sin permiso." }))).into_response();
    }
    let tenant_id = user.tenant_id.clone();
    let result = tokio::task::spawn_blocking(move || {
        let conn = crate::db::open(&context.db_path)?;
        if let Some(ref alias) = body.alias {
            conn.execute(
                "UPDATE mobile_devices SET alias=?1 WHERE id=?2 AND tenant_id=?3",
                rusqlite::params![alias.trim(), id, tenant_id],
            ).map_err(|e| e.to_string())?;
        }
        if let Some(ref status) = body.status {
            if status != "approved" && status != "revoked" && status != "pending" {
                return Err("Status invalido.".to_string());
            }
            conn.execute(
                "UPDATE mobile_devices SET status=?1 WHERE id=?2 AND tenant_id=?3",
                rusqlite::params![status, id, tenant_id],
            ).map_err(|e| e.to_string())?;
        }
        Ok::<(), String>(())
    }).await;
    match result {
        Ok(Ok(())) => (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response(),
        Ok(Err(e)) => (StatusCode::UNPROCESSABLE_ENTITY, Json(serde_json::json!({ "error": e }))).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Error interno." }))).into_response(),
    }
}

// ---------------------------------------------------------------------------
// DELETE /api/v1/devices/:id  (admin)
// ---------------------------------------------------------------------------

async fn delete_device(
    State(context): State<ApiContext>,
    Extension(user): Extension<AuthUser>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if user.role != "ADMIN" && user.role != "SUPERADMIN" {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({ "error": "Sin permiso." }))).into_response();
    }
    let tenant_id = user.tenant_id.clone();
    let result = tokio::task::spawn_blocking(move || {
        let conn = crate::db::open(&context.db_path)?;
        conn.execute(
            "DELETE FROM mobile_devices WHERE id=?1 AND tenant_id=?2",
            rusqlite::params![id, tenant_id],
        ).map_err(|e| e.to_string())?;
        Ok::<(), String>(())
    }).await;
    match result {
        Ok(Ok(())) => (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response(),
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e }))).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Error interno." }))).into_response(),
    }
}

// ---------------------------------------------------------------------------
// GET /api/v1/auth/profile  (requiere JWT)
// ---------------------------------------------------------------------------

async fn get_profile(
    State(context): State<ApiContext>,
    Extension(user): Extension<AuthUser>,
) -> impl IntoResponse {
    let user_id = user.user_id.clone();
    let tenant_id = user.tenant_id.clone();

    let result = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, String> {
        let conn = crate::db::open(&context.db_path)?;
        let (username, display_name, role): (String, Option<String>, String) = conn
            .query_row(
                "SELECT username, display_name, role FROM users WHERE id=?1 AND tenant_id=?2 LIMIT 1",
                rusqlite::params![user_id, tenant_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|e| e.to_string())?;

        Ok(serde_json::json!({
            "username": username,
            "displayName": display_name.unwrap_or_else(|| username.clone()),
            "role": role,
        }))
    }).await;

    match result {
        Ok(Ok(v)) => (StatusCode::OK, Json(v)).into_response(),
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e }))).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Error interno." }))).into_response(),
    }
}

// ---------------------------------------------------------------------------
// PATCH /api/v1/auth/profile  (requiere JWT)
// ---------------------------------------------------------------------------

async fn update_profile(
    State(context): State<ApiContext>,
    Extension(user): Extension<AuthUser>,
    Json(body): Json<UpdateProfileBody>,
) -> impl IntoResponse {
    let user_id = user.user_id.clone();
    let user_id_for_revoke = user_id.clone();
    let tenant_id = user.tenant_id.clone();

    let result = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, String> {
        let mut conn = crate::db::open(&context.db_path)?;

        // Cargar usuario actual
        let (current_hash, current_username, current_display, current_role): (String, String, Option<String>, String) = conn
            .query_row(
                "SELECT password_hash, username, display_name, role FROM users WHERE id=?1 AND tenant_id=?2 LIMIT 1",
                rusqlite::params![user_id, tenant_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .map_err(|e| e.to_string())?;

        // Bloquear cuentas especiales (nunca deben editarse via web)
        if current_role == "SUPERADMIN" || current_role == "DEMO" {
            return Err("Esta cuenta no puede modificarse desde la interfaz web.".to_string());
        }

        // Si quiere cambiar password, verificar la actual
        let new_hash = if let Some(ref new_pw) = body.new_password {
            if new_pw.len() < 4 {
                return Err("La contrasena debe tener al menos 4 caracteres.".to_string());
            }
            let cur_pw = body.current_password.as_deref().unwrap_or("");
            if !bcrypt::verify(cur_pw, &current_hash).unwrap_or(false) {
                return Err("La contrasena actual es incorrecta.".to_string());
            }
            let hash = bcrypt::hash(new_pw, bcrypt::DEFAULT_COST)
                .map_err(|e| e.to_string())?;
            Some(hash)
        } else {
            None
        };

        let new_username = body.username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&current_username)
            .to_lowercase();

        let new_display = body.display_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or(current_display);

        // Verificar username duplicado (igual que AuthService.updateProfile)
        if new_username != current_username {
            let conflict: Option<String> = conn.query_row(
                "SELECT id FROM users WHERE tenant_id=?1 AND LOWER(username)=?2 AND id!=?3 LIMIT 1",
                rusqlite::params![tenant_id, new_username, user_id],
                |r| r.get(0),
            ).optional().map_err(|e| e.to_string())?;
            if conflict.is_some() {
                return Err("Ese nombre de usuario ya esta en uso.".to_string());
            }
        }

        let now = chrono::Utc::now().to_rfc3339();
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;

        if let Some(ref hash) = new_hash {
            tx.execute(
                "UPDATE users SET username=?1, display_name=?2, password_hash=?3, updated_at=?4 WHERE id=?5 AND tenant_id=?6",
                rusqlite::params![new_username, new_display, hash, now, user_id, tenant_id],
            ).map_err(|e| e.to_string())?;
        } else {
            tx.execute(
                "UPDATE users SET username=?1, display_name=?2, updated_at=?3 WHERE id=?4 AND tenant_id=?5",
                rusqlite::params![new_username, new_display, now, user_id, tenant_id],
            ).map_err(|e| e.to_string())?;
        }

        // Encolar UPDATE en sync_queue (igual que authService.updateProfile Desktop)
        // No sincronizar contraseña en texto plano - el payload incluye el hash como hace Desktop.
        let final_hash = new_hash.as_deref().unwrap_or(&current_hash);
        let sync_payload = serde_json::json!({
            "id": user_id,
            "tenant_id": tenant_id,
            "username": new_username,
            "password_hash": final_hash,
            "display_name": new_display,
            "role": current_role,
            "active": true,
            "updated_at": now,
        });
        let ctx = crate::domain::context::OpContext {
            tenant_id: tenant_id.clone(),
            db_path: context.db_path.clone(),
            user_id: user_id.clone(),
            user_name: new_display.clone().unwrap_or_default(),
            is_demo: false,
        };
        let _ = crate::domain::sync_queue::enqueue(&tx, &ctx, "users", &user_id, crate::domain::sync_queue::SyncAction::Update, &sync_payload);

        tx.commit().map_err(|e| e.to_string())?;

        Ok(serde_json::json!({
            "username": new_username,
            "displayName": new_display,
            "passwordChanged": new_hash.is_some(),
        }))
    }).await;

    match result {
        Ok(Ok(payload)) => {
            // Si cambio la contrasena, revocar todas las sesiones web del usuario
            // para forzar nuevo login con las nuevas credenciales.
            if payload.get("passwordChanged").and_then(|v| v.as_bool()).unwrap_or(false) {
                context.web_sessions.revoke_user(&user_id_for_revoke);
            }
            (StatusCode::OK, Json(payload)).into_response()
        }
        Ok(Err(msg)) => (StatusCode::UNPROCESSABLE_ENTITY, Json(serde_json::json!({ "error": msg }))).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Error interno." }))).into_response(),
    }
}

// ---------------------------------------------------------------------------
// POST /api/v1/auth/web-login  (publico)
//
// Login web via cookie de sesion opaca. No requiere deviceId.
// Bloquea SUPERADMIN y DEMO (credenciales especiales de Desktop).
// Retorna JSON con userId, username, displayName, role, permissions.
// Escribe la cookie de sesion HttpOnly, SameSite=Strict.
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct WebLoginBody {
    username: String,
    password: String,
}

async fn web_login(
    State(context): State<ApiContext>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(body): Json<WebLoginBody>,
) -> impl IntoResponse {
    let username = body.username.trim().to_lowercase();
    let password = body.password.clone();

    if username.is_empty() || password.is_empty() {
        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "error": "Usuario o contrasena incorrectos." }))).into_response();
    }

    // Rate limiting: rechazar si la IP esta temporalmente bloqueada
    let client_ip = addr.ip().to_string();
    let remaining = context.login_attempts.check(&client_ip);
    if remaining > 0 {
        return (StatusCode::TOO_MANY_REQUESTS, Json(serde_json::json!({
            "error": format!("Demasiados intentos. Espera {} segundos antes de intentar de nuevo.", remaining)
        }))).into_response();
    }

    let context_key = context.context_key.clone();
    let web_sessions = std::sync::Arc::clone(&context.web_sessions);

    let result = tokio::task::spawn_blocking(move || -> Result<WebSession, String> {
        let mut conn = crate::db::open(&context.db_path)?;

        // Buscar usuario activo
        let row: Option<(String, String, String, Option<String>, String)> = conn.query_row(
            "SELECT id, username, password_hash, display_name, role FROM users \
             WHERE tenant_id=?1 AND LOWER(username)=?2 AND active=1 LIMIT 1",
            rusqlite::params![context.tenant_id, username],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;

        let (user_id, uname, pw_hash, display_name, role) = match row {
            Some(r) => r,
            None => return Err("Usuario o contrasena incorrectos.".to_string()),
        };

        // Bloquear cuentas especiales de Desktop
        if role == "SUPERADMIN" || role == "DEMO" {
            return Err("Usuario o contrasena incorrectos.".to_string());
        }

        if !bcrypt::verify(&password, &pw_hash).unwrap_or(false) {
            return Err("Usuario o contrasena incorrectos.".to_string());
        }

        // Cargar permisos desde role_permissions (igual que RolesService.loadUserPermissions)
        let permissions = load_permissions_for_role(&conn, &context.tenant_id, &role)?;

        let display = display_name.clone().unwrap_or_default();

        // Registrar audit dentro de transaccion (mismo patron Desktop: INICIO_SESION / SESION)
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let ctx = crate::domain::context::OpContext {
            tenant_id: context.tenant_id.clone(),
            db_path: context.db_path.clone(),
            user_id: user_id.clone(),
            user_name: display.clone(),
            is_demo: false,
        };
        let _ = crate::domain::audit::log(
            &tx, &ctx,
            "INICIO_SESION", "SESION",
            Some(&user_id),
            &format!("Usuario: {} (web)", if display.is_empty() { &uname } else { &display }),
            &[],
        );
        tx.commit().map_err(|e| e.to_string())?;

        Ok(WebSession::new(
            user_id,
            uname,
            display_name.unwrap_or_default(),
            role,
            context.tenant_id.clone(),
            permissions,
            context_key,
        ))
    }).await;

    match result {
        Ok(Ok(session)) => {
            context.login_attempts.reset(&client_ip);
            let payload = serde_json::json!({
                "userId": session.user_id,
                "username": session.username,
                "displayName": if session.display_name.is_empty() { session.username.clone() } else { session.display_name.clone() },
                "role": session.role,
                "permissions": session.permissions,
            });
            match web_sessions.create(session) {
                Ok(token) => {
                    // Cookie: HttpOnly, SameSite=Strict, Path=/
                    // Max-Age = duracion maxima absoluta de sesion.
                    // No Secure aqui (HTTP en LAN); Lote 3.3 evalua TLS.
                    let cookie_value = format!(
                        "{}={}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}",
                        SESSION_COOKIE_NAME, token, SESSION_MAX_SECS
                    );
                    let mut response = (StatusCode::OK, Json(payload)).into_response();
                    if let Ok(hv) = HeaderValue::from_str(&cookie_value) {
                        response.headers_mut().insert(header::SET_COOKIE, hv);
                    }
                    response
                }
                Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e }))).into_response(),
            }
        }
        Ok(Err(msg)) => {
            let lockout = context.login_attempts.record_failure(&client_ip);
            if lockout > 0 {
                (StatusCode::TOO_MANY_REQUESTS, Json(serde_json::json!({
                    "error": format!("Demasiados intentos. Espera {} segundos antes de intentar de nuevo.", lockout)
                }))).into_response()
            } else {
                (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "error": msg }))).into_response()
            }
        }
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Error interno." }))).into_response(),
    }
}

// ---------------------------------------------------------------------------
// GET /api/v1/auth/web-me  (requiere cookie de sesion)
//
// Retorna la identidad del usuario autenticado en la sesion actual.
// Actualiza last_activity_at (touch) y verifica que el usuario sigue activo en DB.
// Si el usuario fue desactivado desde Desktop, revoca la sesion y retorna 401.
// ---------------------------------------------------------------------------

async fn web_me(
    State(context): State<ApiContext>,
    headers: axum::http::HeaderMap,
) -> impl IntoResponse {
    let token = match extract_session_token(&headers) {
        Some(t) => t,
        None => return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "error": "Sesion invalida o expirada." }))).into_response(),
    };

    let session = match context.web_sessions.touch_and_get(&token, &context.context_key) {
        Some(s) => s,
        None => return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "error": "Sesion invalida o expirada." }))).into_response(),
    };

    // Verificar que el usuario sigue activo en la DB actual.
    // Si fue desactivado o eliminado desde Desktop, revocar la sesion.
    let user_id = session.user_id.clone();
    let tenant_id = session.tenant_id.clone();
    let web_sessions = std::sync::Arc::clone(&context.web_sessions);

    let still_active = tokio::task::spawn_blocking(move || {
        let conn = crate::db::open(&context.db_path).ok()?;
        let active: Option<i64> = conn.query_row(
            "SELECT active FROM users WHERE id=?1 AND tenant_id=?2 LIMIT 1",
            rusqlite::params![user_id, tenant_id],
            |r| r.get(0),
        ).optional().ok()?;
        active.map(|v| v == 1)
    }).await.unwrap_or(None);

    match still_active {
        None => {
            // Error de DB temporal: conservar sesion, no cerrar al usuario
            (StatusCode::SERVICE_UNAVAILABLE, Json(serde_json::json!({ "error": "Servidor temporalmente no disponible." }))).into_response()
        }
        Some(false) => {
            // Usuario desactivado o eliminado: revocar todas sus sesiones
            web_sessions.revoke_user(&session.user_id);
            (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "error": "Sesion invalida o expirada." }))).into_response()
        }
        Some(true) => {
            let display = if session.display_name.is_empty() {
                session.username.clone()
            } else {
                session.display_name.clone()
            };
            (StatusCode::OK, Json(serde_json::json!({
                "userId": session.user_id,
                "username": session.username,
                "displayName": display,
                "role": session.role,
                "permissions": session.permissions,
                "tenantId": session.tenant_id,
            }))).into_response()
        }
    }
}

// ---------------------------------------------------------------------------
// POST /api/v1/auth/web-logout  (requiere cookie de sesion)
//
// Invalida unicamente la sesion del solicitante. No afecta otras sesiones web
// ni la sesion Desktop.
// ---------------------------------------------------------------------------

async fn web_logout(
    State(context): State<ApiContext>,
    headers: axum::http::HeaderMap,
) -> impl IntoResponse {
    if let Some(token) = extract_session_token(&headers) {
        // Capturar datos de sesion antes de invalidarla para el audit
        let session_info = context.web_sessions.touch_and_get(&token, &context.context_key);
        context.web_sessions.remove(&token);

        // Registrar CIERRE_SESION con el patron transaccional
        if let Some(session) = session_info {
            let db_path = context.db_path.clone();
            let tenant_id = session.tenant_id.clone();
            let user_id = session.user_id.clone();
            let display = if session.display_name.is_empty() { session.username.clone() } else { session.display_name.clone() };
            let _ = tokio::task::spawn_blocking(move || {
                let mut conn = crate::db::open(&db_path).ok()?;
                let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).ok()?;
                let ctx = crate::domain::context::OpContext {
                    tenant_id: tenant_id.clone(),
                    db_path: db_path.clone(),
                    user_id: user_id.clone(),
                    user_name: display.clone(),
                    is_demo: false,
                };
                let _ = crate::domain::audit::log(
                    &tx, &ctx,
                    "CIERRE_SESION", "SESION",
                    Some(&user_id),
                    &format!("Usuario: {} (web)", display),
                    &[],
                );
                tx.commit().ok()?;
                Some(())
            }).await;
        }
    }
    // Expirar la cookie en el cliente
    let clear_cookie = format!(
        "{}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0",
        SESSION_COOKIE_NAME
    );
    let mut response = (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
    if let Ok(hv) = HeaderValue::from_str(&clear_cookie) {
        response.headers_mut().insert(header::SET_COOKIE, hv);
    }
    response
}

// ---------------------------------------------------------------------------
// Helpers de sesion web
// ---------------------------------------------------------------------------

/// Extrae el token de sesion del header Cookie.
fn extract_session_token(headers: &axum::http::HeaderMap) -> Option<String> {
    let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookie_header.split(';') {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix(SESSION_COOKIE_NAME) {
            if let Some(value) = rest.strip_prefix('=') {
                return Some(value.to_string());
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Carga de permisos desde role_permissions (replica RolesService.loadUserPermissions)
// ---------------------------------------------------------------------------

fn load_permissions_for_role(
    conn: &rusqlite::Connection,
    tenant_id: &str,
    role: &str,
) -> Result<Vec<String>, String> {
    // Buscar el rol en la tabla roles
    let role_id: Option<String> = conn.query_row(
        "SELECT id FROM roles WHERE tenant_id=?1 AND name=?2 COLLATE NOCASE LIMIT 1",
        rusqlite::params![tenant_id, role],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())?;

    let Some(role_id) = role_id else {
        // Rol no existe en la tabla (base sin migrar): usar defaults TS equivalentes
        return Ok(default_permissions_for_role(role));
    };

    let mut stmt = conn.prepare(
        "SELECT permission_code FROM role_permissions WHERE role_id=?1",
    ).map_err(|e| e.to_string())?;

    let codes: Vec<String> = stmt
        .query_map(rusqlite::params![role_id], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    if codes.is_empty() {
        // Rol sin permisos asignados: usar defaults
        return Ok(default_permissions_for_role(role));
    }

    Ok(codes)
}

/// Permisos por defecto cuando el rol no tiene registros en role_permissions.
/// Espejo de ADMIN_DEFAULT_PERMISSIONS y SELLER_DEFAULT_PERMISSIONS en permissions.ts.
fn default_permissions_for_role(role: &str) -> Vec<String> {
    match role {
        "ADMIN" => vec![
            "pos.use", "tables.use", "cash.view", "history.view",
            "products.view", "products.edit_products", "products.edit_additions",
            "products.edit_combos", "products.edit_discounts",
            "inventory.view", "inventory.adjust", "inventory.supplies_manage",
            "statistics.view", "audit.view",
            "settings.view", "settings.edit", "settings.export_import",
            "users.view", "users.manage", "updates.view", "profile.view",
        ].into_iter().map(str::to_string).collect(),
        "SELLER" => vec![
            "pos.use", "tables.use", "cash.view", "history.view",
            "products.view", "products.edit_products", "products.edit_additions",
            "products.edit_combos", "products.edit_discounts",
            "inventory.view", "statistics.view", "audit.view",
            "settings.view", "settings.edit", "profile.view",
        ].into_iter().map(str::to_string).collect(),
        _ => vec![],
    }
}
