use std::collections::{BTreeMap, HashMap};
use std::str::FromStr;

use serde_json::{json, Value};
use uuid::Uuid;

use crate::api::AppState;
use crate::config::database::{self, DbTransaction};
use crate::modules::audit::{actions, service as audit_service, AuditEvent};
use crate::modules::bidders::{naming, repository as bidders_repo};
use crate::modules::exports::workbooks::bid_sheet_table;
use crate::modules::auth::service::sanitize_text;
use crate::modules::auth::{AuthenticatedUser, ClientContext};
use crate::shared::{AppError, AppResult, FieldError, FileStorage, PaginationMeta};

use super::dto::{
    AddColumnRequest, AddRowRequest, ColumnMappingTemplateResponse, ConfirmImportRequest,
    ConfirmImportResponse, CreateColumnMappingTemplateRequest, DownloadFilePayload, ExportFormat,
    ExportImportQuery, ExportVersion, ImportGridRowResponse, ImportPreviewItemResponse,
    ImportResponse, ImportRowErrorResponse, ListImportErrorsQuery, ListImportRowsQuery,
    ListImportsQuery, RenameColumnRequest, UpdateColumnMappingRequest, UpdateRowRequest,
    UpdateWorksheetRequest,
};
use super::model::{
    ColumnMapping, ColumnMappingTemplateRow, ImportGridRow, ImportRowErrorRecord, ImportRowRecord,
    ImportStatus, SpreadsheetFormat,
};
use super::parser::{
    self, cell_map_to_json_value, detect_and_validate_format, export_errors_to_csv, export_to_csv,
    export_to_xlsx, json_value_to_cell_map, json_value_to_string_vec, parse_spreadsheet,
    sanitize_cell_text, sanitize_upload_filename, suggest_column_mapping, validate_working_rows,
    ValidationOutcome, WorkingRowInput, MAX_SPREADSHEET_COLUMNS,
};
use super::repository;

fn row_to_import_response(row: ImportRowRecord) -> AppResult<ImportResponse> {
    let status = ImportStatus::from_str(&row.status)
        .map_err(|err| AppError::internal(format!("invalid import status in database: {err}")))?;
    let column_mapping: ColumnMapping =
        serde_json::from_value(row.column_mapping).unwrap_or_default();

    Ok(ImportResponse {
        id: row.id,
        auction_id: row.auction_id,
        auction_title: row.auction_title,
        auction_status: row.auction_status,
        auction_batch_id: row.auction_batch_id,
        batch_name: row.batch_name,
        batch_status: row.batch_status,
        original_file_id: row.original_file_id,
        original_filename: row.original_filename,
        content_type: row.content_type,
        byte_size: row.byte_size,
        sha256_checksum: row.sha256_checksum,
        status,
        worksheet_name: row.worksheet_name,
        available_worksheets: json_value_to_string_vec(&row.available_worksheets),
        original_headers: json_value_to_string_vec(&row.original_headers),
        working_headers: json_value_to_string_vec(&row.working_headers),
        column_mapping,
        duplicate_file_warning: row.duplicate_file_warning,
        total_rows: row.total_rows,
        valid_rows: row.valid_rows,
        error_rows: row.error_rows,
        validation_summary: row.validation_summary,
        error_message: row.error_message,
        started_at: row.started_at,
        completed_at: row.completed_at,
        confirmed_by_email: row.confirmed_by_email,
        confirmed_at: row.confirmed_at,
        created_by_email: row.created_by_email,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

fn error_row_to_response(row: ImportRowErrorRecord) -> ImportRowErrorResponse {
    ImportRowErrorResponse {
        id: row.id,
        row_number: row.row_number,
        source_item_id: row.source_item_id,
        column_name: row.column_name,
        error_code: row.error_code,
        error_message: row.error_message,
        raw_value: row.raw_value,
        created_at: row.created_at,
    }
}

fn template_row_to_response(row: ColumnMappingTemplateRow) -> ColumnMappingTemplateResponse {
    ColumnMappingTemplateResponse {
        id: row.id,
        name: row.name,
        description: row.description,
        worksheet_name: row.worksheet_name,
        mapping: serde_json::from_value(row.mapping).unwrap_or_default(),
        is_default: row.is_default,
        created_by_email: row.created_by_email,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn ensure_import_mutable(record: &ImportRowRecord) -> AppResult<()> {
    if record.status == ImportStatus::Published.as_str() {
        return Err(AppError::validation_fields(
            "Published imports cannot be modified",
            vec![FieldError::with_code(
                "status",
                "IMPORT_ALREADY_PUBLISHED",
                "This import has already been confirmed and persisted to auction inventory",
            )],
        ));
    }
    Ok(())
}

fn grid_rows_to_validation_inputs(rows: &[ImportGridRow]) -> Vec<WorkingRowInput> {
    rows.iter()
        .map(|row| WorkingRowInput {
            id: row.id,
            row_number: row.row_number,
            original_data: json_value_to_cell_map(&row.original_data),
            working_data: json_value_to_cell_map(&row.working_data),
            is_deleted: row.is_deleted,
            is_added: row.is_added,
        })
        .collect()
}

/// Re-run full normalization, validation, and duplicate checks inside an active transaction.
async fn revalidate_import_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    auction_batch_id: Uuid,
    working_headers: &[String],
    mapping: &ColumnMapping,
) -> AppResult<ValidationOutcome> {
    let grid_rows = repository::list_all_import_rows_in_tx(tx, import_id).await?;
    let inputs = grid_rows_to_validation_inputs(&grid_rows);
    let existing_batch_ids =
        repository::fetch_existing_batch_item_ids_in_tx(tx, auction_batch_id).await?;

    let outcome = validate_working_rows(working_headers, &inputs, mapping, &existing_batch_ids);

    repository::replace_import_errors_and_validity_in_tx(
        tx,
        import_id,
        &outcome.errors,
        &outcome.row_validity,
        outcome.total_active_rows,
        outcome.valid_rows,
        outcome.error_rows,
        &outcome.summary,
    )
    .await?;

    Ok(outcome)
}

/// Validate a ColumnMapping against currently available `working_headers`.
fn validate_mapping_columns(
    mapping: &ColumnMapping,
    working_headers: &[String],
) -> Result<(), AppError> {
    let mut errors = Vec::new();
    let pairs = [
        ("source_item_id", mapping.source_item_id.as_deref()),
        ("model", mapping.model.as_deref()),
        ("category", mapping.category.as_deref()),
        ("grade", mapping.grade.as_deref()),
        ("condition", mapping.condition.as_deref()),
        ("description", mapping.description.as_deref()),
        ("quantity", mapping.quantity.as_deref()),
        ("reference_price", mapping.reference_price.as_deref()),
        ("offer_price_column", mapping.offer_price_column.as_deref()),
    ];

    for (field, col_opt) in pairs {
        if let Some(col) = col_opt.map(str::trim).filter(|c| !c.is_empty()) {
            if !working_headers.iter().any(|h| h == col) {
                errors.push(FieldError::with_code(
                    field,
                    "UNKNOWN_COLUMN",
                    format!("Column '{col}' does not exist in the current spreadsheet"),
                ));
            }
        }
    }

    if !errors.is_empty() {
        return Err(AppError::validation_fields(
            "One or more mapped columns do not exist in the working spreadsheet",
            errors,
        ));
    }

    Ok(())
}

/// Upload an Excel (`.xlsx`, `.xls`) or CSV (`.csv`) spreadsheet, retain the immutable original file,
/// extract the working spreadsheet grid, auto-map columns, and run initial validation.
pub async fn upload_import(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_batch_id: Uuid,
    original_filename: String,
    file_bytes: Vec<u8>,
    requested_worksheet: Option<String>,
) -> AppResult<ImportResponse> {
    let safe_filename = sanitize_upload_filename(&original_filename);
    let format =
        detect_and_validate_format(&safe_filename, &file_bytes, state.storage.max_upload_bytes())?;
    let sha256_checksum = FileStorage::sha256_hex(&file_bytes);
    let byte_size = i64::try_from(file_bytes.len())
        .map_err(|_| AppError::bad_request("Uploaded file size is out of range"))?;

    // Parse spreadsheet on a blocking thread pool so large Excel files never stall Tokio workers
    let bytes_for_parse = file_bytes.clone();
    let worksheet_for_parse = requested_worksheet.clone();
    let parsed = tokio::task::spawn_blocking(move || {
        parse_spreadsheet(&bytes_for_parse, format, worksheet_for_parse.as_deref())
    })
    .await
    .map_err(|err| AppError::internal(format!("spreadsheet parsing task panicked: {err}")))??;

    // Validate batch exists and is open before writing to storage
    let mut tx = database::begin_tx(&state.db).await?;
    let batch_ctx = repository::find_batch_context_in_tx(&mut tx, auction_batch_id)
        .await?
        .ok_or_else(|| AppError::not_found("Target auction batch was not found"))?;

    if matches!(batch_ctx.auction_status.as_str(), "closed" | "archived") {
        return Err(AppError::validation_fields(
            "Cannot upload spreadsheets into a closed or archived auction",
            vec![FieldError::with_code(
                "auction_batch_id",
                "AUCTION_LOCKED",
                "Choose a batch inside a draft or published auction",
            )],
        ));
    }
    if matches!(batch_ctx.batch_status.as_str(), "closed" | "archived") {
        return Err(AppError::validation_fields(
            "Cannot upload spreadsheets into a closed or archived batch",
            vec![FieldError::with_code(
                "auction_batch_id",
                "BATCH_LOCKED",
                "Create or select an open batch instead",
            )],
        ));
    }

    let duplicate_file_warning = repository::checksum_exists_for_auction_in_tx(
        &mut tx,
        batch_ctx.auction_id,
        &sha256_checksum,
    )
    .await?;

    // Persist exact immutable original file bytes before inserting database metadata
    let storage_key =
        FileStorage::build_storage_key("auction_import", auction_batch_id, format.extension());
    state.storage.put_bytes(&storage_key, &file_bytes).await?;

    let original_file_id = repository::insert_original_file(
        &mut tx,
        auction_batch_id,
        &safe_filename,
        format.content_type(),
        byte_size,
        &sha256_checksum,
        &storage_key,
        admin.user_id,
    )
    .await?;

    let initial_mapping = suggest_column_mapping(&parsed.headers);
    let mapping_json = serde_json::to_value(&initial_mapping)
        .map_err(|err| AppError::internal(format!("failed to serialize column mapping: {err}")))?;
    let worksheets_json = Value::Array(
        parsed
            .available_worksheets
            .iter()
            .map(|s| Value::String(s.clone()))
            .collect(),
    );
    let headers_json = Value::Array(
        parsed
            .headers
            .iter()
            .map(|s| Value::String(s.clone()))
            .collect(),
    );

    let import_id = repository::insert_import(
        &mut tx,
        auction_batch_id,
        original_file_id,
        &parsed.selected_worksheet,
        &worksheets_json,
        &headers_json,
        &headers_json,
        &mapping_json,
        duplicate_file_warning,
        admin.user_id,
    )
    .await?;

    repository::replace_import_rows_in_tx(&mut tx, import_id, &parsed.rows).await?;

    let outcome = revalidate_import_in_tx(
        &mut tx,
        import_id,
        auction_batch_id,
        &parsed.headers,
        &initial_mapping,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::IMPORT_UPLOADED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": batch_ctx.auction_id,
                "auction_batch_id": auction_batch_id,
                "original_filename": safe_filename,
                "sha256_checksum": sha256_checksum,
                "worksheet": parsed.selected_worksheet,
                "total_rows": outcome.total_active_rows,
                "valid_rows": outcome.valid_rows,
                "error_rows": outcome.error_rows,
                "duplicate_file_warning": duplicate_file_warning,
            })),
    )
    .await?;

    tx.commit().await?;

    get_import(state, import_id).await
}

/// Paginated list of imports (admin only).
pub async fn list_imports(
    state: &AppState,
    query: ListImportsQuery,
) -> AppResult<(Vec<ImportResponse>, PaginationMeta)> {
    let pagination = query.pagination();
    let (rows, total) = repository::list_imports(&state.db, &query, &pagination).await?;
    let items = rows
        .into_iter()
        .map(row_to_import_response)
        .collect::<AppResult<Vec<_>>>()?;
    let meta = PaginationMeta::new(pagination.page(), pagination.per_page(), total);
    Ok((items, meta))
}

/// Fetch a single import job's full metadata and validation summary.
pub async fn get_import(state: &AppState, import_id: Uuid) -> AppResult<ImportResponse> {
    let row = repository::find_import_by_id(&state.db, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    row_to_import_response(row)
}

/// Delete an unconfirmed draft/review import job.
pub async fn delete_import(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
) -> AppResult<()> {
    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_import_by_id_for_update(&mut tx, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;

    ensure_import_mutable(&existing)?;

    repository::delete_import_in_tx(&mut tx, import_id).await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::IMPORT_DELETED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "original_filename": existing.original_filename,
                "auction_batch_id": existing.auction_batch_id,
            })),
    )
    .await?;

    tx.commit().await?;
    Ok(())
}

/// Paginated editable spreadsheet rows with attached row-level validation errors.
pub async fn list_import_rows(
    state: &AppState,
    import_id: Uuid,
    query: ListImportRowsQuery,
) -> AppResult<(Vec<ImportGridRowResponse>, PaginationMeta)> {
    // Ensure import exists
    let _ = repository::find_import_by_id(&state.db, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;

    let pagination = query.pagination();
    let (rows, total) =
        repository::list_import_rows_paginated(&state.db, import_id, &query, &pagination).await?;

    let row_numbers: Vec<i32> = rows.iter().map(|r| r.row_number).collect();
    let row_errors = repository::list_errors_for_row_numbers(&state.db, import_id, &row_numbers).await?;

    let mut errors_by_row: HashMap<i32, Vec<ImportRowErrorResponse>> = HashMap::new();
    for err in row_errors {
        errors_by_row
            .entry(err.row_number)
            .or_default()
            .push(error_row_to_response(err));
    }

    let items = rows
        .into_iter()
        .map(|row| {
            let original_data = json_value_to_cell_map(&row.original_data);
            let working_data = json_value_to_cell_map(&row.working_data);
            let is_edited = row.is_added || original_data != working_data;
            let errors = errors_by_row.remove(&row.row_number).unwrap_or_default();
            ImportGridRowResponse {
                id: row.id,
                row_number: row.row_number,
                original_data,
                working_data,
                is_deleted: row.is_deleted,
                is_added: row.is_added,
                is_edited,
                is_valid: row.is_valid,
                errors,
            }
        })
        .collect();

    let meta = PaginationMeta::new(pagination.page(), pagination.per_page(), total);
    Ok((items, meta))
}

/// Preview the first `limit` normalized items using the current working spreadsheet & column mapping.
pub async fn preview_normalized_items(
    state: &AppState,
    import_id: Uuid,
    limit: usize,
) -> AppResult<Vec<ImportPreviewItemResponse>> {
    let record = repository::find_import_by_id(&state.db, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    let working_headers = json_value_to_string_vec(&record.working_headers);
    let mapping: ColumnMapping = serde_json::from_value(record.column_mapping).unwrap_or_default();

    let rows = repository::list_all_import_rows(&state.db, import_id).await?;
    let inputs = grid_rows_to_validation_inputs(&rows);

    let mut tx = database::begin_tx(&state.db).await?;
    let existing_batch_ids =
        repository::fetch_existing_batch_item_ids_in_tx(&mut tx, record.auction_batch_id).await?;
    tx.rollback().await?;

    let outcome = validate_working_rows(&working_headers, &inputs, &mapping, &existing_batch_ids);

    let clamped = limit.clamp(1, 50);
    let preview = outcome
        .normalized_items
        .into_iter()
        .take(clamped)
        .map(|item| ImportPreviewItemResponse {
            row_number: item.row_number,
            source_item_id: item.source_item_id,
            model: item.model,
            category: item.category,
            grade: item.grade,
            condition: item.condition,
            description: item.description,
            quantity: item.quantity,
            reference_price: item.reference_price.map(|d| d.to_string()),
            attributes: item.attributes.into_iter().collect(),
        })
        .collect();

    Ok(preview)
}

/// Switch worksheet on a multi-sheet Excel workbook by re-parsing the preserved immutable original file.
pub async fn switch_worksheet(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
    payload: UpdateWorksheetRequest,
) -> AppResult<ImportResponse> {
    let target_sheet = payload.worksheet_name.trim().to_string();
    if target_sheet.is_empty() {
        return Err(AppError::validation_fields(
            "Worksheet name is required",
            vec![FieldError::with_code(
                "worksheet_name",
                "REQUIRED",
                "Select a worksheet from the workbook",
            )],
        ));
    }

    let existing_meta = repository::find_import_by_id(&state.db, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    ensure_import_mutable(&existing_meta)?;

    let original_bytes = state.storage.get_bytes(&existing_meta.storage_key).await?;
    let format = detect_and_validate_format(
        &existing_meta.original_filename,
        &original_bytes,
        state.storage.max_upload_bytes(),
    )?;

    let sheet_arg = target_sheet.clone();
    let parsed = tokio::task::spawn_blocking(move || {
        parse_spreadsheet(&original_bytes, format, Some(&sheet_arg))
    })
    .await
    .map_err(|err| AppError::internal(format!("worksheet parsing task panicked: {err}")))??;

    let mut tx = database::begin_tx(&state.db).await?;
    let locked = repository::find_import_by_id_for_update(&mut tx, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    ensure_import_mutable(&locked)?;

    let new_mapping = suggest_column_mapping(&parsed.headers);
    let mapping_json = serde_json::to_value(&new_mapping)
        .map_err(|err| AppError::internal(format!("failed to serialize mapping: {err}")))?;
    let headers_json = Value::Array(
        parsed
            .headers
            .iter()
            .map(|h| Value::String(h.clone()))
            .collect(),
    );

    repository::update_import_worksheet_metadata_in_tx(
        &mut tx,
        import_id,
        &parsed.selected_worksheet,
        &headers_json,
        &headers_json,
        &mapping_json,
    )
    .await?;

    repository::replace_import_rows_in_tx(&mut tx, import_id, &parsed.rows).await?;

    revalidate_import_in_tx(
        &mut tx,
        import_id,
        locked.auction_batch_id,
        &parsed.headers,
        &new_mapping,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::IMPORT_EDITED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "action": "switch_worksheet",
                "worksheet": parsed.selected_worksheet,
            })),
    )
    .await?;

    tx.commit().await?;

    get_import(state, import_id).await
}

/// Update configurable column mapping and immediately re-validate all working rows.
pub async fn update_column_mapping(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
    payload: UpdateColumnMappingRequest,
) -> AppResult<ImportResponse> {
    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_import_by_id_for_update(&mut tx, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    ensure_import_mutable(&existing)?;

    let working_headers = json_value_to_string_vec(&existing.working_headers);
    let cleaned_mapping = ColumnMapping {
        source_item_id: payload
            .column_mapping
            .source_item_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        model: payload
            .column_mapping
            .model
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        category: payload
            .column_mapping
            .category
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        grade: payload
            .column_mapping
            .grade
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        condition: payload
            .column_mapping
            .condition
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        description: payload
            .column_mapping
            .description
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        quantity: payload
            .column_mapping
            .quantity
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        reference_price: payload
            .column_mapping
            .reference_price
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        offer_price_column: payload
            .column_mapping
            .offer_price_column
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
    };

    validate_mapping_columns(&cleaned_mapping, &working_headers)?;

    let mapping_json = serde_json::to_value(&cleaned_mapping)
        .map_err(|err| AppError::internal(format!("failed to serialize mapping: {err}")))?;

    repository::update_import_headers_and_mapping_in_tx(
        &mut tx,
        import_id,
        &existing.working_headers,
        &mapping_json,
    )
    .await?;

    revalidate_import_in_tx(
        &mut tx,
        import_id,
        existing.auction_batch_id,
        &working_headers,
        &cleaned_mapping,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::IMPORT_MAPPING_UPDATED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({ "column_mapping": mapping_json })),
    )
    .await?;

    tx.commit().await?;
    get_import(state, import_id).await
}

/// Add a new column to the working spreadsheet without mutating the immutable original file/content.
pub async fn add_column(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
    payload: AddColumnRequest,
) -> AppResult<ImportResponse> {
    let col_name = sanitize_cell_text(&payload.column_name, 100);
    if col_name.is_empty() {
        return Err(AppError::validation_fields(
            "Column name is required",
            vec![FieldError::with_code(
                "column_name",
                "REQUIRED",
                "Enter a column name",
            )],
        ));
    }
    let default_val = payload
        .default_value
        .as_deref()
        .map(|v| sanitize_cell_text(v, 2000))
        .unwrap_or_default();

    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_import_by_id_for_update(&mut tx, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    ensure_import_mutable(&existing)?;

    let mut working_headers = json_value_to_string_vec(&existing.working_headers);
    if working_headers.len() >= MAX_SPREADSHEET_COLUMNS {
        return Err(AppError::validation_fields(
            format!("Maximum of {MAX_SPREADSHEET_COLUMNS} columns reached"),
            vec![FieldError::with_code(
                "column_name",
                "TOO_MANY_COLUMNS",
                "Remove an unused column before adding a new one",
            )],
        ));
    }
    if working_headers
        .iter()
        .any(|h| h.eq_ignore_ascii_case(&col_name))
    {
        return Err(AppError::validation_fields(
            "Column already exists",
            vec![FieldError::with_code(
                "column_name",
                "DUPLICATE_COLUMN",
                format!("A column named '{col_name}' already exists"),
            )],
        ));
    }

    if let Some(after) = payload.insert_after.as_deref().map(str::trim) {
        if let Some(pos) = working_headers.iter().position(|h| h == after) {
            working_headers.insert(pos + 1, col_name.clone());
        } else {
            working_headers.push(col_name.clone());
        }
    } else {
        working_headers.push(col_name.clone());
    }

    let headers_json = Value::Array(
        working_headers
            .iter()
            .map(|h| Value::String(h.clone()))
            .collect(),
    );
    let mapping: ColumnMapping = serde_json::from_value(existing.column_mapping).unwrap_or_default();
    let mapping_json = serde_json::to_value(&mapping)
        .map_err(|err| AppError::internal(format!("failed to serialize mapping: {err}")))?;

    repository::update_import_headers_and_mapping_in_tx(
        &mut tx,
        import_id,
        &headers_json,
        &mapping_json,
    )
    .await?;
    repository::add_column_value_to_rows_in_tx(&mut tx, import_id, &col_name, &default_val).await?;

    revalidate_import_in_tx(
        &mut tx,
        import_id,
        existing.auction_batch_id,
        &working_headers,
        &mapping,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::IMPORT_EDITED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "action": "add_column",
                "column_name": col_name,
            })),
    )
    .await?;

    tx.commit().await?;
    get_import(state, import_id).await
}

/// Rename a working column and automatically preserve any active column mapping referencing it.
pub async fn rename_column(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
    payload: RenameColumnRequest,
) -> AppResult<ImportResponse> {
    let old_name = payload.old_name.trim().to_string();
    let new_name = sanitize_cell_text(&payload.new_name, 100);
    if new_name.is_empty() {
        return Err(AppError::validation_fields(
            "New column name is required",
            vec![FieldError::with_code(
                "new_name",
                "REQUIRED",
                "Enter a non-empty column name",
            )],
        ));
    }

    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_import_by_id_for_update(&mut tx, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    ensure_import_mutable(&existing)?;

    let mut working_headers = json_value_to_string_vec(&existing.working_headers);
    let Some(pos) = working_headers.iter().position(|h| h == &old_name) else {
        return Err(AppError::not_found("Target column was not found"));
    };

    if old_name != new_name
        && working_headers
            .iter()
            .any(|h| h.eq_ignore_ascii_case(&new_name))
    {
        return Err(AppError::validation_fields(
            "A column with that name already exists",
            vec![FieldError::with_code(
                "new_name",
                "DUPLICATE_COLUMN",
                format!("Column '{new_name}' already exists"),
            )],
        ));
    }

    working_headers[pos] = new_name.clone();
    let mut mapping: ColumnMapping =
        serde_json::from_value(existing.column_mapping).unwrap_or_default();
    mapping.rename_column(&old_name, &new_name);

    let headers_json = Value::Array(
        working_headers
            .iter()
            .map(|h| Value::String(h.clone()))
            .collect(),
    );
    let mapping_json = serde_json::to_value(&mapping)
        .map_err(|err| AppError::internal(format!("failed to serialize mapping: {err}")))?;

    repository::update_import_headers_and_mapping_in_tx(
        &mut tx,
        import_id,
        &headers_json,
        &mapping_json,
    )
    .await?;
    if old_name != new_name {
        repository::rename_column_in_rows_in_tx(&mut tx, import_id, &old_name, &new_name).await?;
    }

    revalidate_import_in_tx(
        &mut tx,
        import_id,
        existing.auction_batch_id,
        &working_headers,
        &mapping,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::IMPORT_EDITED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "action": "rename_column",
                "old_name": old_name,
                "new_name": new_name,
            })),
    )
    .await?;

    tx.commit().await?;
    get_import(state, import_id).await
}

/// Delete a column from the working spreadsheet while leaving `original_headers` and `original_data` untouched.
pub async fn delete_column(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
    column_name: String,
) -> AppResult<ImportResponse> {
    let target = column_name.trim().to_string();

    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_import_by_id_for_update(&mut tx, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    ensure_import_mutable(&existing)?;

    let mut working_headers = json_value_to_string_vec(&existing.working_headers);
    let Some(pos) = working_headers.iter().position(|h| h == &target) else {
        return Err(AppError::not_found("Column was not found in working sheet"));
    };

    if working_headers.len() <= 1 {
        return Err(AppError::validation_fields(
            "Spreadsheet must retain at least one column",
            vec![FieldError::with_code(
                "column_name",
                "LAST_COLUMN",
                "Cannot delete the only remaining column",
            )],
        ));
    }

    working_headers.remove(pos);
    let mut mapping: ColumnMapping =
        serde_json::from_value(existing.column_mapping).unwrap_or_default();
    mapping.remove_column(&target);

    let headers_json = Value::Array(
        working_headers
            .iter()
            .map(|h| Value::String(h.clone()))
            .collect(),
    );
    let mapping_json = serde_json::to_value(&mapping)
        .map_err(|err| AppError::internal(format!("failed to serialize mapping: {err}")))?;

    repository::update_import_headers_and_mapping_in_tx(
        &mut tx,
        import_id,
        &headers_json,
        &mapping_json,
    )
    .await?;
    repository::delete_column_from_rows_in_tx(&mut tx, import_id, &target).await?;

    revalidate_import_in_tx(
        &mut tx,
        import_id,
        existing.auction_batch_id,
        &working_headers,
        &mapping,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::IMPORT_EDITED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "action": "delete_column",
                "column_name": target,
            })),
    )
    .await?;

    tx.commit().await?;
    get_import(state, import_id).await
}

/// Add a new row directly inside the UI working spreadsheet.
pub async fn add_row(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
    payload: AddRowRequest,
) -> AppResult<ImportGridRowResponse> {
    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_import_by_id_for_update(&mut tx, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    ensure_import_mutable(&existing)?;

    let working_headers = json_value_to_string_vec(&existing.working_headers);
    let mapping: ColumnMapping =
        serde_json::from_value(existing.column_mapping).unwrap_or_default();

    let mut clean_cells = BTreeMap::new();
    for header in &working_headers {
        let val = payload
            .cells
            .get(header)
            .map(|v| sanitize_cell_text(v, 2000))
            .unwrap_or_default();
        clean_cells.insert(header.clone(), val);
    }

    let inserted = repository::insert_single_import_row_in_tx(
        &mut tx,
        import_id,
        &cell_map_to_json_value(&clean_cells),
    )
    .await?;

    revalidate_import_in_tx(
        &mut tx,
        import_id,
        existing.auction_batch_id,
        &working_headers,
        &mapping,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::IMPORT_EDITED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "action": "add_row",
                "row_number": inserted.row_number,
            })),
    )
    .await?;

    tx.commit().await?;

    let row_errors =
        repository::list_errors_for_row_numbers(&state.db, import_id, &[inserted.row_number])
            .await?;
    let is_valid = row_errors.is_empty();

    Ok(ImportGridRowResponse {
        id: inserted.id,
        row_number: inserted.row_number,
        original_data: BTreeMap::new(),
        working_data: clean_cells,
        is_deleted: false,
        is_added: true,
        is_edited: true,
        is_valid,
        errors: row_errors.into_iter().map(error_row_to_response).collect(),
    })
}

/// Update cell values, soft-delete/restore, or revert a single row back to its original uploaded values.
pub async fn update_row(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
    row_id: Uuid,
    payload: UpdateRowRequest,
) -> AppResult<ImportGridRowResponse> {
    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_import_by_id_for_update(&mut tx, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    ensure_import_mutable(&existing)?;

    let row = repository::find_import_row_for_update(&mut tx, import_id, row_id)
        .await?
        .ok_or_else(|| AppError::not_found("Spreadsheet row was not found"))?;

    let working_headers = json_value_to_string_vec(&existing.working_headers);
    let mapping: ColumnMapping =
        serde_json::from_value(existing.column_mapping).unwrap_or_default();

    let original_map = json_value_to_cell_map(&row.original_data);
    let mut next_working = if payload.reset_to_original.unwrap_or(false) && !row.is_added {
        // Restore each currently active working header from original_data
        let mut restored = BTreeMap::new();
        for header in &working_headers {
            restored.insert(
                header.clone(),
                original_map.get(header).cloned().unwrap_or_default(),
            );
        }
        restored
    } else {
        json_value_to_cell_map(&row.working_data)
    };

    if let Some(patch_cells) = payload.cells {
        for (col, val) in patch_cells {
            if working_headers.iter().any(|h| h == &col) {
                next_working.insert(col, sanitize_cell_text(&val, 2000));
            }
        }
    }

    let next_deleted = if payload.reset_to_original.unwrap_or(false) {
        false
    } else {
        payload.is_deleted.unwrap_or(row.is_deleted)
    };

    repository::update_import_row_in_tx(
        &mut tx,
        import_id,
        row_id,
        &cell_map_to_json_value(&next_working),
        next_deleted,
    )
    .await?;

    revalidate_import_in_tx(
        &mut tx,
        import_id,
        existing.auction_batch_id,
        &working_headers,
        &mapping,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::IMPORT_EDITED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "action": "update_row",
                "row_number": row.row_number,
                "is_deleted": next_deleted,
            })),
    )
    .await?;

    tx.commit().await?;

    let row_errors = if next_deleted {
        Vec::new()
    } else {
        repository::list_errors_for_row_numbers(&state.db, import_id, &[row.row_number]).await?
    };

    let is_edited = row.is_added || original_map != next_working;
    Ok(ImportGridRowResponse {
        id: row.id,
        row_number: row.row_number,
        original_data: original_map,
        working_data: next_working,
        is_deleted: next_deleted,
        is_added: row.is_added,
        is_edited,
        is_valid: row_errors.is_empty(),
        errors: row_errors.into_iter().map(error_row_to_response).collect(),
    })
}

/// Reset the entire working spreadsheet (headers, cells, added/deleted rows) back to the exact original uploaded content.
pub async fn reset_to_original(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
) -> AppResult<ImportResponse> {
    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_import_by_id_for_update(&mut tx, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    ensure_import_mutable(&existing)?;

    let original_headers = json_value_to_string_vec(&existing.original_headers);
    let mapping = suggest_column_mapping(&original_headers);
    let mapping_json = serde_json::to_value(&mapping)
        .map_err(|err| AppError::internal(format!("failed to serialize mapping: {err}")))?;

    repository::update_import_headers_and_mapping_in_tx(
        &mut tx,
        import_id,
        &existing.original_headers,
        &mapping_json,
    )
    .await?;
    repository::reset_import_rows_to_original_in_tx(&mut tx, import_id).await?;

    revalidate_import_in_tx(
        &mut tx,
        import_id,
        existing.auction_batch_id,
        &original_headers,
        &mapping,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::IMPORT_RESET, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            ),
    )
    .await?;

    tx.commit().await?;
    get_import(state, import_id).await
}

/// Explicitly re-validate an import against current batch inventory (useful after external batch edits).
pub async fn revalidate_import(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
) -> AppResult<ImportResponse> {
    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_import_by_id_for_update(&mut tx, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    ensure_import_mutable(&existing)?;

    let working_headers = json_value_to_string_vec(&existing.working_headers);
    let mapping: ColumnMapping =
        serde_json::from_value(existing.column_mapping).unwrap_or_default();

    let outcome = revalidate_import_in_tx(
        &mut tx,
        import_id,
        existing.auction_batch_id,
        &working_headers,
        &mapping,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::IMPORT_REVALIDATED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "total_active_rows": outcome.total_active_rows,
                "valid_rows": outcome.valid_rows,
                "error_rows": outcome.error_rows,
            })),
    )
    .await?;

    tx.commit().await?;
    get_import(state, import_id).await
}

/// Confirm a reviewed import, atomically persisting validated rows into `auction_items` and `item_attributes`.
pub async fn confirm_import(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
    payload: ConfirmImportRequest,
) -> AppResult<ConfirmImportResponse> {
    let skip_error_rows = payload.skip_error_rows.unwrap_or(false);
    let publish_immediately = payload.publish_immediately.unwrap_or(false);

    let mut tx = database::begin_tx(&state.db).await?;
    let existing = repository::find_import_by_id_for_update(&mut tx, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    ensure_import_mutable(&existing)?;

    let batch_ctx = repository::find_batch_context_in_tx(&mut tx, existing.auction_batch_id)
        .await?
        .ok_or_else(|| AppError::not_found("Target auction batch was not found"))?;
    if matches!(batch_ctx.auction_status.as_str(), "closed" | "archived")
        || matches!(batch_ctx.batch_status.as_str(), "closed" | "archived")
    {
        return Err(AppError::validation_fields(
            "Target auction or batch is already closed or archived",
            vec![FieldError::with_code(
                "status",
                "TARGET_LOCKED",
                "Cannot import inventory into a closed or archived auction/batch",
            )],
        ));
    }

    let working_headers = json_value_to_string_vec(&existing.working_headers);
    let mapping: ColumnMapping =
        serde_json::from_value(existing.column_mapping).unwrap_or_default();

    let outcome = revalidate_import_in_tx(
        &mut tx,
        import_id,
        existing.auction_batch_id,
        &working_headers,
        &mapping,
    )
    .await?;

    if outcome.error_rows > 0 && !skip_error_rows {
        return Err(AppError::validation_fields(
            format!(
                "{} row(s) have validation errors. Fix or remove them in the editor, or explicitly choose to skip invalid rows.",
                outcome.error_rows
            ),
            vec![FieldError::with_code(
                "skip_error_rows",
                "IMPORT_HAS_ERRORS",
                format!("Resolve {} error row(s) before confirming", outcome.error_rows),
            )],
        ));
    }

    if outcome.normalized_items.is_empty() {
        return Err(AppError::validation_fields(
            "There are no valid rows available to import",
            vec![FieldError::with_code(
                "rows",
                "NO_VALID_ROWS",
                "Ensure at least one valid row exists before confirming",
            )],
        ));
    }

    let can_publish_now = publish_immediately && batch_ctx.auction_status == "published";
    let availability_status = if can_publish_now { "published" } else { "draft" };

    let imported_items = repository::insert_confirmed_items_and_attributes_in_tx(
        &mut tx,
        batch_ctx.auction_id,
        existing.auction_batch_id,
        import_id,
        &outcome.normalized_items,
        availability_status,
    )
    .await?;

    let batch_published = repository::promote_batch_status_after_import_in_tx(
        &mut tx,
        existing.auction_batch_id,
        can_publish_now,
    )
    .await?;

    repository::mark_import_published_in_tx(&mut tx, import_id, admin.user_id).await?;

    let skipped_error_rows = u64::try_from(outcome.error_rows.max(0)).unwrap_or(0);

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::IMPORT_CONFIRMED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "auction_id": batch_ctx.auction_id,
                "auction_batch_id": existing.auction_batch_id,
                "imported_items": imported_items,
                "skipped_error_rows": skipped_error_rows,
                "availability_status": availability_status,
                "batch_published": batch_published,
            })),
    )
    .await?;

    tx.commit().await?;

    let updated_import = get_import(state, import_id).await?;
    let message = if can_publish_now {
        format!("Imported and published {imported_items} inventory item(s) live.")
    } else if publish_immediately && batch_ctx.auction_status != "published" {
        format!(
            "Imported {imported_items} item(s) as draft (publish the parent auction to make them live)."
        )
    } else {
        format!("Imported {imported_items} inventory item(s) into the batch.")
    };

    Ok(ConfirmImportResponse {
        import: updated_import,
        imported_items,
        skipped_error_rows,
        batch_published,
        message,
    })
}

/// Paginated list of row-level validation errors for an import job.
pub async fn list_import_errors(
    state: &AppState,
    import_id: Uuid,
    query: ListImportErrorsQuery,
) -> AppResult<(Vec<ImportRowErrorResponse>, PaginationMeta)> {
    let _ = repository::find_import_by_id(&state.db, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;

    let pagination = query.pagination();
    let (rows, total) =
        repository::list_import_errors_paginated(&state.db, import_id, &query, &pagination).await?;
    let items = rows.into_iter().map(error_row_to_response).collect();
    let meta = PaginationMeta::new(pagination.page(), pagination.per_page(), total);
    Ok((items, meta))
}

/// Download the exact unmodified original uploaded spreadsheet file.
pub async fn download_original_file(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
) -> AppResult<DownloadFilePayload> {
    let record = repository::find_import_by_id(&state.db, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    let bytes = state.storage.get_bytes(&record.storage_key).await?;

    let _ = audit_service::record(
        &state.db,
        AuditEvent::new(actions::IMPORT_ORIGINAL_DOWNLOADED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "original_filename": record.original_filename,
                "byte_size": bytes.len(),
            })),
    )
    .await;

    Ok(DownloadFilePayload {
        filename: record.original_filename,
        content_type: record.content_type,
        bytes,
    })
}

/// Convert and download the working or original spreadsheet as `.xlsx` or `.csv`.
pub async fn export_converted_spreadsheet(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
    query: ExportImportQuery,
) -> AppResult<DownloadFilePayload> {
    let record = repository::find_import_by_id(&state.db, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;

    let format = query.format.unwrap_or_default();
    let version = query.version.unwrap_or_default();

    let headers = match version {
        ExportVersion::Working | ExportVersion::BidSheet => {
            json_value_to_string_vec(&record.working_headers)
        }
        ExportVersion::Original => json_value_to_string_vec(&record.original_headers),
    };

    let grid_rows = repository::list_all_import_rows(&state.db, import_id).await?;
    let row_maps: Vec<BTreeMap<String, String>> = match version {
        ExportVersion::Working | ExportVersion::BidSheet => grid_rows
            .into_iter()
            .filter(|r| !r.is_deleted)
            .map(|r| json_value_to_cell_map(&r.working_data))
            .collect(),
        ExportVersion::Original => grid_rows
            .into_iter()
            .filter(|r| !r.is_added)
            .map(|r| json_value_to_cell_map(&r.original_data))
            .collect(),
    };

    let sheet_name = record
        .worksheet_name
        .clone()
        .unwrap_or_else(|| "Inventory".to_string());

    let sale_code = bidders_repo::find_sale_code(&state.db, import_id)
        .await?
        .unwrap_or_else(|| naming::sale_code_from_filename(&record.original_filename));
    let mapping: ColumnMapping =
        serde_json::from_value(record.column_mapping.clone()).unwrap_or_default();
    let tab_name = sale_code.clone();

    let bytes = tokio::task::spawn_blocking(move || {
        if version == ExportVersion::BidSheet {
            let rows: Vec<_> = row_maps.into_iter().map(|cells| (cells, None)).collect();
            let table = bid_sheet_table(
                &tab_name,
                &headers,
                mapping.source_item_id.as_deref().unwrap_or("Listing Id"),
                mapping.effective_offer_price_column(),
                &rows,
            );
            return match format {
                ExportFormat::Csv => table.to_csv(),
                ExportFormat::Xlsx => table.to_xlsx(),
            };
        }
        match format {
            ExportFormat::Csv => export_to_csv(&headers, &row_maps),
            ExportFormat::Xlsx => export_to_xlsx(&sheet_name, &headers, &row_maps),
        }
    })
    .await
    .map_err(|err| AppError::internal(format!("spreadsheet conversion task panicked: {err}")))??;

    let stem = record
        .original_filename
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(&record.original_filename);
    let version_suffix = match version {
        ExportVersion::Working => "working",
        ExportVersion::Original => "original",
        ExportVersion::BidSheet => "bid_sheet",
    };
    let (ext, content_type) = match format {
        ExportFormat::Csv => (
            SpreadsheetFormat::Csv.extension(),
            SpreadsheetFormat::Csv.content_type(),
        ),
        ExportFormat::Xlsx => (
            SpreadsheetFormat::Xlsx.extension(),
            SpreadsheetFormat::Xlsx.content_type(),
        ),
    };
    let filename = sanitize_upload_filename(&match version {
        ExportVersion::BidSheet => format!("{sale_code}.{ext}"),
        _ => format!("{stem}_{version_suffix}.{ext}"),
    });

    let _ = audit_service::record(
        &state.db,
        AuditEvent::new(actions::IMPORT_EXPORTED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "format": ext,
                "version": version_suffix,
                "filename": filename,
            })),
    )
    .await;

    Ok(DownloadFilePayload {
        filename,
        content_type: content_type.to_string(),
        bytes,
    })
}

/// Download row-level validation errors as CSV.
pub async fn download_errors_csv(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    import_id: Uuid,
) -> AppResult<DownloadFilePayload> {
    let record = repository::find_import_by_id(&state.db, import_id)
        .await?
        .ok_or_else(|| AppError::not_found("Import job was not found"))?;
    let errors = repository::list_all_import_errors(&state.db, import_id).await?;
    let error_count = errors.len();
    let bytes = export_errors_to_csv(&errors)?;

    let stem = record
        .original_filename
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(&record.original_filename);
    let filename = sanitize_upload_filename(&format!("{stem}_errors.csv"));

    let _ = audit_service::record(
        &state.db,
        AuditEvent::new(actions::IMPORT_ERRORS_EXPORTED, "import")
            .actor(Some(admin.user_id))
            .entity_id(Some(import_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "filename": filename,
                "error_count": error_count,
            })),
    )
    .await;

    Ok(DownloadFilePayload {
        filename,
        content_type: SpreadsheetFormat::Csv.content_type().to_string(),
        bytes,
    })
}

/// List saved reusable column mapping templates.
pub async fn list_mapping_templates(
    state: &AppState,
) -> AppResult<Vec<ColumnMappingTemplateResponse>> {
    let rows = repository::list_mapping_templates(&state.db).await?;
    Ok(rows.into_iter().map(template_row_to_response).collect())
}

/// Save a reusable column mapping template.
pub async fn create_mapping_template(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    payload: CreateColumnMappingTemplateRequest,
) -> AppResult<ColumnMappingTemplateResponse> {
    let name = sanitize_text(&payload.name, 100);
    if name.chars().count() < 2 {
        return Err(AppError::validation_fields(
            "Template name must be at least 2 characters",
            vec![FieldError::with_code(
                "name",
                "TOO_SHORT",
                "Enter a descriptive template name",
            )],
        ));
    }
    let description = payload
        .description
        .as_deref()
        .map(|s| sanitize_text(s, 300))
        .filter(|s| !s.is_empty());
    let worksheet_name = payload
        .worksheet_name
        .as_deref()
        .map(|s| sanitize_text(s, 100))
        .filter(|s| !s.is_empty());

    let mapping_json = serde_json::to_value(&payload.mapping)
        .map_err(|err| AppError::internal(format!("failed to serialize mapping: {err}")))?;
    let is_default = payload.is_default.unwrap_or(false);

    let mut tx = database::begin_tx(&state.db).await?;
    if repository::mapping_template_name_exists_in_tx(&mut tx, &name).await? {
        return Err(AppError::validation_fields(
            "Template name already exists",
            vec![FieldError::with_code(
                "name",
                "NAME_TAKEN",
                "Choose a unique name for this mapping template",
            )],
        ));
    }

    let id = repository::insert_mapping_template(
        &mut tx,
        &name,
        description.as_deref(),
        worksheet_name.as_deref(),
        &mapping_json,
        is_default,
        admin.user_id,
    )
    .await?;

    audit_service::record_in_tx(
        &mut tx,
        AuditEvent::new(actions::IMPORT_MAPPING_TEMPLATE_CREATED, "import_column_mapping")
            .actor(Some(admin.user_id))
            .entity_id(Some(id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "name": name,
                "is_default": is_default,
            })),
    )
    .await?;

    tx.commit().await?;

    let templates = repository::list_mapping_templates(&state.db).await?;
    let created = templates
        .into_iter()
        .find(|t| t.id == id)
        .ok_or_else(|| AppError::internal("created template not found"))?;
    Ok(template_row_to_response(created))
}

/// Delete a saved column mapping template.
pub async fn delete_mapping_template(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    template_id: Uuid,
) -> AppResult<()> {
    let existing_name = repository::list_mapping_templates(&state.db)
        .await?
        .into_iter()
        .find(|t| t.id == template_id)
        .map(|t| t.name);

    let deleted = repository::delete_mapping_template(&state.db, template_id).await?;
    if deleted == 0 {
        return Err(AppError::not_found("Mapping template was not found"));
    }

    let _ = audit_service::record(
        &state.db,
        AuditEvent::new(actions::IMPORT_MAPPING_TEMPLATE_DELETED, "import_column_mapping")
            .actor(Some(admin.user_id))
            .entity_id(Some(template_id))
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "name": existing_name,
            })),
    )
    .await;

    Ok(())
}

// Re-export parser helpers used by unit tests
pub use parser::{parse_non_negative_price, parse_positive_quantity};
