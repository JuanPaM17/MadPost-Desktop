-- RPC: delete_cash_session(p_session_id UUID)
-- Called by DeleteSyncService to remove a cash session and ALL related data from Supabase.
-- Deletes in FK order: deepest children first, session row last.
-- Idempotent: deleting a non-existent session is a no-op.

CREATE OR REPLACE FUNCTION delete_cash_session(p_session_id UUID)
RETURNS void
LANGUAGE plpgsql
SECURITY DEFINER
AS $$
BEGIN
    -- Sale children
    DELETE FROM sale_item_sauces
    WHERE sale_item_id IN (
        SELECT id FROM sale_items WHERE sale_id IN (
            SELECT id FROM sales WHERE cash_session_id = p_session_id
        )
    );

    DELETE FROM sale_item_additions
    WHERE sale_item_id IN (
        SELECT id FROM sale_items WHERE sale_id IN (
            SELECT id FROM sales WHERE cash_session_id = p_session_id
        )
    );

    DELETE FROM sale_item_supplies
    WHERE sale_item_id IN (
        SELECT id FROM sale_items WHERE sale_id IN (
            SELECT id FROM sales WHERE cash_session_id = p_session_id
        )
    );

    -- sale_item_supplies con tenant_id directo (huerfanos)
    DELETE FROM sale_item_supplies
    WHERE tenant_id = (SELECT tenant_id FROM cash_sessions WHERE id = p_session_id)
      AND sale_item_id NOT IN (SELECT id FROM sale_items);

    DELETE FROM sale_items
    WHERE sale_id IN (SELECT id FROM sales WHERE cash_session_id = p_session_id);

    -- stock_logs de todas las facturas de esta caja
    DELETE FROM stock_logs
    WHERE tenant_id = (SELECT tenant_id FROM cash_sessions WHERE id = p_session_id)
      AND (
        item_name LIKE ANY(
          ARRAY(
            SELECT '%[Factura ' || invoice_number || ']%'
            FROM sales WHERE cash_session_id = p_session_id
          )
        )
        OR item_name LIKE ANY(
          ARRAY(
            SELECT '%[Eliminacion venta ' || invoice_number || ']%'
            FROM sales WHERE cash_session_id = p_session_id
          )
        )
        OR item_name LIKE ANY(
          ARRAY(
            SELECT '%[Ajuste retro #' || invoice_number || ']%'
            FROM sales WHERE cash_session_id = p_session_id
          )
        )
      );

    DELETE FROM sales WHERE cash_session_id = p_session_id;

    -- Table order children
    DELETE FROM table_order_item_sauces
    WHERE table_order_item_id IN (
        SELECT id FROM table_order_items WHERE table_order_id IN (
            SELECT id FROM table_orders WHERE cash_session_id = p_session_id
        )
    );

    DELETE FROM table_order_item_additions
    WHERE table_order_item_id IN (
        SELECT id FROM table_order_items WHERE table_order_id IN (
            SELECT id FROM table_orders WHERE cash_session_id = p_session_id
        )
    );

    DELETE FROM table_order_items
    WHERE table_order_id IN (SELECT id FROM table_orders WHERE cash_session_id = p_session_id);

    DELETE FROM table_order_clients
    WHERE table_order_id IN (SELECT id FROM table_orders WHERE cash_session_id = p_session_id);

    -- comandas and comanda_items are local-only tables (not synced to Supabase)

    DELETE FROM table_orders WHERE cash_session_id = p_session_id;

    -- Gastos de caja
    DELETE FROM cash_expenses WHERE cash_session_id = p_session_id;

    -- Session itself
    DELETE FROM cash_sessions WHERE id = p_session_id;
END;
$$;

REVOKE ALL ON FUNCTION delete_cash_session(UUID) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION delete_cash_session(UUID) TO authenticated;
GRANT EXECUTE ON FUNCTION delete_cash_session(UUID) TO service_role;
