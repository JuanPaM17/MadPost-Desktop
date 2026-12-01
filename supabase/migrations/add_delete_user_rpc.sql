-- RPC: delete_user(p_user_id UUID)
-- Called by DeleteSyncService to remove a user from Supabase.
-- Preserves historical data: sales, cash_sessions, table_orders keep their user_id
-- (user_name is already denormalized in audit_log so audit history is retained).
-- recovery_codes is a local-only SQLite table and does not exist in Supabase.
-- recovery_overrides has no FK to users (links by username+tenant_id as text).
--   All overrides for the user are deleted (used and unused) since they have
--   no value once the user no longer exists.
-- Idempotent: deleting a non-existent user is a no-op.

CREATE OR REPLACE FUNCTION delete_user(p_user_id UUID)
RETURNS void
LANGUAGE plpgsql
SECURITY DEFINER
AS $$
DECLARE
    v_username TEXT;
    v_tenant_id TEXT;
BEGIN
    SELECT username, tenant_id INTO v_username, v_tenant_id
    FROM users WHERE id = p_user_id;

    IF v_username IS NOT NULL THEN
        DELETE FROM recovery_overrides
        WHERE tenant_id = v_tenant_id
          AND username = v_username;
    END IF;

    DELETE FROM users WHERE id = p_user_id;
END;
$$;

REVOKE ALL ON FUNCTION delete_user(UUID) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION delete_user(UUID) TO authenticated;
GRANT EXECUTE ON FUNCTION delete_user(UUID) TO service_role;
