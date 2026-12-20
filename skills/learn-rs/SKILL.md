---
name: learn-rs
description: >
  Navigate, verify, and extend the Vietnamese Rust 2024 curriculum (`learn-rs`):
  134 chapters + Appendix A across 33 topics (Rust core, DSA, databases, OS/Wasm,
  networking, applied modern cryptography, OSCP-clean-room security, Agent Harnesses,
  and GraphProtocol GAP v1.5.1 high-throughput & Computer Use engine). Activate when editing chapters,
  building the mdBook / SvelteKit web lab, or compiling pure-std Rust 2024 crates.
---

# learn-rs Skill Package

`learn-rs` is a pure-`std` Vietnamese Rust 2024 curriculum with an offline-capable
SvelteKit + `rustc.wasm` Web Lab and deterministic Rust workspaces.

## Curriculum Scope (33 Topics · 134 Chapters + Appendix A)

- **Ch 01–42:** Core Rust 2024, ownership, borrowing, lifetimes, generics, traits, concurrency, unsafe/FFI.
- **Ch 43–85:** Functional design, clean architecture, data structures & algorithms, databases, internals.
- **Ch 86–97:** LLM inference engines, hardware/embedded, production systems.
- **Ch 98–112:** Clean-room defensive security & OSCP methodology (synthetic `MockShell`, no real exploits).
- **Ch 113–124:** Pure-`std` AI agent architectures & Agent Harness Course in Rust (`wasm32-wasip1`-ready).
- **Ch 125–129:** Tokio/async runtime internals, zero-copy parsing, Raft consensus, WebAssembly internals, applied modern cryptography (`chacha20-poly1305`, `X25519`, `TLS 1.3`).
- **Ch 130–134 (Topic 33 — GraphProtocol GAP v1.5.1):**
  - `ch130`: Unified GAP Gateway, Progressive Discovery (`651` tokens + `ADR-017` crossover), `DataLoaderBatcher`, `confluent_tree_fold`, System-1 `Query.gap.decide` (`output_tokens == 0`), M18 `NOUL`/Conformal/`CalibrationTable`, M20 `safe_fetch_limit` (`first >= 65`) & `conformal_select_checked` (NaN fail-closed).
  - `ch131`: Zero-Trust governance (Cedar `Forbid > Permit > DefaultDeny`, tenant isolation, `<gap:untrusted source="...">` escaping, multi-URI `Redactor`, IPv4/IPv6 + IMDS CIDR guard, fragment bomb & `T2 extend type`, LAN TOFU, chained `ReceiptLedger`).
  - `ch132`: Safe-Rust LMAX Disruptor (`CachePadded<64B>`, `ParkSignal` `SeqCst` fence, multi-dep `SequenceBarrier`, SPSC/MPSC/SPMC rings + `PublishGuard`, 3-lane Diamond audit sequencer, `INV-12` cancel-on-drop hub, tenant-isolated micro-batch coalescer).
  - `ch133`: Capstone V — `GAPB` v1 (`GAPB_KNOWN_FLAGS_MASK = 0x07`, `checked_add`), NDJSON/GAPB auto-negotiation, two-tier fast-path caches, `0–3` hot-toggle transports, `GatewayAdmission`, `RUN-060` `max_response_bytes`, `ExecutionTier` (`CUA-015`) & live UI bypass (`CUA-014`).
  - `ch134`: Semantic-First Computer Use (`CUA-001..016`) — pure-`std` RFC 3174 SHA-1/Base64/RFC 6455 URL guard (blocks CRLF/`\`), `AxSnapshot` + `spotlight_with_source` + `diff_ax_snapshots`, W3C WebMCP + `Permissions-Policy`, `SecretVault`, `canonicalize_hotkey`, `ApprovalProofV2` (`gap-approval-v2`), `ScreenshotPolicy`, `CuaIsolationMode` (`prod` fail-closed), `FixedArgvInvocation`, `KillSwitch`/RAII & panic-free UI graph.

## Verification Gates

Run from repo root before finishing any change:

```bash
cd code && cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --locked
python3 scripts/check-docs.py
python3 scripts/check-book-code.py --all --jobs 4
python3 scripts/check-ascii.py
python3 scripts/check-katex.py
python3 scripts/audit-svg.py
cd web && npm run build:content && npm run check && npm test && npm run build
python3 ../scripts/check-ste100.py
```

## Non-Negotiable Repo Invariants

- Commit locally via `but` (never raw `git add/commit/push`).
- Keep `code/Cargo.lock` tracked and up to date.
- Never add external crates to `code/ch*` pure-`std` chapters unless explicitly part of a workspace dependency policy; preserve `#![forbid(unsafe_code)]` in `ch129`–`ch134` and panic-free denies in `ch134`.
- Keep all headings free of LaTeX `$...$` math and escaped angle brackets.
