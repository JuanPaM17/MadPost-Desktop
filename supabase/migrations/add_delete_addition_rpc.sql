-- RPC: delete_addition(p_addition_id UUID)
-- Called by DeleteSyncService to remove an addition from Supabase.
-- sale_item_additions and table_order_item_additions are historical records and
-- are intentionally preserved (addition_name is already denormalized in them).
-- Idempotent: deleting a non-existent addition is a no-op.

CREATE OR REPLACE FUNCTION delete_addition(p_addition_id UUID)
RETURNS void
LANGUAGE plpgsql
SECURITY DEFINER
AS $$
BEGIN
    DELETE FROM additions WHERE id = p_addition_id;
END;
$$;

REVOKE ALL ON FUNCTION delete_addition(UUID) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION delete_addition(UUID) TO authenticated;
GRANT EXECUTE ON FUNCTION delete_addition(UUID) TO service_role;
