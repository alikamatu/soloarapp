import pypandoc

content = r"""# Verizon Auction Management Platform
## System Architecture & Technical Recommendations

**Version:** 1.0  
**Date:** 20 December 2026  
**Backend:** Rust  
**Frontend:** Next.js + TypeScript  
**Database:** PostgreSQL

---

## 1. Executive Summary

The Verizon Auction Management Platform will provide a centralized system for managing daily auction spreadsheets, publishing auction inventory to customers, collecting individual and bulk bids, generating consolidated Excel reports, and retaining auction history and results.

The system will have two primary user experiences:

- **Administrators:** manage customers, auctions, spreadsheet imports, bids, pricing references, results, exports, and audit records.
- **Customers:** browse published auction items, search and filter inventory, submit bids, review their own bidding history, and view relevant auction outcomes.

The platform will use a **modular monolith architecture**. This is the recommended approach for the initial release because it keeps deployment, hosting, development, and maintenance costs low while preserving clear boundaries between business modules. The application can be split into independent services later if actual scale or operational needs justify it.

This architecture uses conventional, deterministic software logic. **No AI or machine-learning features are included.** Price guidance will use transparent statistical calculations over historical data.

## 2. Goals and Scope

### Core capabilities

1. Secure administrator and customer accounts.
2. Create and manage auction events and daily auction batches.
3. Upload Verizon auction spreadsheets in Excel format.
4. Validate, preview, and import spreadsheet data.
5. Publish auction inventory to authorized customers.
6. Search, filter, sort, and inspect auction items.
7. Submit individual bids and bulk bids.
8. Validate bids and warn customers about unusually high or low amounts using historical price statistics.
9. Generate a consolidated Excel workbook using the agreed Verizon spreadsheet structure.
10. Record auction results and winning outcomes.
11. Retain searchable historical auction, bid, and result records.
12. Maintain audit logs for important administrative and bidding actions.

### Explicit exclusions from this architecture

- AI, machine learning, predictive models, or AI-generated recommendations.
- Automatic bidding.
- Automatic submission to Verizon's website.
- Direct Verizon API integration unless Verizon provides and authorizes a suitable API.
- Payment processing, unless separately added to the agreed scope.
- SMS or WhatsApp notifications unless separately approved and budgeted.

The initial integration boundary is file-based: administrators upload source workbooks and download generated workbooks.

## 3. Recommended Technology Stack

| Layer | Recommended technology | Purpose |
|---|---|---|
| Frontend | Next.js + TypeScript | Admin and customer web application |
| UI | Tailwind CSS + shadcn/ui | Consistent, maintainable interface |
| Backend | Rust + Axum + Tokio | HTTP API and business logic |
| Serialization | Serde | Request, response, and data serialization |
| Database access | SQLx | Async PostgreSQL queries and migrations |
| Database | PostgreSQL | Transactional application data |
| Excel reading | `calamine` | Read and parse uploaded workbooks |
| Excel writing | `rust_xlsxwriter` | Generate consolidated workbooks |
| Authentication | Secure server-side sessions | Login and session management |
| Password hashing | Argon2id | Secure password storage |
| File storage | S3-compatible object storage | Original uploads and generated exports |
| API documentation | utoipa + Swagger UI | OpenAPI documentation |
| Deployment | Docker Compose + Nginx | Affordable, repeatable deployment |
| CI/CD | GitHub Actions | Automated checks and deployment workflow |

**Recommendation:** use a single Rust API and a single Next.js application initially. Do not introduce microservices, Kubernetes, Redis, Kafka, or a separate message broker for the first release. Those technologies add operational cost and complexity without being necessary for the described workload.

## 4. High-Level Architecture

```mermaid
flowchart TD
    A[Administrator] --> WEB[Next.js Web Application]
    C[Customer] --> WEB

    WEB -->|HTTPS / REST API| API[Rust API - Axum]

    API --> AUTH[Authentication & Authorization]
    API --> AUCTION[Auction & Inventory]
    API --> BID[Bidding]
    API --> PRICE[Statistical Price Validation]
    API --> IMPORT[Excel Import]
    API --> EXPORT[Excel Export]
    API --> RESULT[Auction Results & History]
    API --> AUDIT[Audit Logging]

    AUTH --> DB[(PostgreSQL)]
    AUCTION --> DB
    BID --> DB
    PRICE --> DB
    IMPORT --> DB
    EXPORT --> DB
    RESULT --> DB
    AUDIT --> DB

    IMPORT --> FILES[(Object Storage)]
    EXPORT --> FILES

    ADMINFILE[Original Verizon Excel Workbook] --> IMPORT
    EXPORT --> OUT[Consolidated Excel Workbook]
```

### Architectural principles

- **Modular monolith:** one deployable backend, divided into clear business modules.
- **Database as the source of truth:** PostgreSQL stores normalized records and relationships.
- **Preserve source files:** keep original uploaded workbooks for traceability and export verification.
- **Transactional bidding:** bid submissions must be consistent and protected against race conditions.
- **Role-based access:** customers must never access another customer's private bids.
- **Auditable operations:** important actions must record who did what and when.
- **Deterministic price warnings:** price validation must be explainable and repeatable.
- **File-based external integration:** Excel is the initial boundary between this platform and Verizon.

## 5. Application Roles and Permissions

### Administrator

Administrators can:

- Create, edit, publish, close, and archive auctions.
- Upload and review auction spreadsheets.
- Manage customer accounts and access.
- View bids submitted by all customers.
- Review statistical price warnings and historical price information.
- Generate and download consolidated bid workbooks.
- Enter or import auction results.
- View reports, audit logs, and system activity.

### Customer

Customers can:

- Sign in to their own account.
- View auctions made available to them.
- Search and filter published inventory.
- View item details and available grades.
- Submit individual bids and bulk bids.
- Review, and where permitted, revise their own bids.
- View their own bid history and relevant results.
- Manage basic account settings.

### Authorization recommendation

Enforce permissions in the Rust backend, not only in the frontend. Every customer-facing query and mutation must be scoped to the authenticated customer unless the operation is explicitly administrative.

## 6. Backend Architecture

### Framework and conventions

Use **Axum** for HTTP routing and handlers, **Tokio** for asynchronous execution, **Serde** for serialization, and **SQLx** for database access.

Keep handlers thin. Handlers should parse requests, call services, and return responses. Business rules belong in service functions. SQL belongs in repository functions.

### Recommended project structure

```text
backend/
├── Cargo.toml
├── migrations/
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── config/
│   │   ├── settings.rs
│   │   └── database.rs
│   ├── api/
│   │   ├── router.rs
│   │   ├── middleware.rs
│   │   └── errors.rs
│   ├── modules/
│   │   ├── auth/
│   │   ├── users/
│   │   ├── auctions/
│   │   ├── inventory/
│   │   ├── bidding/
│   │   ├── pricing/
│   │   ├── imports/
│   │   ├── exports/
│   │   ├── results/
│   │   ├── notifications/
│   │   ├── audit/
│   │   └── reports/
│   ├── shared/
│   │   ├── errors.rs
│   │   ├── response.rs
│   │   └── pagination.rs
│   └── workers/
│       ├── import_worker.rs
│       └── export_worker.rs
└── tests/
```

Each business module should follow a consistent internal pattern where appropriate:

- `model.rs`: domain models and internal types.
- `dto.rs`: API request and response structures.
- `repository.rs`: database queries.
- `service.rs`: business rules and workflows.
- `handler.rs`: HTTP request handlers.
- `routes.rs`: module route registration.

Not every module needs every file on day one. Keep the structure consistent without creating empty abstractions.

### Backend modules

| Module | Responsibilities |
|---|---|
| `auth` | Login, logout, session lifecycle, password reset |
| `users` | Customer and administrator accounts, activation and suspension |
| `auctions` | Auction lifecycle, batches, publication, closing and archiving |
| `inventory` | Items, grades, categories, item attributes and search |
| `bidding` | Individual bids, bulk bids, revisions, bid locking and validation |
| `pricing` | Historical price observations, comparable items and statistical warnings |
| `imports` | Excel upload, parsing, mapping, validation and import reports |
| `exports` | Consolidated bid workbook generation and export history |
| `results` | Winning outcomes, unsuccessful bids and final prices |
| `notifications` | In-app notifications and optional email |
| `audit` | Immutable records of important actions |
| `reports` | Auction summaries, bid summaries and operational reports |

## 7. Database Architecture

Use PostgreSQL with UUID primary keys, foreign keys, appropriate indexes, and database transactions for multi-record operations.

### Recommended core tables

| Table | Purpose |
|---|---|
| `users` | Customer and administrator accounts |
| `roles` | Role definitions |
| `user_sessions` | Active and revoked sessions |
| `auctions` | Auction events |
| `auction_batches` | Daily or separately uploaded auction batches |
| `auction_items` | Individual inventory items |
| `item_attributes` | Additional item attributes where a flexible structure is required |
| `original_files` | Uploaded source workbook metadata and storage references |
| `imports` | Import status, validation summary and errors |
| `bids` | A customer's bid submission header |
| `bid_items` | Individual item bids within a submission |
| `bid_revisions` | History of bid changes |
| `price_observations` | Historical submitted bids and actual result prices, clearly typed |
| `price_profiles` | Cached statistical summaries for comparable item groups |
| `auction_results` | Final item outcomes and winning information |
| `exports` | Generated workbook metadata and download references |
| `notifications` | In-app notifications |
| `audit_logs` | Important system activity |

### Core relationships

```mermaid
erDiagram
    USERS ||--o{ BIDS : submits
    USERS ||--o{ NOTIFICATIONS : receives
    AUCTIONS ||--o{ AUCTION_BATCHES : contains
    AUCTION_BATCHES ||--o{ AUCTION_ITEMS : contains
    AUCTION_BATCHES ||--o{ ORIGINAL_FILES : sourced_from
    AUCTION_BATCHES ||--o{ IMPORTS : processed_by
    AUCTION_ITEMS ||--o{ BID_ITEMS : receives
    BIDS ||--|{ BID_ITEMS : contains
    BID_ITEMS ||--o{ BID_REVISIONS : has
    AUCTION_ITEMS ||--o{ PRICE_OBSERVATIONS : informs
    AUCTION_ITEMS ||--o{ AUCTION_RESULTS : resolves_to
    USERS ||--o{ AUDIT_LOGS : performs
```

### Important data rules

1. A bid must reference a specific customer and auction item.
2. A customer must not be able to read another customer's private bid records.
3. Submitted bid values and actual winning/final prices must be stored as different observation types.
4. Preserve source workbook identifiers, row references, and original values needed to reproduce the export.
5. Store timestamps in UTC and render them in the user's local timezone.
6. Use database constraints to prevent invalid relationships and duplicate records where the business rules require uniqueness.
7. Do not overwrite historical results when a later correction is made; record the correction and its audit trail.

## 8. Excel Import Workflow

The administrator uploads the daily Verizon auction workbook.

### Import sequence

1. Administrator selects an auction or creates a new auction batch.
2. Administrator uploads the `.xlsx` workbook.
3. Backend checks file type, file size, workbook readability, and expected worksheet structure.
4. Import parser reads rows and columns using `calamine`.
5. Column mapping translates source headings into internal fields.
6. Validation checks required values, item identifiers, grades, numeric fields, and duplicates.
7. The system generates an import preview and a row-level error report.
8. Administrator reviews and confirms the import.
9. Validated records are stored in PostgreSQL.
10. Administrator publishes the batch to the intended customers.

### Import states

```text
UPLOADED
   |
VALIDATING
   |
PROCESSING
   |
READY_FOR_REVIEW
   |
PUBLISHED
```

Failed imports should have an explicit `FAILED` state with useful error details.

### Import recommendations

- Support `.xlsx` first; add `.xls` or `.csv` only if actual source files require them.
- Do not assume Verizon's column names or worksheet structure. Inspect real sample workbooks before finalizing the parser.
- Use configurable column mapping rather than hard-coding every column position.
- Retain the original workbook and a checksum.
- Identify the source row and source item identifier for each imported item.
- Detect duplicate imports and duplicate item identifiers.
- Provide a preview before publishing.
- Do not silently discard rows that fail validation.
- Keep a downloadable import error report.

## 9. Inventory, Search and Filtering

Customers should be able to find items quickly without loading the entire auction into the browser.

### Recommended capabilities

- Search by item identifier, model, description, or other agreed fields.
- Filter by grade, category, condition, auction batch, and availability.
- Sort by relevant columns such as item identifier, grade, or price reference.
- Paginate results on the server.
- Open an item detail view with all available attributes.
- Clearly distinguish published, closed, and unavailable items.

Create indexes for common filters and search fields. Use PostgreSQL full-text search or indexed `ILIKE` queries based on the actual data and search requirements. Avoid introducing a separate search service until measured performance justifies it.

## 10. Bidding Architecture

### Individual bid flow

1. Customer opens a published auction item.
2. Customer enters a bid amount.
3. Frontend performs basic input validation.
4. Backend verifies the authenticated customer and their permission to bid.
5. Backend verifies that the auction is open and the item is eligible.
6. Backend runs the statistical price-warning check.
7. Backend returns any warning for the customer to review.
8. Customer confirms submission where required.
9. Backend stores the bid and audit record in a database transaction.
10. Customer receives a submission confirmation and can view the bid in their history.

### Bulk bid flow

1. Customer selects multiple items.
2. Customer enters a separate bid amount for each selected item.
3. Frontend validates the form before submission.
4. Backend validates each item and amount independently.
5. Backend returns row-level validation and price-warning outcomes.
6. Customer reviews and confirms.
7. Backend stores the accepted bids transactionally and returns a clear result for every row.

### Bid integrity requirements

- Record the customer, item, amount, currency, timestamp, and submission source.
- Keep a revision history if edits are permitted.
- Enforce auction closing rules on the server.
- Prevent a bid from being submitted against an item outside the selected auction.
- Use transactions to avoid partially saved bulk submissions unless partial success is explicitly chosen as a business rule.
- Use row locking or equivalent concurrency controls when closing auctions or accepting bids near the deadline.
- Make retry behavior safe so a network retry does not accidentally create duplicate submissions.

### Business rules requiring client confirmation

The following rules must be confirmed before implementation:

1. **Multiple customers bidding on one item:** should the export include every customer's bid separately, only the highest bid, or a configurable rule?
2. **Bid edits:** can customers edit bids until the auction closes, never edit after submission, or edit only with administrator approval?
3. **Bid visibility:** are customer bids private, visible to all customers, or shown only as an aggregate?
4. **Bulk submission behavior:** should one invalid row reject the entire bulk submission, or should valid rows be accepted while invalid rows are returned as errors?
5. **Closing time:** what timezone applies, and what happens to submissions already in progress at the closing boundary?

Do not hard-code these choices before the client confirms them.

## 11. Statistical Price Validation — No AI

The platform will provide transparent price checks using historical records. This is a rules-and-statistics feature, not an AI feature.

### Data sources

Maintain separate categories of observations:

- **Submitted bid:** a price a customer offered.
- **Winning price:** the price associated with a successful auction outcome.
- **Final price:** the recorded final transaction price, if different from the winning bid.

Never treat an unaccepted customer bid as proof of the market value of an item.

### Comparable item grouping

Compare prices only where the records are sufficiently similar. Depending on the source data, comparison dimensions may include:

- Item model or product family.
- Grade or condition.
- Relevant item attributes.
- Auction context or date range.

If the system does not have enough comparable observations, it should say so rather than presenting a misleading range.

### Recommended statistics

For each comparable group, calculate:

- Number of observations.
- Minimum and maximum.
- Median.
- Average.
- 25th percentile and 75th percentile.
- Most recent observation date.

Use the **median and interquartile range** as the primary reference because they are less sensitive to extreme values than a simple average.

### Warning behavior

When a customer enters a bid:

- Compare it with the relevant historical group.
- If the amount is outside a configured threshold, show a warning.
- Explain the reference range and the number and type of observations used.
- Allow the customer to review and confirm, subject to the client's policy.
- Do not silently change the bid.
- Do not automatically reject a bid solely because it is unusual.

Example warning:

> This bid is significantly above the historical range for comparable items. The reference is based on 18 recorded winning prices. Please review the amount before submitting.

The actual threshold must be configured and tested against real historical data. A warning is not a guarantee that a bid is wrong.

### Data quality safeguards

- Keep submitted bids and actual winning prices separate.
- Exclude invalid, incomplete, or incomparable records.
- Track the observation date and source.
- Recalculate profiles when new valid results are recorded.
- Display sample size and observation type with each reference.
- Do not show a range when there is insufficient data.

## 12. Consolidated Excel Export

The export feature is a core business requirement and should be designed around the real Verizon workbook, not an assumed spreadsheet format.

### Export workflow

1. Administrator selects an auction batch.
2. System retrieves all eligible bids.
3. System maps each bid to its source item and original row reference.
4. System applies the client-approved aggregation rule.
5. System validates missing values and conflicting records.
6. System generates the workbook using `rust_xlsxwriter`.
7. Administrator reviews and downloads the export.
8. System records the export metadata and the data snapshot used.

### Export requirements

- Preserve required source columns and column order.
- Preserve item identifiers and source references.
- Include the required bid fields and customer references according to the agreed format.
- Preserve formatting where required by the receiving workflow.
- Generate a clear export filename and timestamp.
- Store the generated file and record who created it.
- Allow administrators to regenerate an export without losing previous export records.

### Critical recommendation

Obtain at least one real source workbook and one example of the exact workbook the client expects to submit. Build an automated comparison test against those files. Do not sign off on Excel export functionality based only on a newly invented sample template.

## 13. Auction Results and Historical Records

After the auction, an administrator records the outcome by uploading a results workbook or entering results manually.

### Result information

Where available, store:

- Auction and batch.
- Item identifier.
- Winning customer.
- Winning bid.
- Final price.
- Outcome status.
- Result date.
- Source result file.
- Administrator who recorded or imported the result.

### Customer history

Customers should be able to view:

- Their submitted bids.
- Bid amounts and submission dates.
- Whether each bid was successful, unsuccessful, or still pending.
- Relevant final outcome information.
- Previous auction participation.

Administrators can access full auction history and results.

### Recommendation

Start with administrator-uploaded results and manual correction. Add a direct integration only if an authorized, stable API is made available and the client approves its use.

## 14. API Design

Use versioned REST endpoints under `/api/v1`.

### Authentication

| Method | Endpoint | Purpose |
|---|---|---|
| POST | `/api/v1/auth/login` | Sign in |
| POST | `/api/v1/auth/logout` | Sign out |
| GET | `/api/v1/auth/me` | Current user |
| POST | `/api/v1/auth/forgot-password` | Request password reset |
| POST | `/api/v1/auth/reset-password` | Complete password reset |

### Users and administration

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/v1/users` | List users (admin) |
| POST | `/api/v1/users` | Create customer (admin) |
| GET | `/api/v1/users/:id` | User details (authorized) |
| PATCH | `/api/v1/users/:id` | Update user (admin) |
| PATCH | `/api/v1/users/:id/status` | Activate or suspend user |

### Auctions and inventory

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/v1/auctions` | List accessible auctions |
| POST | `/api/v1/auctions` | Create auction (admin) |
| GET | `/api/v1/auctions/:id` | Auction details |
| PATCH | `/api/v1/auctions/:id` | Update auction (admin) |
| POST | `/api/v1/auctions/:id/publish` | Publish auction (admin) |
| POST | `/api/v1/auctions/:id/close` | Close auction (admin) |
| GET | `/api/v1/auctions/:id/items` | Search and filter items |
| GET | `/api/v1/items/:id` | Item details |

### Imports

| Method | Endpoint | Purpose |
|---|---|---|
| POST | `/api/v1/imports` | Upload workbook |
| GET | `/api/v1/imports/:id` | Import status and summary |
| GET | `/api/v1/imports/:id/errors` | Row-level errors |
| POST | `/api/v1/imports/:id/confirm` | Confirm reviewed import |

### Bidding

| Method | Endpoint | Purpose |
|---|---|---|
| POST | `/api/v1/bids` | Submit individual bid |
| POST | `/api/v1/bids/bulk` | Submit bulk bids |
| GET | `/api/v1/bids/my-bids` | Customer's bids |
| GET | `/api/v1/bids/:id` | Authorized bid details |
| PATCH | `/api/v1/bids/:id` | Revise bid if permitted |

### Pricing

| Method | Endpoint | Purpose |
|---|---|---|
| POST | `/api/v1/pricing/validate` | Validate and return warnings |
| GET | `/api/v1/pricing/items/:id` | Historical price summary for an item |

### Exports and results

| Method | Endpoint | Purpose |
|---|---|---|
| POST | `/api/v1/exports` | Generate consolidated workbook |
| GET | `/api/v1/exports/:id` | Export status and metadata |
| GET | `/api/v1/exports/:id/download` | Download workbook |
| POST | `/api/v1/results/import` | Upload results workbook |
| POST | `/api/v1/results` | Record or correct result |
| GET | `/api/v1/results` | Search results (authorized) |

### Reports and audit

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/v1/reports/auction-summary` | Auction summary |
| GET | `/api/v1/reports/bid-summary` | Bid summary |
| GET | `/api/v1/audit-logs` | Administrative audit history |

All endpoints must validate input, enforce authorization, return consistent error structures, and apply pagination to list endpoints.

## 15. Frontend Architecture

Use one Next.js application with separate route groups for administrators and customers. Shared components should be reused where appropriate, but access control must still be enforced by the backend.

### Suggested structure

```text
frontend/
├── app/
│   ├── (auth)/
│   │   ├── login/
│   │   └── reset-password/
│   ├── admin/
│   │   ├── dashboard/
│   │   ├── auctions/
│   │   ├── imports/
│   │   ├── customers/
│   │   ├── bids/
│   │   ├── pricing/
│   │   ├── results/
│   │   ├── exports/
│   │   ├── reports/
│   │   ├── audit-logs/
│   │   └── settings/
│   └── customer/
│       ├── dashboard/
│       ├── auctions/
│       ├── items/
│       ├── bulk-bidding/
│       ├── my-bids/
│       ├── history/
│       ├── notifications/
│       └── settings/
├── components/
│   ├── ui/
│   ├── tables/
│   ├── forms/
│   └── layout/
├── hooks/
├── lib/
│   ├── api.ts
│   ├── auth.ts
│   └── validation.ts
├── types/
└── styles/
```

### Administrator pages

- **Dashboard:** active auctions, latest imports, bid activity, pending tasks.
- **Auctions:** create, edit, publish, close, and archive auctions.
- **Imports:** upload workbooks, inspect previews, resolve errors, view import history.
- **Customers:** create accounts, activate or suspend customers, inspect account details.
- **Bids:** search bids, filter by auction/item/customer, review submissions.
- **Pricing:** inspect historical observations and statistical reference ranges.
- **Results:** import and manage auction outcomes.
- **Exports:** generate, review, download, and inspect export history.
- **Reports:** auction and bidding summaries.
- **Audit logs:** review important system actions.
- **Settings:** system configuration and authorized administrator settings.

### Customer pages

- **Dashboard:** available auctions and personal bidding summary.
- **Auctions:** browse published auctions.
- **Items:** search, filter, sort, and view inventory.
- **Bulk bidding:** enter multiple item bids in one workflow.
- **My bids:** review submitted bids and allowed revisions.
- **History:** view previous auction participation and results.
- **Notifications:** view system messages.
- **Settings:** manage account details and password.

## 16. Security and Data Protection

Security requirements should be implemented from the beginning.

- Enforce HTTPS.
- Hash passwords with Argon2id; never store plain-text passwords.
- Use secure, HTTP-only, SameSite cookies for sessions.
- Apply role-based access control in the backend.
- Protect cookie-authenticated state-changing requests against CSRF.
- Validate and normalize all user input.
- Use parameterized SQL through SQLx.
- Restrict uploaded file types and sizes; do not trust file extensions alone.
- Store files outside the public web root.
- Keep secrets in environment configuration or a secrets manager, not source control.
- Rate-limit login and sensitive endpoints.
- Record security-relevant and administrative actions.
- Ensure customers can only access their own private bids and records.
- Back up the database and uploaded files.
- Test backup restoration, not just backup creation.

## 17. Background Processing

Excel parsing and export generation can become slow as workbook sizes grow. Keep these operations out of long-running HTTP request handlers.

For the first release, use background tasks within the same application deployment or a separate worker process built from the same Rust codebase.

Recommended initial flow:

- API receives the upload and creates an import job record.
- Worker validates and processes the workbook.
- API exposes import status and errors.
- Export requests create export job records.
- Worker generates the workbook and updates export status.

Do not add Redis or a message broker initially. PostgreSQL job records and a simple worker process are sufficient at modest scale. If job volume or reliability requirements later demand it, introduce a dedicated queue based on measured need.

## 18. Deployment Architecture

### Recommended initial deployment

- One Linux VPS.
- Docker Compose.
- Nginx reverse proxy.
- Next.js frontend container.
- Rust API container.
- PostgreSQL database.
- Rust background worker process.
- External object storage for workbook files and backups.

```mermaid
flowchart TD
    U[Users] --> HTTPS[Nginx - HTTPS]
    HTTPS --> FE[Next.js Container]
    HTTPS --> API[Rust API Container]
    API --> DB[(PostgreSQL)]
    API --> STORE[(Object Storage)]
    WORKER[Rust Worker] --> DB
    WORKER --> STORE
```

### Infrastructure recommendation

Start with a VPS around **2 vCPU, 4 GB RAM, and 40–60 GB SSD**, then monitor actual CPU, memory, storage, and database usage. Keep database backups and uploaded workbooks outside the VPS where possible.

Avoid premature infrastructure expansion. A managed database or larger server can be introduced when availability, backup, or performance requirements justify the additional cost.

### Operational requirements

- Automated database backups.
- Separate production and staging environments where budget permits.
- Centralized application logs.
- Health-check endpoints.
- TLS certificate renewal.
- Deployment rollback procedure.
- Monitoring for disk space, memory, CPU, database connections, and failed jobs.

## 19. Testing Strategy

Testing must cover business rules, not just whether pages load.

### Backend tests

- Authentication and session expiry.
- Role and permission enforcement.
- Auction creation, publishing, and closing.
- Excel parsing and validation.
- Duplicate item and duplicate import detection.
- Individual bid submission.
- Bulk bid validation and transaction behavior.
- Concurrent bid submissions.
- Bid editing and closing-time enforcement.
- Statistical price calculations and warning thresholds.
- Export column mapping and workbook integrity.
- Results import and historical record retention.
- Audit log creation.

### Frontend tests

- Login and role-based navigation.
- Inventory search and filtering.
- Individual bid form.
- Bulk bid workflow and row-level errors.
- Price warning presentation.
- Bid history and results visibility.
- Admin import and export workflows.

### End-to-end acceptance tests

Use representative source workbooks and expected output workbooks. Verify that imported item data is correct and that generated exports match the agreed column order, identifiers, and required formatting.

## 20. Recommended Implementation Phases

### Phase 1 — Discovery and spreadsheet verification

- Review any existing source code before deciding to rebuild.
- Collect real Verizon source workbooks.
- Collect the expected consolidated output template.
- Confirm item identifiers, grade definitions, and required columns.
- Confirm the bid aggregation and visibility rules.
- Confirm how final results will be entered.
- Confirm user roles and auction closing rules.

**Exit condition:** approved requirements and verified sample input/output workbooks.

### Phase 2 — Foundation

- Set up Rust, Axum, SQLx, PostgreSQL, and migrations.
- Set up Next.js and shared UI components.
- Implement authentication, sessions, roles, and permissions.
- Set up deployment and environment configuration.

**Exit condition:** administrator and customer can securely sign in and access permitted areas.

### Phase 3 — Auctions and inventory

- Create and manage auctions and batches.
- Implement Excel import and validation.
- Build import preview and error reporting.
- Store inventory and publish auction items.
- Implement customer search and filtering.

**Exit condition:** an administrator can upload and publish a verified auction batch for customers.

### Phase 4 — Bidding

- Implement individual bids.
- Implement bulk bids.
- Implement bid validation and transaction handling.
- Implement bid history and any approved revision rules.
- Implement audit records.

**Exit condition:** customers can submit valid bids and administrators can review them reliably.

### Phase 5 — Statistical price warnings

- Import and classify historical price observations.
- Implement comparable-item grouping.
- Calculate statistical summaries.
- Configure and test warning thresholds.
- Display understandable warnings in the bid workflow.

**Exit condition:** price warnings are explainable, backed by adequate data, and do not silently modify or reject bids.

### Phase 6 — Exports and results

- Implement the agreed bid aggregation rule.
- Generate the consolidated Excel workbook.
- Compare output against the approved template.
- Implement results upload and manual correction.
- Build customer and administrator history views.

**Exit condition:** administrators can generate a verified workbook and retain auction outcomes.

### Phase 7 — Hardening and launch

- Complete security and permission tests.
- Test concurrent submissions and auction closing.
- Test backups and restoration.
- Run end-to-end acceptance tests.
- Train the administrator.
- Deploy production and hand over documentation.

**Exit condition:** client acceptance against an agreed checklist.

## 21. Key Risks and Mitigations

| Risk | Why it matters | Mitigation |
|---|---|---|
| Verizon workbook structure changes | Imports or exports may break | Configurable mappings, sample files, validation and regression tests |
| Ambiguous bid aggregation | Export may contain incorrect bids | Obtain written approval of the export rule before implementation |
| Incorrect item matching | Bids may be attached to the wrong item | Stable source identifiers and duplicate checks |
| Insufficient price history | Price warnings may mislead users | Show sample size and suppress weak comparisons |
| Customer data exposure | Bids may be commercially sensitive | Backend authorization and automated access-control tests |
| Concurrent submissions near closing | Inconsistent auction state | Transactions, locking and explicit closing rules |
| Unreliable file handling | Lost or corrupted source/export files | Object storage, checksums and backups |
| Scope expansion | Cost and timeline can become unmanageable | Written scope, acceptance criteria and change control |

## 22. Decisions Required Before Development Is Finalized

The client must confirm the following:

1. Should the consolidated Excel report include every customer's bid separately, only the highest bid per item, or another rule?
2. Can customers edit bids after submission? If yes, until what point and under what conditions?
3. Are customer bids private, visible to all customers, or visible only in aggregate?
4. Should a bulk bid submission fail entirely if one row is invalid, or should valid rows be accepted independently?
5. Will administrators upload final Verizon results, enter them manually, or use an approved API?
6. What exact source workbook and output workbook formats must be supported?
7. What timezone and closing-time policy govern each auction?
8. Which historical prices are available, and which are confirmed winning/final prices rather than submitted offers?

These are business decisions, not implementation details. The system should not guess them.

## 23. Final Architecture Recommendation

Build the first release as a **Rust modular monolith with Axum, PostgreSQL, SQLx, and a Next.js frontend**.

Prioritize the following in this order:

1. Correct Excel import and item identification.
2. Secure customer accounts and access boundaries.
3. Reliable individual and bulk bidding.
4. Accurate consolidated Excel export.
5. Historical results and auditability.
6. Transparent statistical price warnings.

The spreadsheet workflow and bid integrity are the heart of this product. A sophisticated dashboard is not useful if the system imports the wrong item, associates a bid with the wrong customer, or generates an export that Verizon cannot use.

Do not start by building every screen. First inspect the existing code and real spreadsheets, settle the unresolved business rules, and prove the import-to-export workflow with representative files. Then build the rest around that verified foundation.

**Scope discipline:** this document describes the target architecture. It is not, by itself, a promise that every listed capability fits a fixed development fee or deadline. Final delivery scope, integrations, hosting, support, and acceptance criteria should be agreed in writing.
"""

output_path = "/mnt/data/verizon_auction_management_architecture.md"
pypandoc.convert_text(content, "md", format="md", outputfile=output_path, extra_args=["--standalone"])
print(f"Created: {output_path}")
