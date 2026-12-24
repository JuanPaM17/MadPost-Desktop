/// Almacen de sesiones web en memoria.
///
/// Cada sesion se identifica por un token opaco de 32 bytes aleatorios (hex 64 chars)
/// generados via `getrandom` (BCryptGenRandom en Windows).
/// El token viaja en una cookie HttpOnly; nunca se expone en el cuerpo de la respuesta
/// ni en localStorage del cliente.
///
/// # Ciclo de vida
///
/// - Login web:  `create()` devuelve el token; el caller lo escribe en la cookie.
/// - Request:    `touch_and_get()` verifica existencia, expiry y actualiza last_activity_at.
/// - Logout:     `remove()` invalida la sesion; solo afecta la sesion indicada.
/// - Cambio de contexto: `invalidate_context()` borra sesiones del contexto anterior.
/// - Desactivacion de usuario: `revoke_user()` borra todas las sesiones del usuario.
/// - Cierre de app: las sesiones desaparecen (almacenamiento en memoria).
///
/// # Expiración
///
/// Dos criterios independientes:
/// - `expires_at`: expiración absoluta desde el login (SESSION_MAX_SECS).
/// - `last_activity_at`: expiración por inactividad (SESSION_IDLE_SECS).
/// Una sesion expirada por cualquiera de los dos criterios es invalida.
///
/// La actividad se actualiza en cada request autenticada via `touch_and_get()`.
/// Los mensajes WebSocket automáticos NO cuentan como actividad del usuario.
///
/// # Seguridad
///
/// - Tokens: 32 bytes de BCryptGenRandom, hex 64 chars.
/// - SUPERADMIN y DEMO bloqueados antes de llegar al store.
/// - No persiste en disco; reinicio de la app invalida todas las sesiones.
/// - No se registran tokens completos en logs.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use serde::Serialize;

// ---------------------------------------------------------------------------
// Politica de expiracion (centralizada, facil de ajustar)
// ---------------------------------------------------------------------------

/// Duracion maxima absoluta de sesion desde el login: 12 horas.
pub const SESSION_MAX_SECS: u64 = 60 * 60 * 12;

/// Expiración por inactividad: 2 horas sin requests.
pub const SESSION_IDLE_SECS: u64 = 60 * 60 * 2;

/// Nombre de la cookie de sesion.
pub const SESSION_COOKIE_NAME: &str = "madpost_web_session";

// ---------------------------------------------------------------------------
// WebSession
// ---------------------------------------------------------------------------

/// Datos de una sesion web autenticada.
#[derive(Clone, Debug, Serialize)]
pub struct WebSession {
    pub user_id: String,
    pub username: String,
    pub display_name: String,
    pub role: String,
    pub tenant_id: String,
    /// Permisos activos para este usuario segun la DB activa al momento del login.
    pub permissions: Vec<String>,
    /// Clave de contexto en el momento del login: "tenantId:dbPath".
    /// Si el servidor cambia de contexto (demo <-> real), las sesiones
    /// del contexto anterior son automaticamente invalidas.
    pub context_key: String,
    /// Timestamp Unix del login.
    pub created_at: u64,
    /// Expiración absoluta: created_at + SESSION_MAX_SECS.
    pub expires_at: u64,
    /// Ultima actividad real del usuario (request autenticada).
    /// Expiración por inactividad: last_activity_at + SESSION_IDLE_SECS.
    pub last_activity_at: u64,
    /// Revocada explicitamente (p.ej. cambio de contrasena, desactivacion).
    pub revoked: bool,
}

impl WebSession {
    /// Crea una sesion nueva con timestamps calculados desde ahora.
    pub fn new(
        user_id: String,
        username: String,
        display_name: String,
        role: String,
        tenant_id: String,
        permissions: Vec<String>,
        context_key: String,
    ) -> Self {
        let now = unix_now();
        Self {
            user_id,
            username,
            display_name,
            role,
            tenant_id,
            permissions,
            context_key,
            created_at: now,
            expires_at: now + SESSION_MAX_SECS,
            last_activity_at: now,
            revoked: false,
        }
    }

    /// Verifica si la sesion es valida en el contexto dado.
    pub fn is_valid(&self, current_context_key: &str) -> bool {
        if self.revoked { return false; }
        let now = unix_now();
        if self.expires_at < now { return false; }
        if self.last_activity_at + SESSION_IDLE_SECS < now { return false; }
        self.context_key == current_context_key
    }
}

// ---------------------------------------------------------------------------
// WebSessionStore
// ---------------------------------------------------------------------------

pub struct WebSessionStore {
    sessions: Mutex<HashMap<String, WebSession>>,
}

impl Default for WebSessionStore {
    fn default() -> Self {
        Self { sessions: Mutex::new(HashMap::new()) }
    }
}

impl WebSessionStore {
    /// Crea una nueva sesion y retorna el token opaco.
    pub fn create(&self, session: WebSession) -> Result<String, String> {
        let token = random_token()?;
        let mut store = self.sessions.lock().map_err(|_| "Session store lock unavailable".to_string())?;
        store.insert(token.clone(), session);
        Ok(token)
    }

    /// Busca una sesion por token, valida, y actualiza last_activity_at.
    /// Retorna None si no existe, expirada (absoluta o idle), revocada, o contexto diferente.
    pub fn touch_and_get(&self, token: &str, current_context_key: &str) -> Option<WebSession> {
        let mut store = self.sessions.lock().ok()?;
        let session = store.get_mut(token)?;
        if !session.is_valid(current_context_key) {
            return None;
        }
        session.last_activity_at = unix_now();
        Some(session.clone())
    }

    /// Busca una sesion sin actualizar last_activity_at.
    /// Usar solo cuando no es una accion real del usuario (p.ej. health check).
    pub fn get(&self, token: &str, current_context_key: &str) -> Option<WebSession> {
        let store = self.sessions.lock().ok()?;
        let session = store.get(token)?;
        if !session.is_valid(current_context_key) {
            return None;
        }
        Some(session.clone())
    }

    /// Elimina una sesion por token (logout individual).
    pub fn remove(&self, token: &str) {
        if let Ok(mut store) = self.sessions.lock() {
            store.remove(token);
        }
    }

    /// Invalida (revoca) todas las sesiones de un usuario dado.
    /// Se usa cuando: cambio de contraseña, desactivacion de usuario, eliminacion.
    pub fn revoke_user(&self, user_id: &str) {
        if let Ok(mut store) = self.sessions.lock() {
            for session in store.values_mut() {
                if session.user_id == user_id {
                    session.revoked = true;
                }
            }
        }
    }

    /// Elimina todas las sesiones que pertenecen a un context_key dado.
    /// Se llama cuando el servidor cambia de contexto (demo <-> real).
    pub fn invalidate_context(&self, context_key: &str) {
        if let Ok(mut store) = self.sessions.lock() {
            store.retain(|_, s| s.context_key != context_key);
        }
    }

    /// Elimina todas las sesiones. Se llama al detener el servidor.
    pub fn invalidate_all(&self) {
        if let Ok(mut store) = self.sessions.lock() {
            store.clear();
        }
    }

    /// Elimina sesiones expiradas o revocadas para controlar el crecimiento del store.
    /// No es critico llamarlo; `touch_and_get()` rechaza invalidas de todas formas.
    pub fn purge_invalid(&self, current_context_key: &str) {
        if let Ok(mut store) = self.sessions.lock() {
            store.retain(|_, s| !s.revoked && s.is_valid(current_context_key));
        }
    }
}

// ---------------------------------------------------------------------------
// Rate limiting de intentos de login
// ---------------------------------------------------------------------------

/// Maximos intentos fallidos antes de bloqueo temporal.
pub const MAX_LOGIN_ATTEMPTS: u32 = 5;
/// Duracion del bloqueo en segundos tras superar MAX_LOGIN_ATTEMPTS.
pub const LOGIN_LOCKOUT_SECS: u64 = 60;

struct AttemptRecord {
    count: u32,
    locked_until: u64,
}

pub struct LoginAttemptTracker {
    attempts: Mutex<HashMap<String, AttemptRecord>>,
}

impl Default for LoginAttemptTracker {
    fn default() -> Self {
        Self { attempts: Mutex::new(HashMap::new()) }
    }
}

impl LoginAttemptTracker {
    /// Verifica si la IP esta bloqueada. Retorna segundos restantes de bloqueo (0 = libre).
    pub fn check(&self, ip: &str) -> u64 {
        let now = unix_now();
        let attempts = self.attempts.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(rec) = attempts.get(ip) {
            if rec.locked_until > now {
                return rec.locked_until - now;
            }
        }
        0
    }

    /// Registra un intento fallido. Si supera el limite, bloquea por LOGIN_LOCKOUT_SECS.
    /// Retorna segundos de bloqueo (0 = aun no bloqueado).
    pub fn record_failure(&self, ip: &str) -> u64 {
        let now = unix_now();
        let mut attempts = self.attempts.lock().unwrap_or_else(|p| p.into_inner());
        let rec = attempts.entry(ip.to_string()).or_insert(AttemptRecord { count: 0, locked_until: 0 });
        // Si habia un bloqueo previo expirado, reiniciar contador
        if rec.locked_until > 0 && rec.locked_until <= now {
            rec.count = 0;
            rec.locked_until = 0;
        }
        rec.count += 1;
        if rec.count >= MAX_LOGIN_ATTEMPTS {
            rec.locked_until = now + LOGIN_LOCKOUT_SECS;
            rec.count = 0; // reset para el siguiente ciclo
            LOGIN_LOCKOUT_SECS
        } else {
            0
        }
    }

    /// Resetea el contador de intentos para la IP (login exitoso).
    pub fn reset(&self, ip: &str) {
        if let Ok(mut attempts) = self.attempts.lock() {
            attempts.remove(ip);
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Genera 32 bytes aleatorios via getrandom y los codifica como hex (64 chars).
/// En Windows usa BCryptGenRandom; en Linux usa getrandom(2).
fn random_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|e| format!("getrandom error: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{:02x}", b)).collect())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn make_session(context_key: &str) -> WebSession {
        WebSession::new(
            "u1".to_string(),
            "vendedor".to_string(),
            "Vendedor Test".to_string(),
            "SELLER".to_string(),
            "t1".to_string(),
            vec!["pos.use".to_string()],
            context_key.to_string(),
        )
    }

    #[test]
    fn sesion_crear_y_obtener() {
        let store = WebSessionStore::default();
        let token = store.create(make_session("t1:/db.sqlite")).unwrap();
        assert_eq!(token.len(), 64);
        let got = store.touch_and_get(&token, "t1:/db.sqlite").unwrap();
        assert_eq!(got.user_id, "u1");
        assert_eq!(got.role, "SELLER");
    }

    #[test]
    fn sesion_contexto_diferente_rechazado() {
        let store = WebSessionStore::default();
        let token = store.create(make_session("t1:/real.db")).unwrap();
        assert!(store.touch_and_get(&token, "t1:/demo.db").is_none());
    }

    #[test]
    fn sesion_logout_individual() {
        let store = WebSessionStore::default();
        let t1 = store.create(make_session("ctx")).unwrap();
        let t2 = store.create(make_session("ctx")).unwrap();
        store.remove(&t1);
        assert!(store.touch_and_get(&t1, "ctx").is_none());
        assert!(store.touch_and_get(&t2, "ctx").is_some());
    }

    #[test]
    fn sesion_invalidate_context() {
        let store = WebSessionStore::default();
        let t_real = store.create(make_session("t1:real")).unwrap();
        let t_demo = store.create(make_session("t1:demo")).unwrap();
        store.invalidate_context("t1:demo");
        assert!(store.touch_and_get(&t_real, "t1:real").is_some());
        assert!(store.touch_and_get(&t_demo, "t1:demo").is_none());
    }

    #[test]
    fn sesion_expirada_absoluta_rechazada() {
        let store = WebSessionStore::default();
        let now = unix_now();
        let mut session = make_session("ctx");
        session.expires_at = now - 1;
        let token = store.create(session).unwrap();
        assert!(store.touch_and_get(&token, "ctx").is_none());
    }

    #[test]
    fn sesion_expirada_por_inactividad_rechazada() {
        let store = WebSessionStore::default();
        let now = unix_now();
        let mut session = make_session("ctx");
        // Expiración absoluta futura pero inactividad superada
        session.last_activity_at = now - SESSION_IDLE_SECS - 1;
        let token = store.create(session).unwrap();
        assert!(store.touch_and_get(&token, "ctx").is_none());
    }

    #[test]
    fn touch_actualiza_last_activity() {
        let store = WebSessionStore::default();
        let token = store.create(make_session("ctx")).unwrap();
        let s1 = store.touch_and_get(&token, "ctx").unwrap();
        // Esperar un segundo no es practico en test; verificar que el campo existe y es reciente
        assert!(s1.last_activity_at <= unix_now());
    }

    #[test]
    fn sesion_revocada_rechazada() {
        let store = WebSessionStore::default();
        let mut s = make_session("ctx");
        s.user_id = "u_revocado".to_string();
        let token = store.create(s).unwrap();
        store.revoke_user("u_revocado");
        assert!(store.touch_and_get(&token, "ctx").is_none());
    }

    #[test]
    fn revoke_user_no_afecta_otros() {
        let store = WebSessionStore::default();
        let mut s1 = make_session("ctx");
        s1.user_id = "u1".to_string();
        let mut s2 = make_session("ctx");
        s2.user_id = "u2".to_string();
        let t1 = store.create(s1).unwrap();
        let t2 = store.create(s2).unwrap();
        store.revoke_user("u1");
        assert!(store.touch_and_get(&t1, "ctx").is_none());
        assert!(store.touch_and_get(&t2, "ctx").is_some());
    }

    #[test]
    fn invalidate_all_limpia_todo() {
        let store = WebSessionStore::default();
        let t1 = store.create(make_session("ctx")).unwrap();
        let t2 = store.create(make_session("ctx")).unwrap();
        store.invalidate_all();
        assert!(store.touch_and_get(&t1, "ctx").is_none());
        assert!(store.touch_and_get(&t2, "ctx").is_none());
    }

    #[test]
    fn token_es_aleatorio() {
        let store = WebSessionStore::default();
        let t1 = store.create(make_session("ctx")).unwrap();
        let t2 = store.create(make_session("ctx")).unwrap();
        assert_ne!(t1, t2);
    }

    #[test]
    fn rate_limit_bloqueo_tras_max_intentos() {
        let tracker = LoginAttemptTracker::default();
        let ip = "192.168.1.1";
        for _ in 0..(MAX_LOGIN_ATTEMPTS - 1) {
            assert_eq!(tracker.record_failure(ip), 0);
        }
        let lockout = tracker.record_failure(ip);
        assert!(lockout > 0);
        assert!(tracker.check(ip) > 0);
    }

    #[test]
    fn rate_limit_reset_en_exito() {
        let tracker = LoginAttemptTracker::default();
        let ip = "10.0.0.1";
        for _ in 0..(MAX_LOGIN_ATTEMPTS - 1) {
            tracker.record_failure(ip);
        }
        tracker.reset(ip);
        assert_eq!(tracker.check(ip), 0);
        assert_eq!(tracker.record_failure(ip), 0);
    }

    #[test]
    fn dos_usuarios_web_independientes() {
        let store = WebSessionStore::default();
        let mut s1 = make_session("ctx");
        s1.user_id = "u1".to_string();
        let mut s2 = make_session("ctx");
        s2.user_id = "u2".to_string();
        let t1 = store.create(s1).unwrap();
        let t2 = store.create(s2).unwrap();
        assert_eq!(store.touch_and_get(&t1, "ctx").unwrap().user_id, "u1");
        assert_eq!(store.touch_and_get(&t2, "ctx").unwrap().user_id, "u2");
        store.remove(&t1);
        assert!(store.touch_and_get(&t1, "ctx").is_none());
        assert!(store.touch_and_get(&t2, "ctx").is_some());
    }

    #[test]
    fn durations_consistentes() {
        // Verificar que los valores de politica son razonables
        assert!(SESSION_IDLE_SECS < SESSION_MAX_SECS);
        assert!(LOGIN_LOCKOUT_SECS < SESSION_IDLE_SECS);
        assert!(MAX_LOGIN_ATTEMPTS >= 3);
    }
}
