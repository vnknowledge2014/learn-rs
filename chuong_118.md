# Chương 118: Xây Dựng OpenSEO Từ Đầu — Bộ Tách HTML Không DOM, Monoid Kiểm Toán, Đồ Thị Liên Kết & Đánh Giá Hiển Thị AI GEO (Building OpenSEO from Scratch: Zero-DOM Streaming Audit, Link-Graph Cycles & AI Visibility GEO)

> **Phạm vi clean-room & ranh giới bài học:** Chương này phân tích và tái tạo từ số không các thành phần lõi của **OpenSEO** (`every-app/open-seo` v0.1.34 tại commit `67c22388ece0ed8a7cdc0ea99120875263459a53`, kết hợp `SourceMap` và `RenderDiff` từ dự án Rust `TahaHachana/OpenSEO` tại commit `dc68a977c781ebcc1d068d8a2b9f793e9db3e8cf`) bằng **100% Rust 2024 thuần `std`** và `#![forbid(unsafe_code)]`. Toàn bộ crate `code/ch118` chạy **offline và tất định 100%**: không mở socket HTTP, không truy vấn DNS thật, không đọc/ghi đĩa thật và không gọi API trả phí ngoài Internet. Mọi thao tác mạng và thời gian đều đi qua `MockSiteFixture`, `MockDnsResolver` và `VirtualClock`.

---

## 1. Giới thiệu, phạm vi clean-room & mục tiêu học tập

Nếu các chương trước xây dựng lõi tác tử lập trình (OpenCode, Oh-My-OpenCode, OpenCode Rune, Pi, Oh-My-Pi), thì **Chương 118** mở rộng sang một **tác tử miền dữ liệu thực tế**: một trình kiểm toán kỹ thuật SEO toàn trang kết hợp đánh giá khả năng xuất hiện thương hiệu trong câu trả lời của mô hình ngôn ngữ lớn — thường gọi là **GEO (Generative Engine Optimization)**.

Tại sao một công cụ kiểm toán trang web và GEO lại là bài toán tuyệt vời cho **Rust 2024 + Lập trình hàm (Functional Programming)**?

**Bộ tách HTML không DOM (`O(1)` bộ nhớ):** Trong `every-app/open-seo`, trình phân tích DOM (`cheerio`/`parse5`) ngốn bộ nhớ gấp 5–10 lần HTML gốc và dễ tràn RAM trên worker 128 MB, nên giải pháp thực tế là máy trạng thái gập một lượt (`Iterator::fold`).

**Vị nhóm kiểm toán lũy đẳng (`AuditReport`):** Quy trình kiểm toán phân tán phải chịu được chạy lại (retry) mà không nhân đôi lỗi hoặc trừ điểm sức khỏe hai lần (kế thừa đại số từ [Chương 13–20](chuong_13.md)).

**Đồ thị liên kết giàu bất biến (`SiteGraph`):** Chuyển hướng, liên kết gãy và trang mồ côi dễ phát sinh dương tính giả nếu bỏ sót chu trình không đầu, loại nhầm trang 403 WAF hoặc quét mồ côi khi crawl chưa trọn vẹn.

**GEO giữ offset UTF-8 & `NullableSum`:** Che URL/email trên tiếng Việt có dấu phải bảo toàn byte offset gốc và tách rạch ròi `None` ("không có dữ liệu") khỏi `Some(0)` ("đo được bằng 0").

> Tham chiếu liên chương: kiến thức đại số Monoid và *Parse, Don't Validate* nằm ở [Chương 18–20](chuong_18.md); kỹ thuật bóc tách văn bản và chỉ mục tìm kiếm nằm ở [Chương 30](chuong_30.md) và [Chương 88](chuong_88.md). Chương này nâng các nguyên lý đó lên hệ thống kiểm toán web và MCP JSON-RPC hoàn chỉnh.

### Mục tiêu học tập

Sau khi hoàn thành chương này, bạn có thể:

1. Xây Newtype `SafePublicUrl` chống SSRF từng hop, chặn DNS rebinding và khóa phạm vi credential `CrawlerAccess`.
2. Cài đặt bộ phân tích `robots.txt` chuẩn RFC 9309 và bộ đọc XML sitemap đệ quy theo ngân sách.
3. Dựng `HtmlTokenIter` kết hợp `Iterator::fold` không DOM và `SourceMap` ánh xạ dòng/cột ký tự UTF-8.
4. Thiết kế 37 biến thể `AuditIssueType`, vị nhóm giao hoán lũy đẳng `AuditReport` và `RenderDiff::compare`.
5. Cài đặt `SiteGraph` bắt trùng lặp, chu trình redirect không đầu, liên kết gãy và trang mồ côi.
6. Vận hành `FrontierState` chống đói sitemap và `ThrottleState` 429 theo hàm thuần `(State, Event) -> (State, Vec<Effect>)`.
7. Triển khai GEO `ai_mention_spans`, vị nhóm `NullableSum`, bộ định tuyến `dispatch_mcp` và báo cáo Markdown/HTML tự chứa.

---

## 2. Hình tượng hóa đời sống & kiến trúc tổng thể

Hãy hình dung một **đoàn thanh tra kiểm toán tòa nhà và thống kê báo chí** làm việc theo kỷ luật nghiêm ngặt:

1. **Trạm kiểm soát cổng từng chặng (`SafePublicUrl` + `CrawlerAccess`):** Trước khi bước qua bất kỳ cánh cửa nào — kể cả cửa chuyển tiếp (`301`/`302`) — thanh tra kiểm tra lại địa chỉ xem có dẫn vào phòng kỹ thuật nội bộ (`10.x`, `169.254.169.254`, `::ffff:127.0.0.1`) không. Thẻ ra vào đặc biệt (`CrawlerAccess`) chỉ đưa cho đúng tòa nhà gốc qua hành lang HTTPS bảo mật; hễ rẽ sang tên miền khác là lập tức thu thẻ lại.
2. **Đọc tài liệu qua khe hẹp một lượt (`HtmlTokenIter` + `AnalyzerAcc`):** Thay vì dỡ cả nghìn bức tường giấy để dựng mô hình 3D trong phòng nhỏ (gây tràn RAM), thanh tra đứng ở băng chuyền đọc từng thẻ lướt qua, ghi nhớ vài bộ đếm O(1) trên tay (đang ở trong thẻ `<svg>` hay `<body>`, đang mở thẻ `<a>` nào) và đánh dấu dòng/cột lỗi ngay lúc đọc (`SourceMap`).
3. **Sổ ghi chép tự khử trùng lặp (`AuditReport` Monoid):** Nếu hai tổ thanh tra kiểm tra trùng một tầng hoặc hệ thống chạy lại bước dở dang, khi ghép hai cuốn sổ lại bằng phép cộng hợp nhất, cùng một lỗi trên cùng một trang tự gộp làm một — điểm sức khỏe tòa nhà không bao giờ bị trừ hai lần cho một lỗ hổng.
4. **Sổ phân luồng chống tắc (`FrontierState`):** Khi đi theo hành lang khám phá từng căn phòng mới (đo độ sâu nhấp chuột), đoàn luôn giữ lại đủ vé dự phòng cho danh sách phòng trọng yếu đã niêm yết từ trước (`sitemap`), nhờ thế dù hành lang có dãy phòng gương lặp vô tận (tag archive), danh sách sitemap cũng không bao giờ bị bỏ đói.
5. **Phân tích trích dẫn truyền thông (`ai_mention_spans` & `NullableSum`):** Khi đọc bài tổng hợp của AI, nhà phân tích dán băng che lên mọi đường link và địa chỉ email trước (để tên miền trong URL không bị đếm nhầm là lời khen) nhưng vẫn giữ nguyên số thứ tự ký tự gốc; đồng thời phân biệt rõ đối thủ "không đo được số liệu" (`None`, loại khỏi mẫu số) với đối thủ "đo được 0 lần nhắc" (`Some(0)`).

```text
  [ Vỏ Mệnh Lệnh Tất Định: MockSiteFixture · MockDnsResolver · VirtualClock · McpRequest ]
               │  HttpResponse / FrontierEvent / McpToolCall              ▲ Vec<FrontierEffect> / McpPayload
               ▼                                                          │
  ┌─────────────────────────────────────────────────────────────────────────────────────────────────┐
  │                         LÕI THUẦN HÀM OPENSEO (`#![forbid(unsafe_code)]`)                       │
  │                                                                                                 │
  │  Bước 1: SafePublicUrl (SSRF hop-by-hop) ─▶ RobotsRules (RFC 9309) ─▶ discover_urls (Sitemap)   │
  │  Bước 2: HtmlTokenIter ─▶ Iterator::fold(AnalyzerAcc) + SourceMap ─▶ PageAnalysis               │
  │  Bước 3: run_page_reporters (37 AuditIssueType) ─▶ AuditReport Monoid ⊕ RenderDiff::compare     │
  │  Bước 4: SiteGraph ─▶ duplicates, headed+headless redirects, broken links, gated orphans        │
  │  Bước 5: step_frontier(FrontierState, FrontierEvent) ⊕ ThrottleState (429 backoff & cap 3/2h)   │
  │  Bước 6: ai_mention_spans (mask + fold dấu Việt + offset map) ─▶ NullableSum Share of Voice     │
  │  Bước 7: dispatch_mcp ─▶ JSON-RPC 2.0 + render_markdown_report / render_html_report             │
  └─────────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 3. Bóc tách mã nguồn thật & bản chất Lập trình hàm

Bảng dưới đây đối chiếu trực tiếp từng tệp và biểu tượng đã kiểm chứng trong `every-app/open-seo` (`v0.1.34`) và `TahaHachana/OpenSEO` sang cấu trúc đại số và hàm thuần túy trong `code/ch118`:

| Phân hệ trong OpenSEO thật | Đường dẫn & biểu tượng nguồn thật | Mô hình hóa Rust 2024 + FP trong `code/ch118` |
|---|---|---|
| **Chính sách URL & SSRF** | `src/server/lib/audit/url-policy.ts` (`isCrawlableUrl`, `isPrivateIpv4`, `isPrivateIpv6`, `parseMappedIpv4FromIpv6`, `resolveStartUrlRedirects`), `src/shared/crawler-access.ts` (`crawlerHeadersFor`) | Newtype bất biến `SafePublicUrl` (*Parse, Don't Validate*) với `parse` (có kiểm tra `DnsResolver` chống DNS rebinding) và `parse_crawlable`; `resolve_start_url_redirects` kiểm tra lại từng hop và hạ quyền `CrawlerAccess`. |
| **Discovery & Robots** | `src/server/lib/audit/discovery.ts` (`parseRobotsTxt`, `discoverUrls`, `MAX_ROBOTS_TXT_BYTES`, `MAX_SITEMAP_DEPTH/DOCS/BYTES`), `src/shared/audit-exclude-paths.ts` (`matchesPattern`) | `RobotsRules::parse` giới hạn 500 KiB, ưu tiên nhóm `OpenSEO-Audit` trên `*`, matcher tuyến tính `match_path_pattern`; `discover_urls` dùng giới hạn `SitemapLimits` và lọc cùng origin. |
| **Tách HTML không DOM** | `src/server/lib/audit/page-analyzer.ts` (`analyzeHtml`, `NON_CONTENT_TAGS`, `BLOCK_TAGS`, `APP_ROOT_IDS`, `countWords`), `TahaHachana/OpenSEO`: `src/source.rs` (`SourceMap`, `Position`) | `HtmlTokenIter` phát luồng `HtmlEvent` với chế độ raw text cho `<script>`/`<style>`, gập một lượt `Iterator::fold` qua `AnalyzerAcc`; `SourceMap` tính `line`/`column` theo ký tự Unicode. |
| **Đại số lỗi & RenderDiff** | `src/shared/audit-issues.ts` (33 `AUDIT_ISSUE_TYPES`), `issues/page-reporters.ts` (`runPageReporters`), `TahaHachana/OpenSEO`: `src/render.rs` (`RenderDiff::compare`) | Enum `AuditIssueType` (37 biến thể: 33 + 4 quy tắc bổ trợ + bảng `const fn descriptor`), `AuditReport` tạo **Vị nhóm giao hoán lũy đẳng** (`BTreeSet<Finding>` + đồng cấu `SeverityCounts`/`PenaltySum`), `RenderDiff::compare` nén khoảng trắng. |
| **Đồ thị liên kết** | `src/server/lib/audit/issues/multipage-checks.ts` (`findDuplicates`, `findRedirectChainsAndLoops`), `features/audit/scratchpad-sql.ts` (`BROKEN_LINKS_SQL`, `ORPHAN_PAGES_SQL`) | `SiteGraph` trên `BTreeMap`/`BTreeSet`: loại trừ `noindex`/canonicalized, phát hiện chuỗi bậc vào 0 + chu trình không đầu ở lượt 2, lọc mục tiêu `FetchClass::Blocked` khỏi broken links, khóa orphan trên crawl hoàn tất. |
| **Frontier & Throttle 429** | `src/server/features/audit/AuditScratchpad.ts` (`claimChunk`, `FRONTIER_CLAIM_SQL`), `src/server/lib/audit/crawl-throttle.ts` (`CrawlThrottleState`, `parseRetryAfterMs`) | Bộ chuyển trạng thái thuần `(FrontierState, FrontierEvent) -> (FrontierState, Vec<FrontierEffect>)` giữ ngân sách cho `in_sitemap`, nâng cấp click depth khi gặp link, và giảm tốc/dừng mạch 429 qua `ThrottleState`. |
| **GEO & Share of Voice** | `src/server/features/ai-visibility/services/aiVisibilityMatching.ts` (`aiMentionSpans`, `matchAiBrand`, `aiPromptIsBranded`), `ai-search/services/shareOfVoice.ts` (`sumNullable`, `computeShareOfVoice`) | `mask_urls_and_emails` bảo toàn vị trí, `fold_diacritics_with_offsets` xử lý cả NFC tiếng Việt và NFD tổ hợp, lọc span bị bao trùm; vị nhóm `NullableSum` (`Option<u64>`) tách biệt `None` với `Some(0)`. |
| **MCP Server & Báo cáo** | `src/server/mcp/server.ts` (`registerOpenSeoTools`), `tools/site-audit-tools.ts`, `tools/get-report-format.ts`, `report-format.md` | Bộ định tuyến `dispatch_mcp(req: McpRequest) -> Result<McpPayload, McpError>` kiểm tra tham số & credit render JS, `render_json_rpc_response` và xuất báo cáo Markdown/HTML khép kín. |

---

## 4. Mô hình dữ liệu & Bất biến trước thuật toán

### 4.1. Newtype `SafePublicUrl` và biên bảo mật `CrawlerAccess`

Nếu đại diện URL bằng `String` trần, mọi hàm phía sau đều phải đoán xem chuỗi ấy đã qua lọc SSRF hay chưa. `SafePublicUrl` khóa chặt trường `canonical` ở trạng thái riêng tư (*private field*), chỉ có hai cửa khởi tạo hợp pháp: `SafePublicUrl::parse(raw, dns)` (cho URL đầu vào và mỗi hop redirect, kèm kiểm tra DNS rebinding) và `SafePublicUrl::parse_crawlable(raw)` (kiểm tra đồng bộ không tra DNS cho hàng nghìn liên kết phát hiện giữa crawl).

Bên cạnh đó, các chính sách bảo mật bổ trợ luôn đi kèm:
- **Từ chối nhiều tầng địa chỉ:** ngoài `BLOCKED_HOSTS` (`localhost`, `169.254.169.254`, `metadata.google.internal`) và hậu tố `.local`/`.internal`/`.home.arpa`, hàm `is_private_ipv4` chặn cả `100.64.0.0/10` (CGNAT) và `198.18.0.0/15`, còn `is_private_ipv6` giải mã cả địa chỉ ánh xạ `::ffff:a.b.c.d` lẫn dạng thập lục phân `::ffff:7f00:0001`.
- **Giữ nguyên dấu `/` cuối trong `ParsedUrl`:** trên nhiều CMS (như WordPress), `/path` sẽ redirect 301 sang `/path/`. Nếu bộ chuẩn hóa tự tiện cắt dấu `/` cuối, `/path/` bị biến ngược lại thành `/path`, khiến crawler tự đi vào vòng lặp vô tận (lỗi 508).
- **Cách ly thông tin xác thực:** `crawler_headers_for` chỉ gắn header chữ ký khi giao thức là `https`, khớp chính xác tên miền (`www.shop.example` không dùng chung chữ ký của `shop.example`) và chưa quá `expires_at_ms`.

### 4.2. Bộ tách streaming O(1) và bất biến trạng thái của `AnalyzerAcc`

Thay vì cấp phát cây nút DOM, `AnalyzerAcc` dùng các biến đếm nguyên thủy kích thước hằng số:
- `suppress_depth`: tăng khi vào `<script>`, `<style>`, `<noscript>`, `<svg>`, ngăn thẻ `<title>` bên trong `<svg>` ghi đè `<title>` tài liệu chính.
- `open_anchor`: khi gặp thẻ `<a>` mới mà thẻ `<a>` trước chưa đóng, `AnalyzerAcc` gọi `close_anchor()` ngay để mô phỏng cơ chế tự đóng thẻ lồng nhau của trình duyệt mà không cần dựng cây.
- Tách từ đa ngôn ngữ (`count_words_multilingual`): phát hiện cụm ký tự thuộc hệ chữ không dùng khoảng trắng (CJK, Hiragana, Katakana, Thai, Lao, Khmer, Myanmar) để tách đoạn từ, tránh báo nhầm `ThinContent` cho trang tiếng Nhật/Trung/Thái trong khi giữ nguyên cách đếm chuẩn cho tiếng Việt và tiếng Anh.

### 4.3. Tại sao `AuditReport` là Vị nhóm giao hoán lũy đẳng?

Xét tình huống một workflow chạy kiểm toán trên 2 chunk trang riêng biệt hoặc chạy lại (retry) một bước vừa hoàn thành một nửa. Nếu `AuditReport` lưu `Vec<Finding>` và cộng `counts` trực tiếp khi `combine`:
- Chạy lại cùng một bước sẽ biến 1 lỗi `MissingTitle` thành 2 lỗi và trừ điểm sức khỏe gấp đôi!

Trong `code/ch118`, `AuditReport` cài đặt phép ghép chuẩn đại số:
- Trường `findings` là `BTreeSet<Finding>`, trong đó `PartialEq`/`Ord` của `Finding` so sánh đúng bộ khóa `(severity, issue_type, page_url, dedupe_key)`. Nhờ khóa `dedupe_key`, một trang liên kết tới hai URL hỏng khác nhau vẫn tạo ra 2 lỗi `BrokenInternalLink`, nhưng chạy lại cùng một trang chỉ giữ đúng 1 bản.
- Khi `a.combine(&b)` thực hiện hợp hai tập `BTreeSet`, cả `counts: SeverityCounts` và `penalty: PenaltySum` được tính lại trực tiếp bằng đồng cấu từ tập hợp đã khử trùng lặp đó. Hệ quả là cả 4 tính chất toán học cùng đúng:
  - Đơn vị trái/phải: `AuditReport::empty().combine(&r) == r` và `r.combine(&AuditReport::empty()) == r`.
  - Kết hợp: `a.combine(&b).combine(&c) == a.combine(&b.combine(&c))`.
  - Giao hoán: `a.combine(&b) == b.combine(&a)`.
  - Lũy đẳng khi replay: `r.combine(&r) == r` và `r.counts().total() == r.findings().len()`.

### 4.4. Phân biệt `None` và `Some(0)` bằng vị nhóm `NullableSum`

Trong GEO Share of Voice, một đối thủ không có dữ liệu từ nhà cung cấp API (`None`) hoàn toàn khác với đối thủ được đo đạc xác nhận có `0` lượt nhắc (`Some(0)`):
- Nếu biến `None` thành `0`, một nền tảng bị lỗi hoặc thiếu dữ liệu sẽ làm sai lệch số liệu báo cáo.
- Nếu ép `Some(0)` thành `None`, đối thủ thực sự bị AI bỏ qua sẽ bị xóa khỏi biểu đồ.
- Vị nhóm `NullableSum(Option<u64>)` định nghĩa `empty() = NullableSum(None)`, `None ⊕ x = x`, `x ⊕ None = x`, `Some(a) ⊕ Some(b) = Some(a.saturating_add(b))`. Khi tính mẫu số `denominator` của Share of Voice, mọi phần tử `None` tự biến mất một cách tự nhiên qua `fold_monoid` trong khi `Some(0)` vẫn hiện diện trên bảng xếp hạng với `0.0%`.

### 4.5. Bảy bất biến bất khả xâm phạm (`I1`–`I7`)

| # | Bất biến hệ thống | Điểm cưỡng chế trong `code/ch118` |
|---|---|---|
| **I1** | URL thô chưa qua lọc SSRF (gồm DNS rebinding, CGNAT, `::ffff:` và mỗi hop `3xx`) không bao giờ đi vào `PageFetcher`; credential chỉ gửi qua HTTPS tới đúng exact-host còn hạn. | `SafePublicUrl::parse` / `parse_crawlable`, `resolve_start_url_redirects`, `crawler_headers_for` |
| **I2** | Bộ tách HTML không cấp phát cây DOM, giữ trạng thái độ sâu `O(1)` (`suppress_depth`, `noscript_depth`), đóng ngầm thẻ `<a>` và chặn OOM ở `1_000` link/ảnh mỗi trang. | `HtmlTokenIter`, `AnalyzerAcc::step`, `MAX_EXTRACTED_LINKS`, `MAX_EXTRACTED_IMAGES` |
| **I3** | `AuditReport` thỏa đồng thời 4 luật Vị nhóm (đơn vị, kết hợp, giao hoán, lũy đẳng khi retry) với đồng cấu bất biến `counts().total() == findings().len()`. | `BTreeSet<Finding>` + `AuditReport::from_set` + `Monoid` |
| **I4** | `SiteGraph` loại bỏ `noindex`/canonicalized khi tìm trùng lặp, bắt đủ chu trình redirect không đầu, loại `FetchClass::Blocked` khỏi link gãy và khóa `OrphanPage` khi crawl chưa hoàn tất. | `SlimPage::is_duplicate_candidate`, `find_redirect_chains_and_loops` 2 lượt, `find_broken_internal_links`, `find_orphan_pages` |
| **I5** | `FrontierState` không để bẫy phân trang vô hạn đẩy `in_sitemap` ra khỏi ngân sách `max_pages`; `ThrottleState` cho tối đa `1` retry/URL và dừng hẳn khi `3` URL liên tiếp từ chối hoặc vượt `2` giờ chờ. | `step_frontier` (`pending_sitemap <= pages_left_after`), `ThrottleState::on_429` |
| **I6** | GEO `ai_mention_spans` che URL/email và gập dấu NFC/NFD tiếng Việt mà mọi `TextSpan` luôn cắt trọn vẹn cụm Unicode gốc; `NullableSum` tách biệt `None` với `Some(0)`. | `mask_urls_and_emails`, `fold_diacritics_with_offsets` (`ends.last_mut()`), `NullableSum` |
| **I7** | Toàn bộ hệ thống dùng `BTreeMap`/`BTreeSet` và `VirtualClock` nên replay khớp từng bit; `dispatch_mcp` chặn thiếu credit JS (`-32001`) trước khi chạy crawl. | `MockSiteFixture`, `dispatch_mcp`, `render_json_rpc_response` |

---

## 5. Xây dựng từng bước từ số không (Step 1 → Step 7)

Toàn bộ triển khai đầy đủ nằm trong một tệp [`code/ch118/src/main.rs`](code/ch118/src/main.rs) chia thành 7 bước tuần tự:

| Bước | Các thành phần chính trong `code/ch118` | Kỹ thuật Rust 2024 & FP áp dụng |
|---|---|---|
| **Bước 1** | `SafePublicUrl`, `ParsedUrl`, `CrawlerAccess`, `resolve_start_url_redirects`, `RobotsRules`, `discover_urls` | Newtype *Parse, Don't Validate*, kiểm tra hop-by-hop, matcher tuyến tính `match_path_pattern`, đệ quy XML giới hạn ngân sách |
| **Bước 2** | `HtmlTokenIter`, `HtmlEvent`, `AnalyzerAcc`, `analyze_html`, `SourceMap`, `count_words_multilingual` | Máy trạng thái `Iterator::fold` một lượt O(1), xử lý raw `<script>`/`<style>`, giải mã thực thể, ánh xạ dòng/cột UTF-8 |
| **Bước 3** | `AuditIssueType` (37 biến thể), `AuditReport`, `SeverityCounts`, `PenaltySum`, `run_page_reporters`, `RenderDiff` | ADT kèm `const fn descriptor`, Vị nhóm giao hoán lũy đẳng `BTreeSet`, bộ kết hợp `issue_when`, diff chuẩn hóa khoảng trắng |
| **Bước 4** | `SlimPage`, `SiteGraph` (`find_duplicates`, `find_redirect_chains_and_loops`, `find_broken_internal_links`, `find_orphan_pages`) | Biến đổi đồ thị bất biến trên `BTreeMap`/`BTreeSet`, duyệt 2 lượt bắt chu trình không đầu, phép trừ tập hợp có điều kiện cổng |
| **Bước 5** | `FrontierState`, `ThrottleState`, `FrontierEvent`, `FrontierEffect`, `step_frontier` | Bộ chuyển trạng thái thuần `(State, Event) -> (State, Vec<Effect>)`, giữ ngân sách chống đói sitemap, backoff `429` |
| **Bước 6** | `mask_urls_and_emails`, `fold_diacritics_with_offsets`, `ai_mention_spans`, `match_ai_brand`, `NullableSum`, `compute_share_of_voice` | Xử lý chuỗi UTF-8 NFC/NFD giữ nguyên byte offset, tỉa span bị bao trùm, Vị nhóm `NullableSum` phân tách `None` vs `Some(0)` |
| **Bước 7** | `McpRequest`, `McpToolCall`, `dispatch_mcp`, `render_json_rpc_response`, `render_markdown_report`, `render_html_report`, `MockSiteFixture` | Bộ định tuyến Command/Query ADT, cổng credit JS rendering, kiểm toán tổng hợp 8 trang đích tất định |

### Bước 1: `SafePublicUrl`, `RobotsRules` & Sitemap XML đệ quy

`SafePublicUrl::parse` đi theo quy trình 5 lớp nối tiếp trước khi cấp chứng chỉ Newtype hợp lệ:
1. **Chuẩn hóa URL (`parse_http_url`):** tự động gắn `https://` nếu thiếu scheme, từ chối mọi giao thức ngoài `http`/`https` (`file://`, `ftp://`), chặn `user:pass@host` (`UrlPolicyError::HasUserInfo`), thu gọn đoạn đường dẫn `.`/`..` qua `normalize_dot_segments` trong khi **giữ nguyên dấu `/` cuối**, lọc bỏ `TRACKING_PARAMS` (`fbclid`, `gclid`, `utm_*`) và sắp xếp tham số query theo thứ tự từ điển.
2. **Chặn tên miền nội bộ (`check_host_policy`):** từ chối `BLOCKED_HOSTS` (`localhost`, `169.254.169.254`, `metadata.google.internal`, `100.100.100.200`) và hậu tố `.local`, `.internal`, `.localdomain`, `.home.arpa`.
3. **Kiểm tra dải IP riêng tư (`is_private_ipv4` & `is_private_ipv6`):** chặn RFC 1918 (`10/8`, `172.16/12`, `192.168/16`), loopback (`127/8`, `::1`), CGNAT (`100.64.0.0/10`), benchmark (`198.18.0.0/15`), link-local (`169.254/16`, `fe80::/10`), ULA (`fc00::/7`), multicast và giải mã địa chỉ IPv4 ánh xạ qua `to_ipv4_mapped()` (như `::ffff:127.0.0.1` và `::ffff:7f00:0001`).
4. **Chống DNS Rebinding & kiểm tra từng hop (`resolve_start_url_redirects`):** nếu hostname không phải IP literal, kiểm tra mọi IP trả về từ `DnsResolver::resolve`; mỗi hop `3xx` tối đa `MAX_DISCOVERY_REDIRECT_HOPS = 5` đều gọi lại `SafePublicUrl::parse(&next_raw, dns)` và `crawler_headers_for` (chỉ gắn header nhạy cảm khi `scheme == "https"`, khớp exact-host không mở rộng `www.`, và `expires_at_ms > now_ms`).
5. **Khám phá có giới hạn (`RobotsRules` & `discover_urls`):** `RobotsRules::parse` cắt văn bản tối đa `500 KiB` theo ranh giới ký tự UTF-8 (`is_char_boundary`), ưu tiên nhóm `OpenSEO-Audit` thay vì trộn lẫn với `*`, và chọn quy tắc khớp mẫu dài nhất (`Allow` thắng khi cùng độ dài). `discover_urls` duyệt BFS `<sitemapindex>` và `<urlset>` theo trần `SitemapLimits` (`max_depth = 3`, `max_docs = 300`, `max_bytes = 10 MiB`), chỉ giữ URL cùng origin (`is_same_origin`, cho phép `www.` tương đương và nâng cấp `http:80 -> https:443`) và được `robots.is_allowed` cho phép.

### Bước 2: Streaming `Iterator::fold` qua `HtmlTokenIter` & `SourceMap`

Minh họa ngắn cơ chế không cấp phát cây DOM — `HtmlTokenIter` lướt qua chuỗi thô, bật chế độ `raw_mode` khi gặp `<script>` hoặc `<style>` (chỉ tìm thẻ đóng `</script` / `</style` không phân biệt hoa thường), bỏ qua `<!-- ... -->` và đưa thẳng dòng sự kiện `HtmlEvent<'a>` (`OpenTag`, `CloseTag`, `Text`) vào `Iterator::fold`:

```rust
fn count_img_tags_outside_script(html: &str) -> usize {
    // Bỏ qua comment và văn bản trong <script>/<style> nhờ chế độ raw text.
    let bytes = html.as_bytes();
    let mut i = 0;
    let mut count = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let rest = &bytes[i + 1..];
            if rest.starts_with(b"!--") {
                i = rest
                    .windows(3)
                    .position(|w| w == b"-->")
                    .map_or(bytes.len(), |p| i + 1 + p + 3);
                continue;
            }
            if rest.len() >= 6 && rest[..6].eq_ignore_ascii_case(b"script") {
                i = rest
                    .windows(8)
                    .position(|w| w.eq_ignore_ascii_case(b"</script"))
                    .map_or(bytes.len(), |p| i + 1 + p + 9);
                continue;
            }
            if rest.len() >= 3
                && rest[..3].eq_ignore_ascii_case(b"img")
                && matches!(rest.get(3), Some(b' ' | b'>' | b'/'))
            {
                count += 1;
            }
        }
        i += 1;
    }
    count
}

fn main() {
    let html = r#"<img src="a.png"><!-- <img src="b.png"> --><script>'<img src="c.png">'</script><img src="d.png">"#;
    assert_eq!(count_img_tags_outside_script(html), 2);
}
```

Khi `AnalyzerAcc::step` gập dòng `HtmlEvent`, năm cơ chế bảo vệ vận hành đồng thời ở bộ nhớ `O(1)`:
- **Chặn rò rỉ thẻ ẩn (`suppress_depth` & `noscript_depth`):** bất kỳ thẻ nào nằm trong `<script>`, `<style>`, `<noscript>`, `<svg>` đều làm tăng `suppress_depth`, nên `<title>Icon</title>` bên trong `<svg>` bị bỏ qua và `<title>` đầu tiên bên ngoài mới trở thành tiêu đề trang kèm `title_pos`.
- **Khoảng trắng thẻ khối & đóng ngầm `<a>`:** khi mở hoặc đóng thẻ trong `is_block_tag` (`<p>`, `<div>`, `<td>`, `<li>`, `<h1>`–`<h6>`...), `add_visible_text(" ")` chèn một dấu cách để `<p>one</p><p>two</p>` không dính thành `"onetwo"`; còn gặp thẻ `<a>` mới khi đang mở `open_anchor` lập tức gọi `close_anchor()` trước khi mở neo tiếp theo.
- **Giới hạn chống OOM & `javascript_shell`:** dừng thu thập ở `1_000` liên kết (`links_by_target` khử trùng lặp giữ nguyên thứ tự `link_order`) và `1_000` ảnh; chỉ đánh dấu `javascript_shell = true` khi hội đủ cả 6 điều kiện: thấy `#root`/`#app`/`#__next`/`#__nuxt`/`<app-root>` ngoài `<head>`, có `<script>` thực thi, `word_count < 20`, không có heading, không có link và không có ảnh.
- **Đếm từ CJK/SEA & `SourceMap`:** `count_words_multilingual` tách các chuỗi chữ không khoảng trắng (CJK, Hiragana, Katakana, Thái, Lào, Khmer, Myanmar) thành từ ước lượng `spaceless_run.div_ceil(2)` xen kẽ từ Latin; `SourceMap::position(offset)` lùi `offset` về ranh giới UTF-8 hợp lệ, tìm dòng bằng `line_starts.partition_point(|&s| s <= safe_offset)` rồi đếm cột bằng `.chars().count() + 1`.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba tình huống ở Bước 1 và Bước 2:
1. Với `CrawlerAccess { host: "shop.example", headers: {"signature": "s1"}, expires_at_ms: Some(5_000) }`, nếu hop 1 là `https://shop.example/start` chuyển hướng 301 sang `https://www.shop.example/` tại `now_ms = 2_000`, hàm `is_same_origin` và `crawler_headers_for` ứng xử khác nhau thế nào? Và điều gì xảy ra nếu `resolve_url("/path/", Some("https://shop.example/"), false)` tự cắt dấu `/` cuối?
2. Theo dõi trạng thái `AnalyzerAcc` qua chuỗi HTML sau: `<head><svg><title>Icon</title></svg><title>Main &amp; Co</title></head><body><noscript><p>JS off</p></noscript><p>A</p><p>B</p><a href="/x">First<a href="/y" rel="nofollow">Second</a></body>`. Kết quả `title`, `body_text` và `links` thu được là gì?
3. Trên chuỗi nguồn `"héllo <h1>Xin</h1>"` (chỉ 1 dòng, `'é'` chiếm 2 byte UTF-8), `SourceMap::tag_offsets("h1")` trả offset byte bằng `9`. Gọi `map.position(9)` và `map.position(2)` (đúng vào byte thứ hai của `'é'`) trả về tọa độ `Position { line, column }` nào?

- **Phân tích**:
  1. `is_same_origin("https://www.shop.example/", "https://shop.example/")` trả **`true`** vì `are_equivalent_hosts` coi `www.` là cùng biên thu thập. Ngược lại, `crawler_headers_for` đòi **exact-host** (`url.host() == cred.host.to_ascii_lowercase()`) và `scheme == "https"`, nên chỉ gửi `"signature"` ở hop 1 và **thu hồi hoàn toàn** header bí mật ở hop 2 sang `www.shop.example` để chống rò rỉ token. Còn `ParsedUrl::path` giữ nguyên dấu `/` cuối để `https://shop.example/path` và `https://shop.example/path/` phân biệt rõ, tránh lặp vô tận 301 `/path -> /path/` trên CMS.
  2. Khi vào `<svg>`, `suppress_depth` tăng từ `0` lên `1`, nên `<title>Icon</title>` bị bỏ qua và `title_done` vẫn là `false`; ra khỏi `</svg>`, `suppress_depth` về `0` và `<title>Main &amp; Co</title>` gán `title = "Main & Co"`. Bên trong `<noscript>`, `noscript_depth == 1` bỏ qua toàn bộ `<p>JS off</p>`. Hai thẻ `<p>` là block tag nên chèn khoảng trắng thành `body_text = "A B First Second"`. Khi gặp `<a href="/y">`, `open_anchor` đang giữ `/x` được đóng ngầm ngay lập tức, nên thu được 2 liên kết rời: `(/x, Some("First"), is_nofollow=false)` và `(/y, Some("Second"), is_nofollow=true)`.
  3. Tại offset byte `9`: trước vị trí `9` là `"héllo "` gồm 6 ký tự Unicode (`h`, `é`, `l`, `l`, `o`, `' '`), nên `chars().count() + 1 = 7`, trả `Position { line: 1, column: 7 }` (không bị lệch sang cột 8 do `'é'` dài 2 byte). Tại offset `2`: byte `1..3` là `'é'`, nên `safe_offset` lùi về ranh giới ký tự `1` (`"h"`), trả `Position { line: 1, column: 2 }` mà không bao giờ panic.
</details>

### Bước 3: `AuditReport` Monoid & `RenderDiff`

Hệ thống phát hiện phân tầng thành 37 biến thể `AuditIssueType` (`33` quy tắc cốt lõi từ `every-app/open-seo` cộng `4` quy tắc chuyên sâu `ViewportMissing`, `ZoomDisabled`, `HstsMissing`, `LazyFirstImage` từ `TahaHachana/OpenSEO`). Toàn bộ siêu dữ liệu quy tắc được đóng gói vào hàm hằng biên dịch `pub const fn descriptor(self) -> IssueDescriptor`.

Trong `run_page_reporters`:
- **Ngắn mạch sạch theo lớp fetch & mã HTTP:** nếu trang là `FetchClass::Blocked` (WAF 403) chỉ phát `BlockedPage`; nếu `FetchClass::RateLimited` chỉ phát `RateLimitedPage`; `FetchClass::Error` trả `AuditReport::empty()`; `>= 500` trả `ServerError`; `>= 400` trả `BrokenPage`; `3xx` trả rỗng để nhường bước cho `SiteGraph`.
- **Phát hiện SPA thay thế thin-content:** với trang `2xx` HTML, nếu `a.javascript_shell == true`, hàm gắn `JavascriptRenderingSuspected` và trả về ngay — tránh báo nhầm `MissingTitle`, `MissingH1` hay `ThinContent` trước khi hydration chạy.
- **Lũy đẳng trên `AuditReport`:** dù `Finding` mang thêm `message` và `position`, `PartialEq`/`Ord` chỉ dùng khóa `(severity, issue_type, page_url, dedupe_key)`. Nhờ vậy `AuditReport::combine` thực hiện phép hợp `self.findings.union(&other.findings)` rồi tính lại đồng cấu `counts` và `penalty` qua `AuditReport::from_set`.
- **`RenderDiff::compare`:** đối chiếu 6 trường (`Url`, `Title`, `MetaDescription`, `Canonical`, `Robots`, `H1`) bằng `same_squashed` (gộp hết khoảng trắng để `"<span>Spring</span><span>Sale</span>"` tương đương `"Spring Sale"`), chuẩn hóa URL bỏ `#fragment` qua `strip_fragment`, và tính `links_added`/`links_removed` qua `BTreeSet::difference`.

### Bước 4: `SiteGraph` — 4 bộ phân tích liên trang

`SiteGraph` nhận danh sách trang gọn `SlimPage` và bản đồ cạnh nội bộ `out_links: BTreeMap<String, BTreeSet<String>>`, chạy 4 bộ phân tích thuần túy gộp lại qua `fold_monoid`:
1. **`find_duplicates`:** chỉ xét `is_duplicate_candidate()` (`2xx`, `is_indexable == true`, không canonicalize sang URL khác) để gom nhóm `DuplicateTitle`, `DuplicateMetaDescription` và `DuplicateContent` (dùng `fnv1a_hex` khi `word_count > 0`).
2. **`find_redirect_chains_and_loops` (2 lượt):** nhiều cài đặt chỉ đi từ các đỉnh bậc vào bằng `0`, bỏ sót hoàn toàn chu trình khép kín. Thuật toán 2 lượt khắc phục triệt để:

```text
  Lượt 1 (từ đỉnh bậc vào == 0, !redirect_targets.contains(head)):
    /h1 ──301──▶ /h2 ──301──▶ /h3 (200)   ==> hops.len() = 3 > 2  ==> 1 RedirectChain tại /h1
    /single ──301──▶ /h3 (200)            ==> hops.len() = 2      ==> 0 lỗi (redirect 1 bước hợp lệ)
    /entry ──301──▶ /x ──302──▶ /y ──302──▶ /x  ==> seen.contains(/x) ==> 1 RedirectLoop tại /entry
    (tập `walked` ghi nhận: /h1, /h2, /single, /entry, /x, /y)

  Lượt 2 (quét mọi nút redirect chưa nằm trong `walked`):
    /loop-a ──302──▶ /loop-b ──302──▶ /loop-a  ==> chưa trong `walked` ==> 1 RedirectLoop
    /self   ──301──▶ /self                     ==> chưa trong `walked` ==> 1 RedirectLoop
```

3. **`find_broken_internal_links`:** duyệt các cặp `(source_url, target_url)` trong `out_links`; chỉ báo `BrokenInternalLink` (khóa `dedupe_key = target_url`) khi `target_page.fetch_class == FetchClass::Ok && target_page.status_code >= 400`, nhờ đó trang `403` do WAF (`FetchClass::Blocked`) không bị báo nhầm là liên kết gãy.
4. **`find_orphan_pages`:** khóa cứng bằng `if !self.crawl_complete || !self.link_graph_complete { return AuditReport::empty(); }` để cắt ngang crawl giữa chừng không sinh hàng loạt dương tính giả. Khi tính tập `inbound`, bỏ qua tự liên kết (`target != source_url`) nhưng giữ lại mọi `page.redirect_url` vì redirect nội bộ vẫn dẫn bot vào trang đích.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Phân tích ba tình huống ở `AuditReport`, `RenderDiff` và `SiteGraph`:
1. Giả sử worker chunk 1 tạo `f_a = Finding::new(BrokenInternalLink, "/p", "/404", "msg v1", Some(L10:C5))`, còn chunk 2 retry cùng trang tạo `f_b = Finding::new(BrokenInternalLink, "/p", "/404", "msg v2", None)`. Khi gọi `AuditReport::from_finding(f_a).combine(&AuditReport::from_finding(f_b))`, tập `findings()` chứa mấy phần tử và `health_score()` bị trừ mấy lần?
2. Một `SiteGraph` có 4 trang `3xx`: `/a -> /b -> /ok (200)`, `/s -> /ok (200)`, `/loop1 <-> /loop2`. Hãy truy vết Lượt 1 và Lượt 2 của `find_redirect_chains_and_loops`: mỗi lượt thăm những đỉnh nào, đưa đỉnh nào vào `walked`, và tổng báo cáo có bao nhiêu `RedirectChain` / `RedirectLoop`?
3. Trên `SiteGraph` hoàn chỉnh, trang `/landing` (200 OK, `!= start_url`) có đúng một thẻ `<a href="/landing">Tự trỏ</a>` trên chính nó và không có trang nào khác trỏ tới; trong khi `/new-home` chỉ được trỏ tới bởi một redirect `301` từ `/old-home`. Trang nào bị gắn `OrphanPage`?

- **Phân tích**:
  1. `PartialEq`/`Ord` của `Finding` chỉ so sánh 4 trường `(severity, issue_type, page_url, dedupe_key)` và cố ý bỏ qua `message`/`position`. Vì vậy `f_a == f_b`, phép `union` giữ đúng **1** phần tử (`findings().len() == 1`), `counts()` đếm `1 critical`, và `health_score()` chỉ trừ đúng `12` điểm (`88/100`) — đảm bảo bất biến lũy đẳng khi retry hoặc ghép các chunk chồng chéo.
  2. `redirect_targets = {/b, /ok, /loop2, /loop1}`. Trong **Lượt 1**, chỉ `/a` và `/s` không nằm trong `redirect_targets` (`in-degree == 0`): đi từ `/a` qua `/b -> /ok` (`hops.len() == 3`) phát **1 `RedirectChain`** và đánh dấu `/a, /b` vào `walked`; đi từ `/s` tới `/ok` (`hops.len() == 2`) không phát lỗi và đánh dấu `/s` vào `walked`. Sang **Lượt 2**, `/loop1` và `/loop2` chưa có trong `walked`: bắt đầu từ `/loop1` đi vòng qua `/loop2`, đánh dấu cả hai vào `walked` và phát đúng **1 `RedirectLoop`**.
  3. `/landing` bị gắn **`OrphanPage`** còn `/new-home` thì **không**. Điều kiện `if target != source_url` ngăn một trang mồ côi tự "cứu" mình bằng tự liên kết, trong khi vòng lặp thứ hai của `find_orphan_pages` thêm mọi `page.redirect_url` vào tập `inbound`, công nhận chuyển hướng `301` là một đường dẫn hợp lệ tới `/new-home`.
</details>

### Bước 5: `FrontierState` chống đói sitemap & `ThrottleState` 429

Toàn bộ hàng đợi lập lịch và điều tiết tốc độ là hàm thuần `(FrontierState, FrontierEvent) -> (FrontierState, Vec<FrontierEffect>)`:
- **Chống đói sitemap khi `ClaimChunk`:** trước tiên, nếu `chunk_no` đã có các mục ở trạng thái `Leased { chunk_no }`, hàm phát lại chính danh sách đó (`FetchUrls`) để đảm bảo retry idempotent. Nếu chưa, nó tính `pages_left = max_pages.saturating_sub(committed_count())`, `effective_limit = limit.min(pages_left)` và `pages_left_after = pages_left.saturating_sub(effective_limit)`. Một URL thường chỉ được bốc khi `pending_sitemap <= pages_left_after`; nếu không, chỗ trống buộc phải dành cho URL `in_sitemap` để bẫy phân trang vô tận không đẩy mất danh sách sitemap.
- **Nâng cấp độ sâu (`enqueue_link`):** một URL có thể xuất hiện trước trong sitemap với `depth = None, source = FrontierSource::Sitemap`; khi crawler gặp liên kết trỏ tới nó ở bước sau, `enqueue_link` nâng cấp `depth = Some(child_depth)` và `source = FrontierSource::Link` trong khi giữ nguyên `in_sitemap = true`.
- **Hồi phục & đóng mạch `429` (`ThrottleState`):** `parse_retry_after_ms` đọc cả số giây nguyên lẫn chuẩn HTTP-date IMF-fixdate (`days_from_civil`). Mỗi URL được phép thử lại tối đa `MAX_429_RETRIES = 1`; lần `429` thứ hai xóa khỏi `refusals` và tăng `given_up_run`. Thời gian tạm dừng giãn theo `FIRST_429_DELAY_MS << given_up_run.min(10)` (hoặc `Retry-After`) và cộng dồn vào `cooldown_ms` không reset; trạng thái chuyển sang `stopped = true` ngay khi `given_up_run >= 3` hoặc `cooldown_ms > 2 giờ`, trong khi cứ mỗi trang non-429 thành công đặt lại `given_up_run = 0` và sau `20` trang phục hồi sẽ trả `interval_ms` về `1_000 ms`.

### Bước 6: GEO `ai_mention_spans` & `NullableSum`

Bộ so khớp hiển thị thương hiệu AI vận hành qua 4 bước bảo toàn tọa độ byte gốc:
1. **`mask_urls_and_emails`:** thay thế mọi `http://`, `https://`, `www.` và `local@domain.tld` bằng khoảng trắng ASCII để tên miền trong URL/email không bị nhận nhầm là lời nhắc thương hiệu, trong khi giữ nguyên chỉ số ký tự.
2. **`fold_diacritics_with_offsets`:** gập chữ hoa/thường và dấu tiếng Việt — hỗ trợ cả dạng dựng sẵn NFC (`'Đ'`, `'à'`, `'ệ'`) lẫn dạng tổ hợp NFD (`'e' + '\u{0301}'`) — về ASCII cơ bản, đồng thời lưu mảng `starts` và `ends` trỏ về vị trí byte gốc. Khi gặp dấu tổ hợp (`0x0300..=0x036F`), phần tử cuối của `ends` được nới rộng để `&text[span.start..span.end]` luôn lấy trọn cụm ký tự.
3. **Khớp ranh giới từ & tỉa bao trùm:** `match_tokens_with_flexible_ws` khớp các từ tách bởi khoảng trắng bất kỳ kèm kiểm tra `is_word_boundary_char` ở hai đầu, sắp xếp theo `(start tăng dần, end giảm dần)` rồi loại bỏ span ngắn nằm lọt bên trong span dài hơn (ví dụ `"OpenSEO"` bị bao trùm bởi `"OpenSEO Pro"`). Ngoài ra `ai_prompt_is_branded` kiểm tra ký tự biên `.`/`-` để từ chối tên miền giả mạo kiểu `openseo.so.evil.example`.
4. **Share of Voice qua `NullableSum`:** `compute_share_of_voice` khử trùng lặp đối thủ (loại luôn đối thủ trùng `target`), gấp các `CrossPlatformOutcome` thành công bằng `NullableSum` để tính `denominator`: đối thủ không có số liệu giữ nguyên `mentions: None, share_pct: None` (không kéo tụt hay làm sai mẫu số), còn đối thủ có `Some(0)` vẫn hiện diện rõ với `share_pct: Some(0.0)`.

### Bước 7: Điều phối MCP, Xuất báo cáo & Chạy mô phỏng kiểm toán (`cargo run`)

`run_site_audit` nối liền 5 chặng thuần deterministic: `resolve_start_url_redirects` -> `RobotsRules::parse` + `discover_urls` -> vòng lặp `ClaimChunk` qua `step_frontier` -> `run_page_reporters` + `SiteGraph::analyze_all` (khóa `crawl_complete = stop_reason.is_none() && pending_count() == 0`). Lớp giao tiếp ngoài qua `dispatch_mcp(state, req, fetcher, dns, clock)` dùng ADT `McpToolCall` có kiểm tra giới hạn (`max_pages` thuộc `1..=10_000`, `<= 20 exclude_paths`), cổng credit JS (`-32001`), kiểm tra trạng thái chưa có audit (`-32004`), rồi xuất phản hồi chuẩn JSON-RPC 2.0 (`render_json_rpc_response`) hoặc báo cáo Markdown/HTML tự chứa `< 80 KB` không `<script>`.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba tình huống ở `FrontierState`, GEO `ai_mention_spans` và MCP:
1. Khởi tạo `FrontierState::new(3)`, nạp `SeedStart("/")`, `SeedSitemap(["/important"])`, claim chunk 1 (`limit: 1`) lấy `/`, rồi `RecordSuccess` nạp 3 link bẫy `/tag/1..3`. Khi gọi `ClaimChunk { chunk_no: 2, limit: 2 }`, công thức `pending_sitemap <= pages_left_after` nhận giá trị gì và `FetchUrls` trả ra URL nào?
2. Trên chuỗi `"Mail dev@Cafe.vn khi dùng Cafe\u{0301} Pro tại Đà Nẵng"`, gọi `ai_mention_spans(text, &["Cafe", "Cafe Pro", "Đà Nẵng"])`. Vì sao `"dev@Cafe.vn"` bị bỏ qua, vì sao lát cắt cho `"Cafe Pro"` vẫn giữ trọn dấu sắc tổ hợp `\u{0301}`, và vì sao `"Cafe"` không xuất hiện trùng với `"Cafe\u{0301} Pro"`?
3. Trong `compute_share_of_voice`, với một nền tảng thành công báo cáo `"OpenSEO": Some(20)`, `"CompZero": Some(0)` và không có dữ liệu cho `"CompMissing"`, kết quả `denominator`, `CompZero` và `CompMissing` là bao nhiêu? Nếu gọi `McpToolCall::RunSiteAudit { max_pages: 10, render_js: true }` khi `AuditCredits { available: 5, per_rendered_page: 2 }`, `dispatch_mcp` trả mã lỗi JSON-RPC nào và crawl có chạy không?

- **Phân tích**:
  1. Trước chunk 2, `committed_count() == 1` (`/`), nên `pages_left = 3 - 1 = 2`, `effective_limit = min(2, 2) = 2`, và `pages_left_after = 2 - 2 = 0`. Vì `pending_sitemap_count() == 1 > 0`, bộ lọc từ chối toàn bộ `/tag/1..3` (`in_sitemap == false`) và bắt buộc `FetchUrls` chỉ nhận `["https://shop.example/important"]` — giữ trọn ngân sách cho trang sitemap trọng yếu.
  2. `mask_urls_and_emails` biến `"dev@Cafe.vn"` thành khoảng trắng cùng độ dài trước khi gấp dấu; khi gặp dấu tổ hợp `\u{0301}` sau chữ `'e'`, `fold_diacritics_with_offsets` mở rộng `ends.last_mut()` để byte kết thúc của `'e'` bao trùm cả `\u{0301}`; cuối cùng bước tỉa bao trùm giữ span dài `"Cafe\u{0301} Pro"` và loại bỏ span con `"Cafe"` nằm gọn bên trong.
  3. Nhờ `NullableSum`, `denominator = 20`, `"CompZero"` có `mentions: Some(0), share_pct: Some(0.0)`, còn `"CompMissing"` giữ nguyên `mentions: None, share_pct: None` (không bị biến giả thành `0%`). Với MCP, `10 * 2 = 20 > 5`, nên `dispatch_mcp` ngắn mạch ngay trước `run_site_audit` với mã lỗi JSON-RPC **`-32001`** và không tiêu tốn đồng nào từ `available`.
</details>

### Cấu trúc tổng thể `code/ch118/src/main.rs` & Kết quả chạy thực tế

| Khối trong `src/main.rs` | Các kiểu & hàm chính (`pub`) |
|---|---|
| **0. Nền tảng tất định** | `VirtualClock`, `fnv1a_hex`, `Monoid`, `fold_monoid` |
| **1. URL, SSRF & Discovery** | `ParsedUrl`, `SafePublicUrl`, `CrawlerAccess`, `crawler_headers_for`, `resolve_start_url_redirects`, `RobotsRules`, `discover_urls`, `SitemapLimits` |
| **2. Streaming HTML & SourceMap** | `Position`, `SourceMap`, `HtmlEvent`, `HtmlTokenIter`, `decode_html_entities`, `count_words_multilingual`, `PageAnalysis`, `analyze_html` |
| **3. Đại số kiểm toán & RenderDiff** | `IssueSeverity`, `AuditIssueType` (37 biến thể), `Finding`, `SeverityCounts`, `PenaltySum`, `AuditReport`, `CrawledPage`, `run_page_reporters`, `RenderDiff` |
| **4. Đồ thị liên kết** | `SlimPage`, `SiteGraph` (`find_duplicates`, `find_redirect_chains_and_loops`, `find_broken_internal_links`, `find_orphan_pages`, `analyze_all`) |
| **5. Frontier & Throttle 429** | `parse_retry_after_ms`, `ThrottleState`, `FrontierEntry`, `FrontierState`, `FrontierEvent`, `FrontierEffect`, `step_frontier` |
| **6. GEO & Share of Voice** | `TextSpan`, `mask_urls_and_emails`, `fold_diacritics_with_offsets`, `ai_mention_spans`, `match_ai_brand`, `ai_prompt_is_branded`, `NullableSum`, `compute_share_of_voice` |
| **7. MCP, Báo cáo & Fixture** | `run_site_audit`, `AuditCredits`, `McpToolCall`, `McpRequest`, `McpPayload`, `McpError`, `McpServerState`, `dispatch_mcp`, `render_json_rpc_response`, `render_markdown_report`, `render_html_report`, `MockSiteFixture`, `main()` |

Chạy trực tiếp kịch bản kiểm toán tổng hợp trên `MockSiteFixture::standard_8_page()` (gồm 8 đích nội dung cốt lõi cùng chuỗi redirect 2 bước, chu trình không đầu `loop-a <-> loop-b`, trang `404`, trang WAF `403`, vỏ SPA `#__next`, trang mồ côi chỉ có trong sitemap và trang `429` phục hồi ở lần thử lại):

```bash
cargo run --manifest-path code/Cargo.toml -p ch118 --locked
```

Đầu ra tất định thu được:

```text
OpenSEO Pure Rust 2024 — 100% synthetic deterministic audit
ssrf_guards: metadata=tên miền bị chặn theo chính sách nội bộ, ipv6_mapped=từ chối địa chỉ IP nội bộ/loopback/CGNAT/link-local, dns_rebind=DNS phân giải về địa chỉ IP nội bộ
mcp_audit: AuditSummary { health_score: 22, pages_crawled: 13, critical: 2, warning: 11, info: 1 }
mcp_graph: GraphSummary { nodes: 13, edges: 12, orphans: 1, broken_links: 1, loops: 1 }
render_diff: has_changes=true, links_added=["https://shop.example/pricing"]
geo_visibility: mentioned=true, cited=true, first_mention=Some(37), sov_denom=20
reports: md_bytes=2573, html_bytes=3329, rpc_ok=true
```

---

## 6. Kiểm chứng Luật đại số & Ma trận kiểm thử

Crate `code/ch118` đi kèm **48 unit tests** chạy thuần trong bộ nhớ (`0` I/O, `0` cảnh báo dưới `RUSTFLAGS="-D warnings"`):

| Nhóm kiểm thử | Bất biến & luật toán học được chứng minh | Bài test đại diện |
|---|---|---|
| **SSRF, URL & Discovery (Bước 1)** | Chặn RFC1918/CGNAT/link-local/`::ffff:127.0.0.1`/DNS rebinding; từ chối redirect sang `169.254.169.254` hoặc `::ffff:127.0.0.1`; thu hồi `CrawlerAccess` khi hạ HTTP hoặc đổi host; giữ `/` cuối; ưu tiên `OpenSEO-Audit`; giới hạn độ sâu sitemap | `test_01` – `test_07`, `test_36` – `test_37`, `test_40` – `test_41` |
| **Streaming HTML & SourceMap (Bước 2)** | Bỏ `<title>` trong `<svg>`, `<noscript>`, `<script>`/`<style>`; chèn khoảng trắng quanh thẻ khối; đóng ngầm `<a>` lồng; đếm từ CJK & tiếng Việt; nhận diện `#__next`/`<app-root>`; trần 1.000 link/ảnh; cột Unicode UTF-8 trong `SourceMap` | `test_08` – `test_14`, `test_32` – `test_33` |
| **Luật Monoid & RenderDiff (Bước 3)** | Đủ 37 biến thể `AuditIssueType` duy nhất; chứng minh 4 luật `AuditReport` Monoid (đơn vị, kết hợp, giao hoán, lũy đẳng replay); `SeverityCounts`/`PenaltySum` Monoid; `RenderDiff` bỏ qua khoảng trắng và `#fragment` | `test_15` – `test_18`, `test_29`, `test_34` – `test_35`, `test_44` |
| **Đồ thị `SiteGraph` (Bước 4)** | Loại trừ `noindex` và canonicalized khi tìm trùng lặp; chuỗi N-hop chỉ phát 1 `RedirectChain`; bắt đủ cả chu trình có đầu và chu trình không đầu `a<->b` & `a->a`; loại 403 WAF khỏi broken link; khóa orphan theo `crawl_complete && link_graph_complete` | `test_19` – `test_21`, `test_47` – `test_48` |
| **Frontier & Throttle 429 (Bước 5)** | Bẫy link vô hạn không làm đói URL sitemap; nâng cấp depth từ sitemap sang link; claim chunk lũy đẳng; thử lại 1 lần sau `Retry-After` (giây & HTTP-date); dừng sau 3 lần từ chối liên tiếp hoặc quá 2 giờ cooldown; phục hồi sau 20 trang | `test_22` – `test_23`, `test_30` – `test_31`, `test_38` – `test_39` |
| **GEO & `NullableSum` (Bước 6)** | Che URL/email giữ nguyên offset, gập dấu Việt NFC & NFD, tỉa span bị bao trùm; không nhận nhầm `openseo.so.evil.example`; luật Monoid `NullableSum` và tách `None` khỏi `Some(0)` trong `compute_share_of_voice` | `test_24` – `test_26`, `test_42` – `test_43` |
| **MCP & Kiểm toán 8 trang (Bước 7)** | Replay 2 lần khớp tuyệt đối, cổng credit render JS (`-32001`), JSON-RPC 2.0 hợp lệ, báo cáo Markdown/HTML tự chứa `< 80 KB` không chứa thẻ `<script>` | `test_27` – `test_28`, `test_45` – `test_46` |

```bash
cargo clippy --manifest-path code/Cargo.toml -p ch118 --all-targets --locked -- -D warnings
cargo test --manifest-path code/Cargo.toml -p ch118 --locked
rustc --edition 2024 --test -D warnings -o /tmp/wf_ch118 code/ch118/src/main.rs && /tmp/wf_ch118 && rm -f /tmp/wf_ch118
```

---

## 7. Đối chiếu liên ngôn ngữ, kiến trúc & Chuẩn mực *Effective Rust*

Việc tái dựng động cơ `every-app/open-seo` (`v0.1.34`, Cloudflare Workers + Durable Object SQLite) và `TahaHachana/OpenSEO` sang lõi Rust 2024 thuần `std` bộc lộ rõ cách hệ thống kiểu tĩnh, Newtype và cấu trúc đại số thay thế các lớp kiểm tra runtime trong những hệ sinh thái khác.

### 7.1. Bảng đối chiếu liên ngôn ngữ & kiến trúc

| Khía cạnh thiết kế | `C / C++` | `TypeScript (every-app/open-seo v0.1.34)` | `Go` | `Rust 2024 (ch118 thuần std)` |
|---|---|---|---|---|
| **Chính sách URL & Chặn SSRF** | Chuỗi `char*`/`std::string` trần; dễ sót kiểm tra IPv4-mapped `::ffff:` ở hop redirect | Chuỗi `string` đi qua `isCrawlableUrl` & `resolveStartUrlRedirects`; vẫn phụ thuộc kỷ luật người gọi | `net/url.URL` + `net.IP.IsPrivate()` (chỉ thêm từ Go 1.17, dễ quên CGNAT `100.64.0.0/10`) | Newtype **`SafePublicUrl`** (*Parse, Don't Validate*) khóa trường `canonical` private + `resolve_start_url_redirects` kiểm từng hop |
| **Tách HTML & Tọa độ lỗi** | Thư viện C (libxml2/gumbo) cấp phát cả cây nút DOM dễ gây rò rỉ hoặc tràn RAM | `cheerio`/`parse5` dựng cây DOM (ngốn 5–10x RAM HTML), còn chuỗi JS dùng **UTF-16 code unit** | `golang.org/x/net/html` tokenizer ít cấp phát nhưng thiếu kiểu tổng `AnalyzerAcc` bất biến | **`HtmlTokenIter` + `Iterator::fold`** bộ nhớ `O(1)` kèm `SourceMap` tính `line`/`column` chuẩn ký tự **UTF-8** |
| **Tổng hợp phát hiện (Monoid)** | `std::vector` phải tự viết vòng lặp loại trùng; cộng bộ đếm thủ công dễ nhân đôi khi retry | Gửi từng lô lên SQLite với `INSERT OR IGNORE` / `ON CONFLICT` ở tầng I/O | `map[string]Finding` thiếu thứ tự xác định và không bảo đảm đồng cấu bộ đếm | **`AuditReport` Commutative Idempotent Monoid** (`BTreeSet<Finding>` + đồng cấu `SeverityCounts`/`PenaltySum`) |
| **Đồ thị liên kết & Frontier** | Tự quản lý con trỏ cạnh dễ tạo chu trình vô tận hoặc thiếu dữ liệu khi duyệt | Truy vấn SQL đệ quy/nhiều lượt trên `AuditScratchpad` (Durable Object SQLite) | `map` có thứ tự lặp **ngẫu nhiên hóa theo thiết kế**, làm lệch thứ tự xuất lỗi & frontier | **`SiteGraph` & `FrontierState`** thuần trên `BTreeMap`/`BTreeSet` (bắt chu trình không đầu 2 lượt, chống đói sitemap) |
| **GEO Span & Share of Voice** | Thao tác `char*` thô dễ cắt đôi ký tự tiếng Việt đa byte hoặc dấu tổ hợp NFD | RegExp JS dùng chỉ số UTF-16 và `number \| null` dễ trượt giữa `null` với `0` ở phép `?? 0` | `[]byte`/`[]rune` phải tự ánh xạ bảng offset; `nil` vs `0` đòi `*uint64` nhiều nhánh kiểm | `fold_diacritics_with_offsets` nới `ends` cho NFD + vị nhóm **`NullableSum(Option<u64>)`** tách `None` khỏi `Some(0)` |

### 7.2. Hộp Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (*Effective Rust*, `✅`)

Năm cặp đối mẫu dưới đây tóm lược những lỗi phổ biến nhất khi hiện thực lại OpenSEO bằng Rust 2024:

**1. Cắt lát cắt `&text[s..e]` theo index chuỗi đã chuẩn hóa trên tiếng Việt (`panic!`) vs Ánh xạ bảng `starts`/`ends` giữ trọn cụm Unicode:**

```rust,ignore
// ❌ ĐỐI MẪU: Tính offset trên chuỗi chữ thường/bỏ dấu rồi đem index đó cắt vào `&text` gốc — panic ngay trên chữ có dấu!
fn bad_extract_span(text: &str, needle_ascii: &str) -> &str {
    let folded = text.to_lowercase().replace('đ', "d").replace('à', "a");
    let start = folded.find(needle_ascii).unwrap();
    let end = start + needle_ascii.len();
    &text[start..end] // Lệch byte vì 'Đ' (2B) -> 'd' (1B), cắt giữa ký tự UTF-8 gây panic!
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Ghi nhận bảng ánh xạ byte gốc theo từng byte của `folded` và nới `ends` qua dấu tổ hợp NFD
fn good_fold_slice<'a>(text: &'a str, needle: &str) -> Option<&'a str> {
    let mut folded = String::new();
    let mut starts = Vec::new();
    let mut ends = Vec::new();
    for (b_start, ch) in text.char_indices() {
        let b_end = b_start + ch.len_utf8();
        if ('\u{0300}'..='\u{036F}').contains(&ch) {
            if let Some(last) = ends.last_mut() {
                *last = b_end;
            }
            continue;
        }
        let mapped = match ch {
            'đ' | 'Đ' => Some('d'),
            'à' | 'á' | 'À' | 'Á' => Some('a'),
            c if c.is_ascii() => Some(c.to_ascii_lowercase()),
            _ => None,
        };
        if let Some(ascii) = mapped {
            folded.push(ascii);
            starts.push(b_start);
            ends.push(b_end);
        } else {
            let mut buf = [0u8; 4];
            let encoded = ch.encode_utf8(&mut buf);
            folded.push_str(encoded);
            for _ in 0..encoded.len() {
                starts.push(b_start);
                ends.push(b_end);
            }
        }
    }
    let m_start = folded.find(needle)?;
    let m_end = m_start + needle.len();
    Some(&text[starts[m_start]..ends[m_end - 1]])
}

fn main() {
    let text = "Tại Đà Nẵng: Cafe\u{0301} Pro";
    assert_eq!(good_fold_slice(text, "da"), Some("Đà"));
    assert_eq!(good_fold_slice(text, "cafe"), Some("Cafe\u{0301}"));
}
```

**2. Cộng dồn thẳng `counts` khi ghép `AuditReport` (phá luật lũy đẳng) vs Dùng `BTreeSet<Finding>` làm gốc chân lý:**

```rust,ignore
// ❌ ĐỐI MẪU: Cộng trực tiếp `counts` khi ghép báo cáo — chạy lại cùng trang làm gấp đôi số lỗi & điểm phạt!
struct BadReport {
    findings: Vec<(&'static str, &'static str)>,
    critical: usize,
}
impl BadReport {
    fn combine(&self, other: &Self) -> Self {
        let mut all = self.findings.clone();
        all.extend(other.findings.iter().copied());
        Self { findings: all, critical: self.critical + other.critical } // Phá luật r.combine(&r) == r!
    }
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Hợp tập `BTreeSet` theo khóa dedup rồi tính lại bộ đếm đồng cấu
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
struct GoodReport {
    findings: BTreeSet<(&'static str, &'static str, &'static str)>,
    total: usize,
}

impl GoodReport {
    fn combine(&self, other: &Self) -> Self {
        let merged: BTreeSet<_> = self.findings.union(&other.findings).copied().collect();
        let total = merged.len();
        Self { findings: merged, total }
    }
}

fn main() {
    let r = GoodReport {
        findings: BTreeSet::from([("missing-title", "https://shop.example/", "")]),
        total: 1,
    };
    assert_eq!(r.combine(&r), r);
}
```

**3. Dùng `&str` trần cho URL & tự cắt `/` cuối vs Newtype `SafePublicUrl` + giữ nguyên trailing `/`:**
- ❌ **Đối mẫu**: Nhận URL dưới dạng `&str` ở `fetcher.fetch(...)` và ép `path.trim_end_matches('/')` trong `normalize_dot_segments`, dẫn tới rò lọt SSRF qua hop chuyển hướng và vòng lặp vô tận 301 `/path -> /path/` trên CMS.
- ✅ **Chuẩn mực**: Khóa `SafePublicUrl::canonical` là trường riêng tư, chỉ khởi tạo qua `SafePublicUrl::parse` (kèm DNS check ở mỗi hop), và giữ nguyên dấu `/` cuối trong `ParsedUrl::path`.

**4. Chỉ duyệt chuỗi redirect từ đỉnh bậc vào `0` & phát `OrphanPage` khi crawl chưa hoàn tất:**
- ❌ **Đối mẫu**: Tin rằng mọi chu trình redirect đều có ít nhất một đỉnh bậc vào `0`, hoặc tính anti-join tìm trang mồ côi khi `crawl_complete == false`.
- ✅ **Chuẩn mực**: Quét **2 lượt** trong `find_redirect_chains_and_loops` (lượt 2 dọn mọi đỉnh chưa nằm trong `walked`), loại `FetchClass::Blocked` khỏi link gãy, và khóa cứng `find_orphan_pages` sau điều kiện `crawl_complete && link_graph_complete`.

**5. Ép `None` thành `0` trong Share of Voice & dùng `HashMap` cho đồ thị/JSON-RPC:**
- ❌ **Đối mẫu**: Dùng `.unwrap_or(0)` trên `Option<u64>` trước khi tính tỷ lệ phần trăm (khiến đối thủ thiếu dữ liệu bị ghi thành `0.0%`), hoặc lưu `SiteGraph::pages` và `FrontierState::entries` trong `HashMap` làm kết quả crawl thay đổi ngẫu nhiên.
- ✅ **Chuẩn mực**: Giữ `NullableSum(Option<u64>)` tách biệt `None` với `Some(0)`, và dùng **`BTreeMap`/`BTreeSet`** xuyên suốt 7 bước để `run_site_audit` cho đầu ra giống nhau từng bit.

---

## 8. Rào chắn an toàn, giới hạn phạm vi & bản đồ nâng cấp

Để đảm bảo an toàn khi chạy giáo trình và tính tất định từng bit trên Linux, macOS và Windows, `code/ch118` chủ ý đặt ra các rào chắn:
- **Không socket & DNS thật:** thay bằng trait `PageFetcher` và `DnsResolver` nhằm tránh phát sinh lưu lượng quét web ra Internet hoặc phụ thuộc môi trường mạng.
- **Không nhúng engine trình duyệt hay SQLite ngoài:** `RenderDiff` nhận `PageAnalysis` từ hai nguồn thô và đã render; trạng thái frontier nằm gọn trong `BTreeMap` thuần `std` thay vì Durable Object SQLite như production.
- **Không gọi DataForSEO / OpenAI API thật:** dữ liệu AI Visibility và Share of Voice mô phỏng qua `CrossPlatformOutcome` tĩnh.

| Lớp trong `ch118` (`std` thuần) | Thành phần thay thế ở Production | Tương ứng trong OpenSEO thật |
|---|---|---|
| `PageFetcher` + `DnsResolver` + `SafePublicUrl` | `reqwest` tắt auto-redirect (`Policy::none()`) + hàm tra DoH kiểm từng hop trước khi mở TCP | `url-policy.ts`, `discovery.ts` |
| `FrontierState` + `ThrottleState` + `SiteGraph` | SQLite (`WITHOUT ROWID` cho bảng ánh xạ link) / Durable Object lưu checkpoint theo chunk | `AuditScratchpad.ts`, `scratchpad-sql.ts` |
| `RenderDiff::compare` (đối chiếu 2 bản `PageAnalysis`) | Playwright / Chromium headless chạy hydration cho các trang bị gắn cờ `javascript_shell` | `TahaHachana/OpenSEO` `render.rs` |
| `CrossPlatformOutcome` tĩnh + `dispatch_mcp` | Bộ thu thập đa nền tảng LLM API + máy chủ MCP `stdio`/SSE (`rmcp`) | `aiVisibilityMatching.ts`, `shareOfVoice.ts`, `mcp/server.ts` |

---

## 9. Bảng tra cứu lỗi biên dịch `rustc` (`E0xxx`), Clippy & bẫy thiết kế

### 9.1. Bảng mã lỗi `rustc` (`E0xxx`) & Clippy tiêu biểu trong `ch118`

| Triệu chứng / Mã lỗi | Nguyên nhân gốc rễ trong `ch118` | Cách sửa chuẩn Rust 2024 |
|---|---|---|
| **`E0308`** (`mismatched types: expected &SafePublicUrl, found &str`) | Truyền URL chuỗi thô trực tiếp vào `crawler_headers_for` hoặc `discover_urls` bỏ qua bước kiểm tra SSRF | Phân tích qua `SafePublicUrl::parse(raw, &dns)` hoặc `SafePublicUrl::parse_crawlable(raw)` ở biên |
| **`E0277`** (`the trait bound f64: Eq is not satisfied` / `Finding: Ord`) | Gắn `#[derive(Eq)]` lên struct chứa `share_pct: Option<f64>` (`ShareOfVoiceEntry`) hoặc quên cài `Ord` cho khóa `BTreeSet<Finding>` | Chỉ derive `PartialEq` cho kiểu chứa `f64`, và cài đủ `PartialEq + Eq + PartialOrd + Ord` cho `Finding` |
| **`E0502`** (`cannot borrow *entries as mutable because it is also borrowed as immutable`) | Giữ tham chiếu `&str` từ `entries.get(...)` hoặc duyệt `state.entries.values()` trong lúc chèn phần tử mới vào `state.entries` | Clone khóa/chuỗi cần thiết hoặc thu thập vector khóa tạm trước khi đột biến `BTreeMap` |
| **`E0382`** (`borrow of moved value: state` / `acc`) | Truyền `FrontierState` vào `step_frontier(state, ...)` hoặc `ThrottleState` vào `on_429(...)` theo giá trị rồi đọc lại biến cũ | Gán lại kết quả `(next_state, effects) = step_frontier(state, ...)` theo luồng sở hữu tuyến tính |
| **`E0038`** (`the trait PageFetcher is not dyn compatible`) | Thêm phương thức generic `<F>` vào `PageFetcher` hoặc `DnsResolver` đang được truyền dưới dạng `&dyn PageFetcher` | Giữ chữ ký phương thức trên trait dùng kiểu cụ thể (`&SafePublicUrl`, `&BTreeMap<String, String>`) |
| **`dead_code` / `clippy::collapsible_if`** | Biên dịch binary `-D warnings` không có `#![allow(dead_code)]` với hàm `pub` chưa nối vào `main()`, hoặc `if` lồng nhau sau `let Some(...)` | Đưa API công khai vào luồng trình diễn trong `fn main()` và dùng `let ... && ...` chuẩn Rust 2024 |

### 9.2. Thực nghiệm chẩn đoán trực tiếp từ `rustc --edition 2024` (`E0277`, `E0308`, `E0502`, `E0382`)

Hai đoạn mã dưới đây tái hiện trực tiếp 4 lỗi biên dịch hay gặp nhất khi mở rộng `ShareOfVoiceEntry`, `SafePublicUrl` và `FrontierState` (dùng ```` ```rust,ignore ```` để minh họa lỗi):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI KIỂU & NEWTYPE (minh họa E0277 và E0308):
#[derive(Debug, Clone, PartialEq, Eq)]
struct ShareEntry {
    label: String,
    share_pct: Option<f64>,
}

struct SafeUrl(String);

fn send_headers(url: &SafeUrl) -> usize {
    url.0.len()
}

fn bad_type_usage() -> usize {
    send_headers("https://shop.example/")
}
```

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI MƯỢN & DI CHUYỂN (minh họa E0502 và E0382):
use std::collections::BTreeMap;

fn bad_borrow_and_move(entries: &mut BTreeMap<String, String>, state: Vec<String>) -> usize {
    let cur = entries.get("https://shop.example/").unwrap();
    entries.insert("https://shop.example/next".to_string(), format!("{cur}/2"));
    let n = cur.len();

    drop(state);
    n + state.len()
}
```

Đầu ra chẩn đoán thực tế quan sát từ `rustc --edition 2024`:

```text
error[E0277]: the trait bound `f64: Eq` is not satisfied
 --> src/main.rs:5:5
  |
2 | #[derive(Debug, Clone, PartialEq, Eq)]
  |                                   -- in this derive macro expansion
...
5 |     share_pct: Option<f64>,
  |     ^^^^^^^^^^^^^^^^^^^^^^ the trait `Eq` is not implemented for `f64`

error[E0308]: mismatched types
  --> src/main.rs:15:18
   |
15 |     send_headers("https://shop.example/")
   |     ------------ ^^^^^^^^^^^^^^^^^^^^^^^ expected `&SafeUrl`, found `&str`

error[E0502]: cannot borrow `*entries` as mutable because it is also borrowed as immutable
 --> src/main.rs:5:5
  |
4 |     let cur = entries.get("https://shop.example/").unwrap();
  |               ------- immutable borrow occurs here
5 |     entries.insert("https://shop.example/next".to_string(), format!("{cur}/2"));
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
6 |     let n = cur.len();
  |             --- immutable borrow later used here

error[E0382]: borrow of moved value: `state`
 --> src/main.rs:9:9
  |
3 | fn bad_borrow_and_move(entries: &mut BTreeMap<String, String>, state: Vec<String>) -> usize {
  |                                                                ----- move occurs because `state` has type `Vec<String>`, which does not implement the `Copy` trait
...
8 |     drop(state);
  |          ----- value moved here
9 |     n + state.len()
  |         ^^^^^ value borrowed here after move
```

Cách sửa chuẩn Rust 2024 biên dịch sạch `0` cảnh báo:

```rust
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
struct GoodShareEntry {
    label: String,
    share_pct: Option<f64>,
}

struct SafeUrl(String);

impl SafeUrl {
    fn parse(raw: &str) -> Result<Self, &'static str> {
        if raw.starts_with("https://") {
            Ok(Self(raw.to_string()))
        } else {
            Err("chỉ nhận https")
        }
    }
}

fn send_headers(url: &SafeUrl) -> usize {
    url.0.len()
}

fn good_borrow_and_move(
    entries: &mut BTreeMap<String, String>,
    state: Vec<String>,
) -> (Vec<String>, usize) {
    let cur = entries.get("https://shop.example/").cloned().unwrap_or_default();
    let n = cur.len();
    entries.insert("https://shop.example/next".to_string(), format!("{cur}/2"));
    let total = n + state.len();
    (state, total)
}

fn main() {
    let safe = SafeUrl::parse("https://shop.example/").unwrap();
    let mut entries = BTreeMap::from([(safe.0.clone(), "ok".to_string())]);
    let (state, total) = good_borrow_and_move(&mut entries, vec!["seed".to_string()]);
    let entry = GoodShareEntry { label: state[0].clone(), share_pct: Some(100.0) };
    assert_eq!(send_headers(&safe), 21);
    assert_eq!(total, 3);
    assert_eq!(entry.share_pct, Some(100.0));
}
```

### 9.3. Bẫy thiết kế & logic đặc thù OpenSEO

| Triệu chứng / Bẫy logic | Nguyên nhân gốc rễ | Cách sửa chuẩn Rust 2024 |
|---|---|---|
| **Cắt chuỗi `&text[s..e]` hoảng loạn trên tiếng Việt** | Tính vị trí từ chuỗi đã bỏ dấu hoặc gộp khoảng trắng rồi đem index byte đó cắt vào chuỗi UTF-8 gốc | Dùng bảng ánh xạ `starts`/`ends` theo từng byte từ `fold_diacritics_with_offsets` và nới `ends` khi gặp dấu tổ hợp |
| **Điểm sức khỏe bị trừ gấp đôi khi ghép lại báo cáo** | Cộng trực tiếp `SeverityCounts` khi union hai `AuditReport` chứa phát hiện trùng khóa | Coi `BTreeSet<Finding>` là gốc chân lý và tính lại `counts`/`penalty` đồng cấu sau phép hợp hai tập |
| **Redirect loop `a <-> b` bị bỏ sót hoàn toàn** | Chỉ duyệt xuất phát từ các đỉnh redirect có bậc vào bằng 0 (`!redirect_targets.contains(url)`) | Bổ sung lượt 2 quét mọi đỉnh redirect chưa nằm trong tập `walked` |
| **Tự ý cắt dấu `/` cuối gây vòng lặp 508** | Chuẩn hóa `/blog/` thành `/blog` trong `resolve_url` khi máy chủ lại 301 `/blog -> /blog/` | Giữ nguyên dấu `/` cuối trong `ParsedUrl::path`, chỉ sắp xếp tham số query và bỏ thẻ neo `#fragment` |
| **Hàng trăm thẻ `<meta>`/`<title>` trong `<svg>` làm sai tiêu đề** | Đếm mọi thẻ `<title>` gặp đầu tiên mà không theo dõi độ sâu thẻ cha không chứa nội dung | Tăng `suppress_depth` khi vào `<svg>`, `<noscript>`, `<script>`, `<style>`; chỉ nhận `<title>` đầu tiên khi `suppress_depth == 0` |
| **Thử kiểm tra SSRF với `169.254.169.254` nhưng nhận `BlockedHost` thay vì `PrivateIp`** | Thứ tự kiểm tra đặt `BLOCKED_HOSTS` trước kiểm tra dải IP riêng tư | Phân biệt rõ trong mô hình lỗi: host cloud metadata bị chặn ở danh sách `BLOCKED_HOSTS`, còn dải nội bộ khác (như `::ffff:127.0.0.1` hay `100.64.0.1`) rơi vào `PrivateIp` |
| **Cảnh báo `dead_code` khi chạy `cargo clippy --all-targets`** | Biên dịch crate binary với `-D warnings` không có `#![allow(dead_code)]`, có hàm `pub` chỉ gọi trong `#[cfg(test)]` | Đưa toàn bộ API công khai vào luồng trình diễn kiểm toán và MCP trong `fn main()` |

---

## 10. Bài tập thực hành

Mỗi bài tập dưới đây biên dịch trực tiếp cùng `code/ch118/src/main.rs` dưới `rustc --edition 2024`.

### Bài 1 — Cổng `SafePublicUrl`, Chặn Redirect SSRF Từng Hop & `CrawlerAccess`

Viết hàm `pub fn exercise_ssrf_redirect_and_credential_scope()`:
1. Tạo `MockDnsResolver` ánh xạ `"shop.example"` → `["93.184.216.34"]` và `"rebind.example"` → `["10.0.0.9"]`.
2. Xác nhận `SafePublicUrl::parse` từ chối `"http://[::ffff:127.0.0.1]/"` (`PrivateIp`), `"http://100.64.0.5/"` (`PrivateIp`) và `"https://rebind.example/"` (`DnsResolvedPrivateIp`).
3. Tạo `CrawlerAccess` cho `"shop.example"` với header `"signature" = "sig-ok"` và `expires_at_ms = Some(5_000)`. Xác nhận `crawler_headers_for` chỉ gửi `"signature"` khi URL là `https://shop.example/...` tại `now_ms = 1_000`, và tự động bỏ header này trên `https://www.shop.example/...`, `http://shop.example/...`, hoặc khi `now_ms = 5_000`.
4. Cài một `PageFetcher` giả chuyển hướng `https://shop.example/go` → `http://169.254.169.254/latest` và chứng minh `resolve_start_url_redirects` chặn ở hop chuyển hướng bằng `Err(UrlPolicyError::BlockedHost)`.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `SafePublicUrl::parse(..., &dns)` để tạo các URL đích hợp lệ trước khi truyền vào `crawler_headers_for`. Trong `PageFetcher` giả, trả `status: 302` kèm khóa `"location"` viết thường trong `BTreeMap` headers.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_ssrf_redirect_and_credential_scope() {
    let mut dns = MockDnsResolver::new();
    dns.insert("shop.example", ["93.184.216.34"]);
    dns.insert("www.shop.example", ["93.184.216.34"]);
    dns.insert("rebind.example", ["10.0.0.9"]);

    assert_eq!(
        SafePublicUrl::parse("http://[::ffff:127.0.0.1]/", &dns),
        Err(UrlPolicyError::PrivateIp)
    );
    assert_eq!(
        SafePublicUrl::parse("http://100.64.0.5/", &dns),
        Err(UrlPolicyError::PrivateIp)
    );
    assert_eq!(
        SafePublicUrl::parse("https://rebind.example/", &dns),
        Err(UrlPolicyError::DnsResolvedPrivateIp)
    );

    let access = CrawlerAccess {
        host: "shop.example".to_string(),
        headers: BTreeMap::from([("signature".to_string(), "sig-ok".to_string())]),
        expires_at_ms: Some(5_000),
    };
    let u_https = SafePublicUrl::parse("https://shop.example/a", &dns).unwrap();
    let u_www = SafePublicUrl::parse("https://www.shop.example/a", &dns).unwrap();
    let u_http = SafePublicUrl::parse("http://shop.example/a", &dns).unwrap();

    assert_eq!(
        crawler_headers_for(&u_https, Some(&access), 1_000)
            .get("signature")
            .map(String::as_str),
        Some("sig-ok")
    );
    assert!(!crawler_headers_for(&u_www, Some(&access), 1_000).contains_key("signature"));
    assert!(!crawler_headers_for(&u_http, Some(&access), 1_000).contains_key("signature"));
    assert!(!crawler_headers_for(&u_https, Some(&access), 5_000).contains_key("signature"));

    struct HopEvilFetcher;
    impl PageFetcher for HopEvilFetcher {
        fn fetch(&self, url: &SafePublicUrl, _: &BTreeMap<String, String>) -> HttpResponse {
            if url.as_str() == "https://shop.example/go" {
                HttpResponse {
                    status: 302,
                    headers: BTreeMap::from([(
                        "location".to_string(),
                        "http://169.254.169.254/latest".to_string(),
                    )]),
                    body: String::new(),
                    response_time_ms: 5,
                    fetch_class: FetchClass::Ok,
                }
            } else {
                HttpResponse {
                    status: 200,
                    headers: BTreeMap::new(),
                    body: String::new(),
                    response_time_ms: 5,
                    fetch_class: FetchClass::Ok,
                }
            }
        }
    }
    assert_eq!(
        resolve_start_url_redirects(
            "https://shop.example/go",
            &HopEvilFetcher,
            &dns,
            Some(&access),
            1_000
        ),
        Err(UrlPolicyError::BlockedHost)
    );
}
```

</details>

---

### Bài 2 — Bộ tách HTML không DOM, `SourceMap` & `RenderDiff`

Viết hàm `pub fn exercise_streaming_html_sourcemap_and_render_diff()`:
1. Phân tích chuỗi HTML chứa `<svg><title>Icon</title></svg>`, `<title>Shop &amp; SEO</title>`, `<noscript><p>Hidden</p></noscript>`, `<p>one</p><p>two</p>`, và thẻ lồng `<a href="/a">First<a href="/b" rel="nofollow">Second</a>`. Xác nhận `title == "Shop & SEO"`, `body_text == "one two"`, `links.len() == 2` (`links[0].anchor.as_deref() == Some("First")`, `links[1].is_nofollow`).
2. Dùng `SourceMap::new("héllo <h1>Xin chào</h1>")` để tìm `tag_offsets("h1")` và xác nhận vị trí tính theo ký tự Unicode là `Position { line: 1, column: 7 }`.
3. Phân tích vỏ SPA `<div id="__next">Loading</div><script src="/app.js"></script>` (xác nhận `javascript_shell == true`), rồi so với DOM sau render `<h1><span>Open</span> <span>SEO</span></h1><a href="/pricing">Pricing</a>` qua `RenderDiff::compare`, xác nhận `links_added == vec!["https://shop.example/pricing"]`.

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Gọi `analyze_html(html, url, 200, 10, None)` cho cả tài liệu thô và tài liệu sau render; nhớ rằng `SourceMap::position` trả chỉ số dòng và cột bắt đầu từ `1`.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_streaming_html_sourcemap_and_render_diff() {
    let html = r#"<head><svg><title>Icon</title></svg><title>Shop &amp; SEO</title></head>
        <body><noscript><p>Hidden</p></noscript><p>one</p><p>two</p>
        <a href="/a">First<a href="/b" rel="nofollow">Second</a></body>"#;
    let parsed = analyze_html(html, "https://shop.example/", 200, 10, None);
    assert_eq!(parsed.title, "Shop & SEO");
    assert!(parsed.body_text.starts_with("one two"));
    assert_eq!(parsed.links.len(), 2);
    assert_eq!(parsed.links[0].anchor.as_deref(), Some("First"));
    assert!(parsed.links[1].is_nofollow);

    let sm = SourceMap::new("héllo <h1>Xin chào</h1>");
    let h1_off = sm.tag_offsets("h1");
    assert_eq!(sm.position(h1_off[0]), Position { line: 1, column: 7 });

    let raw_spa = analyze_html(
        r#"<div id="__next">Loading</div><script src="/app.js"></script>"#,
        "https://shop.example/app",
        200,
        20,
        None,
    );
    assert!(raw_spa.javascript_shell);

    let rendered = analyze_html(
        r#"<h1><span>Open</span> <span>SEO</span></h1><a href="/pricing">Pricing</a>"#,
        "https://shop.example/app#view",
        200,
        80,
        None,
    );
    let diff = RenderDiff::compare(
        &raw_spa,
        "https://shop.example/app",
        &rendered,
        "https://shop.example/app#view",
    );
    assert!(diff.has_changes());
    assert_eq!(
        diff.links_added,
        vec!["https://shop.example/pricing".to_string()]
    );
}
```

</details>

---

### Bài 3 — Luật Monoid `AuditReport` & Đồ thị `SiteGraph` (Chu trình không đầu & Trang mồ côi)

Viết hàm `pub fn exercise_audit_monoid_and_headless_cycles()`:
1. Tạo ba `AuditReport` từ ba `Finding` (trong đó có một `Finding` trùng khóa giữa hai báo cáo), chứng minh cả 4 luật: đơn vị (`empty().combine(&a) == a`), kết hợp (`(a <> b) <> c == a <> (b <> c)`), giao hoán (`a <> b == b <> a`), và lũy đẳng (`a <> a == a` với `counts().total() == findings().len()`).
2. Dựng `SiteGraph` gồm: chuỗi 2 redirect `c1 -> c2 -> home`, chu trình không đầu `x <-> y`, trang `404` và trang WAF `403` (`FetchClass::Blocked`) đều được `home` liên kết tới, cùng một trang `200` mồ côi `orphan`.
3. Xác nhận `find_redirect_chains_and_loops` phát đúng 1 `RedirectChain` và 1 `RedirectLoop`, `find_broken_internal_links` chỉ báo trang `404`, và `find_orphan_pages` chỉ phát hiện `orphan` khi `crawl_complete && link_graph_complete`.

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `SlimPage` trực tiếp khi dựng `BTreeMap<String, SlimPage>` và giữ `word_count > 0`, `fetch_class: FetchClass::Ok`, `status_code: 200` cho các trang `200` bình thường (ngoại trừ trang WAF `403` đặt `fetch_class: FetchClass::Blocked`).

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_audit_monoid_and_headless_cycles() {
    let f1 = Finding::new(
        AuditIssueType::MissingTitle,
        "https://shop.example/a",
        "",
        "missing title",
        None,
    );
    let f2 = Finding::new(
        AuditIssueType::BrokenInternalLink,
        "https://shop.example/a",
        "https://shop.example/404",
        "broken",
        None,
    );
    let f3 = Finding::new(
        AuditIssueType::SlowResponse,
        "https://shop.example/b",
        "",
        "slow",
        None,
    );
    let r1 = AuditReport::from_findings([f1.clone(), f2.clone()]);
    let r2 = AuditReport::from_findings([f2, f3]);
    let r3 = AuditReport::from_finding(f1);

    assert_eq!(AuditReport::empty().combine(&r1), r1);
    assert_eq!(r1.combine(&r2).combine(&r3), r1.combine(&r2.combine(&r3)));
    assert_eq!(r1.combine(&r2), r2.combine(&r1));
    assert_eq!(r1.combine(&r1), r1);
    assert_eq!(r1.counts().total(), r1.findings().len());

    let mk = |url: &str, status: u16, fc: FetchClass, redir: Option<&str>| SlimPage {
        url: url.to_string(),
        status_code: status,
        fetch_class: fc,
        title: url.to_string(),
        meta_description: String::new(),
        content_hash: fnv1a_hex(url),
        redirect_url: redir.map(str::to_string),
        word_count: 200,
        is_indexable: true,
        canonical_url: None,
        header_canonical_url: None,
    };

    let pages = BTreeMap::from([
        (
            "https://shop.example/".to_string(),
            mk("https://shop.example/", 200, FetchClass::Ok, None),
        ),
        (
            "https://shop.example/c1".to_string(),
            mk(
                "https://shop.example/c1",
                301,
                FetchClass::Ok,
                Some("https://shop.example/c2"),
            ),
        ),
        (
            "https://shop.example/c2".to_string(),
            mk(
                "https://shop.example/c2",
                301,
                FetchClass::Ok,
                Some("https://shop.example/"),
            ),
        ),
        (
            "https://shop.example/x".to_string(),
            mk(
                "https://shop.example/x",
                302,
                FetchClass::Ok,
                Some("https://shop.example/y"),
            ),
        ),
        (
            "https://shop.example/y".to_string(),
            mk(
                "https://shop.example/y",
                302,
                FetchClass::Ok,
                Some("https://shop.example/x"),
            ),
        ),
        (
            "https://shop.example/404".to_string(),
            mk("https://shop.example/404", 404, FetchClass::Ok, None),
        ),
        (
            "https://shop.example/waf".to_string(),
            mk("https://shop.example/waf", 403, FetchClass::Blocked, None),
        ),
        (
            "https://shop.example/orphan".to_string(),
            mk("https://shop.example/orphan", 200, FetchClass::Ok, None),
        ),
    ]);
    let out_links = BTreeMap::from([(
        "https://shop.example/".to_string(),
        BTreeSet::from([
            "https://shop.example/404".to_string(),
            "https://shop.example/waf".to_string(),
        ]),
    )]);

    let g = SiteGraph {
        pages: pages.clone(),
        out_links: out_links.clone(),
        crawl_complete: true,
        link_graph_complete: true,
    };
    let redir_rep = g.find_redirect_chains_and_loops();
    assert_eq!(
        redir_rep
            .findings()
            .iter()
            .filter(|f| f.issue_type == AuditIssueType::RedirectChain)
            .count(),
        1
    );
    assert_eq!(
        redir_rep
            .findings()
            .iter()
            .filter(|f| f.issue_type == AuditIssueType::RedirectLoop)
            .count(),
        1
    );
    assert_eq!(g.find_broken_internal_links(50).findings().len(), 1);
    assert_eq!(g.find_orphan_pages("https://shop.example/").findings().len(), 1);

    let incomplete = SiteGraph {
        pages,
        out_links,
        crawl_complete: false,
        link_graph_complete: true,
    };
    assert_eq!(
        incomplete.find_orphan_pages("https://shop.example/"),
        AuditReport::empty()
    );
}
```

</details>

---

### Bài 4 — `FrontierState` Chống Đói Sitemap & Đóng Mạch `ThrottleState` 429

Viết hàm `pub fn exercise_frontier_anti_starvation_and_429_halt()`:
1. Khởi tạo `FrontierState::new(3)`, nạp `SeedStart` (`https://shop.example/`) và `SeedSitemap` (`["https://shop.example/important"]`).
2. Claim chunk 1 (`limit: 1`), ghi `RecordSuccess` với 3 liên kết bẫy phân trang (`https://shop.example/tag/1`..`3`).
3. Claim chunk 2 (`limit: 2`): chứng minh vì `pending_sitemap_count == 1 > pages_left_after (0)`, hiệu ứng `FetchUrls` bắt buộc phải lấy `"https://shop.example/important"` trước bẫy tag.
4. Trên `ThrottleState::default()`, đẩy 3 URL khác nhau mỗi URL gặp 429 liên tiếp 2 lần (`Retry-After: Some("10")`), chứng minh `retry_allowed` bằng `true` ở lần đầu rồi `false` ở lần 2, và sau URL thứ 3 bị từ chối hẳn thì `stopped == true` và `next_ready_at` trả `None`.

<details><summary><b>Bài tập 4 — Gợi ý</b></summary>

Với `ThrottleState`, mỗi cuộc gọi `on_429` tiêu thụ sở hữu `self` và trả về `(ThrottleState, bool)`, giúp kiểm tra trực tiếp không cần biến đổi tại chỗ.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

```rust
pub fn exercise_frontier_anti_starvation_and_429_halt() {
    let f = FrontierState::new(3);
    let (f, _) = step_frontier(
        f,
        FrontierEvent::SeedStart {
            url: "https://shop.example/".to_string(),
        },
    );
    let (f, _) = step_frontier(
        f,
        FrontierEvent::SeedSitemap {
            urls: vec!["https://shop.example/important".to_string()],
        },
    );
    let (f, eff1) = step_frontier(
        f,
        FrontierEvent::ClaimChunk {
            chunk_no: 1,
            limit: 1,
        },
    );
    assert_eq!(
        eff1,
        vec![FrontierEffect::FetchUrls {
            chunk_no: 1,
            urls: vec!["https://shop.example/".to_string()],
        }]
    );
    let (f, _) = step_frontier(
        f,
        FrontierEvent::RecordSuccess {
            chunk_no: 1,
            url: "https://shop.example/".to_string(),
            depth: Some(0),
            discovered_links: vec![
                "https://shop.example/tag/1".to_string(),
                "https://shop.example/tag/2".to_string(),
                "https://shop.example/tag/3".to_string(),
            ],
        },
    );
    let (_f, eff2) = step_frontier(
        f,
        FrontierEvent::ClaimChunk {
            chunk_no: 2,
            limit: 2,
        },
    );
    assert_eq!(
        eff2,
        vec![FrontierEffect::FetchUrls {
            chunk_no: 2,
            urls: vec!["https://shop.example/important".to_string()],
        }]
    );

    let mut th = ThrottleState::default();
    for (idx, url) in [
        "https://shop.example/r1",
        "https://shop.example/r2",
        "https://shop.example/r3",
    ]
    .iter()
    .enumerate()
    {
        let (next, allow_1) = th.on_429(url, Some("10"), (idx as u64) * 30_000 + 1_000);
        assert!(allow_1);
        let (next2, allow_2) = next.on_429(url, Some("10"), (idx as u64) * 30_000 + 12_000);
        assert!(!allow_2);
        th = next2;
    }
    assert!(th.stopped);
    assert_eq!(th.next_ready_at(120_000, 500_000), None);
}
```

</details>

---

### Bài 5 — GEO `ai_mention_spans`, `NullableSum` & Cổng Credit MCP

Viết hàm `pub fn exercise_geo_mentions_sov_monoid_and_mcp()`:
1. Gọi `ai_mention_spans` trên `"Truy cập https://brand.example hoặc mail team@brand.example; chọn Brand Pro tại Hà Nội."` với danh sách `["Brand", "Brand Pro", "Hà Nội"]`; chứng minh trích được đúng `["Brand Pro", "Hà Nội"]` (không dính URL/email và tỉa span `"Brand"` bị bao trùm).
2. Xác nhận `ai_prompt_is_branded("brand.example.evil.org", "", "brand.example") == false`.
3. Chạy `compute_share_of_voice` cho mục tiêu `"Brand"` (`Some(20)`) và 2 đối thủ `"ZeroComp"` (`Some(0)`), `"NoDataComp"` (không có trong response); xác nhận `denominator == 20`, `"ZeroComp"` có `share_pct == Some(0.0)`, còn `"NoDataComp"` có `mentions == None`.
4. Gọi `dispatch_mcp` với `McpToolCall::RunSiteAudit` có `render_js: true` khi `AuditCredits { available: 5, per_rendered_page: 2 }` và `max_pages: 10`; kiểm tra chuỗi trả về từ `render_json_rpc_response` chứa mã lỗi `"-32001"`.

<details><summary><b>Bài tập 5 — Gợi ý</b></summary>

Dùng `MockSiteFixture::standard_8_page()` làm cả `fetcher` và `dns` cho `dispatch_mcp`. Khi tìm mục nhập trong `ShareOfVoiceReport::entries`, lọc theo `entry.label == "ZeroComp"`.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

```rust
pub fn exercise_geo_mentions_sov_monoid_and_mcp() {
    let text = "Truy cập https://brand.example hoặc mail team@brand.example; chọn Brand Pro tại Hà Nội.";
    let spans = ai_mention_spans(text, &["Brand", "Brand Pro", "Hà Nội"]);
    let slices: Vec<&str> = spans.iter().map(|s| &text[s.start..s.end]).collect();
    assert_eq!(slices, vec!["Brand Pro", "Hà Nội"]);
    assert!(!ai_prompt_is_branded(
        "brand.example.evil.org",
        "",
        "brand.example"
    ));

    let n = NullableSum::empty();
    let s20 = NullableSum(Some(20));
    assert_eq!(n.combine(&s20), s20);
    assert_eq!(s20.combine(&n), s20);

    let outcomes = vec![CrossPlatformOutcome {
        platform: "perplexity".to_string(),
        success: true,
        items: vec![
            PlatformBrandItem {
                key: "Brand".to_string(),
                mentions: Some(20),
            },
            PlatformBrandItem {
                key: "ZeroComp".to_string(),
                mentions: Some(0),
            },
        ],
    }];
    let sov = compute_share_of_voice(&outcomes, "Brand", &["ZeroComp", "NoDataComp"]).unwrap();
    assert_eq!(sov.denominator, 20);
    let zero = sov.entries.iter().find(|e| e.label == "ZeroComp").unwrap();
    assert_eq!(zero.share_pct, Some(0.0));
    let nodata = sov
        .entries
        .iter()
        .find(|e| e.label == "NoDataComp")
        .unwrap();
    assert_eq!(nodata.mentions, None);

    let fixture = MockSiteFixture::standard_8_page();
    let mut clock = VirtualClock::new(1_000);
    let mut mcp = McpServerState::new(AuditCredits {
        available: 5,
        per_rendered_page: 2,
    });
    let res = dispatch_mcp(
        &mut mcp,
        McpRequest {
            id: 7,
            call: McpToolCall::RunSiteAudit {
                start_url: "https://shop.example/".to_string(),
                max_pages: 10,
                exclude_paths: vec![],
                render_js: true,
            },
        },
        &fixture,
        &fixture,
        &mut clock,
    );
    let rpc = render_json_rpc_response(7, &res);
    assert!(rpc.contains("-32001"));
}
```

</details>

---

## 11. Tóm tắt, Checklist áp dụng & Liên kết

- **An toàn ranh giới SSRF từng hop:** `SafePublicUrl` và `crawler_headers_for` bảo vệ trước IP nội bộ, `::ffff:` mapped, DNS rebinding và ngăn rò rỉ credential khi chuyển hướng sang host khác hoặc HTTP.
- **Tách HTML một lượt không DOM:** `HtmlTokenIter` + `Iterator::fold` giữ bộ nhớ O(1), xử lý đúng `<svg><title>`, `<noscript>`, khoảng trắng thẻ khối, đóng ngầm `<a>`, đếm từ CJK/Việt và vỏ SPA `javascript_shell`.
- **Vị nhóm kiểm toán & Đồ thị liên kết:** `AuditReport` khử trùng lặp qua `BTreeSet` nên lũy đẳng khi replay; `SiteGraph` bắt cả chuỗi redirect có đầu lẫn chu trình không đầu `a<->b` và không gắn lỗi mồ côi khi crawl chưa trọn vẹn.
- **Chống đói sitemap & GEO chuẩn xác:** `FrontierState` giữ slot cho `in_sitemap` trước bẫy tag vô hạn; `ai_mention_spans` giữ nguyên byte offset qua dấu tiếng Việt; `NullableSum` bảo vệ mẫu số Share of Voice khỏi nhầm lẫn `None` với `Some(0)`.

### Checklist khi xây dựng trình kiểm toán Web & GEO bằng Rust 2024 + FP

- [ ] Tách triệt để `SafePublicUrl::parse` (kiểm tra cả DNS ở biên) khỏi chuỗi thô, kiểm tra lại tại mọi hop `3xx` và khóa `CrawlerAccess` theo exact-host + HTTPS + hạn dùng.
- [ ] Dùng bộ tách streaming không DOM kèm giới hạn bộ sưu tập (`1_000` link/ảnh) để triệt tiêu nguy cơ OOM khi quét trang mega-menu.
- [ ] Đặt mọi phát hiện vào `BTreeSet` có khóa `(issue_type, page_url, dedupe_key)` và tính lại điểm sức khỏe đồng cấu từ tập đã khử trùng lặp.
- [ ] Khóa phát hiện `OrphanPage` sau điều kiện `crawl_complete && link_graph_complete` và loại `FetchClass::Blocked` khỏi `BrokenInternalLink`.
- [ ] Kiểm thử toàn bộ các luật Monoid (`AuditReport`, `NullableSum`), chống đói sitemap và hồi phục `429` trên fixture tổng hợp trước khi gắn vỏ mạng thật.

### Nguồn tham khảo kiến trúc

- [every-app/open-seo](https://github.com/every-app/open-seo) (`v0.1.34`, commit `67c22388ece0ed8a7cdc0ea99120875263459a53`): `url-policy.ts`, `discovery.ts`, `page-analyzer.ts`, `crawl-throttle.ts`, `audit-issues.ts`, `page-reporters.ts`, `multipage-checks.ts`, `AuditScratchpad.ts`, `scratchpad-sql.ts`, `aiVisibilityMatching.ts`, `shareOfVoice.ts`, `mcp/server.ts`.
- [TahaHachana/OpenSEO](https://github.com/TahaHachana/OpenSEO) (commit `dc68a977c781ebcc1d068d8a2b9f793e9db3e8cf`): `crates/openseo-core/src/{source.rs, render.rs, rules/mod.rs}`.
- [RFC 9309 — Robots Exclusion Protocol](https://www.rfc-editor.org/rfc/rfc9309) và [RFC 9110 — Retry-After](https://www.rfc-editor.org/rfc/rfc9110).

Chương trước: [Chương 117 — Xây Dựng Oh-My-Pi Từ Đầu](chuong_117.md) · Chương tiếp theo: [Chương 119 — Xây Dựng OpenDesign Từ Đầu](chuong_119.md). Tiếp tục theo [ROADMAP](ROADMAP.md).

---

## Tài liệu gốc & Đọc thêm

1. Gary Bernhardt — *Functional Core, Imperative Shell* (SCNA, 2012) & Greg Young — *CQRS Documents and Event Sourcing*.
2. Gérard Huet — *The Zipper* (Journal of Functional Programming 7(5), 1997): duyệt và chỉnh sửa cấu trúc cây bất biến.
3. Các kho mã nguồn mở tham chiếu clean-room: `anomalyco/opencode` (MIT), `every-app/open-seo` (MIT), `nexu-io/open-design` (Apache-2.0).
