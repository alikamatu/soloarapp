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
