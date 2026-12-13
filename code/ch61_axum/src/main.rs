#![forbid(unsafe_code)]
//! Chương 61 — Dịch vụ Web Backend hoàn chỉnh bằng Axum 0.8 + Tokio + Serde.
//!
//! Khớp 1-1 với kiến trúc của `ch61`:
//! - Định tuyến: static `/products/featured` ưu tiên hơn `{id}`, `.nest("/admin", ...)`,
//!   `.fallback(...)`, tự động `HEAD` cho `GET`, và `405` kèm header `Allow`.
//! - Bộ trích xuất kiểu tĩnh: `FromRequestParts` (`State`, `Path`, `Query`, `BearerAdmin`)
//!   đứng trước `FromRequest` (`Json<T>` đứng cuối cùng), kết hợp `DefaultBodyLimit::max`.
//! - Trạng thái chia sẻ: `AppState` với `FromRef` cho từng tiểu trạng thái (`CatalogHandle`,
//!   `ServiceConfig`, `MetricsHandle`), khóa ngắn `RwLock`, kiểm soát phiên bản lạc quan.
//! - Kiểm thử tích hợp không mở cổng TCP bằng `tower::ServiceExt::oneshot`.

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRef, FromRequestParts, Path, Query, Request, State},
    http::{HeaderName, HeaderValue, StatusCode, header, request::Parts},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

// ============================================================================
// 1. MÔ HÌNH DỮ LIỆU & DTO (Serde JSON + Query)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Product {
    pub id: u64,
    pub sku: String,
    pub name: String,
    pub price: u64,
    pub stock: u32,
    pub version: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewProduct {
    pub sku: String,
    pub name: String,
    pub price: u64,
    pub stock: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateProduct {
    pub sku: String,
    pub name: String,
    pub price: u64,
    pub stock: u32,
    pub expected_version: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PatchProduct {
    pub name: Option<String>,
    pub price: Option<u64>,
    pub stock: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProductQuery {
    pub q: Option<String>,
    pub min_price: Option<u64>,
    pub max_price: Option<u64>,
    pub in_stock: Option<bool>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogStats {
    pub total_products: usize,
    pub total_stock: u64,
    pub total_requests: u64,
    pub next_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthStatus {
    pub status: String,
    pub service: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorEnvelope {
    pub error: String,
    pub message: String,
}

// ============================================================================
// 2. KIỂU LỖI NGỮ NGHĨA + IntoResponse
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    BadRequest(String),
    Unauthorized(String),
    Forbidden(String),
    NotFound(String),
    Conflict(String),
    Validation(String),
    Internal(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, error, message) = match self {
            Self::BadRequest(msg) => (StatusCode::BAD_REQUEST, "BAD_REQUEST", msg),
            Self::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED", msg),
            Self::Forbidden(msg) => (StatusCode::FORBIDDEN, "FORBIDDEN", msg),
            Self::NotFound(msg) => (StatusCode::NOT_FOUND, "NOT_FOUND", msg),
            Self::Conflict(msg) => (StatusCode::CONFLICT, "CONFLICT", msg),
            Self::Validation(msg) => (StatusCode::UNPROCESSABLE_ENTITY, "VALIDATION_ERROR", msg),
            Self::Internal(msg) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", msg),
        };
        (
            status,
            Json(ErrorEnvelope {
                error: error.into(),
                message,
            }),
        )
            .into_response()
    }
}

// ============================================================================
// 3. TRẠNG THÁI CHIA SẺ + FromRef CHO TIỂU TRẠNG THÁI
// ============================================================================

#[derive(Debug, Clone)]
pub struct ServiceConfig {
    pub admin_token: String,
    pub max_body_bytes: usize,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            admin_token: "dev-admin-secret".into(),
            max_body_bytes: 16 * 1024,
        }
    }
}

#[derive(Debug, Default)]
pub struct CatalogStore {
    products: BTreeMap<u64, Product>,
    sku_index: BTreeMap<String, u64>,
    next_id: u64,
}

#[derive(Debug, Clone, Default)]
pub struct CatalogHandle(pub Arc<RwLock<CatalogStore>>);

#[derive(Debug, Default)]
pub struct RequestMetrics {
    pub total_requests: AtomicU64,
}

#[derive(Debug, Clone, Default)]
pub struct MetricsHandle(pub Arc<RequestMetrics>);

#[derive(Debug, Clone, Default)]
pub struct AppState {
    pub catalog: CatalogHandle,
    pub config: ServiceConfig,
    pub metrics: MetricsHandle,
}

impl FromRef<AppState> for CatalogHandle {
    fn from_ref(input: &AppState) -> Self {
        input.catalog.clone()
    }
}

impl FromRef<AppState> for ServiceConfig {
    fn from_ref(input: &AppState) -> Self {
        input.config.clone()
    }
}

impl FromRef<AppState> for MetricsHandle {
    fn from_ref(input: &AppState) -> Self {
        input.metrics.clone()
    }
}

// ============================================================================
// 4. BỘ TRÍCH XUẤT TÙY BIẾN `BearerAdmin` (FromRequestParts + FromRef)
// ============================================================================

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub struct BearerAdmin;

impl<S> FromRequestParts<S> for BearerAdmin
where
    S: Send + Sync,
    ServiceConfig: FromRef<S>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let cfg = ServiceConfig::from_ref(state);
        let raw = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized("thiếu header Authorization".into()))?;
        let token = raw.strip_prefix("Bearer ").ok_or_else(|| {
            AppError::Unauthorized("header Authorization phải dùng chuẩn Bearer".into())
        })?;
        if !constant_time_eq(token.as_bytes(), cfg.admin_token.as_bytes()) {
            return Err(AppError::Forbidden("token quản trị không hợp lệ".into()));
        }
        Ok(Self)
    }
}

// ============================================================================
// 5. LÕI NGHIỆP VỤ THUẦN (Đồng bộ, tách biệt khỏi lớp HTTP)
// ============================================================================

fn validate_product_fields(sku: &str, name: &str, price: u64) -> Result<(), AppError> {
    if sku.trim().is_empty() || sku.len() > 32 {
        return Err(AppError::Validation(
            "SKU phải dài từ 1 đến 32 ký tự".into(),
        ));
    }
    if name.trim().is_empty() || name.chars().count() > 120 {
        return Err(AppError::Validation(
            "tên sản phẩm phải dài từ 1 đến 120 ký tự".into(),
        ));
    }
    if price == 0 || price > 1_000_000_000 {
        return Err(AppError::Validation(
            "giá phải nằm trong khoảng 1..=1_000_000_000".into(),
        ));
    }
    Ok(())
}

impl CatalogHandle {
    fn read_guard(&self) -> Result<RwLockReadGuard<'_, CatalogStore>, AppError> {
        self.0
            .read()
            .map_err(|_| AppError::Internal("khóa đọc kho dữ liệu bị nhiễm độc".into()))
    }

    fn write_guard(&self) -> Result<RwLockWriteGuard<'_, CatalogStore>, AppError> {
        self.0
            .write()
            .map_err(|_| AppError::Internal("khóa ghi kho dữ liệu bị nhiễm độc".into()))
    }

    pub fn list(&self, query: &ProductQuery) -> Result<Vec<Product>, AppError> {
        if let (Some(min), Some(max)) = (query.min_price, query.max_price)
            && min > max
        {
            return Err(AppError::BadRequest(
                "min_price không được lớn hơn max_price".into(),
            ));
        }
        let keyword = query.q.as_deref().map(str::to_lowercase);
        // Sao chép ảnh chụp nhanh ra ngoài trước khi nhả RwLockReadGuard.
        let mut items: Vec<Product> = {
            let store = self.read_guard()?;
            store
                .products
                .values()
                .filter(|p| {
                    if let Some(kw) = &keyword
                        && !p.name.to_lowercase().contains(kw)
                        && !p.sku.to_lowercase().contains(kw)
                    {
                        return false;
                    }
                    if let Some(min) = query.min_price
                        && p.price < min
                    {
                        return false;
                    }
                    if let Some(max) = query.max_price
                        && p.price > max
                    {
                        return false;
                    }
                    if let Some(true) = query.in_stock
                        && p.stock == 0
                    {
                        return false;
                    }
                    if let Some(false) = query.in_stock
                        && p.stock > 0
                    {
                        return false;
                    }
                    true
                })
                .cloned()
                .collect()
        };
        if let Some(limit) = query.limit {
            items.truncate(limit);
        }
        Ok(items)
    }

    pub fn featured(&self) -> Result<Vec<Product>, AppError> {
        let store = self.read_guard()?;
        Ok(store
            .products
            .values()
            .filter(|p| p.stock > 0)
            .take(3)
            .cloned()
            .collect())
    }

    pub fn get(&self, id: u64) -> Result<Product, AppError> {
        let store = self.read_guard()?;
        store
            .products
            .get(&id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("không tìm thấy sản phẩm #{id}")))
    }

    pub fn create(&self, input: NewProduct) -> Result<Product, AppError> {
        validate_product_fields(&input.sku, &input.name, input.price)?;
        let sku_key = input.sku.trim().to_ascii_uppercase();
        let mut store = self.write_guard()?;
        if store.sku_index.contains_key(&sku_key) {
            return Err(AppError::Conflict(format!("SKU '{sku_key}' đã tồn tại")));
        }
        store.next_id += 1;
        let id = store.next_id;
        let product = Product {
            id,
            sku: sku_key.clone(),
            name: input.name.trim().to_string(),
            price: input.price,
            stock: input.stock,
            version: 1,
        };
        store.sku_index.insert(sku_key, id);
        store.products.insert(id, product.clone());
        Ok(product)
    }

    pub fn update(&self, id: u64, input: UpdateProduct) -> Result<Product, AppError> {
        validate_product_fields(&input.sku, &input.name, input.price)?;
        let new_sku = input.sku.trim().to_ascii_uppercase();
        let mut store = self.write_guard()?;
        if let Some(&owner_id) = store.sku_index.get(&new_sku)
            && owner_id != id
        {
            return Err(AppError::Conflict(format!(
                "SKU '{new_sku}' đang thuộc sản phẩm khác"
            )));
        }
        let existing = store
            .products
            .get(&id)
            .ok_or_else(|| AppError::NotFound(format!("không tìm thấy sản phẩm #{id}")))?
            .clone();
        if let Some(expected) = input.expected_version
            && expected != existing.version
        {
            return Err(AppError::Conflict(format!(
                "xung đột phiên bản: kỳ vọng {expected}, hiện tại là {}",
                existing.version
            )));
        }
        store.sku_index.remove(&existing.sku);
        store.sku_index.insert(new_sku.clone(), id);
        let updated = Product {
            id,
            sku: new_sku,
            name: input.name.trim().to_string(),
            price: input.price,
            stock: input.stock,
            version: existing.version + 1,
        };
        store.products.insert(id, updated.clone());
        Ok(updated)
    }

    pub fn patch(&self, id: u64, input: PatchProduct) -> Result<Product, AppError> {
        let mut store = self.write_guard()?;
        let existing = store
            .products
            .get_mut(&id)
            .ok_or_else(|| AppError::NotFound(format!("không tìm thấy sản phẩm #{id}")))?;
        let next_name = input.name.unwrap_or_else(|| existing.name.clone());
        let next_price = input.price.unwrap_or(existing.price);
        let next_stock = input.stock.unwrap_or(existing.stock);
        validate_product_fields(&existing.sku, &next_name, next_price)?;
        existing.name = next_name.trim().to_string();
        existing.price = next_price;
        existing.stock = next_stock;
        existing.version += 1;
        Ok(existing.clone())
    }

    pub fn delete(&self, id: u64) -> Result<(), AppError> {
        let mut store = self.write_guard()?;
        let removed = store
            .products
            .remove(&id)
            .ok_or_else(|| AppError::NotFound(format!("không tìm thấy sản phẩm #{id}")))?;
        store.sku_index.remove(&removed.sku);
        Ok(())
    }

    pub fn summary(&self) -> Result<(usize, u64, u64), AppError> {
        let store = self.read_guard()?;
        let total_products = store.products.len();
        let total_stock: u64 = store.products.values().map(|p| u64::from(p.stock)).sum();
        Ok((total_products, total_stock, store.next_id))
    }
}

// ============================================================================
// 6. VỎ HTTP AXUM 0.8 (Handlers + Middleware + Router)
// ============================================================================

async fn health_check() -> Json<HealthStatus> {
    Json(HealthStatus {
        status: "ok".into(),
        service: "ch61_axum".into(),
    })
}

async fn list_products(
    State(catalog): State<CatalogHandle>,
    Query(query): Query<ProductQuery>,
) -> Result<Json<Vec<Product>>, AppError> {
    catalog.list(&query).map(Json)
}

async fn featured_products(
    State(catalog): State<CatalogHandle>,
) -> Result<Json<Vec<Product>>, AppError> {
    catalog.featured().map(Json)
}

async fn get_product(
    State(catalog): State<CatalogHandle>,
    Path(id): Path<u64>,
) -> Result<Json<Product>, AppError> {
    catalog.get(id).map(Json)
}

async fn create_product(
    State(catalog): State<CatalogHandle>,
    Json(input): Json<NewProduct>,
) -> Result<(StatusCode, [(HeaderName, String); 1], Json<Product>), AppError> {
    let created = catalog.create(input)?;
    let location = format!("/products/{}", created.id);
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(created),
    ))
}

async fn update_product(
    State(catalog): State<CatalogHandle>,
    Path(id): Path<u64>,
    Json(input): Json<UpdateProduct>,
) -> Result<Json<Product>, AppError> {
    catalog.update(id, input).map(Json)
}

async fn patch_product(
    State(catalog): State<CatalogHandle>,
    Path(id): Path<u64>,
    Json(input): Json<PatchProduct>,
) -> Result<Json<Product>, AppError> {
    catalog.patch(id, input).map(Json)
}

async fn delete_product(
    State(catalog): State<CatalogHandle>,
    Path(id): Path<u64>,
) -> Result<StatusCode, AppError> {
    catalog.delete(id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn admin_stats(
    _admin: BearerAdmin,
    State(catalog): State<CatalogHandle>,
    State(metrics): State<MetricsHandle>,
) -> Result<Json<CatalogStats>, AppError> {
    let (total_products, total_stock, next_id) = catalog.summary()?;
    Ok(Json(CatalogStats {
        total_products,
        total_stock,
        total_requests: metrics.0.total_requests.load(Ordering::Relaxed),
        next_id,
    }))
}

async fn not_found_fallback() -> AppError {
    AppError::NotFound("tuyến API không tồn tại".into())
}

async fn request_metrics_and_id(
    State(metrics): State<MetricsHandle>,
    req: Request,
    next: Next,
) -> Response {
    let seq = metrics.0.total_requests.fetch_add(1, Ordering::Relaxed) + 1;
    let mut res = next.run(req).await;
    if let Ok(val) = HeaderValue::from_str(&format!("req-{seq}")) {
        res.headers_mut()
            .insert(HeaderName::from_static("x-request-id"), val);
    }
    res
}

pub fn app(state: AppState) -> Router {
    let max_body = state.config.max_body_bytes;
    let admin_router = Router::new().route("/stats", get(admin_stats));

    Router::new()
        .route("/health", get(health_check))
        .route("/products", get(list_products).post(create_product))
        .route("/products/featured", get(featured_products))
        .route(
            "/products/{id}",
            get(get_product)
                .put(update_product)
                .patch(patch_product)
                .delete(delete_product),
        )
        .nest("/admin", admin_router)
        .fallback(not_found_fallback)
        .with_state(state.clone())
        .layer(DefaultBodyLimit::max(max_body))
        .layer(middleware::from_fn_with_state(
            state,
            request_metrics_and_id,
        ))
}

#[tokio::main]
async fn main() {
    let state = AppState::default();
    if std::env::args().any(|arg| arg == "--serve") {
        let addr = std::env::var("ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
        let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
        println!("Đang lắng nghe tại http://{addr}  (Ctrl+C để dừng)");
        println!("Thử: curl -X POST -H 'content-type: application/json' \\");
        println!(
            "        -d '{{\"sku\":\"KB-01\",\"name\":\"Bàn phím\",\"price\":1200000,\"stock\":10}}' http://{addr}/products"
        );
        axum::serve(listener, app(state)).await.unwrap();
        return;
    }

    // Chạy kiểm chứng lõi tất định ngoại tuyến mặc định (không mở cổng treo tiến trình).
    println!("══════════════════════════════════════════════════════════════════");
    println!("  CHƯƠNG 61: BACKEND WEB AXUM 0.8 (TỰ KIỂM CHỨNG NGOẠI TUYẾN)     ");
    println!("══════════════════════════════════════════════════════════════════");
    let _router = app(state.clone());

    let p1 = state
        .catalog
        .create(NewProduct {
            sku: "KB-01".into(),
            name: "Bàn phím cơ".into(),
            price: 1_200_000,
            stock: 10,
        })
        .expect("tạo sản phẩm mẫu 1");
    let p2 = state
        .catalog
        .create(NewProduct {
            sku: "MS-02".into(),
            name: "Chuột không dây".into(),
            price: 350_000,
            stock: 25,
        })
        .expect("tạo sản phẩm mẫu 2");
    let filtered = state
        .catalog
        .list(&ProductQuery {
            min_price: Some(300_000),
            ..ProductQuery::default()
        })
        .expect("lọc sản phẩm");
    let (total_products, total_stock, _) = state.catalog.summary().expect("tóm tắt");
    println!(
        "  Kho sản phẩm: {total_products} mục, tổng tồn {total_stock} (#{} {}, #{} {})",
        p1.id, p1.sku, p2.id, p2.sku
    );
    println!("  Lọc giá >= 300.000: {} kết quả", filtered.len());
    println!("  Chạy server thật: cargo run -p ch61_axum -- --serve");
    println!("  Chạy 22 bài test HTTP không mở cổng: cargo test -p ch61_axum");
}

// ============================================================================
// 7. KIỂM THỬ TÍCH HỢP KHÔNG MỞ CỔNG (`tower::ServiceExt::oneshot`, 22 tests)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{HeaderMap, Request as HttpRequest, header};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn send_with_headers(
        app: &Router,
        method: &str,
        uri: &str,
        headers: &[(&str, &str)],
        json: Option<&str>,
    ) -> (StatusCode, HeaderMap, String) {
        let mut builder = HttpRequest::builder().method(method).uri(uri);
        for &(k, v) in headers {
            builder = builder.header(k, v);
        }
        let body = match json {
            Some(j) => {
                builder = builder.header(header::CONTENT_TYPE, "application/json");
                Body::from(j.to_owned())
            }
            None => Body::empty(),
        };
        let response = app
            .clone()
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let res_headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            res_headers,
            String::from_utf8(bytes.to_vec()).unwrap(),
        )
    }

    async fn send(
        app: &Router,
        method: &str,
        uri: &str,
        json: Option<&str>,
    ) -> (StatusCode, String) {
        let (status, _, body) = send_with_headers(app, method, uri, &[], json).await;
        (status, body)
    }

    fn new_app() -> Router {
        app(AppState::default())
    }

    async fn create_sample(app: &Router, sku: &str, name: &str, price: u64, stock: u32) -> Product {
        let payload =
            format!(r#"{{"sku":"{sku}","name":"{name}","price":{price},"stock":{stock}}}"#);
        let (status, body) = send(app, "POST", "/products", Some(&payload)).await;
        assert_eq!(status, StatusCode::CREATED);
        serde_json::from_str(&body).unwrap()
    }

    #[tokio::test]
    async fn t01_health_endpoint_returns_ok_and_request_id() {
        let app = new_app();
        let (status, headers, body) = send_with_headers(&app, "GET", "/health", &[], None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers.get("x-request-id").unwrap(), "req-1");
        let parsed: HealthStatus = serde_json::from_str(&body).unwrap();
        assert_eq!(parsed.status, "ok");
    }

    #[tokio::test]
    async fn t02_create_then_get_product_returns_201_and_200() {
        let app = new_app();
        let payload = r#"{"sku":"bk-01","name":"Sách Rust","price":450000,"stock":12}"#;
        let (status, headers, body) =
            send_with_headers(&app, "POST", "/products", &[], Some(payload)).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(headers.get(header::LOCATION).unwrap(), "/products/1");
        let created: Product = serde_json::from_str(&body).unwrap();
        assert_eq!(created.sku, "BK-01");
        assert_eq!(created.version, 1);

        let (status, body) = send(&app, "GET", "/products/1", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(serde_json::from_str::<Product>(&body).unwrap(), created);
    }

    #[tokio::test]
    async fn t03_list_products_sorted_by_id() {
        let app = new_app();
        for i in 1..=3 {
            create_sample(&app, &format!("S{i}"), &format!("P{i}"), i * 100, 1).await;
        }
        let (status, body) = send(&app, "GET", "/products", None).await;
        assert_eq!(status, StatusCode::OK);
        let items: Vec<Product> = serde_json::from_str(&body).unwrap();
        let ids: Vec<u64> = items.into_iter().map(|p| p.id).collect();
        assert_eq!(ids, vec![1, 2, 3]);
    }

    #[tokio::test]
    async fn t04_list_products_query_filters_price_stock_keyword_and_limit() {
        let app = new_app();
        create_sample(&app, "K1", "Bàn phím cơ", 1_200_000, 5).await;
        create_sample(&app, "K2", "Chuột Bluetooth", 350_000, 0).await;
        create_sample(&app, "K3", "Lót chuột cỡ lớn", 150_000, 8).await;

        let (status, body) = send(
            &app,
            "GET",
            "/products?q=chu%E1%BB%99t&min_price=100000&max_price=400000&in_stock=true",
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let items: Vec<Product> = serde_json::from_str(&body).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].sku, "K3");

        let (_, limited_body) = send(&app, "GET", "/products?limit=2", None).await;
        let limited: Vec<Product> = serde_json::from_str(&limited_body).unwrap();
        assert_eq!(limited.len(), 2);
    }

    #[tokio::test]
    async fn t05_invalid_query_range_or_type_returns_400() {
        let app = new_app();
        let (s1, _) = send(&app, "GET", "/products?min_price=abc", None).await;
        assert_eq!(s1, StatusCode::BAD_REQUEST);

        let (s2, _) = send(&app, "GET", "/products?min_price=500&max_price=100", None).await;
        assert_eq!(s2, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn t06_static_route_featured_beats_dynamic_id() {
        let app = new_app();
        create_sample(&app, "F1", "Loa", 500_000, 2).await;
        create_sample(&app, "F2", "Hết hàng", 400_000, 0).await;

        let (status, body) = send(&app, "GET", "/products/featured", None).await;
        assert_eq!(status, StatusCode::OK);
        let featured: Vec<Product> = serde_json::from_str(&body).unwrap();
        assert_eq!(featured.len(), 1);
        assert_eq!(featured[0].sku, "F1");
    }

    #[tokio::test]
    async fn t07_head_request_returns_200_with_empty_body() {
        let app = new_app();
        create_sample(&app, "HD-1", "Tai nghe", 800_000, 3).await;
        let (status, body) = send(&app, "HEAD", "/products/1", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.is_empty());
    }

    #[tokio::test]
    async fn t08_missing_product_returns_404_json_envelope() {
        let (status, body) = send(&new_app(), "GET", "/products/99", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let err: ErrorEnvelope = serde_json::from_str(&body).unwrap();
        assert_eq!(err.error, "NOT_FOUND");
    }

    #[tokio::test]
    async fn t09_unknown_route_hits_custom_json_fallback_404() {
        let (status, headers, body) =
            send_with_headers(&new_app(), "GET", "/no-route", &[], None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(headers.get("x-request-id").is_some());
        let err: ErrorEnvelope = serde_json::from_str(&body).unwrap();
        assert_eq!(err.error, "NOT_FOUND");
    }

    #[tokio::test]
    async fn t10_non_numeric_path_param_returns_400() {
        let (status, _) = send(&new_app(), "GET", "/products/abc", None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn t11_malformed_json_syntax_returns_400() {
        let (status, _) = send(&new_app(), "POST", "/products", Some("{name:")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn t12_wrong_json_field_type_returns_422() {
        let (status, _) = send(
            &new_app(),
            "POST",
            "/products",
            Some(r#"{"sku":"A","name":"A","price":"abc","stock":1}"#),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn t13_missing_content_type_returns_415() {
        let req = HttpRequest::builder()
            .method("POST")
            .uri("/products")
            .body(Body::from(r#"{"sku":"A","name":"A","price":10,"stock":1}"#))
            .unwrap();
        let response = new_app().oneshot(req).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }

    #[tokio::test]
    async fn t14_oversized_payload_exceeding_body_limit_returns_413() {
        let state = AppState {
            config: ServiceConfig {
                admin_token: "sec".into(),
                max_body_bytes: 32,
            },
            ..AppState::default()
        };
        let app = app(state);
        let big = format!(
            r#"{{"sku":"BIG","name":"{}","price":10,"stock":1}}"#,
            "x".repeat(64)
        );
        let (status, _) = send(&app, "POST", "/products", Some(&big)).await;
        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[tokio::test]
    async fn t15_business_validation_empty_name_or_zero_price_returns_422() {
        let app = new_app();
        let (s1, body1) = send(
            &app,
            "POST",
            "/products",
            Some(r#"{"sku":"V1","name":"   ","price":100,"stock":1}"#),
        )
        .await;
        assert_eq!(s1, StatusCode::UNPROCESSABLE_ENTITY);
        let err1: ErrorEnvelope = serde_json::from_str(&body1).unwrap();
        assert_eq!(err1.error, "VALIDATION_ERROR");

        let (s2, _) = send(
            &app,
            "POST",
            "/products",
            Some(r#"{"sku":"V2","name":"Valid","price":0,"stock":1}"#),
        )
        .await;
        assert_eq!(s2, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn t16_duplicate_sku_returns_409_conflict() {
        let app = new_app();
        create_sample(&app, "sku-9", "A", 100, 1).await;
        let (status, body) = send(
            &app,
            "POST",
            "/products",
            Some(r#"{"sku":"SKU-9","name":"B","price":200,"stock":2}"#),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        let err: ErrorEnvelope = serde_json::from_str(&body).unwrap();
        assert_eq!(err.error, "CONFLICT");
    }

    #[tokio::test]
    async fn t17_wrong_method_returns_405_with_allow_header() {
        let (status, headers, _) =
            send_with_headers(&new_app(), "POST", "/products/1", &[], None).await;
        assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
        let allow = headers.get(header::ALLOW).unwrap().to_str().unwrap();
        assert!(allow.contains("GET"));
        assert!(allow.contains("PUT"));
        assert!(allow.contains("DELETE"));
    }

    #[tokio::test]
    async fn t18_put_update_with_optimistic_version_and_conflict() {
        let app = new_app();
        create_sample(&app, "U1", "Cũ", 100, 2).await;

        let (status, body) = send(
            &app,
            "PUT",
            "/products/1",
            Some(r#"{"sku":"U1","name":"Mới","price":200,"stock":5,"expected_version":1}"#),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let updated: Product = serde_json::from_str(&body).unwrap();
        assert_eq!(updated.version, 2);
        assert_eq!(updated.name, "Mới");

        let (conflict_status, _) = send(
            &app,
            "PUT",
            "/products/1",
            Some(r#"{"sku":"U1","name":"Ghi đè","price":300,"stock":6,"expected_version":1}"#),
        )
        .await;
        assert_eq!(conflict_status, StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn t19_patch_partial_update_preserves_other_fields() {
        let app = new_app();
        create_sample(&app, "PT1", "Màn hình", 3_000_000, 8).await;

        let (status, body) = send(&app, "PATCH", "/products/1", Some(r#"{"price":2800000}"#)).await;
        assert_eq!(status, StatusCode::OK);
        let patched: Product = serde_json::from_str(&body).unwrap();
        assert_eq!(patched.name, "Màn hình");
        assert_eq!(patched.price, 2_800_000);
        assert_eq!(patched.stock, 8);
        assert_eq!(patched.version, 2);
    }

    #[tokio::test]
    async fn t20_delete_product_returns_204_then_404_on_repeat() {
        let app = new_app();
        create_sample(&app, "D1", "Cáp", 50_000, 3).await;

        let (s1, b1) = send(&app, "DELETE", "/products/1", None).await;
        assert_eq!(s1, StatusCode::NO_CONTENT);
        assert!(b1.is_empty());

        let (s2, _) = send(&app, "DELETE", "/products/1", None).await;
        assert_eq!(s2, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn t21_nested_admin_stats_enforces_401_403_and_200() {
        let app = new_app();
        create_sample(&app, "A1", "SSD", 1_500_000, 7).await;

        let (s_missing, _) = send(&app, "GET", "/admin/stats", None).await;
        assert_eq!(s_missing, StatusCode::UNAUTHORIZED);

        let (s_wrong_scheme, _, _) = send_with_headers(
            &app,
            "GET",
            "/admin/stats",
            &[("authorization", "Basic abc")],
            None,
        )
        .await;
        assert_eq!(s_wrong_scheme, StatusCode::UNAUTHORIZED);

        let (s_forbidden, _, _) = send_with_headers(
            &app,
            "GET",
            "/admin/stats",
            &[("authorization", "Bearer wrong-token")],
            None,
        )
        .await;
        assert_eq!(s_forbidden, StatusCode::FORBIDDEN);

        let (s_ok, _, body) = send_with_headers(
            &app,
            "GET",
            "/admin/stats",
            &[("authorization", "Bearer dev-admin-secret")],
            None,
        )
        .await;
        assert_eq!(s_ok, StatusCode::OK);
        let stats: CatalogStats = serde_json::from_str(&body).unwrap();
        assert_eq!(stats.total_products, 1);
        assert_eq!(stats.total_stock, 7);
        assert_eq!(stats.total_requests, 5);
    }

    #[tokio::test]
    async fn t22_concurrent_requests_produce_unique_ids_and_metrics() {
        let app = new_app();
        let (r1, r2, r3, r4) = tokio::join!(
            send(
                &app,
                "POST",
                "/products",
                Some(r#"{"sku":"C1","name":"P1","price":10,"stock":1}"#)
            ),
            send(
                &app,
                "POST",
                "/products",
                Some(r#"{"sku":"C2","name":"P2","price":20,"stock":2}"#)
            ),
            send(
                &app,
                "POST",
                "/products",
                Some(r#"{"sku":"C3","name":"P3","price":30,"stock":3}"#)
            ),
            send(
                &app,
                "POST",
                "/products",
                Some(r#"{"sku":"C4","name":"P4","price":40,"stock":4}"#)
            ),
        );
        for (status, _) in [&r1, &r2, &r3, &r4] {
            assert_eq!(*status, StatusCode::CREATED);
        }
        let (_, _, stats_body) = send_with_headers(
            &app,
            "GET",
            "/admin/stats",
            &[("authorization", "Bearer dev-admin-secret")],
            None,
        )
        .await;
        let stats: CatalogStats = serde_json::from_str(&stats_body).unwrap();
        assert_eq!(stats.total_products, 4);
        assert_eq!(stats.total_stock, 10);
        assert_eq!(stats.next_id, 4);
        assert_eq!(stats.total_requests, 5);
    }
}
