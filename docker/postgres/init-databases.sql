-- Provision an isolated database for automated SQLx integration tests.
-- Runs automatically on initial PostgreSQL volume creation via /docker-entrypoint-initdb.d/.
CREATE DATABASE verizon_auction_test;
