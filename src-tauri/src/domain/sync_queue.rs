/// Servicio de sync_queue para operaciones de dominio Rust.
///
/// Encola operaciones en `sync_queue` dentro de una transaccion existente,
/// sin realizar COMMIT propio.
///
/// # Compatibilidad con syncQueueRepository.ts
///
/// El formato es identico al producido por el repositorio TypeScript:
/// - table_name: nombre de la tabla Supabase destino (ej. "sales")
/// - record_id: UUID del registro
/// - action: "INSERT" | "UPDATE" | "DELETE"
/// - payload_json: JSON serializado del payload a sincronizar
/// - created_at: ISO 8601 con milisegundos
/// - synced_at: NULL hasta que SyncService.ts procese la entrada
/// - retry_count: 0 al crear
///
/// # Restriccion demo
///
/// Cuando `ctx.is_demo` es true, la operacion se omite silenciosamente.
/// Esto respeta la restriccion del repositorio TypeScript:
///   `if (sessionContext.isDemo()) return false`
///
/// El envio a Supabase sigue siendo responsabilidad de SyncService.ts.
/// Esta funcion solo escribe en la cola local.

use rusqlite::Transaction;
use crate::domain::{context::OpContext, errors::DomainResult, new_id, now_iso};

/// Accion de sincronizacion, compatible con el CHECK de la tabla.
#[derive(Debug, Clone, Copy)]
pub enum SyncAction {
    Insert,
    Update,
    Delete,
}

impl SyncAction {
    fn as_str(self) -> &'static str {
        match self {
            SyncAction::Insert => "INSERT",
            SyncAction::Update => "UPDATE",
            SyncAction::Delete => "DELETE",
        }
    }
}

/// Encola una operacion en sync_queue dentro de `tx`.
///
/// Si `ctx.is_demo` es true, retorna `Ok(false)` sin escribir nada.
/// Si `ctx.is_demo` es false, escribe la entrada y retorna `Ok(true)`.
///
/// El payload debe ser serializable a JSON. Se recibe como `serde_json::Value`
/// para garantizar que ya es JSON valido al escribir.
///
/// # Errores
///
/// Propaga cualquier fallo de escritura como `DomainError::Persistence`.
/// Si la transaccion se revierte, la entrada se revierte con ella.
pub fn enqueue(
    tx: &Transaction,
    ctx: &OpContext,
    table_name: &str,
    record_id: &str,
    action: SyncAction,
    payload: &serde_json::Value,
) -> DomainResult<bool> {
    if ctx.is_demo {
        return Ok(false);
    }

    let _ = new_id(); // consumir id solo para consistencia de contador atomico
    let now = now_iso();

    tx.execute(
        "INSERT INTO sync_queue(table_name, record_id, action, payload_json, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            table_name,
            record_id,
            action.as_str(),
            payload.to_string(),
            now,
        ],
    )?;

    Ok(true)
}
