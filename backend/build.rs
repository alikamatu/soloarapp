fn main() {
    // Ensure Cargo re-runs `sqlx::migrate!("./migrations")` whenever migration files change.
    println!("cargo:rerun-if-changed=migrations");
}
