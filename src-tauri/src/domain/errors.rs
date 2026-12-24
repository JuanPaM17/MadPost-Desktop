/// Errores de dominio, independientes de HTTP, Tauri y SQLite.
///
/// Los adaptadores (handlers Axum, comandos Tauri) traducen estos errores
/// a sus representaciones propias: StatusCode HTTP, Result<_, String> de Tauri,
/// o mensajes interpretables por TypeScript.
///
/// No exponer rutas internas, SQL ni detalles sensibles en los mensajes
/// que se propaguen hasta el cliente HTTP o el frontend.

#[derive(Debug)]
pub enum DomainError {
    /// Error de I/O en SQLite (apertura, PRAGMA, etc.).
    Persistence(String),
    /// SQLite no disponible o no encontrado.
    DatabaseUnavailable(String),
    /// SQLITE_BUSY despues de agotar busy_timeout.
    DatabaseLocked(String),
    /// El OpContext no tiene los campos requeridos (tenant, usuario, db_path).
    InvalidContext(String),
    /// El OpContext hace referencia a una base de datos que ya no es la activa
    /// (cambio demo/produccion o restauracion en curso).
    StaleContext(String),
    /// La operacion no esta permitida en el estado actual
    /// (p.ej. sin caja abierta, modo demo, permisos insuficientes).
    NotAllowed(String),
    /// Una restriccion de negocio no se cumple (validacion de entrada, estado inconsistente).
    BusinessRule(String),
    /// El recurso solicitado no existe.
    NotFound(String),
    /// Conflicto de concurrencia detectado (p.ej. escritura simultanea incompatible).
    Conflict(String),
    /// Error interno sin clasificacion mas especifica.
    Internal(String),
}

impl DomainError {
    /// Convierte el error a un mensaje apto para devolver al cliente.
    /// No incluye rutas, SQL ni detalles internos sensibles.
    pub fn client_message(&self) -> &str {
        match self {
            DomainError::Persistence(_) => "Error al acceder a la base de datos.",
            DomainError::DatabaseUnavailable(_) => "La base de datos no esta disponible.",
            DomainError::DatabaseLocked(_) => "La base de datos esta ocupada. Intenta de nuevo.",
            DomainError::InvalidContext(_) => "Contexto de operacion invalido.",
            DomainError::StaleContext(_) => "El contexto de operacion ha cambiado. Vuelve a intentarlo.",
            DomainError::NotAllowed(msg) => msg.as_str(),
            DomainError::BusinessRule(msg) => msg.as_str(),
            DomainError::NotFound(msg) => msg.as_str(),
            DomainError::Conflict(msg) => msg.as_str(),
            DomainError::Internal(_) => "Error interno.",
        }
    }

    /// Convierte el error a un String para comandos Tauri (Result<_, String>).
    pub fn into_tauri_error(self) -> String {
        self.client_message().to_string()
    }
}

impl std::fmt::Display for DomainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.client_message())
    }
}

impl std::error::Error for DomainError {}

/// Convierte errores de rusqlite al tipo de dominio apropiado.
impl From<rusqlite::Error> for DomainError {
    fn from(e: rusqlite::Error) -> Self {
        match e {
            rusqlite::Error::SqliteFailure(err, _)
                if err.code == rusqlite::ErrorCode::DatabaseBusy
                    || err.code == rusqlite::ErrorCode::DatabaseLocked =>
            {
                DomainError::DatabaseLocked(e.to_string())
            }
            _ => DomainError::Persistence(e.to_string()),
        }
    }
}

pub type DomainResult<T> = Result<T, DomainError>;
