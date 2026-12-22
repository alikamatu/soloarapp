# Security Policy & Architecture

**WessBids** handles commercially sensitive wholesale pricing, private customer bids, and immutable auction audit records. Security controls are built directly into the database schema, Rust API extractors, Nginx reverse proxy, and Next.js frontend.

---

## 1. Security Architecture & Controls

### Authentication & Password Security
- **Password Hashing:** All passwords are hashed using **Argon2id** (`argon2` crate) with random per-password salts and constant-time verification. Plain-text passwords are never logged or persisted.
- **Password Complexity Policy:** Enforced both client-side (Zod) and server-side (minimum 12 characters requiring uppercase, lowercase, numeric, and special characters).
- **Server-Side Sessions:** Login generates a cryptographically random 32-byte opaque session token delivered via an `HttpOnly`, `SameSite=Lax` cookie (`Secure` enforced in production). Only the **SHA-256 hash** of the token is stored in `user_sessions` and verified in constant time (`subtle`), enabling instant single-session or global revocation.
- **Email Verification & Password Resets:** Single-use, time-limited opaque tokens hashed with SHA-256 before storage (`email_verification_tokens`, `password_reset_tokens`). Reset completion revokes active sessions.

### Cross-Site Request Forgery (CSRF) & CORS
- **Double-Submit CSRF Protection:** Every authenticated state-changing request (`POST`, `PUT`, `PATCH`, `DELETE`) must supply an `X-CSRF-Token` header matching the `csrf_token` cookie (verified in constant time).
- **Strict Origin Allowlist:** Staging and production strictly enforce `CORS_ALLOWED_ORIGINS` with `allow_credentials(true)`. Local loopback ports are permitted only in `APP_ENV=development`.
- **Same-Origin Proxy:** Both local Next.js rewrites and production Nginx route `/api/v1/*` on the same origin as the web UI, keeping cookies strictly first-party.

### Authorization & Private Bid Isolation
- **Server-Side RBAC:** Enforced via typed Axum extractors (`AuthenticatedUser`, `AdminUser`, `CustomerUser`) on every protected route. Client-side `RoleGuard` is a UX layer only.
- **Customer Isolation:** Customers can query and modify only their own drafts, submitted bids, revision history, and auction results. Competing customer offers, tie overrides, and admin invisible deductions are strictly inaccessible to customer roles.
- **Account Safety Invariants:** Administrators cannot self-suspend or suspend/demote the last remaining active administrator account. Suspending an account immediately revokes all active sessions.

### Rate Limiting & Edge Hardening
- **In-Process Auth Rate Limiter:** Limits repeated failed authentication attempts per window (`AUTH_LOGIN_MAX_ATTEMPTS`, `AUTH_LOGIN_WINDOW_SECS`) and records security audit events when triggered.
- **Nginx Edge Hardening (`docker/nginx/`):** Applies `limit_req` (`10r/m`, `burst=5`) on `/api/v1/auth/(login|register|verify-email|resend-verification|forgot-password|reset-password)` and attaches `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: strict-origin-when-cross-origin`, and `Permissions-Policy`.
- **Production Surface Minimization (`docker-compose.prod.yml`):** Disables `/swagger-ui` and `/api-docs/openapi.json`, hides PostgreSQL/backend/frontend ports from the host network, and requires HTTPS termination at Nginx.

### File Upload & Spreadsheet Safety
- **Size & Format Enforcement:** Strict upload ceiling (`MAX_UPLOAD_BYTES`, default 25 MiB) and magic-byte/extension verification for `.xlsx`, `.xls`, and `.csv`.
- **Immutable Original Retention:** Uploaded workbooks are archived unmodified with SHA-256 checksums (`original_files`) independent of subsequent UI edits.
- **Formula Injection Neutralization:** Exported CSV/Excel text cells neutralize spreadsheet formula prefixes (`=`, `+`, `-`, `@`) to prevent CSV/Excel injection on analyst workstations.
- **Parameterized SQL:** Every database query uses SQLx bind parameters (`$1`, `$2`, ...); dynamic user input is never interpolated into SQL strings.

### Immutable Audit Trail
- **Database-Level Immutability:** `audit_logs` is protected by a PostgreSQL `BEFORE UPDATE OR DELETE` trigger (`prevent_audit_log_mutation`) that rejects modifications even from application credentials.
- **Coverage:** Logs authentication events, rate-limit/CSRF/403 security denials, user status changes, auction lifecycle transitions, workbook uploads/confirmations, itemized bid revisions, invisible deduction changes, export generations (including audit self-exports), and winner matching.

---

## 2. Secret Management Rules

- **Never commit** `.env`, `backend/.env`, `frontend/.env`, `frontend/.env.local`, TLS private keys (`docker/nginx/certs/*`), or real Resend/S3 credentials to version control.
- Use `.env.example`, `backend/.env.example`, and `frontend/.env.example` solely as sanitized templates.
- Rotate `POSTGRES_PASSWORD`, `RESEND_API_KEY`, and S3 keys immediately if exposure is suspected.

---

## 3. Reporting a Vulnerability

If you discover a security vulnerability in **WessBids**, please **do not open a public GitHub issue**.

1. Contact the repository maintainers privately with:
   - Affected component/endpoint and reproduction steps.
   - Potential impact (e.g., auth bypass, RBAC escalation, data exposure, injection).
   - Any relevant `x-request-id` or sanitized proof-of-concept details.
2. We aim to acknowledge reports within **48 hours** and coordinate a fix and disclosure timeline before public release.
