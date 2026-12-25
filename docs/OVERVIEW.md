# WessBids Platform Overview

This document explains what **WessBids** does, who uses it, how daily wholesale auction operations flow end to end, and how every screen in the Admin and Customer portals maps to the business lifecycle.

For low-level technical design, database schema, and middleware details, see [ARCHITECTURE.md](ARCHITECTURE.md).

---

## 1. Purpose & Problem Statement

Wholesale telecom device buyers receive daily inventory workbooks (for example, Verizon bid sheets such as `122126-1I.xlsx`, `122126-2T.xlsx`, `122126-3T.xlsx`, and `122126-4I.xlsx`) containing hundreds of device lots identified by `Listing Id`. Managing these auctions over ad-hoc spreadsheets and email leads to:

- Broken column schemas or accidental edits to original vendor files.
- Costly customer typo mistakes (e.g., entering `$5,200` instead of `$520`, or `$52` instead of `$520`).
- Tedious manual aggregation to find the highest customer bid per `Listing Id` across dozens of returned sheets.
- Error-prone margin deduction calculations before submitting consolidated offers back to Verizon, followed by manual add-back when Verizon returns the awarded winners list.
- Lack of customer bid isolation and missing audit trails.

**WessBids** replaces that entire manual pipeline with a single auditable platform while preserving the exact spreadsheet semantics buyers and vendors already rely on.

---

## 2. User Roles & Isolation

| Role | Access Scope | Primary Responsibilities |
| --- | --- | --- |
| **Administrator (`admin`)** | `/admin/*` and `/design-system` | Manage auctions and daily batches; upload, edit, validate, and publish Verizon spreadsheets; manage customer accounts and auction allowlists; inspect competing bids and resolve ties; configure invisible margin deductions; export consolidated & individual workbooks; upload Verizon Won-Bids files to reconcile winners; tune Statistical Price Guard thresholds; review immutable audit logs. |
| **Customer (`customer`)** | `/customer/*` | Register (with email verification) or sign in to an admin-created account; browse authorized live auctions and published inventory; bid inside an Excel-grid sheet workspace (or upload an offline-filled sheet); receive real-time Statistical Price Guard mistake warnings; submit per-file or bulk bids and revise them prior to auction close; download own submitted files; review personal bid history and won-lot outcomes. |

> **Privacy Boundary:** Customers can **never** view other customers' bids, competing offers, admin invisible deductions, or other customers' won lots. All isolation is enforced server-side in Rust handlers and SQL repositories.

---

## 3. End-to-End Operational Lifecycle

```mermaid
flowchart LR
    A["1. Upload Verizon Sheets<br/>(.xlsx / .xls / .csv)"] --> B["2. Edit, Map & Validate<br/>(Original File Preserved)"]
    B --> C["3. Publish Auction &<br/>Assign Customer Access"]
    C --> D["4a. Platform Customers Bid by File<br/>(Excel Grid + Price Guard)"]
    B --> O["4b. Offline Bidders Fill the<br/>Bid Sheet and Email It Back"]
    D --> E["5. Admin Reviews Highest Bids,<br/>Ties & Commission"]
    O --> E
    E --> F["6. Export WESS File or Verizon Sheet<br/>& Save Winner Snapshots"]
    F --> G["7. Upload Verizon Award File<br/>(Auto-Match + Commission Add-Back)"]
    G --> H["8. Award Invoices, Customer History<br/>& Price Guard Learning"]
```

### Stage 1: Auction & Workbook Intake (`/admin/auctions`, `/admin/imports`)
1. An administrator creates an auction event (with open/close timestamps, timezone, and access scope: **All Active Customers** or **Invited Customers Only**) and creates one or more daily batches.
2. The administrator uploads Verizon workbooks (`.xlsx`, `.xls`, or `.csv`). WessBids computes a SHA-256 checksum and archives the **unmodified original file** permanently (`original_files`).
3. Inside the interactive Import Workspace, the administrator can switch worksheets, add/rename/delete columns, add/edit rows, adjust column mappings (defaulting `Listing Id` as the unique item identifier and `Unit Offer Price` as the editable bid column), convert/download the edited sheet as CSV or Excel, inspect validation/duplicate errors, and confirm publication into `auction_items`.
4. **Bid Sheet for Bidders** (`version=bid_sheet`) converts Verizon's file into the seven-column Excel sheet sent to offline bidders, named `{sale}.xlsx` (for example `122226-4T.xlsx`). Extra Verizon columns are dropped.

### Stage 2: Customer Bidding & Price Guard (`/customer/auctions`, `/customer/bulk-bidding`, `/customer/items`)
1. Authorized customers open an active auction in the **Bid Sheets Workspace** (`/customer/bulk-bidding`).
2. Each published Verizon file appears as a switchable sheet tab preserving its original filename and columns, with **`Unit Offer Price`** as the editable column.
3. Edits auto-save as drafts (`customer_bid_drafts`). Customers may also upload an offline-filled `.xlsx`/`.csv` sheet to auto-populate offers by `Listing Id`.
4. As prices are entered—and again in a pre-submit review modal—the **Statistical Price Guard** validates every bid against historical pricing profiles and alerts the customer to potential typos or statistical outliers (`normal`, `low`, `high`, `severe`).
5. Customers can submit one file at a time or **bulk-submit all sheets** at once. Every submitted file attaches the customer's username (`Customer Username` column) and remains editable until the auction closes, with every edit logged in `bid_revisions`.
6. **Offline bidders** return the sheet by email. An administrator drops the files on `/admin/bids` → **Add Returned Sheets**. The sale and bidder are read from each filename, confirmed on screen, and saved as ordinary bids, so they compete with platform bids. A new sheet from the same bidder for the same sale replaces the earlier one.

### Stage 3: Bid Aggregation, Tie-Breaking & Invisible Deductions (`/admin/bids`)
1. Administrators view real-time aggregated highest bids per `Listing Id` across all sheets, inspect all competing bids on any lot, and preview or download individual customer bid files.
2. When two customers submit the exact same highest price on a `Listing Id`, the **earliest submission timestamp** wins by default, flagged with a **Tie** indicator and an admin manual override option (`auction_item_tie_overrides`).
3. An administrator can give any lot to any of its bidders, set the Verizon price of a lot by hand, and edit or remove any bidder's bids. The **winner rule** decides whether lots go to the highest original bid (default) or to the highest bid after commission.
4. Administrators can configure **fixed-dollar invisible deductions** (commission) auction-wide, per bid file, or per bidder (`auction_bid_deductions`). The bidder's amount is used first, then the file's, then the auction's. Nothing is applied unless an administrator enters it:
   - Exported Verizon price = `Customer Highest Bid - Deduction`.
   - **Option A Safety Floor:** If `Customer Highest Bid <= Deduction`, the deduction is automatically skipped (`Applied Deduction = $0.00`, original bid preserved) and flagged with an amber warning badge.
   - The deducted dollar amount is stored invisibly so it is never exposed to customers and can be added back automatically once Verizon awards winners.

### Stage 4: Consolidated Exports & Winner Snapshots (`/admin/exports`)
1. Administrators configure reusable default export settings (file format `xlsx`/`csv`, excluded columns, include/exclude unbid rows, apply invisible deductions ON by default) and give each export a custom filename.
2. Generating an export writes an immutable **`highest_bid_snapshots`** record per `Listing Id` capturing the winning customer, original customer bid, applied invisible deduction, and Verizon-submitted price.
3. Two layouts follow one sale at a time: the **WESS File** (`{sale}-WESS.xlsx`), with the original bid in `Code` and the bidder's filename in `Sales Customer`, and the **Verizon Sheet** (`{sale}.xlsx`), which is Verizon's own seven columns with final prices.

### Stage 5: Verizon Won-Bids Reconciliation & Continuous Learning (`/admin/results`, `/customer/history`)
1. Once Verizon returns its awarded Won-Bids workbook, the administrator uploads it on `/admin/results`.
2. A lot is **won** when Verizon's `Unit Awarded Price` equals the submitted price, **lost** when it is higher or the lot is missing from the file, and **needs review** when it is lower. Any result can be corrected by hand.
3. WessBids matches every awarded `Listing Id` against `highest_bid_snapshots`, attributes the lot to the winning customer, **adds the invisible deduction back** to restore the customer's actual agreed billing price, and generates downloadable customer winner summaries.
4. Each winner gets one **Award Invoice** per sale (`{bidder} Award {sale}.xlsx`) at the price they bid. Platform customers download their own from `/customer/history`. The invoice date is the one set by an administrator, else the day in the sale code.
5. Both submitted bids and reconciled Verizon winning prices feed into `price_observations` and recalculate `price_profiles` so the Statistical Price Guard continuously sharpens its market ranges.

---

## 4. Application Route Map

### Public & Authentication Routes
| Route | Description |
| --- | --- |
| `/` | Single-screen split landing page with animated left-pane auth transitions and live 3D-tilted SVG bid-sheet preview. |
| `/login` | Split-screen sign-in view (auto-redirects authenticated users to their portal). |
| `/register` | Customer account self-registration (email, username, password, confirm password, Terms & Privacy dialogs). |
| `/verify-email` | Resend verification link auto-confirm, manual token verification, and resend form. |
| `/reset-password` | Request password reset via Resend or complete reset with single-use token. |

### Administrator Portal (`/admin/*`)
| Route | Description |
| --- | --- |
| `/admin/dashboard` | Operational KPIs, live/closing auctions, analytics charts, quick actions (including UI Components link), and full-width recent activity feed. |
| `/admin/auctions` | Auction creation, editing, batch management, lifecycle actions (publish, close, archive), and customer access allowlists. |
| `/admin/imports` | Workbook upload, interactive spreadsheet editor, column mapping templates, validation errors, format conversion, and confirm-to-inventory. |
| `/admin/bids` | Aggregated highest bids per `Listing Id`, competing bid inspection, winner and price overrides, returned-sheet uploads, per-bidder sheet editing and downloads, price outlier badges, and commission per auction, file, or bidder. |
| `/admin/exports` | WESS file, Verizon sheet, consolidated & per-customer CSV/Excel export builder, column exclusion checkboxes, saved default settings, and winner snapshot downloads. |
| `/admin/results` | Verizon Won-Bids upload matcher, automatic deduction add-back, per-customer winner breakdown, result corrections, sale details, and Award Invoices. |
| `/admin/customers` | Customer & admin user creation (role selector), search/filter, status transitions (suspend/reactivate), session revocation, password reset triggers, and bidder names (including offline bidders). |
| `/admin/audit-logs` | Searchable, filterable immutable audit log explorer with category summaries, forensic detail drawer, and CSV/Excel export. |
| `/admin/settings` | Admin profile, password/session management, and Statistical Price Guard threshold & learned profile controls. |
| `/design-system` | Admin-protected live UI Component Library showcase (`RoleGuard allowedRole="admin"`). |

### Customer Portal (`/customer/*`)
| Route | Description |
| --- | --- |
| `/customer/dashboard` | Live customer KPI summary, active authorized auctions, recent bid activity, and quick links to bid sheets. |
| `/customer/auctions` | Authorized live and recently closed auction directory with countdowns and sheet counts. |
| `/customer/items` | Searchable published inventory catalog with faceted filtering by batch, category, and grade. |
| `/customer/bulk-bidding` | Primary Excel-sheet bidding workspace with multi-file tabs, draft autosave, offline price import, real-time Price Guard warnings, and single/bulk submission. |
| `/customer/my-bids` | Submitted bid files (downloadable with username column), itemized bid list, revision history, and pre-close withdrawal. |
| `/customer/history` | Complete personal auction history, won/lost/pending outcomes, total won spend, Award Invoice downloads, and CSV/Excel history export. |
| `/customer/settings` | Customer profile, password change, active session revocation, and Light/Dark/System theme preferences. |
