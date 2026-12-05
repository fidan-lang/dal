# Contributing to Dal

Thank you for your interest in contributing to **Dal** — the package registry for the Fidan programming language. Contributions help improve the registry server, worker, frontend, and ecosystem. We welcome bug fixes, performance improvements, documentation updates, and new features.

Please read this document before submitting a contribution.

---

## Development Setup

### 1. Clone the repository

```bash
git clone https://github.com/fidan-lang/dal.git
cd dal
```

### 2. Start local dependencies

```bash
docker compose up postgres -d
```

Before starting the API or worker, apply the controlled local migration and
provision the separate runtime roles as described in
[database roles and RLS](deploy/database-roles.md). Normal startup no longer
migrates using an owner credential.


### 3. Build the workspace

```bash
cargo build
```

### 4. Run the server

```bash
cargo run -p dal-server
```

### 5. Run the frontend

```bash
cd frontend
npm ci
npm run dev
```

The fully isolated backend/browser gate is documented in README:
`node scripts/test-local.mjs --with-cognito --e2e`. It uses fake credentials and a private
Cognito state directory; do not run integration tests against a production `.env`.
For interactive frontend development set `PUBLIC_API_BASE=http://localhost:8080`;
otherwise the API client defaults to the public registry.

Before submitting a pull request, make sure the project builds successfully and all relevant tests pass.

---

## Project Structure

The repository is organized as a Cargo workspace with a SvelteKit frontend.

```text
crates/
    dal-common/     # shared error types, pagination, tracing
    dal-auth/       # Cognito JWT validation, API token hashing
    dal-db/         # PostgreSQL queries and migrations
    dal-manifest/   # dal.toml parsing and validation
    dal-storage/    # S3-compatible package archive storage
    dal-index/      # sparse package index (NDJSON)
    dal-server/     # Axum HTTP API server
    dal-worker/     # SQS background job worker
frontend/           # SvelteKit UI (Cloudflare Pages)
migrations/         # sqlx SQL migration files
```

---

## Contribution Guidelines

Please follow these guidelines when contributing:

- Keep pull requests **focused and minimal**
- Include **tests whenever possible**
- Write **clear and descriptive commit messages**
- Follow the existing code style and architecture
- Avoid unrelated refactoring in the same pull request
- Keep changes easy to review

Large architectural changes, language design changes, or major runtime/compiler changes should be discussed in an **issue before implementation**.

If you are unsure whether something fits the project direction, open an issue first before investing large amounts of time.

---

## Branching Rules

Do **not commit directly to `main`**.

All contributions must be made from a separate branch.

Example workflows:

```bash
git checkout -b feature/my-improvement
```

```bash
git checkout -b fix/parser-bug
```

Use descriptive branch names that reflect the purpose of the change.

Recommended prefixes:

- `feature/`
- `fix/`
- `docs/`
- `perf/`
- `refactor/`

---

## Code Style

Fidan follows standard Rust conventions.

Before submitting a pull request, run:

```bash
cargo fmt
cargo clippy
```

Code should compile cleanly and avoid unnecessary warnings whenever possible.

Please try to match the style and structure already used in the surrounding code. Consistency is more important than personal style preferences.

---

## Pull Request Process

1. Fork the repository
2. Create a new branch for your change
3. Implement your changes
4. Run formatting and tests
5. Open a pull request

Pull requests should include:

- A clear description of the change
- Motivation for the change
- Any relevant issue references
- Tests if applicable
- Notes about limitations or unfinished parts if relevant

All pull requests must pass CI before they can be merged.

Pull requests that mix multiple unrelated changes may be asked to be split into smaller PRs.

---

## Commit Messages

Please write commit messages that clearly explain the purpose of the change.

Good examples:

- `parser: fix precedence handling for null-coalescing operator`
- `runtime: reduce allocation overhead in bytecode VM`
- `docs: add syntax examples for extension actions`

Avoid vague commit messages like:

- `fix stuff`
- `update`
- `changes`

---

## Tests

If your contribution changes behavior, please add or update tests whenever practical.

Relevant test categories may include:

- lexer tests
- parser tests
- semantic analysis tests
- runtime/interpreter tests
- language server/editor tests

Bug fixes should ideally include a regression test so the issue does not return later.

---

## Documentation

If you introduce new syntax, change behavior, or modify developer workflows, please update the relevant documentation as part of the same pull request when possible.

This may include:

- `README`
- language documentation
- architecture notes
- editor/tooling documentation

---

## Contributor License Agreement (CLA)

Before a pull request can be merged, contributors must sign the [**Fidan Contributor License Agreement (CLA)**](https://cla-assistant.io/fidan-lang/dal).

The CLA ensures that contributions can legally be included in the Fidan project and distributed under the project’s license.

Details will be provided during the pull request process.

---

## Reporting Bugs

If you encounter a bug, please open a GitHub issue and include:

- Fidan version
- Operating system
- Minimal reproduction code
- Expected behavior
- Actual behavior
- Any relevant logs or diagnostics

Clear reproduction steps make issues much easier to investigate.

---

## Feature Requests

Feature proposals should include:

- Motivation for the feature
- A short design overview
- Potential impact on the language or tooling
- Examples of intended usage
- Possible tradeoffs if relevant

Major language features should always be discussed before implementation.

---

## Security

If you discover a security issue, please avoid posting exploit details publicly before the issue can be assessed.

If a dedicated security policy exists later, follow that process. Until then, report security-sensitive issues responsibly.

See [SECURITY.md](SECURITY.md) for more details.

---

## Code of Conduct

Please be respectful, constructive, and professional when interacting with other contributors.

Fidan aims to maintain a welcoming and high-quality development environment.

See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) for more details.

---

## Final Note

By contributing to Fidan, you help improve the language and its ecosystem for everyone. Thank you for your contribution.


### Workspace attribution copies

The root `LICENSE` and `NOTICE` are authoritative. Crate-level legal files are generated copies
so Cargo source archives preserve attribution alongside the standard license. When
updating root legal files, synchronize first-party crates from the repository root:

```powershell
Get-ChildItem crates -Directory | ForEach-Object { Copy-Item LICENSE, NOTICE $_.FullName }
```

CI checks the copies against the root. Do not edit crate legal copies independently or
apply this operation to third-party dependencies. Workspace license metadata uses
SPDX `Apache-2.0`; the standard license file remains included in package archives.

## Private image release requirements

Image publication is manual, main-only and requires the protected `ghcr-release`
environment with `AppSolves` as the sole required reviewer, owner self-approval
enabled (`prevent_self_review=false`), administrator bypass disabled
(`can_admins_bypass=false`) and a main-only branch rule. `AppSolves` must be the
sole active organization owner. Neither PRs nor ordinary pushes publish images.
Dry builds do not log in to GHCR. `scripts/check-private-ghcr.py` fails before publication if existing
package PRIVATE visibility, anonymous denial or environment protection is unconfirmed.
It never creates packages or changes visibility. A missing package therefore blocks
first publication; the [metadata-only bootstrap](deploy/container-security.md#first-private-package-bootstrap)
needs separate approval and must never upload DAL binaries.

Before approving a release, the organization owner must:

- Confirm **both** `dal/server` and `dal/worker` packages are PRIVATE; disable
  repository access inheritance and review direct users, teams, Actions and
  Codespaces access. Permit only the owner
  and named build/deployment principals. Public source access must confer no image access.
- Configure environment-only `GHCR_VISIBILITY_TOKEN` (read-only inspection),
  `GHCR_PUBLISH_TOKEN` (dedicated publisher, only required package write access),
  and `GHCR_PULL_TOKEN` (dedicated deployment reader, `read:packages`, no write/delete).
  Set `GHCR_PUBLISH_USER` and `GHCR_PULL_USER`; do not put credentials in CLI arguments.
- Record `GHCR_PRIVATE_ACCESS_REVIEW=PRIVATE_ACCESS_REVIEWED:<server-id>:<worker-id>`
  in that environment only after reviewing the actual package IDs and full ACLs.
  REST visibility metadata does not prove inheritance or the complete ACL.
- Keep automatic repository linkage disabled; no public-source OCI source label
  is added. Recheck permissions after any manual linkage change.
- Independently disposition container/dependency CVEs and approve migration,
  provider/privacy/legal, backup/restore and rollback gates in a private operator handoff.

After separately approved publication, the workflow rechecks PRIVATE visibility and
anonymous denial, verifies a digest-pinned pull with the deployment reader, and
retains non-sensitive identity receipts. SBOM/provenance are attached to the images;
retain approved immutable rollback digests and credentials before a production rollout.
No successful build, receipt or approval string is a production-security waiver.
