# Note

[![CI & Deploy](https://github.com/syahrularifuddin/note/actions/workflows/deploy.yml/badge.svg)](https://github.com/syahrularifuddin/note/actions/workflows/deploy.yml)
[![Rust](https://img.shields.io/badge/Rust-stable-DEA584?logo=rust&logoColor=black)](https://www.rust-lang.org)
[![Bun](https://img.shields.io/badge/Bun-runtime%20%26%20package%20manager-000000?logo=bun&logoColor=white)](https://bun.sh)
[![SvelteKit](https://img.shields.io/badge/SvelteKit-Svelte%205-FF3E00?logo=svelte&logoColor=white)](https://svelte.dev)
[![Docker](https://img.shields.io/badge/Docker-GHCR-2496ED?logo=docker&logoColor=white)](https://ghcr.io/syahrularifuddin/note)
[![Live](https://img.shields.io/badge/live-note.halosyahrul.com-1456F0?logo=googlechrome&logoColor=white)](https://note.halosyahrul.com)

A self-hosted, private notebook that feels like Notion: a block-based editor
with slash commands, Markdown shortcuts, a block gutter, nested pages, search
and a trash. It runs at **https://note.halosyahrul.com** on the same VPS as
halosyahrul.com, behind that stack's Caddy.

**Live:** https://note.halosyahrul.com · **Stack:** Rust (axum, SQLite) · SvelteKit 5 + Tiptap · Bun · Docker/GHCR

```
note/
├── backend/    Rust (axum + SQLite) API, sessions, search, uploads
├── frontend/   SvelteKit 5 SPA, Tiptap editor, Tailwind v4 + daisyUI
├── deploy/     compose.yaml and .env.example for the VPS
├── .github/    CI (PR + reusable) and deploy (main) workflows
└── compose.yaml  local production containers, built from source
```

## How it works

- **The editor** is Tiptap/ProseMirror (`@tiptap/core`, no framework wrapper)
  driven directly from one Svelte component. The editor instance is deliberately
  kept outside Svelte state.
- **A page body is one JSON document**, not a row per block. The backend stores
  it verbatim apart from two safety passes: link/image URLs are restricted to
  `http`, `https`, `mailto` (and local upload paths), and `content_text` is
  derived from the document for search.
- **Markdown pages** are a second page kind, stored as
  `{"type":"markdown","text":"..."}` in the same `content` column, with the
  kind in its own `kind` column. They open in a plain-text editor with Write / Split / Preview
  modes, a formatting toolbar and shortcuts, list continuation on Enter, an
  outline, image upload by paste or drop, `.md` import (sidebar or editor) and
  export as `.md` or standalone `.html`. The text is stored verbatim; the
  renderer (`frontend/src/lib/markdown/render.ts`, `marked` + `lowlight`) is the
  trust boundary: raw HTML is shown as text and link/image schemes are filtered
  the same way as in Tiptap documents. `/guide/markdown` is the syntax
  reference.
- **Saving** happens ~800 ms after the last change, plus on blur, tab hide,
  navigation and unload. `PATCH` carries the last seen `version`; a mismatch is
  a `409` and the UI offers "reload" or "overwrite" without discarding what you
  typed. Failed saves retry with backoff and keep a localStorage draft, which is
  offered back on the next visit. Losing typed text is treated as the worst
  possible bug.
- **Auth** is one password for the owner. The server refuses to start without
  `NOTE_PASSWORD_HASH` (argon2id). Google sign-in is optional on top: the
  backend runs the OAuth code flow itself and admits any verified Google
  account.
- **Accounts** each have their own notebook: workspaces, pages, trash, search
  and uploads are scoped to the signed-in user, and another account's page is
  a plain `404`. The password opens the owner's notebook; every Google
  account starts with an empty one of its own. There is no sharing between
  accounts. Sessions are random tokens stored hashed in
  SQLite, sent as `HttpOnly`, `Secure`, `SameSite=Strict` cookies. Login attempts
  are rate limited and mutating requests check `Origin`.
- **Search** uses FTS5 over the title and the derived plain text, with snippets
  and bm25 ranking. Trashed pages are excluded.
- **Uploads** are checked by content (PNG, JPEG, GIF, WebP), capped at 10 MB,
  stored on disk next to the database and served only to a session with
  `X-Content-Type-Options: nosniff`. SVG is refused.
- **Positions** are fixed-width base36 sort keys, so reordering a page writes one
  row. The rare "no key left between neighbours" case resequences the siblings.
- **The web app** is a static SPA (`adapter-static` fallback) served by a tiny
  `Bun.serve` script. There is no Node/npm anywhere.

## Quickstart (development)

Prerequisites: a stable Rust toolchain, [Bun](https://bun.sh) 1.x, and SQLite is
not needed separately (bundled).

**Backend**

```bash
cd backend
cp .env.example .env
# writes an argon2id hash to stdout (reads the password from stdin)
cargo run --quiet -- hash-password
# put that value in backend/.env as NOTE_PASSWORD_HASH='...'
cargo run                 # http://localhost:8080
```

The backend creates `backend/data/note.db` and `backend/data/uploads/` on first
run, runs its embedded migrations, and serves `/health`.

**Frontend**

```bash
cd frontend
bun install
bun run dev               # http://localhost:5173, proxies /api to :8080
```

Open http://localhost:5173, sign in, and create a page. `bun run check` runs
svelte-check; `bun run build` writes the SPA to `frontend/build`.

**Local production containers** (same images as the VPS, built from source):

```bash
export NOTE_PASSWORD_HASH="$(cd backend && cargo run --quiet -- hash-password)"
docker compose up --build       # http://localhost:3000 and :8080
```

This uses a named Docker volume for the database and turns off the `Secure`
cookie flag because the stack is served over plain http on localhost.

## Configuration

| Variable             | Where          | Purpose                                                       |
| -------------------- | -------------- | ------------------------------------------------------------- |
| `NOTE_PASSWORD_HASH` | backend        | argon2id hash — **required**, server exits without it          |
| `NOTE_DATA_DIR`      | backend        | Database + uploads directory (default `data`, `/data` in Docker) |
| `NOTE_PORT` / `PORT` | backend        | API port (default `8080`)                                     |
| `NOTE_COOKIE_SECURE` | backend        | `false` only for plain-http local runs (default `true`)        |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | backend | Optional Google sign-in (OAuth web client, shared with the expense app). Redirect URI: `<origin>/api/auth/google/callback` |
| `NOTE_API_ORIGIN`    | frontend       | Local compose only: Bun proxies `/api/*` to this origin        |
| `RUST_LOG`           | backend        | Log filter (default `note_backend=info`)                      |

The backend reads `backend/.env` in development and `/app/.env` in Docker.
Real environment variables take precedence.

## Deployment

Push to `main` (PR merge or direct push) deploys. GitHub Actions runs CI first,
builds the backend and frontend images, pushes them to GHCR (tagged `latest` and
the commit SHA), copies `deploy/compose.yaml` to the VPS, then SSHes in and runs
`docker compose pull && up -d`. Failing checks block the deploy; back-to-back
merges queue (`concurrency: deploy-production`).

The app has **no public ports**. It joins the shared `edge` Docker network of the
VPS that already serves [halosyahrul.com](https://halosyahrul.com), whose Caddy
terminates TLS and routes **https://note.halosyahrul.com**:

- `/api/*` → `note-api:8080`
- everything else → `note-web:3000`

### One-time VPS setup

The halosyahrul.com stack must already be running there.

```bash
sudo mkdir -p /opt/note && sudo chown "$USER" /opt/note
cp deploy/.env.example /opt/note/.env
# generate the hash (on the VPS with the image pulled, or copy it from your machine)
docker run --rm -it ghcr.io/syahrularifuddin/note/backend:latest hash-password
# edit /opt/note/.env and put the hash in NOTE_PASSWORD_HASH with single quotes
# deploy-only SSH key: put its public half in ~/.ssh/authorized_keys
```

The rollout script creates `data/` and `chown`s it to `65534:65534` (the backend
container user) before `up`, so the SQLite database and uploads are writable.
If `/opt/note/.env` is missing, or `NOTE_PASSWORD_HASH` is empty, the rollout
**stops** with a clear message rather than starting an unauthenticated app.

**Why the quoting matters.** An argon2 hash contains `$`. Compose parses `.env`
for its own variable interpolation, so keep the value single-quoted:

```dotenv
NOTE_PASSWORD_HASH='$argon2id$v=19$m=19456,t=2,p=1$...$...'
```

The compose file mounts the raw file read-only at `/app/.env` instead of passing
the value through `environment:`/`env_file:`, so the backend receives the literal
value regardless of Compose's interpolation.

Add repo **secrets** (`Settings → Secrets → Actions`): `VPS_HOST`, `VPS_USER`,
`VPS_SSH_KEY`. Optional: `VPS_PORT` (default 22), `VPS_TARGET_PATH` (default
`/opt/note`).

Add the DNS record `note.halosyahrul.com A <VPS_IP>` (Caddy gets the Let's
Encrypt certificate automatically), and this block to halosyahrul.com's
`deploy/Caddyfile` (that repo owns the edge):

```caddyfile
note.{$DOMAIN} {
        encode zstd gzip
        handle /api/* {
                reverse_proxy note-api:8080
        }
        handle {
                reverse_proxy note-web:3000
        }
}
```

Then `git push` ships.

**Image names.** The GHCR path is `ghcr.io/syahrularifuddin/note/{backend,frontend}`,
matching the repository name. If you fork or rename the repo, update
`deploy/compose.yaml` (both `image:` lines) and the two tags in
`.github/workflows/deploy.yml`; CI derives the name from the repository and
lowercases it automatically.

### Rollback

Find the previous SHA tag and point `latest` at it, then restart the service:

```bash
docker images | grep '/note/'
docker tag ghcr.io/syahrularifuddin/note/backend:<sha>  ghcr.io/syahrularifuddin/note/backend:latest
docker tag ghcr.io/syahrularifuddin/note/frontend:<sha> ghcr.io/syahrularifuddin/note/frontend:latest
cd /opt/note && docker compose up -d
```

Migrations are additive (SQLite), so an older image still reads the database it
already knows; roll back the code and the schema stays compatible.

## Backups

The live database is SQLite in WAL mode, so **do not** copy `note.db` while the
app is running — a plain copy can miss the WAL and produce a corrupt or stale
snapshot. Use SQLite's online backup through the app's subcommand:

```bash
# inside the running API container (writes a consistent snapshot)
docker exec \
  -e NOTE_DATA_DIR=/data \
  $(docker compose -f /opt/note/compose.yaml ps -q note-api) \
  note-backend backup /data/note-backup-$(date +%F).db

# then copy the snapshot and the images out of the bind mount
docker cp $(docker compose -f /opt/note/compose.yaml ps -q note-api):/data/note-backup-$(date +%F).db .
tar -C /opt/note/data -czf uploads-$(date +%F).tar.gz uploads
```

`VACUUM INTO` uses SQLite's online-backup machinery: the snapshot is consistent
even while you keep writing notes. The uploads directory is immutable files, so
a normal `tar`/`rsync` of `uploads/` is safe. Keep the backups off the VPS.

## API

Every route except `/health`, `/api/auth/login`, `/api/auth/providers` and
`/api/auth/google*` requires a valid session cookie.

| Endpoint                           | Description                                        |
| ---------------------------------- | -------------------------------------------------- |
| `POST /api/auth/login`             | Password → session cookie (rate limited)           |
| `GET /api/auth/providers`          | Which sign-in methods the login page offers        |
| `GET /api/auth/google`             | Redirects to Google; `/callback` sets the session  |
| `POST /api/auth/logout`            | Clears the session                                 |
| `GET /api/auth/me`                 | `401` when not signed in                           |
| `GET /api/pages`                   | Whole tree, no bodies, ordered by position         |
| `POST /api/pages`                  | Create (`parent_id`, `after_id`, `title`, `kind`: `doc` or `markdown`) |
| `GET /api/pages/{id}`              | Full page including JSON body and `version`         |
| `PATCH /api/pages/{id}`            | Update title/icon/body; `version` guard, `409` on mismatch |
| `POST /api/pages/{id}/move`        | New parent and `after_id`                          |
| `DELETE /api/pages/{id}`           | Move page and descendants to trash                 |
| `GET /api/trash`                   | Top-level trashed pages                            |
| `POST /api/pages/{id}/restore`     | Restore the trash group                            |
| `DELETE /api/pages/{id}/permanent` | Delete page and descendants forever                |
| `GET /api/search?q=`               | FTS5 over titles and body text; recent pages if empty |
| `POST /api/uploads`                | Multipart image upload (10 MB, validated by content) |
| `GET /api/uploads/{id}`            | Serve an upload to an authenticated session        |
| `GET /health`                      | Liveness, unauthenticated                          |

## Not included

Deliberately out of scope for this notebook: databases and table views,
comments, templates, AI features, public sharing, Markdown import/export for
block (Tiptap) pages, and favourites. Arbitrary block indentation (Tab on a plain paragraph) is not
implemented either: Tab/Shift+Tab indent and outdent list items, and Backspace at
the start of a list item or heading behaves like Notion.

## Security notes

Private by design: each account only reaches its own notebook, and nothing is
shared between them. With Google sign-in on, any Google account can create a
notebook; the OAuth consent screen's test-user list is the only gate. The password
hash lives only in the VPS environment file. Uploads are private to their owner,
images are type-checked by their bytes, SVGs are refused, and link schemes in
documents are restricted server-side as well as in the editor. Markdown page
text is stored as typed and sanitised at render time instead.

## License

MIT. See [LICENSE](LICENSE).
