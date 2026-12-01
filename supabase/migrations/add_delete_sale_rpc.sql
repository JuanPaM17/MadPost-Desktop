-- RPC: delete_sale(p_sale_id UUID)
-- Called by DeleteSyncService to remove a sale and all its children from Supabase.
-- Uses SECURITY DEFINER so it runs with the owner's privileges regardless of RLS.
-- The function is idempotent: deleting a non-existent sale is a no-op.

CREATE OR REPLACE FUNCTION delete_sale(p_sale_id UUID)
RETURNS void
LANGUAGE plpgsql
SECURITY DEFINER
AS $$
BEGIN
    -- Children first to respect FK order (CASCADE would handle this too, but explicit is safer)
    DELETE FROM sale_item_sauces
    WHERE sale_item_id IN (SELECT id FROM sale_items WHERE sale_id = p_sale_id);

    DELETE FROM sale_item_additions
    WHERE sale_item_id IN (SELECT id FROM sale_items WHERE sale_id = p_sale_id);

    DELETE FROM sale_items WHERE sale_id = p_sale_id;

    DELETE FROM sales WHERE id = p_sale_id;
END;
$$;

-- Restrict execution to authenticated users (the service role key satisfies this)
REVOKE ALL ON FUNCTION delete_sale(UUID) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION delete_sale(UUID) TO authenticated;
GRANT EXECUTE ON FUNCTION delete_sale(UUID) TO service_role;
