/// Servicio de consecutivos de facturacion.
///
/// # Formato oficial (Desktop)
///
/// El formato es el que usa SaleService.ts en Desktop:
///
///   `YYYYMMDD` + secuencia de 4 digitos = `202612230001`
///
/// Ejemplo: primera factura del 23 de diciembre de 2026 → `202612230001`.
///
/// Desktop genera el prefix con la fecha local del equipo y busca
/// `invoice_number LIKE 'YYYYMMDD%'` para determinar el siguiente seq.
///
/// El servicio Rust usa UTC para la fecha comercial.
/// La diferencia de zona horaria raramente produce un corte distinto
/// al del operador (Colombia es UTC-5, maximo 5 horas de diferencia).
/// La integracion definitiva con zona horaria configurable es Fase 5.
///
/// # Formato historico de la API movil
///
/// `sales.rs` y `tables.rs` generaban `YYYY-MM-DD-NNNN` (con guiones).
/// Ese formato es reconocible por su longitud (13 chars vs 12) y los guiones.
/// No se renumeran esas facturas; el inicializador del contador las omite
/// del conteo (son de formato diferente) y se documentan como historico.
/// Ver: `InvoiceCounterInit` y el metodo `init_from_history`.
///
/// # Tabla de contadores
///
/// `invoice_counters (tenant_id, date_key, next_seq)`:
/// - `date_key`: fecha comercial en formato `YYYYMMDD` (misma que el prefix)
/// - `next_seq`: siguiente secuencia a emitir (empieza en 1)
/// - PRIMARY KEY (tenant_id, date_key) garantiza unicidad del contador
///
/// El incremento se hace con UPDATE atomico dentro de la transaccion.
/// El SELECT + UPDATE bajo `TransactionBehavior::Immediate` impide
/// que dos operaciones paralelas obtengan el mismo seq.
///
/// # Inicializacion
///
/// Para bases con historial, `initialize_counter` calcula el MAX seq
/// de las facturas del dia con formato Desktop y fija `next_seq = max + 1`.
/// Se llama automaticamente cuando no existe el contador para ese dia.
/// No modifica datos existentes.
///
/// # Restriccion de unicidad
///
/// No se agrega UNIQUE en `sales.invoice_number` en esta fase porque
/// existen registros historicos con el formato `YYYY-MM-DD-NNNN` que
/// podrian tener colisiones con el formato `YYYYMMDDNNNN` al comparar
/// strings. La proteccion se da por el contador atomico en la transaccion.
/// La restriccion formal se evaluara en la Fase 5 tras auditar datos reales.

use rusqlite::Transaction;
use crate::domain::{context::OpContext, errors::{DomainError, DomainResult}};

// ---------------------------------------------------------------------------
// Formato de fecha comercial
// ---------------------------------------------------------------------------

/// Calcula el `date_key` (YYYYMMDD) a partir de un timestamp ISO UTC.
/// Si `ts` es un ISO 8601 valido (`2026-12-23T...`), extrae los primeros
/// 10 chars y elimina los guiones.
///
/// Fallback a la fecha del sistema si el string no tiene el formato esperado.
pub fn date_key_from_iso(ts: &str) -> String {
    if ts.len() >= 10 {
        ts[..10].replace('-', "")
    } else {
        chrono::Utc::now().format("%Y%m%d").to_string()
    }
}

/// Retorna el `date_key` actual basado en UTC.
pub fn today_key() -> String {
    chrono::Utc::now().format("%Y%m%d").to_string()
}

// ---------------------------------------------------------------------------
// Inicializacion del contador para un dia con historial previo
// ---------------------------------------------------------------------------

/// Calcula el MAX seq utilizado en `sales` para (tenant_id, date_key),
/// considerando unicamente facturas con formato Desktop (`YYYYMMDDNNNN`, 12 chars,
/// sin guiones, comenzando con date_key).
///
/// Retorna 0 si no hay facturas previas del dia con ese formato.
/// El llamador debe fijar `next_seq = resultado + 1`.
fn max_seq_from_history(tx: &Transaction, tenant_id: &str, date_key: &str) -> DomainResult<i64> {
    // Solo facturas del formato Desktop: longitud 12, comienzan con date_key (8 chars)
    // y los 4 ultimos chars son digitos.
    // Usamos LIKE para filtrar y luego extraemos los ultimos 4 chars como entero.
    let prefix = date_key; // 8 chars: "20261223"
    let like_pat = format!("{}%", prefix);

    // Traer todas las facturas del dia con formato Desktop para calcular el max
    let mut stmt = tx.prepare(
        "SELECT invoice_number FROM sales \
         WHERE tenant_id=?1 AND invoice_number LIKE ?2 AND length(invoice_number)=12",
    )?;

    let nums: Vec<String> = stmt
        .query_map(rusqlite::params![tenant_id, like_pat], |r| r.get(0))?
        .filter_map(|r| r.ok())
        .collect();

    let max_seq = nums.iter().filter_map(|n| {
        // Verificar que los ultimos 4 chars sean numericos
        let seq_part = &n[8..]; // chars 8..12
        seq_part.parse::<i64>().ok()
    }).max().unwrap_or(0);

    Ok(max_seq)
}

/// Garantiza que exista un contador para (tenant_id, date_key).
/// Si no existe, lo crea inicializado desde el historial de ventas.
/// Si ya existe, no hace nada (INSERT OR IGNORE).
///
/// Debe llamarse dentro de la misma transaccion que `next_invoice_number`.
fn ensure_counter(tx: &Transaction, tenant_id: &str, date_key: &str) -> DomainResult<()> {
    // Intentar insertar el contador si no existe.
    // Si ya existe (INSERT OR IGNORE no hace nada), salir.
    let inserted = tx.execute(
        "INSERT OR IGNORE INTO invoice_counters(tenant_id, date_key, next_seq) VALUES (?1, ?2, 0)",
        rusqlite::params![tenant_id, date_key],
    )?;

    if inserted == 0 {
        // Ya existia, no hay nada que inicializar
        return Ok(());
    }

    // Se inserto con next_seq=0: inicializar desde historial
    let max_seq = max_seq_from_history(tx, tenant_id, date_key)?;
    let initial = max_seq + 1;

    tx.execute(
        "UPDATE invoice_counters SET next_seq=?1 WHERE tenant_id=?2 AND date_key=?3",
        rusqlite::params![initial, tenant_id, date_key],
    )?;

    Ok(())
}

// ---------------------------------------------------------------------------
// Generacion del consecutivo
// ---------------------------------------------------------------------------

/// Genera el siguiente numero de factura con formato Desktop (`YYYYMMDDNNNN`).
///
/// Debe llamarse **dentro de una transaccion** iniciada con
/// `TransactionBehavior::Immediate` para garantizar que dos llamadas
/// paralelas no obtengan el mismo valor.
///
/// Retorna el numero de factura completo (p.ej. `"202612230001"`).
///
/// # Errores
///
/// - `DomainError::Persistence` si la escritura en SQLite falla.
/// - `DomainError::Internal` si el contador supera 9999 (limite de 4 digitos).
pub fn next_invoice_number(
    tx: &Transaction,
    ctx: &OpContext,
    date_key: &str,
) -> DomainResult<String> {
    ensure_counter(tx, &ctx.tenant_id, date_key)?;

    // Leer y reservar el siguiente seq en un solo UPDATE atomico.
    // Retorna el valor ANTES del incremento (el seq a emitir).
    let seq: i64 = tx.query_row(
        "UPDATE invoice_counters SET next_seq = next_seq + 1 \
         WHERE tenant_id=?1 AND date_key=?2 \
         RETURNING next_seq - 1",
        rusqlite::params![ctx.tenant_id, date_key],
        |r| r.get(0),
    ).map_err(|e| DomainError::Persistence(e.to_string()))?;

    if seq > 9999 {
        return Err(DomainError::Internal(format!(
            "Consecutivo {seq} supera el limite de 4 digitos para {date_key}."
        )));
    }

    Ok(format!("{}{:04}", date_key, seq))
}

// ---------------------------------------------------------------------------
// Migracion: tabla invoice_counters
// ---------------------------------------------------------------------------

/// DDL de la tabla de contadores de facturacion.
/// Debe ejecutarse como parte del ciclo de migraciones de DatabaseManager.
/// Es una operacion aditiva; no modifica tablas existentes.
pub const MIGRATION_CREATE_INVOICE_COUNTERS: &str =
    "CREATE TABLE IF NOT EXISTS invoice_counters (
        tenant_id  TEXT NOT NULL,
        date_key   TEXT NOT NULL,
        next_seq   INTEGER NOT NULL DEFAULT 1,
        PRIMARY KEY (tenant_id, date_key)
    )";

/// Indice para consultas por tenant (utiles al listar contadores).
pub const MIGRATION_IDX_INVOICE_COUNTERS: &str =
    "CREATE INDEX IF NOT EXISTS idx_invoice_counters_tenant \
     ON invoice_counters(tenant_id, date_key DESC)";
