use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
    Extension, Json, Router,
};
use rusqlite::OptionalExtension;
use serde::Deserialize;
use serde_json::Value;

use super::{broadcast, ApiContext, AuthUser};
use crate::domain::authorization::{has_permission, PERM_POS_USE, PERM_HISTORY_VIEW};

pub fn router() -> Router<ApiContext> {
    Router::new()
        .route("/api/v1/sales", get(list_sales).post(create_sale))
        .route("/api/v1/sales/{id}", get(get_sale))
}

// ---------------------------------------------------------------------------
// Tipos
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct ListSalesQuery {
    /// attended = ventas creadas por mi (user_id)
    /// collected = ventas cobradas por mi (collected_by_user_id)
    /// all = todas (solo admins/managers — SELLER lo ignora y ve attended)
    filter: Option<String>,
}

#[derive(Deserialize)]
struct CreateSaleBody {
    #[serde(rename = "paymentMethod")]
    payment_method: Option<String>,
    total: f64,
    #[serde(rename = "cashGiven")]
    cash_given: Option<f64>,
    #[serde(rename = "cashAmount")]
    cash_amount: Option<f64>,
    #[serde(rename = "cardAmount")]
    card_amount: Option<f64>,
    #[serde(rename = "deliveryTypeId")]
    delivery_type_id: Option<String>,
    #[serde(rename = "isDelivery")]
    is_delivery: Option<bool>,
    #[serde(rename = "deliveryFee")]
    delivery_fee: Option<f64>,
    notes: Option<String>,
    #[serde(rename = "clientName")]
    client_name: Option<String>,
    items: Vec<SaleItemInput>,
}

#[derive(Deserialize)]
struct SaleItemInput {
    #[serde(rename = "productId")]
    product_id: Option<String>,
    #[serde(rename = "productName")]
    product_name: String,
    quantity: f64,
    #[serde(rename = "unitPrice")]
    unit_price: f64,
    subtotal: f64,
    #[serde(rename = "selectedOption")]
    selected_option: Option<String>,
    notes: Option<String>,
    #[serde(rename = "categoryName")]
    category_name: Option<String>,
    #[serde(rename = "comboId")]
    combo_id: Option<String>,
    #[serde(rename = "comboSaleItemId")]
    combo_sale_item_id: Option<String>,
    additions: Option<Vec<SaleAdditionInput>>,
    sauces: Option<Vec<SaleSauceInput>>,
}

#[derive(Deserialize)]
struct SaleAdditionInput {
    #[serde(rename = "additionId")]
    addition_id: Option<String>,
    #[serde(rename = "additionName")]
    addition_name: String,
    price: f64,
    quantity: f64,
}

#[derive(Deserialize)]
struct SaleSauceInput {
    #[serde(rename = "sauceId")]
    sauce_id: Option<String>,
    #[serde(rename = "sauceName")]
    sauce_name: String,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn open_db(db_path: &str) -> Result<rusqlite::Connection, String> {
    crate::db::open(db_path)
}

fn new_uuid() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    static C: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
    let c = C.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // Construir 16 bytes: 8 del timestamp, 8 del contador
    let hi = t;
    let lo = c;
    // Aplicar version 4 (bits 12-15 del byte 6 = 0100) y variante RFC 4122 (bits 6-7 del byte 8 = 10)
    let b6 = (((hi >> 8) & 0x0fff) | 0x4000) as u16;
    let b8 = (((lo >> 48) & 0x3fff) | 0x8000) as u16;
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:04x}{:08x}",
        (hi >> 32) as u32,
        (hi >> 16) as u16,
        b6,
        b8,
        (lo >> 32) as u16,
        lo as u32,
    )
}

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn err500(msg: impl Into<String>) -> (StatusCode, Json<Value>) {
    (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": msg.into() })))
}

fn err409(msg: impl Into<String>) -> (StatusCode, Json<Value>) {
    (StatusCode::CONFLICT, Json(serde_json::json!({ "error": msg.into() })))
}


// ---------------------------------------------------------------------------
// POST /api/v1/sales
// ---------------------------------------------------------------------------

async fn create_sale(
    State(context): State<ApiContext>,
    Extension(user): Extension<AuthUser>,
    Json(body): Json<CreateSaleBody>,
) -> impl IntoResponse {
    if user.is_web_session && !has_permission(&user.permissions, PERM_POS_USE) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({ "error": "Sin permiso: pos.use requerido." }))).into_response();
    }
    let tenant_id = user.tenant_id.clone();
    let user_id = user.user_id.clone();
    let user_name = user.display_name.clone();
    let ctx = context.clone();
    let db_path = context.db_path.clone();

    let result = tokio::task::spawn_blocking(move || -> Result<Value, (StatusCode, Json<Value>)> {
        let mut conn = open_db(&db_path).map_err(|e| err500(e))?;

        // Leer datos que no requieren transaccion antes de abrirla
        let session_id: String = conn.query_row(
            "SELECT id FROM cash_sessions WHERE tenant_id=?1 AND status='OPEN' ORDER BY opened_at DESC LIMIT 1",
            rusqlite::params![tenant_id],
            |r| r.get(0),
        ).optional().map_err(|e| err500(e.to_string()))?
            .ok_or_else(|| err409("No hay caja abierta."))?;

        let (delivery_type_name, delivery_price) = if let Some(dtid) = body.delivery_type_id.as_deref().filter(|s| !s.is_empty()) {
            let row = conn.query_row(
                "SELECT name, price FROM delivery_types WHERE id=?1",
                rusqlite::params![dtid],
                |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, f64>(1)?)),
            ).optional().map_err(|e| err500(e.to_string()))?;
            match row {
                Some((name, price)) => (name, price),
                None => (None, 0.0),
            }
        } else if body.is_delivery.unwrap_or(false) {
            (None, body.delivery_fee.unwrap_or(0.0))
        } else {
            (None, 0.0)
        };

        let is_delivery = delivery_type_name.is_some() || body.is_delivery.unwrap_or(false);
        let payment_method = body.payment_method.as_deref().unwrap_or("CASH");
        let payment_method_db = if payment_method == "SPLIT" { "CASH" } else { payment_method };
        let cash_given = body.cash_given.unwrap_or(0.0);
        let cash_amount = body.cash_amount.unwrap_or(if payment_method_db == "CASH" { body.total } else { 0.0 });
        let card_amount = body.card_amount.unwrap_or(if payment_method_db == "CARD" { body.total } else { 0.0 });
        let change_given = (cash_given - cash_amount).max(0.0);

        let now = now_iso();
        let sale_id = new_uuid();

        // OpContext minimo para domain::invoice (is_demo=false en web real)
        let op_ctx = crate::domain::context::OpContext {
            tenant_id: tenant_id.clone(),
            db_path: db_path.clone(),
            user_id: user_id.clone(),
            user_name: user_name.clone(),
            is_demo: false,
        };

        // Transaccion Immediate — garantiza numero de factura atomico y unico
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| err500(e.to_string()))?;

        let date_key = crate::domain::invoice::date_key_from_iso(&now);
        let invoice_number = crate::domain::invoice::next_invoice_number(&tx, &op_ctx, &date_key)
            .map_err(|e| err500(e.to_string()))?;

        // sync_queue helper (opera sobre &tx)
        let sq = |tx: &rusqlite::Transaction, table: &str, record_id: &str, action: &str, payload: serde_json::Value| -> Result<(), String> {
            tx.execute(
                "INSERT INTO sync_queue(table_name,record_id,action,payload_json,created_at,retry_count) VALUES(?1,?2,?3,?4,?5,0)",
                rusqlite::params![table, record_id, action, payload.to_string(), now],
            ).map_err(|e| e.to_string())?;
            Ok(())
        };

        // stock helper: descuenta producto + insumos (opera sobre &tx)
        let deduct_product = |tx: &rusqlite::Transaction, product_id: &str, product_name: &str, qty: f64, sale_item_id: &str| -> Result<(), String> {
            let stock_row: Option<f64> = tx.query_row(
                "SELECT stock FROM products WHERE id=?1 AND stock IS NOT NULL",
                rusqlite::params![product_id], |r| r.get(0),
            ).optional().map_err(|e| e.to_string())?.flatten();
            if let Some(before) = stock_row {
                let after = before - qty;
                tx.execute("UPDATE products SET stock=stock-?1 WHERE id=?2 AND stock IS NOT NULL", rusqlite::params![qty, product_id]).map_err(|e| e.to_string())?;
                let log_id = new_uuid();
                tx.execute(
                    "INSERT INTO stock_logs(id,tenant_id,user_id,user_name,item_type,item_id,item_name,delta,stock_before,stock_after,created_at) VALUES(?1,?2,?3,?4,'PRODUCT',?5,?6,?7,?8,?9,?10)",
                    rusqlite::params![log_id, tenant_id, user_id, user_name, product_id, format!("{product_name} [Factura {invoice_number}]"), -qty, before, after, now],
                ).map_err(|e| e.to_string())?;
                sq(tx, "stock_logs", &log_id, "INSERT", serde_json::json!({"id":log_id,"tenant_id":tenant_id,"user_id":user_id,"user_name":user_name,"item_type":"PRODUCT","item_id":product_id,"item_name":format!("{product_name} [Factura {invoice_number}]"),"delta":-qty,"stock_before":before,"stock_after":after,"created_at":now,"reason":null}))?;
                sq(tx, "products", product_id, "UPDATE", serde_json::json!({"id":product_id,"stock":after,"updated_at":now}))?;
            }
            let mut stmt = tx.prepare("SELECT ps.supply_id, s.name, ps.quantity_per_sale FROM product_supplies ps JOIN supplies s ON s.id=ps.supply_id WHERE ps.product_id=?1 AND ps.deduct_mode='always'").map_err(|e| e.to_string())?;
            let supply_rows: Vec<(String, String, f64)> = stmt.query_map(rusqlite::params![product_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(|e| e.to_string())?.filter_map(|r| r.ok()).collect();
            for (supply_id, supply_name, qps) in supply_rows {
                let to_deduct = qps * qty;
                let sbefore: f64 = tx.query_row("SELECT COALESCE(stock,0) FROM supplies WHERE id=?1", rusqlite::params![supply_id], |r| r.get(0)).map_err(|e| e.to_string())?;
                let safter = sbefore - to_deduct;
                tx.execute("UPDATE supplies SET stock=stock-?1,updated_at=?2 WHERE id=?3", rusqlite::params![to_deduct, now, supply_id]).map_err(|e| e.to_string())?;
                let log_id = new_uuid();
                let log_name = format!("{supply_name} ({product_name}) [Factura {invoice_number}]");
                tx.execute(
                    "INSERT INTO stock_logs(id,tenant_id,user_id,user_name,item_type,item_id,item_name,delta,stock_before,stock_after,created_at) VALUES(?1,?2,?3,?4,'SUPPLY',?5,?6,?7,?8,?9,?10)",
                    rusqlite::params![log_id, tenant_id, user_id, user_name, supply_id, log_name, -to_deduct, sbefore, safter, now],
                ).map_err(|e| e.to_string())?;
                sq(tx, "stock_logs", &log_id, "INSERT", serde_json::json!({"id":log_id,"tenant_id":tenant_id,"user_id":user_id,"user_name":user_name,"item_type":"SUPPLY","item_id":supply_id,"item_name":log_name,"delta":-to_deduct,"stock_before":sbefore,"stock_after":safter,"created_at":now,"reason":null}))?;
                sq(tx, "supplies", &supply_id, "UPDATE", serde_json::json!({"id":supply_id,"stock":safter,"updated_at":now}))?;
                let sis_id = new_uuid();
                tx.execute("INSERT INTO sale_item_supplies(id,tenant_id,sale_item_id,supply_id,supply_name,deducted,quantity_deducted,skipped_reason,created_at) VALUES(?1,?2,?3,?4,?5,1,?6,NULL,?7)", rusqlite::params![sis_id, tenant_id, sale_item_id, supply_id, supply_name, to_deduct, now]).map_err(|e| e.to_string())?;
                sq(tx, "sale_item_supplies", &sis_id, "INSERT", serde_json::json!({"id":sis_id,"tenant_id":tenant_id,"sale_item_id":sale_item_id,"supply_id":supply_id,"supply_name":supply_name,"deducted":true,"quantity_deducted":to_deduct,"skipped_reason":null,"created_at":now}))?;
            }
            Ok(())
        };

        tx.execute(
            "INSERT INTO sales(id,tenant_id,user_id,cash_session_id,total,payment_method,cash_given,change_given,invoice_number,notes,created_at,is_delivery,table_order_id,cash_amount,card_amount,delivery_price,client_name,collected_by_user_id,collected_by_display_name,delivery_type_id,delivery_type_name,subtotal) \
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,NULL,?13,?14,?15,?16,?17,?18,?19,?20,?21)",
            rusqlite::params![
                sale_id, tenant_id, user_id, session_id,
                body.total, payment_method_db,
                cash_given, change_given, invoice_number,
                body.notes.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty()),
                now, if is_delivery { 1 } else { 0 },
                cash_amount, card_amount, delivery_price,
                body.client_name.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty()),
                user_id, user_name,
                body.delivery_type_id.as_deref().filter(|s| !s.is_empty()),
                delivery_type_name,
                body.total,
            ],
        ).map_err(|e| err500(e.to_string()))?;

        sq(&tx, "sales", &sale_id, "INSERT", serde_json::json!({
            "id":sale_id,"tenant_id":tenant_id,"user_id":user_id,"cash_session_id":session_id,
            "total":body.total,"payment_method":payment_method_db,
            "cash_given":cash_given,"change_given":change_given,"invoice_number":invoice_number,
            "notes":body.notes,"created_at":now,"is_delivery":if is_delivery{1}else{0},"table_order_id":null,
            "cash_amount":cash_amount,"card_amount":card_amount,"delivery_price":delivery_price,
            "client_name":body.client_name,"collected_by_user_id":user_id,"collected_by_display_name":user_name,
            "delivery_type_id":body.delivery_type_id,"delivery_type_name":delivery_type_name,"subtotal":body.total
        })).map_err(|e| err500(e))?;

        let mut item_count = 0_f64;
        for item in &body.items {
            let item_id = new_uuid();
            tx.execute(
                "INSERT INTO sale_items(id,sale_id,product_id,product_name,quantity,unit_price,subtotal,notes,selected_option,combo_id,combo_sale_item_id,original_unit_price,category_name) \
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
                rusqlite::params![
                    item_id, sale_id, item.product_id, item.product_name,
                    item.quantity, item.unit_price, item.subtotal,
                    item.notes.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty()),
                    item.selected_option, item.combo_id, item.combo_sale_item_id,
                    item.unit_price, item.category_name,
                ],
            ).map_err(|e| err500(e.to_string()))?;
            sq(&tx, "sale_items", &item_id, "INSERT", serde_json::json!({
                "id":item_id,"sale_id":sale_id,"product_id":item.product_id,"product_name":item.product_name,
                "quantity":item.quantity,"unit_price":item.unit_price,"subtotal":item.subtotal,
                "notes":item.notes,"selected_option":item.selected_option,
                "combo_id":item.combo_id,"combo_sale_item_id":item.combo_sale_item_id,
                "original_unit_price":item.unit_price,"category_name":item.category_name
            })).map_err(|e| err500(e))?;

            item_count += item.quantity;

            if item.combo_sale_item_id.is_none() {
                if let Some(pid) = item.product_id.as_deref().filter(|s| !s.is_empty()) {
                    deduct_product(&tx, pid, &item.product_name, item.quantity, &item_id).map_err(|e| err500(e))?;
                }
            }

            for add in item.additions.as_deref().unwrap_or(&[]) {
                if add.quantity <= 0.0 { continue; }
                let aid = new_uuid();
                tx.execute(
                    "INSERT INTO sale_item_additions(id,sale_item_id,addition_id,addition_name,price,quantity) VALUES(?1,?2,?3,?4,?5,?6)",
                    rusqlite::params![aid, item_id, add.addition_id, add.addition_name, add.price, add.quantity],
                ).map_err(|e| err500(e.to_string()))?;
                sq(&tx, "sale_item_additions", &aid, "INSERT", serde_json::json!({"id":aid,"sale_item_id":item_id,"addition_id":add.addition_id,"addition_name":add.addition_name,"price":add.price,"quantity":add.quantity})).map_err(|e| err500(e))?;
                if let Some(add_id) = add.addition_id.as_deref().filter(|s| !s.is_empty()) {
                    let stock_row: Option<(f64, f64)> = tx.query_row(
                        "SELECT COALESCE(quantity_per_sale,1), stock FROM additions WHERE id=?1 AND stock IS NOT NULL",
                        rusqlite::params![add_id], |r| Ok((r.get(0)?, r.get(1)?)),
                    ).optional().map_err(|e| err500(e.to_string()))?;
                    if let Some((qps, before)) = stock_row {
                        let to_deduct = qps * add.quantity * item.quantity;
                        let after = before - to_deduct;
                        tx.execute("UPDATE additions SET stock=stock-?1 WHERE id=?2 AND stock IS NOT NULL", rusqlite::params![to_deduct, add_id]).map_err(|e| err500(e.to_string()))?;
                        let log_id = new_uuid();
                        tx.execute("INSERT INTO stock_logs(id,tenant_id,user_id,user_name,item_type,item_id,item_name,delta,stock_before,stock_after,created_at) VALUES(?1,?2,?3,?4,'ADDITION',?5,?6,?7,?8,?9,?10)",
                            rusqlite::params![log_id, tenant_id, user_id, user_name, add_id, format!("{} [Factura {invoice_number}]", add.addition_name), -to_deduct, before, after, now]).map_err(|e| err500(e.to_string()))?;
                        sq(&tx, "stock_logs", &log_id, "INSERT", serde_json::json!({"id":log_id,"tenant_id":tenant_id,"user_id":user_id,"user_name":user_name,"item_type":"ADDITION","item_id":add_id,"item_name":format!("{} [Factura {invoice_number}]", add.addition_name),"delta":-to_deduct,"stock_before":before,"stock_after":after,"created_at":now,"reason":null})).map_err(|e| err500(e))?;
                    }
                }
            }
            for sauce in item.sauces.as_deref().unwrap_or(&[]) {
                let sid = new_uuid();
                tx.execute(
                    "INSERT INTO sale_item_sauces(id,sale_item_id,sauce_id,sauce_name) VALUES(?1,?2,?3,?4)",
                    rusqlite::params![sid, item_id, sauce.sauce_id, sauce.sauce_name],
                ).map_err(|e| err500(e.to_string()))?;
                sq(&tx, "sale_item_sauces", &sid, "INSERT", serde_json::json!({"id":sid,"sale_item_id":item_id,"sauce_id":sauce.sauce_id,"sauce_name":sauce.sauce_name})).map_err(|e| err500(e))?;
            }
        }

        // Auditoría CREAR_VENTA
        let audit_id = new_uuid();
        let origin = if is_delivery { "Domicilio" } else { "POS" };
        let audit_detail = format!("Factura #{invoice_number} | {origin} | {} producto(s) | Total: ${} | Pago: {}", item_count as i64, body.total, payment_method);
        tx.execute(
            "INSERT INTO audit_log(id,tenant_id,user_id,user_name,action,entity_type,entity_id,details,created_at) VALUES(?1,?2,?3,?4,'CREAR_VENTA','VENTA',?5,?6,?7)",
            rusqlite::params![audit_id, tenant_id, user_id, user_name, sale_id, audit_detail, now],
        ).map_err(|e| err500(e.to_string()))?;

        for (sort_order, item) in body.items.iter().enumerate() {
            let adds: Vec<String> = item.additions.as_deref().unwrap_or(&[]).iter()
                .filter(|a| a.quantity > 0.0)
                .map(|a| format!("{}x {}", a.quantity as i64, a.addition_name))
                .collect();
            let sauces_names: Vec<String> = item.sauces.as_deref().unwrap_or(&[]).iter()
                .map(|s| s.sauce_name.clone())
                .collect();
            let note = serde_json::json!({
                "opt": item.selected_option,
                "adds": adds,
                "sauces": sauces_names,
                "clientNote": item.notes.as_deref().filter(|s| !s.is_empty()),
            }).to_string();
            tx.execute(
                "INSERT INTO audit_log_items(id,audit_id,sort_order,label,quantity,unit_price,subtotal,note) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                rusqlite::params![new_uuid(), audit_id, sort_order as i64, item.product_name, item.quantity, item.unit_price, item.subtotal, note],
            ).map_err(|e| err500(e.to_string()))?;
        }

        tx.commit().map_err(|e| err500(e.to_string()))?;

        broadcast(&ctx, serde_json::json!({ "type": "SALE_CREATED", "tableId": null, "orderId": null, "saleId": sale_id }));

        Ok(serde_json::json!({ "id": sale_id, "invoiceNumber": invoice_number, "changeGiven": change_given }))
    }).await;

    match result {
        Ok(Ok(v)) => (StatusCode::CREATED, Json(v)).into_response(),
        Ok(Err(e)) => e.into_response(),
        Err(_) => err500("Error interno.").into_response(),
    }
}

// ---------------------------------------------------------------------------
// GET /api/v1/sales
// ---------------------------------------------------------------------------

async fn list_sales(
    State(context): State<ApiContext>,
    Extension(user): Extension<AuthUser>,
    Query(query): Query<ListSalesQuery>,
) -> impl IntoResponse {
    if user.is_web_session && !has_permission(&user.permissions, PERM_HISTORY_VIEW) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({ "error": "Sin permiso: history.view requerido." }))).into_response();
    }
    let tenant_id = user.tenant_id.clone();
    let user_id = user.user_id.clone();
    let role = user.role.clone();
    let db_path = context.db_path.clone();
    let filter = query.filter.as_deref().unwrap_or("attended").to_string();

    let result = tokio::task::spawn_blocking(move || -> Result<Value, String> {
        let conn = open_db(&db_path)?;

        // SELLER siempre ve solo sus ventas, el filtro only aplica a otros roles
        let (sql, params): (String, Vec<Box<dyn rusqlite::ToSql>>) = if role == "SELLER" || filter == "attended" {
            (
                "SELECT s.id, s.invoice_number, s.total, s.payment_method, s.created_at, s.is_delivery, \
                 s.client_name, COALESCE(u.display_name, u.username) AS user_display_name, \
                 s.collected_by_display_name, s.delivery_type_name \
                 FROM sales s LEFT JOIN users u ON u.id=s.user_id \
                 WHERE s.tenant_id=?1 AND s.user_id=?2 ORDER BY s.created_at DESC".to_string(),
                vec![Box::new(tenant_id), Box::new(user_id)],
            )
        } else if filter == "collected" {
            (
                "SELECT s.id, s.invoice_number, s.total, s.payment_method, s.created_at, s.is_delivery, \
                 s.client_name, COALESCE(u.display_name, u.username) AS user_display_name, \
                 s.collected_by_display_name, s.delivery_type_name \
                 FROM sales s LEFT JOIN users u ON u.id=s.user_id \
                 WHERE s.tenant_id=?1 AND s.collected_by_user_id=?2 ORDER BY s.created_at DESC".to_string(),
                vec![Box::new(tenant_id), Box::new(user_id)],
            )
        } else {
            // all — cualquier rol no SELLER puede ver todo
            (
                "SELECT s.id, s.invoice_number, s.total, s.payment_method, s.created_at, s.is_delivery, \
                 s.client_name, COALESCE(u.display_name, u.username) AS user_display_name, \
                 s.collected_by_display_name, s.delivery_type_name \
                 FROM sales s LEFT JOIN users u ON u.id=s.user_id \
                 WHERE s.tenant_id=?1 ORDER BY s.created_at DESC".to_string(),
                vec![Box::new(tenant_id)],
            )
        };

        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows: Result<Vec<Value>, _> = stmt.query_map(rusqlite::params_from_iter(params.iter()), |r| {
            Ok(serde_json::json!({
                "id":                     r.get::<_, String>(0)?,
                "invoiceNumber":          r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                "total":                  r.get::<_, f64>(2)?,
                "paymentMethod":          r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                "createdAt":              r.get::<_, String>(4)?,
                "isDelivery":             r.get::<_, i64>(5)? != 0,
                "clientName":             r.get::<_, Option<String>>(6)?.unwrap_or_default(),
                "userDisplayName":        r.get::<_, Option<String>>(7)?.unwrap_or_default(),
                "collectedByDisplayName": r.get::<_, Option<String>>(8)?.unwrap_or_default(),
                "deliveryTypeName":       r.get::<_, Option<String>>(9)?.unwrap_or_default(),
            }))
        }).map_err(|e| e.to_string())?.map(|r| r.map_err(|e| e.to_string())).collect();

        Ok(Value::Array(rows?))
    }).await;

    match result {
        Ok(Ok(v)) => (StatusCode::OK, Json(v)).into_response(),
        Ok(Err(e)) => err500(e).into_response(),
        Err(_) => err500("Error interno.").into_response(),
    }
}

// ---------------------------------------------------------------------------
// GET /api/v1/sales/{id}
// ---------------------------------------------------------------------------

async fn get_sale(
    State(context): State<ApiContext>,
    Extension(user): Extension<AuthUser>,
    Path(sale_id): Path<String>,
) -> impl IntoResponse {
    if user.is_web_session && !has_permission(&user.permissions, PERM_HISTORY_VIEW) {
        return (StatusCode::FORBIDDEN, Json(serde_json::json!({ "error": "Sin permiso: history.view requerido." }))).into_response();
    }
    let tenant_id = user.tenant_id.clone();
    let db_path = context.db_path.clone();

    let result = tokio::task::spawn_blocking(move || -> Result<Option<Value>, String> {
        let conn = open_db(&db_path)?;

        // Cabecera de la venta
        let sale = conn.query_row(
            "SELECT s.id, s.invoice_number, s.total, s.payment_method, s.created_at, s.is_delivery, \
             s.client_name, s.notes, \
             COALESCE(u.display_name, u.username) AS user_display_name, \
             s.collected_by_display_name, \
             cs.session_number, \
             s.cash_given, s.change_given, s.cash_amount, s.card_amount, \
             s.subtotal, s.discount_type, s.discount_value, \
             s.delivery_type_name, s.delivery_price \
             FROM sales s \
             LEFT JOIN users u ON u.id=s.user_id \
             LEFT JOIN cash_sessions cs ON cs.id=s.cash_session_id \
             WHERE s.id=?1 AND s.tenant_id=?2",
            rusqlite::params![sale_id, tenant_id],
            |r| Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, f64>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, Option<String>>(9)?,
                r.get::<_, Option<i64>>(10)?,
                r.get::<_, Option<f64>>(11)?,
                r.get::<_, Option<f64>>(12)?,
                r.get::<_, Option<f64>>(13)?,
                r.get::<_, Option<f64>>(14)?,
                r.get::<_, Option<f64>>(15)?,
                r.get::<_, Option<String>>(16)?,
                r.get::<_, Option<f64>>(17)?,
                r.get::<_, Option<String>>(18)?,
                r.get::<_, Option<f64>>(19)?,
            )),
        ).optional().map_err(|e| e.to_string())?;

        let Some(s) = sale else { return Ok(None); };

        // Items
        let mut stmt = conn.prepare(
            "SELECT id, product_id, product_name, quantity, unit_price, subtotal, notes, \
             selected_option, original_unit_price, combo_id, combo_sale_item_id \
             FROM sale_items WHERE sale_id=?1 ORDER BY rowid ASC"
        ).map_err(|e| e.to_string())?;

        let item_rows: Vec<(String, Option<String>, String, f64, f64, f64, Option<String>, Option<String>, Option<f64>, Option<String>, Option<String>)> = {
            let collected: Result<Vec<_>, _> = stmt.query_map(rusqlite::params![sale_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?,
                    r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?))
            }).map_err(|e| e.to_string())?.map(|r| r.map_err(|e| e.to_string())).collect();
            collected?
        };

        let mut items_json = vec![];
        for item in &item_rows {
            // Adiciones
            let mut astmt = conn.prepare(
                "SELECT addition_name, price, quantity FROM sale_item_additions WHERE sale_item_id=?1"
            ).map_err(|e| e.to_string())?;
            let additions: Vec<Value> = {
                let r: Result<Vec<_>, _> = astmt.query_map(rusqlite::params![item.0], |r| {
                    Ok(serde_json::json!({
                        "additionName": r.get::<_, String>(0)?,
                        "price":        r.get::<_, f64>(1)?,
                        "quantity":     r.get::<_, f64>(2)?,
                    }))
                }).map_err(|e| e.to_string())?.map(|r| r.map_err(|e| e.to_string())).collect();
                r?
            };

            // Salsas
            let mut sstmt = conn.prepare(
                "SELECT sauce_name FROM sale_item_sauces WHERE sale_item_id=?1"
            ).map_err(|e| e.to_string())?;
            let sauces: Vec<Value> = {
                let r: Result<Vec<_>, _> = sstmt.query_map(rusqlite::params![item.0], |r| {
                    Ok(serde_json::json!({ "sauceName": r.get::<_, String>(0)? }))
                }).map_err(|e| e.to_string())?.map(|r| r.map_err(|e| e.to_string())).collect();
                r?
            };

            let mut item_json = serde_json::json!({
                "id":               item.0,
                "productId":        item.1.clone().unwrap_or_default(),
                "productName":      item.2,
                "quantity":         item.3,
                "unitPrice":        item.4,
                "subtotal":         item.5,
                "notes":            item.6.clone().unwrap_or_default(),
                "selectedOption":   item.7.clone().unwrap_or_default(),
                "comboId":          item.9.clone().unwrap_or_default(),
                "comboSaleItemId":  item.10.clone().unwrap_or_default(),
                "additions":        additions,
                "sauces":           sauces,
            });

            // originalUnitPrice solo si difiere del unitPrice (habia descuento)
            if let Some(orig) = item.8 {
                if (orig - item.4).abs() > 0.01 {
                    item_json["originalUnitPrice"] = serde_json::json!(orig);
                }
            }

            items_json.push(item_json);
        }

        // Stock logs de esta venta, identificados por invoice_number en item_name
        let invoice_number = s.1.clone().unwrap_or_default();
        let like_pat = format!("%[Factura {}]%", invoice_number);
        let mut slstmt = conn.prepare(
            "SELECT item_type, item_name, delta, stock_before, stock_after \
             FROM stock_logs \
             WHERE tenant_id=?1 AND item_name LIKE ?2 \
             ORDER BY created_at ASC",
        ).map_err(|e| e.to_string())?;

        let suffix_pat = format!("[Factura {}]", invoice_number);
        let stock_logs: Vec<Value> = {
            let r: Result<Vec<_>, _> = slstmt.query_map(
                rusqlite::params![tenant_id, like_pat],
                |r| Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, f64>(2)?,
                    r.get::<_, Option<f64>>(3)?,
                    r.get::<_, Option<f64>>(4)?,
                )),
            ).map_err(|e| e.to_string())?.map(|r| r.map_err(|e| e.to_string())).collect();
            r?.into_iter().map(|(item_type, item_name, delta, before, after)| {
                // Quitar sufijo "[Factura ...]" del nombre
                let clean_name = item_name
                    .trim_end_matches(&*suffix_pat)
                    .trim()
                    .to_string();
                serde_json::json!({
                    "itemType":   item_type,
                    "itemName":   clean_name,
                    "delta":      delta,
                    "stockBefore": before,
                    "stockAfter":  after,
                })
            }).collect()
        };

        Ok(Some(serde_json::json!({
            "id":                     s.0,
            "invoiceNumber":          invoice_number,
            "total":                  s.2,
            "paymentMethod":          s.3.unwrap_or_default(),
            "createdAt":              s.4,
            "isDelivery":             s.5 != 0,
            "clientName":             s.6.unwrap_or_default(),
            "notes":                  s.7.unwrap_or_default(),
            "userDisplayName":        s.8.unwrap_or_default(),
            "collectedByDisplayName": s.9.unwrap_or_default(),
            "cashSessionNumber":      s.10.unwrap_or(0),
            "cashGiven":              s.11.unwrap_or(0.0),
            "changeGiven":            s.12.unwrap_or(0.0),
            "cashAmount":             s.13.unwrap_or(0.0),
            "cardAmount":             s.14.unwrap_or(0.0),
            "subtotal":               s.15.unwrap_or(s.2),
            "discountType":           s.16.unwrap_or_default(),
            "discountValue":          s.17.unwrap_or(0.0),
            "deliveryTypeName":       s.18.unwrap_or_default(),
            "deliveryPrice":          s.19.unwrap_or(0.0),
            "items":                  items_json,
            "stockLogs":              stock_logs,
        })))
    }).await;

    match result {
        Ok(Ok(Some(v))) => (StatusCode::OK, Json(v)).into_response(),
        Ok(Ok(None)) => (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "Venta no encontrada." }))).into_response(),
        Ok(Err(e)) => err500(e).into_response(),
        Err(_) => err500("Error interno.").into_response(),
    }
}
