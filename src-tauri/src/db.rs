/// Modulo centralizado de conexiones SQLite para el servidor HTTP.
///
/// Todos los handlers de la API abren sus conexiones a traves de `db::open()`
/// en lugar de llamar a `rusqlite::Connection::open()` directamente, lo que
/// garantiza que siempre se aplican los mismos PRAGMAs de configuracion.
///
/// PRAGMAs aplicados en cada conexion:
/// - `journal_mode=WAL`   : Write-Ahead Logging, permite lectura concurrente
///                          mientras hay una escritura activa. Apropiado para
///                          el patron Desktop (plugin-sql) + HTTP (rusqlite)
///                          accediendo al mismo archivo en paralelo.
/// - `busy_timeout=5000`  : Espera hasta 5 s antes de devolver SQLITE_BUSY.
///                          Evita errores de concurrencia intermitentes cuando
///                          el escritor Desktop mantiene la DB bloqueada.
/// - `foreign_keys=ON`    : Garantiza integridad referencial en cada conexion
///                          (SQLite lo deshabilita por default por conexion).
/// - `synchronous=NORMAL` : Consistente con WAL; mas rapido que FULL sin
///                          sacrificar durabilidad en la practica.

use rusqlite::Connection;

pub type DbResult<T> = Result<T, String>;

/// Abre una conexion SQLite al archivo indicado y aplica los PRAGMAs de
/// configuracion estandar.
///
/// Retorna `Err(String)` si no puede abrir el archivo o si algun PRAGMA falla.
pub fn open(db_path: &str) -> DbResult<Connection> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA busy_timeout=5000;
         PRAGMA foreign_keys=ON;
         PRAGMA synchronous=NORMAL;",
    )
    .map_err(|e| e.to_string())?;
    Ok(conn)
}
