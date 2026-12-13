mod db;
mod handlers;
mod mcp;
mod models;

use axum::{
    routing::{delete, get, patch, post, put},
    Router,
};
use db::Database;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "pitchseal=info,tower_http=info".into()),
        )
        .init();

    let db_path = std::env::var("PITCHSEAL_DB").unwrap_or_else(|_| "pitchseal.db".into());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8080);
    let web_root = std::env::var("PITCHSEAL_WEB").unwrap_or_else(|_| "web".into());

    let db = Arc::new(Database::open(&db_path).expect("Failed to initialize SQLite database"));

    let app = Router::new()
        .route("/api/health", get(|| async { axum::Json(serde_json::json!({ "ok": true, "engine": "rust-axum", "version": "0.1.0" })) }))
        .route("/api/dashboard", get(handlers::get_dashboard))
        .route("/api/analytics/overview", get(handlers::get_analytics_overview))
        .route("/api/proposals", get(handlers::list_proposals).post(handlers::create_proposal))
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
        .layer(CompressionLayer::new())
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(db);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    tracing::info!("PitchSeal Rust server listening on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await.expect("Failed to bind port");
    axum::serve(listener, app).await.expect("Server error");
}

#[cfg(test)]
mod tests {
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
}
