/// Autorizacion centralizada para sesiones web.
///
/// Verifica que la sesion activa tenga el permiso requerido antes de
/// ejecutar un handler. Los codigos de permiso son los mismos que usa
/// la pantalla de Roles y Permisos del Desktop (permissions.ts).
///
/// # Modulos disponibles en web
///
/// Solo estos modulos estan habilitados en el cliente web:
/// - pos      (pos.use)
/// - tables   (tables.use)
/// - history  (history.view)
/// - profile  (profile.view)
/// - home     (siempre visible, no requiere permiso especifico)
///
/// El resto (cash, products, inventory, statistics, audit, settings,
/// users, updates) no se expone en la UI web y la API los bloquea
/// de igual forma para consistencia.
///
/// # Historia: solo lectura desde web
///
/// Las operaciones de edicion/eliminacion de ventas (reservadas para
/// Desktop con SUPERADMIN) no estan disponibles via la API web.
/// history.view da acceso a consulta, filtros y detalle, nada mas.

use axum::{
    http::StatusCode,
    response::IntoResponse,
    Json,
};

/// Codigos de permiso que el servidor web reconoce.
/// Espejo de PermissionCode en permissions.ts.
pub const PERM_POS_USE: &str = "pos.use";
pub const PERM_TABLES_USE: &str = "tables.use";
pub const PERM_HISTORY_VIEW: &str = "history.view";
pub const PERM_PROFILE_VIEW: &str = "profile.view";

/// Respuesta 403 estandar cuando falta un permiso.
pub fn forbidden(permission: &str) -> impl IntoResponse {
    (
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({
            "error": format!("Sin permiso: {}.", permission)
        })),
    )
}

/// Verifica si la lista de permisos contiene el codigo requerido.
/// SUPERADMIN no existe en sesiones web (bloqueado en web-login),
/// por lo que no hay caso especial aqui.
pub fn has_permission(permissions: &[String], code: &str) -> bool {
    permissions.iter().any(|p| p == code)
}

/// Verifica si la lista de permisos contiene al menos uno de los codigos.
pub fn has_any_permission(permissions: &[String], codes: &[&str]) -> bool {
    codes.iter().any(|code| has_permission(permissions, code))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn perms(codes: &[&str]) -> Vec<String> {
        codes.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn has_permission_found() {
        let p = perms(&["pos.use", "history.view"]);
        assert!(has_permission(&p, "pos.use"));
        assert!(has_permission(&p, "history.view"));
    }

    #[test]
    fn has_permission_not_found() {
        let p = perms(&["pos.use"]);
        assert!(!has_permission(&p, "tables.use"));
        assert!(!has_permission(&p, "cash.view"));
    }

    #[test]
    fn has_any_permission_match() {
        let p = perms(&["tables.use"]);
        assert!(has_any_permission(&p, &["pos.use", "tables.use"]));
    }

    #[test]
    fn has_any_permission_no_match() {
        let p = perms(&["history.view"]);
        assert!(!has_any_permission(&p, &["pos.use", "tables.use"]));
    }

    #[test]
    fn has_permission_empty() {
        assert!(!has_permission(&[], "pos.use"));
    }
}
