/// Pruebas de integracion del modulo de dominio.
///
/// Usan SQLite en memoria (:memory:) para aislamiento completo.
/// No realizan operaciones comerciales reales ni crean endpoints publicos.

#[cfg(test)]
mod tests {
    use rusqlite::{Connection, TransactionBehavior};

    use crate::domain::{
        audit::{self, AuditItem},
        context::OpContext,
        errors::DomainError,
        sync_queue::{self, SyncAction},
        new_id, now_iso,
    };

    // -------------------------------------------------------------------------
    // Helpers de setup
    // -------------------------------------------------------------------------

    fn open_mem() -> Connection {
        let conn = Connection::open_in_memory().expect("DB en memoria");
        conn.execute_batch(
            "PRAGMA foreign_keys=ON;
             PRAGMA journal_mode=WAL;",
        )
        .expect("PRAGMAs");
        conn
    }

    fn create_schema(conn: &Connection) {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS audit_log (
                id          TEXT PRIMARY KEY,
                tenant_id   TEXT NOT NULL,
                user_id     TEXT,
                user_name   TEXT,
                action      TEXT NOT NULL,
                entity_type TEXT NOT NULL,
                entity_id   TEXT,
                details     TEXT,
                created_at  TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS audit_log_items (
                id          TEXT PRIMARY KEY,
                audit_id    TEXT NOT NULL REFERENCES audit_log(id) ON DELETE CASCADE,
                sort_order  INTEGER NOT NULL DEFAULT 0,
                label       TEXT,
                quantity    REAL,
                unit_price  REAL,
                subtotal    REAL,
                note        TEXT
            );
            CREATE TABLE IF NOT EXISTS sync_queue (
                id           INTEGER PRIMARY KEY AUTOINCREMENT,
                table_name   TEXT NOT NULL,
                record_id    TEXT NOT NULL,
                action       TEXT NOT NULL CHECK (action IN ('INSERT','UPDATE','DELETE')),
                payload_json TEXT NOT NULL,
                created_at   TEXT NOT NULL,
                synced_at    TEXT,
                retry_count  INTEGER NOT NULL DEFAULT 0
            );",
        )
        .expect("esquema");
    }

    fn make_ctx(is_demo: bool) -> OpContext {
        OpContext::new(
            "tenant-test",
            "/tmp/test.db",
            "user-001",
            "Usuario Prueba",
            is_demo,
        )
    }

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap_or(0)
    }

    // -------------------------------------------------------------------------
    // Helpers: now_iso / new_id
    // -------------------------------------------------------------------------

    #[test]
    fn now_iso_format() {
        let s = now_iso();
        // "2026-12-23T14:05:00.123Z"
        assert!(s.ends_with('Z'), "debe terminar en Z: {s}");
        assert_eq!(s.len(), 24, "longitud esperada 24: {s}");
    }

    #[test]
    fn new_id_format() {
        let id = new_id();
        let parts: Vec<&str> = id.split('-').collect();
        assert_eq!(parts.len(), 5, "UUID debe tener 5 partes: {id}");
        assert_eq!(parts[0].len(), 8);
        assert_eq!(parts[1].len(), 4);
        assert_eq!(parts[2].len(), 4);
        assert_eq!(parts[3].len(), 4);
        assert_eq!(parts[4].len(), 12);
    }

    #[test]
    fn new_id_unicidad() {
        let ids: std::collections::HashSet<String> = (0..100).map(|_| new_id()).collect();
        assert_eq!(ids.len(), 100, "cada new_id() debe ser unico");
    }

    // -------------------------------------------------------------------------
    // OpContext
    // -------------------------------------------------------------------------

    #[test]
    fn context_valido() {
        assert!(make_ctx(false).validate().is_ok());
    }

    #[test]
    fn context_sin_tenant() {
        let ctx = OpContext::new("", "/db", "u", "nombre", false);
        assert!(matches!(ctx.validate(), Err(DomainError::InvalidContext(_))));
    }

    #[test]
    fn context_sin_db_path() {
        let ctx = OpContext::new("t", "", "u", "nombre", false);
        assert!(matches!(ctx.validate(), Err(DomainError::InvalidContext(_))));
    }

    #[test]
    fn context_sin_user_id() {
        let ctx = OpContext::new("t", "/db", "", "nombre", false);
        assert!(matches!(ctx.validate(), Err(DomainError::InvalidContext(_))));
    }

    // -------------------------------------------------------------------------
    // TRANSACCIONES: commit exitoso
    // -------------------------------------------------------------------------

    #[test]
    fn tx_commit_exitoso() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(false);

        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .expect("transaction");

        audit::log(&tx, &ctx, "TEST_ACTION", "UNIT_TEST", Some("ent-1"), "detalle", &[])
            .expect("log audit");

        sync_queue::enqueue(
            &tx,
            &ctx,
            "audit_log",
            "ent-1",
            SyncAction::Insert,
            &serde_json::json!({ "id": "ent-1" }),
        )
        .expect("enqueue sync");

        tx.commit().expect("commit");

        assert_eq!(count(&conn, "audit_log"), 1);
        assert_eq!(count(&conn, "sync_queue"), 1);
    }

    // -------------------------------------------------------------------------
    // TRANSACCIONES: rollback ante error
    // -------------------------------------------------------------------------

    #[test]
    fn tx_rollback_ante_error() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(false);

        {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .expect("transaction");

            audit::log(&tx, &ctx, "ACTION_A", "UNIT_TEST", None, "primera escritura", &[])
                .expect("log audit");

            // Intentar insertar un item de auditoria con audit_id que no existe
            // para provocar una violacion de FK y un error controlado.
            let result = tx.execute(
                "INSERT INTO audit_log_items(id, audit_id, sort_order) VALUES (?1, ?2, 0)",
                rusqlite::params!["item-x", "id-que-no-existe"],
            );
            assert!(result.is_err(), "debe fallar por FK");

            // tx se descarta aqui -> ROLLBACK automatico
        }

        assert_eq!(count(&conn, "audit_log"), 0, "rollback debe revertir la auditoria");
        assert_eq!(count(&conn, "sync_queue"), 0);
    }

    // -------------------------------------------------------------------------
    // TRANSACCIONES: rollback ante restriccion violada
    // -------------------------------------------------------------------------

    #[test]
    fn tx_rollback_restriccion_check() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(false);

        {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .expect("transaction");

            // Escribir una auditoria valida
            audit::log(&tx, &ctx, "BEFORE_FAIL", "UNIT_TEST", None, "ok", &[])
                .expect("log audit");

            // Violar CHECK action IN ('INSERT','UPDATE','DELETE')
            let result = tx.execute(
                "INSERT INTO sync_queue(table_name, record_id, action, payload_json, created_at) \
                 VALUES ('t','r','INVALID','{}','2026-01-01T00:00:00.000Z')",
                [],
            );
            assert!(result.is_err(), "CHECK constraint debe fallar");

            // tx descartado -> ROLLBACK
        }

        assert_eq!(count(&conn, "audit_log"), 0, "rollback limpio");
        assert_eq!(count(&conn, "sync_queue"), 0);
    }

    // -------------------------------------------------------------------------
    // TRANSACCIONES: multiples servicios en una transaccion
    // -------------------------------------------------------------------------

    #[test]
    fn tx_multiples_servicios() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(false);

        let record_id = new_id();
        let payload = serde_json::json!({ "id": record_id, "total": 15000.0 });

        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .expect("transaction");

        // Simular: escritura de negocio + auditoria + sync en la misma tx
        tx.execute(
            "INSERT INTO audit_log(id, tenant_id, user_id, user_name, action, entity_type, created_at) \
             VALUES (?1, ?2, ?3, ?4, 'PLACEHOLDER', 'SALES', ?5)",
            rusqlite::params![new_id(), ctx.tenant_id, ctx.user_id, ctx.user_name, now_iso()],
        )
        .expect("escritura de negocio simulada");

        audit::log(
            &tx,
            &ctx,
            "SALE_CREATED",
            "SALE",
            Some(&record_id),
            "venta de prueba",
            &[
                AuditItem { label: Some("Producto A".into()), quantity: Some(2.0), unit_price: Some(5000.0), subtotal: Some(10000.0), ..Default::default() },
                AuditItem { label: Some("Producto B".into()), quantity: Some(1.0), unit_price: Some(5000.0), subtotal: Some(5000.0), ..Default::default() },
            ],
        )
        .expect("audit log");

        sync_queue::enqueue(&tx, &ctx, "sales", &record_id, SyncAction::Insert, &payload)
            .expect("sync enqueue");

        tx.commit().expect("commit");

        assert_eq!(count(&conn, "audit_log"), 2); // 1 placeholder + 1 real
        assert_eq!(count(&conn, "audit_log_items"), 2);
        assert_eq!(count(&conn, "sync_queue"), 1);

        // Verificar payload en sync_queue
        let stored: String = conn
            .query_row("SELECT payload_json FROM sync_queue LIMIT 1", [], |r| r.get(0))
            .expect("leer payload");
        let v: serde_json::Value = serde_json::from_str(&stored).expect("json valido");
        assert_eq!(v["total"], 15000.0);
    }

    // -------------------------------------------------------------------------
    // AUDITORIA: formato compatible con Desktop
    // -------------------------------------------------------------------------

    #[test]
    fn audit_formato_correcto() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(false);

        let tx = conn.transaction().expect("tx");
        let entry_id = audit::log(
            &tx,
            &ctx,
            "PRODUCT_UPDATED",
            "PRODUCT",
            Some("prod-123"),
            "precio actualizado",
            &[],
        )
        .expect("log");
        tx.commit().expect("commit");

        let row: (String, String, String, String, String, String, String, String, String) = conn
            .query_row(
                "SELECT id, tenant_id, user_id, user_name, action, entity_type, entity_id, details, created_at \
                 FROM audit_log WHERE id=?1",
                rusqlite::params![entry_id],
                |r| {
                    Ok((
                        r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?,
                        r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?,
                    ))
                },
            )
            .expect("leer audit_log");

        assert_eq!(row.0, entry_id);
        assert_eq!(row.1, "tenant-test");
        assert_eq!(row.2, "user-001");
        assert_eq!(row.3, "Usuario Prueba");
        assert_eq!(row.4, "PRODUCT_UPDATED");
        assert_eq!(row.5, "PRODUCT");
        assert_eq!(row.6, "prod-123");
        assert_eq!(row.7, "precio actualizado");
        assert!(row.8.ends_with('Z'), "created_at debe ser UTC ISO: {}", row.8);
    }

    #[test]
    fn audit_items_orden_correcto() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(false);
        let items = vec![
            AuditItem { label: Some("A".into()), quantity: Some(1.0), ..Default::default() },
            AuditItem { label: Some("B".into()), quantity: Some(2.0), ..Default::default() },
            AuditItem { label: Some("C".into()), quantity: Some(3.0), ..Default::default() },
        ];

        let tx = conn.transaction().expect("tx");
        let entry_id = audit::log(&tx, &ctx, "X", "Y", None, "d", &items).expect("log");
        tx.commit().expect("commit");

        let stored: Vec<(i64, String)> = {
            let mut stmt = conn
                .prepare("SELECT sort_order, label FROM audit_log_items WHERE audit_id=?1 ORDER BY sort_order")
                .expect("prepare");
            stmt.query_map(rusqlite::params![entry_id], |r| Ok((r.get(0)?, r.get(1)?)))
                .expect("query")
                .map(|r| r.expect("row"))
                .collect()
        };

        assert_eq!(stored.len(), 3);
        assert_eq!(stored[0], (0, "A".into()));
        assert_eq!(stored[1], (1, "B".into()));
        assert_eq!(stored[2], (2, "C".into()));
    }

    #[test]
    fn audit_rollback_revierte_items() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(false);
        let items = vec![
            AuditItem { label: Some("item1".into()), ..Default::default() },
        ];

        {
            let tx = conn.transaction().expect("tx");
            audit::log(&tx, &ctx, "X", "Y", None, "d", &items).expect("log");
            // sin commit -> ROLLBACK
        }

        assert_eq!(count(&conn, "audit_log"), 0);
        assert_eq!(count(&conn, "audit_log_items"), 0);
    }

    // -------------------------------------------------------------------------
    // SYNC QUEUE: formato compatible con SyncService.ts
    // -------------------------------------------------------------------------

    #[test]
    fn sync_queue_formato_correcto() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(false);
        let record_id = new_id();
        let payload = serde_json::json!({ "id": record_id, "name": "test" });

        let tx = conn.transaction().expect("tx");
        let enqueued = sync_queue::enqueue(&tx, &ctx, "products", &record_id, SyncAction::Insert, &payload)
            .expect("enqueue");
        tx.commit().expect("commit");

        assert!(enqueued);

        let row: (String, String, String, String, Option<String>, i64) = conn.query_row(
            "SELECT table_name, record_id, action, payload_json, synced_at, retry_count FROM sync_queue LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        ).expect("leer sync_queue");

        assert_eq!(row.0, "products");
        assert_eq!(row.1, record_id);
        assert_eq!(row.2, "INSERT");
        let v: serde_json::Value = serde_json::from_str(&row.3).expect("json valido");
        assert_eq!(v["name"], "test");
        assert!(row.4.is_none(), "synced_at debe ser NULL al crear");
        assert_eq!(row.5, 0, "retry_count debe ser 0");
    }

    #[test]
    fn sync_queue_rollback_revierte_entrada() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(false);

        {
            let tx = conn.transaction().expect("tx");
            sync_queue::enqueue(
                &tx,
                &ctx,
                "sales",
                "sale-1",
                SyncAction::Insert,
                &serde_json::json!({}),
            )
            .expect("enqueue");
            // sin commit
        }

        assert_eq!(count(&conn, "sync_queue"), 0);
    }

    #[test]
    fn sync_queue_demo_no_encola() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(true); // is_demo = true

        let tx = conn.transaction().expect("tx");
        let enqueued = sync_queue::enqueue(
            &tx,
            &ctx,
            "sales",
            "sale-demo",
            SyncAction::Insert,
            &serde_json::json!({ "id": "sale-demo" }),
        )
        .expect("enqueue sin error");
        tx.commit().expect("commit");

        assert!(!enqueued, "en modo demo no debe encolar");
        assert_eq!(count(&conn, "sync_queue"), 0);
    }

    #[test]
    fn sync_queue_acciones() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(false);

        for (action, _label) in [
            (SyncAction::Insert, "INSERT"),
            (SyncAction::Update, "UPDATE"),
            (SyncAction::Delete, "DELETE"),
        ] {
            let tx = conn.transaction().expect("tx");
            sync_queue::enqueue(&tx, &ctx, "t", "r", action, &serde_json::json!({}))
                .expect("enqueue");
            tx.commit().expect("commit");
        }

        let actions: Vec<String> = {
            let mut stmt = conn.prepare("SELECT action FROM sync_queue ORDER BY id").expect("prepare");
            stmt.query_map([], |r| r.get(0))
                .expect("query")
                .map(|r| r.expect("row"))
                .collect()
        };

        assert_eq!(actions, vec!["INSERT", "UPDATE", "DELETE"]);
    }

    // -------------------------------------------------------------------------
    // CONTEXTO: aislamiento normal / demo
    // -------------------------------------------------------------------------

    #[test]
    fn contexto_normal_encola() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(false);

        let tx = conn.transaction().expect("tx");
        let r = sync_queue::enqueue(&tx, &ctx, "t", "r", SyncAction::Insert, &serde_json::json!({}))
            .expect("ok");
        tx.commit().expect("commit");

        assert!(r);
        assert_eq!(count(&conn, "sync_queue"), 1);
    }

    #[test]
    fn contexto_demo_no_encola() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(true);

        let tx = conn.transaction().expect("tx");
        let r = sync_queue::enqueue(&tx, &ctx, "t", "r", SyncAction::Insert, &serde_json::json!({}))
            .expect("ok");
        tx.commit().expect("commit");

        assert!(!r);
        assert_eq!(count(&conn, "sync_queue"), 0);
    }

    // -------------------------------------------------------------------------
    // CONCURRENCIA: dos transacciones de escritura simultaneas
    // -------------------------------------------------------------------------

    #[test]
    fn concurrencia_dos_escrituras_serializadas() {
        // SQLite no soporta dos writers simultaneos sobre el mismo archivo.
        // Con busy_timeout las operaciones se serializan correctamente.
        // Con :memory: cada conexion tiene su propia base, por lo que esta
        // prueba valida el patron de transacciones serializado sobre la misma conexion.

        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(false);

        // Primera transaccion
        let tx1 = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .expect("tx1");
        audit::log(&tx1, &ctx, "ACTION_1", "TYPE_A", None, "tx1", &[]).expect("log tx1");
        tx1.commit().expect("commit tx1");

        // Segunda transaccion despues del commit de la primera
        let tx2 = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .expect("tx2");
        audit::log(&tx2, &ctx, "ACTION_2", "TYPE_B", None, "tx2", &[]).expect("log tx2");
        tx2.commit().expect("commit tx2");

        assert_eq!(count(&conn, "audit_log"), 2);
    }

    #[test]
    fn sin_escrituras_parciales_ante_error() {
        let mut conn = open_mem();
        create_schema(&conn);
        let ctx = make_ctx(false);

        let audit_ok;
        {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .expect("tx");

            // Primera escritura exitosa
            audit_ok = audit::log(&tx, &ctx, "PARTIAL_A", "T", None, "ok", &[]).is_ok();

            // Segunda escritura que falla (FK violation)
            let _ = tx.execute(
                "INSERT INTO audit_log_items(id, audit_id, sort_order) VALUES ('x','no-existe',0)",
                [],
            );

            // Tercera escritura que habria sido exitosa si no hubiera fallo anterior
            let _ = sync_queue::enqueue(&tx, &ctx, "t", "r", SyncAction::Insert, &serde_json::json!({}));

            // No commit - descarte fuerza rollback
        }

        assert!(audit_ok);
        // Todo debe estar limpio
        assert_eq!(count(&conn, "audit_log"), 0);
        assert_eq!(count(&conn, "audit_log_items"), 0);
        assert_eq!(count(&conn, "sync_queue"), 0);
    }

    // -------------------------------------------------------------------------
    // PILOTO DE INTEGRACION
    // -------------------------------------------------------------------------

    /// Demuestra el patron completo: varias escrituras + auditoria + sync en una tx.
    /// Equivale al flujo conceptual de confirm_sale() descrito en el lote.
    #[test]
    fn piloto_operacion_atomica_exitosa() {
        let mut conn = open_mem();
        create_schema(&conn);
        // Tabla adicional para simular escritura de negocio
        conn.execute_batch(
            "CREATE TABLE items_test (id TEXT PRIMARY KEY, name TEXT NOT NULL);",
        )
        .expect("tabla items");

        let ctx = make_ctx(false);
        let op_id = new_id();

        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .expect("tx");

        // 1. Escritura de negocio
        tx.execute(
            "INSERT INTO items_test(id, name) VALUES (?1, ?2)",
            rusqlite::params![op_id, "operacion piloto"],
        )
        .expect("escritura de negocio");

        // 2. Auditoria
        let audit_id = audit::log(
            &tx,
            &ctx,
            "ITEM_CREATED",
            "ITEM",
            Some(&op_id),
            "piloto lote 2.3.2",
            &[AuditItem {
                label: Some("operacion piloto".into()),
                quantity: Some(1.0),
                unit_price: Some(0.0),
                subtotal: Some(0.0),
                note: None,
            }],
        )
        .expect("audit");

        // 3. Sync queue
        let enqueued = sync_queue::enqueue(
            &tx,
            &ctx,
            "items_test",
            &op_id,
            SyncAction::Insert,
            &serde_json::json!({ "id": op_id, "name": "operacion piloto" }),
        )
        .expect("sync");

        tx.commit().expect("commit");

        // Verificar estado final
        let item_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM items_test WHERE id=?1", rusqlite::params![op_id], |r| r.get(0))
            .expect("count items");
        assert_eq!(item_count, 1);
        assert_eq!(count(&conn, "audit_log"), 1);
        assert_eq!(count(&conn, "audit_log_items"), 1);
        assert!(enqueued);
        assert_eq!(count(&conn, "sync_queue"), 1);

        // Verificar que audit_id referencia los items correctamente
        let items_for_audit: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM audit_log_items WHERE audit_id=?1",
                rusqlite::params![audit_id],
                |r| r.get(0),
            )
            .expect("count items auditoria");
        assert_eq!(items_for_audit, 1);
    }

    /// Demuestra que un error intencional antes del commit revierte todo.
    #[test]
    fn piloto_operacion_atomica_con_fallo() {
        let mut conn = open_mem();
        create_schema(&conn);
        conn.execute_batch(
            "CREATE TABLE items_test (id TEXT PRIMARY KEY, name TEXT NOT NULL);",
        )
        .expect("tabla items");

        let ctx = make_ctx(false);
        let op_id = new_id();

        {
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .expect("tx");

            // 1. Escritura de negocio
            tx.execute(
                "INSERT INTO items_test(id, name) VALUES (?1, ?2)",
                rusqlite::params![op_id, "operacion que fallara"],
            )
            .expect("escritura de negocio");

            // 2. Auditoria
            audit::log(&tx, &ctx, "ITEM_CREATED", "ITEM", Some(&op_id), "piloto", &[])
                .expect("audit");

            // 3. Sync queue
            sync_queue::enqueue(
                &tx,
                &ctx,
                "items_test",
                &op_id,
                SyncAction::Insert,
                &serde_json::json!({ "id": op_id }),
            )
            .expect("sync");

            // Error intencional: FK violation fuerza rollback al descartar tx
            let _ = tx.execute(
                "INSERT INTO audit_log_items(id, audit_id, sort_order) VALUES ('bad','no-existe',0)",
                [],
            );
            // sin commit - tx se descarta -> ROLLBACK
        }

        // Nada debe persistir
        let item_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM items_test", [], |r| r.get(0))
            .expect("count");
        assert_eq!(item_count, 0);
        assert_eq!(count(&conn, "audit_log"), 0);
        assert_eq!(count(&conn, "sync_queue"), 0);
    }

    // -------------------------------------------------------------------------
    // DomainError
    // -------------------------------------------------------------------------

    #[test]
    fn domain_error_desde_rusqlite() {
        let err = rusqlite::Error::QueryReturnedNoRows;
        let de = DomainError::from(err);
        assert!(matches!(de, DomainError::Persistence(_)));
    }

    #[test]
    fn domain_error_client_message_no_expone_sql() {
        let err = DomainError::Persistence("tabla 'x' no existe: SQL error".into());
        // El mensaje al cliente no debe contener el SQL ni la ruta
        assert_eq!(err.client_message(), "Error al acceder a la base de datos.");
    }

    #[test]
    fn domain_error_not_allowed_pasa_mensaje() {
        let err = DomainError::NotAllowed("No hay caja abierta.".into());
        assert_eq!(err.client_message(), "No hay caja abierta.");
    }
}
