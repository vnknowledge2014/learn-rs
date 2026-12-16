#![forbid(unsafe_code)]

//! Crate macro thủ tục của Chương 23 (`proc-macro = true`).
//!
//! Một crate `proc-macro = true` CHỈ được xuất ra các hàm macro (`#[proc_macro]`,
//! `#[proc_macro_derive]`, `#[proc_macro_attribute]`) — không thể xuất `trait`,
//! `struct` hay hàm thường. Vì vậy trait `DetailedDescription` nằm ở crate người
//! dùng (`ch23`), còn crate này tách phần xử lý sang lõi thuần `proc_macro2` để
//! vừa phục vụ `rustc` lúc biên dịch, vừa chạy được kiểm thử đơn vị độc lập.

use proc_macro::TokenStream;
use quote::{ToTokens, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{
    Attribute, Data, DeriveInput, Expr, ExprLit, Fields, FieldsNamed, FieldsUnnamed, GenericParam,
    Generics, Index, Lit, Member, Meta, parse_quote,
};

/// Thông tin trung gian của một trường dữ liệu sau khi bóc tách từ AST `syn`.
struct FieldSpec {
    member: Member,
    label: String,
    ty_text: String,
    span: proc_macro2::Span,
}

/// `#[derive(DetailedDescription)]` — sinh `impl DetailedDescription for <Kiểu>`.
///
/// Hỗ trợ cả ba dạng `struct` (có tên trường, tuple struct, unit struct), giữ
/// nguyên tham số vòng đời, tự bổ sung ràng buộc `::std::fmt::Debug` cho các
/// tham số kiểu generic, và bảo toàn `Span` từng trường qua `quote_spanned!`.
#[proc_macro_derive(DetailedDescription)]
pub fn detailed_description_derive(input: TokenStream) -> TokenStream {
    expand_tokens(proc_macro2::TokenStream::from(input))
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Điểm vào thuần `proc_macro2` để kiểm thử độc lập không cần cầu nối `rustc`.
fn expand_tokens(input: proc_macro2::TokenStream) -> syn::Result<proc_macro2::TokenStream> {
    let ast: DeriveInput = syn::parse2(input)?;
    expand_detailed_description(&ast)
}

/// Duyệt `DeriveInput` và tổng hợp khối `impl DetailedDescription`.
fn expand_detailed_description(ast: &DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let name = &ast.ident;
    let (struct_kind, entries) = match &ast.data {
        Data::Struct(data_struct) => match &data_struct.fields {
            Fields::Named(named) => ("named", collect_named_fields(named)?),
            Fields::Unnamed(unnamed) => ("tuple", collect_unnamed_fields(unnamed)?),
            Fields::Unit => ("unit", Vec::new()),
        },
        Data::Enum(_) => {
            return Err(syn::Error::new_spanned(
                name,
                "DetailedDescription chỉ hỗ trợ struct, không hỗ trợ enum",
            ));
        }
        Data::Union(_) => {
            return Err(syn::Error::new_spanned(
                name,
                "DetailedDescription chỉ hỗ trợ struct, không hỗ trợ union",
            ));
        }
    };

    let doc_summary = extract_doc_summary(&ast.attrs);
    let count = entries.len();
    let field_labels: Vec<&str> = entries.iter().map(|entry| entry.label.as_str()).collect();
    let field_types: Vec<&str> = entries.iter().map(|entry| entry.ty_text.as_str()).collect();

    // Dùng quote_spanned! gắn Span gốc của từng trường lên phép truy cập
    // `self.#member`: nếu trường thiếu `Debug`, rustc chỉ thẳng dòng trường sai.
    let field_lines: Vec<proc_macro2::TokenStream> = entries
        .iter()
        .map(|entry| {
            let member = &entry.member;
            let label = entry.label.as_str();
            quote_spanned! {entry.span=>
                out.push_str(&::std::format!(
                    "\n  - Trường `{}`: {:?}",
                    #label,
                    self.#member
                ));
            }
        })
        .collect();

    // Tránh phát sinh `let mut out` thừa khi struct không có trường nào (unit struct).
    let describe_body = if field_lines.is_empty() {
        quote! {
            ::std::format!("THÔNG TIN THỰC THỂ: [{}]", stringify!(#name))
        }
    } else {
        quote! {
            let mut out = ::std::format!("THÔNG TIN THỰC THỂ: [{}]", stringify!(#name));
            #( #field_lines )*
            out
        }
    };

    let bounded_generics = add_debug_bounds(ast.generics.clone());
    let (impl_generics, ty_generics, where_clause) = bounded_generics.split_for_impl();

    Ok(quote! {
        impl #impl_generics DetailedDescription for #name #ty_generics #where_clause {
            fn describe(&self) -> ::std::string::String {
                #describe_body
            }

            fn field_names() -> &'static [&'static str] {
                &[ #( #field_labels ),* ]
            }

            fn field_types() -> &'static [&'static str] {
                &[ #( #field_types ),* ]
            }

            fn field_count() -> usize {
                #count
            }

            fn struct_kind() -> &'static str {
                #struct_kind
            }

            fn doc_summary() -> &'static str {
                #doc_summary
            }
        }
    })
}

fn collect_named_fields(named: &FieldsNamed) -> syn::Result<Vec<FieldSpec>> {
    let mut specs = Vec::with_capacity(named.named.len());
    for field in &named.named {
        let ident = field
            .ident
            .as_ref()
            .ok_or_else(|| syn::Error::new_spanned(field, "trường có tên bị thiếu định danh"))?;
        specs.push(FieldSpec {
            member: Member::Named(ident.clone()),
            label: ident.to_string(),
            ty_text: field.ty.to_token_stream().to_string(),
            span: field.span(),
        });
    }
    Ok(specs)
}

fn collect_unnamed_fields(unnamed: &FieldsUnnamed) -> syn::Result<Vec<FieldSpec>> {
    let mut specs = Vec::with_capacity(unnamed.unnamed.len());
    for (idx, field) in unnamed.unnamed.iter().enumerate() {
        let index_u32 = u32::try_from(idx)
            .map_err(|_| syn::Error::new_spanned(field, "số lượng trường vượt quá giới hạn u32"))?;
        let span = field.span();
        // Bắt buộc dùng syn::Index thay vì usize thuần để không sinh `self.0usize`.
        specs.push(FieldSpec {
            member: Member::Unnamed(Index {
                index: index_u32,
                span,
            }),
            label: idx.to_string(),
            ty_text: field.ty.to_token_stream().to_string(),
            span,
        });
    }
    Ok(specs)
}

/// Gom các thuộc tính `#[doc = "..."]` (sinh từ `/// ...`) thành tóm tắt một dòng.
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

/// Bổ sung ràng buộc `::std::fmt::Debug` cho từng tham số kiểu `T`, giữ nguyên
/// tham số vòng đời `'a` và hằng số tổng quát `const N: usize`.
fn add_debug_bounds(mut generics: Generics) -> Generics {
    for param in &mut generics.params {
        if let GenericParam::Type(type_param) = param {
            type_param.bounds.push(parse_quote!(::std::fmt::Debug));
        }
    }
    generics
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_named_struct_with_doc_summary() {
        let input = quote! {
            /// Thiết bị giám sát
            /// Chuẩn công nghiệp
            pub struct SensorNode {
                pub id: u64,
                label: String,
            }
        };
        let rendered = expand_tokens(input).unwrap().to_string();
        assert!(rendered.contains("impl DetailedDescription for SensorNode"));
        assert!(rendered.contains("Thiết bị giám sát Chuẩn công nghiệp"));
        assert!(rendered.contains("\"named\""));
        assert!(rendered.contains("\"id\""));
        assert!(rendered.contains("\"u64\""));
    }

    #[test]
    fn expands_tuple_struct_with_unsuffixed_indices() {
        let input = quote! {
            struct Endpoint(String, u16);
        };
        let rendered = expand_tokens(input).unwrap().to_string();
        let compact: String = rendered.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(rendered.contains("\"tuple\""));
        assert!(compact.contains("self.0"));
        assert!(compact.contains("self.1"));
        assert!(!rendered.contains("0usize"));
    }

    #[test]
    fn expands_unit_struct_without_mut_variable() {
        let input = quote! {
            struct Marker;
        };
        let rendered = expand_tokens(input).unwrap().to_string();
        assert!(rendered.contains("\"unit\""));
        assert!(rendered.contains("0usize"));
        assert!(!rendered.contains("let mut out"));
    }

    #[test]
    fn adds_debug_bound_and_preserves_lifetimes_and_const_generics() {
        let input = quote! {
            struct Frame<'a, T, const N: usize>
            where
                T: Clone,
            {
                tag: &'a str,
                items: [T; N],
            }
        };
        let rendered = expand_tokens(input).unwrap().to_string();
        let compact: String = rendered.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(compact.contains("impl<'a,T:::std::fmt::Debug,constN:usize>"));
        assert!(compact.contains("DetailedDescriptionforFrame<'a,T,N>whereT:Clone"));
    }

    #[test]
    fn rejects_enum_with_compile_error_tokens() {
        let input = quote! {
            enum Mode { Fast, Safe }
        };
        let err = expand_tokens(input).unwrap_err();
        assert!(err.to_string().contains("không hỗ trợ enum"));
        assert!(err.to_compile_error().to_string().contains("compile_error"));
    }

    #[test]
    fn rejects_union_with_compile_error_tokens() {
        let input = quote! {
            union RawWord { a: u32, b: f32 }
        };
        let err = expand_tokens(input).unwrap_err();
        assert!(err.to_string().contains("không hỗ trợ union"));
    }

    #[test]
    fn rejects_malformed_tokens_at_parse_stage() {
        let input = quote! {
            struct Broken { x: }
        };
        assert!(expand_tokens(input).is_err());
    }

    #[test]
    fn handles_empty_named_braced_struct() {
        let input = quote! {
            struct Empty {}
        };
        let rendered = expand_tokens(input).unwrap().to_string();
        assert!(rendered.contains("\"named\""));
        assert!(!rendered.contains("let mut out"));
    }
}
