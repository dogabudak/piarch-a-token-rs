# Piarcha token service — MVP plan

## Implemented or verified locally

- [x] Verify credentials before signing and reject an incorrect password.
- [x] Issue RS256 JWTs and register PostgreSQL sessions.
- [x] Verify interoperability with the verification service and logout flow.

## Remaining work

- [ ] Test unconfirmed email, provider outages and failed session inserts.
- [ ] Coordinate key rotation and session renewal with verification and Expo.
- [ ] Update deployment manifests and validate the Piarcha-only contract before replacing any shared deployment.

See [AGENTS.md](AGENTS.md) for the architecture and local checks. The product roadmap is in `piarcha-expo/MVP_PLAN.md`.
