# Chủ đề 33: Kiến trúc Giao thức Agent Hiệu năng cao — GraphProtocol GAP v1.5.1 (`ch130`–`ch134`)

- **Trạng thái:** Đã triển khai & xác minh (`ch130`–`ch134`)
- **Phạm vi chương:** `chuong_130.md` → `chuong_134.md` (Capstone V ở `ch133` + Computer Use M19 ở `ch134` + M20 Hardening)
- **Nguồn tham chiếu clean-room:** `vnknowledge2014/GraphProtocol` (`GAP v1.5.1` / Milestones M17–M20, `8c01842305`, Apache-2.0)
- **Ngôn ngữ & Công cụ:** Rust 2024 edition, **100% thuần `std` (`0` crate ngoài)**, `#![forbid(unsafe_code)]`, tất định ngoại tuyến và sẵn sàng `wasm32-wasip1`.

---

## 1. Bất biến Thiết kế Clean-Room

1. **Zero Unsafe & Zero External Dependencies:** Toàn bộ `ch130`–`ch134` không nhập bất kỳ crate hay mã nguồn trực tiếp nào từ `GraphProtocol`; cài đặt lại clean-room các giao thức RFC/đặc tả công khai (`spec/18-lmax-high-throughput.md`, `spec/19-computer-use.md`, `crates/gap-proto/src/wire.rs`) thuần `std`. (Upstream `GAP v1.5.1` đã đạt **`40/40`** crate sản xuất `#![forbid(unsafe_code)]` sau khi gỡ bỏ `UNS-001..005` trong `gap-s1`.)
2. **Bảo chứng Hiệu năng kèm Trung thực Kỹ thuật (`ADR-017`):** Trình bày song hành mức tiết kiệm **`651` token tĩnh** cho `N = 10..1,000` lẫn trường hợp âm thực tế nơi Direct-MCP có Prompt Cache thắng ở quy mô nhỏ (`N <= 50`).
3. **Zero-Trust Defense-in-Depth (`INV-04`, `INV-09`, `REC-005`, `GQL-063..064`, `ADR-049`):** Cô lập tenant nghiêm ngặt trước mọi cache và policy; chặn IPv4/IPv6 CIDR nội bộ kể cả `::ffff:127.0.0.1` và chồng lấn IMDS (`SEC-075`, `FED-026`); niêm phong biên lai SHA-256 liên hoàn.
4. **Safe-Rust LMAX Disruptor & Wire Binary (`RUN-100..108`, `ADR-051`):** `#[repr(align(64))] CachePadded<T>`, `SpscRing`/`MpscRing`/`SpmcBroadcastRing` dùng Smart Batching, `PublishGuard`, `ParkSignal` `SeqCst` fence, Diamond 3 làn WAL, Two-Tier Fast-Path và khung 10-byte big-endian `GAPB v1` (`GAPB_KNOWN_FLAGS_MASK = 0x07`).
5. **M18 System-1 Providers, M19 Computer Use & M20 Security Hardening (`ADR-054..056`, `CUA-001..016`):** Ba họ provider (`GeminiDecisions`, `JevLts`, `LayaServe`), câu hỏi nhị phân `NOUL`, Conformal fail-closed (`conformal_select_checked`), `safe_fetch_limit` (`first >= 65`), `ExecutionTier` (`CUA-015`), loại trừ cache UI sống (`CUA-014`), `GatewayAdmission` + `RUN-060`, RFC 6455 URL guard chặn CRLF/`\`, `canonicalize_hotkey`, `<gap:untrusted source="...">`, `gap-approval-v2`, `prod` fail-closed và panic-free UI graph (`ch134`).

---

## 2. Bản đồ Ánh xạ GAP v1.5.1 → Chương Rust (`ch130`–`ch134`)

| Thành phần GAP v1.5.1 | Chương & Crate (`learn-rs`) | Nội dung cài đặt trọng tâm |
|---|---|---|
| Unified Gateway, `ADR-017` Discovery, `INV-18` DataLoader, `FLOW-013` Tree-Fold, `INV-17` `Query.gap.decide`, M18 `NOUL`/Conformal, M20 `gap-route`/`gap-s1` | **Chương 130 (`ch130`)** | `SchemaCatalog`, `SnapshotRegistry`, `ProgressiveDirectory` (`651` token, clamped), `safe_fetch_limit`, `conformal_select_checked`, `DataLoaderBatcher`, `confluent_tree_fold`, `System1Router`, `RouterProviderFamily`, `NoulCriteria`, `CalibrationTable` |
| Cedar RBAC, Rule-of-Two, Multi-URI `Redactor`, SSRF/IMDS CIDR, `AntiHarvest`/Fragment bomb/`T2 extend type`, TOFU, `ReceiptLedger` | **Chương 131 (`ch131`)** | `PolicyEngine` (`Forbid > Permit > DefaultDeny`), `spotlight_untrusted` (attribute escaping), `CidrBlock` + `validate_allow_cidr`, `AntiHarvestGuard`, `check_sdl_trust`, `TofuPairingStore`, `ReceiptLedger` |
| Safe-Rust LMAX Disruptor (`RUN-100..105`, `ADR-051`), M20 `ParkSignal`/`PublishGuard` & `MicroBatchCoalescer` | **Chương 132 (`ch132`)** | `CachePadded<T>`, `WaitStrategy`, `ParkSignal` (`SeqCst` fence), `SequenceBarrier` (multi-dep + `checked_add`), `SpscRing`/`MpscRing`/`SpmcBroadcastRing` (`PublishGuard`), `NonBlockingAuditSequencer`, `DisruptorSubscriptionHub`, `MicroBatchCoalescer` |
| `GAPB v1` Binary Wire (`GAPB_KNOWN_FLAGS_MASK = 0x07`), Two-Tier Cache, `RUN-060`, `GatewayAdmission`, `CUA-014/015` | **Chương 133 (`ch133`, Capstone V)** | Header 10B `GAPB` (`checked_add`), `PipelinedStreamTracker`, `TwoTierFastPathCache`, `GatewayAdmission`, `enforce_max_response_bytes`, `check_snapshot_tenant_isolation`, `validate_mutation_idempotency`, `ExecutionTier`, `mark_live_ui_op` |
| Semantic-First Computer Use (`CUA-001..016`), M20 CRLF/`\` URL, `canonicalize_hotkey` & `gap-approval-v2` | **Chương 134 (`ch134`)** | Pure-`std` RFC 3174 SHA-1/Base64/RFC 6455 URL Guard, `AxSnapshot` + `spotlight_with_source` + `diff_ax_snapshots`, W3C WebMCP + `Permissions-Policy`, `SecretVault`, `ApprovalProofV2`, `canonicalize_hotkey`, `ScreenshotPolicy`, `CuaIsolationMode` (`prod` fail-closed), `FixedArgvInvocation`, `KillSwitch`/RAII, `compile_macro`, `check_cua_branches` |

---

## 3. Công cụ Chất lượng Cổng hóa từ GraphProtocol

- [`scripts/check-ste100.py`](../scripts/check-ste100.py): Kiểm định `ste100Summary.en` trong tất cả `web/public/content/chapters/*.json` (từ cấm, câu bị động, giới hạn 25 từ/câu, mask inline code `CODETOKEN`).
- [`scripts/audit-svg.py`](../scripts/audit-svg.py): Kiểm định hình học `viewBox`, `<rect>` và `<text>` trong `web/src/lib/components/diagrams/*.svelte` và `web/public/*.svg`.
- [`skills/learn-rs/SKILL.md`](../skills/learn-rs/SKILL.md): Gói kỹ năng chuẩn `agentskills.io`, được đóng gói tất định thành `/learn-rs-skill.zip` bởi `web/scripts/build-content.mjs` và liên kết trong `web/public/llms.txt`.
