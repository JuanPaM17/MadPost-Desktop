/// Contexto de operacion confiable para los servicios de dominio.
///
/// Representa la identidad verificada del actor y la base de datos activa
/// en el momento en que se inicia una operacion transaccional.
///
/// # Garantias
///
/// - `db_path` y `tenant_id` los establece el servidor (ApiContext o comando Tauri),
///   nunca el cliente HTTP ni el frontend.
/// - `is_demo` refleja el estado del servidor en el momento de la solicitud.
///   Las operaciones en modo demo no deben encolar a sync_queue.
/// - `user_id` y `user_name` vienen del JWT verificado (capa HTTP)
///   o del comando Tauri autenticado por sesion Desktop.
///
/// # Cambio de contexto
///
/// Si Desktop cambia de base de datos mientras una operacion esta en curso,
/// la conexion ya abierta apunta a la DB anterior y la transaccion se
/// confirma o revierte sobre ella. El nuevo contexto se aplicara a la
/// siguiente operacion. Este comportamiento es correcto porque rusqlite
/// mantiene el archivo abierto hasta que se suelta la conexion.
///
/// Para detectar uso inadvertido de un contexto obsoleto, los adaptadores
/// deben comparar `db_path` con la DB activa antes de crear el `OpContext`.
/// La validacion definitiva llega en la Fase 3.

#[derive(Debug, Clone)]
pub struct OpContext {
    /// Identificador del tenant activo.
    pub tenant_id: String,
    /// Ruta absoluta al archivo SQLite activo (sin prefijo "sqlite:").
    pub db_path: String,
    /// Identificador del usuario responsable de la operacion.
    pub user_id: String,
    /// Nombre visible del usuario (display_name o username).
    pub user_name: String,
    /// True cuando la DB activa es la copia demo (madpost_demo.db).
    /// Las operaciones en modo demo no encolan a sync_queue.
    pub is_demo: bool,
}

impl OpContext {
    pub fn new(
        tenant_id: impl Into<String>,
        db_path: impl Into<String>,
        user_id: impl Into<String>,
        user_name: impl Into<String>,
        is_demo: bool,
    ) -> Self {
        Self {
            tenant_id: tenant_id.into(),
            db_path: db_path.into(),
            user_id: user_id.into(),
            user_name: user_name.into(),
            is_demo,
        }
    }

    /// Verifica que los campos obligatorios no esten vacios.
    pub fn validate(&self) -> crate::domain::errors::DomainResult<()> {
        use crate::domain::errors::DomainError;
        if self.tenant_id.is_empty() {
            return Err(DomainError::InvalidContext("tenant_id vacio.".into()));
        }
        if self.db_path.is_empty() {
            return Err(DomainError::InvalidContext("db_path vacio.".into()));
        }
        if self.user_id.is_empty() {
            return Err(DomainError::InvalidContext("user_id vacio.".into()));
        }
        Ok(())
    }
}
