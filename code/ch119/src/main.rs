//! # Chương 119: Xây Dựng OpenDesign Từ Đầu — Hợp Đồng Design Token 4 Tầng, Đồ Thị Cảnh Auto-Layout, Huet Zipper & Hội Đồng Thẩm Định Critique Theater
//!
//! Cài đặt clean-room hoàn toàn bằng **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`,
//! `[dependencies]` trống, không mạng, không đọc/ghi đĩa thật, tất định 100%) mô hình hóa
//! kiến trúc lõi của `nexu-io/open-design` tại commit `de4359c6ee6b4f36f9585b7d6c146e26ccb7f2bf`
//! theo triết lý **Lõi Thuần Hàm / Vỏ Mệnh Lệnh (Functional Core / Imperative Shell)**.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::rc::Rc;

// ============================================================================
// BƯỚC 0: TIỆN ÍCH THOÁT CHUỖI DETERMINISTIC (JSON / HTML)
// ============================================================================

/// Thoát ký tự đặc biệt cho chuỗi JSON thuần `std`.
pub fn escape_json(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

/// Thoát thực thể HTML cho văn bản và giá trị thuộc tính.
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Băm FNV-1a 64-bit tất định (không phụ thuộc seed ngẫu nhiên) để tạo hậu tố slug.
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

// ============================================================================
// BƯỚC 1: HỢP ĐỒNG DESIGN TOKEN 4 TẦNG (`TOKEN_SCHEMA`) & BỘ SINH BẢNG MÀU HSV
// ============================================================================

/// Phân tầng ngữ nghĩa của Design Token trong hệ sinh thái OpenDesign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenLayer {
    /// Tầng A1-identity: bắt buộc, định hình bản sắc thương hiệu (`--bg`, `--fg`, `--accent`, font).
    A1Identity,
    /// Tầng A1-structure: bắt buộc, quyết định cấu trúc (thang chữ, nhịp section, container).
    A1Structure,
    /// Tầng A2: bắt buộc trong `tokens.css` xuất ra, có giá trị dự phòng chuẩn trong `_schema/defaults.css`.
    A2Fallback,
    /// Tầng B-slot: tùy chọn mở rộng; nếu thương hiệu không tách riêng thì alias qua `var(--sibling)`.
    BSlotAlias,
    /// Tầng C-extension: token riêng của từng thương hiệu, phải nằm trong allowlist tường minh.
    CExtension,
}

impl TokenLayer {
    /// Tên chuỗi chuẩn của tầng token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::A1Identity => "A1-identity",
            Self::A1Structure => "A1-structure",
            Self::A2Fallback => "A2",
            Self::BSlotAlias => "B-slot",
            Self::CExtension => "C-extension",
        }
    }
}

/// Đặc tả một mục trong hợp đồng `TOKEN_SCHEMA`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenSpec {
    /// Tên thuộc tính CSS bắt đầu bằng `--`.
    pub name: &'static str,
    /// Tầng ngữ nghĩa của token.
    pub layer: TokenLayer,
    /// Mô tả một dòng cho tài liệu và kiểm toán.
    pub description: &'static str,
    /// Giá trị fallback cho tầng A2 (nếu có).
    pub fallback: Option<&'static str>,
    /// Biểu thức `var(--...)` cho tầng B-slot (nếu có).
    pub alias_to: Option<&'static str>,
}

/// Hợp đồng 4 tầng chuẩn hóa theo `packages/contracts/src/design-systems/token-schema.ts`.
pub const TOKEN_SCHEMA: &[TokenSpec] = &[
    // Surface
    TokenSpec {
        name: "--bg",
        layer: TokenLayer::A1Identity,
        description: "Page background canvas",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--surface",
        layer: TokenLayer::A1Identity,
        description: "Card / lifted container background",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--surface-warm",
        layer: TokenLayer::BSlotAlias,
        description: "Tertiary surface tier",
        fallback: None,
        alias_to: Some("var(--surface)"),
    },
    // Foreground
    TokenSpec {
        name: "--fg",
        layer: TokenLayer::A1Identity,
        description: "Primary text color",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--fg-2",
        layer: TokenLayer::BSlotAlias,
        description: "Secondary text tier",
        fallback: None,
        alias_to: Some("var(--fg)"),
    },
    TokenSpec {
        name: "--muted",
        layer: TokenLayer::A1Identity,
        description: "Subtext / captions",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--meta",
        layer: TokenLayer::BSlotAlias,
        description: "Tertiary metadata tier",
        fallback: None,
        alias_to: Some("var(--muted)"),
    },
    // Border
    TokenSpec {
        name: "--border",
        layer: TokenLayer::A1Identity,
        description: "Default border / card edge",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--border-soft",
        layer: TokenLayer::BSlotAlias,
        description: "Inner row separator",
        fallback: None,
        alias_to: Some("var(--border)"),
    },
    // Accent
    TokenSpec {
        name: "--accent",
        layer: TokenLayer::A1Identity,
        description: "Brand accent (<=2 visible uses per screen)",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--accent-on",
        layer: TokenLayer::A2Fallback,
        description: "Foreground over --accent background",
        fallback: Some("#ffffff"),
        alias_to: None,
    },
    TokenSpec {
        name: "--accent-hover",
        layer: TokenLayer::A2Fallback,
        description: "Hover state for --accent",
        fallback: Some("color-mix(in oklab, var(--accent), black 8%)"),
        alias_to: None,
    },
    TokenSpec {
        name: "--accent-active",
        layer: TokenLayer::A2Fallback,
        description: "Active state for --accent",
        fallback: Some("color-mix(in oklab, var(--accent), black 14%)"),
        alias_to: None,
    },
    // Semantic
    TokenSpec {
        name: "--success",
        layer: TokenLayer::A2Fallback,
        description: "Success state",
        fallback: Some("#16a34a"),
        alias_to: None,
    },
    TokenSpec {
        name: "--warn",
        layer: TokenLayer::A2Fallback,
        description: "Warning state",
        fallback: Some("#eab308"),
        alias_to: None,
    },
    TokenSpec {
        name: "--danger",
        layer: TokenLayer::A2Fallback,
        description: "Danger state",
        fallback: Some("#dc2626"),
        alias_to: None,
    },
    // Typography fonts
    TokenSpec {
        name: "--font-display",
        layer: TokenLayer::A1Identity,
        description: "Display / heading font stack",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--font-body",
        layer: TokenLayer::A1Identity,
        description: "Body font stack",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--font-mono",
        layer: TokenLayer::A2Fallback,
        description: "Monospace font stack",
        fallback: Some("ui-monospace, \"SF Mono\", \"JetBrains Mono\", Menlo, monospace"),
        alias_to: None,
    },
    // Type scale
    TokenSpec {
        name: "--text-xs",
        layer: TokenLayer::A1Structure,
        description: "Type scale extra small",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--text-sm",
        layer: TokenLayer::A1Structure,
        description: "Type scale small",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--text-base",
        layer: TokenLayer::A1Structure,
        description: "Body baseline size",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--text-lg",
        layer: TokenLayer::A1Structure,
        description: "H3 / featured body",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--text-xl",
        layer: TokenLayer::A1Structure,
        description: "H2 scale",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--text-2xl",
        layer: TokenLayer::A1Structure,
        description: "Section title",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--text-3xl",
        layer: TokenLayer::A1Structure,
        description: "H1 scale",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--text-4xl",
        layer: TokenLayer::A1Structure,
        description: "Display / hero scale",
        fallback: None,
        alias_to: None,
    },
    // Leading & tracking
    TokenSpec {
        name: "--leading-body",
        layer: TokenLayer::A1Structure,
        description: "Line-height for reading body",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--leading-tight",
        layer: TokenLayer::A1Structure,
        description: "Line-height for headings",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--tracking-display",
        layer: TokenLayer::A1Structure,
        description: "Letter-spacing for display sizes",
        fallback: None,
        alias_to: None,
    },
    // Spacing
    TokenSpec {
        name: "--space-1",
        layer: TokenLayer::A2Fallback,
        description: "Base spacing 4px tier",
        fallback: Some("4px"),
        alias_to: None,
    },
    TokenSpec {
        name: "--space-2",
        layer: TokenLayer::A2Fallback,
        description: "Base spacing 8px tier",
        fallback: Some("8px"),
        alias_to: None,
    },
    TokenSpec {
        name: "--space-3",
        layer: TokenLayer::A2Fallback,
        description: "Base spacing 12px tier",
        fallback: Some("12px"),
        alias_to: None,
    },
    TokenSpec {
        name: "--space-4",
        layer: TokenLayer::A2Fallback,
        description: "Base spacing 16px tier",
        fallback: Some("16px"),
        alias_to: None,
    },
    TokenSpec {
        name: "--space-5",
        layer: TokenLayer::A2Fallback,
        description: "Base spacing 20px tier",
        fallback: Some("20px"),
        alias_to: None,
    },
    TokenSpec {
        name: "--space-6",
        layer: TokenLayer::A2Fallback,
        description: "Base spacing 24px tier",
        fallback: Some("24px"),
        alias_to: None,
    },
    TokenSpec {
        name: "--space-8",
        layer: TokenLayer::A2Fallback,
        description: "Base spacing 32px tier",
        fallback: Some("32px"),
        alias_to: None,
    },
    TokenSpec {
        name: "--space-12",
        layer: TokenLayer::A2Fallback,
        description: "Base spacing 48px tier",
        fallback: Some("48px"),
        alias_to: None,
    },
    // Section rhythm
    TokenSpec {
        name: "--section-y-desktop",
        layer: TokenLayer::A1Structure,
        description: "Vertical section padding desktop",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--section-y-tablet",
        layer: TokenLayer::A1Structure,
        description: "Vertical section padding tablet",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--section-y-phone",
        layer: TokenLayer::A1Structure,
        description: "Vertical section padding phone",
        fallback: None,
        alias_to: None,
    },
    // Radius
    TokenSpec {
        name: "--radius-sm",
        layer: TokenLayer::A2Fallback,
        description: "Small radius",
        fallback: Some("8px"),
        alias_to: None,
    },
    TokenSpec {
        name: "--radius-md",
        layer: TokenLayer::A2Fallback,
        description: "Medium radius",
        fallback: Some("12px"),
        alias_to: None,
    },
    TokenSpec {
        name: "--radius-lg",
        layer: TokenLayer::A2Fallback,
        description: "Large radius",
        fallback: Some("16px"),
        alias_to: None,
    },
    TokenSpec {
        name: "--radius-pill",
        layer: TokenLayer::A2Fallback,
        description: "Pill radius",
        fallback: Some("9999px"),
        alias_to: None,
    },
    // Elevation
    TokenSpec {
        name: "--elev-flat",
        layer: TokenLayer::A2Fallback,
        description: "No elevation",
        fallback: Some("none"),
        alias_to: None,
    },
    TokenSpec {
        name: "--elev-ring",
        layer: TokenLayer::A2Fallback,
        description: "Hairline ring",
        fallback: Some("0 0 0 1px var(--border)"),
        alias_to: None,
    },
    TokenSpec {
        name: "--elev-raised",
        layer: TokenLayer::A2Fallback,
        description: "Raised surface shadow",
        fallback: Some("0 2px 8px color-mix(in oklab, var(--fg), transparent 92%)"),
        alias_to: None,
    },
    // Focus
    TokenSpec {
        name: "--focus-ring",
        layer: TokenLayer::A2Fallback,
        description: "Keyboard focus indicator",
        fallback: Some("0 0 0 3px color-mix(in oklab, var(--accent), transparent 70%)"),
        alias_to: None,
    },
    // Motion
    TokenSpec {
        name: "--motion-fast",
        layer: TokenLayer::A2Fallback,
        description: "Hover duration",
        fallback: Some("150ms"),
        alias_to: None,
    },
    TokenSpec {
        name: "--motion-base",
        layer: TokenLayer::A2Fallback,
        description: "General transition duration",
        fallback: Some("200ms"),
        alias_to: None,
    },
    TokenSpec {
        name: "--ease-standard",
        layer: TokenLayer::A2Fallback,
        description: "Standard easing curve",
        fallback: Some("cubic-bezier(0.2, 0, 0, 1)"),
        alias_to: None,
    },
    // Layout
    TokenSpec {
        name: "--container-max",
        layer: TokenLayer::A1Structure,
        description: "Max content container width",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--container-gutter-desktop",
        layer: TokenLayer::A1Structure,
        description: "Container side gutter desktop",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--container-gutter-tablet",
        layer: TokenLayer::A1Structure,
        description: "Container side gutter tablet",
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--container-gutter-phone",
        layer: TokenLayer::A1Structure,
        description: "Container side gutter phone",
        fallback: None,
        alias_to: None,
    },
];

/// Danh sách cho phép tường minh cho token mở rộng tầng C theo từng thương hiệu.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BrandExtensionAllowlist {
    brand_tokens: BTreeMap<String, BTreeSet<String>>,
    prefixes: BTreeSet<String>,
}

impl BrandExtensionAllowlist {
    /// Tạo allowlist mặc định giống `BRAND_EXTENSIONS` và `BRAND_EXTENSION_PREFIXES`.
    pub fn opendesign_defaults() -> Self {
        let mut brand_tokens: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        brand_tokens.insert(
            "default".to_string(),
            ["--space-20"].into_iter().map(str::to_string).collect(),
        );
        brand_tokens.insert(
            "openai".to_string(),
            ["--space-16"].into_iter().map(str::to_string).collect(),
        );
        brand_tokens.insert(
            "kami".to_string(),
            [
                "--accent-light",
                "--text-md",
                "--leading-display",
                "--leading-dense",
                "--tracking-eyebrow",
                "--tracking-label",
                "--space-7",
                "--space-18",
                "--space-22",
                "--radius-xs",
                "--radius-xl",
                "--elev-ring-accent",
            ]
            .into_iter()
            .map(str::to_string)
            .collect(),
        );
        let prefixes = ["--tag-bg-"].into_iter().map(str::to_string).collect();
        Self {
            brand_tokens,
            prefixes,
        }
    }

    /// Đăng ký thêm một token tầng C cho thương hiệu cụ thể.
    pub fn allow_brand_token(&mut self, brand: &str, token_name: &str) {
        self.brand_tokens
            .entry(brand.to_string())
            .or_default()
            .insert(token_name.to_string());
    }

    /// Kiểm tra tên token có hợp lệ dưới dạng C-extension cho `brand` hay không.
    pub fn is_allowed(&self, brand: &str, token_name: &str) -> bool {
        if self.prefixes.iter().any(|p| token_name.starts_with(p)) {
            return true;
        }
        self.brand_tokens
            .get(brand)
            .is_some_and(|set| set.contains(token_name))
    }
}

/// Lỗi liên quan đến màu sắc và biên dịch token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenError {
    /// Chuỗi hex màu không hợp lệ.
    InvalidHex(String),
    /// Tham số nền bị thiếu hoặc không hợp lệ.
    InvalidSeed(String),
    /// Phát hiện chu trình tham chiếu `var(--*)`.
    CyclicReference(Vec<String>),
}

impl fmt::Display for TokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHex(raw) => write!(f, "màu hex không hợp lệ: {raw}"),
            Self::InvalidSeed(msg) => write!(f, "hạt giống thương hiệu không hợp lệ: {msg}"),
            Self::CyclicReference(cycle) => {
                write!(
                    f,
                    "phát hiện chu trình tham chiếu token: {}",
                    cycle.join(" -> ")
                )
            }
        }
    }
}

impl Error for TokenError {}

/// Biểu diễn màu RGB với kênh trong `[0.0, 255.0]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgb {
    /// Kênh đỏ (0..255).
    pub r: f64,
    /// Kênh xanh lá (0..255).
    pub g: f64,
    /// Kênh xanh dương (0..255).
    pub b: f64,
}

impl Rgb {
    /// Phân tích `#rgb` hoặc `#rrggbb` thành `Rgb`.
    pub fn from_hex(input: &str) -> Result<Self, TokenError> {
        let trimmed = input.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        let expanded = match hex.len() {
            3 => {
                let mut s = String::with_capacity(6);
                for ch in hex.chars() {
                    if !ch.is_ascii_hexdigit() {
                        return Err(TokenError::InvalidHex(input.to_string()));
                    }
                    s.push(ch);
                    s.push(ch);
                }
                s
            }
            6 => {
                if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err(TokenError::InvalidHex(input.to_string()));
                }
                hex.to_string()
            }
            _ => return Err(TokenError::InvalidHex(input.to_string())),
        };
        let r = u8::from_str_radix(&expanded[0..2], 16)
            .map_err(|_| TokenError::InvalidHex(input.to_string()))?;
        let g = u8::from_str_radix(&expanded[2..4], 16)
            .map_err(|_| TokenError::InvalidHex(input.to_string()))?;
        let b = u8::from_str_radix(&expanded[4..6], 16)
            .map_err(|_| TokenError::InvalidHex(input.to_string()))?;
        Ok(Self {
            r: f64::from(r),
            g: f64::from(g),
            b: f64::from(b),
        })
    }

    /// Định dạng về chuỗi `#rrggbb` viết thường giống `palette.ts`.
    pub fn to_hex(self) -> String {
        let clamp_u8 = |c: f64| -> u8 { ((c + 0.5).floor()).clamp(0.0, 255.0) as u8 };
        format!(
            "#{:02x}{:02x}{:02x}",
            clamp_u8(self.r),
            clamp_u8(self.g),
            clamp_u8(self.b)
        )
    }

    /// Chuyển đổi RGB chuẩn (0..255) sang HSV (`h: 0..360`, `s: 0..1`, `v: 0..1`).
    pub fn to_hsv(self) -> Hsv {
        let rr = self.r / 255.0;
        let gg = self.g / 255.0;
        let bb = self.b / 255.0;
        let max = rr.max(gg).max(bb);
        let min = rr.min(gg).min(bb);
        let d = max - min;
        let s = if max == 0.0 { 0.0 } else { d / max };
        let v = max;
        let mut h = 0.0;
        if d != 0.0 {
            if (max - rr).abs() < 1e-12 {
                h = (gg - bb) / d + if gg < bb { 6.0 } else { 0.0 };
            } else if (max - gg).abs() < 1e-12 {
                h = (bb - rr) / d + 2.0;
            } else {
                h = (rr - gg) / d + 4.0;
            }
            h *= 60.0;
        }
        Hsv { h, s, v }
    }

    /// Trộn alpha `front` phủ lên `back` theo tỷ lệ `amount` (`0..1`).
    pub fn mix(back: Self, front: Self, amount: f64) -> Self {
        Self {
            r: front.r * amount + back.r * (1.0 - amount),
            g: front.g * amount + back.g * (1.0 - amount),
            b: front.b * amount + back.b * (1.0 - amount),
        }
    }

    /// Độ chói cảm nhận nhanh dùng để phân loại nền sáng/tối.
    pub fn quick_luminance(self) -> f64 {
        (0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b) / 255.0
    }

    /// Độ chói tương đối chuẩn WCAG 2.1 có tuyến tính hóa sRGB.
    pub fn wcag_relative_luminance(self) -> f64 {
        let linear = |channel_255: f64| -> f64 {
            let c = (channel_255 / 255.0).clamp(0.0, 1.0);
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    /// Tỷ lệ tương phản WCAG 2.1 trong khoảng `[1.0, 21.0]`.
    pub fn wcag_contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.wcag_relative_luminance();
        let l2 = other.wcag_relative_luminance();
        let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (lighter + 0.05) / (darker + 0.05)
    }
}

/// Không gian màu HSV tương thích Ant Design / TinyColor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsv {
    /// Sắc độ `0..360`.
    pub h: f64,
    /// Độ bão hòa `0..1`.
    pub s: f64,
    /// Độ sáng `0..1`.
    pub v: f64,
}

impl Hsv {
    /// Chuyển HSV về RGB (0..255).
    pub fn to_rgb(self) -> Rgb {
        let hh = (self.h / 360.0) * 6.0;
        let i = hh.floor();
        let f = hh - i;
        let p = self.v * (1.0 - self.s);
        let q = self.v * (1.0 - f * self.s);
        let t = self.v * (1.0 - (1.0 - f) * self.s);
        let mod6 = (i as i64).rem_euclid(6) as usize;
        let r_arr = [self.v, q, p, p, t, self.v];
        let g_arr = [t, self.v, self.v, q, p, p];
        let b_arr = [p, p, t, self.v, self.v, q];
        Rgb {
            r: r_arr[mod6] * 255.0,
            g: g_arr[mod6] * 255.0,
            b: b_arr[mod6] * 255.0,
        }
    }
}

/// Thuật toán sinh chủ đề từ cùng một `SeedToken`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThemeAlgorithm {
    /// Chủ đề sáng tiêu chuẩn.
    Default,
    /// Chủ đề tối (`#141414` mặc định + công thức trộn `DARK_COLOR_MAP`).
    Dark,
    /// Chủ đề mật độ dày (giữ nguyên màu của `Default`, nén khoảng cách & `control_height`).
    Compact,
}

const HUE_STEP: f64 = 2.0;
const SATURATION_STEP: f64 = 0.16;
const SATURATION_STEP2: f64 = 0.05;
const BRIGHTNESS_STEP1: f64 = 0.05;
const BRIGHTNESS_STEP2: f64 = 0.15;
const LIGHT_COLOR_COUNT: usize = 5;
const DARK_COLOR_COUNT: usize = 4;

const DARK_COLOR_MAP: [(usize, f64); 10] = [
    (7, 0.15),
    (6, 0.25),
    (5, 0.30),
    (5, 0.45),
    (5, 0.65),
    (5, 0.85),
    (4, 0.90),
    (3, 0.95),
    (2, 0.97),
    (1, 0.98),
];

fn round_two_decimals(val: f64) -> f64 {
    ((val * 100.0) + 0.5 * val.signum()).floor() / 100.0
}

fn get_ant_hue(hsv: Hsv, i: usize, light: bool) -> f64 {
    let step = HUE_STEP * (i as f64);
    let mut hue = if hsv.h >= 60.0 && hsv.h <= 240.0 {
        if light { hsv.h - step } else { hsv.h + step }
    } else if light {
        hsv.h + step
    } else {
        hsv.h - step
    };
    if hue < 0.0 {
        hue += 360.0;
    } else if hue >= 360.0 {
        hue -= 360.0;
    }
    hue
}

fn get_ant_saturation(hsv: Hsv, i: usize, light: bool) -> f64 {
    if hsv.h == 0.0 && hsv.s == 0.0 {
        return hsv.s;
    }
    let mut saturation = if light {
        hsv.s - SATURATION_STEP * (i as f64)
    } else if i == DARK_COLOR_COUNT {
        hsv.s + SATURATION_STEP
    } else {
        hsv.s + SATURATION_STEP2 * (i as f64)
    };
    if saturation > 1.0 {
        saturation = 1.0;
    }
    if light && i == LIGHT_COLOR_COUNT && saturation > 0.1 {
        saturation = 0.1;
    }
    if saturation < 0.06 {
        saturation = 0.06;
    }
    round_two_decimals(saturation)
}

fn get_ant_value(hsv: Hsv, i: usize, light: bool) -> f64 {
    let mut value = if light {
        hsv.v + BRIGHTNESS_STEP1 * (i as f64)
    } else {
        hsv.v - BRIGHTNESS_STEP2 * (i as f64)
    };
    value = value.clamp(0.0, 1.0);
    round_two_decimals(value)
}

/// Sinh thang màu 10 bậc Ant Design `[5 màu sáng, màu gốc ở chỉ số 5, 4 màu tối]` hoàn toàn tất định.
pub fn generate_palette(
    base_hex: &str,
    algorithm: ThemeAlgorithm,
    dark_bg_hex: Option<&str>,
) -> Result<[String; 10], TokenError> {
    let base_rgb = Rgb::from_hex(base_hex)?;
    let base_hsv = base_rgb.to_hsv();
    let mut light_ladder: Vec<String> = Vec::with_capacity(10);

    for i in (1..=LIGHT_COLOR_COUNT).rev() {
        let hsv = Hsv {
            h: get_ant_hue(base_hsv, i, true),
            s: get_ant_saturation(base_hsv, i, true),
            v: get_ant_value(base_hsv, i, true),
        };
        light_ladder.push(hsv.to_rgb().to_hex());
    }
    light_ladder.push(base_hsv.to_rgb().to_hex());
    for i in 1..=DARK_COLOR_COUNT {
        let hsv = Hsv {
            h: get_ant_hue(base_hsv, i, false),
            s: get_ant_saturation(base_hsv, i, false),
            v: get_ant_value(base_hsv, i, false),
        };
        light_ladder.push(hsv.to_rgb().to_hex());
    }

    if algorithm == ThemeAlgorithm::Dark {
        let bg = Rgb::from_hex(dark_bg_hex.unwrap_or("#141414"))?;
        let mut dark_ladder = Vec::with_capacity(10);
        for (idx1, opacity) in DARK_COLOR_MAP {
            let fg = Rgb::from_hex(&light_ladder[idx1 - 1])?;
            dark_ladder.push(Rgb::mix(bg, fg, opacity).to_hex());
        }
        return dark_ladder
            .try_into()
            .map_err(|_| TokenError::InvalidSeed("kích thước bảng màu phải là 10".to_string()));
    }

    light_ladder
        .try_into()
        .map_err(|_| TokenError::InvalidSeed("kích thước bảng màu phải là 10".to_string()))
}

/// Hạt giống thương hiệu tối giản (~19 trường) làm đầu vào cho bộ suy diễn `derive_tokens`.
#[derive(Debug, Clone, PartialEq)]
pub struct SeedToken {
    /// Định danh thương hiệu (dùng kiểm tra allowlist tầng C).
    pub brand: String,
    /// Màu chủ đạo (`--accent`).
    pub color_primary: String,
    /// Màu thành công (`--success`).
    pub color_success: String,
    /// Màu cảnh báo (`--warn`).
    pub color_warning: String,
    /// Màu lỗi/nguy hiểm (`--danger`).
    pub color_error: String,
    /// Màu thông tin.
    pub color_info: String,
    /// Nền cơ sở (`#ffffff` cho sáng hoặc `#0d1117` cho dark-first).
    pub color_bg_base: String,
    /// Chữ cơ sở (`#000000` cho sáng hoặc `#f8fafc` cho dark-first).
    pub color_text_base: String,
    /// Font tiêu đề.
    pub font_display: String,
    /// Font văn bản chính.
    pub font_body: String,
    /// Font đơn cách (monospace).
    pub font_mono: String,
    /// Cỡ chữ gốc (px, mặc định 14).
    pub font_size: u32,
    /// Đơn vị bước khoảng cách (px, mặc định 4).
    pub size_unit: u32,
    /// Hệ số bước khoảng cách (mặc định 4).
    pub size_step: u32,
    /// Bo góc chuẩn (px, mặc định 6).
    pub border_radius: u32,
    /// Chiều cao điều khiển chuẩn (px, mặc định 32).
    pub control_height: u32,
    /// Độ dày viền (px, mặc định 1).
    pub line_width: u32,
    /// Đơn vị bước chuyển động (giây, mặc định 0.1).
    pub motion_unit: f64,
    /// Thời lượng chuyển động cơ sở (giây, mặc định 0.0).
    pub motion_base: f64,
}

impl SeedToken {
    /// Hạt giống mặc định nền sáng với sắc xanh Ant (`#1677ff`).
    pub fn default_light(brand: &str) -> Self {
        Self {
            brand: brand.to_string(),
            color_primary: "#1677ff".to_string(),
            color_success: "#16a34a".to_string(),
            color_warning: "#eab308".to_string(),
            color_error: "#dc2626".to_string(),
            color_info: "#1677ff".to_string(),
            color_bg_base: "#ffffff".to_string(),
            color_text_base: "#111827".to_string(),
            font_display: "\"Fraunces\", Georgia, serif".to_string(),
            font_body: "\"Inter\", system-ui, sans-serif".to_string(),
            font_mono: "ui-monospace, \"SF Mono\", \"JetBrains Mono\", Menlo, monospace"
                .to_string(),
            font_size: 14,
            size_unit: 4,
            size_step: 4,
            border_radius: 8,
            control_height: 32,
            line_width: 1,
            motion_unit: 0.1,
            motion_base: 0.05,
        }
    }

    /// Hạt giống thương hiệu nền tối (dark-first: nền tối + chữ sáng).
    pub fn dark_first(brand: &str, primary_hex: &str) -> Self {
        let mut s = Self::default_light(brand);
        s.color_primary = primary_hex.to_string();
        s.color_info = primary_hex.to_string();
        s.color_bg_base = "#0f1419".to_string();
        s.color_text_base = "#f3f4f6".to_string();
        s
    }
}

/// Bộ trạng thái tương tác ánh xạ từ thang 10 bậc màu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorStates {
    /// Nền nhạt (`palette[0]`).
    pub bg: String,
    /// Nền nhạt khi hover (`palette[1]`).
    pub bg_hover: String,
    /// Viền (`palette[2]`).
    pub border: String,
    /// Viền khi hover (`palette[3]`).
    pub border_hover: String,
    /// Màu hover (`palette[4]` sáng hoặc `palette[6]` tối).
    pub hover: String,
    /// Màu gốc (`palette[5]`).
    pub base: String,
    /// Màu active (`palette[6]` sáng hoặc `palette[4]` tối).
    pub active: String,
    /// Màu chữ trên nền phụ (`palette[8]`).
    pub text: String,
}

fn states_from_palette(palette: &[String; 10], algorithm: ThemeAlgorithm) -> ColorStates {
    if algorithm == ThemeAlgorithm::Dark {
        ColorStates {
            bg: palette[0].clone(),
            bg_hover: palette[1].clone(),
            border: palette[2].clone(),
            border_hover: palette[3].clone(),
            hover: palette[6].clone(),
            base: palette[5].clone(),
            active: palette[4].clone(),
            text: palette[8].clone(),
        }
    } else {
        ColorStates {
            bg: palette[0].clone(),
            bg_hover: palette[1].clone(),
            border: palette[2].clone(),
            border_hover: palette[3].clone(),
            hover: palette[4].clone(),
            base: palette[5].clone(),
            active: palette[6].clone(),
            text: palette[8].clone(),
        }
    }
}

/// Kiểm tra hạt giống có mang bản sắc nền tối rõ rệt (nền tối <= 0.3 VÀ chữ sáng >= 0.6).
pub fn seed_prefers_dark(seed: &SeedToken) -> Result<bool, TokenError> {
    let bg_lum = Rgb::from_hex(&seed.color_bg_base)?.quick_luminance();
    let fg_lum = Rgb::from_hex(&seed.color_text_base)?.quick_luminance();
    Ok(bg_lum <= 0.3 && fg_lum >= 0.6)
}

/// Thuật toán mặc định cho thương hiệu dựa trên `seed_prefers_dark`.
pub fn default_theme_algorithm(seed: &SeedToken) -> Result<ThemeAlgorithm, TokenError> {
    if seed_prefers_dark(seed)? {
        Ok(ThemeAlgorithm::Dark)
    } else {
        Ok(ThemeAlgorithm::Default)
    }
}

fn to_even(n: f64) -> u32 {
    let r = (n + 0.5).floor() as u32;
    if r.is_multiple_of(2) { r } else { r + 1 }
}

fn font_size_ladder(base: u32) -> [u32; 10] {
    let mut out = [0u32; 10];
    let base_f = f64::from(base);
    for (i, slot) in out.iter_mut().enumerate() {
        if i == 1 {
            *slot = base;
        } else {
            let exp = ((i as f64) - 1.0) / 5.0;
            *slot = to_even(base_f * exp.exp());
        }
    }
    out
}

/// Tập token đã được suy diễn đầy đủ từ một `SeedToken` và `ThemeAlgorithm`.
#[derive(Debug, Clone, PartialEq)]
pub struct DerivedTokens {
    /// Thuật toán đã dùng.
    pub algorithm: ThemeAlgorithm,
    /// Thang 10 bậc màu chủ đạo.
    pub primary_palette: [String; 10],
    /// Trạng thái màu chủ đạo.
    pub primary: ColorStates,
    /// Trạng thái màu thành công.
    pub success: ColorStates,
    /// Trạng thái màu cảnh báo.
    pub warning: ColorStates,
    /// Trạng thái màu lỗi.
    pub error: ColorStates,
    /// Trạng thái màu thông tin.
    pub info: ColorStates,
    /// Nền trang (`--bg`).
    pub color_bg_layout: String,
    /// Nền thẻ nổi (`--surface`).
    pub color_bg_container: String,
    /// Nền bậc cao (`--surface-warm`).
    pub color_bg_elevated: String,
    /// Chữ chính (`--fg`).
    pub color_text: String,
    /// Chữ phụ (`--fg-2`).
    pub color_text_secondary: String,
    /// Chữ mờ (`--muted`).
    pub color_text_tertiary: String,
    /// Viền chính (`--border`).
    pub color_border: String,
    /// Viền mảnh (`--border-soft`).
    pub color_border_soft: String,
    /// Thang 10 cỡ chữ (px).
    pub font_sizes: [u32; 10],
    /// Thang 8 bước khoảng cách (px).
    pub spacing_scale: [u32; 8],
    /// Bo góc nhỏ (`--radius-sm`).
    pub border_radius_sm: u32,
    /// Bo góc vừa (`--radius-md`).
    pub border_radius_md: u32,
    /// Bo góc lớn (`--radius-lg`).
    pub border_radius_lg: u32,
    /// Chiều cao điều khiển.
    pub control_height: u32,
    /// Độ dày viền.
    pub line_width: u32,
    /// Thời lượng nhanh.
    pub motion_fast: String,
    /// Thời lượng chuẩn.
    pub motion_base: String,
}

/// Suy diễn toàn bộ hệ token từ một `SeedToken` và `ThemeAlgorithm` không cần LLM.
pub fn derive_tokens(
    seed: &SeedToken,
    algorithm: ThemeAlgorithm,
) -> Result<DerivedTokens, TokenError> {
    if seed.font_size == 0 || seed.size_unit == 0 {
        return Err(TokenError::InvalidSeed(
            "font_size và size_unit phải lớn hơn 0".to_string(),
        ));
    }
    let is_dark = algorithm == ThemeAlgorithm::Dark;
    let is_compact = algorithm == ThemeAlgorithm::Compact;
    let dark_first = seed_prefers_dark(seed)?;
    let canvas_dark = is_dark || dark_first;

    let bg_base_hex = if dark_first {
        seed.color_bg_base.clone()
    } else if is_dark {
        "#141414".to_string()
    } else {
        let bg = Rgb::from_hex(&seed.color_bg_base)?;
        if bg.quick_luminance() >= 0.72 {
            seed.color_bg_base.clone()
        } else {
            "#ffffff".to_string()
        }
    };
    let text_base_hex = if canvas_dark {
        let fg = Rgb::from_hex(&seed.color_text_base)?;
        if dark_first && fg.quick_luminance() >= 0.6 {
            seed.color_text_base.clone()
        } else {
            "#ffffff".to_string()
        }
    } else {
        let fg = Rgb::from_hex(&seed.color_text_base)?;
        if fg.quick_luminance() <= 0.45 {
            seed.color_text_base.clone()
        } else {
            "#000000".to_string()
        }
    };

    let state_alg = if canvas_dark {
        ThemeAlgorithm::Dark
    } else {
        algorithm
    };
    let dark_bg_opt = if canvas_dark {
        Some(bg_base_hex.as_str())
    } else {
        None
    };

    let primary_palette = generate_palette(&seed.color_primary, state_alg, dark_bg_opt)?;
    let primary = states_from_palette(&primary_palette, state_alg);
    let success = states_from_palette(
        &generate_palette(&seed.color_success, state_alg, dark_bg_opt)?,
        state_alg,
    );
    let warning = states_from_palette(
        &generate_palette(&seed.color_warning, state_alg, dark_bg_opt)?,
        state_alg,
    );
    let error = states_from_palette(
        &generate_palette(&seed.color_error, state_alg, dark_bg_opt)?,
        state_alg,
    );
    let info = states_from_palette(
        &generate_palette(&seed.color_info, state_alg, dark_bg_opt)?,
        state_alg,
    );

    let text_rgb = Rgb::from_hex(&text_base_hex)?;
    let bg_rgb = Rgb::from_hex(&bg_base_hex)?;
    let alpha_over = |a: f64| Rgb::mix(bg_rgb, text_rgb, a).to_hex();

    let (text_alphas, border_alpha, border_soft_alpha) = if canvas_dark {
        ([0.85, 0.65, 0.45], 0.18, 0.12)
    } else {
        ([0.88, 0.65, 0.45], 0.15, 0.06)
    };

    let color_text = alpha_over(text_alphas[0]);
    let color_text_secondary = alpha_over(text_alphas[1]);
    let color_text_tertiary = alpha_over(text_alphas[2]);
    let color_border = alpha_over(border_alpha);
    let color_border_soft = alpha_over(border_soft_alpha);
    let color_bg_layout = alpha_over(0.04);
    let color_bg_container = bg_base_hex.clone();
    let color_bg_elevated = if canvas_dark {
        alpha_over(0.08)
    } else {
        bg_base_hex
    };

    let font_sizes = font_size_ladder(seed.font_size);
    let step = if is_compact {
        seed.size_step.saturating_sub(2).max(2)
    } else {
        seed.size_step
    };
    let offsets: [i32; 8] = if is_compact {
        [-1, 0, 0, 1, 2, 2, 4, 6]
    } else {
        [-3, -2, -1, 0, 1, 2, 4, 8]
    };
    let mut spacing_scale = [0u32; 8];
    for (idx, offset) in offsets.iter().enumerate() {
        let factor = ((step as i32) + offset).max(1) as u32;
        spacing_scale[idx] = seed.size_unit * factor;
    }

    let border_radius_sm = (seed.border_radius / 3).max(1);
    let border_radius_md = ((seed.border_radius * 2) / 3).max(2);
    let border_radius_lg = seed.border_radius + 2;
    let control_height = if is_compact { 28 } else { seed.control_height };

    let dur = |secs: f64| -> String {
        let ms = (secs * 1000.0 + 0.5).floor() as u32;
        format!("{ms}ms")
    };

    Ok(DerivedTokens {
        algorithm,
        primary_palette,
        primary,
        success,
        warning,
        error,
        info,
        color_bg_layout,
        color_bg_container,
        color_bg_elevated,
        color_text,
        color_text_secondary,
        color_text_tertiary,
        color_border,
        color_border_soft,
        font_sizes,
        spacing_scale,
        border_radius_sm,
        border_radius_md,
        border_radius_lg,
        control_height,
        line_width: seed.line_width,
        motion_fast: dur(seed.motion_base + seed.motion_unit),
        motion_base: dur(seed.motion_base + seed.motion_unit * 2.0),
    })
}

/// Mức tin cậy nguồn gốc của mỗi token trong hợp đồng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenConfidence {
    /// Khớp trực tiếp tên chuẩn trong `TOKEN_SCHEMA`.
    High,
    /// Ánh xạ qua heuristic vai trò (`ROLE_HINTS`).
    Medium,
    /// Suy diễn từ `SeedToken` + thuật toán HSV.
    Derived,
    /// Điền tự động từ giá trị dự phòng tầng A2.
    Fallback,
    /// Tham chiếu sang token cùng cấp ở tầng B-slot.
    Alias,
    /// Giá trị mặc định bảo thủ khi nguồn thiếu hẳn.
    Low,
}

/// Ràng buộc một token cụ thể kèm siêu dữ liệu tầng và lý do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenBinding {
    /// Tên CSS variable (`--*`).
    pub name: String,
    /// Tầng ngữ nghĩa.
    pub layer: TokenLayer,
    /// Giá trị CSS.
    pub value: String,
    /// Độ tin cậy nguồn gốc.
    pub confidence: TokenConfidence,
    /// Lý giải ngắn gọn.
    pub reason: String,
}

/// Token thô nhập vào từ trang web hoặc gói thiết kế bên ngoài.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceToken {
    /// Tên biến nguồn (ví dụ `--primary`, `--background`, `--accent`).
    pub name: String,
    /// Giá trị CSS thô.
    pub value: String,
    /// Tệp hoặc nguồn gốc.
    pub source: String,
}

/// Xếp hạng chất lượng hợp đồng token biên dịch được.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractGrade {
    /// >= 80 điểm.
    Excellent,
    /// >= 60 điểm.
    Usable,
    /// >= 40 điểm.
    NeedsReview,
    /// < 40 điểm.
    NeedsRebuild,
}

/// Kết quả kiểm tra tính hợp lệ của đồ thị `var(--*)` và craft lint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenValidationReport {
    /// `true` khi không có lỗi schema, tham chiếu treo hoặc chu trình.
    pub ok: bool,
    /// Danh sách lỗi nghiêm trọng.
    pub errors: Vec<String>,
    /// Danh sách cảnh báo thủ công mỹ nghệ (ví dụ vượt ngân sách `--accent`).
    pub warnings: Vec<String>,
    /// Số lần xuất hiện `var(--accent)` bên ngoài `:root`.
    pub accent_usage_count: usize,
}

/// Tập token đầy đủ thuộc một thương hiệu, lưu tất định theo `BTreeMap`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSet {
    /// Tên thương hiệu sở hữu.
    pub brand: String,
    /// Bản đồ tên token -> ràng buộc chi tiết.
    pub bindings: BTreeMap<String, TokenBinding>,
}

/// Trích xuất mọi định danh `--*` được nhắc tới trong `var(--...)`.
pub fn extract_var_references(css_value: &str) -> Vec<String> {
    let mut refs = Vec::new();
    let mut rest = css_value;
    while let Some(idx) = rest.find("var(") {
        let after = &rest[idx + 4..];
        let trimmed = after.trim_start();
        if trimmed.starts_with("--") {
            let name_len = trimmed
                .char_indices()
                .take_while(|&(_, c)| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                .last()
                .map(|(i, c)| i + c.len_utf8())
                .unwrap_or(0);
            if name_len > 2 {
                refs.push(trimmed[..name_len].to_string());
            }
        }
        rest = after;
    }
    refs
}

fn is_color_like(val: &str) -> bool {
    let v = val.trim().to_ascii_lowercase();
    v.starts_with('#')
        || v.starts_with("rgb(")
        || v.starts_with("rgba(")
        || v.starts_with("hsl(")
        || v.starts_with("oklch(")
        || v.starts_with("color-mix(")
        || v.starts_with("var(")
}

fn role_hint_needles(schema_name: &str) -> Option<&'static [&'static str]> {
    match schema_name {
        "--bg" => Some(&["background", "bg"]),
        "--surface" => Some(&["surface", "card", "panel"]),
        "--fg" => Some(&["foreground", "text", "fg"]),
        "--muted" => Some(&["muted", "subtext", "placeholder"]),
        "--border" => Some(&["border"]),
        "--accent" => Some(&["accent", "primary", "brand"]),
        "--font-display" => Some(&["font-display", "font-heading", "font-title"]),
        "--font-body" => Some(&["font-body", "font-sans", "font-family"]),
        _ => None,
    }
}

fn default_a1_value(name: &str) -> &'static str {
    match name {
        "--bg" => "#f8fafc",
        "--surface" => "#ffffff",
        "--fg" => "#111827",
        "--muted" => "#6b7280",
        "--border" => "#d1d5db",
        "--accent" => "#2563eb",
        "--font-display" => "\"Fraunces\", Georgia, serif",
        "--font-body" => "\"Inter\", system-ui, sans-serif",
        "--text-xs" => "0.75rem",
        "--text-sm" => "0.875rem",
        "--text-base" => "1rem",
        "--text-lg" => "1.125rem",
        "--text-xl" => "1.375rem",
        "--text-2xl" => "1.75rem",
        "--text-3xl" => "2.25rem",
        "--text-4xl" => "3rem",
        "--leading-body" => "1.55",
        "--leading-tight" => "1.15",
        "--tracking-display" => "-0.02em",
        "--section-y-desktop" => "96px",
        "--section-y-tablet" => "68px",
        "--section-y-phone" => "48px",
        "--container-max" => "1120px",
        "--container-gutter-desktop" => "32px",
        "--container-gutter-tablet" => "24px",
        "--container-gutter-phone" => "16px",
        _ => "initial",
    }
}

impl TokenSet {
    /// Xây `TokenSet` đạt chuẩn 100% hợp đồng `TOKEN_SCHEMA` từ kết quả suy diễn HSV.
    pub fn from_derived(seed: &SeedToken, derived: &DerivedTokens) -> Self {
        let mut bindings = BTreeMap::new();
        for spec in TOKEN_SCHEMA {
            let (value, confidence, reason) = match spec.name {
                "--bg" => (
                    derived.color_bg_layout.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ colorBgLayout",
                ),
                "--surface" => (
                    derived.color_bg_container.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ colorBgContainer",
                ),
                "--surface-warm" => (
                    derived.color_bg_elevated.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ colorBgElevated",
                ),
                "--fg" => (
                    derived.color_text.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ alphaOver text[0]",
                ),
                "--fg-2" => (
                    derived.color_text_secondary.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ alphaOver text[1]",
                ),
                "--muted" => (
                    derived.color_text_tertiary.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ alphaOver text[2]",
                ),
                "--meta" => (
                    "var(--muted)".to_string(),
                    TokenConfidence::Alias,
                    "Alias về --muted",
                ),
                "--border" => (
                    derived.color_border.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ alphaOver border",
                ),
                "--border-soft" => (
                    derived.color_border_soft.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ alphaOver borderSecondary",
                ),
                "--accent" => (
                    derived.primary.base.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ primaryPalette[5]",
                ),
                "--accent-hover" => (
                    derived.primary.hover.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ thang màu primary hover",
                ),
                "--accent-active" => (
                    derived.primary.active.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ thang màu primary active",
                ),
                "--success" => (
                    derived.success.base.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ success palette",
                ),
                "--warn" => (
                    derived.warning.base.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ warning palette",
                ),
                "--danger" => (
                    derived.error.base.clone(),
                    TokenConfidence::Derived,
                    "Suy diễn từ error palette",
                ),
                "--font-display" => (
                    seed.font_display.clone(),
                    TokenConfidence::Derived,
                    "Lấy từ hạt giống font_display",
                ),
                "--font-body" => (
                    seed.font_body.clone(),
                    TokenConfidence::Derived,
                    "Lấy từ hạt giống font_body",
                ),
                "--font-mono" => (
                    seed.font_mono.clone(),
                    TokenConfidence::Derived,
                    "Lấy từ hạt giống font_mono",
                ),
                "--text-xs" => (
                    format!("{}px", derived.font_sizes[0]),
                    TokenConfidence::Derived,
                    "Thang chữ mô-đun bước 0",
                ),
                "--text-sm" => (
                    format!("{}px", derived.font_sizes[0]),
                    TokenConfidence::Derived,
                    "Thang chữ mô-đun bước SM",
                ),
                "--text-base" => (
                    format!("{}px", derived.font_sizes[1]),
                    TokenConfidence::Derived,
                    "Thang chữ mô-đun bước gốc",
                ),
                "--text-lg" => (
                    format!("{}px", derived.font_sizes[2]),
                    TokenConfidence::Derived,
                    "Thang chữ mô-đun bước LG",
                ),
                "--text-xl" => (
                    format!("{}px", derived.font_sizes[3]),
                    TokenConfidence::Derived,
                    "Thang chữ mô-đun bước XL",
                ),
                "--text-2xl" => (
                    format!("{}px", derived.font_sizes[4]),
                    TokenConfidence::Derived,
                    "Thang chữ mô-đun bước 2XL",
                ),
                "--text-3xl" => (
                    format!("{}px", derived.font_sizes[5]),
                    TokenConfidence::Derived,
                    "Thang chữ mô-đun bước 3XL",
                ),
                "--text-4xl" => (
                    format!("{}px", derived.font_sizes[6]),
                    TokenConfidence::Derived,
                    "Thang chữ mô-đun bước 4XL",
                ),
                "--space-1" => (
                    format!("{}px", derived.spacing_scale[0]),
                    TokenConfidence::Derived,
                    "Nhịp khoảng cách bước 1",
                ),
                "--space-2" => (
                    format!("{}px", derived.spacing_scale[1]),
                    TokenConfidence::Derived,
                    "Nhịp khoảng cách bước 2",
                ),
                "--space-3" => (
                    format!("{}px", derived.spacing_scale[2]),
                    TokenConfidence::Derived,
                    "Nhịp khoảng cách bước 3",
                ),
                "--space-4" => (
                    format!("{}px", derived.spacing_scale[3]),
                    TokenConfidence::Derived,
                    "Nhịp khoảng cách bước 4",
                ),
                "--space-5" => (
                    format!("{}px", derived.spacing_scale[4]),
                    TokenConfidence::Derived,
                    "Nhịp khoảng cách bước 5",
                ),
                "--space-6" => (
                    format!("{}px", derived.spacing_scale[5]),
                    TokenConfidence::Derived,
                    "Nhịp khoảng cách bước 6",
                ),
                "--space-8" => (
                    format!("{}px", derived.spacing_scale[6]),
                    TokenConfidence::Derived,
                    "Nhịp khoảng cách bước 8",
                ),
                "--space-12" => (
                    format!("{}px", derived.spacing_scale[7]),
                    TokenConfidence::Derived,
                    "Nhịp khoảng cách bước 12",
                ),
                "--radius-sm" => (
                    format!("{}px", derived.border_radius_sm),
                    TokenConfidence::Derived,
                    "Bo góc nhỏ",
                ),
                "--radius-md" => (
                    format!("{}px", derived.border_radius_md),
                    TokenConfidence::Derived,
                    "Bo góc vừa",
                ),
                "--radius-lg" => (
                    format!("{}px", derived.border_radius_lg),
                    TokenConfidence::Derived,
                    "Bo góc lớn",
                ),
                "--motion-fast" => (
                    derived.motion_fast.clone(),
                    TokenConfidence::Derived,
                    "Thời lượng nhanh",
                ),
                "--motion-base" => (
                    derived.motion_base.clone(),
                    TokenConfidence::Derived,
                    "Thời lượng chuẩn",
                ),
                _ => {
                    if let Some(fb) = spec.fallback {
                        (fb.to_string(), TokenConfidence::Fallback, "Dự phòng A2")
                    } else if let Some(alias) = spec.alias_to {
                        (alias.to_string(), TokenConfidence::Alias, "Alias B-slot")
                    } else {
                        (
                            default_a1_value(spec.name).to_string(),
                            TokenConfidence::Derived,
                            "Giá trị cấu trúc mặc định",
                        )
                    }
                }
            };
            bindings.insert(
                spec.name.to_string(),
                TokenBinding {
                    name: spec.name.to_string(),
                    layer: spec.layer,
                    value,
                    confidence,
                    reason: reason.to_string(),
                },
            );
        }
        Self {
            brand: seed.brand.clone(),
            bindings,
        }
    }

    /// Biên dịch token thô bên ngoài vào hợp đồng `TOKEN_SCHEMA` theo `token-contract.ts`.
    pub fn build_contract(
        brand: &str,
        sources: &[SourceToken],
        allowlist: &BrandExtensionAllowlist,
    ) -> (Self, ContractGrade, u32) {
        let mut bindings = BTreeMap::new();
        for spec in TOKEN_SCHEMA {
            let exact = sources
                .iter()
                .find(|s| s.name.trim() == spec.name && !s.value.trim().is_empty());
            if let Some(tok) = exact {
                bindings.insert(
                    spec.name.to_string(),
                    TokenBinding {
                        name: spec.name.to_string(),
                        layer: spec.layer,
                        value: tok.value.trim().to_string(),
                        confidence: TokenConfidence::High,
                        reason: format!("Khớp trực tiếp từ nguồn {}", tok.source),
                    },
                );
                continue;
            }
            if let Some(needles) = role_hint_needles(spec.name)
                && let Some(cand) = sources.iter().find(|s| {
                    let norm = s.name.trim().trim_start_matches("--").to_ascii_lowercase();
                    let matches_name = needles.iter().any(|n| norm.contains(n));
                    let matches_type = if matches!(
                        spec.name,
                        "--bg" | "--surface" | "--fg" | "--muted" | "--border" | "--accent"
                    ) {
                        is_color_like(&s.value)
                    } else {
                        !s.value.trim().is_empty()
                    };
                    matches_name && matches_type
                })
            {
                bindings.insert(
                    spec.name.to_string(),
                    TokenBinding {
                        name: spec.name.to_string(),
                        layer: spec.layer,
                        value: cand.value.trim().to_string(),
                        confidence: TokenConfidence::Medium,
                        reason: format!("Ánh xạ theo vai trò từ {}", cand.name),
                    },
                );
                continue;
            }
            if spec.layer == TokenLayer::BSlotAlias
                && let Some(alias) = spec.alias_to
            {
                bindings.insert(
                    spec.name.to_string(),
                    TokenBinding {
                        name: spec.name.to_string(),
                        layer: spec.layer,
                        value: alias.to_string(),
                        confidence: TokenConfidence::Alias,
                        reason: format!("Alias B-slot tới {alias}"),
                    },
                );
                continue;
            }
            if let Some(fb) = spec.fallback {
                bindings.insert(
                    spec.name.to_string(),
                    TokenBinding {
                        name: spec.name.to_string(),
                        layer: spec.layer,
                        value: fb.to_string(),
                        confidence: TokenConfidence::Fallback,
                        reason: "Dùng giá trị dự phòng tầng A2".to_string(),
                    },
                );
                continue;
            }
            bindings.insert(
                spec.name.to_string(),
                TokenBinding {
                    name: spec.name.to_string(),
                    layer: spec.layer,
                    value: default_a1_value(spec.name).to_string(),
                    confidence: TokenConfidence::Low,
                    reason: "Không có nguồn; dùng giá trị bảo thủ".to_string(),
                },
            );
        }

        // Gắn thêm các token tầng C nằm trong allowlist.
        for src in sources {
            let name = src.name.trim();
            if !bindings.contains_key(name) && allowlist.is_allowed(brand, name) {
                bindings.insert(
                    name.to_string(),
                    TokenBinding {
                        name: name.to_string(),
                        layer: TokenLayer::CExtension,
                        value: src.value.trim().to_string(),
                        confidence: TokenConfidence::High,
                        reason: format!("Token tầng C trong allowlist thương hiệu {brand}"),
                    },
                );
            }
        }

        let a1_total = bindings
            .values()
            .filter(|b| matches!(b.layer, TokenLayer::A1Identity | TokenLayer::A1Structure))
            .count();
        let a1_backed = bindings
            .values()
            .filter(|b| {
                matches!(b.layer, TokenLayer::A1Identity | TokenLayer::A1Structure)
                    && matches!(
                        b.confidence,
                        TokenConfidence::High | TokenConfidence::Medium
                    )
            })
            .count();
        let fallback_cnt = bindings
            .values()
            .filter(|b| {
                matches!(
                    b.confidence,
                    TokenConfidence::Fallback | TokenConfidence::Low
                )
            })
            .count();
        let alias_cnt = bindings
            .values()
            .filter(|b| b.confidence == TokenConfidence::Alias)
            .count();
        let total = bindings.len().max(1);
        let a1_cov = if a1_total == 0 {
            1.0
        } else {
            a1_backed as f64 / a1_total as f64
        };
        let non_fb = 1.0 - (fallback_cnt as f64 / total as f64);
        let non_alias = 1.0 - (alias_cnt as f64 / total as f64);
        let score = ((a1_cov * 0.7 + non_fb * 0.2 + non_alias * 0.1) * 100.0).round() as u32;
        let grade = match score {
            80..=100 => ContractGrade::Excellent,
            60..=79 => ContractGrade::Usable,
            40..=59 => ContractGrade::NeedsReview,
            _ => ContractGrade::NeedsRebuild,
        };
        (
            Self {
                brand: brand.to_string(),
                bindings,
            },
            grade,
            score,
        )
    }

    /// Kiểm tra hợp đồng token: đủ mục chuẩn, cho phép tầng C, không `var()` treo,
    /// không chu trình tham chiếu, và không vượt quá 2 lần dùng `var(--accent)`.
    pub fn validate(
        &self,
        allowlist: &BrandExtensionAllowlist,
        body_markup: Option<&str>,
    ) -> TokenValidationReport {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();

        for spec in TOKEN_SCHEMA {
            if !self.bindings.contains_key(spec.name) {
                errors.push(format!("thiếu token bắt buộc trong schema: {}", spec.name));
            }
        }

        let schema_names: BTreeSet<&str> = TOKEN_SCHEMA.iter().map(|s| s.name).collect();
        for (name, binding) in &self.bindings {
            if !schema_names.contains(name.as_str())
                && !(binding.layer == TokenLayer::CExtension
                    && allowlist.is_allowed(&self.brand, name))
            {
                errors.push(format!(
                    "token ngoài schema không nằm trong allowlist của {}: {name}",
                    self.brand
                ));
            }
            for target in extract_var_references(&binding.value) {
                if !self.bindings.contains_key(&target) {
                    errors.push(format!(
                        "{name} tham chiếu tới token chưa khai báo: {target}"
                    ));
                }
            }
        }

        if let Err(TokenError::CyclicReference(cycle)) = self.detect_var_cycles() {
            errors.push(format!("chu trình var(--*): {}", cycle.join(" -> ")));
        }

        let mut accent_usage_count = 0usize;
        if let Some(body) = body_markup {
            for target in extract_var_references(body) {
                if !self.bindings.contains_key(&target) {
                    errors.push(format!("artifact tham chiếu token chưa khai báo: {target}"));
                }
                if target == "--accent" {
                    accent_usage_count += 1;
                }
            }
            if accent_usage_count > 2 {
                warnings.push(format!(
                    "var(--accent) xuất hiện {accent_usage_count} lần trên màn hình (ngưỡng craft lint <= 2)"
                ));
            }
        }

        TokenValidationReport {
            ok: errors.is_empty(),
            errors,
            warnings,
            accent_usage_count,
        }
    }

    /// Phát hiện chu trình trên đồ thị tham chiếu `var(--*)` bằng DFS 3 màu.
    pub fn detect_var_cycles(&self) -> Result<(), TokenError> {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Color {
            White,
            Gray,
            Black,
        }
        let mut color: BTreeMap<&str, Color> = self
            .bindings
            .keys()
            .map(|k| (k.as_str(), Color::White))
            .collect();
        let mut stack: Vec<String> = Vec::new();

        fn dfs<'a>(
            node: &'a str,
            bindings: &'a BTreeMap<String, TokenBinding>,
            color: &mut BTreeMap<&'a str, Color>,
            stack: &mut Vec<String>,
        ) -> Result<(), TokenError> {
            color.insert(node, Color::Gray);
            stack.push(node.to_string());
            if let Some(binding) = bindings.get(node) {
                for next in extract_var_references(&binding.value) {
                    match color.get(next.as_str()).copied() {
                        Some(Color::Gray) => {
                            let start = stack.iter().position(|x| x == &next).unwrap_or(0);
                            let mut cyc = stack[start..].to_vec();
                            cyc.push(next);
                            return Err(TokenError::CyclicReference(cyc));
                        }
                        Some(Color::White) => {
                            if let Some((key, _)) = bindings.get_key_value(&next) {
                                dfs(key.as_str(), bindings, color, stack)?;
                            }
                        }
                        _ => {}
                    }
                }
            }
            stack.pop();
            color.insert(node, Color::Black);
            Ok(())
        }

        for k in self.bindings.keys() {
            if color.get(k.as_str()) == Some(&Color::White) {
                dfs(k.as_str(), &self.bindings, &mut color, &mut stack)?;
            }
        }
        Ok(())
    }

    /// Giải chuỗi `var(--x)` hoặc giá trị màu trực tiếp về giá trị cuối cùng (chống vòng lặp).
    pub fn resolve_value(&self, raw: &str) -> Option<String> {
        let mut current = raw.trim().to_string();
        for _ in 0..8 {
            if let Some(inner) = current
                .strip_prefix("var(")
                .and_then(|s| s.strip_suffix(')'))
            {
                let key = inner.split(',').next().unwrap_or("").trim();
                if let Some(next_val) = self.bindings.get(key) {
                    current = next_val.value.trim().to_string();
                    continue;
                }
                return None;
            }
            return Some(current);
        }
        None
    }

    /// Xuất `tokens.css` theo thứ tự chuẩn của `TOKEN_SCHEMA` rồi tới tầng C.
    pub fn emit_tokens_css(&self) -> String {
        let mut out = String::from(":root {\n");
        let mut emitted = BTreeSet::new();
        for spec in TOKEN_SCHEMA {
            if let Some(b) = self.bindings.get(spec.name) {
                out.push_str(&format!("  {}: {};\n", b.name, b.value));
                emitted.insert(b.name.as_str());
            }
        }
        for (name, b) in &self.bindings {
            if !emitted.contains(name.as_str()) {
                out.push_str(&format!("  {}: {};\n", b.name, b.value));
            }
        }
        out.push_str("}\n");
        out
    }

    /// Xuất `design-tokens.json` tất định theo thứ tự `BTreeMap`.
    pub fn emit_tokens_json(&self) -> String {
        let mut out = String::from("{\n");
        out.push_str(&format!(
            "  \"brand\": \"{}\",\n  \"tokens\": {{\n",
            escape_json(&self.brand)
        ));
        let len = self.bindings.len();
        for (idx, (k, b)) in self.bindings.iter().enumerate() {
            let comma = if idx + 1 == len { "" } else { "," };
            out.push_str(&format!(
                "    \"{}\": {{\"layer\": \"{}\", \"value\": \"{}\"}}{}\n",
                escape_json(k),
                b.layer.as_str(),
                escape_json(&b.value),
                comma
            ));
        }
        out.push_str("  }\n}\n");
        out
    }

    /// Xuất cấu hình `@theme` cho Tailwind v4 liên kết trực tiếp tới biến CSS gốc.
    pub fn emit_tailwind_v4_css(&self) -> String {
        let mut out = String::from("@theme {\n");
        let mappings = [
            ("--color-bg", "--bg"),
            ("--color-surface", "--surface"),
            ("--color-fg", "--fg"),
            ("--color-muted", "--muted"),
            ("--color-border", "--border"),
            ("--color-accent", "--accent"),
            ("--font-display", "--font-display"),
            ("--font-sans", "--font-body"),
            ("--font-mono", "--font-mono"),
            ("--radius-sm", "--radius-sm"),
            ("--radius-md", "--radius-md"),
            ("--radius-lg", "--radius-lg"),
        ];
        for (tw_key, od_key) in mappings {
            if self.bindings.contains_key(od_key) {
                out.push_str(&format!("  {tw_key}: var({od_key});\n"));
            }
        }
        out.push_str("}\n");
        out
    }
}

// ============================================================================
// BƯỚC 2: ĐỒ THỊ CẢNH FIGMA IR BẤT BIẾN & CATAMORPHISM AUTO-LAYOUT 2 LƯỢT
// ============================================================================

/// Hướng xếp con trong khung Auto-Layout / Flexbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexDirection {
    /// Xếp ngang từ trái sang phải.
    Row,
    /// Xếp dọc từ trên xuống dưới.
    Column,
}

/// Căn lề trên trục vuông góc (cross-axis).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignItems {
    /// Căn đầu trục phụ.
    Start,
    /// Căn giữa trục phụ.
    Center,
    /// Căn cuối trục phụ.
    End,
    /// Giãn đầy kích thước còn trống trên trục phụ.
    Stretch,
}

/// Đệm bốn cạnh của một `Frame`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edges {
    /// Đệm trên.
    pub top: f64,
    /// Đệm phải.
    pub right: f64,
    /// Đệm dưới.
    pub bottom: f64,
    /// Đệm trái.
    pub left: f64,
}

impl Edges {
    /// Đệm đồng nhất bốn phía.
    pub const fn all(v: f64) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    /// Tổng đệm ngang (`left + right`).
    pub const fn horizontal(self) -> f64 {
        self.left + self.right
    }

    /// Tổng đệm dọc (`top + bottom`).
    pub const fn vertical(self) -> f64 {
        self.top + self.bottom
    }
}

/// Thông số Auto-Layout cho nút `Frame`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoLayout {
    /// Hướng xếp trục chính.
    pub direction: FlexDirection,
    /// Khoảng cách giữa các con liền kề.
    pub gap: f64,
    /// Khoảng đệm bên trong khung.
    pub padding: Edges,
    /// Căn lề trục phụ.
    pub align: AlignItems,
    /// Chiều rộng cố định nếu có.
    pub fixed_width: Option<f64>,
    /// Chiều cao cố định nếu có.
    pub fixed_height: Option<f64>,
    /// Chiều rộng tối thiểu.
    pub min_width: f64,
    /// Chiều cao tối thiểu.
    pub min_height: f64,
}

impl Default for AutoLayout {
    fn default() -> Self {
        Self {
            direction: FlexDirection::Column,
            gap: 12.0,
            padding: Edges::all(16.0),
            align: AlignItems::Start,
            fixed_width: None,
            fixed_height: None,
            min_width: 0.0,
            min_height: 0.0,
        }
    }
}

/// Kiểu dáng thị giác gắn trên mỗi nút trong cây cảnh `DesignNode`.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeStyle {
    /// Màu nền (có thể là `var(--*)` hoặc `#rrggbb`).
    pub background: Option<String>,
    /// Màu chữ hoặc tiền cảnh.
    pub color: Option<String>,
    /// Màu viền.
    pub border_color: Option<String>,
    /// Độ dày viền (px).
    pub border_width: f64,
    /// Bo góc (px).
    pub border_radius: f64,
    /// Độ mờ đục `0.0..=1.0`.
    pub opacity: f64,
    /// Cắt tràn nội dung (`clipsContent`).
    pub clips_content: bool,
    /// Tên họ font.
    pub font_family: Option<String>,
    /// Cỡ chữ (px).
    pub font_size: f64,
    /// Chiều cao dòng (px).
    pub line_height: f64,
    /// Giãn chữ theo đơn vị `em`.
    pub letter_spacing_em: f64,
    /// Có hiển thị chữ in hoa không (phục vụ kiểm tra tracking >= 0.06em).
    pub text_uppercase: bool,
    /// Bóng đổ (`box-shadow` / `DROP_SHADOW`).
    pub box_shadow: Option<String>,
    /// Liên kết đích nếu nút là thẻ `a`.
    pub href: Option<String>,
    /// Thuộc tính tùy biến bổ sung (không chứa `data-od-*`).
    pub extra_attrs: BTreeMap<String, String>,
}

impl Default for NodeStyle {
    fn default() -> Self {
        Self {
            background: None,
            color: Some("var(--fg)".to_string()),
            border_color: None,
            border_width: 0.0,
            border_radius: 0.0,
            opacity: 1.0,
            clips_content: false,
            font_family: Some("var(--font-body)".to_string()),
            font_size: 16.0,
            line_height: 24.0,
            letter_spacing_em: 0.0,
            text_uppercase: false,
            box_shadow: None,
            href: None,
            extra_attrs: BTreeMap::new(),
        }
    }
}

/// Kiểu dữ liệu đại số đệ quy bất biến cho cây cảnh OpenDesign / Figma Capture IR.
#[derive(Debug, Clone, PartialEq)]
pub enum DesignNode {
    /// Khung chứa Auto-Layout có danh sách con chia sẻ cấu trúc qua `Rc`.
    Frame {
        /// Định danh ổn định (`data-od-id`).
        id: String,
        /// Tên lớp trên cây thiết kế.
        name: String,
        /// Thẻ HTML ngữ nghĩa (`main`, `section`, `header`, `article`, `div`, `a`).
        tag: String,
        /// Bố cục Flexbox/Auto-Layout.
        layout: AutoLayout,
        /// Kiểu dáng khung.
        style: NodeStyle,
        /// Các nút con bất biến.
        children: Vec<Rc<DesignNode>>,
    },
    /// Nút lá văn bản thuần túy.
    Text {
        /// Định danh ổn định (`data-od-id`).
        id: String,
        /// Tên lớp văn bản.
        name: String,
        /// Thẻ HTML ngữ nghĩa (`h1`, `h2`, `p`, `span`, `a`).
        tag: String,
        /// Nội dung ký tự.
        characters: String,
        /// Kiểu dáng chữ.
        style: NodeStyle,
    },
    /// Nút lá hình chữ nhật / khung ảnh.
    Rectangle {
        /// Định danh ổn định (`data-od-id`).
        id: String,
        /// Tên lớp.
        name: String,
        /// Chiều rộng cố định (px).
        width: f64,
        /// Chiều cao cố định (px).
        height: f64,
        /// Đường dẫn hoặc data URI ảnh nếu có.
        image_src: Option<String>,
        /// Mô tả thay thế (`alt`).
        image_alt: Option<String>,
        /// Kiểu dáng khối.
        style: NodeStyle,
    },
}

impl DesignNode {
    /// Trả về ID ổn định của nút.
    pub fn id(&self) -> &str {
        match self {
            Self::Frame { id, .. } | Self::Text { id, .. } | Self::Rectangle { id, .. } => id,
        }
    }

    /// Trả về tên lớp hiển thị.
    pub fn name(&self) -> &str {
        match self {
            Self::Frame { name, .. } | Self::Text { name, .. } | Self::Rectangle { name, .. } => {
                name
            }
        }
    }

    /// Trả về tham chiếu tới `NodeStyle`.
    pub fn style(&self) -> &NodeStyle {
        match self {
            Self::Frame { style, .. }
            | Self::Text { style, .. }
            | Self::Rectangle { style, .. } => style,
        }
    }

    /// Trả về lát cắt con nếu là `Frame`.
    pub fn children(&self) -> &[Rc<DesignNode>] {
        match self {
            Self::Frame { children, .. } => children,
            Self::Text { .. } | Self::Rectangle { .. } => &[],
        }
    }
}

/// Phép gấp tổng quát (Catamorphism) duyệt từ dưới lên qua `Rc<DesignNode>`.
pub fn fold_node<R, F>(node: &Rc<DesignNode>, algebra: &F) -> R
where
    F: Fn(&DesignNode, Vec<R>) -> R,
{
    let child_results = match node.as_ref() {
        DesignNode::Frame { children, .. } => {
            children.iter().map(|c| fold_node(c, algebra)).collect()
        }
        DesignNode::Text { .. } | DesignNode::Rectangle { .. } => Vec::new(),
    };
    algebra(node.as_ref(), child_results)
}

/// Kích thước nội tại (lượt 1 bottom-up).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IntrinsicSize {
    /// Chiều rộng tối thiểu tự nhiên (px).
    pub width: f64,
    /// Chiều cao tối thiểu tự nhiên (px).
    pub height: f64,
}

/// Hình chữ nhật bố cục đã giải xong tọa độ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutRect {
    /// Tọa độ X (px).
    pub x: f64,
    /// Tọa độ Y (px).
    pub y: f64,
    /// Chiều rộng (px).
    pub width: f64,
    /// Chiều cao (px).
    pub height: f64,
}

impl LayoutRect {
    /// Tâm theo trục hoành.
    pub const fn center_x(self) -> f64 {
        self.x + self.width * 0.5
    }

    /// Tâm theo trục tung.
    pub const fn center_y(self) -> f64 {
        self.y + self.height * 0.5
    }

    /// Cạnh phải (`x + width`).
    pub const fn right(self) -> f64 {
        self.x + self.width
    }

    /// Cạnh đáy (`y + height`).
    pub const fn bottom(self) -> f64 {
        self.y + self.height
    }
}

/// Cây kết quả bố cục chứa đồng thời tọa độ tuyệt đối và tọa độ tương đối theo cha.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutNode {
    /// Định danh nút gốc tương ứng.
    pub id: String,
    /// Phân loại Figma IR (`"FRAME"`, `"TEXT"`, `"RECTANGLE"`).
    pub kind: &'static str,
    /// Tọa độ tuyệt đối trên trang tài liệu (Figma Capture IR v1).
    pub abs_rect: LayoutRect,
    /// Tọa độ tương đối so với gốc trên-trái của nút cha.
    pub rel_rect: LayoutRect,
    /// Các cây con đã bố cục.
    pub children: Vec<LayoutNode>,
}

struct MeasuredSubtree {
    size: IntrinsicSize,
    children: Vec<MeasuredSubtree>,
}

fn measure_subtree(node: &Rc<DesignNode>) -> MeasuredSubtree {
    fold_node(node, &|n, children: Vec<MeasuredSubtree>| match n {
        DesignNode::Text {
            characters, style, ..
        } => {
            let char_count = characters.chars().count().max(1) as f64;
            let avg_glyph_w = style.font_size * 0.56;
            let raw_w = (char_count * avg_glyph_w).min(720.0);
            let lines = ((char_count * avg_glyph_w) / 720.0).ceil().max(1.0);
            let h = lines * style.line_height.max(style.font_size * 1.2);
            MeasuredSubtree {
                size: IntrinsicSize {
                    width: raw_w,
                    height: h,
                },
                children: Vec::new(),
            }
        }
        DesignNode::Rectangle { width, height, .. } => MeasuredSubtree {
            size: IntrinsicSize {
                width: *width,
                height: *height,
            },
            children: Vec::new(),
        },
        DesignNode::Frame { layout, .. } => {
            let count = children.len();
            let gap_total = if count > 1 {
                layout.gap * ((count - 1) as f64)
            } else {
                0.0
            };
            let (content_w, content_h) = match layout.direction {
                FlexDirection::Row => {
                    let sum_w: f64 = children.iter().map(|c| c.size.width).sum();
                    let max_h: f64 = children.iter().fold(0.0, |acc, c| acc.max(c.size.height));
                    (sum_w + gap_total, max_h)
                }
                FlexDirection::Column => {
                    let max_w: f64 = children.iter().fold(0.0, |acc, c| acc.max(c.size.width));
                    let sum_h: f64 = children.iter().map(|c| c.size.height).sum();
                    (max_w, sum_h + gap_total)
                }
            };
            let w = layout
                .fixed_width
                .unwrap_or_else(|| (content_w + layout.padding.horizontal()).max(layout.min_width));
            let h = layout
                .fixed_height
                .unwrap_or_else(|| (content_h + layout.padding.vertical()).max(layout.min_height));
            MeasuredSubtree {
                size: IntrinsicSize {
                    width: w,
                    height: h,
                },
                children,
            }
        }
    })
}

/// Đổi tọa độ tuyệt đối của con sang tọa độ tương đối theo nút cha.
pub const fn abs_to_relative(parent_abs: LayoutRect, child_abs: LayoutRect) -> LayoutRect {
    LayoutRect {
        x: child_abs.x - parent_abs.x,
        y: child_abs.y - parent_abs.y,
        width: child_abs.width,
        height: child_abs.height,
    }
}

/// Đổi tọa độ tương đối theo cha về tọa độ tuyệt đối trên tài liệu.
pub const fn relative_to_abs(parent_abs: LayoutRect, child_rel: LayoutRect) -> LayoutRect {
    LayoutRect {
        x: parent_abs.x + child_rel.x,
        y: parent_abs.y + child_rel.y,
        width: child_rel.width,
        height: child_rel.height,
    }
}

fn allocate_layout(
    node: &Rc<DesignNode>,
    measured: &MeasuredSubtree,
    abs_x: f64,
    abs_y: f64,
    allocated_w: f64,
    allocated_h: f64,
    parent_abs: Option<LayoutRect>,
) -> LayoutNode {
    let abs_rect = LayoutRect {
        x: abs_x,
        y: abs_y,
        width: allocated_w,
        height: allocated_h,
    };
    let rel_rect = match parent_abs {
        Some(p) => abs_to_relative(p, abs_rect),
        None => abs_rect,
    };
    let kind = match node.as_ref() {
        DesignNode::Frame { .. } => "FRAME",
        DesignNode::Text { .. } => "TEXT",
        DesignNode::Rectangle { .. } => "RECTANGLE",
    };

    let children = match node.as_ref() {
        DesignNode::Frame {
            layout, children, ..
        } => {
            let inner_w = (allocated_w - layout.padding.horizontal()).max(0.0);
            let inner_h = (allocated_h - layout.padding.vertical()).max(0.0);
            let mut cursor_x = abs_x + layout.padding.left;
            let mut cursor_y = abs_y + layout.padding.top;
            let mut out = Vec::with_capacity(children.len());

            for (idx, child) in children.iter().enumerate() {
                let cm = &measured.children[idx];
                let (cw, ch) = match layout.direction {
                    FlexDirection::Row => {
                        let h = if layout.align == AlignItems::Stretch {
                            inner_h.max(cm.size.height)
                        } else {
                            cm.size.height
                        };
                        (cm.size.width, h)
                    }
                    FlexDirection::Column => {
                        let w = if layout.align == AlignItems::Stretch {
                            inner_w.max(cm.size.width)
                        } else {
                            cm.size.width
                        };
                        (w, cm.size.height)
                    }
                };

                let (cx, cy) = match layout.direction {
                    FlexDirection::Row => {
                        let y_off = match layout.align {
                            AlignItems::Start | AlignItems::Stretch => 0.0,
                            AlignItems::Center => ((inner_h - ch) * 0.5).max(0.0),
                            AlignItems::End => (inner_h - ch).max(0.0),
                        };
                        let x = cursor_x;
                        cursor_x += cw + layout.gap;
                        (x, abs_y + layout.padding.top + y_off)
                    }
                    FlexDirection::Column => {
                        let x_off = match layout.align {
                            AlignItems::Start | AlignItems::Stretch => 0.0,
                            AlignItems::Center => ((inner_w - cw) * 0.5).max(0.0),
                            AlignItems::End => (inner_w - cw).max(0.0),
                        };
                        let y = cursor_y;
                        cursor_y += ch + layout.gap;
                        (abs_x + layout.padding.left + x_off, y)
                    }
                };

                out.push(allocate_layout(child, cm, cx, cy, cw, ch, Some(abs_rect)));
            }
            out
        }
        DesignNode::Text { .. } | DesignNode::Rectangle { .. } => Vec::new(),
    };

    LayoutNode {
        id: node.id().to_string(),
        kind,
        abs_rect,
        rel_rect,
        children,
    }
}

/// Bộ giải Auto-Layout 2 lượt thuần hàm: Lượt 1 đo nội tại bottom-up, Lượt 2 phân bổ hộp top-down.
pub fn solve_layout(root: &Rc<DesignNode>, origin_x: f64, origin_y: f64) -> LayoutNode {
    let measured = measure_subtree(root);
    allocate_layout(
        root,
        &measured,
        origin_x,
        origin_y,
        measured.size.width,
        measured.size.height,
        None,
    )
}

/// Tìm hình chữ nhật tuyệt đối của một nút theo ID trong `LayoutNode`.
pub fn find_layout_rect(layout: &LayoutNode, id: &str) -> Option<LayoutRect> {
    if layout.id == id {
        return Some(layout.abs_rect);
    }
    for c in &layout.children {
        if let Some(found) = find_layout_rect(c, id) {
            return Some(found);
        }
    }
    None
}

fn emit_figma_node_json(node: &Rc<DesignNode>, layout: &LayoutNode, out: &mut String) {
    let r = layout.abs_rect;
    out.push('{');
    out.push_str(&format!(
        "\"type\":\"{}\",\"name\":\"{}\",\"x\":{:.2},\"y\":{:.2},\"width\":{:.2},\"height\":{:.2}",
        layout.kind,
        escape_json(node.name()),
        r.x,
        r.y,
        r.width,
        r.height
    ));
    let style = node.style();
    if let Some(bg) = &style.background {
        out.push_str(&format!(",\"fillHint\":\"{}\"", escape_json(bg)));
    }
    if style.border_radius > 0.0 {
        out.push_str(&format!(",\"cornerRadius\":{:.2}", style.border_radius));
    }
    match node.as_ref() {
        DesignNode::Frame { children, .. } => {
            out.push_str(",\"children\":[");
            for (i, (c_node, c_lay)) in children.iter().zip(layout.children.iter()).enumerate() {
                if i > 0 {
                    out.push(',');
                }
                emit_figma_node_json(c_node, c_lay, out);
            }
            out.push(']');
        }
        DesignNode::Text { characters, .. } => {
            out.push_str(&format!(
                ",\"characters\":\"{}\",\"fontSize\":{:.1}",
                escape_json(characters),
                style.font_size
            ));
        }
        DesignNode::Rectangle { image_src, .. } => {
            if let Some(src) = image_src {
                out.push_str(&format!(",\"imageSrc\":\"{}\"", escape_json(src)));
            }
        }
    }
    out.push('}');
}

/// Xuất cây cảnh `DesignNode` thành OD Figma Capture IR JSON (`version: 1`).
pub fn emit_figma_ir_json(
    root: &Rc<DesignNode>,
    layout: &LayoutNode,
    source_url: &str,
    title: &str,
) -> String {
    let fonts = fold_node(root, &|n, children: Vec<BTreeSet<String>>| {
        let mut set = BTreeSet::new();
        if let Some(ff) = &n.style().font_family {
            set.insert(ff.clone());
        }
        for c in children {
            set.extend(c);
        }
        set
    });
    let fonts_json: Vec<String> = fonts
        .into_iter()
        .map(|f| {
            format!(
                "{{\"family\":\"{}\",\"styles\":[\"Regular\",\"Bold\"]}}",
                escape_json(&f)
            )
        })
        .collect();
    let mut root_json = String::new();
    emit_figma_node_json(root, layout, &mut root_json);
    format!(
        "{{\"version\":1,\"source\":{{\"url\":\"{}\",\"title\":\"{}\",\"viewport\":{{\"width\":{:.0},\"height\":{:.0}}},\"dpr\":2}},\"fonts\":[{}],\"root\":{}}}",
        escape_json(source_url),
        escape_json(title),
        layout.abs_rect.width,
        layout.abs_rect.height,
        fonts_json.join(","),
        root_json
    )
}

/// Tập các token rút trích ngược từ cây cảnh (`lift_tokens`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftedTokens {
    /// Tập màu duy nhất xuất hiện trong nền/chữ/viền.
    pub colors: BTreeSet<String>,
    /// Tập họ font duy nhất.
    pub font_families: BTreeSet<String>,
    /// Tập cỡ chữ (làm tròn px).
    pub font_sizes_px: BTreeSet<u32>,
    /// Tập bo góc (làm tròn px).
    pub radii_px: BTreeSet<u32>,
    /// Tập bóng đổ duy nhất.
    pub shadows: BTreeSet<String>,
}

/// Rút trích ngược các token thiết kế từ cây cảnh bằng catamorphism `fold_node`.
pub fn lift_tokens(root: &Rc<DesignNode>) -> LiftedTokens {
    fold_node(root, &|node, children: Vec<LiftedTokens>| {
        let mut acc = LiftedTokens {
            colors: BTreeSet::new(),
            font_families: BTreeSet::new(),
            font_sizes_px: BTreeSet::new(),
            radii_px: BTreeSet::new(),
            shadows: BTreeSet::new(),
        };
        let st = node.style();
        if let Some(bg) = &st.background {
            acc.colors.insert(bg.clone());
        }
        if let Some(fg) = &st.color {
            acc.colors.insert(fg.clone());
        }
        if let Some(bc) = &st.border_color {
            acc.colors.insert(bc.clone());
        }
        if let Some(ff) = &st.font_family {
            acc.font_families.insert(ff.clone());
        }
        if matches!(node, DesignNode::Text { .. }) {
            acc.font_sizes_px.insert(st.font_size.round() as u32);
        }
        if st.border_radius > 0.0 {
            acc.radii_px.insert(st.border_radius.round() as u32);
        }
        if let Some(sh) = &st.box_shadow {
            acc.shadows.insert(sh.clone());
        }
        for child in children {
            acc.colors.extend(child.colors);
            acc.font_families.extend(child.font_families);
            acc.font_sizes_px.extend(child.font_sizes_px);
            acc.radii_px.extend(child.radii_px);
            acc.shadows.extend(child.shadows);
        }
        acc
    })
}

/// Mức độ vi phạm quy tắc thủ công mỹ nghệ & WCAG.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftSeverity {
    /// Vi phạm bắt buộc sửa (tương phản dưới AA, màu indigo AI mặc định, lorem ipsum).
    Critical,
    /// Cảnh báo nên chỉnh (vượt ngân sách `--accent`, thiếu `tracking` chữ hoa).
    Warning,
}

/// Một phát hiện của bộ kiểm tra `lint_craft_and_wcag`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftIssue {
    /// Mức nghiêm trọng.
    pub severity: CraftSeverity,
    /// ID nút vi phạm.
    pub node_id: String,
    /// Mã quy tắc ổn định.
    pub code: &'static str,
    /// Mô tả tiếng Việt dễ hiểu.
    pub message: String,
}

const AI_DEFAULT_INDIGO: &[&str] = &[
    "#6366f1", "#4f46e5", "#4338ca", "#3730a3", "#8b5cf6", "#7c3aed", "#a855f7",
];
const BANNED_EMOJI_ICONS: &[char] = &['✨', '🚀', '🎯', '⚡', '🔥', '💡'];
const BANNED_PLACEHOLDER_CDNS: &[&str] = &[
    "unsplash.com",
    "placehold.co",
    "placekitten.com",
    "picsum.photos",
];
const BANNED_FILLER_PHRASES: &[&str] = &["lorem ipsum", "placeholder text", "sample content"];

fn resolve_color_from_tokens(raw: &str, tokens: &TokenSet) -> Option<Rgb> {
    let resolved = tokens.resolve_value(raw)?;
    Rgb::from_hex(&resolved).ok()
}

fn walk_craft(
    node: &Rc<DesignNode>,
    inherited_bg: &str,
    tokens: &TokenSet,
    accent_uses: &mut usize,
    issues: &mut Vec<CraftIssue>,
) {
    let st = node.style();
    let effective_bg = st.background.as_deref().unwrap_or(inherited_bg);

    for c in [&st.background, &st.color, &st.border_color]
        .into_iter()
        .flatten()
    {
        if c.contains("var(--accent)") {
            *accent_uses += 1;
        }
        if let Some(resolved) = tokens.resolve_value(c) {
            let lower = resolved.to_ascii_lowercase();
            if AI_DEFAULT_INDIGO.contains(&lower.as_str()) {
                issues.push(CraftIssue {
                    severity: CraftSeverity::Critical,
                    node_id: node.id().to_string(),
                    code: "ANTI_SLOP_INDIGO",
                    message: format!("phát hiện màu indigo AI mặc định {lower}"),
                });
            }
        }
    }

    match node.as_ref() {
        DesignNode::Frame { children, .. } => {
            for child in children {
                walk_craft(child, effective_bg, tokens, accent_uses, issues);
            }
        }
        DesignNode::Text {
            id,
            characters,
            style,
            ..
        } => {
            let lower_text = characters.to_ascii_lowercase();
            if BANNED_FILLER_PHRASES.iter().any(|p| lower_text.contains(p)) {
                issues.push(CraftIssue {
                    severity: CraftSeverity::Critical,
                    node_id: id.clone(),
                    code: "ANTI_SLOP_FILLER",
                    message: "văn bản chứa cụm giữ chỗ lorem/placeholder bị cấm".to_string(),
                });
            }
            if characters
                .chars()
                .any(|ch| BANNED_EMOJI_ICONS.contains(&ch))
            {
                issues.push(CraftIssue {
                    severity: CraftSeverity::Critical,
                    node_id: id.clone(),
                    code: "ANTI_SLOP_EMOJI_ICON",
                    message: "dùng emoji thay thế biểu tượng SVG nét đơn bị cấm".to_string(),
                });
            }
            if style.text_uppercase && style.letter_spacing_em < 0.06 {
                issues.push(CraftIssue {
                    severity: CraftSeverity::Warning,
                    node_id: id.clone(),
                    code: "CRAFT_UPPERCASE_TRACKING",
                    message: format!(
                        "chữ in hoa cần tracking >= 0.06em (hiện tại {:.2}em)",
                        style.letter_spacing_em
                    ),
                });
            }
            if let (Some(fg_raw), Some(bg_rgb)) = (
                style.color.as_deref(),
                resolve_color_from_tokens(effective_bg, tokens),
            ) && let Some(fg_rgb) = resolve_color_from_tokens(fg_raw, tokens)
            {
                let ratio = fg_rgb.wcag_contrast_ratio(bg_rgb);
                let min_ratio = if style.font_size >= 18.0 { 3.0 } else { 4.5 };
                if ratio + 1e-6 < min_ratio {
                    issues.push(CraftIssue {
                        severity: CraftSeverity::Critical,
                        node_id: id.clone(),
                        code: "WCAG_AA_CONTRAST",
                        message: format!(
                            "độ tương phản {ratio:.2}:1 thấp hơn chuẩn WCAG AA ({min_ratio:.1}:1)"
                        ),
                    });
                }
            }
        }
        DesignNode::Rectangle { id, image_src, .. } => {
            if let Some(src) = image_src {
                let lower = src.to_ascii_lowercase();
                if BANNED_PLACEHOLDER_CDNS
                    .iter()
                    .any(|cdn| lower.contains(cdn))
                {
                    issues.push(CraftIssue {
                        severity: CraftSeverity::Warning,
                        node_id: id.clone(),
                        code: "ANTI_SLOP_CDN",
                        message: format!("dùng CDN ảnh giữ chỗ bên ngoài: {src}"),
                    });
                }
            }
        }
    }
}

/// Kiểm tra toàn cây cảnh theo quy tắc tương phản WCAG AA và quy tắc chống AI-slop của `craft/`.
pub fn lint_craft_and_wcag(root: &Rc<DesignNode>, tokens: &TokenSet) -> Vec<CraftIssue> {
    let mut issues = Vec::new();
    let mut accent_uses = 0usize;
    walk_craft(root, "var(--bg)", tokens, &mut accent_uses, &mut issues);
    if accent_uses > 2 {
        issues.push(CraftIssue {
            severity: CraftSeverity::Warning,
            node_id: root.id().to_string(),
            code: "ACCENT_BUDGET_EXCEEDED",
            message: format!("var(--accent) được dùng {accent_uses} lần (tối đa 2 lần/màn hình)"),
        });
    }
    issues
}

// ============================================================================
// BƯỚC 3: HUET TREE ZIPPER, ĐẠI SỐ `EditPatch` 9 BIẾN THỂ & UNDO/REDO BỀN VỮNG
// ============================================================================

/// Lỗi khi định vị hoặc vá cây cảnh trực tiếp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchError {
    /// Không tìm thấy nút đích theo ID hoặc `path-...`.
    TargetNotFound(String),
    /// Đường dẫn `path-0-1-2` không hợp lệ hoặc vượt chỉ số con.
    InvalidPath(String),
    /// Không được phép xóa nút gốc.
    CannotDeleteRoot,
    /// Không được phép xóa phần tử hiển thị cuối cùng trong tài liệu.
    CannotDeleteLastChild,
    /// Nút có nhiều thẻ con lồng nhau, không thể gán văn bản phẳng làm mất cấu trúc.
    NestedMarkupClobber(String),
    /// Token cần chỉnh sửa không tồn tại trong `DesignDoc`.
    TokenNotFound(String),
    /// Thuộc tính bắt đầu bằng `data-od-` thuộc chủ quyền host, không được ghi đè.
    ReservedHostAttribute(String),
    /// Thao tác không phù hợp loại nút (ví dụ `SetImage` lên `Text`).
    InvalidTargetKind(String),
}

impl fmt::Display for PatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TargetNotFound(id) => write!(f, "không tìm thấy phần tử đích: {id}"),
            Self::InvalidPath(p) => write!(f, "đường dẫn DOM không hợp lệ: {p}"),
            Self::CannotDeleteRoot => write!(f, "cấm xóa nút gốc của tài liệu"),
            Self::CannotDeleteLastChild => write!(f, "cấm xóa phần tử cuối cùng trong tài liệu"),
            Self::NestedMarkupClobber(id) => {
                write!(
                    f,
                    "phần tử {id} chứa cấu trúc con lồng nhau, dùng SetOuterHtml thay vì SetText"
                )
            }
            Self::TokenNotFound(tok) => write!(f, "không tìm thấy token CSS: {tok}"),
            Self::ReservedHostAttribute(attr) => {
                write!(f, "thuộc tính {attr} thuộc quyền quản lý của host")
            }
            Self::InvalidTargetKind(msg) => write!(f, "loại nút không phù hợp: {msg}"),
        }
    }
}

impl Error for PatchError {}

/// Mẫu vụn bánh (breadcrumb) lưu bối cảnh của nút cha quanh điểm hội tụ trong Huet Zipper.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameCrumb {
    /// ID nút cha.
    pub id: String,
    /// Tên nút cha.
    pub name: String,
    /// Thẻ HTML nút cha.
    pub tag: String,
    /// Auto-Layout nút cha.
    pub layout: AutoLayout,
    /// Kiểu dáng nút cha.
    pub style: NodeStyle,
    /// Các anh chị em bên trái (giữ theo thứ tự từ trái sang phải).
    pub left_siblings: Vec<Rc<DesignNode>>,
    /// Các anh chị em bên phải (giữ theo thứ tự từ trái sang phải).
    pub right_siblings: Vec<Rc<DesignNode>>,
}

/// Con trỏ hai chiều Huet Tree Zipper trên cây bất biến `Rc<DesignNode>`.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeZipper {
    /// Nút đang hội tụ (focus).
    pub focus: Rc<DesignNode>,
    /// Đường dẫn các mẩu bánh từ gốc xuống cha trực tiếp của `focus`.
    pub crumbs: Vec<FrameCrumb>,
}

impl NodeZipper {
    /// Khởi tạo Zipper hội tụ tại nút gốc.
    pub fn from_root(root: Rc<DesignNode>) -> Self {
        Self {
            focus: root,
            crumbs: Vec::new(),
        }
    }

    /// Đi xuống con thứ `index` trong `Frame` hiện tại.
    pub fn go_down(&self, index: usize) -> Result<Self, PatchError> {
        match self.focus.as_ref() {
            DesignNode::Frame {
                id,
                name,
                tag,
                layout,
                style,
                children,
            } => {
                if index >= children.len() {
                    return Err(PatchError::InvalidPath(format!(
                        "chỉ số con {index} vượt quá {} của {id}",
                        children.len()
                    )));
                }
                let left_siblings = children[..index].to_vec();
                let focus = Rc::clone(&children[index]);
                let right_siblings = children[index + 1..].to_vec();
                let mut crumbs = self.crumbs.clone();
                crumbs.push(FrameCrumb {
                    id: id.clone(),
                    name: name.clone(),
                    tag: tag.clone(),
                    layout: *layout,
                    style: style.clone(),
                    left_siblings,
                    right_siblings,
                });
                Ok(Self { focus, crumbs })
            }
            DesignNode::Text { id, .. } | DesignNode::Rectangle { id, .. } => Err(
                PatchError::InvalidPath(format!("nút lá {id} không có con để đi xuống")),
            ),
        }
    }

    /// Đi ngược lên cha một bậc, tái tạo cha bằng chia sẻ cấu trúc `Rc`.
    pub fn go_up(&self) -> Result<Self, PatchError> {
        let mut crumbs = self.crumbs.clone();
        let Some(crumb) = crumbs.pop() else {
            return Err(PatchError::InvalidPath(
                "đang ở nút gốc, không thể đi lên".to_string(),
            ));
        };
        let mut children =
            Vec::with_capacity(crumb.left_siblings.len() + 1 + crumb.right_siblings.len());
        children.extend(crumb.left_siblings);
        children.push(Rc::clone(&self.focus));
        children.extend(crumb.right_siblings);
        let parent = Rc::new(DesignNode::Frame {
            id: crumb.id,
            name: crumb.name,
            tag: crumb.tag,
            layout: crumb.layout,
            style: crumb.style,
            children,
        });
        Ok(Self {
            focus: parent,
            crumbs,
        })
    }

    /// Đóng Zipper ngược hết về gốc (`to_root(focus_path(doc, path)) == doc`).
    pub fn to_root(&self) -> Rc<DesignNode> {
        let mut cur = self.clone();
        while !cur.crumbs.is_empty() {
            if let Ok(up) = cur.go_up() {
                cur = up;
            } else {
                break;
            }
        }
        cur.focus
    }

    /// Thay thế nút đang hội tụ bằng nút mới và giữ nguyên chuỗi crumb.
    pub fn replace_focus(&self, new_focus: Rc<DesignNode>) -> Self {
        Self {
            focus: new_focus,
            crumbs: self.crumbs.clone(),
        }
    }

    /// Xóa nút đang hội tụ và trả về gốc mới, chặn xóa gốc hoặc con cuối cùng của gốc.
    pub fn remove_focus(&self) -> Result<Rc<DesignNode>, PatchError> {
        if self.crumbs.is_empty() {
            return Err(PatchError::CannotDeleteRoot);
        }
        let mut crumbs = self.crumbs.clone();
        let parent_crumb = crumbs.pop().ok_or(PatchError::CannotDeleteRoot)?;
        if crumbs.is_empty()
            && parent_crumb.left_siblings.is_empty()
            && parent_crumb.right_siblings.is_empty()
        {
            return Err(PatchError::CannotDeleteLastChild);
        }
        let mut children = Vec::with_capacity(
            parent_crumb.left_siblings.len() + parent_crumb.right_siblings.len(),
        );
        children.extend(parent_crumb.left_siblings);
        children.extend(parent_crumb.right_siblings);
        let new_parent = Rc::new(DesignNode::Frame {
            id: parent_crumb.id,
            name: parent_crumb.name,
            tag: parent_crumb.tag,
            layout: parent_crumb.layout,
            style: parent_crumb.style,
            children,
        });
        Ok(Self {
            focus: new_parent,
            crumbs,
        }
        .to_root())
    }

    /// Tạo đường dẫn DOM ổn định `root` hoặc `path-0-1-2` tương ứng vị trí hiện tại.
    pub fn dom_path(&self) -> String {
        if self.crumbs.is_empty() {
            return "root".to_string();
        }
        let indices: Vec<String> = self
            .crumbs
            .iter()
            .map(|c| c.left_siblings.len().to_string())
            .collect();
        format!("path-{}", indices.join("-"))
    }

    /// Hội tụ trực tiếp vào đường dẫn `"root"` hoặc `"path-0-1-2"`.
    pub fn focus_path(root: Rc<DesignNode>, dom_path: &str) -> Result<Self, PatchError> {
        if dom_path == "root" {
            return Ok(Self::from_root(root));
        }
        let Some(rest) = dom_path.strip_prefix("path-") else {
            return Err(PatchError::InvalidPath(dom_path.to_string()));
        };
        if rest.is_empty() {
            return Err(PatchError::InvalidPath(dom_path.to_string()));
        }
        let mut z = Self::from_root(root);
        for seg in rest.split('-') {
            let idx = seg
                .parse::<usize>()
                .map_err(|_| PatchError::InvalidPath(dom_path.to_string()))?;
            z = z.go_down(idx)?;
        }
        Ok(z)
    }

    /// Hội tụ vào phần tử theo `id` (hỗ trợ cả `data-od-id` lẫn chuỗi `path-0-1-2`).
    pub fn focus_by_id(root: Rc<DesignNode>, target: &str) -> Result<Self, PatchError> {
        if target == "root" || target.starts_with("path-") {
            if root.id() == target {
                return Ok(Self::from_root(root));
            }
            if let Ok(z) = Self::focus_path(Rc::clone(&root), target) {
                return Ok(z);
            }
        }
        fn search(zipper: NodeZipper, target: &str) -> Option<NodeZipper> {
            if zipper.focus.id() == target {
                return Some(zipper);
            }
            let len = zipper.focus.children().len();
            for i in 0..len {
                if let Ok(down) = zipper.go_down(i)
                    && let Some(found) = search(down, target)
                {
                    return Some(found);
                }
            }
            None
        }
        search(Self::from_root(root), target)
            .ok_or_else(|| PatchError::TargetNotFound(target.to_string()))
    }
}

/// Bản vá kiểu dáng từng phần trên nút mục tiêu (`set-style`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StylePatch {
    /// Màu chữ mới.
    pub color: Option<String>,
    /// Màu nền mới.
    pub background: Option<String>,
    /// Cỡ chữ mới (px).
    pub font_size: Option<f64>,
    /// Bo góc mới (px).
    pub border_radius: Option<f64>,
    /// Khoảng cách con (cho `Frame`).
    pub gap: Option<f64>,
    /// Đệm bốn phía đồng nhất (cho `Frame`).
    pub padding_all: Option<f64>,
    /// Độ mờ mới.
    pub opacity: Option<f64>,
    /// Giãn chữ (`em`).
    pub letter_spacing_em: Option<f64>,
    /// Chuỗi biến đổi vị trí tự do (ví dụ `translate(12px, 8px)`).
    pub transform: Option<String>,
}

/// Kiểu tổng đại số `EditPatch` gồm đúng 9 biến thể từ `apps/web/src/edit-mode/types.ts`.
#[derive(Debug, Clone, PartialEq)]
pub enum EditPatch {
    /// 1. Đổi văn bản phẳng (`set-text`).
    SetText { id: String, value: String },
    /// 2. Đổi nhãn và URL liên kết (`set-link`).
    SetLink {
        id: String,
        text: String,
        href: String,
    },
    /// 3. Đổi ảnh và mô tả alt (`set-image`).
    SetImage {
        id: String,
        src: String,
        alt: String,
    },
    /// 4. Xóa phần tử (`remove-element`), chặn xóa gốc và phần tử cuối.
    RemoveElement { id: String },
    /// 5. Chỉnh giá trị CSS token toàn cục (`set-token`).
    SetToken { token: String, value: String },
    /// 6. Vá kiểu dáng nội tuyến trên nút (`set-style`).
    SetStyle { id: String, styles: StylePatch },
    /// 7. Đặt/xóa thuộc tính HTML tùy biến (`set-attributes`), chặn `data-od-*`.
    SetAttributes {
        id: String,
        attributes: BTreeMap<String, String>,
    },
    /// 8. Thay nguyên nhánh con (`set-outer-html`).
    SetOuterHtml {
        id: String,
        replacement: Rc<DesignNode>,
    },
    /// 9. Ghi đè toàn bộ mã nguồn tài liệu (`set-full-source`).
    SetFullSource { source: String },
}

impl EditPatch {
    /// Tên biến thể phục vụ log lịch sử Undo/Redo.
    pub const fn kind_name(&self) -> &'static str {
        match self {
            Self::SetText { .. } => "set-text",
            Self::SetLink { .. } => "set-link",
            Self::SetImage { .. } => "set-image",
            Self::RemoveElement { .. } => "remove-element",
            Self::SetToken { .. } => "set-token",
            Self::SetStyle { .. } => "set-style",
            Self::SetAttributes { .. } => "set-attributes",
            Self::SetOuterHtml { .. } => "set-outer-html",
            Self::SetFullSource { .. } => "set-full-source",
        }
    }
}

/// Tài liệu thiết kế bất biến gồm cây cảnh, bản đồ token và mã nguồn thô (nếu ghi đè).
#[derive(Debug, Clone, PartialEq)]
pub struct DesignDoc {
    /// Cây cảnh gốc bất biến.
    pub root: Rc<DesignNode>,
    /// Bản đồ token đang gắn cùng tài liệu.
    pub tokens: BTreeMap<String, String>,
    /// Nguồn thô ghi đè toàn phần nếu dùng `SetFullSource`.
    pub full_source_override: Option<String>,
}

impl DesignDoc {
    /// Tạo `DesignDoc` từ cây cảnh và `TokenSet`.
    pub fn new(root: Rc<DesignNode>, token_set: &TokenSet) -> Self {
        let tokens = token_set
            .bindings
            .iter()
            .map(|(k, b)| (k.clone(), b.value.clone()))
            .collect();
        Self {
            root,
            tokens,
            full_source_override: None,
        }
    }
}

fn apply_style_patch(style: &NodeStyle, patch: &StylePatch) -> NodeStyle {
    let mut next = style.clone();
    if let Some(c) = &patch.color {
        next.color = Some(c.clone());
    }
    if let Some(bg) = &patch.background {
        next.background = Some(bg.clone());
    }
    if let Some(fs) = patch.font_size {
        next.font_size = fs;
    }
    if let Some(br) = patch.border_radius {
        next.border_radius = br;
    }
    if let Some(op) = patch.opacity {
        next.opacity = op.clamp(0.0, 1.0);
    }
    if let Some(ls) = patch.letter_spacing_em {
        next.letter_spacing_em = ls;
    }
    if let Some(tr) = &patch.transform {
        next.extra_attrs
            .insert("data-transform-hint".to_string(), tr.clone());
    }
    next
}

fn find_sole_text_child_index(children: &[Rc<DesignNode>]) -> Option<usize> {
    let mut text_indices = Vec::new();
    for (idx, child) in children.iter().enumerate() {
        if matches!(child.as_ref(), DesignNode::Text { .. }) {
            text_indices.push(idx);
        } else if !child.children().is_empty() {
            return None;
        }
    }
    if text_indices.len() == 1 {
        Some(text_indices[0])
    } else {
        None
    }
}

/// Áp dụng thuần túy một `EditPatch` lên `DesignDoc` qua Huet Zipper và trả về bản sao bất biến mới.
pub fn apply_patch(doc: &DesignDoc, patch: &EditPatch) -> Result<DesignDoc, PatchError> {
    match patch {
        EditPatch::SetFullSource { source } => {
            let mut next = doc.clone();
            next.full_source_override = Some(source.clone());
            Ok(next)
        }
        EditPatch::SetToken { token, value } => {
            if !doc.tokens.contains_key(token) {
                return Err(PatchError::TokenNotFound(token.clone()));
            }
            let mut next = doc.clone();
            next.tokens.insert(token.clone(), value.clone());
            Ok(next)
        }
        EditPatch::SetText { id, value } => {
            let zipper = NodeZipper::focus_by_id(Rc::clone(&doc.root), id)?;
            let new_root = match zipper.focus.as_ref() {
                DesignNode::Text {
                    id,
                    name,
                    tag,
                    style,
                    ..
                } => {
                    let updated = Rc::new(DesignNode::Text {
                        id: id.clone(),
                        name: name.clone(),
                        tag: tag.clone(),
                        characters: value.clone(),
                        style: style.clone(),
                    });
                    zipper.replace_focus(updated).to_root()
                }
                DesignNode::Frame { children, .. } => {
                    let Some(sole_idx) = find_sole_text_child_index(children) else {
                        return Err(PatchError::NestedMarkupClobber(id.clone()));
                    };
                    let child_zipper = zipper.go_down(sole_idx)?;
                    if let DesignNode::Text {
                        id: cid,
                        name: cname,
                        tag: ctag,
                        style: cstyle,
                        ..
                    } = child_zipper.focus.as_ref()
                    {
                        let updated = Rc::new(DesignNode::Text {
                            id: cid.clone(),
                            name: cname.clone(),
                            tag: ctag.clone(),
                            characters: value.clone(),
                            style: cstyle.clone(),
                        });
                        child_zipper.replace_focus(updated).to_root()
                    } else {
                        return Err(PatchError::NestedMarkupClobber(id.clone()));
                    }
                }
                DesignNode::Rectangle { .. } => {
                    return Err(PatchError::InvalidTargetKind(
                        "không thể SetText lên nút Rectangle".to_string(),
                    ));
                }
            };
            Ok(DesignDoc {
                root: new_root,
                tokens: doc.tokens.clone(),
                full_source_override: None,
            })
        }
        EditPatch::SetLink { id, text, href } => {
            let zipper = NodeZipper::focus_by_id(Rc::clone(&doc.root), id)?;
            let updated = match zipper.focus.as_ref() {
                DesignNode::Text {
                    id, name, style, ..
                } => {
                    let mut next_style = style.clone();
                    next_style.href = Some(href.clone());
                    Rc::new(DesignNode::Text {
                        id: id.clone(),
                        name: name.clone(),
                        tag: "a".to_string(),
                        characters: text.clone(),
                        style: next_style,
                    })
                }
                _ => {
                    return Err(PatchError::InvalidTargetKind(
                        "SetLink chỉ áp dụng cho nút văn bản/liên kết".to_string(),
                    ));
                }
            };
            Ok(DesignDoc {
                root: zipper.replace_focus(updated).to_root(),
                tokens: doc.tokens.clone(),
                full_source_override: None,
            })
        }
        EditPatch::SetImage { id, src, alt } => {
            let zipper = NodeZipper::focus_by_id(Rc::clone(&doc.root), id)?;
            let updated = match zipper.focus.as_ref() {
                DesignNode::Rectangle {
                    id,
                    name,
                    width,
                    height,
                    style,
                    ..
                } => Rc::new(DesignNode::Rectangle {
                    id: id.clone(),
                    name: name.clone(),
                    width: *width,
                    height: *height,
                    image_src: Some(src.clone()),
                    image_alt: Some(alt.clone()),
                    style: style.clone(),
                }),
                _ => {
                    return Err(PatchError::InvalidTargetKind(
                        "SetImage chỉ áp dụng cho Rectangle".to_string(),
                    ));
                }
            };
            Ok(DesignDoc {
                root: zipper.replace_focus(updated).to_root(),
                tokens: doc.tokens.clone(),
                full_source_override: None,
            })
        }
        EditPatch::RemoveElement { id } => {
            let zipper = NodeZipper::focus_by_id(Rc::clone(&doc.root), id)?;
            let new_root = zipper.remove_focus()?;
            Ok(DesignDoc {
                root: new_root,
                tokens: doc.tokens.clone(),
                full_source_override: None,
            })
        }
        EditPatch::SetStyle { id, styles } => {
            let zipper = NodeZipper::focus_by_id(Rc::clone(&doc.root), id)?;
            let updated = match zipper.focus.as_ref() {
                DesignNode::Frame {
                    id,
                    name,
                    tag,
                    layout,
                    style,
                    children,
                } => {
                    let mut next_layout = *layout;
                    if let Some(g) = styles.gap {
                        next_layout.gap = g;
                    }
                    if let Some(p) = styles.padding_all {
                        next_layout.padding = Edges::all(p);
                    }
                    Rc::new(DesignNode::Frame {
                        id: id.clone(),
                        name: name.clone(),
                        tag: tag.clone(),
                        layout: next_layout,
                        style: apply_style_patch(style, styles),
                        children: children.clone(),
                    })
                }
                DesignNode::Text {
                    id,
                    name,
                    tag,
                    characters,
                    style,
                } => Rc::new(DesignNode::Text {
                    id: id.clone(),
                    name: name.clone(),
                    tag: tag.clone(),
                    characters: characters.clone(),
                    style: apply_style_patch(style, styles),
                }),
                DesignNode::Rectangle {
                    id,
                    name,
                    width,
                    height,
                    image_src,
                    image_alt,
                    style,
                } => Rc::new(DesignNode::Rectangle {
                    id: id.clone(),
                    name: name.clone(),
                    width: *width,
                    height: *height,
                    image_src: image_src.clone(),
                    image_alt: image_alt.clone(),
                    style: apply_style_patch(style, styles),
                }),
            };
            Ok(DesignDoc {
                root: zipper.replace_focus(updated).to_root(),
                tokens: doc.tokens.clone(),
                full_source_override: None,
            })
        }
        EditPatch::SetAttributes { id, attributes } => {
            for k in attributes.keys() {
                if k.starts_with("data-od-") {
                    return Err(PatchError::ReservedHostAttribute(k.clone()));
                }
            }
            let zipper = NodeZipper::focus_by_id(Rc::clone(&doc.root), id)?;
            let update_attrs = |st: &NodeStyle| -> NodeStyle {
                let mut next = st.clone();
                for (k, v) in attributes {
                    if v.trim().is_empty() {
                        next.extra_attrs.remove(k);
                    } else {
                        next.extra_attrs.insert(k.clone(), v.clone());
                    }
                }
                next
            };
            let updated = match zipper.focus.as_ref() {
                DesignNode::Frame {
                    id,
                    name,
                    tag,
                    layout,
                    style,
                    children,
                } => Rc::new(DesignNode::Frame {
                    id: id.clone(),
                    name: name.clone(),
                    tag: tag.clone(),
                    layout: *layout,
                    style: update_attrs(style),
                    children: children.clone(),
                }),
                DesignNode::Text {
                    id,
                    name,
                    tag,
                    characters,
                    style,
                } => Rc::new(DesignNode::Text {
                    id: id.clone(),
                    name: name.clone(),
                    tag: tag.clone(),
                    characters: characters.clone(),
                    style: update_attrs(style),
                }),
                DesignNode::Rectangle {
                    id,
                    name,
                    width,
                    height,
                    image_src,
                    image_alt,
                    style,
                } => Rc::new(DesignNode::Rectangle {
                    id: id.clone(),
                    name: name.clone(),
                    width: *width,
                    height: *height,
                    image_src: image_src.clone(),
                    image_alt: image_alt.clone(),
                    style: update_attrs(style),
                }),
            };
            Ok(DesignDoc {
                root: zipper.replace_focus(updated).to_root(),
                tokens: doc.tokens.clone(),
                full_source_override: None,
            })
        }
        EditPatch::SetOuterHtml { id, replacement } => {
            let zipper = NodeZipper::focus_by_id(Rc::clone(&doc.root), id)?;
            Ok(DesignDoc {
                root: zipper.replace_focus(Rc::clone(replacement)).to_root(),
                tokens: doc.tokens.clone(),
                full_source_override: None,
            })
        }
    }
}

/// Lỗi lịch sử Undo/Redo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryError {
    /// Ngăn xếp quá khứ rỗng.
    NothingToUndo,
    /// Ngăn xếp tương lai rỗng.
    NothingToRedo,
}

impl fmt::Display for HistoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NothingToUndo => f.write_str("không có bước nào để hoàn tác (undo)"),
            Self::NothingToRedo => f.write_str("không có bước nào để làm lại (redo)"),
        }
    }
}

impl Error for HistoryError {}

/// Một mục trong lịch sử bất biến.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry<T> {
    /// Nhãn mô tả thao tác.
    pub label: String,
    /// Loại bản vá đã áp dụng.
    pub patch_kind: &'static str,
    /// Ảnh chụp trạng thái bền vững.
    pub state: T,
}

/// Ngăn xếp lịch sử Undo/Redo bất biến (`past` / `present` / `future`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History<T> {
    past: Vec<HistoryEntry<T>>,
    present: T,
    future: Vec<HistoryEntry<T>>,
}

impl<T: Clone> History<T> {
    /// Tạo lịch sử ban đầu với trạng thái hiện tại.
    pub fn new(initial: T) -> Self {
        Self {
            past: Vec::new(),
            present: initial,
            future: Vec::new(),
        }
    }

    /// Tham chiếu trạng thái hiện tại.
    pub const fn present(&self) -> &T {
        &self.present
    }

    /// Kiểm tra còn bước để Undo không.
    pub const fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// Kiểm tra còn bước để Redo không.
    pub const fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Số bản ghi trong quá khứ.
    pub const fn past_len(&self) -> usize {
        self.past.len()
    }

    /// Số bản ghi trong tương lai.
    pub const fn future_len(&self) -> usize {
        self.future.len()
    }

    /// Ghi nhận trạng thái mới, đẩy trạng thái hiện tại vào `past` và xóa sạch `future`.
    pub fn commit(mut self, next: T, label: &str, patch_kind: &'static str) -> Self {
        self.past.push(HistoryEntry {
            label: label.to_string(),
            patch_kind,
            state: self.present,
        });
        self.present = next;
        self.future.clear();
        self
    }

    /// Hoàn tác một bước thuần túy.
    pub fn undo(mut self) -> Result<Self, HistoryError> {
        let prev = self.past.pop().ok_or(HistoryError::NothingToUndo)?;
        self.future.push(HistoryEntry {
            label: prev.label,
            patch_kind: prev.patch_kind,
            state: self.present,
        });
        self.present = prev.state;
        Ok(self)
    }

    /// Làm lại một bước đã hoàn tác thuần túy.
    pub fn redo(mut self) -> Result<Self, HistoryError> {
        let next = self.future.pop().ok_or(HistoryError::NothingToRedo)?;
        self.past.push(HistoryEntry {
            label: next.label,
            patch_kind: next.patch_kind,
            state: self.present,
        });
        self.present = next.state;
        Ok(self)
    }
}

/// Hướng đường dẫn thước đo hoặc đường căn lề.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Orientation {
    /// Ngang.
    Horizontal,
    /// Dọc.
    Vertical,
}

/// Đường gióng căn lề (Snap Guide) phát sinh thuần túy từ tọa độ hình chữ nhật.
#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentGuide {
    /// Hướng đường gióng (`Vertical` cho mép trái/tâm X/phải; `Horizontal` cho trên/tâm Y/đáy).
    pub orientation: Orientation,
    /// Tọa độ px của đường gióng.
    pub position: f64,
    /// Nhãn căn chỉnh (`left`, `center-x`, `right`, `top`, `center-y`, `bottom`).
    pub label: String,
}

/// Thước đo khoảng cách tới cha hoặc phần tử anh em gần nhất.
#[derive(Debug, Clone, PartialEq)]
pub struct SpacingMeasurement {
    /// Nhãn đo (ví dụ `gap-right`, `pad-left`).
    pub label: String,
    /// Giá trị khoảng cách theo px.
    pub value: f64,
    /// Hướng đo.
    pub orientation: Orientation,
    /// Hình chữ nhật bắt đầu.
    pub from: LayoutRect,
    /// Hình chữ nhật đích.
    pub to: LayoutRect,
}

/// Tính thuần túy các đường gióng căn lề giữa `target` và các `siblings` trong ngưỡng `tolerance_px`.
pub fn compute_alignment_guides(
    target: LayoutRect,
    siblings: &[LayoutRect],
    tolerance_px: f64,
) -> Vec<AlignmentGuide> {
    let mut guides = Vec::new();
    let v_checks = [
        ("left", target.x),
        ("center-x", target.center_x()),
        ("right", target.right()),
    ];
    let h_checks = [
        ("top", target.y),
        ("center-y", target.center_y()),
        ("bottom", target.bottom()),
    ];

    for sib in siblings {
        let sib_v = [
            ("left", sib.x),
            ("center-x", sib.center_x()),
            ("right", sib.right()),
        ];
        for (t_lbl, t_pos) in v_checks {
            for (s_lbl, s_pos) in sib_v {
                if (t_pos - s_pos).abs() <= tolerance_px {
                    guides.push(AlignmentGuide {
                        orientation: Orientation::Vertical,
                        position: s_pos,
                        label: format!("{t_lbl}:{s_lbl}"),
                    });
                }
            }
        }
        let sib_h = [
            ("top", sib.y),
            ("center-y", sib.center_y()),
            ("bottom", sib.bottom()),
        ];
        for (t_lbl, t_pos) in h_checks {
            for (s_lbl, s_pos) in sib_h {
                if (t_pos - s_pos).abs() <= tolerance_px {
                    guides.push(AlignmentGuide {
                        orientation: Orientation::Horizontal,
                        position: s_pos,
                        label: format!("{t_lbl}:{s_lbl}"),
                    });
                }
            }
        }
    }
    guides
}

/// Tính thuần túy các thước đo khoảng cách tới hộp cha và anh em lân cận không chồng lấn.
pub fn compute_spacing_measurements(
    target: LayoutRect,
    parent: Option<LayoutRect>,
    siblings: &[LayoutRect],
) -> Vec<SpacingMeasurement> {
    let mut out = Vec::new();
    if let Some(p) = parent {
        let left_pad = (target.x - p.x).max(0.0);
        let top_pad = (target.y - p.y).max(0.0);
        out.push(SpacingMeasurement {
            label: "parent-left".to_string(),
            value: left_pad,
            orientation: Orientation::Horizontal,
            from: p,
            to: target,
        });
        out.push(SpacingMeasurement {
            label: "parent-top".to_string(),
            value: top_pad,
            orientation: Orientation::Vertical,
            from: p,
            to: target,
        });
    }
    for sib in siblings {
        if sib.x >= target.right() {
            out.push(SpacingMeasurement {
                label: "sibling-right".to_string(),
                value: sib.x - target.right(),
                orientation: Orientation::Horizontal,
                from: target,
                to: *sib,
            });
        }
        if sib.y >= target.bottom() {
            out.push(SpacingMeasurement {
                label: "sibling-bottom".to_string(),
                value: sib.y - target.bottom(),
                orientation: Orientation::Vertical,
                from: target,
                to: *sib,
            });
        }
    }
    out
}

// ============================================================================
// BƯỚC 4: CODEGEN CATAMORPHISM & BỘ CANH GÁC TÍNH HỢP LỆ DELIVERABLE
// ============================================================================

/// Lỗi đường dẫn hoặc manifest sản phẩm bàn giao (`ArtifactManifest`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeliverableError {
    /// Đường dẫn không hợp lệ hoặc có dấu hiệu duyệt ngược thư mục (`../`).
    UnsafePath(String),
    /// Manifest thiếu thông tin hoặc sai ràng buộc.
    InvalidManifest(String),
}

impl fmt::Display for DeliverableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsafePath(p) => write!(f, "đường dẫn không an toàn: {p}"),
            Self::InvalidManifest(msg) => write!(f, "manifest artifact không hợp lệ: {msg}"),
        }
    }
}

impl Error for DeliverableError {}

/// Kiểu bọc Parse-Don't-Validate cho đường dẫn tương đối an toàn (cấm `../`, `\0`, đường dẫn tuyệt đối).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SafeRelPath(String);

impl SafeRelPath {
    /// Phân tích và chuẩn hóa đường dẫn tương đối an toàn; từ chối mọi nỗ lực leo thang đường dẫn.
    pub fn parse(raw: &str) -> Result<Self, DeliverableError> {
        if raw.is_empty() || raw.len() > 260 {
            return Err(DeliverableError::UnsafePath(raw.to_string()));
        }
        if raw.contains('\0') {
            return Err(DeliverableError::UnsafePath(
                "đường dẫn chứa null byte".to_string(),
            ));
        }
        if raw.starts_with('/') || raw.starts_with('\\') {
            return Err(DeliverableError::UnsafePath(raw.to_string()));
        }
        let bytes = raw.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return Err(DeliverableError::UnsafePath(raw.to_string()));
        }
        let normalized = raw.replace('\\', "/");
        let segments: Vec<&str> = normalized.split('/').collect();
        if segments
            .iter()
            .any(|s| s.is_empty() || *s == "." || *s == "..")
        {
            return Err(DeliverableError::UnsafePath(raw.to_string()));
        }
        Ok(Self(segments.join("/")))
    }

    /// Chuỗi đường dẫn đã chuẩn hóa dùng dấu `/`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Phân loại sản phẩm đầu ra trong `ArtifactManifest`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArtifactKind {
    /// Trang web HTML đơn tệp hoặc đa tệp.
    Html,
    /// Bộ slide thuyết trình HTML (`deck`).
    Deck,
    /// Thành phần React/JSX.
    ReactComponent,
    /// Đồ họa vector SVG.
    Svg,
    /// Gói hệ thống thiết kế.
    DesignSystem,
}

/// Bộ kết xuất mục tiêu dùng cho khung xem trước.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArtifactRenderer {
    /// Trình duyệt sandbox HTML.
    Html,
    /// Trình duyệt slide deck theo giao thức v1.
    DeckHtml,
    /// Bộ dựng component React.
    ReactComponent,
    /// Khung xem SVG.
    Svg,
    /// Trình xem gói Design System.
    DesignSystem,
}

/// Định dạng xuất được khai báo hỗ trợ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArtifactExport {
    /// Xuất HTML.
    Html,
    /// Xuất PDF.
    Pdf,
    /// Đóng gói ZIP.
    Zip,
    /// Xuất mã JSX.
    Jsx,
    /// Xuất Markdown.
    Md,
    /// Xuất SVG.
    Svg,
}

/// Mô hình vòng đời artifact: tĩnh (`Normal`) hay tự làm mới dữ liệu (`Live`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactLifecycle {
    /// Artifact tĩnh thông thường.
    Normal,
    /// Live Artifact tự cập nhật theo nguồn dữ liệu.
    Live {
        /// Chu kỳ làm mới tối thiểu (giây, >= 5).
        refresh_interval_secs: u32,
        /// Định danh nguồn dữ liệu nội bộ.
        data_source: String,
    },
}

/// Siêu dữ liệu định kiểu của một sản phẩm thiết kế (`apps/daemon/src/artifacts/manifest.ts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactManifest {
    /// Phiên bản schema manifest (mặc định 1).
    pub version: u32,
    /// Tiêu đề sản phẩm (1..=200 ký tự).
    pub title: String,
    /// Phân loại artifact.
    pub kind: ArtifactKind,
    /// Bộ kết xuất tương ứng.
    pub renderer: ArtifactRenderer,
    /// Đường dẫn tệp nhập chính đã kiểm chứng an toàn.
    pub entry: SafeRelPath,
    /// Các tệp phụ trợ đi kèm (<= 128).
    pub supporting_files: Vec<SafeRelPath>,
    /// Danh sách định dạng xuất hỗ trợ (không rỗng).
    pub exports: BTreeSet<ArtifactExport>,
    /// ID gói Design System gắn kèm (nếu có).
    pub design_system_id: Option<String>,
    /// ID kỹ năng sinh sản phẩm (nếu có).
    pub source_skill_id: Option<String>,
    /// Vòng đời Normal hoặc Live.
    pub lifecycle: ArtifactLifecycle,
}

impl ArtifactManifest {
    /// Xác thực toàn bộ bất biến của manifest trước khi lưu hoặc xuất bản.
    pub fn validate(&self) -> Result<(), DeliverableError> {
        if self.version != 1 {
            return Err(DeliverableError::InvalidManifest(format!(
                "version phải là 1, nhận {}",
                self.version
            )));
        }
        if self.title.trim().is_empty() || self.title.len() > 200 {
            return Err(DeliverableError::InvalidManifest(
                "title phải dài từ 1 đến 200 ký tự".to_string(),
            ));
        }
        if self.exports.is_empty() {
            return Err(DeliverableError::InvalidManifest(
                "exports không được rỗng".to_string(),
            ));
        }
        if self.supporting_files.len() > 128 {
            return Err(DeliverableError::InvalidManifest(
                "supporting_files vượt quá giới hạn 128 tệp".to_string(),
            ));
        }
        if self.kind == ArtifactKind::Deck && self.renderer != ArtifactRenderer::DeckHtml {
            return Err(DeliverableError::InvalidManifest(
                "artifact loại Deck bắt buộc dùng renderer DeckHtml".to_string(),
            ));
        }
        if let ArtifactLifecycle::Live {
            refresh_interval_secs,
            data_source,
        } = &self.lifecycle
        {
            if *refresh_interval_secs < 5 {
                return Err(DeliverableError::InvalidManifest(
                    "Live artifact yêu cầu refresh_interval_secs >= 5".to_string(),
                ));
            }
            if data_source.trim().is_empty() {
                return Err(DeliverableError::InvalidManifest(
                    "Live artifact yêu cầu data_source khác rỗng".to_string(),
                ));
            }
        }
        Ok(())
    }
}

fn node_inline_css(node: &DesignNode) -> String {
    let st = node.style();
    let mut decls = Vec::new();
    if let Some(bg) = &st.background {
        decls.push(format!("background:{bg}"));
    }
    if let Some(fg) = &st.color {
        decls.push(format!("color:{fg}"));
    }
    if let Some(bc) = &st.border_color {
        decls.push(format!(
            "border:{:.0}px solid {bc}",
            st.border_width.max(1.0)
        ));
    }
    if st.border_radius > 0.0 {
        decls.push(format!("border-radius:{:.0}px", st.border_radius));
    }
    if (st.opacity - 1.0).abs() > 1e-6 {
        decls.push(format!("opacity:{:.2}", st.opacity));
    }
    if let Some(ff) = &st.font_family {
        decls.push(format!("font-family:{ff}"));
    }
    if let DesignNode::Frame { layout, .. } = node {
        let dir = match layout.direction {
            FlexDirection::Row => "row",
            FlexDirection::Column => "column",
        };
        let align = match layout.align {
            AlignItems::Start => "flex-start",
            AlignItems::Center => "center",
            AlignItems::End => "flex-end",
            AlignItems::Stretch => "stretch",
        };
        decls.push("display:flex".to_string());
        decls.push(format!("flex-direction:{dir}"));
        decls.push(format!("align-items:{align}"));
        decls.push(format!("gap:{:.0}px", layout.gap));
        decls.push(format!(
            "padding:{:.0}px {:.0}px {:.0}px {:.0}px",
            layout.padding.top, layout.padding.right, layout.padding.bottom, layout.padding.left
        ));
    } else if matches!(node, DesignNode::Text { .. }) {
        decls.push(format!("font-size:{:.0}px", st.font_size));
        decls.push(format!("line-height:{:.0}px", st.line_height));
        if st.text_uppercase {
            decls.push("text-transform:uppercase".to_string());
            decls.push(format!("letter-spacing:{:.2}em", st.letter_spacing_em));
        }
    }
    if let Some(sh) = &st.box_shadow {
        decls.push(format!("box-shadow:{sh}"));
    }
    decls.join(";")
}

fn format_extra_attrs(attrs: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    for (k, v) in attrs {
        out.push(' ');
        out.push_str(&escape_html(k));
        out.push_str("=\"");
        out.push_str(&escape_html(v));
        out.push('"');
    }
    out
}

/// Sinh mã HTML/CSS ngữ nghĩa từ `DesignDoc` qua catamorphism `fold_node`, gắn chặt biến `var(--*)`.
pub fn emit_semantic_html(doc: &DesignDoc) -> String {
    if let Some(raw) = &doc.full_source_override {
        return raw.clone();
    }
    let mut root_vars = String::from(":root {\n");
    for (k, v) in &doc.tokens {
        root_vars.push_str(&format!("  {k}: {v};\n"));
    }
    root_vars.push_str("}\nbody { margin:0; background:var(--bg); color:var(--fg); font-family:var(--font-body); }\n");

    let body_html = fold_node(&doc.root, &|node, children_html: Vec<String>| -> String {
        let css = node_inline_css(node);
        let extra = format_extra_attrs(&node.style().extra_attrs);
        match node {
            DesignNode::Frame { id, tag, .. } => {
                let safe_tag = if tag.is_empty() { "div" } else { tag.as_str() };
                format!(
                    "<{safe_tag} data-od-id=\"{}\" style=\"{}\"{extra}>{}</{safe_tag}>",
                    escape_html(id),
                    escape_html(&css),
                    children_html.concat()
                )
            }
            DesignNode::Text {
                id,
                tag,
                characters,
                style,
                ..
            } => {
                let safe_tag = if tag.is_empty() { "p" } else { tag.as_str() };
                let href_attr = style
                    .href
                    .as_ref()
                    .map(|h| format!(" href=\"{}\"", escape_html(h)))
                    .unwrap_or_default();
                format!(
                    "<{safe_tag} data-od-id=\"{}\"{href_attr} style=\"{}\"{extra}>{}</{safe_tag}>",
                    escape_html(id),
                    escape_html(&css),
                    escape_html(characters)
                )
            }
            DesignNode::Rectangle {
                id,
                width,
                height,
                image_src,
                image_alt,
                ..
            } => {
                if let Some(src) = image_src {
                    let alt = image_alt.as_deref().unwrap_or("");
                    format!(
                        "<img data-od-id=\"{}\" src=\"{}\" alt=\"{}\" width=\"{:.0}\" height=\"{:.0}\" style=\"{}\"{extra} />",
                        escape_html(id),
                        escape_html(src),
                        escape_html(alt),
                        width,
                        height,
                        escape_html(&css)
                    )
                } else {
                    format!(
                        "<div data-od-id=\"{}\" class=\"ph-img\" style=\"width:{:.0}px;height:{:.0}px;{}\"{extra}></div>",
                        escape_html(id),
                        width,
                        height,
                        escape_html(&css)
                    )
                }
            }
        }
    });

    format!(
        "<!doctype html>\n<html lang=\"vi\">\n<head>\n<meta charset=\"utf-8\" />\n<title>OpenDesign Artifact</title>\n<style>\n{root_vars}</style>\n</head>\n<body>\n{body_html}\n</body>\n</html>\n"
    )
}

/// Giới hạn tài nguyên khi kiểm tra cú pháp sản phẩm bàn giao (`deliverable-syntax.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeliverableLimits {
    /// Số tệp tối đa (mặc định 100).
    pub max_files: usize,
    /// Số byte tối đa mỗi tệp (mặc định 2 MiB).
    pub max_bytes_per_file: usize,
    /// Tổng dung lượng tối đa (mặc định 8 MiB).
    pub max_total_bytes: usize,
}

impl Default for DeliverableLimits {
    fn default() -> Self {
        Self {
            max_files: 100,
            max_bytes_per_file: 2 * 1024 * 1024,
            max_total_bytes: 8 * 1024 * 1024,
        }
    }
}

/// Chẩn đoán cú pháp HTML/JS phát hiện trước khi phát hành.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxDiagnostic {
    /// Đường dẫn tệp gặp lỗi.
    pub file: String,
    /// Dòng (1-based).
    pub line: usize,
    /// Cột (1-based).
    pub column: usize,
    /// Mã lỗi ổn định (`HTML_*` hoặc `JS_*`).
    pub code: &'static str,
    /// Thông điệp mô tả lỗi.
    pub message: String,
}

/// Báo cáo kiểm tra cú pháp toàn gói sản phẩm (`DeliverableSyntax`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliverableSyntaxReport {
    /// `true` nếu không có lỗi cú pháp hay vượt ngân sách.
    pub ok: bool,
    /// Số tệp đã kiểm.
    pub files_checked: usize,
    /// Tổng số byte đã quét.
    pub total_bytes: usize,
    /// Danh sách chẩn đoán.
    pub diagnostics: Vec<SyntaxDiagnostic>,
}

const VOID_HTML_TAGS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

fn line_col_at(src: &str, byte_idx: usize) -> (usize, usize) {
    let prefix = &src[..byte_idx.min(src.len())];
    let line = prefix.bytes().filter(|&b| b == b'\n').count() + 1;
    let col = prefix
        .rsplit('\n')
        .next()
        .map(|s| s.chars().count() + 1)
        .unwrap_or(1);
    (line, col)
}

fn check_js_balance(file: &str, src: &str, base_line: usize, diags: &mut Vec<SyntaxDiagnostic>) {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut stack: Vec<(char, usize)> = Vec::new();

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            let mut closed = false;
            while i + 1 < bytes.len() {
                if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    i += 2;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                let (l, c) = line_col_at(src, start);
                diags.push(SyntaxDiagnostic {
                    file: file.to_string(),
                    line: base_line + l - 1,
                    column: c,
                    code: "JS_UNCLOSED_COMMENT",
                    message: "khối chú thích /* ... */ không được đóng".to_string(),
                });
                return;
            }
            continue;
        }
        if b == b'"' || b == b'\'' || b == b'`' {
            let quote = b;
            let start = i;
            i += 1;
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    closed = true;
                    break;
                }
                if bytes[i] == b'\n' && quote != b'`' {
                    break;
                }
                i += 1;
            }
            if !closed {
                let (l, c) = line_col_at(src, start);
                diags.push(SyntaxDiagnostic {
                    file: file.to_string(),
                    line: base_line + l - 1,
                    column: c,
                    code: "JS_UNCLOSED_STRING",
                    message: "chuỗi JavaScript chưa được đóng".to_string(),
                });
                return;
            }
            continue;
        }
        match b {
            b'{' | b'(' | b'[' => stack.push((b as char, i)),
            b'}' | b')' | b']' => {
                let expected = match b {
                    b'}' => '{',
                    b')' => '(',
                    _ => '[',
                };
                match stack.pop() {
                    Some((open, _)) if open == expected => {}
                    _ => {
                        let (l, c) = line_col_at(src, i);
                        diags.push(SyntaxDiagnostic {
                            file: file.to_string(),
                            line: base_line + l - 1,
                            column: c,
                            code: "JS_UNEXPECTED_CLOSER",
                            message: format!("dấu đóng '{}' không khớp dấu mở", b as char),
                        });
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    if let Some((open, pos)) = stack.pop() {
        let (l, c) = line_col_at(src, pos);
        diags.push(SyntaxDiagnostic {
            file: file.to_string(),
            line: base_line + l - 1,
            column: c,
            code: "JS_UNBALANCED_DELIMITER",
            message: format!("dấu mở '{open}' chưa được đóng trước cuối đoạn mã"),
        });
    }
}

fn check_html_syntax(file: &str, html: &str, diags: &mut Vec<SyntaxDiagnostic>) {
    let mut i = 0usize;
    let mut tag_stack: Vec<(String, usize)> = Vec::new();
    let bytes = html.as_bytes();

    while i < bytes.len() {
        let Some(rel_open) = html[i..].find('<') else {
            break;
        };
        let open = i + rel_open;
        let rest = &html[open..];
        if let Some(after_comment) = rest.strip_prefix("<!--") {
            if let Some(end_c) = after_comment.find("-->") {
                i = open + 4 + end_c + 3;
                continue;
            }
            let (l, c) = line_col_at(html, open);
            diags.push(SyntaxDiagnostic {
                file: file.to_string(),
                line: l,
                column: c,
                code: "HTML_EOF_IN_COMMENT",
                message: "chú thích HTML chưa được đóng".to_string(),
            });
            return;
        }
        if rest.starts_with("<!") {
            if let Some(gt) = rest.find('>') {
                i = open + gt + 1;
                continue;
            }
            let (l, c) = line_col_at(html, open);
            diags.push(SyntaxDiagnostic {
                file: file.to_string(),
                line: l,
                column: c,
                code: "HTML_EOF_IN_DOCTYPE",
                message: "khai báo DOCTYPE chưa được đóng".to_string(),
            });
            return;
        }
        let Some(rel_gt) = rest.find('>') else {
            let (l, c) = line_col_at(html, open);
            diags.push(SyntaxDiagnostic {
                file: file.to_string(),
                line: l,
                column: c,
                code: "HTML_EOF_IN_TAG",
                message: "thẻ HTML chưa đóng dấu '>'".to_string(),
            });
            return;
        };
        let tag_inner = &rest[1..rel_gt];
        let trimmed = tag_inner.trim();
        let tag_end = open + rel_gt + 1;

        if let Some(closing) = trimmed.strip_prefix('/') {
            let name = closing
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            match tag_stack.pop() {
                Some((top, _)) if top == name => {}
                Some((top, _)) => {
                    let (l, c) = line_col_at(html, open);
                    diags.push(SyntaxDiagnostic {
                        file: file.to_string(),
                        line: l,
                        column: c,
                        code: "HTML_MISMATCHED_TAG",
                        message: format!("thẻ đóng </{name}> không khớp thẻ mở <{top}>"),
                    });
                }
                None => {
                    let (l, c) = line_col_at(html, open);
                    diags.push(SyntaxDiagnostic {
                        file: file.to_string(),
                        line: l,
                        column: c,
                        code: "HTML_UNEXPECTED_CLOSING_TAG",
                        message: format!("thẻ đóng </{name}> thừa không có thẻ mở"),
                    });
                }
            }
            i = tag_end;
            continue;
        }

        let self_closing = trimmed.ends_with('/');
        let name = trimmed
            .trim_end_matches('/')
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();

        if name == "script" && !self_closing {
            let lower_after = html[tag_end..].to_ascii_lowercase();
            if let Some(rel_end) = lower_after.find("</script>") {
                let script_body = &html[tag_end..tag_end + rel_end];
                let (base_line, _) = line_col_at(html, tag_end);
                check_js_balance(file, script_body, base_line, diags);
                i = tag_end + rel_end + "</script>".len();
                continue;
            }
            let (l, c) = line_col_at(html, open);
            diags.push(SyntaxDiagnostic {
                file: file.to_string(),
                line: l,
                column: c,
                code: "HTML_EOF_IN_SCRIPT",
                message: "thẻ <script> không có thẻ đóng </script>".to_string(),
            });
            return;
        }

        if name == "style" && !self_closing {
            let lower_after = html[tag_end..].to_ascii_lowercase();
            if let Some(rel_end) = lower_after.find("</style>") {
                i = tag_end + rel_end + "</style>".len();
                continue;
            }
            let (l, c) = line_col_at(html, open);
            diags.push(SyntaxDiagnostic {
                file: file.to_string(),
                line: l,
                column: c,
                code: "HTML_EOF_IN_STYLE",
                message: "thẻ <style> không có thẻ đóng </style>".to_string(),
            });
            return;
        }

        if !self_closing && !name.is_empty() && !VOID_HTML_TAGS.contains(&name.as_str()) {
            tag_stack.push((name, open));
        }
        i = tag_end;
    }

    if let Some((unclosed, pos)) = tag_stack.pop() {
        let (l, c) = line_col_at(html, pos);
        diags.push(SyntaxDiagnostic {
            file: file.to_string(),
            line: l,
            column: c,
            code: "HTML_UNCLOSED_TAG",
            message: format!("thẻ <{unclosed}> chưa được đóng trước cuối tệp"),
        });
    }
}

/// Kiểm tra cú pháp toàn bộ tệp bàn giao theo giới hạn byte và bộ phân tích HTML/JS thuần `std`.
pub fn check_deliverable_syntax(
    files: &BTreeMap<String, String>,
    limits: DeliverableLimits,
) -> DeliverableSyntaxReport {
    let mut diagnostics = Vec::new();
    let mut total_bytes = 0usize;
    let mut files_checked = 0usize;

    for (raw_path, content) in files {
        if files_checked >= limits.max_files {
            diagnostics.push(SyntaxDiagnostic {
                file: raw_path.clone(),
                line: 1,
                column: 1,
                code: "FILE_COUNT_EXCEEDED",
                message: format!("vượt quá giới hạn {} tệp", limits.max_files),
            });
            break;
        }
        if let Err(err) = SafeRelPath::parse(raw_path) {
            diagnostics.push(SyntaxDiagnostic {
                file: raw_path.clone(),
                line: 1,
                column: 1,
                code: "UNSAFE_PATH",
                message: err.to_string(),
            });
            continue;
        }
        let len = content.len();
        if len > limits.max_bytes_per_file {
            diagnostics.push(SyntaxDiagnostic {
                file: raw_path.clone(),
                line: 1,
                column: 1,
                code: "FILE_TOO_LARGE",
                message: format!("tệp {len} byte vượt ngưỡng {}", limits.max_bytes_per_file),
            });
            continue;
        }
        total_bytes = total_bytes.saturating_add(len);
        if total_bytes > limits.max_total_bytes {
            diagnostics.push(SyntaxDiagnostic {
                file: raw_path.clone(),
                line: 1,
                column: 1,
                code: "TOTAL_BYTES_EXCEEDED",
                message: format!(
                    "tổng dung lượng {total_bytes} byte vượt ngưỡng {}",
                    limits.max_total_bytes
                ),
            });
            break;
        }
        files_checked += 1;
        let lower = raw_path.to_ascii_lowercase();
        if lower.ends_with(".html") || lower.ends_with(".htm") {
            check_html_syntax(raw_path, content, &mut diagnostics);
        } else if lower.ends_with(".js")
            || lower.ends_with(".jsx")
            || lower.ends_with(".ts")
            || lower.ends_with(".tsx")
        {
            check_js_balance(raw_path, content, 1, &mut diagnostics);
        }
    }

    DeliverableSyntaxReport {
        ok: diagnostics.is_empty(),
        files_checked,
        total_bytes,
        diagnostics,
    }
}

// ============================================================================
// BƯỚC 5: BỘ GHÉP PROMPT VỊ NHÓM 8 TẦNG (`PromptComposer`) & HỢP ĐỒNG HOST
// ============================================================================

/// 8 tầng thứ tự ưu tiên nghiêm ngặt khi ghép system prompt trong OpenDesign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PromptLayer {
    /// 1. `USAGE.md` — hướng dẫn vận hành gói thiết kế.
    Usage = 1,
    /// 2. `DESIGN.md` — hệ tư duy thẩm mỹ và quy tắc thương hiệu.
    DesignMd = 2,
    /// 3. Chỉ dẫn nhập liệu / import mode.
    ImportGuidance = 3,
    /// 4. `tokens.css` — bảng biến CSS gốc.
    TokensCss = 4,
    /// 5. `components.manifest.json` — danh mục thành phần tái sử dụng.
    ComponentsManifest = 5,
    /// 6. Chỉ mục kéo tệp tham chiếu giàu ngữ cảnh.
    FilePullIndex = 6,
    /// 7. Bộ quy tắc thủ công mỹ nghệ `craft/*.md` bất biến thương hiệu.
    CraftRules = 7,
    /// 8. `SKILL.md` / mẫu kết xuất đang kích hoạt.
    ActiveSkill = 8,
}

impl PromptLayer {
    /// Tên nhãn tiêu đề của tầng trong prompt.
    pub const fn header(self) -> &'static str {
        match self {
            Self::Usage => "USAGE",
            Self::DesignMd => "DESIGN",
            Self::ImportGuidance => "IMPORT_MODE",
            Self::TokensCss => "TOKENS_CSS",
            Self::ComponentsManifest => "COMPONENTS_MANIFEST",
            Self::FilePullIndex => "FILE_PULL_INDEX",
            Self::CraftRules => "CRAFT_RULES",
            Self::ActiveSkill => "ACTIVE_SKILL",
        }
    }
}

/// Vị nhóm (Monoid) cho phần nội dung prompt có thứ tự ưu tiên cố định.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PromptComposer {
    sections: BTreeMap<PromptLayer, String>,
}

impl PromptComposer {
    /// Phần tử đơn vị (rỗng).
    pub fn empty() -> Self {
        Self {
            sections: BTreeMap::new(),
        }
    }

    /// Chèn hoặc gộp nội dung vào đúng tầng ưu tiên.
    pub fn with_layer(mut self, layer: PromptLayer, text: impl Into<String>) -> Self {
        let content = text.into();
        if !content.trim().is_empty() {
            self.sections.insert(layer, content);
        }
        self
    }

    /// Phép hợp kết hợp của Vị nhóm `PromptComposer` (kết hợp, có phần tử đơn vị `empty()`).
    pub fn combine(mut self, other: Self) -> Self {
        for (layer, text) in other.sections {
            self.sections
                .entry(layer)
                .and_modify(|existing| {
                    if existing != &text {
                        existing.push('\n');
                        existing.push_str(&text);
                    }
                })
                .or_insert(text);
        }
        self
    }

    /// Kết xuất thành chuỗi prompt theo đúng thứ tự 8 tầng.
    pub fn render(&self) -> String {
        let mut out = String::new();
        for (layer, body) in &self.sections {
            out.push_str(&format!(
                "<od-section layer=\"{}\">\n{}\n</od-section>\n",
                layer.header(),
                body.trim()
            ));
        }
        out
    }
}

/// Bốn nhánh đường dẫn ghép prompt thật trong mã nguồn OpenDesign (`docs/prompt-composition.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrategyPath {
    /// Nhánh legacy cổ điển.
    LegacyClassic,
    /// Nhánh legacy rút gọn (`core-slim.ts`).
    LegacySlim,
    /// Nhánh API/BYOK dùng chung bản contracts.
    ApiByok,
    /// Nhánh OD Next strategy (`od-next-strategy.ts`).
    OdNextStrategy,
}

/// Chế độ kỹ năng trong `SKILL.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillMode {
    /// Nguyên mẫu giao diện đơn màn hình.
    Prototype,
    /// Bộ slide thuyết trình đa trang (`data-od-deck-protocol="1"`).
    Deck,
    /// Mẫu điền nội dung sẵn.
    Template,
    /// Quy trình trích xuất/tạo gói Design System.
    DesignSystem,
}

/// Hợp đồng runtime phía host (nguồn chân lý duy nhất dùng chung mọi `StrategyPath`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostContract {
    /// Định danh hợp đồng.
    pub id: &'static str,
    /// Phiên bản giao thức deck.
    pub deck_protocol_version: u32,
    /// Thuộc tính bắt buộc trên `<html>` và sự kiện/thẻ đồng hành.
    pub required_markers: &'static [&'static str],
}

/// Nguồn chân lý duy nhất cho giao thức Deck v1, chia sẻ giữa Legacy, BYOK và OD Next.
pub const DECK_HOST_CONTRACT: HostContract = HostContract {
    id: "deck-protocol-v1",
    deck_protocol_version: 1,
    required_markers: &[
        "data-od-deck-protocol=\"1\"",
        "od:deck-ready",
        "od:slide-state",
        "od:slide",
        "id=\"deck-stage\"",
        "@media print",
        "data-od-comment-id",
    ],
};

impl HostContract {
    /// Render khối chỉ dẫn hợp đồng dùng chung để không đường dẫn nào bị lệch chuẩn.
    pub fn render_directive(&self) -> String {
        format!(
            "<od-host-contract id=\"{}\" version=\"{}\">\nRequired markers: {}\n</od-host-contract>",
            self.id,
            self.deck_protocol_version,
            self.required_markers.join(", ")
        )
    }
}

/// Gói kỹ năng `SKILL.md` kèm tài nguyên phụ trợ (`assets/`, `references/`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillPackage {
    /// Định danh kỹ năng.
    pub id: String,
    /// Tên kỹ năng (dùng để user-managed đè lên bundled).
    pub name: String,
    /// Chế độ kết xuất.
    pub mode: SkillMode,
    /// Nội dung hướng dẫn Markdown.
    pub body: String,
    /// Danh sách tệp phụ trợ `(relative_path, content)`.
    pub files: BTreeMap<String, String>,
}

/// Chọn kỹ năng hiệu lực theo quy tắc ưu tiên: gốc do người dùng quản lý đè lên gốc đóng gói sẵn.
pub fn resolve_active_skill<'a>(
    user_managed: &'a [SkillPackage],
    bundled: &'a [SkillPackage],
    name: &str,
) -> Option<&'a SkillPackage> {
    user_managed
        .iter()
        .find(|s| s.name == name || s.id == name)
        .or_else(|| bundled.iter().find(|s| s.name == name || s.id == name))
}

/// Bản ghi sao chép giải tham chiếu (dereferenced copy) vào `.od-skills/<slug>-<hash>/`, tuyệt đối không dùng symlink.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedSkillCopy {
    /// Đường dẫn tương đối an toàn trong gói kỹ năng gốc.
    pub source_rel: SafeRelPath,
    /// Đường dẫn đích nằm trong `.od-skills/<slug>-<hash8>/`.
    pub staged_path: String,
    /// Nội dung được sao chép độc lập để tác tử chỉnh sửa không làm bẩn thư viện gốc.
    pub content: String,
}

/// Tạo manifest sao chép giải tham chiếu an toàn cho mọi tệp của kỹ năng đang chạy.
pub fn stage_dereferenced_skill_manifest(
    project_cwd: &str,
    skill: &SkillPackage,
) -> Result<Vec<StagedSkillCopy>, DeliverableError> {
    let cwd = project_cwd.trim_end_matches('/');
    let hash = fnv1a_64(format!("{}:{}", skill.id, skill.body).as_bytes());
    let slug: String = skill
        .name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let dir = format!(
        "{cwd}/.od-skills/{slug}-{:08x}",
        (hash & 0xffff_ffff) as u32
    );
    let mut copies = Vec::new();
    let skill_md = SafeRelPath::parse("SKILL.md")?;
    copies.push(StagedSkillCopy {
        staged_path: format!("{dir}/{}", skill_md.as_str()),
        source_rel: skill_md,
        content: skill.body.clone(),
    });
    for (rel, content) in &skill.files {
        let safe = SafeRelPath::parse(rel)?;
        copies.push(StagedSkillCopy {
            staged_path: format!("{dir}/{}", safe.as_str()),
            source_rel: safe,
            content: content.clone(),
        });
    }
    Ok(copies)
}

/// Gói tài nguyên Design System đầu vào cho bộ ghép prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignSystemPkg {
    /// Hướng dẫn sử dụng (`USAGE.md`).
    pub usage_md: String,
    /// Tài liệu thiết kế (`DESIGN.md`).
    pub design_md: String,
    /// Hướng dẫn chế độ import (tùy chọn).
    pub import_guidance: Option<String>,
    /// Khối CSS biến chuẩn.
    pub tokens_css: String,
    /// Danh mục component (`components.manifest.json`).
    pub components_manifest: String,
    /// Danh sách tệp nguồn phong phú.
    pub rich_files: Vec<String>,
}

/// Kết quả ghép prompt hoàn chỉnh kèm danh sách bản sao kỹ năng giải tham chiếu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposedPrompt {
    /// Đường dẫn chiến lược đã chạy.
    pub strategy: StrategyPath,
    /// Toàn bộ văn bản prompt 8 tầng.
    pub prompt_text: String,
    /// Danh sách bản sao kỹ năng đã stage vào `.od-skills/`.
    pub staged_copies: Vec<StagedSkillCopy>,
    /// Có chèn hợp đồng host Deck v1 hay không.
    pub has_deck_contract: bool,
}

/// Ghép system prompt thuần túy theo 8 tầng ưu tiên và giữ nguyên hợp đồng host qua mọi nhánh chiến lược.
pub fn compose_system_prompt(
    strategy: StrategyPath,
    pkg: &DesignSystemPkg,
    craft_rules: &[String],
    skill: &SkillPackage,
    project_cwd: &str,
) -> Result<ComposedPrompt, DeliverableError> {
    let staged_copies = stage_dereferenced_skill_manifest(project_cwd, skill)?;
    let stage_root = staged_copies
        .first()
        .map(|c| c.staged_path.trim_end_matches("/SKILL.md").to_string())
        .unwrap_or_default();

    let mut composer = PromptComposer::empty()
        .with_layer(PromptLayer::Usage, &pkg.usage_md)
        .with_layer(PromptLayer::DesignMd, &pkg.design_md)
        .with_layer(PromptLayer::TokensCss, &pkg.tokens_css)
        .with_layer(PromptLayer::ComponentsManifest, &pkg.components_manifest);

    if let Some(imp) = &pkg.import_guidance {
        composer = composer.with_layer(PromptLayer::ImportGuidance, imp);
    }
    if !pkg.rich_files.is_empty() {
        composer = composer.with_layer(PromptLayer::FilePullIndex, pkg.rich_files.join("\n"));
    }
    if !craft_rules.is_empty() {
        composer = composer.with_layer(PromptLayer::CraftRules, craft_rules.join("\n---\n"));
    }

    let strategy_tag = match strategy {
        StrategyPath::LegacyClassic => "legacy-classic",
        StrategyPath::LegacySlim => "legacy-slim",
        StrategyPath::ApiByok => "api-byok",
        StrategyPath::OdNextStrategy => "od-next-strategy",
    };

    let mut skill_block = format!(
        "Strategy: {strategy_tag}\nStaged skill copy (dereferenced): {stage_root}\n\n{}",
        skill.body
    );
    let has_deck_contract = skill.mode == SkillMode::Deck;
    if has_deck_contract {
        skill_block.push('\n');
        skill_block.push_str(&DECK_HOST_CONTRACT.render_directive());
    }
    composer = composer.with_layer(PromptLayer::ActiveSkill, skill_block);

    Ok(ComposedPrompt {
        strategy,
        prompt_text: composer.render(),
        staged_copies,
        has_deck_contract,
    })
}

// ============================================================================
// BƯỚC 6: HỘI ĐỒNG THẨM ĐỊNH CRITIQUE THEATER — STREAMING PARSER, REDUCER & RATCHET
// ============================================================================

/// Năm vai trò trong Hội đồng Thẩm định (`Critique Theater` / `Design Jury`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanelistRole {
    /// Nhà thiết kế tạo artifact.
    Designer,
    /// Giám khảo phê bình tổng quát (trọng số 0.4).
    Critic,
    /// Giám khảo bản sắc thương hiệu (trọng số 0.2).
    Brand,
    /// Giám khảo khả năng tiếp cận WCAG (trọng số 0.2).
    A11y,
    /// Giám khảo ngôn từ / microcopy (trọng số 0.2).
    Copy,
}

impl PanelistRole {
    /// Phân tích tên vai trò từ XML attribute.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "designer" => Some(Self::Designer),
            "critic" => Some(Self::Critic),
            "brand" => Some(Self::Brand),
            "a11y" => Some(Self::A11y),
            "copy" => Some(Self::Copy),
            _ => None,
        }
    }
}

/// Trọng số chấm điểm tổng hợp theo từng vai trò (`designer` đóng băng ở 0.0 trong v1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoleWeights {
    /// Trọng số Designer (0.0 trong v1).
    pub designer: f64,
    /// Trọng số Critic (0.4).
    pub critic: f64,
    /// Trọng số Brand (0.2).
    pub brand: f64,
    /// Trọng số A11y (0.2).
    pub a11y: f64,
    /// Trọng số Copy (0.2).
    pub copy: f64,
}

impl RoleWeights {
    /// Phân phối trọng số chuẩn v1: `0.4*critic + 0.2*brand + 0.2*a11y + 0.2*copy`.
    pub const fn v1_default() -> Self {
        Self {
            designer: 0.0,
            critic: 0.4,
            brand: 0.2,
            a11y: 0.2,
            copy: 0.2,
        }
    }

    /// Trả về trọng số ứng với `role`.
    pub const fn weight_of(self, role: PanelistRole) -> f64 {
        match role {
            PanelistRole::Designer => self.designer,
            PanelistRole::Critic => self.critic,
            PanelistRole::Brand => self.brand,
            PanelistRole::A11y => self.a11y,
            PanelistRole::Copy => self.copy,
        }
    }
}

/// Chính sách dự phòng khi hết vòng hoặc gián đoạn mà chưa có `<SHIP>` đạt ngưỡng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackPolicy {
    /// Chọn vòng có điểm tổng hợp cao nhất (hòa thì chọn vòng sau).
    ShipBest,
    /// Chọn vòng cuối cùng đã chạy.
    ShipLast,
    /// Thất bại thay vì phát hành bản chưa đạt ngưỡng.
    Fail,
}

/// Lý do suy thoái sang chế độ degraded (`critique.degraded`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DegradedReason {
    /// Thẻ đóng/mở XML sai cấu trúc hoặc thứ tự phong bì.
    MalformedBlock,
    /// Khối dữ liệu vượt quá giới hạn byte `parser_max_block_bytes`.
    OversizeBlock,
    /// Bộ điều hợp CLI không hỗ trợ giao thức.
    AdapterUnsupported,
    /// Sai phiên bản giao thức.
    ProtocolVersionMismatch,
    /// Thiếu `<ARTIFACT>` ở vòng 1 của designer hoặc trong `<SHIP>`.
    MissingArtifact,
}

/// Nguyên nhân thất bại cứng (`critique.failed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailedCause {
    /// Tiến trình con thoát với mã khác 0.
    CliExitNonzero,
    /// Quá thời gian một vòng.
    PerRoundTimeout,
    /// Quá tổng thời gian phiên.
    TotalTimeout,
    /// Lỗi nội bộ điều phối viên.
    OrchestratorInternal,
}

/// Cảnh báo từ bộ phân tích mà không đánh sập luồng (`parser_warning`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParserWarningKind {
    /// Các giám khảo không có bất đồng nào khi yêu cầu tiếp tục vòng mới.
    WeakDebate,
    /// Vai trò giám khảo lạ ngoài 5 vai trò chuẩn.
    UnknownRole,
    /// Điểm ngoài miền `[0, scale]` bị kẹp lại.
    ScoreClamped,
    /// Điểm tổng hợp khai báo lệch với trọng số thực.
    CompositeMismatch,
    /// Xuất hiện thẻ `<SHIP>` thứ hai sau khi đã phát hành.
    DuplicateShip,
}

/// Quyết định cuối mỗi vòng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundDecision {
    /// Tiếp tục sang vòng sửa lỗi tiếp theo.
    Continue,
    /// Đạt chuẩn — chuyển sang phát hành.
    Ship,
}

/// Trạng thái phát hành cuối cùng trên thẻ `<SHIP>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipStatus {
    /// Đạt ngưỡng và phát hành chuẩn.
    Shipped,
    /// Phát hành theo chính sách dự phòng dưới ngưỡng.
    BelowThreshold,
    /// Hết thời gian, giao bản tốt nhất.
    TimedOut,
    /// Bị ngắt bởi người dùng, giao bản tốt nhất.
    Interrupted,
}

/// Tham chiếu nhẹ gửi qua SSE để không nhồi hàng megabyte HTML vào luồng sự kiện.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactRef {
    /// ID dự án.
    pub project_id: String,
    /// ID artifact.
    pub artifact_id: String,
}

/// Nội dung artifact được tách ra kênh phụ (`on_artifact`) ngoài đường dây SSE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedArtifact {
    /// Số vòng sinh ra artifact.
    pub round: u32,
    /// Kiểu MIME (`text/html`, ...).
    pub mime: String,
    /// Nội dung thân artifact đã gỡ CDATA.
    pub body: String,
}

/// Sự kiện định kiểu phát ra từ parser streaming `parsers/v1.ts`.
#[derive(Debug, Clone, PartialEq)]
pub enum PanelEvent {
    /// Khởi tạo phiên Critique Theater.
    RunStarted {
        run_id: String,
        protocol_version: u32,
        max_rounds: u32,
        threshold: f64,
        scale: u32,
    },
    /// Giám khảo mở lượt đánh giá.
    PanelistOpen {
        run_id: String,
        round: u32,
        role: PanelistRole,
    },
    /// Điểm theo từng tiêu chí con `<DIM>`.
    PanelistDim {
        run_id: String,
        round: u32,
        role: PanelistRole,
        dim_name: String,
        dim_score: f64,
        dim_note: String,
    },
    /// Hạng mục bắt buộc sửa `<MUST_FIX>`.
    PanelistMustFix {
        run_id: String,
        round: u32,
        role: PanelistRole,
        text: String,
    },
    /// Giám khảo chốt điểm kết thúc lượt.
    PanelistClose {
        run_id: String,
        round: u32,
        role: PanelistRole,
        score: f64,
    },
    /// Tổng kết vòng `n`.
    RoundEnd {
        run_id: String,
        round: u32,
        composite: f64,
        must_fix: usize,
        decision: RoundDecision,
        reason: String,
    },
    /// Chốt phát hành cuối cùng kèm `ArtifactRef` nhẹ.
    Ship {
        run_id: String,
        round: u32,
        composite: f64,
        status: ShipStatus,
        artifact_ref: ArtifactRef,
        summary: String,
    },
    /// Phiên rơi sang trạng thái suy thoái do lỗi parser/giao thức.
    Degraded {
        run_id: String,
        reason: DegradedReason,
        adapter: String,
    },
    /// Phiên bị ngắt, giữ vòng tốt nhất.
    Interrupted {
        run_id: String,
        best_round: u32,
        composite: f64,
    },
    /// Phiên thất bại cứng.
    Failed { run_id: String, cause: FailedCause },
    /// Cảnh báo phi phá hủy.
    ParserWarning {
        run_id: String,
        kind: ParserWarningKind,
        position: usize,
    },
}

impl PanelEvent {
    /// Lấy `run_id` gắn trên mọi biến thể sự kiện.
    pub fn run_id(&self) -> &str {
        match self {
            Self::RunStarted { run_id, .. }
            | Self::PanelistOpen { run_id, .. }
            | Self::PanelistDim { run_id, .. }
            | Self::PanelistMustFix { run_id, .. }
            | Self::PanelistClose { run_id, .. }
            | Self::RoundEnd { run_id, .. }
            | Self::Ship { run_id, .. }
            | Self::Degraded { run_id, .. }
            | Self::Interrupted { run_id, .. }
            | Self::Failed { run_id, .. }
            | Self::ParserWarning { run_id, .. } => run_id,
        }
    }
}

/// Lỗi từ bộ phân tích luồng Critique Theater.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CritiqueParseError {
    /// Nguyên nhân suy thoái tương ứng.
    pub reason: DegradedReason,
    /// Vị trí byte xảy ra lỗi.
    pub position: usize,
    /// Mô tả chi tiết.
    pub message: String,
}

fn parse_xml_attrs(attr_str: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let mut rest = attr_str.trim();
    while !rest.is_empty() {
        let Some(eq) = rest.find('=') else {
            break;
        };
        let key = rest[..eq].trim();
        let after_eq = rest[eq + 1..].trim_start();
        let Some(quote_char) = after_eq.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            break;
        };
        let after_open = &after_eq[quote_char.len_utf8()..];
        let Some(end_q) = after_open.find(quote_char) else {
            break;
        };
        let val = &after_open[..end_q];
        if !key.is_empty() {
            map.insert(key.to_string(), val.to_string());
        }
        rest = after_open[end_q + quote_char.len_utf8()..].trim_start();
    }
    map
}

fn index_of_outside_cdata(haystack: &str, needle: &str) -> Option<usize> {
    let mut i = 0usize;
    while i < haystack.len() {
        if haystack[i..].starts_with("<![CDATA[") {
            if let Some(end_cd) = haystack[i + 9..].find("]]>") {
                i = i + 9 + end_cd + 3;
                continue;
            }
            return None;
        }
        if haystack[i..].starts_with(needle) {
            return Some(i);
        }
        let ch_len = haystack[i..]
            .chars()
            .next()
            .map(|c| c.len_utf8())
            .unwrap_or(1);
        i += ch_len;
    }
    None
}

fn extract_tag_body(inner: &str, tag: &str) -> Option<(String, String, usize)> {
    let open_prefix = format!("<{tag}");
    let close_tag = format!("</{tag}>");
    let start = inner.find(&open_prefix)?;
    let after_prefix = &inner[start + open_prefix.len()..];
    let gt = after_prefix.find('>')?;
    let attr_str = after_prefix[..gt].trim().to_string();
    let body_start = start + open_prefix.len() + gt + 1;
    let rel_end = index_of_outside_cdata(&inner[body_start..], &close_tag)?;
    let raw_body = inner[body_start..body_start + rel_end].trim();
    let unwrapped = if raw_body.starts_with("<![CDATA[") && raw_body.ends_with("]]>") {
        raw_body[9..raw_body.len() - 3].to_string()
    } else {
        raw_body.to_string()
    };
    Some((attr_str, unwrapped, body_start + rel_end + close_tag.len()))
}

/// Bộ phân tích luồng Critique Theater chịu được ranh giới chunk bất kỳ (`parsers/v1.ts`).
#[derive(Debug, Clone)]
pub struct CritiqueStreamParser {
    buf: String,
    consumed: usize,
    run_id: String,
    project_id: String,
    artifact_id: String,
    protocol_version: u32,
    score_scale: u32,
    max_block_bytes: usize,
    in_run: bool,
    current_round: Option<u32>,
    rounds_closed: u32,
    ship_seen: bool,
    designer_artifact_in_r1: bool,
    round_must_fixes: BTreeMap<PanelistRole, Vec<String>>,
    artifacts: Vec<ExtractedArtifact>,
}

impl CritiqueStreamParser {
    /// Khởi tạo parser với ngân sách kích thước khối tối đa (`parser_max_block_bytes`).
    pub fn new(run_id: &str, project_id: &str, artifact_id: &str, max_block_bytes: usize) -> Self {
        Self {
            buf: String::new(),
            consumed: 0,
            run_id: run_id.to_string(),
            project_id: project_id.to_string(),
            artifact_id: artifact_id.to_string(),
            protocol_version: 1,
            score_scale: 10,
            max_block_bytes,
            in_run: false,
            current_round: None,
            rounds_closed: 0,
            ship_seen: false,
            designer_artifact_in_r1: false,
            round_must_fixes: BTreeMap::new(),
            artifacts: Vec::new(),
        }
    }

    /// Danh sách artifact đã tách riêng qua kênh phụ.
    pub fn extracted_artifacts(&self) -> &[ExtractedArtifact] {
        &self.artifacts
    }

    /// Nạp thêm một mảnh chuỗi (`chunk`) từ luồng stdout và rút ra các `PanelEvent` hoàn chỉnh.
    pub fn feed_chunk(&mut self, chunk: &str) -> Result<Vec<PanelEvent>, CritiqueParseError> {
        self.buf.push_str(chunk);
        let events = self.drain()?;
        if self.buf.len() > self.max_block_bytes {
            return Err(CritiqueParseError {
                reason: DegradedReason::OversizeBlock,
                position: self.consumed,
                message: format!("bộ đệm vượt quá {} byte", self.max_block_bytes),
            });
        }
        Ok(events)
    }

    /// Kết thúc luồng và kiểm tra toàn bộ bất biến cuối phiên.
    pub fn finish(&mut self) -> Result<Vec<PanelEvent>, CritiqueParseError> {
        let events = self.drain()?;
        if self.in_run && !self.ship_seen {
            return Err(CritiqueParseError {
                reason: DegradedReason::MalformedBlock,
                position: self.consumed,
                message: "luồng kết thúc trước khi có </CRITIQUE_RUN> hoặc <SHIP>".to_string(),
            });
        }
        Ok(events)
    }

    fn drain(&mut self) -> Result<Vec<PanelEvent>, CritiqueParseError> {
        let mut out = Vec::new();
        let mut cursor = 0usize;

        while cursor < self.buf.len() {
            let slice = &self.buf[cursor..];
            let first = slice.chars().next().unwrap_or('\0');
            if first.is_ascii_whitespace() {
                cursor += first.len_utf8();
                continue;
            }

            if slice.starts_with("<CRITIQUE_RUN") {
                let Some(close_gt) = slice.find('>') else {
                    break;
                };
                let attrs = parse_xml_attrs(&slice["<CRITIQUE_RUN".len()..close_gt]);
                self.protocol_version = attrs
                    .get("version")
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(1);
                self.score_scale = attrs
                    .get("scale")
                    .and_then(|v| v.parse::<u32>().ok())
                    .filter(|&s| s > 0)
                    .unwrap_or(10);
                let max_rounds = attrs
                    .get("maxRounds")
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(3);
                let threshold = attrs
                    .get("threshold")
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(8.0);
                self.in_run = true;
                out.push(PanelEvent::RunStarted {
                    run_id: self.run_id.clone(),
                    protocol_version: self.protocol_version,
                    max_rounds,
                    threshold,
                    scale: self.score_scale,
                });
                cursor += close_gt + 1;
                continue;
            }

            if slice.starts_with("<ROUND ") {
                if !self.in_run {
                    return Err(CritiqueParseError {
                        reason: DegradedReason::MalformedBlock,
                        position: self.consumed + cursor,
                        message: "<ROUND> xuất hiện trước <CRITIQUE_RUN>".to_string(),
                    });
                }
                let Some(close_gt) = slice.find('>') else {
                    break;
                };
                let attrs = parse_xml_attrs(&slice["<ROUND".len()..close_gt]);
                let round_num = attrs.get("n").and_then(|v| v.parse::<u32>().ok()).ok_or(
                    CritiqueParseError {
                        reason: DegradedReason::MalformedBlock,
                        position: self.consumed + cursor,
                        message: "<ROUND> thiếu thuộc tính n hợp lệ".to_string(),
                    },
                )?;
                self.current_round = Some(round_num);
                self.round_must_fixes.clear();
                cursor += close_gt + 1;
                continue;
            }

            if slice.starts_with("</ROUND>") {
                cursor += "</ROUND>".len();
                continue;
            }

            if slice.starts_with("<PANELIST") {
                if !self.in_run {
                    return Err(CritiqueParseError {
                        reason: DegradedReason::MalformedBlock,
                        position: self.consumed + cursor,
                        message: "<PANELIST> xuất hiện trước <CRITIQUE_RUN>".to_string(),
                    });
                }
                let Some(close_idx) = slice.find("</PANELIST>") else {
                    break;
                };
                let block_len = close_idx + "</PANELIST>".len();
                if block_len > self.max_block_bytes {
                    return Err(CritiqueParseError {
                        reason: DegradedReason::OversizeBlock,
                        position: self.consumed + cursor,
                        message: "khối PANELIST vượt ngân sách byte".to_string(),
                    });
                }
                let Some(head_end) = slice.find('>') else {
                    break;
                };
                if head_end >= close_idx {
                    return Err(CritiqueParseError {
                        reason: DegradedReason::MalformedBlock,
                        position: self.consumed + cursor,
                        message: "thẻ mở <PANELIST> thiếu '>' trước </PANELIST>".to_string(),
                    });
                }
                let head = &slice["<PANELIST".len()..head_end];
                let body = &slice[head_end + 1..close_idx];
                if body.contains("<PANELIST ") || body.contains("<PANELIST>") {
                    return Err(CritiqueParseError {
                        reason: DegradedReason::MalformedBlock,
                        position: self.consumed + cursor,
                        message: "khối PANELIST lồng nhau không hợp lệ".to_string(),
                    });
                }
                let attrs = parse_xml_attrs(head);
                let role_opt = attrs.get("role").and_then(|r| PanelistRole::parse(r));
                let Some(role) = role_opt else {
                    out.push(PanelEvent::ParserWarning {
                        run_id: self.run_id.clone(),
                        kind: ParserWarningKind::UnknownRole,
                        position: self.consumed + cursor,
                    });
                    cursor += block_len;
                    continue;
                };
                let round = self.current_round.ok_or(CritiqueParseError {
                    reason: DegradedReason::MalformedBlock,
                    position: self.consumed + cursor,
                    message: "PANELIST nằm ngoài <ROUND>".to_string(),
                })?;
                out.push(PanelEvent::PanelistOpen {
                    run_id: self.run_id.clone(),
                    round,
                    role,
                });

                // Phân tách các thẻ con <DIM>, <MUST_FIX>, <ARTIFACT> bên trong PANELIST.
                let mut inner_pos = 0usize;
                while let Some(rel_dim) = body[inner_pos..].find("<DIM ") {
                    let abs_dim = inner_pos + rel_dim;
                    if let Some((dim_attrs, dim_note, consumed_dim)) =
                        extract_tag_body(&body[abs_dim..], "DIM")
                    {
                        let da = parse_xml_attrs(&dim_attrs);
                        let dim_name = da
                            .get("name")
                            .cloned()
                            .unwrap_or_else(|| "general".to_string());
                        let raw_dim_score = da
                            .get("score")
                            .and_then(|s| s.parse::<f64>().ok())
                            .unwrap_or(0.0);
                        let scale_f = f64::from(self.score_scale);
                        let clamped = raw_dim_score.clamp(0.0, scale_f);
                        out.push(PanelEvent::PanelistDim {
                            run_id: self.run_id.clone(),
                            round,
                            role,
                            dim_name,
                            dim_score: clamped,
                            dim_note,
                        });
                        inner_pos = abs_dim + consumed_dim;
                    } else {
                        break;
                    }
                }

                let mut mf_pos = 0usize;
                while let Some(rel_mf) = body[mf_pos..].find("<MUST_FIX>") {
                    let abs_mf = mf_pos + rel_mf;
                    if let Some((_, text, consumed_mf)) =
                        extract_tag_body(&body[abs_mf..], "MUST_FIX")
                    {
                        self.round_must_fixes
                            .entry(role)
                            .or_default()
                            .push(text.clone());
                        out.push(PanelEvent::PanelistMustFix {
                            run_id: self.run_id.clone(),
                            round,
                            role,
                            text,
                        });
                        mf_pos = abs_mf + consumed_mf;
                    } else {
                        break;
                    }
                }

                if role == PanelistRole::Designer
                    && round == 1
                    && let Some((art_attrs, art_body, _)) = extract_tag_body(body, "ARTIFACT")
                    && !art_body.trim().is_empty()
                {
                    let aa = parse_xml_attrs(&art_attrs);
                    self.designer_artifact_in_r1 = true;
                    self.artifacts.push(ExtractedArtifact {
                        round,
                        mime: aa
                            .get("mime")
                            .cloned()
                            .unwrap_or_else(|| "text/html".to_string()),
                        body: art_body,
                    });
                }

                let raw_score = attrs
                    .get("score")
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or(0.0);
                let scale_f = f64::from(self.score_scale);
                let score = raw_score.clamp(0.0, scale_f);
                if raw_score < 0.0 || raw_score > scale_f {
                    out.push(PanelEvent::ParserWarning {
                        run_id: self.run_id.clone(),
                        kind: ParserWarningKind::ScoreClamped,
                        position: self.consumed + cursor,
                    });
                }
                out.push(PanelEvent::PanelistClose {
                    run_id: self.run_id.clone(),
                    round,
                    role,
                    score,
                });
                cursor += block_len;
                continue;
            }

            if slice.starts_with("<ROUND_END") {
                if !self.in_run {
                    return Err(CritiqueParseError {
                        reason: DegradedReason::MalformedBlock,
                        position: self.consumed + cursor,
                        message: "<ROUND_END> trước <CRITIQUE_RUN>".to_string(),
                    });
                }
                let Some(close_idx) = slice.find("</ROUND_END>") else {
                    break;
                };
                let block_len = close_idx + "</ROUND_END>".len();
                let Some(head_end) = slice.find('>') else {
                    break;
                };
                let attrs = parse_xml_attrs(&slice["<ROUND_END".len()..head_end]);
                let inner = &slice[head_end + 1..close_idx];
                let reason = extract_tag_body(inner, "REASON")
                    .map(|(_, r, _)| r)
                    .unwrap_or_default();
                let round = attrs
                    .get("n")
                    .and_then(|s| s.parse::<u32>().ok())
                    .or(self.current_round)
                    .unwrap_or(1);
                if round == 1 && !self.designer_artifact_in_r1 {
                    return Err(CritiqueParseError {
                        reason: DegradedReason::MissingArtifact,
                        position: self.consumed + cursor,
                        message: "vòng 1 kết thúc nhưng thiếu <ARTIFACT> từ designer".to_string(),
                    });
                }
                let decision = match attrs.get("decision").map(String::as_str) {
                    Some("ship") => RoundDecision::Ship,
                    _ => RoundDecision::Continue,
                };
                let roles_with_fix = self
                    .round_must_fixes
                    .values()
                    .filter(|list| !list.is_empty())
                    .count();
                if decision == RoundDecision::Continue && roles_with_fix == 0 {
                    out.push(PanelEvent::ParserWarning {
                        run_id: self.run_id.clone(),
                        kind: ParserWarningKind::WeakDebate,
                        position: self.consumed + cursor,
                    });
                }
                let composite = attrs
                    .get("composite")
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or(0.0);
                let must_fix = attrs
                    .get("must_fix")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                out.push(PanelEvent::RoundEnd {
                    run_id: self.run_id.clone(),
                    round,
                    composite,
                    must_fix,
                    decision,
                    reason,
                });
                self.current_round = None;
                self.rounds_closed += 1;
                cursor += block_len;
                continue;
            }

            if slice.starts_with("<SHIP") {
                if !self.in_run || self.rounds_closed == 0 {
                    return Err(CritiqueParseError {
                        reason: DegradedReason::MalformedBlock,
                        position: self.consumed + cursor,
                        message: "<SHIP> xuất hiện khi chưa đóng vòng nào".to_string(),
                    });
                }
                let Some(close_idx) = index_of_outside_cdata(slice, "</SHIP>") else {
                    break;
                };
                let block_len = close_idx + "</SHIP>".len();
                if block_len > self.max_block_bytes {
                    return Err(CritiqueParseError {
                        reason: DegradedReason::OversizeBlock,
                        position: self.consumed + cursor,
                        message: "khối <SHIP> vượt quá giới hạn byte".to_string(),
                    });
                }
                if self.ship_seen {
                    out.push(PanelEvent::ParserWarning {
                        run_id: self.run_id.clone(),
                        kind: ParserWarningKind::DuplicateShip,
                        position: self.consumed + cursor,
                    });
                    cursor += block_len;
                    continue;
                }
                self.ship_seen = true;
                let Some(head_end) = slice.find('>') else {
                    break;
                };
                let attrs = parse_xml_attrs(&slice["<SHIP".len()..head_end]);
                let inner = &slice[head_end + 1..close_idx];
                let (art_attrs, art_body, art_end) =
                    extract_tag_body(inner, "ARTIFACT").ok_or(CritiqueParseError {
                        reason: DegradedReason::MissingArtifact,
                        position: self.consumed + cursor,
                        message: "<SHIP> thiếu khối <ARTIFACT>".to_string(),
                    })?;
                if art_body.trim().is_empty() {
                    return Err(CritiqueParseError {
                        reason: DegradedReason::MissingArtifact,
                        position: self.consumed + cursor,
                        message: "<ARTIFACT> trong <SHIP> bị rỗng".to_string(),
                    });
                }
                let aa = parse_xml_attrs(&art_attrs);
                let ship_round = attrs
                    .get("round")
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(self.rounds_closed);
                self.artifacts.push(ExtractedArtifact {
                    round: ship_round,
                    mime: aa
                        .get("mime")
                        .cloned()
                        .unwrap_or_else(|| "text/html".to_string()),
                    body: art_body,
                });
                let summary = extract_tag_body(&inner[art_end..], "SUMMARY")
                    .map(|(_, s, _)| s)
                    .unwrap_or_default();
                let status = match attrs.get("status").map(String::as_str) {
                    Some("below_threshold") => ShipStatus::BelowThreshold,
                    Some("timed_out") => ShipStatus::TimedOut,
                    Some("interrupted") => ShipStatus::Interrupted,
                    _ => ShipStatus::Shipped,
                };
                let composite = attrs
                    .get("composite")
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or(0.0);
                out.push(PanelEvent::Ship {
                    run_id: self.run_id.clone(),
                    round: ship_round,
                    composite,
                    status,
                    artifact_ref: ArtifactRef {
                        project_id: self.project_id.clone(),
                        artifact_id: self.artifact_id.clone(),
                    },
                    summary,
                });
                cursor += block_len;
                continue;
            }

            if slice.starts_with("</CRITIQUE_RUN>") {
                self.in_run = false;
                cursor += "</CRITIQUE_RUN>".len();
                continue;
            }

            if first == '<' {
                // Có thể là thẻ mở chưa đủ byte qua ranh giới chunk: tạm dừng chờ thêm.
                break;
            }

            if self.in_run {
                return Err(CritiqueParseError {
                    reason: DegradedReason::MalformedBlock,
                    position: self.consumed + cursor,
                    message: format!("ký tự lạ '{first}' bên trong CRITIQUE_RUN"),
                });
            }
            cursor += first.len_utf8();
        }

        self.consumed += cursor;
        self.buf.drain(..cursor);
        Ok(out)
    }
}

/// Tính điểm tổng hợp có trọng số theo `RoleWeights`, tự phân phối lại trọng số cho các vai trò có mặt.
pub fn compute_composite(scores: &BTreeMap<PanelistRole, f64>, weights: RoleWeights) -> f64 {
    let total_weight: f64 = scores.keys().map(|&r| weights.weight_of(r)).sum();
    if total_weight < 1e-9 {
        return 0.0;
    }
    scores
        .iter()
        .map(|(&r, &s)| (weights.weight_of(r) / total_weight) * s)
        .sum()
}

/// Quy tắc hội tụ vòng: chỉ `Ship` khi `composite >= threshold - 1e-9` VÀ `must_fix == 0`.
pub fn decide_round(composite: f64, must_fix: usize, threshold: f64) -> RoundDecision {
    if composite >= threshold - 1e-9 && must_fix == 0 {
        RoundDecision::Ship
    } else {
        RoundDecision::Continue
    }
}

/// Trạng thái tích lũy theo từng vòng trong `BTreeMap<u32, RoundBucket>`.
#[derive(Debug, Clone, PartialEq)]
pub struct RoundBucket {
    /// Số thứ tự vòng (`1..=N`).
    pub round: u32,
    /// Điểm của từng giám khảo đã đóng lượt.
    pub scores: BTreeMap<PanelistRole, f64>,
    /// Danh sách mục tiêu đề kích thước con.
    pub dims: BTreeMap<PanelistRole, Vec<(String, f64)>>,
    /// Các hạng mục bắt buộc sửa trong vòng này.
    pub must_fixes: Vec<String>,
    /// Điểm tổng hợp của vòng.
    pub composite: Option<f64>,
    /// Quyết định cuối vòng.
    pub decision: Option<RoundDecision>,
    /// Lý giải quyết định.
    pub reason: String,
}

impl RoundBucket {
    fn new(round: u32) -> Self {
        Self {
            round,
            scores: BTreeMap::new(),
            dims: BTreeMap::new(),
            must_fixes: Vec::new(),
            composite: None,
            decision: None,
            reason: String::new(),
        }
    }
}

/// Hành động đầu vào của bộ giảm trạng thái Critique Theater thuần hàm.
#[derive(Debug, Clone, PartialEq)]
pub enum CritiqueAction {
    /// Một sự kiện từ luồng parser hoặc điều phối viên.
    Event(PanelEvent),
    /// Đặt lại bộ giảm về pha `Idle` khi chuyển dự án.
    Reset,
}

/// Pha trạng thái của Critique Theater (`shipped`/`degraded`/`interrupted`/`failed` có tính dính).
#[derive(Debug, Clone, PartialEq)]
pub enum CritiquePhase {
    /// Chưa có phiên nào.
    Idle,
    /// Đang chấm điểm ở `active_round`.
    Running {
        run_id: String,
        threshold: f64,
        scale: u32,
        active_round: u32,
        active_panelist: Option<PanelistRole>,
    },
    /// Đã phát hành (pha kết thúc dính).
    Shipped {
        run_id: String,
        round: u32,
        composite: f64,
        status: ShipStatus,
        artifact_ref: ArtifactRef,
        summary: String,
    },
    /// Suy thoái giao thức (pha kết thúc dính).
    Degraded {
        run_id: String,
        reason: DegradedReason,
        adapter: String,
    },
    /// Bị ngắt (pha kết thúc dính).
    Interrupted {
        run_id: String,
        best_round: u32,
        composite: f64,
    },
    /// Thất bại (pha kết thúc dính).
    Failed { run_id: String, cause: FailedCause },
}

/// Trạng thái toàn cục của Critique Theater Reducer.
#[derive(Debug, Clone, PartialEq)]
pub struct CritiqueState {
    /// Pha hiện hành.
    pub phase: CritiquePhase,
    /// Các vòng được đánh chỉ mục tường minh bằng `BTreeMap<u32, RoundBucket>` để cô lập sự kiện trễ.
    pub rounds: BTreeMap<u32, RoundBucket>,
    /// Danh sách cảnh báo parser đã ghi nhận.
    pub warnings: Vec<(ParserWarningKind, usize)>,
}

impl CritiqueState {
    /// Trạng thái khởi tạo rỗng (`Idle`).
    pub fn idle() -> Self {
        Self {
            phase: CritiquePhase::Idle,
            rounds: BTreeMap::new(),
            warnings: Vec::new(),
        }
    }
}

/// Bộ giảm thuần túy `(CritiqueState, CritiqueAction) -> CritiqueState` với `BTreeMap` theo số vòng và pha kết thúc dính.
pub fn reduce_critique(mut state: CritiqueState, action: CritiqueAction) -> CritiqueState {
    let event = match action {
        CritiqueAction::Reset => return CritiqueState::idle(),
        CritiqueAction::Event(ev) => ev,
    };

    if let PanelEvent::RunStarted {
        run_id,
        threshold,
        scale,
        ..
    } = event
    {
        return CritiqueState {
            phase: CritiquePhase::Running {
                run_id,
                threshold,
                scale,
                active_round: 1,
                active_panelist: None,
            },
            rounds: BTreeMap::new(),
            warnings: Vec::new(),
        };
    }

    let current_run_id = match &state.phase {
        CritiquePhase::Idle => return state,
        CritiquePhase::Running { run_id, .. }
        | CritiquePhase::Shipped { run_id, .. }
        | CritiquePhase::Degraded { run_id, .. }
        | CritiquePhase::Interrupted { run_id, .. }
        | CritiquePhase::Failed { run_id, .. } => run_id.clone(),
    };

    if event.run_id() != current_run_id {
        return state;
    }

    // Pha kết thúc có tính dính: từ chối mọi sự kiện biến đổi trạng thái trừ `ParserWarning` thông tin.
    if !matches!(state.phase, CritiquePhase::Running { .. }) {
        if let PanelEvent::ParserWarning { kind, position, .. } = event {
            state.warnings.push((kind, position));
        }
        return state;
    }

    match event {
        PanelEvent::PanelistOpen { round, role, .. } => {
            state
                .rounds
                .entry(round)
                .or_insert_with(|| RoundBucket::new(round))
                .dims
                .entry(role)
                .or_default();
            if let CritiquePhase::Running {
                active_round,
                active_panelist,
                ..
            } = &mut state.phase
            {
                *active_round = (*active_round).max(round);
                *active_panelist = Some(role);
            }
        }
        PanelEvent::PanelistDim {
            round,
            role,
            dim_name,
            dim_score,
            ..
        } => {
            state
                .rounds
                .entry(round)
                .or_insert_with(|| RoundBucket::new(round))
                .dims
                .entry(role)
                .or_default()
                .push((dim_name, dim_score));
        }
        PanelEvent::PanelistMustFix { round, text, .. } => {
            state
                .rounds
                .entry(round)
                .or_insert_with(|| RoundBucket::new(round))
                .must_fixes
                .push(text);
        }
        PanelEvent::PanelistClose {
            round, role, score, ..
        } => {
            state
                .rounds
                .entry(round)
                .or_insert_with(|| RoundBucket::new(round))
                .scores
                .insert(role, score);
            if let CritiquePhase::Running {
                active_panelist, ..
            } = &mut state.phase
            {
                *active_panelist = None;
            }
        }
        PanelEvent::RoundEnd {
            round,
            composite,
            decision,
            reason,
            ..
        } => {
            let bucket = state
                .rounds
                .entry(round)
                .or_insert_with(|| RoundBucket::new(round));
            bucket.composite = Some(composite);
            bucket.decision = Some(decision);
            bucket.reason = reason;
            if let CritiquePhase::Running {
                active_round,
                active_panelist,
                ..
            } = &mut state.phase
            {
                if decision == RoundDecision::Continue {
                    *active_round = (*active_round).max(round + 1);
                }
                *active_panelist = None;
            }
        }
        PanelEvent::Ship {
            run_id,
            round,
            composite,
            status,
            artifact_ref,
            summary,
        } => {
            state.phase = CritiquePhase::Shipped {
                run_id,
                round,
                composite,
                status,
                artifact_ref,
                summary,
            };
        }
        PanelEvent::Degraded {
            run_id,
            reason,
            adapter,
        } => {
            state.phase = CritiquePhase::Degraded {
                run_id,
                reason,
                adapter,
            };
        }
        PanelEvent::Interrupted {
            run_id,
            best_round,
            composite,
        } => {
            state.phase = CritiquePhase::Interrupted {
                run_id,
                best_round,
                composite,
            };
        }
        PanelEvent::Failed { run_id, cause } => {
            state.phase = CritiquePhase::Failed { run_id, cause };
        }
        PanelEvent::ParserWarning { kind, position, .. } => {
            state.warnings.push((kind, position));
        }
        PanelEvent::RunStarted { .. } => {}
    }
    state
}

/// Chọn vòng dự phòng theo `FallbackPolicy` (`ShipBest`, `ShipLast`, `Fail`).
pub fn select_fallback_round(
    rounds: &BTreeMap<u32, RoundBucket>,
    policy: FallbackPolicy,
) -> Option<&RoundBucket> {
    if rounds.is_empty() || policy == FallbackPolicy::Fail {
        return None;
    }
    if policy == FallbackPolicy::ShipLast {
        return rounds.values().next_back();
    }
    let mut best: Option<&RoundBucket> = None;
    for bucket in rounds.values() {
        let cur_score = bucket.composite.unwrap_or(0.0);
        match best {
            None => best = Some(bucket),
            Some(b) => {
                let best_score = b.composite.unwrap_or(0.0);
                if cur_score > best_score + 1e-9
                    || ((cur_score - best_score).abs() < 1e-9 && bucket.round > b.round)
                {
                    best = Some(bucket);
                }
            }
        }
    }
    best
}

/// Bốn pha triển khai tăng dần của Conformance Ratchet (`M0` -> `M1` -> `M2` -> `M3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RolloutPhase {
    /// Chỉ bật tắt thử nghiệm nội bộ.
    M0,
    /// Mở thử nghiệm hẹp.
    M1,
    /// Mở rộng có giám sát.
    M2,
    /// Bật mặc định toàn hệ thống.
    M3,
}

impl RolloutPhase {
    fn next(self) -> Option<Self> {
        match self {
            Self::M0 => Some(Self::M1),
            Self::M1 => Some(Self::M2),
            Self::M2 => Some(Self::M3),
            Self::M3 => None,
        }
    }

    fn prev(self) -> Option<Self> {
        match self {
            Self::M0 => None,
            Self::M1 => Some(Self::M0),
            Self::M2 => Some(Self::M1),
            Self::M3 => Some(Self::M2),
        }
    }
}

/// Số liệu tuân thủ một ngày của một adapter.
#[derive(Debug, Clone, PartialEq)]
pub struct ConformanceDay {
    /// Mã ngày dạng `YYYY-MM-DD` hoặc số ngày thứ tự (`day-01`).
    pub date: String,
    /// Tên adapter.
    pub adapter: String,
    /// Tỷ lệ phiên `shipped` trong ngày (`0.0..=1.0`).
    pub shipped_rate: f64,
    /// Tỷ lệ phiên không phát sinh `parser_warning` (`0.0..=1.0`).
    pub clean_parse_rate: f64,
    /// Tổng số lượt chạy làm mẫu số trọng số.
    pub total_runs: u32,
}

/// Quyết định của bộ đánh giá Ratchet thuần hàm (`promote` / `hold` / `demote`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RatchetDecision {
    /// Giữ nguyên pha hiện tại.
    Hold {
        current: RolloutPhase,
        reason: String,
        passing_days: usize,
        observed_days: usize,
    },
    /// Thăng hạng lên pha tiếp theo.
    Promote {
        from: RolloutPhase,
        to: RolloutPhase,
        evidence_days: usize,
    },
    /// Hạ cấp về pha trước do tụt ngưỡng nghiêm trọng.
    Demote {
        from: RolloutPhase,
        to: RolloutPhase,
        reason: String,
    },
}

/// Đánh giá Conformance Ratchet thuần túy qua cửa sổ trượt `window_dates`.
pub fn evaluate_rollout(
    current: RolloutPhase,
    history: &[ConformanceDay],
    window_dates: &[&str],
    shipped_threshold: f64,
    clean_parse_threshold: f64,
) -> RatchetDecision {
    if window_dates.is_empty() {
        return RatchetDecision::Hold {
            current,
            reason: "cửa sổ đánh giá rỗng".to_string(),
            passing_days: 0,
            observed_days: 0,
        };
    }
    let window_set: BTreeSet<&str> = window_dates.iter().copied().collect();
    let mut by_day: BTreeMap<&str, (u64, f64, f64)> = BTreeMap::new();
    for row in history {
        if !window_set.contains(row.date.as_str()) || row.total_runs == 0 {
            continue;
        }
        let w = f64::from(row.total_runs);
        let entry = by_day.entry(row.date.as_str()).or_insert((0, 0.0, 0.0));
        entry.0 += u64::from(row.total_runs);
        entry.1 += row.shipped_rate.clamp(0.0, 1.0) * w;
        entry.2 += row.clean_parse_rate.clamp(0.0, 1.0) * w;
    }

    let demote_floor = shipped_threshold * 0.5;
    let mut passing_days = 0usize;
    let mut demote_day: Option<String> = None;

    for &day in window_dates {
        let Some(&(runs, ship_sum, clean_sum)) = by_day.get(day) else {
            continue;
        };
        if runs == 0 {
            continue;
        }
        let runs_f = runs as f64;
        let ship_rate = ship_sum / runs_f;
        let clean_rate = clean_sum / runs_f;
        if ship_rate >= shipped_threshold && clean_rate >= clean_parse_threshold {
            passing_days += 1;
        }
        if ship_rate < demote_floor && demote_day.is_none() {
            demote_day = Some(day.to_string());
        }
    }

    let observed_days = by_day.len();
    if let Some(bad_day) = demote_day {
        return match current.prev() {
            Some(prev) => RatchetDecision::Demote {
                from: current,
                to: prev,
                reason: format!(
                    "tỷ lệ shipped tụt dưới sàn {:.0}% ngày {bad_day}",
                    demote_floor * 100.0
                ),
            },
            None => RatchetDecision::Hold {
                current,
                reason: format!("tụt ngưỡng ngày {bad_day} nhưng đã ở pha thấp nhất M0"),
                passing_days,
                observed_days,
            },
        };
    }

    if passing_days >= window_dates.len() {
        return match current.next() {
            Some(next) => RatchetDecision::Promote {
                from: current,
                to: next,
                evidence_days: passing_days,
            },
            None => RatchetDecision::Hold {
                current,
                reason: "đã đạt trần M3".to_string(),
                passing_days,
                observed_days,
            },
        };
    }

    RatchetDecision::Hold {
        current,
        reason: format!(
            "mới đạt {passing_days}/{} ngày đủ chuẩn",
            window_dates.len()
        ),
        passing_days,
        observed_days,
    }
}

// ============================================================================
// BƯỚC 7: ĐẶC TẢ DỮ LIỆU `RuntimeAgentSpec` & PROXY AN TOÀN RETRY `od mcp`
// ============================================================================

/// Định dạng dây truyền (wire transport) thống nhất cho 27 bộ điều hợp CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StreamFormat {
    /// OpenCode / Codex (`run --format json`, sự kiện JSONL).
    OpenCodeJsonEvents,
    /// Pi (`pi --mode rpc`, JSON-RPC qua stdin/stdout).
    PiRpc,
    /// Claude Code (`-p --input-format stream-json --output-format stream-json`).
    ClaudeStreamJson,
    /// Giao thức Agent Client Protocol (`hermes`, `devin`, `kimi`, `kiro`, ...).
    AcpJsonRpc,
    /// Văn bản thuần streaming (`aider`, `antigravity`).
    Plain,
}

/// Kênh nạp prompt vào tiến trình con (tránh giới hạn `ENAMETOOLONG` trên Windows/Linux).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptDelivery {
    /// Truyền toàn bộ prompt qua stdin thuần.
    StdinText,
    /// Truyền từng khung JSONL qua stdin mở liên tục.
    StdinStreamJson,
    /// Truyền qua tham số dòng lệnh ngắn.
    Argv,
    /// Ghi ra tệp tạm rồi truyền đường dẫn.
    TempFile,
}

/// Ngữ cảnh một lượt thực thi chuyển cho `RuntimeAgentSpec::build_args`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RuntimeContext {
    /// Thư mục làm việc hiện hành.
    pub cwd: String,
    /// ID mô hình được chọn (nếu có).
    pub model: Option<String>,
    /// Mức suy luận (ví dụ `high`, `summarized`).
    pub reasoning: Option<String>,
    /// Mã phiên cần nối tiếp (`-s <id>` với OpenCode).
    pub resume_session_id: Option<String>,
}

/// Đặc tả khai báo dữ liệu thuần túy ("Data Spec, Not a Class" — `runtimes/types.ts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeAgentSpec {
    /// Mã định danh bộ điều hợp.
    pub id: &'static str,
    /// Tên hiển thị.
    pub name: &'static str,
    /// Tên tệp thực thi chính.
    pub bin: &'static str,
    /// Tên thay thế dự phòng.
    pub fallback_bins: &'static [&'static str],
    /// Định dạng luồng dữ liệu.
    pub stream_format: StreamFormat,
    /// Kênh nạp prompt.
    pub prompt_delivery: PromptDelivery,
    /// Các cờ cố định đứng đầu.
    pub base_args: &'static [&'static str],
    /// Tên cờ chọn model (nếu hỗ trợ).
    pub model_flag: Option<&'static str>,
    /// Tên cờ chọn mức suy luận.
    pub reasoning_flag: Option<&'static str>,
    /// Tên cờ nối tiếp phiên.
    pub resume_flag: Option<&'static str>,
    /// Tên cờ cấp quyền thư mục làm việc.
    pub cwd_flag: Option<&'static str>,
    /// Có hỗ trợ đính kèm ảnh base64 trong prompt không.
    pub supports_images: bool,
}

impl RuntimeAgentSpec {
    /// Sinh danh sách tham số dòng lệnh thuần túy từ đặc tả dữ liệu + ngữ cảnh lượt chạy.
    pub fn build_args(&self, ctx: &RuntimeContext) -> Vec<String> {
        let mut args: Vec<String> = self.base_args.iter().map(|s| (*s).to_string()).collect();
        if let (Some(flag), cwd) = (self.cwd_flag, ctx.cwd.trim())
            && !cwd.is_empty()
        {
            args.push(flag.to_string());
            args.push(cwd.to_string());
        }
        if let (Some(flag), Some(sid)) = (self.resume_flag, &ctx.resume_session_id)
            && !sid.trim().is_empty()
        {
            args.push(flag.to_string());
            args.push(sid.clone());
        }
        if let (Some(flag), Some(m)) = (self.model_flag, &ctx.model)
            && !m.trim().is_empty()
            && m != "default"
        {
            args.push(flag.to_string());
            args.push(m.clone());
        }
        if let (Some(flag), Some(r)) = (self.reasoning_flag, &ctx.reasoning)
            && !r.trim().is_empty()
            && r != "default"
        {
            args.push(flag.to_string());
            args.push(r.clone());
        }
        args
    }
}

/// Tạo danh mục đăng ký tất định các bộ điều hợp CLI cốt lõi (OpenCode, Pi, Claude, Hermes, Antigravity).
pub fn default_runtime_specs() -> BTreeMap<&'static str, RuntimeAgentSpec> {
    let mut map = BTreeMap::new();
    map.insert(
        "opencode",
        RuntimeAgentSpec {
            id: "opencode",
            name: "OpenCode",
            bin: "opencode-cli",
            fallback_bins: &["opencode"],
            stream_format: StreamFormat::OpenCodeJsonEvents,
            prompt_delivery: PromptDelivery::StdinText,
            base_args: &["run", "--format", "json"],
            model_flag: Some("-m"),
            reasoning_flag: Some("--variant"),
            resume_flag: Some("-s"),
            cwd_flag: Some("--dir"),
            supports_images: false,
        },
    );
    map.insert(
        "pi",
        RuntimeAgentSpec {
            id: "pi",
            name: "Pi",
            bin: "pi",
            fallback_bins: &[],
            stream_format: StreamFormat::PiRpc,
            prompt_delivery: PromptDelivery::StdinStreamJson,
            base_args: &["--mode", "rpc"],
            model_flag: Some("--model"),
            reasoning_flag: Some("--thinking"),
            resume_flag: None,
            cwd_flag: None,
            supports_images: true,
        },
    );
    map.insert(
        "claude",
        RuntimeAgentSpec {
            id: "claude",
            name: "Claude Code",
            bin: "claude",
            fallback_bins: &["openclaude"],
            stream_format: StreamFormat::ClaudeStreamJson,
            prompt_delivery: PromptDelivery::StdinStreamJson,
            base_args: &[
                "-p",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--verbose",
            ],
            model_flag: Some("--model"),
            reasoning_flag: Some("--thinking-display"),
            resume_flag: Some("--resume"),
            cwd_flag: Some("--add-dir"),
            supports_images: true,
        },
    );
    map.insert(
        "hermes",
        RuntimeAgentSpec {
            id: "hermes",
            name: "Hermes ACP",
            bin: "hermes",
            fallback_bins: &[],
            stream_format: StreamFormat::AcpJsonRpc,
            prompt_delivery: PromptDelivery::StdinStreamJson,
            base_args: &["acp", "--stdio"],
            model_flag: Some("--model"),
            reasoning_flag: None,
            resume_flag: None,
            cwd_flag: Some("--cwd"),
            supports_images: false,
        },
    );
    map.insert(
        "antigravity",
        RuntimeAgentSpec {
            id: "antigravity",
            name: "Antigravity CLI",
            bin: "agy",
            fallback_bins: &[],
            stream_format: StreamFormat::Plain,
            prompt_delivery: PromptDelivery::TempFile,
            base_args: &["--print"],
            model_flag: None,
            reasoning_flag: None,
            resume_flag: None,
            cwd_flag: None,
            supports_images: false,
        },
    );
    map
}

/// Sự kiện chuẩn hóa sau khi gom mọi giao thức dây truyền vào một đại số duy nhất.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NormalizedAgentEvent {
    /// Gắn mã phiên mới bắt được từ luồng.
    SessionBound { session_id: String },
    /// Mảnh văn bản trả lời từ mô hình.
    TextDelta { text: String },
    /// Mảnh suy luận nội bộ.
    ThinkingDelta { text: String },
    /// Lời gọi công cụ của tác tử con.
    ToolCall { name: String, target: String },
    /// Kết thúc lượt trả lời.
    TurnDone { stop_reason: String },
}

fn extract_json_str_field(line: &str, key: &str) -> Option<String> {
    let pattern = format!("\"{key}\":\"");
    let start = line.find(&pattern)? + pattern.len();
    let rest = &line[start..];
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(esc) = chars.next() {
                match esc {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => out.push(other),
                }
            }
            continue;
        }
        if ch == '"' {
            return Some(out);
        }
        out.push(ch);
    }
    None
}

/// Chuẩn hóa một dòng sự kiện từ 5 định dạng transport thành `NormalizedAgentEvent` thuần túy.
pub fn normalize_stream_line(
    format: StreamFormat,
    line: &str,
) -> Result<Option<NormalizedAgentEvent>, String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    match format {
        StreamFormat::Plain => Ok(Some(NormalizedAgentEvent::TextDelta {
            text: trimmed.to_string(),
        })),
        StreamFormat::OpenCodeJsonEvents => {
            if let Some(sid) = extract_json_str_field(trimmed, "sessionID") {
                return Ok(Some(NormalizedAgentEvent::SessionBound { session_id: sid }));
            }
            match extract_json_str_field(trimmed, "type").as_deref() {
                Some("text") => Ok(Some(NormalizedAgentEvent::TextDelta {
                    text: extract_json_str_field(trimmed, "content").unwrap_or_default(),
                })),
                Some("tool_use") => Ok(Some(NormalizedAgentEvent::ToolCall {
                    name: extract_json_str_field(trimmed, "tool").unwrap_or_default(),
                    target: extract_json_str_field(trimmed, "path").unwrap_or_default(),
                })),
                Some("step_finish") => Ok(Some(NormalizedAgentEvent::TurnDone {
                    stop_reason: extract_json_str_field(trimmed, "reason")
                        .unwrap_or_else(|| "stop".to_string()),
                })),
                Some(other) => Err(format!("sự kiện OpenCode không hỗ trợ: {other}")),
                None => Err("dòng JSONL OpenCode thiếu trường type".to_string()),
            }
        }
        StreamFormat::PiRpc => match extract_json_str_field(trimmed, "type").as_deref() {
            Some("text_delta") => Ok(Some(NormalizedAgentEvent::TextDelta {
                text: extract_json_str_field(trimmed, "delta").unwrap_or_default(),
            })),
            Some("thinking_delta") => Ok(Some(NormalizedAgentEvent::ThinkingDelta {
                text: extract_json_str_field(trimmed, "delta").unwrap_or_default(),
            })),
            Some("tool_execution_start") => Ok(Some(NormalizedAgentEvent::ToolCall {
                name: extract_json_str_field(trimmed, "toolName").unwrap_or_default(),
                target: extract_json_str_field(trimmed, "path").unwrap_or_default(),
            })),
            Some("agent_end") => Ok(Some(NormalizedAgentEvent::TurnDone {
                stop_reason: "agent_end".to_string(),
            })),
            Some(other) => Err(format!("sự kiện Pi RPC không hỗ trợ: {other}")),
            None => Err("dòng JSON-RPC Pi thiếu type".to_string()),
        },
        StreamFormat::ClaudeStreamJson => {
            match extract_json_str_field(trimmed, "type").as_deref() {
                Some("assistant_text") => Ok(Some(NormalizedAgentEvent::TextDelta {
                    text: extract_json_str_field(trimmed, "text").unwrap_or_default(),
                })),
                Some("thinking") => Ok(Some(NormalizedAgentEvent::ThinkingDelta {
                    text: extract_json_str_field(trimmed, "thinking").unwrap_or_default(),
                })),
                Some("tool_use") => Ok(Some(NormalizedAgentEvent::ToolCall {
                    name: extract_json_str_field(trimmed, "name").unwrap_or_default(),
                    target: extract_json_str_field(trimmed, "input").unwrap_or_default(),
                })),
                Some("result") => Ok(Some(NormalizedAgentEvent::TurnDone {
                    stop_reason: extract_json_str_field(trimmed, "subtype")
                        .unwrap_or_else(|| "success".to_string()),
                })),
                Some(other) => Err(format!("sự kiện Claude stream không hỗ trợ: {other}")),
                None => Err("dòng Claude stream-json thiếu type".to_string()),
            }
        }
        StreamFormat::AcpJsonRpc => match extract_json_str_field(trimmed, "method").as_deref() {
            Some("session/update") => Ok(Some(NormalizedAgentEvent::TextDelta {
                text: extract_json_str_field(trimmed, "text").unwrap_or_default(),
            })),
            Some("session/finished") => Ok(Some(NormalizedAgentEvent::TurnDone {
                stop_reason: "end_turn".to_string(),
            })),
            Some(other) => Err(format!("phương thức ACP không hỗ trợ: {other}")),
            None => Err("khung ACP thiếu method".to_string()),
        },
    }
}

/// Phân loại tính lũy đẳng của công cụ `od mcp` (`SAFE_MCP_DAEMON_RETRY_CALLS` trong `mcp.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpToolMutability {
    /// Chỉ đọc — an toàn để thử lại tự động khi daemon vừa khởi động lại.
    SafeRead,
    /// Có tác dụng phụ thay đổi trạng thái — CẤM phát lại tự động khi mất kết nối giữa chừng.
    MutatingWrite,
}

/// Tập các công cụ tiêu biểu của máy chủ stdio `od mcp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum McpToolName {
    GetActiveContext,
    GetArtifact,
    GetFile,
    GetProject,
    GetRun,
    ListAgents,
    ListFiles,
    ListProjects,
    ListSkills,
    SearchFiles,
    CreateProject,
    DeleteProject,
    WriteFile,
    DeleteFile,
    CreateArtifact,
    StartRun,
    CancelRun,
}

impl McpToolName {
    /// Tên chuỗi giao thức MCP.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GetActiveContext => "get_active_context",
            Self::GetArtifact => "get_artifact",
            Self::GetFile => "get_file",
            Self::GetProject => "get_project",
            Self::GetRun => "get_run",
            Self::ListAgents => "list_agents",
            Self::ListFiles => "list_files",
            Self::ListProjects => "list_projects",
            Self::ListSkills => "list_skills",
            Self::SearchFiles => "search_files",
            Self::CreateProject => "create_project",
            Self::DeleteProject => "delete_project",
            Self::WriteFile => "write_file",
            Self::DeleteFile => "delete_file",
            Self::CreateArtifact => "create_artifact",
            Self::StartRun => "start_run",
            Self::CancelRun => "cancel_run",
        }
    }

    /// Trả về phân loại tính lũy đẳng đọc/ghi để quyết định chính sách retry ở proxy.
    pub const fn mutability(self) -> McpToolMutability {
        match self {
            Self::GetActiveContext
            | Self::GetArtifact
            | Self::GetFile
            | Self::GetProject
            | Self::GetRun
            | Self::ListAgents
            | Self::ListFiles
            | Self::ListProjects
            | Self::ListSkills
            | Self::SearchFiles => McpToolMutability::SafeRead,
            Self::CreateProject
            | Self::DeleteProject
            | Self::WriteFile
            | Self::DeleteFile
            | Self::CreateArtifact
            | Self::StartRun
            | Self::CancelRun => McpToolMutability::MutatingWrite,
        }
    }
}

/// Kết quả thành công từ daemon cục bộ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpCallSuccess {
    /// URL daemon đã phục vụ yêu cầu.
    pub served_by_url: String,
    /// Nội dung phản hồi JSON/text.
    pub body: String,
}

/// Lỗi tầng vận chuyển khi proxy gọi tới daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DaemonTransportError {
    /// Không kết nối được tới cổng daemon hiện hành (daemon sập hoặc đang đổi cổng).
    Unreachable { url: String },
    /// Lỗi nghiệp vụ rõ ràng (4xx/400) — không phải lỗi rớt kết nối.
    Rejected { code: u16, message: String },
}

/// Vỏ mệnh lệnh mỏng cho lớp truyền tải proxy `od mcp`.
pub trait DaemonTransport {
    /// URL daemon hiện đang giữ.
    fn current_url(&self) -> &str;
    /// Làm mới URL phát hiện dịch vụ daemon sau khi khởi động lại.
    fn refresh_url(&mut self) -> Result<String, DaemonTransportError>;
    /// Thực thi một lời gọi công cụ lên `base_url`.
    fn invoke(
        &mut self,
        base_url: &str,
        tool: McpToolName,
        payload: &str,
    ) -> Result<McpCallSuccess, DaemonTransportError>;
}

/// Kết quả cuối cùng trả về cho khách MCP sau khi qua cổng phân tách Đọc/Ghi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpCallOutcome {
    /// Thành công (có đánh dấu đã retry nếu là SafeRead sau restart).
    Succeeded {
        retried: bool,
        success: McpCallSuccess,
    },
    /// Lỗi ghi mơ hồ: daemon đã restart giữa chừng lúc đang thực thi thao tác ghi, proxy KHÔNG phát lại.
    AmbiguousWrite {
        tool: McpToolName,
        first_url: String,
        recovered_url: String,
        message: String,
    },
    /// Daemon vẫn không thể kết nối sau khi làm mới URL.
    Unreachable { url: String },
    /// Daemon từ chối hợp lệ.
    Rejected { code: u16, message: String },
}

/// Bộ điều phối proxy `od mcp` giữ bất biến an toàn ghi không phát lại (`createMcpDaemonTarget`).
pub struct McpDaemonProxy;

impl McpDaemonProxy {
    /// Gọi công cụ MCP: tự retry khi `SafeRead` gặp daemon restart, nhưng từ chối phát lại khi `MutatingWrite`.
    pub fn call_tool(
        transport: &mut dyn DaemonTransport,
        tool: McpToolName,
        payload: &str,
    ) -> McpCallOutcome {
        let first_url = transport.current_url().to_string();
        match transport.invoke(&first_url, tool, payload) {
            Ok(success) => McpCallOutcome::Succeeded {
                retried: false,
                success,
            },
            Err(DaemonTransportError::Rejected { code, message }) => {
                McpCallOutcome::Rejected { code, message }
            }
            Err(DaemonTransportError::Unreachable { .. }) => {
                let Ok(recovered_url) = transport.refresh_url() else {
                    return McpCallOutcome::Unreachable { url: first_url };
                };
                if tool.mutability() == McpToolMutability::MutatingWrite {
                    if recovered_url == first_url {
                        return McpCallOutcome::Unreachable { url: first_url };
                    }
                    return McpCallOutcome::AmbiguousWrite {
                        tool,
                        first_url,
                        recovered_url,
                        message: format!(
                            "OpenDesign daemon đã khởi động lại trong lúc thực thi \"{}\"; thao tác ghi không được phát lại để tránh tạo trùng trạng thái",
                            tool.as_str()
                        ),
                    };
                }
                match transport.invoke(&recovered_url, tool, payload) {
                    Ok(success) => McpCallOutcome::Succeeded {
                        retried: true,
                        success,
                    },
                    Err(DaemonTransportError::Unreachable { url }) => {
                        McpCallOutcome::Unreachable { url }
                    }
                    Err(DaemonTransportError::Rejected { code, message }) => {
                        McpCallOutcome::Rejected { code, message }
                    }
                }
            }
        }
    }
}

/// Mô phỏng daemon trong bộ nhớ có thể giả lập kịch bản restart ở lần gọi đầu tiên.
#[derive(Debug, Clone)]
pub struct MockDaemonTransport {
    current_url: String,
    restarted_url: String,
    drop_next_invoke: bool,
    /// Số lần `invoke` thực sự đã chạm tới daemon (kể cả lần rơi kết nối sau commit).
    pub invocations: usize,
    /// Nhật ký các thao tác ghi đã lưu vào mô phỏng.
    pub committed_writes: Vec<String>,
}

impl MockDaemonTransport {
    /// Tạo mock daemon đang lắng nghe tại `initial_url`, sẵn sàng nhảy sang `restarted_url` khi sập.
    pub fn new(initial_url: &str, restarted_url: &str, drop_first_call: bool) -> Self {
        Self {
            current_url: initial_url.to_string(),
            restarted_url: restarted_url.to_string(),
            drop_next_invoke: drop_first_call,
            invocations: 0,
            committed_writes: Vec::new(),
        }
    }
}

impl DaemonTransport for MockDaemonTransport {
    fn current_url(&self) -> &str {
        &self.current_url
    }

    fn refresh_url(&mut self) -> Result<String, DaemonTransportError> {
        self.current_url = self.restarted_url.clone();
        Ok(self.current_url.clone())
    }

    fn invoke(
        &mut self,
        base_url: &str,
        tool: McpToolName,
        payload: &str,
    ) -> Result<McpCallSuccess, DaemonTransportError> {
        self.invocations += 1;
        if self.drop_next_invoke {
            self.drop_next_invoke = false;
            // Giả lập trường hợp thao tác ghi có thể đã kịp commit trước khi cổng cũ đóng.
            if tool.mutability() == McpToolMutability::MutatingWrite {
                self.committed_writes
                    .push(format!("{}:{payload}", tool.as_str()));
            }
            return Err(DaemonTransportError::Unreachable {
                url: base_url.to_string(),
            });
        }
        if tool.mutability() == McpToolMutability::MutatingWrite {
            self.committed_writes
                .push(format!("{}:{payload}", tool.as_str()));
        }
        Ok(McpCallSuccess {
            served_by_url: base_url.to_string(),
            body: format!("{{\"tool\":\"{}\",\"ok\":true}}", tool.as_str()),
        })
    }
}

// ============================================================================
// HÀM DEMO TẤT ĐỊNH END-TO-END (`main`)
// ============================================================================

/// Dựng cây cảnh hero OpenDesign chuẩn để minh họa và kiểm thử tất định.
pub fn sample_landing_scene() -> Rc<DesignNode> {
    let heading = Rc::new(DesignNode::Text {
        id: "hero-title".to_string(),
        name: "Hero Title".to_string(),
        tag: "h1".to_string(),
        characters: "Design systems that compile".to_string(),
        style: NodeStyle {
            color: Some("var(--fg)".to_string()),
            font_family: Some("var(--font-display)".to_string()),
            font_size: 38.0,
            line_height: 44.0,
            ..NodeStyle::default()
        },
    });
    let eyebrow = Rc::new(DesignNode::Text {
        id: "hero-eyebrow".to_string(),
        name: "Eyebrow".to_string(),
        tag: "p".to_string(),
        characters: "LOCAL-FIRST WORKSPACE".to_string(),
        style: NodeStyle {
            color: Some("var(--fg)".to_string()),
            font_size: 12.0,
            line_height: 18.0,
            text_uppercase: true,
            letter_spacing_em: 0.08,
            ..NodeStyle::default()
        },
    });
    let cta = Rc::new(DesignNode::Text {
        id: "hero-cta".to_string(),
        name: "Primary CTA".to_string(),
        tag: "a".to_string(),
        characters: "Open workspace".to_string(),
        style: NodeStyle {
            background: Some("var(--accent)".to_string()),
            color: Some("var(--accent-on)".to_string()),
            border_radius: 8.0,
            font_size: 18.0,
            line_height: 26.0,
            href: Some("https://open-design.example/start".to_string()),
            ..NodeStyle::default()
        },
    });
    let preview_rect = Rc::new(DesignNode::Rectangle {
        id: "hero-preview".to_string(),
        name: "Canvas Preview".to_string(),
        width: 320.0,
        height: 180.0,
        image_src: None,
        image_alt: Some("Khung xem trước hệ thống token".to_string()),
        style: NodeStyle {
            background: Some("var(--surface)".to_string()),
            border_color: Some("var(--border)".to_string()),
            border_width: 1.0,
            border_radius: 12.0,
            ..NodeStyle::default()
        },
    });
    let actions_row = Rc::new(DesignNode::Frame {
        id: "hero-actions".to_string(),
        name: "Actions Row".to_string(),
        tag: "div".to_string(),
        layout: AutoLayout {
            direction: FlexDirection::Row,
            gap: 16.0,
            padding: Edges::all(0.0),
            align: AlignItems::Center,
            ..AutoLayout::default()
        },
        style: NodeStyle::default(),
        children: vec![cta, preview_rect],
    });
    Rc::new(DesignNode::Frame {
        id: "hero-root".to_string(),
        name: "Hero Section".to_string(),
        tag: "main".to_string(),
        layout: AutoLayout {
            direction: FlexDirection::Column,
            gap: 20.0,
            padding: Edges::all(32.0),
            align: AlignItems::Start,
            fixed_width: Some(960.0),
            ..AutoLayout::default()
        },
        style: NodeStyle {
            background: Some("var(--bg)".to_string()),
            ..NodeStyle::default()
        },
        children: vec![eyebrow, heading, actions_row],
    })
}

fn main() {
    println!("OpenDesign Rust 2024 — chạy tất định 7 bước từ số không");

    // Bước 1: TOKEN_SCHEMA 4 tầng + Ant HSV 10-step palette + Compact/Dark
    let seed = SeedToken::default_light("default");
    let derived_light = derive_tokens(&seed, ThemeAlgorithm::Default).expect("light tokens");
    let derived_dark = derive_tokens(&seed, ThemeAlgorithm::Dark).expect("dark tokens");
    let derived_compact = derive_tokens(&seed, ThemeAlgorithm::Compact).expect("compact tokens");
    let token_set = TokenSet::from_derived(&seed, &derived_light);
    let allowlist = BrandExtensionAllowlist::opendesign_defaults();
    let val_report = token_set.validate(&allowlist, None);
    println!(
        "Step 1 tokens: schema={} palette5={} dark5={} compact_ch={} valid={}",
        TOKEN_SCHEMA.len(),
        derived_light.primary_palette[5],
        derived_dark.primary_palette[5],
        derived_compact.control_height,
        val_report.ok
    );

    // Bước 2: Scene Graph + Auto-Layout 2 lượt + WCAG/Craft lint
    let scene = sample_landing_scene();
    let layout = solve_layout(&scene, 0.0, 0.0);
    let lifted = lift_tokens(&scene);
    let craft_issues = lint_craft_and_wcag(&scene, &token_set);
    let cta_rect = find_layout_rect(&layout, "hero-cta").expect("cta rect");
    let preview_rect = find_layout_rect(&layout, "hero-preview").expect("preview rect");
    println!(
        "Step 2 scene+layout: root_w={:.0} root_h={:.0} lifted_colors={} craft_issues={}",
        layout.abs_rect.width,
        layout.abs_rect.height,
        lifted.colors.len(),
        craft_issues.len()
    );

    // Bước 3: Huet Zipper + 9-variant EditPatch + History Undo/Redo + Guides
    let doc0 = DesignDoc::new(Rc::clone(&scene), &token_set);
    let doc1 = apply_patch(
        &doc0,
        &EditPatch::SetText {
            id: "path-1".to_string(),
            value: "Algebraic design tokens".to_string(),
        },
    )
    .expect("patch text");
    let hist = History::new(doc0.clone())
        .commit(doc1.clone(), "Sửa tiêu đề hero", "set-text")
        .undo()
        .expect("undo ok");
    let guides = compute_alignment_guides(cta_rect, &[preview_rect], 2.0);
    let measures = compute_spacing_measurements(cta_rect, Some(layout.abs_rect), &[preview_rect]);
    println!(
        "Step 3 zipper+history: undo_restored={} can_redo={} guides={} measures={}",
        hist.present() == &doc0,
        hist.can_redo(),
        guides.len(),
        measures.len()
    );

    // Bước 4: Codegen + SafeRelPath + ArtifactManifest + DeliverableSyntax
    let html = emit_semantic_html(&doc1);
    let manifest = ArtifactManifest {
        version: 1,
        title: "OpenDesign Launch Deck".to_string(),
        kind: ArtifactKind::Html,
        renderer: ArtifactRenderer::Html,
        entry: SafeRelPath::parse("index.html").expect("safe path"),
        supporting_files: vec![SafeRelPath::parse("tokens.css").expect("safe css")],
        exports: [ArtifactExport::Html, ArtifactExport::Pdf]
            .into_iter()
            .collect(),
        design_system_id: Some("default".to_string()),
        source_skill_id: Some("landing-page".to_string()),
        lifecycle: ArtifactLifecycle::Normal,
    };
    manifest.validate().expect("manifest valid");
    let mut files = BTreeMap::new();
    files.insert("index.html".to_string(), html);
    let syntax_report = check_deliverable_syntax(&files, DeliverableLimits::default());
    println!(
        "Step 4 codegen+guard: files_checked={} syntax_ok={}",
        syntax_report.files_checked, syntax_report.ok
    );

    // Bước 5: 8-layer Monoidal PromptComposer + Deck protocol contract
    let ds_pkg = DesignSystemPkg {
        usage_md: "Use semantic tokens only.".to_string(),
        design_md: "Editorial contrast and crisp hierarchy.".to_string(),
        import_guidance: None,
        tokens_css: token_set.emit_tokens_css(),
        components_manifest: "{\"cards\":1}".to_string(),
        rich_files: vec!["examples/hero.html".to_string()],
    };
    let deck_skill = SkillPackage {
        id: "deck-v1".to_string(),
        name: "magazine-deck".to_string(),
        mode: SkillMode::Deck,
        body: "Build 1920x1080 slides.".to_string(),
        files: [(
            "templates/slide.html".to_string(),
            "<section class=\"slide\"></section>".to_string(),
        )]
        .into_iter()
        .collect(),
    };
    let p_legacy = compose_system_prompt(
        StrategyPath::LegacySlim,
        &ds_pkg,
        &["No #6366f1 indigo".to_string()],
        &deck_skill,
        "/workspace/demo",
    )
    .expect("legacy prompt");
    let p_next = compose_system_prompt(
        StrategyPath::OdNextStrategy,
        &ds_pkg,
        &["No #6366f1 indigo".to_string()],
        &deck_skill,
        "/workspace/demo",
    )
    .expect("od-next prompt");
    println!(
        "Step 5 prompt+contracts: legacy_deck_v1={} od_next_deck_v1={} staged_files={}",
        p_legacy.prompt_text.contains("data-od-deck-protocol=\"1\""),
        p_next.prompt_text.contains("data-od-deck-protocol=\"1\""),
        p_next.staged_copies.len()
    );

    // Bước 6: Critique Theater Streaming Parser + Reducer + Ratchet
    let stream = "<CRITIQUE_RUN version=\"1\" maxRounds=\"3\" threshold=\"8.0\" scale=\"10\">\
        <ROUND n=\"1\">\
        <PANELIST role=\"designer\" score=\"8.4\"><ARTIFACT mime=\"text/html\"><![CDATA[<div>v1</div>]]></ARTIFACT></PANELIST>\
        <PANELIST role=\"critic\" score=\"8.5\"><DIM name=\"clarity\" score=\"8.5\">Sharp hierarchy</DIM></PANELIST>\
        <PANELIST role=\"brand\" score=\"8.0\"></PANELIST>\
        <PANELIST role=\"a11y\" score=\"9.0\"></PANELIST>\
        <PANELIST role=\"copy\" score=\"8.0\"></PANELIST>\
        <ROUND_END n=\"1\" composite=\"8.4\" must_fix=\"0\" decision=\"ship\"><REASON>Đạt ngưỡng ngay vòng 1</REASON></ROUND_END>\
        </ROUND>\
        <SHIP round=\"1\" composite=\"8.4\" status=\"shipped\"><ARTIFACT mime=\"text/html\"><![CDATA[<div>final</div>]]></ARTIFACT><SUMMARY>Sẵn sàng phát hành</SUMMARY></SHIP>\
        </CRITIQUE_RUN>";
    let mut parser = CritiqueStreamParser::new("run-1", "proj-1", "art-1", 65_536);
    let mut events = parser.feed_chunk(&stream[..80]).expect("chunk 1");
    events.extend(parser.feed_chunk(&stream[80..]).expect("chunk 2"));
    events.extend(parser.finish().expect("finish"));
    let final_state = events.into_iter().fold(CritiqueState::idle(), |st, ev| {
        reduce_critique(st, CritiqueAction::Event(ev))
    });
    let shipped_ok = matches!(final_state.phase, CritiquePhase::Shipped { .. });
    let ratchet = evaluate_rollout(
        RolloutPhase::M1,
        &[
            ConformanceDay {
                date: "2026-12-05".to_string(),
                adapter: "opencode".to_string(),
                shipped_rate: 0.95,
                clean_parse_rate: 0.98,
                total_runs: 20,
            },
            ConformanceDay {
                date: "2026-12-06".to_string(),
                adapter: "opencode".to_string(),
                shipped_rate: 0.92,
                clean_parse_rate: 1.0,
                total_runs: 25,
            },
        ],
        &["2026-12-05", "2026-12-06"],
        0.90,
        0.95,
    );
    println!(
        "Step 6 critique+ratchet: shipped={shipped_ok} artifacts={} ratchet_promote={}",
        parser.extracted_artifacts().len(),
        matches!(
            ratchet,
            RatchetDecision::Promote {
                to: RolloutPhase::M2,
                ..
            }
        )
    );

    // Bước 7: RuntimeAgentSpec Registry + Stream Normalizer + Safe-Retry od mcp
    let specs = default_runtime_specs();
    let pi_args = specs["pi"].build_args(&RuntimeContext {
        cwd: "/repo".to_string(),
        model: Some("anthropic/claude-sonnet-4-5".to_string()),
        reasoning: Some("high".to_string()),
        resume_session_id: None,
    });
    let mut read_transport =
        MockDaemonTransport::new("http://127.0.0.1:4100", "http://127.0.0.1:4101", true);
    let read_res = McpDaemonProxy::call_tool(&mut read_transport, McpToolName::GetProject, "{}");
    let mut write_transport =
        MockDaemonTransport::new("http://127.0.0.1:4100", "http://127.0.0.1:4101", true);
    let write_res = McpDaemonProxy::call_tool(
        &mut write_transport,
        McpToolName::CreateProject,
        "{\"name\":\"demo\"}",
    );
    println!(
        "Step 7 adapters+mcp: specs={} pi_args={:?} read_retried={} write_ambiguous={}",
        specs.len(),
        pi_args,
        matches!(read_res, McpCallOutcome::Succeeded { retried: true, .. }),
        matches!(write_res, McpCallOutcome::AmbiguousWrite { .. })
    );
}

// ============================================================================
// BỘ KIỂM THỬ ĐƠN VỊ (46 UNIT TESTS — TOÀN PHẦN & TẤT ĐỊNH)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_hsv_palette_deterministic_10_steps() {
        let p1 = generate_palette("#1677FF", ThemeAlgorithm::Default, None).unwrap();
        let p2 = generate_palette("#1677ff", ThemeAlgorithm::Default, None).unwrap();
        assert_eq!(p1, p2);
        assert_eq!(p1.len(), 10);
        assert_eq!(
            p1,
            [
                "#e6f4ff", "#bae0ff", "#91caff", "#69b1ff", "#4096ff", "#1677ff", "#0958d9",
                "#003eb3", "#002c8c", "#001d66",
            ]
        );
        // Sáng dần về phía chỉ số 0, tối dần về phía chỉ số 9.
        let lum0 = Rgb::from_hex(&p1[0]).unwrap().quick_luminance();
        let lum5 = Rgb::from_hex(&p1[5]).unwrap().quick_luminance();
        let lum9 = Rgb::from_hex(&p1[9]).unwrap().quick_luminance();
        assert!(lum0 > lum5 && lum5 > lum9);
    }

    #[test]
    fn test_02_dark_palette_blends_onto_dark_bg() {
        let light = generate_palette("#1677ff", ThemeAlgorithm::Default, None).unwrap();
        let dark = generate_palette("#1677ff", ThemeAlgorithm::Dark, Some("#141414")).unwrap();
        assert_ne!(light, dark);
        assert_eq!(
            dark,
            [
                "#121e32", "#152d4f", "#213b5b", "#284f7e", "#3169ad", "#3983dc", "#61a1e8",
                "#8bc1f3", "#b5daf8", "#e2f0fa",
            ]
        );
    }

    #[test]
    fn test_03_compact_algorithm_preserves_colors_tightens_spacing() {
        let seed = SeedToken::default_light("default");
        let d_def = derive_tokens(&seed, ThemeAlgorithm::Default).unwrap();
        let d_cmp = derive_tokens(&seed, ThemeAlgorithm::Compact).unwrap();
        assert_eq!(d_def.primary, d_cmp.primary);
        assert_eq!(d_def.spacing_scale, [4, 8, 12, 16, 20, 24, 32, 48]);
        assert_eq!(d_cmp.spacing_scale, [4, 8, 8, 12, 16, 16, 24, 32]);
        assert_eq!(d_cmp.control_height, 28);
    }

    #[test]
    fn test_04_dark_first_seed_detection() {
        let light = SeedToken::default_light("default");
        let dark = SeedToken::dark_first("kami", "#0ea5e9");
        assert_eq!(
            default_theme_algorithm(&light).unwrap(),
            ThemeAlgorithm::Default
        );
        assert_eq!(
            default_theme_algorithm(&dark).unwrap(),
            ThemeAlgorithm::Dark
        );
    }

    #[test]
    fn test_05_token_schema_completeness_and_emitters() {
        let seed = SeedToken::default_light("default");
        let derived = derive_tokens(&seed, ThemeAlgorithm::Default).unwrap();
        let set = TokenSet::from_derived(&seed, &derived);
        let allowlist = BrandExtensionAllowlist::opendesign_defaults();
        let report = set.validate(&allowlist, None);
        assert!(report.ok, "errors: {:?}", report.errors);
        let css = set.emit_tokens_css();
        let json = set.emit_tokens_json();
        let tw = set.emit_tailwind_v4_css();
        assert!(css.contains(":root {") && css.contains("--accent:"));
        assert!(json.contains("\"brand\": \"default\""));
        assert!(tw.contains("@theme {") && tw.contains("--color-accent: var(--accent);"));
    }

    #[test]
    fn test_06_token_validator_catches_undeclared_var_ref() {
        let seed = SeedToken::default_light("default");
        let derived = derive_tokens(&seed, ThemeAlgorithm::Default).unwrap();
        let mut set = TokenSet::from_derived(&seed, &derived);
        set.bindings.get_mut("--border-soft").unwrap().value = "var(--missing-var)".to_string();
        let report = set.validate(&BrandExtensionAllowlist::opendesign_defaults(), None);
        assert!(!report.ok);
        assert!(report.errors.iter().any(|e| e.contains("--missing-var")));
    }

    #[test]
    fn test_07_token_validator_catches_var_reference_cycle() {
        let seed = SeedToken::default_light("default");
        let derived = derive_tokens(&seed, ThemeAlgorithm::Default).unwrap();
        let mut set = TokenSet::from_derived(&seed, &derived);
        set.bindings.get_mut("--fg-2").unwrap().value = "var(--meta)".to_string();
        set.bindings.get_mut("--meta").unwrap().value = "var(--fg-2)".to_string();
        let report = set.validate(&BrandExtensionAllowlist::opendesign_defaults(), None);
        assert!(!report.ok);
        assert!(report.errors.iter().any(|e| e.contains("chu trình")));
    }

    #[test]
    fn test_08_token_validator_enforces_c_extension_allowlist_and_accent_budget() {
        let seed = SeedToken::default_light("default");
        let derived = derive_tokens(&seed, ThemeAlgorithm::Default).unwrap();
        let mut set = TokenSet::from_derived(&seed, &derived);
        let allowlist = BrandExtensionAllowlist::opendesign_defaults();
        set.bindings.insert(
            "--rogue-token".to_string(),
            TokenBinding {
                name: "--rogue-token".to_string(),
                layer: TokenLayer::CExtension,
                value: "#123456".to_string(),
                confidence: TokenConfidence::High,
                reason: "unauthorized".to_string(),
            },
        );
        let html = "<div style=\"color:var(--accent);background:var(--accent);border-color:var(--accent)\"></div>";
        let report = set.validate(&allowlist, Some(html));
        assert!(!report.ok);
        assert_eq!(report.accent_usage_count, 3);
        assert_eq!(report.warnings.len(), 1);
    }

    #[test]
    fn test_09_build_contract_heuristic_binding_and_grade() {
        let sources = vec![
            SourceToken {
                name: "--background".to_string(),
                value: "#f8fafc".to_string(),
                source: "site.css".to_string(),
            },
            SourceToken {
                name: "--surface".to_string(),
                value: "#ffffff".to_string(),
                source: "site.css".to_string(),
            },
            SourceToken {
                name: "--foreground".to_string(),
                value: "#0f172a".to_string(),
                source: "site.css".to_string(),
            },
            SourceToken {
                name: "--brand-primary".to_string(),
                value: "#0f766e".to_string(),
                source: "site.css".to_string(),
            },
            SourceToken {
                name: "--space-20".to_string(),
                value: "80px".to_string(),
                source: "site.css".to_string(),
            },
        ];
        let allowlist = BrandExtensionAllowlist::opendesign_defaults();
        let (set, grade, score) = TokenSet::build_contract("default", &sources, &allowlist);
        assert_eq!(set.bindings["--accent"].value, "#0f766e");
        assert_eq!(set.bindings["--space-20"].layer, TokenLayer::CExtension);
        assert!(score > 0);
        assert_ne!(grade, ContractGrade::Excellent);
    }

    #[test]
    fn test_10_autolayout_two_pass_and_abs_rel_roundtrip() {
        let scene = sample_landing_scene();
        let layout = solve_layout(&scene, 100.0, 50.0);
        assert_eq!(layout.abs_rect.x, 100.0);
        assert_eq!(layout.abs_rect.y, 50.0);
        let child = &layout.children[0];
        let back_to_abs = relative_to_abs(layout.abs_rect, child.rel_rect);
        assert!((back_to_abs.x - child.abs_rect.x).abs() < 1e-9);
        assert!((back_to_abs.y - child.abs_rect.y).abs() < 1e-9);
        let back_to_rel = abs_to_relative(layout.abs_rect, back_to_abs);
        assert!((back_to_rel.x - child.rel_rect.x).abs() < 1e-9);
        assert!((back_to_rel.y - child.rel_rect.y).abs() < 1e-9);
    }

    #[test]
    fn test_11_figma_ir_json_and_lift_tokens() {
        let scene = sample_landing_scene();
        let layout = solve_layout(&scene, 0.0, 0.0);
        let ir = emit_figma_ir_json(&scene, &layout, "https://open-design.example", "Demo");
        assert!(ir.contains("\"version\":1") && ir.contains("\"type\":\"FRAME\""));
        assert!(ir.contains("\"type\":\"TEXT\"") && ir.contains("\"type\":\"RECTANGLE\""));
        let lifted = lift_tokens(&scene);
        assert!(lifted.colors.contains("var(--accent)"));
        assert!(lifted.radii_px.contains(&8));
        assert!(lifted.radii_px.contains(&12));
    }

    #[test]
    fn test_12_wcag_contrast_and_anti_ai_slop_lint() {
        let seed = SeedToken::default_light("default");
        let derived = derive_tokens(&seed, ThemeAlgorithm::Default).unwrap();
        let token_set = TokenSet::from_derived(&seed, &derived);
        let clean = sample_landing_scene();
        let clean_issues = lint_craft_and_wcag(&clean, &token_set);
        assert!(
            clean_issues.is_empty(),
            "unexpected craft issues: {clean_issues:?}"
        );

        let bad_tree = Rc::new(DesignNode::Frame {
            id: "bad-root".to_string(),
            name: "Bad".to_string(),
            tag: "main".to_string(),
            layout: AutoLayout::default(),
            style: NodeStyle {
                background: Some("#ffffff".to_string()),
                ..NodeStyle::default()
            },
            children: vec![Rc::new(DesignNode::Text {
                id: "bad-txt".to_string(),
                name: "Bad Text".to_string(),
                tag: "p".to_string(),
                characters: "✨ Lorem ipsum dolor".to_string(),
                style: NodeStyle {
                    color: Some("#6366f1".to_string()),
                    font_size: 12.0,
                    text_uppercase: true,
                    letter_spacing_em: 0.01,
                    ..NodeStyle::default()
                },
            })],
        });
        let issues = lint_craft_and_wcag(&bad_tree, &token_set);
        assert!(issues.iter().any(|i| i.code == "ANTI_SLOP_INDIGO"));
        assert!(issues.iter().any(|i| i.code == "ANTI_SLOP_FILLER"));
        assert!(issues.iter().any(|i| i.code == "ANTI_SLOP_EMOJI_ICON"));
        assert!(issues.iter().any(|i| i.code == "CRAFT_UPPERCASE_TRACKING"));
    }

    #[test]
    fn test_13_wcag_low_contrast_detected() {
        let seed = SeedToken::default_light("default");
        let derived = derive_tokens(&seed, ThemeAlgorithm::Default).unwrap();
        let token_set = TokenSet::from_derived(&seed, &derived);
        let low = Rc::new(DesignNode::Frame {
            id: "r".to_string(),
            name: "R".to_string(),
            tag: "div".to_string(),
            layout: AutoLayout::default(),
            style: NodeStyle {
                background: Some("#ffffff".to_string()),
                ..NodeStyle::default()
            },
            children: vec![Rc::new(DesignNode::Text {
                id: "t".to_string(),
                name: "T".to_string(),
                tag: "p".to_string(),
                characters: "Faint grey text".to_string(),
                style: NodeStyle {
                    color: Some("#cccccc".to_string()),
                    font_size: 14.0,
                    ..NodeStyle::default()
                },
            })],
        });
        let issues = lint_craft_and_wcag(&low, &token_set);
        assert!(issues.iter().any(|i| i.code == "WCAG_AA_CONTRAST"));
    }

    #[test]
    fn test_14_zipper_focus_to_root_roundtrip_law() {
        let scene = sample_landing_scene();
        for path in ["root", "path-0", "path-1", "path-2", "path-2-0", "path-2-1"] {
            let z = NodeZipper::focus_path(Rc::clone(&scene), path).unwrap();
            assert_eq!(z.dom_path(), path);
            assert_eq!(z.to_root(), scene);
        }
    }

    #[test]
    fn test_15_zipper_structural_sharing_on_unrelated_branch() {
        let scene = sample_landing_scene();
        let z = NodeZipper::focus_path(Rc::clone(&scene), "path-1").unwrap();
        let updated = Rc::new(DesignNode::Text {
            id: "hero-title".to_string(),
            name: "Hero Title".to_string(),
            tag: "h1".to_string(),
            characters: "Updated title".to_string(),
            style: NodeStyle::default(),
        });
        let new_root = z.replace_focus(updated).to_root();
        // Nhánh path-2 (`hero-actions`) không bị đụng tới nên dùng chung con trỏ Rc!
        assert!(Rc::ptr_eq(&scene.children()[2], &new_root.children()[2]));
        assert!(!Rc::ptr_eq(&scene.children()[1], &new_root.children()[1]));
    }

    #[test]
    fn test_16_edit_patch_all_9_variants_work() {
        let seed = SeedToken::default_light("default");
        let derived = derive_tokens(&seed, ThemeAlgorithm::Default).unwrap();
        let tokens = TokenSet::from_derived(&seed, &derived);
        let doc = DesignDoc::new(sample_landing_scene(), &tokens);

        let d1 = apply_patch(
            &doc,
            &EditPatch::SetText {
                id: "hero-title".to_string(),
                value: "New Title".to_string(),
            },
        )
        .unwrap();
        assert_eq!(
            NodeZipper::focus_by_id(Rc::clone(&d1.root), "hero-title")
                .unwrap()
                .focus
                .id(),
            "hero-title"
        );

        let d2 = apply_patch(
            &d1,
            &EditPatch::SetLink {
                id: "hero-cta".to_string(),
                text: "Launch".to_string(),
                href: "https://open-design.example/launch".to_string(),
            },
        )
        .unwrap();
        assert_eq!(
            NodeZipper::focus_by_id(Rc::clone(&d2.root), "hero-cta")
                .unwrap()
                .focus
                .style()
                .href
                .as_deref(),
            Some("https://open-design.example/launch")
        );

        let d3 = apply_patch(
            &d2,
            &EditPatch::SetImage {
                id: "hero-preview".to_string(),
                src: "assets/preview.png".to_string(),
                alt: "Preview".to_string(),
            },
        )
        .unwrap();
        assert!(matches!(
            NodeZipper::focus_by_id(Rc::clone(&d3.root), "hero-preview")
                .unwrap()
                .focus
                .as_ref(),
            DesignNode::Rectangle {
                image_src: Some(_),
                ..
            }
        ));

        let d4 = apply_patch(
            &d3,
            &EditPatch::SetToken {
                token: "--accent".to_string(),
                value: "#0ea5e9".to_string(),
            },
        )
        .unwrap();
        assert_eq!(d4.tokens["--accent"], "#0ea5e9");

        let d5 = apply_patch(
            &d4,
            &EditPatch::SetStyle {
                id: "hero-title".to_string(),
                styles: StylePatch {
                    font_size: Some(42.0),
                    transform: Some("translate(4px, 0px)".to_string()),
                    ..StylePatch::default()
                },
            },
        )
        .unwrap();
        assert_eq!(
            NodeZipper::focus_by_id(Rc::clone(&d5.root), "hero-title")
                .unwrap()
                .focus
                .style()
                .font_size,
            42.0
        );

        let mut attrs = BTreeMap::new();
        attrs.insert("aria-label".to_string(), "Main Heading".to_string());
        let d6 = apply_patch(
            &d5,
            &EditPatch::SetAttributes {
                id: "hero-title".to_string(),
                attributes: attrs,
            },
        )
        .unwrap();
        assert_eq!(
            NodeZipper::focus_by_id(Rc::clone(&d6.root), "hero-title")
                .unwrap()
                .focus
                .style()
                .extra_attrs
                .get("aria-label")
                .map(String::as_str),
            Some("Main Heading")
        );

        let replacement = Rc::new(DesignNode::Text {
            id: "hero-eyebrow".to_string(),
            name: "Replaced Eyebrow".to_string(),
            tag: "span".to_string(),
            characters: "BETA 2.0".to_string(),
            style: NodeStyle::default(),
        });
        let d7 = apply_patch(
            &d6,
            &EditPatch::SetOuterHtml {
                id: "hero-eyebrow".to_string(),
                replacement,
            },
        )
        .unwrap();
        assert_eq!(d7.root.children().len(), 3);

        let d8 = apply_patch(
            &d7,
            &EditPatch::RemoveElement {
                id: "hero-eyebrow".to_string(),
            },
        )
        .unwrap();
        assert_eq!(d8.root.children().len(), 2);

        let d9 = apply_patch(
            &d8,
            &EditPatch::SetFullSource {
                source: "<!doctype html><html><body>raw</body></html>".to_string(),
            },
        )
        .unwrap();
        assert!(d9.full_source_override.is_some());
    }

    #[test]
    fn test_17_edit_patch_safety_invariants() {
        let seed = SeedToken::default_light("default");
        let derived = derive_tokens(&seed, ThemeAlgorithm::Default).unwrap();
        let tokens = TokenSet::from_derived(&seed, &derived);
        let doc = DesignDoc::new(sample_landing_scene(), &tokens);

        assert_eq!(
            apply_patch(
                &doc,
                &EditPatch::RemoveElement {
                    id: "hero-root".to_string()
                }
            ),
            Err(PatchError::CannotDeleteRoot)
        );
        assert_eq!(
            apply_patch(
                &doc,
                &EditPatch::SetText {
                    id: "hero-root".to_string(),
                    value: "clobber".to_string()
                }
            ),
            Err(PatchError::NestedMarkupClobber("hero-root".to_string()))
        );
        let mut bad_attrs = BTreeMap::new();
        bad_attrs.insert("data-od-id".to_string(), "hijack".to_string());
        assert_eq!(
            apply_patch(
                &doc,
                &EditPatch::SetAttributes {
                    id: "hero-title".to_string(),
                    attributes: bad_attrs
                }
            ),
            Err(PatchError::ReservedHostAttribute("data-od-id".to_string()))
        );
        assert_eq!(
            apply_patch(
                &doc,
                &EditPatch::SetToken {
                    token: "--nonexistent".to_string(),
                    value: "1px".to_string()
                }
            ),
            Err(PatchError::TokenNotFound("--nonexistent".to_string()))
        );
    }

    #[test]
    fn test_18_cannot_delete_last_body_child() {
        let seed = SeedToken::default_light("default");
        let derived = derive_tokens(&seed, ThemeAlgorithm::Default).unwrap();
        let tokens = TokenSet::from_derived(&seed, &derived);
        let single_root = Rc::new(DesignNode::Frame {
            id: "root".to_string(),
            name: "Root".to_string(),
            tag: "main".to_string(),
            layout: AutoLayout::default(),
            style: NodeStyle::default(),
            children: vec![Rc::new(DesignNode::Text {
                id: "only-child".to_string(),
                name: "Only".to_string(),
                tag: "p".to_string(),
                characters: "Sole child".to_string(),
                style: NodeStyle::default(),
            })],
        });
        let doc = DesignDoc::new(single_root, &tokens);
        assert_eq!(
            apply_patch(
                &doc,
                &EditPatch::RemoveElement {
                    id: "only-child".to_string()
                }
            ),
            Err(PatchError::CannotDeleteLastChild)
        );
    }

    #[test]
    fn test_19_history_undo_redo_inverse_and_branch_clear() {
        let seed = SeedToken::default_light("default");
        let derived = derive_tokens(&seed, ThemeAlgorithm::Default).unwrap();
        let tokens = TokenSet::from_derived(&seed, &derived);
        let d0 = DesignDoc::new(sample_landing_scene(), &tokens);
        let d1 = apply_patch(
            &d0,
            &EditPatch::SetText {
                id: "hero-title".to_string(),
                value: "V1".to_string(),
            },
        )
        .unwrap();
        let d2 = apply_patch(
            &d1,
            &EditPatch::SetText {
                id: "hero-title".to_string(),
                value: "V2".to_string(),
            },
        )
        .unwrap();
        let d_branch = apply_patch(
            &d1,
            &EditPatch::SetText {
                id: "hero-title".to_string(),
                value: "Branch".to_string(),
            },
        )
        .unwrap();

        let h0 = History::new(d0.clone());
        let h1 = h0.commit(d1.clone(), "e1", "set-text");
        let h2 = h1.commit(d2.clone(), "e2", "set-text");
        let h_undo = h2.undo().unwrap();
        assert_eq!(h_undo.present(), &d1);
        let h_redo = h_undo.clone().redo().unwrap();
        assert_eq!(h_redo.present(), &d2);

        // Rẽ nhánh mới từ h_undo phải xóa sạch future (`d2`).
        let h_branched = h_undo.commit(d_branch.clone(), "branch", "set-text");
        assert!(!h_branched.can_redo());
        assert_eq!(h_branched.future_len(), 0);
        assert_eq!(h_branched.past_len(), 2);
        assert_eq!(h_branched.present(), &d_branch);
        assert_eq!(History::new(d0).undo(), Err(HistoryError::NothingToUndo));
    }

    #[test]
    fn test_20_alignment_guides_and_spacing_measurements() {
        let target = LayoutRect {
            x: 32.0,
            y: 120.0,
            width: 160.0,
            height: 44.0,
        };
        let parent = LayoutRect {
            x: 0.0,
            y: 0.0,
            width: 960.0,
            height: 400.0,
        };
        let aligned_sib = LayoutRect {
            x: 208.0,
            y: 120.0,
            width: 320.0,
            height: 44.0,
        };
        let guides = compute_alignment_guides(target, &[aligned_sib], 1.0);
        assert!(
            guides
                .iter()
                .any(|g| g.orientation == Orientation::Horizontal && g.label == "top:top")
        );
        assert!(
            guides
                .iter()
                .any(|g| g.orientation == Orientation::Horizontal && g.label == "bottom:bottom")
        );
        let measures = compute_spacing_measurements(target, Some(parent), &[aligned_sib]);
        assert!(
            measures
                .iter()
                .any(|m| m.label == "parent-left" && (m.value - 32.0).abs() < 1e-9)
        );
        assert!(
            measures
                .iter()
                .any(|m| m.label == "sibling-right" && (m.value - 16.0).abs() < 1e-9)
        );
    }

    #[test]
    fn test_21_codegen_html_binds_var_tokens_and_escapes() {
        let seed = SeedToken::default_light("default");
        let derived = derive_tokens(&seed, ThemeAlgorithm::Default).unwrap();
        let tokens = TokenSet::from_derived(&seed, &derived);
        let doc = DesignDoc::new(sample_landing_scene(), &tokens);
        let xss_doc = apply_patch(
            &doc,
            &EditPatch::SetText {
                id: "hero-title".to_string(),
                value: "<script>alert(1)</script>".to_string(),
            },
        )
        .unwrap();
        let html = emit_semantic_html(&xss_doc);
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("var(--accent)"));
        assert!(!html.contains("<script>alert(1)</script>"));
    }

    #[test]
    fn test_22_safe_rel_path_blocks_traversal_and_null_bytes() {
        assert!(SafeRelPath::parse("assets/styles/main.css").is_ok());
        assert!(SafeRelPath::parse("../secret.txt").is_err());
        assert!(SafeRelPath::parse("assets/../../etc/passwd").is_err());
        assert!(SafeRelPath::parse("/etc/passwd").is_err());
        assert!(SafeRelPath::parse("C:\\Windows\\system32").is_err());
        assert!(SafeRelPath::parse("bad\0file.html").is_err());
        assert!(SafeRelPath::parse("").is_err());
    }

    #[test]
    fn test_23_artifact_manifest_normal_vs_live_validation() {
        let mut live = ArtifactManifest {
            version: 1,
            title: "Live Metrics".to_string(),
            kind: ArtifactKind::Deck,
            renderer: ArtifactRenderer::DeckHtml,
            entry: SafeRelPath::parse("deck.html").unwrap(),
            supporting_files: Vec::new(),
            exports: [ArtifactExport::Html, ArtifactExport::Pdf]
                .into_iter()
                .collect(),
            design_system_id: None,
            source_skill_id: None,
            lifecycle: ArtifactLifecycle::Live {
                refresh_interval_secs: 30,
                data_source: "analytics://daily".to_string(),
            },
        };
        assert!(live.validate().is_ok());
        live.lifecycle = ArtifactLifecycle::Live {
            refresh_interval_secs: 2,
            data_source: "analytics://daily".to_string(),
        };
        assert!(live.validate().is_err());
        live.renderer = ArtifactRenderer::Html;
        assert!(live.validate().is_err());
    }

    #[test]
    fn test_24_deliverable_syntax_catches_unclosed_script_and_js_delimiters() {
        let mut files = BTreeMap::new();
        files.insert(
            "bad.html".to_string(),
            "<html><body><div><script>function f(){return 1;</script></body></html>".to_string(),
        );
        let report = check_deliverable_syntax(&files, DeliverableLimits::default());
        assert!(!report.ok);
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.code == "JS_UNBALANCED_DELIMITER")
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.code == "HTML_MISMATCHED_TAG")
        );
    }

    #[test]
    fn test_25_deliverable_syntax_respects_byte_budgets() {
        let mut files = BTreeMap::new();
        files.insert("big.html".to_string(), "a".repeat(200));
        let report = check_deliverable_syntax(
            &files,
            DeliverableLimits {
                max_files: 10,
                max_bytes_per_file: 100,
                max_total_bytes: 500,
            },
        );
        assert!(!report.ok);
        assert_eq!(report.diagnostics[0].code, "FILE_TOO_LARGE");
    }

    #[test]
    fn test_26_prompt_composer_monoid_laws_and_precedence() {
        let a = PromptComposer::empty().with_layer(PromptLayer::CraftRules, "no slop");
        let b = PromptComposer::empty().with_layer(PromptLayer::Usage, "read first");
        let c = PromptComposer::empty().with_layer(PromptLayer::ActiveSkill, "build deck");

        assert_eq!(PromptComposer::empty().combine(a.clone()), a);
        assert_eq!(a.clone().combine(PromptComposer::empty()), a);
        assert_eq!(
            a.clone().combine(b.clone()).combine(c.clone()),
            a.combine(b.combine(c))
        );

        let rendered = PromptComposer::empty()
            .with_layer(PromptLayer::ActiveSkill, "skill")
            .with_layer(PromptLayer::Usage, "usage")
            .render();
        let u_pos = rendered.find("USAGE").unwrap();
        let s_pos = rendered.find("ACTIVE_SKILL").unwrap();
        assert!(u_pos < s_pos);
    }

    #[test]
    fn test_27_deck_host_contract_preserved_across_all_strategy_paths() {
        let pkg = DesignSystemPkg {
            usage_md: "usage".to_string(),
            design_md: "design".to_string(),
            import_guidance: Some("import".to_string()),
            tokens_css: ":root{}".to_string(),
            components_manifest: "{}".to_string(),
            rich_files: vec![],
        };
        let skill = SkillPackage {
            id: "deck".to_string(),
            name: "deck".to_string(),
            mode: SkillMode::Deck,
            body: "slides".to_string(),
            files: BTreeMap::new(),
        };
        for path in [
            StrategyPath::LegacyClassic,
            StrategyPath::LegacySlim,
            StrategyPath::ApiByok,
            StrategyPath::OdNextStrategy,
        ] {
            let composed = compose_system_prompt(path, &pkg, &[], &skill, "/proj").unwrap();
            assert!(composed.has_deck_contract);
            for marker in DECK_HOST_CONTRACT.required_markers {
                assert!(
                    composed.prompt_text.contains(marker),
                    "thiếu marker {marker} trên nhánh {path:?}"
                );
            }
        }
    }

    #[test]
    fn test_28_skill_shadowing_and_dereferenced_staging_copy() {
        let user_skill = SkillPackage {
            id: "u1".to_string(),
            name: "landing".to_string(),
            mode: SkillMode::Prototype,
            body: "User override".to_string(),
            files: [("refs/guide.md".to_string(), "guide".to_string())]
                .into_iter()
                .collect(),
        };
        let bundled = SkillPackage {
            id: "b1".to_string(),
            name: "landing".to_string(),
            mode: SkillMode::Prototype,
            body: "Bundled default".to_string(),
            files: BTreeMap::new(),
        };
        let user_list = [user_skill];
        let bundled_list = [bundled];
        let picked = resolve_active_skill(&user_list, &bundled_list, "landing").unwrap();
        assert_eq!(picked.body, "User override");
        let staged = stage_dereferenced_skill_manifest("/repo", picked).unwrap();
        assert_eq!(staged.len(), 2);
        assert!(
            staged[0]
                .staged_path
                .starts_with("/repo/.od-skills/landing-")
        );
        assert!(staged[1].staged_path.ends_with("/refs/guide.md"));
    }

    #[test]
    fn test_29_critique_stream_parser_chunk_boundaries_and_cdata() {
        let payload = "<CRITIQUE_RUN version=\"1\" maxRounds=\"3\" threshold=\"8.0\" scale=\"10\">\
            <ROUND n=\"1\">\
            <PANELIST role=\"designer\" score=\"8.2\"><ARTIFACT mime=\"text/html\"><![CDATA[<div></SHIP></div>]]></ARTIFACT></PANELIST>\
            <PANELIST role=\"critic\" score=\"8.5\"><DIM name=\"type\" score=\"8.5\">Good</DIM><MUST_FIX>Check alt</MUST_FIX></PANELIST>\
            <ROUND_END n=\"1\" composite=\"8.4\" must_fix=\"1\" decision=\"continue\"><REASON>Fix alt</REASON></ROUND_END>\
            </ROUND>\
            <ROUND n=\"2\">\
            <PANELIST role=\"critic\" score=\"9.0\"></PANELIST>\
            <ROUND_END n=\"2\" composite=\"9.0\" must_fix=\"0\" decision=\"ship\"><REASON>Clean</REASON></ROUND_END>\
            </ROUND>\
            <SHIP round=\"2\" composite=\"9.0\" status=\"shipped\"><ARTIFACT mime=\"text/html\"><![CDATA[<main>ok</main>]]></ARTIFACT><SUMMARY>Done</SUMMARY></SHIP>\
            </CRITIQUE_RUN>";

        // Cắt thành từng lát nhỏ 17 byte để thử tách thẻ qua ranh giới chunk.
        let mut parser = CritiqueStreamParser::new("r1", "p1", "a1", 65_536);
        let mut events = Vec::new();
        for chunk in payload.as_bytes().chunks(17) {
            let s = std::str::from_utf8(chunk).unwrap();
            events.extend(parser.feed_chunk(s).unwrap());
        }
        events.extend(parser.finish().unwrap());
        assert!(
            events
                .iter()
                .any(|e| matches!(e, PanelEvent::Ship { round: 2, .. }))
        );
        assert_eq!(parser.extracted_artifacts().len(), 2);
        assert_eq!(parser.extracted_artifacts()[0].body, "<div></SHIP></div>");
        assert_eq!(parser.extracted_artifacts()[1].body, "<main>ok</main>");
    }

    #[test]
    fn test_30_critique_parser_rejects_round1_without_designer_artifact() {
        let bad = "<CRITIQUE_RUN version=\"1\">\
            <ROUND n=\"1\">\
            <PANELIST role=\"critic\" score=\"8.0\"><MUST_FIX>Missing</MUST_FIX></PANELIST>\
            <ROUND_END n=\"1\" composite=\"8.0\" must_fix=\"1\" decision=\"continue\"><REASON>r</REASON></ROUND_END>\
            </ROUND></CRITIQUE_RUN>";
        let mut parser = CritiqueStreamParser::new("r1", "p1", "a1", 65_536);
        let err = parser.feed_chunk(bad).unwrap_err();
        assert_eq!(err.reason, DegradedReason::MissingArtifact);
    }

    #[test]
    fn test_31_critique_parser_duplicate_ship_warning_and_score_clamp() {
        let stream = "<CRITIQUE_RUN version=\"1\" scale=\"10\">\
            <ROUND n=\"1\">\
            <PANELIST role=\"designer\" score=\"15.0\"><ARTIFACT mime=\"text/html\">x</ARTIFACT></PANELIST>\
            <ROUND_END n=\"1\" composite=\"10.0\" must_fix=\"0\" decision=\"ship\"><REASON>ok</REASON></ROUND_END>\
            </ROUND>\
            <SHIP round=\"1\" composite=\"10.0\" status=\"shipped\"><ARTIFACT mime=\"text/html\">a</ARTIFACT><SUMMARY>1</SUMMARY></SHIP>\
            <SHIP round=\"1\" composite=\"10.0\" status=\"shipped\"><ARTIFACT mime=\"text/html\">b</ARTIFACT><SUMMARY>2</SUMMARY></SHIP>\
            </CRITIQUE_RUN>";
        let mut parser = CritiqueStreamParser::new("r1", "p1", "a1", 65_536);
        let mut events = parser.feed_chunk(stream).unwrap();
        events.extend(parser.finish().unwrap());
        let ship_count = events
            .iter()
            .filter(|e| matches!(e, PanelEvent::Ship { .. }))
            .count();
        assert_eq!(ship_count, 1);
        assert!(events.iter().any(|e| matches!(
            e,
            PanelEvent::ParserWarning {
                kind: ParserWarningKind::ScoreClamped,
                ..
            }
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            PanelEvent::ParserWarning {
                kind: ParserWarningKind::DuplicateShip,
                ..
            }
        )));
    }

    #[test]
    fn test_32_critique_parser_oversize_block_rejected() {
        let huge = format!(
            "<CRITIQUE_RUN><ROUND n=\"1\"><PANELIST role=\"designer\" score=\"8\"><ARTIFACT>{}</ARTIFACT></PANELIST>",
            "A".repeat(2048)
        );
        let mut parser = CritiqueStreamParser::new("r1", "p1", "a1", 1024);
        let err = parser.feed_chunk(&huge).unwrap_err();
        assert_eq!(err.reason, DegradedReason::OversizeBlock);
    }

    #[test]
    fn test_33_weighted_composite_and_convergence_rule() {
        let mut scores = BTreeMap::new();
        scores.insert(PanelistRole::Designer, 1.0); // trọng số 0.0 -> không ảnh hưởng
        scores.insert(PanelistRole::Critic, 9.0);
        scores.insert(PanelistRole::Brand, 8.0);
        scores.insert(PanelistRole::A11y, 8.0);
        scores.insert(PanelistRole::Copy, 8.0);
        let comp = compute_composite(&scores, RoleWeights::v1_default());
        assert!((comp - 8.4).abs() < 1e-9);
        assert_eq!(decide_round(comp, 0, 8.0), RoundDecision::Ship);
        assert_eq!(decide_round(comp, 1, 8.0), RoundDecision::Continue);
    }

    #[test]
    fn test_34_reducer_round_bucket_isolation_for_late_events() {
        let mut st = reduce_critique(
            CritiqueState::idle(),
            CritiqueAction::Event(PanelEvent::RunStarted {
                run_id: "r1".to_string(),
                protocol_version: 1,
                max_rounds: 3,
                threshold: 8.0,
                scale: 10,
            }),
        );
        st = reduce_critique(
            st,
            CritiqueAction::Event(PanelEvent::PanelistOpen {
                run_id: "r1".to_string(),
                round: 2,
                role: PanelistRole::Critic,
            }),
        );
        // Sự kiện trễ của vòng 1 không được làm hỏng xô của vòng 2.
        st = reduce_critique(
            st,
            CritiqueAction::Event(PanelEvent::PanelistClose {
                run_id: "r1".to_string(),
                round: 1,
                role: PanelistRole::Brand,
                score: 7.5,
            }),
        );
        assert_eq!(st.rounds[&1].scores[&PanelistRole::Brand], 7.5);
        assert!(!st.rounds[&2].scores.contains_key(&PanelistRole::Brand));
    }

    #[test]
    fn test_35_reducer_sticky_terminal_phase_and_run_isolation() {
        let s0 = reduce_critique(
            CritiqueState::idle(),
            CritiqueAction::Event(PanelEvent::RunStarted {
                run_id: "run-a".to_string(),
                protocol_version: 1,
                max_rounds: 3,
                threshold: 8.0,
                scale: 10,
            }),
        );
        let s1 = reduce_critique(
            s0,
            CritiqueAction::Event(PanelEvent::Ship {
                run_id: "run-a".to_string(),
                round: 1,
                composite: 8.5,
                status: ShipStatus::Shipped,
                artifact_ref: ArtifactRef {
                    project_id: "p".to_string(),
                    artifact_id: "a".to_string(),
                },
                summary: "ok".to_string(),
            }),
        );
        // Sự kiện Failed tới muộn cùng run_id bị bỏ qua vì pha Shipped có tính dính.
        let s2 = reduce_critique(
            s1.clone(),
            CritiqueAction::Event(PanelEvent::Failed {
                run_id: "run-a".to_string(),
                cause: FailedCause::TotalTimeout,
            }),
        );
        assert_eq!(s2.phase, s1.phase);
        // Run_id khác bị bỏ qua; chỉ ParserWarning vẫn được ghi nhận.
        let s3 = reduce_critique(
            s2,
            CritiqueAction::Event(PanelEvent::ParserWarning {
                run_id: "run-a".to_string(),
                kind: ParserWarningKind::DuplicateShip,
                position: 42,
            }),
        );
        assert_eq!(s3.warnings, vec![(ParserWarningKind::DuplicateShip, 42)]);
    }

    #[test]
    fn test_36_select_fallback_round_ship_best_tie_break() {
        let mut rounds = BTreeMap::new();
        let mut r1 = RoundBucket::new(1);
        r1.composite = Some(7.4);
        let mut r2 = RoundBucket::new(2);
        r2.composite = Some(7.9);
        let mut r3 = RoundBucket::new(3);
        r3.composite = Some(7.9);
        rounds.insert(1, r1);
        rounds.insert(2, r2);
        rounds.insert(3, r3);

        assert_eq!(
            select_fallback_round(&rounds, FallbackPolicy::ShipBest)
                .unwrap()
                .round,
            3
        );
        assert_eq!(
            select_fallback_round(&rounds, FallbackPolicy::ShipLast)
                .unwrap()
                .round,
            3
        );
        assert!(select_fallback_round(&rounds, FallbackPolicy::Fail).is_none());
    }

    #[test]
    fn test_37_conformance_ratchet_promote_hold_demote() {
        let days = ["d1", "d2"];
        let good = vec![
            ConformanceDay {
                date: "d1".to_string(),
                adapter: "pi".to_string(),
                shipped_rate: 0.95,
                clean_parse_rate: 0.98,
                total_runs: 10,
            },
            ConformanceDay {
                date: "d2".to_string(),
                adapter: "pi".to_string(),
                shipped_rate: 0.91,
                clean_parse_rate: 0.96,
                total_runs: 10,
            },
        ];
        assert!(matches!(
            evaluate_rollout(RolloutPhase::M1, &good, &days, 0.90, 0.95),
            RatchetDecision::Promote {
                from: RolloutPhase::M1,
                to: RolloutPhase::M2,
                evidence_days: 2
            }
        ));
        assert!(matches!(
            evaluate_rollout(RolloutPhase::M3, &good, &days, 0.90, 0.95),
            RatchetDecision::Hold {
                current: RolloutPhase::M3,
                ..
            }
        ));

        let broken = vec![ConformanceDay {
            date: "d1".to_string(),
            adapter: "pi".to_string(),
            shipped_rate: 0.20,
            clean_parse_rate: 0.50,
            total_runs: 10,
        }];
        assert!(matches!(
            evaluate_rollout(RolloutPhase::M2, &broken, &days, 0.90, 0.95),
            RatchetDecision::Demote {
                from: RolloutPhase::M2,
                to: RolloutPhase::M1,
                ..
            }
        ));
    }

    #[test]
    fn test_38_runtime_agent_spec_builds_opencode_and_pi_args() {
        let specs = default_runtime_specs();
        let oc = specs["opencode"].build_args(&RuntimeContext {
            cwd: "/proj".to_string(),
            model: Some("openai/gpt-5".to_string()),
            reasoning: Some("high".to_string()),
            resume_session_id: Some("ses_123".to_string()),
        });
        assert_eq!(
            oc,
            vec![
                "run",
                "--format",
                "json",
                "--dir",
                "/proj",
                "-s",
                "ses_123",
                "-m",
                "openai/gpt-5",
                "--variant",
                "high"
            ]
        );
        let pi = specs["pi"].build_args(&RuntimeContext {
            cwd: "/proj".to_string(),
            model: Some("anthropic/claude-sonnet-4-5".to_string()),
            reasoning: Some("medium".to_string()),
            resume_session_id: None,
        });
        assert_eq!(
            pi,
            vec![
                "--mode",
                "rpc",
                "--model",
                "anthropic/claude-sonnet-4-5",
                "--thinking",
                "medium"
            ]
        );
    }

    #[test]
    fn test_39_stream_normalizer_unifies_opencode_pi_claude_acp_plain() {
        let e1 = normalize_stream_line(
            StreamFormat::OpenCodeJsonEvents,
            r#"{"type":"text","content":"hello"}"#,
        )
        .unwrap();
        assert_eq!(
            e1,
            Some(NormalizedAgentEvent::TextDelta {
                text: "hello".to_string()
            })
        );
        let e2 = normalize_stream_line(
            StreamFormat::PiRpc,
            r#"{"type":"thinking_delta","delta":"plan"}"#,
        )
        .unwrap();
        assert_eq!(
            e2,
            Some(NormalizedAgentEvent::ThinkingDelta {
                text: "plan".to_string()
            })
        );
        let e3 = normalize_stream_line(
            StreamFormat::ClaudeStreamJson,
            r#"{"type":"tool_use","name":"write","input":"index.html"}"#,
        )
        .unwrap();
        assert_eq!(
            e3,
            Some(NormalizedAgentEvent::ToolCall {
                name: "write".to_string(),
                target: "index.html".to_string()
            })
        );
        let e4 =
            normalize_stream_line(StreamFormat::AcpJsonRpc, r#"{"method":"session/finished"}"#)
                .unwrap();
        assert_eq!(
            e4,
            Some(NormalizedAgentEvent::TurnDone {
                stop_reason: "end_turn".to_string()
            })
        );
        let e5 = normalize_stream_line(StreamFormat::Plain, "done line").unwrap();
        assert_eq!(
            e5,
            Some(NormalizedAgentEvent::TextDelta {
                text: "done line".to_string()
            })
        );
    }

    #[test]
    fn test_40_mcp_proxy_retries_safe_read_on_daemon_restart() {
        let mut transport =
            MockDaemonTransport::new("http://127.0.0.1:4100", "http://127.0.0.1:4101", true);
        let outcome = McpDaemonProxy::call_tool(&mut transport, McpToolName::GetFile, "{}");
        assert_eq!(transport.invocations, 2);
        match outcome {
            McpCallOutcome::Succeeded { retried, success } => {
                assert!(retried);
                assert_eq!(success.served_by_url, "http://127.0.0.1:4101");
            }
            other => panic!("kỳ vọng retry thành công, nhận {other:?}"),
        }
    }

    #[test]
    fn test_41_mcp_proxy_never_replays_mutating_write_on_restart() {
        let mut transport =
            MockDaemonTransport::new("http://127.0.0.1:4100", "http://127.0.0.1:4101", true);
        let outcome =
            McpDaemonProxy::call_tool(&mut transport, McpToolName::CreateProject, "{\"p\":1}");
        assert_eq!(transport.invocations, 1);
        assert_eq!(transport.committed_writes.len(), 1);
        assert!(matches!(
            outcome,
            McpCallOutcome::AmbiguousWrite {
                tool: McpToolName::CreateProject,
                ..
            }
        ));
    }

    #[test]
    fn test_42_mcp_proxy_returns_unreachable_if_url_unchanged() {
        let mut transport =
            MockDaemonTransport::new("http://127.0.0.1:4100", "http://127.0.0.1:4100", true);
        let outcome =
            McpDaemonProxy::call_tool(&mut transport, McpToolName::WriteFile, "{\"x\":1}");
        assert_eq!(
            outcome,
            McpCallOutcome::Unreachable {
                url: "http://127.0.0.1:4100".to_string()
            }
        );
    }

    #[test]
    fn test_43_unknown_panelist_role_emits_warning_without_failing_run() {
        let stream = "<CRITIQUE_RUN><ROUND n=\"1\">\
            <PANELIST role=\"designer\" score=\"8\"><ARTIFACT>ok</ARTIFACT></PANELIST>\
            <PANELIST role=\"mystic\" score=\"9\"></PANELIST>\
            <ROUND_END n=\"1\" composite=\"8\" must_fix=\"0\" decision=\"ship\"><REASON>ok</REASON></ROUND_END>\
            </ROUND><SHIP round=\"1\" composite=\"8\" status=\"shipped\"><ARTIFACT>ok</ARTIFACT><SUMMARY>ok</SUMMARY></SHIP></CRITIQUE_RUN>";
        let mut p = CritiqueStreamParser::new("r1", "p1", "a1", 65_536);
        let mut evs = p.feed_chunk(stream).unwrap();
        evs.extend(p.finish().unwrap());
        assert!(evs.iter().any(|e| matches!(
            e,
            PanelEvent::ParserWarning {
                kind: ParserWarningKind::UnknownRole,
                ..
            }
        )));
        assert!(evs.iter().any(|e| matches!(e, PanelEvent::Ship { .. })));
    }

    #[test]
    fn test_44_ship_before_any_round_end_rejected() {
        let stream = "<CRITIQUE_RUN><SHIP round=\"1\" composite=\"9\" status=\"shipped\"><ARTIFACT>x</ARTIFACT></SHIP></CRITIQUE_RUN>";
        let mut p = CritiqueStreamParser::new("r1", "p1", "a1", 65_536);
        let err = p.feed_chunk(stream).unwrap_err();
        assert_eq!(err.reason, DegradedReason::MalformedBlock);
    }

    #[test]
    fn test_45_end_to_end_deterministic_json_and_html_identical_across_runs() {
        let run = || {
            let seed = SeedToken::default_light("default");
            let derived = derive_tokens(&seed, ThemeAlgorithm::Default).unwrap();
            let tokens = TokenSet::from_derived(&seed, &derived);
            let doc = DesignDoc::new(sample_landing_scene(), &tokens);
            let doc_edited = apply_patch(
                &doc,
                &EditPatch::SetText {
                    id: "path-1".to_string(),
                    value: "Deterministic Studio".to_string(),
                },
            )
            .unwrap();
            (tokens.emit_tokens_json(), emit_semantic_html(&doc_edited))
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn test_46_mcp_tool_mutability_partition_covers_all_variants() {
        let reads = [
            McpToolName::GetActiveContext,
            McpToolName::GetArtifact,
            McpToolName::GetFile,
            McpToolName::GetProject,
            McpToolName::GetRun,
            McpToolName::ListAgents,
            McpToolName::ListFiles,
            McpToolName::ListProjects,
            McpToolName::ListSkills,
            McpToolName::SearchFiles,
        ];
        for r in reads {
            assert_eq!(r.mutability(), McpToolMutability::SafeRead);
        }
        let writes = [
            McpToolName::CreateProject,
            McpToolName::DeleteProject,
            McpToolName::WriteFile,
            McpToolName::DeleteFile,
            McpToolName::CreateArtifact,
            McpToolName::StartRun,
            McpToolName::CancelRun,
        ];
        for w in writes {
            assert_eq!(w.mutability(), McpToolMutability::MutatingWrite);
        }
    }
}
