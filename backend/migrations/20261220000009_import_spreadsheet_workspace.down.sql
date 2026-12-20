-- Revert editable spreadsheet workspace additions.

DROP TABLE IF EXISTS import_rows;

ALTER TABLE imports
    DROP COLUMN IF EXISTS duplicate_file_warning,
    DROP COLUMN IF EXISTS working_headers,
    DROP COLUMN IF EXISTS original_headers,
    DROP COLUMN IF EXISTS available_worksheets;
