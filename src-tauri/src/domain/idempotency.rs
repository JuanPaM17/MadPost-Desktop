/// Infraestructura de idempotencia para operaciones comerciales.
///
/// Permite que un cliente reintente una operacion sin producir
/// escrituras duplicadas. El mecanismo es persistente en SQLite,
/// por lo que sobrevive reinicios de MadPost.
///
/// # Escenario objetivo
///
/// Un vendedor confirma una venta desde el celular.
/// El servidor registra la venta, pero la conexion se pierde antes
/// de entregar la respuesta. El cliente reintenta con el mismo
/// `operation_id` y recibe el resultado original sin crear una segunda venta.
///
/// # Tabla `idempotency_records`
///
/// - `id`           : UUID de la operacion (generado por el cliente)
/// - `op_type`      : tipo de operacion (p.ej. "CREATE_SALE", "PAY_ORDER")
/// - `tenant_id`    : tenant propietario
/// - `user_id`      : usuario que inicia la operacion
/// - `content_hash` : SHA-256 hex de la representacion canonica del contenido
/// - `result_id`    : UUID del recurso creado (p.ej. sale_id)
/// - `result_json`  : resultado serializado para devolver en reintentos
/// - `created_at`   : fecha de creacion
/// - `confirmed_at` : fecha de confirmacion (NULL hasta el commit)
///
/// # Comportamiento segun estado
///
/// A. Operacion nueva (id no existe): el llamador procede con la operacion.
///
/// B. id existe, `confirmed_at` no NULL, mismo hash:
///    Devolver `CheckResult::AlreadyConfirmed` con el resultado almacenado.
///
/// C. id existe, `confirmed_at` no NULL, hash diferente:
///    Devolver `CheckResult::Conflict` - solicitud duplicada con contenido distinto.
///
/// D. id existe, `confirmed_at` NULL (operacion en curso o fallida anteriormente):
///    Devolver `CheckResult::Pending` - el llamador puede reintentar.
///    Una operacion que falla sin llegar al COMMIT deja `confirmed_at = NULL`,
///    permitiendo reintentos seguros.
///
/// # Hash de contenido
///
/// Se usa SHA-256 sobre la representacion canonica JSON del payload relevante.
/// El payload debe ser serializado con claves ordenadas para estabilidad.
/// `canonical_hash()` ordena las claves de un `serde_json::Value` recursivamente.
///
/// # Integracion transaccional
///
/// `register_pending` y `confirm` deben ejecutarse dentro de la misma
/// transaccion que las escrituras comerciales.
/// Si la transaccion hace ROLLBACK, el registro de idempotencia se revierte,
/// permitiendo un reintento limpio.
///
/// # Modo demo
///
/// Los registros de idempotencia en modo demo viven en la DB demo.
/// No afectan la DB de produccion.
///
/// # Retencion
///
/// Los registros confirmados se conservan indefinidamente hasta que
/// una estrategia de purga explicita los elimine (Fase 6).
/// No se elimina automaticamente para evitar que solicitudes antiguas
/// puedan re-ejecutarse.

use rusqlite::Transaction;
use sha2::{Digest, Sha256};
use serde_json::Value;

use crate::domain::{
    errors::{DomainError, DomainResult},
    now_iso,
};

// ---------------------------------------------------------------------------
// DDL de migracion
// ---------------------------------------------------------------------------

pub const MIGRATION_CREATE_IDEMPOTENCY: &str =
    "CREATE TABLE IF NOT EXISTS idempotency_records (
        id            TEXT PRIMARY KEY,
        op_type       TEXT NOT NULL,
        tenant_id     TEXT NOT NULL,
        user_id       TEXT NOT NULL,
        content_hash  TEXT NOT NULL,
        result_id     TEXT,
        result_json   TEXT,
        created_at    TEXT NOT NULL,
        confirmed_at  TEXT
    )";

pub const MIGRATION_IDX_IDEMPOTENCY_TENANT: &str =
    "CREATE INDEX IF NOT EXISTS idx_idempotency_tenant_type \
     ON idempotency_records(tenant_id, op_type, created_at DESC)";

// ---------------------------------------------------------------------------
// Hash de contenido canonico
// ---------------------------------------------------------------------------

/// Genera un hash SHA-256 hex sobre la representacion canonica JSON del payload.
///
/// Las claves del objeto JSON se ordenan recursivamente para garantizar
/// que el mismo contenido logico siempre produzca el mismo hash,
/// independientemente del orden de serializacion del cliente.
pub fn canonical_hash(payload: &Value) -> String {
    let canonical = canonical_value(payload);
    let serialized = serde_json::to_string(&canonical).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(serialized.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Ordena recursivamente las claves de un objeto JSON.
fn canonical_value(v: &Value) -> Value {
    match v {
        Value::Object(map) => {
            let mut sorted: Vec<(String, Value)> = map
                .iter()
                .map(|(k, v)| (k.clone(), canonical_value(v)))
                .collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(sorted.into_iter().collect())
        }
        Value::Array(arr) => Value::Array(arr.iter().map(canonical_value).collect()),
        other => other.clone(),
    }
}

// ---------------------------------------------------------------------------
// Resultado de la comprobacion
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum CheckResult {
    /// La operacion no existe: proceder con la escritura comercial.
    New,
    /// La operacion ya fue confirmada con el mismo contenido.
    /// Devolver `result_json` al cliente sin repetir la operacion.
    AlreadyConfirmed { result_json: String },
    /// La operacion fue confirmada pero con contenido diferente.
    /// Rechazar con 409 Conflict.
    Conflict,
    /// El registro existe pero no tiene `confirmed_at` (operacion previa fallida).
    /// El cliente puede reintentar - el registro sera sobrescrito si el hash coincide.
    Pending,
}

// ---------------------------------------------------------------------------
// Operaciones
// ---------------------------------------------------------------------------

/// Verifica el estado de una operacion por su `operation_id`.
///
/// Debe llamarse dentro de la transaccion de la operacion comercial.
pub fn check(
    tx: &Transaction,
    operation_id: &str,
    tenant_id: &str,
    _user_id: &str,
    content_hash: &str,
) -> DomainResult<CheckResult> {
    let row: Option<(Option<String>, Option<String>, String)> = tx.query_row(
        "SELECT confirmed_at, result_json, content_hash \
         FROM idempotency_records \
         WHERE id=?1 AND tenant_id=?2",
        rusqlite::params![operation_id, tenant_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()
    .map_err(|e| DomainError::Persistence(e.to_string()))?;

    match row {
        None => Ok(CheckResult::New),
        Some((None, _, _)) => Ok(CheckResult::Pending),
        Some((Some(_), result_json, stored_hash)) => {
            if stored_hash == content_hash {
                Ok(CheckResult::AlreadyConfirmed {
                    result_json: result_json.unwrap_or_default(),
                })
            } else {
                Ok(CheckResult::Conflict)
            }
        }
    }
}

/// Registra la intencion de ejecutar una operacion (sin confirmar aun).
///
/// Si ya existia un registro `Pending` con el mismo operation_id y tenant,
/// lo sobreescribe (el intento anterior fallo antes del COMMIT).
/// Si el registro ya esta confirmado, no hace nada - `check()` debio
/// haberse llamado primero.
///
/// Debe llamarse dentro de la transaccion, antes de las escrituras comerciales.
pub fn register_pending(
    tx: &Transaction,
    operation_id: &str,
    op_type: &str,
    tenant_id: &str,
    user_id: &str,
    content_hash: &str,
) -> DomainResult<()> {
    let now = now_iso();
    tx.execute(
        "INSERT INTO idempotency_records(id, op_type, tenant_id, user_id, content_hash, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
         ON CONFLICT(id) DO UPDATE SET \
           content_hash=excluded.content_hash, \
           created_at=excluded.created_at, \
           confirmed_at=NULL, \
           result_id=NULL, \
           result_json=NULL \
         WHERE idempotency_records.confirmed_at IS NULL",
        rusqlite::params![operation_id, op_type, tenant_id, user_id, content_hash, now],
    )
    .map_err(|e| DomainError::Persistence(e.to_string()))?;
    Ok(())
}

/// Marca la operacion como confirmada con su resultado.
///
/// Debe llamarse dentro de la misma transaccion, despues de todas
/// las escrituras comerciales y antes del COMMIT.
/// Si la transaccion hace ROLLBACK, esta confirmacion tambien se revierte.
pub fn confirm(
    tx: &Transaction,
    operation_id: &str,
    tenant_id: &str,
    result_id: &str,
    result_json: &str,
) -> DomainResult<()> {
    let now = now_iso();
    tx.execute(
        "UPDATE idempotency_records \
         SET confirmed_at=?1, result_id=?2, result_json=?3 \
         WHERE id=?4 AND tenant_id=?5 AND confirmed_at IS NULL",
        rusqlite::params![now, result_id, result_json, operation_id, tenant_id],
    )
    .map_err(|e| DomainError::Persistence(e.to_string()))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Acceso directo al resultado (para uso fuera de transaccion)
// ---------------------------------------------------------------------------

/// Consulta el resultado almacenado de una operacion confirmada.
/// Util cuando el cliente repite la solicitud despues del commit.
pub fn get_confirmed_result(
    conn: &rusqlite::Connection,
    operation_id: &str,
    tenant_id: &str,
) -> DomainResult<Option<String>> {
    let result = conn.query_row(
        "SELECT result_json FROM idempotency_records \
         WHERE id=?1 AND tenant_id=?2 AND confirmed_at IS NOT NULL",
        rusqlite::params![operation_id, tenant_id],
        |r| r.get::<_, Option<String>>(0),
    )
    .optional()
    .map_err(|e| DomainError::Persistence(e.to_string()))?;
    Ok(result.flatten())
}

use rusqlite::OptionalExtension;
