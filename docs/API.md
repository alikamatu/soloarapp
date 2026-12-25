# WessBids REST API Reference

All application endpoints are served under `/api/v1` from the Rust Axum backend (`auction-backend`). Interactive OpenAPI 3.1 documentation is generated automatically via `utoipa` and served in development when `ENABLE_SWAGGER_UI=true`:

- **Swagger UI:** `http://127.0.0.1:8080/swagger-ui` (or `http://localhost:8088/swagger-ui` via Nginx)
- **OpenAPI JSON:** `http://127.0.0.1:8080/api-docs/openapi.json`

---

## 1. Authentication, Cookies & CSRF Contract

- **Session Cookie (`auction_session`):** `HttpOnly`, `SameSite=Lax`, `Secure` in production (`SESSION_COOKIE_SECURE=true`). Stores an opaque 32-byte random token; PostgreSQL stores only its SHA-256 hash.
- **CSRF Cookie (`csrf_token`):** Readable by browser JavaScript; must be echoed in the `X-CSRF-Token` request header on all state-changing requests (`POST`, `PUT`, `PATCH`, `DELETE`) for authenticated endpoints.
- **Request Correlation:** Every response includes `x-request-id` (UUIDv4). Pass it back when debugging or locating records in `audit_logs` / server logs.
- **Role Access Legend:**
  - `Public` — No authentication required.
  - `Auth` — Any authenticated active user (`admin` or `customer`).
  - `Customer` — Authenticated `customer` role only.
  - `Admin` — Authenticated `admin` role only.

---

## 2. Standard JSON Envelopes

### Single Resource (`ApiResponse<T>`)
```json
{
  "data": { "...": "..." }
}
```

### Paginated List (`PaginatedResponse<T>`)
```json
{
  "data": [ { "...": "..." } ],
  "pagination": {
    "page": 1,
    "per_page": 25,
    "total": 142,
    "total_pages": 6
  }
}
```

### Error Envelope (`ErrorResponse`)
```json
{
  "error": {
    "code": "VALIDATION_ERROR",
    "message": "One or more fields failed validation",
    "fields": [
      { "field": "password", "message": "Password must be at least 12 characters", "code": "PASSWORD_TOO_SHORT" }
    ],
    "request_id": "f0c16cda-86a6-4911-80a3-34a88efc797f"
  }
}
```

| HTTP Status | Typical Error Codes |
| --- | --- |
| `400` | `BAD_REQUEST`, `INVALID_JSON`, `INVALID_QUERY`, `INVALID_PATH` |
| `401` | `UNAUTHORIZED`, `INVALID_CREDENTIALS`, `SESSION_EXPIRED` |
| `403` | `FORBIDDEN`, `CSRF_INVALID`, `ACCOUNT_SUSPENDED`, `EMAIL_NOT_VERIFIED` |
| `404` | `NOT_FOUND` |
| `409` | `CONFLICT`, `DUPLICATE_RESOURCE` |
| `413` | `PAYLOAD_TOO_LARGE` |
| `422` | `VALIDATION_ERROR` |
| `429` | `RATE_LIMITED` |
| `500` / `503` | `INTERNAL_ERROR`, `SERVICE_UNAVAILABLE` |

---

## 3. Operational Probes

| Method | Path | Access | Purpose |
| --- | --- | --- | --- |
| `GET` | `/health` | Public | Liveness probe (service name, version, environment). |
| `GET` | `/ready` | Public | Readiness probe verifying live PostgreSQL connectivity (`SELECT 1`). |
| `GET` | `/api/v1/health` | Public | Versioned liveness probe. |

---

## 4. Authentication & Account Self-Service (`/api/v1/auth/*`)

| Method | Path | Access | Purpose |
| --- | --- | --- | --- |
| `POST` | `/api/v1/auth/login` | Public | Authenticate by email or username + password; sets `auction_session` and `csrf_token` cookies. |
| `POST` | `/api/v1/auth/register` | Public | Customer self-registration (email, username, password, confirm password, terms & privacy acceptance); sends Resend verification email. |
| `POST` | `/api/v1/auth/verify-email` | Public | Confirm email using raw verification token. |
| `POST` | `/api/v1/auth/resend-verification` | Public | Resend verification email (anti-enumeration safe response). |
| `POST` | `/api/v1/auth/forgot-password` | Public | Send single-use password reset link via Resend. |
| `POST` | `/api/v1/auth/reset-password/verify-token` | Public | Pre-validate a reset token and return its expiration timestamp. |
| `POST` | `/api/v1/auth/reset-password` | Public | Complete password reset and revoke existing sessions. |
| `POST` | `/api/v1/auth/logout` | Auth | Revoke current session and clear auth cookies. |
| `GET` | `/api/v1/auth/me` | Auth | Fetch current authenticated user profile. |
| `PATCH` | `/api/v1/auth/me` | Auth | Update current user profile details. |
| `GET` | `/api/v1/auth/sessions` | Auth | List active sessions for the current user. |
| `DELETE` | `/api/v1/auth/sessions/{session_id}` | Auth | Revoke a specific active session. |
| `POST` | `/api/v1/auth/change-password` | Auth | Change password (requires current password). |

---

## 5. User Management (`/api/v1/users/*`)

| Method | Path | Access | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/v1/users` | Admin | List/search users with pagination, role, and status filters. |
| `POST` | `/api/v1/users` | Admin | Create a `customer` (default) or `admin` account. |
| `GET` | `/api/v1/users/stats` | Admin | Aggregate user counts by role and status. |
| `POST` | `/api/v1/users/bulk-status` | Admin | Bulk activate or suspend multiple accounts (protects self & last active admin). |
| `GET` | `/api/v1/users/{id}` | Admin | Fetch detailed user record. |
| `PATCH` | `/api/v1/users/{id}` | Admin | Update user profile, email, username, or role. |
| `PATCH` | `/api/v1/users/{id}/status` | Admin | Activate or suspend a user with optional reason; notifies via Resend and revokes sessions on suspension. |
| `GET` | `/api/v1/users/{id}/sessions` | Admin | Inspect active sessions for a user. |
| `DELETE` | `/api/v1/users/{id}/sessions/{session_id}` | Admin | Revoke one user session. |
| `POST` | `/api/v1/users/{id}/revoke-sessions` | Admin | Force sign-out across all user sessions. |
| `POST` | `/api/v1/users/{id}/send-password-reset` | Admin | Send an administrator-initiated password reset link via Resend. |
| `POST` | `/api/v1/users/{id}/resend-verification` | Admin | Resend email verification link to a pending user. |
| `GET` | `/api/v1/users/{id}/activity` | Admin | List recent audit activity tied to a user. |

---

## 6. Auctions, Batches & Analytics (`/api/v1/auctions/*`)

| Method | Path | Access | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/v1/auctions` | Auth | List auctions (admins see all; customers see only authorized published/closed auctions). |
| `POST` | `/api/v1/auctions` | Admin | Create a new draft auction event. |
| `GET` | `/api/v1/auctions/summary` | Admin | Dashboard KPI counts, closing auctions, and recent platform activity. |
| `GET` | `/api/v1/auctions/analytics` | Admin | Dashboard analytics: daily bid activity, auction performance, top buyers, and inventory demand breakdown. |
| `GET` | `/api/v1/auctions/{id}` | Auth | Fetch auction detail and batches (RBAC-scoped). |
| `PATCH` | `/api/v1/auctions/{id}` | Admin | Edit auction title, dates, timezone, or access scope. |
| `DELETE` | `/api/v1/auctions/{id}` | Admin | Delete an unpublished draft auction. |
| `POST` | `/api/v1/auctions/{id}/publish` | Admin | Publish auction and optional batches to authorized customers. |
| `POST` | `/api/v1/auctions/{id}/close` | Admin | Close bidding on an active auction. |
| `POST` | `/api/v1/auctions/{id}/archive` | Admin | Archive a closed auction for long-term retention. |
| `GET` | `/api/v1/auctions/{id}/batches` | Auth | List batches for an auction. |
| `POST` | `/api/v1/auctions/{id}/batches` | Admin | Create a new batch inside an auction. |
| `PATCH` | `/api/v1/auctions/{id}/batches/{batch_id}` | Admin | Update batch metadata. |
| `DELETE` | `/api/v1/auctions/{id}/batches/{batch_id}` | Admin | Delete a draft batch. |
| `POST` | `/api/v1/auctions/{id}/batches/{batch_id}/publish` | Admin | Publish a specific batch. |
| `POST` | `/api/v1/auctions/{id}/batches/{batch_id}/close` | Admin | Close a specific batch. |
| `GET` | `/api/v1/auctions/{id}/access` | Admin | Fetch customer allowlist for an invite-only auction. |
| `PUT` | `/api/v1/auctions/{id}/access` | Admin | Replace customer allowlist for an auction. |

---

## 7. Workbook Imports & Spreadsheet Workspace (`/api/v1/imports/*`)

| Method | Path | Access | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/v1/imports` | Admin | List uploaded workbooks (filterable by auction/batch/status). |
| `POST` | `/api/v1/imports` | Admin | Multipart upload of `.xlsx`, `.xls`, or `.csv` workbook; retains immutable original file and parses rows. |
| `GET` | `/api/v1/imports/{id}` | Admin | Fetch import metadata, columns, worksheets, mapping, and error counts. |
| `DELETE` | `/api/v1/imports/{id}` | Admin | Delete an unconfirmed import workspace. |
| `GET` | `/api/v1/imports/{id}/rows` | Admin | Paginated editable spreadsheet grid rows. |
| `POST` | `/api/v1/imports/{id}/rows` | Admin | Append a new row in the spreadsheet editor. |
| `PATCH` | `/api/v1/imports/{id}/rows/{row_id}` | Admin | Edit cell values on a spreadsheet row. |
| `POST` | `/api/v1/imports/{id}/columns` | Admin | Add a new column to the editable sheet. |
| `PATCH` | `/api/v1/imports/{id}/columns` | Admin | Rename a column header. |
| `POST` | `/api/v1/imports/{id}/columns/remove` | Admin | Remove a column from the editable sheet. |
| `PATCH` | `/api/v1/imports/{id}/worksheet` | Admin | Switch active worksheet on a multi-sheet Excel workbook. |
| `PUT` | `/api/v1/imports/{id}/mapping` | Admin | Update semantic column mapping (`source_item_id` → `Listing Id`, `offer_price_column` → `Unit Offer Price`, etc.). |
| `POST` | `/api/v1/imports/{id}/validate` | Admin | Re-run parsing, normalization, and duplicate `Listing Id` validation. |
| `POST` | `/api/v1/imports/{id}/reset` | Admin | Reset edited grid back to the preserved original uploaded file. |
| `GET` | `/api/v1/imports/{id}/preview` | Admin | Preview normalized `auction_items` before confirmation. |
| `GET` | `/api/v1/imports/{id}/errors` | Admin | List row-level validation and duplicate errors. |
| `GET` | `/api/v1/imports/{id}/errors/export` | Admin | Download validation errors as CSV. |
| `GET` | `/api/v1/imports/{id}/original` | Admin | Download the unmodified archived original workbook. |
| `GET` | `/api/v1/imports/{id}/export` | Admin | Download the edited workspace converted to `csv` or `xlsx` (`?format=csv\|xlsx`). `version=bid_sheet` returns the seven-column sheet for bidders. |
| `POST` | `/api/v1/imports/{id}/confirm` | Admin | Commit validated rows into `auction_items` & `item_attributes`. |
| `GET` | `/api/v1/imports/mappings` | Admin | List saved reusable column mapping templates. |
| `POST` | `/api/v1/imports/mappings` | Admin | Save a reusable column mapping template. |
| `DELETE` | `/api/v1/imports/mappings/{mapping_id}` | Admin | Delete a column mapping template. |

---

## 8. Inventory (`/api/v1/auctions/{id}/items*`, `/api/v1/items/*`)

| Method | Path | Access | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/v1/auctions/{id}/items` | Auth | Paginated inventory search and filtering (batch, category, grade, search query). |
| `GET` | `/api/v1/auctions/{id}/items/facets` | Auth | Distinct batch, category, and grade facet counts for filters. |
| `GET` | `/api/v1/items/{id}` | Auth | Detailed item inspection including attributes and price reference context. |
| `PATCH` | `/api/v1/items/{id}` | Admin | Update published inventory item metadata or availability status. |

---

## 9. Bidding, Aggregation & Invisible Deductions

### Customer Sheet Bidding
| Method | Path | Access | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/v1/auctions/{auction_id}/bid-sheets` | Customer | List published Verizon bid sheets in an auction with draft/submitted counts. |
| `GET` | `/api/v1/auctions/{auction_id}/bid-sheets/{import_id}/rows` | Customer | Fetch Excel-grid rows for a bid sheet along with the customer's draft and submitted `Unit Offer Price`. |
| `PUT` | `/api/v1/auctions/{auction_id}/bid-sheets/{import_id}/drafts` | Customer | Auto-save draft unit offer prices for a sheet. |
| `POST` | `/api/v1/auctions/{auction_id}/bid-sheets/{import_id}/import-prices` | Customer | Upload an offline-filled `.xlsx`/`.csv` file to populate `Unit Offer Price` drafts by `Listing Id`. |
| `POST` | `/api/v1/bids/sheets/{import_id}/submit` | Customer | Submit or revise bids for a single bid sheet (attaches username & logs `bid_revisions`). |
| `POST` | `/api/v1/bids/bulk` | Customer | Bulk-submit bids across multiple sheets in one transaction. |
| `GET` | `/api/v1/bids/my-files` | Customer | List the customer's submitted bid files. |
| `GET` | `/api/v1/bids/my-files/{import_id}/download` | Customer | Download the customer's own submitted sheet (`.xlsx` or `.csv`) with `Customer Username` column attached. |
| `GET` | `/api/v1/bids/my-bids` | Customer | Paginated list of the customer's submitted lot bids. |
| `DELETE` | `/api/v1/bids/items/{bid_item_id}` | Customer | Withdraw a submitted bid item before auction close. |
| `GET` | `/api/v1/bids/items/{bid_item_id}/revisions` | Auth | Inspect revision history for a bid item (owner or admin). |

### Administrator Bid Aggregation, Ties & Deductions
| Method | Path | Access | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/v1/admin/auctions/{auction_id}/bid-overview` | Admin | Per-file submission summary, active bidder counts, and deduction coverage. |
| `GET` | `/api/v1/admin/auctions/{auction_id}/deductions` | Admin | Retrieve auction-wide, per-file, and per-bidder deductions, the winner rule, and how many lots the other rule would change. |
| `PUT` | `/api/v1/admin/auctions/{auction_id}/deductions` | Admin | Save deductions. Omitted `global_deduction` or `file_deductions` are cleared; omitted `customer_deductions` or `winner_rule` are kept. |
| `DELETE` | `/api/v1/admin/auctions/{auction_id}/deductions` | Admin | Clear deductions for an auction. |
| `GET` | `/api/v1/admin/auctions/{auction_id}/aggregated-bids` | Admin | Paginated highest bid per `Listing Id` including tie flag, price outlier status, applied deduction, Option A skip warning, and net Verizon price. |
| `GET` | `/api/v1/admin/auctions/{auction_id}/bid-sheets/{import_id}/customers/{customer_id}` | Admin | Preview an individual customer's submitted bid sheet rows. |
| `GET` | `/api/v1/admin/auctions/{auction_id}/bid-sheets/{import_id}/customers/{customer_id}/download` | Admin | Download an individual customer's submitted bid sheet (`.xlsx` / `.csv`). |
| `GET` | `/api/v1/admin/bid-items/{auction_item_id}/competing` | Admin | Inspect all competing customer bids on a single `Listing Id`. |
| `PUT` | `/api/v1/admin/bid-items/{auction_item_id}/tie-override` | Admin | Select the winning bid. A bid that is not the highest needs `force: true`. |
| `DELETE` | `/api/v1/admin/bid-items/{auction_item_id}/tie-override` | Admin | Return to the automatic winner. |
| `PUT` | `/api/v1/admin/bid-items/{auction_item_id}/submission-price` | Admin | Set the Verizon price by hand (`unit_price`), or `null` to use the commission. It cannot exceed the winning bid. |

### Offline Bidders & Sale Details
| Method | Path | Access | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/v1/admin/bidders` | Admin | List bidders with the names used on files and invoices. |
| `POST` | `/api/v1/admin/bidders` | Admin | Add an offline bidder. |
| `PUT` | `/api/v1/admin/bidders/{customer_id}` | Admin | Edit names. `login_email` turns an offline bidder into a platform customer. |
| `POST` | `/api/v1/admin/auctions/{auction_id}/offline-bids/preview` | Admin | Read a returned sheet without saving it (multipart `file`). |
| `POST` | `/api/v1/admin/auctions/{auction_id}/offline-bids` | Admin | Save a returned sheet, replacing that bidder's bids on the sale. |
| `PUT` | `/api/v1/admin/auctions/{auction_id}/bid-sheets/{import_id}/customers/{customer_id}/bids` | Admin | Add, change, or remove a bidder's bids by hand. |
| `DELETE` | `/api/v1/admin/auctions/{auction_id}/bid-sheets/{import_id}/customers/{customer_id}/bids` | Admin | Remove all of a bidder's bids on a sale. |
| `GET` | `/api/v1/admin/auctions/{auction_id}/sales` | Admin | List sale codes, Verizon lot numbers, and invoice dates. |
| `PUT` | `/api/v1/admin/auctions/{auction_id}/sales/{import_id}` | Admin | Edit a sale's details. |

---

## 10. Deterministic Statistical Price Guard (`/api/v1/pricing/*`)

| Method | Path | Access | Purpose |
| --- | --- | --- | --- |
| `POST` | `/api/v1/pricing/validate` | Auth | Validate a batch of `(auction_item_id, unit_offer_price)` entries against 3-tier statistical profiles and typo detectors. |
| `GET` | `/api/v1/pricing/items/{auction_item_id}` | Auth | Fetch the matched statistical price range summary (`tier`, median, Q1/Q3, sample count) for an item. |
| `GET` | `/api/v1/pricing/thresholds` | Admin | Read global Price Guard sensitivity multipliers and sample thresholds. |
| `PUT` | `/api/v1/pricing/thresholds` | Admin | Update Price Guard thresholds and enable/disable rules. |
| `GET` | `/api/v1/pricing/profiles` | Admin | Paginated list of learned `price_profiles` across `sku_grade`, `desc_grade`, and `category_grade`. |
| `POST` | `/api/v1/pricing/recalculate` | Admin | Trigger full recalculation of `price_profiles` from non-excluded `price_observations`. |
| `GET` | `/api/v1/pricing/profiles/{id}/observations` | Admin | Inspect underlying historical observations for a price profile. |
| `PATCH` | `/api/v1/pricing/observations/{id}/exclude` | Admin | Exclude or re-include an outlier observation and recalculate its profile. |

---

## 11. Consolidated Exports & Winner Snapshots (`/api/v1/exports/*`)

| Method | Path | Access | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/v1/exports/settings` | Admin | Get saved default export settings (format, excluded columns, unbid row mode, apply deductions). |
| `PUT` | `/api/v1/exports/settings` | Admin | Persist default export settings. |
| `GET` | `/api/v1/exports/columns` | Admin | List available exportable columns for a target auction/sheet. |
| `GET` | `/api/v1/exports` | Admin | List generated export jobs and downloadable artifacts. |
| `POST` | `/api/v1/exports` | Admin | Generate a custom-named CSV or Excel export (aggregated highest-bid, `wess_submission`, `verizon_sheet`, or customer-level) and record `highest_bid_snapshots`. |
| `GET` | `/api/v1/exports/{id}` | Admin | Get metadata for an export record. |
| `GET` | `/api/v1/exports/{id}/download` | Admin | Download the generated `.xlsx` or `.csv` file. |
| `GET` | `/api/v1/exports/{id}/snapshots` | Admin | Inspect immutable `highest_bid_snapshots` recorded for an export. |
| `GET` | `/api/v1/exports/{id}/snapshots/download` | Admin | Download the snapshot ledger (includes original customer bid, invisible deduction, and Verizon price). |

---

## 12. Results, Winner Matching & Customer History (`/api/v1/results/*`)

| Method | Path | Access | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/v1/results` | Admin | List reconciled auction results with search and status filters. |
| `POST` | `/api/v1/results/match-won-bids` | Admin | Upload Verizon's returned Won-Bids `.xlsx`/`.csv`, match against `highest_bid_snapshots`, add back invisible deductions, persist `auction_results`, and update `price_observations`. |
| `GET` | `/api/v1/results/auctions/{auction_id}/winners` | Admin | Per-customer awarded lots and billing totals for an auction. |
| `GET` | `/api/v1/results/auctions/{auction_id}/winners/download` | Admin | Download per-customer winner breakdown as CSV or Excel. |
| `PUT` | `/api/v1/results/{result_id}/outcome` | Admin | Correct a result (`won` or `lost`, price, units). |
| `GET` | `/api/v1/results/auctions/{auction_id}/invoices` | Admin | List Award Invoices, one per winner per sale. |
| `GET` | `/api/v1/results/invoices/{import_id}/{customer_id}/download` | Admin | Download an Award Invoice (`.xlsx`). |
| `GET` | `/api/v1/results/my-invoices` | Customer | List the caller's own Award Invoices. |
| `GET` | `/api/v1/results/my-invoices/{import_id}/download` | Customer | Download one of the caller's own Award Invoices. |
| `GET` | `/api/v1/results/my-history` | Customer | Personal auction history summary, auction rollups, and won/lost/pending item outcomes. |
| `GET` | `/api/v1/results/my-history/download` | Customer | Download personal bid & award history as CSV or Excel. |

---

## 13. Immutable Audit Logs (`/api/v1/audit-logs/*`)

| Method | Path | Access | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/v1/audit-logs` | Admin | Paginated forensic audit log search (filter by category, severity, action, actor, target, date range, request ID, or free text). |
| `GET` | `/api/v1/audit-logs/summary` | Admin | Event counts by category and severity for the console summary bar. |
| `GET` | `/api/v1/audit-logs/export` | Admin | Export filtered audit logs as CSV or Excel (`?format=csv\|xlsx`); records a self-audit event. |
| `GET` | `/api/v1/audit-logs/{id}` | Admin | Full forensic detail including structured JSON metadata diff, actor details, IP, and `request_id`. |
