use crate::models::*;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::sync::Mutex;
use uuid::Uuid;

pub struct Database {
    pub conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &str) -> Result<Self, rusqlite::Error> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;
             PRAGMA cache_size = -64000;
             PRAGMA temp_store = MEMORY;
             PRAGMA mmap_size = 268435456;",
        )?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        db.seed_if_empty()?;
        db.backfill_materialized_totals()?;
        Ok(db)
    }

    pub fn checkpoint_wal(&self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
    }

    fn migrate(&self) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS workspace_settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                agency_name TEXT NOT NULL,
                agency_tagline TEXT NOT NULL,
                logo_data_url TEXT NOT NULL,
                accent_theme TEXT NOT NULL,
                custom_accent_hex TEXT NOT NULL,
                default_currency TEXT NOT NULL,
                payment_provider TEXT NOT NULL,
                payment_link TEXT NOT NULL,
                bank_details TEXT NOT NULL,
                booking_url TEXT NOT NULL,
                webhook_url TEXT NOT NULL,
                webhook_secret TEXT NOT NULL,
                api_key TEXT NOT NULL,
                custom_domain TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS clients (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                company TEXT NOT NULL,
                email TEXT NOT NULL,
                phone TEXT NOT NULL,
                notes TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS proposals (
                id TEXT PRIMARY KEY,
                slug TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                client_id TEXT,
                client_name TEXT NOT NULL,
                client_email TEXT NOT NULL,
                client_company TEXT NOT NULL,
                status TEXT NOT NULL,
                currency TEXT NOT NULL,
                accent_theme TEXT NOT NULL,
                cover_subtitle TEXT NOT NULL,
                valid_until TEXT,
                passcode TEXT,
                require_viewer_identity INTEGER NOT NULL DEFAULT 0,
                pricing_mode TEXT NOT NULL DEFAULT 'table',
                discount_percent REAL NOT NULL DEFAULT 0,
                tax_percent REAL NOT NULL DEFAULT 0,
                deposit_percent REAL NOT NULL DEFAULT 30,
                onboarding_enabled INTEGER NOT NULL DEFAULT 1,
                booking_url TEXT NOT NULL DEFAULT '',
                terms_markdown TEXT NOT NULL,
                sections_json TEXT NOT NULL,
                pricing_json TEXT NOT NULL,
                views_count INTEGER NOT NULL DEFAULT 0,
                last_viewed_at TEXT,
                grand_total REAL NOT NULL DEFAULT 0,
                deposit_due REAL NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS signatures (
                id TEXT PRIMARY KEY,
                proposal_id TEXT NOT NULL,
                signer_name TEXT NOT NULL,
                signer_title TEXT NOT NULL,
                signer_email TEXT NOT NULL,
                signature_type TEXT NOT NULL,
                signature_data TEXT NOT NULL,
                certificate_id TEXT NOT NULL,
                content_sha256 TEXT NOT NULL,
                signer_ip TEXT NOT NULL,
                user_agent TEXT NOT NULL,
                signed_at TEXT NOT NULL,
                FOREIGN KEY (proposal_id) REFERENCES proposals(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS comments (
                id TEXT PRIMARY KEY,
                proposal_id TEXT NOT NULL,
                section_id TEXT,
                author_name TEXT NOT NULL,
                author_email TEXT,
                author_role TEXT NOT NULL,
                body TEXT NOT NULL,
                created_at TEXT NOT NULL,
                FOREIGN KEY (proposal_id) REFERENCES proposals(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS onboarding_submissions (
                id TEXT PRIMARY KEY,
                proposal_id TEXT NOT NULL UNIQUE,
                billing_company TEXT NOT NULL,
                billing_email TEXT NOT NULL,
                kickoff_notes TEXT NOT NULL,
                asset_links TEXT NOT NULL,
                payment_status TEXT NOT NULL,
                submitted_at TEXT NOT NULL,
                FOREIGN KEY (proposal_id) REFERENCES proposals(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS analytics_events (
                id TEXT PRIMARY KEY,
                proposal_id TEXT NOT NULL,
                session_id TEXT NOT NULL,
                viewer_name TEXT NOT NULL,
                viewer_email TEXT NOT NULL,
                event_type TEXT NOT NULL,
                section_id TEXT,
                section_title TEXT,
                duration_seconds INTEGER NOT NULL DEFAULT 0,
                metadata TEXT NOT NULL,
                ip_address TEXT NOT NULL,
                created_at TEXT NOT NULL,
                FOREIGN KEY (proposal_id) REFERENCES proposals(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS templates (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                category TEXT NOT NULL,
                description TEXT NOT NULL,
                accent_theme TEXT NOT NULL,
                currency TEXT NOT NULL,
                pricing_mode TEXT NOT NULL,
                sections_json TEXT NOT NULL,
                pricing_json TEXT NOT NULL,
                terms_markdown TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS catalog_items (
                id TEXT PRIMARY KEY,
                sku TEXT NOT NULL,
                name TEXT NOT NULL,
                category TEXT NOT NULL,
                description TEXT NOT NULL,
                unit_price REAL NOT NULL,
                billing_cycle TEXT NOT NULL,
                default_tax REAL NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS snippets (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                category TEXT NOT NULL,
                body TEXT NOT NULL,
                locked_default INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );",
        )?;

        let _ = conn.execute("ALTER TABLE proposals ADD COLUMN grand_total REAL NOT NULL DEFAULT 0", []);
        let _ = conn.execute("ALTER TABLE proposals ADD COLUMN deposit_due REAL NOT NULL DEFAULT 0", []);

        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_proposals_status_updated ON proposals(status, updated_at DESC);
             CREATE INDEX IF NOT EXISTS idx_proposals_updated ON proposals(updated_at DESC);
             CREATE INDEX IF NOT EXISTS idx_proposals_grand_total ON proposals(grand_total DESC);
             CREATE INDEX IF NOT EXISTS idx_proposals_client_id ON proposals(client_id);
             CREATE INDEX IF NOT EXISTS idx_analytics_proposal_created ON analytics_events(proposal_id, created_at DESC);
             CREATE INDEX IF NOT EXISTS idx_analytics_event_type ON analytics_events(event_type, created_at DESC);
             CREATE INDEX IF NOT EXISTS idx_comments_proposal ON comments(proposal_id, created_at ASC);
             CREATE INDEX IF NOT EXISTS idx_signatures_proposal ON signatures(proposal_id, signed_at DESC);
             CREATE INDEX IF NOT EXISTS idx_catalog_category_name ON catalog_items(category, name);
             CREATE INDEX IF NOT EXISTS idx_snippets_category_title ON snippets(category, title);
             CREATE INDEX IF NOT EXISTS idx_templates_category_name ON templates(category, name);
             CREATE INDEX IF NOT EXISTS idx_clients_company_name ON clients(company, name);",
        )?;
        Ok(())
    }

    fn backfill_materialized_totals(&self) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, pricing_json, discount_percent, tax_percent, deposit_percent
             FROM proposals
             WHERE grand_total = 0 AND pricing_json != '[]'",
        )?;
        let updates: Vec<(String, f64, f64)> = stmt
            .query_map([], |r| {
                let id: String = r.get(0)?;
                let pricing_json: String = r.get(1)?;
                let items: Vec<PricingItem> = serde_json::from_str(&pricing_json).unwrap_or_default();
                let totals = compute_totals(&items, r.get(2)?, r.get(3)?, r.get(4)?);
                Ok((id, totals.grand_total, totals.deposit_due))
            })?
            .filter_map(|x| x.ok())
            .collect();
        drop(stmt);
        for (id, grand_total, deposit_due) in updates {
            conn.execute(
                "UPDATE proposals SET grand_total = ?1, deposit_due = ?2 WHERE id = ?3",
                params![grand_total, deposit_due, id],
            )?;
        }
        Ok(())
    }

    fn seed_if_empty(&self) -> Result<(), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let has_settings: i64 = conn.query_row(
            "SELECT COUNT(*) FROM workspace_settings",
            [],
            |r| r.get(0),
        )?;
        let now = Utc::now().to_rfc3339();
        if has_settings == 0 {
            let api_key = format!("ps_live_{}", &Uuid::new_v4().to_string().replace('-', "")[..24]);
            let wh_secret = format!("whsec_{}", &Uuid::new_v4().to_string().replace('-', "")[..24]);
            conn.execute(
                "INSERT INTO workspace_settings (
                    id, agency_name, agency_tagline, logo_data_url, accent_theme, custom_accent_hex,
                    default_currency, payment_provider, payment_link, bank_details, booking_url,
                    webhook_url, webhook_secret, api_key, custom_domain
                ) VALUES (1, ?1, ?2, '', 'emerald', '#0F766E', 'USD', 'stripe', ?3, ?4, ?5, '', ?6, ?7, 'proposals.northstarstudio.io')",
                params![
                    "Northstar Digital Studio",
                    "Product engineering, brand systems, and self-hosted software delivery.",
                    "https://checkout.stripe.com/c/pay/pitchseal-demo",
                    "Bank: Mercury Business Checking\nRouting: 021000021\nAccount: 9800441122\nReference: Proposal Number",
                    "https://cal.com/northstar-studio/kickoff",
                    wh_secret,
                    api_key
                ],
            )?;
        }

        let prop_count: i64 = conn.query_row("SELECT COUNT(*) FROM proposals", [], |r| r.get(0))?;
        if prop_count > 0 {
            return Ok(());
        }

        let c1 = "cli-nordstream";
        let c2 = "cli-harbor";
        let c3 = "cli-kestrel";
        conn.execute(
            "INSERT INTO clients (id, name, company, email, phone, notes, created_at) VALUES
             (?1, 'Henrik Lindqvist', 'NordStream Hospitality Group', 'henrik@nordstream.example', '+46 8 555 0142', 'Multi-property hotel technology rollout across 14 Nordic properties.', ?4),
             (?2, 'Maya Patel', 'Harbor Health Systems', 'maya@harborhealth.example', '+1 415 555 0198', 'Quarterly web platform modernization and design system partner.', ?4),
             (?3, 'David Okafor', 'Kestrel Logistics', 'david@kestrellogistics.example', '+44 20 7946 0821', 'B2B fleet portal redesign and automated billing pipeline.', ?4)",
            params![c1, c2, c3, now],
        )?;

        let catalog_seed = vec![
            ("cat-1", "ENG-APP-01", "Core Platform Architecture & Rust API", "Engineering", "Production Axum API, SQLite/PostgreSQL schema, authentication, and automated CI pipeline.", 4800.0, "one_time", 0.0),
            ("cat-2", "DES-SYS-02", "Scandinavian Design System & Responsive UI", "Design", "Complete multi-page light and dark surface interface, accessible custom components, and mobile optimization.", 2900.0, "one_time", 0.0),
            ("cat-3", "OPS-SLA-03", "Managed Hosting, Backups & Priority SLA", "Retainer", "24/7 uptime checks, automated encrypted backups, security patches, and 4-hour response SLA.", 650.0, "monthly", 0.0),
            ("cat-4", "QA-PERF-04", "Playwright End-to-End Test Suite & CWV Audit", "Quality", "Automated desktop and mobile regression suite with zero-CLS performance verification.", 1200.0, "one_time", 0.0),
            ("cat-5", "TRN-ONB-05", "Team Handover Workshop & Documentation", "Advisory", "Live 90-minute architecture walkthrough plus deployment runbooks for internal engineers.", 750.0, "one_time", 0.0),
        ];
        for (id, sku, name, cat, desc, price, cycle, tax) in catalog_seed {
            conn.execute(
                "INSERT INTO catalog_items (id, sku, name, category, description, unit_price, billing_cycle, default_tax, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![id, sku, name, cat, desc, price, cycle, tax, now],
            )?;
        }

        let snippets_seed = vec![
            ("snp-1", "Standard 14-Day Launch Guarantee", "Guarantee", "Every milestone is delivered to a live staging URL with full test coverage. If any agreed acceptance criterion is missed at handover, we remediate it at zero additional charge within 5 business days.", 0),
            ("snp-2", "Intellectual Property & Source Ownership", "Legal", "Upon receipt of final milestone payment, 100% of custom source code, build scripts, and design assets transfer directly to the Client with zero recurring software royalties.", 1),
            ("snp-3", "Case Study: 42% Faster Checkout Conversion", "Case Study", "For Meridian Commerce, we rebuilt a legacy multi-step checkout into a single-page interactive flow backed by Rust. Page load dropped from 2.8s to 190ms and signed orders rose 42% in 60 days.", 0),
        ];
        for (id, title, cat, body, locked) in snippets_seed {
            conn.execute(
                "INSERT INTO snippets (id, title, category, body, locked_default, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, title, cat, body, locked, now],
            )?;
        }

        let p1_sections = vec![
            Section {
                id: "sec-overview".into(),
                title: "Executive Summary".into(),
                kind: "narrative".into(),
                body: "NordStream Hospitality Group is replacing legacy per-room television licensing across 14 properties with a unified, self-hosted software stack. Northstar Digital Studio will deliver branded client builds, a single-binary backend portal, and automated device provisioning in 14 days with zero recurring per-room software royalties.".into(),
                locked: false,
                position: 0,
            },
            Section {
                id: "sec-scope".into(),
                title: "Scope & Deliverables".into(),
                kind: "scope".into(),
                body: "- Complete white-label client builds configured to NordStream brand guidelines\n- Self-hosted Admin, Property Manager, and Guest Device Activation portal\n- Hardware MAC/DUID binding with encrypted 4-endpoint automatic failover\n- Automated Playwright verification across desktop, mobile, and living-room viewports\n- Full commercial source code transfer and Docker Compose deployment runbook".into(),
                locked: false,
                position: 1,
            },
            Section {
                id: "sec-timeline".into(),
                title: "Delivery Timeline".into(),
                kind: "timeline".into(),
                body: "Day 1 to Day 2: Brand asset configuration, domain TLS provisioning, and staging portal launch.\nDay 3 to Day 7: Client builds compiled, hardware playback tested, and catalog sync benchmarked.\nDay 8 to Day 12: Multi-property staff training, failover drills, and security sign-off.\nDay 13 to Day 14: Production cutover, source repository handover, and post-launch monitoring.".into(),
                locked: false,
                position: 2,
            },
            Section {
                id: "sec-case".into(),
                title: "Proven Results".into(),
                kind: "case_study".into(),
                body: "Recent multi-site deployment replaced $7/room/month legacy software across 280 rooms. Total 36-month software spend dropped from $70,560 to under $6,000 including VPS hosting, paying back the full project investment in 11 weeks.".into(),
                locked: false,
                position: 3,
            },
        ];

        let p1_pricing = vec![
            PricingItem {
                id: "pi-1".into(),
                name: "Complete Multi-Platform Suite + Self-Hosted Portal".into(),
                description: "Full commercial source code, branded builds, and Docker Compose portal deployment.".into(),
                unit_price: 5400.0,
                quantity: 1,
                billing_cycle: "one_time".into(),
                optional: false,
                selected: true,
                editable_qty: false,
                tier_group: None,
                sku: Some("ENG-APP-01".into()),
            },
            PricingItem {
                id: "pi-2".into(),
                name: "Property PMS Integration & Guest Welcome Screen".into(),
                description: "Custom welcome screen displaying guest name, Wi-Fi QR, and checkout info.".into(),
                unit_price: 1450.0,
                quantity: 1,
                billing_cycle: "one_time".into(),
                optional: true,
                selected: true,
                editable_qty: false,
                tier_group: None,
                sku: Some("DES-SYS-02".into()),
            },
            PricingItem {
                id: "pi-3".into(),
                name: "Additional Hotel Property Onboarding Packs".into(),
                description: "Per-property DNS provisioning, staff accounts, and QA sign-off.".into(),
                unit_price: 250.0,
                quantity: 4,
                billing_cycle: "one_time".into(),
                optional: true,
                selected: false,
                editable_qty: true,
                tier_group: None,
                sku: Some("TRN-ONB-05".into()),
            },
            PricingItem {
                id: "pi-4".into(),
                name: "Managed Monitoring & Priority SLA".into(),
                description: "Optional monthly uptime monitoring, security updates, and 4-hour engineering SLA.".into(),
                unit_price: 490.0,
                quantity: 1,
                billing_cycle: "monthly".into(),
                optional: true,
                selected: false,
                editable_qty: false,
                tier_group: None,
                sku: Some("OPS-SLA-03".into()),
            },
        ];

        let default_terms = "1. Scope & Ownership: Upon final payment, Client receives full commercial rights and source code ownership for all custom deliverables outlined above.\n2. Deposit & Schedule: A 30% kickoff deposit initiates work immediately. The remaining 70% balance is due upon staging acceptance prior to production handover.\n3. Confidentiality: Both parties agree to protect confidential credentials, pricing, and technical architecture disclosed during this engagement.\n4. Electronic Execution: By signing below, the signatory confirms authority to bind Client to this Statement of Work under applicable electronic signature laws (ESIGN / eIDAS).";

        conn.execute(
            "INSERT INTO proposals (
                id, slug, title, client_id, client_name, client_email, client_company,
                status, currency, accent_theme, cover_subtitle, valid_until, passcode,
                require_viewer_identity, pricing_mode, discount_percent, tax_percent, deposit_percent,
                onboarding_enabled, booking_url, terms_markdown, sections_json, pricing_json,
                views_count, last_viewed_at, created_at, updated_at
            ) VALUES (
                'prop-nordstream', 'nordstream-ott-suite', 'NordStream Hospitality Multi-Platform Suite',
                ?1, 'Henrik Lindqvist', 'henrik@nordstream.example', 'NordStream Hospitality Group',
                'viewed', 'USD', 'emerald',
                'Prepared exclusively for NordStream Hospitality Group. Review deliverables, customize optional add-ons, and sign online.',
                '2026-12-28', NULL, 0, 'table', 0.0, 0.0, 30.0, 1,
                'https://cal.com/northstar-studio/kickoff', ?2, ?3, ?4, 7, ?5, ?5, ?5
            )",
            params![
                c1,
                default_terms,
                serde_json::to_string(&p1_sections).unwrap(),
                serde_json::to_string(&p1_pricing).unwrap(),
                now
            ],
        )?;

        let p2_sections = vec![
            Section {
                id: "sec-h-1".into(),
                title: "Design System Modernization".into(),
                kind: "narrative".into(),
                body: "Rebuild Harbor Health's patient intake and clinician dashboard into an accessible, zero-CLS Scandinavian interface with complete light/dark support and WCAG AA contrast.".into(),
                locked: false,
                position: 0,
            },
            Section {
                id: "sec-h-2".into(),
                title: "Deliverables & QA".into(),
                kind: "scope".into(),
                body: "- 18 responsive web pages with custom controls and zero layout shift\n- Rust Axum API integration with audit logging\n- Full Playwright visual regression suite".into(),
                locked: false,
                position: 1,
            },
        ];
        let p2_pricing = vec![
            PricingItem {
                id: "pi-h-1".into(),
                name: "Design System & Frontend Rebuild".into(),
                description: "18 pages, light/dark tonal architecture, accessible custom controls.".into(),
                unit_price: 8400.0,
                quantity: 1,
                billing_cycle: "one_time".into(),
                optional: false,
                selected: true,
                editable_qty: false,
                tier_group: None,
                sku: Some("DES-SYS-02".into()),
            },
            PricingItem {
                id: "pi-h-2".into(),
                name: "Playwright Automated QA Suite".into(),
                description: "Desktop + mobile CI checks across all patient workflows.".into(),
                unit_price: 1600.0,
                quantity: 1,
                billing_cycle: "one_time".into(),
                optional: true,
                selected: true,
                editable_qty: false,
                tier_group: None,
                sku: Some("QA-PERF-04".into()),
            },
        ];

        conn.execute(
            "INSERT INTO proposals (
                id, slug, title, client_id, client_name, client_email, client_company,
                status, currency, accent_theme, cover_subtitle, valid_until, passcode,
                require_viewer_identity, pricing_mode, discount_percent, tax_percent, deposit_percent,
                onboarding_enabled, booking_url, terms_markdown, sections_json, pricing_json,
                views_count, last_viewed_at, created_at, updated_at
            ) VALUES (
                'prop-harbor', 'harbor-health-design-system', 'Harbor Health Portal & Design System',
                ?1, 'Maya Patel', 'maya@harborhealth.example', 'Harbor Health Systems',
                'signed', 'USD', 'indigo',
                'Signed production engagement covering design system architecture and Playwright QA.',
                '2026-12-20', NULL, 0, 'table', 5.0, 0.0, 30.0, 1,
                'https://cal.com/northstar-studio/kickoff', ?2, ?3, ?4, 11, ?5, ?5, ?5
            )",
            params![
                c2,
                default_terms,
                serde_json::to_string(&p2_sections).unwrap(),
                serde_json::to_string(&p2_pricing).unwrap(),
                now
            ],
        )?;

        conn.execute(
            "INSERT INTO signatures (
                id, proposal_id, signer_name, signer_title, signer_email,
                signature_type, signature_data, certificate_id, content_sha256,
                signer_ip, user_agent, signed_at
            ) VALUES (
                'sig-harbor-1', 'prop-harbor', 'Maya Patel', 'VP of Product', 'maya@harborhealth.example',
                'typed', 'Maya Patel', 'PS-CERT-2026-8841F2',
                '9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08',
                '198.51.100.42', 'Mozilla/5.0 (Macintosh; Intel Mac OS X)', ?1
            )",
            params![now],
        )?;

        let p3_sections = vec![Section {
            id: "sec-k-1".into(),
            title: "Fleet Dispatch Portal Scope".into(),
            kind: "narrative".into(),
            body: "Replace spreadsheet dispatch tracking with a real-time Rust portal supporting driver checklists, invoice generation, and automated customer notifications.".into(),
            locked: false,
            position: 0,
        }];
        let p3_pricing = vec![PricingItem {
            id: "pi-k-1".into(),
            name: "Fleet Dispatch MVP (Rust + SQLite)".into(),
            description: "Driver portal, dispatch board, and automated PDF billing.".into(),
            unit_price: 6200.0,
            quantity: 1,
            billing_cycle: "one_time".into(),
            optional: false,
            selected: true,
            editable_qty: false,
            tier_group: None,
            sku: Some("ENG-APP-01".into()),
        }];

        conn.execute(
            "INSERT INTO proposals (
                id, slug, title, client_id, client_name, client_email, client_company,
                status, currency, accent_theme, cover_subtitle, valid_until, passcode,
                require_viewer_identity, pricing_mode, discount_percent, tax_percent, deposit_percent,
                onboarding_enabled, booking_url, terms_markdown, sections_json, pricing_json,
                views_count, last_viewed_at, created_at, updated_at
            ) VALUES (
                'prop-kestrel', 'kestrel-fleet-portal', 'Kestrel Logistics Fleet Portal SOW',
                ?1, 'David Okafor', 'david@kestrellogistics.example', 'Kestrel Logistics',
                'sent', 'GBP', 'amber',
                'Proposal for Kestrel Logistics dispatch modernization.',
                '2026-12-10', NULL, 0, 'table', 0.0, 0.0, 30.0, 1,
                'https://cal.com/northstar-studio/kickoff', ?2, ?3, ?4, 2, ?5, ?5, ?5
            )",
            params![
                c3,
                default_terms,
                serde_json::to_string(&p3_sections).unwrap(),
                serde_json::to_string(&p3_pricing).unwrap(),
                now
            ],
        )?;

        conn.execute(
            "INSERT INTO comments (id, proposal_id, section_id, author_name, author_email, author_role, body, created_at)
             VALUES ('cmt-1', 'prop-nordstream', 'sec-timeline', 'Henrik Lindqvist', 'henrik@nordstream.example', 'client', 'Can we prioritize the Stockholm flagship property during Day 3 staging so our GM can review early?', ?1)",
            params![now],
        )?;

        let events_seed = vec![
            ("evt-1", "prop-nordstream", "sess-henrik-1", "Henrik Lindqvist", "henrik@nordstream.example", "open", Some("sec-overview"), Some("Executive Summary"), 48, "{}"),
            ("evt-2", "prop-nordstream", "sess-henrik-1", "Henrik Lindqvist", "henrik@nordstream.example", "section_time", Some("sec-scope"), Some("Scope & Deliverables"), 92, "{}"),
            ("evt-3", "prop-nordstream", "sess-henrik-1", "Henrik Lindqvist", "henrik@nordstream.example", "section_time", Some("pricing"), Some("Investment & Pricing"), 134, "{}"),
            ("evt-4", "prop-nordstream", "sess-henrik-1", "Henrik Lindqvist", "henrik@nordstream.example", "pricing_change", Some("pricing"), Some("Investment & Pricing"), 12, "{\"toggled\":\"Property PMS Integration\"}"),
            ("evt-5", "prop-harbor", "sess-maya-1", "Maya Patel", "maya@harborhealth.example", "signed", Some("sign"), Some("Terms & Signature"), 65, "{\"certificate\":\"PS-CERT-2026-8841F2\"}"),
        ];
        for (id, pid, sid, vn, ve, et, sec_id, sec_t, dur, meta) in events_seed {
            conn.execute(
                "INSERT INTO analytics_events (id, proposal_id, session_id, viewer_name, viewer_email, event_type, section_id, section_title, duration_seconds, metadata, ip_address, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, '203.0.113.19', ?11)",
                params![id, pid, sid, vn, ve, et, sec_id, sec_t, dur, meta, now],
            )?;
        }

        let templates_seed = vec![
            (
                "tpl-saas-mvp",
                "Full-Stack SaaS & Web Application Proposal",
                "Software & Engineering",
                "Complete scope, milestone schedule, selectable build tiers, IP transfer terms, and kickoff deposit flow.",
                "emerald",
                "USD",
                "table",
                &p1_sections,
                &p1_pricing,
            ),
            (
                "tpl-design-retainer",
                "Design System & Product Retainer",
                "Design & Agency",
                "Ideal for agencies pitching UI architecture, component libraries, and optional monthly design retainers.",
                "indigo",
                "USD",
                "cards",
                &p2_sections,
                &p2_pricing,
            ),
            (
                "tpl-consulting-sow",
                "Advisory & Architecture Statement of Work",
                "Consulting",
                "Clean executive brief, deliverables list, fixed-fee pricing, and instant e-signature certificate.",
                "amber",
                "GBP",
                "table",
                &p3_sections,
                &p3_pricing,
            ),
        ];
        for (id, name, cat, desc, accent, curr, pmode, secs, pitems) in templates_seed {
            conn.execute(
                "INSERT INTO templates (id, name, category, description, accent_theme, currency, pricing_mode, sections_json, pricing_json, terms_markdown, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    id,
                    name,
                    cat,
                    desc,
                    accent,
                    curr,
                    pmode,
                    serde_json::to_string(secs).unwrap(),
                    serde_json::to_string(pitems).unwrap(),
                    default_terms,
                    now
                ],
            )?;
        }

        Ok(())
    }

    pub fn get_settings(&self) -> Result<WorkspaceSettings, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT agency_name, agency_tagline, logo_data_url, accent_theme, custom_accent_hex,
                    default_currency, payment_provider, payment_link, bank_details, booking_url,
                    webhook_url, webhook_secret, api_key, custom_domain
             FROM workspace_settings WHERE id = 1",
            [],
            |r| {
                Ok(WorkspaceSettings {
                    agency_name: r.get(0)?,
                    agency_tagline: r.get(1)?,
                    logo_data_url: r.get(2)?,
                    accent_theme: r.get(3)?,
                    custom_accent_hex: r.get(4)?,
                    default_currency: r.get(5)?,
                    payment_provider: r.get(6)?,
                    payment_link: r.get(7)?,
                    bank_details: r.get(8)?,
                    booking_url: r.get(9)?,
                    webhook_url: r.get(10)?,
                    webhook_secret: r.get(11)?,
                    api_key: r.get(12)?,
                    custom_domain: r.get(13)?,
                })
            },
        )
    }

    pub fn get_proposal_by_id(&self, id: &str) -> Result<Option<ProposalDetail>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        self.load_proposal_where(&conn, "id = ?1", id)
    }

    pub fn get_proposal_by_slug(&self, slug: &str) -> Result<Option<ProposalDetail>, rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        self.load_proposal_where(&conn, "slug = ?1", slug)
    }

    fn load_proposal_where(
        &self,
        conn: &Connection,
        where_clause: &str,
        param: &str,
    ) -> Result<Option<ProposalDetail>, rusqlite::Error> {
        let sql = format!(
            "SELECT id, slug, title, client_id, client_name, client_email, client_company,
                    status, currency, accent_theme, cover_subtitle, valid_until, passcode,
                    require_viewer_identity, pricing_mode, discount_percent, tax_percent, deposit_percent,
                    onboarding_enabled, booking_url, terms_markdown, sections_json, pricing_json,
                    views_count, last_viewed_at, created_at, updated_at
             FROM proposals WHERE {}",
            where_clause
        );
        let row = conn
            .query_row(&sql, params![param], |r| {
                let sections_json: String = r.get(21)?;
                let pricing_json: String = r.get(22)?;
                let sections: Vec<Section> = serde_json::from_str(&sections_json).unwrap_or_default();
                let pricing_items: Vec<PricingItem> = serde_json::from_str(&pricing_json).unwrap_or_default();
                let discount_percent: f64 = r.get(15)?;
                let tax_percent: f64 = r.get(16)?;
                let deposit_percent: f64 = r.get(17)?;
                let totals = compute_totals(&pricing_items, discount_percent, tax_percent, deposit_percent);
                Ok(ProposalDetail {
                    id: r.get(0)?,
                    slug: r.get(1)?,
                    title: r.get(2)?,
                    client_id: r.get(3)?,
                    client_name: r.get(4)?,
                    client_email: r.get(5)?,
                    client_company: r.get(6)?,
                    status: r.get(7)?,
                    currency: r.get(8)?,
                    accent_theme: r.get(9)?,
                    cover_subtitle: r.get(10)?,
                    valid_until: r.get(11)?,
                    passcode: r.get(12)?,
                    require_viewer_identity: r.get::<_, i64>(13)? != 0,
                    pricing_mode: r.get(14)?,
                    discount_percent,
                    tax_percent,
                    deposit_percent,
                    onboarding_enabled: r.get::<_, i64>(18)? != 0,
                    booking_url: r.get(19)?,
                    terms_markdown: r.get(20)?,
                    sections,
                    pricing_items,
                    totals,
                    signatures: vec![],
                    comments: vec![],
                    onboarding_submission: None,
                    views_count: r.get(23)?,
                    last_viewed_at: r.get(24)?,
                    created_at: r.get(25)?,
                    updated_at: r.get(26)?,
                })
            })
            .optional()?;

        let mut detail = match row {
            Some(d) => d,
            None => return Ok(None),
        };

        let mut s_stmt = conn.prepare(
            "SELECT id, proposal_id, signer_name, signer_title, signer_email, signature_type,
                    signature_data, certificate_id, content_sha256, signer_ip, user_agent, signed_at
             FROM signatures WHERE proposal_id = ?1 ORDER BY signed_at ASC",
        )?;
        detail.signatures = s_stmt
            .query_map(params![detail.id], |r| {
                Ok(SignatureRecord {
                    id: r.get(0)?,
                    proposal_id: r.get(1)?,
                    signer_name: r.get(2)?,
                    signer_title: r.get(3)?,
                    signer_email: r.get(4)?,
                    signature_type: r.get(5)?,
                    signature_data: r.get(6)?,
                    certificate_id: r.get(7)?,
                    content_sha256: r.get(8)?,
                    signer_ip: r.get(9)?,
                    user_agent: r.get(10)?,
                    signed_at: r.get(11)?,
                })
            })?
            .filter_map(|x| x.ok())
            .collect();

        let mut c_stmt = conn.prepare(
            "SELECT id, proposal_id, section_id, author_name, author_email, author_role, body, created_at
             FROM comments WHERE proposal_id = ?1 ORDER BY created_at ASC",
        )?;
        detail.comments = c_stmt
            .query_map(params![detail.id], |r| {
                Ok(CommentRecord {
                    id: r.get(0)?,
                    proposal_id: r.get(1)?,
                    section_id: r.get(2)?,
                    author_name: r.get(3)?,
                    author_email: r.get(4)?,
                    author_role: r.get(5)?,
                    body: r.get(6)?,
                    created_at: r.get(7)?,
                })
            })?
            .filter_map(|x| x.ok())
            .collect();

        detail.onboarding_submission = conn
            .query_row(
                "SELECT id, proposal_id, billing_company, billing_email, kickoff_notes, asset_links, payment_status, submitted_at
                 FROM onboarding_submissions WHERE proposal_id = ?1",
                params![detail.id],
                |r| {
                    Ok(OnboardingSubmission {
                        id: r.get(0)?,
                        proposal_id: r.get(1)?,
                        billing_company: r.get(2)?,
                        billing_email: r.get(3)?,
                        kickoff_notes: r.get(4)?,
                        asset_links: r.get(5)?,
                        payment_status: r.get(6)?,
                        submitted_at: r.get(7)?,
                    })
                },
            )
            .optional()?;

        Ok(Some(detail))
    }

    pub fn query_proposals_paginated(
        &self,
        status_filter: Option<&str>,
        query: Option<&str>,
        sort: Option<&str>,
        page: usize,
        per_page: usize,
    ) -> Result<(Vec<ProposalSummary>, usize), rusqlite::Error> {
        let conn = self.conn.lock().unwrap();
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let st_filter = status_filter
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty() && s != "all");
        let q_like = query
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{}%", s));

        let mut clauses: Vec<String> = Vec::new();
        let mut bind_values: Vec<rusqlite::types::Value> = Vec::new();

        if let Some(ref st) = st_filter {
            if st == "overdue" {
                clauses.push(format!(
                    "status NOT IN ('signed', 'draft') AND valid_until IS NOT NULL AND valid_until != '' AND valid_until < ?{}",
                    bind_values.len() + 1
                ));
                bind_values.push(rusqlite::types::Value::Text(today.clone()));
            } else {
                clauses.push(format!("LOWER(status) = ?{}", bind_values.len() + 1));
                bind_values.push(rusqlite::types::Value::Text(st.clone()));
            }
        }

        if let Some(ref ql) = q_like {
            let idx = bind_values.len() + 1;
            clauses.push(format!(
                "(LOWER(title) LIKE ?{0} OR LOWER(client_name) LIKE ?{0} OR LOWER(client_company) LIKE ?{0} OR LOWER(client_email) LIKE ?{0} OR LOWER(slug) LIKE ?{0})",
                idx
            ));
            bind_values.push(rusqlite::types::Value::Text(ql.clone()));
        }

        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };

        let order_sql = match sort.unwrap_or("updated_desc") {
            "updated_asc" => "ORDER BY updated_at ASC",
            "value_desc" => "ORDER BY grand_total DESC, updated_at DESC",
            "value_asc" => "ORDER BY grand_total ASC, updated_at DESC",
            "title_asc" => "ORDER BY LOWER(title) ASC, updated_at DESC",
            _ => "ORDER BY updated_at DESC",
        };

        let count_sql = format!("SELECT COUNT(*) FROM proposals {}", where_sql);
        let total_i64: i64 = conn.query_row(
            &count_sql,
            rusqlite::params_from_iter(bind_values.iter()),
            |r| r.get(0),
        )?;
        let total = total_i64.max(0) as usize;

        let offset = (page.max(1) - 1) * per_page;
        let limit_idx = bind_values.len() + 1;
        let offset_idx = bind_values.len() + 2;
        let mut page_binds = bind_values;
        page_binds.push(rusqlite::types::Value::Integer(per_page as i64));
        page_binds.push(rusqlite::types::Value::Integer(offset as i64));

        let data_sql = format!(
            "SELECT id, slug, title, client_id, client_name, client_email, client_company,
                    status, currency, accent_theme, valid_until, views_count, last_viewed_at,
                    grand_total, deposit_due, created_at, updated_at
             FROM proposals {} {} LIMIT ?{} OFFSET ?{}",
            where_sql, order_sql, limit_idx, offset_idx
        );
        let mut stmt = conn.prepare(&data_sql)?;
        let items = stmt
            .query_map(rusqlite::params_from_iter(page_binds.iter()), |r| {
                let status: String = r.get(7)?;
                let valid_until: Option<String> = r.get(10)?;
                let overdue = status != "signed"
                    && status != "draft"
                    && valid_until
                        .as_deref()
                        .map(|d| !d.is_empty() && d < today.as_str())
                        .unwrap_or(false);
                Ok(ProposalSummary {
                    id: r.get(0)?,
                    slug: r.get(1)?,
                    title: r.get(2)?,
                    client_id: r.get(3)?,
                    client_name: r.get(4)?,
                    client_email: r.get(5)?,
                    client_company: r.get(6)?,
                    status,
                    currency: r.get(8)?,
                    accent_theme: r.get(9)?,
                    valid_until,
                    views_count: r.get(11)?,
                    last_viewed_at: r.get(12)?,
                    grand_total: r.get(13)?,
                    deposit_due: r.get(14)?,
                    overdue,
                    created_at: r.get(15)?,
                    updated_at: r.get(16)?,
                })
            })?
            .filter_map(|x| x.ok())
            .collect();

        Ok((items, total))
    }

    pub fn list_proposal_summaries(
        &self,
        status_filter: Option<&str>,
        query: Option<&str>,
    ) -> Result<Vec<ProposalSummary>, rusqlite::Error> {
        let (items, _) = self.query_proposals_paginated(status_filter, query, Some("updated_desc"), 1, 10000)?;
        Ok(items)
    }
}
