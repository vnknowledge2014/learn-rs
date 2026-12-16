# Chương 106: An ninh Không dây & Phòng lab OSWP Tổng hợp — RF, 802.11, WPA2/WPA3, Handshake, PMKID & Evil Twin (Wireless Security & OSWP Lab)

> **Phạm vi & Cam kết đạo đức:** Chương này phục vụ học tập trong lab có ủy quyền. Mọi capture, địa chỉ, mật khẩu và nhật ký đều là dữ liệu tổng hợp. Crate `ch106` (`MockWiFiLab`) không mở socket, không nhận tên interface, không bật monitor mode, không phát frame và không có chức năng deauthentication. Đây là mô hình clean-room từ các chuẩn công khai (`IEEE 802.11`, `FIPS 180-4`, `RFC 2104`, `RFC 8018`), không phải công cụ tấn công mạng thật.

---

## 1. Giới thiệu & Mục tiêu học tập

### Bài toán kỹ thuật thực tế: vì sao "bốn vạch sóng" và "trùng tên SSID" đánh lừa người kiểm thử?

Trong một sự cố mạng khuôn viên doanh nghiệp (campus Wi-Fi incident), nhóm vận hành nhận hai báo cáo tưởng chừng mâu thuẫn: tại sảnh tầng 3, laptop hiển thị **đủ 4 vạch sóng** (`RSSI = -48 dBm`) trên mạng `CORP-WIFI.example` nhưng kết nối rớt liên tục và rò rỉ yêu cầu xác thực PEAP cũ; trong khi ở phòng họp kế bên, máy đo chỉ thấy **2 vạch** (`RSSI = -62 dBm`) nhưng mọi phiên `WPA2-Enterprise` đều ổn định. Nếu chỉ nhìn thanh trạng thái của hệ điều hành hoặc tên SSID, kỹ sư rất dễ kết luận sai theo một trong hai thái cực:

1. **Nhầm nhiễu vật lý thành tấn công** (hoặc ngược lại): cùng mức `-48 dBm`, nhưng nếu nhiễu nền (noise floor) tại sảnh vọt lên `-56 dBm` do chồng kênh 40 MHz trên băng 2.4 GHz, tỷ số tín hiệu trên nhiễu SNR chỉ còn 8 dB — đủ để tỷ lệ truyền lại (retry flag trên `FrameControl`) tăng vọt và khiến EAP timeout.
2. **Kết luận vội về Evil Twin chỉ từ BSSID mới**: trong một **ESS (Extended Service Set)** doanh nghiệp, hàng chục Access Point phát chung một SSID `CORP-WIFI.example` với các BSSID khác nhau để hỗ trợ roaming. Một BSSID lạ chỉ là dấu hiệu khởi đầu; điều phân biệt điểm roaming hợp pháp với một AP giả mạo là **sự hạ cấp đồng thời** của chuẩn bảo mật (`Enterprise` → `Personal`/`Open`), chính sách `PMF`, cấu hình CA/server EAP và profile vô tuyến.

Kế thừa kiến thức xử lý byte và giao thức mạng ở [Chương 65](chuong_65.md), hàm băm mật mã ở [Chương 70](chuong_70.md), mô hình PBKDF2 và bẻ khoá ngoại tuyến ở [Chương 101](chuong_101.md) cũng như kiến trúc tác tử kiểm thử ở [Chương 105](chuong_105.md), Chương 106 mở đầu **Phần II (OSWP, Active Directory, Agentic OSINT & Red Team Methodology)** bằng cách biến toàn bộ chuỗi đánh giá không dây thành một phòng thí nghiệm định kiểu (typed), tất định và chạy độc lập bằng Rust 2024 thuần `std`. Bạn có thể tra cứu thuật ngữ Việt–Anh xuyên suốt chương tại [Bảng thuật ngữ](GLOSSARY.md).

Một buổi kiểm tra không dây có trách nhiệm luôn phải trả lời rạch ròi bốn câu hỏi phân tầng:

1. Ta đang quan sát **tầng vật lý RF**, **khung MAC 802.11**, hay **cấu hình xác thực/khoá phiên**?
2. Dữ liệu đã thu thập có đủ bằng chứng để kết luận không, hay mới chỉ là một chỉ dấu đơn lẻ?
3. Nếu tồn tại finding cấu hình, log hoặc telemetry nào phát hiện được nó và lộ trình khắc phục ra sao?
4. Phép thử có nằm trong phạm vi ủy quyền, giữ nguyên provenance và có bước tái kiểm tra sau cleanup không?

```text
Sóng RF ──▶ Frame 802.11 ──▶ BSS / SSID ──▶ Xác thực ────▶ Khoá phiên ──▶ Telemetry
   │             │               │              │               │             │
dBm / SNR   beacon / retry   BSSID / ESS   PSK / EAP / SAE  MIC / replay  detection
```

### Bảng Ma trận 8 Bất biến Kỹ thuật & Kiểm chứng Thực nghiệm

Mọi mô-đun trong crate `ch106` đều bảo vệ các bất biến vật lý, giao thức và mật mã rõ ràng. Toàn bộ 33 unit tests trong `code/ch106/src/main.rs` chứng minh trực tiếp các bất biến sau:

| STT | Bất biến | Định nghĩa toán học / Hệ thống | Kiểm chứng trong `code/ch106` |
|---|---|---|---|
| **1** | **Tính hữu hạn & Miền RF** | $P_{\text{dBm}}$ phải hữu hạn trong $[-150, +30]$; trong `SignalMeasurement`, $N_{\text{dBm}} \le \text{RSSI}_{\text{dBm}} \le 0$ và $\text{RSSI}_{\text{dBm}} \ge -127$. | `dbm_formula_and_boundaries`, `snr_uses_difference_of_dbm_and_converts_to_linear`, `ptk_slicing_and_dbm_milliwatt_boundaries_are_enforced` |
| **2** | **Phân hoạch Kênh Bonding** | Mọi kênh $\text{width} \in \{20, 40, 80, 160\}$ phải chứa kênh primary trong một khối kênh rời nhau hợp lệ của băng `2.4`/`5`/`6 GHz`. | `channels_validate_all_three_bands_and_widths`, `invalid_channel_width_and_bonding_are_errors`, `band6_channel_bonding_forms_disjoint_non_overlapping_blocks` |
| **3** | **Khung 802.11 Nghiêm ngặt** | Parser chỉ nhận Management (`type = 0`, `version = 0`), từ chối buffer cắt cụt, IE lặp/thiếu, SSID vượt 32 byte hoặc non-UTF-8 và mọi `TrailingBytes`. | `every_truncated_beacon_prefix_returns_error_without_panic`, `beacon_rejects_trailing_bytes_and_bad_ie_length`, `arbitrary_short_buffers_never_panic` |
| **4** | **Chuẩn PBKDF2 & PRF-SHA1** | $\text{PMK} = F_1 \parallel F_2[0..12]$ (4096 vòng, **ghép nối** chứ không XOR giữa các block); PTK sắp xếp $\min/\max$ địa chỉ và nonce. | `sha1_and_hmac_match_standard_vectors`, `pbkdf2_matches_rfc6070_and_rejects_zero_iterations`, `wpa2_pmk_matches_independent_4096_iteration_vector`, `ptk_matches_independent_prf512_vector` |
| **5** | **Toàn vẹn MIC & Constant-Time** | Thay đổi bất kỳ 1 bit nào trong PMK, payload EAPOL, nonce hoặc MAC đều làm `verify_mic` thất bại; so sánh bằng tích luỹ XOR. | `mic_fails_with_wrong_key_message_nonce_or_mac`, `constant_time_comparison_checks_content_and_length` |
| **6** | **Phân biệt Kiểu Handshake / PMKID** | `HandshakeCapture` (cần ANonce/SNonce/EAPOL/MIC) tách kiểu hoàn toàn với `PmkidRecord` (chỉ cần PMK, AA, SPA). | `pmkid_has_known_vector_and_is_distinct_from_handshake`, `offline_wordlist_success_failure_empty_and_attempt_count` |
| **7** | **Thận trọng Evil Twin** | Khác SSID trả `NotComparable`; chỉ khác BSSID trả `InsufficientEvidence`; Enterprise → Personal luôn bị gắn `SecurityDowngrade`. | `ssid_or_bssid_difference_alone_does_not_prove_evil_twin`, `multiple_independent_indicators_raise_confidence_without_claiming_certainty` |
| **8** | **Bằng chứng & Tính tất định** | Mọi `SecurityFinding` đều phải có `evidence`, `detection`, `remediation`; `MockWiFiLab::standard()` cho kết quả giống hệt nhau giữa mọi lần chạy. | `security_assessment_links_findings_to_defense_and_remediation`, `wpa3_pmf_mismatch_legacy_suites_and_incomplete_eap_are_flagged`, `standard_lab_and_scan_are_deterministic_and_sorted` |

### Mục tiêu học tập

Sau chương này, bạn có thể:

- Tính dBm từ miliwatt, tính SNR từ hiệu dBm và phân biệt kênh primary với channel bonding.
- Giải mã beacon và frame quản lý 802.11, theo dõi từng bước client gia nhập BSS.
- Phân biệt WEP, WPA/TKIP, WPA2-PSK, Enterprise, WPA3-SAE và vai trò bảo vệ của PMF.
- Suy ra PMK bằng PBKDF2-HMAC-SHA1 và ánh xạ PTK, KCK, KEK, GTK trong 4-way handshake.
- Tách biệt PMKID khỏi 4-way handshake ở cấp kiểu dữ liệu và kiểm chứng candidate ngoại tuyến.
- Tổng hợp chỉ dấu evil twin theo baseline mà không kết luận vội từ SSID trùng nhau.
- Gắn mỗi finding cấu hình với evidence, detection, remediation và bước tái kiểm tra sau sửa lỗi.

---

## 2. RF và PHY — Bản chất Vật lý, dBm, SNR & Kênh Truyền

Đừng bao giờ đánh giá mạng Wi-Fi chỉ bằng "số vạch sóng" trên giao diện đồ họa. Dưới góc độ phần cứng vô tuyến (RF front-end và PHY layer), card mạng không đo phần trăm pin: nó đo công suất điện từ thu được trên anten theo thang logarit và đối chiếu với mức nhiễu nền tại băng tần đang lắng nghe.

### 2.1 dBm là thang logarit, không phải phần trăm tuyến tính

dBm là mức công suất tuyệt đối đối chiếu với mốc chuẩn 1 mW (decibel-milliwatt):

$$P_{\text{dBm}} = 10 \log_{10}(P_{\text{mW}}), \qquad P_{\text{mW}} = 10^{P_{\text{dBm}} / 10}$$

Từ định nghĩa logarit này, ta rút ra các mốc vật lý cốt lõi:

- 0 dBm tương ứng 1 mW; 20 dBm tương ứng 100 mW; 30 dBm tương ứng 1000 mW (1 W).
- Trong đầu thu thực tế, **RSSI (Received Signal Strength Indicator)** thường là số âm: −45 dBm (31.6 nW) mạnh hơn −80 dBm (10 pW) tới 35 dB, tức là gấp hơn 3162 lần công suất thu.
- Mỗi khi giảm 3 dB, công suất giảm một nửa; mỗi khi giảm 10 dB, công suất giảm **mười lần**.

Tại sao `code/ch106` dùng struct `Dbm(f64)` thay vì truyền `f64` thô giữa các hàm? Trong Rust, một giá trị `f64` tự do có thể mang `f64::NAN`, `f64::INFINITY`, hoặc giá trị vô nghĩa như +500 dBm (lớn hơn công suất trạm phát radar!). Newtype `Dbm::new` từ chối mọi giá trị không hữu hạn (`MeasurementError::NonFinite`) và kẹp phạm vi mô phỏng trong `[−150.0, +30.0]` dBm (`MeasurementError::OutOfRange`), còn `Dbm::from_milliwatts` chặn công suất `<= 0` mW (`MeasurementError::InvalidPower`) trước khi gọi `.log10()`. Đây là giới hạn an toàn của phòng lab, không phải định mức phát xạ pháp lý của thiết bị vật lý.

### 2.2 SNR dùng phép trừ khi hai đại lượng cùng dBm

Vì cả tín hiệu thu (RSSI) lẫn nhiễu nền ($N$, noise floor) đều biểu diễn ở đơn vị logarit dBm, tỷ số công suất $\frac{S}{N}$ ở thang tuyến tính biến thành **phép trừ** ở thang dB:

$$\text{SNR}_{\text{dB}} = \text{RSSI}_{\text{dBm}} - N_{\text{dBm}}, \qquad \frac{S}{N} = 10^{\text{SNR}_{\text{dB}} / 10}$$

Ví dụ: với $\text{RSSI} = -52\text{ dBm}$ và $\text{noise floor} = -92\text{ dBm}$, ta thu được $\text{SNR} = -52 - (-92) = 40\text{ dB}$, tương ứng tỷ số công suất tuyến tính $10^{40/10} = 10\,000 : 1$. Tuyệt đối không lấy −52 chia cho −92: phép chia giữa hai đại lượng logarit là vô nghĩa về mặt thứ nguyên vật lý.

```rust
#[derive(Debug)]
struct Measurement {
    rssi_dbm: f64,
    noise_dbm: f64,
}

impl Measurement {
    fn snr_db(&self) -> f64 {
        self.rssi_dbm - self.noise_dbm
    }
}

fn main() {
    let sample = Measurement { rssi_dbm: -52.0, noise_dbm: -92.0 };
    assert_eq!(sample.snr_db(), 40.0);
    assert_eq!(10_f64.powf(sample.snr_db() / 10.0), 10_000.0);
}
```

Trong crate chính `ch106`, `SignalMeasurement::new` kiểm tra chặt hai điều kiện bổ sung: cả `rssi` và `noise_floor` đều nằm trong miền đầu thu Wi-Fi tổng hợp `[−127.0, 0.0]` dBm, đồng thời `RSSI ≥ noise floor` (`MeasurementError::SignalBelowNoise` nếu vi phạm). Lưu ý rằng một chipset/driver thu sóng thật đôi khi báo giá trị ngoại lệ do sai số hiệu chuẩn AGC (Automatic Gain Control); không được mang bất biến đơn giản của mock để áp đặt cứng lên mọi driver phần cứng ngoài đời.

### 2.3 Suy giảm và nhiễu trên đường truyền hai chiều

Bốn cơ chế làm suy thoái tín hiệu PHY mà người kiểm tra phải tách bạch trước khi nghi ngờ bảo mật:

- **Attenuation (Suy hao):** tường bê tông, kính tráng kim loại, cửa chống cháy và khoảng cách làm giảm công suất theo luật suy hao đường truyền tự do và hấp thụ vật liệu.
- **Interference (Nhiễu đồng kênh & chồng kênh):** thiết bị cùng kênh (co-channel) buộc CSMA/CA phải nhường kênh theo cơ chế backoff, làm tăng độ trễ; thiết bị chồng kênh (adjacent-channel, ví dụ kênh 1 và kênh 3 ở 2.4 GHz) gây nhiễu giải điều chế trực tiếp và làm tăng tỷ lệ retry.
- **Multipath (Đa đường):** sóng phản xạ tới anten lệch pha có thể gây triệt tiêu cục bộ (fading) hoặc được hệ thống nhiều anten (MIMO) tận dụng làm đa luồng không gian.
- **Noise floor (Nhiễu nền):** tổng công suất nhiễu nhiệt và nhiễu vô tuyến nền tại thời điểm đo; nó **không phải** là "số người dùng đang kết nối Wi-Fi".

Một bẫy kinh điển trong khảo sát RF là chỉ đo từ phía client nhìn về AP: AP thường có công suất phát TX và độ lợi anten lớn hơn nhiều so với điện thoại hay cảm biến IoT. Dù client nghe thấy beacon của AP ở mức −58 dBm, đường lên (uplink) từ client quay về AP có thể rớt xuống dưới ngưỡng giải điều chế MCS thấp nhất, khiến kết nối đứt gãy dù client "vẫn thấy đủ sóng".

### 2.4 Băng tần, Kênh Primary và Channel Bonding

| Băng tần | Vai trò & Đặc điểm trong lab | Lưu ý vận hành & Điều tiết |
|---|---|---|
| `2.4 GHz` | Kênh 1–14 cách nhau 5 MHz; ba kênh không chồng lấn kinh điển là `1`, `6`, `11`. | Phổ hẹp (~83.5 MHz), rất dễ nhiễu chồng kênh; bonding `40 MHz` gây nhiễu diện rộng. |
| `5 GHz` | Nhiều kênh 20 MHz không chồng lấn (`36..64`, `100..144`, `149..165`); hỗ trợ `20/40/80/160 MHz`. | Các kênh `52..144` chịu cơ chế **DFS** (Dynamic Frequency Selection) nhường radar. |
| `6 GHz` | Wi-Fi 6E / Wi-Fi 7; các kênh 20 MHz đánh số bước nhảy 4: `1, 5, 9, ..., 233`. | Bắt buộc dùng **WPA3 / PMF** theo hồ sơ Wi-Fi 6E; thiết bị và country code phải hỗ trợ. |

**Channel bonding** ghép các kênh 20 MHz liền kề thành kênh rộng hơn: 40 MHz ghép 2 kênh, 80 MHz ghép 4 kênh, 160 MHz ghép 8 kênh. Tuy nhiên, mọi frame điều khiển/quản lý cơ bản (beacon, probe, RTS/CTS) vẫn gắn chặt với một **kênh primary 20 MHz**. Bạn không "đổi kênh 36 thành kênh 80": kênh `36` ở độ rộng `80 MHz` vẫn có kênh primary là `36`, và dùng cả nhóm `[36, 40, 44, 48]`. Tương tự, trên băng `6 GHz`, vì khoảng cách giữa hai kênh 20 MHz liên tiếp là 4 đơn vị số kênh, nên một khối bonding gồm `k` kênh 20 MHz sẽ trải qua nhịp $\text{span} = 4k$ (`8` cho 40 MHz, `16` cho 80 MHz, `32` cho 160 MHz), tạo ra các khối hoàn toàn rời nhau như `[1, 5]`, `[9, 13]` ở `40 MHz` hay `[1, 5, 9, 13, 17, 21, 25, 29]` ở `160 MHz`.

```text
DẤU VẾT THỰC THI & BỘ NHỚ — Channel::new(Band::Ghz6, 5, ChannelWidth::Mhz160)
───────────────────────────────────────────────────────────────────────────────
1. Kiểm tra kênh primary trong băng 6 GHz:
   number = 5 ∈ 1..=233  và  (5 - 1) % 4 == 0  ──▶  HỢP LỆ

2. Tính phân hoạch nhóm bonding 160 MHz (count = 8 kênh 20 MHz):
   span = (count * 4) = 8 * 4 = 32
   base = 1 + ((5 - 1) / 32) * 32 = 1 + 0 = 1
   bonded = [1 + 0*4, 1 + 1*4, ..., 1 + 7*4] = [1, 5, 9, 13, 17, 21, 25, 29]

3. Bố cục bộ nhớ của struct `Channel` (Stack vs Heap trên 64-bit):
   ┌─────────────────────────── Stack (Channel) ───────────────────────────┐
   │ band: Band::Ghz6 (1B) │ number: 5u16 (2B) │ width: Mhz160 (1B)        │
   │ bonded: Vec<u16>  ──▶ [ ptr | len = 8 | cap = 8 ] (24B trên Stack)    │
   └─────────────────────────┬─────────────────────────────────────────────┘
                             ▼
   Heap: [ 1, 5, 9, 13, 17, 21, 25, 29 ]  (8 × 2 byte = 16 byte thuộc sở hữu `Channel`)
```

Lưu ý ở kênh `165` (băng 5 GHz) hoặc `233` (băng 6 GHz): chúng đứng lẻ ở rìa dải tần nên chỉ tạo được kênh `20 MHz`; mọi yêu cầu ghép `40/80/160 MHz` trên chúng đều bị `Channel::new` từ chối với `ChannelError::InvalidBonding`.

### 2.5 OFDM và OFDMA trong Wi-Fi 6

**OFDM (Orthogonal Frequency-Division Multiplexing)** chia một kênh thành hàng chục hoặc hàng trăm sóng mang con (subcarriers) trực giao để truyền song song, nhưng tại một thời điểm (TXOP), **toàn bộ kênh được cấp cho một phiên truyền của một client** (tương tự xe tải chở một đơn hàng lớn chạy trọn làn đường).

Wi-Fi 6 (`802.11ax`) bổ sung **OFDMA (Orthogonal Frequency-Division Multiple Access)**: chia nhỏ các sóng mang con thành từng **Resource Unit (RU)** để AP phục vụ nhiều client đồng thời trong cùng một cơ hội truyền, giảm đáng kể độ trễ và overhead tranh chấp cho gói tin nhỏ. Tuy nhiên, OFDMA là cơ chế hiệu năng ở tầng PHY/MAC: nó **không** tách mật khẩu hay thay thế cơ chế cách ly bảo mật giữa các client; một mật khẩu WPA2-PSK yếu dùng chung vẫn cho phép giải mã lưu lượng theo điều kiện giao thức cũ.

---

## 3. 802.11 MAC — Giải phẫu Frame, Parser Giới hạn & Recon Hợp pháp

Trước khi bàn đến handshake hay giải mã, người kiểm tra phải đọc được cấu trúc khung **802.11 MAC** ở cấp độ từng bit và từng byte.

### 3.1 SSID, BSSID, BSS và ESS

- **SSID (Service Set Identifier):** tên mạng quảng bá (tối đa 32 byte); có thể trùng nhau giữa nhiều AP hoặc giữa nhiều tổ chức khác nhau nên **không** phải định danh duy nhất toàn cầu.
- **BSSID (Basic Service Set Identifier):** định danh 48-bit của một BSS, trong chế độ infrastructure thường gắn với địa chỉ MAC radio của AP (mỗi radio/VAP có BSSID riêng).
- **ESS (Extended Service Set):** tập hợp nhiều BSS có cùng SSID được nối qua hệ thống phân phối (Distribution System) để client roaming xuyên suốt. Do đó, quan sát hai BSSID cùng phát một SSID là bình thường trong mạng doanh nghiệp, chưa đủ chứng minh evil twin.
- **Địa chỉ MAC:** 48-bit (6 octet). Mọi fixture trong crate `ch106` dùng bit **locally administered** (bit thứ 1 của octet đầu tiên bằng 1, ví dụ `0x02:...`) và hậu tố tên miền `.example` (RFC 2606) để tách biệt tuyệt đối với phần cứng thật.

### 3.2 Ba loại frame 802.11 và giải mã `FrameControl`

| Type (2 bit) | Tên loại | Ví dụ Subtype | Vai trò trong giao thức 802.11 |
|---|---|---|---|
| `0b00` (`0`) | **Management** | Beacon (`8`), Probe Req/Resp (`4`/`5`), Auth (`11`), Assoc Req/Resp (`0`/`1`), Deauth (`12`) | Khám phá mạng, thương lượng năng lực, xác thực MAC và liên kết BSS |
| `0b01` (`1`) | **Control** | ACK (`13`), RTS (`11`), CTS (`12`), BlockAck (`9`) | Điều phối truy cập môi trường (CSMA/CA), xác nhận nhận khung |
| `0b10` (`2`) | **Data** | Data (`0`), QoS Data (`8`), Null Data (`4`) | Đóng gói MSDU mang tải người dùng (EAPOL, IPv4/IPv6...) |

Hai byte đầu tiên của mọi khung 802.11 là trường **Frame Control (FC)** mã hoá **little-endian**. Bốn bit thấp nhất của byte đầu là `Protocol Version` (2 bit, luôn là `0`) và `Type` (2 bit), theo sau bởi `Subtype` (4 bit). Bit `11` (`0x0800`) là cờ **Retry**, bật lên khi khung đang được truyền lại do thiếu ACK hoặc nhiễu kênh. Hai byte cuối của header 24-byte là `Sequence Control`: 4 bit thấp chứa `fragment number`, 12 bit cao chứa `sequence number` (`0..4095`).

```rust
#[derive(Debug, PartialEq, Eq)]
struct FrameControl(u16);

impl FrameControl {
    fn version(self) -> u16 { self.0 & 0b11 }
    fn frame_type(self) -> u16 { (self.0 >> 2) & 0b11 }
    fn subtype(self) -> u16 { (self.0 >> 4) & 0b1111 }
    fn retry(self) -> bool { self.0 & 0x0800 != 0 }
}

fn main() {
    let beacon_retry = FrameControl(0x0880);
    assert_eq!(beacon_retry.version(), 0);
    assert_eq!(beacon_retry.frame_type(), 0);
    assert_eq!(beacon_retry.subtype(), 8);
    assert!(beacon_retry.retry());
}
```

### 3.3 Giải phẫu Beacon & Dấu vết Con trỏ TLV (`read_ie`)

Parser `WirelessFrame::parse` của `ch106` là một **subset parser có chủ đích** phục vụ giảng dạy: nó chỉ chấp nhận Management frame có header 24 byte, `version = 0`. Nếu gặp `Control` hoặc `Data`, parser trả về `Err(FrameError::UnsupportedFrameType(...))` thay vì đoán bừa body. Trong nhánh Management (`type = 0`), nó giải mã chi tiết ba subtype (`Beacon = 8`, `ProbeRequest = 4`, `Authentication = 11`), còn các subtype khác giữ nguyên dạng `ManagementBody::Other { subtype, payload }`.

Một `Beacon` hợp lệ trong subset gồm **24 byte header** + **12 byte fixed fields** + **các Information Elements (IE) dạng TLV (`Tag | Length | Value`)**:

```text
BẢN ĐỒ BYTE & DẤU VẾT CON TRỎ PARSER — Beacon("OSWP-LAB.example", ch=6, seq=7, retry=true)
──────────────────────────────────────────────────────────────────────────────────────────
Offset  Byte thô (LE)             Trường & Giá trị giải mã
──────  ────────────────────────  ────────────────────────────────────────────────────────
00..02  [0x80, 0x08]              FC = 0x0880 ─▶ version=0, type=0 (Mgmt), subtype=8, retry=true
02..04  [0x00, 0x00]              Duration / ID = 0
04..10  [ff, ff, ff, ff, ff, ff]  Addr1 (DA / Broadcast)
10..16  [02, 11, 22, 33, 44, 55]  Addr2 (SA / AP MAC)
16..22  [02, 11, 22, 33, 44, 55]  Addr3 (BSSID)
22..24  [0x70, 0x00]              SeqCtrl = 0x0070 ─▶ fragment = 0, sequence = 0x0070 >> 4 = 7
──────  ────────────────────────  ── body_bytes = &bytes[24..] ───────────────────────────
24..32  [08,07,06,05,04,03,02,01] Timestamp = 0x0102_0304_0506_0708 (8B)
32..34  [0x64, 0x00]              Beacon Interval = 100 TU (nếu == 0 ─▶ InvalidBeaconInterval)
34..36  [0x11, 0x04]              Capabilities = 0x0411 (2B)
──────  ────────────────────────  ── Vòng lặp read_ie (cursor khởi đầu = 12 trong body) ────
36..54  [0x00, 0x10, "OSWP-..."]  IE #1: tag=0 (SSID), len=16 ─▶ cursor nhảy 12 + 2 + 16 = 30
54..57  [0x03, 0x01, 0x06]        IE #2: tag=3 (DS Param), len=1, val=[6] ─▶ cursor nhảy 30 + 3 = 33
──────  ────────────────────────  ── Kiểm tra kết thúc: cursor (33) == body_bytes.len() (33) ✓
```

Parser trả lỗi rõ ràng thay vì panic cho mọi trường hợp dị dạng: buffer ngắn ở bất kỳ tiền tố nào (`Truncated`), `length` của IE vượt quá biên mảng (`checked_add` tránh integer overflow), thiếu trường bắt buộc (`MissingInformationElement`), lặp thẻ (`DuplicateInformationElement`), SSID quá 32 byte (`InvalidSsidLength`), chuỗi không hợp lệ UTF-8 (`InvalidUtf8Ssid`), kênh 0 (`InvalidChannelNumber`), tag ngoài subset (`UnsupportedInformationElement`), và đặc biệt là `TrailingBytes` nếu còn byte dư sau khi đã đọc đủ `SSID` và `DS Parameter Set`. Nhờ thiết kế "fail-closed" (từ chối rõ khi gặp dữ liệu ngoài tập hiểu biết), parser không bao giờ âm thầm bỏ qua IE lạ hay ẩn giấu lỗi cấu trúc khung.

### 3.4 Chu trình Client gia nhập BSS

```text
AP phát Beacon (quảng bá SSID, BSSID, Capabilities, RSN/Channel)
      │
      ▼
Client gửi Probe Request ◀──▶ AP trả Probe Response (tùy chọn khám phá chủ động)
      │
      ▼
802.11 Authentication (ở cấp MAC thường dùng Open System, algo = 0)
      │
      ▼
Association Request ◀──────▶ Association Response (AP cấp AID & ghi nhận khả năng RSN)
      │
      ├──[ Nếu WPA2-Personal (PSK) ]──▶ 4-Way Handshake (chứng minh sở hữu PMK & sinh PTK/GTK)
      │
      └──[ Nếu Enterprise (802.1X) ]──▶ EAP / RADIUS xác thực trước ──▶ mới sinh PMK & 4-Way Handshake
```

Một nhầm lẫn phổ biến ở người mới học OSWP là đọc thấy `Authentication Algorithm: Open System (0)` trong khung 802.11 rồi vội ghi nhận "mạng Wi-Fi mở không mật khẩu!". Trong kiến trúc 802.11 hiện đại (WPA2/WPA3), bước 802.11 Authentication chỉ giữ vai trò thủ tục trạng thái MAC cổ điển (`Open System` = `0`, ngược với `Shared Key` = `1` của thời WEP); việc kiểm chứng mật khẩu hoặc chứng chỉ thật sự diễn ra **sau khi** Association hoàn tất (ở tầng EAPOL 4-Way Handshake hoặc SAE trước đó). Tương tự, một Association thành công mới chỉ cho biết client đã qua bước liên kết MAC, chưa chứng minh client nắm giữ khoá phiên hợp lệ.

### 3.5 Vai trò của Adapter, Kismet và Wireshark trong lab hợp pháp

- **Adapter & Driver:** quyết định khả năng nhận metadata vô tuyến (Radiotap header: RSSI, noise, channel, rate) và quản lý khung. Hỗ trợ khác nhau đáng kể giữa chipset và hệ điều hành.
- **Kismet:** đóng vai trò công cụ **inventory và telemetry thụ động** — ghi nhận danh sách SSID/BSSID, kênh sử dụng, tỷ lệ frame retry và lịch sử quan sát thiết bị theo thời gian để lập baseline mạng hợp pháp.
- **Wireshark:** công cụ kiểm tra chi tiết cấu trúc khung từ file capture đã được cấp phép. Ví dụ: display filter `wlan.fc.type_subtype == 0x0008` lọc các khung Beacon; `eapol` lọc các bản tin trao đổi khoá EAPOL đã giải mã. Display filter chỉ là công cụ truy vấn bằng chứng — bản thân nó không tự tạo kết luận bảo mật.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự dự đoán kết quả trước khi mở rộng phân tích bên dưới:

1. Một phép đo thu được `RSSI = -64.0 dBm` và `noise_floor = -94.0 dBm`. Giá trị `snr().db()` và `snr().linear_ratio()` bằng bao nhiêu? Điều gì xảy ra nếu đầu thu báo `RSSI = -96.0 dBm` và `noise_floor = -90.0 dBm` qua `SignalMeasurement::from_dbm`?
2. Trong `Channel::new`, kết quả của `Channel::new(Band::Ghz6, 5, ChannelWidth::Mhz40)` và `Channel::new(Band::Ghz5, 165, ChannelWidth::Mhz40)` khác nhau thế nào?
3. Giả sử một khung có 2 byte đầu là `[0x50, 0x00]` (tức `FrameControl(0x0050)`). `WirelessFrame::parse` có trả lỗi không, còn `Beacon::parse` sẽ xử lý thế nào?

- **Phân tích:**
  1. Vì cùng đơn vị dBm, $\text{SNR}_{\text{dB}} = -64.0 - (-94.0) = 30.0\text{ dB}$, và tỷ số công suất tuyến tính là $10^{30/10} = 1\,000$. Với `(-96.0, -90.0)`, `Dbm::new` chấp nhận cả hai con số vì chúng nằm trong `[-150, +30]`, nhưng `SignalMeasurement::new` phát hiện `-96.0 < -90.0` và trả về `Err(MeasurementError::SignalBelowNoise)`.
  2. Trên băng `6 GHz`, bước nhảy giữa các kênh 20 MHz là 4, nên khối `40 MHz` (`span = 2 * 4 = 8`) gộp kênh `5` vào nhóm `base = 1 + ((5 - 1)/8)*8 = 1` → `bonded_channels() == &[1, 5]`. Ngược lại, kênh `165` ở băng `5 GHz` nằm cô lập ở rìa trên (`BAND5_40` chỉ lên tới `[157, 161]`), nên `Channel::new` trả `Err(ChannelError::InvalidBonding { number: 165, width: ChannelWidth::Mhz40 })`.
  3. `FrameControl(0x0050)` giải nén được `version = 0`, `frame_type = 0` (`Management`), `subtype = 5` (Probe Response), `retry = false`. `WirelessFrame::parse` chấp nhận nó dưới dạng `ManagementBody::Other { subtype: 5, payload }`, nhưng `Beacon::parse` kiểm tra biến thể `ManagementBody::Beacon` nên trả về `Err(FrameError::UnexpectedSubtype { expected: 8, actual: 5 })`.
</details>

---

## 4. Từ WEP tới WPA3 — Cơ chế Bảo mật, PMF & Hệ thống Khoá WPA2

Nâng cấp từ WEP lên WPA2 rồi WPA3 không phải là "đổi tên tiếp thị", mà là sự thay đổi căn bản về mật mã, quản trị vòng đời khoá và bảo vệ khung điều khiển.

### 4.1 Tiến hoá kiến trúc bảo mật không dây

| Cấu hình (`SecuritySuite`) | Cơ chế mã hoá & Xác thực | Đánh giá hiện nay & Rủi ro chính |
|---|---|---|
| `Open` | Không xác thực, không mã hoá ở tầng 2 (hoặc OWE riêng trên Wi-Fi nâng cao). | Mọi lưu lượng không mã hoá tầng dưới dễ bị nghe lén thụ động; chỉ chấp nhận ở guest bị cô lập chặt có TLS đầu cuối. |
| `Wep` | Stream cipher **RC4** với Initialization Vector (IV) 24-bit ngắn và tái sử dụng khoá tĩnh. | Đã sụp đổ hoàn toàn về mặt mật mã (tấn công thống kê FMS/PTW trên IV lặp); loại khỏi mọi hạ tầng thật. |
| `WpaPersonal` | **TKIP** bọc quanh **RC4** với cơ chế trộn khoá theo gói (per-packet key mixing) và MIC Michael. | Cơ chế chuyển tiếp lỗi thời cho phần cứng cũ; đã bị công phá và bị loại bỏ khỏi chuẩn Wi-Fi hiện đại. |
| `Wpa2Personal` | **PBKDF2-HMAC-SHA1** tạo PMK + 4-Way Handshake + **AES-CCMP**. | Phổ biến nhưng **không có forward secrecy**: nếu lộ passphrase và còn capture handshake/PMKID, dữ liệu cũ bị giải mã ngoại tuyến. |
| `Wpa2Enterprise` | **802.1X / EAP** + RADIUS (ví dụ EAP-TLS, PEAP), sinh PMK động riêng từng phiên/người dùng. | Phải ghim CA và tên máy chủ RADIUS (`EnterprisePolicy`) trên client; nếu bỏ xác thực chứng chỉ, client dễ sập bẫy Evil Twin. |
| `Wpa3Personal` | **SAE (Simultaneous Authentication of Equals / Dragonfly)** thay cho trao đổi PSK cổ điển; bắt buộc **PMF**. | Chống tấn công dò mật khẩu ngoại tuyến từ capture thụ động và cung cấp **forward secrecy** cho mỗi phiên. |
| `Wpa3Enterprise` | `802.1X / EAP` kết hợp bộ mật mã tăng cường (192-bit mode tùy chọn) và **PMF bắt buộc**. | Chuẩn doanh nghiệp khuyến nghị cao nhất khi client và AP hỗ trợ đồng bộ. |

**Lưu ý kỹ thuật nền tảng về RC4 (bất biến lịch sử):** Trong WEP và TKIP, RC4 là **stream cipher đồng bộ (synchronous stream cipher)** — luồng khoá (keystream) chỉ phụ thuộc vào khoá và trạng thái nội bộ (không phụ thuộc ciphertext trước đó), do đó hai bên gửi/nhận phải đồng bộ tuyệt đối đúng vị trí keystream. RC4 **không phải** stream cipher tự đồng bộ.

**PMF (Protected Management Frames — IEEE 802.11w):** Trong WPA2 đời đầu, các khung Management như Deauthentication và Disassociation đi ở dạng bản rõ không xác thực, tạo điều kiện cho giả mạo frame ngắt kết nối hàng loạt. **PMF** gắn bảo vệ toàn vẹn (BIP/AES-CMAC cho broadcast và CCMP cho unicast management frames sau khi thiết lập khoá) với ba trạng thái `Disabled`, `Capable` (tùy chọn đàm phán) và `Required` (bắt buộc). Tiêu chuẩn WPA3 yêu cầu `PMF = Required`; trong `ch106`, nếu gặp profile `Wpa3Personal` hoặc `Wpa3Enterprise` mà `pmf != PmfMode::Required`, bộ kiểm toán tự động phát hiện mâu thuẫn bằng finding `WPA3-PMF-NOT-REQUIRED`.

### 4.2 Hệ thống khoá WPA2-Personal: PMK từ PBKDF2-HMAC-SHA1

Trong WPA2-Personal, khoá chủ cặp **PMK (Pairwise Master Key, 32 byte / 256 bit)** được dẫn xuất từ `password` (8–63 ký tự ASCII in được) và `SSID` (1–32 byte đóng vai trò salt) qua **PBKDF2-HMAC-SHA1** với 4096 vòng lặp (RFC 8018 / IEEE 802.11):

$$\text{PMK} = \text{PBKDF2-HMAC-SHA1}(\text{password},\; \text{SSID},\; 4096,\; 32\text{ byte})$$

Chi tiết thuật toán cho từng block thứ $i$ (với $i$ đếm từ 1, mã hoá big-endian 32-bit `INT32_BE(i)`):

$$U_1 = \text{HMAC-SHA1}\big(\text{password},\; \text{salt} \parallel \text{INT32\_BE}(i)\big)$$
$$U_j = \text{HMAC-SHA1}\big(\text{password},\; U_{j-1}\big) \quad (2 \le j \le 4096)$$
$$F_i = U_1 \oplus U_2 \oplus \dots \oplus U_{4096}$$

Điểm dễ nhầm lẫn nghiêm trọng khi tự cài đặt PBKDF2 là cách kết hợp các block $F_1, F_2, \dots$: **chỉ các $U_j$ bên trong cùng một block $i$ mới XOR với nhau**, còn các block đầu ra $F_1 \parallel F_2 \parallel \dots$ phải được **ghép nối (concatenated)** rồi cắt lấy đủ độ dài đầu ra mong muốn. Vì SHA-1 tạo digest 20 byte, để lấy đủ 32 byte PMK, PBKDF2 tính trọn vẹn $F_1$ (20 byte) và $F_2$ (20 byte), ghép nối $F_1 \parallel F_2$, rồi lấy 32 byte đầu (`20 + 12 = 32` byte). Nếu bạn vô tình XOR $F_1$ với $F_2$, đầu ra chỉ còn 20 byte hoặc sai hoàn toàn vector chuẩn!

Lưu ý rằng SHA-1 ở đây tồn tại do ràng buộc tương thích ngược trong cấu trúc HMAC của giao thức WPA2 đã chuẩn hoá (HMAC vẫn giữ được tính bảo mật trước tấn công đụng độ thông thường của SHA-1); tuyệt đối không suy luận rằng SHA-1 phù hợp để thiết kế hệ thống băm mật khẩu mới. Vector kiểm chứng chuẩn RFC 6070 và vector PMK độc lập trong `code/ch106`:

```text
password = "password"
SSID     = "IEEE"
PMK      = f42c6fc52df0ebef9ebb4b90b38a5f902e83fe1b135a70e23aed762e9710a12e
```

### 4.3 PTK — Gắn khoá phiên với hai địa chỉ MAC và hai Nonce

Một khi cả AP và client cùng giữ chung `PMK`, hai bên trao đổi hai số ngẫu nhiên 32-byte (`ANonce` từ AP và `SNonce` từ client) để sinh khoá phiên tạm thời **PTK (Pairwise Transient Key)**. Để đảm bảo cả AP lẫn client luôn đưa cùng một chuỗi byte vào hàm PRF bất kể ai gửi hay nhận trước, hai cặp tham số được **sắp xếp theo thứ tự từ điển tăng dần (`min`/`max`)**:

$$\text{data} = \min(\text{AA}, \text{SPA}) \parallel \max(\text{AA}, \text{SPA}) \parallel \min(\text{ANonce}, \text{SNonce}) \parallel \max(\text{ANonce}, \text{SNonce})$$
$$\text{PTK material} = \text{PRF-SHA1}\big(\text{PMK},\; \text{"Pairwise key expansion"},\; \text{data}\big)$$

Tổng độ dài `data` đúng bằng $6 + 6 + 32 + 32 = 76$ byte. Trong `prf_sha1`, nhãn `"Pairwise key expansion"` (22 byte) được ghép với một byte `0x00`, tiếp theo là `data` (76 byte) và byte đếm `counter` (`0, 1, 2, 3`), mỗi lượt băm bằng `HMAC-SHA1(PMK, input)` thu được 20 byte. Để trình bày đầy đủ 4 lượt PRF-512, struct `Ptk` lưu mảng `[u8; 64]`, nhưng **với AES-CCMP chỉ 48 byte đầu (384 bit) thực sự được dùng**:

```text
DẤU VẾT PHÂN RÃ KHOÁ — PBKDF2 → PRF-512 → PTK-CCMP (Vector chuẩn "password" / "IEEE")
──────────────────────────────────────────────────────────────────────────────────────────
[1] derive_pmk("password", "IEEE"):
    block 1: HMAC(pwd, "IEEE" || 0x00000001) ─(4096 XOR)─▶ F1 (20B)
    block 2: HMAC(pwd, "IEEE" || 0x00000002) ─(4096 XOR)─▶ F2 (20B)
    PMK (32B) = F1[0..20] || F2[0..12] = f42c6fc52df0ebef9ebb4b90b38a5f90...

[2] derive_ptk(PMK, AA=02:..:01, SPA=02:..:02, ANonce=[0x11;32], SNonce=[0x22;32]):
    data (76B) = 02:..:01 || 02:..:02 || [0x11;32] || [0x22;32]
    PRF-512    = counter 0 (20B) || counter 1 (20B) || counter 2 (20B) || counter 3[..4] (4B)

[3] Phân vùng 64 byte trong struct `Ptk([u8; 64])`:
    ┌───────────────────────────────────────────────────────────────────────────────┐
    │   Byte 00..16     │   Byte 16..32     │   Byte 32..48     │   Byte 48..64     │
    │   KCK (16 byte)   │   KEK (16 byte)   │   TK-CCMP (16B)   │ Phần dư TKIP/512  │
    │   e9cdf3af...ba97 │   0e89568b...9468 │   5b88694a...b97d │ (không dùng CCMP) │
    └─────────┬─────────┴─────────┬─────────┴─────────┬─────────┴───────────────────┘
              ▼                   ▼                   ▼
        Tính MIC EAPOL     Mã hoá key data    Mã hoá AES-CCMP
        (M2, M3, M4)       (bảo vệ GTK)       dữ liệu unicast
```

- **KCK (Key Confirmation Key, 16 byte):** dùng để tính và kiểm chứng **MIC (Message Integrity Code)** trên các khung EAPOL-Key (Message 2, 3, 4), chứng minh bên gửi thực sự sở hữu `PMK`.
- **KEK (Key Encryption Key, 16 byte):** dùng để mã hoá phần `Key Data` (ví dụ bảo vệ **GTK** khi AP gửi từ M3 xuống client).
- **TK (Temporal Key, 16 byte cho CCMP):** khoá mã hoá lưu lượng unicast của phiên hiện tại. Không bao giờ lấy trọn 64 byte của `Ptk` làm temporal key cho AES-CCMP!

### 4.4 GTK, MIC và hàm so sánh thời gian hằng (`constant_time_eq`)

**GTK (Group Temporal Key)** bảo vệ các khung quảng bá/đa hướng (broadcast/multicast) trong cùng một BSS. GTK được AP sinh ngẫu nhiên và phân phối bí mật qua kênh đã bảo vệ bằng KEK trong M3 của 4-Way Handshake (hoặc qua Group Key Handshake định kỳ), **tuyệt đối không** suy ra công khai từ SSID hay passphrase. Đánh đồng PMK, PTK và GTK thành một khái niệm mơ hồ "mật khẩu Wi-Fi đã mã hoá" là sai hoàn toàn mô hình mật mã của 802.11.

Trong kiểm chứng MIC, phép so sánh thông thường `==` trên lát cắt `&[u8]` có thể dừng sớm ngay ở byte khác nhau đầu tiên, tạo ra kênh kề thời gian (timing side-channel) trong các giao thức trực tuyến. Hàm `constant_time_eq` trong `ch106` kiểm tra độ dài bằng nhau rồi cộng dồn bit khác biệt bằng phép `|=` (`difference |= a ^ b`) qua toàn bộ các byte trước khi đối chiếu `difference == 0`. Ngoài ra, một MIC đúng trên một bản tin cũ chỉ chứng minh tính toàn vẹn mật mã, không tự chứng minh tính mới (freshness): giao thức thật bắt buộc đối chiếu **Replay Counter** và **ANonce/SNonce** mới để chặn phát lại (replay attack).

---

## 5. 4-Way Handshake, PMKID & Chuỗi Đánh giá Ngoại tuyến Có Trạng thái

Người kiểm thử OSWP thường đứng trước hai loại bằng chứng ngoại tuyến hoàn toàn khác nhau của WPA2-Personal: một bản ghi **4-Way Handshake** và một bản ghi **PMKID**. Mô hình đúng phải tách bạch chúng ngay từ hệ thống kiểu dữ liệu.

### 5.1 Bốn bản tin của 4-Way Handshake

| Message | Hướng truyền | Dữ liệu trao đổi chính | Bất biến & Điểm cần kiểm tra |
|---|---|---|---|
| **M1** | AP → Client | `ANonce`, `Replay Counter = r` (không có MIC) | Client kiểm tra nonce mới; đủ dữ liệu để tính PTK từ PMK đã biết. |
| **M2** | Client → AP | `SNonce`, RSN IE, `MIC` (tính với **trường MIC bằng 0**) | AP tính lại PTK rồi xác thực MIC bằng KCK; replay counter phải khớp M1. |
| **M3** | AP → Client | Xác nhận cài đặt PTK, phân phối `GTK` được bọc bởi KEK, `MIC` | Client kiểm tra MIC, giải bọc GTK, tăng replay counter `r + 1`. |
| **M4** | Client → AP | Xác nhận hoàn tất cài đặt cặp khoá và khoá nhóm, `MIC` | Cả hai phía chính thức bật bộ lọc mã hoá dữ liệu tầng MAC. |

Để kiểm chứng một passphrase ứng viên trên 4-Way Handshake ngoại tuyến, tối thiểu cần năm thành phần: `SSID`, `AP MAC`, `Client MAC`, cặp `ANonce`/`SNonce` (lấy từ M1+M2 hoặc M2+M3), và trọn bộ khung EAPOL mang `MIC` (với vùng byte của MIC được đặt về zero trước khi băm `HMAC-SHA1-128(KCK, eapol_zeroed)`). Trong `ch106`, `HandshakeCapture::synthetic` đóng gói một bản ghi M2 tổng hợp (`eapol_message = b"SYNTHETIC-M2|WPA2-CCMP|MIC-FIELD=ZERO"`), không đọc file `.pcap` hay decode khung EAPOL ngoài đời thật.

### 5.2 PMKID khác 4-Way Handshake ở bản chất giao thức

Khi một AP hỗ trợ chuyển vùng nhanh hoặc lưu bộ đệm khoá PMKSA (PMK Security Association), ngay trong bản tin **M1 đầu tiên** của handshake (hoặc RSN IE liên quan), AP có thể chèn thêm trường **PMKID** dài 16 byte để nhận diện PMK đã lưu:

$$\text{PMKID} = \text{HMAC-SHA1}_{128}\big(\text{PMK},\; \text{"PMK Name"} \parallel \text{AA} \parallel \text{SPA}\big)$$

Điểm đột phá về mặt kiểm toán ngoại tuyến là công thức PMKID **chỉ phụ thuộc vào PMK (suy từ passphrase + SSID), địa chỉ AP (`AA`) và địa chỉ client (`SPA`)**: nó hoàn toàn **không chứa ANonce, SNonce hay khung EAPOL M2**. Vì vậy, một kiểm toán viên không bao giờ nên trộn lẫn cấu trúc dữ liệu giữa hai phương thức này.

| Tiêu chí so sánh | 4-Way Handshake Capture | PMKID Record |
|---|---|---|
| **Yêu cầu Nonce** | Bắt buộc có đủ `ANonce` và `SNonce` | Không xuất hiện trong công thức PMKID |
| **Thành phần đầu vào băm** | `KCK` (từ `PTK`) và khung EAPOL đã zero MIC | Trực tiếp `PMK`, chuỗi `"PMK Name"`, `AA`, `SPA` |
| **Bằng chứng xác nhận** | `MIC` 16 byte trên payload EAPOL | `PMKID` 16 byte trong RSN PMKID list |
| **Kiểu dữ liệu Rust trong `ch106`** | `HandshakeCapture` (`CaptureKind::FourWayHandshake`) | `PmkidRecord` (`CaptureKind::Pmkid`) |
| **Ý nghĩa khi ứng viên khớp** | Passphrase tạo ra `PMK` → `KCK` khớp MIC tổng hợp | Passphrase tạo ra `PMK` khớp PMKID tổng hợp |

Hai vector kiểm chứng độc lập trên fixture (`password = "password"`, `SSID = "IEEE"`, `AA = 02:00:00:00:00:01`, `SPA = 02:00:00:00:00:02`, `ANonce = [0x11; 32]`, `SNonce = [0x22; 32]`):

```text
MIC (trên payload tổng hợp M2) = a0d2b9f9c39fd71b9e661ae8c17d10db
PMKID (16 byte đầu HMAC-SHA1)  = 3e07270d0746b999db1bec32482841f1
```

### 5.3 Đánh giá ngoại tuyến theo máy trạng thái `CaptureAnalyzer`

Trong một quy trình OSWP truyền thống (`airodump-ng` $\to$ kiểm tra capture $\to$ `aircrack-ng`), rất dễ xảy ra tình trạng chạy dò mật khẩu trên một file capture thiếu bản tin M1/M2 hoặc lỗi cắt khung. Crate `ch106` mô hình hoá đường ống đó thành một máy trạng thái có kiểm soát (`CaptureStage`):

```text
DẤU VẾT MÁY TRẠNG THÁI — CaptureAnalyzer Pipeline
──────────────────────────────────────────────────────────────────────────────────────
  [CaptureStage::SyntheticInput]
         │
         ├── parse_beacon(bad_bytes) ──▶ Err(FrameError) : GIỮ NGUYÊN `SyntheticInput`
         │
         └── parse_beacon(valid_bytes) ─▶ Ok(Beacon) ──▶ [CaptureStage::TypedFrames]
                                                               │
         ┌─────────────────────────────────────────────────────┘
         ▼
  assess_handshake_wordlist(&capture, &["wrong-one", "password", "unused-pass"])
    ├── i = 0 ("wrong-one")  : candidates_tested = 1, verify_password == false (tiếp tục)
    ├── i = 1 ("password")   : candidates_tested = 2, verify_password == true  (DỪNG SỚM!)
    └── i = 2 ("unused-pass"): KHÔNG BAO GIỜ THỬ
         │
         ▼
  [CaptureStage::OfflineAssessmentComplete]
  OfflineAssessment { kind: FourWayHandshake, candidates_tested: 2, matched_index: Some(1) }
```

Lưu ý ba ràng buộc an toàn quan trọng của `OfflineAssessment`:
1. Wordlist rỗng trả về `candidates_tested = 0, matched_index = None` (`succeeded() == false`).
2. Ứng viên sai hoặc vi phạm quy tắc độ dài passphrase WPA2 (`< 8` hoặc `> 63` ký tự, hoặc ký tự ngoài ASCII in được `0x20..=0x7e`) trả về `false` lặng lẽ mà không làm sập pipeline.
3. Struct `OfflineAssessment` chỉ trả về `matched_index: Option<usize>` (chỉ số trong wordlist) chứ không sao chép hay phát tán chuỗi mật khẩu thô sang báo cáo; và sự khớp trong lab chỉ chứng minh tính nhất quán toán học của fixture tổng hợp.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy suy luận trước khi mở phần phân tích bên dưới:

1. Nếu sửa một dòng trong `pbkdf2_hmac_sha1` thành XOR hai block `F_1` và `F_2` lại thay vì ghép nối `F_1 || F_2[..12]`, độ dài và kết quả PMK thay đổi thế nào?
2. Trong `derive_ptk`, điều gì xảy ra nếu AP đặt `ap_mac` trước `client_mac` (`AA || SPA`), còn client lại đặt ngược lại theo góc nhìn của nó (`SPA || AA`) mà không sắp xếp `min/max`?
3. Trên cặp fixture có cùng `SSID`, `AA`, `SPA` và `password`, nếu bạn đổi `anonce[0] ^= 0x01` trên bản sao dữ liệu, hàm nào vẫn trả `true` và hàm nào trả `false`?

- **Phân tích:**
  1. Mỗi block $F_i$ dài 20 byte (bằng kích thước digest của SHA-1). Nếu XOR $F_1$ với $F_2$, bạn không thể mở rộng đầu ra lên 32 byte (vẫn chỉ tối đa 20 byte và mất hoàn toàn 12 byte độc lập của $F_2$), vi phạm RFC 8018 và làm sai `PMK` ngay từ byte đầu tiên.
  2. Nếu không sắp xếp $\min/\max$ theo thứ tự từ điển byte cho cả cặp địa chỉ lẫn cặp nonce, khi `ap_mac != client_mac` (hoặc `anonce != snonce`), AP và client sẽ đưa hai chuỗi byte 76-byte khác nhau vào `prf_sha1`, sinh ra hai PTK hoàn toàn lệch nhau khiến mọi MIC trong M2 đều thất bại.
  3. `PmkidRecord::verify_password` **vẫn trả `true`** vì công thức PMKID (`HMAC-SHA1-128(PMK, "PMK Name" || AA || SPA)`) không hề dùng `ANonce` hay `SNonce`. Ngược lại, `HandshakeCapture::verify_mic` **trả `false`** ngay lập tức vì `ANonce` nằm trực tiếp trong 76 byte `data` tạo nên `PTK` và `KCK`.
</details>

---

## 6. Evil Twin, Chính sách Enterprise EAP & Phòng thủ Chiều sâu

### 6.1 Tổng hợp chỉ dấu Evil Twin thay vì phán đoán theo SSID

Một AP giả mạo (Evil Twin / Rogue AP) có thể quảng bá đúng tên SSID quen thuộc để lừa client tự động kết nối lại. Tuy nhiên, như đã phân tích ở sự cố mở đầu, trùng tên SSID mà khác BSSID cũng diễn ra hằng ngày trong mạng **ESS** nhiều AP hợp pháp. Do đó, `CaptureAnalyzer::assess_evil_twin(baseline, observed)` chấm điểm dựa trên **bảy bước kiểm tra có trọng số heuristic** (chỉ để xếp ưu tiên điều tra, không bao giờ xem là xác suất toán học):

1. **Cùng SSID chưa?** Nếu `baseline.ssid != observed.ssid`, không có cơ sở so sánh evil twin → trả ngay `EvilTwinVerdict::NotComparable` (`score = 0`).
2. **BSSID có khác baseline không?** (`BssidMismatch`, `+1`). Nếu chỉ có mỗi chỉ dấu này (`score = 1 < 2`), trả về `InsufficientEvidence` — rất có thể chỉ là một AP khác trong cùng ESS.
3. **Radio profile có đổi không?** Khác băng tần, kênh primary hoặc channel width (`RadioProfileMismatch`, `+1`).
4. **Security suite có bị hạ cấp không?** (`SecurityDowngrade`, `+2`). Lưu ý bẫy tinh tế trong code: `SecuritySuite::Wpa2Enterprise` và `SecuritySuite::Wpa2Personal` đều thuộc thế hệ WPA2 (`strength() == 3`), nên nếu chỉ so `observed.strength() < baseline.strength()` sẽ **bỏ sót** kẻ tấn công hạ từ `Enterprise` xuống `Personal` (PSK)! Hàm `assess_evil_twin` phải kiểm tra thêm điều kiện tường minh `baseline.security.is_enterprise() && !observed.security.is_enterprise()`.
5. **PMF có bị hạ cấp không?** Ví dụ từ `Required (2)` xuống `Capable (1)` hoặc `Disabled (0)` (`PmfDowngrade`, `+2`).
6. **Chính sách Enterprise EAP có lệch hoặc bị xoá không?** Khác `trusted_ca`, `server_name`, `eap_method` hoặc biến mất hoàn toàn (`EnterprisePolicyMismatch`, `+3`).
7. **Tín hiệu RSSI có nhảy đột biến trên 20 dB không?** ($\lvert \text{RSSI}_{\text{before}} - \text{RSSI}_{\text{now}} \rvert > 20.0$, `SignalJump`, `+1`). Lưu ý nhảy tín hiệu có thể do AP giả đặt sát client hoặc do AP gốc bị che khuất, nên trọng số chỉ là `+1`.

```text
DẤU VẾT CHẤM ĐIỂM — assess_evil_twin(lab.trusted_ap(), lab.suspect_ap())
──────────────────────────────────────────────────────────────────────────────────────
Trường so sánh      trusted_ap() (Baseline)       suspect_ap() (Observed)     Điểm
──────────────────  ────────────────────────────  ──────────────────────────  ────
SSID                "OSWP-LAB.example"            "OSWP-LAB.example"          Khớp
BSSID               02:11:22:33:44:55             02:aa:bb:cc:dd:ee           +1  (BssidMismatch)
Channel             2.4 GHz ch 6 (20 MHz)         2.4 GHz ch 11 (20 MHz)      +1  (RadioProfileMismatch)
SecuritySuite       Wpa2Enterprise (strength=3)   Wpa2Personal (strength=3!)  +2  (SecurityDowngrade via is_enterprise)
PMF                 Required (2)                  Disabled (0)                +2  (PmfDowngrade)
EnterprisePolicy    Some(OSWP CA / radius / PEAP) None                        +3  (EnterprisePolicyMismatch)
Latest RSSI         -55.0 dBm                     -88.0 dBm (|Δ| = 33 > 20)   +1  (SignalJump)
──────────────────  ────────────────────────────  ──────────────────────────  ────
Tổng hợp: 6 indicators độc lập, score = 10 (>= 4) ─▶ EvilTwinVerdict::HighConfidence
          (Kèm recommendation: đối chiếu inventory, CA/server name & log độc lập)
```

Nhìn vào cấu trúc thang kết luận `EvilTwinVerdict`: `NoStrongIndicators` (0) → `InsufficientEvidence` (1) → `Suspicious` (2..3) → `HighConfidence` (≥ 4). Không có trạng thái nào tên là `"ConfirmedAttack"` chỉ từ một snapshot thụ động, vì hệ thống phòng thủ nghiêm túc luôn tách biệt **chỉ dấu quan sát được** khỏi **kết luận vận hành đã xác minh bằng inventory và log switch/RADIUS**.

### 6.2 Liên kết mọi Finding sang Detection, Remediation & Retest

Một báo cáo OSWP hoặc kiểm toán bảo mật chuyên nghiệp không dừng lại ở việc liệt kê lỗ hổng. `CaptureAnalyzer::assess_security` yêu cầu mọi `SecurityFinding` đều phải ghép liền `code`, `severity`, `evidence`, `detection` và `remediation`:

| Mã Finding (`code`) | Severity | Bằng chứng (`evidence`) trong mô hình | Telemetry / Detection | Khắc phục (`remediation`) |
|---|---|---|---|---|
| `OPEN-NETWORK` | `High` | `security == Open` | Baseline drift sang Open hoặc client tự động liên kết ngoài policy | Chuyển lên WPA3-SAE / Enterprise; cô lập VLAN cho mạng guest |
| `LEGACY-WEP` | `High` | `security == Wep` (RC4 + IV ngắn) | Quét inventory định kỳ phát hiện BSSID/OUI legacy | Loại bỏ phần cứng cũ hoặc cô lập tuyệt đối; nâng lên WPA2/WPA3 |
| `LEGACY-WPA` | `High` | `security == WpaPersonal` (TKIP) | Giám sát RSN/WPA IE trong beacon đã chuẩn hoá | Tắt TKIP hoàn toàn, chuyển sang AES-CCMP hoặc WPA3-SAE |
| `PMF-NOT-REQUIRED` | `Medium` | WPA2 nhưng `pmf != Required` | Cảnh báo thay đổi capability PMF và bão management frame | Bật PMF `Required` sau khi kiểm tra tương thích client; lên lộ trình WPA3 |
| `WPA3-PMF-NOT-REQUIRED` | `High` | WPA3 nhưng `pmf != Required` (mâu thuẫn hồ sơ) | Kiểm tra sai lệch profile trong hệ thống quản trị cấu hình | Đặt PMF `Required` và retest xác nhận compliance |
| `MISSING-EAP-POLICY` / `INCOMPLETE-EAP-POLICY` | `High` | Enterprise thiếu `enterprise_policy` hoặc có trường rỗng | Log client chấp nhận chứng chỉ RADIUS ngoài danh sách ghim | Ghim `trusted_ca`, `server_name`, giới hạn `eap_method`; cấm bỏ qua verify CA |
| `LOW-SNR` | `Low` | `signal.snr().db() < 20.0` (ví dụ `suspect_ap` có SNR 6.0 dB) | Theo dõi đồ thị SNR, retry rate và nhiễu kênh theo thời gian | Khảo sát lại vị trí AP và kênh phát; không tự quy kết là tấn công |

Chu trình hardening khép kín gồm sáu khuyến nghị nền tảng trong `hardening_recommendations()`: ưu tiên WPA3/PMF, dùng passphrase dài duy nhất và quản trị vòng đời khoá cho WPA2-PSK còn tồn tại, ghim CA/RADIUS server cho Enterprise, phân đoạn mạng client/guest/IoT theo least privilege, giám sát biến động BSSID/security/PMF/SNR có baseline provenance, và có runbook cách ly AP kèm bước **retest trên cùng fixture** để chứng minh finding biến mất mà không làm mất dấu vết lịch sử.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm tra khả năng đọc logic đánh giá trước khi mở phân tích:

1. Một doanh nghiệp lắp thêm AP mới hợp lệ trong cùng ESS `OSWP-LAB.example` với BSSID mới, giữ nguyên kênh 6, `Wpa2Enterprise`, `PmfMode::Required`, cùng `EnterprisePolicy` và `RSSI = -57.0 dBm` (so với baseline `-55.0 dBm`). `assess_evil_twin` trả `verdict` và `score` bằng bao nhiêu?
2. Nếu một AP giả mạo chuyển `Wpa2Enterprise` thành `Wpa2Personal` nhưng giữ nguyên BSSID (giả MAC), điều gì sẽ xảy ra nếu ta quên kiểm tra `baseline.security.is_enterprise() && !observed.security.is_enterprise()`?
3. Với `lab.suspect_ap()`, vì sao `assess_security` sinh ra đúng hai finding (`PMF-NOT-REQUIRED` và `LOW-SNR`) và vì sao `LOW-SNR` chỉ xếp `Severity::Low`?

- **Phân tích:**
  1. Chỉ có duy nhất `BssidMismatch` kích hoạt (`+1`); chênh lệch RSSI là $\lvert -55.0 - (-57.0) \rvert = 2.0\text{ dB} \le 20.0\text{ dB}$ nên không kích hoạt `SignalJump`. Tổng `score = 1 < 2`, vì vậy kết luận là `EvilTwinVerdict::InsufficientEvidence` — tránh báo động giả cho mạng roaming hợp pháp.
  2. Trong `SecuritySuite::strength()`, cả `Wpa2Personal` lẫn `Wpa2Enterprise` đều trả về giá trị `3`. Nếu thiếu nhánh kiểm tra `is_enterprise()`, kẻ hạ cấp từ xác thực chứng chỉ/RADIUS xuống mật khẩu dùng chung PSK sẽ lọt qua phép so sánh `observed.strength() < baseline.strength()`, khiến điểm `score` mất oan `+2` và không ghi nhận `SecurityDowngrade`.
  3. `suspect_ap()` chạy `Wpa2Personal` với `PmfMode::Disabled` (nên dính `PMF-NOT-REQUIRED`, `Severity::Medium`), không phải Enterprise (nên không kiểm tra `enterprise_policy`), và có tín hiệu mới nhất `-88.0 dBm` trên nhiễu nền `-94.0 dBm` cho `SNR = 6.0 dB < 20.0 dB` (nên dính `LOW-SNR`). `LOW-SNR` xếp mức `Low` và ghi rõ *"không nhầm nhiễu với tấn công"* để phân biệt vấn đề RF vật lý với sự cố bảo mật.
</details>

---

## 7. Đối chiếu Liên ngôn ngữ & Chuẩn mực Rust 2024 (Effective Rust)

Việc xây dựng phòng thí nghiệm phân tích RF/802.11 và dẫn xuất khoá WPA2 bộc lộ rất rõ sự khác biệt về triết lý thiết kế giữa `C / C++`, `Python` và `Rust 2024`.

### Bảng đối chiếu liên ngôn ngữ & kiến trúc

| Khía cạnh thiết kế | `C / C++` (`libpcap` / `hostapd`) | `Python` (`Scapy` / `PyCryptodome`) | `Rust 2024` (`crate ch106`) |
|---|---|---|---|
| **Biểu diễn đại lượng RF (`dBm`, `SNR`)** | Dùng `double` hoặc `int8_t` rải rác; dễ truyền nhầm `NaN`, chia logarit cho logarit hoặc tràn số nguyên âm khi ép kiểu. | Dùng `float` động; thiếu kiểm tra miền ở mức kiểu nên lỗi RSSI < noise floor chỉ phát hiện muộn ở hàm báo cáo. | Bọc trong newtype `Dbm`, `Snr`, `SignalMeasurement`: từ chối `NaN`/vô cực và bất biến $\text{RSSI} \ge N$ ngay lúc khởi tạo. |
| **Giải mã 802.11 & Information Elements (TLV)** | Ép con trỏ struct đóng gói (`__attribute__((packed))`) dễ dính đọc vượt biên (OOB read) khi `ie_len` giả mạo lớn hơn packet. | Phân tách lớp bằng `Dot11Elt` rất linh hoạt nhưng dễ âm thầm bỏ qua byte lạ hoặc lỗi thiếu trường khi cấu trúc biến dạng. | Hàm `read_ie` dùng `checked_add`, trả `Result<_, FrameError>` cho mọi cắt cụt/IE trùng/lạ và từ chối `TrailingBytes` không dấu lặng. |
| **Dẫn xuất khoá & So sánh MIC/PMKID** | Quản lý bộ đệm bằng tay; lập trình viên dễ dùng `memcmp` (có thể dừng sớm) và dễ rò rỉ bộ nhớ heap khi tách block PBKDF2. | Tiện lợi với thư viện C-binding nhưng hay dùng toán tử `==` trên `bytes` và dễ lẫn lộn kiểu byte 16B của MIC với PMKID. | Thuần `std` với `#![forbid(unsafe_code)]`; `constant_time_eq` dùng XOR cộng dồn; `HandshakeCapture` và `PmkidRecord` tách biệt ở cấp kiểu. |
| **Luồng đánh giá & Phát hiện Evil Twin** | Trạng thái phân tích thường nằm trong biến cờ toàn cục rời rạc, khó đảm bảo parser lỗi không làm bước sau chạy trên dữ liệu rác. | Thường viết dưới dạng script tuần tự bằng `dict` chuỗi thô; dễ sót nhánh Enterprise → Personal hoặc lỗi chính tả khoá từ điển. | `CaptureStage` chỉ chuyển pha khi bước trước thành công; `SecuritySuite` + `EvilTwinVerdict` ép kiểm tra toàn bộ biến thể lúc biên dịch. |

### Hộp Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

Bốn cặp đối mẫu dưới đây minh hoạ những lỗi tư duy phổ biến khi thiết kế hệ thống phân tích không dây bằng Rust:

**1. Truyền số thực `f64` tự do & trừ độ dài thủ công vs Newtype bất biến & `saturating_sub`:**

```rust,ignore
// ❌ ĐỐI MẪU: Dùng `f64` thô cho cả dBm và tỷ số tuyến tính — dễ truyền nhầm đơn vị hoặc lọt NaN!
fn raw_snr(rssi_dbm: f64, noise_dbm: f64) -> f64 {
    rssi_dbm / noise_dbm // Sai vật lý hoàn toàn khi chia logarit, lại không chặn NaN!
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Tách kiểu `Dbm` và `Snr`, kiểm tra hữu hạn + bất biến vật lý ngay constructor
#[derive(Debug, Clone, Copy, PartialEq)]
struct Dbm(f64);
#[derive(Debug, Clone, Copy, PartialEq)]
struct Snr(f64);

impl Dbm {
    fn new(v: f64) -> Option<Self> {
        (v.is_finite() && (-150.0..=30.0).contains(&v)).then_some(Self(v))
    }
}

fn safe_snr(rssi: Dbm, noise: Dbm) -> Option<Snr> {
    (rssi.0 >= noise.0).then_some(Snr(rssi.0 - noise.0))
}
```

**2. Cắt lát cắt IE không kiểm tra tràn cộng (`start + len`) vs `checked_add` và `TrailingBytes`:**

```rust,ignore
// ❌ ĐỐI MẪU: Cộng trực tiếp `cursor + 2 + len` có thể panic khi slice ngắn hoặc bỏ sót trailing bytes!
fn unsafe_read_ie<'a>(bytes: &'a [u8], cursor: &mut usize) -> (u8, &'a [u8]) {
    let tag = bytes[*cursor];
    let len = bytes[*cursor + 1] as usize;
    let body = &bytes[*cursor + 2..*cursor + 2 + len]; // Panic nếu packet bị cắt!
    *cursor += 2 + len;
    (tag, body)
}
```

```rust
// ✅ CHUẨN MỰC RUST 2024: Dùng `saturating_sub` + `checked_add`, luôn trả `Result` thay vì panic
#[derive(Debug, PartialEq, Eq)]
enum IeErr { Truncated }

fn safe_read_ie<'a>(bytes: &'a [u8], cursor: &mut usize) -> Result<(u8, &'a [u8]), IeErr> {
    if bytes.len().saturating_sub(*cursor) < 2 {
        return Err(IeErr::Truncated);
    }
    let tag = bytes[*cursor];
    let len = bytes[*cursor + 1] as usize;
    let start = *cursor + 2;
    let end = start.checked_add(len).ok_or(IeErr::Truncated)?;
    if end > bytes.len() {
        return Err(IeErr::Truncated);
    }
    *cursor = end;
    Ok((tag, &bytes[start..end]))
}
```

**3. Dùng `==` kiểm tra MIC & trộn lẫn dữ liệu Handshake/PMKID vs `constant_time_eq` & tách kiểu:**
- ❌ **Đối mẫu**: Dùng một struct chung `CrackTarget { mic_or_pmkid: [u8; 16], anonce: Option<[u8; 32]> }` rồi so khớp bằng `digest[..16] == target.mic_or_pmkid` — vừa rò rỉ kiểu dữ liệu giữa hai công thức khác nhau, vừa cho phép nhánh so sánh dừng sớm theo nội dung byte.
- ✅ **Chuẩn mực**: Tách hẳn `HandshakeCapture` (bắt buộc `anonce`, `snonce`, `eapol_message`) và `PmkidRecord` (chỉ gồm `ssid`, `ap_mac`, `client_mac`, `pmkid`), và mọi phép kiểm chứng đều đi qua `constant_time_eq` dùng phép tích luỹ `difference |= a ^ b`.

**4. Chỉ kiểm tra độ mạnh thế hệ bằng số (`strength()`) vs Quy tắc nghiệp vụ tường minh (`is_enterprise()`):**
- ❌ **Đối mẫu**: Viết `if observed.security.strength() < baseline.security.strength()` khi đánh giá evil twin — khi kẻ giả mạo hạ `Wpa2Enterprise` xuống `Wpa2Personal`, cả hai đều có `strength == 3` nên bộ phát hiện im lặng hoàn toàn!
- ✅ **Chuẩn mực**: Kết hợp thứ bậc số với bất biến chuyển đổi loại xác thực: `observed.security.strength() < baseline.security.strength() || (baseline.security.is_enterprise() && !observed.security.is_enterprise())`.

---

## 8. Mã nguồn Thực chiến & Hướng dẫn Từng Phân hệ `MockWiFiLab`

Crate `code/ch106` được tổ chức thành tám phân hệ rõ ràng bằng Rust 2024 thuần `std`, khai báo `#![forbid(unsafe_code)]`, `0` thuộc tính `#[allow(dead_code)]`, hoàn toàn tương thích thực thi tất định và đi kèm **`33` unit tests**. Bảng định vị dưới đây tóm tắt vai trò của từng phân hệ trong [code/ch106/src/main.rs](code/ch106/src/main.rs):

| Phân hệ trong `code/ch106/src/main.rs` | Kiểu dữ liệu & Hàm trọng tâm | Trách nhiệm & Bất biến cốt lõi |
|---|---|---|
| **1. Địa chỉ MAC & Phép đo RF** | `MacAddress`, `Dbm`, `Snr`, `SignalMeasurement`, `MeasurementError` | Kiểm tra định dạng MAC 6-octet; từ chối `NaN`/out-of-range; đảm bảo `RSSI >= noise_floor`. |
| **2. Băng tần, Kênh & PHY** | `Band`, `ChannelWidth`, `PhyMode`, `Channel`, `bonded_channels_for` | Phân hoạch khối bonding `20/40/80/160 MHz` trên `2.4/5/6 GHz`; từ chối primary lẻ ở rìa dải tần. |
| **3. Parser 802.11 có giới hạn** | `FrameType`, `Beacon`, `ManagementBody`, `WirelessFrame`, `read_ie`, `FrameError` | Giải mã header 24B, fixed fields, TLV SSID/DS Param; chặn `Truncated`, `Duplicate`, `TrailingBytes`. |
| **4. SHA-1, HMAC, PBKDF2 & PTK** | `sha1`, `hmac_sha1`, `pbkdf2_hmac_sha1`, `derive_pmk`, `Ptk`, `derive_ptk`, `constant_time_eq` | Cài đặt clean-room FIPS 180-4 / RFC 2104 / RFC 8018; nối block `F_i`, sắp xếp `min/max` và tách `KCK/KEK/TK`. |
| **5. Handshake, PMKID & Wordlist** | `HandshakeCapture`, `PmkidRecord`, `CaptureKind`, `OfflineAssessment`, `CaptureStage` | Tách kiểu giữa M2 EAPOL MIC và PMKID; đánh giá wordlist tất định không lưu mật khẩu thô. |
| **6. AP/Client, Evil Twin & Hardening** | `SecuritySuite`, `PmfMode`, `EnterprisePolicy`, `AccessPoint`, `CaptureAnalyzer`, `SecurityAssessment` | Chấm điểm 6 chỉ dấu evil twin thận trọng; xuất finding kèm `evidence`/`detection`/`remediation`. |
| **7. Fixture & Demo Tất định** | `MockWiFiLab::standard`, `scan`, `hex_encode`, `main` | Dựng kịch bản 3 AP ổn định thứ tự BSSID, 0 phụ thuộc đồng hồ, filesystem hay socket. |
| **8. Bộ Kiểm thử Bất biến (33 tests)** | `mod tests` (`mac_address_round_trip...` đến `wpa3_pmf_mismatch...`) | Phủ vector chuẩn SHA-1/HMAC/PBKDF2/PMK/PTK/MIC/PMKID, fuzz tiền tố ngắn và quy tắc phòng thủ. |

### Bốn thí nghiệm chạy được từng bước (Progressive Labs)

Thay vì đọc thụ động một tệp 2.500 dòng, bốn đoạn mã độc lập dưới đây minh hoạ từng mảnh ghép theo độ phức tạp tăng dần (mỗi đoạn biên dịch và chạy ngay trong `rustc`):

**Thí nghiệm 8.1 — Kiểm chứng phép đo dBm, SNR tuyến tính và nhóm kênh bonding:**

```rust
fn dbm_from_mw(mw: f64) -> Option<f64> {
    (mw.is_finite() && mw > 0.0).then(|| 10.0 * mw.log10())
}

fn bonded_6ghz(primary: u16, width_mhz: u16) -> Option<Vec<u16>> {
    if !(1..=233).contains(&primary) || !(primary - 1).is_multiple_of(4) {
        return None;
    }
    let count = (width_mhz / 20) as usize;
    let span = (count * 4) as u16;
    let base = 1 + ((primary - 1) / span) * span;
    let group: Vec<u16> = (0..count).map(|i| base + (i as u16) * 4).collect();
    (group.last().copied().unwrap_or(0) <= 233).then_some(group)
}

fn main() {
    assert!((dbm_from_mw(100.0).unwrap() - 20.0).abs() < 1e-12);
    assert_eq!(bonded_6ghz(5, 40), Some(vec![1, 5]));
    assert_eq!(bonded_6ghz(9, 80), Some(vec![1, 5, 9, 13]));
    assert_eq!(bonded_6ghz(233, 80), None);
}
```

**Thí nghiệm 8.2 — Giải mã `FrameControl` little-endian và `Sequence Control` 12-bit:**

```rust
#[derive(Debug, PartialEq, Eq)]
struct HeaderPreview {
    version: u8,
    frame_type: u8,
    subtype: u8,
    retry: bool,
    sequence: u16,
    fragment: u8,
}

fn decode_header_prefix(bytes: &[u8]) -> Option<HeaderPreview> {
    if bytes.len() < 4 { return None; }
    let fc = u16::from_le_bytes([bytes[0], bytes[1]]);
    let seq = u16::from_le_bytes([bytes[2], bytes[3]]);
    Some(HeaderPreview {
        version: (fc & 0b11) as u8,
        frame_type: ((fc >> 2) & 0b11) as u8,
        subtype: ((fc >> 4) & 0x0f) as u8,
        retry: (fc & 0x0800) != 0,
        sequence: seq >> 4,
        fragment: (seq & 0x0f) as u8,
    })
}

fn main() {
    // FC = 0x0880 (Beacon + Retry), SeqCtrl = 0x0070 (seq = 7, frag = 0)
    let hdr = decode_header_prefix(&[0x80, 0x08, 0x70, 0x00]).unwrap();
    assert_eq!(hdr.subtype, 8);
    assert!(hdr.retry);
    assert_eq!(hdr.sequence, 7);
}
```

**Thí nghiệm 8.3 — Sắp xếp `min/max` trong PTK và so sánh MIC không dừng sớm:**

```rust
fn build_ptk_data(aa: [u8; 6], spa: [u8; 6], anonce: [u8; 32], snonce: [u8; 32]) -> Vec<u8> {
    let mut data = Vec::with_capacity(76);
    data.extend_from_slice(aa.min(spa).as_slice());
    data.extend_from_slice(aa.max(spa).as_slice());
    data.extend_from_slice(anonce.min(snonce).as_slice());
    data.extend_from_slice(anonce.max(snonce).as_slice());
    data
}

fn constant_time_eq_demo(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() { return false; }
    let mut diff = 0_u8;
    for (&a, &b) in left.iter().zip(right) { diff |= a ^ b; }
    diff == 0
}

fn main() {
    let ap = [2, 0, 0, 0, 0, 1];
    let sta = [2, 0, 0, 0, 0, 2];
    let a_n = [0x11; 32];
    let s_n = [0x22; 32];
    // Đảo vai trò tham số vẫn sinh cùng một vector 76-byte
    assert_eq!(build_ptk_data(ap, sta, a_n, s_n), build_ptk_data(sta, ap, s_n, a_n));
    assert!(constant_time_eq_demo(&[0xa0, 0xd2], &[0xa0, 0xd2]));
    assert!(!constant_time_eq_demo(&[0xa0, 0xd2], &[0xa0, 0xd3]));
}
```

**Thí nghiệm 8.4 — Kiểm tra quy tắc Enterprise → Personal & PMF trong đánh giá AP:**

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
enum Suite { Wpa2Personal, Wpa2Enterprise }

impl Suite {
    fn is_enterprise(self) -> bool { matches!(self, Self::Wpa2Enterprise) }
    fn strength(self) -> u8 { 3 }
}

fn is_security_downgrade(baseline: Suite, observed: Suite) -> bool {
    observed.strength() < baseline.strength()
        || (baseline.is_enterprise() && !observed.is_enterprise())
}

fn main() {
    assert!(is_security_downgrade(Suite::Wpa2Enterprise, Suite::Wpa2Personal));
    assert!(!is_security_downgrade(Suite::Wpa2Personal, Suite::Wpa2Enterprise));
}
```

### Chạy toàn bộ crate `ch106` và kiểm chứng đầu ra tất định

Chạy demo:

```bash
cargo run --manifest-path code/Cargo.toml -p ch106 --locked
```

Đầu ra tất định trên mọi máy và mọi lần chạy:

```text
MockWiFiLab — toàn bộ dữ liệu đều tổng hợp
scan: 3 AP (thứ tự BSSID)
beacon: ssid=OSWP-LAB.example, channel=6, retry-fixture=true
RF: RSSI=-55.0 dBm, SNR=39.0 dB
handshake: matched=Some(1), wrong-password=false
PMKID: kind=Pmkid, matched=Some(1)
evil-twin assessment: HighConfidence, indicators=6, score=10
security: findings=2, recommendations=6
```

Chạy toàn bộ `33` unit tests và trình kiểm tra clippy nghiêm ngặt:

```bash
cargo test --manifest-path code/Cargo.toml -p ch106 --locked
cargo clippy --manifest-path code/Cargo.toml -p ch106 --all-targets --locked -- -D warnings
```

---

## 9. Bảng tra cứu lỗi `rustc` (`E0xxx`) & Lỗi Mô hình Không dây

### Bảng 5 mã lỗi `rustc` tiêu biểu khi lập trình hệ thống không dây

| Mã lỗi | Mẫu thông báo trình biên dịch | Nguyên nhân gốc rễ | Cách sửa chuẩn Rust 2024 |
|---|---|---|---|
| `E0596` | `cannot borrow 'record' as mutable, as it is not declared as mutable` | Khởi tạo `let record = PmkidRecord { ... };` rồi gán `record.pmkid = ...` nhưng biến thiếu `mut`. | Khai báo `let mut record` hoặc tính xong `pmkid` trước rồi đóng gói vào struct. |
| `E0308` | `mismatched types: expected '[u8; 32]', found 'Vec<u8>'` | Truyền trực tiếp `Vec<u8>` (như `eapol_message` hoặc slice) vào hàm đòi mảng độ dài tĩnh `[u8; 32]` (`anonce`). | Kiểm tra độ dài rõ ràng bằng `.try_into()` trả về `Result`/`Option`; không cắt cụt slice tùy tiện. |
| `E0502` | `cannot borrow 'findings' as mutable more than once at a time` | Tạo closure `let mut add` mượn `&mut findings` nhưng vẫn gọi `findings.len()` khi closure còn sống. | Giới hạn phạm vi closure hoặc chuyển thành hàm helper nhận `&mut Vec<SecurityFinding>`. |
| `E0597` | `'bytes' does not live long enough` | Tạo vector `bytes` cục bộ trong block/hàm rồi trả ra lát cắt `&[u8]` tham chiếu vào beacon hoặc SSID vừa bị drop. | Trả về `Beacon`/`String` sở hữu dữ liệu thay vì trả lát cắt mượn từ bộ đệm tạm. |
| `E0382` | `borrow of moved value: 'channel'` | Truyền `channel` (không `Copy` vì chứa `Vec<u16>`) vào `AccessPoint::new(...)` rồi tiếp tục dùng lại `channel` cho AP thứ hai. | Gọi `channel.clone()` tường minh cho AP thứ hai hoặc truyền tham chiếu khi chỉ đọc. |

### Chẩn đoán đa dòng `rustc` thật & cách khắc phục

**Tình huống 1 — `E0596`: Gán trường `pmkid` trên biến bất biến**

```rust,ignore
let record = PmkidRecord {
    ssid: "IEEE".to_string(),
    ap_mac: [0x02, 0, 0, 0, 0, 1],
    client_mac: [0x02, 0, 0, 0, 0, 2],
    pmkid: [0; 16],
};
record.pmkid.copy_from_slice(&[0x3e; 16]);
```

```text
error[E0596]: cannot borrow `record.pmkid` as mutable, as `record` is not declared as mutable
 --> src/main.rs:8:5
  |
8 |     record.pmkid.copy_from_slice(&[0x3e; 16]);
  |     ^^^^^^^^^^^^ cannot borrow as mutable
  |
help: consider changing this to be mutable
  |
2 |     let mut record = PmkidRecord {
  |         +++
```

Cách sửa chuẩn: khai báo `let mut record = ...;` hoặc hoàn tất `let mut pmkid = [0_u8; 16];` trước khi khởi tạo struct `PmkidRecord`.

**Tình huống 2 — `E0308`: Truyền `Vec<u8>` vào tham số mảng cố định `[u8; 32]`**

```rust,ignore
fn accept_nonce(nonce: [u8; 32]) -> u8 { nonce[0] }
fn main() {
    let raw: Vec<u8> = vec![0x11; 32];
    let _ = accept_nonce(raw);
}
```

```text
error[E0308]: mismatched types
 --> src/main.rs:4:26
  |
4 |     let _ = accept_nonce(raw);
  |                          ^^^ expected `[u8; 32]`, found `Vec<u8>`
  |
  = note: expected array `[u8; 32]`
            found struct `Vec<u8>`
```

Cách sửa chuẩn với kiểm tra độ dài rõ ràng:

```rust
fn accept_nonce(nonce: [u8; 32]) -> u8 { nonce[0] }

fn main() {
    let raw: Vec<u8> = vec![0x11; 32];
    let fixed: [u8; 32] = raw.try_into().expect("nonce phải dài đúng 32 byte");
    assert_eq!(accept_nonce(fixed), 0x11);
}
```

**Tình huống 3 — `E0502`: Mượn chồng lấn quanh closure ghi finding**

```rust,ignore
fn build_findings() -> usize {
    let mut findings: Vec<&str> = Vec::new();
    let mut add = |msg: &'static str| findings.push(msg);
    add("OPEN-NETWORK");
    let count = findings.len();
    add("LOW-SNR");
    count
}
```

```text
error[E0502]: cannot borrow `findings` as immutable because it is also borrowed as mutable
 --> src/main.rs:5:17
  |
3 |     let mut add = |msg: &'static str| findings.push(msg);
  |                   ------------------- -------- first borrow occurs due to use of `findings` in closure
  |                   |
  |                   mutable borrow occurs here
4 |     add("OPEN-NETWORK");
5 |     let count = findings.len();
  |                 ^^^^^^^^^^^^^^ immutable borrow occurs here
6 |     add("LOW-SNR");
  |     --- mutable borrow later used here
```

Cách sửa chuẩn: tách thao tác đọc `findings.len()` ra sau lần gọi closure cuối cùng (nhờ Non-Lexical Lifetimes), hoặc truyền `&mut findings` qua một helper thay vì giữ mượn lâu trong closure.

### Bảng lỗi mô hình và giao thức 802.11 thường gặp

| Triệu chứng logic | Nguyên nhân gốc rễ | Cách sửa đúng chuẩn |
|---|---|---|
| Test `PTK` báo chuỗi hex expected ngắn/dài hơn actual | Cắt nhầm độ dài 48B CCMP thay vì 64B PRF-512 hoặc ghép thừa byte. | Đối chiếu đúng: `derive_ptk` trả 64 byte (128 ký tự hex); 48 byte đầu mới là `KCK + KEK + TK`. |
| Parser báo `TrailingBytes` trên beacon thu từ môi trường khác | Frame mang thêm RSN IE, HT/VHT hoặc vendor IE nằm ngoài subset 802.11 của bài lab. | Hiểu ranh giới subset; mở rộng nhánh `match tag` kèm test nếu muốn hỗ trợ IE mới thay vì bỏ qua lặng lẽ. |
| Đổi mật khẩu sai nhưng `verify_mic` vẫn trả `true` | Tái sử dụng biến `pmk` cũ của passphrase trước thay vì dẫn xuất lại từ candidate mới. | Luôn gọi `derive_pmk(candidate, &self.ssid)` cho từng ứng viên trong vòng lặp kiểm tra. |
| Không bắt được `SecurityDowngrade` khi hạ Enterprise → Personal | Chỉ so `observed.security.strength() < baseline.security.strength()` (cả hai đều bằng `3`). | Bổ sung vế kiểm tra `baseline.security.is_enterprise() && !observed.security.is_enterprise()`. |
| Kết luận ngay Evil Twin khi thấy BSSID lạ cùng SSID | Quên mô hình ESS nhiều AP hợp pháp dùng chung một SSID để roaming. | Chỉ gắn `BssidMismatch` (`InsufficientEvidence`) và đối chiếu thêm PMF, security suite, EAP policy, inventory. |

---

## 10. Bài tập thực hành

Các bài tập dưới đây tăng dần từ phép đo RF/PHY cơ bản, kiểm thử bất biến parser byte 802.11, tái lập mật mã WPA2 đến thiết kế đánh giá Evil Twin và báo cáo phòng thủ. Mỗi lời giải biên dịch và kiểm chứng trực tiếp trên API của crate `code/ch106`.

### Bài 1 — Tính SNR, tỷ số công suất tuyến tính và biên lỗi RF

Tạo phép đo `RSSI = -61.0 dBm`, `noise_floor = -91.0 dBm`. Xác nhận `SNR = 30.0 dB` và tỷ số công suất tuyến tính bằng `1000.0`. Sau đó chứng minh phép đo có RSSI thấp hơn noise floor (`-95.0 dBm` vs `-90.0 dBm`) bị mô hình từ chối bằng `MeasurementError::SignalBelowNoise`.

<details><summary>Gợi ý</summary>

Dùng `SignalMeasurement::from_dbm`; lấy `snr().db()` và `snr().linear_ratio()`. So số thực bằng sai số nhỏ (`1e-12` và `1e-9`).

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn exercise_snr() {
    let sample = SignalMeasurement::from_dbm(-61.0, -91.0).expect("phép đo hợp lệ");
    assert!((sample.snr().db() - 30.0).abs() < 1e-12);
    assert!((sample.snr().linear_ratio() - 1_000.0).abs() < 1e-9);
    assert_eq!(
        SignalMeasurement::from_dbm(-95.0, -90.0),
        Err(MeasurementError::SignalBelowNoise)
    );
}
```

</details>

### Bài 2 — Giải mã beacon 802.11 và kiểm tra mọi tiền tố bị cắt cụt

Lấy beacon từ `MockWiFiLab::standard()`, xác nhận `SSID = "OSWP-LAB.example"`, `channel = 6`, `sequence = 7` và cờ `retry = true`. Sau đó lặp qua mọi độ dài `0..bytes.len()` để chứng minh mọi tiền tố chưa đủ độ dài đều trả `Err`, không panic.

<details><summary>Gợi ý</summary>

`beacon_bytes()` trả `Vec<u8>`. Dùng `WirelessFrame::parse` khi cần metadata header (`sequence`, `retry`) và `Beacon::parse` khi cần thân beacon.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn exercise_beacon() -> Result<(), FrameError> {
    let lab = MockWiFiLab::standard();
    let bytes = lab.beacon_bytes()?;
    let frame = WirelessFrame::parse(&bytes)?;
    assert_eq!(frame.sequence, 7);
    assert!(frame.retry);
    let beacon = Beacon::parse(&bytes)?;
    assert_eq!(beacon.ssid, "OSWP-LAB.example");
    assert_eq!(beacon.channel, 6);
    for length in 0..bytes.len() {
        assert!(Beacon::parse(&bytes[..length]).is_err());
    }
    Ok(())
}
```

</details>

### Bài 3 — Tái lập PMK, PTK và MIC trên test vector chuẩn

Dựng handshake tổng hợp với passphrase `"password"`, SSID `"IEEE"`, AP `02:00:00:00:00:01`, client `02:00:00:00:00:02`, `ANonce = [0x11; 32]`, `SNonce = [0x22; 32]`. Xác nhận chính xác chuỗi hex của PMK, KCK và MIC theo test vector, đồng thời chứng minh passphrase sai trả `false`.

<details><summary>Gợi ý</summary>

Dùng `HandshakeCapture::synthetic_with_parameters`, sau đó gọi `derive_pmk`, `capture.derive_ptk`, `capture.verify_mic` và `capture.verify_password`. Dùng `hex_encode` để đối chiếu chuỗi hex.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn exercise_ptk_mic() -> Result<(), KdfError> {
    let ap = MacAddress::new([0x02, 0, 0, 0, 0, 1]);
    let client = MacAddress::new([0x02, 0, 0, 0, 0, 2]);
    let capture = HandshakeCapture::synthetic_with_parameters(
        "password", "IEEE", ap, client, [0x11; 32], [0x22; 32],
    )?;
    let pmk = derive_pmk("password", "IEEE")?;
    assert_eq!(
        hex_encode(&pmk),
        "f42c6fc52df0ebef9ebb4b90b38a5f902e83fe1b135a70e23aed762e9710a12e"
    );
    let ptk = capture.derive_ptk(&pmk);
    assert_eq!(hex_encode(&ptk.kck()), "e9cdf3afcaced664d70bc43ecc94ba97");
    assert!(capture.verify_mic(&pmk));
    assert_eq!(hex_encode(&capture.mic), "a0d2b9f9c39fd71b9e661ae8c17d10db");
    assert!(!capture.verify_password("wrong-password"));
    Ok(())
}
```

</details>

### Bài 4 — Phân biệt ESS roaming hợp pháp với AP có nhiều chỉ dấu Evil Twin

Chứng minh chỉ đổi BSSID (trong cùng ESS) trả về `EvilTwinVerdict::InsufficientEvidence` kèm đúng một chỉ dấu `BssidMismatch`, còn `lab.suspect_ap()` với hạ cấp Enterprise → Personal, tắt PMF và mất chính sách EAP phải đạt `HighConfidence` với đầy đủ các chỉ dấu tương ứng và khuyến nghị điều tra không rỗng.

<details><summary>Gợi ý</summary>

Clone `lab.trusted_ap()` để dựng AP roaming hợp pháp chỉ khác `bssid`. Với `lab.suspect_ap()`, kiểm tra sự hiện diện của `SecurityDowngrade`, `PmfDowngrade` và `EnterprisePolicyMismatch`.

</details>

<details><summary><b>Bài tập 4 — Lời giải</b></summary>

```rust
pub fn exercise_evil_twin() {
    let lab = MockWiFiLab::standard();
    let analyzer = CaptureAnalyzer::new();
    let mut roaming_candidate = lab.trusted_ap().clone();
    roaming_candidate.bssid = MacAddress::new([0x02, 9, 9, 9, 9, 9]);
    let weak = analyzer.assess_evil_twin(lab.trusted_ap(), &roaming_candidate);
    assert_eq!(weak.verdict, EvilTwinVerdict::InsufficientEvidence);
    assert_eq!(weak.indicators, vec![EvilTwinIndicator::BssidMismatch]);

    let suspect = analyzer.assess_evil_twin(lab.trusted_ap(), lab.suspect_ap());
    assert_eq!(suspect.verdict, EvilTwinVerdict::HighConfidence);
    for indicator in [
        EvilTwinIndicator::SecurityDowngrade,
        EvilTwinIndicator::PmfDowngrade,
        EvilTwinIndicator::EnterprisePolicyMismatch,
    ] {
        assert!(suspect.indicators.contains(&indicator));
    }
    assert!(!suspect.recommendation.is_empty());
}
```

</details>

### Bài 5 — Kiểm toán Hardening & Tái kiểm chứng sau khi khắc phục PMF

Tạo một AP cấu hình `Wpa3Personal` nhưng đặt nhầm `pmf = PmfMode::Capable`. Yêu cầu `assess_security` phải phát hiện finding `WPA3-PMF-NOT-REQUIRED` với `evidence`, `detection`, `remediation` không rỗng cùng 6 khuyến nghị hardening; sau khi sửa `pmf = PmfMode::Required` và retest, finding đó phải biến mất.

<details><summary>Gợi ý</summary>

Clone AP tin cậy, đổi `security = SecuritySuite::Wpa3Personal`, `pmf = PmfMode::Capable` và `enterprise_policy = None`. Sau khi kiểm tra báo cáo `before`, đổi sang `PmfMode::Required` rồi gọi lại `assess_security`.

</details>

<details><summary><b>Bài tập 5 — Lời giải</b></summary>

```rust
pub fn exercise_hardening_report() {
    let lab = MockWiFiLab::standard();
    let analyzer = CaptureAnalyzer::new();
    let mut ap = lab.trusted_ap().clone();
    ap.security = SecuritySuite::Wpa3Personal;
    ap.pmf = PmfMode::Capable;
    ap.enterprise_policy = None;
    let before = analyzer.assess_security(&ap);
    assert!(before.findings.iter().any(|finding| {
        finding.code == "WPA3-PMF-NOT-REQUIRED"
            && !finding.evidence.is_empty()
            && !finding.detection.is_empty()
            && !finding.remediation.is_empty()
    }));
    assert_eq!(before.recommendations.len(), 6);

    ap.pmf = PmfMode::Required;
    let after = analyzer.assess_security(&ap);
    assert!(!after.findings.iter().any(|finding| {
        finding.code == "WPA3-PMF-NOT-REQUIRED"
    }));
}
```

</details>

---

## 11. Tóm tắt và checklist lab

- dBm là đơn vị logarit đối chiếu 1 mW; SNR bằng hiệu hai giá trị dBm, tuyệt đối không chia logarit cho logarit.
- Kênh primary 20 MHz khác với channel width; channel bonding đòi hỏi nhóm kênh rời nhau hợp lệ theo từng băng tần (`2.4/5/6 GHz`).
- SSID không định danh duy nhất một AP; BSSID và mô hình ESS nhiều AP phải đi cùng quy trình đánh giá.
- WPA2-PSK dùng `PBKDF2-HMAC-SHA1` (4096 vòng, **ghép nối** các block $F_i$) để dẫn xuất PMK 32 byte; RC4 trong phần lịch sử là stream cipher **đồng bộ**.
- PTK gắn PMK với cặp địa chỉ và nonce sắp xếp $\min/\max$; CCMP dùng 48 byte đầu (`KCK`/`KEK`/`TK`); GTK có vai trò khoá nhóm; MIC phải kiểm tra constant-time và đi cùng replay protection.
- PMKID không chứa nonces hay khung EAPOL M2 nên phải tách kiểu khỏi 4-Way Handshake.
- Offline assessment trong crate chỉ kiểm chứng tính nhất quán của fixture tổng hợp.
- Đánh giá Evil Twin luôn phải giữ mức độ thận trọng, provenance và kiểm chứng nguồn độc lập.
- Mọi finding cấu hình phải nối liền `evidence`, `detection`, `remediation` và bước retest sau sửa lỗi.

Checklist khi chuyển kiến thức vào **lab riêng được ủy quyền**:

- [ ] Có văn bản ủy quyền (RoE), phạm vi SSID/khu vực/thời gian và điều kiện dừng khẩn cấp.
- [ ] Chỉ dùng adapter và capture thuộc lab; không thu thập hoặc tác động tới mạng lân cận.
- [ ] Ghi nhận đầy đủ provenance (thời điểm, kênh, adapter, phiên bản cấu hình) cho mọi capture.
- [ ] Không đưa passphrase hoặc credential thật vào mã nguồn, nhật ký kiểm thử hay báo cáo.
- [ ] Tách bạch rạch ròi giữa quan sát trực tiếp, suy luận kỹ thuật và điều chưa xác minh.
- [ ] Gắn đầy đủ telemetry phát hiện (`detection`) và phương án khắc phục (`remediation`) cho từng finding.
- [ ] Thực hiện cleanup theo RoE, retest xác nhận finding đã đóng và lưu trữ bằng chứng đã che thông tin nhạy cảm (redaction).

### Nguồn chuẩn và đọc tiếp

- [FIPS 180-4 — Secure Hash Standard](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.180-4.pdf): chuẩn SHA-1 dùng cho các vector HMAC/PBKDF2 của WPA2.
- [RFC 2104 — HMAC](https://www.rfc-editor.org/rfc/rfc2104) và [RFC 8018 — PKCS #5](https://www.rfc-editor.org/rfc/rfc8018): đặc tả chính thức HMAC và PBKDF2.
- [IEEE 802.11](https://standards.ieee.org/ieee/802.11/7028/): chuẩn MAC/PHY, khung quản lý và kiến trúc phân cấp khoá.
- [Wi-Fi Alliance — WPA3 Security](https://www.wi-fi.org/discover-wi-fi/security): tổng quan cơ chế SAE và yêu cầu PMF.
- [OffSec PEN-210 / OSWP](https://www.offsec.com/courses/pen-210/): định hướng lộ trình thực hành an ninh không dây (chương này viết độc lập clean-room, không sao chép tài liệu bản quyền).

---

Chương trước: [Chương 105 — Tác tử Pentest Tự hành](chuong_105.md) | Chương tiếp: [Chương 107 — Active Directory Fundamentals & Enumeration](chuong_107.md). Tham khảo thêm [ROADMAP](ROADMAP.md) và [Bảng thuật ngữ](GLOSSARY.md).

---

## Tài liệu gốc & Đọc thêm

1. IEEE Computer Society — *IEEE 802.11 Wireless LAN MAC & PHY Specifications* & Jens Steube — *PMKID Clientless Attack Model*.
2. FIRST.org — *Common Vulnerability Scoring System (CVSS) v3.1 Specification Document* & NIST *SP 800-115: Technical Guide to Information Security Testing*.
3. MITRE Corporation — *ATT&CK Enterprise Matrix* (<https://attack.mitre.org/>) & Will Schroeder et al. — *Active Directory Attack Path Graph Theory*.
