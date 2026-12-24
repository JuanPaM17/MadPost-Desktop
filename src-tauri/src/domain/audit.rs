/// Servicio de auditoria para operaciones de dominio Rust.
///
/// Registra en `audit_log` y opcionalmente en `audit_log_items`
/// dentro de una transaccion existente, sin realizar COMMIT propio.
///
/// # Compatibilidad con auditService.ts
///
/// El formato es identico al producido por el servicio TypeScript:
/// - audit_log: id, tenant_id, user_id, user_name, action, entity_type,
///              entity_id, details, created_at
/// - audit_log_items: id, audit_id, sort_order, label, quantity, unit_price,
///                    subtotal, note
///
/// No cambiar los nombres de acciones ni entidades existentes para no
/// romper la consulta de auditoria ni el consumidor de SyncService.

use rusqlite::Transaction;
use crate::domain::{context::OpContext, errors::DomainResult, new_id, now_iso};

/// Item opcional de detalle para un registro de auditoria.
#[derive(Debug, Clone, Default)]
pub struct AuditItem {
    pub label: Option<String>,
    pub quantity: Option<f64>,
    pub unit_price: Option<f64>,
    pub subtotal: Option<f64>,
    pub note: Option<String>,
}

/// Registra una operacion en audit_log dentro de `tx`.
///
/// Si `items` esta vacio, no se insertan filas en audit_log_items.
/// Retorna el UUID asignado al registro de auditoria.
///
/// # Errores
///
/// Propaga cualquier fallo de escritura como `DomainError::Persistence`.
/// Si la transaccion se revierte, el registro se revierte con ella.
pub fn log(
    tx: &Transaction,
    ctx: &OpContext,
    action: &str,
    entity_type: &str,
    entity_id: Option<&str>,
    details: &str,
    items: &[AuditItem],
) -> DomainResult<String> {
    let entry_id = new_id();
    let now = now_iso();

    tx.execute(
        "INSERT INTO audit_log(id, tenant_id, user_id, user_name, action, entity_type, entity_id, details, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        rusqlite::params![
            entry_id,
            ctx.tenant_id,
            ctx.user_id,
            ctx.user_name,
            action,
            entity_type,
            entity_id,
            details,
            now,
        ],
    )?;

    for (i, item) in items.iter().enumerate() {
        tx.execute(
            "INSERT INTO audit_log_items(id, audit_id, sort_order, label, quantity, unit_price, subtotal, note) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                new_id(),
                entry_id,
                i as i64,
                item.label,
                item.quantity,
                item.unit_price,
                item.subtotal,
                item.note,
            ],
        )?;
    }

    Ok(entry_id)
}
