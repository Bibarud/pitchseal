use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Section {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub body: String,
    pub locked: bool,
    pub position: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PricingItem {
    pub id: String,
    pub name: String,
    pub description: String,
    pub unit_price: f64,
    pub quantity: i64,
    pub billing_cycle: String,
    pub optional: bool,
    pub selected: bool,
    pub editable_qty: bool,
    pub tier_group: Option<String>,
    pub sku: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposalTotals {
    pub one_time_subtotal: f64,
    pub recurring_monthly: f64,
    pub subtotal: f64,
    pub discount_amount: f64,
    pub tax_amount: f64,
    pub grand_total: f64,
    pub deposit_due: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignatureRecord {
    pub id: String,
    pub proposal_id: String,
    pub signer_name: String,
    pub signer_title: String,
    pub signer_email: String,
    pub signature_type: String,
    pub signature_data: String,
    pub certificate_id: String,
    pub content_sha256: String,
    pub signer_ip: String,
    pub user_agent: String,
    pub signed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommentRecord {
    pub id: String,
    pub proposal_id: String,
    pub section_id: Option<String>,
    pub author_name: String,
    pub author_email: Option<String>,
    pub author_role: String,
    pub body: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnboardingSubmission {
    pub id: String,
    pub proposal_id: String,
    pub billing_company: String,
    pub billing_email: String,
    pub kickoff_notes: String,
    pub asset_links: String,
    pub payment_status: String,
    pub submitted_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposalSummary {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub client_id: Option<String>,
    pub client_name: String,
    pub client_email: String,
    pub client_company: String,
    pub status: String,
    pub currency: String,
    pub accent_theme: String,
    pub valid_until: Option<String>,
    pub views_count: i64,
    pub last_viewed_at: Option<String>,
    pub grand_total: f64,
    pub deposit_due: f64,
    pub overdue: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposalDetail {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub client_id: Option<String>,
    pub client_name: String,
    pub client_email: String,
    pub client_company: String,
    pub status: String,
    pub currency: String,
    pub accent_theme: String,
    pub cover_subtitle: String,
    pub valid_until: Option<String>,
    pub passcode: Option<String>,
    pub require_viewer_identity: bool,
    pub pricing_mode: String,
    pub discount_percent: f64,
    pub tax_percent: f64,
    pub deposit_percent: f64,
    pub onboarding_enabled: bool,
    pub booking_url: String,
    pub terms_markdown: String,
    pub sections: Vec<Section>,
    pub pricing_items: Vec<PricingItem>,
    pub totals: ProposalTotals,
    pub signatures: Vec<SignatureRecord>,
    pub comments: Vec<CommentRecord>,
    pub onboarding_submission: Option<OnboardingSubmission>,
    pub views_count: i64,
    pub last_viewed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateRecord {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub accent_theme: String,
    pub currency: String,
    pub pricing_mode: String,
    pub sections: Vec<Section>,
    pub pricing_items: Vec<PricingItem>,
    pub terms_markdown: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogItem {
    pub id: String,
    pub sku: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub unit_price: f64,
    pub billing_cycle: String,
    pub default_tax: f64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnippetRecord {
    pub id: String,
    pub title: String,
    pub category: String,
    pub body: String,
    pub locked_default: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientRecord {
    pub id: String,
    pub name: String,
    pub company: String,
    pub email: String,
    pub phone: String,
    pub notes: String,
    pub proposal_count: i64,
    pub signed_value: f64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceSettings {
    pub agency_name: String,
    pub agency_tagline: String,
    pub logo_data_url: String,
    pub accent_theme: String,
    pub custom_accent_hex: String,
    pub default_currency: String,
    pub payment_provider: String,
    pub payment_link: String,
    pub bank_details: String,
    pub booking_url: String,
    pub webhook_url: String,
    pub webhook_secret: String,
    pub api_key: String,
    pub custom_domain: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsEvent {
    pub id: String,
    pub proposal_id: String,
    pub proposal_title: String,
    pub session_id: String,
    pub viewer_name: String,
    pub viewer_email: String,
    pub event_type: String,
    pub section_id: Option<String>,
    pub section_title: Option<String>,
    pub duration_seconds: i64,
    pub metadata: String,
    pub ip_address: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct ProposalUpsertRequest {
    pub title: String,
    pub client_id: Option<String>,
    pub client_name: Option<String>,
    pub client_email: Option<String>,
    pub client_company: Option<String>,
    pub status: Option<String>,
    pub currency: Option<String>,
    pub accent_theme: Option<String>,
    pub cover_subtitle: Option<String>,
    pub valid_until: Option<String>,
    pub passcode: Option<String>,
    pub require_viewer_identity: Option<bool>,
    pub pricing_mode: Option<String>,
    pub discount_percent: Option<f64>,
    pub tax_percent: Option<f64>,
    pub deposit_percent: Option<f64>,
    pub onboarding_enabled: Option<bool>,
    pub booking_url: Option<String>,
    pub terms_markdown: Option<String>,
    pub sections: Option<Vec<Section>>,
    pub pricing_items: Option<Vec<PricingItem>>,
}

#[derive(Debug, Deserialize)]
pub struct StatusPatchRequest {
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct BulkProposalActionRequest {
    pub ids: Vec<String>,
    pub action: String,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DirectoryListQuery {
    pub q: Option<String>,
    pub category: Option<String>,
    pub sort: Option<String>,
    pub page: Option<usize>,
    pub per_page: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct UnlockRequest {
    pub passcode: Option<String>,
    pub viewer_name: Option<String>,
    pub viewer_email: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TrackEventRequest {
    pub session_id: String,
    pub viewer_name: Option<String>,
    pub viewer_email: Option<String>,
    pub event_type: String,
    pub section_id: Option<String>,
    pub section_title: Option<String>,
    pub duration_seconds: Option<i64>,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct PricingSelectionPatch {
    pub id: String,
    pub selected: bool,
    pub quantity: i64,
}

#[derive(Debug, Deserialize)]
pub struct PublicPricingRequest {
    pub session_id: Option<String>,
    pub selected_tier_id: Option<String>,
    pub items: Vec<PricingSelectionPatch>,
}

#[derive(Debug, Deserialize)]
pub struct CommentCreateRequest {
    pub author_name: String,
    pub author_email: Option<String>,
    pub author_role: Option<String>,
    pub section_id: Option<String>,
    pub body: String,
}

#[derive(Debug, Deserialize)]
pub struct SignProposalRequest {
    pub signer_name: String,
    pub signer_title: Option<String>,
    pub signer_email: String,
    pub signature_type: String,
    pub signature_data: String,
    pub accepted_terms: bool,
}

#[derive(Debug, Deserialize)]
pub struct OnboardingRequest {
    pub billing_company: String,
    pub billing_email: String,
    pub kickoff_notes: Option<String>,
    pub asset_links: Option<String>,
    pub payment_status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TemplateCreateRequest {
    pub name: String,
    pub category: String,
    pub description: Option<String>,
    pub accent_theme: Option<String>,
    pub currency: Option<String>,
    pub pricing_mode: Option<String>,
    pub sections: Option<Vec<Section>>,
    pub pricing_items: Option<Vec<PricingItem>>,
    pub terms_markdown: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CatalogUpsertRequest {
    pub sku: String,
    pub name: String,
    pub category: String,
    pub description: Option<String>,
    pub unit_price: f64,
    pub billing_cycle: Option<String>,
    pub default_tax: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct SnippetUpsertRequest {
    pub title: String,
    pub category: String,
    pub body: String,
    pub locked_default: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ClientUpsertRequest {
    pub name: String,
    pub company: String,
    pub email: String,
    pub phone: Option<String>,
    pub notes: Option<String>,
}

pub fn compute_totals(
    items: &[PricingItem],
    discount_percent: f64,
    tax_percent: f64,
    deposit_percent: f64,
) -> ProposalTotals {
    let mut one_time = 0.0;
    let mut recurring = 0.0;
    for item in items {
        if !item.selected {
            continue;
        }
        let qty = item.quantity.max(1) as f64;
        let line = item.unit_price.max(0.0) * qty;
        if item.billing_cycle == "monthly" {
            recurring += line;
        } else {
            one_time += line;
        }
    }
    let subtotal = one_time + recurring;
    let discount_pct = discount_percent.clamp(0.0, 100.0);
    let tax_pct = tax_percent.clamp(0.0, 100.0);
    let deposit_pct = deposit_percent.clamp(0.0, 100.0);
    let discount_amount = round2(subtotal * (discount_pct / 100.0));
    let discounted = (subtotal - discount_amount).max(0.0);
    let tax_amount = round2(discounted * (tax_pct / 100.0));
    let grand_total = round2(discounted + tax_amount);
    let deposit_due = round2(grand_total * (deposit_pct / 100.0));
    ProposalTotals {
        one_time_subtotal: round2(one_time),
        recurring_monthly: round2(recurring),
        subtotal: round2(subtotal),
        discount_amount,
        tax_amount,
        grand_total,
        deposit_due,
    }
}

pub fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        format!("proposal-{}", &UuidShort::new())
    } else {
        trimmed
    }
}

struct UuidShort;
impl UuidShort {
    fn new() -> String {
        uuid::Uuid::new_v4().to_string()[..8].to_string()
    }
}
