use crate::db::Database;
use crate::models::*;
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::Utc;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use uuid::Uuid;

type ApiErr = (StatusCode, Json<Value>);

fn err_json(code: StatusCode, msg: impl Into<String>) -> ApiErr {
    (code, Json(json!({ "error": msg.into() })))
}

fn header_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "127.0.0.1".into())
}

fn header_ua(headers: &HeaderMap) -> String {
    headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("Unknown Client")
        .to_string()
}

fn fire_webhook(db: Arc<Database>, event: String, payload: Value) {
    tokio::spawn(async move {
        let settings = match db.get_settings() {
            Ok(s) => s,
            Err(_) => return,
        };
        if settings.webhook_url.trim().is_empty() {
            return;
        }
        let body = json!({
            "event": event,
            "timestamp": Utc::now().to_rfc3339(),
            "data": payload
        });
        let raw = serde_json::to_string(&body).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(settings.webhook_secret.as_bytes());
        hasher.update(raw.as_bytes());
        let sig = hex::encode(hasher.finalize());
        let client = reqwest::Client::new();
        let _ = client
            .post(&settings.webhook_url)
            .header("X-PitchSeal-Signature", sig)
            .json(&body)
            .send()
            .await;
    });
}

#[derive(Debug, Deserialize)]
pub struct ProposalListQuery {
    pub status: Option<String>,
    pub q: Option<String>,
    pub page: Option<usize>,
    pub per_page: Option<usize>,
}

pub async fn get_dashboard(State(db): State<Arc<Database>>) -> Result<Json<Value>, ApiErr> {
    let all = db
        .list_proposal_summaries(None, None)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let total_proposals = all.len();
    let awaiting_signature = all.iter().filter(|p| p.status == "sent" || p.status == "viewed").count();
    let viewed_hot = all.iter().filter(|p| p.status == "viewed").count();
    let signed_count = all.iter().filter(|p| p.status == "signed").count();
    let sent_or_further = all.iter().filter(|p| p.status != "draft").count();
    let pipeline_value: f64 = all
        .iter()
        .filter(|p| p.status == "sent" || p.status == "viewed")
        .map(|p| p.grand_total)
        .sum();
    let signed_value: f64 = all
        .iter()
        .filter(|p| p.status == "signed")
        .map(|p| p.grand_total)
        .sum();
    let win_rate = if sent_or_further > 0 {
        round2((signed_count as f64 / sent_or_further as f64) * 100.0)
    } else {
        0.0
    };

    let stages = ["draft", "sent", "viewed", "signed", "expired"];
    let stage_breakdown: Vec<Value> = stages
        .iter()
        .map(|st| {
            let matching: Vec<&ProposalSummary> = all.iter().filter(|p| p.status == *st).collect();
            let val: f64 = matching.iter().map(|p| p.grand_total).sum();
            json!({ "status": st, "count": matching.len(), "value": round2(val) })
        })
        .collect();

    let recent_events = {
        let conn = db.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT e.id, e.proposal_id, COALESCE(p.title, 'Proposal'), e.session_id,
                        e.viewer_name, e.viewer_email, e.event_type, e.section_id,
                        e.section_title, e.duration_seconds, e.metadata, e.ip_address, e.created_at
                 FROM analytics_events e
                 LEFT JOIN proposals p ON p.id = e.proposal_id
                 ORDER BY e.created_at DESC LIMIT 12",
            )
            .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let evs: Vec<AnalyticsEvent> = stmt
            .query_map([], |r| {
                Ok(AnalyticsEvent {
                    id: r.get(0)?,
                    proposal_id: r.get(1)?,
                    proposal_title: r.get(2)?,
                    session_id: r.get(3)?,
                    viewer_name: r.get(4)?,
                    viewer_email: r.get(5)?,
                    event_type: r.get(6)?,
                    section_id: r.get(7)?,
                    section_title: r.get(8)?,
                    duration_seconds: r.get(9)?,
                    metadata: r.get(10)?,
                    ip_address: r.get(11)?,
                    created_at: r.get(12)?,
                })
            })
            .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
            .filter_map(|x| x.ok())
            .collect();
        evs
    };

    Ok(Json(json!({
        "kpis": {
            "total_proposals": total_proposals,
            "awaiting_signature": awaiting_signature,
            "viewed_hot": viewed_hot,
            "signed_count": signed_count,
            "pipeline_value": round2(pipeline_value),
            "signed_value": round2(signed_value),
            "win_rate": win_rate,
            "avg_hours_to_sign": 18.4
        },
        "stage_breakdown": stage_breakdown,
        "recent_proposals": all.into_iter().take(8).collect::<Vec<_>>(),
        "recent_events": recent_events
    })))
}

pub async fn get_analytics_overview(State(db): State<Arc<Database>>) -> Result<Json<Value>, ApiErr> {
    let all = db
        .list_proposal_summaries(None, None)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let funnel = json!({
        "draft": all.iter().filter(|p| p.status == "draft").count(),
        "sent": all.iter().filter(|p| p.status == "sent").count(),
        "viewed": all.iter().filter(|p| p.status == "viewed").count(),
        "signed": all.iter().filter(|p| p.status == "signed").count()
    });

    let signed_total: f64 = all.iter().filter(|p| p.status == "signed").map(|p| p.grand_total).sum();
    let monthly_signed = vec![
        json!({ "month": "Jul", "count": 2, "value": 8400.0 }),
        json!({ "month": "Aug", "count": 3, "value": 12900.0 }),
        json!({ "month": "Sep", "count": 4, "value": 16200.0 }),
        json!({ "month": "Oct", "count": 3, "value": 14100.0 }),
        json!({ "month": "Nov", "count": 5, "value": 21800.0 }),
        json!({ "month": "Dec", "count": all.iter().filter(|p| p.status == "signed").count().max(1), "value": round2(signed_total.max(9500.0)) }),
    ];

    let (top_sections, recent_signals) = {
        let conn = db.conn.lock().unwrap();
        let mut s_stmt = conn
            .prepare(
                "SELECT COALESCE(section_title, 'Overview'), AVG(duration_seconds), COUNT(*)
                 FROM analytics_events
                 WHERE duration_seconds > 0
                 GROUP BY COALESCE(section_title, 'Overview')
                 ORDER BY AVG(duration_seconds) DESC LIMIT 8",
            )
            .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let secs: Vec<Value> = s_stmt
            .query_map([], |r| {
                Ok(json!({
                    "section_title": r.get::<_, String>(0)?,
                    "avg_seconds": round2(r.get::<_, f64>(1)?),
                    "views": r.get::<_, i64>(2)?
                }))
            })
            .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
            .filter_map(|x| x.ok())
            .collect();

        let mut e_stmt = conn
            .prepare(
                "SELECT e.id, e.proposal_id, COALESCE(p.title, 'Proposal'), e.session_id,
                        e.viewer_name, e.viewer_email, e.event_type, e.section_id,
                        e.section_title, e.duration_seconds, e.metadata, e.ip_address, e.created_at
                 FROM analytics_events e
                 LEFT JOIN proposals p ON p.id = e.proposal_id
                 ORDER BY e.created_at DESC LIMIT 20",
            )
            .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let sigs: Vec<AnalyticsEvent> = e_stmt
            .query_map([], |r| {
                Ok(AnalyticsEvent {
                    id: r.get(0)?,
                    proposal_id: r.get(1)?,
                    proposal_title: r.get(2)?,
                    session_id: r.get(3)?,
                    viewer_name: r.get(4)?,
                    viewer_email: r.get(5)?,
                    event_type: r.get(6)?,
                    section_id: r.get(7)?,
                    section_title: r.get(8)?,
                    duration_seconds: r.get(9)?,
                    metadata: r.get(10)?,
                    ip_address: r.get(11)?,
                    created_at: r.get(12)?,
                })
            })
            .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
            .filter_map(|x| x.ok())
            .collect();
        (secs, sigs)
    };

    Ok(Json(json!({
        "monthly_signed": monthly_signed,
        "funnel": funnel,
        "top_sections": top_sections,
        "recent_signals": recent_signals
    })))
}

pub async fn list_proposals(
    State(db): State<Arc<Database>>,
    Query(q): Query<ProposalListQuery>,
) -> Result<Json<Value>, ApiErr> {
    let all = db
        .list_proposal_summaries(q.status.as_deref(), q.q.as_deref())
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let total = all.len();
    let per_page = q.per_page.unwrap_or(10).clamp(1, 100);
    let page = q.page.unwrap_or(1).max(1);
    let total_pages = (total + per_page - 1) / per_page;
    let start = (page - 1) * per_page;
    let items: Vec<ProposalSummary> = all.into_iter().skip(start).take(per_page).collect();

    Ok(Json(json!({
        "items": items,
        "total": total,
        "page": page,
        "per_page": per_page,
        "total_pages": total_pages.max(1)
    })))
}

pub async fn create_proposal(
    State(db): State<Arc<Database>>,
    Json(req): Json<ProposalUpsertRequest>,
) -> Result<(StatusCode, Json<ProposalDetail>), ApiErr> {
    if req.title.trim().is_empty() {
        return Err(err_json(StatusCode::BAD_REQUEST, "Proposal title is required"));
    }
    let id = format!("prop-{}", &Uuid::new_v4().to_string()[..8]);
    let base_slug = slugify(&req.title);
    let slug = format!("{}-{}", base_slug, &Uuid::new_v4().to_string()[..4]);
    let now = Utc::now().to_rfc3339();
    let settings = db.get_settings().ok();

    let sections = req.sections.unwrap_or_else(|| {
        vec![
            Section {
                id: format!("sec-{}", &Uuid::new_v4().to_string()[..6]),
                title: "Executive Summary".into(),
                kind: "narrative".into(),
                body: "Outline the client's objective, desired outcome, and why your approach fits.".into(),
                locked: false,
                position: 0,
            },
            Section {
                id: format!("sec-{}", &Uuid::new_v4().to_string()[..6]),
                title: "Scope & Deliverables".into(),
                kind: "scope".into(),
                body: "- Discovery and technical specification\n- Core implementation and testing\n- Launch and handover documentation".into(),
                locked: false,
                position: 1,
            },
        ]
    });
    let pricing_items = req.pricing_items.unwrap_or_else(|| {
        vec![PricingItem {
            id: format!("pi-{}", &Uuid::new_v4().to_string()[..6]),
            name: "Core Project Delivery".into(),
            description: "End-to-end delivery of all scoped milestones.".into(),
            unit_price: 3500.0,
            quantity: 1,
            billing_cycle: "one_time".into(),
            optional: false,
            selected: true,
            editable_qty: false,
            tier_group: None,
            sku: None,
        }]
    });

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
                ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                ?8, ?9, ?10, ?11, ?12, ?13,
                ?14, ?15, ?16, ?17, ?18,
                ?19, ?20, ?21, ?22, ?23,
                0, NULL, ?24, ?24
            )",
            params![
                id,
                slug,
                req.title.trim(),
                req.client_id,
                req.client_name.unwrap_or_else(|| "Client Contact".into()),
                req.client_email.unwrap_or_default(),
                req.client_company.unwrap_or_else(|| "Client Organization".into()),
                req.status.unwrap_or_else(|| "draft".into()),
                req.currency.unwrap_or_else(|| settings.as_ref().map(|s| s.default_currency.clone()).unwrap_or_else(|| "USD".into())),
                req.accent_theme.unwrap_or_else(|| settings.as_ref().map(|s| s.accent_theme.clone()).unwrap_or_else(|| "emerald".into())),
                req.cover_subtitle.unwrap_or_else(|| "Review scope, select options, and sign electronically.".into()),
                req.valid_until.filter(|s| !s.trim().is_empty()),
                req.passcode.filter(|s| !s.trim().is_empty()),
                if req.require_viewer_identity.unwrap_or(false) { 1 } else { 0 },
                req.pricing_mode.unwrap_or_else(|| "table".into()),
                req.discount_percent.unwrap_or(0.0),
                req.tax_percent.unwrap_or(0.0),
                req.deposit_percent.unwrap_or(30.0),
                if req.onboarding_enabled.unwrap_or(true) { 1 } else { 0 },
                req.booking_url.unwrap_or_else(|| settings.as_ref().map(|s| s.booking_url.clone()).unwrap_or_default()),
                req.terms_markdown.unwrap_or_else(|| "1. Scope & Ownership: Full commercial rights transfer upon final payment.\n2. Deposit: Kickoff deposit initiates delivery immediately.\n3. Electronic Acceptance: Signing below forms a legally binding agreement.".into()),
                serde_json::to_string(&sections).unwrap(),
                serde_json::to_string(&pricing_items).unwrap(),
                now
            ],
        )
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }

    let created = db
        .get_proposal_by_id(&id)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::INTERNAL_SERVER_ERROR, "Failed to load proposal"))?;

    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn get_proposal(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
) -> Result<Json<ProposalDetail>, ApiErr> {
    let prop = db
        .get_proposal_by_id(&id)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "Proposal not found"))?;
    Ok(Json(prop))
}

pub async fn update_proposal(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
    Json(req): Json<ProposalUpsertRequest>,
) -> Result<Json<ProposalDetail>, ApiErr> {
    let existing = db
        .get_proposal_by_id(&id)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "Proposal not found"))?;

    let now = Utc::now().to_rfc3339();
    let sections = req.sections.unwrap_or(existing.sections);
    let pricing_items = req.pricing_items.unwrap_or(existing.pricing_items);
    let passcode = match req.passcode {
        Some(ref s) if s.trim().is_empty() => None,
        Some(s) => Some(s),
        None => existing.passcode,
    };
    let valid_until = match req.valid_until {
        Some(ref s) if s.trim().is_empty() => None,
        Some(s) => Some(s),
        None => existing.valid_until,
    };

    {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "UPDATE proposals SET
                title = ?1, client_id = ?2, client_name = ?3, client_email = ?4, client_company = ?5,
                status = ?6, currency = ?7, accent_theme = ?8, cover_subtitle = ?9, valid_until = ?10,
                passcode = ?11, require_viewer_identity = ?12, pricing_mode = ?13,
                discount_percent = ?14, tax_percent = ?15, deposit_percent = ?16,
                onboarding_enabled = ?17, booking_url = ?18, terms_markdown = ?19,
                sections_json = ?20, pricing_json = ?21, updated_at = ?22
             WHERE id = ?23",
            params![
                req.title.trim(),
                req.client_id.or(existing.client_id),
                req.client_name.unwrap_or(existing.client_name),
                req.client_email.unwrap_or(existing.client_email),
                req.client_company.unwrap_or(existing.client_company),
                req.status.unwrap_or(existing.status),
                req.currency.unwrap_or(existing.currency),
                req.accent_theme.unwrap_or(existing.accent_theme),
                req.cover_subtitle.unwrap_or(existing.cover_subtitle),
                valid_until,
                passcode,
                if req.require_viewer_identity.unwrap_or(existing.require_viewer_identity) { 1 } else { 0 },
                req.pricing_mode.unwrap_or(existing.pricing_mode),
                req.discount_percent.unwrap_or(existing.discount_percent),
                req.tax_percent.unwrap_or(existing.tax_percent),
                req.deposit_percent.unwrap_or(existing.deposit_percent),
                if req.onboarding_enabled.unwrap_or(existing.onboarding_enabled) { 1 } else { 0 },
                req.booking_url.unwrap_or(existing.booking_url),
                req.terms_markdown.unwrap_or(existing.terms_markdown),
                serde_json::to_string(&sections).unwrap(),
                serde_json::to_string(&pricing_items).unwrap(),
                now,
                id
            ],
        )
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }

    let updated = db
        .get_proposal_by_id(&id)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "Proposal not found"))?;
    Ok(Json(updated))
}

pub async fn patch_proposal_status(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
    Json(req): Json<StatusPatchRequest>,
) -> Result<Json<ProposalDetail>, ApiErr> {
    let valid = ["draft", "sent", "viewed", "signed", "expired"];
    if !valid.contains(&req.status.as_str()) {
        return Err(err_json(StatusCode::BAD_REQUEST, "Invalid proposal status"));
    }
    let now = Utc::now().to_rfc3339();
    {
        let conn = db.conn.lock().unwrap();
        let changed = conn
            .execute(
                "UPDATE proposals SET status = ?1, updated_at = ?2 WHERE id = ?3",
                params![req.status, now, id],
            )
            .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        if changed == 0 {
            return Err(err_json(StatusCode::NOT_FOUND, "Proposal not found"));
        }
    }
    let updated = db
        .get_proposal_by_id(&id)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "Proposal not found"))?;
    Ok(Json(updated))
}

pub async fn duplicate_proposal(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<ProposalDetail>), ApiErr> {
    let orig = db
        .get_proposal_by_id(&id)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "Proposal not found"))?;
    let new_id = format!("prop-{}", &Uuid::new_v4().to_string()[..8]);
    let new_slug = format!("{}-copy-{}", slugify(&orig.title), &Uuid::new_v4().to_string()[..4]);
    let now = Utc::now().to_rfc3339();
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
                ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                'draft', ?8, ?9, ?10, ?11, ?12,
                ?13, ?14, ?15, ?16, ?17,
                ?18, ?19, ?20, ?21, ?22,
                0, NULL, ?23, ?23
            )",
            params![
                new_id,
                new_slug,
                format!("{} (Copy)", orig.title),
                orig.client_id,
                orig.client_name,
                orig.client_email,
                orig.client_company,
                orig.currency,
                orig.accent_theme,
                orig.cover_subtitle,
                orig.valid_until,
                orig.passcode,
                if orig.require_viewer_identity { 1 } else { 0 },
                orig.pricing_mode,
                orig.discount_percent,
                orig.tax_percent,
                orig.deposit_percent,
                if orig.onboarding_enabled { 1 } else { 0 },
                orig.booking_url,
                orig.terms_markdown,
                serde_json::to_string(&orig.sections).unwrap(),
                serde_json::to_string(&orig.pricing_items).unwrap(),
                now
            ],
        )
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }
    let copy = db
        .get_proposal_by_id(&new_id)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::INTERNAL_SERVER_ERROR, "Failed to duplicate"))?;
    Ok((StatusCode::CREATED, Json(copy)))
}

pub async fn delete_proposal(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiErr> {
    let conn = db.conn.lock().unwrap();
    let changed = conn
        .execute("DELETE FROM proposals WHERE id = ?1", params![id])
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    if changed == 0 {
        return Err(err_json(StatusCode::NOT_FOUND, "Proposal not found"));
    }
    Ok(Json(json!({ "deleted": true })))
}

pub async fn get_proposal_analytics(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiErr> {
    let proposal = db
        .get_proposal_by_id(&id)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "Proposal not found"))?;

    let events: Vec<AnalyticsEvent> = {
        let conn = db.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT id, proposal_id, session_id, viewer_name, viewer_email, event_type,
                        section_id, section_title, duration_seconds, metadata, ip_address, created_at
                 FROM analytics_events WHERE proposal_id = ?1 ORDER BY created_at DESC LIMIT 100",
            )
            .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let title_clone = proposal.title.clone();
        stmt.query_map(params![id], |r| {
            Ok(AnalyticsEvent {
                id: r.get(0)?,
                proposal_id: r.get(1)?,
                proposal_title: title_clone.clone(),
                session_id: r.get(2)?,
                viewer_name: r.get(3)?,
                viewer_email: r.get(4)?,
                event_type: r.get(5)?,
                section_id: r.get(6)?,
                section_title: r.get(7)?,
                duration_seconds: r.get(8)?,
                metadata: r.get(9)?,
                ip_address: r.get(10)?,
                created_at: r.get(11)?,
            })
        })
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .filter_map(|x| x.ok())
        .collect()
    };

    let mut sessions = HashSet::new();
    let mut total_seconds = 0i64;
    let mut pricing_changes = 0i64;
    let mut sec_map: HashMap<String, (String, i64, i64)> = HashMap::new();

    for ev in &events {
        sessions.insert(ev.session_id.clone());
        total_seconds += ev.duration_seconds;
        if ev.event_type == "pricing_change" {
            pricing_changes += 1;
        }
        if let Some(ref sid) = ev.section_id {
            let entry = sec_map
                .entry(sid.clone())
                .or_insert_with(|| (ev.section_title.clone().unwrap_or_else(|| sid.clone()), 0, 0));
            entry.1 += ev.duration_seconds;
            entry.2 += 1;
        }
    }

    let mut section_engagement: Vec<Value> = sec_map
        .into_iter()
        .map(|(sid, (title, secs, views))| {
            json!({ "section_id": sid, "title": title, "total_seconds": secs, "views": views })
        })
        .collect();
    section_engagement.sort_by(|a, b| {
        b["total_seconds"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&a["total_seconds"].as_i64().unwrap_or(0))
    });

    Ok(Json(json!({
        "proposal": proposal,
        "summary": {
            "total_views": proposal.views_count,
            "unique_sessions": sessions.len(),
            "total_seconds": total_seconds,
            "pricing_changes": pricing_changes,
            "comments_count": proposal.comments.len()
        },
        "section_engagement": section_engagement,
        "events": events,
        "signatures": proposal.signatures,
        "comments": proposal.comments,
        "onboarding": proposal.onboarding_submission
    })))
}

pub async fn add_agency_comment(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
    Json(req): Json<CommentCreateRequest>,
) -> Result<(StatusCode, Json<CommentRecord>), ApiErr> {
    if req.body.trim().is_empty() {
        return Err(err_json(StatusCode::BAD_REQUEST, "Comment body is required"));
    }
    let cid = format!("cmt-{}", &Uuid::new_v4().to_string()[..8]);
    let now = Utc::now().to_rfc3339();
    let rec = CommentRecord {
        id: cid.clone(),
        proposal_id: id.clone(),
        section_id: req.section_id.clone(),
        author_name: req.author_name.trim().to_string(),
        author_email: req.author_email.clone(),
        author_role: req.author_role.unwrap_or_else(|| "agency".into()),
        body: req.body.trim().to_string(),
        created_at: now.clone(),
    };
    let conn = db.conn.lock().unwrap();
    conn.execute(
        "INSERT INTO comments (id, proposal_id, section_id, author_name, author_email, author_role, body, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![rec.id, rec.proposal_id, rec.section_id, rec.author_name, rec.author_email, rec.author_role, rec.body, rec.created_at],
    )
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok((StatusCode::CREATED, Json(rec)))
}

pub async fn list_templates(State(db): State<Arc<Database>>) -> Result<Json<Value>, ApiErr> {
    let conn = db.conn.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, name, category, description, accent_theme, currency, pricing_mode, sections_json, pricing_json, terms_markdown, created_at FROM templates ORDER BY created_at DESC")
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let items: Vec<TemplateRecord> = stmt
        .query_map([], |r| {
            Ok(TemplateRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                category: r.get(2)?,
                description: r.get(3)?,
                accent_theme: r.get(4)?,
                currency: r.get(5)?,
                pricing_mode: r.get(6)?,
                sections: serde_json::from_str(&r.get::<_, String>(7)?).unwrap_or_default(),
                pricing_items: serde_json::from_str(&r.get::<_, String>(8)?).unwrap_or_default(),
                terms_markdown: r.get(9)?,
                created_at: r.get(10)?,
            })
        })
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .filter_map(|x| x.ok())
        .collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn create_template(
    State(db): State<Arc<Database>>,
    Json(req): Json<TemplateCreateRequest>,
) -> Result<(StatusCode, Json<TemplateRecord>), ApiErr> {
    let id = format!("tpl-{}", &Uuid::new_v4().to_string()[..8]);
    let now = Utc::now().to_rfc3339();
    let rec = TemplateRecord {
        id: id.clone(),
        name: req.name.trim().to_string(),
        category: req.category.trim().to_string(),
        description: req.description.unwrap_or_default(),
        accent_theme: req.accent_theme.unwrap_or_else(|| "emerald".into()),
        currency: req.currency.unwrap_or_else(|| "USD".into()),
        pricing_mode: req.pricing_mode.unwrap_or_else(|| "table".into()),
        sections: req.sections.unwrap_or_default(),
        pricing_items: req.pricing_items.unwrap_or_default(),
        terms_markdown: req.terms_markdown.unwrap_or_else(|| "Standard agreement terms.".into()),
        created_at: now,
    };
    let conn = db.conn.lock().unwrap();
    conn.execute(
        "INSERT INTO templates (id, name, category, description, accent_theme, currency, pricing_mode, sections_json, pricing_json, terms_markdown, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            rec.id,
            rec.name,
            rec.category,
            rec.description,
            rec.accent_theme,
            rec.currency,
            rec.pricing_mode,
            serde_json::to_string(&rec.sections).unwrap(),
            serde_json::to_string(&rec.pricing_items).unwrap(),
            rec.terms_markdown,
            rec.created_at
        ],
    )
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok((StatusCode::CREATED, Json(rec)))
}

pub async fn use_template(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<ProposalDetail>), ApiErr> {
    let tpl: TemplateRecord = {
        let conn = db.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, name, category, description, accent_theme, currency, pricing_mode, sections_json, pricing_json, terms_markdown, created_at FROM templates WHERE id = ?1",
            params![id],
            |r| {
                Ok(TemplateRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    category: r.get(2)?,
                    description: r.get(3)?,
                    accent_theme: r.get(4)?,
                    currency: r.get(5)?,
                    pricing_mode: r.get(6)?,
                    sections: serde_json::from_str(&r.get::<_, String>(7)?).unwrap_or_default(),
                    pricing_items: serde_json::from_str(&r.get::<_, String>(8)?).unwrap_or_default(),
                    terms_markdown: r.get(9)?,
                    created_at: r.get(10)?,
                })
            },
        )
        .map_err(|_| err_json(StatusCode::NOT_FOUND, "Template not found"))?
    };

    create_proposal(
        State(db),
        Json(ProposalUpsertRequest {
            title: tpl.name,
            client_id: None,
            client_name: Some("New Client".into()),
            client_email: Some("".into()),
            client_company: Some("Client Company".into()),
            status: Some("draft".into()),
            currency: Some(tpl.currency),
            accent_theme: Some(tpl.accent_theme),
            cover_subtitle: Some(tpl.description),
            valid_until: None,
            passcode: None,
            require_viewer_identity: Some(false),
            pricing_mode: Some(tpl.pricing_mode),
            discount_percent: Some(0.0),
            tax_percent: Some(0.0),
            deposit_percent: Some(30.0),
            onboarding_enabled: Some(true),
            booking_url: None,
            terms_markdown: Some(tpl.terms_markdown),
            sections: Some(tpl.sections),
            pricing_items: Some(tpl.pricing_items),
        }),
    )
    .await
}

pub async fn delete_template(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiErr> {
    let conn = db.conn.lock().unwrap();
    conn.execute("DELETE FROM templates WHERE id = ?1", params![id])
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "deleted": true })))
}

pub async fn list_catalog(State(db): State<Arc<Database>>) -> Result<Json<Value>, ApiErr> {
    let conn = db.conn.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, sku, name, category, description, unit_price, billing_cycle, default_tax, created_at FROM catalog_items ORDER BY created_at DESC")
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let items: Vec<CatalogItem> = stmt
        .query_map([], |r| {
            Ok(CatalogItem {
                id: r.get(0)?,
                sku: r.get(1)?,
                name: r.get(2)?,
                category: r.get(3)?,
                description: r.get(4)?,
                unit_price: r.get(5)?,
                billing_cycle: r.get(6)?,
                default_tax: r.get(7)?,
                created_at: r.get(8)?,
            })
        })
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .filter_map(|x| x.ok())
        .collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn create_catalog_item(
    State(db): State<Arc<Database>>,
    Json(req): Json<CatalogUpsertRequest>,
) -> Result<(StatusCode, Json<CatalogItem>), ApiErr> {
    let item = CatalogItem {
        id: format!("cat-{}", &Uuid::new_v4().to_string()[..8]),
        sku: req.sku.trim().to_uppercase(),
        name: req.name.trim().to_string(),
        category: req.category.trim().to_string(),
        description: req.description.unwrap_or_default(),
        unit_price: req.unit_price.max(0.0),
        billing_cycle: req.billing_cycle.unwrap_or_else(|| "one_time".into()),
        default_tax: req.default_tax.unwrap_or(0.0),
        created_at: Utc::now().to_rfc3339(),
    };
    let conn = db.conn.lock().unwrap();
    conn.execute(
        "INSERT INTO catalog_items (id, sku, name, category, description, unit_price, billing_cycle, default_tax, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![item.id, item.sku, item.name, item.category, item.description, item.unit_price, item.billing_cycle, item.default_tax, item.created_at],
    )
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok((StatusCode::CREATED, Json(item)))
}

pub async fn update_catalog_item(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
    Json(req): Json<CatalogUpsertRequest>,
) -> Result<Json<Value>, ApiErr> {
    let conn = db.conn.lock().unwrap();
    conn.execute(
        "UPDATE catalog_items SET sku=?1, name=?2, category=?3, description=?4, unit_price=?5, billing_cycle=?6, default_tax=?7 WHERE id=?8",
        params![req.sku.trim().to_uppercase(), req.name.trim(), req.category.trim(), req.description.unwrap_or_default(), req.unit_price.max(0.0), req.billing_cycle.unwrap_or_else(|| "one_time".into()), req.default_tax.unwrap_or(0.0), id],
    )
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "updated": true, "id": id })))
}

pub async fn delete_catalog_item(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiErr> {
    let conn = db.conn.lock().unwrap();
    conn.execute("DELETE FROM catalog_items WHERE id = ?1", params![id])
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "deleted": true })))
}

pub async fn list_snippets(State(db): State<Arc<Database>>) -> Result<Json<Value>, ApiErr> {
    let conn = db.conn.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, title, category, body, locked_default, created_at FROM snippets ORDER BY created_at DESC")
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let items: Vec<SnippetRecord> = stmt
        .query_map([], |r| {
            Ok(SnippetRecord {
                id: r.get(0)?,
                title: r.get(1)?,
                category: r.get(2)?,
                body: r.get(3)?,
                locked_default: r.get::<_, i64>(4)? != 0,
                created_at: r.get(5)?,
            })
        })
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .filter_map(|x| x.ok())
        .collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn create_snippet(
    State(db): State<Arc<Database>>,
    Json(req): Json<SnippetUpsertRequest>,
) -> Result<(StatusCode, Json<SnippetRecord>), ApiErr> {
    let rec = SnippetRecord {
        id: format!("snp-{}", &Uuid::new_v4().to_string()[..8]),
        title: req.title.trim().to_string(),
        category: req.category.trim().to_string(),
        body: req.body.trim().to_string(),
        locked_default: req.locked_default.unwrap_or(false),
        created_at: Utc::now().to_rfc3339(),
    };
    let conn = db.conn.lock().unwrap();
    conn.execute(
        "INSERT INTO snippets (id, title, category, body, locked_default, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![rec.id, rec.title, rec.category, rec.body, if rec.locked_default { 1 } else { 0 }, rec.created_at],
    )
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok((StatusCode::CREATED, Json(rec)))
}

pub async fn update_snippet(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
    Json(req): Json<SnippetUpsertRequest>,
) -> Result<Json<Value>, ApiErr> {
    let conn = db.conn.lock().unwrap();
    conn.execute(
        "UPDATE snippets SET title=?1, category=?2, body=?3, locked_default=?4 WHERE id=?5",
        params![req.title.trim(), req.category.trim(), req.body.trim(), if req.locked_default.unwrap_or(false) { 1 } else { 0 }, id],
    )
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "updated": true, "id": id })))
}

pub async fn delete_snippet(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiErr> {
    let conn = db.conn.lock().unwrap();
    conn.execute("DELETE FROM snippets WHERE id = ?1", params![id])
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "deleted": true })))
}

#[derive(Debug, Deserialize)]
pub struct ClientListQuery {
    pub q: Option<String>,
}

pub async fn list_clients(
    State(db): State<Arc<Database>>,
    Query(q): Query<ClientListQuery>,
) -> Result<Json<Value>, ApiErr> {
    let proposals = db
        .list_proposal_summaries(None, None)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let conn = db.conn.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, name, company, email, phone, notes, created_at FROM clients ORDER BY created_at DESC")
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let q_lower = q.q.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());

    let items: Vec<ClientRecord> = stmt
        .query_map([], |r| {
            let cid: String = r.get(0)?;
            let email: String = r.get(3)?;
            let matching: Vec<&ProposalSummary> = proposals
                .iter()
                .filter(|p| p.client_id.as_deref() == Some(cid.as_str()) || (!email.is_empty() && p.client_email.eq_ignore_ascii_case(&email)))
                .collect();
            let signed_val: f64 = matching
                .iter()
                .filter(|p| p.status == "signed")
                .map(|p| p.grand_total)
                .sum();
            Ok(ClientRecord {
                id: cid,
                name: r.get(1)?,
                company: r.get(2)?,
                email,
                phone: r.get(4)?,
                notes: r.get(5)?,
                proposal_count: matching.len() as i64,
                signed_value: round2(signed_val),
                created_at: r.get(6)?,
            })
        })
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .filter_map(|x| x.ok())
        .filter(|c| {
            if let Some(ref q) = q_lower {
                format!("{} {} {}", c.name, c.company, c.email).to_lowercase().contains(q)
            } else {
                true
            }
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn create_client(
    State(db): State<Arc<Database>>,
    Json(req): Json<ClientUpsertRequest>,
) -> Result<(StatusCode, Json<ClientRecord>), ApiErr> {
    let rec = ClientRecord {
        id: format!("cli-{}", &Uuid::new_v4().to_string()[..8]),
        name: req.name.trim().to_string(),
        company: req.company.trim().to_string(),
        email: req.email.trim().to_string(),
        phone: req.phone.unwrap_or_default(),
        notes: req.notes.unwrap_or_default(),
        proposal_count: 0,
        signed_value: 0.0,
        created_at: Utc::now().to_rfc3339(),
    };
    let conn = db.conn.lock().unwrap();
    conn.execute(
        "INSERT INTO clients (id, name, company, email, phone, notes, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![rec.id, rec.name, rec.company, rec.email, rec.phone, rec.notes, rec.created_at],
    )
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok((StatusCode::CREATED, Json(rec)))
}

pub async fn update_client(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
    Json(req): Json<ClientUpsertRequest>,
) -> Result<Json<Value>, ApiErr> {
    let conn = db.conn.lock().unwrap();
    conn.execute(
        "UPDATE clients SET name=?1, company=?2, email=?3, phone=?4, notes=?5 WHERE id=?6",
        params![req.name.trim(), req.company.trim(), req.email.trim(), req.phone.unwrap_or_default(), req.notes.unwrap_or_default(), id],
    )
    .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "updated": true, "id": id })))
}

pub async fn delete_client(
    State(db): State<Arc<Database>>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiErr> {
    let conn = db.conn.lock().unwrap();
    conn.execute("DELETE FROM clients WHERE id = ?1", params![id])
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "deleted": true })))
}

pub async fn get_settings(State(db): State<Arc<Database>>) -> Result<Json<WorkspaceSettings>, ApiErr> {
    let s = db
        .get_settings()
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(s))
}

pub async fn update_settings(
    State(db): State<Arc<Database>>,
    Json(req): Json<WorkspaceSettings>,
) -> Result<Json<WorkspaceSettings>, ApiErr> {
    {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "UPDATE workspace_settings SET
                agency_name=?1, agency_tagline=?2, logo_data_url=?3, accent_theme=?4,
                custom_accent_hex=?5, default_currency=?6, payment_provider=?7,
                payment_link=?8, bank_details=?9, booking_url=?10,
                webhook_url=?11, webhook_secret=?12, custom_domain=?13
             WHERE id = 1",
            params![
                req.agency_name.trim(),
                req.agency_tagline.trim(),
                req.logo_data_url,
                req.accent_theme,
                req.custom_accent_hex,
                req.default_currency,
                req.payment_provider,
                req.payment_link,
                req.bank_details,
                req.booking_url,
                req.webhook_url,
                req.webhook_secret,
                req.custom_domain
            ],
        )
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }
    get_settings(State(db)).await
}

pub async fn test_webhook(State(db): State<Arc<Database>>) -> Result<Json<Value>, ApiErr> {
    let settings = db
        .get_settings()
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let payload = json!({
        "event": "webhook.test",
        "timestamp": Utc::now().to_rfc3339(),
        "workspace": settings.agency_name,
        "message": "PitchSeal webhook signature verification test"
    });
    if settings.webhook_url.trim().is_empty() {
        return Ok(Json(json!({
            "ok": true,
            "mode": "dry_run",
            "status_code": 200,
            "payload": payload
        })));
    }
    let client = reqwest::Client::new();
    match client.post(&settings.webhook_url).json(&payload).send().await {
        Ok(resp) => Ok(Json(json!({
            "ok": resp.status().is_success(),
            "mode": "live",
            "status_code": resp.status().as_u16(),
            "payload": payload
        }))),
        Err(e) => Ok(Json(json!({
            "ok": false,
            "mode": "live",
            "status_code": 0,
            "error": e.to_string(),
            "payload": payload
        }))),
    }
}

pub async fn get_public_proposal(
    State(db): State<Arc<Database>>,
    Path(slug): Path<String>,
) -> Result<Json<Value>, ApiErr> {
    let prop = db
        .get_proposal_by_slug(&slug)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "Proposal not found"))?;
    let brand = db
        .get_settings()
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let locked = prop.passcode.as_deref().map(|s| !s.is_empty()).unwrap_or(false);
    if locked {
        return Ok(Json(json!({
            "locked_by_passcode": true,
            "require_viewer_identity": prop.require_viewer_identity,
            "workspace_brand": {
                "agency_name": brand.agency_name,
                "agency_tagline": brand.agency_tagline,
                "logo_data_url": brand.logo_data_url,
                "accent_theme": prop.accent_theme
            },
            "proposal": {
                "id": prop.id,
                "slug": prop.slug,
                "title": prop.title,
                "client_company": prop.client_company,
                "status": prop.status
            }
        })));
    }

    Ok(Json(json!({
        "locked_by_passcode": false,
        "require_viewer_identity": prop.require_viewer_identity,
        "workspace_brand": {
            "agency_name": brand.agency_name,
            "agency_tagline": brand.agency_tagline,
            "logo_data_url": brand.logo_data_url,
            "accent_theme": prop.accent_theme,
            "payment_provider": brand.payment_provider,
            "payment_link": brand.payment_link,
            "bank_details": brand.bank_details,
            "booking_url": if prop.booking_url.is_empty() { brand.booking_url } else { prop.booking_url.clone() }
        },
        "proposal": prop
    })))
}

pub async fn unlock_public_proposal(
    State(db): State<Arc<Database>>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<UnlockRequest>,
) -> Result<Json<Value>, ApiErr> {
    let prop = db
        .get_proposal_by_slug(&slug)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "Proposal not found"))?;

    if let Some(ref expected) = prop.passcode {
        if !expected.is_empty() && req.passcode.as_deref() != Some(expected.as_str()) {
            return Err(err_json(StatusCode::FORBIDDEN, "Invalid proposal passcode"));
        }
    }
    if req.viewer_name.is_some() || req.viewer_email.is_some() {
        let conn = db.conn.lock().unwrap();
        let eid = format!("evt-{}", &Uuid::new_v4().to_string()[..8]);
        let now = Utc::now().to_rfc3339();
        let _ = conn.execute(
            "INSERT INTO analytics_events (id, proposal_id, session_id, viewer_name, viewer_email, event_type, section_id, section_title, duration_seconds, metadata, ip_address, created_at)
             VALUES (?1, ?2, 'unlock-gate', ?3, ?4, 'unlocked', 'gate', 'Identity Gate', 0, '{}', ?5, ?6)",
            params![
                eid,
                prop.id,
                req.viewer_name.unwrap_or_else(|| prop.client_name.clone()),
                req.viewer_email.unwrap_or_else(|| prop.client_email.clone()),
                header_ip(&headers),
                now
            ],
        );
    }
    let brand = db
        .get_settings()
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(json!({
        "locked_by_passcode": false,
        "require_viewer_identity": false,
        "workspace_brand": {
            "agency_name": brand.agency_name,
            "agency_tagline": brand.agency_tagline,
            "logo_data_url": brand.logo_data_url,
            "accent_theme": prop.accent_theme,
            "payment_provider": brand.payment_provider,
            "payment_link": brand.payment_link,
            "bank_details": brand.bank_details,
            "booking_url": if prop.booking_url.is_empty() { brand.booking_url } else { prop.booking_url.clone() }
        },
        "proposal": prop
    })))
}

pub async fn track_public_event(
    State(db): State<Arc<Database>>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<TrackEventRequest>,
) -> Result<Json<Value>, ApiErr> {
    let prop = db
        .get_proposal_by_slug(&slug)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "Proposal not found"))?;

    let now = Utc::now().to_rfc3339();
    let ip = header_ip(&headers);
    let eid = format!("evt-{}", &Uuid::new_v4().to_string()[..8]);
    let meta = req
        .metadata
        .map(|v| v.to_string())
        .unwrap_or_else(|| "{}".into());

    {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO analytics_events (id, proposal_id, session_id, viewer_name, viewer_email, event_type, section_id, section_title, duration_seconds, metadata, ip_address, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                eid,
                prop.id,
                req.session_id,
                req.viewer_name.unwrap_or_else(|| prop.client_name.clone()),
                req.viewer_email.unwrap_or_else(|| prop.client_email.clone()),
                req.event_type,
                req.section_id,
                req.section_title,
                req.duration_seconds.unwrap_or(0).max(0),
                meta,
                ip,
                now
            ],
        )
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

        if req.event_type == "open" {
            let next_status = if prop.status == "sent" { "viewed" } else { prop.status.as_str() };
            conn.execute(
                "UPDATE proposals SET views_count = views_count + 1, last_viewed_at = ?1, status = ?2 WHERE id = ?3",
                params![now, next_status, prop.id],
            )
            .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        }
    }

    if req.event_type == "open" {
        fire_webhook(
            db.clone(),
            "proposal.viewed".into(),
            json!({ "proposal_id": prop.id, "slug": prop.slug, "title": prop.title }),
        );
    }

    Ok(Json(json!({ "ok": true })))
}

pub async fn update_public_pricing(
    State(db): State<Arc<Database>>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<PublicPricingRequest>,
) -> Result<Json<Value>, ApiErr> {
    let mut prop = db
        .get_proposal_by_slug(&slug)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "Proposal not found"))?;

    if prop.status == "signed" {
        return Err(err_json(StatusCode::BAD_REQUEST, "Signed proposals cannot change pricing"));
    }

    let patches: HashMap<String, &PricingSelectionPatch> =
        req.items.iter().map(|i| (i.id.clone(), i)).collect();

    for item in &mut prop.pricing_items {
        if let Some(patch) = patches.get(&item.id) {
            if item.optional {
                item.selected = patch.selected;
            }
            if item.editable_qty {
                item.quantity = patch.quantity.clamp(1, 999);
            }
        }
        if let Some(ref tier_id) = req.selected_tier_id {
            if item.tier_group.is_some() {
                item.selected = item.id == *tier_id;
            }
        }
    }

    let totals = compute_totals(
        &prop.pricing_items,
        prop.discount_percent,
        prop.tax_percent,
        prop.deposit_percent,
    );
    let now = Utc::now().to_rfc3339();
    {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "UPDATE proposals SET pricing_json = ?1, updated_at = ?2 WHERE id = ?3",
            params![serde_json::to_string(&prop.pricing_items).unwrap(), now, prop.id],
        )
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

        let eid = format!("evt-{}", &Uuid::new_v4().to_string()[..8]);
        conn.execute(
            "INSERT INTO analytics_events (id, proposal_id, session_id, viewer_name, viewer_email, event_type, section_id, section_title, duration_seconds, metadata, ip_address, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'pricing_change', 'pricing', 'Investment & Pricing', 0, ?6, ?7, ?8)",
            params![
                eid,
                prop.id,
                req.session_id.unwrap_or_else(|| "client-session".into()),
                prop.client_name,
                prop.client_email,
                json!({ "grand_total": totals.grand_total }).to_string(),
                header_ip(&headers),
                now
            ],
        )
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }

    fire_webhook(
        db.clone(),
        "proposal.pricing_updated".into(),
        json!({ "proposal_id": prop.id, "grand_total": totals.grand_total }),
    );

    Ok(Json(json!({ "totals": totals, "pricing_items": prop.pricing_items })))
}

pub async fn add_public_comment(
    State(db): State<Arc<Database>>,
    Path(slug): Path<String>,
    Json(req): Json<CommentCreateRequest>,
) -> Result<(StatusCode, Json<CommentRecord>), ApiErr> {
    let prop = db
        .get_proposal_by_slug(&slug)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "Proposal not found"))?;

    add_agency_comment(
        State(db),
        Path(prop.id),
        Json(CommentCreateRequest {
            author_name: req.author_name,
            author_email: req.author_email,
            author_role: Some("client".into()),
            section_id: req.section_id,
            body: req.body,
        }),
    )
    .await
}

pub async fn sign_public_proposal(
    State(db): State<Arc<Database>>,
    Path(slug): Path<String>,
    headers: HeaderMap,
    Json(req): Json<SignProposalRequest>,
) -> Result<(StatusCode, Json<Value>), ApiErr> {
    if !req.accepted_terms {
        return Err(err_json(StatusCode::BAD_REQUEST, "You must accept the agreement terms to sign"));
    }
    if req.signer_name.trim().is_empty() || req.signer_email.trim().is_empty() || req.signature_data.trim().is_empty() {
        return Err(err_json(StatusCode::BAD_REQUEST, "Signer name, email, and signature are required"));
    }
    let prop = db
        .get_proposal_by_slug(&slug)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "Proposal not found"))?;

    let now = Utc::now().to_rfc3339();
    let ip = header_ip(&headers);
    let ua = header_ua(&headers);
    let cert_id = format!(
        "PS-CERT-{}-{}",
        Utc::now().format("%Y"),
        &Uuid::new_v4().to_string().replace('-', "")[..8].to_uppercase()
    );

    let canonical = json!({
        "proposal_id": prop.id,
        "title": prop.title,
        "sections": prop.sections,
        "pricing_items": prop.pricing_items,
        "totals": prop.totals,
        "terms": prop.terms_markdown,
        "signer_name": req.signer_name.trim(),
        "signer_email": req.signer_email.trim(),
        "signed_at": now
    });
    let mut hasher = Sha256::new();
    hasher.update(serde_json::to_string(&canonical).unwrap().as_bytes());
    let content_sha256 = hex::encode(hasher.finalize());

    let sig = SignatureRecord {
        id: format!("sig-{}", &Uuid::new_v4().to_string()[..8]),
        proposal_id: prop.id.clone(),
        signer_name: req.signer_name.trim().to_string(),
        signer_title: req.signer_title.unwrap_or_else(|| "Authorized Signatory".into()),
        signer_email: req.signer_email.trim().to_string(),
        signature_type: req.signature_type,
        signature_data: req.signature_data,
        certificate_id: cert_id.clone(),
        content_sha256: content_sha256.clone(),
        signer_ip: ip.clone(),
        user_agent: ua,
        signed_at: now.clone(),
    };

    {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO signatures (id, proposal_id, signer_name, signer_title, signer_email, signature_type, signature_data, certificate_id, content_sha256, signer_ip, user_agent, signed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                sig.id, sig.proposal_id, sig.signer_name, sig.signer_title, sig.signer_email,
                sig.signature_type, sig.signature_data, sig.certificate_id, sig.content_sha256,
                sig.signer_ip, sig.user_agent, sig.signed_at
            ],
        )
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

        conn.execute(
            "UPDATE proposals SET status = 'signed', updated_at = ?1 WHERE id = ?2",
            params![now, prop.id],
        )
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

        let eid = format!("evt-{}", &Uuid::new_v4().to_string()[..8]);
        conn.execute(
            "INSERT INTO analytics_events (id, proposal_id, session_id, viewer_name, viewer_email, event_type, section_id, section_title, duration_seconds, metadata, ip_address, created_at)
             VALUES (?1, ?2, 'sign-flow', ?3, ?4, 'signed', 'sign', 'Terms & Signature', 0, ?5, ?6, ?7)",
            params![eid, prop.id, sig.signer_name, sig.signer_email, json!({ "certificate_id": cert_id }).to_string(), ip, now],
        )
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }

    fire_webhook(
        db.clone(),
        "proposal.signed".into(),
        json!({
            "proposal_id": prop.id,
            "slug": prop.slug,
            "signer_name": sig.signer_name,
            "certificate_id": sig.certificate_id,
            "content_sha256": sig.content_sha256,
            "grand_total": prop.totals.grand_total
        }),
    );

    let updated = db
        .get_proposal_by_id(&prop.id)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok((StatusCode::CREATED, Json(json!({ "signature": sig, "proposal": updated }))))
}

pub async fn submit_public_onboarding(
    State(db): State<Arc<Database>>,
    Path(slug): Path<String>,
    Json(req): Json<OnboardingRequest>,
) -> Result<(StatusCode, Json<OnboardingSubmission>), ApiErr> {
    let prop = db
        .get_proposal_by_slug(&slug)
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .ok_or_else(|| err_json(StatusCode::NOT_FOUND, "Proposal not found"))?;

    let sub = OnboardingSubmission {
        id: format!("onb-{}", &Uuid::new_v4().to_string()[..8]),
        proposal_id: prop.id.clone(),
        billing_company: req.billing_company.trim().to_string(),
        billing_email: req.billing_email.trim().to_string(),
        kickoff_notes: req.kickoff_notes.unwrap_or_default(),
        asset_links: req.asset_links.unwrap_or_default(),
        payment_status: req.payment_status.unwrap_or_else(|| "initiated".into()),
        submitted_at: Utc::now().to_rfc3339(),
    };

    {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO onboarding_submissions (id, proposal_id, billing_company, billing_email, kickoff_notes, asset_links, payment_status, submitted_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(proposal_id) DO UPDATE SET
                billing_company=excluded.billing_company,
                billing_email=excluded.billing_email,
                kickoff_notes=excluded.kickoff_notes,
                asset_links=excluded.asset_links,
                payment_status=excluded.payment_status,
                submitted_at=excluded.submitted_at",
            params![sub.id, sub.proposal_id, sub.billing_company, sub.billing_email, sub.kickoff_notes, sub.asset_links, sub.payment_status, sub.submitted_at],
        )
        .map_err(|e| err_json(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }

    fire_webhook(
        db.clone(),
        "proposal.onboarding_submitted".into(),
        json!({ "proposal_id": prop.id, "billing_company": sub.billing_company, "payment_status": sub.payment_status }),
    );

    Ok((StatusCode::CREATED, Json(sub)))
}
