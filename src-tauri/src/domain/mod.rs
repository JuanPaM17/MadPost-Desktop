/// Infraestructura de dominio compartida entre comandos Tauri y handlers HTTP.
///
/// Los servicios de este modulo son independientes de Axum, Tauri, React
/// y de cualquier contexto de sesion del frontend. Reciben un `OpContext`
/// construido por el adaptador (handler o comando) a partir de datos
/// verificados en la capa de autenticacion.
///
/// # Estructura
///
/// - `context`   : OpContext - identidad del actor y base de datos activa
/// - `errors`    : DomainError / DomainResult
/// - `audit`     : log() - registra en audit_log dentro de una Transaction
/// - `sync_queue`: enqueue() - encola en sync_queue dentro de una Transaction
///
/// # Patron transaccional
///
/// rusqlite provee transacciones nativas a traves de `Connection::transaction()`
/// y `Connection::transaction_with_behavior()`.
///
/// El flujo recomendado para operaciones con multiples escrituras:
///
/// ```rust,ignore
/// let mut conn = crate::db::open(&ctx.db_path)?;
/// let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
/// // ... escrituras sobre &tx ...
/// audit::log(&tx, &ctx, ...)?;
/// sync_queue::enqueue(&tx, &ctx, ...)?;
/// tx.commit()?;
/// // --- efectos post-commit aqui (WS, eventos Tauri, impresion) ---
/// ```
///
/// Si cualquier operacion falla, el `Drop` de `tx` ejecuta un ROLLBACK
/// automatico. No es necesario llamar `tx.rollback()` explicitamente.
///
/// `TransactionBehavior::Immediate` solicita un write-lock desde el inicio,
/// evitando el error SQLITE_BUSY a mitad de transaccion cuando otra escritura
/// ya tiene el lock. Con `busy_timeout=5000` configurado en `db::open()`,
/// SQLite esperara hasta 5 s antes de devolver el error.
///
/// # Separacion transaccional vs post-commit
///
/// Dentro de la transaccion: escrituras de negocio, inventario, auditoria,
/// sync_queue.
///
/// Despues del commit: notificaciones WebSocket, eventos Tauri, impresion
/// fisica, sincronizacion externa.
///
/// No mantener una transaccion abierta mientras se espera una impresora
/// o una conexion de red.

pub mod audit;
pub mod authorization;
pub mod context;
pub mod errors;
pub mod idempotency;
pub mod invoice;
pub mod sync_queue;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod invoice_tests;

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Genera un UUID v4 compatible con el formato utilizado en Desktop y Axum.
///
/// Implementacion identica a la de `sales.rs` para mantener coherencia
/// sin introducir una dependencia externa de uuid.
pub fn new_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let b6 = (((t >> 8) & 0x0fff) | 0x4000) as u16;
    let b8 = (((c >> 48) & 0x3fff) | 0x8000) as u16;
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:04x}{:08x}",
        (t >> 32) as u32,
        (t >> 16) as u16,
        b6,
        b8,
        (c >> 32) as u16,
        c as u32,
    )
}

/// Retorna la fecha y hora actual en RFC 3339 con milisegundos (UTC).
/// Formato: "2026-12-23T14:05:00.123Z"
pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
