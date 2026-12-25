use axum::routing::{delete, get, post, put};
use axum::Router;

use crate::api::AppState;

use super::handler;

pub fn router() -> Router<AppState> {
    Router::new()
        // Customer Verizon Excel-sheet bidding workspace
        .route(
            "/auctions/{auction_id}/bid-sheets",
            get(handler::list_auction_bid_sheets),
        )
        .route(
            "/auctions/{auction_id}/bid-sheets/{import_id}/rows",
            get(handler::list_bid_sheet_rows),
        )
        .route(
            "/auctions/{auction_id}/bid-sheets/{import_id}/drafts",
            put(handler::save_sheet_drafts),
        )
        .route(
            "/auctions/{auction_id}/bid-sheets/{import_id}/import-prices",
            post(handler::import_customer_prices),
        )
        // Customer submissions, history & own file downloads
        .route(
            "/bids/sheets/{import_id}/submit",
            post(handler::submit_sheet_bids),
        )
        .route("/bids/bulk", post(handler::submit_bulk_bids))
        .route("/bids/my-files", get(handler::list_my_submitted_files))
        .route(
            "/bids/my-files/{import_id}/download",
            get(handler::download_my_bid_file),
        )
        .route("/bids/my-bids", get(handler::list_my_bids))
        .route(
            "/bids/items/{bid_item_id}",
            delete(handler::withdraw_bid_item),
        )
        .route(
            "/bids/items/{bid_item_id}/revisions",
            get(handler::list_bid_item_revisions),
        )
        // Admin aggregation, tie review & individual customer bid files
        .route(
            "/admin/auctions/{auction_id}/bid-overview",
            get(handler::get_admin_auction_bid_overview),
        )
        .route(
            "/admin/auctions/{auction_id}/deductions",
            get(handler::get_auction_deductions)
                .put(handler::update_auction_deductions)
                .delete(handler::clear_auction_deductions),
        )
        .route(
            "/admin/auctions/{auction_id}/aggregated-bids",
            get(handler::list_admin_aggregated_bids),
        )
        .route(
            "/admin/auctions/{auction_id}/bid-sheets/{import_id}/customers/{customer_id}",
            get(handler::preview_admin_customer_sheet),
        )
        .route(
            "/admin/auctions/{auction_id}/bid-sheets/{import_id}/customers/{customer_id}/download",
            get(handler::download_admin_customer_sheet),
        )
        .route(
            "/admin/bid-items/{auction_item_id}/competing",
            get(handler::list_competing_bids),
        )
        .route(
            "/admin/bid-items/{auction_item_id}/tie-override",
            put(handler::set_tie_override).delete(handler::clear_tie_override),
        )
        .route(
            "/admin/bid-items/{auction_item_id}/submission-price",
            put(handler::set_submission_price),
        )
}
