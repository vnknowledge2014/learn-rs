//! Chương 133 (Capstone V): Giao thức Nhị phân GAPB v1, Auto-Negotiation NDJSON/GAPB,
//! Two-Tier Fast-Path Cache (`RUN-106..108`), TransportModes (0-3 Hot Toggle), RuntimeProfile
//! & Unified `GapGatewayV14`.
//! 100% pure `std`, `#![forbid(unsafe_code)]`, 0 crate ngoài.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

// ============================================================================
// 0. SHA-256 thuần std — Khóa Cache bất biến & Chuỗi Biên lai
// ============================================================================

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const SHA256_H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

/// Hàm băm SHA-256 chuẩn FIPS 180-4 cho Pre-Parse ResponseCache và biên lai.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state = SHA256_H0;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        for (slot, add) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(add);
        }
    }

    let mut out = [0u8; 32];
    for (dst, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *dst = word.to_be_bytes();
    }
    out
}

// ============================================================================
// 1. Giao thức Nhị phân GAPB v1 (`gap-proto/src/wire.rs` Clean-Room Codec)
// ============================================================================

/// Magic bytes 4 byte nhận diện khung nhị phân `GAPB`.
pub const GAPB_MAGIC: [u8; 4] = *b"GAPB";
/// Phiên bản giao thức khung `v1`.
pub const GAPB_VERSION_V1: u8 = 1;
/// Độ dài cố định tiêu đề khung big-endian: 4(magic)+1(ver)+1(flags)+4(len) = 10 byte.
pub const GAPB_HEADER_LEN: usize = 10;
/// Cờ đánh dấu khung chứa lô (`BatchRequest` / `BatchResponse`).
pub const GAPB_FLAG_BATCH: u8 = 0x01;
/// Cờ đánh dấu khung yêu cầu (`Request`).
pub const GAPB_FLAG_REQUEST: u8 = 0x02;
/// Cờ đánh dấu khung phản hồi (`Response`).
pub const GAPB_FLAG_RESPONSE: u8 = 0x04;
/// Mặt nạ mọi bit cờ hợp lệ của `GAPB v1` (`GAP v1.5.1` / M20: từ chối mọi bit dự trữ/lạ).
pub const GAPB_KNOWN_FLAGS_MASK: u8 = GAPB_FLAG_BATCH | GAPB_FLAG_REQUEST | GAPB_FLAG_RESPONSE;
/// Giới hạn mặc định chống phân bổ khổng lồ OOM (4 MiB).
pub const DEFAULT_MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;

/// Yêu cầu GAPB trên đường dây (tương ứng `gap_proto::wire::GapWireRequest`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapWireRequest {
    pub stream_id: u64,
    pub query: String,
    pub operation_name: String,
    pub variables_json: Vec<u8>,
    pub extensions_json: Vec<u8>,
    pub idempotency_key: String,
    pub headers: Vec<(String, String)>,
    pub media_type: String,
}

/// Phản hồi GAPB trên đường dây (`gap_proto::wire::GapWireResponse`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapWireResponse {
    pub stream_id: u64,
    pub status_code: u32,
    pub body_json: Vec<u8>,
    pub content_type: String,
    pub cache_hit: bool,
}

/// Lô nhiều yêu cầu trong một khung nhị phân (`GAPB_FLAG_BATCH | GAPB_FLAG_REQUEST`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapWireBatchRequest {
    pub batch_id: u64,
    pub requests: Vec<GapWireRequest>,
}

/// Lô nhiều phản hồi tương ứng (`GAPB_FLAG_BATCH | GAPB_FLAG_RESPONSE`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapWireBatchResponse {
    pub batch_id: u64,
    pub responses: Vec<GapWireResponse>,
}

/// Gói khung đã giải mã hoàn chỉnh kèm cờ phân loại.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GapWireMessage {
    Request(GapWireRequest),
    Response(GapWireResponse),
    BatchRequest(GapWireBatchRequest),
    BatchResponse(GapWireBatchResponse),
}

/// Định dạng dây nhận diện tự động từ byte mở đầu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireFramingMode {
    Ndjson,
    GapbBinaryV1,
}

/// Lỗi giải mã hoặc thương lượng dây GAPB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireError {
    EmptyInput,
    UnknownFraming,
    TruncatedHeader,
    InvalidMagic([u8; 4]),
    UnsupportedVersion(u8),
    ConflictingFlags(u8),
    FrameTooLarge { len: usize, max: usize },
    TruncatedPayload { expected: usize, actual: usize },
    MalformedPayload(&'static str),
}

fn write_bytes(buf: &mut Vec<u8>, data: &[u8]) {
    buf.extend_from_slice(&(data.len() as u32).to_be_bytes());
    buf.extend_from_slice(data);
}

fn write_str(buf: &mut Vec<u8>, s: &str) {
    write_bytes(buf, s.as_bytes());
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_u8(&mut self) -> Result<u8, WireError> {
        if self.pos >= self.data.len() {
            return Err(WireError::MalformedPayload("unexpected EOF u8"));
        }
        let b = self.data[self.pos];
        self.pos += 1;
        Ok(b)
    }

    fn read_u32(&mut self) -> Result<u32, WireError> {
        if self.pos + 4 > self.data.len() {
            return Err(WireError::MalformedPayload("unexpected EOF u32"));
        }
        let arr: [u8; 4] = self.data[self.pos..self.pos + 4]
            .try_into()
            .map_err(|_| WireError::MalformedPayload("u32 slice"))?;
        self.pos += 4;
        Ok(u32::from_be_bytes(arr))
    }

    fn read_u64(&mut self) -> Result<u64, WireError> {
        if self.pos + 8 > self.data.len() {
            return Err(WireError::MalformedPayload("unexpected EOF u64"));
        }
        let arr: [u8; 8] = self.data[self.pos..self.pos + 8]
            .try_into()
            .map_err(|_| WireError::MalformedPayload("u64 slice"))?;
        self.pos += 8;
        Ok(u64::from_be_bytes(arr))
    }

    fn read_bytes(&mut self) -> Result<Vec<u8>, WireError> {
        let len = self.read_u32()? as usize;
        let end = self
            .pos
            .checked_add(len)
            .ok_or(WireError::MalformedPayload("length overflow"))?;
        if end > self.data.len() {
            return Err(WireError::MalformedPayload(
                "length-prefixed bytes exceed frame",
            ));
        }
        let slice = self.data[self.pos..end].to_vec();
        self.pos = end;
        Ok(slice)
    }

    fn read_str(&mut self) -> Result<String, WireError> {
        let raw = self.read_bytes()?;
        String::from_utf8(raw).map_err(|_| WireError::MalformedPayload("invalid UTF-8 string"))
    }
}

fn encode_req_body(out: &mut Vec<u8>, req: &GapWireRequest) {
    out.extend_from_slice(&req.stream_id.to_be_bytes());
    write_str(out, &req.query);
    write_str(out, &req.operation_name);
    write_bytes(out, &req.variables_json);
    write_bytes(out, &req.extensions_json);
    write_str(out, &req.idempotency_key);
    out.extend_from_slice(&(req.headers.len() as u32).to_be_bytes());
    for (k, v) in &req.headers {
        write_str(out, k);
        write_str(out, v);
    }
    write_str(out, &req.media_type);
}

fn decode_req_body(cur: &mut Cursor<'_>) -> Result<GapWireRequest, WireError> {
    let stream_id = cur.read_u64()?;
    let query = cur.read_str()?;
    let operation_name = cur.read_str()?;
    let variables_json = cur.read_bytes()?;
    let extensions_json = cur.read_bytes()?;
    let idempotency_key = cur.read_str()?;
    let hcount = cur.read_u32()? as usize;
    let mut headers = Vec::with_capacity(hcount.min(256));
    for _ in 0..hcount {
        headers.push((cur.read_str()?, cur.read_str()?));
    }
    let media_type = cur.read_str()?;
    Ok(GapWireRequest {
        stream_id,
        query,
        operation_name,
        variables_json,
        extensions_json,
        idempotency_key,
        headers,
        media_type,
    })
}

fn encode_resp_body(out: &mut Vec<u8>, resp: &GapWireResponse) {
    out.extend_from_slice(&resp.stream_id.to_be_bytes());
    out.extend_from_slice(&resp.status_code.to_be_bytes());
    write_bytes(out, &resp.body_json);
    write_str(out, &resp.content_type);
    out.push(u8::from(resp.cache_hit));
}

fn decode_resp_body(cur: &mut Cursor<'_>) -> Result<GapWireResponse, WireError> {
    let stream_id = cur.read_u64()?;
    let status_code = cur.read_u32()?;
    let body_json = cur.read_bytes()?;
    let content_type = cur.read_str()?;
    let cache_hit = match cur.read_u8()? {
        0 => false,
        1 => true,
        _ => return Err(WireError::MalformedPayload("invalid cache_hit bool byte")),
    };
    Ok(GapWireResponse {
        stream_id,
        status_code,
        body_json,
        content_type,
        cache_hit,
    })
}

/// Đóng gói một `GapWireMessage` thành khung 10-byte header + payload big-endian.
pub fn encode_gapb_frame(
    msg: &GapWireMessage,
    max_frame_bytes: usize,
) -> Result<Vec<u8>, WireError> {
    let mut payload = Vec::new();
    let flags = match msg {
        GapWireMessage::Request(r) => {
            encode_req_body(&mut payload, r);
            GAPB_FLAG_REQUEST
        }
        GapWireMessage::Response(r) => {
            encode_resp_body(&mut payload, r);
            GAPB_FLAG_RESPONSE
        }
        GapWireMessage::BatchRequest(br) => {
            payload.extend_from_slice(&br.batch_id.to_be_bytes());
            payload.extend_from_slice(&(br.requests.len() as u32).to_be_bytes());
            for r in &br.requests {
                encode_req_body(&mut payload, r);
            }
            GAPB_FLAG_BATCH | GAPB_FLAG_REQUEST
        }
        GapWireMessage::BatchResponse(br) => {
            payload.extend_from_slice(&br.batch_id.to_be_bytes());
            payload.extend_from_slice(&(br.responses.len() as u32).to_be_bytes());
            for r in &br.responses {
                encode_resp_body(&mut payload, r);
            }
            GAPB_FLAG_BATCH | GAPB_FLAG_RESPONSE
        }
    };

    if payload.len() > max_frame_bytes {
        return Err(WireError::FrameTooLarge {
            len: payload.len(),
            max: max_frame_bytes,
        });
    }

    let mut frame = Vec::with_capacity(GAPB_HEADER_LEN + payload.len());
    frame.extend_from_slice(&GAPB_MAGIC);
    frame.push(GAPB_VERSION_V1);
    frame.push(flags);
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

/// Giải mã và kiểm tra biên chặt chẽ một khung `GAPB` v1 (trả về thông điệp và số byte đã đọc).
pub fn decode_gapb_frame(
    bytes: &[u8],
    max_frame_bytes: usize,
) -> Result<(GapWireMessage, usize), WireError> {
    if bytes.len() < GAPB_HEADER_LEN {
        return Err(WireError::TruncatedHeader);
    }
    let magic: [u8; 4] = bytes[0..4].try_into().expect("4 bytes");
    if magic != GAPB_MAGIC {
        return Err(WireError::InvalidMagic(magic));
    }
    let version = bytes[4];
    if version != GAPB_VERSION_V1 {
        return Err(WireError::UnsupportedVersion(version));
    }
    let flags = bytes[5];
    if (flags & !GAPB_KNOWN_FLAGS_MASK) != 0 {
        return Err(WireError::ConflictingFlags(flags));
    }
    let has_req = (flags & GAPB_FLAG_REQUEST) != 0;
    let has_resp = (flags & GAPB_FLAG_RESPONSE) != 0;
    let is_batch = (flags & GAPB_FLAG_BATCH) != 0;
    if (has_req && has_resp) || (!has_req && !has_resp) {
        return Err(WireError::ConflictingFlags(flags));
    }

    let len = u32::from_be_bytes(bytes[6..10].try_into().expect("4 bytes")) as usize;
    if len == 0 {
        return Err(WireError::MalformedPayload("empty frame payload"));
    }
    if len > max_frame_bytes {
        return Err(WireError::FrameTooLarge {
            len,
            max: max_frame_bytes,
        });
    }
    let total = GAPB_HEADER_LEN
        .checked_add(len)
        .ok_or(WireError::FrameTooLarge {
            len: usize::MAX,
            max: max_frame_bytes,
        })?;
    if bytes.len() < total {
        return Err(WireError::TruncatedPayload {
            expected: len,
            actual: bytes.len() - GAPB_HEADER_LEN,
        });
    }

    let mut cur = Cursor::new(&bytes[GAPB_HEADER_LEN..total]);
    let msg = match (has_req, is_batch) {
        (true, false) => GapWireMessage::Request(decode_req_body(&mut cur)?),
        (false, false) => GapWireMessage::Response(decode_resp_body(&mut cur)?),
        (true, true) => {
            let batch_id = cur.read_u64()?;
            let count = cur.read_u32()? as usize;
            let mut requests = Vec::with_capacity(count.min(4096));
            for _ in 0..count {
                requests.push(decode_req_body(&mut cur)?);
            }
            GapWireMessage::BatchRequest(GapWireBatchRequest { batch_id, requests })
        }
        (false, true) => {
            let batch_id = cur.read_u64()?;
            let count = cur.read_u32()? as usize;
            let mut responses = Vec::with_capacity(count.min(4096));
            for _ in 0..count {
                responses.push(decode_resp_body(&mut cur)?);
            }
            GapWireMessage::BatchResponse(GapWireBatchResponse {
                batch_id,
                responses,
            })
        }
    };
    if cur.pos != cur.data.len() {
        return Err(WireError::MalformedPayload("trailing bytes inside frame"));
    }
    Ok((msg, total))
}

/// Tự động thương lượng định dạng ngay ở byte đầu tiên trên cùng một socket (`{` = NDJSON, `GAPB` = nhị phân).
pub fn auto_negotiate_framing(peek: &[u8]) -> Result<WireFramingMode, WireError> {
    if peek.is_empty() {
        return Err(WireError::EmptyInput);
    }
    if peek[0] == b'{' {
        return Ok(WireFramingMode::Ndjson);
    }
    if peek.len() >= 4 && peek[0..4] == GAPB_MAGIC {
        return Ok(WireFramingMode::GapbBinaryV1);
    }
    Err(WireError::UnknownFraming)
}

/// Phiên client hỗ trợ Pipelining (`uds_gapb_pipelined_16`) khớp phản hồi không đồng bộ theo `stream_id`.
#[derive(Debug, Default)]
pub struct PipelinedStreamTracker {
    pending: BTreeMap<u64, String>,
    completed: BTreeMap<u64, GapWireResponse>,
}

impl PipelinedStreamTracker {
    /// Tạo tracker mới.
    pub fn new() -> Self {
        Self::default()
    }

    /// Đăng ký một `stream_id` đang chờ phản hồi.
    pub fn register_inflight(&mut self, req: &GapWireRequest) -> Result<(), &'static str> {
        if self.pending.contains_key(&req.stream_id) {
            return Err("duplicate inflight stream_id");
        }
        self.pending
            .insert(req.stream_id, req.operation_name.clone());
        Ok(())
    }

    /// Ghi nhận phản hồi tới bất kể thứ tự hoàn tất trên socket.
    pub fn complete(&mut self, resp: GapWireResponse) -> Result<String, &'static str> {
        let op = self
            .pending
            .remove(&resp.stream_id)
            .ok_or("unsolicited or duplicate response stream_id")?;
        self.completed.insert(resp.stream_id, resp);
        Ok(op)
    }

    /// Số phản hồi đã hoàn tất khớp đúng yêu cầu gốc.
    pub fn completed_count(&self) -> usize {
        self.completed.len()
    }

    /// Số yêu cầu còn đang chờ.
    pub fn inflight_count(&self) -> usize {
        self.pending.len()
    }
}

// ============================================================================
// 2. Two-Tier Fast-Path Cache (`RUN-106..108`): OperationCache & ResponseCache
// ============================================================================

/// Metadata thao tác đã được parse và chuẩn hóa sẵn trong Tier-1 (`OperationCache`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedOperationPlan {
    pub operation_name: String,
    pub is_mutation: bool,
    pub generation: u64,
    pub required_role: String,
    pub canonical_cost: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct OpCacheKey {
    tenant_id: String,
    generation: u64,
    operation_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct RespCacheKey {
    tenant_id: String,
    principal_role: String,
    generation: u64,
    wire_sha256: [u8; 32],
}

/// Hàng cached phản hồi nguyên bytes ở Tier-2 (`ResponseCache` — bỏ qua parser khi trúng SHA-256).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedWirePayload {
    pub status_code: u32,
    pub body_json: Vec<u8>,
    pub content_type: String,
}

/// Kiến trúc bộ nhớ đệm 2 tầng chuẩn GAP M17:
/// - Tier-1 `OperationCache`: bỏ qua bước parse lại văn bản truy vấn;
/// - Tier-2 `ResponseCache`: khóa SHA-256 trước-parse cô lập tuyệt đối theo `(tenant, role, gen)`.
#[derive(Debug, Default)]
pub struct TwoTierFastPathCache {
    op_cache: BTreeMap<OpCacheKey, CachedOperationPlan>,
    resp_cache: BTreeMap<RespCacheKey, CachedWirePayload>,
    pub tier1_hits: u64,
    pub tier2_hits: u64,
    pub misses: u64,
}

impl TwoTierFastPathCache {
    /// Tạo cache hai tầng rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Đưa một kế hoạch thao tác đã biên dịch vào Tier-1.
    pub fn put_operation_plan(&mut self, tenant_id: &str, plan: CachedOperationPlan) {
        self.op_cache.insert(
            OpCacheKey {
                tenant_id: tenant_id.to_string(),
                generation: plan.generation,
                operation_name: plan.operation_name.clone(),
            },
            plan,
        );
    }

    /// Tra cứu Tier-1.
    pub fn get_operation_plan(
        &mut self,
        tenant_id: &str,
        generation: u64,
        operation_name: &str,
    ) -> Option<&CachedOperationPlan> {
        let key = OpCacheKey {
            tenant_id: tenant_id.to_string(),
            generation,
            operation_name: operation_name.to_string(),
        };
        let found = self.op_cache.get(&key);
        if found.is_some() {
            self.tier1_hits += 1;
        }
        found
    }

    /// Tra cứu Pre-Parse `ResponseCache` (Tier-2) bằng hàm băm SHA-256 của khung dây thô,
    /// kèm ranh giới cô lập `(tenant_id, principal_role, generation)`.
    pub fn get_pre_parse_response(
        &mut self,
        tenant_id: &str,
        principal_role: &str,
        generation: u64,
        raw_request_bytes: &[u8],
    ) -> Option<CachedWirePayload> {
        let key = RespCacheKey {
            tenant_id: tenant_id.to_string(),
            principal_role: principal_role.to_string(),
            generation,
            wire_sha256: sha256(raw_request_bytes),
        };
        match self.resp_cache.get(&key).cloned() {
            Some(v) => {
                self.tier2_hits += 1;
                Some(v)
            }
            None => {
                self.misses += 1;
                None
            }
        }
    }

    /// Chỉ lưu vào Tier-2 khi thao tác **KHÔNG phải Mutation** và phản hồi thành công (`200`).
    pub fn put_pre_parse_response(
        &mut self,
        tenant_id: &str,
        principal_role: &str,
        generation: u64,
        is_mutation: bool,
        raw_request_bytes: &[u8],
        payload: CachedWirePayload,
    ) -> bool {
        if is_mutation || payload.status_code != 200 {
            return false;
        }
        let key = RespCacheKey {
            tenant_id: tenant_id.to_string(),
            principal_role: principal_role.to_string(),
            generation,
            wire_sha256: sha256(raw_request_bytes),
        };
        self.resp_cache.insert(key, payload);
        true
    }

    /// Hủy sạch cache của các thế hệ cũ hơn `active_generation`.
    pub fn invalidate_stale_generations(&mut self, active_generation: u64) {
        self.op_cache
            .retain(|k, _| k.generation == active_generation);
        self.resp_cache
            .retain(|k, _| k.generation == active_generation);
    }
}

// ============================================================================
// 3. TransportModes (0-3 Hot Toggle) & RuntimeProfile (Thread-Per-Core vs WorkStealing)
// ============================================================================

/// Bốn kênh truyền tải có thể bật/tắt nóng (`0..=3` kênh hoạt động đồng thời).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportKind {
    Http11KeepAlive,
    UdsGapb,
    SharedMemoryRing,
    SseSubscriptions,
}

/// Quản lý các kênh đang bật: cho phép chạy từ `0` (in-process thuần thư viện) đến `3` kênh (giới hạn).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportModes {
    active: BTreeSet<TransportKind>,
    max_concurrent_transports: usize,
}

impl Default for TransportModes {
    fn default() -> Self {
        Self::new()
    }
}

impl TransportModes {
    /// Khởi tạo với 0 kênh ngoài (chế độ nhúng nội tiến trình).
    pub fn new() -> Self {
        Self {
            active: BTreeSet::new(),
            max_concurrent_transports: 3,
        }
    }

    /// Bật nóng một kênh truyền tải nếu chưa vượt trần `3` kênh.
    pub fn enable(&mut self, kind: TransportKind) -> Result<usize, &'static str> {
        if self.active.contains(&kind) {
            return Ok(self.active.len());
        }
        if self.active.len() >= self.max_concurrent_transports {
            return Err("exceeded maximum 3 active transport modes");
        }
        self.active.insert(kind);
        Ok(self.active.len())
    }

    /// Tắt nóng một kênh mà không dừng Gateway hay phá trạng thái thế hệ hiện tại.
    pub fn disable(&mut self, kind: TransportKind) -> usize {
        self.active.remove(&kind);
        self.active.len()
    }

    /// Số lượng kênh đang mở (`0..=3`).
    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    /// Kiểm tra một kênh có đang bật hay không.
    pub fn is_enabled(&self, kind: TransportKind) -> bool {
        self.active.contains(&kind)
    }
}

/// Mô hình thực thi: Work-Stealing đa dụng hoặc Thread-Per-Core chia shard (M17: 4 shards -> 23,544.5 ops/s).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeProfile {
    WorkStealing { worker_threads: usize },
    ThreadPerCore { shards: usize },
}

impl RuntimeProfile {
    /// Chọn shard cố định cho `tenant_id` (FNV-1a 64-bit tất định tránh lock chéo core).
    pub fn route_shard(&self, tenant_id: &str) -> usize {
        match *self {
            Self::WorkStealing { .. } => 0,
            Self::ThreadPerCore { shards } => {
                let s = shards.max(1);
                let mut hash = 0xcbf2_9ce4_8422_2325u64;
                for &b in tenant_id.as_bytes() {
                    hash ^= u64::from(b);
                    hash = hash.wrapping_mul(0x0100_0000_01b3);
                }
                (hash as usize) % s
            }
        }
    }
}

// ============================================================================
// 4. Execution Tier Priority (CUA-015) & Unified `GapGatewayV14` (GAP v1.5.0)
// ============================================================================

/// Thứ bậc ưu tiên thực thi của `gap-route` theo M19 (`CUA-015`):
/// Structured API/SQL/gRPC/CLI > W3C WebMCP > Browser AX > Computer AX > Screenshot fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExecutionTier {
    StructuredApi,
    WebMcp,
    BrowserAx,
    ComputerAx,
    ScreenshotFallback,
}

/// Chọn ứng cử viên có bậc ưu tiên cao nhất (giá trị `Ord` nhỏ nhất); hòa bậc thì chọn theo tên tăng dần tất định.
pub fn select_preferred_tier(
    candidates: &[(String, ExecutionTier)],
) -> Option<(&str, ExecutionTier)> {
    candidates
        .iter()
        .min_by(|(name_a, tier_a), (name_b, tier_b)| {
            tier_a.cmp(tier_b).then_with(|| name_a.cmp(name_b))
        })
        .map(|(name, tier)| (name.as_str(), *tier))
}

/// Cổng điều tiết backpressure cho số request đang xử lý đồng thời (`GAP v1.5.1` / M20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayAdmission {
    max_inflight: usize,
    inflight: usize,
}

impl GatewayAdmission {
    pub fn new(max_inflight: usize) -> Self {
        Self {
            max_inflight: max_inflight.max(1),
            inflight: 0,
        }
    }

    pub fn try_acquire(&mut self) -> Result<(), &'static str> {
        if self.inflight >= self.max_inflight {
            return Err("gateway overloaded: max_inflight reached");
        }
        self.inflight += 1;
        Ok(())
    }

    pub fn release(&mut self) {
        self.inflight = self.inflight.saturating_sub(1);
    }

    pub fn inflight(&self) -> usize {
        self.inflight
    }
}

/// Kiểm soát trần kích thước phản hồi theo bất biến `RUN-060` (`GAP v1.5.1` / M20).
pub fn enforce_max_response_bytes(body: &[u8], max_bytes: usize) -> Result<(), WireError> {
    if body.len() > max_bytes {
        return Err(WireError::FrameTooLarge {
            len: body.len(),
            max: max_bytes,
        });
    }
    Ok(())
}

/// Kiểm tra cô lập tenant hai lớp (`RequestContext::try_new`, M20 `bench/gapbench` `m17`):
/// cả `principal_tenant`, `request_tenant` lẫn `snapshot_tenant` đều phải khớp chính xác và khác rỗng.
pub fn check_snapshot_tenant_isolation(
    principal_tenant: &str,
    request_tenant: &str,
    snapshot_tenant: &str,
) -> Result<(), &'static str> {
    if principal_tenant.is_empty()
        || request_tenant.is_empty()
        || snapshot_tenant.is_empty()
        || principal_tenant != request_tenant
        || principal_tenant != snapshot_tenant
    {
        return Err("cross-tenant snapshot mismatch");
    }
    Ok(())
}

/// Bắt buộc `Idempotency-Key` khác rỗng cho mọi đột biến `Mutation` (`GAP v1.5.1` / M20).
pub fn validate_mutation_idempotency(
    is_mutation: bool,
    idempotency_key: &str,
) -> Result<(), &'static str> {
    if is_mutation && idempotency_key.trim().is_empty() {
        return Err("mutation requires non-empty Idempotency-Key");
    }
    Ok(())
}

/// Lịch sử xử lý của một phiên giao dịch qua `GapGatewayV14`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchReceipt {
    pub stream_id: u64,
    pub shard_id: usize,
    pub framing: WireFramingMode,
    pub fast_path_tier: &'static str,
    pub entry_hash: [u8; 32],
}

/// Cổng Unified `GapGatewayV14` hợp nhất:
/// Framing (`GAPB` v1 / NDJSON), Two-Tier Cache, Cedar Forbid/Permit/Tenant Isolation,
/// Mutation Fail-Closed, Live UI Bypass (`CUA-014`), Chained SHA-256 Receipt & Hot-Toggle Transports.
pub struct GapGatewayV14 {
    pub active_generation: u64,
    pub transports: TransportModes,
    pub profile: RuntimeProfile,
    pub cache: TwoTierFastPathCache,
    forbidden_ops: BTreeSet<(String, String)>, // (role, op)
    permitted_ops: BTreeSet<(String, String)>, // (role, op)
    live_ui_ops: BTreeSet<String>,
    ledger_head: [u8; 32],
    pub receipt_count: u64,
}

impl GapGatewayV14 {
    /// Khởi tạo Gateway với cấu hình runtime và thế hệ đầu tiên.
    pub fn new(active_generation: u64, profile: RuntimeProfile) -> Self {
        Self {
            active_generation,
            transports: TransportModes::new(),
            profile,
            cache: TwoTierFastPathCache::new(),
            forbidden_ops: BTreeSet::new(),
            permitted_ops: BTreeSet::new(),
            live_ui_ops: BTreeSet::new(),
            ledger_head: sha256(b"GAP_CAPSTONE_V_GENESIS"),
            receipt_count: 0,
        }
    }

    /// Đánh dấu thao tác là truy vấn UI/screenshot trực tiếp — cấm đọc/ghi `ResponseCache` (`CUA-007`, `CUA-014`).
    pub fn mark_live_ui_op(&mut self, op_name: &str) {
        self.live_ui_ops.insert(op_name.to_string());
    }

    /// Kiểm tra xem thao tác có thuộc nhóm UI trực tiếp hay không (theo danh sách đăng ký hoặc tiền tố `browser.`/`computer.`).
    pub fn is_live_ui_op(&self, op_name: &str) -> bool {
        self.live_ui_ops.contains(op_name)
            || op_name.starts_with("browser.")
            || op_name.starts_with("computer.")
    }

    /// Đăng ký luật cho phép hoặc phủ quyết (Forbid luôn ưu tiên cao hơn Permit).
    pub fn grant_role_op(&mut self, role: &str, op_name: &str, is_mutation: bool) {
        self.permitted_ops
            .insert((role.to_string(), op_name.to_string()));
        self.cache.put_operation_plan(
            "*",
            CachedOperationPlan {
                operation_name: op_name.to_string(),
                is_mutation,
                generation: self.active_generation,
                required_role: role.to_string(),
                canonical_cost: 10,
            },
        );
    }

    /// Đặt luật phủ quyết Cedar `Forbid`.
    pub fn forbid_role_op(&mut self, role: &str, op_name: &str) {
        self.forbidden_ops
            .insert((role.to_string(), op_name.to_string()));
    }

    /// Chuyển thế hệ schema và vô hiệu hóa toàn bộ cache cũ.
    pub fn advance_generation(&mut self, new_generation: u64) {
        self.active_generation = new_generation;
        self.cache.invalidate_stale_generations(new_generation);
    }

    fn append_receipt(&mut self, tenant: &str, role: &str, op: &str, ok: bool) -> [u8; 32] {
        self.receipt_count += 1;
        let mut raw = Vec::new();
        raw.extend_from_slice(&self.receipt_count.to_le_bytes());
        raw.extend_from_slice(&self.ledger_head);
        raw.extend_from_slice(tenant.as_bytes());
        raw.push(b'|');
        raw.extend_from_slice(role.as_bytes());
        raw.push(b'|');
        raw.extend_from_slice(op.as_bytes());
        raw.push(u8::from(ok));
        self.ledger_head = sha256(&raw);
        self.ledger_head
    }

    /// Xử lý một yêu cầu nhị phân `GAPB` v1 đầu vào, chạy đủ Fast-Path & Zero-Trust Guard.
    pub fn handle_raw_gapb(
        &mut self,
        tenant_id: &str,
        principal_tenant: &str,
        role: &str,
        raw_bytes: &[u8],
    ) -> Result<(Vec<u8>, DispatchReceipt), WireError> {
        let framing = auto_negotiate_framing(raw_bytes)?;
        if framing != WireFramingMode::GapbBinaryV1 {
            return Err(WireError::UnknownFraming);
        }

        // Cô lập tenant cứng trước cả bước tra cứu ResponseCache!
        if tenant_id.is_empty() || tenant_id != principal_tenant {
            let entry_hash = self.append_receipt(tenant_id, role, "tenant_violation", false);
            let resp = GapWireResponse {
                stream_id: 0,
                status_code: 403,
                body_json: b"{\"error\":\"tenant_isolation\"}".to_vec(),
                content_type: "application/json".into(),
                cache_hit: false,
            };
            let encoded =
                encode_gapb_frame(&GapWireMessage::Response(resp), DEFAULT_MAX_FRAME_BYTES)?;
            return Ok((
                encoded,
                DispatchReceipt {
                    stream_id: 0,
                    shard_id: self.profile.route_shard(tenant_id),
                    framing,
                    fast_path_tier: "denied-tenant",
                    entry_hash,
                },
            ));
        }

        // Tier-2 Fast-Path: Pre-Parse ResponseCache (bỏ qua parser nếu trúng SHA-256 cùng tenant/role/gen),
        // ngoại trừ thao tác UI trực tiếp (`CUA-007`, `CUA-014`) luôn bỏ qua cache.
        if let Some(hit) =
            self.cache
                .get_pre_parse_response(tenant_id, role, self.active_generation, raw_bytes)
        {
            let (msg, _) = decode_gapb_frame(raw_bytes, DEFAULT_MAX_FRAME_BYTES)?;
            let req = match msg {
                GapWireMessage::Request(r) => r,
                _ => return Err(WireError::MalformedPayload("expected single request")),
            };
            if !self.is_live_ui_op(&req.operation_name) {
                let entry_hash = self.append_receipt(tenant_id, role, &req.operation_name, true);
                let resp = GapWireResponse {
                    stream_id: req.stream_id,
                    status_code: hit.status_code,
                    body_json: hit.body_json,
                    content_type: hit.content_type,
                    cache_hit: true,
                };
                let encoded =
                    encode_gapb_frame(&GapWireMessage::Response(resp), DEFAULT_MAX_FRAME_BYTES)?;
                return Ok((
                    encoded,
                    DispatchReceipt {
                        stream_id: req.stream_id,
                        shard_id: self.profile.route_shard(tenant_id),
                        framing,
                        fast_path_tier: "tier2-preparse-hit",
                        entry_hash,
                    },
                ));
            }
        }

        // Cache Miss hoặc Live UI Bypass -> Decode khung và thực thi kiểm tra quyền + Tier-1 plan.
        let (msg, _) = decode_gapb_frame(raw_bytes, DEFAULT_MAX_FRAME_BYTES)?;
        let req = match msg {
            GapWireMessage::Request(r) => r,
            _ => return Err(WireError::MalformedPayload("expected single request")),
        };

        let key_pair = (role.to_string(), req.operation_name.clone());
        let allowed =
            !self.forbidden_ops.contains(&key_pair) && self.permitted_ops.contains(&key_pair);

        let shard_id = self.profile.route_shard(tenant_id);
        if !allowed {
            let entry_hash = self.append_receipt(tenant_id, role, &req.operation_name, false);
            let resp = GapWireResponse {
                stream_id: req.stream_id,
                status_code: 403,
                body_json: b"{\"error\":\"cedar_denied\"}".to_vec(),
                content_type: "application/json".into(),
                cache_hit: false,
            };
            let encoded =
                encode_gapb_frame(&GapWireMessage::Response(resp), DEFAULT_MAX_FRAME_BYTES)?;
            return Ok((
                encoded,
                DispatchReceipt {
                    stream_id: req.stream_id,
                    shard_id,
                    framing,
                    fast_path_tier: "denied-policy",
                    entry_hash,
                },
            ));
        }

        let is_mutation = req.query.trim_start().starts_with("mutation");
        let is_live_ui = self.is_live_ui_op(&req.operation_name);
        let tier_label = if is_live_ui {
            "live-ui-bypass"
        } else if self
            .cache
            .get_operation_plan("*", self.active_generation, &req.operation_name)
            .is_some()
        {
            "tier1-op-plan-hit"
        } else {
            "cold-parse"
        };

        let body_json = format!(
            "{{\"ok\":true,\"op\":\"{}\",\"shard\":{},\"gen\":{}}}",
            req.operation_name, shard_id, self.active_generation
        )
        .into_bytes();

        if !is_live_ui {
            self.cache.put_pre_parse_response(
                tenant_id,
                role,
                self.active_generation,
                is_mutation,
                raw_bytes,
                CachedWirePayload {
                    status_code: 200,
                    body_json: body_json.clone(),
                    content_type: "application/json".into(),
                },
            );
        }

        let entry_hash = self.append_receipt(tenant_id, role, &req.operation_name, true);
        let resp = GapWireResponse {
            stream_id: req.stream_id,
            status_code: 200,
            body_json,
            content_type: "application/json".into(),
            cache_hit: false,
        };
        let encoded = encode_gapb_frame(&GapWireMessage::Response(resp), DEFAULT_MAX_FRAME_BYTES)?;
        Ok((
            encoded,
            DispatchReceipt {
                stream_id: req.stream_id,
                shard_id,
                framing,
                fast_path_tier: tier_label,
                entry_hash,
            },
        ))
    }
}

fn main() {
    let mut gw = GapGatewayV14::new(1, RuntimeProfile::ThreadPerCore { shards: 4 });
    let _ = gw.transports.enable(TransportKind::Http11KeepAlive);
    let _ = gw.transports.enable(TransportKind::UdsGapb);
    gw.grant_role_op("agent", "orders.get", false);

    let req = GapWireRequest {
        stream_id: 7,
        query: "query { orders { id } }".into(),
        operation_name: "orders.get".into(),
        variables_json: b"{}".to_vec(),
        extensions_json: vec![],
        idempotency_key: "req-7".into(),
        headers: vec![("x-tenant".into(), "acme".into())],
        media_type: "application/json".into(),
    };
    let wire = encode_gapb_frame(&GapWireMessage::Request(req), DEFAULT_MAX_FRAME_BYTES).unwrap();
    let (_, r1) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
    let (_, r2) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
    println!(
        "GAP v1.4.0 Capstone | header={}B | transports={}/3 | pass1={} | pass2={} | receipts={}",
        GAPB_HEADER_LEN,
        gw.transports.active_count(),
        r1.fast_path_tier,
        r2.fast_path_tier,
        gw.receipt_count
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_req(stream_id: u64, op: &str, query: &str) -> GapWireRequest {
        GapWireRequest {
            stream_id,
            query: query.into(),
            operation_name: op.into(),
            variables_json: b"{\"limit\":10}".to_vec(),
            extensions_json: b"{}".to_vec(),
            idempotency_key: format!("idem-{stream_id}"),
            headers: vec![("x-trace".into(), "t1".into())],
            media_type: "application/json".into(),
        }
    }

    #[test]
    fn test_gapb_header_layout_is_exact_10_bytes_big_endian() {
        let req = sample_req(1, "op.a", "query { a }");
        let frame =
            encode_gapb_frame(&GapWireMessage::Request(req), DEFAULT_MAX_FRAME_BYTES).unwrap();
        assert_eq!(&frame[0..4], b"GAPB");
        assert_eq!(frame[4], 1);
        assert_eq!(frame[5], GAPB_FLAG_REQUEST);
        let declared_len = u32::from_be_bytes(frame[6..10].try_into().unwrap()) as usize;
        assert_eq!(declared_len + GAPB_HEADER_LEN, frame.len());
    }

    #[test]
    fn test_gapb_request_roundtrip() {
        let req = sample_req(42, "orders.list", "query { orders }");
        let frame = encode_gapb_frame(
            &GapWireMessage::Request(req.clone()),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        let (decoded, used) = decode_gapb_frame(&frame, DEFAULT_MAX_FRAME_BYTES).unwrap();
        assert_eq!(used, frame.len());
        assert_eq!(decoded, GapWireMessage::Request(req));
    }

    #[test]
    fn test_gapb_response_roundtrip() {
        let resp = GapWireResponse {
            stream_id: 42,
            status_code: 200,
            body_json: b"{\"ok\":true}".to_vec(),
            content_type: "application/json".into(),
            cache_hit: true,
        };
        let frame = encode_gapb_frame(
            &GapWireMessage::Response(resp.clone()),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        let (decoded, _) = decode_gapb_frame(&frame, DEFAULT_MAX_FRAME_BYTES).unwrap();
        assert_eq!(decoded, GapWireMessage::Response(resp));
    }

    #[test]
    fn test_gapb_batch_request_and_response_flags() {
        let batch_req = GapWireBatchRequest {
            batch_id: 9001,
            requests: vec![
                sample_req(1, "a", "query{a}"),
                sample_req(2, "b", "query{b}"),
            ],
        };
        let f1 = encode_gapb_frame(
            &GapWireMessage::BatchRequest(batch_req.clone()),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        assert_eq!(f1[5], GAPB_FLAG_BATCH | GAPB_FLAG_REQUEST);
        let (d1, _) = decode_gapb_frame(&f1, DEFAULT_MAX_FRAME_BYTES).unwrap();
        assert_eq!(d1, GapWireMessage::BatchRequest(batch_req));

        let batch_resp = GapWireBatchResponse {
            batch_id: 9001,
            responses: vec![GapWireResponse {
                stream_id: 1,
                status_code: 200,
                body_json: b"1".to_vec(),
                content_type: "application/json".into(),
                cache_hit: false,
            }],
        };
        let f2 = encode_gapb_frame(
            &GapWireMessage::BatchResponse(batch_resp.clone()),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        assert_eq!(f2[5], GAPB_FLAG_BATCH | GAPB_FLAG_RESPONSE);
        let (d2, _) = decode_gapb_frame(&f2, DEFAULT_MAX_FRAME_BYTES).unwrap();
        assert_eq!(d2, GapWireMessage::BatchResponse(batch_resp));
    }

    #[test]
    fn test_gapb_rejects_bad_magic_version_flags_and_size() {
        let mut frame = encode_gapb_frame(
            &GapWireMessage::Request(sample_req(1, "x", "y")),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();

        let mut bad_magic = frame.clone();
        bad_magic[0] = b'X';
        assert!(matches!(
            decode_gapb_frame(&bad_magic, DEFAULT_MAX_FRAME_BYTES),
            Err(WireError::InvalidMagic(_))
        ));

        let mut bad_ver = frame.clone();
        bad_ver[4] = 9;
        assert_eq!(
            decode_gapb_frame(&bad_ver, DEFAULT_MAX_FRAME_BYTES),
            Err(WireError::UnsupportedVersion(9))
        );

        let mut bad_flags = frame.clone();
        bad_flags[5] = GAPB_FLAG_REQUEST | GAPB_FLAG_RESPONSE;
        assert_eq!(
            decode_gapb_frame(&bad_flags, DEFAULT_MAX_FRAME_BYTES),
            Err(WireError::ConflictingFlags(0x06))
        );

        frame[5] = 0; // thiếu cả request lẫn response
        assert_eq!(
            decode_gapb_frame(&frame, DEFAULT_MAX_FRAME_BYTES),
            Err(WireError::ConflictingFlags(0))
        );
    }

    #[test]
    fn test_gapb_rejects_oversized_frame_and_truncation() {
        let req = sample_req(1, "x", &"a".repeat(200));
        assert!(matches!(
            encode_gapb_frame(&GapWireMessage::Request(req.clone()), 64),
            Err(WireError::FrameTooLarge { .. })
        ));
        let ok_frame = encode_gapb_frame(&GapWireMessage::Request(req), 4096).unwrap();
        assert!(matches!(
            decode_gapb_frame(&ok_frame, 64),
            Err(WireError::FrameTooLarge { .. })
        ));
        assert_eq!(
            decode_gapb_frame(&ok_frame[..5], 4096),
            Err(WireError::TruncatedHeader)
        );
        assert!(matches!(
            decode_gapb_frame(&ok_frame[..ok_frame.len() - 1], 4096),
            Err(WireError::TruncatedPayload { .. })
        ));
    }

    #[test]
    fn test_auto_negotiate_ndjson_vs_gapb_vs_garbage() {
        assert_eq!(
            auto_negotiate_framing(b"{\"id\":1}\n"),
            Ok(WireFramingMode::Ndjson)
        );
        let gapb =
            encode_gapb_frame(&GapWireMessage::Request(sample_req(1, "a", "b")), 4096).unwrap();
        assert_eq!(
            auto_negotiate_framing(&gapb),
            Ok(WireFramingMode::GapbBinaryV1)
        );
        assert_eq!(auto_negotiate_framing(&[]), Err(WireError::EmptyInput));
        assert_eq!(
            auto_negotiate_framing(b"GET / HTTP/1.1"),
            Err(WireError::UnknownFraming)
        );
    }

    #[test]
    fn test_pipelined_16_out_of_order_completion() {
        let mut tracker = PipelinedStreamTracker::new();
        for id in 1..=16u64 {
            tracker
                .register_inflight(&sample_req(id, &format!("op-{id}"), "query{x}"))
                .unwrap();
        }
        assert_eq!(tracker.inflight_count(), 16);
        // Phản hồi về theo thứ tự đảo ngược!
        for id in (1..=16u64).rev() {
            let op = tracker
                .complete(GapWireResponse {
                    stream_id: id,
                    status_code: 200,
                    body_json: b"{}".to_vec(),
                    content_type: "application/json".into(),
                    cache_hit: false,
                })
                .unwrap();
            assert_eq!(op, format!("op-{id}"));
        }
        assert_eq!(tracker.inflight_count(), 0);
        assert_eq!(tracker.completed_count(), 16);
    }

    #[test]
    fn test_pipelined_rejects_duplicate_and_unsolicited_stream() {
        let mut tracker = PipelinedStreamTracker::new();
        let req = sample_req(5, "op", "q");
        tracker.register_inflight(&req).unwrap();
        assert!(tracker.register_inflight(&req).is_err());
        assert!(
            tracker
                .complete(GapWireResponse {
                    stream_id: 999,
                    status_code: 200,
                    body_json: vec![],
                    content_type: "application/json".into(),
                    cache_hit: false,
                })
                .is_err()
        );
    }

    #[test]
    fn test_two_tier_cache_isolates_tenants_roles_and_generations() {
        let mut cache = TwoTierFastPathCache::new();
        let wire = b"raw-wire-req";
        assert!(cache.put_pre_parse_response(
            "acme",
            "admin",
            1,
            false,
            wire,
            CachedWirePayload {
                status_code: 200,
                body_json: b"\"secret-acme\"".to_vec(),
                content_type: "application/json".into(),
            }
        ));

        // Đúng (tenant, role, gen) -> hit
        assert!(
            cache
                .get_pre_parse_response("acme", "admin", 1, wire)
                .is_some()
        );
        // Khác tenant -> miss
        assert!(
            cache
                .get_pre_parse_response("globex", "admin", 1, wire)
                .is_none()
        );
        // Khác role -> miss
        assert!(
            cache
                .get_pre_parse_response("acme", "guest", 1, wire)
                .is_none()
        );
        // Khác generation -> miss
        assert!(
            cache
                .get_pre_parse_response("acme", "admin", 2, wire)
                .is_none()
        );
    }

    #[test]
    fn test_two_tier_cache_never_caches_mutations_or_errors() {
        let mut cache = TwoTierFastPathCache::new();
        assert!(!cache.put_pre_parse_response(
            "acme",
            "admin",
            1,
            true, // mutation
            b"req",
            CachedWirePayload {
                status_code: 200,
                body_json: b"{}".to_vec(),
                content_type: "application/json".into(),
            }
        ));
        assert!(!cache.put_pre_parse_response(
            "acme",
            "admin",
            1,
            false,
            b"req2",
            CachedWirePayload {
                status_code: 500,
                body_json: b"{}".to_vec(),
                content_type: "application/json".into(),
            }
        ));
    }

    #[test]
    fn test_two_tier_cache_invalidate_stale_generations() {
        let mut cache = TwoTierFastPathCache::new();
        cache.put_operation_plan(
            "acme",
            CachedOperationPlan {
                operation_name: "op1".into(),
                is_mutation: false,
                generation: 1,
                required_role: "agent".into(),
                canonical_cost: 5,
            },
        );
        cache.put_operation_plan(
            "acme",
            CachedOperationPlan {
                operation_name: "op1".into(),
                is_mutation: false,
                generation: 2,
                required_role: "agent".into(),
                canonical_cost: 5,
            },
        );
        cache.invalidate_stale_generations(2);
        assert!(cache.get_operation_plan("acme", 1, "op1").is_none());
        assert!(cache.get_operation_plan("acme", 2, "op1").is_some());
    }

    #[test]
    fn test_transport_modes_0_to_3_hot_toggle() {
        let mut tm = TransportModes::new();
        assert_eq!(tm.active_count(), 0);
        assert_eq!(tm.enable(TransportKind::Http11KeepAlive), Ok(1));
        assert_eq!(tm.enable(TransportKind::Http11KeepAlive), Ok(1)); // idempotent
        assert_eq!(tm.enable(TransportKind::UdsGapb), Ok(2));
        assert_eq!(tm.enable(TransportKind::SseSubscriptions), Ok(3));
        assert!(tm.enable(TransportKind::SharedMemoryRing).is_err());

        assert_eq!(tm.disable(TransportKind::SseSubscriptions), 2);
        assert!(!tm.is_enabled(TransportKind::SseSubscriptions));
        assert_eq!(tm.enable(TransportKind::SharedMemoryRing), Ok(3));
    }

    #[test]
    fn test_runtime_profile_shard_routing_deterministic() {
        let tpc = RuntimeProfile::ThreadPerCore { shards: 4 };
        let s1 = tpc.route_shard("acme");
        let s2 = tpc.route_shard("acme");
        assert_eq!(s1, s2);
        assert!(s1 < 4);

        let ws = RuntimeProfile::WorkStealing { worker_threads: 4 };
        assert_eq!(ws.route_shard("acme"), 0);
    }

    #[test]
    fn test_gateway_v14_end_to_end_cache_progression() {
        let mut gw = GapGatewayV14::new(1, RuntimeProfile::ThreadPerCore { shards: 4 });
        gw.grant_role_op("agent", "orders.get", false);

        let wire = encode_gapb_frame(
            &GapWireMessage::Request(sample_req(10, "orders.get", "query { orders }")),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();

        let (raw1, rec1) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        assert_eq!(rec1.fast_path_tier, "tier1-op-plan-hit");
        let (msg1, _) = decode_gapb_frame(&raw1, DEFAULT_MAX_FRAME_BYTES).unwrap();
        assert!(matches!(
            msg1,
            GapWireMessage::Response(GapWireResponse {
                status_code: 200,
                cache_hit: false,
                ..
            })
        ));

        // Lượt 2 cùng byte dây -> hit Tier-2 Pre-Parse ResponseCache!
        let (raw2, rec2) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        assert_eq!(rec2.fast_path_tier, "tier2-preparse-hit");
        let (msg2, _) = decode_gapb_frame(&raw2, DEFAULT_MAX_FRAME_BYTES).unwrap();
        assert!(matches!(
            msg2,
            GapWireMessage::Response(GapWireResponse {
                status_code: 200,
                cache_hit: true,
                ..
            })
        ));
    }

    #[test]
    fn test_gateway_v14_cross_tenant_denied_and_never_hits_cache() {
        let mut gw = GapGatewayV14::new(1, RuntimeProfile::ThreadPerCore { shards: 4 });
        gw.grant_role_op("agent", "orders.get", false);
        let wire = encode_gapb_frame(
            &GapWireMessage::Request(sample_req(1, "orders.get", "query { o }")),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        let _ = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        let (raw_bad, rec_bad) = gw
            .handle_raw_gapb("acme", "globex", "agent", &wire)
            .unwrap();
        assert_eq!(rec_bad.fast_path_tier, "denied-tenant");
        let (msg, _) = decode_gapb_frame(&raw_bad, DEFAULT_MAX_FRAME_BYTES).unwrap();
        assert!(matches!(
            msg,
            GapWireMessage::Response(GapWireResponse {
                status_code: 403,
                cache_hit: false,
                ..
            })
        ));
    }

    #[test]
    fn test_gateway_v14_forbid_blocks_even_permitted_op() {
        let mut gw = GapGatewayV14::new(1, RuntimeProfile::WorkStealing { worker_threads: 2 });
        gw.grant_role_op("agent", "orders.delete", true);
        gw.forbid_role_op("agent", "orders.delete");

        let wire = encode_gapb_frame(
            &GapWireMessage::Request(sample_req(2, "orders.delete", "mutation { del }")),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        let (raw, rec) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        assert_eq!(rec.fast_path_tier, "denied-policy");
        let (msg, _) = decode_gapb_frame(&raw, DEFAULT_MAX_FRAME_BYTES).unwrap();
        assert!(matches!(
            msg,
            GapWireMessage::Response(GapWireResponse {
                status_code: 403,
                ..
            })
        ));
    }

    #[test]
    fn test_gateway_v14_mutation_never_cached_across_identical_calls() {
        let mut gw = GapGatewayV14::new(1, RuntimeProfile::ThreadPerCore { shards: 4 });
        gw.grant_role_op("agent", "wallet.credit", true);
        let wire = encode_gapb_frame(
            &GapWireMessage::Request(sample_req(3, "wallet.credit", "mutation { credit }")),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        let (_, r1) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        let (_, r2) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        assert_ne!(r1.fast_path_tier, "tier2-preparse-hit");
        assert_ne!(r2.fast_path_tier, "tier2-preparse-hit");
    }

    #[test]
    fn test_gateway_v14_generation_advance_invalidates_tier2_cache() {
        let mut gw = GapGatewayV14::new(1, RuntimeProfile::ThreadPerCore { shards: 4 });
        gw.grant_role_op("agent", "orders.get", false);
        let wire = encode_gapb_frame(
            &GapWireMessage::Request(sample_req(11, "orders.get", "query { o }")),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        let _ = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        let (_, hit) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        assert_eq!(hit.fast_path_tier, "tier2-preparse-hit");

        gw.advance_generation(2);
        let (_, miss) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        assert_eq!(miss.fast_path_tier, "cold-parse");
    }

    #[test]
    fn test_gateway_v14_rejects_ndjson_on_binary_endpoint() {
        let mut gw = GapGatewayV14::new(1, RuntimeProfile::WorkStealing { worker_threads: 2 });
        assert_eq!(
            gw.handle_raw_gapb("acme", "acme", "agent", b"{\"query\":\"x\"}"),
            Err(WireError::UnknownFraming)
        );
    }

    #[test]
    fn test_gateway_v14_cold_parse_when_unregistered_plan_still_enforces_permit() {
        let mut gw = GapGatewayV14::new(1, RuntimeProfile::ThreadPerCore { shards: 2 });
        gw.permitted_ops
            .insert(("agent".into(), "metrics.ping".into()));
        let wire = encode_gapb_frame(
            &GapWireMessage::Request(sample_req(20, "metrics.ping", "query { ping }")),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        let (_, rec) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        assert_eq!(rec.fast_path_tier, "cold-parse");
    }

    #[test]
    fn test_gateway_v14_receipt_chain_advances_every_call() {
        let mut gw = GapGatewayV14::new(1, RuntimeProfile::ThreadPerCore { shards: 4 });
        gw.grant_role_op("agent", "orders.get", false);
        let wire = encode_gapb_frame(
            &GapWireMessage::Request(sample_req(1, "orders.get", "query { o }")),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        let (_, r1) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        let (_, r2) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        assert_ne!(r1.entry_hash, r2.entry_hash);
        assert_eq!(gw.receipt_count, 2);
    }

    #[test]
    fn test_sha256_vector_empty_and_abc() {
        assert_eq!(sha256(b"")[0], 0xe3);
        assert_eq!(sha256(b"abc")[0], 0xba);
    }

    #[test]
    fn test_gapb_rejects_trailing_junk_bytes() {
        let mut frame = encode_gapb_frame(
            &GapWireMessage::Request(sample_req(1, "a", "b")),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        // Kéo dài payload declared length thêm 1 byte rác ở cuối.
        frame.push(0x99);
        let old_len = u32::from_be_bytes(frame[6..10].try_into().unwrap());
        frame[6..10].copy_from_slice(&(old_len + 1).to_be_bytes());
        assert_eq!(
            decode_gapb_frame(&frame, DEFAULT_MAX_FRAME_BYTES),
            Err(WireError::MalformedPayload("trailing bytes inside frame"))
        );
    }

    #[test]
    fn test_gapb_rejects_invalid_utf8_in_query() {
        let req = sample_req(1, "a", "valid");
        let mut frame =
            encode_gapb_frame(&GapWireMessage::Request(req), DEFAULT_MAX_FRAME_BYTES).unwrap();
        // Vị trí ngay sau stream_id(8B) + query_len(4B) là byte đầu chuỗi query -> chèn 0xFF (UTF-8 invalid).
        frame[GAPB_HEADER_LEN + 8 + 4] = 0xff;
        assert_eq!(
            decode_gapb_frame(&frame, DEFAULT_MAX_FRAME_BYTES),
            Err(WireError::MalformedPayload("invalid UTF-8 string"))
        );
    }

    #[test]
    fn test_gapb_rejects_invalid_cache_hit_byte() {
        let resp = GapWireResponse {
            stream_id: 1,
            status_code: 200,
            body_json: b"{}".to_vec(),
            content_type: "application/json".into(),
            cache_hit: true,
        };
        let mut frame =
            encode_gapb_frame(&GapWireMessage::Response(resp), DEFAULT_MAX_FRAME_BYTES).unwrap();
        let last = frame.len() - 1;
        frame[last] = 7;
        assert_eq!(
            decode_gapb_frame(&frame, DEFAULT_MAX_FRAME_BYTES),
            Err(WireError::MalformedPayload("invalid cache_hit bool byte"))
        );
    }

    #[test]
    fn test_gapb_empty_headers_and_extensions_roundtrip() {
        let req = GapWireRequest {
            stream_id: 0,
            query: String::new(),
            operation_name: String::new(),
            variables_json: vec![],
            extensions_json: vec![],
            idempotency_key: String::new(),
            headers: vec![],
            media_type: String::new(),
        };
        let frame = encode_gapb_frame(
            &GapWireMessage::Request(req.clone()),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        let (decoded, _) = decode_gapb_frame(&frame, DEFAULT_MAX_FRAME_BYTES).unwrap();
        assert_eq!(decoded, GapWireMessage::Request(req));
    }

    #[test]
    fn test_decode_multi_frame_stream_sequentially() {
        let f1 =
            encode_gapb_frame(&GapWireMessage::Request(sample_req(1, "a", "q1")), 4096).unwrap();
        let f2 =
            encode_gapb_frame(&GapWireMessage::Request(sample_req(2, "b", "q2")), 4096).unwrap();
        let mut stream = Vec::new();
        stream.extend_from_slice(&f1);
        stream.extend_from_slice(&f2);

        let (m1, n1) = decode_gapb_frame(&stream, 4096).unwrap();
        let (m2, n2) = decode_gapb_frame(&stream[n1..], 4096).unwrap();
        assert_eq!(n1 + n2, stream.len());
        assert!(matches!(m1, GapWireMessage::Request(r) if r.stream_id == 1));
        assert!(matches!(m2, GapWireMessage::Request(r) if r.stream_id == 2));
    }

    #[test]
    fn test_runtime_profile_shard_distribution_non_degenerate() {
        let tpc = RuntimeProfile::ThreadPerCore { shards: 4 };
        let shards: BTreeSet<usize> = [
            "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "acme", "globex",
        ]
        .iter()
        .map(|t| tpc.route_shard(t))
        .collect();
        assert!(shards.len() >= 2);
    }

    #[test]
    fn test_two_tier_cache_counters_track_hits_and_misses() {
        let mut cache = TwoTierFastPathCache::new();
        assert!(cache.get_pre_parse_response("t", "r", 1, b"w").is_none());
        cache.put_pre_parse_response(
            "t",
            "r",
            1,
            false,
            b"w",
            CachedWirePayload {
                status_code: 200,
                body_json: b"1".to_vec(),
                content_type: "application/json".into(),
            },
        );
        assert!(cache.get_pre_parse_response("t", "r", 1, b"w").is_some());
        assert_eq!(cache.misses, 1);
        assert_eq!(cache.tier2_hits, 1);
    }

    #[test]
    fn test_auto_negotiate_partial_gapb_header_returns_unknown() {
        assert_eq!(
            auto_negotiate_framing(b"GAP"),
            Err(WireError::UnknownFraming)
        );
    }

    #[test]
    fn test_gateway_mutation_bypasses_tier2_even_with_identical_role_tenant() {
        let mut gw = GapGatewayV14::new(3, RuntimeProfile::ThreadPerCore { shards: 4 });
        gw.grant_role_op("writer", "doc.create", true);
        let wire = encode_gapb_frame(
            &GapWireMessage::Request(sample_req(55, "doc.create", "   mutation { create }")),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        let (out1, rec1) = gw.handle_raw_gapb("t9", "t9", "writer", &wire).unwrap();
        let (msg1, _) = decode_gapb_frame(&out1, DEFAULT_MAX_FRAME_BYTES).unwrap();
        assert_eq!(rec1.fast_path_tier, "tier1-op-plan-hit");
        assert!(matches!(
            msg1,
            GapWireMessage::Response(GapWireResponse {
                status_code: 200,
                cache_hit: false,
                ..
            })
        ));
    }

    #[test]
    fn test_cua015_execution_tier_priority_order() {
        assert!(ExecutionTier::StructuredApi < ExecutionTier::WebMcp);
        assert!(ExecutionTier::WebMcp < ExecutionTier::BrowserAx);
        assert!(ExecutionTier::BrowserAx < ExecutionTier::ComputerAx);
        assert!(ExecutionTier::ComputerAx < ExecutionTier::ScreenshotFallback);

        let all = vec![
            ("vision.snap".to_string(), ExecutionTier::ScreenshotFallback),
            ("computer.click".to_string(), ExecutionTier::ComputerAx),
            ("browser.ax_tree".to_string(), ExecutionTier::BrowserAx),
            ("webmcp.search".to_string(), ExecutionTier::WebMcp),
            ("api.orders".to_string(), ExecutionTier::StructuredApi),
        ];
        assert_eq!(
            select_preferred_tier(&all),
            Some(("api.orders", ExecutionTier::StructuredApi))
        );
    }

    #[test]
    fn test_cua015_execution_tier_tie_breaks_deterministically() {
        let candidates = vec![
            ("zeta.webmcp".to_string(), ExecutionTier::WebMcp),
            ("alpha.webmcp".to_string(), ExecutionTier::WebMcp),
            ("desktop.ax".to_string(), ExecutionTier::ComputerAx),
        ];
        assert_eq!(
            select_preferred_tier(&candidates),
            Some(("alpha.webmcp", ExecutionTier::WebMcp))
        );
        assert_eq!(select_preferred_tier(&[]), None);
    }

    #[test]
    fn test_cua014_browser_and_computer_prefixes_bypass_response_cache() {
        let mut gw = GapGatewayV14::new(4, RuntimeProfile::ThreadPerCore { shards: 4 });
        gw.grant_role_op("cua_agent", "browser.snapshot", false);
        gw.grant_role_op("cua_agent", "computer.screenshot", false);

        for op in ["browser.snapshot", "computer.screenshot"] {
            let wire = encode_gapb_frame(
                &GapWireMessage::Request(sample_req(9, op, "query { ui }")),
                DEFAULT_MAX_FRAME_BYTES,
            )
            .unwrap();
            let (out1, rec1) = gw
                .handle_raw_gapb("acme", "acme", "cua_agent", &wire)
                .unwrap();
            let (out2, rec2) = gw
                .handle_raw_gapb("acme", "acme", "cua_agent", &wire)
                .unwrap();
            assert_eq!(rec1.fast_path_tier, "live-ui-bypass");
            assert_eq!(rec2.fast_path_tier, "live-ui-bypass");
            assert!(
                gw.cache
                    .get_pre_parse_response("acme", "cua_agent", 4, &wire)
                    .is_none()
            );
            for raw in [out1, out2] {
                let (msg, _) = decode_gapb_frame(&raw, DEFAULT_MAX_FRAME_BYTES).unwrap();
                assert!(matches!(
                    msg,
                    GapWireMessage::Response(GapWireResponse {
                        status_code: 200,
                        cache_hit: false,
                        ..
                    })
                ));
            }
        }
    }

    #[test]
    fn test_cua014_explicit_mark_live_ui_op_ignores_prepopulated_cache() {
        let mut gw = GapGatewayV14::new(2, RuntimeProfile::ThreadPerCore { shards: 4 });
        gw.grant_role_op("agent", "desktop.capture_window", false);
        gw.mark_live_ui_op("desktop.capture_window");

        let wire = encode_gapb_frame(
            &GapWireMessage::Request(sample_req(12, "desktop.capture_window", "query { w }")),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        // Giả lập một mục cache bị bơm sẵn cho cùng SHA-256 khung dây.
        gw.cache.put_pre_parse_response(
            "acme",
            "agent",
            2,
            false,
            &wire,
            CachedWirePayload {
                status_code: 200,
                body_json: b"{\"stale\":true}".to_vec(),
                content_type: "application/json".into(),
            },
        );

        let (out, rec) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        assert_eq!(rec.fast_path_tier, "live-ui-bypass");
        let (msg, _) = decode_gapb_frame(&out, DEFAULT_MAX_FRAME_BYTES).unwrap();
        match msg {
            GapWireMessage::Response(resp) => {
                assert!(!resp.cache_hit);
                assert!(String::from_utf8_lossy(&resp.body_json).contains("\"gen\":2"));
                assert!(!String::from_utf8_lossy(&resp.body_json).contains("stale"));
            }
            other => panic!("expected Response, got {other:?}"),
        }
    }

    #[test]
    fn test_cua014_live_ui_op_still_enforces_cedar_forbid() {
        let mut gw = GapGatewayV14::new(5, RuntimeProfile::ThreadPerCore { shards: 4 });
        gw.grant_role_op("agent", "computer.click", false);
        gw.forbid_role_op("agent", "computer.click");

        let wire = encode_gapb_frame(
            &GapWireMessage::Request(sample_req(18, "computer.click", "query { click }")),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        let (out, rec) = gw.handle_raw_gapb("acme", "acme", "agent", &wire).unwrap();
        assert_eq!(rec.fast_path_tier, "denied-policy");
        let (msg, _) = decode_gapb_frame(&out, DEFAULT_MAX_FRAME_BYTES).unwrap();
        assert!(matches!(
            msg,
            GapWireMessage::Response(GapWireResponse {
                status_code: 403,
                cache_hit: false,
                ..
            })
        ));
    }

    #[test]
    fn test_m20_gapb_rejects_unknown_reserved_flag_bits() {
        let valid = encode_gapb_frame(
            &GapWireMessage::Request(sample_req(1, "ping", "query { ping }")),
            DEFAULT_MAX_FRAME_BYTES,
        )
        .unwrap();
        for bad_flags in [0x08u8, 0x10, 0x80, 0xFF, 0x0A, 0x01] {
            let mut mutated = valid.clone();
            mutated[5] = bad_flags;
            assert_eq!(
                decode_gapb_frame(&mutated, DEFAULT_MAX_FRAME_BYTES),
                Err(WireError::ConflictingFlags(bad_flags)),
                "must reject flag byte {bad_flags:#x}"
            );
        }
    }

    #[test]
    fn test_m20_gapb_rejects_zero_length_payload() {
        let mut frame = Vec::from(GAPB_MAGIC);
        frame.push(GAPB_VERSION_V1);
        frame.push(GAPB_FLAG_REQUEST);
        frame.extend_from_slice(&0u32.to_be_bytes());
        assert_eq!(
            decode_gapb_frame(&frame, DEFAULT_MAX_FRAME_BYTES),
            Err(WireError::MalformedPayload("empty frame payload"))
        );
    }

    #[test]
    fn test_m20_cursor_read_bytes_overflow_safe() {
        let buf = [0xFFu8, 0xFF, 0xFF, 0xFF];
        let mut cur = Cursor::new(&buf);
        assert!(cur.read_bytes().is_err());
    }

    #[test]
    fn test_m20_gateway_admission_backpressure() {
        let mut adm = GatewayAdmission::new(2);
        assert_eq!(adm.try_acquire(), Ok(()));
        assert_eq!(adm.try_acquire(), Ok(()));
        assert!(adm.try_acquire().is_err());
        assert_eq!(adm.inflight(), 2);
        adm.release();
        assert_eq!(adm.inflight(), 1);
        assert_eq!(adm.try_acquire(), Ok(()));
    }

    #[test]
    fn test_m20_enforce_max_response_bytes_run060() {
        assert_eq!(enforce_max_response_bytes(b"ok", 2), Ok(()));
        assert_eq!(
            enforce_max_response_bytes(b"abc", 2),
            Err(WireError::FrameTooLarge { len: 3, max: 2 })
        );
    }

    #[test]
    fn test_m20_snapshot_tenant_and_mutation_idempotency_guards() {
        assert_eq!(
            check_snapshot_tenant_isolation("acme", "acme", "acme"),
            Ok(())
        );
        assert!(check_snapshot_tenant_isolation("acme", "acme", "globex").is_err());
        assert!(check_snapshot_tenant_isolation("acme", "globex", "acme").is_err());
        assert!(check_snapshot_tenant_isolation("", "", "").is_err());
        assert_eq!(validate_mutation_idempotency(false, ""), Ok(()));
        assert_eq!(validate_mutation_idempotency(true, "idem-1"), Ok(()));
        assert!(validate_mutation_idempotency(true, "   ").is_err());
    }
}
