-- Individual & bulk bidding, revision history, and deterministic statistical price data.

CREATE TABLE bids (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    auction_id        UUID NOT NULL REFERENCES auctions (id) ON DELETE RESTRICT,
    customer_id       UUID NOT NULL REFERENCES users (id) ON DELETE RESTRICT,
    submission_type   TEXT NOT NULL CHECK (submission_type IN ('individual', 'bulk')),
    submission_source TEXT NOT NULL DEFAULT 'web',
    idempotency_key   TEXT,
    notes             TEXT,
    submitted_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_bids_id_auction_customer UNIQUE (id, auction_id, customer_id)
);

CREATE UNIQUE INDEX uq_bids_customer_idempotency
    ON bids (customer_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

CREATE INDEX idx_bids_customer_auction
    ON bids (customer_id, auction_id, submitted_at DESC);

CREATE TRIGGER trg_bids_updated_at
    BEFORE UPDATE ON bids
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

CREATE TABLE bid_items (
    id                         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    bid_id                     UUID NOT NULL,
    auction_id                 UUID NOT NULL,
    auction_item_id            UUID NOT NULL,
    customer_id                UUID NOT NULL,
    amount                     NUMERIC(14, 2) NOT NULL CHECK (amount > 0),
    currency                   TEXT NOT NULL DEFAULT 'USD'
                               CHECK (currency ~ '^[A-Z]{3}$'),
    status                     TEXT NOT NULL DEFAULT 'submitted'
                               CHECK (status IN ('submitted', 'revised', 'withdrawn', 'locked')),
    price_warning_triggered    BOOLEAN NOT NULL DEFAULT FALSE,
    price_warning_acknowledged BOOLEAN NOT NULL DEFAULT FALSE,
    price_warning_details      JSONB,
    submitted_at               TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at                 TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at                 TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_bid_items_bid
        FOREIGN KEY (bid_id, auction_id, customer_id)
        REFERENCES bids (id, auction_id, customer_id)
        ON DELETE CASCADE,
    CONSTRAINT fk_bid_items_item_auction
        FOREIGN KEY (auction_item_id, auction_id)
        REFERENCES auction_items (id, auction_id)
        ON DELETE RESTRICT,
    CONSTRAINT uq_bid_items_bid_item UNIQUE (bid_id, auction_item_id)
);

CREATE INDEX idx_bid_items_customer_auction
    ON bid_items (customer_id, auction_id, submitted_at DESC);

CREATE INDEX idx_bid_items_item_amount
    ON bid_items (auction_item_id, amount DESC);

CREATE TRIGGER trg_bid_items_updated_at
    BEFORE UPDATE ON bid_items
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

CREATE TABLE bid_revisions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    bid_item_id     UUID NOT NULL REFERENCES bid_items (id) ON DELETE CASCADE,
    revision_number INTEGER NOT NULL CHECK (revision_number > 0),
    previous_amount NUMERIC(14, 2) NOT NULL CHECK (previous_amount > 0),
    new_amount      NUMERIC(14, 2) NOT NULL CHECK (new_amount > 0),
    reason          TEXT,
    changed_by      UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_bid_revisions_item_number UNIQUE (bid_item_id, revision_number)
);

-- Historical price observations strictly distinguish submitted offers from actual outcomes.
CREATE TABLE price_observations (
    id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    auction_item_id  UUID REFERENCES auction_items (id) ON DELETE SET NULL,
    comparable_key   TEXT NOT NULL,
    model            TEXT,
    category         TEXT,
    grade            TEXT,
    condition        TEXT,
    observation_type TEXT NOT NULL
                     CHECK (observation_type IN ('submitted_bid', 'winning_price', 'final_price')),
    price            NUMERIC(14, 2) NOT NULL CHECK (price > 0),
    currency         TEXT NOT NULL DEFAULT 'USD'
                     CHECK (currency ~ '^[A-Z]{3}$'),
    observed_at      TIMESTAMPTZ NOT NULL,
    source_reference TEXT,
    is_excluded      BOOLEAN NOT NULL DEFAULT FALSE,
    exclusion_reason TEXT,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_price_observations_group
    ON price_observations (comparable_key, observation_type, currency, observed_at DESC)
    WHERE is_excluded = FALSE;

CREATE INDEX idx_price_observations_item
    ON price_observations (auction_item_id)
    WHERE auction_item_id IS NOT NULL;

CREATE TABLE price_profiles (
    id                         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    comparable_key             TEXT NOT NULL,
    observation_type           TEXT NOT NULL
                               CHECK (observation_type IN ('submitted_bid', 'winning_price', 'final_price')),
    currency                   TEXT NOT NULL DEFAULT 'USD'
                               CHECK (currency ~ '^[A-Z]{3}$'),
    observation_count          INTEGER NOT NULL CHECK (observation_count >= 0),
    min_price                  NUMERIC(14, 2),
    max_price                  NUMERIC(14, 2),
    avg_price                  NUMERIC(14, 2),
    p25_price                  NUMERIC(14, 2),
    median_price               NUMERIC(14, 2),
    p75_price                  NUMERIC(14, 2),
    most_recent_observation_at TIMESTAMPTZ,
    calculated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at                 TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_price_profiles_group_type_currency
        UNIQUE (comparable_key, observation_type, currency)
);

CREATE TRIGGER trg_price_profiles_updated_at
    BEFORE UPDATE ON price_profiles
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();
