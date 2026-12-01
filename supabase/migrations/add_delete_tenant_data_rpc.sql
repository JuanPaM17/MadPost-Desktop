-- RPC: elimina todos los datos de un negocio en orden FK correcto (hijos antes que padres).
-- Solo borra las tablas del whitelist de sincronizacion. NO borra tenants ni licenses.
-- Usada exclusivamente por el reset de nube desde el escritorio (solo SUPERADMIN).
-- v2: orden mas defensivo, cubre registros con tenant_id indirecto (via JOIN).
CREATE OR REPLACE FUNCTION delete_tenant_data(p_tenant_id uuid)
RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
  -- 1. Romper FK circular: table_order_items.table_order_client_id -> table_order_clients
  UPDATE table_order_items
    SET table_order_client_id = NULL
    WHERE table_order_id IN (
      SELECT id FROM table_orders WHERE tenant_id = p_tenant_id
    );

  -- 2. Romper FK auto-referencial: table_order_items.combo_table_order_item_id -> table_order_items
  UPDATE table_order_items
    SET combo_table_order_item_id = NULL
    WHERE table_order_id IN (
      SELECT id FROM table_orders WHERE tenant_id = p_tenant_id
    );

  -- 3. Hoja mas profunda: table_order_item_additions (referencia table_order_items Y additions)
  DELETE FROM table_order_item_additions
    WHERE table_order_item_id IN (
      SELECT id FROM table_order_items
      WHERE table_order_id IN (
        SELECT id FROM table_orders WHERE tenant_id = p_tenant_id
      )
    )
    OR addition_id IN (
      SELECT id FROM additions WHERE tenant_id = p_tenant_id
    );

  -- 3b. table_order_item_sauces
  DELETE FROM table_order_item_sauces
    WHERE table_order_item_id IN (
      SELECT id FROM table_order_items
      WHERE table_order_id IN (
        SELECT id FROM table_orders WHERE tenant_id = p_tenant_id
      )
    );

  -- 4. table_order_items y table_order_clients
  DELETE FROM table_order_items
    WHERE table_order_id IN (
      SELECT id FROM table_orders WHERE tenant_id = p_tenant_id
    );

  DELETE FROM table_order_clients
    WHERE table_order_id IN (
      SELECT id FROM table_orders WHERE tenant_id = p_tenant_id
    );

  -- 5. Hojas de sales
  DELETE FROM sale_item_additions
    WHERE sale_item_id IN (
      SELECT id FROM sale_items
      WHERE sale_id IN (
        SELECT id FROM sales WHERE tenant_id = p_tenant_id
      )
    );

  -- 5b. sale_item_sauces
  DELETE FROM sale_item_sauces
    WHERE sale_item_id IN (
      SELECT id FROM sale_items
      WHERE sale_id IN (
        SELECT id FROM sales WHERE tenant_id = p_tenant_id
      )
    );

  -- sale_item_supplies antes de sale_items (FK sale_item_supplies_sale_item_id_fkey)
  DELETE FROM sale_item_supplies
    WHERE sale_item_id IN (
      SELECT id FROM sale_items
      WHERE sale_id IN (
        SELECT id FROM sales WHERE tenant_id = p_tenant_id
      )
    );

  -- sale_item_supplies con tenant_id directo (huerfanos sin sale_item valido)
  DELETE FROM sale_item_supplies WHERE tenant_id = p_tenant_id;

  DELETE FROM sale_items
    WHERE sale_id IN (
      SELECT id FROM sales WHERE tenant_id = p_tenant_id
    );

  -- 6. Hojas de products/additions/combos
  DELETE FROM combo_items
    WHERE combo_id IN (
      SELECT id FROM combos WHERE tenant_id = p_tenant_id
    )
    OR product_id IN (
      SELECT id FROM products WHERE tenant_id = p_tenant_id
    );

  DELETE FROM product_supplies
    WHERE product_id IN (
      SELECT id FROM products WHERE tenant_id = p_tenant_id
    );

  DELETE FROM product_options
    WHERE product_id IN (
      SELECT id FROM products WHERE tenant_id = p_tenant_id
    );

  DELETE FROM discounts
    WHERE tenant_id = p_tenant_id
    OR product_id IN (
      SELECT id FROM products WHERE tenant_id = p_tenant_id
    );


  -- 7. Tablas padre en orden correcto (hijos antes que padres)
  DELETE FROM stock_logs        WHERE tenant_id = p_tenant_id;
  DELETE FROM table_orders      WHERE tenant_id = p_tenant_id;
  DELETE FROM sales             WHERE tenant_id = p_tenant_id;
  DELETE FROM cash_expenses
    WHERE cash_session_id IN (SELECT id FROM cash_sessions WHERE tenant_id = p_tenant_id);
  DELETE FROM cash_sessions     WHERE tenant_id = p_tenant_id;
  DELETE FROM restaurant_tables WHERE tenant_id = p_tenant_id;
  DELETE FROM combos            WHERE tenant_id = p_tenant_id;
  DELETE FROM supplies          WHERE tenant_id = p_tenant_id;
  DELETE FROM sauces            WHERE tenant_id = p_tenant_id;
  DELETE FROM additions         WHERE tenant_id = p_tenant_id;
  DELETE FROM products          WHERE tenant_id = p_tenant_id;
  DELETE FROM categories        WHERE tenant_id = p_tenant_id;
  DELETE FROM delivery_types    WHERE tenant_id = p_tenant_id;
  -- Solo borra usuarios DESKTOP; los WEB son propios del dashboard y no existen en SQLite local
  DELETE FROM users WHERE tenant_id = p_tenant_id AND (origin IS NULL OR origin = 'DESKTOP');
  -- tenants y licenses NO se tocan
END;
$$;
