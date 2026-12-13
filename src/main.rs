mod db;
mod handlers;
mod mcp;
mod models;

use axum::{
    extract::{DefaultBodyLimit, Request},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use db::Database;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

#[derive(Clone, Default)]
struct RateLimiter {
    buckets: Arc<Mutex<HashMap<String, (u32, Instant)>>>,
}

impl RateLimiter {
    fn allow(&self, key: &str, max_requests: u32, window: Duration) -> bool {
        let now = Instant::now();
        let mut map = self.buckets.lock().unwrap();
        if map.len() > 4096 {
            map.retain(|_, (_, ts)| now.duration_since(*ts) < window);
        }
        let entry = map.entry(key.to_string()).or_insert((0, now));
        if now.duration_since(entry.1) >= window {
            *entry = (1, now);
            true
        } else if entry.0 < max_requests {
            entry.0 += 1;
            true
        } else {
            false
        }
    }
}

async fn production_middleware(
    limiter: RateLimiter,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    let method = req.method().clone();

    if method == Method::POST && path.starts_with("/api/public/") {
        let ip = req
            .headers()
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("127.0.0.1");
        if !limiter.allow(ip, 90, Duration::from_secs(60)) {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                [(header::RETRY_AFTER, "60")],
                Json(serde_json::json!({ "error": "Too many requests. Please wait a minute and retry." })),
            )
                .into_response();
        }
    }

    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::X_FRAME_OPTIONS,
        HeaderValue::from_static("SAMEORIGIN"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );

    if !headers.contains_key(header::CACHE_CONTROL) {
        if path.starts_with("/assets/fonts/") {
            headers.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
        } else if path.starts_with("/assets/") {
            headers.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=300, must-revalidate"),
            );
        } else if path.starts_with("/api/") {
            headers.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-store"),
            );
        }
    }

    res
}

async fn shutdown_signal(db: Arc<Database>) {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("Shutting down PitchSeal and checkpointing SQLite WAL");
    db.checkpoint_wal();
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "pitchseal=info,tower_http=info".into()),
        )
        .init();

    handlers::init_boot_time();

    let db_path = std::env::var("PITCHSEAL_DB").unwrap_or_else(|_| "pitchseal.db".into());
    let host: IpAddr = std::env::var("PITCHSEAL_HOST")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(IpAddr::from([127, 0, 0, 1]));
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8080);
    let web_root = std::env::var("PITCHSEAL_WEB").unwrap_or_else(|_| "web".into());

    let db = Arc::new(Database::open(&db_path).expect("Failed to initialize SQLite database"));
    let limiter = RateLimiter::default();

    let app = Router::new()
        .route("/api/health", get(handlers::health_check))
        .route("/api/dashboard", get(handlers::get_dashboard))
        .route("/api/analytics/overview", get(handlers::get_analytics_overview))
        .route("/api/proposals", get(handlers::list_proposals).post(handlers::create_proposal))
        .route("/api/proposals/bulk", post(handlers::bulk_proposals))
        .route("/api/proposals/export", get(handlers::export_proposals_csv))
        .route("/api/proposals/{id}", get(handlers::get_proposal).put(handlers::update_proposal).delete(handlers::delete_proposal))
        .route("/api/proposals/{id}/status", patch(handlers::patch_proposal_status))
        .route("/api/proposals/{id}/duplicate", post(handlers::duplicate_proposal))
        .route("/api/proposals/{id}/analytics", get(handlers::get_proposal_analytics))
        .route("/api/proposals/{id}/comments", post(handlers::add_agency_comment))
        .route("/api/templates", get(handlers::list_templates).post(handlers::create_template))
        .route("/api/templates/{id}", delete(handlers::delete_template))
        .route("/api/templates/{id}/use", post(handlers::use_template))
        .route("/api/catalog", get(handlers::list_catalog).post(handlers::create_catalog_item))
        .route("/api/catalog/{id}", put(handlers::update_catalog_item).delete(handlers::delete_catalog_item))
        .route("/api/snippets", get(handlers::list_snippets).post(handlers::create_snippet))
        .route("/api/snippets/{id}", put(handlers::update_snippet).delete(handlers::delete_snippet))
        .route("/api/clients", get(handlers::list_clients).post(handlers::create_client))
        .route("/api/clients/{id}", put(handlers::update_client).delete(handlers::delete_client))
        .route("/api/settings", get(handlers::get_settings).put(handlers::update_settings))
        .route("/api/webhooks/test", post(handlers::test_webhook))
        .route("/api/public/proposals/{slug}", get(handlers::get_public_proposal))
        .route("/api/public/proposals/{slug}/unlock", post(handlers::unlock_public_proposal))
        .route("/api/public/proposals/{slug}/track", post(handlers::track_public_event))
        .route("/api/public/proposals/{slug}/pricing", post(handlers::update_public_pricing))
        .route("/api/public/proposals/{slug}/comments", post(handlers::add_public_comment))
        .route("/api/public/proposals/{slug}/sign", post(handlers::sign_public_proposal))
        .route("/api/public/proposals/{slug}/onboarding", post(handlers::submit_public_onboarding))
        .route("/mcp", post(mcp::mcp_handler))
        .route_service("/", ServeFile::new(format!("{}/index.html", web_root)))
        .route_service("/app", ServeFile::new(format!("{}/app/dashboard.html", web_root)))
        .route_service("/app/dashboard", ServeFile::new(format!("{}/app/dashboard.html", web_root)))
        .route_service("/app/proposals", ServeFile::new(format!("{}/app/proposals.html", web_root)))
        .route_service("/app/proposals/new", ServeFile::new(format!("{}/app/proposal-edit.html", web_root)))
        .route_service("/app/proposals/{id}/edit", ServeFile::new(format!("{}/app/proposal-edit.html", web_root)))
        .route_service("/app/proposals/{id}/analytics", ServeFile::new(format!("{}/app/proposal-analytics.html", web_root)))
        .route_service("/app/templates", ServeFile::new(format!("{}/app/templates.html", web_root)))
        .route_service("/app/catalog", ServeFile::new(format!("{}/app/catalog.html", web_root)))
        .route_service("/app/snippets", ServeFile::new(format!("{}/app/snippets.html", web_root)))
        .route_service("/app/clients", ServeFile::new(format!("{}/app/clients.html", web_root)))
        .route_service("/app/analytics", ServeFile::new(format!("{}/app/analytics.html", web_root)))
        .route_service("/app/settings", ServeFile::new(format!("{}/app/settings.html", web_root)))
        .route_service("/app/developers", ServeFile::new(format!("{}/app/developers.html", web_root)))
        .route_service("/p/{slug}", ServeFile::new(format!("{}/proposal.html", web_root)))
        .nest_service("/assets", ServeDir::new(format!("{}/assets", web_root)))
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024))
        .layer(middleware::from_fn(move |req, next| {
            let l = limiter.clone();
            production_middleware(l, req, next)
        }))
        .layer(CompressionLayer::new())
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(db.clone());

    let addr = SocketAddr::from((host, port));
    tracing::info!("PitchSeal v{} listening on http://{}", env!("CARGO_PKG_VERSION"), addr);
    let listener = tokio::net::TcpListener::bind(addr).await.expect("Failed to bind port");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal(db))
        .await
        .expect("Server error");
}

#[cfg(test)]
mod tests {
    use super::handlers::csv_escape;
    use super::models::*;

    #[test]
    fn pricing_totals_calculate_discount_tax_and_deposit() {
        let items = vec![
            PricingItem {
                id: "1".into(),
                name: "Core".into(),
                description: "".into(),
                unit_price: 4000.0,
                quantity: 1,
                billing_cycle: "one_time".into(),
                optional: false,
                selected: true,
                editable_qty: false,
                tier_group: None,
                sku: None,
            },
            PricingItem {
                id: "2".into(),
                name: "Addon".into(),
                description: "".into(),
                unit_price: 500.0,
                quantity: 2,
                billing_cycle: "one_time".into(),
                optional: true,
                selected: true,
                editable_qty: true,
                tier_group: None,
                sku: None,
            },
            PricingItem {
                id: "3".into(),
                name: "Unselected".into(),
                description: "".into(),
                unit_price: 999.0,
                quantity: 1,
                billing_cycle: "one_time".into(),
                optional: true,
                selected: false,
                editable_qty: false,
                tier_group: None,
                sku: None,
            },
        ];
        let totals = compute_totals(&items, 10.0, 5.0, 30.0);
        assert_eq!(totals.subtotal, 5000.0);
        assert_eq!(totals.discount_amount, 500.0);
        assert_eq!(totals.tax_amount, 225.0);
        assert_eq!(totals.grand_total, 4725.0);
        assert_eq!(totals.deposit_due, 1417.5);
    }

    #[test]
    fn sqlite_seed_and_load_works() {
        let db = super::db::Database::open(":memory:").unwrap();
        let props = db.list_proposal_summaries(None, None).unwrap();
        assert_eq!(props.len(), 3);
        let nord = db.get_proposal_by_slug("nordstream-ott-suite").unwrap().unwrap();
        assert_eq!(nord.sections.len(), 4);
        assert_eq!(nord.pricing_items.len(), 4);
    }

    #[test]
    fn sql_pagination_sorting_and_filtering_work() {
        let db = super::db::Database::open(":memory:").unwrap();
        let (by_val_desc, total) = db
            .query_proposals_paginated(None, None, Some("value_desc"), 1, 2)
            .unwrap();
        assert_eq!(total, 3);
        assert_eq!(by_val_desc.len(), 2);
        assert!(by_val_desc[0].grand_total >= by_val_desc[1].grand_total);
        assert_eq!(by_val_desc[0].id, "prop-harbor");

        let (page2, _) = db
            .query_proposals_paginated(None, None, Some("value_desc"), 2, 2)
            .unwrap();
        assert_eq!(page2.len(), 1);
        assert_eq!(page2[0].id, "prop-kestrel");

        let (by_title, _) = db
            .query_proposals_paginated(None, None, Some("title_asc"), 1, 10)
            .unwrap();
        assert_eq!(by_title[0].id, "prop-harbor");
        assert_eq!(by_title[2].id, "prop-nordstream");

        let (filtered, f_total) = db
            .query_proposals_paginated(Some("viewed"), Some("nordstream"), Some("updated_desc"), 1, 10)
            .unwrap();
        assert_eq!(f_total, 1);
        assert_eq!(filtered[0].id, "prop-nordstream");
    }

    #[test]
    fn csv_escape_neutralizes_formulas_and_quotes() {
        assert_eq!(csv_escape("Plain"), "Plain");
        assert_eq!(csv_escape("Acme, Inc."), "\"Acme, Inc.\"");
        assert_eq!(csv_escape("=SUM(A1:A2)"), "\"'=SUM(A1:A2)\"");
    }

    #[test]
    fn rate_limiter_enforces_window_cap() {
        let rl = super::RateLimiter::default();
        assert!(rl.allow("10.0.0.1", 2, std::time::Duration::from_secs(60)));
        assert!(rl.allow("10.0.0.1", 2, std::time::Duration::from_secs(60)));
        assert!(!rl.allow("10.0.0.1", 2, std::time::Duration::from_secs(60)));
        assert!(rl.allow("10.0.0.2", 2, std::time::Duration::from_secs(60)));
    }
}
