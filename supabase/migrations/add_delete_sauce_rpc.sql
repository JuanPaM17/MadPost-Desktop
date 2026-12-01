-- RPC: elimina una salsa del catalogo.
-- sale_item_sauces y table_order_item_sauces no tienen FK a sauces(id), quedan intactos (datos historicos).
-- Usada por DeleteSyncService desde el escritorio (solo SUPERADMIN).
CREATE OR REPLACE FUNCTION delete_sauce(p_sauce_id UUID)
RETURNS void
LANGUAGE plpgsql
SECURITY DEFINER
AS $$
BEGIN
    DELETE FROM sauces WHERE id = p_sauce_id;
END;
$$;

REVOKE ALL ON FUNCTION delete_sauce(UUID) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION delete_sauce(UUID) TO service_role;
