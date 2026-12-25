export type UserRole = "admin" | "customer";

export type UserStatus = "active" | "suspended" | "pending";

export interface SessionUser {
  id: string;
  username: string | null;
  email: string;
  full_name: string;
  company_name: string | null;
  role: UserRole;
  status: UserStatus;
  email_verified: boolean;
  must_change_password: boolean;
  last_login_at: string | null;
  created_at: string;
}

export interface RegisterResponse {
  user: SessionUser;
  verification_required: boolean;
  verification_email_sent: boolean;
  message: string;
}

export interface VerifyResetTokenResponse {
  valid: boolean;
  expires_at: string;
}

export interface UserSessionRecord {
  id: string;
  ip_address: string | null;
  user_agent: string | null;
  created_at: string;
  expires_at: string;
  is_current: boolean;
}

export interface UserRecord {
  id: string;
  username: string | null;
  email: string;
  full_name: string;
  company_name: string | null;
  role: UserRole;
  status: UserStatus;
  status_reason: string | null;
  status_changed_at: string | null;
  status_changed_by_email: string | null;
  must_change_password: boolean;
  email_verified: boolean;
  email_verified_at: string | null;
  terms_accepted_at: string | null;
  privacy_policy_accepted_at: string | null;
  last_login_at: string | null;
  created_at: string;
  updated_at: string;
  active_session_count: number;
}

export interface UserStats {
  total: number;
  active: number;
  suspended: number;
  pending: number;
  admins: number;
  customers: number;
}

export interface RevokeSessionsResponse {
  user_id: string;
  revoked_sessions: number;
  message: string;
}

export interface BulkStatusUpdateResponse {
  updated_count: number;
  revoked_sessions: number;
  status: UserStatus;
  message: string;
}

export interface AdminActionEmailResponse {
  user_id: string;
  email: string;
  email_sent: boolean;
  revoked_sessions: number;
  message: string;
}

export interface UserActivityRecord {
  id: string;
  actor_user_id: string | null;
  actor_email: string | null;
  actor_full_name: string | null;
  action: string;
  entity_type: string;
  entity_id: string | null;
  ip_address: string | null;
  user_agent: string | null;
  metadata: Record<string, unknown>;
  created_at: string;
}

export type AuctionStatus = "draft" | "published" | "closed" | "archived";

export type AuctionAccessScope = "all_customers" | "selected_customers";

export type BatchStatus =
  | "draft"
  | "ready_for_review"
  | "published"
  | "closed"
  | "archived";

export interface AuctionRecord {
  id: string;
  title: string;
  reference_code: string | null;
  description: string | null;
  status: AuctionStatus;
  access_scope: AuctionAccessScope;
  timezone: string;
  opens_at: string | null;
  closes_at: string | null;
  published_at: string | null;
  closed_at: string | null;
  archived_at: string | null;
  created_by_email: string | null;
  created_at: string;
  updated_at: string;
  batch_count: number;
  published_batch_count: number;
  item_count: number;
  published_item_count: number;
  bid_count: number;
  selected_customer_count: number;
}

export interface AuctionBatchRecord {
  id: string;
  auction_id: string;
  batch_name: string;
  batch_date: string | null;
  status: BatchStatus;
  published_at: string | null;
  created_by_email: string | null;
  created_at: string;
  updated_at: string;
  item_count: number;
  published_item_count: number;
  import_count: number;
}

export interface AuctionCustomerAccessRecord {
  customer_id: string;
  username: string | null;
  email: string;
  full_name: string;
  company_name: string | null;
  status: UserStatus;
  granted_by_email: string | null;
  granted_at: string;
}

export interface AuctionDetail extends AuctionRecord {
  batches: AuctionBatchRecord[];
  selected_customers: AuctionCustomerAccessRecord[];
}

export interface AuctionAccessControl {
  auction_id: string;
  access_scope: AuctionAccessScope;
  customers: AuctionCustomerAccessRecord[];
}

export interface AuctionDashboardStats {
  total_auctions: number;
  draft_auctions: number;
  published_auctions: number;
  closed_auctions: number;
  archived_auctions: number;
  closing_within_48h: number;
  total_batches: number;
  draft_batches: number;
  published_batches: number;
  total_items: number;
  published_items: number;
  total_bids: number;
  active_customers: number;
  pending_customers: number;
  pending_imports: number;
  failed_imports: number;
}

export interface AuctionDashboardSummary {
  stats: AuctionDashboardStats;
  closing_soon: AuctionRecord[];
  draft_queue: AuctionRecord[];
  recent_auctions: AuctionRecord[];
  recent_activity: UserActivityRecord[];
}

export interface AuctionLifecycleOutcome {
  auction: AuctionRecord;
  affected_batches: number;
  affected_items: number;
  locked_bids: number;
  message: string;
}

export type ImportStatus =
  | "UPLOADED"
  | "VALIDATING"
  | "PROCESSING"
  | "READY_FOR_REVIEW"
  | "PUBLISHED"
  | "FAILED";

export interface ColumnMapping {
  source_item_id?: string | null;
  model?: string | null;
  category?: string | null;
  grade?: string | null;
  condition?: string | null;
  description?: string | null;
  quantity?: string | null;
  reference_price?: string | null;
  offer_price_column?: string | null;
}

export interface ImportValidationSummary {
  total_active_rows?: number;
  valid_rows?: number;
  error_rows?: number;
  deleted_rows?: number;
  edited_rows?: number;
  added_rows?: number;
  missing_item_id?: number;
  duplicate_in_file?: number;
  duplicate_in_batch?: number;
  invalid_quantity?: number;
  invalid_price?: number;
  unmapped_columns?: string[];
}

export interface ImportRecord {
  id: string;
  auction_id: string;
  auction_title: string;
  auction_status: AuctionStatus;
  auction_batch_id: string;
  batch_name: string;
  batch_status: BatchStatus;
  original_file_id: string;
  original_filename: string;
  content_type: string;
  byte_size: number;
  sha256_checksum: string;
  status: ImportStatus;
  worksheet_name: string | null;
  available_worksheets: string[];
  original_headers: string[];
  working_headers: string[];
  column_mapping: ColumnMapping;
  duplicate_file_warning: boolean;
  total_rows: number;
  valid_rows: number;
  error_rows: number;
  validation_summary: ImportValidationSummary;
  error_message: string | null;
  started_at: string | null;
  completed_at: string | null;
  confirmed_by_email: string | null;
  confirmed_at: string | null;
  created_by_email: string | null;
  created_at: string;
  updated_at: string;
}

export interface ImportRowError {
  id: string;
  row_number: number;
  source_item_id: string | null;
  column_name: string | null;
  error_code: string;
  error_message: string;
  raw_value: string | null;
  created_at: string;
}

export interface ImportGridRow {
  id: string;
  row_number: number;
  original_data: Record<string, string>;
  working_data: Record<string, string>;
  is_deleted: boolean;
  is_added: boolean;
  is_edited: boolean;
  is_valid: boolean;
  errors: ImportRowError[];
}

export interface ImportPreviewItem {
  row_number: number;
  source_item_id: string;
  model: string | null;
  category: string | null;
  grade: string | null;
  condition: string | null;
  description: string | null;
  quantity: number;
  reference_price: string | null;
  attributes: Record<string, string>;
}

export interface ConfirmImportOutcome {
  import: ImportRecord;
  imported_items: number;
  skipped_error_rows: number;
  batch_published: boolean;
  message: string;
}

export interface ColumnMappingTemplate {
  id: string;
  name: string;
  description: string | null;
  worksheet_name: string | null;
  mapping: ColumnMapping;
  is_default: boolean;
  created_by_email: string | null;
  created_at: string;
  updated_at: string;
}

export type ItemAvailabilityStatus =
  | "draft"
  | "published"
  | "closed"
  | "unavailable";

export interface InventoryItemRecord {
  id: string;
  auction_id: string;
  auction_title: string;
  auction_batch_id: string;
  batch_name: string;
  import_id: string | null;
  source_item_id: string;
  source_row_number: number;
  model: string | null;
  category: string | null;
  grade: string | null;
  condition: string | null;
  description: string | null;
  quantity: number;
  reference_price: string | null;
  availability_status: ItemAvailabilityStatus;
  created_at: string;
  updated_at: string;
}

export interface InventoryItemDetail extends InventoryItemRecord {
  attributes: Record<string, string>;
  raw_row_data: Record<string, string> | null;
}

export interface InventoryBatchFacet {
  id: string;
  batch_name: string;
  status: BatchStatus;
  item_count: number;
}

export interface InventoryFacets {
  grades: string[];
  categories: string[];
  conditions: string[];
  batches: InventoryBatchFacet[];
}

export type BidStatus = "submitted" | "revised" | "withdrawn" | "locked";

export type ObservationType =
  | "submitted_bid"
  | "winning_price"
  | "final_price";

export type OutcomeStatus =
  | "won"
  | "lost"
  | "unsold"
  | "cancelled"
  | "pending";

export type ExportStatus = "PENDING" | "PROCESSING" | "COMPLETED" | "FAILED";

export type BidSubmissionType = "individual" | "bulk";

export interface CustomerBidSheet {
  import_id: string;
  auction_id: string;
  auction_batch_id: string;
  batch_name: string;
  batch_status: string;
  original_filename: string;
  original_stem: string;
  worksheet_name: string | null;
  headers: string[];
  offer_price_column: string;
  listing_id_column: string | null;
  total_listings: number;
  submitted_count: number;
  draft_count: number;
  submitted_total_value: string;
  draft_total_value: string;
  last_submitted_at: string | null;
  last_draft_at: string | null;
}

export interface AuctionBidSheets {
  auction_id: string;
  auction_title: string;
  auction_status: AuctionStatus;
  opens_at: string | null;
  closes_at: string | null;
  bidding_open: boolean;
  bidding_closed_reason: string | null;
  customer_username: string;
  total_draft_count: number;
  total_submitted_count: number;
  sheets: CustomerBidSheet[];
}

export interface BidSheetGridRow {
  auction_item_id: string;
  source_item_id: string;
  source_row_number: number;
  category: string | null;
  grade: string | null;
  description: string | null;
  quantity: number;
  availability_status: ItemAvailabilityStatus;
  cells: Record<string, string>;
  active_bid_item_id: string | null;
  submitted_amount: string | null;
  submitted_status: BidStatus | null;
  submitted_at: string | null;
  draft_amount: string | null;
  draft_updated_at: string | null;
  effective_amount: string | null;
  line_total: string | null;
  has_unsaved_draft: boolean;
}

export interface SaveDraftsResult {
  import_id: string;
  saved_count: number;
  cleared_count: number;
  total_sheet_drafts: number;
}

export interface ImportedPriceIssue {
  row_number: number;
  listing_id: string | null;
  raw_value: string | null;
  message: string;
}

export interface ImportCustomerPricesResult {
  import_id: string;
  uploaded_filename: string;
  matched_rows: number;
  blank_rows: number;
  unmatched_rows: number;
  invalid_rows: number;
  total_sheet_drafts: number;
  issues: ImportedPriceIssue[];
}

export interface SubmittedFileSummary {
  import_id: string;
  original_filename: string;
  customer_filename: string;
  submitted_count: number;
  revised_count: number;
  unchanged_count: number;
  total_offer_value: string;
}

export interface BidSubmissionResult {
  bid_id: string;
  auction_id: string;
  submission_type: BidSubmissionType;
  submitted_username: string;
  total_submitted: number;
  total_revised: number;
  total_unchanged: number;
  total_offer_value: string;
  submitted_at: string;
  files: SubmittedFileSummary[];
}

export interface CustomerSubmittedFile {
  import_id: string;
  auction_id: string;
  auction_title: string;
  auction_status: AuctionStatus;
  auction_batch_id: string;
  original_filename: string;
  original_stem: string;
  customer_filename: string;
  worksheet_name: string | null;
  customer_id: string;
  username: string;
  customer_full_name: string;
  customer_company_name: string | null;
  bid_count: number;
  total_units: number;
  total_offer_value: string;
  last_submitted_at: string;
  has_locked_bids: boolean;
  is_offline: boolean;
  source_filename: string | null;
}

export interface MyBidItem {
  bid_item_id: string;
  bid_id: string;
  auction_id: string;
  auction_title: string;
  auction_status: AuctionStatus;
  import_id: string | null;
  original_filename: string | null;
  auction_item_id: string;
  source_item_id: string;
  category: string | null;
  grade: string | null;
  description: string | null;
  quantity: number;
  unit_offer_price: string;
  line_total: string;
  status: BidStatus;
  submitted_username: string;
  submitted_at: string;
  revision_count: number;
}

export interface BidRevision {
  id: string;
  bid_item_id: string;
  revision_number: number;
  previous_amount: string;
  new_amount: string;
  reason: string | null;
  changed_by_username: string | null;
  created_at: string;
}

export interface AdminBidSheetSummary {
  import_id: string;
  auction_batch_id: string;
  batch_name: string;
  original_filename: string;
  original_stem: string;
  worksheet_name: string | null;
  headers: string[];
  offer_price_column: string;
  total_listings: number;
  listings_with_bids: number;
  participating_customers: number;
  total_active_bids: number;
  tied_listings: number;
  highest_bid_total_value: string;
  adjusted_bid_total_value: string;
  margin_total_value: string;
  deduction_skipped_count: number;
  configured_deduction: string | null;
  effective_deduction: string;
  deduction_scope: DeductionScope;
}

export interface AdminAuctionBidOverview {
  auction_id: string;
  auction_title: string;
  auction_status: AuctionStatus;
  total_sheets: number;
  total_listings: number;
  listings_with_bids: number;
  participating_customers: number;
  total_active_bids: number;
  tied_listings: number;
  highest_bid_total_value: string;
  adjusted_bid_total_value: string;
  total_margin_value: string;
  deduction_skipped_count: number;
  global_deduction: string | null;
  has_any_deductions: boolean;
  sheets: AdminBidSheetSummary[];
  customer_files: CustomerSubmittedFile[];
}

export interface AdminAggregatedBid {
  auction_item_id: string;
  auction_id: string;
  auction_batch_id: string;
  import_id: string | null;
  original_filename: string;
  original_stem: string;
  source_item_id: string;
  source_row_number: number;
  category: string | null;
  grade: string | null;
  description: string | null;
  quantity: number;
  cells: Record<string, string>;
  winning_bid_item_id: string | null;
  winning_customer_id: string | null;
  winning_username: string | null;
  winning_unit_price: string | null;
  extended_total: string | null;
  deduction_amount: string;
  configured_deduction: string;
  deduction_scope: DeductionScope;
  adjusted_unit_price: string | null;
  adjusted_extended_total: string | null;
  margin_total: string | null;
  deduction_skipped: boolean;
  winning_submitted_at: string | null;
  bid_count: number;
  tied_bid_count: number;
  has_tie: boolean;
  runner_up_price: string | null;
  has_tie_override: boolean;
  tie_override_reason: string | null;
  price_warning_triggered?: boolean;
  price_warning_acknowledged?: boolean;
  price_warning_summary?: string | null;
}

/** Which rule set the commission: a hand-edited price, the bidder, the file, or the auction. */
export type DeductionScope =
  | "manual"
  | "per_customer"
  | "per_file"
  | "global"
  | "none";

/** `highest_bid` ranks original bids; `highest_after_commission` ranks what reaches Verizon. */
export type WinnerRule = "highest_bid" | "highest_after_commission";

export interface BidderDeduction {
  customer_id: string;
  label: string;
  is_offline: boolean;
  override_amount: string | null;
}

export interface FileDeduction {
  import_id: string;
  original_filename: string;
  original_stem: string;
  override_amount: string | null;
  effective_amount: string;
  scope: DeductionScope;
  updated_at: string | null;
}

export interface AuctionDeductions {
  auction_id: string;
  global_deduction: string | null;
  notes: string | null;
  updated_at: string | null;
  files: FileDeduction[];
  bidders: BidderDeduction[];
  winner_rule: WinnerRule;
  winner_rule_affected_lots: number;
}

/** A customer as they are named on bid files and Award Invoices. */
export interface Bidder {
  customer_id: string;
  label: string;
  short_name: string | null;
  bill_to_name: string;
  username: string | null;
  email: string | null;
  is_offline: boolean;
}

export interface OfflineBidIssue {
  row_number: number;
  listing_id: string | null;
  raw_value: string | null;
  message: string;
}

export interface OfflineBidPreview {
  filename: string;
  import_id: string | null;
  sale_code: string | null;
  customer_id: string | null;
  bidder_match: "exact" | "similar" | "none";
  suggested_name: string | null;
  header_position: "first_row" | "moved" | "missing";
  matched_lots: number;
  priced_lots: number;
  price_warning_count: number;
  total_offer_value: string;
  existing_bid_count: number;
  issues: OfflineBidIssue[];
}

export interface OfflineBidUploadResult {
  import_id: string;
  sale_code: string;
  customer_id: string;
  bidder: string;
  filename: string;
  added: number;
  changed: number;
  unchanged: number;
  removed: number;
  price_warning_count: number;
  issues: OfflineBidIssue[];
}

export interface SaleDetails {
  import_id: string;
  original_filename: string;
  sale_code: string;
  lot_number: string | null;
  award_date: string | null;
}

export interface AwardInvoice {
  import_id: string;
  customer_id: string;
  bidder: string;
  bill_to_name: string;
  sale_code: string;
  lot_number: string | null;
  award_date: string;
  filename: string;
  line_count: number;
  total_units: number;
  total_amount: string;
}

export interface CompetingBid {
  bid_item_id: string;
  bid_id: string;
  customer_id: string;
  username: string;
  full_name: string;
  company_name: string | null;
  unit_offer_price: string;
  status: BidStatus;
  submitted_at: string;
  revision_count: number;
  is_current_winner: boolean;
  is_tie_override: boolean;
  price_warning_triggered?: boolean;
  price_warning_acknowledged?: boolean;
  price_warning_summary?: string | null;
}

export interface AdminCustomerSheetPreviewRow {
  auction_item_id: string;
  source_item_id: string;
  source_row_number: number;
  quantity: number;
  cells: Record<string, string>;
  unit_offer_price: string | null;
  username: string | null;
  line_total: string | null;
  status: BidStatus | null;
  submitted_at: string | null;
}

export type ExportType =
  | "aggregated_highest"
  | "individual_customer"
  | "all_bids_detail"
  | "wess_submission"
  | "verizon_sheet";

export type ExportFileFormat = "xlsx" | "csv";

export interface ExportSettings {
  default_format: ExportFileFormat;
  excluded_columns: string[];
  default_filename_pattern: string;
  include_unbid_rows: boolean;
  preserve_worksheet_name: boolean;
  multi_sheet_default: boolean;
  updated_at: string | null;
}

export interface ExportColumnDescriptor {
  name: string;
  source: "verizon_original" | "computed" | string;
  default_included_for_verizon: boolean;
}

export interface AvailableExportColumns {
  columns: ExportColumnDescriptor[];
  verizon_preset_excluded: string[];
  internal_preset_excluded: string[];
}

export interface ExportRecord {
  id: string;
  auction_id: string;
  auction_title: string;
  auction_reference_code: string | null;
  auction_batch_id: string | null;
  import_id: string | null;
  source_original_filename: string | null;
  customer_id: string | null;
  customer_username: string | null;
  export_type: ExportType;
  format: ExportFileFormat;
  status: ExportStatus;
  filename: string;
  original_filename_stem: string | null;
  sha256_checksum: string | null;
  byte_size: number | null;
  row_count: number;
  aggregation_rule: string | null;
  excluded_columns: string[];
  included_columns: string[];
  include_unbid_rows: boolean;
  multi_sheet: boolean;
  data_snapshot: Record<string, unknown>;
  error_message: string | null;
  created_by_email: string | null;
  completed_at: string | null;
  created_at: string;
  snapshot_count: number;
}

export interface HighestBidSnapshot {
  id: string;
  export_id: string;
  auction_id: string;
  import_id: string | null;
  auction_item_id: string;
  source_item_id: string;
  original_filename: string;
  worksheet_name: string | null;
  quantity: number;
  winning_bid_item_id: string | null;
  winning_customer_id: string | null;
  winning_username: string | null;
  winning_unit_price: string | null;
  extended_total: string | null;
  deduction_amount: string;
  deduction_scope: string;
  adjusted_unit_price: string | null;
  adjusted_extended_total: string | null;
  bid_count: number;
  runner_up_price: string | null;
  has_tie: boolean;
  row_snapshot: Record<string, string>;
  created_at: string;
}

export interface MatchedWonRowSummary {
  row_number: number;
  listing_id: string;
  original_filename: string;
  quantity: number;
  winning_customer_id: string | null;
  winning_username: string | null;
  snapshot_unit_price: string | null;
  expected_verizon_price: string | null;
  verizon_won_price: string | null;
  deduction_added_back: string;
  restored_customer_price: string | null;
  extended_total: string | null;
  margin_total: string | null;
  price_mismatch: boolean;
  outcome: OutcomeStatus;
}

export interface UnmatchedWonRow {
  row_number: number;
  listing_id: string | null;
  reason: string;
}

export interface CustomerWinnerSummary {
  customer_id: string;
  username: string;
  full_name: string;
  email: string;
  company_name: string | null;
  won_listings: number;
  total_units: number;
  total_won_value: string;
  verizon_cost_total: string;
  margin_total: string;
}

export interface MatchVerizonWonResult {
  auction_id: string;
  export_id: string | null;
  uploaded_filename: string;
  source_file_id: string;
  total_uploaded_rows: number;
  matched_won_count: number;
  unmatched_count: number;
  no_winner_count: number;
  price_mismatch_count: number;
  lost_count: number;
  not_awarded_count: number;
  review_count: number;
  total_won_value: string;
  total_verizon_cost: string;
  total_deduction_added_back: string;
  matched_rows: MatchedWonRowSummary[];
  unmatched_rows: UnmatchedWonRow[];
  winners_by_customer: CustomerWinnerSummary[];
}

export interface AuctionResultRecord {
  id: string;
  auction_id: string;
  auction_title: string;
  auction_batch_id: string;
  auction_item_id: string;
  source_item_id: string;
  original_filename: string | null;
  category: string | null;
  grade: string | null;
  description: string | null;
  quantity: number;
  cells: Record<string, string>;
  winning_customer_id: string | null;
  winning_username: string | null;
  winning_full_name: string | null;
  winning_company_name: string | null;
  winning_bid_item_id: string | null;
  winning_bid_amount: string | null;
  verizon_award_price: string | null;
  applied_deduction: string | null;
  final_price: string | null;
  extended_total: string | null;
  margin_total: string | null;
  outcome_status: OutcomeStatus;
  result_date: string;
  created_at: string;
}

export type AuditSeverity = "info" | "warning" | "critical";

export type AuditCategory =
  | "auth"
  | "security"
  | "user"
  | "auction"
  | "batch"
  | "import"
  | "inventory"
  | "bid"
  | "pricing"
  | "export"
  | "results"
  | "audit"
  | "system";

export type AuditActorRoleFilter = "" | "admin" | "customer" | "system";

export interface AuditLogRecord {
  id: string;
  actor_user_id: string | null;
  actor_username: string | null;
  actor_email: string | null;
  actor_full_name: string | null;
  actor_role: string;
  category: AuditCategory;
  severity: AuditSeverity;
  action: string;
  entity_type: string;
  entity_id: string | null;
  ip_address: string | null;
  user_agent: string | null;
  request_id: string | null;
  metadata: Record<string, unknown>;
  created_at: string;
}

export interface AuditCategoryCount {
  category: string;
  count: number;
}

export interface AuditSummary {
  total_events: number;
  events_last_24h: number;
  events_last_7d: number;
  security_alerts_24h: number;
  high_impact_events_24h: number;
  unique_actors_24h: number;
  oldest_event_at: string | null;
  newest_event_at: string | null;
  immutable_trigger_protected: boolean;
  category_counts: AuditCategoryCount[];
  available_actions: string[];
  available_entity_types: string[];
}

export interface AuditLogDetail {
  event: AuditLogRecord;
  request_events: AuditLogRecord[];
  entity_timeline: AuditLogRecord[];
}

export interface AnalyticsOverviewKpis {
  range: string;
  total_gross_bid_value: string;
  total_won_customer_value: string;
  total_verizon_award_cost: string;
  total_realized_margin: string;
  margin_percent: string;
  published_listings: number;
  listings_with_bids: number;
  bid_coverage_percent: string;
  total_active_bids: number;
  avg_bids_per_covered_listing: string;
  participating_customers: number;
  won_lots_count: number;
  price_warnings_caught: number;
  price_warnings_acknowledged: number;
  learned_price_profiles: number;
}

export interface DailyBidActivityPoint {
  date: string;
  bid_count: number;
  unique_bidders: number;
  total_bid_value: string;
  total_bid_value_num: number;
}

export interface AuctionPerformanceRow {
  auction_id: string;
  title: string;
  status: string;
  total_listings: number;
  covered_listings: number;
  coverage_percent: string;
  active_bidders: number;
  gross_highest_bid_value: string;
  won_customer_value: string;
  realized_margin: string;
  created_at: string;
}

export interface TopCustomerPerformance {
  customer_id: string;
  username: string;
  full_name: string;
  company_name: string | null;
  bids_placed: number;
  won_lots: number;
  win_rate_percent: string;
  total_bid_value: string;
  total_won_value: string;
}

export interface InventoryDemandBreakdown {
  label: string;
  listings_count: number;
  covered_listings: number;
  coverage_percent: string;
  total_bids: number;
  avg_unit_price: string | null;
  gross_bid_value: string;
}

export interface AdminDashboardAnalytics {
  kpis: AnalyticsOverviewKpis;
  daily_activity: DailyBidActivityPoint[];
  auction_performance: AuctionPerformanceRow[];
  top_customers: TopCustomerPerformance[];
  category_breakdown: InventoryDemandBreakdown[];
  grade_breakdown: InventoryDemandBreakdown[];
}

export type CustomerBidOutcome =
  | "won"
  | "not_awarded"
  | "pending"
  | "active"
  | "withdrawn";

export interface CustomerHistorySummary {
  auctions_participated: number;
  total_bids: number;
  won_count: number;
  not_awarded_count: number;
  pending_count: number;
  active_count: number;
  withdrawn_count: number;
  win_rate_percent: string;
  total_won_value: string;
  total_active_bid_value: string;
}

export interface CustomerAuctionHistory {
  auction_id: string;
  auction_title: string;
  auction_status: string;
  closes_at: string | null;
  sheets_bid: number;
  total_bids: number;
  won_count: number;
  not_awarded_count: number;
  pending_count: number;
  total_bid_value: string;
  total_won_value: string;
  last_submitted_at: string;
  last_result_date: string | null;
}

export interface CustomerHistoryItem {
  bid_item_id: string;
  auction_id: string;
  auction_title: string;
  auction_status: string;
  import_id: string | null;
  original_filename: string | null;
  auction_item_id: string;
  source_item_id: string;
  category: string | null;
  grade: string | null;
  description: string | null;
  sku: string | null;
  quantity: number;
  your_unit_offer: string;
  your_extended_offer: string;
  awarded_unit_price: string | null;
  awarded_extended_total: string | null;
  outcome: CustomerBidOutcome;
  revision_count: number;
  submitted_at: string;
  result_date: string | null;
}

export interface CustomerHistoryResponse {
  summary: CustomerHistorySummary;
  auction_summaries: CustomerAuctionHistory[];
  items: CustomerHistoryItem[];
  pagination: {
    page: number;
    per_page: number;
    total: number;
    total_pages: number;
  };
}

export type MatchTier = "sku_grade" | "desc_grade" | "category_grade";
export type PriceWarningSeverity =
  | "none"
  | "insufficient_data"
  | "below_range"
  | "above_range"
  | "severe_low"
  | "severe_high";

export interface PriceRangeSummary {
  match_tier: MatchTier;
  match_tier_label: string;
  display_label: string;
  observation_type: ObservationType;
  observation_count: number;
  min_price: string;
  p25_price: string;
  median_price: string;
  p75_price: string;
  max_price: string;
  avg_price: string;
  normal_low: string | null;
  normal_high: string | null;
  most_recent_observation_at: string | null;
}

export interface PriceValidationItem {
  auction_item_id: string;
  source_item_id: string;
  entered_price: string;
  severity: PriceWarningSeverity;
  is_warning: boolean;
  is_severe: boolean;
  message: string | null;
  reference: PriceRangeSummary | null;
}

export interface ValidatePricesResponse {
  guard_enabled: boolean;
  warning_count: number;
  severe_count: number;
  items: PriceValidationItem[];
}

export interface PricingThresholdConfig {
  id: string;
  name: string;
  is_enabled: boolean;
  observation_type: ObservationType;
  min_sample_size: number;
  low_iqr_multiplier: string;
  high_iqr_multiplier: string;
  fallback_pct_low: string;
  fallback_pct_high: string;
  severe_low_ratio: string;
  severe_high_ratio: string;
  total_profiles: number;
  total_observations: number;
  updated_at: string;
}

export interface PriceProfileRecord {
  id: string;
  match_tier: MatchTier;
  match_tier_label: string;
  comparable_key: string;
  display_label: string;
  sku: string | null;
  category: string | null;
  grade: string | null;
  observation_type: ObservationType;
  observation_count: number;
  min_price: string | null;
  p25_price: string | null;
  median_price: string | null;
  p75_price: string | null;
  max_price: string | null;
  avg_price: string | null;
  most_recent_observation_at: string | null;
  updated_at: string;
}

export interface RecalculateProfilesResult {
  observations_synced: number;
  profiles_updated: number;
  recalculated_at: string;
}

export interface PriceObservationRecord {
  id: string;
  auction_item_id: string | null;
  match_tier: MatchTier;
  comparable_key: string;
  sku: string | null;
  model: string | null;
  category: string | null;
  grade: string | null;
  observation_type: ObservationType;
  price: string;
  observed_at: string;
  source_reference: string | null;
  is_excluded: boolean;
  exclusion_reason: string | null;
}
