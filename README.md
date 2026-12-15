# PitchSeal

[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-bibarud-pitchseal-f5ad0953/badge.svg)](https://www.tensorblock.co/mcp/servers/github-bibarud-pitchseal-f5ad0953)

Open-source, self-hosted **Interactive Web Proposals, Dynamic Pricing Tables, SHA-256 E-Signatures, Post-Sign Client Onboarding, Chapter View Analytics, and Native MCP Server** built in **Rust (`Axum 0.8`) + bundled SQLite WAL**.

A fast, zero-per-seat-fee alternative to **PandaDoc**, **Qwilr**, and **BetterProposals** that compiles into one binary and runs on your own infrastructure.

**[Try the Live Interactive Demo](https://pitchseal.pages.dev/)** | **[Live Client Proposal](https://pitchseal.pages.dev/p/nordstream-ott-suite)** | **[Agency Dashboard & Kanban](https://pitchseal.pages.dev/app/dashboard)** | **[1080p Showcase Video (MP4)](https://github.com/Bibarud/pitchseal/releases/download/v1.0.0/pitchseal-demo.mp4)**

![PitchSeal Interactive Showcase](docs/pitchseal-preview.gif)

## Highlights

- **Single Rust Binary (`Axum 0.8` + `SQLite WAL`):** Zero external database server required. Tuned with `busy_timeout`, 64 MB page cache, 256 MB memory-mapped I/O, 12 production indexes, and materialized proposal totals for sub-2ms queries at agency scale.
- **SQL-Level Search, Filter, Sort, Pagination & Bulk Ops:** True parameterized SQL pagination, sorting (`Newest`, `Oldest`, `Highest value`, `Lowest value`, `Title A-Z`), per-page sizing, URL state sync, transactional bulk actions (`POST /api/proposals/bulk`), and formula-safe CSV export (`GET /api/proposals/export`) across all directories.
- **Production Security & Reliability:** Per-IP rate limiting on public endpoints, 8 MB body cap, strict security headers (`nosniff`, `SAMEORIGIN`, `Referrer-Policy`, `Permissions-Policy`), immutable font/asset `Cache-Control`, live DB `/api/health` + Docker `HEALTHCHECK`, and graceful SQLite WAL checkpoint on shutdown.
- **Interactive Web Proposals (`/p/{slug}`):** Sticky live-total top bar, chapter sidebar navigation, selectable packages or line-item tables, optional add-on toggles, quantity steppers, multi-currency support (`USD`, `EUR`, `GBP`, `INR`, `AUD`, `CAD`), and automatic deposit calculation.
- **Tamper-Evident E-Signatures (`SHA-256`):** Draw on pointer/touch canvas or type a calligraphic signature, capture signer name, title, email, IP, User-Agent, and UTC timestamp, and seal the canonical proposal + pricing payload with a server-side Rust SHA-256 verification certificate.
- **3-Step Post-Sign Client Onboarding:** Move signed buyers directly from signature into deposit confirmation (Stripe, PayPal, Razorpay, or bank transfer), kickoff intake collection, and calendar booking.
- **Drag-and-Drop Agency Portal & Pipeline Board:** Reorder proposal chapters and pricing items via drag-and-drop or `Alt+ArrowUp`/`Alt+ArrowDown`, switch `/app/proposals` between **Table** and **Kanban Board** views, and jump anywhere with the `Ctrl+K` Command Palette.
- **Granular Chapter Analytics & Buyer Signals:** Track opens, unique sessions, reading time per chapter, pricing adjustments, and threaded Q&A comments.
- **Native Open-Source `/mcp` Server + REST API + Signed Webhooks:** Connect coding agents directly to `POST /mcp` (`list_proposals`, `create_proposal`, `get_proposal_analytics`, `list_catalog_items`) with zero paid add-ons.
- **WCAG 2.2 Accessibility & Zero CLS:** Skip links, `aria-live` announcements, full keyboard navigation, `>= 40px` touch targets, Light & Dark modes, and `CLS = 0.000` verified across desktop and mobile viewports.

## Screenshots

### Showcase Hero & Interactive Feature Bento
![PitchSeal Showcase Hero](docs/screenshots/home-hero.png)
![PitchSeal Interactive Feature Bento](docs/screenshots/home-bento.png)

### Agency Dashboard (Light & Dark Mode)
![PitchSeal Dashboard Light](docs/screenshots/dashboard-light.png)
![PitchSeal Dashboard Dark](docs/screenshots/dashboard-dark.png)

### Drag-and-Drop Kanban Board, 3-Pane Builder & Client Proposal
![PitchSeal Proposals Kanban Board](docs/screenshots/proposals-board.png)
![PitchSeal Proposal Builder](docs/screenshots/builder.png)
![PitchSeal Public Client Proposal](docs/screenshots/client-proposal.png)

## Comparison

| Capability | PitchSeal | PandaDoc | Qwilr | BetterProposals |
| :--- | :--- | :--- | :--- | :--- |
| Hosting & Ownership | Self-hosted, MIT | SaaS only | SaaS only | SaaS only |
| Pricing Tables & Tiers | Dynamic toggles, qty steppers, tiers | Paid add-on | Interactive quotes | Basic tables |
| E-Signature Verification | Server SHA-256 certificate | Included | Included | Included |
| Post-Sign Onboarding | Deposit + Intake + Booking | Separate workflow | Accept & pay | Onboarding add-on |
| Pipeline Drag-and-Drop | Table + Kanban Board | List view | List view | List view |
| Native AI Agent `/mcp` | Built-in JSON-RPC 2.0 | None / paid API | None | None |
| Per-Seat Fees | `$0` forever | Per user/month | Per user/month | Per user/month |

## Quick Start

### 1. Run Prebuilt Binary (Windows)
Download `pitchseal-v1.1.0-windows-x86_64.zip` from [Releases](https://github.com/Bibarud/pitchseal/releases/latest), unzip, and run `pitchseal.exe`.

### 2. Run with Cargo (Rust 1.86+)
```bash
git clone https://github.com/Bibarud/pitchseal.git
cd pitchseal
cargo run --release
```

### 3. Run with Docker Compose
```bash
git clone https://github.com/Bibarud/pitchseal.git
cd pitchseal
docker compose up -d
```

### 4. Open in Browser
- **Showcase:** `http://127.0.0.1:8080/`
- **Agency Portal:** `http://127.0.0.1:8080/app/dashboard`
- **Proposals Board:** `http://127.0.0.1:8080/app/proposals`
- **Proposal Builder:** `http://127.0.0.1:8080/app/proposals/prop-nordstream/edit`
- **Live Client Proposal:** `http://127.0.0.1:8080/p/nordstream-ott-suite`
- **API & MCP Playground:** `http://127.0.0.1:8080/app/developers`

## Native MCP Endpoint (`POST /mcp`)

List available tools:
```bash
curl -X POST http://127.0.0.1:8080/mcp \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}'
```

Exposed MCP tools:
- `list_proposals`: Filter proposals by status (`draft`, `sent`, `viewed`, `signed`, `expired`) or search query.
- `create_proposal`: Create a new interactive proposal draft with client details and initial amount.
- `get_proposal_analytics`: Fetch view counts, chapter reading time, comments, and signature status.
- `list_catalog_items`: Read reusable agency SKUs and pricing items.

## Environment Variables

| Variable | Default | Description |
| :--- | :--- | :--- |
| `PITCHSEAL_HOST` | `127.0.0.1` | Bind host (`0.0.0.0` in Docker) |
| `PORT` | `8080` | HTTP listen port |
| `PITCHSEAL_DB` | `./pitchseal.db` | SQLite WAL database path |
| `PITCHSEAL_WEB` | `./web` | Static frontend assets directory |

## Project Structure

- `src/main.rs`: Axum 0.8 router, compression, CORS, static serving, and unit tests
- `src/models.rs`: Proposal, pricing, signature, analytics, and API DTOs + authoritative pricing totals calculator
- `src/db.rs`: Bundled SQLite WAL migrations and starter seed data
- `src/handlers.rs`: Workspace REST API, public proposal delivery, SHA-256 signing, onboarding, analytics beacons, and signed outbound webhooks
- `src/mcp.rs`: Native JSON-RPC 2.0 MCP server
- `web/`: 13 dedicated light/dark HTML pages, custom brand mark, zero inline SVGs, and vanilla JS modules (zero frontend build step)

## License

MIT License. See [LICENSE](LICENSE).
