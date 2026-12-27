# Piarcha token service

The active Rust/Rocket implementation is `src/main.rs`. Build with `cargo build` and check formatting with `cargo fmt --check`. The local launcher supplies the runtime configuration. Review older Docker and Render definitions before deployment.

`POST /login` accepts email and password. The username alias also expects an email address. Only company `piarch_a` is supported. Authenticate with the Supabase password grant before issuing a token. Return JSON with `token` and `userId`. Never issue a token based on username existence or a development bypass. Keep the provider tokens on the server.

Sign with `PIARCH_A_PEM`. Claims include the Auth UUID in `sub`, issuer and company `piarch_a`, audience `piarcha-api`, a unique `jti`, `iat` and `exp`. Register the session before returning success. The session table's historical `digest` column holds the JWT ID for this runtime. Its role only inserts session records. Required settings include DATABASE_URL, SUPABASE_URL and SUPABASE_ANON_KEY. `GET /health` checks PostgreSQL.

## Piarcha architecture

Expo uses only the Piarcha HTTP and WebSocket gateway at `http://127.0.0.1:3030/v1` in local development. Keep the Supabase SDK, database URLs, signing keys and service credentials out of mobile code. The gateway routes requests and applies rate limits. Its runtime has no database login.

| Service | Local port | Responsibility | PostgreSQL role |
| --- | ---: | --- | --- |
| piarch-a-token-rs | 18000 | Verify credentials through Supabase Auth and issue Piarcha JWTs | piarcha_token |
| piarch-a-verification | 15608 | Verify signatures, claims and active sessions | piarcha_verify |
| piarch-a-user | 13020 | Signup, recovery, profiles, photos, presence and chat | piarcha_user |
| piarch-a-locations | 13019 | Cities, attractions, catalog tours and generation | piarcha_locations |
| Django content_admin | 8001 | Staff editing through a direct, restricted connection | piarcha_editor |

Use the ports above with the local launcher. The internal services bind to loopback. Keep them private in hosted environments. Supabase provides PostgreSQL with PostGIS, Auth and private Storage. Supabase migrations in `piarcha-expo/supabase/migrations/` own the application schema and row-level policies. The final role split supersedes the combined `piarcha_api` role. Supabase client roles have no direct app table access.

Rust issues one-hour RS256 tokens. User and locations send the bearer token to internal `POST /verify` and use the returned identity for transaction-local database access. Never trust a client-supplied user ID for ownership. Logout revokes the session and password changes invalidate existing sessions. Keep bearer tokens out of URLs and logs.

## Working across repositories

Run commands from `piarcha-expo/` with the four service checkouts beside it. Use Node 22+, npm, Rust with Cargo and Docker Desktop. Run `npm ci`, `npm ci --prefix server`, then `npm run dev`. Use `npm run api` for the services and gateway alone when local Supabase is running. Start the Django editor separately with `npm run admin`.

Use `npm --prefix server test` against the local stack for the two-account integration suite. See `piarcha-expo/server/README.md` for service configuration and `piarcha-expo/supabase/README.md` for migration checks. Local integration passed. Hosted deployment and device testing remain open. The old Compose stack and MongoDB entrypoints are for migration reference only.

Track this project in [MVP_PLAN.md](MVP_PLAN.md).
