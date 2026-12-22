# Contributing to WessBids

Thank you for contributing to **WessBids**. This guide outlines our development workflow, architectural conventions, strict UI design-system rules, and required verification steps before opening a pull request.

---

## 1. Getting Started

1. Follow [docs/DEVELOPMENT_AND_DEPLOYMENT.md](docs/DEVELOPMENT_AND_DEPLOYMENT.md) to run PostgreSQL, `auction-backend`, and the Next.js frontend locally.
2. Review [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/API.md](docs/API.md) so new changes fit cleanly within existing module boundaries and contracts.
3. Branch off `main` using descriptive branch names:
   - `feat/<short-description>`
   - `fix/<short-description>`
   - `docs/<short-description>`
   - `refactor/<short-description>`

---

## 2. Backend Standards (`backend/`)

- **Layered Modular Monolith:** Keep domain logic strictly inside `backend/src/modules/<domain>/`:
  - `routes.rs` — route bindings only.
  - `handler.rs` — request extraction, RBAC extractor (`AdminUser` / `CustomerUser` / `AuthenticatedUser`), OpenAPI `#[utoipa::path]`, and `ApiResponse` / `PaginatedResponse` wrapping.
  - `service.rs` — business rules, transactions, audit logging, and domain validation.
  - `repository.rs` — SQLx parameterized queries only.
  - `model.rs` / `dto.rs` — entities, enums, and serializable request/response schemas.
- **OpenAPI Registration:** Whenever you add or modify a handler or DTO, register it in [backend/src/api/docs.rs](backend/src/api/docs.rs) so `/swagger-ui` and `/api-docs/openapi.json` stay accurate.
- **Financial Precision:** Always represent currency amounts with PostgreSQL `NUMERIC` and Rust `rust_decimal::Decimal`. Never use `f32`/`f64` for bid prices, deductions, or totals.
- **Reversible Migrations:** Every database migration in `backend/migrations/` must include matching `.up.sql` and `.down.sql` files and pass `cargo test --test database -- --ignored`.
- **Audit Logging:** Every mutating administrative or security-sensitive action must append an `audit_logs` record inside the same logical flow with meaningful `category`, `severity`, `action`, and `metadata`.
- **Zero Warnings:** Code must compile cleanly under `cargo check` and `cargo test` with zero compiler warnings.

---

## 3. Frontend Standards (`frontend/`)

### Architecture & Validation
- **Typed API Clients:** Route all HTTP calls through `frontend/lib/api.ts` (never raw `fetch` that bypasses `credentials: "include"` or `X-CSRF-Token`).
- **Client-Side Sanitization & Validation:** Validate every form input with Zod (`frontend/lib/validation.ts`) and `useValidatedField` (`frontend/hooks/use-field-validation.ts`), showing clear inline field states and accessible error summaries.
- **React 19 & Next.js 16 Compliance:**
  - Never call `setState` synchronously inside `useEffect` (violates `react-hooks/set-state-in-effect`); prefer `useSyncExternalStore`, event handlers, or async/timer callbacks.
  - Memoize derived arrays passed into `useMemo` / `useEffect` dependency arrays.
  - Keep client-side search param readers (`useSearchParams`) wrapped inside `<React.Suspense>`.

### Strict WessBids UI Design System Rules
Every new or modified frontend component **must** adhere to these invariants:

1. **San Francisco Default Typography:** Use `font-sans` / `font-display` / `font-mono` tokens and `tabular-nums` for all numeric tables, prices, and KPIs. Large editorial display headings on the landing/auth workspace use regular weight (`font-normal`, no bold).
2. **Sharp `0px` Square Geometry:** Zero rounded corners anywhere (`--radius: 0px`, `rounded-none`). Never use `rounded-sm`, `rounded-md`, `rounded-lg`, `rounded-xl`, `rounded-2xl`, or `rounded-full`.
3. **Borderless, Cardless, Shadowless, Blur-Free Solid Surfaces:**
   - **No borders or dividers:** Never use `border-*` or `divide-*`. Separate visual sections with tonal surface contrast (`bg-background`, `bg-muted`, `bg-secondary`, `bg-accent`) and spacing.
   - **No shadows:** Never use `shadow-*`.
   - **No blur or translucency:** Never use `backdrop-*`, `blur-*`, `bg-transparent`, or Tailwind opacity-slash surface classes (`bg-.../50`, etc.).
   - **Sole Permitted Exception:** Modal overlays on `Dialog` and `Sheet` use `bg-black/40`.
4. **Full Theme Support:** Always use semantic CSS variable tokens (`bg-background`, `text-foreground`, `bg-muted`, `text-muted-foreground`, `bg-primary`, etc.) so **Light**, **Dark (OLED)**, and **System (default)** themes render cleanly with high contrast.
5. **Portaled Floating Overlays:** Interactive menus, selects, comboboxes, and date pickers must use `useFloatingPosition` (`document.body` portal at `z-[80]`) so they never clip inside horizontally scrollable tables.
6. **Skeleton Loaders & Motion:** Default page and section loaders must use `Skeleton` / `PageSkeleton` with `SmoothReveal`, and interactive transitions should use our shared Apple-calibrated primitives in `frontend/components/motion/motion-primitives.tsx`.
7. **Mobile-First Touch Targets:** Interactive controls should remain comfortable on small viewports (375px+) with >= 44px touch targets on primary mobile controls and unified full-width workspace alignment.

---

## 4. Pre-PR Verification Checklist

Run all checks locally before opening a pull request:

```bash
# 1. Backend tests (0 failures, 0 warnings)
cargo test --manifest-path backend/Cargo.toml

# 2. Live PostgreSQL integration tests (when touching DB/migrations/repositories)
TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/verizon_auction_test \
  cargo test --manifest-path backend/Cargo.toml -- --ignored

# 3. Frontend lint, typecheck & production build (0 errors, 0 warnings)
pnpm --dir frontend lint
pnpm --dir frontend typecheck
pnpm --dir frontend build

# 4. Frontend design-system invariant audit on your modified files
grep -nE "shadow-|backdrop-|blur-|border-|divide-|rounded-(sm|md|lg|xl|2xl|full)|bg-transparent|/[0-9]{2}" <your-modified-frontend-files>
```

Keep pull requests focused, include clear before/after context (or screenshots for UI changes in both Light and Dark themes), and update relevant files under `docs/` whenever adding endpoints, migrations, environment variables, or workflows.
