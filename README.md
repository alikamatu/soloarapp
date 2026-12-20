# Verizon Auction Management Platform

Centralized platform for managing daily Verizon auction Excel workbooks, publishing verified inventory to authorized customers, collecting individual and bulk bids, providing deterministic statistical price warnings (no AI/ML), generating consolidated Excel workbooks, and retaining auction results and immutable audit logs.

See [docs/ProjectOV.md](docs/ProjectOV.md) for the full system architecture, domain specifications, and open business decisions.

## Architecture & Tech Stack

This project is structured as a **modular monolith** with a single Rust codebase (HTTP API + background worker binaries) and a single Next.js web application (Admin + Customer portals):

| Layer | Technology |
| --- | --- |
| Backend API & Worker | Rust, Axum 0.8, Tokio 1, Serde, Tower-HTTP 0.6 |
| Database & Migrations | PostgreSQL 17, SQLx 0.8 (reversible migrations, `rust_decimal`, `pg_trgm`) |
| API Docs | `utoipa` + vendored Swagger UI (`/swagger-ui`, `/api-docs/openapi.json`) |
| Frontend | Next.js 16 (App Router, standalone build), React 19, TypeScript 5 |
| UI & Validation | Tailwind CSS v4, shadcn/ui conventions, Lucide icons, Zod |
| Deployment | Docker Compose, Nginx reverse proxy (auth rate limiting + TLS template) |

## Repository Structure

```text
.
├── backend/                  # Rust modular monolith (auction-backend + auction-worker)
│   ├── Cargo.toml
│   ├── Dockerfile
│   ├── build.rs              # Triggers rebuilds when migrations change
│   ├── .env.example
│   ├── migrations/           # 6 reversible SQLx migrations (.up.sql / .down.sql)
│   ├── src/
│   │   ├── main.rs           # HTTP API entry point (auction-backend)
│   │   ├── bin/worker.rs     # Background worker entry point (auction-worker)
│   │   ├── lib.rs            # Shared tracing & graceful shutdown
│   │   ├── config/           # Typed environment settings & SQLx pool/migrator
│   │   ├── api/              # Router, middleware, JSON extractors, response/error mapping, OpenAPI
│   │   ├── modules/          # 12 domain modules (auth, users, auctions, inventory, bidding, pricing, imports, exports, results, notifications, audit, reports)
│   │   ├── shared/           # ErrorCode, FieldError, AppError, ApiResponse, PaginatedResponse, Pagination
│   │   └── workers/          # PostgreSQL-backed ImportWorker & ExportWorker foundations
│   └── tests/                # Health, database/migration, and response/error integration tests
├── frontend/                 # Next.js 16 Admin & Customer web application
│   ├── app/
│   │   ├── (auth)/           # /login, /reset-password
│   │   ├── admin/            # 11 administrator portal routes
│   │   └── customer/         # 8 customer portal routes
│   ├── components/           # ui/, forms/, tables/, layout/
│   ├── hooks/                # Session hook wired to /api/v1/auth/me
│   ├── lib/                  # Cookie/CSRF API client, auth helpers, Zod schemas, utilities
│   ├── types/                # Shared API & domain TypeScript contracts
│   └── styles/               # Tailwind CSS v4 + shadcn/ui theme tokens
├── docker/
│   ├── nginx/                # default.conf (dev) & https.conf.example (production TLS)
│   └── postgres/             # init-databases.sql (creates verizon_auction_test)
├── docs/
│   └── ProjectOV.md          # System architecture & technical recommendations
├── docker-compose.yml        # Local full-stack orchestration
├── docker-compose.prod.yml   # Single-VPS production override
└── .env.example              # Root Docker Compose environment template
```

## Prerequisites

- **Docker & Docker Compose** (for PostgreSQL and/or full containerized stack)
- **Rust toolchain** (`rustup`, stable Rust + `cargo`) and optional `sqlx-cli` (`cargo install sqlx-cli --no-default-features --features rustls,postgres`)
- **Node.js 22+** and **pnpm 12+** (for local frontend development)

## Quick Start

### Option 1: Full Stack with Docker Compose

```bash
cp .env.example .env
docker compose up -d --build
```

Services available locally:

- **Web App (via Nginx):** `http://localhost:8088`
- **API Base (via Nginx):** `http://localhost:8088/api/v1`
- **Swagger UI (dev):** `http://localhost:8088/swagger-ui`
- **Health / Readiness:** `http://localhost:8088/health` and `http://localhost:8088/ready`

### Option 2: Native Local Development (PostgreSQL in Docker)

1. **Start PostgreSQL** (creates both `verizon_auction` and `verizon_auction_test` in UTC):
   ```bash
   docker compose up -d postgres
   ```

2. **Configure and run the Rust backend:**
   ```bash
   cd backend
   cp .env.example .env
   sqlx migrate run
   cargo run --bin auction-backend
   ```
   *(Optional: set `DB_RUN_MIGRATIONS=true` in `backend/.env` to apply migrations automatically on startup, and run `cargo run --bin auction-worker` in a second terminal for background job workers.)*

3. **Configure and run the Next.js frontend:**
   ```bash
   cd frontend
   cp .env.example .env.local
   pnpm install
   pnpm dev
   ```
   Frontend runs at `http://localhost:3000` targeting `http://127.0.0.1:8080/api/v1`.

## Database & Migrations

All schema changes are managed as paired reversible SQLx migrations in `backend/migrations/`:

1. `20261220000001_extensions_and_helpers` — `pg_trgm`, `set_updated_at()`, immutable audit trigger
2. `20261220000002_auth_and_users` — `roles` (seeded `admin`, `customer`), `users`, `user_sessions`, `password_reset_tokens`
3. `20261220000003_auctions_imports_inventory` — `auctions`, `auction_batches`, `original_files`, `imports`, `auction_items`, `item_attributes`
4. `20261220000004_bidding_and_pricing` — `bids`, `bid_items`, `bid_revisions`, `price_observations`, `price_profiles`
5. `20261220000005_results_exports_notifications_audit` — `auction_results`, `exports`, `notifications`, `audit_logs`
6. `20261220000006_access_import_errors_and_pricing_thresholds` — `auction_customer_access`, `import_column_mappings`, `import_row_errors`, `pricing_thresholds`

Common SQLx commands (from `backend/`):

```bash
sqlx migrate run      # Apply pending migrations
sqlx migrate info     # Inspect migration status
sqlx migrate revert   # Roll back the last applied migration
```

## Shared API Contract

All versioned endpoints live under `/api/v1` and use a consistent JSON envelope across backend and frontend:

- **Single resource:** `{ "data": { ... } }`
- **Paginated list:** `{ "data": [ ... ], "pagination": { "page", "per_page", "total", "total_pages" } }`
- **Errors:** `{ "error": { "code", "message", "fields"?: [{ "field", "message", "code"? }], "details"?, "request_id"? } }`
- **Correlation & security:** Every response includes `x-request-id`. Mutating requests from the browser send `credentials: "include"` and `X-CSRF-Token`.

## Testing & Verification

### Backend

```bash
cd backend
cargo check
cargo test

# Run live PostgreSQL migration, rollback, trigger, and /ready integration test:
TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/verizon_auction_test \
  cargo test --test database -- --ignored
```

### Frontend

```bash
cd frontend
pnpm lint
pnpm typecheck
pnpm build
```

## Production VPS Deployment

1. Prepare a production `.env` file (strong `POSTGRES_PASSWORD`, production `CORS_ALLOWED_ORIGINS`, S3 object storage credentials, and `SESSION_COOKIE_DOMAIN` if applicable).
2. Create `docker/nginx/prod.conf` from `docker/nginx/https.conf.example`, configure your `server_name`, and place TLS certificates in `docker/nginx/certs/`.
3. Launch with the production Compose override (exposes only Nginx on ports `80` and `443`, enforces `APP_ENV=production`, `LOG_JSON=true`, `SESSION_COOKIE_SECURE=true`, and disables Swagger UI):

```bash
docker compose -f docker-compose.yml -f docker-compose.prod.yml up -d --build
```
