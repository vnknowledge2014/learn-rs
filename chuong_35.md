# Chương 35: Giao dịch, Đảm bảo ACID & Kiểm soát đồng thời MVCC (Transactions, ACID Guarantees & MVCC Concurrency Control)

## Giới thiệu & Mục tiêu học tập

Trong vận hành các hệ thống giao dịch tài chính, đặt vé và quản lý tồn kho ở quy mô lớn, phần lớn sự cố sai lệch dữ liệu nghiêm trọng nhất không bắt nguồn từ lỗi thuật toán đơn lẻ, mà xuất phát từ **hai hoặc nhiều luồng giao dịch xen kẽ nhau đọc và ghi chung một vùng trạng thái**. Một ví dụ kinh điển từng làm chao đảo nhiều sàn giao dịch tài sản số và hệ thống thanh toán trực tuyến là lỗ hổng **đọc–kiểm tra–ghi đồng thời (*Time-of-Check to Time-of-Use* — TOCTOU)**: tài khoản có đúng `1.000.000` đồng, nhưng hai yêu cầu rút `700.000` đồng chạm tới máy chủ trong cùng một phần nghìn giây. Nếu cả hai giao dịch đều đọc thấy số dư `1.000.000` đồng trước khi giao dịch nào kịp trừ tiền, cả hai đều vượt qua bước kiểm tra và cùng xác nhận rút tiền, khiến số dư thực tế bị âm hoặc làm mất trắng một khoản cập nhật trước đó (*Lost Update*). Ở chiều ngược lại, nếu các giao dịch dùng **khóa độc quyền bi quan (*Pessimistic Two-Phase Locking — 2PL*)** để chặn đứng mọi luồng đọc trong lúc đang sửa đổi, một truy vấn xuất báo cáo tài chính kéo dài ba mươi giây có thể làm tê liệt toàn bộ cổng thanh toán của doanh nghiệp.

Chưa dừng lại ở xung đột đọc–ghi trực tiếp, các hệ thống sản xuất còn đối mặt với hai hiểm họa âm thầm hơn ở tầng kiểm soát đồng thời đa phiên bản (**MVCC**). Thứ nhất là **dị thường lệch ghi (*Write Skew*)** dưới mức cô lập *Snapshot Isolation*: hai bác sĩ trực cùng kiểm tra bảng phân công thấy đang có hai người trực, rồi mỗi người tự cập nhật dòng trạng thái của riêng mình sang nghỉ phép — kết quả là bệnh viện rơi vào trạng thái không còn ai trực dù không có hai giao dịch nào ghi đè cùng một khóa. Thứ hai là **thảm họa phình bảng và tràn vòng mã giao dịch (*Transaction ID Wraparound*)**: tại những hệ quản trị cơ sở dữ liệu nổi tiếng như PostgreSQL, chỉ một phiên làm việc mở giao dịch chỉ đọc rồi bỏ quên hàng tuần lễ có thể khóa cứng đường chân trời dọn rác `VACUUM`, khiến dung lượng bảng phình gấp mười lần và buộc toàn bộ cụm máy chủ phải dừng nhận mọi lệnh ghi mới để tự bảo vệ dữ liệu.

Tiếp nối nền tảng ghi đĩa bền vững với `sync_data` ở [Chương 31](./chuong_31.md), cấu trúc trang và bộ nhớ đệm tại [Chương 32](./chuong_32.md), chỉ mục có thứ tự từ [Chương 33](./chuong_33.md), nhật ký ghi trước **WAL** và kiến trúc bất biến **LSM-Tree** ở [Chương 34](./chuong_34.md), kết hợp chặt chẽ với hệ thống sở hữu và mượn tham chiếu của Rust từ [Chương 06](./chuong_06.md), [Chương 07](./chuong_07.md) và [Chương 08](./chuong_08.md), chương này tháo rời toàn bộ kiến trúc **Giao dịch ACID** và động cơ **MVCC** chuẩn sản xuất — làm bước đệm trực tiếp cho dự án kho khóa–giá trị bền vững ở [Chương 36](./chuong_36.md). Bạn có thể tra cứu mọi thuật ngữ Việt–Anh chuẩn hóa xuyên suốt chương tại [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân tích bốn trụ cột ACID và cơ chế phục hồi WAL REDO/UNDO khi hệ thống sập nguồn.
- Nhận diện năm hiện tượng xung đột đồng thời và phân biệt năm cấp độ cô lập giao dịch.
- Thiết kế ảnh chụp MVCC, quy tắc khả kiến và chiến lược chống mất cập nhật bằng Rust.
- Xây dựng cơ chế kiểm soát tuần tự SSI phát hiện cạnh phụ thuộc ngược chống dị thường lệch ghi.
- Triển khai dọn rác theo đường chân trời, đóng băng mã giao dịch và khóa tài nguyên bằng Move Semantics.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để nắm vững trực giác kiến trúc đứng sau giao dịch ACID, kiểm soát đồng thời đa phiên bản MVCC và phát hiện lệch ghi SSI, hãy quan sát ba mô hình đối chiếu từ thực tế văn phòng và ngân hàng dưới đây:

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│            HÌNH TƯỢNG HÓA GIAO DỊCH ACID, ẢNH CHỤP MVCC & PHÁT HIỆN LỆCH GHI           │
├────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                        │
│ [1] NGUYÊN TỬ & BỀN VỮNG (ACID + WAL): QUỸ KÝ QUỸ VÀ CUỐN SỔ ĐÓNG DẤU TRƯỚC KHI GIAO   │
│                                                                                        │
│     Ghi sổ kế toán (WAL + fsync) ──► Kiểm tra số dư >= 0 (C) ──► Giao tiền & hàng (A)  │
│     * Mất điện trước khi ký chốt: mở sổ thấy thiếu chữ ký COMMIT -> trả nguyên tiền!   │
│                                                                                        │
│ [2] ẢNH CHỤP MVCC: MÁY PHOTOCOPY HỒ SƠ — ĐỌC VÀ GHI KHÔNG BAO GIỜ CHẶN NHAU            │
│                                                                                        │
│     Luật sư (#2) đang đọc Bản v1          Giám đốc (#3) sửa Điều khoản 5               │
│            │                                       │                                   │
│            ▼                                       ▼                                   │
│     [Giữ nguyên tập sao v1 trên bàn]      [In bản mới v2: created=3, sửa nháp]         │
│     Không bị giật giấy!                   Ký duyệt COMMIT -> nhân viên (#5) thấy v2    │
│     Luật sư vẫn đọc trọn vẹn bản v1!      Luật sư (#2) vẫn thấy đúng bản v1 lúc đầu!   │
│                                                                                        │
│ [3] LỆCH GHI (WRITE SKEW) vs SSI: HAI BÁC SĨ CÙNG NHÌN BẢNG TRỰC                       │
│                                                                                        │
│     Bảng trực lúc 08:00: [Bác sĩ A: TRỰC]  [Bác sĩ B: TRỰC]  (Luật: >= 1 người trực)   │
│      ├─ A nhìn bảng thấy B đang trực -> gạch tên A sang NGHỈ (ghi khóa `doc:alice`)    │
│      └─ B nhìn bảng thấy A đang trực -> gạch tên B sang NGHỈ (ghi khóa `doc:bob`)      │
│     * Snapshot Isolation: hai khóa khác nhau -> CHO CẢ HAI ĐỔI -> 0 NGƯỜI TRỰC!        │
│     * SSI (Serializable): phát hiện mũi tên đọc-ghi chéo nhau -> TỪ CHỐI NGƯỜI SAU!    │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Quầy ký quỹ và sổ nhật ký trước khi giao hàng (ACID & WAL)**: Trong một giao dịch mua bán bất động sản có công chứng, bạn không bao giờ chuyển tiền một nửa rồi mất liên lạc. Toàn bộ thỏa thuận phải diễn ra theo nguyên tắc **tất cả hoặc không có gì (*Atomicity*)**. Trước khi sang tên sổ đỏ, công chứng viên ghi biên bản vào sổ gốc và đóng dấu giáp lai (**WAL + `fsync`** — *Durability*); nếu hai bên vi phạm quy định tối thiểu (chẳng hạn giá trị thanh toán nhỏ hơn khoản thế chấp cần giải chấp — *Consistency*), hồ sơ lập tức bị hủy bỏ trước khi phát sinh hiệu lực pháp lý.
- **Máy photocopy hồ sơ của văn phòng luật (MVCC Snapshot Isolation)**: Trong cách làm cổ điển dùng khóa bi quan (*Pessimistic Locking*), mỗi khi Giám đốc muốn sửa một điều khoản trong hợp đồng, ông ấy giật phắt tập hồ sơ trên tay Luật sư và bắt mọi người đứng chờ tới khi sửa xong. Với **MVCC**, Giám đốc không đụng vào tờ giấy Luật sư đang cầm: ông ấy tạo một **phiên bản mới (`v2`)** bên cạnh phiên bản cũ (`v1`). Luật sư đã lấy ảnh chụp hồ sơ lúc `09:00` vẫn thong thả đọc trọn vẹn phiên bản `v1` mà không bị ảnh hưởng bởi nét bút nháp của Giám đốc — thậm chí ngay cả sau khi Giám đốc ký duyệt `v2` vào lúc `09:05`, bản sao trên bàn của Luật sư vẫn giữ nguyên tính nhất quán như thời điểm `09:00`. Những người đọc mới bước vào sau `09:05` sẽ tự động nhận bản `v2`.
- **Hai bác sĩ cùng nhìn bảng phân công trực (Write Skew & SSI)**: Cơ chế photocopy hoàn hảo cho mọi trường hợp sửa cùng một dòng hợp đồng (hai giám đốc cùng sửa Điều khoản 5 -> người sau bị từ chối ngay vì đụng độ ghi). Nhưng nếu quy tắc bệnh viện đòi hỏi *"luôn có ít nhất một bác sĩ trực cấp cứu"*, mà bác sĩ Alice xem bảng thấy Bob đang trực nên xóa tên mình ở dòng `doc:alice`, cùng lúc Bob xem bảng thấy Alice đang trực nên xóa tên mình ở dòng `doc:bob`, thì họ sửa **hai dòng hoàn toàn khác nhau**. Bản sao cũ đánh lừa cả hai rằng đối phương vẫn đang trực! Để ngăn thảm họa đó, trưởng phòng phải theo dõi xem ai đã *đọc dòng của người kia* trước khi ký duyệt — tức là cơ chế **SSI (*Serializable Snapshot Isolation*)**.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Giải phẫu 4 Thuộc tính ACID, Hợp đồng Nghiệp vụ & Phục hồi WAL REDO/UNDO

Nhiều tài liệu sơ cấp liệt kê bốn chữ cái **ACID** như bốn tính năng độc lập có sẵn bên trong cơ sở dữ liệu. Trên thực tế, kỹ nghệ hệ thống coi ACID là một **hợp đồng phân tầng chặt chẽ**, trong đó có những thuộc tính do tầng lưu trữ tự bảo đảm, còn có thuộc tính đòi hỏi sự hợp tác giữa logic ứng dụng và động cơ giao dịch:

1. **A — Atomicity (Tính nguyên tử)**: Một giao dịch gồm nhiều thao tác ghi, cập nhật và xóa phải kết thúc theo quy luật nhị phân: hoặc **tất cả cùng có hiệu lực (`Commit`)**, hoặc **không một thao tác nào được phép tồn tại (`Abort` / `Rollback`)**. Chú ý rằng *Atomicity* trong cơ sở dữ liệu nói về tính **không thể chia cắt khi xảy ra lỗi hoặc sập nguồn**, hoàn toàn khác với khái niệm *atomic instruction* (`AtomicU64`) chống tranh chấp bộ nhớ CPU đa nhân — dù cả hai dùng chung chữ "nguyên tử".
2. **C — Consistency (Tính nhất quán)**: Giao dịch luôn đưa cơ sở dữ liệu từ một trạng thái thỏa mãn mọi ràng buộc toàn vẹn sang một trạng thái hợp lệ kế tiếp. Khác với **A**, **I**, **D** hoàn toàn thuộc trách nhiệm của động cơ cơ sở dữ liệu, **chữ C là trách nhiệm chung**: động cơ lưu trữ thực thi các ràng buộc khai báo (khóa chính, khóa ngoại, kiểm tra kiểu dữ liệu), nhưng các **bất biến nghiệp vụ liên bản ghi** (như tổng số dư hai tài khoản $A + B$ không đổi sau chuyển tiền, hay số dư nguồn không được âm) phải do chính logic giao dịch kiểm chứng trước khi gọi `commit`. Nếu chữ **A** và **I** bị gãy, chữ **C** tự động sụp đổ theo.
3. **I — Isolation (Tính cô lập)**: Che giấu các thay đổi dở dang của một giao dịch đang chạy khỏi các giao dịch đồng thời khác, bảo đảm kết quả thực thi song song tương đương với một kịch bản có thể giải thích hợp lý (tùy theo cấp độ cô lập đã chọn). Đây chính là trụ cột mà cơ chế **MVCC** đảm nhiệm.
4. **D — Durability (Tính bền vững)**: Ngay tại thời điểm lời gọi `commit` trả về thành công cho máy khách, mọi thay đổi của giao dịch đó phải sống sót qua sự cố tiến trình sập bất ngờ lẫn mất điện toàn phần. Như đã phân tích tại [Chương 31](./chuong_31.md) và [Chương 34](./chuong_34.md), độ bền này chỉ đạt được khi nhật ký **WAL** đã vượt qua cả bộ đệm tiến trình lẫn bộ đệm trang của nhân hệ điều hành (*OS Page Cache*) thông qua lệnh đồng bộ phần cứng `fsync` / `fdatasync` (`sync_data`).

Để kết hợp **Atomicity** và **Durability** trong thế giới thực, mọi động cơ lưu trữ đều vận hành theo nguyên lý **Nhật ký Ghi trước (*Write-Ahead Logging — WAL*)**. Trước khi áp dụng thay đổi hoặc ít nhất là trước khi xác nhận `Commit`, mỗi bước biến đổi được gán một số thứ tự đơn điệu tăng **LSN (*Log Sequence Number*)**, đóng gói kèm cả **giá trị cũ (*before-image* phục vụ `UNDO`)** lẫn **giá trị mới (*after-image* phục vụ `REDO`)**, và gắn **mã tổng kiểm tra (*checksum*)** nhằm chống ghi rách (*torn write*).

Hãy theo dõi quy trình khôi phục sau sự cố mất điện (`recover_from_wal`) trên một luồng bản ghi WAL cụ thể:

```text
LUỒNG BẢN GHI WAL TRÊN ĐĨA TRƯỚC KHI MẤT ĐIỆN
────────────────────────────────────────────────────────────────────────────────────────────
LSN 1 │ tx=1 │ Begin(Snapshot)                                   │ Checksum: OK
LSN 2 │ tx=1 │ Write("acct:1", prev=None, new="100")             │ Checksum: OK
LSN 3 │ tx=1 │ Write("acct:2", prev=None, new="200")             │ Checksum: OK
LSN 4 │ tx=1 │ Commit                                            │ Checksum: OK (fsync!)
LSN 5 │ tx=2 │ Begin(Snapshot)                                   │ Checksum: OK
LSN 6 │ tx=2 │ Write("acct:1", prev=Some("100"), new="999")      │ Checksum: OK
LSN 7 │ tx=2 │ Delete("acct:2", prev=Some("200"))                │ Checksum: OK
LSN 8 │ tx=2 │ Write("acct:3", prev=None, new="50...")           │ Checksum: SAI! (Torn tail!)
──────┴──────┴───────────────────────────────────────────────────┴──────────────────────────
                     ▲ SẬP NGUỒN GIỮA LÚC GHI LSN 8!

QUY TRÌNH PHỤC HỒI (REDO / UNDO) KHI KHỞI ĐỘNG LẠI:
  Bước 1: Quét kiểm chứng Checksum tuần tự từ LSN 1.
          -> Phát hiện LSN 8 (bản ghi CUỐI CÙNG) sai checksum => Cắt bỏ phần đuôi rách LSN 8.
          (Lưu ý: nếu sai checksum nằm ở LSN 3 giữa tệp -> LỖI `WalCorruption`, CẤM cắt cụt!)
  Bước 2: Phân loại trạng thái cuối cùng của từng `tx_id` trên đoạn hợp lệ [LSN 1..=7]:
          -> `tx=1`: có bản ghi `Commit` (LSN 4) => REDO (áp dụng mọi Write/Delete -> Committed).
          -> `tx=2`: KHÔNG có bản ghi `Commit`   => UNDO (bỏ qua hoàn toàn -> đánh dấu Aborted).
  Bước 3: Đồng bộ trạng thái sau khôi phục:
          -> `acct:1 = "100"`, `acct:2 = "200"`, `acct:3` không tồn tại.
          -> Đặt `next_tx_id = max_tx_id + 1 = 3` để tránh đụng độ mã giao dịch cũ!
```

Tại sao kiểm tra checksum của WAL phải phân biệt rạch ròi giữa **sai checksum ở bản ghi cuối cùng** với **sai checksum ở bản ghi nằm giữa nhật ký**? Bởi vì hệ thống tệp khi mất điện đột ngột có thể ghi dở vài byte cuối cùng của bản ghi mới nhất đang nối đuôi (*torn tail*), và cắt bỏ phần đuôi rách đó giúp bảo toàn toàn bộ các giao dịch đã `Commit` nằm trước nó. Ngược lại, một sai lệch bit nằm giữa đoạn nhật ký cũ chứng tỏ vùng dữ liệu lịch sử trên ổ đĩa đã bị hư hại (*bit rot*) hoặc bị sửa đổi trái phép; nếu âm thầm cắt cụt từ giữa tệp, động cơ sẽ xóa sạch hàng loạt giao dịch đã cam kết bền vững từ trước đó — một thảm họa mất dữ liệu thầm lặng. Bằng cách từ chối dứt khoát bằng `MvccError::WalCorruption`, hệ thống buộc người vận hành phải khôi phục từ bản sao lưu hoặc bản sao đồng bộ thay vì chạy tiếp trên dữ liệu sai lệch.

---

### 2. Năm Hiện tượng Bất thường & Phổ Cấp độ Cô lập (Anomalies & Isolation Spectrum)

Nếu giao dịch được chạy hoàn toàn tuần tự từng giao dịch một (*Serial Execution*), không bao giờ có xung đột dữ liệu xảy ra, nhưng toàn bộ hệ thống đa nhân sẽ chỉ dùng được một lõi CPU tại một thời điểm và nghẽn hoàn toàn mỗi khi có lệnh I/O mạng hay ổ đĩa. Khi cho phép nhiều giao dịch thực thi xen kẽ, bộ kiểm soát đồng thời phải đối mặt với **năm hiện tượng bất thường (*concurrency anomalies*)** kinh điển theo chiều tăng dần độ tinh vi:

1. **Đọc rác (*Dirty Read*)**: Giao dịch $T_2$ đọc phải một giá trị do $T_1$ vừa ghi ra nhưng **$T_1$ chưa hề `Commit`** (và sau đó có thể `Abort`). Nếu $T_2$ ra quyết định kinh doanh (như xuất kho hoặc chuyển tiền ra ngân hàng ngoài) dựa trên giá trị chưa từng tồn tại hợp thức đó, hậu quả không thể thu hồi lại được.
2. **Đọc không thể lặp lại (*Non-Repeatable Read*)**: Trong cùng một giao dịch $T_1$, lệnh đọc khóa $K$ lần thứ nhất trả về `100`. Giữa hai lần đọc của $T_1$, giao dịch $T_2$ sửa khóa $K$ thành `250` và `Commit`. Khi $T_1$ đọc lại chính khóa $K$ đó ở bước sau, giá trị bỗng biến thành `250`. Tính tổng một cột ở đầu giao dịch rồi đối chiếu từng dòng ở cuối giao dịch sẽ ra hai con số mâu thuẫn nhau.
3. **Đọc bóng ma (*Phantom Read*)**: Giao dịch $T_1$ chạy truy vấn quét dải (*range scan* hoặc *prefix scan*, chẳng hạn `scan_prefix("order:")`) và nhận được `2` bản ghi thỏa điều kiện. Sau đó $T_2$ chèn thêm một bản ghi mới (`"order:03"`) khớp đúng tiền tố đó và `Commit`. Khi $T_1$ chạy lại phép quét cũ, một "bóng ma" thứ ba bỗng xuất hiện. Lưu ý rằng việc khóa đơn lẻ từng dòng đã đọc ở lần quét đầu tiên không ngăn được hiện tượng này, vì dòng `"order:03"` lúc đó chưa hề tồn tại để mà khóa!
4. **Mất cập nhật (*Lost Update*)**: Cả $T_1$ và $T_2$ đều đọc giá trị ban đầu của khóa $K$ là `1500`. $T_1$ tính toán cộng `100` rồi ghi `1600` và `Commit`; gần như đồng thời $T_2$ tính toán cộng `200` trên con số `1500` cũ rồi ghi đè `1700` và `Commit`. Kết quả cuối cùng là `1700` — khoản nạp `100` của $T_1$ bốc hơi không một dấu vết hay thông báo lỗi nào.
5. **Lệch ghi (*Write Skew*)**: Đây là dị thường tinh vi nhất mà mô hình *Snapshot Isolation* thông thường vẫn để lọt. Hai giao dịch $T_1$ và $T_2$ cùng đọc chung một tập hợp hai khóa $\{X, Y\}$ thỏa mãn bất biến nghiệp vụ (chẳng hạn "tổng số bác sĩ trực $\ge 1$" hoặc "tổng hai tài khoản $A + B \ge 0$"). Sau đó, $T_1$ chỉ ghi sửa khóa $X$, còn $T_2$ chỉ ghi sửa khóa $Y$. Vì tập khóa ghi của hai giao dịch **hoàn toàn rời nhau** ($\{X\} \cap \{Y\} = \emptyset$), không hề xảy ra xung đột ghi–ghi trên cùng một khóa; cả hai cùng `Commit` trót lọt nhưng bất biến liên khóa bị phá vỡ hoàn toàn! Trường hợp đặc biệt khi hai giao dịch cùng kiểm tra một dải truy vấn rồi chèn hai khóa mới khác nhau vào cùng dải đó được gọi là **Lệch ghi Bóng ma (*Phantom Write Skew*)**.

Dựa trên năm hiện tượng trên, chuẩn SQL và thực tiễn động cơ lưu trữ hiện đại hình thành một phổ gồm **năm cấp độ cô lập** rõ nét:

| Cấp độ cô lập (*Isolation Level*) | Đọc rác (*Dirty Read*) | Đọc không lặp lại (*Non-Repeatable*) | Đọc bóng ma (*Phantom Read*) | Mất cập nhật (*Lost Update*) | Lệch ghi (*Write Skew*) | Cách triển khai trong MVCC (Crate `ch35`) |
|---|---|---|---|---|---|---|
| **Read Uncommitted** | ❌ Có thể xảy ra | ❌ Có thể xảy ra | ❌ Có thể xảy ra | ❌ Có thể xảy ra | ❌ Có thể xảy ra | Đọc bất kể trạng thái commit (không dùng trong kho an toàn). |
| **Read Committed** | ✅ Đã chặn | ❌ Có thể xảy ra | ❌ Có thể xảy ra | ❌ Có thể xảy ra (trên cặp đọc-rồi-ghi) | ❌ Có thể xảy ra | Mỗi lệnh `read` lấy ảnh mới nhất đã `Committed`; mặc định của PostgreSQL. |
| **Repeatable Read (Chuẩn SQL)** | ✅ Đã chặn | ✅ Đã chặn | ⚠️ Tùy động cơ | ⚠️ Tùy động cơ | ❌ Có thể xảy ra | Bảo vệ các dòng đã đọc, chuẩn lý thuyết không bắt buộc chặn Phantom. |
| **Snapshot Isolation (SI)** | ✅ Đã chặn | ✅ Đã chặn | ✅ Đã chặn (trong ảnh chụp) | ✅ Đã chặn (`First-Updater-Wins`) | ❌ **Vẫn để lọt** | Ảnh chụp cố định tại `begin()` + chặn ghi đè thay đổi chưa thấy (`Snapshot`). |
| **Serializable (SSI)** | ✅ Đã chặn | ✅ Đã chặn | ✅ Đã chặn | ✅ Đã chặn | ✅ **Đã chặn** | Ảnh chụp + theo dõi `SIREAD` & cấu trúc nguy hiểm `rw`-antidependency (`Serializable`). |

Hãy chú ý sự khác biệt then chốt giữa **`ReadCommitted`** và **`Snapshot`** trong cùng một động cơ MVCC: trong `ReadCommitted`, mỗi lần gọi `read(&tx, key)` đánh giá trạng thái giao dịch tại **thời điểm câu lệnh đó thực thi** (`status(other) == Committed`), cho phép nhìn thấy những thay đổi vừa được giao dịch khác `Commit` ngay giữa chừng — và cũng cho phép `write` ghi đè một khóa miễn là phiên bản đầu của nó đã `Committed` (chỉ từ chối khi phiên bản đầu đang bị một giao dịch khác giữ ở trạng thái `Active` chưa kết thúc). Ngược lại, **`Snapshot`** đóng băng tầm nhìn tại đúng khoảnh khắc `begin()`: mọi giao dịch `Active` lúc đó hoặc bắt đầu sau đó đều vô hình suốt phần đời còn lại của `tx`, và bất kỳ nỗ lực ghi đè lên thay đổi vô hình nào đều bị chặn đứng ngay lập tức bằng `WriteConflict`.

---

### 3. Kiến trúc MVCC Chuyên sâu: `TxId`, `Snapshot`, Quy tắc Khả kiến & An toàn Bộ nhớ Rust

Trong mô hình lưu trữ đa phiên bản của chúng ta (`MvccStore`), mỗi khóa trong `BTreeMap<String, Vec<VersionedRecord>>` không lưu một giá trị đơn lẻ bị ghi đè tại chỗ, mà lưu một **chuỗi lịch sử các phiên bản theo thứ tự tạo**. Mỗi `VersionedRecord` mang theo hai dấu mốc giao dịch:
- `created_by_tx: TxId`: mã giao dịch đã sinh ra phiên bản này (`0` là hằng số `FROZEN_TX_ID` dành cho phiên bản đã đóng băng vĩnh viễn).
- `deleted_by_tx: Option<TxId>`: mã giao dịch đã xóa mềm hoặc thay thế phiên bản này bằng một phiên bản mới hơn (`None` nếu đang là phiên bản đầu chưa bị thay thế).

```text
CHUỖI PHIÊN BẢN CỦA KHÓA "account:A" TRONG BỘ NHỚ
  [Phiên bản 0] created_by_tx = 1 (Committed), deleted_by_tx = Some(3), value = "1000"
       │
       ▼ (Bị giao dịch #3 cập nhật thay thế bằng phiên bản 1)
  [Phiên bản 1] created_by_tx = 3 (Active / mới Commit), deleted_by_tx = None, value = "1500"
```

Khi một giao dịch $T$ bắt đầu (`store.begin()`), động cơ cấp cho $T$ một `TxId` tăng đơn điệu và chụp lại cấu trúc **`Snapshot`** gồm ba thông tin:
- `xmax`: đúng bằng `T.id`. Mọi giao dịch có mã $\ge \text{xmax}$ chắc chắn bắt đầu **sau** $T$, nên hoàn toàn vô hình với $T$.
- `active`: tập hợp (`BTreeSet<TxId>`) tất cả các giao dịch **vẫn đang chạy (`Active`) tại khoảnh khắc $T$ khởi động**. Dù những giao dịch này có `Commit` ngay một micro-giây sau khi $T$ bắt đầu, chúng vẫn phải vô hình với $T$ để bảo toàn tính bất biến của ảnh chụp!
- `xmin`: phần tử nhỏ nhất trong `active` (hoặc bằng `T.id` nếu `active` rỗng). Mọi giao dịch có mã $< \text{xmin}$ chắc chắn đã kết thúc trước khi $T$ khởi động — đây chính là đóng góp của $T$ vào tính toán **đường chân trời dọn rác (*vacuum horizon*)**.

Từ ảnh chụp đó, **Quy tắc Khả kiến (*Snapshot Visibility Rule*)** được phát biểu bằng hàm vị từ `sees(tx, other)` và `is_visible(tx, version)`:

$$\text{sees}(T, X) \iff (X = \text{FROZEN\_TX\_ID}) \lor (X = T.\text{id}) \lor \Big(\text{status}(X) = \text{Committed} \land X < T.\text{xmax} \land X \notin T.\text{active}\Big)$$

$$\text{is\_visible}(T, V) \iff \text{sees}(T, V.\text{created\_by\_tx}) \land \neg \Big(\exists d \in V.\text{deleted\_by\_tx} : \text{sees}(T, d)\Big)$$

Hãy dừng lại để phân tích **cái bẫy kinh điển khiến rất nhiều cài đặt MVCC tự viết bị sai ngầm**: chỉ kiểm tra `created_by_tx <= tx.id` mà không lưu `statuses` và tập `active`. Giả sử giao dịch `#2` bắt đầu, ghi `"account:A" = "9999"` nhưng **chưa commit** (hoặc lát sau sẽ bị hủy). Giao dịch `#3` bắt đầu sau `#2`. Nếu chỉ so `2 <= 3`, `#3` sẽ lập tức đọc thấy giá trị `"9999"` chưa commit — dính ngay lỗi **Dirty Read**! Hoặc giả sử `#2` không làm gì lúc `#3` mới mở, sau đó `#2` mới ghi và `Commit`: nếu `#3` không lưu `#2` vào `snapshot.active`, lần đọc thứ hai của `#3` bỗng dưng nhìn thấy dữ liệu của `#2`, làm **ảnh chụp bị trôi (*Non-Repeatable Read*)**. Tập hợp `active` kết hợp bảng trạng thái `statuses` chặn đứng cả hai lỗ hổng đó một cách tuyệt đối.

**Cơ chế chống Mất cập nhật (*First-Updater-Wins* vs *First-Committer-Wins*)**:
Khi giao dịch $T$ gọi `write(&tx, key, val)` hoặc `delete(&tx, key)`, hàm `check_write_conflict` tìm phiên bản **đầu (*head*)** của khóa — tức phiên bản mới nhất có `status(created_by_tx) != Aborted`. Nếu xảy ra một trong hai trường hợp sau dưới chế độ `Snapshot` hoặc `Serializable`:
1. $T$ **không nhìn thấy** người tạo ra phiên bản đầu (`!sees(tx, head.created_by_tx)`): nghĩa là phiên bản mới nhất đó thuộc về một giao dịch đang chạy song song hoặc vừa commit *sau khi* $T$ chụp ảnh!
2. Phiên bản đầu đã có dấu xóa `d` bởi một giao dịch chưa bị hủy mà $T$ **không nhìn thấy** (`status(d) != Aborted && !sees(tx, d)`).

Lúc này, nếu cho phép $T$ ghi tiếp, $T$ sẽ ghi đè lên một thay đổi mà $T$ chưa từng được đọc thấy trong ảnh chụp của mình — chính là định nghĩa của **Lost Update**! Động cơ `MvccStore` từ chối ngay bằng `Err(MvccError::WriteConflict { key, other_tx })` (**First-Updater-Wins**). Ở các hệ quản trị đa luồng thực tế như PostgreSQL mức `REPEATABLE READ`, thay vì báo lỗi ngay khi `other_tx` còn đang `Active`, PostgreSQL sẽ tạm **chờ (*block*)** cho tới khi `other_tx` kết thúc: nếu `other_tx` hủy (`Abort`) thì $T$ được ghi tiếp bình thường; còn nếu `other_tx` xác nhận (`Commit`) thì $T$ mới văng lỗi `"could not serialize access due to concurrent update"` (**First-Committer-Wins**). Mô hình đơn luồng tất định của chúng ta chọn *First-Updater-Wins* để loại bỏ hoàn toàn nguy cơ bế tắc (*deadlock*) và chu kỳ chờ khóa, đổi lại đôi khi hủy sớm một giao dịch mà lẽ ra có thể chạy tiếp nếu đối thủ tự hủy.

**Sức mạnh độc nhất của Rust 2024 trong kiến trúc MVCC (Sơ đồ Aquascope `R / W / O`)**:
Không chỉ quản lý phiên bản đúng về mặt thuật toán, thiết kế Rust của `MvccStore` còn biến hai lỗi vận hành chết người ở C/C++ thành lỗi **không thể biên dịch** ngay trên bàn làm việc:

```text
[A] KIỂU TUYẾN TÍNH (AFFINE RESOURCE) CHỐNG USE-AFTER-COMMIT / DOUBLE-COMMIT
──────────────────────────────────────────────────────────────────────────────────────────
Lệnh Rust                              Quyền của `tx` (R W O)   Ý nghĩa tại tầng Giao dịch
──────────────────────────────────────┼─────────────────────────┼─────────────────────────
let tx = store.begin();               │ tx: [R W O]             │ Mở giao dịch mới (Active)
store.write(&tx, "k", "100")?;        │ tx: [R W O] (mượn `&tx`)│ Mượn đọc bất biến -> dùng nhiều lần
store.commit(tx);                     │ tx: [- - -] (MOVED!)    │ Nhận `tx` THEO GIÁ TRỊ -> tiêu thụ!
let x = store.read(&tx, "k");         │ [X] LỖI E0382!           │ Cấm đọc/ghi/commit lại giao dịch đã đóng!

[B] KIỂM TRA MƯỢN CHỐNG CON TRỎ LƠ LỬNG KHI CHUỖI PHIÊN BẢN TÁI CẤP PHÁT (REALLOCATION)
──────────────────────────────────────────────────────────────────────────────────────────
Lệnh Rust                              Quyền của `store` (R W O)│ Lý do phần cứng an toàn bộ nhớ
──────────────────────────────────────┼─────────────────────────┼─────────────────────────
let bal = store.read(&tx, "k");       │ store: [R - -]          │ `bal: Option<&str>` trỏ THẲNG vào Heap
                                      │ (`bal` giữ mượn `&store`)│ của `VersionedRecord.value` (0 copy!)
store.write(&tx2, "k", "200")?;       │ [X] LỖI E0502!           │ `Vec<VersionedRecord>::push` có thể
                                      │ (cần `store: [- W -]`)   │ cấp phát vùng Heap mới & giải phóng cũ!
println!("{:?}", bal);                │ (`bal` dùng sau ghi)    │ Nếu C++ cho phép: `bal` thành UAF ngay!
```

Quan sát bảng `[B]` để thấy một chi tiết tinh tế ở tầng bộ nhớ máy tính: hàm `read(&self, tx: &Transaction, key: &str) -> Option<&str>` trả về **tham chiếu không sao chép (*zero-copy*)** trỏ thẳng vào chuỗi UTF-8 nằm trong `Vec<VersionedRecord>`. Khi một giao dịch khác gọi `store.write(...)`, lệnh `versions.push(...)` có thể khiến `Vec` đầy sức chứa (*capacity*) và tái cấp phát (*reallocate*) sang địa chỉ Heap hoàn toàn mới, giải phóng vùng Heap cũ mà `bal` đang trỏ vào! Ở C++, giữ `std::string_view` trỏ vào phần tử `std::vector` xuyên qua lệnh `push_back` là lỗ hổng **Use-After-Free (UAF)** kinh điển. Trong Rust 2024, quy tắc *Aliasing XOR Mutability* chặn đứng kịch bản đó qua lỗi **`E0502`** ngay lúc biên dịch — hoàn toàn miễn phí lúc chạy!

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Xét một `MvccStore` ban đầu đã commit khóa `"k" = "v0"` tại `tx_id = 1`. Sau đó tuần tự bốn giao dịch mở xen kẽ như sau:
1. `t2 = store.begin()` (Snapshot).
2. `t3 = store.begin()` (Snapshot).
3. `t2` ghi `"k" = "v2"` rồi **chưa commit**.
4. `t4 = store.begin()` (Snapshot).
5. `t2` gọi `store.commit(t2)`.
6. Sau đó, cả `t3` và `t4` cùng gọi `store.read(..., "k")`, rồi `t4` gọi `store.write(&t4, "k", "v4")`.

Hãy xác định:
- (a) Nội dung trường `xmax` và tập `active` trong `Snapshot` của `t3` và `t4` là gì?
- (b) Kết quả trả về của `store.read(&t3, "k")` và `store.read(&t4, "k")` sau bước 5 là `"v0"` hay `"v2"`? Tại sao?
- (c) Lệnh `store.write(&t4, "k", "v4")` ở bước 6 có thành công không?

- **Phân tích**:
  - **(a)** Khi `t3` bắt đầu (bước 2), chỉ có `t2` đang chạy nên `t3.snapshot = { xmax: 3, active: {2} }`. Khi `t4` bắt đầu (bước 4), cả `t2` và `t3` đều đang chạy nên `t4.snapshot = { xmax: 4, active: {2, 3} }`.
  - **(b)** Cả `t3` và `t4` đều đọc ra **`Some("v0")`**! Dù `t2` có `tx_id = 2` nhỏ hơn `3` và `4`, và ở bước 5 `t2` đã chuyển sang trạng thái `Committed`, nhưng vì **`2` nằm trong tập `active` của cả `t3` lẫn `t4`**, quy tắc `sees` trả về `false` cho phiên bản của `t2`. Vì thế, không xảy ra hiện tượng trôi ảnh chụp (*snapshot drift*) sau khi `t2` commit! (Nếu cài đặt sai chỉ kiểm tra `created_by_tx < xmax` mà bỏ qua tập `active`, cả `t3` và `t4` đã đọc sai thành `"v2"`!).
  - **(c)** Lệnh `store.write(&t4, "k", "v4")` **thất bại với `Err(MvccError::WriteConflict { key: "k", other_tx: 2 })`**. Phiên bản đầu hiện tại của `"k"` do `tx = 2` tạo ra, mà `t4` không nhìn thấy `tx = 2` trong ảnh chụp của mình (`!sees(t4, 2)`), nên cho phép `t4` ghi đè sẽ tạo ra lỗi *Lost Update* làm mất bản `"v2"` của `t2`.
</details>

---

### 4. Lệch ghi (*Write Skew*) & Kiểm soát Tuần tự Đa phiên bản (*Serializable Snapshot Isolation — SSI*)

Trong nhiều năm sau khi Snapshot Isolation (SI) ra đời, nhiều người từng nhầm tưởng SI tương đương với cấp độ cô lập cao nhất *Serializable*. Mãi tới công trình mang tính bước ngoặt của Michael Cahill và cộng sự (*SIGMOD 2008*, trở thành nền tảng cho cấp `SERIALIZABLE` trong PostgreSQL từ phiên bản 9.1), giới nghiên cứu cơ sở dữ liệu mới chứng minh hoàn chỉnh cách nâng cấp MVCC Snapshot Isolation thành **tuần tự hóa hoàn toàn (*Serializable*) mà vẫn giữ nguyên triết lý "người đọc không bao giờ bị khóa bởi người ghi"** — kỹ thuật **SSI (*Serializable Snapshot Isolation*)**.

Để hiểu tại sao Write Skew lọt qua được Snapshot Isolation và SSI bắt nó bằng cách nào, hãy vẽ **đồ thị phụ thuộc tuần tự (*Serialization Graph*)** của kịch bản hai bác sĩ Alice và Bob cùng trực:

```text
TRẠNG THÁI BAN ĐẦU (tx=1 Committed):  doc:alice = "on_call",  doc:bob = "on_call"

THỜI GIAN ──►  T2 (Alice, Serializable)               T3 (Bob, Serializable)
               ─────────────────────────────────────  ─────────────────────────────────────
  Bước 1:      begin() -> snap(xmax=2, active={})     begin() -> snap(xmax=3, active={2})
  Bước 2:      read_tracked("doc:alice") -> "on_call"
               read_tracked("doc:bob")   -> "on_call"
  Bước 3:                                             read_tracked("doc:alice") -> "on_call"
                                                      read_tracked("doc:bob")   -> "on_call"
  Bước 4:      write("doc:alice", "off")              [T3 ĐÃ ĐỌC "doc:alice" trước khi thấy
               => TẠO CẠNH: T3 ──rw──► T2!             thay đổi của T2 => T3 phụ thuộc ngược T2]
  Bước 5:                                             write("doc:bob", "off")
               [T2 ĐÃ ĐỌC "doc:bob" trước khi thấy     => TẠO CẠNH: T2 ──rw──► T3!
                thay đổi của T3 => T2 ──rw──► T3]
  Bước 6:      try_commit(T2): T3 chưa commit -> OK!
  Bước 7:                                             try_commit(T3): T3 có `in` từ T2 VÀ `out`
                                                      tới T2 (đã Committed!) -> CẤM COMMIT!
                                                      => ABORT T3 (SerializationFailure)!

CHU TRÌNH ĐỒ THỊ PHỤ THUỘC:   T2 ───rw───► T3 ───rw───► T2   (Không tồn tại thứ tự tuần tự!)
```

Trong lý thuyết đồ thị giao dịch, tồn tại ba loại cạnh phụ thuộc giữa hai giao dịch:
- **Phụ thuộc ghi–đọc (`wr`)**: $T_1$ ghi phiên bản mới và commit, sau đó $T_2$ đọc phiên bản đó ($T_1$ bắt buộc đứng trước $T_2$).
- **Phụ thuộc ghi–ghi (`ww`)**: $T_1$ ghi đè trước rồi $T_2$ ghi đè sau ($T_1$ bắt buộc đứng trước $T_2$).
- **Phụ thuộc ngược đọc–ghi (*`rw`-antidependency*)**: $T_1$ đọc một phiên bản cũ của khóa $K$ (hoặc quét một phạm vi vị từ), trong khi một giao dịch đồng thời $T_2$ tạo phiên bản mới (hoặc xóa/chèn vào phạm vi đó) mà **$T_1$ không nhìn thấy** trong ảnh chụp của mình! Bởi vì $T_1$ không thấy thay đổi của $T_2$, nếu tồn tại một lịch trình tuần tự tương đương thì **$T_1$ bắt buộc phải đứng trước $T_2$** ($T_1 \xrightarrow{rw} T_2$).

Định lý cốt lõi của Cahill chứng minh một tính chất đẹp đẽ đến kinh ngạc: **dưới chế độ Snapshot Isolation, không một chu trình phi tuần tự nào có thể xảy ra nếu thiếu ít nhất hai cạnh `rw`-antidependency liên tiếp dạng $T_1 \xrightarrow{rw} T_2 \xrightarrow{rw} T_3$** (trong trường hợp 2 giao dịch thì $T_1 = T_3$), với điều kiện hai cặp giao dịch liền kề chạy đồng thời và $T_3$ kết thúc cam kết trước! Trong đồ thị đó, giao dịch ở giữa $T_2$ được gọi là **nút trụ (*pivot*)** vì nó gánh đồng thời cả cạnh đi vào (`in_conflict` từ $T_1$) lẫn cạnh đi ra (`out_conflict` tới $T_3$).

Trong `code/ch35/src/main.rs`, bộ theo dõi `SsiTracker` hiện thực trực tiếp mô hình của Cahill với ba quyết định thiết kế tinh gọn và không có điểm mù:

1. **Kiểm tra hai giao dịch đồng thời trong $O(1)$ (`are_concurrent`)**:
   Thay vì lưu toàn bộ `BTreeSet<TxId>` của mọi giao dịch lịch sử vào bộ nhớ, mỗi giao dịch khi đóng (`try_commit` hoặc `abort`) chỉ ghi lại một con số `tx_end_next_id[tx_id] = self.next_tx_id`. Cho hai giao dịch $a < b$, giao dịch $a$ và $b$ có thời gian sống giao nhau khi và chỉ khi $a$ vẫn còn nằm trong `active_xmins`, **hoặc** $b < \text{tx\_end\_next\_id}[a]$ (tức $b$ đã bắt đầu trước khi $a$ kết thúc!).
2. **Theo dõi đối xứng cả chiều đọc lẫn chiều ghi và khóa vị từ `SIREAD`**:
   - Để phát hiện cạnh $R \xrightarrow{rw} W$ dù $R$ đọc *trước* khi $W$ ghi hay $W$ ghi *trước* khi $R$ đọc, `SsiTracker` ghi nhận đọc qua `read_tracked` (cho khóa đơn) và `scan_prefix_tracked` (cho khóa vị từ tiền tố — chặn đứng **Phantom Write Skew** khi hai giao dịch chèn khóa mới vào cùng dải quét), đồng thời đối chiếu hai chiều tại cả thời điểm `read_tracked` lẫn `write`/`delete`.
   - Khi ghi/xóa khóa `key`, động cơ liên kết tất cả các độc giả `Serializable` đồng thời từng gọi `read_tracked(key)` **hoặc** `scan_prefix_tracked(prefix)` khớp với `key`.
3. **Điều kiện chặn tại thời điểm `try_commit(tx)`**:
   Một giao dịch `Serializable` chỉ bị hủy (`Err(MvccError::SerializationFailure)`) nếu một trong hai điều kiện cấu trúc nguy hiểm sau xảy ra (bỏ qua các giao dịch đối tác đã `Aborted` vì giao dịch bị hủy không thể đóng góp vào chu trình):
   - `tx` là nút trụ (`has_live_in_conflict(tx)` **và** `has_committed_out_conflict(tx)`): có đối tác đã commit mà `tx` đi ra tới nó, và một đối tác khác chưa hủy đi vào `tx`.
   - `tx` là đích $T_3$ đứng sau một nút trụ $P$ đã commit (`has_committed_in_pivot(tx)`): tức `P` đi vào `tx`, `P` đã `Committed`, và bản thân `P` lại có cạnh đi vào từ một giao dịch chưa hủy.

**Đánh đổi kỹ thuật (*Trade-off*) của SSI**: Bộ kiểm tra 2-cạnh liên tiếp này bảo đảm **tỷ lệ bỏ sót bằng 0 (*zero false negatives*)** — mọi kịch bản Write Skew 2 giao dịch, Phantom Write Skew hay chu trình 3 giao dịch đều bị phát hiện và phá vỡ hoàn toàn. Đổi lại, vì không dò tìm chu trình đầy đủ trên toàn đồ thị phụ thuộc, SSI đôi khi có thể hủy nhầm một giao dịch trong chuỗi 3 giao dịch đồng thời dạng đường thẳng $T_1 \xrightarrow{rw} T_2 \xrightarrow{rw} T_3$ không khép kín chu trình (*conservative false positive*). Trong thực tế sản xuất (như PostgreSQL hay CockroachDB), đánh đổi này cực kỳ xứng đáng vì chi phí bộ nhớ kiểm tra cục bộ rất nhỏ, độ trễ commit gần như $O(1)$ và người đọc không bao giờ phải chờ khóa của người ghi — ứng dụng chỉ cần bọc giao dịch trong một **vòng lặp thử lại (*Retry Loop*)** chuẩn mực khi nhận mã lỗi `SerializationFailure` hoặc `WriteConflict`.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét hai giao dịch `Serializable` chạy đồng thời trên `MvccStore` (kho đang có `"k1" = "10"`, `"k2" = "20"` đã commit ở `tx = 1`):
- **Kịch bản A**: `t2` gọi `read_tracked(&t2, "k1")`, ghi `write(&t2, "k1", "11")`. Cùng lúc `t3` gọi `read_tracked(&t3, "k2")`, ghi `write(&t3, "k2", "21")`. Cả hai gọi `try_commit`.
- **Kịch bản B**: `t2` gọi `read_tracked(&t2, "k1")`, ghi `write(&t2, "k2", "22")` (đọc `k1`, ghi `k2`). Cùng lúc `observer` là một giao dịch **chỉ đọc** gọi `read_tracked(&observer, "k2")` rồi không ghi gì cả. Sau đó `t2` commit trước, `observer` commit sau (hoặc ngược lại).

Hỏi: Trong Kịch bản A và Kịch bản B, có giao dịch nào bị lỗi `SerializationFailure` không? Hãy giải thích bằng đồ thị cạnh `rw`.

- **Phân tích**:
  - **Kịch bản A — CẢ HAI COMMIT THÀNH CÔNG (`Ok`)**: `t2` chỉ đọc và ghi `"k1"`; `t3` chỉ đọc và ghi `"k2"`. Hai tập khóa hoàn toàn rời nhau, nên không có bất kỳ cạnh `rw`-antidependency nào nối giữa `t2` và `t3` (`in_conflicts` và `out_conflicts` đều rỗng). SSI đạt tính tuần tự tuyệt đối mà không cản trở giao dịch song song không đụng chạm!
  - **Kịch bản B — CẢ HAI COMMIT THÀNH CÔNG (`Ok`)**: Chỉ xuất hiện duy nhất **một** cạnh `rw`: `observer --rw--> t2` (vì `observer` đọc `"k2"` mà `t2` đồng thời ghi `"k2"`). Quan sát trên đồ thị: `observer` chỉ có cạnh **đi ra** (`out_conflicts`), không có cạnh đi vào (`in_conflicts = ∅`); còn `t2` chỉ có cạnh **đi vào** (`in_conflicts`), không có cạnh đi ra (`out_conflicts = ∅`). Không có giao dịch nào trở thành nút trụ có cả `in` lẫn `out`! Điều này phản ánh đúng bản chất toán học: mọi cặp giao dịch có duy nhất một cạnh `rw` luôn tuần tự hóa được ngay theo đúng chiều cạnh đó (`observer` chạy trước `t2`)!
</details>

---

### 5. Thu gom Rác (`VACUUM`), Đóng băng Mã `FROZEN_TX_ID` & Cộng sinh với `LSM-Tree` / `Slotted-Page`

MVCC mang lại hiệu năng đọc không khóa bằng cách tạo thêm các phiên bản mới thay vì sửa đè tại chỗ. Nhưng cái giá tự nhiên của triết lý "thêm chứ không đè" là kho dữ liệu dần tích tụ **phiên bản chết (*dead tuples / obsolete versions*)**:
1. Các phiên bản do giao dịch đã `Abort` tạo ra (chưa từng hợp thức với bất kỳ ai).
2. Các phiên bản cũ đã bị một giao dịch `Commit` ghi đè hoặc xóa bỏ.

Câu hỏi sống còn của bộ thu gom rác (`VACUUM` trong PostgreSQL hoặc `Compaction` trong LSM-Tree) là: **khi nào thì một phiên bản cũ thực sự an toàn để xóa vĩnh viễn khỏi RAM và ổ đĩa?**

Quy tắc **Đường chân trời Rác (*Vacuum Horizon*)**: một giao dịch đang chạy $T$ vẫn có quyền nhìn thấy mọi thay đổi đã commit trước thời điểm $T.\text{xmin}$ (và chính xác hơn, không bao giờ cần thấy những phiên bản đã bị **một giao dịch khác commit trước $T.\text{xmin}$** ghi đè hoặc xóa bỏ). Do đó, nếu đặt:

$$\text{horizon} = \min_{T \in \text{Active}} T.\text{xmin} \quad (\text{hoặc } \text{next\_tx\_id} \text{ nếu không còn giao dịch nào đang chạy})$$

thì **mọi phiên bản đã bị xóa hoặc bị ghi đè bởi một giao dịch `Committed` có `deleted_by_tx < horizon`** chắc chắn đã chết trong tầm nhìn của **tất cả các giao dịch đang mở lẫn mọi giao dịch sẽ mở trong tương lai**. Ngược lại, chừng nào một giao dịch đọc cổ đại (`long_reader`) vẫn còn mở và không chịu `commit`/`abort`, nó giữ chặt `horizon <= long_reader.xmin` — khiến toàn bộ các phiên bản cũ phát sinh sau khoảnh khắc `long_reader` bắt đầu đều bị ghim cứng không thể thu gom! Đó là nguyên nhân gốc rễ khiến các giao dịch *"idle in transaction"* bị bỏ quên ngoài sản xuất có thể làm bảng dữ liệu phình to gấp chục lần chỉ trong một ngày.

**Vấn đề thứ hai còn nguy hiểm hơn: Xóa bảng trạng thái, Đóng băng `FROZEN_TX_ID` & Chống Tràn vòng ID Giao dịch (*XID Wraparound*)!**
Hãy tưởng tượng cơ sở dữ liệu đã chạy qua `2` tỷ giao dịch. Bảng `statuses` lưu trạng thái (`Committed`/`Aborted`) của từng `TxId` không thể phình to vô hạn trong RAM hay trên đĩa. Trong thực tế, PostgreSQL thậm chí chỉ cấp `32` bit cho `TxId` (khoảng `4,2` tỷ mã, sử dụng phép so sánh mô-đun vòng tròn với tầm nhìn tối đa `2^31 - 1` giao dịch phía trước và phía sau).

Nếu bạn ngây thơ xóa bỏ các mục `tx_id < horizon` khỏi bảng `statuses` để tiết kiệm bộ nhớ, một thảm họa im lặng lập tức xảy ra: hãy nhớ hàm `status(tx_id)` mặc định trả về `TxStatus::Aborted` cho các mã không tìm thấy! Một bản ghi cấu hình hệ thống được tạo từ `tx_id = 1` năm ngoái và vẫn đang sống khỏe mạnh bỗng nhiên bị `status(1)` trả về `Aborted` — **toàn bộ dữ liệu cũ biến mất khỏi tầm nhìn truy vấn mà không hề báo bất kỳ lỗi nào!**

Giải pháp chuẩn mực công nghiệp được cài đặt trong `MvccStore::vacuum_freeze` giải quyết tận gốc vấn đề qua hai bước theo thứ tự nghiêm ngặt:
1. **Bước 1 — Đóng băng phiên bản sống cũ (`VACUUM FREEZE`)**: Mọi phiên bản còn sống (`!creator_aborted && !dead_for_everyone`) có `created_by_tx < horizon` và `status(created_by_tx) == Committed` đều được chuyển `created_by_tx = FROZEN_TX_ID` (`0`). Quy tắc khả kiến quy định `FROZEN_TX_ID` **luôn luôn khả kiến với mọi giao dịch**, bất kể `xmax` hay `statuses`.
2. **Bước 2 — Cắt tỉa siêu dữ liệu cũ dưới `horizon`**: Chỉ sau khi mọi phiên bản sống cũ hơn `horizon` đã được đóng băng xong, `vacuum_freeze` mới an toàn xóa toàn bộ mục `< horizon` trong `statuses` và đồ thị `SsiTracker` (`tx_end_next_id`, `key_readers`, `prefix_readers`, `key_writers`, `in_conflicts`, `out_conflicts`). Nhờ vậy, bộ nhớ siêu dữ liệu của động cơ giữ ở mức $O(\text{giao dịch gần đây})$ ngay cả khi kho chạy liên tục hàng triệu giao dịch!

**So sánh hai kiến trúc lưu trữ vật lý cho MVCC**:
Dù dùng chung quy tắc khả kiến logic, các hệ quản trị cơ sở dữ liệu lớn chia thành hai trường phái khi đặt các phiên bản lên trang đĩa ở [Chương 32](./chuong_32.md) và [Chương 34](./chuong_34.md):

| Tiêu chí kiến trúc | Trường phái **Append-Only / LSM-Tree** (PostgreSQL Heap, RocksDB, TiKV) | Trường phái **In-Place + Undo Log / Rollback Segment** (MySQL InnoDB, Oracle) |
|---|---|---|
| **Vị trí phiên bản mới** | Ghi thêm phiên bản mới (PostgreSQL chèn khe mới vào `SlottedPage`; LSM-Tree ghi vào `MemTable` kèm `tx_id` tăng giảm). | Ghi đè **trực tiếp vào chỗ cũ** trên trang B+ Tree, đồng thời đẩy phiên bản cũ vào **Undo Log**. |
| **Chi phí cập nhật nóng** | Nhanh khi ghi nối đuôi, nhưng **khuếch đại ghi chỉ mục (*Index Write Amplification*)** trong PostgreSQL vì mọi chỉ mục phải trỏ tới phiên bản mới (giảm nhẹ nhờ HOT update). | Giữ nguyên cấu trúc trang và các chỉ mục phụ trỏ vào khóa chính nếu kích thước dòng không phình quá lớn. |
| **Chi phí đọc dữ liệu mới nhất** | Cần đi qua bộ lọc `is_visible` hoặc tìm kiếm chuỗi phiên bản (LSM-Tree đặt `tx_id` mới nhất nằm trước để chạm ngay bản đầu tiên). | Dữ liệu mới nhất nằm sẵn ngay tại trang lá B+ Tree; chỉ các giao dịch cũ mới phải **lần ngược Undo Log** để tái dựng ảnh chụp quá khứ. |
| **Chi phí `Abort` & Dọn rác (`VACUUM`)** | `Abort` tức thời ($O(1)$) chỉ bằng đổi 1 trạng thái; dọn rác đòi hỏi `VACUUM` quét các trang hoặc `Compaction` trên `SSTable` bất biến. | `Abort` đắt hơn vì phải đọc Undo Log ghi ngược trả lại trang chính; luồng `Purge` dọn trực tiếp Undo Log cũ. |

Trong bức tranh tổng thể của Chủ đề 6, bạn thấy rõ sự **cộng sinh tự nhiên giữa MVCC và LSM-Tree** ([Chương 34](./chuong_34.md)): các tệp `SSTable` trên đĩa vốn dĩ là bất biến (*immutable*). Khi cập nhật hay xóa, LSM-Tree chỉ ghi nối thêm bản ghi mới (hoặc *Tombstone*) kèm mã giao dịch vào `MemTable`, hoàn toàn trùng khớp với mô hình đa phiên bản của MVCC — và tiến trình `Compaction` trộn các `SSTable` đồng thời đảm nhận luôn vai trò `VACUUM` quét sạch những phiên bản cũ nằm dưới đường chân trời `horizon`.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Giả sử `MvccStore` hiện có:
- Giao dịch `tx = 1` tạo `"cfg:timeout" = "30s"` rồi `Commit`.
- Giao dịch `tx = 2` mở lúc 08:00 sáng với `IsolationLevel::Snapshot` để chạy kiểm toán và **vẫn chưa đóng** (`Active`).
- Giao dịch `tx = 3` cập nhật `"cfg:timeout" = "60s"` rồi `Commit`.
- Giao dịch `tx = 4` cập nhật `"cfg:timeout" = "90s"` rồi `Commit`.

Bây giờ ta gọi `let stats = store.vacuum_freeze();`. Hãy xác định:
1. Giá trị `active_horizon()` lúc này bằng bao nhiêu?
2. Hai phiên bản cũ (`"30s"` do `tx = 1` tạo và `"60s"` do `tx = 3` tạo) có bị `vacuum_freeze` xóa đi không? Phiên bản nào được đóng băng thành `FROZEN_TX_ID`?
3. Vì sao bảng `statuses` lúc này **không** được phép xóa trạng thái của `tx = 3`?

- **Phân tích**:
  1. Chỉ có `tx = 2` đang chạy, lúc `tx = 2` mở không có giao dịch nào khác chạy nên `tx2.xmin = 2`. Do đó **`active_horizon() = 2`**.
  2. Không phiên bản nào trong `"30s"`, `"60s"`, `"90s"` bị xóa (`removed_versions = 0`)! Lý do: `"30s"` bị xóa bởi `tx = 3`, mà `3 >= horizon (2)` nên `tx = 2` vẫn đang đọc thấy `"30s"`! Tương tự `"60s"` bị xóa bởi `tx = 4 >= 2` (hoàn toàn nằm ngoài tầm nhìn của `tx = 2`, nhưng trong hệ tổng quát có thể có một giao dịch khác bắt đầu ở `tx = 3` cần thấy `"60s"`, hoặc ở đây `deleted_by_tx = 4 >= 2` chưa chạm ngưỡng `< horizon`). Tuy nhiên, phiên bản `"30s"` có `created_by_tx = 1 < horizon (2)` và `status(1) == Committed`, nên **`"30s"` được đóng băng `created_by_tx = FROZEN_TX_ID (0)`** (`frozen_versions = 1`), và trạng thái của `tx = 1` được cắt tỉa khỏi `statuses`!
  3. Trạng thái của `tx = 3` (`3 >= horizon`) tuyệt đối không được cắt tỉa, vì `tx = 2` phải biết `tx = 3` đã `Committed` (hay `Active`/`Aborted`) và so sánh với `tx2.xmax = 2`, đồng thời nếu sau đó mở thêm giao dịch `tx = 5` thì `tx = 5` cần thấy phiên bản `"60s"` không phải của `tx` đã hủy (khi đối chiếu xóa bởi `tx = 4`). Chỉ khi `tx = 2` đóng lại, `horizon` nhảy lên `5`, khi đó `vacuum_freeze` mới dọn sạch cả `"30s"` lẫn `"60s"`, đóng băng `"90s"`, và cắt sạch toàn bộ `statuses`!
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi triển khai một động cơ giao dịch MVCC trên bộ nhớ và kết nối với ứng dụng, sự khác biệt giữa các ngôn ngữ nằm ở cách chúng biến những bất biến đồng thời thành **bảo chứng tĩnh lúc biên dịch** hay **kiểm tra động lúc chạy**:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JS / Go` | `Rust 2024` |
|---|---|---|---|
| **Vòng đời tay cầm giao dịch (`commit` / `abort`)** | Con trỏ `Tx*` có thể bị dùng tiếp sau `commit(tx)` (*Use-After-Commit*) hoặc giải phóng 2 lần (*Double-Free*). | Dùng biến cờ boolean `closed` kiểm tra lúc chạy (như `contextlib` hoặc `defer tx.Rollback()` trong Go), lỗi chỉ lộ khi nhánh chạy qua. | **Affine Type (`Transaction` không `Clone`/`Copy`)**: `commit(tx)` nuốt trọn giá trị, trình biên dịch từ chối mọi thao tác tiếp sau qua **`E0382`** / **`E0507`**. |
| **Tham chiếu đọc không sao chép khi chuỗi phiên bản thay đổi** | `std::string_view` trỏ vào phần tử `std::vector` bị biến thành **con trỏ treo (UAF)** ngay khi giao dịch khác `push_back` làm vector tái cấp phát. | Phải cấp phát chuỗi bản sao mới hoặc dựa vào GC giữ cả đối tượng phiên bản cũ sống trên Heap (tăng áp lực quét GC). | **Zero-copy `&str` với `E0502`**: chừng nào `&str` từ `read(&tx, k)` còn sống, Rust cấm tuyệt đối mọi `write(&mut store, ...)` bằng Borrow Checker. |
| **Đọc song song đa luồng không khóa** | Dễ xảy ra *Data Race* (UB) nếu một luồng quên khóa mutex khi đọc/ghi bảng phiên bản. | Python bị GIL khóa tuần tự; Go kiểm tra bằng `-race` lúc chạy thử chứ không chứng minh lúc biên dịch. | **`&self` vs `&mut self` + `Send`/`Sync`**: cho phép chia sẻ `&MvccStore` bất biến cho hàng trăm độc giả song song hoặc ép độc quyền `&mut` khi ghi ngay lúc biên dịch. |
| **Độ tin cậy checksum & tính tất định kiểm thử** | Dễ mắc UB từ tràn số nguyên có dấu hoặc đọc vùng đệm chưa khởi tạo; `std::unordered_map` đảo thứ tự ngẫu nhiên. | Python/Go `map` đảo thứ tự duyệt ngẫu nhiên mỗi lần chạy, dễ che giấu lỗi phụ thuộc thứ tự trong test đồng thời. | `wrapping_mul` rõ ràng cho FNV-1a, `#![forbid(unsafe_code)]`, dùng `BTreeMap` / `BTreeSet` bảo đảm **100% tất định** ở mọi lần chạy kiểm thử. |

#### Năm Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Cho phép `Transaction` cài đặt `Clone` / `Copy` hoặc nhận `&Transaction` trong `commit` / `abort`**:
   - ❌ **Đối mẫu**: Khai báo `#[derive(Clone)] pub struct Transaction` và viết `pub fn commit(&mut self, tx: &Transaction)`. Lập trình viên có thể vô tình gọi `store.commit(&tx)` hai lần, đọc tiếp sau khi đã commit, hoặc nhân bản tay cầm giao dịch sang hai luồng xử lý độc lập.
   - ✅ **Chuẩn mực**: Tuyệt đối không gắn `Clone` hay `Copy` lên `Transaction`, và ép các phương thức kết thúc (`commit`, `try_commit`, `abort`) nhận **`tx: Transaction` theo giá trị (move semantics)**. Nhờ vậy `rustc` trở thành người bảo vệ giao thức giao dịch miễn phí.
2. **Chỉ kiểm tra `created_by_tx <= current_tx` trong quy tắc khả kiến MVCC**:
   - ❌ **Đối mẫu**: Bỏ qua bảng `statuses` và tập `snapshot.active`, chỉ viết `version.created_by_tx <= tx.id` để tiết kiệm vài dòng mã — gây ra cả lỗi **Dirty Read** lẫn **Snapshot Drift**.
   - ✅ **Chuẩn mực**: Kiểm tra đầy đủ `status(other) == TxStatus::Committed && other < xmax && !snapshot.active.contains(&other)` (kết hợp nhánh `FROZEN_TX_ID` và `other == tx.id`), bảo đảm cách ly trọn vẹn mọi giao dịch đang chạy và bị hủy.
3. **Giữ nguyên mượn đọc `&str` từ `store.read(...)` xuyên qua lệnh `store.write(...)`**:
   - ❌ **Đối mẫu**: Viết `let old = store.read(&tx, "a"); store.write(&tx, "a", "new"); println!("{old:?}");` khiến Borrow Checker báo `E0502` (hoặc tệ hơn, chuyển toàn bộ `read` sang trả `String` gây cấp phát Heap thừa cho hàng triệu lệnh chỉ đọc).
   - ✅ **Chuẩn mực**: Giữ `read(&self) -> Option<&str>` **zero-copy** cho đường đọc thuần túy, và chỉ chuyển sở hữu cục bộ `.map(str::to_owned)` (hoặc xử lý xong giá trị `&str` trong phạm vi ngắn trước khi ghi theo NLL) khi chuẩn bị sửa kho.
4. **Cắt tỉa `statuses` dưới `horizon` mà quên đóng băng `FROZEN_TX_ID` trước**:
   - ❌ **Đối mẫu**: Viết `self.statuses.retain(|&id, _| id >= horizon)` để giải phóng RAM, khiến các phiên bản sống tạo bởi `tx < horizon` bị `status(id)` suy luận mặc định thành `Aborted` và biến mất không dấu vết.
   - ✅ **Chuẩn mực**: Luôn thực hiện theo đúng thứ tự hai bước trong `vacuum_freeze`: đầu tiên đánh dấu `created_by_tx = FROZEN_TX_ID` cho mọi phiên bản sống có `created_by_tx < horizon`, sau đó mới cắt tỉa `statuses` và bảng `SsiTracker` dưới `horizon`.
5. **Thử lại mù quáng mọi lỗi từ giao dịch (`Err(_) => retry`) thay vì phân tách lỗi tranh chấp với lỗi nghiệp vụ**:
   - ❌ **Đối mẫu**: Bọc `transfer_funds` trong vòng lặp `loop` thử lại cho mọi `Err`, khiến một lỗi nghiệp vụ tất định như `InvariantViolation` ("số dư không đủ") bị lặp vô nghĩa hoặc che khuất nguyên nhân gốc.
   - ✅ **Chuẩn mực**: Chỉ thử lại đối với các lỗi tranh chấp đồng thời có thể phục hồi khi chụp ảnh mới (`MvccError::WriteConflict` và `MvccError::SerializationFailure`); mọi lỗi nghiệp vụ (`InvariantViolation`) hoặc hỏng đĩa (`WalCorruption`) phải trả về ngay lập tức.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi khảo sát toàn bộ kiến trúc crate `ch35`, hãy tự tay chạy lần lượt `5` thí nghiệm độc lập dưới đây bằng `rustc --edition 2024` để kiểm chứng tận mắt từng cơ chế từ quy tắc khả kiến cơ bản đến SSI, đóng băng phiên bản và phục hồi WAL:

### Thí nghiệm 1: Bẫy `created_by_tx <= current_tx` vs Quy tắc Ảnh chụp (`xmax` + `active`)

```rust
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status { Active, Committed, Aborted }

struct MiniSnap { xmax: u64, active: BTreeSet<u64> }

fn sees(statuses: &BTreeMap<u64, Status>, tx_id: u64, snap: &MiniSnap, other: u64) -> bool {
    other == tx_id
        || (statuses.get(&other) == Some(&Status::Committed)
            && other < snap.xmax
            && !snap.active.contains(&other))
}

fn main() {
    let mut statuses = BTreeMap::new();
    statuses.insert(1, Status::Committed);
    statuses.insert(2, Status::Active); // Đang chạy lúc #3 chụp ảnh!

    let snap3 = MiniSnap { xmax: 3, active: BTreeSet::from([2]) };
    assert!(sees(&statuses, 3, &snap3, 1));
    assert!(!sees(&statuses, 3, &snap3, 2)); // Chống Dirty Read!

    // Dù #2 commit sau đó, #3 vẫn KHÔNG được thấy #2 (chống trôi ảnh chụp)
    statuses.insert(2, Status::Committed);
    assert!(!sees(&statuses, 3, &snap3, 2));

    // Chỉ giao dịch #4 mở SAU khi #2 commit mới nhìn thấy #2
    let snap4 = MiniSnap { xmax: 4, active: BTreeSet::new() };
    assert!(sees(&statuses, 4, &snap4, 2));
    println!("Thí nghiệm 1 OK: Quy tắc xmax + active chặn Dirty Read & Snapshot Drift.");
}
```

### Thí nghiệm 2: Tương phản `ReadCommitted` vs `Snapshot` trên Non-Repeatable Read & Phantom Read

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode { ReadCommitted, Snapshot }

struct Version { created: u64, value: &'static str }

fn is_visible(mode: Mode, committed_max: u64, snap_xmax: u64, v: &Version) -> bool {
    v.created <= committed_max && match mode {
        Mode::ReadCommitted => true,          // Thấy mọi bản đã commit tới thời điểm câu lệnh!
        Mode::Snapshot => v.created < snap_xmax, // Chỉ thấy trước khi giao dịch bắt đầu!
    }
}

fn main() {
    let mut versions = vec![Version { created: 1, value: "v1" }];
    let committed_before_t2 = 1;
    let t2_snap_xmax = 2;

    assert!(is_visible(Mode::ReadCommitted, committed_before_t2, t2_snap_xmax, &versions[0]));
    assert!(is_visible(Mode::Snapshot, committed_before_t2, t2_snap_xmax, &versions[0]));

    // Giao dịch #3 ghi bản mới "v2" và commit
    versions.push(Version { created: 3, value: "v2" });
    let committed_now = 3;

    // Lần đọc thứ hai của #2:
    let rc_latest = versions.iter().rev()
        .find(|v| is_visible(Mode::ReadCommitted, committed_now, t2_snap_xmax, v)).unwrap();
    let si_latest = versions.iter().rev()
        .find(|v| is_visible(Mode::Snapshot, committed_now, t2_snap_xmax, v)).unwrap();

    assert_eq!(rc_latest.value, "v2"); // ReadCommitted thấy thay đổi mới (Non-Repeatable Read)
    assert_eq!(si_latest.value, "v1"); // Snapshot giữ nguyên ảnh chụp "v1"
    println!("Thí nghiệm 2 OK: ReadCommitted='{}', Snapshot='{}'.", rc_latest.value, si_latest.value);
}
```

### Thí nghiệm 3: Chống Lost Update (First-Updater-Wins) & Vòng lặp Thử lại Lạc quan (*Retry Loop*)

```rust
use std::collections::BTreeMap;

fn main() {
    let mut balance: i64 = 1000;
    let mut head_tx: u64 = 1; // Đã commit

    // Hai giao dịch #2 và #3 cùng đọc 1000 tại ảnh chụp [1]
    let (snap_a, snap_b) = (head_tx, head_tx);
    let read_a = balance;
    let read_b = balance;

    // #2 cập nhật trước -> khớp phiên bản đầu (snap_a == head_tx) -> thành công!
    assert_eq!(snap_a, head_tx);
    balance = read_a + 100;
    head_tx = 2;

    // #3 cập nhật trên ảnh chụp cũ (snap_b == 1 != head_tx == 2) -> WriteConflict!
    let conflict = snap_b != head_tx;
    assert!(conflict);

    // #3 thử lại với ảnh chụp mới (#4): đọc 1100 -> cộng 200 -> 1300
    let read_retry = balance;
    let snap_retry = head_tx;
    assert_eq!(snap_retry, head_tx);
    balance = read_retry + 200;
    assert_eq!(balance, 1300);
    println!("Thí nghiệm 3 OK: Chặn Lost Update và thử lại đạt tổng chính xác {balance}.");
}
```

### Thí nghiệm 4: Dị thường Write Skew & Phát hiện Cấu trúc Nguy hiểm SSI (`in` + `out`)

```rust
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct MiniSsi {
    readers: BTreeMap<&'static str, BTreeSet<u64>>,
    in_edges: BTreeMap<u64, BTreeSet<u64>>,
    out_edges: BTreeMap<u64, BTreeSet<u64>>,
    committed: BTreeSet<u64>,
}

impl MiniSsi {
    fn read(&mut self, tx: u64, key: &'static str) {
        self.readers.entry(key).or_default().insert(tx);
    }
    fn write(&mut self, tx: u64, key: &'static str) {
        if let Some(rs) = self.readers.get(key) {
            for &r in rs {
                if r != tx {
                    self.out_edges.entry(r).or_default().insert(tx);
                    self.in_edges.entry(tx).or_default().insert(r);
                }
            }
        }
    }
    fn try_commit(&mut self, tx: u64) -> Result<(), &'static str> {
        let has_in = self.in_edges.get(&tx).is_some_and(|s| !s.is_empty());
        let has_committed_out = self.out_edges.get(&tx)
            .is_some_and(|s| s.iter().any(|p| self.committed.contains(p)));
        if has_in && has_committed_out {
            return Err("SerializationFailure: Write Skew");
        }
        self.committed.insert(tx);
        Ok(())
    }
}

fn main() {
    let mut ssi = MiniSsi::default();
    // Hai bác sĩ #2 và #3 cùng đọc 2 khóa trực rồi sửa khóa riêng của mình
    ssi.read(2, "alice");
    ssi.read(2, "bob");
    ssi.read(3, "alice");
    ssi.read(3, "bob");

    ssi.write(2, "alice"); // tạo 3 -> 2
    ssi.write(3, "bob");   // tạo 2 -> 3

    assert_eq!(ssi.try_commit(2), Ok(()));
    assert_eq!(ssi.try_commit(3), Err("SerializationFailure: Write Skew"));
    println!("Thí nghiệm 4 OK: SSI chặn thành công Write Skew tại thời điểm commit của #3.");
}
```

### Thí nghiệm 5: Đường chân trời `VACUUM FREEZE` (`FROZEN_TX_ID = 0`) & Phục hồi WAL REDO/UNDO

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
struct Rec { created_by: u64, deleted_by: Option<u64>, val: &'static str }

#[derive(Clone, Copy)]
enum WalStep { Write(&'static str, &'static str), Commit }

fn main() {
    // 1. VACUUM FREEZE giữ bản ghi cũ vẫn đọc được dù xóa bảng trạng thái dưới horizon
    let horizon = 5u64;
    let mut chain = vec![
        Rec { created_by: 1, deleted_by: Some(3), val: "v1" },
        Rec { created_by: 3, deleted_by: None, val: "v2" },
    ];
    // Dọn rác có deleted_by < horizon (5)
    chain.retain(|r| !r.deleted_by.is_some_and(|d| d < horizon));
    // Đóng băng phiên bản sống có created_by < horizon
    for r in &mut chain {
        if r.created_by < horizon {
            r.created_by = 0; // FROZEN_TX_ID
        }
    }
    assert_eq!(chain, vec![Rec { created_by: 0, deleted_by: None, val: "v2" }]);

    // 2. Phục hồi WAL: REDO giao dịch đã Commit (tx=1), UNDO giao dịch dở dang (tx=2)
    let log = vec![(1u64, WalStep::Write("k", "safe")), (1, WalStep::Commit), (2, WalStep::Write("k", "dirty"))];
    let committed: std::collections::BTreeSet<u64> = log.iter()
        .filter_map(|(id, op)| matches!(op, WalStep::Commit).then_some(*id))
        .collect();
    let mut recovered = None;
    for (id, op) in log {
        if committed.contains(&id)
            && let WalStep::Write(_, val) = op
        {
            recovered = Some(val);
        }
    }
    assert_eq!(recovered, Some("safe"));
    println!("Thí nghiệm 5 OK: Đóng băng thành công và phục hồi đúng giá trị 'safe'.");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch35/src/main.rs`)**: Cài đặt hoàn chỉnh động cơ `MvccStore`, `WalJournal`, `recover_from_wal`, `SsiTracker` (kiểm tra khóa đơn & khóa vị từ tiền tố), `vacuum_freeze` (`FROZEN_TX_ID = 0`), và hàm nghiệp vụ `transfer_funds` trong 100% Safe Rust (`#![forbid(unsafe_code)]`, `0` cảnh báo với `-D warnings`, `0` `#[allow(dead_code)]`) kèm **26 unit tests** chạy tất định ngoại tuyến.

### Giải phẫu Kiến trúc Crate `ch35` & các Bất biến Thiết kế

Toàn bộ mã nguồn [`code/ch35/src/main.rs`](./code/ch35/src/main.rs) được tổ chức thành bốn tầng gắn kết chặt chẽ, bảo đảm mọi bất biến từ tầng giao dịch tới tầng nhật ký bền vững:

1. **Tầng Kiểu Tuyến tính, Phiên bản & Lỗi (`TxId`, `FROZEN_TX_ID`, `IsolationLevel`, `Snapshot`, `Transaction`, `CommitReceipt`, `VersionedRecord`, `MvccError`)**:
   - `Transaction` cố ý không cài đặt `Clone` và `Copy`; ba hàm kết thúc (`commit`, `try_commit`, `abort`) tiếp nhận `Transaction` theo giá trị (*move semantics*), biến việc đọc/ghi sau khi đóng giao dịch thành lỗi biên dịch `E0382`.
   - `MvccError` cài đặt đầy đủ `fmt::Display` và `std::error::Error` với năm biến thể đặc hiệu (`WriteConflict`, `SerializationFailure`, `WalCorruption`, `InvalidTransactionState`, `InvariantViolation`), hoàn toàn độc lập vòng đời (`'static`).
2. **Tầng Nhật ký Ghi trước WAL & Phục hồi (`WalOp`, `WalRecord`, `WalJournal`, `RecoveryReport`, `recover_from_wal`)**:
   - Mọi thao tác `Begin`, `Write` (lưu cả `prev_value` lẫn `new_value`), `Delete`, `Commit`, `Abort` đều đi qua `WalJournal::append` có gắn `lsn` tăng nghiêm ngặt và mã kiểm tra FNV-1a `32-bit`. `try_commit` mô phỏng rào chắn `wal.sync()` (`fsync_calls` / `synced_lsn`) trước khi cấp `CommitReceipt`.
   - Hàm `MvccStore::recover_from_wal` quét toàn bộ nhật ký: nếu phát hiện sai checksum ở **phần tử cuối cùng**, cắt bỏ an toàn đoạn đuôi ghi rách (`truncated_corrupted_tail = true`); nếu sai checksum nằm ở **giữa nhật ký** hoặc `lsn` không tăng nghiêm ngặt, từ chối ngay bằng `Err(MvccError::WalCorruption)`; sau đó **REDO** mọi giao dịch có `WalOp::Commit` và **UNDO** mọi giao dịch còn dang dở, đồng thời đặt lại `next_tx_id = max_tx_id + 1`.
3. **Tầng Kiểm soát Đồng thời Đa phiên bản (`MvccStore` & `SsiTracker`)**:
   - Sử dụng `BTreeMap<String, Vec<VersionedRecord>>` và `BTreeSet<TxId>` để bảo đảm thứ tự tất định 100% và hỗ trợ `scan_prefix` trong $O(\log K + R)$ (ngăn *Phantom Read* dưới `Snapshot`/`Serializable`).
   - Đa hình hóa `sees(&self, tx, other)` theo `IsolationLevel`: `ReadCommitted` kiểm tra trạng thái `Committed` tại thời điểm câu lệnh (cấm Dirty Read, cho phép Non-Repeatable Read và ghi đè bản ghi đã commit); `Snapshot` và `Serializable` khóa cứng tầm nhìn tại `Snapshot { xmin, xmax, active }`.
   - Theo dõi đồ thị `rw`-antidependency trong `SsiTracker`: `read_tracked` và `scan_prefix_tracked` ghi nhận khóa điểm và khóa tiền tố `SIREAD`; `are_concurrent` xác định chồng lấn hai giao dịch trong $O(1)$ qua `active_xmins` và `tx_end_next_id`; `try_commit` chặn cấu trúc nguy hiểm `in_conflict` + `out_conflict` (bỏ qua giao dịch đã `Aborted`).
4. **Tầng Dọn rác, Đóng băng & Nghiệp vụ ACID (`vacuum`, `vacuum_freeze`, `VacuumStats`, `transfer_funds`)**:
   - `active_horizon()` tính `min(active_xmins)` (hoặc `next_tx_id`); `vacuum()` dọn các phiên bản do giao dịch hủy tạo ra hoặc đã bị xóa bởi `Committed < horizon`, đồng thời gỡ bỏ dấu xóa vô hiệu của giao dịch hủy.
   - `vacuum_freeze()` đóng băng phiên bản sống cũ dưới `horizon` sang `FROZEN_TX_ID` (`0`) trước khi cắt tỉa bảng `statuses` và siêu dữ liệu `SsiTracker`, bảo đảm dữ liệu trường tồn không bao giờ biến mất.
   - `transfer_funds` minh họa đủ bốn trụ cột **ACID** trong một hàm thực tế: kiểm tra số tiền dương, đọc bằng `read_tracked`, kiểm tra đủ số dư (`Consistency`), dùng phép toán `checked_sub` / `checked_add`, tự động `abort` khi vi phạm bất biến hoặc đụng độ ghi (`Atomicity`), và trả về `CommitReceipt` sau `try_commit` (`Isolation` + `Durability`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Dưới đây là `5` lỗi biên dịch Rust 2024 phổ biến nhất khi tự phát triển hoặc sử dụng động cơ giao dịch `MvccStore`:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0382** | ``borrow of moved value: `tx` `` | Gọi `store.commit(tx)` hoặc `store.abort(tx)` (đã di chuyển mất quyền sở hữu `Transaction`) rồi lại truyền `&tx` vào `store.read(&tx, ...)`. | Không dùng `tx` sau `commit`/`abort` — đó là hàng rào chủ đích của Rust; hãy gọi `store.begin()` mở giao dịch mới. |
| **E0502** | ``cannot borrow `*store` as mutable because it is also borrowed as immutable`` | Giữ kết quả `Option<&str>` từ `store.read(&tx, ...)` (đang mượn bất biến `&store`) xuyên qua lệnh `store.write(&tx, ...)` (cần `&mut store`). | Chuyển thành chuỗi sở hữu cục bộ `.map(str::to_owned)` hoặc đọc/in xong xuôi trước khi ghi để NLL kết thúc phạm vi mượn đọc. |
| **E0499** | ``cannot borrow `*store` as mutable more than once at a time`` | Giữ lát cắt `&str` trả về từ `store.read_tracked(&tx, "a")` (hàm nhận `&mut self` để ghi nhận `SIREAD`) xuyên qua lời gọi `read_tracked` hoặc `write` tiếp theo. | Sao chép `.map(str::to_owned)` ngay khi gọi `read_tracked`, hoặc tách lời gọi thành từng bước riêng lẻ để giải phóng `&mut store`. |
| **E0594** | ``cannot assign to `v.deleted_by_tx`, which is behind a `&` reference`` | Cố gán `v.deleted_by_tx = Some(...)` hoặc đóng băng `v.created_by_tx = FROZEN_TX_ID` trong vòng lặp duyệt bằng `.iter()` bất biến. | Đổi bộ lặp từ `versions.iter()` sang `versions.iter_mut()`. |
| **E0507** | ``cannot move out of `*tx` which is behind a shared reference`` | Cố gọi `store.commit(*tx)` từ một tham chiếu `&Transaction` khi `Transaction` không cài `Copy` hay `Clone`. | Truyền trực tiếp `Transaction` theo giá trị vào hàm sẽ thực hiện `commit`/`abort`, không mượn `&Transaction` tại bước kết thúc. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Cho 5 Lỗi Kinh điển trên `MvccStore`

```rust,ignore
// ❌ ĐOẠN MÃ MINH HỌA CÁC LỖI BIÊN DỊCH TRONG MVCC (dùng `rust,ignore` để không gãy CI):
pub fn demo_e0382(store: &mut MvccStore, tx: Transaction) {
    store.commit(tx);
    let _ = store.read(&tx, "account:A"); // E0382: `tx` đã bị move vào commit!
}

pub fn demo_e0502(store: &mut MvccStore, tx: &Transaction) {
    let bal = store.read(tx, "account:A");
    store.write(tx, "account:A", "200");   // E0502: `bal` đang mượn `&store`!
    println!("{:?}", bal);
}

pub fn demo_e0499(store: &mut MvccStore, tx: &Transaction) {
    let a = store.read_tracked(tx, "doc:alice");
    let b = store.read_tracked(tx, "doc:bob"); // E0499: `a` vẫn giữ `&mut store`!
    println!("{:?} {:?}", a, b);
}

pub fn demo_e0594(versions: &Vec<VersionedRecord>) {
    for v in versions.iter() {
        v.deleted_by_tx = Some(9); // E0594: `v` là tham chiếu bất biến `&`!
    }
}

pub fn demo_e0507(store: &mut MvccStore, tx: &Transaction) {
    store.commit(*tx); // E0507: không thể move `Transaction` qua `&Transaction`!
}
```

Đầu ra chẩn đoán nguyên bản thu được từ `rustc --edition 2024`:

```text
error[E0382]: borrow of moved value: `tx`
  --> /tmp/ch35_diag.rs:31:24
   |
29 | pub fn demo_e0382(store: &mut MvccStore, tx: Transaction) {
   |                                          -- move occurs because `tx` has type `Transaction`, which does not implement the `Copy` trait
30 |     store.commit(tx);
   |                  -- value moved here
31 |     let _ = store.read(&tx, "account:A");
   |                        ^^^ value borrowed here after move
   |
note: consider changing this parameter type in method `commit` to borrow instead if owning the value isn't necessary
  --> /tmp/ch35_diag.rs:26:35
   |
26 |     pub fn commit(&mut self, _tx: Transaction) {}
   |            ------ in this method  ^^^^^^^^^^^ this parameter takes ownership of the value
note: if `Transaction` implemented `Clone`, you could clone the value
  --> /tmp/ch35_diag.rs:3:1
   |
 3 | pub struct Transaction {
   | ^^^^^^^^^^^^^^^^^^^^^^ consider implementing `Clone` for this type
...
30 |     store.commit(tx);
   |                  -- you could clone this value

error[E0502]: cannot borrow `*store` as mutable because it is also borrowed as immutable
  --> /tmp/ch35_diag.rs:36:5
   |
35 |     let bal = store.read(tx, "account:A");
   |               ----- immutable borrow occurs here
36 |     store.write(tx, "account:A", "200");
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
37 |     println!("{:?}", bal);
   |                      --- immutable borrow later used here

error[E0499]: cannot borrow `*store` as mutable more than once at a time
  --> /tmp/ch35_diag.rs:42:13
   |
41 |     let a = store.read_tracked(tx, "doc:alice");
   |             ----- first mutable borrow occurs here
42 |     let b = store.read_tracked(tx, "doc:bob");
   |             ^^^^^ second mutable borrow occurs here
43 |     println!("{:?} {:?}", a, b);
   |                           - first borrow later used here

error[E0594]: cannot assign to `v.deleted_by_tx`, which is behind a `&` reference
  --> /tmp/ch35_diag.rs:48:9
   |
47 |     for v in versions.iter() {
   |              --------------- this iterator yields `&` references
48 |         v.deleted_by_tx = Some(9);
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^ `v` is a `&` reference, so it cannot be written to
   |
help: use mutable method
   |
47 |     for v in versions.iter_mut() {
   |                           ++++

error[E0507]: cannot move out of `*tx` which is behind a shared reference
  --> /tmp/ch35_diag.rs:53:18
   |
53 |     store.commit(*tx);
   |                  ^^^ move occurs because `*tx` has type `Transaction`, which does not implement the `Copy` trait
   |
note: if `Transaction` implemented `Clone`, you could clone the value
  --> /tmp/ch35_diag.rs:3:1
   |
 3 | pub struct Transaction {
   | ^^^^^^^^^^^^^^^^^^^^^^ consider implementing `Clone` for this type
...
53 |     store.commit(*tx);
   |                  --- you could clone this value
```

Hãy chú ý thông báo `note` ở `E0382` và `E0507`: trình biên dịch gợi ý *"if `Transaction` implemented `Clone`, you could clone the value"*. Đây là tình huống kinh điển nơi lời khuyên máy móc của trình biên dịch lại **trái với bất biến kiến trúc**: trong giao thức giao dịch, việc tuyệt đối không cài đặt `Clone` cho `Transaction` chính là chủ ý thiết kế để ngăn chặn việc sử dụng lại hoặc xác nhận kép một giao dịch đã đóng!

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Hợp đồng ACID & Phục hồi WAL**: *Atomicity* và *Durability* dựa vào ghi nhật ký `WAL` kèm tổng kiểm tra và `fsync` trước khi xác nhận; khi sập nguồn, hệ thống cắt bỏ an toàn phần đuôi bị rách, **REDO** các giao dịch có bản ghi `Commit` và **UNDO** các giao dịch dang dở, trong khi *Consistency* đòi hỏi kiểm chứng bất biến nghiệp vụ liên bản ghi trước lúc đóng giao dịch.
2. **Phổ Cô lập & Quy tắc Khả kiến MVCC**: Đọc một phiên bản chỉ hợp lệ khi người tạo được giao dịch hiện tại nhìn thấy và người xóa (nếu có) thì không; tập `snapshot.active` cùng bảng `statuses` ngăn cả *Dirty Read* lẫn *Snapshot Drift*, còn `ReadCommitted` dùng ảnh chụp từng câu lệnh thay cho ảnh chụp toàn giao dịch.
3. **Chống Mất cập nhật & Dị thường Lệch ghi SSI**: Chiến lược *First-Updater-Wins* chặn ghi đè lên thay đổi vô hình trên cùng khóa (`WriteConflict`); đối với *Write Skew* trên các khóa rời nhau hoặc phạm vi quét tiền tố, *SSI* theo dõi cạnh `rw`-antidependency (`SIREAD`) và từ chối commit khi phát hiện nút trụ `in_conflict` + `out_conflict` (`SerializationFailure`).
4. **Dọn rác `VACUUM` & Đóng băng `FROZEN_TX_ID`**: Đường chân trời `horizon = min(active_xmins)` quyết định phiên bản chết có thể thu gom; một giao dịch đọc treo dài hạn sẽ kẹt toàn bộ bộ dọn rác, và mọi phiên bản sống cũ hơn `horizon` bắt buộc phải được đóng băng về `FROZEN_TX_ID (0)` trước khi cắt tỉa bảng trạng thái.
5. **An toàn Tĩnh nhờ Kiểu Tuyến tính & Borrow Checker**: Tiêu thụ `Transaction` theo giá trị chặn đứng sử dụng sau commit (`E0382` / `E0507`), còn quy tắc mượn ngăn con trỏ lơ lửng khi `Vec<VersionedRecord>` tái cấp phát bộ nhớ (`E0502` / `E0499`).

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Hoàn tác Vật lý Tức thì `MvccStore::rollback`)**:
   Phương thức `abort` của `MvccStore` chỉ đánh dấu giao dịch là `Aborted` theo kiểu PostgreSQL, giữ lại phiên bản chết chờ `vacuum`. Hãy cài đặt thêm phương thức `pub fn rollback(&mut self, tx: Transaction) -> usize` trực tiếp hoàn tác ngay trong bộ nhớ: chuyển giao dịch sang trạng thái `Aborted` thông qua `self.abort(tx)`, xóa sạch mọi phiên bản có `created_by_tx == tx_id`, khôi phục mọi phiên bản cũ có `deleted_by_tx == Some(tx_id)` về `None`, xóa bỏ các khóa có chuỗi phiên bản rỗng, và trả về số phiên bản vừa xóa. Viết `#[test]` kiểm chứng hoàn tác cả thao tác `write` lẫn `delete` mà không làm hỏng dữ liệu của giao dịch khác.
2. **Bài tập 2 (Trung bình — Bộ Thực thi Thử lại Lạc quan `execute_with_retry`)**:
   Xây dựng hàm tổng quát `pub fn execute_with_retry<T, F>(store: &mut MvccStore, isolation: IsolationLevel, max_attempts: usize, mut action: F) -> Result<(T, CommitReceipt), MvccError>` (với `F: FnMut(&mut MvccStore, &Transaction) -> Result<T, MvccError>`):
   - Mỗi lượt mở một giao dịch mới với `isolation`, gọi `action(store, &tx)`.
   - Nếu `action` trả về lỗi `WriteConflict` hoặc `SerializationFailure`, hoặc nếu `try_commit(tx)` trả về `SerializationFailure`, hàm gọi `abort` (nếu giao dịch chưa đóng) và thử lại với ảnh chụp mới (tối đa `max_attempts` lượt; trả lỗi cuối cùng nếu hết lượt hoặc `InvalidTransactionState` khi `max_attempts == 0`).
   - Nếu `action` gặp `InvariantViolation` hoặc `WalCorruption`, phải hủy giao dịch và trả về lỗi **ngay lập tức** không thử lại. Viết `#[test]` kiểm chứng cả ba tình huống: thử lại thành công sau xung đột, cạn số lượt thử, và thoát sớm khi gặp `InvariantViolation`.
3. **Bài tập 3 (Nâng cao — Điểm lưu Cục bộ `Savepoint` lồng nhau trong Giao dịch MVCC)**:
   Mở rộng `MvccStore` hỗ trợ SQL `SAVEPOINT` và `ROLLBACK TO SAVEPOINT`:
   - Định nghĩa cấu trúc `pub struct TxSavepoint { tx_id: TxId, saved_chains: BTreeMap<String, Option<Vec<VersionedRecord>>> }` lưu lại bản sao chuỗi phiên bản ban đầu của mỗi khóa *trước lần biến đổi đầu tiên* kể từ sau điểm lưu.
   - Viết các phương thức `store.begin_savepoint(&tx) -> TxSavepoint`, `store.sp_write(&tx, &mut sp, key, value) -> Result<(), MvccError>`, `store.sp_delete(&tx, &mut sp, key) -> Result<bool, MvccError>`, và `store.rollback_to_savepoint(&tx, sp) -> Result<usize, MvccError>` (khôi phục đúng các khóa đã chạm về trạng thái lúc lập điểm lưu, trả về số khóa vừa hoàn tác; nếu truyền sai `tx_id` trả `Err(MvccError::InvalidTransactionState)`).
   - Viết `#[test]` kiểm chứng: (a) giữ nguyên thay đổi trước `savepoint`, hoàn tác thay đổi sau `savepoint`, (b) hai `savepoint` lồng nhau (hoàn tác điểm trong giữ điểm ngoài), và (c) sau khi hoàn tác một khóa chưa từng sửa trước `savepoint`, giao dịch khác có thể ghi khóa đó bình thường không bị kẹt `WriteConflict`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Lấy `let tx_id = tx.id;` rồi gọi `self.abort(tx);` trước khi duyệt `self.data.values_mut()`. Dùng `versions.retain(|v| v.created_by_tx != tx_id)` để đếm số phần tử bị loại bỏ, sau đó duyệt `versions.iter_mut()` đặt `deleted_by_tx = None` nếu đang bằng `Some(tx_id)`. Cuối cùng gọi `self.data.retain(|_, v| !v.is_empty());`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
impl MvccStore {
    /// Hoàn tác vật lý ngay lập tức mọi thay đổi của `tx` và trả về số phiên bản đã xóa.
    pub fn rollback(&mut self, tx: Transaction) -> usize {
        let tx_id = tx.id;
        self.abort(tx);
        let mut removed = 0;
        for versions in self.data.values_mut() {
            let before = versions.len();
            versions.retain(|v| v.created_by_tx != tx_id);
            removed += before - versions.len();

            for v in versions.iter_mut() {
                if v.deleted_by_tx == Some(tx_id) {
                    v.deleted_by_tx = None;
                }
            }
        }
        self.data.retain(|_, v| !v.is_empty());
        removed
    }
}

#[test]
fn rollback_removes_uncommitted_versions_and_restores_deleted_records() {
    let mut store = MvccStore::new();
    let t1 = store.begin();
    store.write(&t1, "a", "original").unwrap();
    store.write(&t1, "b", "keep_me").unwrap();
    store.commit(t1);

    let t2 = store.begin();
    let t2_id = t2.id;
    store.write(&t2, "a", "overwritten_by_t2").unwrap();
    store.write(&t2, "temp", "ephemeral").unwrap();
    assert!(store.delete(&t2, "b").unwrap());
    assert_eq!(store.read(&t2, "b"), None);

    let removed = store.rollback(t2);
    assert_eq!(removed, 2);

    let t3 = store.begin();
    assert_eq!(store.read(&t3, "a"), Some("original"));
    assert_eq!(store.read(&t3, "b"), Some("keep_me"));
    assert_eq!(store.read(&t3, "temp"), None);
    assert!(store.inspect_versions("temp").is_empty());
    assert!(
        store
            .inspect_versions("a")
            .iter()
            .all(|v| v.created_by_tx != t2_id && v.deleted_by_tx != Some(t2_id))
    );
    // Giao dịch mới có thể ghi lại "b" bình thường mà không bị dấu xóa cũ chặn
    store.write(&t3, "b", "updated_by_t3").unwrap();
    store.commit(t3);
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Nếu `max_attempts == 0`, trả ngay `Err(MvccError::InvalidTransactionState { tx_id: 0, reason: "max_attempts phải >= 1" })`. Trong vòng lặp `for attempt in 0..max_attempts`, nhớ dùng `matches!(err, MvccError::WriteConflict { .. } | MvccError::SerializationFailure { .. })` để phân biệt lỗi có thể thử lại với lỗi nghiệp vụ cần dừng ngay; lưu biến `last_err` để trả về khi chạy hết `max_attempts`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
/// Thực thi một khối giao dịch với chiến lược thử lại lạc quan khi gặp tranh chấp đồng thời.
pub fn execute_with_retry<T, F>(
    store: &mut MvccStore,
    isolation: IsolationLevel,
    max_attempts: usize,
    mut action: F,
) -> Result<(T, CommitReceipt), MvccError>
where
    F: FnMut(&mut MvccStore, &Transaction) -> Result<T, MvccError>,
{
    if max_attempts == 0 {
        return Err(MvccError::InvalidTransactionState {
            tx_id: 0,
            reason: "max_attempts phải lớn hơn 0",
        });
    }

    let mut last_err = None;
    for _ in 0..max_attempts {
        let tx = store.begin_with(isolation);
        match action(store, &tx) {
            Ok(output) => match store.try_commit(tx) {
                Ok(receipt) => return Ok((output, receipt)),
                Err(err @ MvccError::SerializationFailure { .. }) => {
                    last_err = Some(err);
                }
                Err(other_err) => return Err(other_err),
            },
            Err(err) => {
                store.abort(tx);
                let retryable = matches!(
                    err,
                    MvccError::WriteConflict { .. } | MvccError::SerializationFailure { .. }
                );
                if !retryable {
                    return Err(err);
                }
                last_err = Some(err);
            }
        }
    }

    Err(last_err.expect("max_attempts >= 1 nên luôn có lỗi cuối cùng"))
}

#[test]
fn execute_with_retry_recovers_from_conflict_and_stops_on_invariant_error() {
    let mut store = MvccStore::new();
    let seed = store.begin();
    store.write(&seed, "counter", "10").unwrap();
    store.commit(seed);

    // Tạo giao dịch đầu tiên gây xung đột ở lần thử 1 rồi tự commit ngay trước lần thử 2.
    let mut competitor = Some(store.begin());
    let mut attempts_seen = 0usize;

    let (final_val, receipt) =
        execute_with_retry(&mut store, IsolationLevel::Snapshot, 3, |s, tx| {
            attempts_seen += 1;
            let cur: i64 = s.read(tx, "counter").unwrap().parse().unwrap();
            if let Some(comp) = competitor.take() {
                s.write(&comp, "counter", &(cur + 5).to_string())?;
                s.commit(comp);
            }
            let next = cur + 1;
            s.write(tx, "counter", &next.to_string())?;
            Ok(next)
        })
        .unwrap();

    assert_eq!(attempts_seen, 2);
    assert_eq!(final_val, 16);
    assert!(receipt.commit_lsn > 0);

    // Lỗi nghiệp vụ InvariantViolation phải dừng ngay ở lần thử đầu tiên!
    let mut invariant_calls = 0usize;
    let err = execute_with_retry(&mut store, IsolationLevel::Snapshot, 5, |_, _| {
        invariant_calls += 1;
        Err::<(), _>(MvccError::InvariantViolation {
            detail: "số dư âm".to_string(),
        })
    })
    .unwrap_err();
    assert!(matches!(err, MvccError::InvariantViolation { .. }));
    assert_eq!(invariant_calls, 1);
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `sp_write` và `sp_delete`, kiểm tra `self.ensure_active(tx)?` và `self.check_write_conflict(tx, key)?` **trước** khi chèn vào `sp.saved_chains`, và dùng `sp.saved_chains.entry(key.to_string()).or_insert_with(|| self.data.get(key).cloned())` để chỉ lưu trạng thái gốc đúng tại lần sửa đầu tiên sau savepoint (kể cả khi sửa cùng một khóa nhiều lần sau đó). Trong `rollback_to_savepoint`, kiểm tra `sp.tx_id == tx.id`, rồi lặp qua `sp.saved_chains` để khôi phục `Some(chain)` hoặc `remove(&key)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::collections::BTreeMap;

/// Điểm lưu cục bộ (SQL SAVEPOINT) giữ trạng thái chuỗi phiên bản trước các sửa đổi của `tx`.
#[derive(Clone, Debug)]
pub struct TxSavepoint {
    tx_id: TxId,
    saved_chains: BTreeMap<String, Option<Vec<VersionedRecord>>>,
}

impl MvccStore {
    /// Tạo một điểm lưu cục bộ cho giao dịch `tx`.
    pub fn begin_savepoint(&self, tx: &Transaction) -> Result<TxSavepoint, MvccError> {
        self.ensure_active(tx)?;
        Ok(TxSavepoint {
            tx_id: tx.id,
            saved_chains: BTreeMap::new(),
        })
    }

    fn verify_savepoint(&self, tx: &Transaction, sp: &TxSavepoint) -> Result<(), MvccError> {
        self.ensure_active(tx)?;
        if sp.tx_id != tx.id {
            return Err(MvccError::InvalidTransactionState {
                tx_id: tx.id,
                reason: "savepoint không thuộc về giao dịch hiện tại",
            });
        }
        Ok(())
    }

    /// Ghi khóa kèm sao lưu trạng thái trước đó vào điểm lưu `sp`.
    pub fn sp_write(
        &mut self,
        tx: &Transaction,
        sp: &mut TxSavepoint,
        key: &str,
        value: &str,
    ) -> Result<(), MvccError> {
        self.verify_savepoint(tx, sp)?;
        self.check_write_conflict(tx, key)?;
        if !sp.saved_chains.contains_key(key) {
            sp.saved_chains
                .insert(key.to_string(), self.data.get(key).cloned());
        }
        self.write(tx, key, value)
    }

    /// Xóa khóa kèm sao lưu trạng thái trước đó vào điểm lưu `sp`.
    pub fn sp_delete(
        &mut self,
        tx: &Transaction,
        sp: &mut TxSavepoint,
        key: &str,
    ) -> Result<bool, MvccError> {
        self.verify_savepoint(tx, sp)?;
        self.check_write_conflict(tx, key)?;
        if !sp.saved_chains.contains_key(key) {
            sp.saved_chains
                .insert(key.to_string(), self.data.get(key).cloned());
        }
        self.delete(tx, key)
    }

    /// Hoàn tác mọi thay đổi đã ghi nhận qua `sp` về đúng trạng thái lúc lập điểm lưu.
    pub fn rollback_to_savepoint(
        &mut self,
        tx: &Transaction,
        sp: TxSavepoint,
    ) -> Result<usize, MvccError> {
        self.verify_savepoint(tx, &sp)?;
        let count = sp.saved_chains.len();
        for (key, prior) in sp.saved_chains {
            match prior {
                Some(chain) => {
                    self.data.insert(key, chain);
                }
                None => {
                    self.data.remove(&key);
                }
            }
        }
        Ok(count)
    }
}

#[test]
fn nested_savepoints_rollback_selectively_and_release_write_ownership() {
    let mut store = MvccStore::new();
    let seed = store.begin();
    store.write(&seed, "step1", "committed").unwrap();
    store.commit(seed);

    let tx = store.begin();
    let mut sp_outer = store.begin_savepoint(&tx).unwrap();
    store.sp_write(&tx, &mut sp_outer, "step1", "v1").unwrap();

    let mut sp_inner = store.begin_savepoint(&tx).unwrap();
    store.sp_write(&tx, &mut sp_inner, "step1", "v2_bad").unwrap();
    store.sp_write(&tx, &mut sp_inner, "temp_key", "noise").unwrap();
    assert!(store.sp_delete(&tx, &mut sp_inner, "step1").unwrap());

    // Hoàn tác điểm lưu bên trong -> giữ nguyên "step1" = "v1", xóa sạch "temp_key"
    assert_eq!(store.rollback_to_savepoint(&tx, sp_inner).unwrap(), 2);
    assert_eq!(store.read(&tx, "step1"), Some("v1"));
    assert_eq!(store.read(&tx, "temp_key"), None);

    // Hoàn tác luôn điểm lưu bên ngoài -> "step1" trở về "committed" và không còn dấu khóa của `tx`
    assert_eq!(store.rollback_to_savepoint(&tx, sp_outer).unwrap(), 1);
    assert_eq!(store.read(&tx, "step1"), Some("committed"));
    store.commit(tx);

    // Giao dịch khác có thể ghi "step1" và "temp_key" bình thường
    let other = store.begin();
    store.write(&other, "step1", "by_other").unwrap();
    store.write(&other, "temp_key", "fresh").unwrap();
    store.commit(other);
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Andy Pavlo — *CMU 15-445/645: Database Systems* (Carnegie Mellon University): Slotted-Page, Buffer Pool, B+ Tree, WAL & MVCC.
2. Martin Kleppmann — *Designing Data-Intensive Applications (DDIA)* (O'Reilly, 2017): Ch. 3 (Storage & Retrieval) & Ch. 7 (Transactions & MVCC).
3. Patrick O'Neil et al. — *The Log-Structured Merge-Tree (LSM-Tree)* (Acta Informatica, 1996) & Justin Sheehy, David Smith — *Bitcask: A Log-Structured Hash Table* (Basho, 2010).
