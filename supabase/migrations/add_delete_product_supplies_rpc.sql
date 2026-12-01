-- RPC: elimina todos los insumos vinculados a un producto.
-- Se usa cuando el usuario edita los insumos de un producto sin eliminar el producto.
-- Usada por DeleteSyncService desde el escritorio.
CREATE OR REPLACE FUNCTION delete_product_supplies(p_product_id UUID)
RETURNS void
LANGUAGE plpgsql
SECURITY DEFINER
AS $$
BEGIN
    DELETE FROM product_supplies WHERE product_id = p_product_id;
END;
$$;

REVOKE ALL ON FUNCTION delete_product_supplies(UUID) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION delete_product_supplies(UUID) TO service_role;
