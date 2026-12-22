-- Add query and forensic search indexes for the Admin Audit Logs Console.
-- Preserves `trg_audit_logs_immutable` (append-only enforcement) unchanged.

CREATE INDEX IF NOT EXISTS idx_audit_logs_action_created
    ON audit_logs (action, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_audit_logs_request_id
    ON audit_logs (request_id)
    WHERE request_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_audit_logs_ip_created
    ON audit_logs (ip_address, created_at DESC)
    WHERE ip_address IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_audit_logs_metadata_gin
    ON audit_logs USING GIN (metadata jsonb_path_ops);
