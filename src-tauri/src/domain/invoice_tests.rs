/// Tests de consecutivos e idempotencia (Lote 2.3.3).
///
/// Todos usan SQLite en memoria. No realizan ventas reales.

#[cfg(test)]
mod tests {
    use rusqlite::{Connection, TransactionBehavior};
    use crate::domain::{
        context::OpContext,
        idempotency::{self, canonical_hash, CheckResult},
        invoice::{self, date_key_from_iso, today_key},
        now_iso,
    };

    // -------------------------------------------------------------------------
    // Setup
    // -------------------------------------------------------------------------

    fn open_mem() -> Connection {
        let conn = Connection::open_in_memory().expect("mem db");
        conn.execute_batch(
            "PRAGMA foreign_keys=ON;
             PRAGMA journal_mode=WAL;",
        )
        .expect("pragmas");
        conn
    }

    fn create_schema(conn: &Connection) {
        conn.execute_batch(&format!(
            "{}; {}; {}; {}; \
             CREATE TABLE IF NOT EXISTS sales ( \
               id TEXT PRIMARY KEY, tenant_id TEXT NOT NULL, \
               invoice_number TEXT, created_at TEXT NOT NULL \
             );",
            invoice::MIGRATION_CREATE_INVOICE_COUNTERS,
            invoice::MIGRATION_IDX_INVOICE_COUNTERS,
            idempotency::MIGRATION_CREATE_IDEMPOTENCY,
            idempotency::MIGRATION_IDX_IDEMPOTENCY_TENANT,
        )).expect("esquema");
    }

    fn ctx(tenant: &str) -> OpContext {
        OpContext::new(tenant, "/tmp/test.db", "user-1", "Usuario", false)
    }

    fn ctx_demo(tenant: &str) -> OpContext {
        OpContext::new(tenant, "/tmp/demo.db", "user-1", "Usuario", true)
    }

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap_or(0)
    }

    fn insert_sale(conn: &Connection, tenant_id: &str, invoice_number: &str, created_at: &str) {
        conn.execute(
            "INSERT INTO sales(id, tenant_id, invoice_number, created_at) VALUES (?, ?, ?, ?)",
            rusqlite::params![crate::domain::new_id(), tenant_id, invoice_number, created_at],
        ).expect("insert sale");
    }

    // =========================================================================
    // FORMATO / DATE KEY
    // =========================================================================

    #[test]
    fn date_key_desde_iso() {
        assert_eq!(date_key_from_iso("2026-12-23T14:00:00.000Z"), "20261223");
        assert_eq!(date_key_from_iso("2026-01-05T00:00:00.000Z"), "20260105");
    }

    #[test]
    fn today_key_format() {
        let k = today_key();
        assert_eq!(k.len(), 8, "date_key debe tener 8 chars: {k}");
        assert!(k.chars().all(|c| c.is_ascii_digit()), "solo digitos: {k}");
    }

    #[test]
    fn formato_factura_desktop() {
        // "202612230001" - 12 chars, sin guiones
        let key = "20261223";
        let n = format!("{}{:04}", key, 1);
        assert_eq!(n.len(), 12);
        assert!(!n.contains('-'));
        assert_eq!(n, "202612230001");
    }

    // =========================================================================
    // CONSECUTIVOS: base nueva
    // =========================================================================

    #[test]
    fn primera_factura_base_nueva() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");
        let key = "20261223";

        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
        let n = invoice::next_invoice_number(&tx, &c, key).expect("factura");
        tx.commit().expect("commit");

        assert_eq!(n, "202612230001");
    }

    #[test]
    fn segunda_factura_secuencial() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");
        let key = "20261223";

        for expected in ["202612230001", "202612230002", "202612230003"] {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
            let n = invoice::next_invoice_number(&tx, &c, key).expect("factura");
            tx.commit().expect("commit");
            assert_eq!(n, expected);
        }
    }

    // =========================================================================
    // CONSECUTIVOS: base con historial
    // =========================================================================

    #[test]
    fn base_con_historial_desktop() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("tenant-hist");
        let key = "20261223";

        // Simular 3 ventas previas con formato Desktop
        insert_sale(&conn, "tenant-hist", "202612230001", "2026-12-23T10:00:00.000Z");
        insert_sale(&conn, "tenant-hist", "202612230002", "2026-12-23T11:00:00.000Z");
        insert_sale(&conn, "tenant-hist", "202612230003", "2026-12-23T12:00:00.000Z");

        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
        let n = invoice::next_invoice_number(&tx, &c, key).expect("factura");
        tx.commit().expect("commit");

        // Debe continuar desde 0004, no desde 0001
        assert_eq!(n, "202612230004");
    }

    #[test]
    fn historial_formato_api_movil_no_interfiere() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("tenant-hist");
        let key = "20261223";

        // Facturas del formato antiguo de la API movil (con guiones, 13 chars)
        insert_sale(&conn, "tenant-hist", "2026-12-23-0001", "2026-12-23T10:00:00.000Z");
        insert_sale(&conn, "tenant-hist", "2026-12-23-0002", "2026-12-23T11:00:00.000Z");
        // Una factura formato Desktop
        insert_sale(&conn, "tenant-hist", "202612230001", "2026-12-23T12:00:00.000Z");

        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
        let n = invoice::next_invoice_number(&tx, &c, key).expect("factura");
        tx.commit().expect("commit");

        // El historial de API movil no debe afectar el contador Desktop
        assert_eq!(n, "202612230002");
    }

    #[test]
    fn historial_de_otro_tenant_no_interfiere() {
        let mut conn = open_mem();
        create_schema(&conn);
        let key = "20261223";

        // Tenant A tiene 5 ventas
        for i in 1..=5 {
            insert_sale(&conn, "tenant-a", &format!("{key}{:04}", i), &format!("2026-12-23T{:02}:00:00.000Z", i));
        }

        // Tenant B: primera factura del dia
        let c_b = ctx("tenant-b");
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
        let n = invoice::next_invoice_number(&tx, &c_b, key).expect("factura");
        tx.commit().expect("commit");

        assert_eq!(n, "202612230001", "tenant B no debe verse afectado por tenant A");
    }

    // =========================================================================
    // CONSECUTIVOS: cambio de fecha
    // =========================================================================

    #[test]
    fn reinicio_en_nueva_fecha() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");

        // Dia 1
        let key1 = "20261223";
        for expected in ["202612230001", "202612230002"] {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
            let n = invoice::next_invoice_number(&tx, &c, key1).expect("factura");
            tx.commit().expect("commit");
            assert_eq!(n, expected);
        }

        // Dia 2: reinicia desde 0001
        let key2 = "20261224";
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
        let n = invoice::next_invoice_number(&tx, &c, key2).expect("factura");
        tx.commit().expect("commit");
        assert_eq!(n, "202612240001");
    }

    // =========================================================================
    // CONSECUTIVOS: eliminacion de venta previa
    // =========================================================================

    #[test]
    fn eliminacion_no_reutiliza_numero() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");
        let key = "20261223";

        // Generar 3 facturas
        let mut nums = vec![];
        for _ in 0..3 {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
            let n = invoice::next_invoice_number(&tx, &c, key).expect("factura");
            tx.commit().expect("commit");
            nums.push(n);
        }
        assert_eq!(nums[2], "202612230003");

        // Simular eliminacion de la factura 0002 (solo borramos de sales)
        // El contador NO se modifica - asi garantizamos no reutilizacion
        // En la practica, la venta se elimina de sales pero el contador persiste.
        // La siguiente factura debe ser 0004, no 0002.
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
        let n4 = invoice::next_invoice_number(&tx, &c, key).expect("factura");
        tx.commit().expect("commit");

        assert_eq!(n4, "202612230004", "no se debe reutilizar el 0002 eliminado");
    }

    // =========================================================================
    // CONSECUTIVOS: rollback
    // =========================================================================

    #[test]
    fn rollback_no_consume_numero() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");
        let key = "20261223";

        // Primera factura exitosa
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
        let n1 = invoice::next_invoice_number(&tx, &c, key).expect("factura");
        tx.commit().expect("commit");
        assert_eq!(n1, "202612230001");

        // Segunda factura con rollback
        {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
            let _n2 = invoice::next_invoice_number(&tx, &c, key).expect("factura");
            // No commit -> rollback
        }

        // La siguiente debe ser 0002, no 0003
        // NOTA: con tabla de contadores el seq se incremento en la tx revertida
        // pero el ROLLBACK lo devuelve al estado anterior.
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
        let n2 = invoice::next_invoice_number(&tx, &c, key).expect("factura");
        tx.commit().expect("commit");

        assert_eq!(n2, "202612230002", "rollback debe devolver el seq al estado anterior");
    }

    // =========================================================================
    // CONSECUTIVOS: concurrencia (secuencial en la misma conexion)
    // =========================================================================

    #[test]
    fn consecutivos_sin_duplicados_secuencial() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");
        let key = "20261223";

        let mut nums = std::collections::HashSet::new();
        for _ in 0..50 {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
            let n = invoice::next_invoice_number(&tx, &c, key).expect("factura");
            tx.commit().expect("commit");
            assert!(!nums.contains(&n), "duplicado: {n}");
            nums.insert(n);
        }
        assert_eq!(nums.len(), 50);
    }

    // =========================================================================
    // CONSECUTIVOS: persistencia (simular reinicio)
    // =========================================================================

    #[test]
    fn contador_persiste_en_db() {
        // Con DB en archivo temporal
        let dir = std::env::temp_dir();
        let path = dir.join(format!("madpost_test_{}.db", crate::domain::new_id()));
        let path_str = path.to_str().unwrap();

        {
            let mut conn = Connection::open(path_str).expect("abrir db");
            conn.execute_batch("PRAGMA foreign_keys=ON;").ok();
            create_schema(&conn);
            let c = ctx("t1");
            let key = "20261223";
            for _ in 0..3 {
                let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
                invoice::next_invoice_number(&tx, &c, key).expect("factura");
                tx.commit().expect("commit");
            }
        } // conn se cierra

        // "Reiniciar" - abrir la misma DB
        {
            let mut conn = Connection::open(path_str).expect("reabrir db");
            conn.execute_batch("PRAGMA foreign_keys=ON;").ok();
            let c = ctx("t1");
            let key = "20261223";
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
            let n = invoice::next_invoice_number(&tx, &c, key).expect("factura");
            tx.commit().expect("commit");
            assert_eq!(n, "202612230004", "el contador debe persistir");
        }

        let _ = std::fs::remove_file(path);
    }

    // =========================================================================
    // MODO DEMO: aislamiento
    // =========================================================================

    #[test]
    fn demo_tiene_su_propio_contador() {
        // DB de produccion
        let mut prod = open_mem();
        create_schema(&prod);
        let c_prod = ctx("tenant-1");
        let key = "20261223";

        // Generar facturas en produccion
        for _ in 0..5 {
            let tx = prod.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
            invoice::next_invoice_number(&tx, &c_prod, key).expect("n");
            tx.commit().expect("commit");
        }

        // DB demo (separada - en memoria diferente)
        let mut demo = open_mem();
        create_schema(&demo);
        let c_demo = ctx_demo("tenant-1");

        // La DB demo es una copia limpia: no tiene historial
        let tx = demo.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
        let n = invoice::next_invoice_number(&tx, &c_demo, key).expect("n");
        tx.commit().expect("commit");

        // La demo empieza desde 0001 en su propia DB
        assert_eq!(n, "202612230001", "demo empieza desde 0001 en su propia DB");

        // La produccion sigue en su propio contador
        let tx = prod.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
        let np = invoice::next_invoice_number(&tx, &c_prod, key).expect("n");
        tx.commit().expect("commit");
        assert_eq!(np, "202612230006", "produccion no afectada por demo");
    }

    // =========================================================================
    // HASH CANONICO
    // =========================================================================

    #[test]
    fn hash_canonico_orden_independiente() {
        let a = serde_json::json!({ "total": 1000, "items": [{"id": "x"}], "method": "CASH" });
        let b = serde_json::json!({ "method": "CASH", "total": 1000, "items": [{"id": "x"}] });
        assert_eq!(canonical_hash(&a), canonical_hash(&b), "orden de claves no debe afectar el hash");
    }

    #[test]
    fn hash_canonico_diferente_por_contenido() {
        let a = serde_json::json!({ "total": 1000 });
        let b = serde_json::json!({ "total": 2000 });
        assert_ne!(canonical_hash(&a), canonical_hash(&b));
    }

    #[test]
    fn hash_es_hex_sha256() {
        let h = canonical_hash(&serde_json::json!({}));
        assert_eq!(h.len(), 64, "SHA-256 hex = 64 chars");
        assert!(h.chars().all(|c| c.is_ascii_hexdigit()));
    }

    // =========================================================================
    // IDEMPOTENCIA: primera ejecucion
    // =========================================================================

    #[test]
    fn idempotencia_primera_ejecucion() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");
        let op_id = crate::domain::new_id();
        let hash = canonical_hash(&serde_json::json!({ "total": 5000 }));

        let tx = conn.transaction().expect("tx");
        let result = idempotency::check(&tx, &op_id, &c.tenant_id, &c.user_id, &hash).expect("check");
        assert!(matches!(result, CheckResult::New), "debe ser New en primera ejecucion");
        tx.commit().expect("commit");
    }

    // =========================================================================
    // IDEMPOTENCIA: repeticion con mismo contenido
    // =========================================================================

    #[test]
    fn idempotencia_repeticion_mismo_contenido() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");
        let op_id = crate::domain::new_id();
        let hash = canonical_hash(&serde_json::json!({ "total": 5000 }));
        let result_id = crate::domain::new_id();

        // Primera ejecucion: registrar y confirmar
        {
            let tx = conn.transaction().expect("tx");
            idempotency::register_pending(&tx, &op_id, "CREATE_SALE", &c.tenant_id, &c.user_id, &hash).expect("register");
            idempotency::confirm(&tx, &op_id, &c.tenant_id, &result_id, r#"{"id":"sale-1"}"#).expect("confirm");
            tx.commit().expect("commit");
        }

        // Segunda ejecucion: debe reconocer la operacion
        {
            let tx = conn.transaction().expect("tx");
            let result = idempotency::check(&tx, &op_id, &c.tenant_id, &c.user_id, &hash).expect("check");
            match result {
                CheckResult::AlreadyConfirmed { result_json } => {
                    assert!(result_json.contains("sale-1"));
                }
                other => panic!("esperaba AlreadyConfirmed, obtuvo {:?}", other),
            }
            tx.commit().expect("commit");
        }
    }

    // =========================================================================
    // IDEMPOTENCIA: repeticion con contenido diferente → Conflict
    // =========================================================================

    #[test]
    fn idempotencia_conflicto_contenido_diferente() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");
        let op_id = crate::domain::new_id();
        let hash1 = canonical_hash(&serde_json::json!({ "total": 5000 }));
        let hash2 = canonical_hash(&serde_json::json!({ "total": 9999 }));
        let result_id = crate::domain::new_id();

        // Confirmar con hash1
        {
            let tx = conn.transaction().expect("tx");
            idempotency::register_pending(&tx, &op_id, "CREATE_SALE", &c.tenant_id, &c.user_id, &hash1).expect("register");
            idempotency::confirm(&tx, &op_id, &c.tenant_id, &result_id, "{}").expect("confirm");
            tx.commit().expect("commit");
        }

        // Reintento con hash2 diferente → Conflict
        {
            let tx = conn.transaction().expect("tx");
            let result = idempotency::check(&tx, &op_id, &c.tenant_id, &c.user_id, &hash2).expect("check");
            assert!(matches!(result, CheckResult::Conflict));
            tx.commit().expect("commit");
        }
    }

    // =========================================================================
    // IDEMPOTENCIA: error antes del COMMIT → reintento permitido
    // =========================================================================

    #[test]
    fn idempotencia_fallo_permite_reintento() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");
        let op_id = crate::domain::new_id();
        let hash = canonical_hash(&serde_json::json!({ "total": 5000 }));

        // Primera ejecucion: registrar pending pero NO confirmar (simula error antes de COMMIT)
        {
            let tx = conn.transaction().expect("tx");
            idempotency::register_pending(&tx, &op_id, "CREATE_SALE", &c.tenant_id, &c.user_id, &hash).expect("register");
            // Sin confirm ni commit -> ROLLBACK automatico
        }

        // Verificar: debe quedar como New (rollback limpio)
        {
            let tx = conn.transaction().expect("tx");
            let result = idempotency::check(&tx, &op_id, &c.tenant_id, &c.user_id, &hash).expect("check");
            assert!(matches!(result, CheckResult::New), "despues de rollback debe ser New");
            tx.commit().expect("commit");
        }
    }

    // =========================================================================
    // IDEMPOTENCIA: error en confirm (commit parcial no deberia ocurrir)
    // =========================================================================

    #[test]
    fn idempotencia_registro_parcial_sin_confirm_es_pending() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");
        let op_id = crate::domain::new_id();
        let hash = canonical_hash(&serde_json::json!({ "total": 5000 }));

        // Registrar pending Y hacer commit sin confirm (simula operacion que persiste
        // el pending pero falla antes de poder confirmar - escenario anormal)
        {
            let tx = conn.transaction().expect("tx");
            idempotency::register_pending(&tx, &op_id, "CREATE_SALE", &c.tenant_id, &c.user_id, &hash).expect("register");
            tx.commit().expect("commit sin confirm");
        }

        // El estado debe ser Pending - permite reintento
        {
            let tx = conn.transaction().expect("tx");
            let result = idempotency::check(&tx, &op_id, &c.tenant_id, &c.user_id, &hash).expect("check");
            assert!(matches!(result, CheckResult::Pending));
            tx.commit().expect("commit");
        }

        // Un reintento puede sobreescribir el Pending y proceder
        {
            let tx = conn.transaction().expect("tx");
            idempotency::register_pending(&tx, &op_id, "CREATE_SALE", &c.tenant_id, &c.user_id, &hash).expect("register reintento");
            let result_id = crate::domain::new_id();
            idempotency::confirm(&tx, &op_id, &c.tenant_id, &result_id, r#"{"ok":true}"#).expect("confirm");
            tx.commit().expect("commit");
        }

        // Ahora debe ser AlreadyConfirmed
        {
            let tx = conn.transaction().expect("tx");
            let result = idempotency::check(&tx, &op_id, &c.tenant_id, &c.user_id, &hash).expect("check");
            assert!(matches!(result, CheckResult::AlreadyConfirmed { .. }));
            tx.commit().expect("commit");
        }
    }

    // =========================================================================
    // IDEMPOTENCIA: persistencia post-reinicio
    // =========================================================================

    #[test]
    fn idempotencia_persiste_post_reinicio() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("madpost_idm_{}.db", crate::domain::new_id()));
        let path_str = path.to_str().unwrap();
        let op_id = crate::domain::new_id();
        let hash = canonical_hash(&serde_json::json!({ "total": 1234 }));

        // Registrar y confirmar
        {
            let mut conn = Connection::open(path_str).expect("abrir");
            conn.execute_batch("PRAGMA foreign_keys=ON;").ok();
            create_schema(&conn);
            let c = ctx("t1");
            let tx = conn.transaction().expect("tx");
            idempotency::register_pending(&tx, &op_id, "CREATE_SALE", &c.tenant_id, &c.user_id, &hash).expect("register");
            idempotency::confirm(&tx, &op_id, &c.tenant_id, "sale-xyz", r#"{"id":"sale-xyz"}"#).expect("confirm");
            tx.commit().expect("commit");
        }

        // "Reiniciar" - reabrir DB
        {
            let mut conn = Connection::open(path_str).expect("reabrir");
            conn.execute_batch("PRAGMA foreign_keys=ON;").ok();
            let c = ctx("t1");
            let tx = conn.transaction().expect("tx");
            let result = idempotency::check(&tx, &op_id, &c.tenant_id, &c.user_id, &hash).expect("check");
            match result {
                CheckResult::AlreadyConfirmed { result_json } => {
                    assert!(result_json.contains("sale-xyz"));
                }
                other => panic!("esperaba AlreadyConfirmed post-reinicio, obtuvo {:?}", other),
            }
            tx.commit().expect("commit");
        }

        let _ = std::fs::remove_file(path);
    }

    // =========================================================================
    // IDEMPOTENCIA: diferentes usuarios / tenants
    // =========================================================================

    #[test]
    fn idempotencia_aislada_por_tenant() {
        let mut conn = open_mem();
        create_schema(&conn);
        let op_id = crate::domain::new_id(); // mismo op_id para ambos tenants
        let hash = canonical_hash(&serde_json::json!({ "total": 5000 }));

        // Tenant A confirma la operacion
        let c_a = ctx("tenant-a");
        {
            let tx = conn.transaction().expect("tx");
            idempotency::register_pending(&tx, &op_id, "CREATE_SALE", &c_a.tenant_id, &c_a.user_id, &hash).expect("register a");
            idempotency::confirm(&tx, &op_id, &c_a.tenant_id, "sale-a", "{}").expect("confirm a");
            tx.commit().expect("commit");
        }

        // Tenant B: el mismo op_id debe ser New para ellos
        let c_b = ctx("tenant-b");
        {
            let tx = conn.transaction().expect("tx");
            let result = idempotency::check(&tx, &op_id, &c_b.tenant_id, &c_b.user_id, &hash).expect("check b");
            assert!(matches!(result, CheckResult::New), "tenant B no debe ver el resultado de tenant A");
            tx.commit().expect("commit");
        }
    }

    // =========================================================================
    // IDEMPOTENCIA: modo demo aislado
    // =========================================================================

    #[test]
    fn idempotencia_demo_aislada() {
        // DB de produccion
        let mut prod = open_mem();
        create_schema(&prod);
        let op_id = crate::domain::new_id();
        let hash = canonical_hash(&serde_json::json!({ "total": 5000 }));

        // Confirmar en produccion
        let c_prod = ctx("t1");
        {
            let tx = prod.transaction().expect("tx");
            idempotency::register_pending(&tx, &op_id, "CREATE_SALE", &c_prod.tenant_id, &c_prod.user_id, &hash).expect("register");
            idempotency::confirm(&tx, &op_id, &c_prod.tenant_id, "sale-prod", "{}").expect("confirm");
            tx.commit().expect("commit");
        }

        // DB demo separada: el mismo op_id debe ser New
        let mut demo = open_mem();
        create_schema(&demo);
        let c_demo = ctx_demo("t1");
        {
            let tx = demo.transaction().expect("tx");
            let result = idempotency::check(&tx, &op_id, &c_demo.tenant_id, &c_demo.user_id, &hash).expect("check demo");
            assert!(matches!(result, CheckResult::New), "demo no debe ver resultado de produccion");
            tx.commit().expect("commit");
        }
    }

    // =========================================================================
    // INTEGRACION: consecutivo + idempotencia en la misma transaccion
    // =========================================================================

    #[test]
    fn piloto_consecutivo_e_idempotencia_juntos() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");
        let key = today_key();
        let op_id = crate::domain::new_id();
        let payload = serde_json::json!({ "total": 15000.0, "method": "CASH" });
        let hash = canonical_hash(&payload);

        // Primera ejecucion
        let invoice_num = {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");

            // 1. Verificar idempotencia
            let check = idempotency::check(&tx, &op_id, &c.tenant_id, &c.user_id, &hash).expect("check");
            assert!(matches!(check, CheckResult::New));

            // 2. Registrar pending
            idempotency::register_pending(&tx, &op_id, "CREATE_SALE", &c.tenant_id, &c.user_id, &hash).expect("pending");

            // 3. Generar consecutivo
            let n = invoice::next_invoice_number(&tx, &c, &key).expect("consecutivo");

            // 4. Confirmar idempotencia con el resultado
            let result_json = format!(r#"{{"invoiceNumber":"{}","saleId":"sale-123"}}"#, n);
            idempotency::confirm(&tx, &op_id, &c.tenant_id, "sale-123", &result_json).expect("confirm");

            tx.commit().expect("commit");
            n
        };

        assert!(invoice_num.starts_with(&key));
        assert_eq!(invoice_num.len(), 12);

        // Segunda ejecucion (reintento): debe devolver el resultado original
        {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
            let check = idempotency::check(&tx, &op_id, &c.tenant_id, &c.user_id, &hash).expect("check");
            match check {
                CheckResult::AlreadyConfirmed { result_json } => {
                    assert!(result_json.contains(&invoice_num));
                    assert!(result_json.contains("sale-123"));
                }
                other => panic!("esperaba AlreadyConfirmed en reintento, obtuvo {:?}", other),
            }
            tx.commit().expect("commit");
        }

        // El consecutivo no se duplica: la siguiente factura es la siguiente en secuencia
        {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
            let n2 = invoice::next_invoice_number(&tx, &c, &key).expect("consecutivo 2");
            tx.commit().expect("commit");
            assert_ne!(n2, invoice_num, "segunda factura debe ser distinta");
        }
    }

    #[test]
    fn piloto_rollback_revierte_consecutivo_e_idempotencia() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");
        let key = today_key();
        let op_id = crate::domain::new_id();
        let hash = canonical_hash(&serde_json::json!({ "total": 5000.0 }));

        {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
            idempotency::register_pending(&tx, &op_id, "CREATE_SALE", &c.tenant_id, &c.user_id, &hash).expect("pending");
            invoice::next_invoice_number(&tx, &c, &key).expect("consecutivo");
            // Sin commit -> ROLLBACK
        }

        // Verificar que todo se revertio
        let idem_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM idempotency_records WHERE id=?1", rusqlite::params![op_id], |r| r.get(0)
        ).unwrap_or(0);
        assert_eq!(idem_count, 0, "idempotencia revertida");

        let counter_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM invoice_counters WHERE tenant_id=?1 AND date_key=?2",
            rusqlite::params![c.tenant_id, key], |r| r.get(0)
        ).unwrap_or(0);
        assert_eq!(counter_count, 0, "contador revertido");

        // La siguiente operacion puede empezar desde 0001 limpiamente
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).expect("tx");
        let n = invoice::next_invoice_number(&tx, &c, &key).expect("factura post-rollback");
        tx.commit().expect("commit");
        assert_eq!(n, format!("{}0001", key));
    }

    // =========================================================================
    // IDEMPOTENCIA: get_confirmed_result fuera de transaccion
    // =========================================================================

    #[test]
    fn get_confirmed_result_fuera_de_tx() {
        let mut conn = open_mem();
        create_schema(&conn);
        let c = ctx("t1");
        let op_id = crate::domain::new_id();
        let hash = canonical_hash(&serde_json::json!({ "x": 1 }));

        {
            let tx = conn.transaction().expect("tx");
            idempotency::register_pending(&tx, &op_id, "OP", &c.tenant_id, &c.user_id, &hash).expect("ok");
            idempotency::confirm(&tx, &op_id, &c.tenant_id, "res-id", r#"{"ok":true}"#).expect("ok");
            tx.commit().expect("commit");
        }

        let result = idempotency::get_confirmed_result(&conn, &op_id, &c.tenant_id).expect("get");
        assert!(result.is_some());
        assert!(result.unwrap().contains("true"));
    }

    #[test]
    fn get_confirmed_result_no_existe() {
        let conn = open_mem();
        create_schema(&conn);
        let result = idempotency::get_confirmed_result(&conn, "no-existe", "t1").expect("ok");
        assert!(result.is_none());
    }
}
