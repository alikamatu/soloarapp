# WessBids Technical Architecture

This document describes the system architecture, backend modular monolith structure, database schema lineage, domain engines (Statistical Price Guard and Invisible Margin Deductions), frontend architecture, and UI design-system invariants.

---

## 1. High-Level System Architecture

WessBids is engineered as a **modular monolith**: a single Rust workspace producing three focused binaries (`auction-backend`, `auction-worker`, and `bootstrap-admin`), paired with a single Next.js 16 web application serving both Administrator and Customer portals behind an Nginx reverse proxy.

```mermaid
flowchart TD
    Browser["Browser (Admin & Customer Portals)<br/>Next.js 16 · React 19 · Motion"] --> Nginx["Nginx 1.27 Reverse Proxy<br/>TLS · Auth Rate Limiting · Security Headers"]
    Nginx -->|"/"| Frontend["Next.js Standalone Server<br/>(Port 3000)"]
    Nginx -->|"/api/v1/*, /health, /ready"| Backend["Rust Axum API (auction-backend)<br/>(Port 8080)"]
    Backend --> PG[("PostgreSQL 17<br/>13 Reversible Migrations")]
    Backend --> Storage[("Object / Local Storage<br/>Immutable Originals & Exports")]
    Backend --> Resend["Resend HTTP API<br/>Verification & Reset Emails"]
    Worker["Rust Background Worker<br/>(auction-worker)"] --> PG
    Worker --> Storage
    CLI["Bootstrap CLI<br/>(bootstrap-admin)"] --> PG
```

### Why Modular Monolith?
- **Transactional Integrity:** Imports, inventory confirmation, bid revisions, snapshots, price observations, and immutable audit logs commit atomically within PostgreSQL transactions—no distributed saga complexity.
- **Operational Simplicity:** Deployable on a single VPS via Docker Compose while keeping strict vertical module boundaries inside `backend/src/modules/`.
- **Exact Financial Precision:** All currency values use PostgreSQL `NUMERIC` mapped to Rust `rust_decimal::Decimal` (never floating-point `f32`/`f64`).

---

## 2. Backend Architecture (`backend/`)

### 2.1 Binaries
1. **`auction-backend` (`src/main.rs`)** — Tokio async HTTP server built with Axum 0.8 serving `/api/v1/*`, `/health`, `/ready`, and optional dev Swagger UI (`/swagger-ui`).
2. **`auction-worker` (`src/bin/worker.rs`)** — Polling background runner (`ImportWorker`, `ExportWorker`) using PostgreSQL job coordination and graceful `SIGINT`/`SIGTERM` shutdown.
3. **`bootstrap-admin` (`src/bin/bootstrap_admin.rs`)** — Idempotent CLI to seed the initial or additional administrator account without exposing a public admin-creation endpoint.

### 2.2 Vertical Module Boundaries
Each domain module under `backend/src/modules/<domain>/` follows a strict layered separation:

| File | Responsibility |
| --- | --- |
| `routes.rs` | Axum route registration mounted under `/api/v1`. |
| `handler.rs` | HTTP extraction (`AuthenticatedUser`, `AdminUser`, `CustomerUser`, `ValidatedJson`, multipart), OpenAPI `#[utoipa::path]` annotations, response wrapping. |
| `service.rs` | Business rules, transaction orchestration, RBAC assertions, statistical calculations, audit logging. |
| `repository.rs` | Parameterized SQLx queries against PostgreSQL (no raw string interpolation). |
| `model.rs` | Database row entities (`sqlx::FromRow`) and domain enums. |
| `dto.rs` | Strongly typed request/response DTOs (`serde`, `utoipa::ToSchema`). |

Active implemented modules: `auth`, `users`, `auctions` (includes `analytics.rs`), `inventory`, `imports` (includes `parser.rs`), `bidding`, `bidders` (offline bidders, names, sale details; includes `naming.rs`), `pricing`, `exports` (includes `generator.rs` and `workbooks.rs`), `results` (includes `history.rs` and `invoices.rs`), and `audit`. Reserved placeholder routers (`notifications`, `reports`) exist in the module tree for future milestones.

### 2.3 HTTP Middleware Pipeline (`backend/src/api/middleware.rs`)
Requests flow through the following Tower / Axum middleware stack (outermost to innermost):

1. **Request ID (`SetRequestIdLayer` + `PropagateRequestIdLayer`)** — Generates UUIDv4 `x-request-id` on every request and propagates it to tracing spans and response headers.
2. **Structured Tracing (`TraceLayer`)** — Logs method, URI, latency, status, and `request_id` (pretty text in dev, structured JSON when `LOG_JSON=true`).
3. **CORS (`build_cors_layer_for_env`)** — Credential-aware CORS exposing `x-request-id`, `x-csrf-token`, and `content-disposition`. Staging/production strictly enforce `CORS_ALLOWED_ORIGINS`; development also permits loopback `http://localhost[:port]` / `http://127.0.0.1[:port]`.
4. **Compression (`CompressionLayer`)** — Gzip compression for API payloads.
5. **Error Normalization (`normalize_error_responses`)** — Guarantees even framework-level rejections serialize into the shared `{ "error": { ... } }` envelope.
6. **Body Limit (`RequestBodyLimitLayer`)** — Computes effective ceiling from `max(MAX_BODY_BYTES, MAX_UPLOAD_BYTES + 1 MiB)` to support large Verizon workbooks while blocking oversized payloads.
7. **Request Timeout (`TimeoutLayer`)** — Enforces `REQUEST_TIMEOUT_SECS` (returns `408 Request Timeout`).
8. **Panic Recovery (`CatchPanicLayer` + `JsonPanicHandler`)** — Converts unexpected panics into safe `500 INTERNAL_ERROR` JSON envelopes with `request_id`.

### 2.4 Request Auth & CSRF Flow

```mermaid
sequenceDiagram
    participant C as Browser Client
    participant API as Axum Handler & Extractors
    participant DB as PostgreSQL

    C->>API: POST /api/v1/auth/login (email/username + password)
    API->>DB: Verify Argon2id hash & account status
    API->>DB: Insert SHA-256(session_token) in user_sessions
    API-->>C: Set-Cookie: auction_session (HttpOnly, SameSite=Lax)<br/>Set-Cookie: csrf_token (Readable by JS)

    C->>API: POST /api/v1/bids/bulk<br/>Cookie: auction_session + csrf_token<br/>Header: X-CSRF-Token: <csrf_token>
    API->>API: Constant-time compare cookie csrf_token == header X-CSRF-Token
    API->>DB: Lookup active non-expired session by SHA-256(auction_session)
    API->>DB: Execute bid transaction + append audit_logs
    API-->>C: 200 OK { "data": ... } + x-request-id
```

---

## 3. Database Schema & Migration Lineage

All schema changes live in `backend/migrations/` as paired reversible `.up.sql` and `.down.sql` migrations validated by `cargo test --test database`.

| # | Migration | Core Tables & Schema Changes |
| --- | --- | --- |
| 01 | `extensions_and_helpers` | Enables `pg_trgm`, `set_updated_at()` trigger function, and `prevent_audit_log_mutation()` immutability trigger. |
| 02 | `auth_and_users` | `roles` (seeded `admin`, `customer`), `users`, `user_sessions`, `password_reset_tokens`. |
| 03 | `auctions_imports_inventory` | `auctions`, `auction_batches`, `original_files`, `imports`, `auction_items`, `item_attributes`. |
| 04 | `bidding_and_pricing` | `bids`, `bid_items`, `bid_revisions`, `price_observations`, `price_profiles`. |
| 05 | `results_exports_notifications_audit` | `auction_results`, `exports`, `notifications`, `audit_logs` (with `BEFORE UPDATE OR DELETE` immutability trigger). |
| 06 | `access_import_errors_and_pricing_thresholds` | `auction_customer_access`, `import_column_mappings`, `import_row_errors`, `pricing_thresholds`. |
| 07 | `registration_and_email_verification` | Adds `username`, `email_verified_at`, policy acceptance columns to `users`; creates `email_verification_tokens`. |
| 08 | `account_status_and_password_policy` | Adds account suspension metadata (`status_reason`, `status_updated_at`, `status_updated_by`) to `users`. |
| 09 | `import_spreadsheet_workspace` | Creates `import_rows` and adds spreadsheet editor state columns to `imports` while keeping `original_files` untouched. |
| 10 | `bidding_sheets_exports_and_winner_snapshots` | Creates `customer_bid_drafts`, `auction_item_tie_overrides`, `export_preferences`, and `highest_bid_snapshots`; extends `bids`, `bid_items`, and `exports` for file-scoped bidding and snapshots. |
| 11 | `bid_price_deductions` | Creates `auction_bid_deductions`; adds invisible deduction & add-back columns to `highest_bid_snapshots` and `auction_results`. |
| 12 | `audit_logs_query_indexes` | Adds composite and GIN/trigram indexes on `audit_logs` for sub-50ms filtering, search, and category aggregations. |
| 13 | `pricing_guard_config_and_tiers` | Extends `pricing_thresholds`, `price_observations`, and `price_profiles` for 3-tier matching (`sku_grade`, `desc_grade`, `category_grade`), typo detection multipliers, and observation exclusion. |
| 14 | `offline_bidders_wess_and_award_invoices` | Creates `bidder_profiles`, `sale_details`, and the `ranked_active_bids` view; adds per-bidder deductions, the winner rule, hand-set Verizon prices, awarded quantities, and new export types. |

---

## 4. Core Domain Engines

### 4.1 Deterministic Statistical Price Guard (`backend/src/modules/pricing/`)
No AI/ML black boxes are used; every warning is deterministic, explainable, and auditable.

1. **Comparable Key Extraction (3-Tier Resolution):**
   - **Tier 1 (`sku_grade`):** Normalized Verizon SKU + Disposition/Grade (highest precision).
   - **Tier 2 (`desc_grade`):** Normalized device model/storage description + Grade.
   - **Tier 3 (`category_grade`):** OEM/Category + Grade (broad fallback).
   - Reconciled Verizon winning observations (`winning_price`) take priority over raw customer submissions (`submitted_bid`) when sample counts meet configured minimums.
2. **Statistical Range & Mistake Detection:**
   - When a profile has sufficient observations (`>= min_sample_size`, default `3`), WessBids computes Q1, Median, Q3, and IQR (`Q3 - Q1`) and sets soft/severe fences (`Q1 - k*IQR`, `Q3 + k*IQR`).
   - When sample size is below the IQR threshold (`1–2` points), a deterministic **±35% fallback band** around the observed median is applied.
   - **Decimal-Shift Typo Detection:** Catches classic 10× / 0.1× entry mistakes (e.g., `$5,500` instead of `$550`, or `$55` instead of `$550`) and surfaces an immediate `severe` warning.
3. **Continuous Learning Loop:**
   - Submitting or revising bids records `submitted_bid` observations; reconciling Verizon Won-Bids records `winning_price` observations and recalculates affected `price_profiles`.
   - Administrators can inspect observations, exclude anomalies (`PATCH /api/v1/pricing/observations/{id}/exclude`), adjust thresholds, or trigger a full recalculation (`POST /api/v1/pricing/recalculate`) from `/admin/settings`.

### 4.2 Invisible Margin Deductions & Add-Back (`backend/src/modules/bidding/`, `exports/`, `results/`)
1. **Precedence:** A hand-set Verizon price comes first, then the bidder's deduction (`customer_id` set), the file's (`import_id` set), and the auction-wide amount (neither set).
2. **Option A Safety Skip Rule:**
   - If `highest_bid > deduction_amount`:
     - `applied_deduction = deduction_amount`
     - `verizon_export_price = highest_bid - deduction_amount`
   - If `highest_bid <= deduction_amount`:
     - `applied_deduction = 0.00` (skipped to prevent negative or zero offers)
     - `verizon_export_price = highest_bid`
     - Lot is flagged in `/admin/bids` with an amber warning badge.
3. **Immutable Snapshots & Award Add-Back:**
   - Every consolidated export persists `highest_bid_snapshots` containing `original_customer_bid`, `applied_deduction`, and `exported_unit_price`.
   - When Verizon returns the Won-Bids sheet, `/api/v1/results/match-won-bids` joins on `Listing Id`, resolves the winning customer, and restores `customer_award_price = verizon_won_price + applied_deduction`.

---

## 5. Frontend Architecture (`frontend/`)

### 5.1 App Router Structure & Session State
- **Single-Origin API Proxy:** `frontend/next.config.ts` rewrites `/api/v1/:path*` to `API_PROXY_TARGET` (default `http://127.0.0.1:8080`) in development; Nginx performs the same routing in Docker/production so `auction_session` and `csrf_token` cookies remain strictly first-party.
- **Typed API Client (`frontend/lib/api.ts`):** Automatically attaches `credentials: "include"`, injects `X-CSRF-Token` from the cookie on `POST`/`PUT`/`PATCH`/`DELETE` requests, normalizes `ApiClientError` with field-level errors and `request_id`, and provides binary download helpers reading `Content-Disposition` filenames.
- **Session & Route Guards:** `SessionProvider` hydrates from `GET /api/v1/auth/me`; `RoleGuard` restricts `/admin/*` and `/design-system` to `admin` and `/customer/*` to `customer`.
- **Unified Split Landing & Auth Shell:** [landing-auth-workspace.tsx](../frontend/components/home/landing-auth-workspace.tsx) powers `/`, `/login`, `/register`, `/reset-password`, and `/verify-email` with directional `AnimatePresence` transitions in the left pane and a persistently mounted 3D-tilted, slide-fading SVG bid sheet on the right.
- **Minimizable AppShell:** [app-shell.tsx](../frontend/components/layout/app-shell.tsx) persists layout mode (`expanded` `240px` ↔ `collapsed` `64px` ↔ `hidden` `0px` Full View) in `localStorage` (`wessbids_sidebar_mode`) using `useSyncExternalStore` and smooth `motion.aside` animations.

### 5.2 Design System Invariants
All UI components (`frontend/components/ui/`) enforce strict architectural consistency:

| Rule | Implementation |
| --- | --- |
| **Typography** | San Francisco (`SF Pro Display` / `SF Pro Text` / `SF Mono`) via CSS tokens; non-bold (`font-normal`) monumental landing display text; `tabular-nums` for all prices, quantities, and counts. |
| **Geometry** | Strict `0px` sharp square corners everywhere (`--radius: 0px`, `rounded-none`). |
| **Surfaces** | Borderless, cardless, shadowless, blur-free, 100% solid opaque surfaces separated strictly by tonal contrast (`--background`, `--muted`, `--secondary`, `--accent`). |
| **Modal Backdrop Exception** | Only `Dialog` and `Sheet` overlays use `bg-black/40`; all other components are strictly opaque. |
| **Theme Support** | Light, Dark (OLED `#000000`), and System (default) themes with pre-hydration init script in `app/layout.tsx` to eliminate FOUC. |
| **Floating Menus** | `DropdownMenu`, `Select`, `Combobox`, `DatePicker`, and `DateRangePicker` portal to `document.body` (`z-[80]`, `position: fixed`) via `useFloatingPosition` so table row menus never clip inside `overflow-x-auto` containers. |
| **Loading & Motion** | Skeleton loaders (`Skeleton`, `PageSkeleton`) cross-fading via `SmoothReveal`; Apple-calibrated motion curves (`APPLE_EASE`, `APPLE_SPRING`, `APPLE_SNAPPY_SPRING`) wrapped in `MotionConfig reducedMotion="user"`. |
