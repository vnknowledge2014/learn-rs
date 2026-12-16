#![forbid(unsafe_code)]

//! Crate macro thủ tục của Chương 24 — Bộ ba Procedural Macros trong Rust 2024:
//!
//! 1. `#[derive(SecurityAudit)]` + thuộc tính bổ trợ `#[audit(...)]` (Custom Derive)
//!    Hỗ trợ `sensitive`, `mask_last4`, `skip`, `rename = "..."`, struct đặt tên,
//!    tuple struct, unit struct và generic/lifetime qua `split_for_impl()`.
//! 2. `#[require_role("admin", ...)]` (Attribute-like Macro)
//!    Kiểm tra tính hợp lệ của danh sách vai trò và chữ ký hàm lúc biên dịch,
//!    đồng thời chèn lớp kiểm soát quyền truy cập ở đầu thân hàm.
//! 3. `config! { KEY = 123 in 1..=100; ... }` (Function-like Macro)
//!    Phân tích DSL cấu hình bằng `syn::parse::Parse`, kiểm tra khóa `SCREAMING_SNAKE_CASE`,
//!    chống trùng lặp, kiểm tra miền giá trị `in min..=max` lúc biên dịch và sinh
//!    `BTreeMap<&'static str, i64>` tất định.

use std::collections::HashSet;

use proc_macro::TokenStream;
use quote::quote;
use syn::meta::ParseNestedMeta;
use syn::parse::{Parse, ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::{
    Data, DeriveInput, FnArg, Ident, ItemFn, LitInt, LitStr, Member, Pat, ReturnType, Token,
    parse_quote,
};

// ============================================================================
// 1. CUSTOM DERIVE: #[derive(SecurityAudit)] VỚI HELPER ATTRIBUTE #[audit(...)]
// ============================================================================

/// Chế độ xuất giá trị cho một trường trong nhật ký kiểm toán.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FieldMode {
    /// Xuất nguyên giá trị thông qua `ToString`.
    Plain,
    /// `#[audit(sensitive)]` — giữ tên trường nhưng che toàn bộ giá trị.
    Sensitive,
    /// `#[audit(mask_last4)]` — che phần đầu, chỉ giữ tối đa 4 ký tự cuối an toàn UTF-8.
    MaskLast4,
    /// `#[audit(skip)]` — loại hẳn trường khỏi kết quả kiểm toán.
    Skip,
}

struct FieldAuditConfig {
    mode: FieldMode,
    rename: Option<LitStr>,
}

fn assign_unique_mode(
    slot: &mut Option<FieldMode>,
    next: FieldMode,
    meta: &ParseNestedMeta<'_>,
) -> syn::Result<()> {
    if slot.is_some() {
        return Err(meta.error(
            "chỉ được chọn một chế độ kiểm toán cho mỗi trường (`sensitive`, `mask_last4` hoặc `skip`)",
        ));
    }
    *slot = Some(next);
    Ok(())
}

/// Đọc và kiểm chứng mọi thuộc tính `#[audit(...)]` gắn trên một trường của struct.
/// Mọi tuỳ chọn lạ, rỗng hoặc xung đột đều phải báo lỗi biên dịch tường minh.
fn parse_field_audit(field: &syn::Field) -> syn::Result<FieldAuditConfig> {
    let mut mode: Option<FieldMode> = None;
    let mut rename: Option<LitStr> = None;

    for attr in &field.attrs {
        if !attr.path().is_ident("audit") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("sensitive") {
                assign_unique_mode(&mut mode, FieldMode::Sensitive, &meta)
            } else if meta.path.is_ident("mask_last4") {
                assign_unique_mode(&mut mode, FieldMode::MaskLast4, &meta)
            } else if meta.path.is_ident("skip") {
                assign_unique_mode(&mut mode, FieldMode::Skip, &meta)
            } else if meta.path.is_ident("rename") {
                if rename.is_some() {
                    return Err(meta.error(
                        "thuộc tính `rename` bị khai báo trùng lặp trên cùng một trường",
                    ));
                }
                let label: LitStr = meta.value()?.parse()?;
                if label.value().trim().is_empty() {
                    return Err(syn::Error::new_spanned(
                        &label,
                        "nhãn `rename` không được để rỗng",
                    ));
                }
                rename = Some(label);
                Ok(())
            } else {
                Err(meta.error(
                    "tuỳ chọn không hợp lệ; chỉ chấp nhận `sensitive`, `mask_last4`, `skip` hoặc `rename = \"...\"`",
                ))
            }
        })?;
    }

    let resolved_mode = mode.unwrap_or(FieldMode::Plain);
    if resolved_mode == FieldMode::Skip
        && let Some(label) = &rename
    {
        return Err(syn::Error::new_spanned(
            label,
            "không thể kết hợp `skip` và `rename` trên cùng một trường",
        ));
    }

    Ok(FieldAuditConfig {
        mode: resolved_mode,
        rename,
    })
}

/// `attributes(audit)` đăng ký thuộc tính bổ trợ để `rustc` chấp nhận `#[audit(...)]`
/// trên các trường của struct khi người dùng gắn `#[derive(SecurityAudit)]`.
#[proc_macro_derive(SecurityAudit, attributes(audit))]
pub fn security_audit_derive(input: TokenStream) -> TokenStream {
    expand_security_audit(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand_security_audit(input: proc_macro2::TokenStream) -> syn::Result<proc_macro2::TokenStream> {
    let ast: DeriveInput = syn::parse2(input)?;
    let name = &ast.ident;
    let data_struct = match &ast.data {
        Data::Struct(s) => s,
        _ => {
            return Err(syn::Error::new_spanned(
                name,
                "SecurityAudit chỉ hỗ trợ `struct`, không hỗ trợ `enum` hoặc `union`",
            ));
        }
    };

    let mut entries = Vec::new();
    let mut seen_labels = HashSet::new();

    for (field, member) in data_struct.fields.iter().zip(data_struct.fields.members()) {
        let cfg = parse_field_audit(field)?;
        if cfg.mode == FieldMode::Skip {
            continue;
        }

        let label = match &cfg.rename {
            Some(custom) => custom.value(),
            None => match &member {
                Member::Named(ident) => ident.to_string(),
                Member::Unnamed(index) => index.index.to_string(),
            },
        };

        if !seen_labels.insert(label.clone()) {
            return Err(match &cfg.rename {
                Some(custom) => syn::Error::new_spanned(
                    custom,
                    format!("nhãn trường kiểm toán `{label}` bị trùng lặp"),
                ),
                None => syn::Error::new_spanned(
                    &member,
                    format!("nhãn trường kiểm toán `{label}` bị trùng lặp"),
                ),
            });
        }

        let token = match cfg.mode {
            FieldMode::Plain => quote! {
                (#label, ::std::string::ToString::to_string(&self.#member))
            },
            FieldMode::Sensitive => quote! {
                (#label, ::std::string::String::from("***ĐÃ ẨN***"))
            },
            FieldMode::MaskLast4 => quote! {
                (#label, {
                    let raw = ::std::string::ToString::to_string(&self.#member);
                    let count = raw.chars().count();
                    let mut out = ::std::string::String::from("****");
                    if count > 4 {
                        out.extend(raw.chars().skip(count - 4));
                    }
                    out
                })
            },
            FieldMode::Skip => unreachable!("đã lọc bỏ FieldMode::Skip ở trên"),
        };
        entries.push(token);
    }

    let (impl_generics, ty_generics, where_clause) = ast.generics.split_for_impl();
    // Tên trait giữ không kèm đường dẫn crate vì trait `SecurityAudit` được định nghĩa
    // tại crate người dùng (`ch24`). Các thư viện sản xuất dùng kiến trúc facade crate.
    Ok(quote! {
        impl #impl_generics SecurityAudit for #name #ty_generics #where_clause {
            fn audit_fields(&self) -> ::std::vec::Vec<(&'static str, ::std::string::String)> {
                ::std::vec![ #( #entries ),* ]
            }

            fn entity_kind() -> &'static str {
                ::core::stringify!(#name)
            }
        }
    })
}

// ============================================================================
// 2. ATTRIBUTE-LIKE: #[require_role("admin", "owner")]
// ============================================================================

/// Bọc một hàm hoặc phương thức: chèn kiểm tra phân quyền vai trò vào đầu thân hàm.
///
/// Quy ước: hàm được gắn phải nhận tham số `role: &str`, không phải `const fn`,
/// và trả về `Result<_, E>` với `E: From<&'static str>`.
#[proc_macro_attribute]
pub fn require_role(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_require_role(attr.into(), item.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand_require_role(
    attr: proc_macro2::TokenStream,
    item: proc_macro2::TokenStream,
) -> syn::Result<proc_macro2::TokenStream> {
    let roles = Punctuated::<LitStr, Token![,]>::parse_terminated.parse2(attr)?;
    let mut func: ItemFn = syn::parse2(item)?;

    if roles.is_empty() {
        return Err(syn::Error::new_spanned(
            &func.sig.ident,
            "require_role cần ít nhất một vai trò, vd #[require_role(\"admin\")]",
        ));
    }

    let mut seen_roles = HashSet::new();
    let mut role_lits = Vec::with_capacity(roles.len());
    for role_lit in &roles {
        let val = role_lit.value();
        if val.trim().is_empty() {
            return Err(syn::Error::new_spanned(
                role_lit,
                "tên vai trò trong #[require_role] không được rỗng",
            ));
        }
        if !seen_roles.insert(val) {
            return Err(syn::Error::new_spanned(
                role_lit,
                "vai trò trong #[require_role] bị khai báo trùng lặp",
            ));
        }
        role_lits.push(role_lit);
    }

    if let Some(constness) = &func.sig.constness {
        return Err(syn::Error::new_spanned(
            constness,
            "#[require_role] không hỗ trợ `const fn`",
        ));
    }

    if matches!(func.sig.output, ReturnType::Default) {
        return Err(syn::Error::new_spanned(
            &func.sig,
            "hàm dùng #[require_role] phải trả về Result<_, E> (không hỗ trợ trả về `()`)",
        ));
    }

    let has_role_arg = func.sig.inputs.iter().any(|arg| match arg {
        FnArg::Typed(pt) => matches!(&*pt.pat, Pat::Ident(p) if p.ident == "role"),
        FnArg::Receiver(_) => false,
    });
    if !has_role_arg {
        return Err(syn::Error::new_spanned(
            &func.sig,
            "hàm dùng #[require_role] phải có tham số `role: &str`",
        ));
    }

    let fn_name = func.sig.ident.to_string();
    let original = &func.block;

    // Không khai báo biến cục bộ mới để tránh đụng độ với mã bên trong `#original`.
    let new_block: syn::Block = parse_quote! {{
        if ![ #( #role_lits ),* ].contains(&role) {
            return ::core::result::Result::Err(::core::convert::From::from(
                ::core::concat!("Từ chối truy cập `", #fn_name, "`: vai trò không được phép"),
            ));
        }
        #original
    }};
    *func.block = new_block;

    Ok(quote!(#func))
}

// ============================================================================
// 3. FUNCTION-LIKE: config! { TIMEOUT = 30 in 1..=300; PORT = 8443; }
// ============================================================================

struct SignedInt {
    neg: Option<Token![-]>,
    lit: LitInt,
}

impl Parse for SignedInt {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let neg: Option<Token![-]> = input.parse()?;
        let lit: LitInt = input.parse()?;
        Ok(Self { neg, lit })
    }
}

impl SignedInt {
    fn to_i64(&self) -> syn::Result<i64> {
        let suffix = self.lit.suffix();
        if !suffix.is_empty() && suffix != "i64" {
            return Err(syn::Error::new(
                self.lit.span(),
                format!("chỉ hỗ trợ số nguyên `i64` hoặc không hậu tố, gặp `{suffix}`"),
            ));
        }
        let digits = self.lit.base10_digits();
        let text = if self.neg.is_some() {
            format!("-{digits}")
        } else {
            digits.to_string()
        };
        text.parse::<i64>().map_err(|err| {
            syn::Error::new(
                self.lit.span(),
                format!("giá trị `i64` không hợp lệ: {err}"),
            )
        })
    }
}

struct ConfigEntry {
    key: Ident,
    value: SignedInt,
    range: Option<(SignedInt, SignedInt)>,
}

struct ConfigInput {
    entries: Vec<ConfigEntry>,
}

impl Parse for ConfigInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut entries = Vec::new();
        while !input.is_empty() {
            let key: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            let value: SignedInt = input.parse()?;
            let range = if input.peek(Token![in]) {
                input.parse::<Token![in]>()?;
                let min: SignedInt = input.parse()?;
                input.parse::<Token![..=]>()?;
                let max: SignedInt = input.parse()?;
                Some((min, max))
            } else {
                None
            };
            input.parse::<Token![;]>()?;
            entries.push(ConfigEntry { key, value, range });
        }
        Ok(ConfigInput { entries })
    }
}

fn validate_screaming_snake_key(key: &Ident) -> syn::Result<String> {
    let name = key.to_string();
    let has_upper = name.chars().any(|c| c.is_ascii_uppercase());
    let has_lower = name.chars().any(|c| c.is_ascii_lowercase());
    let bad_underscore = name.starts_with('_') || name.ends_with('_') || name.contains("__");
    if !has_upper || has_lower || bad_underscore {
        return Err(syn::Error::new_spanned(
            key,
            format!("khóa cấu hình phải tuân thủ SCREAMING_SNAKE_CASE: `{name}`"),
        ));
    }
    Ok(name)
}

/// Dựng `BTreeMap<&'static str, i64>` từ DSL và kiểm chứng toàn bộ ràng buộc lúc biên dịch:
/// chuẩn tên `SCREAMING_SNAKE_CASE`, không trùng khóa, giá trị vừa `i64` và thỏa `in min..=max`.
#[proc_macro]
pub fn config(input: TokenStream) -> TokenStream {
    expand_config(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand_config(input: proc_macro2::TokenStream) -> syn::Result<proc_macro2::TokenStream> {
    let parsed: ConfigInput = syn::parse2(input)?;
    let mut seen = HashSet::new();
    let mut pairs = Vec::with_capacity(parsed.entries.len());

    for ConfigEntry { key, value, range } in &parsed.entries {
        let name = validate_screaming_snake_key(key)?;
        if !seen.insert(name.clone()) {
            return Err(syn::Error::new_spanned(
                key,
                format!("khóa cấu hình `{name}` bị khai báo hai lần"),
            ));
        }

        let number = value.to_i64()?;
        if let Some((min_tok, max_tok)) = range {
            let min = min_tok.to_i64()?;
            let max = max_tok.to_i64()?;
            if min > max {
                return Err(syn::Error::new(
                    min_tok.lit.span(),
                    format!("khoảng kiểm chứng của `{name}` không hợp lệ: {min} > {max}"),
                ));
            }
            if !(min..=max).contains(&number) {
                return Err(syn::Error::new(
                    value.lit.span(),
                    format!("giá trị `{name}` = {number} nằm ngoài khoảng cho phép {min}..={max}"),
                ));
            }
        }

        pairs.push(quote! { (#name, #number) });
    }

    if pairs.is_empty() {
        Ok(quote! { ::std::collections::BTreeMap::<&'static str, i64>::new() })
    } else {
        Ok(quote! { ::std::collections::BTreeMap::from([ #( #pairs ),* ]) })
    }
}

// ============================================================================
// KIỂM THỬ ĐƠN VỊ CHO BỘ PHÂN TÍCH AST & BỘ SINH MÃ (DÙNG proc_macro2)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derive_handles_named_struct_with_all_helper_modes() {
        let out = expand_security_audit(quote! {
            pub struct Account {
                pub id: u64,
                #[audit(mask_last4)]
                pub card_no: String,
                #[audit(sensitive)]
                #[audit(rename = "secret_pin")]
                pub pin: String,
                #[audit(skip)]
                pub internal_note: String,
            }
        })
        .expect("struct hợp lệ phải mở rộng thành công");

        let rendered = out.to_string();
        assert!(rendered.contains("impl SecurityAudit for Account"));
        assert!(rendered.contains("secret_pin"));
        assert!(rendered.contains("***ĐÃ ẨN***"));
        assert!(rendered.contains("****"));
        assert!(!rendered.contains("internal_note"));
    }

    #[test]
    fn derive_handles_tuple_and_unit_structs() {
        let tuple_out = expand_security_audit(quote! {
            pub struct ApiToken(#[audit(mask_last4)] #[audit(rename = "token")] String, u32);
        })
        .expect("tuple struct hợp lệ");
        let tuple_str = tuple_out.to_string().replace(' ', "");
        assert!(tuple_str.contains("self.0"));
        assert!(tuple_str.contains("self.1"));
        assert!(tuple_str.contains("\"token\""));
        assert!(tuple_str.contains("\"1\""));

        let unit_out = expand_security_audit(quote! {
            pub struct UnitPing;
        })
        .expect("unit struct hợp lệ");
        assert!(
            unit_out
                .to_string()
                .replace(' ', "")
                .contains("::std::vec![]")
        );
    }

    #[test]
    fn derive_preserves_generics_and_lifetimes() {
        let out = expand_security_audit(quote! {
            pub struct Envelope<'a, T: ::std::fmt::Display> {
                pub actor: &'a str,
                pub payload: T,
            }
        })
        .expect("struct generic phải giữ nguyên lifetime và trait bound");

        let rendered = out.to_string().replace(' ', "");
        assert!(rendered.contains("impl<'a,T:::std::fmt::Display>SecurityAuditforEnvelope<'a,T>"));
    }

    #[test]
    fn derive_rejects_enum_and_union() {
        let enum_err = expand_security_audit(quote! {
            enum Status { Ok, Err }
        })
        .unwrap_err();
        assert!(enum_err.to_string().contains("chỉ hỗ trợ `struct`"));

        let union_err = expand_security_audit(quote! {
            union Raw { a: u32, b: f32 }
        })
        .unwrap_err();
        assert!(union_err.to_string().contains("chỉ hỗ trợ `struct`"));
    }

    #[test]
    fn derive_rejects_unknown_conflicting_and_duplicate_audit_attrs() {
        let unknown = expand_security_audit(quote! {
            struct Bad { #[audit(sensitiv)] x: String }
        })
        .unwrap_err();
        assert!(unknown.to_string().contains("tuỳ chọn không hợp lệ"));

        let conflict = expand_security_audit(quote! {
            struct Bad { #[audit(sensitive, skip)] x: String }
        })
        .unwrap_err();
        assert!(conflict.to_string().contains("chỉ được chọn một chế độ"));

        let skip_rename = expand_security_audit(quote! {
            struct Bad { #[audit(skip, rename = "y")] x: String }
        })
        .unwrap_err();
        assert!(
            skip_rename
                .to_string()
                .contains("không thể kết hợp `skip` và `rename`")
        );

        let empty_rename = expand_security_audit(quote! {
            struct Bad { #[audit(rename = "   ")] x: String }
        })
        .unwrap_err();
        assert!(empty_rename.to_string().contains("không được để rỗng"));

        let dup_label = expand_security_audit(quote! {
            struct Bad {
                x: String,
                #[audit(rename = "x")]
                y: String,
            }
        })
        .unwrap_err();
        assert!(dup_label.to_string().contains("bị trùng lặp"));
    }

    #[test]
    fn attribute_require_role_wraps_free_fn_and_method() {
        let free_fn = expand_require_role(
            quote! { "admin", "owner", },
            quote! {
                #[inline]
                pub fn approve(id: u64, role: &str) -> Result<u64, &'static str> {
                    Ok(id)
                }
            },
        )
        .expect("require_role cho hàm tự do phải thành công");

        let rendered = free_fn.to_string().replace(' ', "");
        assert!(rendered.contains("#[inline]"));
        assert!(rendered.contains("contains(&role)"));
        assert!(rendered.contains("\"approve\""));

        let method_fn = expand_require_role(
            quote! { "operator" },
            quote! {
                pub fn unlock(&self, port: u16, role: &str) -> Result<(), String> {
                    Ok(())
                }
            },
        )
        .expect("require_role cho phương thức &self phải thành công");
        assert!(method_fn.to_string().replace(' ', "").contains("&self"));
    }

    #[test]
    fn attribute_require_role_rejects_invalid_roles_and_signatures() {
        let empty_roles = expand_require_role(
            quote! {},
            quote! { fn f(role: &str) -> Result<(), &'static str> { Ok(()) } },
        )
        .unwrap_err();
        assert!(empty_roles.to_string().contains("ít nhất một vai trò"));

        let blank_role = expand_require_role(
            quote! { "  " },
            quote! { fn f(role: &str) -> Result<(), &'static str> { Ok(()) } },
        )
        .unwrap_err();
        assert!(blank_role.to_string().contains("không được rỗng"));

        let dup_role = expand_require_role(
            quote! { "admin", "admin" },
            quote! { fn f(role: &str) -> Result<(), &'static str> { Ok(()) } },
        )
        .unwrap_err();
        assert!(dup_role.to_string().contains("trùng lặp"));

        let missing_param = expand_require_role(
            quote! { "admin" },
            quote! { fn f(user: &str) -> Result<(), &'static str> { Ok(()) } },
        )
        .unwrap_err();
        assert!(missing_param.to_string().contains("tham số `role: &str`"));

        let unit_ret =
            expand_require_role(quote! { "admin" }, quote! { fn f(role: &str) {} }).unwrap_err();
        assert!(unit_ret.to_string().contains("Result<_, E>"));

        let const_fn = expand_require_role(
            quote! { "admin" },
            quote! { const fn f(role: &str) -> Result<(), &'static str> { Ok(()) } },
        )
        .unwrap_err();
        assert!(const_fn.to_string().contains("const fn"));
    }

    #[test]
    fn config_parses_empty_signed_hex_underscores_and_ranges() {
        let empty = expand_config(quote! {}).expect("config rỗng phải hợp lệ");
        assert!(
            empty
                .to_string()
                .replace(' ', "")
                .contains("BTreeMap::<&'staticstr,i64>::new()")
        );

        let populated = expand_config(quote! {
            TIMEOUT_SECS = 30 in 1..=300;
            OFFSET = -5 in -10..=10;
            FLAGS = 0x10 in 0..=255;
            LIMIT = 1_000;
            EXTREME_MIN = -9223372036854775808;
        })
        .expect("config đa dạng phải hợp lệ");

        let s = populated.to_string().replace(' ', "");
        assert!(s.contains("BTreeMap::from(["));
        assert!(s.contains("\"TIMEOUT_SECS\""));
        assert!(s.contains("-5i64"));
        assert!(s.contains("\"FLAGS\""));
        assert!(s.contains("16i64"));
    }

    #[test]
    fn config_rejects_bad_keys_duplicates_and_bad_bounds() {
        let lowercase = expand_config(quote! { timeout = 30; }).unwrap_err();
        assert!(lowercase.to_string().contains("SCREAMING_SNAKE_CASE"));

        let bad_underscore = expand_config(quote! { _PORT = 80; }).unwrap_err();
        assert!(bad_underscore.to_string().contains("SCREAMING_SNAKE_CASE"));

        let double_underscore = expand_config(quote! { MAX__RETRY = 3; }).unwrap_err();
        assert!(
            double_underscore
                .to_string()
                .contains("SCREAMING_SNAKE_CASE")
        );

        let duplicate = expand_config(quote! {
            PORT = 80;
            PORT = 443;
        })
        .unwrap_err();
        assert!(duplicate.to_string().contains("hai lần"));

        let out_of_range = expand_config(quote! {
            PORT = 70000 in 1..=65535;
        })
        .unwrap_err();
        assert!(out_of_range.to_string().contains("ngoài khoảng cho phép"));

        let inverted_range = expand_config(quote! {
            PORT = 80 in 100..=10;
        })
        .unwrap_err();
        assert!(inverted_range.to_string().contains("không hợp lệ"));

        let wrong_suffix = expand_config(quote! {
            PORT = 80u32;
        })
        .unwrap_err();
        assert!(
            wrong_suffix
                .to_string()
                .contains("chỉ hỗ trợ số nguyên `i64`")
        );
    }
}
