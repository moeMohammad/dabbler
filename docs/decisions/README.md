# Architecture Decision Records (ADRs)

This directory records major architectural and technical decisions for **Dabbler**. Whenever an agent or contributor makes or revises a significant design decision, they must add a numbered ADR here and link it in the index below (per [AGENTS.md](../../AGENTS.md)).

## Index

| ID | Title | Status | Date |
|---|---|---|---|
| [0001](0001-native-uis-and-rust-core.md) | Truly Native Per-OS UIs with Shared Rust Core & Managed Sidecars | Accepted | 2026-12-12 |
| [0002](0002-pure-gtk4-de-adaptive-linux-ui.md) | Pure GTK4 DE-Adaptive Linux UI (Dropping Libadwaita) | Accepted | 2026-12-17 |
| [0003](0003-core-owned-app-self-update.md) | Core-Owned App Self-Update from GitHub Releases | Accepted | 2026-12-17 |
| [0004](0004-yt-dlp-plugin-for-instagram-collections.md) | yt-dlp Plugin for Saved Instagram Collections | Accepted | 2027-01-01 |

---

## ADR Template

Create new files as `docs/decisions/NNNN-short-kebab-title.md`:

```markdown
# NNNN: <Decision Title>

- **Status**: Proposed | Accepted | Deprecated | Superseded by NNNN
- **Date**: YYYY-MM-DD
- **Related Docs**: <links to affected specs>

## Context
What technical, user, or platform problem motivated this decision?

## Decision
What did we choose to do?

## Alternatives Considered
1. **Option A** — Pros, cons, and why rejected.
2. **Option B** — Pros, cons, and why rejected.

## Consequences
- Positive impacts
- Trade-offs and operational constraints
- Required updates to specs or tooling
```
