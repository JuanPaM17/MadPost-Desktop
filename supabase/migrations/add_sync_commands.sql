-- Tabla para comandos de sincronizacion forzada desde el dashboard admin.
-- El dashboard inserta una fila 'pending', el desktop la detecta cada 5 minutos,
-- ejecuta resetAndSync() + backup y escribe el resultado aqui.

CREATE TABLE IF NOT EXISTS sync_commands (
  id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  tenant_id      uuid NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
  status         text NOT NULL DEFAULT 'pending'
                   CHECK (status IN ('pending','running','done','error','expired')),
  requested_at   timestamptz NOT NULL DEFAULT now(),
  expires_at     timestamptz NOT NULL DEFAULT now() + interval '2 hours',
  started_at     timestamptz,
  finished_at    timestamptz,
  duration_secs  int,
  result_summary text,
  sync_log_json  jsonb,
  backup_ok      boolean,
  backup_error   text,
  requested_by   text
);

-- Solo el service_role puede leer/escribir (desktop usa service_role key)
ALTER TABLE sync_commands ENABLE ROW LEVEL SECURITY;

CREATE POLICY "service_role_full" ON sync_commands
  USING (true)
  WITH CHECK (true);
