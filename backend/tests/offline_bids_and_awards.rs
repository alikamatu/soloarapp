//! Full bid cycle with a mix of platform and spreadsheet bidders: distribute, collect, submit, award, invoice.

use std::collections::BTreeMap;
use std::env;

use auction_backend::api::router::build_router;
use auction_backend::api::AppState;
use auction_backend::config::{
    database, AppEnv, AuthSettings, DatabaseSettings, EmailSettings, LogSettings, ServerSettings,
    SessionSettings, Settings, StorageSettings, WorkerSettings,
};
use auction_backend::modules::imports::parser::parse_spreadsheet;
use auction_backend::modules::imports::SpreadsheetFormat;
use auction_backend::modules::users::service::bootstrap_admin;
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

const PASSWORD: &str = "CyclePass!2026#X";

fn test_settings(db_url: &str, storage_dir: &str) -> Settings {
    Settings {
        env: AppEnv::Development,
        server: ServerSettings {
            host: "127.0.0.1".to_string(),
            port: 8080,
            request_timeout_secs: 30,
            max_body_bytes: 10 * 1024 * 1024,
            cors_allowed_origins: vec!["http://localhost:3000".to_string()],
            enable_swagger_ui: false,
        },
        database: DatabaseSettings {
            min_connections: 0,
            max_connections: 5,
            acquire_timeout_secs: 5,
            ..DatabaseSettings::with_url(db_url)
        },
        session: SessionSettings::default(),
        auth: AuthSettings::default(),
        email: EmailSettings::default(),
        storage: StorageSettings {
            local_dir: storage_dir.to_string(),
            ..StorageSettings::default()
        },
        worker: WorkerSettings::default(),
        log: LogSettings {
            filter: "auction_backend=warn".to_string(),
            json_format: false,
        },
    }
}

struct Client {
    app: axum::Router,
    cookie: String,
    csrf: String,
}

impl Client {
    async fn login(app: &axum::Router, email: &str) -> Self {
        let res = app
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({ "email": email, "password": PASSWORD }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK, "login {email}");
        let cookies: Vec<String> = res
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_string())
            .collect();
        let csrf = cookies
            .iter()
            .find_map(|c| c.strip_prefix("csrf_token="))
            .unwrap()
            .to_string();
        Self {
            app: app.clone(),
            cookie: cookies.join("; "),
            csrf,
        }
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        content_type: &str,
        body: Vec<u8>,
    ) -> (StatusCode, String, Vec<u8>) {
        let res = self
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(format!("/api/v1{path}"))
                    .header(header::CONTENT_TYPE, content_type)
                    .header(header::COOKIE, &self.cookie)
                    .header("X-CSRF-Token", &self.csrf)
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = res.status();
        let disposition = res
            .headers()
            .get(header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string();
        let bytes = res.into_body().collect().await.unwrap().to_bytes().to_vec();
        (status, disposition, bytes)
    }

    async fn json(&self, method: Method, path: &str, body: Value) -> (StatusCode, Value) {
        let (status, _, bytes) = self
            .send(method, path, "application/json", body.to_string().into_bytes())
            .await;
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    async fn ok(&self, method: Method, path: &str, body: Value) -> Value {
        let (status, json) = self.json(method, path, body).await;
        assert!(status.is_success(), "{path}: {status} {json}");
        json["data"].clone()
    }

    async fn upload(
        &self,
        path: &str,
        fields: &[(&str, &str)],
        filename: &str,
        file: &str,
    ) -> (StatusCode, Value) {
        let mut body = String::new();
        for (name, value) in fields {
            body.push_str(&format!(
                "--BOUND\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            ));
        }
        body.push_str(&format!(
            "--BOUND\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: text/csv\r\n\r\n{file}\r\n--BOUND--\r\n"
        ));
        let (status, _, bytes) = self
            .send(
                Method::POST,
                path,
                "multipart/form-data; boundary=BOUND",
                body.into_bytes(),
            )
            .await;
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    async fn download(&self, path: &str) -> (String, Vec<u8>) {
        let (status, disposition, bytes) = self
            .send(Method::GET, path, "application/json", Vec::new())
            .await;
        assert_eq!(status, StatusCode::OK, "{path}");
        let name = disposition.split('"').nth(1).unwrap().to_string();
        (name, bytes)
    }
}

/// `listing -> (price, sales customer)` from a WESS workbook.
fn read_wess(bytes: &[u8]) -> BTreeMap<String, (String, String)> {
    let sheet = parse_spreadsheet(bytes, SpreadsheetFormat::Xlsx, Some("Highest Bids")).unwrap();
    assert_eq!(
        sheet.headers,
        [
            "Listing Id",
            "OEM",
            "SKU",
            "Description",
            "Disposition",
            "Quantity",
            "Unit_Offer_Price",
            "Code",
            "Sales Customer"
        ]
    );
    sheet
        .rows
        .iter()
        .map(|r| {
            assert_eq!(r.cells["Code"], "N/A");
            (
                r.cells["Listing Id"].clone(),
                (
                    r.cells.get("Unit_Offer_Price").cloned().unwrap_or_default(),
                    r.cells["Sales Customer"].clone(),
                ),
            )
        })
        .collect()
}

#[tokio::test]
async fn spreadsheet_and_platform_bidders_share_one_cycle() {
    let Ok(db_url) = env::var("TEST_DATABASE_URL") else {
        eprintln!("skipping offline bids integration test: TEST_DATABASE_URL not set");
        return;
    };
    let storage = env::temp_dir().join(format!("wess_cycle_{}", Uuid::new_v4()));
    let settings = test_settings(&db_url, storage.to_str().unwrap());
    let pool = database::create_pool(&settings.database).await.unwrap();
    database::run_migrations(&pool).await.unwrap();

    let tag = Uuid::new_v4().simple().to_string()[..8].to_string();
    let admin_email = format!("admin_{tag}@example.com");
    bootstrap_admin(&pool, &admin_email, PASSWORD, "Admin", Some(&format!("admin_{tag}")))
        .await
        .unwrap();
    let app = build_router(AppState::new(pool, settings));
    let admin = Client::login(&app, &admin_email).await;

    let web = format!("web{tag}");
    let web_email = format!("{web}@example.com");
    admin
        .ok(
            Method::POST,
            "/users",
            json!({ "email": web_email, "username": web, "full_name": "Web Buyer", "password": PASSWORD, "role": "customer" }),
        )
        .await;
    let buyer = Client::login(&app, &web_email).await;

    // Verizon's raw CSV, with its extra column and decimal quantities
    let auction = admin
        .ok(Method::POST, "/auctions", json!({ "title": "Cycle", "access_scope": "all_customers" }))
        .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let batch = admin
        .ok(Method::POST, &format!("/auctions/{auction}/batches"), json!({ "batch_name": "Day" }))
        .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let raw = "Listing Id,OEM,SKU,Description,Disposition,Quantity,Unit Offer Price,Prop65 Warning\n\
        101,APPLE,A1,PHONE ONE,DNC,10.000,,Yes\n\
        102,APPLE,A2,PHONE TWO,DNC,20.000,,Yes\n\
        103,APPLE,A3,PHONE THREE,DND,30.000,,Yes\n\
        104,APPLE,A4,PHONE FOUR,DND,40.000,,Yes\n";
    let (status, up) = admin
        .upload("/imports", &[("auction_batch_id", &batch)], "122226-4T.csv", raw)
        .await;
    assert_eq!(status, StatusCode::CREATED, "{up}");
    let import = up["data"]["id"].as_str().unwrap().to_string();

    let (name, bytes) = admin
        .download(&format!("/imports/{import}/export?version=bid_sheet&format=xlsx"))
        .await;
    assert_eq!(name, "122226-4T.xlsx");
    let sheet = parse_spreadsheet(&bytes, SpreadsheetFormat::Xlsx, Some("122226-4T")).unwrap();
    assert_eq!(sheet.headers.len(), 7, "Prop65 Warning is dropped");
    assert_eq!(sheet.rows[0].cells["Quantity"], "10");

    admin
        .ok(Method::POST, &format!("/imports/{import}/confirm"), json!({ "publish_items": true }))
        .await;
    let offline = format!("/admin/auctions/{auction}/offline-bids");
    let mobi_name = format!("Mobi{tag}");
    let mobi_file = format!("MOBI{tag} 122226-4T copy.csv");
    // Header on the last row, a dash and a zero for "no bid", and a listing from another sale
    let mobi_sheet = "101,APPLE,A1,PHONE ONE,DNC,10,$100.00\n\
        102,APPLE,A2,PHONE TWO,DNC,20,200\n\
        103,APPLE,A3,PHONE THREE,DND,30,-\n\
        104,APPLE,A4,PHONE FOUR,DND,40,0\n\
        999,APPLE,A9,OTHER SALE,DND,40,50\n\
        Listing Id,OEM,SKU,Description,Disposition,Quantity,Unit Offer Price\n";
    let (status, _) = admin
        .upload(&offline, &[("new_bidder_name", &mobi_name)], &mobi_file, mobi_sheet)
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "draft auctions take no bids");
    admin.ok(Method::POST, &format!("/auctions/{auction}/publish"), json!({})).await;

    // A customer must not be able to reach the admin tools
    let (status, _) = buyer.upload(&offline, &[], &mobi_file, mobi_sheet).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, preview) = admin
        .upload(&format!("{offline}/preview"), &[], &mobi_file, mobi_sheet)
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    let preview = &preview["data"];
    assert_eq!(preview["sale_code"], "122226-4T");
    assert_eq!(preview["header_position"], "moved");
    assert_eq!(preview["bidder_match"], "none");
    assert_eq!(preview["matched_lots"], 4);
    assert_eq!(preview["priced_lots"], 2);
    assert_eq!(preview["issues"].as_array().unwrap().len(), 1, "only listing 999");

    let (status, saved) = admin
        .upload(
            &offline,
            &[("new_bidder_name", &mobi_name), ("bill_to_name", "MOBI LLC")],
            &mobi_file,
            mobi_sheet,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["data"]["added"], 2);
    let mobi = saved["data"]["customer_id"].as_str().unwrap().to_string();

    // The platform bidder outbids Mobi on 102 only, and bids on 103
    let rows = buyer
        .ok(Method::GET, &format!("/auctions/{auction}/bid-sheets/{import}/rows"), json!(null))
        .await;
    let item: BTreeMap<String, String> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["source_item_id"].as_str().unwrap().to_string(),
                r["auction_item_id"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    buyer
        .ok(
            Method::POST,
            &format!("/bids/sheets/{import}/submit"),
            json!({ "entries": [
                { "auction_item_id": item["102"], "unit_offer_price": "201.00" },
                { "auction_item_id": item["103"], "unit_offer_price": "300.00" }
            ]}),
        )
        .await;

    // Commission differs per bidder and is never shown to the buyer
    let web_id = admin
        .ok(Method::GET, "/admin/bidders", json!(null))
        .await
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["label"] == web.as_str())
        .unwrap()["customer_id"]
        .as_str()
        .unwrap()
        .to_string();
    let deductions = format!("/admin/auctions/{auction}/deductions");
    let saved = admin
        .ok(
            Method::PUT,
            &deductions,
            json!({ "customer_deductions": [
                { "customer_id": mobi, "deduction_amount": "5" },
                { "customer_id": web_id, "deduction_amount": "8" }
            ]}),
        )
        .await;
    assert_eq!(saved["winner_rule"], "highest_bid");
    assert_eq!(
        saved["winner_rule_affected_lots"], 1,
        "on 102 Mobi nets 195 against the buyer's 193"
    );

    let wess = || async {
        let export = admin
            .ok(
                Method::POST,
                "/exports",
                json!({ "auction_id": auction, "import_id": import, "export_type": "wess_submission", "format": "xlsx" }),
            )
            .await;
        let id = export["id"].as_str().unwrap().to_string();
        let (name, bytes) = admin.download(&format!("/exports/{id}/download")).await;
        assert_eq!(name, "122226-4T-WESS.xlsx");
        read_wess(&bytes)
    };
    let web_file = format!("{web} 122226-4T.xlsx");
    let lines = wess().await;
    assert_eq!(lines["101"], ("95".to_string(), mobi_file.clone()));
    assert_eq!(lines["102"], ("193".to_string(), web_file.clone()));
    assert_eq!(lines["103"], ("292".to_string(), web_file.clone()));
    assert_eq!(lines["104"], (String::new(), mobi_file.clone()), "unbid rows carry the first sheet");

    // Winner rule, forced winner, and a hand-edited Verizon price all change the file
    admin
        .ok(Method::PUT, &deductions, json!({ "winner_rule": "highest_after_commission" }))
        .await;
    assert_eq!(wess().await["102"], ("195".to_string(), mobi_file.clone()));
    admin.ok(Method::PUT, &deductions, json!({ "winner_rule": "highest_bid" })).await;

    let bids_102 = admin
        .ok(Method::GET, &format!("/admin/bid-items/{}/competing", item["102"]), json!(null))
        .await;
    let mobi_bid = bids_102
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["customer_id"] == mobi.as_str())
        .unwrap()["bid_item_id"]
        .clone();
    let override_path = format!("/admin/bid-items/{}/tie-override", item["102"]);
    let (status, _) = admin
        .json(Method::PUT, &override_path, json!({ "selected_bid_item_id": mobi_bid }))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "a lower bid needs force");
    admin
        .ok(Method::PUT, &override_path, json!({ "selected_bid_item_id": mobi_bid, "force": true }))
        .await;
    assert_eq!(wess().await["102"].1, mobi_file);
    admin.ok(Method::DELETE, &override_path, json!(null)).await;

    let price_path = format!("/admin/bid-items/{}/submission-price", item["101"]);
    let (status, _) = admin.json(Method::PUT, &price_path, json!({ "unit_price": "100.01" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "never above the bidder's own bid");
    admin.ok(Method::PUT, &price_path, json!({ "unit_price": "97.50" })).await;
    let lines = wess().await;
    assert_eq!(lines["101"].0, "97.5");
    assert_eq!(lines["102"], ("193".to_string(), web_file));

    // Verizon awards 101 at our price, 102 above it, and leaves 103 out. 104 had no bid.
    let awards = "Listing Id,Quantity,Unit Offer Price,Unit Awarded Price\n\
        101,8.000,1.00,97.50\n\
        102,20.000,1.00,193.01\n\
        104,40.000,1.00,10.00\n";
    let (status, result) = admin
        .upload(
            "/results/match-won-bids",
            &[("auction_id", &auction)],
            "VerizonBidSalesDeviceLot101625.csv",
            awards,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    let result = &result["data"];
    assert_eq!(result["matched_won_count"], 1);
    assert_eq!(result["lost_count"], 1);
    assert_eq!(result["not_awarded_count"], 1);
    assert_eq!(result["no_winner_count"], 1);
    assert_eq!(result["total_won_value"], "800.00", "8 awarded units at the bidder's own $100");

    let invoices = admin
        .ok(Method::GET, &format!("/results/auctions/{auction}/invoices"), json!(null))
        .await;
    assert_eq!(invoices.as_array().unwrap().len(), 1);
    let invoice = &invoices[0];
    assert_eq!(invoice["filename"], format!("{mobi_name} Award 122226-4T.xlsx"));
    assert_eq!(invoice["bill_to_name"], "MOBI LLC");
    assert_eq!(invoice["lot_number"], "101625");
    assert_eq!(invoice["award_date"], "2026-12-22");
    assert_eq!(invoice["total_amount"], "800.00");
    admin.download(&format!("/results/invoices/{import}/{mobi}/download")).await;

    // The buyer sees no wins, no invoices of others, and nothing about commission
    assert_eq!(buyer.ok(Method::GET, "/results", json!(null)).await, json!([]));
    assert_eq!(buyer.ok(Method::GET, "/results/my-invoices", json!(null)).await, json!([]));
    let (status, _) = buyer
        .json(Method::GET, &format!("/results/invoices/{import}/{mobi}/download"), json!(null))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let history = buyer.ok(Method::GET, "/results/my-history", json!(null)).await.to_string();
    assert!(!history.contains("deduction") && !history.contains("commission"));

    // Verizon later confirms 102 after all: the admin corrects it and the buyer gets an invoice
    let results = admin
        .ok(Method::GET, &format!("/results?auction_id={auction}"), json!(null))
        .await;
    let lost_102 = results
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["source_item_id"] == "102")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    admin
        .ok(
            Method::PUT,
            &format!("/results/{lost_102}/outcome"),
            json!({ "outcome_status": "won", "quantity": 5 }),
        )
        .await;
    let mine = buyer.ok(Method::GET, "/results/my-invoices", json!(null)).await;
    assert_eq!(mine[0]["total_amount"], "1005.00", "5 units at the buyer's own $201");
    let (name, _) = buyer.download(&format!("/results/my-invoices/{import}/download")).await;
    assert_eq!(name, format!("{web} Award 122226-4T.xlsx"));

    // The dashboard still loads once results exist
    admin.ok(Method::GET, "/auctions/analytics?range=30d", json!(null)).await;

    // An updated sheet replaces the earlier one, even after closing, and the name is remembered
    admin.ok(Method::POST, &format!("/auctions/{auction}/close"), json!({})).await;
    let updated = "Listing Id,Unit Offer Price\n102,205\n103,310\n";
    let (_, preview) = admin
        .upload(&format!("{offline}/preview"), &[], &mobi_file, updated)
        .await;
    assert_eq!(preview["data"]["bidder_match"], "exact");
    assert_eq!(preview["data"]["existing_bid_count"], 2);
    let (status, saved) = admin
        .upload(&offline, &[("customer_id", &mobi), ("import_id", &import)], &mobi_file, updated)
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let saved = &saved["data"];
    assert_eq!((&saved["added"], &saved["changed"], &saved["removed"]), (&json!(1), &json!(1), &json!(1)));

    // Editing and removing a bidder's bids by hand
    let bids_path = format!("/admin/auctions/{auction}/bid-sheets/{import}/customers/{mobi}/bids");
    let edited = admin
        .ok(
            Method::PUT,
            &bids_path,
            json!({ "entries": [
                { "auction_item_id": item["104"], "unit_offer_price": "12.5" },
                { "auction_item_id": item["103"], "unit_offer_price": "" }
            ]}),
        )
        .await;
    assert_eq!((&edited["saved"], &edited["removed"]), (&json!(1), &json!(1)));
    let removed = admin.ok(Method::DELETE, &bids_path, json!(null)).await;
    assert_eq!(removed["removed"], 2);

    let _ = std::fs::remove_dir_all(&storage);
}
