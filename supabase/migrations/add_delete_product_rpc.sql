-- RPC: elimina un producto y sus hijos directos (product_supplies, product_options).
-- sale_items.product_id y table_order_items.product_id son referencias sin FK constraint -> quedan intactos (datos historicos).
-- La validacion local ya garantiza que no hay mesas abiertas ni combos con este producto antes de llamar este RPC.
-- Usada por DeleteSyncService desde el escritorio (solo SUPERADMIN).
CREATE OR REPLACE FUNCTION delete_product(p_product_id UUID)
RETURNS void
LANGUAGE plpgsql
SECURITY DEFINER
AS $$
BEGIN
    DELETE FROM product_supplies WHERE product_id = p_product_id;
    DELETE FROM product_options  WHERE product_id = p_product_id;
    DELETE FROM discounts        WHERE product_id = p_product_id;
    DELETE FROM products         WHERE id = p_product_id;
END;
$$;

REVOKE ALL ON FUNCTION delete_product(UUID) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION delete_product(UUID) TO service_role;
