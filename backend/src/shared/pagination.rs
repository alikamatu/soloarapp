use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub const DEFAULT_PAGE: u64 = 1;
pub const DEFAULT_PER_PAGE: u64 = 25;
pub const MAX_PER_PAGE: u64 = 100;

/// Standard query parameters for server-side pagination across list endpoints.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct PaginationParams {
    pub page: Option<u64>,
    pub per_page: Option<u64>,
}

impl PaginationParams {
    pub fn page(&self) -> u64 {
        self.page.unwrap_or(DEFAULT_PAGE).max(1)
    }

    pub fn per_page(&self) -> u64 {
        self.per_page
            .unwrap_or(DEFAULT_PER_PAGE)
            .clamp(1, MAX_PER_PAGE)
    }

    pub fn limit(&self) -> i64 {
        i64::try_from(self.per_page()).unwrap_or(MAX_PER_PAGE as i64)
    }

    pub fn offset(&self) -> i64 {
        let offset = self.page().saturating_sub(1).saturating_mul(self.per_page());
        i64::try_from(offset).unwrap_or(i64::MAX)
    }
}

/// Pagination metadata returned with paginated API responses.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, ToSchema)]
pub struct PaginationMeta {
    pub page: u64,
    pub per_page: u64,
    pub total: u64,
    pub total_pages: u64,
}

impl PaginationMeta {
    pub fn new(page: u64, per_page: u64, total: u64) -> Self {
        let normalized_page = page.max(1);
        let normalized_per_page = per_page.clamp(1, MAX_PER_PAGE);
        let total_pages = total.div_ceil(normalized_per_page);

        Self {
            page: normalized_page,
            per_page: normalized_per_page,
            total,
            total_pages,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_clamping_work() {
        let defaults = PaginationParams::default();
        assert_eq!(defaults.page(), DEFAULT_PAGE);
        assert_eq!(defaults.per_page(), DEFAULT_PER_PAGE);
        assert_eq!(defaults.limit(), DEFAULT_PER_PAGE as i64);
        assert_eq!(defaults.offset(), 0);

        let clamped = PaginationParams {
            page: Some(0),
            per_page: Some(500),
        };
        assert_eq!(clamped.page(), 1);
        assert_eq!(clamped.per_page(), MAX_PER_PAGE);
        assert_eq!(clamped.offset(), 0);

        let second_page = PaginationParams {
            page: Some(3),
            per_page: Some(20),
        };
        assert_eq!(second_page.limit(), 20);
        assert_eq!(second_page.offset(), 40);
    }

    #[test]
    fn pagination_meta_computes_total_pages() {
        assert_eq!(PaginationMeta::new(1, 25, 0).total_pages, 0);
        assert_eq!(PaginationMeta::new(1, 25, 1).total_pages, 1);
        assert_eq!(PaginationMeta::new(1, 25, 25).total_pages, 1);
        assert_eq!(PaginationMeta::new(1, 25, 26).total_pages, 2);
    }
}
