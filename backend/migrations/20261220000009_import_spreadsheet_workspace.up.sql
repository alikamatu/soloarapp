-- Editable spreadsheet workspace for Excel/CSV imports while preserving immutable original content.

ALTER TABLE imports
    ADD COLUMN available_worksheets JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN original_headers     JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN working_headers      JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN duplicate_file_warning BOOLEAN NOT NULL DEFAULT FALSE;

CREATE TABLE import_rows (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    import_id     UUID NOT NULL REFERENCES imports (id) ON DELETE CASCADE,
    row_number    INTEGER NOT NULL CHECK (row_number > 0),
    original_data JSONB NOT NULL DEFAULT '{}'::jsonb,
    working_data  JSONB NOT NULL DEFAULT '{}'::jsonb,
    is_deleted    BOOLEAN NOT NULL DEFAULT FALSE,
    is_added      BOOLEAN NOT NULL DEFAULT FALSE,
    is_valid      BOOLEAN NOT NULL DEFAULT TRUE,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_import_rows_import_row_number UNIQUE (import_id, row_number)
);

CREATE INDEX idx_import_rows_import_active
    ON import_rows (import_id, is_deleted, is_valid, row_number);

CREATE TRIGGER trg_import_rows_updated_at
    BEFORE UPDATE ON import_rows
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();
