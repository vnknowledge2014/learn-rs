#![forbid(unsafe_code)]

//! Chương trình thực chiến làm chủ Macro thủ tục (`proc_macro`), `syn`, `quote` & AST.
//!
//! Cấu trúc workspace:
//!   - `ch23_macros/` (`proc-macro = true`): chứa `#[proc_macro_derive(DetailedDescription)]`
//!   - `ch23/` (binary): định nghĩa trait `DetailedDescription`, gọi derive macro thật,
//!     và phân tích dòng thẻ bài + cây AST `DeriveInput` bằng `syn` & `quote`.

use std::collections::HashSet;
use std::fmt::Debug;

use ch23_macros::DetailedDescription;
use quote::{ToTokens, quote};
use syn::buffer::Cursor;
use syn::parse::{Parse, ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::{
    Attribute, Data, DeriveInput, Expr, ExprLit, Fields, GenericParam, Ident, Lit, Meta, Token,
    Type, Visibility, braced,
};

// ============================================================================
// PHẦN 1: TRAIT & CÁC KIỂU DỮ LIỆU DÙNG DERIVE MACRO THẬT
// ============================================================================

/// Giao ước mô tả cấu trúc thực thể, được cài đặt tự động bởi `#[derive(DetailedDescription)]`.
pub trait DetailedDescription {
    /// Mô tả từng trường kèm giá trị hiện tại (sinh tự động bởi `quote_spanned!`).
    fn describe(&self) -> String;
    /// Danh sách tên trường (hoặc chỉ số `"0"`, `"1"` với tuple struct).
    fn field_names() -> &'static [&'static str];
    /// Danh sách biểu diễn cú pháp kiểu của từng trường.
    fn field_types() -> &'static [&'static str];
    /// Tổng số trường của struct.
    fn field_count() -> usize;
    /// Phân loại struct: `"named"`, `"tuple"`, hoặc `"unit"`.
    fn struct_kind() -> &'static str;
    /// Chuỗi doc comment gom từ các thuộc tính `#[doc = "..."]`.
    fn doc_summary() -> &'static str;

    /// Phương thức mặc định — dùng lại mã do macro sinh ra.
    fn print_details(&self) {
        println!("------------------------------------------------------------");
        println!("{}", self.describe());
        println!("------------------------------------------------------------");
    }
}

/// Thiết bị mạng được giám sát qua derive macro.
#[derive(Debug, DetailedDescription)]
pub struct NetworkDevice {
    pub ip_address: String,
    pub service_port: u16,
    pub is_active: bool,
}

/// Cặp giá trị đồng nhất giữ nguyên ràng buộc `T: Debug` trên định nghĩa struct.
#[derive(DetailedDescription)]
pub struct Pair<T: Debug> {
    pub left: T,
    pub right: T,
}

/// Bản ghi gắn nhãn có tham số vòng đời `'a` và tham số kiểu không đặt bound trước;
/// macro tự động bổ sung `K: Debug + V: Debug` trong khối `impl` sinh ra.
#[derive(DetailedDescription)]
pub struct TaggedEntry<'a, K, V> {
    pub namespace: &'a str,
    pub key: K,
    pub value: V,
}

/// Điểm đầu cuối mạng kiểu tuple struct (truy cập qua `syn::Index`: `self.0`, `self.1`).
#[derive(Debug, DetailedDescription)]
pub struct PortEndpoint(pub String, pub u16);

/// Dấu chứng thực đơn vị không chứa trường dữ liệu nào (`0` trường).
#[derive(Debug, DetailedDescription)]
pub struct AuditMarker;

// ============================================================================
// PHẦN 2: GIẢI PHẪU DÒNG THẺ BÀI (TOKENSTREAM / TOKEN CURSOR)
// ============================================================================

/// Thống kê dòng thẻ bài sau giai đoạn từ vựng (trước khi dựng AST `DeriveInput`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TokenStats {
    pub group_count: usize,
    pub max_nesting_depth: usize,
    pub leaf_tokens: usize,
    pub idents: Vec<String>,
    pub puncts: Vec<char>,
    pub literals: Vec<String>,
    pub lifetimes: Vec<String>,
}

/// Duyệt đệ quy con trỏ `syn::buffer::Cursor` để thấy cấu trúc cây lồng ngoặc của `TokenStream`.
pub fn inspect_tokens(source: &str) -> syn::Result<TokenStats> {
    let parser = |input: ParseStream<'_>| -> syn::Result<TokenStats> {
        let mut stats = TokenStats::default();
        walk_cursor(input.cursor(), 0, &mut stats);
        input.step(|cursor| {
            let mut rest = *cursor;
            while let Some((_tt, next)) = rest.token_tree() {
                rest = next;
            }
            Ok(((), rest))
        })?;
        Ok(stats)
    };
    parser.parse_str(source)
}

fn walk_cursor(cursor: Cursor<'_>, depth: usize, stats: &mut TokenStats) {
    let mut cur = cursor;
    while !cur.eof() {
        if let Some((inside, _delim, _span, rest)) = cur.any_group() {
            stats.group_count += 1;
            let next_depth = depth + 1;
            if next_depth > stats.max_nesting_depth {
                stats.max_nesting_depth = next_depth;
            }
            walk_cursor(inside, next_depth, stats);
            cur = rest;
        } else if let Some((ident, rest)) = cur.ident() {
            stats.leaf_tokens += 1;
            stats.idents.push(ident.to_string());
            cur = rest;
        } else if let Some((lit, rest)) = cur.literal() {
            stats.leaf_tokens += 1;
            stats.literals.push(lit.to_string());
            cur = rest;
        } else if let Some((punct, rest)) = cur.punct() {
            stats.leaf_tokens += 1;
            stats.puncts.push(punct.as_char());
            cur = rest;
        } else if let Some((lifetime, rest)) = cur.lifetime() {
            stats.leaf_tokens += 1;
            stats.lifetimes.push(lifetime.to_string());
            cur = rest;
        } else {
            break;
        }
    }
}

// ============================================================================
// PHẦN 3: "KÍNH HIỂN VI" SYN — PHÂN TÍCH & TÓM TẮT CÂY AST `DeriveInput`
// ============================================================================

/// Phân loại hình thái của `struct` trong `syn::Fields`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructKind {
    Named,
    Tuple,
    Unit,
}

/// Phân loại sơ bộ cấu trúc cú pháp của `syn::Type` (chưa phân giải kiểu ngữ nghĩa).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeShape {
    Path,
    Reference,
    Tuple,
    Array,
    Slice,
    Pointer,
    Other,
}

/// Thông tin một trường rút từ cây AST `syn::Field`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldInfo {
    /// `None` với tuple struct — các trường không có định danh tên.
    pub name: Option<String>,
    /// Kiểu ở dạng chuỗi cú pháp thô trước pha kiểm tra kiểu của `rustc`.
    pub ty: String,
    pub type_shape: TypeShape,
    pub is_pub: bool,
    pub doc_summary: String,
}

/// Thông tin tham số tổng quát rút từ `syn::Generics`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericSummary {
    pub lifetimes: Vec<String>,
    pub type_params: Vec<String>,
    pub const_params: Vec<String>,
    pub has_where_clause: bool,
}

/// Tóm tắt cây AST của một khai báo kiểu (`struct`, `enum`, hoặc `union`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AstSummary {
    pub type_name: String,
    pub kind: &'static str,
    pub struct_kind: Option<StructKind>,
    pub is_pub: bool,
    pub doc_summary: String,
    pub generics: GenericSummary,
    pub fields: Vec<FieldInfo>,
}

/// Phân loại nút `syn::Type` mà không làm mất khả năng mở rộng khi gặp cú pháp mới.
pub fn classify_type(ty: &Type) -> TypeShape {
    match ty {
        Type::Path(_) => TypeShape::Path,
        Type::Reference(_) => TypeShape::Reference,
        Type::Tuple(_) => TypeShape::Tuple,
        Type::Array(_) => TypeShape::Array,
        Type::Slice(_) => TypeShape::Slice,
        Type::Ptr(_) => TypeShape::Pointer,
        _ => TypeShape::Other,
    }
}

/// Phân tích chuỗi mã Rust thành `syn::DeriveInput` và trích xuất `AstSummary`.
pub fn inspect_ast(source: &str) -> syn::Result<AstSummary> {
    let ast: DeriveInput = syn::parse_str(source)?;
    Ok(summarize_derive_input(&ast))
}

fn summarize_derive_input(ast: &DeriveInput) -> AstSummary {
    let (kind, struct_kind, raw_fields) = match &ast.data {
        Data::Struct(s) => {
            let (sk, fields) = match &s.fields {
                Fields::Named(named) => (StructKind::Named, named.named.iter().collect()),
                Fields::Unnamed(unnamed) => (StructKind::Tuple, unnamed.unnamed.iter().collect()),
                Fields::Unit => (StructKind::Unit, Vec::new()),
            };
            ("struct", Some(sk), fields)
        }
        Data::Enum(_) => ("enum", None, Vec::new()),
        Data::Union(_) => ("union", None, Vec::new()),
    };

    let fields = raw_fields
        .into_iter()
        .map(|f| FieldInfo {
            name: f.ident.as_ref().map(ToString::to_string),
            ty: f.ty.to_token_stream().to_string(),
            type_shape: classify_type(&f.ty),
            is_pub: matches!(f.vis, Visibility::Public(_)),
            doc_summary: extract_doc_summary(&f.attrs),
        })
        .collect();

    AstSummary {
        type_name: ast.ident.to_string(),
        kind,
        struct_kind,
        is_pub: matches!(ast.vis, Visibility::Public(_)),
        doc_summary: extract_doc_summary(&ast.attrs),
        generics: summarize_generics(&ast.generics),
        fields,
    }
}

fn summarize_generics(generics: &syn::Generics) -> GenericSummary {
    let mut lifetimes = Vec::new();
    let mut type_params = Vec::new();
    let mut const_params = Vec::new();

    for param in &generics.params {
        match param {
            GenericParam::Lifetime(lp) => lifetimes.push(lp.lifetime.to_string()),
            GenericParam::Type(tp) => type_params.push(tp.ident.to_string()),
            GenericParam::Const(cp) => const_params.push(cp.ident.to_string()),
        }
    }

    GenericSummary {
        lifetimes,
        type_params,
        const_params,
        has_where_clause: generics.where_clause.is_some(),
    }
}

fn extract_doc_summary(attrs: &[Attribute]) -> String {
    attrs
        .iter()
        .filter(|attr| attr.path().is_ident("doc"))
        .filter_map(|attr| match &attr.meta {
            Meta::NameValue(nv) => match &nv.value {
                Expr::Lit(ExprLit {
                    lit: Lit::Str(lit), ..
                }) => Some(lit.value().trim().to_string()),
                _ => None,
            },
            _ => None,
        })
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

// ============================================================================
// PHẦN 4: CUSTOM `Parse`, TÍCH LŨY ĐA LỖI `syn::Error::combine` & `quote!`
// ============================================================================

struct RawSchemaField {
    name: Ident,
    _colon: Token![:],
    ty: Type,
}

impl Parse for RawSchemaField {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        Ok(Self {
            name: input.parse()?,
            _colon: input.parse()?,
            ty: input.parse()?,
        })
    }
}

struct RawSchemaSpec {
    name: Ident,
    fields: Punctuated<RawSchemaField, Token![,]>,
}

impl Parse for RawSchemaSpec {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let name: Ident = input.parse()?;
        let content;
        let _brace = braced!(content in input);
        let fields = content.parse_terminated(RawSchemaField::parse, Token![,])?;
        Ok(Self { name, fields })
    }
}

/// Kết quả kiểm chứng cú pháp và sinh mã struct bằng `quote!`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedSchema {
    pub generated_code: String,
    pub ast_summary: AstSummary,
}

fn push_error(acc: &mut Option<syn::Error>, err: syn::Error) {
    match acc {
        Some(existing) => existing.combine(err),
        None => *acc = Some(err),
    }
}

/// Phân tích cú pháp giản lược `Name { field: Type, ... }`, tích lũy toàn bộ lỗi
/// bằng `syn::Error::combine`, và nếu hợp lệ thì sinh struct + kiểm định khứ hồi `syn::parse2`.
pub fn validate_and_render_schema(source: &str) -> Result<ValidatedSchema, Vec<String>> {
    let spec: RawSchemaSpec = syn::parse_str(source).map_err(|err| vec![err.to_string()])?;

    let mut errors: Option<syn::Error> = None;
    let mut seen: HashSet<&Ident> = HashSet::new();

    for field in &spec.fields {
        let name_str = field.name.to_string();
        if name_str.starts_with('_') {
            push_error(
                &mut errors,
                syn::Error::new_spanned(
                    &field.name,
                    format!("tên trường `{name_str}` không được bắt đầu bằng dấu gạch dưới"),
                ),
            );
        }
        if !seen.insert(&field.name) {
            push_error(
                &mut errors,
                syn::Error::new_spanned(
                    &field.name,
                    format!("trường `{name_str}` bị khai báo trùng lặp"),
                ),
            );
        }
        if matches!(field.ty, Type::Ptr(_) | Type::Infer(_)) {
            push_error(
                &mut errors,
                syn::Error::new_spanned(
                    &field.ty,
                    format!(
                        "kiểu `{}` không được phép trong schema an toàn",
                        field.ty.to_token_stream()
                    ),
                ),
            );
        }
    }

    if let Some(combined) = errors {
        let messages = combined
            .into_iter()
            .map(|item| item.to_string())
            .collect::<Vec<_>>();
        return Err(messages);
    }

    let struct_name = &spec.name;
    let field_names: Vec<&Ident> = spec.fields.iter().map(|f| &f.name).collect();
    let field_types: Vec<&Type> = spec.fields.iter().map(|f| &f.ty).collect();

    let tokens = quote! {
        pub struct #struct_name {
            #( pub #field_names: #field_types, )*
        }
    };
    let generated_code = tokens.to_string();
    let parsed_back: DeriveInput =
        syn::parse2(tokens).map_err(|err| vec![format!("lỗi kiểm định khứ hồi: {err}")])?;

    Ok(ValidatedSchema {
        generated_code,
        ast_summary: summarize_derive_input(&parsed_back),
    })
}

// ============================================================================
// CHƯƠNG TRÌNH THỰC THI CHÍNH (TẤT ĐỊNH, NGOẠI TUYẾN)
// ============================================================================

fn main() {
    println!("============================================================");
    println!("      KIẾN TRÚC PROCEDURAL MACROS: SYN, QUOTE & AST         ");
    println!("============================================================");

    // 1. Khám phá TokenStream trước khi lên cây AST
    println!("\n1. Giải phẫu dòng thẻ bài (TokenStream / Cursor):");
    let token_sample = "pub struct Device<'a> { pub host: &'a str, port: u16, flags: [u8; 4] }";
    match inspect_tokens(token_sample) {
        Ok(stats) => {
            println!(
                "- Số nhóm ngoặc: {}, độ sâu tối đa: {}, số thẻ bài lá: {}",
                stats.group_count, stats.max_nesting_depth, stats.leaf_tokens
            );
            println!(
                "- Định danh ({}): {:?} | Dấu câu: {} | Hằng số: {:?} | Vòng đời: {:?}",
                stats.idents.len(),
                stats.idents,
                stats.puncts.len(),
                stats.literals,
                stats.lifetimes
            );
        }
        Err(err) => println!("- Lỗi phân tích TokenStream: {err}"),
    }

    // 2. Kính hiển vi AST `syn::DeriveInput`
    println!("\n2. Phân tích Cây cú pháp AST bằng `syn`:");
    let ast_sample = r#"
        /// Hồ sơ nút mạng tổng quát
        pub struct NodeRecord<'a, T, const N: usize>
        where
            T: Clone,
        {
            /// Địa chỉ IP
            pub host: &'a str,
            tags: (u16, bool),
            raw: *const u8,
            slices: &'a [u8],
            buf: [T; N],
            handler: fn(u8) -> u8,
        }
    "#;
    match inspect_ast(ast_sample) {
        Ok(summary) => {
            println!(
                "- Phát hiện {} `{}` (pub={}, struct_kind={:?}, doc=\"{}\")",
                summary.kind,
                summary.type_name,
                summary.is_pub,
                summary.struct_kind,
                summary.doc_summary
            );
            println!(
                "  Generics: lifetimes={:?}, types={:?}, consts={:?}, where={}",
                summary.generics.lifetimes,
                summary.generics.type_params,
                summary.generics.const_params,
                summary.generics.has_where_clause
            );
            for field in &summary.fields {
                println!(
                    "  + trường {:<10} kiểu {:<14} shape={:?} pub={} doc=\"{}\"",
                    field.name.as_deref().unwrap_or("<tuple>"),
                    field.ty,
                    field.type_shape,
                    field.is_pub,
                    field.doc_summary
                );
            }
        }
        Err(err) => println!("- syn báo lỗi cú pháp: {err}"),
    }

    // 3. Kiểm chứng derive macro thật trên cả 3 dạng struct & generic không bound sẵn
    println!("\n3. Thực thi mã sinh tự động từ #[derive(DetailedDescription)]:");
    let router = NetworkDevice {
        ip_address: String::from("192.168.1.1"),
        service_port: 443,
        is_active: true,
    };
    router.print_details();
    println!(
        "NetworkDevice [kind={}, count={}, doc=\"{}\"] names={:?}, types={:?}",
        NetworkDevice::struct_kind(),
        NetworkDevice::field_count(),
        NetworkDevice::doc_summary(),
        NetworkDevice::field_names(),
        NetworkDevice::field_types()
    );

    let pair = Pair {
        left: "trái",
        right: "phải",
    };
    println!("{}", pair.describe());

    let entry = TaggedEntry {
        namespace: "auth",
        key: 42_u32,
        value: "valid",
    };
    println!(
        "{}\n  -> TaggedEntry kind={}, types={:?}",
        entry.describe(),
        TaggedEntry::<u32, &str>::struct_kind(),
        TaggedEntry::<u32, &str>::field_types()
    );

    let endpoint = PortEndpoint(String::from("10.0.0.5"), 8080);
    println!(
        "{}\n  -> PortEndpoint kind={}, names={:?}",
        endpoint.describe(),
        PortEndpoint::struct_kind(),
        PortEndpoint::field_names()
    );

    let marker = AuditMarker;
    println!(
        "{} [kind={}, count={}, doc=\"{}\"]",
        marker.describe(),
        AuditMarker::struct_kind(),
        AuditMarker::field_count(),
        AuditMarker::doc_summary()
    );

    // 4. Custom Parse + syn::Error::combine + quote! round-trip
    println!("\n4. Kiểm định schema DSL và tích lũy đa lỗi `syn::Error::combine`:");
    match validate_and_render_schema("DeviceSpec { host: String, port: u16, }") {
        Ok(validated) => println!(
            "- Sinh mã hợp lệ ({} trường): {}",
            validated.ast_summary.fields.len(),
            validated.generated_code
        ),
        Err(errs) => println!("- Lỗi bất ngờ: {errs:?}"),
    }

    match validate_and_render_schema("BrokenSpec { _id: u8, port: u16, port: _, ptr: *const u8 }") {
        Ok(_) => println!("- (không tới đây)"),
        Err(errs) => {
            println!("- Phát hiện {} lỗi trong cùng một lượt:", errs.len());
            for (idx, msg) in errs.iter().enumerate() {
                println!("  {}. {msg}", idx + 1);
            }
        }
    }

    println!("\n============================================================");
    println!("   XÁC MINH KIẾN TRÚC PROCEDURAL MACROS HOÀN TOÀN THÀNH CÔNG");
    println!("============================================================");
}

// ============================================================================
// KIỂM THỬ ĐƠN VỊ (24 UNIT TESTS)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derive_named_struct_field_names_types_and_count() {
        assert_eq!(
            NetworkDevice::field_names(),
            &["ip_address", "service_port", "is_active"]
        );
        assert_eq!(NetworkDevice::field_types(), &["String", "u16", "bool"]);
        assert_eq!(NetworkDevice::field_count(), 3);
        assert_eq!(NetworkDevice::struct_kind(), "named");
    }

    #[test]
    fn derive_named_struct_describe_includes_values() {
        let d = NetworkDevice {
            ip_address: "10.0.0.1".into(),
            service_port: 22,
            is_active: false,
        };
        let text = d.describe();
        assert!(text.starts_with("THÔNG TIN THỰC THỂ: [NetworkDevice]"));
        assert!(text.contains("`ip_address`: \"10.0.0.1\""));
        assert!(text.contains("`service_port`: 22"));
        assert!(text.contains("`is_active`: false"));
    }

    #[test]
    fn derive_extracts_doc_summary_from_struct_attributes() {
        assert_eq!(
            NetworkDevice::doc_summary(),
            "Thiết bị mạng được giám sát qua derive macro."
        );
        assert_eq!(
            AuditMarker::doc_summary(),
            "Dấu chứng thực đơn vị không chứa trường dữ liệu nào (`0` trường)."
        );
    }

    #[test]
    fn derive_pair_with_explicit_debug_bound() {
        assert_eq!(Pair::<i32>::field_count(), 2);
        let p = Pair { left: 1, right: 2 };
        let desc = p.describe();
        assert!(desc.contains("`left`: 1"));
        assert!(desc.contains("`right`: 2"));
    }

    #[test]
    fn derive_tagged_entry_synthesizes_debug_bounds_and_keeps_lifetime() {
        let tag = String::from("metrics");
        let entry = TaggedEntry {
            namespace: tag.as_str(),
            key: 99_u16,
            value: vec![1, 2, 3],
        };
        let desc = entry.describe();
        assert!(desc.contains("`namespace`: \"metrics\""));
        assert!(desc.contains("`key`: 99"));
        assert!(desc.contains("`value`: [1, 2, 3]"));
        let types = TaggedEntry::<u16, Vec<i32>>::field_types();
        assert_eq!(TaggedEntry::<u16, Vec<i32>>::field_count(), 3);
        assert_eq!(types.len(), 3);
        assert_eq!(types[0].replace(' ', ""), "&'astr");
        assert_eq!(types[1], "K");
        assert_eq!(types[2], "V");
    }

    #[test]
    fn derive_tuple_struct_uses_unsuffixed_indices() {
        let ep = PortEndpoint("127.0.0.1".into(), 8443);
        assert_eq!(PortEndpoint::struct_kind(), "tuple");
        assert_eq!(PortEndpoint::field_names(), &["0", "1"]);
        assert_eq!(PortEndpoint::field_types(), &["String", "u16"]);
        assert_eq!(PortEndpoint::field_count(), 2);
        let desc = ep.describe();
        assert!(desc.contains("`0`: \"127.0.0.1\""));
        assert!(desc.contains("`1`: 8443"));
    }

    #[test]
    fn derive_unit_struct_has_zero_fields() {
        let marker = AuditMarker;
        assert_eq!(AuditMarker::struct_kind(), "unit");
        assert!(AuditMarker::field_names().is_empty());
        assert!(AuditMarker::field_types().is_empty());
        assert_eq!(AuditMarker::field_count(), 0);
        assert_eq!(marker.describe(), "THÔNG TIN THỰC THỂ: [AuditMarker]");
    }

    #[test]
    fn derive_default_print_details_runs_deterministically() {
        let marker = AuditMarker;
        marker.print_details();
        assert_eq!(marker.describe(), "THÔNG TIN THỰC THỂ: [AuditMarker]");
    }

    #[test]
    fn inspect_tokens_counts_groups_depth_and_leaf_tokens() {
        let stats = inspect_tokens("pub struct Net { a: Vec<(u8, u16)> }").unwrap();
        assert_eq!(stats.group_count, 2);
        assert_eq!(stats.max_nesting_depth, 2);
        assert!(stats.idents.contains(&"pub".to_string()));
        assert!(stats.idents.contains(&"struct".to_string()));
        assert!(stats.idents.contains(&"Net".to_string()));
        assert!(stats.puncts.contains(&':'));
    }

    #[test]
    fn inspect_tokens_tracks_lifetimes_and_literals() {
        let stats = inspect_tokens("struct Ref<'a> { tag: &'a [u8; 4], name: \"ok\" }").unwrap();
        assert_eq!(stats.lifetimes, vec!["'a", "'a"]);
        assert_eq!(stats.literals, vec!["4", "\"ok\""]);
        assert_eq!(stats.max_nesting_depth, 2);
    }

    #[test]
    fn inspect_tokens_rejects_unbalanced_delimiters() {
        assert!(inspect_tokens("struct Broken { a: u8").is_err());
        assert!(inspect_tokens("struct Unclosed { s: \"abc }").is_err());
    }

    #[test]
    fn inspect_ast_extracts_visibility_names_and_doc_comments() {
        let src = r#"
            /// Tài khoản người dùng
            pub struct Account {
                /// Tên hiển thị
                pub name: String,
                balance: f64,
            }
        "#;
        let s = inspect_ast(src).unwrap();
        assert_eq!(s.type_name, "Account");
        assert_eq!(s.kind, "struct");
        assert_eq!(s.struct_kind, Some(StructKind::Named));
        assert!(s.is_pub);
        assert_eq!(s.doc_summary, "Tài khoản người dùng");
        assert_eq!(
            s.fields,
            vec![
                FieldInfo {
                    name: Some("name".into()),
                    ty: "String".into(),
                    type_shape: TypeShape::Path,
                    is_pub: true,
                    doc_summary: "Tên hiển thị".into(),
                },
                FieldInfo {
                    name: Some("balance".into()),
                    ty: "f64".into(),
                    type_shape: TypeShape::Path,
                    is_pub: false,
                    doc_summary: String::new(),
                },
            ]
        );
    }

    #[test]
    fn inspect_ast_classifies_tuple_and_unit_structs() {
        let tuple_ast = inspect_ast("struct Point(pub f32, f32);").unwrap();
        assert_eq!(tuple_ast.struct_kind, Some(StructKind::Tuple));
        assert_eq!(tuple_ast.fields.len(), 2);
        assert!(tuple_ast.fields[0].is_pub);
        assert!(!tuple_ast.fields[1].is_pub);
        assert!(tuple_ast.fields.iter().all(|f| f.name.is_none()));

        let unit_ast = inspect_ast("struct EmptyToken;").unwrap();
        assert_eq!(unit_ast.struct_kind, Some(StructKind::Unit));
        assert!(unit_ast.fields.is_empty());
    }

    #[test]
    fn inspect_ast_extracts_generics_lifetimes_const_and_where() {
        let src = "struct Packet<'a, T, const CAP: usize> where T: Debug { head: &'a str, data: [T; CAP] }";
        let s = inspect_ast(src).unwrap();
        assert_eq!(s.generics.lifetimes, vec!["'a"]);
        assert_eq!(s.generics.type_params, vec!["T"]);
        assert_eq!(s.generics.const_params, vec!["CAP"]);
        assert!(s.generics.has_where_clause);
    }

    #[test]
    fn inspect_ast_classifies_all_type_shapes() {
        let src = r#"
            struct Shapes<'a> {
                p: String,
                r: &'a str,
                t: (u8, bool),
                a: [u8; 8],
                s: [u8],
                ptr: *const u8,
                f: fn(u8) -> u8,
            }
        "#;
        let s = inspect_ast(src).unwrap();
        let shapes: Vec<TypeShape> = s.fields.iter().map(|f| f.type_shape).collect();
        assert_eq!(
            shapes,
            vec![
                TypeShape::Path,
                TypeShape::Reference,
                TypeShape::Tuple,
                TypeShape::Array,
                TypeShape::Slice,
                TypeShape::Pointer,
                TypeShape::Other,
            ]
        );
    }

    #[test]
    fn inspect_ast_distinguishes_enum_and_union_from_struct() {
        let e = inspect_ast("enum Color { Red, Green }").unwrap();
        assert_eq!(e.kind, "enum");
        assert_eq!(e.struct_kind, None);

        let u = inspect_ast("union Word { i: u32, f: f32 }").unwrap();
        assert_eq!(u.kind, "union");
        assert_eq!(u.struct_kind, None);
    }

    #[test]
    fn inspect_ast_reports_syntax_error_on_broken_tokens() {
        assert!(inspect_ast("struct Broken { x: }").is_err());
        assert!(inspect_ast("fn not_a_derive_input() {}").is_err());
    }

    #[test]
    fn validate_schema_parses_and_roundtrips_through_quote() {
        let validated = validate_and_render_schema("Gateway { host: String, port: u16 }").unwrap();
        assert_eq!(validated.ast_summary.type_name, "Gateway");
        assert_eq!(validated.ast_summary.fields.len(), 2);
        assert!(validated.ast_summary.is_pub);
        assert!(validated.generated_code.contains("pub struct Gateway"));
    }

    #[test]
    fn validate_schema_supports_trailing_comma_and_empty_body() {
        let with_comma = validate_and_render_schema("Solo { id: u64, }").unwrap();
        assert_eq!(with_comma.ast_summary.fields.len(), 1);

        let empty = validate_and_render_schema("Blank {}").unwrap();
        assert_eq!(empty.ast_summary.type_name, "Blank");
        assert!(empty.ast_summary.fields.is_empty());
    }

    #[test]
    fn validate_schema_combines_duplicate_field_and_bad_type_errors() {
        let errs = validate_and_render_schema(
            "MultiErr { _hidden: u8, port: u16, port: _, ptr: *const u8 }",
        )
        .unwrap_err();
        assert_eq!(errs.len(), 4);
        assert!(errs.iter().any(|m| m.contains("_hidden")));
        assert!(errs.iter().any(|m| m.contains("trùng lặp")));
        assert!(errs.iter().any(|m| m.contains("`_`")));
        assert!(errs.iter().any(|m| m.replace(' ', "").contains("*constu8")));
    }

    #[test]
    fn validate_schema_rejects_underscore_field_name() {
        let errs = validate_and_render_schema("Priv { _secret: String }").unwrap_err();
        assert_eq!(errs.len(), 1);
        assert!(errs[0].contains("dấu gạch dưới"));
    }

    #[test]
    fn validate_schema_rejects_type_infer_and_raw_pointer() {
        let errs = validate_and_render_schema("UnsafeSpec { a: _, b: *mut u8 }").unwrap_err();
        assert_eq!(errs.len(), 2);
    }

    #[test]
    fn validate_schema_reports_parse_error_on_missing_colon() {
        let errs = validate_and_render_schema("BadSyntax { missing_colon u8 }").unwrap_err();
        assert_eq!(errs.len(), 1);
        assert!(errs[0].contains("expected `:`"));
    }

    #[test]
    fn ast_summary_treats_type_as_unresolved_syntax_path() {
        let short = inspect_ast("struct A { s: String }").unwrap();
        let full = inspect_ast("struct B { s: std::string::String }").unwrap();
        assert_ne!(short.fields[0].ty, full.fields[0].ty);
        assert_eq!(short.fields[0].ty, "String");
        assert_eq!(full.fields[0].ty.replace(' ', ""), "std::string::String");
    }
}
