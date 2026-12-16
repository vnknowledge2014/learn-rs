#![forbid(unsafe_code)]

//! Chương trình thực chiến Chương 24: Chế tạo và ứng dụng Bộ ba Procedural Macros
//!
//! Tất cả ba macro thủ tục (`SecurityAudit`, `require_role`, `config!`) đều được
//! biên dịch từ crate `ch24_macros` (`proc-macro = true`) dựa trên `syn` + `quote`.

use std::collections::BTreeMap;
use std::fmt;

use ch24_macros::{SecurityAudit, config, require_role};

// ============================================================================
// 1. CUSTOM DERIVE + HELPER ATTRIBUTES: #[derive(SecurityAudit)] / #[audit(...)]
// ============================================================================

/// Giao ước xuất nhật ký kiểm toán an toàn do `#[derive(SecurityAudit)]` tự động cài đặt.
///
/// Do giới hạn của crate `proc-macro = true` (không được xuất trait thường),
/// trait này nằm ở crate ứng dụng `ch24`.
pub trait SecurityAudit {
    /// Trả về danh sách `(nhãn_trường, giá_trị_an_toàn)` theo thứ tự khai báo.
    fn audit_fields(&self) -> Vec<(&'static str, String)>;

    /// Trả về tên kiểu thực thể được trích từ AST lúc biên dịch.
    fn entity_kind() -> &'static str;

    /// Định dạng bản ghi kiểm toán thành một dòng văn bản tất định.
    fn format_audit_line(&self) -> String {
        let pairs: Vec<String> = self
            .audit_fields()
            .into_iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        format!("[{}] {}", Self::entity_kind(), pairs.join(", "))
    }
}

/// Struct đặt tên dùng đầy đủ 4 chế độ của `#[audit(...)]`:
/// mặc định (`Plain`), `mask_last4`, `rename`, `sensitive`, và `skip`.
#[derive(SecurityAudit)]
pub struct BankAccount {
    #[audit(mask_last4)]
    pub account_number: String,
    #[audit(rename = "chu_tai_khoan")]
    pub account_owner: String,
    #[audit(sensitive)]
    pub pin_code: String,
    #[audit(skip)]
    pub internal_note: String,
}

/// Kiểu bọc khóa mật mã cố ý KHÔNG cài `Debug` hay `Display` để ngăn vô tình in ra log.
/// Chứng minh `#[audit(sensitive)]` và `#[audit(skip)]` không áp đặt ràng buộc `Display`.
pub struct SecretKeyMaterial([u8; 4]);

impl SecretKeyMaterial {
    pub const fn new(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    pub const fn byte_len(&self) -> usize {
        self.0.len()
    }
}

#[derive(SecurityAudit)]
pub struct VaultSession {
    pub session_id: String,
    #[audit(sensitive)]
    pub master_key: SecretKeyMaterial,
    #[audit(skip)]
    pub ephemeral_scratch: SecretKeyMaterial,
}

/// Tuple struct chứng minh `#[derive(SecurityAudit)]` xử lý cả `Fields::Unnamed`
/// thông qua `syn::Fields::members()`, hỗ trợ `mask_last4` và `rename` trên trường chỉ số `0`.
#[derive(SecurityAudit)]
pub struct ApiToken(
    #[audit(mask_last4)]
    #[audit(rename = "token_mask")]
    pub String,
    pub u32,
);

/// Unit struct không chứa trường nào -> trả về danh sách trường rỗng.
#[derive(SecurityAudit)]
pub struct UnitPing;

/// Struct tổng quát chứng minh `ast.generics.split_for_impl()` bảo toàn tham số kiểu `T`.
#[derive(SecurityAudit)]
pub struct AuditEnvelope<T: fmt::Display> {
    pub trace_id: String,
    pub payload: T,
    #[audit(skip)]
    pub internal_tag: &'static str,
}

/// Struct mang vòng đời `'a` chứng minh `split_for_impl()` bảo toàn lifetime.
#[derive(SecurityAudit)]
pub struct BorrowedEvent<'a> {
    pub actor: &'a str,
    #[audit(sensitive)]
    pub auth_header: &'a str,
}

/// Struct kiểm chứng `mask_last4` trên chuỗi Unicode đa byte tiếng Việt.
#[derive(SecurityAudit)]
pub struct CustomerMaskSample {
    #[audit(mask_last4)]
    pub display_name: String,
}

/// Struct có toàn bộ trường đều `#[audit(skip)]` -> `audit_fields()` phải rỗng.
#[derive(SecurityAudit)]
pub struct VaultAllSkipped {
    #[audit(skip)]
    pub raw_blob: String,
}

// ============================================================================
// 2. ATTRIBUTE-LIKE MACRO: #[require_role(...)] BỌC HÀM & PHƯƠNG THỨC
// ============================================================================

/// Lỗi chính sách phân quyền/nghiệp vụ có thể khởi tạo từ `&'static str`
/// để tương thích với mã sinh ra bởi `#[require_role]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyError {
    pub message: String,
}

impl From<&'static str> for PolicyError {
    fn from(message: &'static str) -> Self {
        Self {
            message: message.to_string(),
        }
    }
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for PolicyError {}

/// Biên nhận giao dịch phát hành sau khi kiểm soát vai trò và nghiệp vụ thành công.
#[derive(Debug, Clone, PartialEq, Eq, SecurityAudit)]
pub struct TransferReceipt {
    pub tx_id: String,
    pub amount_vnd: u64,
    #[audit(rename = "approver_role")]
    pub approved_by: String,
}

/// Chỉ cho phép `admin` hoặc `owner`. Vai trò ngoài danh sách bị trả `Err`
/// trước khi bất kỳ kiểm tra hay thay đổi trạng thái nào trong thân hàm được chạy.
#[require_role("admin", "owner")]
pub fn safe_transfer(
    sender: &str,
    recipient: &str,
    amount_vnd: u64,
    role: &str,
) -> Result<String, &'static str> {
    if sender.trim().is_empty() || recipient.trim().is_empty() {
        return Err("Tài khoản gửi và nhận không được rỗng");
    }
    if amount_vnd == 0 {
        return Err("Số tiền chuyển phải lớn hơn 0");
    }
    let _ = role;
    let transaction_id = "GD-99882233";
    Ok(format!(
        "Chuyển {amount_vnd} VND từ {sender} tới {recipient} thành công (Mã: {transaction_id})"
    ))
}

/// Minh họa `#[require_role]` kết hợp kiểu lỗi miền `PolicyError` thông qua `From<&'static str>`.
#[require_role("security_officer", "admin")]
pub fn rotate_vault_key(key_id: &str, role: &str) -> Result<TransferReceipt, PolicyError> {
    if key_id.trim().is_empty() {
        return Err(PolicyError::from("Mã khóa không được để trống"));
    }
    Ok(TransferReceipt {
        tx_id: format!("ROTATE-{key_id}"),
        amount_vnd: 0,
        approved_by: role.to_string(),
    })
}

/// Minh họa `#[require_role]` hoạt động trực tiếp trên phương thức `&self` bên trong `impl`.
pub struct SecurityGateway {
    pub gateway_id: String,
}

impl SecurityGateway {
    #[require_role("operator", "admin")]
    pub fn unlock_port(&self, port: u16, role: &str) -> Result<String, PolicyError> {
        if port == 0 {
            return Err(PolicyError::from("Cổng mạng 0 không hợp lệ"));
        }
        Ok(format!(
            "Gateway {} đã mở cổng {} theo lệnh của {}",
            self.gateway_id, port, role
        ))
    }
}

/// Minh họa hàm được gắn `#[require_role]` vẫn sử dụng bình thường biến `role`
/// trong thân hàm và trả về `Result<String, String>`.
#[require_role("auditor")]
pub fn inspect_audit_trail(actor: &str, role: &str) -> Result<String, String> {
    Ok(format!(
        "Kiểm toán `{actor}` được chấp thuận bởi vai trò `{role}`"
    ))
}

/// Hàm đếm dùng trong kiểm thử để chứng minh thân hàm KHÔNG BAO GIỜ chạy khi bị chặn vai trò.
#[require_role("admin")]
pub fn count_authorized_call(counter: &mut usize, role: &str) -> Result<usize, &'static str> {
    let _ = role;
    *counter += 1;
    Ok(*counter)
}

// ============================================================================
// 3. FUNCTION-LIKE MACRO: config! { ... } — DSL CẤU HÌNH KIỂM TRA LÚC BIÊN DỊCH
// ============================================================================

/// Nếu viết khóa chữ thường (`timeout = 30;`), trùng khóa (`PORT = 80; PORT = 443;`),
/// hoặc vượt miền (`PORT = 70000 in 1..=65535;`), trình biên dịch sẽ từ chối ngay lúc build.
pub fn load_config() -> BTreeMap<&'static str, i64> {
    config! {
        TIMEOUT_SECS = 30 in 1..=300;
        MAX_RETRY = 3 in 0..=10;
        PORT = 8443 in 1..=65535;
        CLOCK_SKEW_OFFSET = -5 in -60..=60;
        MAX_TRANSFER_VND = 50_000_000 in 1_000..=1_000_000_000;
    }
}

/// Trường hợp biên: khối DSL rỗng phải sinh `BTreeMap::new()` sạch sẽ không cảnh báo `mut`.
pub fn load_empty_config() -> BTreeMap<&'static str, i64> {
    config! {}
}

/// Trường hợp biên: hỗ trợ literal thập lục phân (`0x10`), dấu `_`, `i64::MIN` và bỏ qua `in`.
pub fn load_boundary_config() -> BTreeMap<&'static str, i64> {
    config! {
        HEX_FLAGS = 0x10 in 0..=255;
        PLAIN_LIMIT = 1_000;
        MIN_SENTINEL = -9223372036854775808;
    }
}

/// Điều phối kết hợp cả ba macro: đối chiếu hạn mức từ `config!`, xác thực vai trò
/// qua `#[require_role]` và xuất bản ghi ẩn danh qua `#[derive(SecurityAudit)]`.
pub fn evaluate_transfer_policy(
    account: &BankAccount,
    role: &str,
    amount_vnd: u64,
    cfg: &BTreeMap<&'static str, i64>,
) -> Result<(String, String), PolicyError> {
    let max_allowed = u64::try_from(cfg.get("MAX_TRANSFER_VND").copied().unwrap_or(0))
        .map_err(|_| PolicyError::from("Cấu hình MAX_TRANSFER_VND không hợp lệ"))?;
    if amount_vnd > max_allowed {
        return Err(PolicyError {
            message: format!("Vượt hạn mức giao dịch tối đa: {amount_vnd} > {max_allowed}"),
        });
    }
    let receipt = safe_transfer(&account.account_owner, "KhoBạc-01", amount_vnd, role)
        .map_err(PolicyError::from)?;
    Ok((receipt, account.format_audit_line()))
}

// ============================================================================
// CHƯƠNG TRÌNH THỰC THI CHÍNH
// ============================================================================

fn main() {
    println!("============================================================");
    println!("   CHẾ TẠO VÀ ỨNG DỤNG BỘ BA PROCEDURAL MACROS (RUST 2024)  ");
    println!("============================================================");

    let account = BankAccount {
        account_number: String::from("1900-8888-9999"),
        account_owner: String::from("Nguyễn Văn An"),
        pin_code: String::from("SecretPin1234"),
        internal_note: String::from("khách VIP nội bộ"),
    };
    let session = VaultSession {
        session_id: String::from("SESS-01"),
        master_key: SecretKeyMaterial::new([0xDE, 0xAD, 0xBE, 0xEF]),
        ephemeral_scratch: SecretKeyMaterial::new([1, 2, 3, 4]),
    };
    let token = ApiToken(String::from("tok_live_98765432"), 600);
    let ping = UnitPing;
    let envelope = AuditEnvelope {
        trace_id: String::from("TR-001"),
        payload: 42_u64,
        internal_tag: "internal-only",
    };
    let borrowed = BorrowedEvent {
        actor: "auth-gateway",
        auth_header: "Bearer secret-token",
    };
    let vn_mask = CustomerMaskSample {
        display_name: String::from("Nguyễn"),
    };
    let skipped = VaultAllSkipped {
        raw_blob: String::from("top-secret-blob"),
    };

    println!("\n1. Custom Derive [SecurityAudit]:");
    println!(
        "  {} (ẩn {} ký tự ghi chú nội bộ)",
        account.format_audit_line(),
        account.internal_note.chars().count()
    );
    println!(
        "  {} (master={}B, scratch={}B)",
        session.format_audit_line(),
        session.master_key.byte_len(),
        session.ephemeral_scratch.byte_len()
    );
    println!("  {}", token.format_audit_line());
    println!("  {}", ping.format_audit_line());
    println!(
        "  {} (bỏ qua tag: {})",
        envelope.format_audit_line(),
        envelope.internal_tag
    );
    println!("  {}", borrowed.format_audit_line());
    println!("  {}", vn_mask.format_audit_line());
    println!(
        "  {} (raw_blob={}B đã ẩn hoàn toàn)",
        skipped.format_audit_line(),
        skipped.raw_blob.len()
    );

    println!("\n2. Attribute-like Macro [#[require_role]]:");
    let cfg = load_config();
    match evaluate_transfer_policy(&account, "owner", 5_000_000, &cfg) {
        Ok((msg, audit)) => println!("  [OK] {msg}\n  [AUDIT] {audit}"),
        Err(err) => println!("  [LỖI] {err}"),
    }
    match safe_transfer("Nguyễn Văn An", "TàiKhoảnLạ", 999_000, "guest") {
        Ok(msg) => println!("  [CẢNH BÁO] {msg}"),
        Err(reason) => println!("  [CHẶN ĐÚNG] {reason}"),
    }
    if let Ok(receipt) = rotate_vault_key("K-2026", "security_officer") {
        println!("  [ROTATE] {}", receipt.format_audit_line());
    }
    let gateway = SecurityGateway {
        gateway_id: String::from("GW-HN-01"),
    };
    if let Ok(msg) = gateway.unlock_port(8443, "operator") {
        println!("  [GATEWAY] {msg}");
    }
    if let Ok(trail) = inspect_audit_trail("gateway", "auditor") {
        println!("  [TRAIL] {trail}");
    }
    let mut counter = 0usize;
    let _ = count_authorized_call(&mut counter, "guest");
    let _ = count_authorized_call(&mut counter, "admin");
    println!("  [COUNTER] số lần gọi hợp lệ = {counter}");

    println!("\n3. Function-like DSL Macro [config!]:");
    for (k, v) in &cfg {
        println!("  {k} = {v}");
    }
    println!(
        "  empty_len={}, boundary_len={}",
        load_empty_config().len(),
        load_boundary_config().len()
    );
}

// ============================================================================
// KIỂM THỬ: >= 20 UNIT TESTS BAO PHỦ HAPPY PATH, BIÊN, BẤT BIẾN VÀ LỖI
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_account() -> BankAccount {
        BankAccount {
            account_number: String::from("1900-8888-9999"),
            account_owner: String::from("Nguyễn Văn An"),
            pin_code: String::from("0000"),
            internal_note: String::from("bí mật nội bộ"),
        }
    }

    #[test]
    fn test_01_derive_masks_last4_renames_sensitive_and_drops_skipped() {
        let fields = sample_account().audit_fields();
        assert_eq!(
            fields,
            vec![
                ("account_number", String::from("****9999")),
                ("chu_tai_khoan", String::from("Nguyễn Văn An")),
                ("pin_code", String::from("***ĐÃ ẨN***")),
            ]
        );
        assert!(
            fields
                .iter()
                .all(|(_, v)| !v.contains("1900") && v != "0000" && !v.contains("bí mật"))
        );
    }

    #[test]
    fn test_02_derive_entity_kind_and_format_line() {
        assert_eq!(BankAccount::entity_kind(), "BankAccount");
        let line = sample_account().format_audit_line();
        assert!(line.starts_with("[BankAccount] "));
        assert!(line.contains("account_number=****9999"));
        assert!(line.contains("chu_tai_khoan=Nguyễn Văn An"));
    }

    #[test]
    fn test_03_derive_mask_last4_short_and_unicode_strings() {
        let short = CustomerMaskSample {
            display_name: String::from("ABCD"),
        };
        assert_eq!(
            short.audit_fields(),
            vec![("display_name", String::from("****"))]
        );

        let empty = CustomerMaskSample {
            display_name: String::new(),
        };
        assert_eq!(
            empty.audit_fields(),
            vec![("display_name", String::from("****"))]
        );

        let vn = CustomerMaskSample {
            display_name: String::from("Nguyễn"),
        };
        assert_eq!(
            vn.audit_fields(),
            vec![("display_name", String::from("****uyễn"))]
        );
    }

    #[test]
    fn test_04_derive_allows_non_display_fields_when_sensitive_or_skipped() {
        let session = VaultSession {
            session_id: String::from("S-42"),
            master_key: SecretKeyMaterial::new([9, 8, 7, 6]),
            ephemeral_scratch: SecretKeyMaterial::new([0, 0, 0, 0]),
        };
        assert_eq!(session.master_key.byte_len(), 4);
        assert_eq!(
            session.audit_fields(),
            vec![
                ("session_id", String::from("S-42")),
                ("master_key", String::from("***ĐÃ ẨN***")),
            ]
        );
    }

    #[test]
    fn test_05_derive_supports_tuple_struct_with_rename_and_mask() {
        let tok = ApiToken(String::from("tok_live_98765432"), 600);
        assert_eq!(ApiToken::entity_kind(), "ApiToken");
        assert_eq!(
            tok.audit_fields(),
            vec![
                ("token_mask", String::from("****5432")),
                ("1", String::from("600")),
            ]
        );
    }

    #[test]
    fn test_06_derive_supports_unit_struct() {
        let ping = UnitPing;
        assert_eq!(UnitPing::entity_kind(), "UnitPing");
        assert!(ping.audit_fields().is_empty());
        assert_eq!(ping.format_audit_line(), "[UnitPing] ");
    }

    #[test]
    fn test_07_derive_preserves_generics_via_split_for_impl() {
        let env = AuditEnvelope {
            trace_id: String::from("TR-99"),
            payload: 42_u64,
            internal_tag: "hidden",
        };
        assert_eq!(AuditEnvelope::<u64>::entity_kind(), "AuditEnvelope");
        assert_eq!(
            env.audit_fields(),
            vec![
                ("trace_id", String::from("TR-99")),
                ("payload", String::from("42")),
            ]
        );
    }

    #[test]
    fn test_08_derive_preserves_lifetimes_via_split_for_impl() {
        let ev = BorrowedEvent {
            actor: "service-a",
            auth_header: "Bearer secret",
        };
        assert_eq!(BorrowedEvent::entity_kind(), "BorrowedEvent");
        assert_eq!(
            ev.audit_fields(),
            vec![
                ("actor", String::from("service-a")),
                ("auth_header", String::from("***ĐÃ ẨN***")),
            ]
        );
    }

    #[test]
    fn test_09_attribute_allows_authorized_roles_and_executes_body() {
        let admin_res = safe_transfer("An", "Bình", 250_000, "admin");
        let owner_res = safe_transfer("An", "Bình", 250_000, "owner");
        assert!(admin_res.is_ok());
        assert!(owner_res.is_ok());
        assert!(admin_res.unwrap().contains("250000 VND"));
    }

    #[test]
    fn test_10_attribute_blocks_unauthorized_role_before_side_effects() {
        let mut calls = 0usize;
        let err = count_authorized_call(&mut calls, "guest").unwrap_err();
        assert!(err.contains("Từ chối truy cập `count_authorized_call`"));
        assert_eq!(calls, 0);

        let ok = count_authorized_call(&mut calls, "admin").unwrap();
        assert_eq!(ok, 1);
        assert_eq!(calls, 1);
    }

    #[test]
    fn test_11_attribute_preserves_business_validation_after_role_passes() {
        assert_eq!(
            safe_transfer("", "B", 100, "admin").unwrap_err(),
            "Tài khoản gửi và nhận không được rỗng"
        );
        assert_eq!(
            safe_transfer("A", "B", 0, "owner").unwrap_err(),
            "Số tiền chuyển phải lớn hơn 0"
        );
    }

    #[test]
    fn test_12_attribute_works_with_custom_policy_error_type() {
        let ok = rotate_vault_key("KEY-2026", "security_officer").unwrap();
        assert_eq!(TransferReceipt::entity_kind(), "TransferReceipt");
        assert_eq!(
            ok.audit_fields(),
            vec![
                ("tx_id", String::from("ROTATE-KEY-2026")),
                ("amount_vnd", String::from("0")),
                ("approver_role", String::from("security_officer")),
            ]
        );

        let err = rotate_vault_key("KEY-2026", "intern").unwrap_err();
        assert!(err.message.contains("Từ chối truy cập `rotate_vault_key`"));
    }

    #[test]
    fn test_13_attribute_works_on_impl_methods_with_self_receiver() {
        let gw = SecurityGateway {
            gateway_id: String::from("GW-HN-01"),
        };
        let ok = gw.unlock_port(8443, "operator").unwrap();
        assert!(ok.contains("GW-HN-01"));
        assert!(ok.contains("8443"));

        let bad_port = gw.unlock_port(0, "admin").unwrap_err();
        assert_eq!(bad_port.message, "Cổng mạng 0 không hợp lệ");

        let denied = gw.unlock_port(8443, "viewer").unwrap_err();
        assert!(denied.message.contains("Từ chối truy cập `unlock_port`"));
    }

    #[test]
    fn test_14_attribute_preserves_role_variable_for_function_body() {
        let ok = inspect_audit_trail("service-pay", "auditor").unwrap();
        assert_eq!(
            ok,
            "Kiểm toán `service-pay` được chấp thuận bởi vai trò `auditor`"
        );
        let denied = inspect_audit_trail("service-pay", "admin").unwrap_err();
        assert!(denied.contains("Từ chối truy cập `inspect_audit_trail`"));
    }

    #[test]
    fn test_15_attribute_role_match_is_exact_and_case_sensitive() {
        assert!(safe_transfer("A", "B", 10, "ADMIN").is_err());
        assert!(safe_transfer("A", "B", 10, "admin ").is_err());
        assert!(safe_transfer("A", "B", 10, "").is_err());
    }

    #[test]
    fn test_16_config_macro_builds_sorted_btreemap_with_signed_values() {
        let cfg = load_config();
        assert_eq!(cfg.len(), 5);
        assert_eq!(cfg["TIMEOUT_SECS"], 30);
        assert_eq!(cfg["MAX_RETRY"], 3);
        assert_eq!(cfg["PORT"], 8443);
        assert_eq!(cfg["CLOCK_SKEW_OFFSET"], -5);
        assert_eq!(cfg["MAX_TRANSFER_VND"], 50_000_000);

        let keys: Vec<&str> = cfg.keys().copied().collect();
        assert_eq!(
            keys,
            vec![
                "CLOCK_SKEW_OFFSET",
                "MAX_RETRY",
                "MAX_TRANSFER_VND",
                "PORT",
                "TIMEOUT_SECS",
            ]
        );
    }

    #[test]
    fn test_17_config_macro_empty_dsl_returns_empty_map() {
        let empty = load_empty_config();
        assert!(empty.is_empty());
    }

    #[test]
    fn test_18_config_macro_supports_hex_underscores_and_i64_min() {
        let cfg = load_boundary_config();
        assert_eq!(cfg["HEX_FLAGS"], 16);
        assert_eq!(cfg["PLAIN_LIMIT"], 1_000);
        assert_eq!(cfg["MIN_SENTINEL"], i64::MIN);
    }

    #[test]
    fn test_19_pipeline_allows_valid_policy_and_masks_audit() {
        let cfg = load_config();
        let acc = sample_account();
        let (receipt, audit) = evaluate_transfer_policy(&acc, "owner", 1_000_000, &cfg).unwrap();
        assert!(receipt.contains("1000000 VND"));
        assert!(audit.contains("account_number=****9999"));
        assert!(audit.contains("pin_code=***ĐÃ ẨN***"));
        assert!(!audit.contains("bí mật"));
    }

    #[test]
    fn test_20_pipeline_enforces_config_limit_and_rbac_together() {
        let cfg = load_config();
        let acc = sample_account();

        let over_limit = evaluate_transfer_policy(&acc, "owner", 100_000_000, &cfg).unwrap_err();
        assert!(over_limit.message.contains("Vượt hạn mức giao dịch"));

        let unauthorized = evaluate_transfer_policy(&acc, "guest", 100_000, &cfg).unwrap_err();
        assert!(unauthorized.message.contains("Từ chối truy cập"));
    }

    #[test]
    fn test_21_derive_all_skipped_fields_produces_empty_list() {
        let skipped = VaultAllSkipped {
            raw_blob: String::from("secret-never-logged"),
        };
        assert_eq!(VaultAllSkipped::entity_kind(), "VaultAllSkipped");
        assert!(skipped.audit_fields().is_empty());
        assert_eq!(skipped.format_audit_line(), "[VaultAllSkipped] ");
    }
}
