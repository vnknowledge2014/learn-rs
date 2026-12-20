# Chương 134: Điều khiển Máy tính & Trình duyệt Ngữ nghĩa — W3C WebMCP, RFC 6455 & Panic-Free UI Graph (Semantic-First Computer Use, W3C WebMCP & Panic-Free UI Graph)

> **Chủ đề 33 — Mở rộng Milestone M19 & Bản vá M20 (`GAP v1.5.1`, `spec/19-computer-use.md` `CUA-001..016`, `ADR-055`, `ADR-056`, Apache-2.0):** Chương này chuyển thể **clean-room từ đầu** toàn bộ hợp đồng **Semantic-First Computer Use** của GraphProtocol v1.5.1 sang Rust 2024 thuần `std` (`0` crate ngoài, `#![forbid(unsafe_code)]`, **panic-free** ngoài `#[cfg(test)]` nhờ `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::todo, clippy::unimplemented))]`). Mọi trình điều khiển OS và WebSocket CDP được mô hình hóa tất định ngoại tuyến, chạy an toàn trên macOS, Linux, Windows và `wasm32-wasip1`.

## Giới thiệu & Mục tiêu học tập

Cách tiếp cận *Computer Use* cổ điển chụp ảnh màn hình liên tục rồi đẩy qua VLM để đoán tọa độ pixel gặp ba điểm yếu chí mạng: **tốn hàng nghìn token thị giác mỗi bước**, **nhầm lẫn do DPI/độ phân giải thay đổi**, và **rủi ro bảo mật nghiêm trọng** (bị prompt injection trên trang web điều khiển click xóa dữ liệu, đọc ô mật khẩu hoặc mở shell).

**GraphProtocol v1.5.0 (Milestone M19)** đặt lại nền móng bằng triết lý **Semantic-First, Panic-Free, Zero-ML-Hot-Path**:

| Bất biến (`CUA-*`) | Nguyên lý trong `ch134` | Ý nghĩa kiến trúc |
|---|---|---|
| `CUA-001`, `CUA-011` | Layer `L4`, `[forbidden].no_ml`, `0` crate ngoài, panic-free | Tuyệt đối không chạy suy luận ML hay `unwrap()` trên hot path |
| `CUA-002` | `BranchProtocol::{Browser, Computer}` mặc định `TrustTier::T2Untrusted` | Ánh xạ `Protocol::Custom("browser"\|"computer")`, bọc `<gap:untrusted>` |
| `CUA-003` | Pure-`std` RFC 3174 SHA-1 + RFC 4648 Base64 + RFC 6455 + URL Guard | Chặn `file:`, `javascript:`, `data:`, `chrome:`, `about:` & userinfo |
| `CUA-004` | W3C WebMCP (`navigator.modelContext`) & `Permissions-Policy: tools=()` | Tôn trọng quyền tắt tool của máy chủ HTTP gốc |
| `CUA-005` | `is_sensitive()` + `SecretVault::type_secret(SecretRef)` | Che mật khẩu/OTP/PIN và cấm lộ plaintext ra log |
| `CUA-006` | `evaluate_action_gate` (`ApprovalProof` + `IdempotencyKey`) | Bảo vệ nhãn phá hủy, WebMCP nguy hiểm, phím tắt & Rule-of-Two |
| `CUA-007`, `CUA-013` | `NormRect` `[0..=1000]`, ảnh chụp opt-in `2 MiB`/`16 MiB`, `diff_ax_snapshots` | So khớp sai phân tăng dần; ảnh chụp không cache (`cacheable: false`) |
| `CUA-008`, `CUA-009`, `CUA-016` | `CuaIsolationMode`, denylist vô điều kiện, `FixedArgvInvocation`, `check_cua_branches` | Cấm shell & trình quản lý mật khẩu; `prod` fail-closed |
| `CUA-010`, `CUA-012` | `KillSwitch`, `SessionBudget`, RAII `Drop` guard, `compile_macro` | Ngắt khẩn cấp cancel-on-drop; macro xóa secret literal tất định |

> **Ghi chú trung thực về thuật toán băm (`CUA-007`):** Bản GraphProtocol upstream dùng **BLAKE3** để băm biên lai ảnh chụp và macro. Vì giáo trình này giữ ràng buộc `0` crate ngoài (thuần `std`), [code/ch134/src/main.rs](./code/ch134/src/main.rs) dùng **SHA-256** (kiểm chứng theo vector chuẩn NIST) và dùng **SHA-1** thuần RFC 3174 duy nhất cho bắt tay WebSocket RFC 6455.

Mục tiêu học tập sau chương này:
- Hiện thực được bắt tay **RFC 6455** (`Sec-WebSocket-Accept`) và **URL Guard** thuần `std` không phụ thuộc crate ngoài.
- Biểu diễn được giao diện dưới dạng đồ thị ngữ nghĩa **`AxSnapshot`**, thoát thẻ chống breakout **`<gap:untrusted>`**, che trường nhạy cảm và tính sai phân tăng dần **`diff_ax_snapshots`**.
- Thiết lập được hàng rào đa lớp **`SecretVault`**, **`evaluate_action_gate`**, **`ComputerBranchSpec`** (`prod` fail-closed), **`FixedArgvInvocation`** và **`CuaSessionGuard`** (RAII cancel-on-drop).

---

## 1. Kiến trúc Ngữ nghĩa Layer L4 & RFC 6455 URL Guard

Trong [code/ch133/src/main.rs](./code/ch133/src/main.rs), `ExecutionTier` (`CUA-015`) đã xếp thứ bậc ưu tiên rõ ràng: chỉ dùng trình duyệt/desktop khi API có cấu trúc không tồn tại, và chỉ rơi về ảnh chụp màn hình (`ScreenshotFallback`) làm phương án cuối cùng. Khi buộc phải chạm vào GUI, luồng dữ liệu đi qua năm tầng bảo vệ nối tiếp nhau:

```text
  +----------------------+      validate_cua_url       +---------------------+
  |  URL / CDP Endpoint  | --------------------------> |   RFC 6455 / HTTP   |
  | (ws/wss/http/https)  |   chan file:/javascript:    |   sha1 + base64     |
  +----------------------+   chan user:pass@host       +---------------------+
                                                                 |
                                                                 v
  +----------------------+     render_spotlighted      +---------------------+
  |    W3C WebMCP /      | --------------------------> |    AxSnapshot T2    |
  | Permissions-Policy   |   che password/OTP/PIN      |  <gap:untrusted>    |
  +----------------------+   diff_ax_snapshots         +---------------------+
                                                                 |
                                                                 v
  +----------------------+   evaluate_action_gate      +---------------------+
  |  DestructiveGate &   | --------------------------> | FixedArgv OS Driver |
  |   CuaSessionGuard    |   Approval + Idempotency    | cam sh -c / cmd /c  |
  | (KillSwitch + Drop)  |   Rule-of-Two (T2 + egress) | allowlist + prod    |
  +----------------------+                             +---------------------+
```

Hai chi tiết kỹ thuật đáng chú ý của **`CUA-003`**:
1. `compute_ws_accept_key` nối `client_key` với GUID chuẩn `258EAFA5-E914-47DA-95CA-C5AB0DC85B11`, băm bằng `sha1` (RFC 3174) rồi mã hóa `base64_encode` (RFC 4648). Với khóa mẫu `"dGhlIHNhbXBsZSBub25jZQ=="` trong RFC 6455, đầu ra luôn chính xác là `"s3pPLMBiTxaQ9kYGzzhZRbK+xOo="`.
2. `validate_cua_url` chỉ cho phép `ws://`, `wss://`, `http://`, `https://`, đồng thời chặn cả các scheme nguy hiểm (`file:`, `javascript:`, `data:`, `chrome:`, `about:`) lẫn `userinfo` nhúng (`admin:secret@host`) để ngăn rò rỉ thông tin đăng nhập và tấn công nhầm máy chủ đích.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Tại sao `CUA-003` vẫn cấm SHA-1 cho biên lai ảnh chụp nhưng bắt buộc cài `sha1` thuần `std` trong `ch134`?

**Phân tích:** Giao thức bắt tay WebSocket **RFC 6455** quy định cứng `Sec-WebSocket-Accept = Base64(SHA-1(key || GUID))` chỉ để chứng minh máy chủ hiểu giao thức WebSocket (chống proxy HTTP cũ nhầm lẫn), không nhằm chống giả mạo mật mã học. Đối với kiểm tra tính toàn vẹn dữ liệu (`ScreenshotReceipt`, `CompiledMacro`), hệ thống luôn dùng hàm băm chống va chạm hiện đại (`SHA-256` trong `ch134`, `BLAKE3` trong GraphProtocol gốc).

</details>

---

## 2. AXTree Ngữ nghĩa, Spotlighting, W3C WebMCP & Sai phân Tăng dần

Mọi văn bản thu từ `AXUIElement` (macOS), `AT-SPI2` (Linux), `UIA` (Windows) hoặc DOM/WebMCP đều mang **`TrustTier::T2Untrusted`**. Để chặn prompt injection thoát khỏi ranh giới dữ liệu (`CUA-002`):
- Hàm `escape_untrusted_text` thay thế cả thẻ mở `<gap:untrusted>` lẫn thẻ đóng `</gap:untrusted>` trước khi bọc toàn bộ nội dung `AxSnapshot` và mô tả `WebMcpToolDescriptor`.
- Hàm `AxNode::is_sensitive()` nhận diện `AxRole::SecureTextField`, `input_type == "password"`, hoặc nhãn chứa `password`, `passcode`, `otp`, `pin`, `mật khẩu`, `secret`, `cvv` rồi thay thế giá trị bằng `[MASKED_SENSITIVE]` (`CUA-005`).
- `diff_ax_snapshots(prev, next)` (`CUA-013`) duyệt trên `BTreeMap<u64, &AxNode>` theo `handle` ổn định và khung tọa độ chuẩn hóa **`NormRect [0..=1000]`**, chỉ phát các mục `Changed`, `Removed`, `Added` thay vì gửi lại toàn bộ cây mỗi nhịp.

Với **W3C WebMCP (`CUA-004`)**, mỗi công cụ trình duyệt khai báo qua `navigator.modelContext` đi kèm bốn cờ chú thích `WebMcpAnnotations` (`read_only`, `consequential`, `destructive`, `untrusted_content`). Trước khi nạp danh sách công cụ từ một origin, hàm `parse_permissions_policy_allows_tools` đọc header HTTP `Permissions-Policy`: chỉ cần tồn tại chỉ thị `tools=()`, toàn bộ công cụ WebMCP trên trang đó bị vô hiệu hóa ngay lập tức.

---

## 3. SecretVault, DestructiveGate & Cô lập Máy tính (CUA-005..010)

Để agent có thể đăng nhập hoặc thao tác ứng dụng thật mà không phá hủy hệ thống, `ch134` tách biệt hoàn toàn dữ liệu bí mật khỏi ngữ cảnh suy luận và áp nguyên tắc **phê duyệt tối thiểu (`fail-closed`)**:

```rust,ignore
// ❌ PHẢN MẪU: Nhét thẳng mật khẩu vào prompt, gọi shell tự do và tự bấm "Delete".
fn unsafe_cua_step(password: &str) {
    println!("typing password={password}"); // Rò rỉ plaintext vào log!
    std::process::Command::new("sh")
        .args(["-c", "open /Applications/1Password.app"]) // Chạm secret manager + shell!
        .status()
        .unwrap(); // Vi phạm CUA-011 (panic trên hot path)!
}
```

```rust
// ✅ CHUẨN GAP CUA-005/006/008/009/011: Dùng SecretRef, ApprovalProof, fixed-argv và không unwrap.
pub fn safe_cua_flow(vault: &SecretVault, target: &AxNode) -> Result<MaskedActionLog, CuaError> {
    let req = ActionRequest {
        label: "Submit Login".to_string(),
        hotkey: None,
        webmcp_annotations: None,
        approval: Some(ApprovalProof {
            approver_id: "owner".to_string(),
            ticket_id: "AUTH-101".to_string(),
        }),
        idempotency_key: Some(IdempotencyKey("login-101".to_string())),
        rule_of_two: RuleOfTwoContext {
            trust_tier: TrustTier::T2Untrusted,
            causes_state_change: true,
            sends_external_egress: false,
        },
    };
    let _decision = evaluate_action_gate(&req, true)?;
    vault.type_secret(&SecretRef("app.login_pw".to_string()), target)
}
```

Ba chốt cô lập bắt buộc của nhánh `computer` (`CUA-008`, `CUA-009`, `CUA-016`):
1. **`allowed_apps` bắt buộc khác rỗng** và **denylist vô điều kiện** (không phân biệt hoa thường, bóc cả đường dẫn POSIX `/` lẫn Windows `\`): luôn từ chối 9 trình quản lý mật khẩu (`1password`, `bitwarden`, `keychain`, `keepass`, `keepassxc`, `dashlane`, `lastpass`, `gnome-keyring`, `kwallet`) và 14 shell/terminal (`bash`, `sh`, `zsh`, `fish`, `powershell`, `pwsh`, `cmd`, `cmd.exe`, `terminal`, `iterm`, `iterm2`, `alacritty`, `kitty`, `wezterm`).
2. **`prod` fail-closed**: Chế độ `CuaIsolationMode::LocalDesktop` đòi `allow_local_desktop = true` khi phát triển cục bộ; nhưng ngay khi `profile == "prod"`, **cả hai** đều bị từ chối cứng bằng `CuaError::ProdFailClosed`.
3. **`FixedArgvInvocation` cấm shell wrapper**: Từ chối cả tên chương trình shell lẫn các cờ `-c`, `/c`, `-command` kể cả khi bọc sau binary tùy chỉnh.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Vì sao `evaluate_action_gate` (`CUA-006`) đòi **cả** `ApprovalProof` lẫn `IdempotencyKey` cho thao tác chuyển khoản hoặc xóa bảng, ngay cả khi nguồn gốc là `TrustTier::T0Trusted`?

**Phân tích:** `ApprovalProof` xác nhận con người đồng ý thực hiện hành động nguy hiểm *một lần*; nhưng nếu mạng chập chờn khiến agent gửi lại cùng yêu cầu đó lần hai, thiếu `IdempotencyKey` sẽ dẫn tới **xóa hoặc chuyển tiền hai lần**. Và nếu dữ liệu đầu vào xuất phát từ `T2Untrusted` kèm thay đổi trạng thái hoặc egress, cơ chế *Rule-of-Two* nâng mức cảnh báo lên `CuaError::RuleOfTwoEscalationRequired`.

</details>

---

## 4. Ảnh chụp Opt-in, Ngân sách RAII & Biên dịch Macro Tất định

Ba cơ chế cuối khép kín vòng đời thực thi của một phiên Computer Use:
- **Ảnh chụp màn hình opt-in (`CUA-007`)**: `ScreenshotPolicy::default()` luôn đặt `allow_screenshots = false`, giới hạn `2 MiB` mặc định và kẹp trần tuyệt đối `16 MiB`. Mỗi `ScreenshotReceipt` gắn `cacheable: false` (khớp với `CUA-014` ở [Chương 133](./chuong_133.md)) và chỉ sinh `MarkOverlay` tất định khi bật `set_of_mark`.
- **Ngân sách & RAII cancel-on-drop (`CUA-010`)**: `SessionBudget` kẹp cứng `max_actions_per_session` trong `[1..=10_000]` (mặc định `100`) và `session_timeout_ms` trong `[1_000..=300_000]` (mặc định `30_000`). Nếu luồng kết thúc sớm mà chưa gọi `mark_completed()`, `impl Drop for CuaSessionGuard` tự động kích hoạt `KillSwitch` nguyên tử để dừng ngay mọi hành động đang chờ.
- **Biên dịch Macro tất định (`CUA-012`)**: `compile_macro` chuyển ghi chép phiên thành chuỗi bước chuẩn hóa có mã băm `digest` ổn định, **tước sạch mọi secret literal** (giữ lại `SecretRef(...)`) và bảo toàn hai cờ `cedar_gate_required = true` cùng `cua006_approval_required` trên từng bước.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Điều gì xảy ra nếu một nhánh macro chứa bước `Click { label: "Delete Old Draft" }` được biên dịch lại để chạy tự động qua `compile_macro`? Cổng `CUA-006` có bị bỏ qua vì macro đã chạy qua một lần trước đó không?

**Phân tích:** Không. Trong `compile_macro`, `cua006_approval_required` được tính lại trực tiếp bằng `is_destructive_label(label)` và `cedar_gate_required` luôn đặt `true`. Biên dịch macro chỉ giúp loại bỏ vòng lặp khám phá UI chậm chạp và tước sạch bí mật plaintext, tuyệt đối **không** được phép hạ cấp bất kỳ hàng rào bảo mật nào.

</details>

### Bản vá bảo mật Milestone M20 (GAP v1.5.1): URL, Hotkey, Spotlighting & Approval V2

Bản vá **`GAP v1.5.1` (`M20`, `13de0d9`, `111c22b`, `0827cd7`)** gia cố trực tiếp cả trình duyệt lẫn máy tính:
1. **Chặn ký tự điều khiển và `\` trong URL (`validate_cua_url`)**: từ chối mọi byte `< 0x20`, `0x7f` (CRLF, NUL, tab) và dấu `\` để ngăn CRLF smuggling hoặc nhầm lẫn authority.
2. **Chuẩn hóa phím tắt `canonicalize_hotkey`**: tách cả `+` lẫn `-`, quy đổi đồng nghĩa (`command`/`super`/`win` -> `meta`, `del` -> `delete`, `bksp` -> `backspace`) rồi sắp xếp trước khi so khớp, chặn hoàn toàn việc đảo thứ tự như `Delete+Control+Option`.
3. **Escape toàn diện `<gap:untrusted source="...">` (`spotlight_with_source`)**: escape mọi dấu `<`/`>` trong thân (chặn biến thể chữ hoa `</GAP:UNTRUSTED>`) và escape `&`, `"`, `<`, `>` ở thuộc tính `source`.
4. **Nâng cấp `gap-approval-v2` (`ApprovalProofV2`, `validate_approval_v2`)**: ràng buộc chặt `tenant_id`, `branch_id`, `operation`, `args_hash`, `idempotency_key` cùng cửa sổ TTL `±300s` bằng so sánh thời gian hằng (ghi chú: bản upstream dùng chữ ký **Ed25519**, bản thuần `std` minh họa bằng keyed SHA-256 MAC).
5. **Tương thích SDL/Seatbelt upstream**: `gap-ngc-computer` đồng bộ đầu ra phẳng nhiều dòng (`[ComputerWindow!]!` / `[ComputerAxNode!]!`) và camelCase `AxNode`; macOS Seatbelt thêm luật `(literal "/")` để tránh `dyld` bị `SIGABRT` khi khởi chạy trong cô lập deny-default.

---

## Bảng lỗi thường gặp & Cách xử lý

| Mã lỗi (`CuaError`) | Nguyên nhân gốc rễ | Cách khắc phục chuẩn GAP v1.5.1 |
|---|---|---|
| `ForbiddenScheme` / `UserinfoNotAllowed` | URL CDP chứa `file:`, `javascript:`, `data:` hoặc `user:pass@` | Chỉ dùng `ws://`, `wss://`, `http://`, `https://` không nhúng userinfo |
| `CoordOutOfRange` | Tọa độ khung vượt biên `[0..=1000]` | Chuẩn hóa tọa độ theo kích thước cửa sổ thực tế trước khi tạo `NormRect` |
| `DestructiveApprovalRequired` / `IdempotencyKeyRequired` | Nhấp nút phá hủy, WebMCP nguy hiểm hoặc phím tắt mà thiếu vé duyệt/khóa | Đính kèm đủ `ApprovalProof` và `IdempotencyKey` khác rỗng (`CUA-006`) |
| `RuleOfTwoEscalationRequired` | Kết hợp nội dung `T2Untrusted` với thay đổi trạng thái hoặc egress | Tách tác vụ hoặc xin phê duyệt tường minh từ con người |
| `DeniedApp` / `ProdFailClosed` | Đưa shell/password manager vào `allowed_apps` hoặc bật `LocalDesktop` ở `prod` | Xóa app bị cấm và giữ `CuaIsolationMode::Sandboxed`, `allow_local_desktop = false` |
| `ShellInvocationForbidden` | Dùng `sh`, `cmd.exe`, `pwsh` hoặc cờ `-c` / `/c` / `-Command` | Truyền trực tiếp binary helper và danh sách đối số cố định (`CUA-009`) |
| `ScreenshotsDisabled` / `ScreenshotTooLarge` | Chụp ảnh khi chưa opt-in hoặc kích thước vượt `2 MiB` / `16 MiB` | Ưu tiên `AxSnapshot` / WebMCP; chỉ bật `allow_screenshots` khi bắt buộc |
| `BudgetExceeded` / `SessionCancelled` | Vượt quá giới hạn hành động/timeout hoặc `KillSwitch` đã bật | Chia nhỏ nhiệm vụ và hoàn tất `mark_completed()` đúng hạn |

---

## Bài tập thực hành

### Bài tập 1: Kiểm tra an toàn URL và tạo `Sec-WebSocket-Accept` (`CUA-003`)

Viết hàm `prepare_cdp_handshake(ws_url: &str, client_key: &str) -> Result<String, CuaError>` dùng `validate_cua_url(ws_url)` (từ chối nếu không phải scheme `ws` hoặc `wss`) và trả về khóa `compute_ws_accept_key(client_key)`.

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn prepare_cdp_handshake(ws_url: &str, client_key: &str) -> Result<String, CuaError> {
    let parsed = validate_cua_url(ws_url)?;
    if parsed.scheme != "ws" && parsed.scheme != "wss" {
        return Err(CuaError::ForbiddenScheme(parsed.scheme));
    }
    Ok(compute_ws_accept_key(client_key))
}

#[cfg(test)]
mod ex1_tests {
    use super::*;

    #[test]
    fn cdp_handshake_validates_ws_scheme_and_rfc6455_key() {
        let key = prepare_cdp_handshake(
            "ws://127.0.0.1:9222/devtools/browser/1",
            "dGhlIHNhbXBsZSBub25jZQ==",
        )
        .unwrap();
        assert_eq!(key, "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        assert!(matches!(
            prepare_cdp_handshake("https://127.0.0.1:9222/json", "abc"),
            Err(CuaError::ForbiddenScheme(_))
        ));
    }
}
```

</details>

### Bài tập 2: Lọc danh sách công cụ WebMCP an toàn theo `Permissions-Policy` (`CUA-004`)

Viết hàm `allowed_webmcp_tools(policy_header: &str, tools: &[WebMcpToolDescriptor]) -> Vec<String>` trả về danh sách rỗng nếu `parse_permissions_policy_allows_tools` là `false`, ngược lại chỉ giữ lại tên các công cụ thỏa mãn `annotations.read_only && !annotations.destructive` (đã sắp xếp tăng dần).

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn allowed_webmcp_tools(
    policy_header: &str,
    tools: &[WebMcpToolDescriptor],
) -> Vec<String> {
    if !parse_permissions_policy_allows_tools(policy_header) {
        return Vec::new();
    }
    let mut names: Vec<String> = tools
        .iter()
        .filter(|t| t.annotations.read_only && !t.annotations.destructive)
        .map(|t| t.name.clone())
        .collect();
    names.sort();
    names
}

#[cfg(test)]
mod ex2_tests {
    use super::*;

    #[test]
    fn webmcp_filter_respects_permissions_policy_and_readonly() {
        let tools = vec![
            WebMcpToolDescriptor {
                name: "search.query".into(),
                description: "Read-only search".into(),
                annotations: WebMcpAnnotations {
                    read_only: true,
                    consequential: false,
                    destructive: false,
                    untrusted_content: true,
                },
            },
            WebMcpToolDescriptor {
                name: "account.delete".into(),
                description: "Delete account".into(),
                annotations: WebMcpAnnotations {
                    read_only: false,
                    consequential: true,
                    destructive: true,
                    untrusted_content: true,
                },
            },
        ];
        assert!(allowed_webmcp_tools("tools=()", &tools).is_empty());
        assert_eq!(
            allowed_webmcp_tools("tools=(self)", &tools),
            vec!["search.query"]
        );
    }
}
```

</details>

### Bài tập 3: Kiểm toán danh sách nhánh Computer Use trước khi phát hành `prod` (`CUA-008`, `CUA-016`)

Viết hàm `prod_ready_branch_names(branches: &[ComputerBranchSpec]) -> Vec<String>` sử dụng `validate_cua_branch(b, "prod")` để chỉ trả về tên các nhánh khỏe mạnh ở môi trường `prod`.

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn prod_ready_branch_names(branches: &[ComputerBranchSpec]) -> Vec<String> {
    branches
        .iter()
        .filter(|b| validate_cua_branch(b, "prod").is_ok())
        .map(|b| b.name.clone())
        .collect()
}

#[cfg(test)]
mod ex3_tests {
    use super::*;

    #[test]
    fn filters_out_local_desktop_and_denied_apps_in_prod() {
        let specs = vec![
            ComputerBranchSpec {
                name: "docs_sandbox".into(),
                protocol: BranchProtocol::Browser,
                isolation: CuaIsolationMode::Sandboxed,
                allow_local_desktop: false,
                allowed_apps: vec!["chromium".into()],
            },
            ComputerBranchSpec {
                name: "local_admin".into(),
                protocol: BranchProtocol::Computer,
                isolation: CuaIsolationMode::LocalDesktop,
                allow_local_desktop: true,
                allowed_apps: vec!["finder".into()],
            },
            ComputerBranchSpec {
                name: "keychain_reader".into(),
                protocol: BranchProtocol::Computer,
                isolation: CuaIsolationMode::Sandboxed,
                allow_local_desktop: false,
                allowed_apps: vec!["Keychain".into()],
            },
        ];
        assert_eq!(prod_ready_branch_names(&specs), vec!["docs_sandbox"]);
    }
}
```

</details>

---

## Tài liệu gốc & Đọc thêm

1. `vnknowledge2014/GraphProtocol` (`GAP v1.5.1` / Milestones M19–M20, Apache-2.0) — *`spec/19-computer-use.md` (`CUA-001..016`), `ADR-055`, `ADR-056`, `gap-approval-v2` & M20 Adapter Hardening*.
2. IETF RFC 6455 (*The WebSocket Protocol*), RFC 3174 (*US Secure Hash Algorithm 1*) & RFC 4648 (*Base64*).
3. W3C WebMCP (`navigator.modelContext`) & HTTP `Permissions-Policy` (`tools=()`).
4. Quay lại các chương trước trong Chủ đề 33: [Chương 130](./chuong_130.md), [Chương 131](./chuong_131.md), [Chương 132](./chuong_132.md), [Chương 133](./chuong_133.md).
