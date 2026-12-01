-- Agrega columna origin a users para distinguir usuarios creados desde el desktop vs el dashboard web.
-- Default DESKTOP cubre todos los usuarios existentes y los que el desktop sincronice en el futuro.
-- El desktop nunca envía esta columna en su whitelist de FullSyncService, por lo que el upsert
-- con merge-duplicates de PostgREST nunca la sobreescribe.
ALTER TABLE users ADD COLUMN IF NOT EXISTS origin TEXT NOT NULL DEFAULT 'DESKTOP';
