# Chủ đề 33: Kiến trúc Giao thức Agent Hiệu năng cao — GraphProtocol GAP v1.5.0 (`ch130`–`ch134`)

- **Trạng thái:** Đã triển khai & xác minh (`ch130`–`ch134`)
- **Phạm vi chương:** `chuong_130.md` → `chuong_134.md` (Capstone V ở `ch133` + Computer Use M19 ở `ch134`)
- **Nguồn tham chiếu clean-room:** `vnknowledge2014/GraphProtocol` (`GAP v1.5.0` / Milestones M17–M19, `735dd86867`, Apache-2.0)
- **Ngôn ngữ & Công cụ:** Rust 2024 edition, **100% thuần `std` (`0` crate ngoài)**, `#![forbid(unsafe_code)]`, tất định ngoại tuyến và sẵn sàng `wasm32-wasip1`.

---

## 1. Bất biến Thiết kế Clean-Room

1. **Zero Unsafe & Zero External Dependencies:** Toàn bộ `ch130`–`ch134` không nhập bất kỳ crate hay mã nguồn trực tiếp nào từ `GraphProtocol`; cài đặt lại clean-room các giao thức RFC/đặc tả công khai (`spec/18-lmax-high-throughput.md`, `spec/19-computer-use.md`, `crates/gap-proto/src/wire.rs`) thuần `std`.
2. **Bảo chứng Hiệu năng kèm Trung thực Kỹ thuật (`ADR-017`):** Trình bày song hành mức tiết kiệm **`651` token tĩnh** cho `N = 10..1,000` lẫn trường hợp âm thực tế nơi Direct-MCP có Prompt Cache thắng ở quy mô nhỏ (`N <= 50`).
3. **Zero-Trust Defense-in-Depth (`INV-04`, `INV-09`, `REC-005`, `GQL-063..064`, `ADR-049`):** Cô lập tenant nghiêm ngặt trước mọi cache và policy; chặn IPv4/IPv6 CIDR nội bộ kể cả `::ffff:127.0.0.1`; niêm phong biên lai SHA-256 liên hoàn.
4. **Safe-Rust LMAX Disruptor & Wire Binary (`RUN-100..108`, `ADR-051`):** `#[repr(align(64))] CachePadded<T>`, `SpscRing`/`MpscRing`/`SpmcBroadcastRing` dùng Smart Batching, Diamond 3 làn WAL, Two-Tier Fast-Path và khung 10-byte big-endian `GAPB v1`.
5. **M18 System-1 Providers & M19 Semantic-First Computer Use (`ADR-054..056`, `CUA-001..016`):** Ba họ provider (`GeminiDecisions`, `JevLts`, `LayaServe`), câu hỏi nhị phân `NOUL`, tập Conformal (`AnswerCalibratedMeta`), hủy hiệu chỉnh theo `model_id()` (`RTE-067`), `ExecutionTier` (`CUA-015`), loại trừ cache UI sống (`CUA-014`), RFC 6455 CDP URL guard, W3C WebMCP, `SecretVault`, `DestructiveGate`, `prod` fail-closed, `FixedArgvInvocation` và panic-free UI graph (`ch134`).

---

## 2. Bản đồ Ánh xạ GAP v1.5.0 → Chương Rust (`ch130`–`ch134`)

| Thành phần GAP v1.5.0 | Chương & Crate (`learn-rs`) | Nội dung cài đặt trọng tâm |
|---|---|---|
| Unified Gateway, `ADR-017` Discovery, `INV-18` DataLoader, `FLOW-013` Tree-Fold, `INV-17` `Query.gap.decide`, M18 `NOUL`/Conformal (`ADR-054`, `RTE-067`) | **Chương 130 (`ch130`)** | `SchemaCatalog`, `SnapshotRegistry`, `ProgressiveDirectory` (`651` token), `DataLoaderBatcher`, `confluent_tree_fold`, `System1Router`, `RouterProviderFamily`, `NoulCriteria`, `AnswerCalibratedMeta`, `CalibrationTable` |
| Cedar RBAC, Rule-of-Two, `Redactor`, SSRF IPv4/IPv6 CIDR, `AntiHarvest`, PQC TOFU LAN, `ReceiptLedger` | **Chương 131 (`ch131`)** | `PolicyEngine` (`Forbid > Permit > DefaultDeny`), `spotlight_untrusted`, `EgressGuard`, `AntiHarvestGuard`, `TofuPairingStore`, `ReceiptLedger` |
| Safe-Rust LMAX Disruptor (`RUN-100..105`, `ADR-051`) & `MicroBatchCoalescer` | **Chương 132 (`ch132`)** | `CachePadded<T>`, `WaitStrategy`, `SequenceBarrier`, `SpscRing`, `MpscRing`, `SpmcBroadcastRing`, `NonBlockingAuditSequencer`, `DisruptorSubscriptionHub` (`INV-12`), `MicroBatchCoalescer` |
| `GAPB v1` Binary Wire (`wire.rs`), Auto-Negotiation, Two-Tier Cache (`RUN-106..108`), `0–3` Transports, `GapGatewayV14`, `CUA-014/015` | **Chương 133 (`ch133`, Capstone V)** | Header 10B `GAPB`, `PipelinedStreamTracker`, `TwoTierFastPathCache`, `TransportModes`, `RuntimeProfile`, `ExecutionTier`, `mark_live_ui_op` (`live-ui-bypass`) |
| Semantic-First Computer Use (`spec/19-computer-use.md`, `CUA-001..016`, `ADR-055`, `ADR-056`) | **Chương 134 (`ch134`)** | Pure-`std` RFC 3174 SHA-1 + Base64 + RFC 6455 URL Guard, `AxSnapshot` + `<gap:untrusted>` + `diff_ax_snapshots`, W3C WebMCP + `Permissions-Policy`, `SecretVault`, `evaluate_action_gate`, `ScreenshotPolicy`, `CuaIsolationMode` (`prod` fail-closed), `FixedArgvInvocation`, `KillSwitch`/RAII, `compile_macro`, `check_cua_branches` |

---

## 3. Công cụ Chất lượng Cổng hóa từ GraphProtocol

- [`scripts/check-ste100.py`](../scripts/check-ste100.py): Kiểm định `ste100Summary.en` trong tất cả `web/public/content/chapters/*.json` (từ cấm, câu bị động, giới hạn 25 từ/câu, mask inline code `CODETOKEN`).
- [`scripts/audit-svg.py`](../scripts/audit-svg.py): Kiểm định hình học `viewBox`, `<rect>` và `<text>` trong `web/src/lib/components/diagrams/*.svelte` và `web/public/*.svg`.
- [`skills/learn-rs/SKILL.md`](../skills/learn-rs/SKILL.md): Gói kỹ năng chuẩn `agentskills.io`, được đóng gói tất định thành `/learn-rs-skill.zip` bởi `web/scripts/build-content.mjs` và liên kết trong `web/public/llms.txt`.
