-- RPC: elimina un combo y sus combo_items del catalogo.
-- table_order_items.combo_id y sale_items.combo_id son referencias sin FK constraint -> quedan intactos (datos historicos).
-- Usada por DeleteSyncService desde el escritorio (solo SUPERADMIN).
CREATE OR REPLACE FUNCTION delete_combo(p_combo_id UUID)
RETURNS void
LANGUAGE plpgsql
SECURITY DEFINER
AS $$
BEGIN
    DELETE FROM combo_items WHERE combo_id = p_combo_id;
    DELETE FROM combos WHERE id = p_combo_id;
END;
$$;

REVOKE ALL ON FUNCTION delete_combo(UUID) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION delete_combo(UUID) TO service_role;
