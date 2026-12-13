use crate::db::Database;
use crate::models::{slugify, PricingItem, Section};
use axum::{extract::State, http::StatusCode, Json};
use chrono::Utc;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct RpcRequest {
    #[serde(rename = "jsonrpc")]
    pub _jsonrpc: Option<String>,
    pub id: Option<Value>,
    pub method: String,
    pub params: Option<Value>,
}

#[derive(Debug, Serialize)]
pub struct RpcResponse {
    pub jsonrpc: String,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
}

pub async fn mcp_handler(
    State(db): State<Arc<Database>>,
    Json(req): Json<RpcRequest>,
) -> (StatusCode, Json<RpcResponse>) {
    let id = req.id.unwrap_or(Value::Null);
    let reply = match req.method.as_str() {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "pitchseal-mcp", "version": "0.1.0" }
        })),
        "tools/list" => Ok(json!({
            "tools": [
                {
                    "name": "list_proposals",
                    "description": "List PitchSeal proposals with optional status filter (draft, sent, viewed, signed, expired).",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "status": { "type": "string" },
                            "query": { "type": "string" }
                        }
                    }
                },
                {
                    "name": "create_proposal",
                    "description": "Create a new interactive PitchSeal proposal draft ready for editing or client delivery.",
                    "inputSchema": {
                        "type": "object",
                        "required": ["title", "client_name", "client_company"],
                        "properties": {
                            "title": { "type": "string" },
                            "client_name": { "type": "string" },
                            "client_company": { "type": "string" },
                            "client_email": { "type": "string" },
                            "currency": { "type": "string" },
                            "amount": { "type": "number" }
                        }
                    }
                },
                {
                    "name": "get_proposal_analytics",
                    "description": "Retrieve live view counts, section engagement, comments, and signature status for a proposal ID.",
                    "inputSchema": {
                        "type": "object",
                        "required": ["proposal_id"],
                        "properties": {
                            "proposal_id": { "type": "string" }
                        }
                    }
                },
                {
                    "name": "list_catalog_items",
                    "description": "List billable services and SKUs from the PitchSeal service catalog.",
                    "inputSchema": { "type": "object", "properties": {} }
                }
            ]
        })),
        "tools/call" => {
            let p = req.params.unwrap_or_else(|| json!({}));
            let tool_name = p.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = p.get("arguments").cloned().unwrap_or_else(|| json!({}));
            run_tool(&db, tool_name, args)
        }
        _ => Err(json!({ "code": -32601, "message": format!("Unknown method: {}", req.method) })),
    };

    match reply {
        Ok(res) => (
            StatusCode::OK,
            Json(RpcResponse {
                jsonrpc: "2.0".into(),
                id,
                result: Some(res),
                error: None,
            }),
        ),
        Err(err) => (
            StatusCode::OK,
            Json(RpcResponse {
                jsonrpc: "2.0".into(),
                id,
                result: None,
                error: Some(err),
            }),
        ),
    }
}

fn run_tool(db: &Database, name: &str, args: Value) -> Result<Value, Value> {
    match name {
        "list_proposals" => {
            let status = args.get("status").and_then(|v| v.as_str());
            let q = args.get("query").and_then(|v| v.as_str());
            let items = db
                .list_proposal_summaries(status, q)
                .map_err(|e| json!({ "code": -32000, "message": e.to_string() }))?;
            Ok(json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&items).unwrap_or_default() }],
                "structuredContent": { "count": items.len(), "items": items }
            }))
        }
        "create_proposal" => {
            let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("Untitled Proposal");
            let client_name = args.get("client_name").and_then(|v| v.as_str()).unwrap_or("Client Contact");
            let client_company = args.get("client_company").and_then(|v| v.as_str()).unwrap_or("Client Organization");
            let client_email = args.get("client_email").and_then(|v| v.as_str()).unwrap_or("");
            let currency = args.get("currency").and_then(|v| v.as_str()).unwrap_or("USD");
            let amount = args.get("amount").and_then(|v| v.as_f64()).unwrap_or(3900.0);

            let id = format!("prop-{}", &Uuid::new_v4().to_string()[..8]);
            let slug = format!("{}-{}", slugify(title), &Uuid::new_v4().to_string()[..4]);
            let now = Utc::now().to_rfc3339();
            let sections = vec![
                Section {
                    id: "sec-1".into(),
                    title: "Executive Summary".into(),
                    kind: "narrative".into(),
                    body: format!("Prepared for {} at {}. This proposal outlines scope, timeline, and fixed commercial terms.", client_name, client_company),
                    locked: false,
                    position: 0,
                },
                Section {
                    id: "sec-2".into(),
                    title: "Deliverables".into(),
                    kind: "scope".into(),
                    body: "- Architecture and implementation\n- Staging preview and QA verification\n- Full source ownership and documentation".into(),
                    locked: false,
                    position: 1,
                },
            ];
            let pricing = vec![PricingItem {
                id: "pi-mcp-1".into(),
                name: title.into(),
                description: "Fixed-scope project delivery.".into(),
                unit_price: amount,
                quantity: 1,
                billing_cycle: "one_time".into(),
                optional: false,
                selected: true,
                editable_qty: false,
                tier_group: None,
                sku: None,
            }];

            {
                let conn = db.conn.lock().unwrap();
                conn.execute(
                    "INSERT INTO proposals (
                        id, slug, title, client_id, client_name, client_email, client_company,
                        status, currency, accent_theme, cover_subtitle, valid_until, passcode,
                        require_viewer_identity, pricing_mode, discount_percent, tax_percent, deposit_percent,
                        onboarding_enabled, booking_url, terms_markdown, sections_json, pricing_json,
                        views_count, last_viewed_at, created_at, updated_at
                    ) VALUES (
                        ?1, ?2, ?3, NULL, ?4, ?5, ?6,
                        'draft', ?7, 'emerald', 'Generated via PitchSeal MCP Server.', NULL, NULL,
                        0, 'table', 0.0, 0.0, 30.0, 1, '', 'Standard commercial agreement terms apply.', ?8, ?9,
                        0, NULL, ?10, ?10
                    )",
                    params![
                        id,
                        slug,
                        title,
                        client_name,
                        client_email,
                        client_company,
                        currency,
                        serde_json::to_string(&sections).unwrap(),
                        serde_json::to_string(&pricing).unwrap(),
                        now
                    ],
                )
                .map_err(|e| json!({ "code": -32000, "message": e.to_string() }))?;
            }
            let payload = json!({ "id": id, "slug": slug, "edit_url": format!("/app/proposals/{}/edit", id), "public_url": format!("/p/{}", slug) });
            Ok(json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&payload).unwrap_or_default() }],
                "structuredContent": payload
            }))
        }
        "get_proposal_analytics" => {
            let pid = args.get("proposal_id").and_then(|v| v.as_str()).unwrap_or("");
            let prop = db
                .get_proposal_by_id(pid)
                .map_err(|e| json!({ "code": -32000, "message": e.to_string() }))?
                .ok_or_else(|| json!({ "code": -32004, "message": "Proposal not found" }))?;
            let out = json!({
                "id": prop.id,
                "title": prop.title,
                "status": prop.status,
                "views_count": prop.views_count,
                "last_viewed_at": prop.last_viewed_at,
                "grand_total": prop.totals.grand_total,
                "signatures_count": prop.signatures.len(),
                "comments_count": prop.comments.len()
            });
            Ok(json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&out).unwrap_or_default() }],
                "structuredContent": out
            }))
        }
        "list_catalog_items" => {
            let conn = db.conn.lock().unwrap();
            let mut stmt = conn
                .prepare("SELECT id, sku, name, category, unit_price, billing_cycle FROM catalog_items ORDER BY name ASC")
                .map_err(|e| json!({ "code": -32000, "message": e.to_string() }))?;
            let items: Vec<Value> = stmt
                .query_map([], |r| {
                    Ok(json!({
                        "id": r.get::<_, String>(0)?,
                        "sku": r.get::<_, String>(1)?,
                        "name": r.get::<_, String>(2)?,
                        "category": r.get::<_, String>(3)?,
                        "unit_price": r.get::<_, f64>(4)?,
                        "billing_cycle": r.get::<_, String>(5)?
                    }))
                })
                .map_err(|e| json!({ "code": -32000, "message": e.to_string() }))?
                .filter_map(|x| x.ok())
                .collect();
            Ok(json!({
                "content": [{ "type": "text", "text": serde_json::to_string_pretty(&items).unwrap_or_default() }],
                "structuredContent": { "items": items }
            }))
        }
        _ => Err(json!({ "code": -32602, "message": format!("Unknown tool: {}", name) })),
    }
}
