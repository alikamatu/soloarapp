# WessBids

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="frontend/public/brand/wessbids-logo-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="frontend/public/brand/wessbids-logo-light.svg" />
    <img alt="WessBids" src="frontend/public/brand/wessbids-logo-light.svg" height="44" />
  </picture>
</p>

**WessBids** is a wholesale auction and bidding platform built to manage daily Verizon auction workbooks end to end—from Excel/CSV intake and live spreadsheet editing, to authorized customer sheet bidding with deterministic statistical price protection, administrator bid aggregation with invisible margin deductions, customizable CSV/Excel exports, Verizon won-bid reconciliation, and an immutable forensic audit trail.

The live application is available at [https://solar.verndly.com](https://solar.verndly.com).

---

## Screenshots

Dark-theme captures of the live product. Account emails and customer identifiers are redacted.

### Landing page (`/`)

Sign In entry point with Administrator and Customer portal cards.

![Landing page with Sign In and portal cards](docs/screenshots/01-home.png)

### Sign In (`/login`)

Administrator and customer sign-in form.

![Sign In form](docs/screenshots/02-login.png)

### Auction Dashboard (`/admin/dashboard`)

Stat cards, live auction status, and recent platform activity.

![Auction Dashboard with stat cards, live auction, and recent activity](docs/screenshots/03-admin-dashboard.png)

### Auction Management (`/admin/auctions`)

Auction list with lifecycle filters and schedule details.

![Auction Management list with filters](docs/screenshots/04-admin-auctions.png)

### Excel & CSV Imports (`/admin/imports`)

Workbook upload dropzone and import history.

![Excel and CSV Imports page with upload dropzone](docs/screenshots/05-admin-imports.png)

### Customers & Accounts (`/admin/customers`)

Administrator and customer account list with status, sessions, and last sign-in.

![Customers and Accounts list](docs/screenshots/06-admin-customers.png)

### Administrator Settings (`/admin/settings`)

Appearance, account profile, password security, and active sessions.

![Administrator Settings for appearance, profile, and security](docs/screenshots/07-admin-settings.png)

### UI Component Library (`/design-system`)

Shared buttons, inputs, alerts, selectors, and calendar controls.

![UI Component Library](docs/screenshots/08-design-system.png)

---

## Key Capabilities

| Domain | Capabilities |
| --- | --- |
| **Authentication & Users** | Cookie-based server-side sessions (`HttpOnly`), CSRF double-submit protection, Argon2id password hashing, customer self-registration with Resend email verification, password reset links, admin account lifecycle (create admin/customer, suspend/reactivate, session revocation), and `bootstrap-admin` CLI. |
| **Auctions & Access Control** | Draft → Published → Closed → Archived lifecycle, daily auction batches, public vs. invite-only customer allowlists, live KPI dashboard, and interactive bid/revenue analytics. |
| **Excel/CSV Import Workspace** | Drag-and-drop `.xlsx`/`.xls`/`.csv` upload with immutable original file retention, worksheet switching, in-browser spreadsheet editor (add/rename/remove columns, add/edit rows), auto-mapping (`Listing Id`, `Unit Offer Price`, OEM, Disposition, Description, Qty), saved mapping templates, duplicate detection, and format conversion. |
| **Customer Excel-Grid Bidding** | File-by-file spreadsheet bidding interface mirroring uploaded Verizon sheets with editable `Unit Offer Price`, auto-saved drafts, optional offline filled-sheet upload, per-file or bulk submission, pre-close bid revisions with history, and downloadable customer bid files with username tracking. |
| **Statistical Price Guard** | Deterministic (non-AI/ML) 3-tier historical pricing engine (`SKU + Grade` → `Description + Grade` → `Category + Grade`) using IQR fences, ±35% fallback bounds, and decimal-shift typo detection to flag mispriced bids inline before submission and highlight outliers for administrators. |
| **Bid Aggregation & Invisible Deductions** | Real-time highest-bid aggregation per `Listing Id`, earliest-timestamp tie breaking with admin manual overrides, configurable auction-wide or per-file fixed dollar deductions (with Option A safety skip when bid ≤ deduction), and automatic add-back upon Verizon award reconciliation. |
| **Exports & Winner Reconciliation** | Custom-named CSV/Excel exports (aggregated highest-bid workbook or individual customer sheets), column exclusion builder with persisted admin defaults, immutable `highest_bid_snapshots`, and Verizon Won-Bids uploader to match individual customer winners and populate `/customer/history`. |
| **Immutable Audit Console** | PostgreSQL trigger-protected append-only `audit_logs` recording auth, security, admin mutations, imports, bid diffs, deductions, exports, and winner matching with search, category/severity filters, forensic detail drawer, and CSV/Excel export. |

---

## Tech Stack

| Layer | Technology |
| --- | --- |
| **Backend API & Workers** | Rust (2021 edition), Axum 0.8, Tokio 1, Serde, Tower / Tower-HTTP 0.6, `rust_decimal`, `argon2`, `calamine`, `rust_xlsxwriter`, `csv` |
| **Database** | PostgreSQL 17, SQLx 0.8 (13 paired reversible `.up.sql` / `.down.sql` migrations, `pg_trgm`, `rust_decimal`) |
| **API Documentation** | `utoipa` 5 + vendored Swagger UI (`/swagger-ui`, `/api-docs/openapi.json`) |
| **Transactional Email** | Resend HTTP API (`POST /emails`) with zero-config development log fallback |
| **Frontend** | Next.js 16 (App Router, standalone output), React 19, TypeScript 5, Tailwind CSS v4, Motion (`motion/react`), Lucide icons, Zod |
| **Infrastructure** | Docker Compose, Nginx 1.27 reverse proxy (auth rate limiting + TLS production template) |

---

## Documentation Index

| Document | Description |
| --- | --- |
| [docs/OVERVIEW.md](docs/OVERVIEW.md) | Product overview, user roles, end-to-end wholesale bidding workflow, and portal route map. |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Modular monolith architecture, middleware pipeline, database schema & migrations, statistical price guard, invisible deductions, and frontend design system. |
| [docs/API.md](docs/API.md) | Complete REST API reference (`/api/v1`), auth/CSRF contract, JSON envelopes, and error codes. |
| [docs/DEVELOPMENT_AND_DEPLOYMENT.md](docs/DEVELOPMENT_AND_DEPLOYMENT.md) | Local development setup, `bootstrap-admin`, environment variables, database commands, testing, production VPS deployment, and troubleshooting. |
| [docs/ProjectOV.md](docs/ProjectOV.md) | Original system specification, domain model design notes, and architectural decision record. |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Contribution workflow, Rust & TypeScript standards, strict UI design-system rules, and PR verification checklist. |
| [SECURITY.md](SECURITY.md) | Security architecture, threat mitigations, secret management, and vulnerability disclosure policy. |

---

## Repository Structure

```text
.
├── backend/                          # Rust modular monolith
│   ├── Cargo.toml                    # Binaries: auction-backend, auction-worker, bootstrap-admin
│   ├── Dockerfile
│   ├── build.rs                      # Triggers recompilation when SQL migrations change
│   ├── .env.example
│   ├── migrations/                   # 13 paired reversible SQLx migrations (26 SQL files)
│   ├── src/
│   │   ├── main.rs                   # HTTP API entry point (auction-backend)
│   │   ├── lib.rs                    # Shared tracing initialization & graceful shutdown
│   │   ├── bin/
│   │   │   ├── worker.rs             # Background job runner (auction-worker)
│   │   │   └── bootstrap_admin.rs    # Idempotent admin account creator CLI
│   │   ├── config/                   # Typed env settings, PostgreSQL pool & migrator
│   │   ├── api/                      # Router, middleware, JSON extractors, errors, OpenAPI
│   │   ├── modules/                  # Domain modules: auth, users, auctions, inventory,
│   │   │                             #   imports, bidding, pricing, exports, results, audit,
│   │   │                             #   notifications, reports
│   │   ├── shared/                   # ErrorCode, AppError, ApiResponse, Pagination, EmailService
│   │   └── workers/                  # PostgreSQL-backed ImportWorker & ExportWorker
│   └── tests/                        # 9 integration & unit test suites
├── frontend/                         # Next.js 16 Admin & Customer web application
│   ├── app/
│   │   ├── page.tsx                  # Minimal single-screen split landing & motion auth page
│   │   ├── (auth)/                   # /login, /register, /reset-password, /verify-email
│   │   ├── admin/                    # /dashboard, /auctions, /imports, /bids, /exports,
│   │   │                             #   /results, /customers, /audit-logs, /settings
│   │   ├── customer/                 # /dashboard, /auctions, /items, /bulk-bidding,
│   │   │                             #   /my-bids, /history, /settings
│   │   ├── design-system/            # Admin-only UI Component Library showcase
│   │   ├── icon.svg / favicon.ico / apple-icon.png / manifest.ts
│   ├── components/                   # admin/, auth/, brand/, forms/, home/, layout/,
│   │                                 #   motion/, settings/, tables/, theme/, ui/
│   ├── hooks/                        # use-session, use-field-validation, use-floating-position
│   ├── lib/                          # Typed API clients, CSRF fetch wrapper, Zod schemas, sanitizers
│   ├── public/brand/                 # WessBids SVG/PNG marks, horizontal lockups & OG banner
│   ├── styles/                       # Tailwind CSS v4 + Light/Dark solid tonal tokens
│   └── types/                        # Shared TypeScript API & domain contracts
├── docker/
│   ├── nginx/                        # default.conf (local) & https.conf.example (production TLS)
│   └── postgres/                     # init-databases.sql (creates verizon_auction + _test)
├── docs/                             # OVERVIEW.md, ARCHITECTURE.md, API.md, DEVELOPMENT_AND_DEPLOYMENT.md, ProjectOV.md
│   └── screenshots/                  # Dark-theme product screenshots used in this README
├── CONTRIBUTING.md                   # Coding, UI design-system, and PR guidelines
├── SECURITY.md                       # Security architecture & disclosure policy
├── docker-compose.yml                # Local full-stack orchestration
├── docker-compose.prod.yml           # Single-VPS production override
└── .env.example                      # Root Docker Compose environment template
```

---

## Quick Start

### Prerequisites

- **Docker & Docker Compose** (for PostgreSQL and/or full containerized deployment)
- **Rust** (stable toolchain via `rustup`) and optional `sqlx-cli` (`cargo install sqlx-cli --no-default-features --features rustls,postgres`)
- **Node.js 22+** and **pnpm 12+**

### Option 1: Full Stack with Docker Compose

```bash
cp .env.example .env
docker compose up -d --build
```

- **Web App (via Nginx):** `http://localhost:8088`
- **API Base (via Nginx):** `http://localhost:8088/api/v1`
- **Swagger UI (dev):** `http://localhost:8088/swagger-ui`
- **Health / Readiness:** `http://localhost:8088/health` and `http://localhost:8088/ready`

### Option 2: Native Local Development

1. **Start PostgreSQL:**
   ```bash
   docker compose up -d postgres
   ```
2. **Configure, migrate, bootstrap an administrator, and start the Rust API:**
   ```bash
   cd backend
   cp .env.example .env
   DB_RUN_MIGRATIONS=true cargo run --bin bootstrap-admin -- \
     --email admin@example.com \
     --username admin \
     --name "Platform Administrator" \
     --password 'ChangeMe!Strong2026'
   cargo run --bin auction-backend
   ```
   *(Optional: run `cargo run --bin auction-worker` in a separate terminal for background workers.)*
3. **Configure and start the Next.js frontend:**
   ```bash
   cd frontend
   cp .env.example .env.local
   pnpm install
   pnpm dev
   ```
   Open `http://localhost:3000`. API calls under `/api/v1/*` proxy automatically to `http://127.0.0.1:8080/api/v1/*` via [frontend/next.config.ts](frontend/next.config.ts) to keep session and CSRF cookies strictly same-origin.

---

## Verification Commands

```bash
# Backend unit & router integration tests
cargo test --manifest-path backend/Cargo.toml

# Backend live PostgreSQL integration tests (requires running postgres container)
TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/verizon_auction_test \
  cargo test --manifest-path backend/Cargo.toml -- --ignored

# Frontend lint, typecheck & production build
pnpm --dir frontend lint
pnpm --dir frontend typecheck
pnpm --dir frontend build
```

See [docs/DEVELOPMENT_AND_DEPLOYMENT.md](docs/DEVELOPMENT_AND_DEPLOYMENT.md) for production VPS deployment, TLS setup, Resend configuration, and troubleshooting.
