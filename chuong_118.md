# Chương 118: Xây Dựng OpenSEO Từ Đầu — Bộ Tách HTML Không DOM, Monoid Kiểm Toán, Đồ Thị Liên Kết & Đánh Giá Hiển Thị AI GEO (Building OpenSEO from Scratch: Zero-DOM Streaming Audit, Link-Graph Cycles & AI Visibility GEO)

> **Phạm vi clean-room & ranh giới bài học:** Chương này phân tích và tái tạo từ số không các thành phần lõi của **OpenSEO** (`every-app/open-seo` v0.1.34 tại commit `67c22388ece0ed8a7cdc0ea99120875263459a53`, kết hợp `SourceMap` và `RenderDiff` từ dự án Rust `TahaHachana/OpenSEO` tại commit `dc68a977c781ebcc1d068d8a2b9f793e9db3e8cf`) bằng **100% Rust 2024 thuần `std`** và `#![forbid(unsafe_code)]`. Toàn bộ crate `code/ch118` chạy **offline và tất định 100%**: không mở socket HTTP, không truy vấn DNS thật, không đọc/ghi đĩa thật và không gọi API trả phí ngoài Internet. Mọi thao tác mạng và thời gian đều đi qua `MockSiteFixture`, `MockDnsResolver` và `VirtualClock`.

---

## 1. Giới thiệu, phạm vi clean-room & mục tiêu học tập

Nếu các chương trước xây dựng lõi tác tử lập trình (OpenCode, Oh-My-OpenCode, OpenCode Rune, Pi, Oh-My-Pi), thì **Chương 118** mở rộng sang một **tác tử miền dữ liệu thực tế**: một trình kiểm toán kỹ thuật SEO toàn trang kết hợp đánh giá khả năng xuất hiện thương hiệu trong câu trả lời của mô hình ngôn ngữ lớn — thường gọi là **GEO (Generative Engine Optimization)**.

Tại sao một công cụ kiểm toán trang web và GEO lại là bài toán tuyệt vời cho **Rust 2024 + Lập trình hàm (Functional Programming)**?

- Trong `every-app/open-seo`, bản gốc từng dùng trình phân tích DOM đầy đủ (`cheerio`/`parse5`), tiêu tốn bộ nhớ gấp 5–10 lần kích thước HTML gốc và gây tràn bộ nhớ (OOM) trên worker 128 MB khi chạy song song. Giải pháp thực tế là **một máy trạng thái gập một lượt (single-pass `Iterator::fold`)** chỉ giữ vài bộ đếm độ sâu O(1).
- Quy trình kiểm toán phân tán phải chịu được bước chạy lại (retry) mà không nhân đôi lỗi trong cơ sở dữ liệu — đây chính là động lực trực tiếp cho cấu trúc **Vị nhóm giao hoán lũy đẳng (Commutative Idempotent Monoid)** trên `AuditReport` (kế thừa từ Chương 13–20).
- Đồ thị chuyển hướng, liên kết gãy và trang mồ côi dễ phát sinh dương tính giả nếu không nắm rõ bất biến tập hợp (loại trừ `noindex`, loại trừ trang 403 WAF, bắt chu trình không đầu, khóa phát hiện trang mồ côi khi phiên crawl chưa hoàn tất).
- Tính năng **GEO / Share of Voice** đòi hỏi che URL/email mà vẫn bảo toàn vị trí byte gốc trên chuỗi UTF-8 tiếng Việt có dấu, đồng thời phân biệt rạch ròi giữa `None` ("không có dữ liệu") và `Some(0)` ("đo được bằng 0") bằng vị nhóm `NullableSum`.

> Tham chiếu liên chương: kiến thức đại số Monoid và *Parse, Don't Validate* nằm ở Chương 18–20; kỹ thuật bóc tách văn bản và chỉ mục tìm kiếm nằm ở Chương 30 và Chương 88. Chương này nâng các nguyên lý đó lên hệ thống kiểm toán web và MCP JSON-RPC hoàn chỉnh.

### Mục tiêu học tập

Sau khi hoàn thành chương này, bạn có thể:

1. Xây dựng Newtype `SafePublicUrl` chống giả mạo yêu cầu phía máy chủ (**SSRF**) trên IPv4 riêng tư, CGNAT `100.64.0.0/10`, link-local `169.254.169.254`, IPv6 ánh xạ IPv4 (`::ffff:127.0.0.1`), DNS rebinding, kèm kiểm tra lại ở từng hop redirect và giới hạn phạm vi gửi credential theo host/HTTPS (`CrawlerAccess`).
2. Cài đặt bộ phân tích `robots.txt` theo chuẩn RFC 9309 (ưu tiên nhóm `OpenSEO-Audit` trên `*`, quy tắc prefix dài nhất, `exclude_paths`) và bộ đọc XML sitemap đệ quy giới hạn độ sâu, số tài liệu và số byte.
3. Dựng bộ tách token HTML không dựng cây DOM bằng `HtmlTokenIter` và `Iterator::fold` (`AnalyzerAcc`) xử lý đúng `<title>` nằm trong `<svg>`, thẻ `<noscript>`/`<script>`/`<style>`, khoảng trắng quanh thẻ khối, đóng ngầm thẻ `<a>` lồng nhau, đếm từ CJK/tiếng Việt, phát hiện vỏ SPA `javascript_shell`, và ánh xạ vị trí `SourceMap` chính xác theo ký tự UTF-8.
4. Thiết kế hệ thống 37 biến thể `AuditIssueType`, `AuditReport` thỏa mãn đầy đủ luật Vị nhóm (đồng nhất, kết hợp, giao hoán, lũy đẳng khi retry) cùng `RenderDiff::compare` so sánh HTML thô với DOM sau khi chạy JavaScript.
5. Cài đặt các bộ phân tích đồ thị `SiteGraph` thuần túy (`find_duplicates`, `find_redirect_chains_and_loops` 2 lượt cho cả chu trình có đầu lẫn không đầu, `find_broken_internal_links` bỏ qua 403 WAF, và `find_orphan_pages` chỉ chạy khi crawl hoàn tất).
6. Vận hành hàng đợi ưu tiên `FrontierState` (bảo toàn ngân sách chống đói sitemap trước bẫy phân trang vô hạn) và `ThrottleState` xử lý `429 Retry-After` (thử lại tối đa 1 lần mỗi URL, dừng khi 3 URL liên tiếp bị từ chối hoặc quá 2 giờ chờ cộng dồn) dưới dạng hàm thuần túy `(State, Event) -> (State, Vec<Effect>)`.
7. Triển khai bộ khớp thương hiệu GEO `ai_mention_spans`, tính thị phần tiếng nói với vị nhóm `NullableSum`, và điều phối các công cụ qua bộ định tuyến `dispatch_mcp` cùng trình xuất báo cáo Markdown/HTML tự chứa.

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

`SafePublicUrl::parse` chuẩn hóa URL, kiểm tra giao thức HTTP(S), từ chối `user:pass@host`, dò `BLOCKED_HOSTS` và hậu tố nội bộ, kiểm tra IPv4/IPv6 (gồm `::ffff:` mapped) rồi đối chiếu toàn bộ bản ghi trả về từ `DnsResolver`. Ở phía discovery, `RobotsRules::parse` giới hạn đầu vào ở `500 KiB` và chọn nhóm `OpenSEO-Audit` nếu xuất hiện thay vì trộn lẫn với nhóm `*`.

### Bước 2: Streaming `Iterator::fold` qua `HtmlTokenIter` & `SourceMap`

Minh họa ngắn cơ chế không cấp phát cây DOM — `HtmlTokenIter` lướt qua chuỗi thô, chặn thẻ giả nằm trong `<script>` hoặc `<!-- ... -->` và đưa thẳng vào `Iterator::fold`:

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

### Bước 3: `AuditReport` Monoid & `RenderDiff`

`run_page_reporters` ngắn mạch sạch khi gặp `FetchClass::Blocked`, `FetchClass::RateLimited`, `5xx`, `4xx`, `3xx` hoặc tài liệu không phải HTML, đồng thời phát `JavascriptRenderingSuspected` thay cho `ThinContent`/`MissingTitle` khi phát hiện vỏ SPA rỗng (`javascript_shell == true`). Sau đó, `RenderDiff::compare` đối chiếu bản HTML thô với DOM sau render và bỏ qua khác biệt do khoảng trắng chia từ (`"SpringSale"` và `"Spring Sale"` coi như bằng nhau) hoặc phần `#fragment` trên URL.

### Bước 4: `SiteGraph` — 4 bộ phân tích liên trang

Trong `find_redirect_chains_and_loops`, nhiều cài đặt ngây thơ chỉ đi từ từng nút có bậc vào bằng `0` nên bỏ sót hoàn toàn chu trình khép kín (`loop-a <-> loop-b` hoặc tự trỏ `self -> self`). `SiteGraph` giải quyết bằng 2 lượt trên `BTreeMap`:
1. **Lượt 1:** xuất phát từ mọi nút redirect không nằm trong tập đích (`in-degree == 0`), theo dõi `walked` để một chuỗi `h1 -> h2 -> h3` chỉ phát đúng 1 `RedirectChain`, hoặc `RedirectLoop` nếu đuôi chuỗi quay lại nút đã đi qua.
2. **Lượt 2:** quét mọi nút redirect chưa nằm trong `walked` — đó chính xác là tập các chu trình không đầu — để ghi nhận mỗi chu trình đúng 1 lỗi `RedirectLoop`.

### Bước 5: `FrontierState` chống đói sitemap & `ThrottleState` 429

Khi hàm `step_frontier` nhận `FrontierEvent::ClaimChunk { chunk_no, limit }`, nó tính `pages_left_after = pages_left.saturating_sub(effective_limit)` và `pending_sitemap = state.pending_sitemap_count()`. Một URL phát hiện qua liên kết thông thường (`in_sitemap == false` và `depth != Some(0)`) chỉ được bốc khi `pending_sitemap <= pages_left_after`. Nếu `pending_sitemap > pages_left_after`, các slot còn lại được giữ cứng cho URL sitemap để bẫy phân trang vô hạn không thể đẩy sitemap ra ngoài ngân sách `max_pages`.

### Bước 6: GEO `ai_mention_spans` & `NullableSum`

Hàm `fold_diacritics_with_offsets` gập chữ hoa/thường và dấu tiếng Việt (cả dạng dựng sẵn NFC như `'Đ'`, `'à'` lẫn dạng tổ hợp NFD như `'e' + '\u{0301}'`) về ký tự Latin cơ bản, đồng thời lưu mảng `starts` và `ends` trỏ ngược về byte offset UTF-8 ban đầu. Khi dấu tổ hợp xuất hiện sau ký tự gốc, phần tử cuối của `ends` được nới rộng để `&text[span.start..span.end]` luôn cắt trọn vẹn cả cụm Unicode mà không bao giờ cắt đôi ký tự.

### Bước 7: Chạy mô phỏng kiểm toán & MCP server (`cargo run`)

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
```

---

## 7. Rào chắn an toàn, giới hạn phạm vi & bản đồ nâng cấp

Để đảm bảo an toàn khi chạy giáo trình và tính tất định từng bit trên Linux, macOS và Windows, `code/ch118` chủ ý đặt ra các rào chắn:
- **Không socket & DNS thật:** thay bằng trait `PageFetcher` và `DnsResolver` nhằm tránh phát sinh lưu lượng quét web ra Internet hoặc phụ thuộc môi trường mạng.
- **Không nhúng engine trình duyệt hay SQLite ngoài:** `RenderDiff` nhận `PageAnalysis` từ hai nguồn thô và đã render; trạng thái frontier nằm gọn trong `BTreeMap` thuần `std` thay vì Durable Object SQLite như production.
- **Không gọi DataForSEO / OpenAI API thật:** dữ liệu AI Visibility và Share of Voice mô phỏng qua `CrossPlatformOutcome` tĩnh.

Khi nâng cấp kiến trúc này thành dịch vụ kiểm toán thật:
1. Gắn `PageFetcher` với `reqwest` tắt tự động redirect (`Policy::none()`), tự cài hàm tra DoH trước khi mở kết nối TCP và tái sử dụng nguyên vẹn `SafePublicUrl` ở mỗi hop.
2. Lưu `FrontierState`, `ThrottleState` và `SiteGraph` vào SQLite (`WITHOUT ROWID` cho bảng ánh xạ link để tối ưu lượt ghi giống `AuditScratchpad`).
3. Nối `RenderDiff::compare` với Playwright/Chromium headless để tự động chụp DOM sau hydration đối với các trang bị gắn cờ `javascript_shell`.

---

## 8. Bảng tra cứu lỗi biên dịch `rustc` / `clippy` & bẫy thiết kế

| Triệu chứng / Mã lỗi | Nguyên nhân gốc rễ | Cách sửa chuẩn Rust 2024 |
|---|---|---|
| **Cắt chuỗi `&text[s..e]` hoảng loạn trên tiếng Việt** | Tính vị trí từ chuỗi đã bỏ dấu hoặc gộp khoảng trắng rồi đem index byte đó cắt vào chuỗi UTF-8 gốc | Dùng bảng ánh xạ `starts`/`ends` theo từng byte từ `fold_diacritics_with_offsets` và nới `ends` khi gặp dấu tổ hợp |
| **Điểm sức khỏe bị trừ gấp đôi khi ghép lại báo cáo** | Cộng trực tiếp `SeverityCounts` khi union hai `AuditReport` chứa phát hiện trùng khóa | Coi `BTreeSet<Finding>` là gốc chân lý và tính lại `counts`/`penalty` đồng cấu sau phép hợp hai tập |
| **Redirect loop `a <-> b` bị bỏ sót hoàn toàn** | Chỉ duyệt xuất phát từ các đỉnh redirect có bậc vào bằng 0 (`!redirect_targets.contains(url)`) | Bổ sung lượt 2 quét mọi đỉnh redirect chưa nằm trong tập `walked` |
| **Tự ý cắt dấu `/` cuối gây vòng lặp 508** | Chuẩn hóa `/blog/` thành `/blog` trong `resolve_url` khi máy chủ lại 301 `/blog -> /blog/` | Giữ nguyên dấu `/` cuối trong `ParsedUrl::path`, chỉ sắp xếp tham số query và bỏ thẻ neo `#fragment` |
| **Hàng trăm thẻ `<meta>`/`<title>` trong `<svg>` làm sai tiêu đề** | Đếm mọi thẻ `<title>` gặp đầu tiên mà không theo dõi độ sâu thẻ cha không chứa nội dung | Tăng `suppress_depth` khi vào `<svg>`, `<noscript>`, `<script>`, `<style>`; chỉ nhận `<title>` đầu tiên khi `suppress_depth == 0` |
| **Thử kiểm tra SSRF với `169.254.169.254` nhưng nhận `BlockedHost` thay vì `PrivateIp`** | Thứ tự kiểm tra đặt `BLOCKED_HOSTS` trước kiểm tra dải IP riêng tư | Phân biệt rõ trong mô hình lỗi: host cloud metadata bị chặn ở danh sách `BLOCKED_HOSTS`, còn dải nội bộ khác (như `::ffff:127.0.0.1` hay `100.64.0.1`) rơi vào `PrivateIp` |
| **Cảnh báo `dead_code` khi chạy `cargo clippy --all-targets`** | Biên dịch crate binary với `-D warnings` không có `#![allow(dead_code)]`, có hàm `pub` chỉ gọi trong `#[cfg(test)]` | Đưa toàn bộ API công khai vào luồng trình diễn kiểm toán và MCP trong `fn main()` |

---

## 9. Bài tập thực hành

Mỗi bài tập dưới đây biên dịch trực tiếp cùng `code/ch118/src/main.rs` dưới `rustc --edition 2024`.

### Bài 1 — Cổng `SafePublicUrl`, Chặn Redirect SSRF Từng Hop & `CrawlerAccess`

Viết hàm `pub fn exercise_ssrf_redirect_and_credential_scope()`:
1. Tạo `MockDnsResolver` ánh xạ `"shop.example"` → `["93.184.216.34"]` và `"rebind.example"` → `["10.0.0.9"]`.
2. Xác nhận `SafePublicUrl::parse` từ chối `"http://[::ffff:127.0.0.1]/"` (`PrivateIp`), `"http://100.64.0.5/"` (`PrivateIp`) và `"https://rebind.example/"` (`DnsResolvedPrivateIp`).
3. Tạo `CrawlerAccess` cho `"shop.example"` với header `"signature" = "sig-ok"` và `expires_at_ms = Some(5_000)`. Xác nhận `crawler_headers_for` chỉ gửi `"signature"` khi URL là `https://shop.example/...` tại `now_ms = 1_000`, và tự động bỏ header này trên `https://www.shop.example/...`, `http://shop.example/...`, hoặc khi `now_ms = 5_000`.
4. Cài một `PageFetcher` giả chuyển hướng `https://shop.example/go` → `http://169.254.169.254/latest` và chứng minh `resolve_start_url_redirects` chặn ở hop chuyển hướng bằng `Err(UrlPolicyError::BlockedHost)`.

<details><summary>Gợi ý</summary>

Dùng `SafePublicUrl::parse(..., &dns)` để tạo các URL đích hợp lệ trước khi truyền vào `crawler_headers_for`. Trong `PageFetcher` giả, trả `status: 302` kèm khóa `"location"` viết thường trong `BTreeMap` headers.

</details>

<details><summary>Lời giải</summary>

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

<details><summary>Gợi ý</summary>

Gọi `analyze_html(html, url, 200, 10, None)` cho cả tài liệu thô và tài liệu sau render; nhớ rằng `SourceMap::position` trả chỉ số dòng và cột bắt đầu từ `1`.

</details>

<details><summary>Lời giải</summary>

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

<details><summary>Gợi ý</summary>

Dùng `SlimPage` trực tiếp khi dựng `BTreeMap<String, SlimPage>` và giữ `word_count > 0`, `fetch_class: FetchClass::Ok`, `status_code: 200` cho các trang `200` bình thường (ngoại trừ trang WAF `403` đặt `fetch_class: FetchClass::Blocked`).

</details>

<details><summary>Lời giải</summary>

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

<details><summary>Gợi ý</summary>

Với `ThrottleState`, mỗi cuộc gọi `on_429` tiêu thụ sở hữu `self` và trả về `(ThrottleState, bool)`, giúp kiểm tra trực tiếp không cần biến đổi tại chỗ.

</details>

<details><summary>Lời giải</summary>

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

<details><summary>Gợi ý</summary>

Dùng `MockSiteFixture::standard_8_page()` làm cả `fetcher` và `dns` cho `dispatch_mcp`. Khi tìm mục nhập trong `ShareOfVoiceReport::entries`, lọc theo `entry.label == "ZeroComp"`.

</details>

<details><summary>Lời giải</summary>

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

## 10. Tóm tắt, Checklist áp dụng & Liên kết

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
