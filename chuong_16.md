# Chương 16: Bộ lặp lười biếng & Toàn bộ đường ống dữ liệu: map, filter_map, fold, collect (Iterators & the Complete Data Pipeline Toolkit)

## Giới thiệu & Mục tiêu học tập

Trong kỹ nghệ phần mềm quy mô lớn, hai thảm họa vận hành đối lập nhau liên tục lặp đi lặp lại mỗi khi chương trình xử lý hàng triệu bản ghi dữ liệu. Ở thái cực thứ nhất — rất phổ biến trong các dịch vụ viết bằng Python, JavaScript hay Java — lập trình viên nạp toàn bộ kết quả truy vấn hoặc xâu chuỗi nhiều phép biến đổi mảng háo hức (*eager*), khiến hệ thống cấp phát hàng loạt danh sách trung gian khổng lồ trên Heap. Trên môi trường thử nghiệm với vài nghìn dòng dữ liệu, mọi bài kiểm thử đều xanh mướt; nhưng khi gặp tệp nhật ký hàng triệu bản ghi lúc cao điểm sản xuất, bộ thu gom rác rơi vào vòng xoáy CPU `100%` và nhân hệ điều hành lập tức phát tín hiệu `SIGKILL` (mã thoát `137` — *Out-Of-Memory Kill*) đánh sập toàn bộ dịch vụ.

Ở thái cực thứ hai trong lập trình hệ thống C/C++, nỗi ám ảnh hiệu năng đẩy lập trình viên tới vòng lặp chỉ số thủ công (`for (size_t i = 0; i <= n; ++i)`), nơi chỉ một sai lệch `off-by-one` cũng mở toang lỗ hổng đọc ngoài biên dẫn tới lỗi phân đoạn (`SIGSEGV`) hoặc rò rỉ bộ nhớ im lặng. Ngay cả khi chuyển sang vòng lặp chỉ số an toàn của Rust (`for i in 0..slice.len()`), mỗi lần đánh chỉ số `slice[i]` đều buộc trình biên dịch chèn một nhánh kiểm tra biên; nếu biểu thức chỉ số đủ phức tạp để bộ phân tích vòng lặp LLVM không thể chứng minh an toàn, nhánh kiểm tra biên đó sẽ chặn đứng khả năng tự động vector hóa *SIMD* trên phần cứng CPU hiện đại. Kết hợp nền tảng bộ nhớ ở [Chương 05](./chuong_05.md), quyền sở hữu và vay mượn ở [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md), kiểu `Option`/`Result` ở [Chương 10](./chuong_10.md) và [Chương 11](./chuong_11.md), giao ước `Trait` ở [Chương 12](./chuong_12.md), tư duy hàm thuần túy ở [Chương 13](./chuong_13.md) và ba giao ước bắt giữ môi trường `Fn`/`FnMut`/`FnOnce` ở [Chương 15](./chuong_15.md), chương này trang bị cho bạn **hệ thống Bộ lặp lười biếng (`Iterator`)** của **Rust 2024** — nền tảng mở đường trực tiếp cho hàm bậc cao ở [Chương 17](./chuong_17.md), đại số `Monoid` ở [Chương 18](./chuong_18.md) và `Functor`/`Traversable` ở [Chương 19](./chuong_19.md). Tra cứu thuật ngữ chuẩn hóa Việt–Anh tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Giải phẫu giao ước `Iterator`, kiểu liên kết `Item` và cơ chế đánh giá lười biếng theo mô hình kéo.
- Phân biệt bố cục bộ nhớ cùng quyền sở hữu của `.iter()`, `.iter_mut()` và `.into_iter()`.
- Giải thích cách đơn hình hóa, triệt tiêu kiểm tra biên và vector hóa SIMD tạo hiệu năng không chi phí.
- Vận dụng trọn bộ bộ điều hợp (`filter_map`, `flat_map`, `scan`, `peekable`) và hàm tiêu thụ (`fold`, `try_fold`, `collect`).
- Phân biệt tính kết hợp với tính giao hoán qua `fold` và `rfold` trước khi song song hóa bằng `rayon`.
- Tự cài đặt `Iterator`, `DoubleEndedIterator`, `IntoIterator`, `FromIterator` và `Extend` cho kiểu dữ liệu riêng.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy tưởng tượng bạn bước vào một **nhà máy chế biến thực phẩm thông minh tự động hóa hoàn toàn**, nơi nguyên liệu di chuyển trên băng chuyền theo nguyên tắc *"chỉ sản xuất khi đầu ra thực sự kéo hàng"*:

```text
┌───────────────────────────────────────────────────────────────────────────────────┐
│           HÌNH TƯỢNG ĐỜI SỐNG: BĂNG CHUYỀN KÉO LƯỜI BIẾNG (PULL PIPELINE)         │
├───────────────────────────────────────────────────────────────────────────────────┤
│                                                                                   │
│  [Kho nguyên liệu] ──► [Cọ phết bơ] ──► [Rây lọc & tách nhân] ──► [Thùng đích]    │
│     (.iter())            (.map())           (.filter_map())        (.collect())   │
│                                                                                   │
│  TRẠNG THÁI 1 — MỚI LẮP DÂY CHUYỀN (CHƯA GỌI CONSUMER):                           │
│    • Bạn gắn nối tiếp 10 cỗ máy adapter lên khung băng chuyền.                    │
│    • Cả nhà máy ĐỨNG IM hoàn toàn: 0 watt điện, 0 bánh rơi, 0 thùng đệm phụ!      │
│                                                                                   │
│  TRẠNG THÁI 2 — ĐẶT THÙNG Ở CUỐI CHUYỀN VÀ KÉO TỪNG MÓN (CONSUMER KÍCH HOẠT):     │
│    • Thùng `.collect()` hoặc `.take(3)` gọi `next()` kéo 1 phần tử từ cuối về.    │
│    • Đủ 3 chiếc bánh đạt chuẩn -> NGẮT CẦU DAO NGAY! Chiếc thứ 4 nằm yên ở kho.   │
│    • Nếu nấu cô đặc thành 1 thỏi duy nhất (`.fold()`) hoặc nếm từng thìa trên     │
│      dây chuyền (`.scan()`), toàn bộ đi qua ĐÚNG 1 lượt không cần kho trung gian. │
└───────────────────────────────────────────────────────────────────────────────────┘
```

- **Băng chuyền ngủ đông (Đánh giá lười biếng — *Lazy Evaluation*)**: Khi bạn viết chuỗi `data.iter().map(...).filter(...)`, Rust chưa hề chạm vào một phần tử nào trong `data`, cũng chẳng cấp phát bất kỳ danh sách trung gian nào trên Heap. Bạn mới chỉ đang **lắp ghép bản thiết kế dây chuyền** (một cấu trúc trạng thái lồng nhau trên Stack). Nếu không có hàm tiêu thụ (*consumer*) đặt thùng ở đầu ra, toàn bộ dây chuyền không tiêu tốn một xung nhịp CPU nào — và trình biên dịch `rustc` thậm chí sẽ cảnh báo bạn nếu vô tình bỏ quên dây chuyền chưa bật nguồn.
- **Lệnh kéo từ đầu ra (*Pull-Based*) & Ngắt cầu dao sớm (*Short-Circuiting*)**: Khác với dây chuyền đẩy háo hức (*push/eager*) luôn nghiền nát cả `1.000.000` nguyên liệu thành mảng tạm rồi mới vứt bỏ `999.997` phần tử thừa khi bạn chỉ cần `3` mẫu đầu tiên, dây chuyền của Rust hoạt động theo chiều **kéo ngược từ cuối về đầu**. Chỉ khi `take(3)` hoặc `find(...)` hét lên *"cho tôi thêm một cái!"*, bộ lọc phía trước mới kéo một phần tử từ nguồn, biến đổi tức thì ngay trong thanh ghi CPU rồi trao thẳng cho đích đến. Hễ đủ `3` chiếc hoặc tìm thấy chiếc đầu tiên khớp điều kiện, toàn bộ đường ống ngừng kéo ngay lập tức.
- **Sàng lọc kiêm sơ chế (`filter_map`), Nồi cô đặc (`fold`) & Vạch chia đóng gói (`collect`)**: Trong thực tế, nguyên liệu đầu vào luôn lẫn hàng hỏng (chuỗi rác, cảm biến đứt dây). Thay vì đặt hai máy riêng biệt (một máy kiểm tra xem có tách vỏ được không, rồi lại tách vỏ lần nữa), trạm `filter_map` vừa thử bóc tách vừa gạt bỏ đồ hỏng chỉ trong một thao tác. Ở cuối chuyền, bạn có hai lựa chọn chiến lược: hoặc bỏ toàn bộ dòng đạt chuẩn vào một nồi cô đặc duy nhất qua `.fold()` (hoặc dừng khẩn cấp khi gặp nguyên liệu nhiễm độc bằng `.try_fold()`), hoặc đóng gói vào đúng loại thùng bạn cần qua `.collect()` — từ danh sách `Vec`, tập duy nhất `HashSet`, bảng tra cứu `HashMap` cho tới biên bản toàn cục `Result<Vec<_>, _>`.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Giải phẫu Trait `Iterator`, Kiểu Liên kết `Item`, Cơ chế Kéo & `FusedIterator`

Mọi bộ lặp trong toàn bộ hệ sinh thái Rust — dù duyệt mảng, đọc từng dòng tệp, giải mã gói tin mạng hay sinh vô hạn dãy Fibonacci — đều xoay quanh một giao ước duy nhất nằm trong thư viện lõi `core::iter::Iterator`:

```rust
pub trait Iterator {
    type Item;

    fn next(&mut self) -> Option<Self::Item>;

    // Hơn 70 phương thức mặc định (map, filter, fold, collect, zip...)
    // đều được cài đặt sẵn chỉ dựa trên duy nhất phương thức `next()`!
}
```

Có bốn chi tiết thiết kế bên dưới định nghĩa ngắn gọn này mà người lập trình hệ thống phải nắm thật chắc:

1. **Vì sao dùng Kiểu Liên kết `type Item` thay vì `trait Iterator<Item>`?** Như bạn đã phân tích ở [Chương 12](./chuong_12.md), mỗi nguồn lặp cụ thể tại một chế độ duyệt chỉ sinh ra **duy nhất một kiểu phần tử** (quan hệ `1–1`): `slice::Iter<'a, SensorRecord>` luôn trả về `&'a SensorRecord`, còn `vec::IntoIter<SensorRecord>` luôn trả về `SensorRecord`. Nếu thiết kế thành `Iterator<Item>`, một kiểu dữ liệu có thể cài `Iterator` nhiều lần cho nhiều kiểu phần tử khác nhau, khiến mọi hàm gọi `iter.next()` hoặc `.collect()` mơ hồ không suy luận được kiểu mà phải ép lập trình viên ghi rõ tham số kiểu ở mọi nơi. Kiểu liên kết `type Item` khóa chặt một bộ lặp với đúng một kiểu phần tử đầu ra, cho phép `rustc` suy luận trơn tru cả một chuỗi mười hai adapter nối tiếp nhau mà hầu như không cần chú thích kiểu trung gian.
2. **Vì sao `next(&mut self)` nhận tham chiếu khả biến `&mut self` ngay cả khi chỉ đọc dữ liệu?** Đây là điểm hay gây ngỡ ngàng cho người mới: tại sao khi duyệt đọc bất biến một `Vec<i32>` bằng `let mut it = list.iter();`, biến `list` không cần `mut` nhưng biến `it` lại **bắt buộc phải `mut`** (nếu gọi `.next()` trực tiếp)? Câu trả lời nằm ở sự tách biệt rạch ròi giữa **dữ liệu nguồn** và **con trỏ vị trí hiện tại của bộ lặp**. Bản thân bộ lặp `Iter<'a, i32>` không hề sửa nội dung các phần tử bên trong `list`; thứ thay đổi sau mỗi lần gọi `next()` là **trạng thái con trỏ nội bộ bên trong chính struct bộ lặp** (dịch con trỏ đầu `ptr` lên `1` phần tử). Khi bạn dùng vòng lặp `for x in &list`, trình biên dịch Rust ngầm khai báo biến bộ lặp ẩn có từ khóa `mut` giúp bạn nên bạn không nhìn thấy bước này.
3. **Thuộc tính `#[must_use]` bảo vệ khỏi đường ống ngủ quên**: Toàn bộ các bộ điều hợp trả về từ `Iterator` (như `Map`, `Filter`, `Take`, `Chain`) đều được thư viện chuẩn gắn `#[must_use = "iterators are lazy and do nothing unless consumed"]`. Nếu bạn vô tình viết `records.iter().map(|r| process(r));` và quên gọi consumer ở cuối (rất hay gặp với người quen dùng `.map()` trong JavaScript để thực thi tác dụng phụ), `rustc` lập tức phát cảnh báo ngay tại lúc biên dịch vì biểu thức `Map` sinh ra chưa từng được kích hoạt `next()` lấy dù chỉ một phần tử.
4. **Hợp đồng `size_hint()`, `ExactSizeIterator` & `FusedIterator`**:
   - **Ước lượng kích thước (`size_hint`)**: Ngoài `next()`, `Iterator` cung cấp phương thức mặc định `fn size_hint(&self) -> (usize, Option<usize>)` trả về cặp `(cận_dưới, Option<cận_trên>)`. Khi bạn viết `(0..10_000).map(|x| x * 2).collect::<Vec<_>>()`, vì cả dải `0..10_000` lẫn bộ điều hợp `Map` đều biết chính xác độ dài còn lại `(10_000, Some(10_000))`, phương thức `Vec::from_iter` chỉ gọi trình cấp phát Heap **đúng một lần duy nhất** với `Vec::with_capacity(10_000)`, triệt tiêu hoàn toàn chu trình nhân đôi dung lượng `O(log N)` lần sao chép lại vùng nhớ! Ngược lại, ngay khi chuỗi của bạn đi qua `.filter(...)`, bộ lọc không thể biết trước có bao nhiêu phần tử vượt qua điều kiện nên `Filter::size_hint()` buộc phải hạ cận dưới về `0` (`(0, Some(upper))`) — lúc đó `collect` không thể đoán trước dung lượng chính xác nếu không có thêm thông tin.
   - **Bộ lặp hợp nhất (`FusedIterator`)**: Giao ước cơ bản của `Iterator` **không cấm** một bộ lặp tự viết sau khi đã trả về `None` ở lần gọi thứ `k` lại bất ngờ nhả tiếp `Some(...)` ở lần gọi thứ `k + 1` (ví dụ một bộ lặp đọc luồng sự kiện tạm cạn rồi có thêm gói mới, hoặc một bộ cài đặt cẩu thả quên cờ `done`). Các bộ điều hợp chuẩn như `zip` hoặc `chain` cần bảo đảm một khi đầu vào đã cạn thì nó tắt vĩnh viễn. Trait đánh dấu `std::iter::FusedIterator` (không có thêm phương thức nào) là lời cam kết của kiểu dữ liệu rằng **sau lần `None` đầu tiên, mọi lần gọi `next()` về sau mãi mãi trả về `None`**. Nếu bạn dùng một bộ lặp tự viết không cài `FusedIterator` và muốn bảo đảm tính chất này, hãy gọi `.fuse()` để bọc thêm một cờ `bool` chặn đứng mọi lần gọi sau `None`.

---

### 2. Ba Chế độ Duyệt & Bố cục Bộ nhớ Kiểu *Aquascope / Brown*

Từ một tập hợp chuẩn như `Vec<SensorRecord>`, Rust cung cấp ba phương thức khởi tạo bộ lặp tương ứng chính xác với ba quyền truy cập bộ nhớ ở [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md): **mượn đọc (`&T`)**, **mượn sửa (`&mut T`)**, và **đoạt quyền sở hữu (`T`)**. Điểm mấu chốt không nằm ở cú pháp tên hàm, mà ở **cấu trúc con trỏ và ma trận quyền (`R`/`W`/`O`)** thay đổi theo từng chế độ:

```text
BỐ CỤC BỘ NHỚ & QUYỀN TRUY CẬP (AQUASCOPE / BROWN MODEL — HỆ 64-BIT)

Giả sử: `let mut raw: Vec<SensorRecord> = ...;` (mỗi SensorRecord chứa `sensor_id: String` trên Heap)

[A] `.iter()` -> `std::slice::Iter<'a, SensorRecord>` (Kích thước struct Iter = 16 bytes)
    Stack (`raw`: R ✓, W ✗, O ✗ bị đóng băng tạm)      Heap Buffer của `raw`
    ┌──────────────────────────────┐                     ┌─────────────┬─────────────┬─────┐
    │ ptr: NonNull<SensorRecord> ──┼────────────────────►│ Record #0   │ Record #1   │ ... │
    │ end: *const SensorRecord   ──┼─────────────────────┴─────────────┴─────────────┴─────┘
    └──────────────────────────────┘                     (chỉ đọc `&SensorRecord` — KHÔNG move được `sensor_id`!)
    • Khi iterator kết thúc -> quyền W & O trả về cho `raw`; `raw` VẪN CÒN NGUYÊN VẸN!

[B] `.iter_mut()` -> `std::slice::IterMut<'a, SensorRecord>` (Kích thước = 16 bytes)
    Stack (`raw`: R ✗, W ✗, O ✗ bị đóng băng độc quyền)  Heap Buffer (chia lát cắt tách rời theo từng bước!)
    ┌──────────────────────────────┐                     ┌─────────────┬─────────────┬─────┐
    │ ptr: NonNull<SensorRecord> ──┼───► Đã tách rời ──► │ &mut Rec #0 │ ĐANG CHỜ    │ ... │
    │ end: *const SensorRecord   ──┼─────────────────────┴─────────────┴─────────────┴─────┘
    └──────────────────────────────┘
    • Mỗi lần `next()` tiến `ptr` lên 1 bước, trả `&mut SensorRecord` ĐỘC QUYỀN vào phần tử vừa qua!
    • Hai phần tử #0 và #1 nằm ở địa chỉ tách rời nhau -> thỏa mãn Aliasing XOR Mutability!

[C] `.into_iter()` -> `std::vec::IntoIter<SensorRecord>` (Kích thước = 32 bytes)
    Stack (`raw`: ĐÃ MOVE! Mất toàn bộ quyền R/W/O!)    Heap Buffer cũ thuộc quyền sở hữu của `IntoIter`
    ┌──────────────────────────────┐                     ┌─────────────┬─────────────┬─────┐
    │ buf, cap (quản lý giải phóng)│                     │ (ĐÃ LẤY #0) │ ptr ──► #1  │ end │
    │ ptr ──► phần tử kế tiếp      │                     │ sensor_id   │             │     │
    └──────────────────────────────┘                     └──────┬──────┴─────────────┴─────┘
                                                                ▼
                                                         Di chuyển thẳng sang `Vec<String>` mới (0 `.clone()`!)
    • Nếu dừng sớm ở phần tử #1 (vd `.take(1)`), `IntoIter::drop()` tự hủy nốt phần tử còn lại và trả Heap!
```

Quan sát sơ đồ trên cho thấy ba quy luật thực chiến cực kỳ quan trọng:

1. **Làm thế nào `.iter_mut()` trả về nhiều `&mut SensorRecord` cùng lúc mà vẫn an toàn tuyệt đối?** Theo quy tắc *Aliasing XOR Mutability* ([Chương 07](./chuong_07.md)), không bao giờ được phép tồn tại hai tham chiếu khả biến cùng trỏ vào một ô nhớ. Khi bạn viết `let mut refs: Vec<&mut SensorRecord> = raw.iter_mut().collect();`, tất cả các phần tử `&mut` đều có thể sống đồng thời! Rust bảo chứng điều đó vì `IterMut::next()` **tiến con trỏ `ptr` lên một phần tử trước khi trao tham chiếu khả biến ra ngoài** (tương đương tách lát cắt `split_first_mut`). Do con trỏ `ptr` chỉ đi tiến về phía `end` và không bao giờ quay đầu trùng lên ô đã phát, mọi tham chiếu `&mut` phát ra trỏ vào các vùng nhớ hoàn toàn rời nhau (*disjoint*). Lưu ý rằng vì bạn đang thực thi điều này qua cấu trúc con trỏ thô được thư viện chuẩn kiểm chứng an toàn bên trong `std::slice::IterMut`, mã người dùng đạt an toàn `100%` mà không cần viết một dòng `unsafe` nào.
2. **Tại sao `.into_iter()` di chuyển được `String` mà không tốn `.clone()`?** Khi dùng `.iter()`, kiểu `Item` là `&SensorRecord`. Nếu trong closure bạn viết `.map(|r| r.sensor_id)`, trình biên dịch lập tức chặn lại bằng lỗi **`E0507`** (*cannot move out of `r.sensor_id` which is behind a shared reference*) vì `String` không cài `Copy`: nếu cho phép rút ruột `sensor_id` ra ngoài, bản thân `raw` vẫn tồn tại sau vòng lặp sẽ chứa một `String` trống con trỏ lơ lửng dẫn đến *double free*! Ngược lại, `.into_iter()` **đoạt toàn bộ quyền sở hữu của `Vec<SensorRecord>`**, biến `raw` thành biến đã di chuyển (không thể dùng lại). Mỗi phần tử `SensorRecord` nhả ra thuộc quyền sở hữu hoàn toàn của bạn nên bạn có thể rút thẳng trường `r.sensor_id` chuyển sang `Vec<String>` mới — **chỉ sao chép 24 byte bộ ba con trỏ `(ptr, len, cap)` trên Stack, giữ nguyên vùng đệm ký tự UTF-8 trên Heap với `0` lần cấp phát mới!**
3. **Dọn dẹp an toàn khi `.into_iter()` dừng giữa chừng**: Giả sử bạn có một `Vec<String>` gồm `1.000` phần tử và gọi `vec.into_iter().take(2).collect::<Vec<_>>()`. Điều gì xảy ra với `998` chuỗi còn lại chưa từng được kéo qua `next()`? Vì `std::vec::IntoIter<T>` tự cài đặt trait `Drop`, ngay khi `IntoIter` ra khỏi phạm vi sau lệnh `take(2)`, hàm `Drop::drop` sẽ quét qua đúng đoạn phần tử còn sót từ `ptr` đến `end` để gọi hủy từng `String` một (tránh rò rỉ bộ nhớ Heap của `998` chuỗi chưa kéo), đồng thời tránh hủy nhầm `2` chuỗi đầu đã chuyển quyền đi nơi khác, rồi cuối cùng mới giải phóng khối bộ nhớ khung chứa của `Vec` ban đầu!

| Phương thức | Chữ ký trên `Vec<T>` / `&[T]` | Kiểu `Item` sinh ra | Tác động lên biến gốc | Khi nào nên chọn? |
|---|---|---|---|---|
| **`.iter()`** | `fn iter(&self) -> Iter<'_, T>` | `&T` | Giữ nguyên vẹn dữ liệu gốc; đóng băng quyền ghi trong thời gian mượn | Đọc, lọc, tính tổng, tra cứu mà vẫn dùng tiếp dữ liệu gốc sau đó |
| **`.iter_mut()`** | `fn iter_mut(&mut self) -> IterMut<'_, T>` | `&mut T` | Đóng băng độc quyền; sửa trực tiếp tại chỗ trên ô nhớ hiện có | Bù trừ sai số, chuẩn hóa dữ liệu ngay trên RAM với `0` cấp phát mới |
| **`.into_iter()`** | `fn into_iter(self) -> IntoIter<T>` | `T` | **Tiêu thụ (Move)** biến gốc; không thể truy cập biến gốc sau đó | Biến đổi cấu trúc sở hữu, rút ruột trường `String`/`Vec` không cần `.clone()` |

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Quan sát đoạn mã dưới đây và dự đoán hành vi biên dịch hoặc kết quả chạy của ba vị trí đánh dấu `(1)`, `(2)` và `(3)`:

```rust,ignore
#[derive(Debug)]
struct Packet {
    id: String,
    value: i32,
}

fn inspect_modes() {
    let mut packets = vec![
        Packet { id: "P1".into(), value: 10 },
        Packet { id: "P2".into(), value: 20 },
    ];

    for p in &mut packets {
        p.value += 5; // (1)
    }

    let ids_a: Vec<String> = packets.iter().map(|p| p.id).collect(); // (2)
    let ids_b: Vec<String> = packets.into_iter().map(|p| p.id).collect(); // (3)
    println!("{:?} {:?}", ids_a, packets.len());
}
```

- **Phân tích**:
  - **Vị trí `(1)` HỢP LỆ**: Vòng lặp `for p in &mut packets` gọi `IntoIterator::into_iter(&mut packets)`, tạo ra `IterMut<'_, Packet>` phát từng `&mut Packet`. Sau khi vòng lặp kết thúc, mượn khả biến được trả lại nên `packets` vẫn tiếp tục dùng bình thường với giá trị đã cập nhật (`15` và `25`).
  - **Vị trí `(2)` BỊ CHẶN với lỗi `E0507: cannot move out of p.id which is behind a shared reference`**: Vì `.iter()` chỉ phát `&Packet`, trường `p.id` có kiểu `String` (không cài `Copy`) không thể bị di chuyển quyền sở hữu ra khỏi tham chiếu mượn. Cách sửa đúng khi còn muốn giữ `packets` là `p.id.clone()` (hoặc chỉ mượn `&str` bằng `p.id.as_str()`).
  - **Vị trí `(3)` HỢP LỆ NHƯNG LÀM DÒNG `println!` PHÍA SAU BỊ CHẶN (`E0382`)**: Lệnh `packets.into_iter()` tiêu thụ hoàn toàn quyền sở hữu `packets`, cho phép rút thẳng `p.id` mà không cần `.clone()`. Tuy nhiên, vì `packets` đã bị di chuyển vào `IntoIter`, lời gọi `packets.len()` ở dòng cuối cùng sẽ bị trình biên dịch chặn lại vì cố dùng giá trị đã *move*.
</details>

---

### 3. Cơ chế Phần cứng & Trình biên dịch: Monomorphization, Bounds Check Elimination & SIMD

Câu hỏi phổ biến nhất của kỹ sư C/C++ khi mới chuyển sang Rust là: *"Khi tôi xâu chuỗi năm bộ điều hợp `.iter().filter().map().take().fold()`, liệu CPU có phải tạo năm đối tượng bọc nhau trên Heap rồi nhảy qua năm hàm ảo mỗi phần tử không?"* Câu trả lời ngắn gọn là **không** — và để hiểu vì sao Rust đạt danh hiệu **Trừu tượng hóa không chi phí (*Zero-Cost Abstraction*)**, hãy soi kiến trúc thực thi ở tầng **MIR (*Mid-level Intermediate Representation*)** và tầng tối ưu hóa **LLVM**:

```text
SO SÁNH CHI PHÍ THỰC THI: CHUỖI MẢNG HÁO HỨC (JS/PYTHON) vs MÁY TRẠNG THÁI GỘP (RUST 2024)

[A] Đường ống háo hức (JavaScript `arr.filter(...).map(...).slice(0, 2)`):
    [Nguồn 1M phần tử] ──► (Heap Alloc #1: mảng sau filter 600K)
                       ──► (Heap Alloc #2: mảng sau map 600K)
                       ──► (Heap Alloc #3: mảng cắt 2 phần tử!)
    Hệ quả: Cấp phát 3 vùng nhớ thừa, quét RAM 3 lượt, làm trôi dữ liệu khỏi L1/L2 Cache!

[B] Đường ống Rust 2024: `slice.iter().filter(p).map(f).take(2).fold(init, g)`
    Kiểu biên dịch sinh ra (tĩnh 100%, kích thước cố định trên Stack):
      Take<Map<Filter<Iter<'a, T>, ClosureP>, ClosureF>>
         │
         ├──► Bước 1 (Monomorphization):
         │    Mỗi closure `ClosureP`, `ClosureF`, `ClosureG` là một kiểu duy nhất không dùng `dyn`.
         │    `rustc` thay toàn bộ hàm generic thành các lời gọi tĩnh biết đích lúc biên dịch.
         │
         ├──► Bước 2 (Inlining):
         │    LLVM lồng thẳng thân `next()` của `Take` -> `Map` -> `Filter` -> `Iter`
         │    và thân các closure vào CÙNG MỘT vòng lặp `loop` phẳng!
         │    KHÔNG còn lời gọi hàm `next()`, KHÔNG tạo `Option` trung gian trong RAM!
         │
         └──► Bước 3 (Codegen CPU):
              Biến thành vòng lặp con trỏ thuần (`ptr < end`) giữ toàn bộ giá trị trung gian
              ngay trong thanh ghi CPU -> sẵn sàng cho L1 d-cache prefetch & lệnh SIMD!
```

Cơ chế đằng sau tốc độ ngang bằng (thậm chí vượt trội) vòng lặp viết tay dựa trên ba trụ cột phần cứng – trình biên dịch sau:

1. **Đơn hình hóa (*Monomorphization*) & Gập nội tuyến (*Inlining*)**: Khác với `Stream` của Java hay `IEnumerable` của C# thường đóng gói bước xử lý qua giao diện ảo (*interface dispatch*) gây khó khăn cho việc nội tuyến qua nhiều lớp, mỗi adapter trong Rust là một `struct` generic mang theo kiểu cụ thể của iterator cha và kiểu ẩn danh duy nhất của closure (`Map<Filter<Iter<'a, SensorRecord>, P>, F>`). Khi hàm được đơn hình hóa ở MIR, trình tối ưu hóa LLVM nhìn thấy toàn bộ thân mã từ đầu nguồn tới đích cuối trong một khối duy nhất: các bước kiểm tra `Some`/`None` trung gian được giải bỏ thông qua tối ưu hóa phân tích phạm vi dữ liệu (*SROA — Scalar Replacement of Aggregates*), biến cả chuỗi năm bước thành một vòng lặp đơn gọn trên thanh ghi CPU.
2. **Triệt tiêu Kiểm tra Biên (*Bounds Check Elimination — BCE*)**: Hãy so sánh hai vòng lặp sau trên lát cắt `&[f64]`:
   - *Vòng lặp chỉ số (`for i in 0..temps.len() { sum += temps[i]; }`)*: Ở tầng ngôn ngữ Rust an toàn, mọi phép đọc `temps[i]` đều ẩn chứa một câu lệnh điều kiện `if i >= temps.len() { panic_bounds_check(); }`. Để đạt tốc độ tối đa, bộ phân tích *Scalar Evolution (`SCEV`)* của LLVM phải chứng minh về mặt toán học rằng biến quy nạp `i` luôn nằm dưới `temps.len()`. Với phép duyệt tuyến tính đơn giản `0..len`, LLVM thường xóa sạch được kiểm tra biên này. Nhưng chỉ cần bạn duyệt hai lát cắt song song (`a[i] + b[i]` có độ dài lệch nhau), bước nhảy không cố định hoặc chỉ số tính từ công thức phức tạp, `SCEV` có thể bó tay — giữ lại nhánh rẽ `panic!` bên trong thân vòng lặp nóng!
   - *Vòng lặp Iterator (`for &t in temps { sum += t; }` hoặc `temps.iter().zip(weights.iter())`)*: Cấu trúc `std::slice::Iter<'a, f64>` lưu trực tiếp con trỏ đầu `ptr: NonNull<f64>` và con trỏ cuối `end: *const f64` được tính **một lần duy nhất** lúc gọi `.iter()` (với kiểu zero-sized `()`, `end` dùng số đếm thay vì địa chỉ). Mỗi bước lặp chỉ còn phép so sánh con trỏ `ptr < end` và tăng `ptr` lên `size_of::<f64>()` byte: **không tồn tại bất kỳ lệnh `panic_bounds_check` nào bên trong thân vòng lặp để phải xóa!**
3. **Tự động Vector hóa *SIMD* & Cục bộ bộ nhớ đệm `L1 d-cache`**: Bộ vector hóa vòng lặp của LLVM (*Loop Vectorizer*) rất nhạy cảm với nhánh rẽ thoát bất thường (*panic paths*). Khi sử dụng `temps.iter().sum::<f64>()` hay `a.iter().zip(b).map(|(x, y)| x * y)` trên vùng nhớ liền kề ([Chương 26](./chuong_26.md)), không có nhánh `panic` nội bộ cộng với bước nhảy con trỏ cố định giúp LLVM dễ dàng gom `4` hoặc `8` phần tử vào cùng thanh ghi vector `AVX2`/`NEON` chạy song song trên một lệnh phần cứng, đồng thời phần cứng nạp trước bộ nhớ đệm (*hardware prefetcher*) đọc tuần tự các dòng cache `64` byte với độ trễ tối thiểu.
   - *Lưu ý kỹ nghệ thực tế*: Dù iterator tổng quát cực nhanh, những đường ống có nhánh điều kiện rẽ nhánh phức tạp (như nhiều `.filter()` hoặc `zip` lồng `chain`) đôi khi làm máy trạng thái `next()` phức tạp khiến LLVM không tự động vector hóa được. Khi tối ưu vòng lặp số học cực nóng, các phương thức cắt khối tường minh như `.chunks_exact(4)` hoặc kiểm tra mã máy đầu ra (qua `cargo-show-asm` / `criterion`) là thói quen chuẩn mực của kỹ sư hiệu năng.

---

### 4. Bộ điều hợp Trung gian Đầy đủ (Complete Adapter Toolkit)

Phần lớn lập trình viên mới chỉ biết hai hàm `map` và `filter`. Trong kỹ nghệ dữ liệu thực chiến, sức mạnh diễn đạt không biến tạm của Rust đến từ **mười chín bộ điều hợp** dưới đây — tất cả đều **lười biếng** và chỉ kéo phần tử khi có nhu cầu từ consumer:

| Bộ điều hợp | Chữ ký khái niệm | Công dụng & Tình huống thực tế |
|---|---|---|
| `map(f)` | `A -> B` | Biến đổi `1–1` từng phần tử, giữ nguyên cấu trúc dòng chảy |
| `filter(p)` | `&A -> bool` | Chỉ giữ lại phần tử thỏa vị từ; duyệt toàn bộ dòng nguồn |
| **`filter_map(f)`** | `A -> Option<B>` | **Lọc và biến đổi trong 1 bước**: giữ phần tử `Some(b)`, vứt bỏ `None` |
| **`flat_map(f)`** | `A -> IntoIterator<Item = B>` | Bung mỗi phần tử thành `0`, `1` hoặc nhiều phần tử rồi làm phẳng một tầng |
| **`flatten()`** | `Iterator<Item = IntoIterator>` | Làm phẳng tầng lồng nhau (kể cả `Vec<Vec<T>>`, `Option<T>`, `Result<T, E>`) |
| `enumerate()` | `-> (usize, A)` | Gắn chỉ số `0-based` hiện tại vào từng phần tử (chỉ số *trước* khi lọc nếu đặt trước `filter`!) |
| `take(n)` / `skip(n)` | Giới hạn số lượng | Dừng sớm sau tối đa `n` phần tử / bỏ qua `n` phần tử đầu tiên |
| **`take_while(p)`** | `&A -> bool` | Lấy liên tục **cho tới khi** gặp phần tử đầu tiên làm `p` trả về `false` rồi dừng vĩnh viễn |
| **`skip_while(p)`** | `&A -> bool` | Bỏ qua phần tử đầu dòng chừng nào `p` còn `true`, rồi nhả toàn bộ phần còn lại |
| `zip(other)` | `(A, B)` | Ghép cặp hai luồng song song; dừng ngay khi luồng ngắn hơn cạn kiệt |
| `chain(other)` | Nối đuôi | Nối tiếp hai iterator cùng kiểu `Item` thành một luồng duy nhất |
| `rev()` | Đảo chiều | Duyệt ngược từ cuối về đầu (bắt buộc `Self: DoubleEndedIterator`) |
| `step_by(n)` | Bước nhảy `n` | Lấy các phần tử ở vị trí `0`, `n`, `2n` (hoảng loạn nếu `n == 0`) |
| **`scan(init, f)`** | State `(acc, x) -> Option<B>` | Giống `fold` nhưng **nhả từng kết quả trung gian** ra luồng; dừng sớm nếu `f` trả `None` |
| **`peekable()`** | Nhìn trộm `peek()` | Tạo bộ đệm `1` phần tử cho phép soi phần tử kế tiếp mà chưa tiêu thụ nó |
| `inspect(f)` | `&A -> ()` | Chèn quan sát/ghi log chẩn đoán giữa đường ống mà không biến đổi phần tử |
| `copied()` / `cloned()` | `&T -> T` | Bóc tham chiếu của iterator `&T` thành giá trị sở hữu `T` (rẻ qua `Copy` hoặc gọi `Clone`) |

Hãy đào sâu năm cặp bộ điều hợp hay bị nhầm lẫn hoặc khai thác chưa tới trong mã nguồn sản xuất:

1. **`filter_map` là vũ khí làm sạch dữ liệu số một**: Khi đọc tệp CSV, log thiết bị IoT hay dòng văn bản người dùng, bước phân tích cú pháp luôn có xác suất thất bại (`Option` hoặc `Result`). Nếu dùng `.map(parse).filter(Result::is_ok).map(Result::unwrap)`, bạn không chỉ viết dài gấp ba lần mà còn dính `.unwrap()` gây nguy hiểm khi tái cấu trúc. Thay vào đó, `.filter_map(|line| parse(line).ok())` gom toàn bộ vào một bước duy nhất không `unwrap()`, không biến tạm, vừa kiểm chứng vừa giải gói `Some(val)` an toàn tuyệt đối.
2. **`flatten()` trên `Option` và `Result` — mẹo ít người để ý**: Vì cả `Option<T>` lẫn `Result<T, E>` trong Rust đều cài đặt `IntoIterator` (trả ra `1` phần tử nếu `Some`/`Ok`, `0` phần tử nếu `None`/`Err`), gọi `.flatten()` trên một luồng `Iterator<Item = Option<T>>` hoặc `Iterator<Item = Result<T, E>>` sẽ **tự động vứt bỏ mọi `None`/`Err` và mở gói toàn bộ `Some`/`Ok`** cực kỳ gọn ghẽ! Kết hợp với `flat_map(|line| line.split_whitespace())`, bạn tách cả nghìn câu văn thành một luồng từ đơn phẳng mà không cần tạo `Vec<Vec<&str>>` trung gian.
3. **`take_while` khác hoàn toàn `filter` — và cạm bẫy nuốt phần tử biên**:
   - `filter(|x| x % 2 == 1)` trên `[1, 3, 5, 4, 7, 9]` đi hết cả dãy và giữ lại `[1, 3, 5, 7, 9]`.
   - `take_while(|x| x % 2 == 1)` cắt đứt ngay khi đụng số chẵn `4`, chỉ trả về `[1, 3, 5]` và **không bao giờ chạm tới `7` hay `9`**.
   - **Cạm bẫy kinh điển của `take_while`**: Để biết phần tử `4` có thỏa điều kiện hay không, `take_while` **bắt buộc phải gọi `inner.next()` kéo `4` ra khỏi iterator gốc**. Nếu bạn định giữ lại phần tử `4` để xử lý ở giai đoạn tiếp theo trên cùng một `mut iter`, số `4` đã bị `take_while` nuốt mất vĩnh viễn! Khi cần dừng ngay tại ranh giới mà **không làm mất phần tử biên**, hãy bọc iterator bằng `.peekable()` và dùng `while let Some(x) = iter.next_if(...)` hoặc `iter.peek()`.
4. **`scan(init, f)` — biến `fold` thành luồng từng bước**: Nếu `fold` chỉ trả về **duy nhất một kết quả tổng kết cuối cùng**, thì `scan` giữ một trạng thái nội bộ `&mut State` và nhả ra **từng giá trị trung gian ở mỗi bước** dưới dạng một bộ điều hợp lười biếng! Nó đặc biệt hữu ích khi tính số dư lũy kế ngân hàng, tổng cộng dồn doanh thu (*running total*) hoặc bộ phát hiện vượt ngưỡng có dừng sớm (chỉ cần closure trả về `None` là luồng `scan` kết thúc ngay tại điểm vượt ngưỡng).
5. **Thứ tự đặt `.enumerate()` quyết định chỉ số**: Đặt `.enumerate()` **trước** `.filter()` cho bạn vị trí gốc trong dữ liệu nguồn (ví dụ báo đúng dòng số `3` và `5` trong tệp nhật ký dù dòng `2` và `4` đã bị loại bỏ). Đặt `.enumerate()` **sau** `.filter()` lại đánh số thứ tự liên tiếp `0, 1, 2...` chỉ riêng trên các phần tử sống sót. Đây là lựa chọn ngữ nghĩa cần xác định rõ trước khi ghép đường ống.

---

### 5. Hàm Tiêu thụ Kết thúc, Gấp trái vs Gấp phải (`fold` vs `rfold`) & *Traversable* `collect()`

Bộ điều hợp chỉ dựng bản thiết kế; **Hàm tiêu thụ (*Consumers*)** mới thực sự kéo đòn bẩy cho băng chuyền chạy. Bảng dưới đây tổng hợp toàn bộ nhóm hàm tiêu thụ thiết yếu trong `std::iter::Iterator`:

| Hàm tiêu thụ | Kiểu trả về | Cơ chế thực thi & Tình huống dùng |
|---|---|---|
| `collect()` | Bất kỳ `B: FromIterator<Item>` | Gom luồng vào `Vec`, `String`, `HashSet`, `HashMap`, `BTreeMap`, `Result<_, E>`, `Option<_>` |
| `fold(init, f)` | `B` | Gấp từ trái sang phải có giá trị khởi tạo `init`; luôn chạy được kể cả luồng rỗng |
| **`reduce(f)`** | `Option<A>` | Gấp không cần giá trị khởi tạo (lấy phần tử đầu làm khởi tạo); trả `None` nếu rỗng |
| **`try_fold(init, f)`** | `R: Try` (`Option` / `Result` / `ControlFlow`) | Gấp có khả năng thất bại: **dừng kéo ngay lập tức** tại lỗi hoặc tràn số đầu tiên |
| `sum()` / `product()` | `S: Sum` / `P: Product` | Cộng/nhân theo chuẩn giao ước `Sum` / `Product` (dùng phần tử đơn vị khi rỗng) |
| `count()` | `usize` | Tiêu thụ hết luồng và đếm tổng số phần tử |
| `find(p)` / `position(p)` | `Option<A>` / `Option<usize>` | Tìm phần tử / vị trí đầu tiên thỏa `p`; **ngắn mạch** ngay khi thấy |
| `any(p)` / `all(p)` | `bool` | Lượng từ tồn tại / với mọi; **ngắn mạch** ngay khi kết luận được |
| `min_by_key(f)` / `max_by_key(f)` | `Option<A>` | Tìm phần tử cực trị theo khóa chiếu `f` |
| **`partition(p)`** | `(B, B)` | Tách luồng thành hai tập `(thỏa, không_thỏa)` trong **đúng một lượt duyệt** |
| `unzip()` | `(A, B)` | Tách một luồng cặp `(X, Y)` thành hai tập hợp `A` và `B` riêng biệt |
| `for_each(f)` | `()` | Duyệt hết để thực thi tác dụng phụ (in log, cập nhật tại chỗ từ `.iter_mut()`) |

#### Ba phương án gộp: `fold`, `reduce` và `try_fold`

Sự khác biệt giữa ba hàm gộp này xoay quanh **tập rỗng** và **ngắn mạch lỗi**:
- **`fold(init, f)`** bắt buộc phải cung cấp giá trị khởi tạo `init`. Nhờ vậy nó luôn là **hàm toàn phần** (không bao giờ mơ hồ trên tập rỗng, trả về ngay `init`). Nhưng hãy cực kỳ cẩn trọng khi chọn `init`: nếu dùng `fold(0, max)` để tìm giá trị lớn nhất trên mảng toàn số âm `[-30, -9, -100]`, kết quả bị sai im lặng thành `0`! Khi đó, hoặc dùng `i32::MIN` (nếu xử lý riêng tập rỗng), hoặc khởi tạo `None` (`Option<Acc>` như hàm `summarize_valid_telemetry` trong `ch16`), hoặc chuyển sang `.reduce()`.
- **`reduce(f)`** sử dụng chính phần tử đầu tiên làm giá trị tích lũy ban đầu nên không cần `init`, đổi lại trả về `Option<Self::Item>` (`None` nếu luồng rỗng).
- **`try_fold(init, f)`** là động cơ bên trong của rất nhiều phương thức khác trong `std` (kể cả `find`, `any`, `all` và `collect::<Result<_, _>>()` thực chất đều cài đặt dựa trên `try_fold`!). Mỗi khi bước gộp trả về `None` hoặc `Err(e)` (chẳng hạn `acc.checked_add(x)` phát hiện tràn số nguyên), `try_fold` **ngừng kéo phần tử kế tiếp ngay lập tức** và trả lỗi đó ra ngoài, tiết kiệm toàn bộ chi phí tính phần còn lại và bảo vệ tuyệt đối khỏi *panic* tràn số.

#### Gấp trái (`fold`) vs Gấp phải (`rfold`): Tính Kết hợp và Tính Giao hoán

Không phải phép gộp nào cũng cho kết quả giống nhau khi đảo chiều duyệt! Để dự đoán chính xác hành vi của `fold` (duyệt từ trái sang phải), `rfold` (duyệt từ phải sang trái — đòi hỏi `DoubleEndedIterator`) và xử lý song song đa luồng, bạn phải tách bạch hai tính chất đại số hoàn toàn độc lập nhau:

| Tính chất đại số | Đẳng thức định nghĩa | Cho phép tối ưu hóa gì? | Ví dụ minh họa trên `[10, 3, 2]` |
|---|---|---|---|
| **Tính Kết hợp** (*Associativity*) | $(a \oplus b) \oplus c = a \oplus (b \oplus c)$ | **Chia nhỏ dữ liệu thành từng đoạn song song trên nhiều nhân CPU** rồi ghép lại | Cộng (`15`), Nối chuỗi (`"1032"` vẫn kết hợp khi giữ nguyên thứ tự đoạn!) |
| **Tính Giao hoán** (*Commutativity*) | $a \oplus b = b \oplus a$ | **Đảo vị trí phần tử** mà kết quả từng cặp không đổi | Cộng (`15 == 15`), Phép trung bình `(a + b) / 2` |

Hãy quan sát một phản ví dụ đắt giá chứng minh **"chỉ giao hoán thôi là chưa đủ"** mà `ch16_mo_rong` kiểm chứng bằng test tự động:
1. **Phép cộng (`+`)**: Vừa *kết hợp*, vừa *giao hoán* $\rightarrow$ `fold` và `rfold` cùng cho `15`.
2. **Nối chuỗi (`a + &b.to_string()`)**: Có *kết hợp* nhưng **không giao hoán** $\rightarrow$ `fold` cho `"1032"`, còn `rfold` cho `"2310"`. Tuy khác chiều nối, vì có tính kết hợp nên bạn vẫn chia đôi danh sách ra hai luồng CPU tính song song phần trái và phần phải rồi ghép nối đúng thứ tự trái–phải ở cuối!
3. **Phép lấy trung bình từng cặp `|a, b| (a + b) / 2`**: Giao hoán rõ ràng (`(10 + 3)/2 == (3 + 10)/2`), nhưng **KHÔNG kết hợp**! Khi áp dụng trên `[10, 3, 2]`:
   - Gấp trái (`reduce`): bước 1 tính `(10 + 3) / 2 = 6`, bước 2 tính `(6 + 2) / 2 = 4`.
   - Gấp phải (`rfold`): bước 1 tính `(2 + 3) / 2 = 2`, bước 2 tính `(2 + 10) / 2 = 6` (`4 != 6`!).
   Nếu bạn mù quáng đẩy phép toán không kết hợp sang chạy song song chia cây hoặc đổi sang `rfold`, kết quả tài chính hay khoa học sẽ sai lệch hoàn toàn. Chủ đề về luật kết hợp này sẽ được nâng thành các `trait Semigroup` và `Monoid` hoàn chỉnh ở [Chương 18](./chuong_18.md).

#### `collect()` đa đích và Quyết định Kiến trúc *Filter-Map* vs *Traversable*

`collect()` là một trong những phương thức tổng quát thông minh nhất của Rust: `fn collect<B: FromIterator<Self::Item>>(self) -> B`. Nhờ kiểu trả về `B` tham gia suy luận kiểu, **cùng một đường ống dữ liệu** có thể gom vào hàng chục kiểu đích khác nhau: `Vec<T>`, `String`, `HashSet<T>`, `BTreeMap<K, V>`, `HashMap<K, V>`, `Cart`, `TelemetryLog` — và đặc biệt nhất là **`Result<Vec<T>, E>`** hoặc **`Option<Vec<T>>`**.

Hãy so sánh hai dòng xử lý trên cùng một tập nhật ký bẩn `["12", "abc", "7"]`:
- **Chiến lược khoan dung (*Lenient Salvage*)**: `.iter().filter_map(|s| parse(s).ok()).collect::<Vec<_>>()` — vứt bỏ các dòng `"abc"` hỏng, cứu toàn bộ dữ liệu đọc được (`[12, 7]`). Phù hợp cho phân tích thống kê, hiển thị dashboard hoặc thu thập nhật ký cảm biến công nghiệp.
- **Chiến lược nguyên tử *Traversable* (*Fail-Fast*)**: `.iter().map(|s| parse(s)).collect::<Result<Vec<_>, _>>()` — nhờ thư viện chuẩn cài sẵn `impl<A, E, V: FromIterator<A>> FromIterator<Result<A, E>> for Result<V, E>`, ngay khi kéo tới `"abc"` và nhận về `Err`, `collect()` **dừng kéo mọi phần tử phía sau ngay lập tức** (sử dụng `try_fold` ngầm bên dưới) và trả về lỗi đầu tiên! Phù hợp tuyệt đối cho nạp tệp cấu hình hệ thống, giao dịch tài chính hoặc kiểm tra tính toàn vẹn lô dữ liệu mà một phần tử sai đồng nghĩa toàn bộ lô không hợp lệ.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy dự đoán giá trị chính xác của `left`, `after` và `pulls` khi chạy đoạn mã dưới đây:

```rust,ignore
use std::cell::Cell;

fn trace_pipeline() {
    let mut it = [1, 3, 4, 7, 9].into_iter();
    let left: Vec<i32> = it.by_ref().take_while(|x| x % 2 == 1).collect();
    let after: Vec<i32> = it.collect();

    let pulls = Cell::new(0usize);
    let strict: Result<Vec<i32>, _> = ["10", "bad", "30", "40"]
        .into_iter()
        .inspect(|_| pulls.set(pulls.get() + 1))
        .map(str::parse::<i32>)
        .collect();
}
```

- **Phân tích**:
  - **`left` bằng `[1, 3]`, nhưng `after` chỉ còn `[7, 9]` (MẤT SỐ `4`!)**: Để kiểm tra điều kiện `x % 2 == 1` tại phần tử thứ ba, `take_while` buộc phải kéo `4` ra khỏi `it` bằng `.next()`. Khi vị từ trả `false`, `take_while` trả `None` nhưng không có chỗ cất lại số `4` vào `it` — nên khi tiếp tục `it.collect()`, iterator chỉ còn `[7, 9]`. Nếu cần giữ `4`, bạn phải dùng `let mut it = [...].into_iter().peekable();` và kiểm tra bằng `it.peek()`.
  - **`strict` là `Err(...)` và `pulls.get()` bằng `2`**: `collect::<Result<Vec<_>, _>>()` vận hành theo cơ chế ngắn mạch qua `try_fold`: kéo `"10"` (lần 1, `Ok(10)`), kéo `"bad"` (lần 2, `Err`), lập tức trả về `Err(ParseIntError)` mà **không bao giờ chạm tới `"30"` hay `"40"`**.
</details>

---

### 6. Ba Trait Hậu trường, Tự cài `DoubleEndedIterator`, Bẫy Đệ quy đuôi & Song song hóa `rayon`

#### Ba trait kết nối toàn bộ ngôn ngữ

Nếu `Iterator` là động cơ chính, thì ba trait sau là các khớp nối giúp mọi vòng lặp và tập hợp tùy biến của bạn hòa nhập như công dân hạng nhất của thư viện chuẩn:

1. **`IntoIterator` — Bí mật đằng sau vòng lặp `for`**: Cú pháp `for item in container { ... }` trong Rust chỉ là đường cú pháp (*syntactic sugar*) biên dịch thành:
   ```rust,ignore
   let mut iter = IntoIterator::into_iter(container);
   while let Some(item) = iter.next() {
       // thân vòng lặp
   }
   ```
   Bản thân mọi `Iterator` đều có cài đặt bao trùm `impl<I: Iterator> IntoIterator for I` (trả lại chính nó), nên bạn truyền trực tiếp iterator vào vòng `for` được. Còn đối với một cấu trúc dữ liệu chứa nhiều phần tử tự thiết kế như `TelemetryLog` hoặc `Cart`, việc cài đủ **ba** phiên bản `impl IntoIterator` cho `Cart` (sinh `String`), `&'a Cart` (sinh `&'a String`) và `&'a mut Cart` (sinh `&'a mut String`) cho phép người dùng viết tự nhiên cả `for x in cart`, `for x in &cart` lẫn `for x in &mut cart` y hệt `Vec<T>`.
2. **`FromIterator<A>` — Chìa khóa của `.collect()`**: Để cấu trúc `TelemetryLog` hay `Cart` hỗ trợ trực tiếp `.collect::<TelemetryLog>()` — và tự động hỗ trợ cả `.collect::<Result<TelemetryLog, E>>()`! — bạn chỉ cần viết một phương thức `fn from_iter<I: IntoIterator<Item = SensorRecord>>(iter: I) -> Self`.
3. **`Extend<A>` — Nối thêm vào bộ đệm sẵn có**: Khi đã có một `Vec` hoặc `TelemetryLog` cấp phát trước bộ nhớ trên Heap, gọi `log.extend(stream)` sẽ nối tiếp luồng phần tử mới thẳng vào vùng đệm hiện có (tận dụng lại dung lượng `capacity` còn dư) thay vì tạo một cấu trúc mới rồi sao chép lại.

#### Tự cài `DoubleEndedIterator` & `ExactSizeIterator` đúng bất biến hai đầu

Trong `ch16` (`StridedWindow<'a, T>`) và `ch16_mo_rong` (`DualRange`), ta nâng cấp bộ lặp tự viết từ một chiều (`Iterator`) lên hai chiều (`DoubleEndedIterator`). Khi hai con trỏ `front` và `back` cùng di chuyển lại gần nhau từ hai phía (do người dùng xen kẽ gọi `next()` và `next_back()`), bạn phải giữ vững bất biến không giao cắt:

```text
TRẠNG THÁI HAI CON TRỎ TRÊN `StridedWindow<'a, T>` (`data = [10, 20, 30, 40, 50]`, `step = 2`)

Bước 0 (Khởi tạo):       slice = [10, 20, 30, 40, 50], len() = (5-1)/2 + 1 = 3
Bước 1 `next()`:         lấy `10`, cắt đầu `advance = min(2, 5) = 2` -> slice = [30, 40, 50], len() = 2
Bước 2 `next_back()`:    `last_idx = ((3-1)/2)*2 = 2` -> lấy `50`, cắt đuôi `..2` -> slice = [30, 40], len() = 1
Bước 3 `next()`:         lấy `30`, `advance = min(2, 2) = 2` -> slice = [] (rỗng!), len() = 0
Bước 4 `next_back()`:    `slice.is_empty()` -> trả `None` vĩnh viễn (`FusedIterator`)!
```

Nhờ cắt thu hẹp chính lát cắt `&'a [T]` trên cả hai đầu theo công thức căn chỉnh bước nhảy `((len - 1) / step) * step`, mọi tổ hợp xen kẽ `next()`, `next_back()`, `.rev()` và `.rfold()` luôn nhất quán tuyệt đối, không bao giờ đọc trùng phần tử giữa và đạt kích thước chính xác qua `ExactSizeIterator`.

#### Cạm bẫy lớn nhất khi mang thói quen FP sang Rust: Đệ quy đuôi (*Tail Recursion*)

Ở [Chương 13](./chuong_13.md), bạn biết rằng các ngôn ngữ hàm thuần túy như Haskell hay Scheme thay vòng lặp bằng **đệ quy đuôi** (*tail recursion*), và trình biên dịch của chúng có **Tối ưu hóa Lời gọi Đuôi (*Tail Call Optimization — TCO*)** để biến lời gọi đệ quy cuối cùng thành bước nhảy vòng lặp không tốn thêm khung ngăn xếp. **Rust KHÔNG bảo đảm tối ưu hóa lời gọi đuôi!** Mặc dù ở chế độ `--release`, LLVM *đôi khi* khử được một vài dạng đệ quy đuôi đơn giản, nhưng đây **không phải cam kết của đặc tả ngôn ngữ Rust** (vì còn phụ thuộc thứ tự gọi `Drop` của các biến cục bộ ở cuối hàm!). Ở chế độ `debug`, mọi lời gọi đệ quy đều đẩy thêm một khung mới lên Stack; truyền một mảng `1.000.000` phần tử vào hàm đệ quy tuyến tính sẽ kích hoạt **tràn ngăn xếp (*Stack Overflow*)** đánh sập tiến trình ngay lập tức.

Quy tắc dứt khoát trong Rust 2024: **chỉ dùng đệ quy khi độ sâu bị chặn tự nhiên theo hàm lô-ga-rít (như duyệt cây nhị phân cân bằng ở [Chương 29](./chuong_29.md)); với mọi chuỗi tuyến tính, `Iterator::fold` chính là đệ quy đuôi đã được viết sẵn thành vòng lặp an toàn stack `O(1)` cho bạn!** Nếu logic máy trạng thái quá phức tạp cho một phép `fold` đơn thuần, hãy chuyển sang `while let [first, rest @ ..] = remaining` hoặc `loop` kết hợp `std::ops::ControlFlow`.

#### Phần thưởng của tính thuần túy: Song song hóa qua `rayon`

Ở [Chương 13](./chuong_13.md), chúng ta hứa rằng việc viết closure thuần túy trong đường ống dữ liệu sẽ mở khóa tính toán đa nhân an toàn không cần `Mutex`. Với crate phổ biến `rayon` (ví dụ minh họa bên dưới không thuộc thư viện chuẩn `std` nên gắn thẻ `ignore`), việc chuyển từ chạy 1 nhân sang toàn bộ các nhân CPU chỉ cần đổi đúng một phương thức từ `.iter()` sang `.par_iter()`:

```rust,ignore
// Cargo.toml: rayon = "1"
use rayon::prelude::*;

fn parallel_heavy_sum(data: &[u64]) -> u64 {
    // Tuần tự trên 1 nhân CPU:
    // data.iter().map(|&x| x.wrapping_mul(x)).sum()

    // Song song trên toàn bộ nhân CPU (work-stealing thread pool):
    data.par_iter().map(|&x| x.wrapping_mul(x)).sum()
}
```

Đằng sau phép đổi một từ đó là ba bảo chứng thép của hệ thống kiểu Rust:
1. **Không tranh chấp dữ liệu (*Data Race Freedom*) lúc biên dịch**: `par_iter().map(f)` yêu cầu closure `f` phải cài đặt `Fn + Send + Sync` (không phải `FnMut`!). Nếu bạn cố sửa trực tiếp một biến đếm `let mut count = 0;` hay bắt giữ kiểu không đồng bộ luồng như `Rc` / `RefCell`, trình biên dịch **từ chối biên dịch** ngay tức khắc.
2. **Bảo toàn kết quả nhờ tính kết hợp**: Khi dùng `.sum()` hoặc `.reduce(|| 0, |a, b| a + b)` trên `rayon`, các luồng xử lý từng mảnh lát cắt song song theo cơ chế đánh cắp công việc (*work-stealing*) rồi ghép lại bằng phép toán kết hợp. (Lưu ý rằng trình biên dịch chỉ chặn tranh chấp bộ nhớ chứ không kiểm tra tính thuần túy đối với I/O hay tính kết hợp toán học của closure — kỷ luật viết hàm thuần túy và phép gộp kết hợp thuộc trách nhiệm kiến trúc của bạn).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xem ba tình huống sau và xác định tình huống nào biên dịch lỗi, tình huống nào nguy hiểm khi chạy ở quy mô lớn:

```rust,ignore
struct Seq(u32);
impl Iterator for Seq {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.0 == 0 { None } else { self.0 -= 1; Some(self.0 + 1) }
    }
}

fn sum_tail(slice: &[i64], acc: i64) -> i64 {
    match slice {
        [] => acc,
        [head, tail @ ..] => sum_tail(tail, acc + head),
    }
}

fn test_cases(big_slice: &[i64]) {
    let a: Vec<u32> = Seq(5).rev().collect(); // (1)
    let it = Seq(3);
    let first = it.next();                    // (2)
    let total = sum_tail(big_slice, 0);       // (3) — giả sử big_slice có 500_000 phần tử
}
```

- **Phân tích**:
  - **Dòng `(1)` BỊ CHẶN với lỗi `E0277` (và `E0599`)**: `Seq` mới chỉ cài `Iterator` (một chiều), chưa cài `DoubleEndedIterator` (`next_back`), nên không thể gọi `.rev()` hay `.rfold()`.
  - **Dòng `(2)` BỊ CHẶN với lỗi `E0596: cannot borrow 'it' as mutable, as it is not declared as mutable`**: Phương thức `Iterator::next(&mut self)` cần thay đổi trạng thái nội bộ của bộ lặp, nên khi tự tay gọi `.next()` biến `it` phải là `let mut it = Seq(3);`. (Vòng lặp `for` ẩn bước khai báo `mut` giúp bạn).
  - **Dòng `(3)` NGUY HIỂM LÚC CHẠY (Stack Overflow ở chế độ `debug`)**: Vì Rust **không bảo đảm TCO**, `500.000` khung hàm đệ quy lồng nhau rất dễ làm tràn ngăn xếp mặc định (`~2–8 MB` tùy hệ điều hành). Thay thế đúng chuẩn là `big_slice.iter().sum::<i64>()` hoặc `big_slice.iter().fold(0, |acc, &x| acc + x)`.
</details>

---

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu triết lý lặp dữ liệu và đường ống của **Rust 2024** với **C/C++** và nhóm **Python/JavaScript/Go**:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Đánh giá & Cấp phát bộ nhớ** | C: vòng lặp thủ công; C++20 `std::ranges` hỗ trợ view lười biếng nhưng dễ vướng dangling view | JS `Array.map/filter`: **háo hức**, cấp phát mảng mới mỗi bước; Python generator lười biếng nhưng chậm qua bytecode VM; Go 1.23 `iter.Seq` mới bổ sung | **Lười biếng mặc định**, máy trạng thái lồng nhau trên Stack (`0` Heap trung gian), kiểm chứng vòng đời qua `'a` |
| **An toàn biên & Hiệu năng SIMD** | Con trỏ thô không kiểm tra biên -> nguy cơ `UB`/tràn đệm; hoặc `vector::at()` kiểm tra chậm | Kiểm tra biên bắt buộc lúc chạy (trừ khi JIT tối ưu được) kèm chi phí GC/boxing | **`slice::Iter` loại bỏ kiểm tra biên từ thiết kế** (`NonNull` + `end`), tối ưu hóa nội tuyến và vector hóa SIMD |
| **Đích thu gom đa hình** | C++23 mới có `std::ranges::to`; trước đó phải viết vòng `back_inserter` dài dòng | Thường chỉ trả mảng/list hoặc phải viết vòng lặp dựng `dict`/`set` riêng | **`FromIterator` thống nhất qua `.collect()`**: gom ra `Vec`, `String`, `HashMap`, `Result<Vec<_>, _>` hay kiểu tự tạo |
| **Chế độ sở hữu khi duyệt** | C++ iterator dễ bị vô hiệu hóa (*iterator invalidation*) khi sửa vector đang lặp | Python/JS/Go luôn duyệt qua tham chiếu GC; muốn cắt rời dữ liệu phải tự copy | **3 chế độ tách biệt** `.iter()`, `.iter_mut()`, `.into_iter()`, Borrow Checker chặn *iterator invalidation* 100% lúc biên dịch |
| **Song song hóa đường ống** | OpenMP / `std::execution::par` không kiểm tra *data race* lúc biên dịch | Python vướng GIL; JS đơn luồng event loop; Go dùng goroutine + channel thủ công, dễ race | **`rayon` `.par_iter()`**: đòi `Fn + Send + Sync`, trình biên dịch chặn *data race* trước khi chạy |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Tạo `Vec` trung gian ở từng bước đường ống thay vì ghép chuỗi lười biếng**:
   - ❌ **Đối mẫu**: Viết `let step1: Vec<_> = raw.iter().filter(...).collect(); let step2: Vec<_> = step1.iter().map(...).collect();` — biến quy trình một lượt thành nhiều lượt cấp phát Heap và phá vỡ tính cục bộ bộ nhớ đệm.
   - ✅ **Chuẩn mực**: Xâu chuỗi trực tiếp các adapter lười biếng rồi chỉ gọi **duy nhất một consumer** ở cuối (`collect`, `fold`, `sum`, `find`). Khi cần thu thập nhiều chỉ số thống kê cùng lúc (như tổng, min, max, đếm), gom toàn bộ vào một cấu trúc tích lũy trong `.fold()` như `summarize_valid_telemetry` của `ch16`.
2. **Dùng `.iter().cloned()` rồi `.unwrap()` thay vì tận dụng quyền sở hữu và `filter_map`**:
   - ❌ **Đối mẫu**: Dùng `.iter()` trên một `Vec<SensorRecord>` không còn dùng nữa rồi gọi `.map(|r| r.sensor_id.clone())` gây cấp phát Heap thừa; hoặc viết `.map(parse).filter(Result::is_ok).map(Result::unwrap)` vừa thừa bước vừa rải `.unwrap()` nguy hiểm.
   - ✅ **Chuẩn mực**: Dùng **`.into_iter()`** khi không còn cần tập hợp gốc để di chuyển trường `String` với `0` lần `.clone()`; dùng **`.copied()`** cho kiểu nguyên thủy `Copy`; và dùng **`.filter_map(|line| parse(line).ok())`** khi muốn bỏ qua dòng hỏng (hoặc **`.map(parse).collect::<Result<Vec<_>, _>>()`** khi muốn lỗi dừng ngay).
3. **Lạm dụng vòng lặp chỉ số `0..v.len()` hoặc dùng `.filter().count() > 0` làm mất ngắn mạch**:
   - ❌ **Đối mẫu**: Viết `for i in 0..records.len() { ... records[i] ... }`, hoặc viết `records.iter().filter(|r| !r.is_valid).count() > 0` ép CPU phải duyệt qua toàn bộ hàng triệu phần tử kể cả khi phần tử đầu tiên đã hỏng!
   - ✅ **Chuẩn mực**: Dùng **`.iter()` / `.iter_mut()` / `.enumerate()`** để loại bỏ phép đánh chỉ số; dùng **`.any(...)`**, **`.all(...)`**, **`.find(...)`**, **`.position(...)`** hoặc **`.take_while(...)`** để tận dụng cơ chế ngắn mạch tức thì.
4. **Dùng đệ quy đuôi tuyến tính hoặc `.fold()` tràn số không kiểm soát**:
   - ❌ **Đối mẫu**: Viết đệ quy tự gọi chính mình trên lát cắt đầu vào không giới hạn độ sâu (gây tràn Stack) hoặc dùng `.fold(0u64, |a, b| a + b)` khi có nguy cơ tràn số học trên dữ liệu tài chính/nhúng.
   - ✅ **Chuẩn mực**: Dùng **`Iterator::fold`** hoặc vòng lặp `while let [head, tail @ ..]` cho đệ quy đuôi tuyến tính, và chuyển sang **`.try_fold(0, |a, b| a.checked_add(b))`** để bắt tràn số tức thì bằng giá trị `None` thay vì *panic*.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự chạy tuần tự 5 thí nghiệm độc lập dưới đây để quan sát tận mắt từng cơ chế cốt lõi trước khi khám phá toàn bộ kiến trúc crate `ch16` và `ch16_mo_rong`:

### Thí nghiệm 1: Chứng minh Tính lười biếng (*Lazy Evaluation*) và Ngắn mạch qua `inspect`

```rust
use std::cell::Cell;

fn main() {
    let pulls = Cell::new(0usize);
    let source = [10, 20, 30, 40, 50];

    // Lắp ráp đường ống: CHƯA hề có Consumer -> pulls vẫn bằng 0!
    let pipeline = source
        .iter()
        .inspect(|_| pulls.set(pulls.get() + 1))
        .filter(|&&x| x >= 20)
        .map(|&x| x * 10);

    assert_eq!(pulls.get(), 0);

    // Chỉ khi `take(2).collect()` kéo 2 kết quả đầu tiên:
    // Bộ lặp chỉ kéo đúng 3 phần tử đầu (10 -> bỏ, 20 -> 200, 30 -> 300) rồi NGẮT NGAY!
    let result: Vec<i32> = pipeline.take(2).collect();
    assert_eq!(result, vec![200, 300]);
    assert_eq!(pulls.get(), 3);
    println!("Chỉ kéo {}/{} phần tử để lấy {:?}", pulls.get(), source.len(), result);
}
```

### Thí nghiệm 2: Đối chiếu `.iter()`, `.iter_mut()`, `.into_iter()` & Di chuyển `String` không `.clone()`

```rust
#[derive(Debug)]
struct Node {
    name: String,
    temp_c: f64,
}

fn main() {
    let mut nodes = vec![
        Node { name: "LO-01".into(), temp_c: 80.5 },
        Node { name: "LO-02".into(), temp_c: 95.5 },
    ];

    // 1. .iter_mut(): hiệu chỉnh tại chỗ trên RAM (0 cấp phát mới)
    nodes.iter_mut().for_each(|n| n.temp_c -= 0.5);

    // 2. .iter(): mượn đọc bất biến -> `nodes` vẫn sống sau bước này
    let high_count = nodes.iter().filter(|n| n.temp_c > 90.0).count();
    assert_eq!(high_count, 1);

    // 3. .into_iter(): đoạt quyền sở hữu, chuyển thẳng `String` sang Vec mới không cần `.clone()`
    let names: Vec<String> = nodes.into_iter().map(|n| n.name).collect();
    assert_eq!(names, vec!["LO-01", "LO-02"]);
    println!("Tên thiết bị đã thu hồi: {:?}", names);
}
```

### Thí nghiệm 3: `filter_map` (Nạp khoan dung) vs *Traversable* `collect::<Result<_, _>>()` & `try_fold`

```rust
fn main() {
    let dirty = ["12", "lỗi_cú_pháp", "7", "30"];

    // Cách A: filter_map cứu mọi giá trị hợp lệ (bỏ qua dòng hỏng)
    let lenient: Vec<u64> = dirty.iter().filter_map(|s| s.parse::<u64>().ok()).collect();
    assert_eq!(lenient, vec![12, 7, 30]);

    // Cách B: collect::<Result<Vec<_>, _>>() -> Traversable dừng ngay khi gặp 1 lỗi
    let strict_err: Result<Vec<u64>, _> = dirty.iter().map(|s| s.parse::<u64>()).collect();
    assert!(strict_err.is_err());

    let clean = ["100", "200", "300"];
    let strict_ok: Result<Vec<u64>, _> = clean.iter().map(|s| s.parse::<u64>()).collect();
    assert_eq!(strict_ok, Ok(vec![100, 200, 300]));

    // try_fold chống tràn số nguyên không gây panic
    let safe_sum = [u64::MAX - 5, 10, 20].iter().try_fold(0u64, |acc, &x| acc.checked_add(x));
    assert_eq!(safe_sum, None);
    println!("Lenient={:?}, StrictOK={:?}, Overflow={:?}", lenient, strict_ok, safe_sum);
}
```

### Thí nghiệm 4: `scan`, `peekable` (Nén chuỗi không mất phần tử biên), `partition` & `fold` vs `rfold`

```rust
fn main() {
    // 1. scan: nhả tổng lũy kế từng bước
    let running: Vec<i32> = [10, 20, 30]
        .into_iter()
        .scan(0, |acc, x| {
            *acc += x;
            Some(*acc)
        })
        .collect();
    assert_eq!(running, vec![10, 30, 60]);

    // 2. peekable: gom các nhãn giống nhau liên tiếp mà không nuốt phần tử kế tiếp
    let mut tags = ["HN", "HN", "DN", "DN", "DN"].into_iter().peekable();
    let mut runs = Vec::new();
    while let Some(tag) = tags.next() {
        let mut count = 1usize;
        while tags.peek() == Some(&tag) {
            tags.next();
            count += 1;
        }
        runs.push((tag, count));
    }
    assert_eq!(runs, vec![("HN", 2), ("DN", 3)]);

    // 3. partition chia đôi trong 1 lượt & fold vs rfold cho phép không giao hoán
    let (big, small): (Vec<i32>, Vec<i32>) = [5, 12, 3, 20].into_iter().partition(|&x| x >= 10);
    assert_eq!(big, vec![12, 20]);
    assert_eq!(small, vec![5, 3]);

    let seq = [10, 3, 2];
    let left = seq.iter().fold(String::new(), |acc, x| format!("{acc}{x}"));
    let right = seq.iter().rfold(String::new(), |acc, x| format!("{acc}{x}"));
    assert_eq!(left, "1032");
    assert_eq!(right, "2310");
    println!("Runs={:?}, left={left}, right={right}", runs);
}
```

### Thí nghiệm 5: Tự cài `Iterator`, `DoubleEndedIterator`, `ExactSizeIterator` & `IntoIterator`

```rust
use std::iter::FusedIterator;

struct StepWindow<'a, T> {
    slice: &'a [T],
    step: usize,
}

impl<'a, T> StepWindow<'a, T> {
    fn new(slice: &'a [T], step: usize) -> Self {
        assert!(step > 0, "bước nhảy phải >= 1");
        Self { slice, step }
    }
}

impl<'a, T> Iterator for StepWindow<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<Self::Item> {
        let first = self.slice.first()?;
        let adv = self.step.min(self.slice.len());
        self.slice = &self.slice[adv..];
        Some(first)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.len();
        (rem, Some(rem))
    }
}

impl<'a, T> DoubleEndedIterator for StepWindow<'a, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.slice.is_empty() {
            return None;
        }
        let last_idx = ((self.slice.len() - 1) / self.step) * self.step;
        let item = &self.slice[last_idx];
        self.slice = &self.slice[..last_idx];
        Some(item)
    }
}

impl<'a, T> ExactSizeIterator for StepWindow<'a, T> {
    fn len(&self) -> usize {
        if self.slice.is_empty() { 0 } else { (self.slice.len() - 1) / self.step + 1 }
    }
}

impl<'a, T> FusedIterator for StepWindow<'a, T> {}

fn main() {
    let data = [10, 20, 30, 40, 50];
    let forward: Vec<i32> = StepWindow::new(&data, 2).copied().collect();
    let backward: Vec<i32> = StepWindow::new(&data, 2).rev().copied().collect();
    assert_eq!(forward, vec![10, 30, 50]);
    assert_eq!(backward, vec![50, 30, 10]);
    println!("Forward={:?}, Backward={:?}", forward, backward);
}
```

> **Hai crate thực hành hoàn chỉnh (`code/ch16/src/main.rs` & `code/ch16_mo_rong/src/main.rs`)**: Cả hai dự án đều khóa chặt an toàn bộ nhớ (`#![forbid(unsafe_code)]`), không chứa `#[allow(dead_code)]`, chạy tất định ngoại tuyến thuần `std`: crate `ch16` cài đặt **Đường ống Dữ liệu Cảm biến Nhà máy** với **22 unit tests**, còn crate `ch16_mo_rong` cài đặt **Bộ công cụ Đường ống Iterator Đầy đủ** với **24 unit tests**. Chạy `cd code && cargo run -p ch16`, `cd code && cargo test -p ch16` và `cd code && cargo test -p ch16_mo_rong` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch16` & Bất biến Cần Kiểm chứng

Crate `code/ch16/src/main.rs` tổ chức toàn bộ pipeline công nghiệp thành hai mô-đun liên kết chặt chẽ với facade `pub use` tại gốc crate:

1. **Mô-đun `telemetry` (Miền dữ liệu, Lỗi có cấu trúc & Thùng chứa `TelemetryLog`)**:
   - `SensorRecord::new` bảo vệ bất biến đầu vào ngay tại ranh giới khởi tạo: chặn chuỗi rỗng (`EmptySensorId`, `EmptyZone`), chặn `NaN`/`Infinity` (`NonFiniteReading`), đồng thời phân biệt giữa cảm biến hoạt động (`is_valid == true`, bắt buộc `temp_c >= -273.15` và `pressure_bar >= 0.0`) với gói tin báo lỗi phần cứng (`is_valid == false`, cho phép lưu giá trị đánh dấu hữu hạn như `-999.0` phục vụ kiểm toán) (`test_01`).
   - `TelemetryLog` ẩn `Vec<SensorRecord>` ở trường riêng tư nhưng cài đặt đầy đủ cả ba phiên bản `IntoIterator` (`TelemetryLog`, `&TelemetryLog`, `&mut TelemetryLog`) cùng `FromIterator<SensorRecord>` và `Extend<SensorRecord>`, chứng minh cách một tập hợp tự tạo có đầy đủ hành vi như `Vec` (`test_14`, `test_15`).
   - `DangerAlert`, `Severity` (`Warning < Critical`) và `BatchSummary` tách biệt kết quả đầu ra cho bước phát hiện cảnh báo và bước thống kê một lượt (`test_10`, `test_21`).
2. **Mô-đun `pipeline` (Đường ống Lười biếng, Ngắn mạch & Bộ lặp Tự cài đặt)**:
   - Tách rõ hai chiến lược phân tích dữ liệu bẩn từ luồng `"ID | ZONE | TEMP_C | PRESSURE_BAR | OK|FAULT"`: `ingest_lenient` dùng `filter_map(|line| parse_sensor_line(line).ok())` gom vào `TelemetryLog` (`test_02`, `test_03`), trong khi `ingest_strict` dùng `.map(parse_sensor_line).collect::<Result<TelemetryLog, TelemetryError>>()` dừng kéo ngay ở lỗi đầu tiên (`test_04`, `test_05`).
   - Ba chế độ thao tác bộ nhớ được cụ thể hóa qua `calibrate_valid_in_place` (dùng `.iter_mut().filter().for_each()` hiệu chỉnh trực tiếp tại chỗ bỏ qua bản ghi `FAULT`), `extract_safe_temps` (`.iter().filter().map().collect()`), và `reclaim_sensor_ids` (`.into_iter().map().collect()`) (`test_07`, `test_08`, `test_14`).
   - `summarize_valid_telemetry` dùng `.fold(None, ...)` tính đồng thời `valid_count`, `total_temp_c`, `mean_temp_c`, `min_temp_c`, `max_temp_c` và `max_pressure_bar` trong **một lượt duyệt duy nhất**, trả `None` nếu rỗng (`test_09`). `detect_danger_alerts` bảo toàn vị trí gốc `1-based` nhờ đặt `.enumerate()` trước bước lọc (`test_10`), `peak_temp_by_zone` tổng hợp theo phân khu bằng `BTreeMap::entry` (`test_11`), còn `find_first_overheat`, `all_valid_pressure_safe`, `any_faulty_sensor` và `sum_checked_millic` (`try_fold`) kiểm chứng cơ chế ngắn mạch (`test_12`, `test_13`).
   - Hai bộ lặp tự cài đặt — `StridedWindow<'a, T>` (`Iterator` + `DoubleEndedIterator` + `ExactSizeIterator` + `FusedIterator`) và `RunningMean<I>` (bộ điều hợp lười biếng bọc mọi `Iterator<Item = f64>`) — chứng minh tính nhất quán khi kéo xen kẽ hai đầu và hợp đồng sau `None` (`test_16`..`test_20`, `test_22`).
3. **Crate mở rộng `code/ch16_mo_rong/src/main.rs`**: Bổ sung phần đối chiếu `Countdown` (một chiều) với `DualRange` (hai đầu), `compress_consecutive_runs` với `peekable()`, `cumulative_amounts` với `scan()`, `Cart` (`IntoIterator` + `FromIterator` + `Extend`), và `fold_vs_rfold_demo` chứng minh phép trung bình `(a + b) / 2` tuy giao hoán nhưng không kết hợp (`test_01`..`test_24`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0283** | `type annotations needed` | Gọi `.collect()` nhưng chưa chỉ rõ kiểu tập hợp đích nên trình biên dịch không chọn được cài đặt `FromIterator` tương ứng. | Gán kiểu tường minh ở biến (`let out: Vec<_> = ...`) hoặc dùng cú pháp Turbofish `.collect::<Vec<_>>()`. |
| **E0507** | `cannot move out of '*s' which is behind a shared reference` | Dùng `.iter()` (sinh `&T`) nhưng lại cố rút quyền sở hữu một kiểu không phải `Copy` (như `String`) ra khỏi tham chiếu mượn. | Đổi sang `.into_iter()` để đoạt quyền sở hữu, hoặc giữ tham chiếu `&str`, hoặc gọi `.clone()` có chủ đích. |
| **E0599** | `the method 'map' exists for struct 'Vec<...>', but its trait bounds were not satisfied` (hoặc không thấy phương thức trên `Rev<Countdown>`) | Gọi trực tiếp phương thức của `Iterator` lên tập hợp (`Vec`) mà quên biến nó thành iterator, hoặc adapter bọc ngoài mất `Iterator` do iterator trong thiếu trait ràng buộc. | Gọi `.iter()`, `.iter_mut()`, `.into_iter()` trước khi nối adapter; kiểm tra trait ràng buộc gốc (`DoubleEndedIterator`). |
| **E0277** | `the trait bound 'Countdown: DoubleEndedIterator' is not satisfied` (hoặc `FromIterator<&String>` không khớp `Vec<String>`) | Gọi `.rev()` / `.rfold()` trên iterator một chiều, hoặc kiểu phần tử `Item` hiện tại chưa khớp với kiểu đích của `collect()`. | Cài `DoubleEndedIterator` (hoặc gom sang `Vec` trước khi `.rev()`), và dùng `.copied()` / `.cloned()` / `.into_iter()` để khớp `Item`. |
| **E0308** | `mismatched types` | Trong `.fold(init, \|acc, x\| ...)`, kiểu biểu thức trả về của closure không khớp kiểu khởi tạo `init`; hoặc trả `Result` thay vì `Option` bên trong `filter_map`. | Ép kiểu `init` rõ ràng (vd `0u64`), đảm bảo nhánh closure trả cùng kiểu `acc`, và gọi `.ok()` khi dùng `Result` trong `filter_map`. |

### Chẩn đoán Thực tế: Thiếu Kiểu Đích `collect()` (`E0283`), Move Sau `&T` (`E0507`) & Thiếu `DoubleEndedIterator` (`E0277` / `E0599`)

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (minh họa trực tiếp E0283, E0277, E0599 và E0507):
struct Countdown(u32);
impl Iterator for Countdown {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.0 == 0 { None } else { self.0 -= 1; Some(self.0 + 1) }
    }
}

fn broken_collect() {
    let doubled = [1, 2, 3].iter().map(|x| x * 2).collect();
}

fn broken_move(items: &[String]) -> Vec<String> {
    items.iter().map(|s| *s).collect()
}

fn broken_rev() -> Vec<u32> {
    Countdown(3).rev().collect()
}
```

Đầu ra chẩn đoán thực tế từ `rustc`:

```text
error[E0283]: type annotations needed
  --> src/main.rs:10:9
   |
10 |     let doubled = [1, 2, 3].iter().map(|x| x * 2).collect();
   |         ^^^^^^^                                   ------- type must be known at this point
   |
   = note: the type must implement `FromIterator<i32>`
help: consider giving `doubled` an explicit type
   |
10 |     let doubled: Vec<_> = [1, 2, 3].iter().map(|x| x * 2).collect();
   |                ++++++++

error[E0277]: the trait bound `Countdown: DoubleEndedIterator` is not satisfied
  --> src/main.rs:18:18
   |
18 |     Countdown(3).rev().collect()
   |                  ^^^ unsatisfied trait bound
   |
help: the trait `DoubleEndedIterator` is not implemented for `Countdown`
note: required by a bound in `Iterator::rev`
   |
   = note: Self: Sized + DoubleEndedIterator

error[E0599]: the method `collect` exists for struct `Rev<Countdown>`, but its trait bounds were not satisfied
  --> src/main.rs:18:24
   |
18 |     Countdown(3).rev().collect()
   |                        ^^^^^^^ method cannot be called on `Rev<Countdown>` due to unsatisfied trait bounds

error[E0507]: cannot move out of `*s` which is behind a shared reference
  --> src/main.rs:14:26
   |
14 |     items.iter().map(|s| *s).collect()
   |                          ^^ move occurs because `*s` has type `String`, which does not implement the `Copy` trait
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Một `next()` mở khóa cả hệ sinh thái**: Trait `Iterator` chỉ đòi cài đặt duy nhất `fn next(&mut self) -> Option<Self::Item>`, kéo theo hàng chục phương thức mặc định, kiểm soát đánh giá lười biếng (`#[must_use]`), ước lượng cấp phát trước (`size_hint`) và hợp đồng `FusedIterator`.
2. **Ba chế độ sở hữu rõ ràng**: `.iter()` cho `&T` giữ nguyên tập hợp gốc; `.iter_mut()` cho `&mut T` sửa trực tiếp từng phần tử tách rời trên RAM; `.into_iter()` cho `T` cho phép di chuyển tài nguyên Heap không `.clone()` và tự hủy phần dư nếu dừng sớm.
3. **Hiệu năng không chi phí từ thiết kế**: Monomorphization và inlining biến chuỗi adapter thành một máy trạng thái phẳng trên Stack, trong khi `slice::Iter` dựa vào cặp con trỏ `(NonNull, end)` giúp loại bỏ kiểm tra biên từ gốc và mở đường cho auto-vectorization *SIMD*.
4. **Đầy đủ bộ công cụ cho mọi tình huống**: Dùng `filter_map` để vừa lọc vừa bóc `Option`, `peekable` để nhìn trước không mất phần tử biên, `scan` cho chuỗi trung gian, `try_fold` cho gộp chống lỗi/tràn số, và `collect::<Result<Vec<_>, _>>()` cho lô nguyên tử (*Traversable*).
5. **Đại số quy định song song hóa**: Cần phân biệt **kết hợp** với **giao hoán** khi so sánh `fold` vs `rfold`, tránh đệ quy đuôi tuyến tính vì Rust không cam kết *TCO*, và tận dụng `.par_iter()` của `rayon` với closure thuần túy `Fn + Send + Sync`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Làm sạch độ trễ & Tổng hợp một lượt qua `filter_map` và `fold`)**:
   Cho mảng chuỗi độ trễ thô `let raw = ["120", "lỗi", "45", "", "210", "-8", "90"];` và ngưỡng an toàn `limit_ms = 150`. Viết hàm `analyze_latencies(raw: &[&str], limit_ms: u32) -> (Vec<u32>, u32, Option<u32>)` thực hiện: (a) lọc và phân tích các chuỗi hợp lệ sang `u32` nhỏ hơn hoặc bằng `limit_ms` (không dùng `.unwrap()`), (b) trong đúng **một lượt** `.fold()` trên danh sách kết quả, tính tổng và giá trị lớn nhất `Option<u32>` (không dùng `.max()` có sẵn và không dùng giá trị `0` làm mốc cho tập rỗng).
2. **Bài tập 2 (Trung bình — Tự cài `Iterator` + `DoubleEndedIterator`, `peekable` nén chuỗi & *Traversable*)**:
   - Xây dựng cấu trúc `StepRange` tạo dải số nguyên `[start..=end]` theo bước nhảy `step > 0`, cài đặt cả `Iterator`, `DoubleEndedIterator`, `ExactSizeIterator` và `FusedIterator` sao cho kéo xuôi, kéo ngược (`.rev()`) và kéo xen kẽ hai đầu luôn khớp nhau hoàn hảo.
   - Viết hàm `compress_runs<'a>(tokens: &[&'a str]) -> Vec<(&'a str, usize)>` bằng `.peekable()`, cùng hàm `parse_strict_ports(inputs: &[&str]) -> Result<Vec<u16>, std::num::ParseIntError>` dùng một lời gọi `.collect()`.
3. **Bài tập 3 (Nâng cao — Tích hợp API `ch16`: Mô-đun `shift_audit`)**:
   Tạo một mô-đun `mod shift_audit` tích hợp trực tiếp với `telemetry` (`SensorRecord`, `TelemetryError`, `TelemetryLog`, `BatchSummary`, `DangerAlert`, `Severity`) và `pipeline` (`ingest_lenient`, `ingest_strict`, `calibrate_valid_in_place`, `summarize_valid_telemetry`, `detect_danger_alerts`, `StridedWindow`, `RunningMean`) trong `code/ch16/src/main.rs`:
   - Viết hàm `audit_workshop_shift(raw_lines: &[&str], offset_c: f64, warn_c: f64, critical_c: f64, stride: std::num::NonZeroUsize) -> ShiftAuditReport` thực hiện nạp khoan dung vào `TelemetryLog`, hiệu chỉnh tại chỗ qua `.iter_mut()`, tổng hợp `BatchSummary`, xuất `DangerAlert`, lấy mẫu bước nhảy `stride` bằng `StridedWindow`, tính trung bình trượt nhiệt độ hợp lệ bằng `RunningMean`, và kiểm chứng luôn `ingest_strict` dừng ngay khi gặp dòng lỗi.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `.iter().filter_map(|s| s.trim().parse::<u32>().ok()).filter(|&v| v <= limit_ms).collect()` cho bước đầu. Với bước gộp một lượt, khởi tạo bộ tích lũy của `.fold` là `(0u32, None::<u32>)` rồi cập nhật `(sum + v, Some(max.map_or(v, |m| m.max(v))))`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn analyze_latencies(raw: &[&str], limit_ms: u32) -> (Vec<u32>, u32, Option<u32>) {
    let valid: Vec<u32> = raw
        .iter()
        .filter_map(|s| s.trim().parse::<u32>().ok())
        .filter(|&ms| ms <= limit_ms)
        .collect();

    let (sum, peak) = valid.iter().fold((0u32, None), |(total, current_max), &ms| {
        let next_max = match current_max {
            None => Some(ms),
            Some(m) => Some(if ms > m { ms } else { m }),
        };
        (total + ms, next_max)
    });

    (valid, sum, peak)
}

fn main() {
    let raw = ["120", "lỗi", "45", "", "210", "-8", "90"];
    let (valid, sum, peak) = analyze_latencies(&raw, 150);
    assert_eq!(valid, vec![120, 45, 90]);
    assert_eq!(sum, 255);
    assert_eq!(peak, Some(120));

    let (empty_vec, empty_sum, empty_peak) = analyze_latencies(&["bad", "999"], 150);
    assert!(empty_vec.is_empty());
    assert_eq!(empty_sum, 0);
    assert_eq!(empty_peak, None);
    println!("Hợp lệ: {:?}, Tổng: {}, Đỉnh: {:?}", valid, sum, peak);
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Trong `StepRange`, lưu `front` và `back` đã căn chỉnh sao cho `(back - front)` luôn chia hết cho `step`: công thức `aligned_back = start + ((end - start) / step) * step` (nếu `start <= end`). Khi đó `next()` tiến `front += step`, `next_back()` lùi `back -= step`, và khi `front == back` thì bật cờ `done = true`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::iter::FusedIterator;
use std::num::ParseIntError;

pub struct StepRange {
    front: i32,
    back: i32,
    step: i32,
    done: bool,
}

impl StepRange {
    pub fn new(start: i32, end: i32, step: i32) -> Self {
        assert!(step > 0, "bước nhảy phải dương");
        if start > end {
            Self {
                front: 0,
                back: 0,
                step,
                done: true,
            }
        } else {
            let back = start + ((end - start) / step) * step;
            Self {
                front: start,
                back,
                step,
                done: false,
            }
        }
    }
}

impl Iterator for StepRange {
    type Item = i32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let val = self.front;
        if self.front == self.back {
            self.done = true;
        } else {
            self.front += self.step;
        }
        Some(val)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.len();
        (rem, Some(rem))
    }
}

impl DoubleEndedIterator for StepRange {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let val = self.back;
        if self.front == self.back {
            self.done = true;
        } else {
            self.back -= self.step;
        }
        Some(val)
    }
}

impl ExactSizeIterator for StepRange {
    fn len(&self) -> usize {
        if self.done {
            0
        } else {
            ((self.back - self.front) / self.step) as usize + 1
        }
    }
}

impl FusedIterator for StepRange {}

pub fn compress_runs<'a>(tokens: &[&'a str]) -> Vec<(&'a str, usize)> {
    let mut it = tokens.iter().copied().peekable();
    let mut out = Vec::new();
    while let Some(tok) = it.next() {
        let mut count = 1usize;
        while it.peek() == Some(&tok) {
            it.next();
            count += 1;
        }
        out.push((tok, count));
    }
    out
}

pub fn parse_strict_ports(inputs: &[&str]) -> Result<Vec<u16>, ParseIntError> {
    inputs.iter().map(|s| s.trim().parse::<u16>()).collect()
}

fn main() {
    assert_eq!(StepRange::new(2, 10, 3).collect::<Vec<_>>(), vec![2, 5, 8]);
    assert_eq!(StepRange::new(2, 10, 3).rev().collect::<Vec<_>>(), vec![8, 5, 2]);

    let mut mixed = StepRange::new(2, 11, 3); // 2, 5, 8, 11
    assert_eq!(mixed.len(), 4);
    assert_eq!(mixed.next(), Some(2));
    assert_eq!(mixed.next_back(), Some(11));
    assert_eq!(mixed.next_back(), Some(8));
    assert_eq!(mixed.next(), Some(5));
    assert_eq!(mixed.next(), None);
    assert_eq!(mixed.next_back(), None);

    assert_eq!(
        compress_runs(&["OK", "OK", "WARN", "ERR", "ERR"]),
        vec![("OK", 2), ("WARN", 1), ("ERR", 2)]
    );
    assert_eq!(parse_strict_ports(&["80", " 443 "]), Ok(vec![80, 443]));
    assert!(parse_strict_ports(&["80", "bad", "443"]).is_err());
    println!("Kiểm chứng StepRange, compress_runs và parse_strict_ports thành công!");
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `mod shift_audit`, nhập `use super::telemetry::{BatchSummary, DangerAlert, TelemetryLog};` và `use super::pipeline::{calibrate_valid_in_place, detect_danger_alerts, ingest_lenient, reclaim_sensor_ids, summarize_valid_telemetry, RunningMean, StridedWindow};`. Gọi lần lượt các hàm pipeline trên `log`, sau đó dùng `reclaim_sensor_ids(log)` ở bước cuối để thu hồi `Vec<String>` mà không `.clone()`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
mod shift_audit {
    use std::num::NonZeroUsize;

    use super::pipeline::{
        RunningMean, StridedWindow, calibrate_valid_in_place, detect_danger_alerts,
        ingest_lenient, reclaim_sensor_ids, summarize_valid_telemetry,
    };
    use super::telemetry::{BatchSummary, DangerAlert, TelemetryLog};

    #[derive(Debug)]
    pub struct ShiftAuditReport {
        pub calibrated_count: usize,
        pub summary: Option<BatchSummary>,
        pub alerts: Vec<DangerAlert>,
        pub sampled_ids: Vec<String>,
        pub valid_running_means: Vec<f64>,
        pub all_ids_reclaimed: Vec<String>,
    }

    pub fn audit_workshop_shift(
        raw_lines: &[&str],
        offset_c: f64,
        warn_c: f64,
        critical_c: f64,
        stride: NonZeroUsize,
    ) -> ShiftAuditReport {
        let mut log: TelemetryLog = ingest_lenient(raw_lines.iter().copied());
        let calibrated_count = calibrate_valid_in_place(log.as_mut_slice(), offset_c);
        let summary = summarize_valid_telemetry(log.as_slice());
        let alerts = detect_danger_alerts(log.as_slice(), warn_c, critical_c);

        let sampled_ids: Vec<String> = StridedWindow::new(log.as_slice(), stride)
            .map(|r| r.sensor_id.clone())
            .collect();

        let valid_running_means: Vec<f64> =
            RunningMean::new(log.iter().filter(|r| r.is_valid).map(|r| r.temp_c)).collect();

        let all_ids_reclaimed = reclaim_sensor_ids(log);

        ShiftAuditReport {
            calibrated_count,
            summary,
            alerts,
            sampled_ids,
            valid_running_means,
            all_ids_reclaimed,
        }
    }
}

fn main() {
    use std::num::NonZeroUsize;
    use pipeline::ingest_strict;
    use telemetry::Severity;

    let lines = [
        "S-01 | Khu A | 80.5  | 2.5 | OK",
        "S-02 | Khu A | -999.0| 0.0 | FAULT",
        "CORRUPTED_LINE",
        "S-03 | Khu B | 115.5 | 4.2 | OK",
        "S-04 | Khu B | 125.5 | 4.9 | OK",
    ];

    // Kiểm chứng fail-fast Traversable trên dữ liệu có dòng hỏng
    assert!(ingest_strict(lines.iter().copied()).is_err());

    let report = shift_audit::audit_workshop_shift(
        &lines,
        -0.5,
        100.0,
        120.0,
        NonZeroUsize::new(2).unwrap(),
    );

    assert_eq!(report.calibrated_count, 3);
    let summary = report.summary.unwrap();
    assert_eq!(summary.valid_count, 3);
    assert!((summary.mean_temp_c - 106.66666666666667).abs() < 1e-6);

    assert_eq!(report.alerts.len(), 2);
    assert_eq!(report.alerts[0].position, 3);
    assert_eq!(report.alerts[0].severity, Severity::Warning);
    assert_eq!(report.alerts[1].position, 4);
    assert_eq!(report.alerts[1].severity, Severity::Critical);

    assert_eq!(report.sampled_ids, vec!["S-01", "S-03"]);
    assert_eq!(report.valid_running_means.len(), 3);
    assert!((report.valid_running_means[0] - 80.0).abs() < 1e-9);
    assert!((report.valid_running_means[1] - 97.5).abs() < 1e-9);
    assert_eq!(report.all_ids_reclaimed, vec!["S-01", "S-02", "S-03", "S-04"]);
    println!("ShiftAuditReport hợp nhất API ch16 thành công!");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. John Hughes — *Why Functional Programming Matters* (The Computer Journal 32(2), 1989): tính mô-đun hóa nhờ hàm bậc cao và tính lười.
2. Paul Hudak — *Conception, Evolution, and Application of Functional Programming Languages* (ACM Computing Surveys 21(3), 1989).
3. Rust Standard Library Docs — *`std::iter::Iterator` & Closure Capturing (`Fn`, `FnMut`, `FnOnce`)* (<https://doc.rust-lang.org/std/iter/>).
