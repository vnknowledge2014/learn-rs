# Chương 26: Lưu trữ vùng nhớ liền kề: Mảng cố định, Vector động và Lát cắt (Contiguous Memory: Arrays, Vectors & Slices)

## Giới thiệu & Mục tiêu học tập

Trong kỹ nghệ phần mềm hệ thống và hạ tầng dữ liệu quy mô lớn, ba sự cố vận hành tốn kém nhất liên quan đến bộ nhớ thường không bắt nguồn từ thuật toán bậc cao phức tạp, mà xuất phát từ cách dữ liệu được sắp đặt vật lý trên thanh RAM và cách con trỏ quản lý ranh giới của chúng. Sự cố thứ nhất là **đứt gãy ranh giới con trỏ** dẫn tới đọc hoặc ghi ngoài vùng nhớ được cấp phép. Lỗ hổng **Heartbleed** (CVE-2014-0160) nổi tiếng trong thư viện OpenSSL viết bằng C là bài học kinh điển: một con trỏ dữ liệu thô (`char *`) bị tách rời khỏi biến độ dài thực tế đi kèm, cho phép máy khách gửi độ dài khai báo khổng lồ để đọc lén tới 64 kilobyte bộ nhớ rác chứa khóa riêng tư và mật khẩu ngay bên cạnh vùng đệm hợp lệ. Ở thái cực liên quan trong C++, thao tác `std::vector::push_back` có thể âm thầm tái cấp phát toàn bộ vùng đệm sang địa chỉ mới, biến mọi con trỏ và bộ lặp đang giữ trước đó thành **con trỏ lơ lửng** (*dangling pointer*) gây lỗi **Use-After-Free** lúc chạy thực tế.

Sự cố thứ hai là **gai độ trễ đuôi (`p99` tail-latency spikes) và phình bộ nhớ sau đỉnh tải**: khi một dịch vụ thu thập dữ liệu cảm biến hoặc động cơ khớp lệnh khởi tạo hàng loạt danh sách động bằng `Vec::new()` mà không ước lượng trước sức chứa, mỗi lần chạm ngưỡng dung lượng đều buộc luồng thực thi dừng lại để xin vùng nhớ mới và sao chép hàng megabyte dữ liệu cũ. Tệ hơn nữa, sau khi cơn bão lưu lượng đi qua và danh sách được xóa ngắn lại chỉ còn vài trăm phần tử, vùng đệm cũ rộng hàng trăm megabyte vẫn bị găm giữ trên Heap nếu kỹ sư quên gọi `shrink_to_fit` hoặc đóng băng thành lát cắt sở hữu `Box<[T]>`. Sự cố thứ ba là **tắc nghẽn băng thông bộ nhớ đệm CPU**: nhiều hệ thống áp dụng thuật toán có độ phức tạp lý thuyết $O(N)$ nhưng phân mảnh từng nút dữ liệu rải rác qua hàng triệu cấp phát nhỏ lẻ, khiến vi xử lý liên tục bị trượt bộ nhớ đệm (*cache miss*) và chạy chậm hơn hàng chục lần so với việc quét tuần tự trên một dải ô nhớ liền kề.

Tiếp nối nền tảng ngăn xếp và vùng nhớ tự do từ [Chương 05](./chuong_05.md), quy tắc sở hữu ở [Chương 06](./chuong_06.md), cơ chế vay mượn và nguyên tắc *Aliasing XOR Mutability* ở [Chương 07](./chuong_07.md), thời gian sống ở [Chương 08](./chuong_08.md), giao ước kiểu và kích thước động ở [Chương 12](./chuong_12.md), tối ưu hóa bộ lặp ở [Chương 16](./chuong_16.md) cùng thước đo Big-O ở [Chương 25](./chuong_25.md), chương này giải phẫu trọn vẹn bộ ba cấu trúc lưu trữ liền kề cốt lõi của **Rust 2024**: **Mảng cố định (`[T; N]`)**, **Vector động (`Vec<T>`)** và **Lát cắt (`&[T]` / `&mut [T]`)**. Kiến thức của chương là nền móng trực tiếp cho danh sách liên kết ở [Chương 27](./chuong_27.md), hàng đợi vòng ở [Chương 28](./chuong_28.md), bố cục thực thể *ECS* ở [Chương 68](./chuong_68.md), kỹ thuật độ trễ thấp ở [Chương 74](./chuong_74.md) và tối ưu phần cứng CPU ở [Chương 80](./chuong_80.md). Bạn có thể tra cứu toàn bộ thuật ngữ Việt–Anh chuẩn hóa tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân tích cách phần cứng CPU nạp dòng cache 64 byte và lý do vùng nhớ liền kề vượt trội về tốc độ.
- Phân biệt vị trí Stack với Heap, kích thước tiêu đề và chi phí vận hành của Array, Vec và Slice.
- Chứng minh chi phí khấu hao $O(1)$ của Vec và triệt tiêu tái cấp phát bằng `with_capacity` cùng `Box<[T]>`.
- Sử dụng thành thạo con trỏ béo `&[T]`, Deref Coercion và khớp mẫu lát cắt không sao chép dữ liệu.
- Áp dụng `split_at_mut`, `swap_remove`, `chunks_exact` và bố cục SoA để sửa tại chỗ an toàn, thân thiện cache.
- Nhận diện và xử lý đúng các lỗi biên dịch E0277, E0308, E0499, E0502, E0508 trên vùng nhớ liền kề.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy tưởng tượng bạn bước vào khu giữ đồ thông minh của một nhà ga tốc hành hiện đại, nơi có ba phương tiện cất giữ hành lý tương ứng với ba cấu trúc dữ liệu liền kề trong Rust:

```text
┌──────────────────────────────────────────────────────────────────────────────────┐
│            HÌNH TƯỢNG HÓA VÙNG NHỚ LIỀN KỀ: ARRAY, VECTOR VÀ SLICE               │
├──────────────────────────────────────────────────────────────────────────────────┤
│                                                                                  │
│ [1. ARRAY `[T; N]`: DÃY TỦ THÉP ĐÚC LIỀN KHỐI GẮN TƯỜNG (NGĂN XẾP STACK)]        │
│ ┌──────────┬──────────┬──────────┬──────────┬──────────┐                         │
│ │  Ngăn 0  │  Ngăn 1  │  Ngăn 2  │  Ngăn 3  │  Ngăn 4  │  • Kích thước chết `5`  │
│ │  [10 ms] │  [20 ms] │  [30 ms] │  [40 ms] │  [50 ms] │  • Cố định lúc biên dịch│
│ └──────────┴──────────┴──────────┴──────────┴──────────┘  • Mở trực tiếp O(1)    │
│                                                                                  │
│ [2. VECTOR `Vec<T>`: VALI KÉO MỞ RỘNG TRONG KHO TỰ DO (VÙNG NHỚ HEAP)]           │
│ Thẻ giữ đồ (24B trên Stack)         Khoang chứa liền kề trên Heap                │
│ ┌────────────────────┐             ┌─────┬─────┬─────┬───────┬───────┬───────┐   │
│ │ ptr: địa chỉ 0x5000├────────────►│ 10  │ 20  │ 30  │ Trống │ Trống │ Trống │   │
│ │ len: 3 | cap: 6    │             └─────┴─────┴─────┴───────┴───────┴───────┘   │
│ └────────────────────┘             • Đầy 6 ngăn -> xin vali to gấp đôi (12 ngăn) │
│                                                                                  │
│ [3. SLICE `&[T]`: KHUNG KÍNH SOI CÙNG THƯỚC ĐO ĐỘ DÀI (CON TRỎ BÉO 16 BYTE)]     │
│                     │◄────── lát cắt `&[1..4]` ───────►│                         │
│                     ┌──────────┬──────────┬──────────┐                           │
│                     │  Ngăn 1  │  Ngăn 2  │  Ngăn 3  │  • Trỏ thẳng vào dữ liệu  │
│                     │  [20 ms] │  [30 ms] │  [40 ms] │  • Không sao chép đồ đạc  │
│                     └──────────┴──────────┴──────────┘  • Mang kèm độ dài = 3    │
└──────────────────────────────────────────────────────────────────────────────────┘
```

- **Mảng cố định (`[T; N]`) giống dãy tủ thép hàn chết vào tường**: Khi xây nhà ga, kiến trúc sư đúc sẵn đúng năm ngăn tủ sắt đặt liền kề nhau. Số lượng ngăn `5` là bản chất không thể tách rời của dãy tủ này: bạn không thể đột ngột gắn thêm ngăn thứ sáu hay cưa bớt ngăn thứ tư trong lúc nhà ga đang vận hành. Đổi lại, bạn không cần điền phiếu gửi kho hay chờ nhân viên cấp phát: cả dãy tủ nằm ngay trong khu vực thao tác tức thời (**Stack**), mọi ngăn đều nằm sát nhau đúng một bước chân cố định nên bước tới ngăn thứ `i` luôn tức thì trong thời gian hằng số $O(1)$.
- **Vector động (`Vec<T>`) giống chiếc vali co giãn kèm thẻ giữ đồ trên tay**: Khi lượng hành lý chưa biết trước, bạn cầm trên tay một **tấm thẻ giữ đồ nhỏ gọn cố định 24 byte** ghi ba thông tin: vị trí khoang vali dưới tầng hầm (**`ptr`**), số món đã xếp vào (**`len`**), và tổng sức chứa tối đa của khoang hiện tại (**`capacity`**). Khi khoang `capacity = 4` đã đầy mà bạn nhét thêm món thứ năm, nhân viên kho lập tức cấp một khoang rộng gấp đôi (`8` chỗ), chuyển toàn bộ bốn món cũ sang khoang mới, đặt món thứ năm vào và cập nhật lại địa chỉ mới trên tấm thẻ của bạn. Nếu ngay từ cửa ra vào bạn đã ước lượng mình mang `100` món và đặt trước khoang `100` chỗ (`with_capacity`), bạn chỉ cần sắp xếp đúng một lần duy nhất mà không phải chuyển khoang dọc đường.
- **Lát cắt (`&[T]`) giống khung kính soi kèm thước đo chiều dài**: Giả sử bạn muốn nhờ kiểm toán viên kiểm tra ba món đồ liên tiếp từ ngăn số `1` đến ngăn số `3`. Thay vì bê cả dãy tủ sắt nặng nề hay sao chép toàn bộ đồ sang một chiếc vali mới, bạn chỉ trao cho họ một chiếc **khung kính soi 16 byte** gồm đúng hai thông tin: điểm bắt đầu (`ptr` trỏ tới ngăn `1`) và số ngăn được phép nhìn (`len = 3`). Khung kính này không quan tâm bên dưới là tủ gắn tường (`[T; N]`) hay vali trong hầm (`Vec<T>`); nó dùng chung được cho cả hai, hoàn toàn không tốn chi phí nhân bản dữ liệu, và khóa chặt người kiểm toán bên trong phạm vi `len = 3` để không bao giờ nhìn trộm sang ngăn số `4` của hành khách khác.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Phần cứng CPU, Dòng Cache 64 byte, Cục bộ Không gian & Bố cục AoS vs SoA

Tại sao lập trình viên hệ thống luôn ưu tiên vùng nhớ liền kề thay vì phân tán từng đối tượng trên Heap? Câu trả lời không nằm ở lý thuyết ngôn ngữ mà nằm ở **chênh lệch độ trễ vật lý ba bậc độ lớn** bên trong phần cứng máy tính hiện đại (chi tiết phân tích sâu thêm ở [Chương 80](./chuong_80.md)):

| Tầng lưu trữ phần cứng | Độ trễ truy cập điển hình | Dung lượng điển hình | Đơn vị truyền tải & Đặc tính |
|---|---|---|---|
| **Thanh ghi CPU (*Registers*)** | `< 1 ns` (0–1 chu kỳ) | Vài trăm byte | Xử lý trực tiếp bởi ALU/SIMD ngay trong nhân CPU |
| **Bộ nhớ đệm L1 (`L1 d-cache`)** | `~1 ns` (~3–4 chu kỳ) | `32–64 KB` / nhân | Nạp theo **dòng cache 64 byte** (*cache line*) |
| **Bộ nhớ đệm L2 / L3** | `~4 ns` / `~12–15 ns` | `512 KB–2 MB` / `16–64 MB` | L2 riêng từng nhân; L3 chia sẻ chung mọi nhân |
| **Bộ nhớ chính RAM (*DRAM*)** | `~60–100 ns` (~200–300 chu kỳ) | Nhiều gigabyte | Chậm hơn L1 gần `100` lần; nút thắt băng thông chính |

Điểm quyết định là **CPU không bao giờ đọc đơn lẻ 4 byte của một số `i32` từ RAM**. Mỗi khi CPU cần đọc một địa chỉ chưa nằm trong bộ nhớ đệm, bộ điều khiển bộ nhớ sẽ kéo nguyên một khối **64 byte** liên tiếp nhau — gọi là một **Dòng Cache (*Cache Line*)** — từ RAM đưa lên L1/L2. Kéo theo đó là hai cơ chế phần cứng cốt lõi:

1. **Tính cục bộ không gian (*Spatial Locality*)**: Khi bạn đọc phần tử `arr[0]` tại địa chỉ `0x1000`, dòng cache 64 byte lập tức nạp sẵn cả `arr[0]` cho tới `arr[15]` (với `i32` 4 byte) vào L1 cache. Mười lăm phép đọc kế tiếp (`arr[1]` đến `arr[15]`) đều trúng đích L1 với độ trễ chỉ ~1 ns mà không hề phải đợi RAM! Ngược lại, trong một danh sách liên kết ở [Chương 27](./chuong_27.md), mỗi nút nằm tại một địa chỉ ngẫu nhiên trên Heap cách nhau hàng kilobyte hoặc megabyte: mỗi lần nhảy theo con trỏ `next` lại kéo một dòng cache mới 64 byte nhưng chỉ dùng đúng vài byte dữ liệu rồi bỏ phí phần còn lại.
2. **Bộ nạp trước phần cứng (*Hardware Stride Prefetcher*)**: Khi bộ xử lý nhận thấy chuỗi địa chỉ đọc tăng đều đặn theo bước nhảy hằng số (ví dụ `0x1000`, `0x1040`, `0x1080`...), mạch phần cứng tự động dự đoán và nạp trước các dòng cache tiếp theo lên L2/L1 *song song* với lúc ALU đang tính toán các phần tử hiện tại, gần như che khuất hoàn toàn độ trễ RAM. Nếu chuỗi truy cập phải chờ giải tham chiếu con trỏ phụ thuộc (*pointer chasing*: phải đọc xong nút `k` mới biết địa chỉ nút `k + 1`), bộ nạp trước hoàn toàn bó tay.

Tuy nhiên, vùng nhớ liền kề vẫn có thể bị giảm sút mật độ cache nghiêm trọng nếu bạn thiết kế cấu trúc dữ liệu không cẩn thận. Hãy xét bài toán tổng hợp trường `metric: i64` từ một triệu bản ghi `Sample` (`ts_ms: u64`, `metric: i64`, `flags: u8`) trong crate `ch26`:

```text
SO SÁNH MẬT ĐỘ DÒNG CACHE 64 BYTE: AoS (Array of Structs) vs SoA (Structure of Arrays)

[A] Bố cục AoS: `Vec<Sample>` (kích thước mỗi `Sample` = 24 byte gồm 7 byte đệm căn lề!)
    Dòng cache #1 (64 byte):
    ┌───────────────────────┬───────────────────────┬────────────────────┐
    │ Sample[0] (24 byte)   │ Sample[1] (24 byte)   │ 16 byte đầu Smp[2] │
    │ ts | metric | flg|pad │ ts | metric | flg|pad │ (vắt qua dòng #2!) │
    └───────────────────────┴───────────────────────┴────────────────────┘
    -> Mỗi dòng cache 64 byte chỉ chứa trọn vẹn ~2,6 bản ghi `Sample`!
    -> Khi chỉ cộng trường `metric`, 16 byte `ts_ms`, `flags` và `padding` vẫn chiếm 2/3 cache!

[B] Bố cục SoA: `SoaBatch` (3 vector song song: `Vec<u64>`, `Vec<i64>`, `Vec<u8>`)
    Dòng cache #1 của riêng mảng `metrics: Vec<i64>` (64 byte):
    ┌──────┬──────┬──────┬──────┬──────┬──────┬──────┬──────┐
    │ m[0] │ m[1] │ m[2] │ m[3] │ m[4] │ m[5] │ m[6] │ m[7] │  (8 byte/phần tử)
    └──────┴──────┴──────┴──────┴──────┴──────┴──────┴──────┘
    -> Mỗi dòng cache 64 byte gói TRỌN VẸN 8 giá trị `metric` liền kề (tăng mật độ 3 lần)!
    -> Dữ liệu siêu đặc vừa khớp thanh ghi SIMD AVX2/NEON để cộng 4 hoặc 8 số cùng 1 lệnh!
```

Chú ý chi tiết **căn lề bộ nhớ (*alignment & padding*)** ở sơ đồ `[A]`: kiểu `Sample` gồm `ts_ms: u64` (`8` byte, align `8`), `metric: i64` (`8` byte, align `8`) và `flags: u8` (`1` byte, align `1`). Tổng kích thước thô là `8 + 8 + 1 = 17` byte, nhưng vì phần tử kế tiếp trong mảng liền kề phải bắt đầu ở bội số của `align_of::<Sample>() = 8`, trình biên dịch buộc phải chèn thêm **7 byte đệm (*padding*)** vào cuối mỗi `Sample`, nâng `size_of::<Sample>()` lên **24 byte**. Khi quét chỉ riêng trường `metric` trên bố cục **AoS** (*Array of Structs*), hai phần ba băng thông cache bị lãng phí để tải `ts_ms`, `flags` và 7 byte đệm vô ích. Chuyển sang bố cục **SoA** (*Structure of Arrays* — tách riêng `timestamps: Vec<u64>`, `metrics: Vec<i64>`, `flags: Vec<u8>` như `SoaBatch` trong `ch26`, hoặc nền tảng *ECS* ở [Chương 68](./chuong_68.md) và *DataFrame* ở [Chương 58](./chuong_58.md)) giúp thu hẹp dung lượng cache cần quét xuống còn đúng `1/3` và mở khóa toàn diện khả năng vector hóa SIMD.

---

### 2. Mảng tĩnh `[T; N]` trên Ngăn xếp, Const Generics & Bẫy Khởi tạo

Trong Rust, mảng cố định mang kiểu `[T; N]`, trong đó **`N` là một hằng số nguyên `usize` được đóng cứng vào chính hệ thống kiểu dữ liệu lúc biên dịch**. Hệ quả đầu tiên và quan trọng nhất đối với người chuyển từ C hay Python sang là: `[i32; 4]` và `[i32; 5]` là **hai kiểu dữ liệu hoàn toàn khác nhau**, không thể gán cho nhau hay truyền thay thế nhau vào một hàm yêu cầu tham số `[i32; 4]`.

Về mặt vật lý, các phần tử của `[T; N]` nằm nối đuôi nhau liên tục trên khung ngăn xếp (*Stack frame*) hiện tại với kích thước cố định `N * size_of::<T>()` (bằng `0` nếu `N == 0` hoặc `T` là kiểu rỗng kích thước không). Khi đọc `arr[i]`, bộ xử lý tính địa chỉ vật lý theo công thức bước nhảy hằng số:

$$\text{Địa chỉ}(i) = \text{Địa chỉ gốc} + i \times \text{size\_of}\langle T \rangle$$

Tuy nhiên, mảng tĩnh trong Rust ẩn chứa ba cạm bẫy kỹ thuật cực kỳ phổ biến mà bạn phải làm chủ trước khi dùng vào sản xuất:

1. **Cú pháp lặp `[val; N]` đòi hỏi `T: Copy` — và hai cách sửa chuẩn Rust 2024**:
   Khi viết `[0u64; 16]`, kiểu `u64` cài đặt trait `Copy` nên Rust chỉ việc nhân bản bit `0` sang 16 ô nhớ một cách tầm thường. Nhưng nếu viết `let labels = [String::new(); 3];`, trình biên dịch lập tức báo lỗi **`E0277`** (*the trait bound `String: Copy` is not satisfied*)! Lý do rất hợp lý: nếu cho phép sao chép cạn một `String` ra 3 bản sao giống hệt nhau trên Stack, cả 3 phần tử sẽ cùng giữ chung một con trỏ Heap và gây thảm họa *Double Free* khi ra khỏi phạm vi. Trong Rust 2024, bạn có hai giải pháp chuẩn mực sạch sẽ không cần `.clone()` rườm rà:
   - Dùng **khối hằng nội tuyến (`inline const`)**: `[const { String::new() }; 3]`, báo hiệu cho trình biên dịch đánh giá biểu thức hằng một cách độc lập để tạo `3` giá trị sở hữu tách biệt (yêu cầu biểu thức khởi tạo là `const`).
   - Dùng **`std::array::from_fn(|idx| ...)`**: Nhận vào một closure sinh từng phần tử theo chỉ số `idx`, hoạt động được cả với giá trị tính toán lúc chạy (như `format!("Khu-{idx}")` hay cấu trúc phụ thuộc tham số động) mà không hề cần `T: Copy` hay cấp phát `Vec` tạm!
2. **Không thể di chuyển (*move*) một phần tử không `Copy` ra khỏi mảng bằng chỉ số (`E0508`)**:
   Nếu bạn có `let names = [String::from("An"), String::from("Bình")];` và viết `let first = names[0];`, `rustc` sẽ chặn ngay bằng lỗi **`E0508`** (*cannot move out of type `[String; 2]`, a non-copy array*). Vì sao? Bởi vì nếu chỉ ô `names[0]` bị rút quyền sở hữu đi nơi khác còn ô `names[1]` vẫn sống, lúc mảng `names` ra khỏi phạm vi thì Rust không thể ghi nhớ ở trạng thái tĩnh xem ô nào trong mảng còn cần gọi `Drop` hay không (ngoại trừ việc tách rời toàn bộ mảng bằng phá cấu trúc `let [first, second] = names;`). Khi chỉ muốn rút một phần tử ra mà giữ mảng nguyên vẹn, bạn có thể mượn `&names[0]`, gọi `std::mem::take(&mut names[0])` (thế bằng `String::new()`), hoặc tiêu thụ cả mảng bằng `names.into_iter()`.
3. **Cạm bẫy Tràn Ngăn xếp (*Stack Overflow*) và Sức mạnh của *Const Generics***:
   Ngăn xếp của mỗi luồng hệ điều hành thường chỉ được giới hạn khoảng **2 MB đến 8 MB**. Nếu bạn ngây thơ khai báo `let buf = [0u8; 10_000_000];` trên Stack, chương trình biên dịch thành công nhưng **sập ngay lập tức lúc chạy với tín hiệu `SIGSEGV` / stack overflow** ngay khi hàm được gọi! Mọi vùng đệm lớn hàng trăm kilobyte trở lên bắt buộc phải đẩy lên Heap thông qua `vec![0u8; 10_000_000]` hoặc `Box::new([0u8; ...])`. Ngược lại, đối với các cấu trúc kích thước nhỏ cố định như bộ đếm tần suất 4 ngăn hay 16 ngăn `FixedHistogram<const N: usize>` trong `ch26`, việc dùng **Const Generics (`const N: usize`)** cho phép viết một cấu trúc tổng quát duy nhất chứa `[u64; N]` nằm trọn trên Stack, đạt tốc độ `0` cấp phát Heap và tự động cài được `Copy` để sao chép ảnh chụp nhanh gọn!

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Quan sát bốn khai báo mảng tĩnh dưới đây và dự đoán dòng nào biên dịch thành công, dòng nào bị trình biên dịch `rustc` chặn kèm mã lỗi cụ thể nào:

```rust,ignore
fn inspect_arrays() {
    let a: [i32; 4] = [1, 2, 3, 4, 5];                    // (1)
    let b = [String::new(); 3];                           // (2)
    let c: [String; 3] = [const { String::new() }; 3];    // (3)
    let names = [String::from("A"), String::from("B")];
    let first = names[0];                                 // (4)
    println!("{:?} {:?}", c.len(), first);
}
```

- **Phân tích**:
  - **Dòng `(1)` BỊ CHẶN với lỗi `E0308` (*mismatched types*)**: Độ dài `N` là một phần của kiểu dữ liệu trong Rust. Vế trái đòi `[i32; 4]`, trong khi vế phải tạo `[i32; 5]` — hai kiểu hoàn toàn không tương thích.
  - **Dòng `(2)` BỊ CHẶN với lỗi `E0277` (*`String: Copy` is not satisfied*)**: Cú pháp `[expr; 3]` yêu cầu `expr` phải có kiểu `Copy` (hoặc bọc trong `const { ... }`) để nhân bản giá trị cho 3 ô nhớ.
  - **Dòng `(3)` HỢP LỆ**: Rust 2024 hỗ trợ inline `const { String::new() }`, đánh giá hàm tạo `const fn` độc lập cho từng phần tử mà không cần `String` phải cài `Copy`. (Nếu giá trị phụ thuộc biến lúc chạy, thay bằng `std::array::from_fn(|i| ...)`).
  - **Dòng `(4)` BỊ CHẶN với lỗi `E0508` (*cannot move out of type `[String; 2]`, a non-copy array*)**: Rút quyền sở hữu một phần tử đơn lẻ ra khỏi mảng qua chỉ số động `names[0]` sẽ để lại lỗ hổng chưa khởi tạo bên trong mảng khiến `Drop` cuối hàm không an toàn. Cần đổi thành `&names[0]`, `names[0].clone()`, `std::mem::take(&mut names[0])`, hoặc phá cấu trúc toàn bộ mảng `let [first, _second] = names;`.
</details>

---

### 3. Vector động `Vec<T>` — Cấu trúc Ba Từ Máy (`RawVec`), Tăng trưởng Khấu hao $O(1)$ & Giải phóng Dung lượng

Khi số lượng phần tử không thể cố định lúc biên dịch, `Vec<T>` trở thành cấu trúc lưu trữ chủ lực của Rust. Về bản chất, một biến `Vec<T>` nằm trên Stack luôn có kích thước cố định đúng **3 từ máy (`3 * size_of::<usize>()` = 24 byte trên kiến trúc 64-bit)**:

```text
MÔ HÌNH BỘ NHỚ `Vec<T>` vs `Box<[T]>` vs KIỂU RỖNG `Vec<()>` (KIẾN TRÚC 64-BIT)

[A] `let mut v: Vec<i32> = Vec::with_capacity(5);` (sau khi push 3 phần tử)
    STACK (24 byte cố định)                  HEAP (Vùng nhớ tự do: 5 * 4 = 20 byte)
    ┌───────────────┬────────┐               ┌────┬────┬────┬────────┬────────┐
    │ ptr (NonNull) │ 0x5000 ├──────────────►│ 10 │ 20 │ 30 │ [Rác]  │ [Rác]  │
    ├───────────────┼────────┤               └────┴────┴────┴────────┴────────┘
    │ cap (sức chứa)│   5    │                len = 3 ô đã khởi tạo (Drop khi hủy)
    ├───────────────┼────────┤                2 ô dư cuối là bộ nhớ chưa khởi tạo!
    │ len (độ dài)  │   3    │
    └───────────────┴────────┘

[B] Đóng băng bằng `let frozen: Box<[i32]> = v.into_boxed_slice();`
    STACK (CHỈ CÒN 16 BYTE!)                 HEAP (Co khít đúng 3 * 4 = 12 byte)
    ┌───────────────┬────────┐               ┌────┬────┬────┐
    │ ptr (NonNull) │ 0x6200 ├──────────────►│ 10 │ 20 │ 30 │  (0 byte dư thừa!)
    ├───────────────┼────────┤               └────┴────┴────┘
    │ len (độ dài)  │   3    │  -> Tiết kiệm 8 byte mỗi trường trong struct lồng nhau!
    └───────────────┴────────┘

[C] Trường hợp đặc biệt ZST: `let z: Vec<()> = Vec::new();`
    STACK (24 byte)                          HEAP: KHÔNG BAO GIỜ CẤP PHÁT!
    ┌───────────────┬──────────────────────┐
    │ ptr (dangling)│ 0x1 (căn lề align=1) │ -> push 10.000 lần vẫn 0 byte Heap!
    ├───────────────┼──────────────────────┤    `len` tăng bình thường như bộ đếm,
    │ cap           │ usize::MAX (2^64 - 1)│    nhưng không gọi allocator bao giờ.
    ├───────────────┼──────────────────────┤
    │ len           │   0 -> 10.000        │
    └───────────────┴──────────────────────┘
```

Có năm cơ chế bên trong bộ cấp phát `alloc::raw_vec::RawVec` mà kỹ sư Rust cần nắm thật chắc để tránh sai lầm khi tối ưu hiệu năng:

1. **Bước nhảy khởi đầu phụ thuộc kích thước phần tử (`size_of::<T>()`)**:
   Một ngộ nhận phổ biến là nghĩ rằng `Vec::new()` khởi đầu bằng cấp phát 1 ô nhớ hoặc `Vec` luôn bắt đầu ở sức chứa `4`. Thực tế, `Vec::new()` **không hề cấp phát Heap lúc khởi tạo** (`cap = 0`, `ptr` trỏ tới địa chỉ giả *dangling* được căn lề hợp lệ như `0x4` cho `i32`). Chỉ ở lần `push` đầu tiên, `RawVec` mới nhảy thẳng lên ngưỡng khởi đầu tối thiểu (*`MIN_NON_ZERO_CAP`*) phụ thuộc kích thước kiểu `T`:
   - Nếu `size_of::<T>() == 1` (ví dụ `Vec<u8>`, `Vec<bool>`): nhảy thẳng lên **`8`** rồi nhân đôi `8 -> 16 -> 32 -> 64...` để tránh lãng phí chi phí quản lý siêu dữ liệu của bộ cấp phát cho những khối vài byte nhỏ xíu.
   - Nếu `1 < size_of::<T>() <= 1024` (như `Vec<i32>`, `Vec<Sample>`): bắt đầu ở **`4`** rồi nhân đôi `4 -> 8 -> 16 -> 32 -> 64...`.
   - Nếu `size_of::<T>() > 1024`: bắt đầu ở **`1`** rồi nhân đôi để tránh chiếm dụng ngay nhiều kilobyte dư thừa.
2. **Chứng minh định lượng chi phí khấu hao $O(1)$ (*Amortized Cost*)**:
   Tại sao Rust (cũng như C++ `std::vector`) nhân đôi sức chứa thay vì cộng thêm một hằng số cố định như `+10` chỗ mỗi lần đầy? Hãy tính tổng số phần tử phải sao chép khi nạp $N = 2^k$ phần tử từ rỗng:
   - *Nếu tăng tuyến tính thêm $C$ ô mỗi lần đầy*: số lần tái cấp phát là $N/C$, tổng số phần tử phải sao chép là $C + 2C + 3C + \dots + N \approx \frac{N^2}{2C} = \Theta(N^2)$ — thảm họa cấp bậc bình phương!
   - *Khi nhân đôi ($1 \to 2 \to 4 \to \dots \to N$)*: tổng số phần tử từng bị sao chép qua toàn bộ vòng đời là $1 + 2 + 4 + \dots + N/2 = N - 1 < N$ (hoặc $\le 2N$ tùy mốc kết thúc). Chia tổng chi phí sao chép này cho $N$ thao tác `push`, mỗi phần tử chỉ gánh trung bình **chưa tới 2 lần sao chép** — một hằng số độc lập với $N$, tức chi phí khấu hao đúng bằng $O(1)$!
   Tuy nhiên, **khấu hao $O(1)$ không có nghĩa là từng thao tác `push` đơn lẻ luôn mất $O(1)$**: lần `push` chạm ngưỡng $2^{20}$ vẫn tạo ra một gai độ trễ $O(N)$ để di dời hàng megabyte. Vì vậy, trong các đường dẫn nóng như động cơ khớp lệnh hoặc thu thập telemetry, ta luôn dùng `Vec::with_capacity(n)`, `reserve(additional)`, hoặc bao bọc thành `BoundedBatchBuffer` từ chối tái cấp phát vượt trần như trong `code/ch26/src/main.rs`.
3. **Sự thật về `as_ptr()` vs `capacity()`: `realloc` tại chỗ**:
   Khi `Vec` gọi bộ cấp phát hệ thống (`realloc`) để tăng `capacity` từ `16` lên `32`, nếu vùng nhớ liền kề ngay phía sau khối cũ trên Heap tình cờ còn trống, bộ cấp phát sẽ **nới rộng khối nhớ ngay tại chỗ** mà không cần di dời dữ liệu hay đổi địa chỉ `as_ptr()`. Thực nghiệm trong `ch26` với `1.000` lần `push` `i32` cho thấy `capacity()` đổi đúng **9 lần** (`4 -> 8 -> 16 -> 32 -> 64 -> 128 -> 256 -> 512 -> 1024`), nhưng số lần địa chỉ `as_ptr()` thực sự chuyển nhà thường chỉ khoảng `5–7` lần! Do đó, muốn đo chính xác số lần tái cấp phát, luôn đo biến động của **`capacity()`** chứ không chỉ đếm biến động của `as_ptr()`.
4. **Thu hồi bộ nhớ dư thừa bằng `shrink_to_fit()` và đóng băng bằng `into_boxed_slice()`**:
   Xóa phần tử khỏi `Vec` (`pop`, `clear`, `truncate`, `drain`) **chỉ giảm `len` chứ tuyệt đối không tự trả lại `capacity` cho hệ điều hành**! Khi một vector từng phình lên `100.000` phần tử rồi được rút gọn về `5` phần tử, nó vẫn ôm nguyên khối Heap khổng lồ cho tới lúc bị hủy. Bạn có hai vũ khí để thu hồi:
   - `vec.shrink_to_fit()` (hoặc `vec.shrink_to(min_cap)`): yêu cầu bộ cấp phát co vùng đệm Heap lại sát `len` hiện tại (hoặc `min_cap`) nếu còn tiếp tục thêm/bớt sau này.
   - `vec.into_boxed_slice()` tạo ra **`Box<[T]>`**: nếu tập dữ liệu đã chốt xong kích thước và không bao giờ cần `push`/`pop` nữa (như danh sách cấu hình hoặc một lô sự kiện đã khóa sổ `BoundedBatchBuffer::freeze()`), chuyển sang `Box<[T]>` vừa cắt bỏ phần `capacity` thừa trên Heap vừa **thu nhỏ header trên Stack từ 24 byte xuống còn 16 byte** (`ptr` + `len`). Khi lưu hàng triệu bản ghi lồng vector bên trong, việc tiết kiệm 8 byte mỗi cấu trúc mang lại lợi ích bộ nhớ cực kỳ đáng kể.
5. **Xóa phần tử trên `Vec<T>`: `remove(i)` $O(N)$ vs `swap_remove(i)` $O(1)$ vs `retain()` $O(N)$**:

```text
SO SÁNH CHIẾN LƯỢC XÓA PHẦN TỬ TẠI CHỈ SỐ `i = 1` TRÊN `Vec`

Ban đầu: [ 10 | 20 | 30 | 40 | 50 ]   (xóa phần tử `20` tại chỉ số 1)
                 ▲

[1] `v.remove(1)` — Bảo toàn thứ tự, chi phí O(N):
    Phải dịch trái TẤT CẢ các phần tử phía sau (30, 40, 50) sang 1 ô!
    Kết quả: [ 10 | 30 | 40 | 50 ]
    CẢNH BÁO: Nếu bọc `remove(i)` trong vòng lặp xóa `k` phần tử -> thành O(N^2)!

[2] `v.swap_remove(1)` — Không giữ thứ tự, chi phí O(1):
    Bốc phần tử CUỐI CÙNG (`50`) đắp thẳng vào ô trống `1`, giảm `len` đi 1!
    Kết quả: [ 10 | 50 | 30 | 40 ]   (CHỈ TỐN ĐÚNG 1 LỆNH HOÁN ĐỔI!)

[3] `v.retain(|&x| x >= 30)` — Lọc toàn mảng trong ĐÚNG 1 lượt O(N):
    Duyệt con trỏ đọc & con trỏ ghi từ trái sang phải, chỉ ghi đè phần tử giữ lại.
    Bảo toàn thứ tự gốc mà không bao giờ rơi vào bẫy dịch chuyển O(N^2)!
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi sau dựa trên cơ chế nội bộ của `RawVec` và `Vec<T>`:
1. Nếu bạn đẩy `20` phần tử kiểu `u8` vào `Vec::<u8>::new()` so với `20` phần tử kiểu `i32` vào `Vec::<i32>::new()`, sức chứa `capacity()` cuối cùng của hai vector có giống nhau không?
2. Bạn có một `Vec<Sample>` gồm `100.000` phần tử, và chỉ cần xóa `10.000` phần tử không đạt ngưỡng mà **không quan tâm thứ tự còn lại**. Giữa vòng lặp `remove(i)`, `retain(...)`, và vòng lặp `swap_remove(i)`, đâu là lựa chọn nhanh nhất và cẩn thận lỗi chỉ số gì khi tự viết vòng lặp `swap_remove(i)`?
3. Với `let mut z = Vec::<()>::new(); z.push(());`, địa chỉ `z.as_ptr()` và `z.capacity()` mang giá trị bao nhiêu, và có byte Heap nào bị tiêu thụ không?

- **Phân tích**:
  1. **Khác nhau ở ngưỡng khởi đầu, nhưng ở mốc `20` đều dừng ở `32`**: `Vec<u8>` (kích thước `1` byte) nhảy từ `0 -> 8 -> 16 -> 32` (`3` lần cấp phát), còn `Vec<i32>` (`4` byte) nhảy `0 -> 4 -> 8 -> 16 -> 32` (`4` lần cấp phát). Khi số phần tử bằng `5`, `Vec<u8>` đã có `cap = 8` ngay từ đầu nên chưa phải tái cấp phát lần thứ hai, còn `Vec<i32>` vừa trải qua lần tái cấp phát từ `4 -> 8`.
  2. **Vòng lặp `swap_remove(i)` nhanh nhất khi không cần thứ tự** (hoặc `retain` nếu cần thứ tự, cũng chỉ mất `1` lượt $O(N)$), còn vòng lặp gọi `remove(i)` sẽ sụp đổ xuống $O(N^2)$ vì phải dịch đuôi mảng hàng chục nghìn lần. **Cạm bẫy kinh điển của `swap_remove(i)`**: khi phần tử cuối vừa được tráo vào vị trí `i`, **tuyệt đối KHÔNG được tăng biến đếm `i += 1` ngay trong nhánh vừa xóa**, vì phần tử mới chuyển từ cuối lên chưa từng được kiểm tra! Phải dùng vòng `while i < v.len()` và chỉ tăng `i += 1` khi phần tử ở vị trí `i` được giữ lại (như hàm `BoundedBatchBuffer::evict_below_unordered` trong `ch26`).
  3. **`z.capacity() == usize::MAX` và `z.as_ptr()` là con trỏ dangling căn lề `0x1`, tốn đúng `0` byte Heap**: Kiểu đơn vị `()` là một *Zero-Sized Type (ZST)* nên `Vec<()>` không bao giờ gọi bộ cấp phát hệ thống; chỉ riêng trường `len` trên Stack tăng lên như một bộ đếm an toàn.
</details>

---

### 4. Lát cắt (`&[T]` / `&mut [T]`), Con trỏ béo, Deref Coercion & Mô hình Quyền `R/W/O` (*Aquascope*)

Nếu `[T; N]` bị trói chặt vào kích thước tĩnh `N` còn `Vec<T>` gắn liền với quyền sở hữu trên Heap, thì **Lát cắt (`[T]`)** chính là mảnh ghép hợp nhất toàn bộ thế giới bộ nhớ liền kề trong Rust. Tuy nhiên, `[T]` là một **Kiểu kích thước động (*Dynamically Sized Type — DST*)** không cài đặt trait `Sized` ([Chương 12](./chuong_12.md)): trình biên dịch không biết `[i32]` tốn bao nhiêu byte nên bạn không thể truyền hoặc trả về giá trị trần `[i32]` theo giá trị (`fn f(x: [i32])` gây lỗi `E0277`). Thay vào đó, lát cắt luôn đi sau một lớp gián tiếp: phổ biến nhất là tham chiếu mượn **`&[T]`** / **`&mut [T]`**, hoặc con trỏ sở hữu **`Box<[T]>`**, **`Rc<[T]>`**, **`Arc<[T]>`**.

Khi đi qua tham chiếu `&[T]`, biến trên Stack là một **Con trỏ béo (*Fat Pointer*)** gồm đúng `2` từ máy (`16` byte trên hệ 64-bit):

- **Từ thứ nhất (`ptr: NonNull<T>`)**: Địa chỉ của phần tử đầu tiên trong lát cắt (có thể nằm trên Stack nếu cắt từ `[T; N]`, nằm trên Heap nếu cắt từ `Vec<T>` / `Box<[T]>`, hoặc nằm trong phân đoạn tĩnh `.rodata` của tệp nhị phân nếu là hằng `&'static [T]`).
- **Từ thứ hai (`len: usize`)**: Số lượng phần tử nằm trong cửa sổ lát cắt. (Đáng chú ý, kiểu chuỗi mượn **`&str`** thực chất có biểu diễn nhị phân giống hệt **`&[u8]`** — một con trỏ béo 16 byte trỏ vào dãy byte liền kề kèm cam kết bất biến UTF-8 hợp lệ!).

#### Cơ chế *Deref Coercion* & *Unsized Coercion*

Tại sao hàm `pub fn sum_slice(data: &[i32]) -> i64` nhận tham số `&[i32]` lại chấp nhận mượt mà cả ba lời gọi: `sum_slice(&static_array)` (`&[i32; 5]`), `sum_slice(&growing_vec)` (`&Vec<i32>`), lẫn `sum_slice(&growing_vec[1..4])` (`&[i32]`) mà không cần lập trình viên phải viết ép kiểu dài dòng?

Đằng sau phép màu này là hai cơ chế tự động hoàn toàn không tốn chi phí lúc chạy của trình biên dịch Rust:
1. **Ép kiểu Deref (*Deref Coercion*)**: `Vec<T>` cài đặt `impl<T> Deref for Vec<T> { type Target = [T]; }` (và `DerefMut` cho `&mut [T]`). Bất cứ khi nào bạn truyền `&Vec<T>` vào nơi mong đợi `&[T]`, `rustc` tự động chèn lời gọi `Vec::deref` để đóng gói `(self.as_ptr(), self.len())` thành con trỏ béo `&[T]` ngay trong thanh ghi CPU.
2. **Ép kiểu phi kích thước (*Unsized Coercion*)**: Kiểu `&[T; N]` biết sẵn chiều dài `N` lúc biên dịch tự động co giãn về con trỏ béo `&[T]` bằng cách gắn hằng số `N` làm thành phần `len` thứ hai của con trỏ béo.

Chính vì thế, **quy tắc vàng thiết kế API trong Rust** là: **luôn nhận `&[T]` cho tham số hàm chỉ đọc (và `&mut [T]` khi chỉ sửa phần tử), tuyệt đối không nhận `&Vec<T>`** (trình kiểm tra `clippy::ptr_arg` thậm chí sẽ cảnh báo nếu bạn lỡ viết `&Vec<T>`). Một hàm nhận `&Vec<T>` vừa bó hẹp người gọi phải cấp phát Heap nếu họ chỉ có mảng Stack `[T; N]`, vừa cấm người gọi truyền vào lát cắt con `&vec[2..10]`, lại còn bắt CPU giải tham chiếu qua hai tầng con trỏ!

#### Bố cục Quyền `R/W/O` (*Aquascope / Brown Model*): Chống *Iterator Invalidation* & Tách rời `&mut`

Hãy theo dõi biểu đồ quyền **Read (`R`) / Write (`W`) / Own (`O`)** theo phong cách *Aquascope* của Đại học Brown để hiểu tận gốc cách Rust vừa ngăn chặn thảm họa con trỏ lơ lửng kiểu C++ `std::vector`, vừa cho phép sửa song song hai nửa của cùng một vector thông qua `split_at_mut`:

```text
MÔ HÌNH QUYỀN R/W/O (AQUASCOPE / BROWN) TRÊN VÙNG NHỚ LIỀN KỀ

[KỊCH BẢN 1: CHẶN VÔ HIỆU HÓA LÁT CẮT KHI `Vec` TÁI CẤP PHÁT — LỖI `E0502`]

  let mut buf = vec![10, 20, 30];    // `buf`: R ✓  W ✓  O ✓  (Heap tại 0x5000, cap=3)
  let head = &buf[0..2];             // `buf`: R ✓  W ✗  O ✗  (Đóng băng quyền ghi `buf`!)
                                     // `head`: R ✓  O ✗      (Fat ptr: 0x5000, len=2)
  buf.push(40);  // ❌ BỊ TỪ CHỐI!
                 // `Vec::push(&mut self)` đòi quyền W trên `buf`, nhưng `buf` mất W!
                 // NẾU cho phép: Heap 0x5000 có thể bị giải phóng để dọn sang 0x9000,
                 // biến `head` (trỏ 0x5000) thành Use-After-Free chết người!
  println!("{:?}", head);            // `head` kết thúc vòng đời tại đây -> trả W & O cho `buf`!

[KỊCH BẢN 2: CHIA TÁCH ĐỘC QUYỀN BẰNG `split_at_mut(2)` — AN TOÀN 100% KHÔNG UNSAFE]

  let mut data = [1, 2, 3, 4];       // `data`: R ✓  W ✓  O ✓
  // Nếu viết `let l = &mut data[0..2]; let r = &mut data[2..4];` -> LỖI `E0499`!
  // Borrow checker xem `data` là MỘT đối tượng nguyên khối, chưa tự chứng minh 2 đoạn rời nhau.

  let (left, right) = data.split_at_mut(2);
  // `data`: R ✗  W ✗  O ✗ (tạm khóa cả mảng cha trong lúc mượn)
  // Heap/Stack được chia thành HAI lát cắt tách rời (*disjoint slices*):
  //   `left`  ──► [ 1 | 2 ]   (ptr=0x1000, len=2) : R ✓  W ✓  (độc quyền 2 ô đầu)
  //   `right` ──► [ 3 | 4 ]   (ptr=0x1008, len=2) : R ✓  W ✓  (độc quyền 2 ô cuối)
  left[0] += 10;   // ✅ Hợp lệ!
  right[0] += 20;  // ✅ Hợp lệ đồng thời vì hai vùng nhớ hoàn toàn rời nhau!
```

Tại Kịch bản 2, một câu hỏi thú vị thường được đặt ra: *Nếu trình kiểm tra mượn xem `data` là một nơi lưu trữ duy nhất và từ chối `&mut data[0..2]` cùng `&mut data[2..4]` (`E0499`), vậy làm thế nào `data.split_at_mut(2)` lại trả về hai `&mut [i32]` cùng sống song song được?* Câu trả lời là: bên trong thư viện chuẩn `core::slice`, phương thức `split_at_mut` dùng một khối `unsafe` tối thiểu đã được kiểm chứng toán học rằng phần tử `[0..mid]` và `[mid..len]` không bao giờ giao nhau về mặt địa chỉ byte, sau đó bọc toàn bộ sau một giao diện an toàn tuyệt đối! Nhờ các hàm chia tách chuẩn của thư viện chuẩn như `split_at_mut`, `split_first_mut`, `chunks_mut` và `chunks_exact_mut`, người lập trình ứng dụng Rust đạt trọn vẹn sức mạnh thao tác song song trên một bộ đệm liền kề mà giữ được **`#![forbid(unsafe_code)]`** 100%!

#### Kiểm tra biên, Triệt tiêu Kiểm tra Biên (*BCE*) & Khớp mẫu Lát cắt (*Slice Patterns*)

Mọi phép đánh chỉ số `slice[i]` trong Safe Rust đều kèm theo một bước kiểm tra biên `if i >= slice.len() { panic! }` lúc chạy. Điều này bảo vệ bạn tuyệt đối khỏi lỗ hổng đọc ngoài biên kiểu Heartbleed, nhưng sẽ làm chậm vòng lặp nóng hoặc ngăn LLVM tự động vector hóa SIMD nếu trình tối ưu hóa không thể chứng minh được `i < len` tại mọi bước lặp.

Để viết mã xử lý lát cắt vừa an toàn tuyệt đối vừa tối đa hóa **Triệt tiêu Kiểm tra Biên (*Bounds Check Elimination — BCE*)**, bạn có bốn công cụ mạnh mẽ sẵn có trong thư viện chuẩn:
1. **`slice.get(i)` / `slice.get(a..b)`**: Trả về `Option<&T>` / `Option<&[T]>` thay vì `panic!` khi chỉ số xuất phát từ đầu vào bên ngoài chưa tin cậy (như trong `FixedHistogram::record` của `ch26`).
2. **Duyệt qua Iterator hoặc `.as_chunks::<N>()` / `.windows(k)`**: Như đã chứng minh ở [Chương 16](./chuong_16.md), `.iter()` dùng cặp con trỏ nội bộ `(ptr, end)` loại bỏ hoàn toàn câu lệnh kiểm tra biên từ gốc; còn `samples.as_chunks::<4>()` (hàm `sum_exact_chunks_of_4` trong `ch26`) tách trực tiếp lát cắt thành `&[[i64; 4]]` kèm phần dư `&[i64]` ở cấp hệ thống kiểu, đảm bảo với bộ tối ưu hóa LLVM rằng mỗi `lane` có độ dài tĩnh đúng bằng `4` để xóa sạch toàn bộ bốn phép kiểm tra biên và ghép gọn thành thanh ghi vector SIMD (với kích thước chỉ biết lúc chạy, dùng `.chunks_exact(k)`)! Tương tự, `samples.windows(2)` hoặc vòng lặp lồng ghép `samples.iter().zip(samples[window_len..].iter())` trong `max_window_sum` trượt cửa sổ kích thước $K$ trong $O(N)$ mà không cần truy cập chỉ số ngẫu nhiên.
3. **Khớp mẫu lát cắt (*Slice Patterns*)**: Rust cho phép `match` trực tiếp lên hình dạng của lát cắt như `[]`, `[only]`, `[first, middle @ .., last]`, hoặc `[lh, lt @ ..]` (như hàm `merge_sorted_slices` trong `ch26`). Khi khớp nhánh `[lh, lt @ ..]`, trình biên dịch **đã kiểm chứng độ dài ngay tại phép so khớp `match`**, nên `lh` và `lt` hoàn toàn không tốn thêm bất kỳ kiểm tra biên nào bên trong thân nhánh!

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xem ba đoạn mã dùng lát cắt dưới đây và xác định lỗi biên dịch hoặc hành vi thực thi tương ứng:

```rust,ignore
fn test_slices() {
    let mut v = vec![10, 20, 30, 40];
    let first_two = &v[..2];
    v.clear();                                       // (1)
    println!("{:?}", first_two);

    let (left, right) = v.split_at_mut(2);           // (2)
    left[0] += right[1];

    let mut arr = [1, 2, 3, 4];
    let a = &mut arr[0..2];
    let b = &mut arr[2..4];                          // (3)
    a[0] = b[0];
}
```

- **Phân tích**:
  - **Vị trí `(1)` BỊ CHẶN với lỗi `E0502`**: `first_two` đang giữ quyền đọc mượn bất biến vào 2 phần tử đầu của `v`, nên quyền ghi `W` của `v` bị đóng băng. Lệnh `v.clear()` nhận `&mut self` đòi quyền `W` sẽ làm `len` tụt về `0` và có thể gọi `Drop` phần tử, khiến `first_two` trỏ vào vùng nhớ đã giải phóng nếu không bị Borrow Checker chặn lại.
  - **Vị trí `(2)` HỢP LỆ**: Sau khi `first_two` hết phạm vi sử dụng (nếu bỏ dòng `(1)` hoặc sửa thứ tự), `v.split_at_mut(2)` tách `v` thành hai lát cắt khả biến tách rời `&mut [i32]` trỏ vào `[0..2]` và `[2..4]`, cho phép đọc `right[1]` và ghi vào `left[0]` cùng lúc một cách an toàn tuyệt đối.
  - **Vị trí `(3)` BỊ CHẶN với lỗi `E0499`**: Cú pháp đánh chỉ số liên tiếp `&mut arr[0..2]` rồi `&mut arr[2..4]` cùng mượn khả biến trên cùng một biến gốc `arr`. Vì chỉ số `0..2` và `2..4` có thể là biểu thức động lúc chạy, trình kiểm tra mượn từ chối đồng thời hai `&mut` trên cùng gốc `arr` và gợi ý ngay dùng `arr.split_at_mut(2)`.
</details>

---

### 5. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Để thấy rõ triết lý an toàn đi đôi với tốc độ phần cứng của Rust, hãy đối chiếu cách quản lý vùng nhớ liền kề trong **Rust 2024** với **C/C++** và nhóm ngôn ngữ có bộ thu gom rác như **Python / JavaScript / Go**:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Tính liền kề & Mật độ cache** | Mảng C `T[N]` và `std::vector<T>` lưu liền kề trực tiếp trên RAM, rất thân thiện cache | Python `list`: mảng con trỏ trỏ tới `PyObject` rải rác Heap (**kém cache**); Go `[]T` và JS `TypedArray` lưu liền kề | **`[T; N]`, `Vec<T>`, `&[T]` đều lưu dữ liệu phẳng liền kề trực tiếp**, hỗ trợ bố cục SoA đạt mật độ L1 tối đa |
| **Truyền tải kích thước & An toàn biên** | Con trỏ thô `T*` **mất độ dài** (nguy cơ Heartbleed / overflow); C++20 mới có `std::span` nhưng vẫn không có Borrow Checker | Có kèm độ dài và kiểm tra biên lúc chạy (ném exception hoặc panic); JS `Array` co giãn nhưng có thể bị mất tối ưu khi trộn kiểu | **Con trỏ béo `&[T]` (16 byte)** gắn chặt `(ptr, len)`; kiểm tra biên an toàn kết hợp **BCE / `chunks_exact` / slice patterns** |
| **Vô hiệu hóa con trỏ khi co giãn** | C++ `vector::push_back` **âm thầm vô hiệu hóa con trỏ/iterator cũ** $\rightarrow$ lỗi Use-After-Free lúc chạy | An toàn bộ nhớ nhờ GC, nhưng **cạm bẫy Go `slice`**: `append(s, x)` có thể ghi đè âm thầm vào mảng nền đang chia sẻ với lát cắt khác! | **Chặn 100% lúc biên dịch (`E0502`)**: không bao giờ vừa giữ lát cắt `&[T]` vừa gọi `Vec::push` hay sửa đổi làm dịch chuyển vùng đệm |
| **Thu hồi bộ nhớ & Ràng buộc truyền tham số** | Thủ công `shrink_to_fit()`; truyền `const vector<T>&` dễ trói người gọi vào Heap | Chờ bộ thu gom rác GC quét; Go có thể rò rỉ cả mảng nền khổng lồ nếu chỉ giữ 1 lát cắt nhỏ trỏ vào nó | **`into_boxed_slice()`** co Stack về 16B & trả slack; chuẩn mực nhận **`&[T]`** thống nhất cho Array, Vec, Box và sub-slice |
| **Chia tách sửa song song tại chỗ** | Tự chia con trỏ thô `ptr + mid`, dễ chồng lấn gây data race trong đa luồng | Không có cơ chế phân tách sở hữu độc quyền tĩnh giữa hai lát cắt con cùng một mảng | **`split_at_mut(mid)`** tạo hai `&mut [T]` rời nhau được kiểm chứng, tương thích đa luồng an toàn không `unsafe` |

#### Bốn Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Nhận `&Vec<T>` trong chữ ký hàm thay vì `&[T]`**:
   - ❌ **Đối mẫu**: Khai báo `fn process(items: &Vec<i64>)` khiến mọi hàm gọi phải sở hữu một `Vec` trên Heap dù dữ liệu vốn nằm sẵn trong mảng `[i64; 8]` trên Stack hay chỉ muốn truyền một đoạn `&v[10..20]` (gặp cảnh báo `clippy::ptr_arg` và buộc giải tham chiếu kép `&&` lúc chạy).
   - ✅ **Chuẩn mực**: Luôn khai báo `fn process(items: &[i64])` (hoặc `&mut [i64]` khi chỉ cần sửa giá trị phần tử); chỉ nhận `&mut Vec<T>` khi hàm thực sự cần thay đổi độ dài vector (`push`, `pop`, `retain`, `clear`).
2. **Gọi `Vec::new()` trong vòng lặp biết trước kích thước hoặc xóa nhiều phần tử bằng `remove(i)`**:
   - ❌ **Đối mẫu**: Dùng `Vec::new()` rồi đẩy `10.000` phần tử trong đường dẫn nóng gây ra hơn một chục lần tái cấp phát, hoặc viết `for i in ... { vec.remove(idx); }` biến tác vụ lọc thành thuật toán $O(N^2)$ dồn mảng lặp đi lặp lại.
   - ✅ **Chuẩn mực**: Dùng `Vec::with_capacity(n)` (hoặc `reserve_exact`) ngay khi biết hoặc ước lượng được quy mô; dùng `retain` / `retain_mut` cho phép lọc bảo toàn thứ tự trong 1 lượt $O(N)$, hoặc `swap_remove` khi không cần giữ thứ tự để đạt $O(1)$ mỗi lần xóa.
3. **Đánh chỉ số `slice[i]` lặp đi lặp lại trong vòng lặp nóng hoặc dùng `slice[i]` trên dữ liệu không tin cậy**:
   - ❌ **Đối mẫu**: Viết `slice[user_idx]` trực tiếp khiến chương trình sập `panic!` nếu người dùng gửi chỉ số sai; hoặc đánh chỉ số thủ công phức tạp khiến LLVM không thể chứng minh an toàn để xóa nhánh kiểm tra biên.
   - ✅ **Chuẩn mực**: Dùng `slice.get(idx)` trả `Option` ở ranh giới đầu vào, dùng `.iter()`, `.windows()`, `.chunks_exact(4)` hoặc khớp mẫu `[head, tail @ ..]` để trình biên dịch xóa bỏ kiểm tra biên và kích hoạt SIMD.
4. **Khởi tạo mảng `[T::new(); N]` trên kiểu không `Copy` hoặc đặt mảng khổng lồ trên Stack**:
   - ❌ **Đối mẫu**: Viết `[String::new(); 16]` dẫn tới `E0277`, hoặc tạo `let cache = [0u8; 8_000_000];` trên Stack gây tràn ngăn xếp sập tiến trình lúc chạy.
   - ✅ **Chuẩn mực**: Dùng `[const { String::new() }; 16]` hoặc `std::array::from_fn` cho mảng nhỏ không `Copy`; đẩy mọi mảng kích thước lớn hơn vài chục kilobyte lên Heap qua `vec![0u8; n]` hoặc `vec![...].into_boxed_slice()`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự biên dịch và chạy lần lượt `5` thí nghiệm độc lập dưới đây để kiểm chứng tận mắt từng quy luật phần cứng và bộ nhớ trước khi đi sâu vào kiến trúc crate `code/ch26/src/main.rs`:

### Thí nghiệm 1: Kiểm chứng địa chỉ vật lý liền kề & Khởi tạo an toàn mảng `[T; N]` không `Copy`

```rust
use std::array;
use std::mem::{align_of, size_of, size_of_val};

#[derive(Debug)]
struct NodeTag {
    id: String,
    slot: u16,
}

fn main() {
    // 1. Mảng tĩnh [i32; 5] trên Stack: mọi phần tử cách nhau đúng 4 byte
    let static_arr: [i32; 5] = [10, 20, 30, 40, 50];
    assert_eq!(size_of_val(&static_arr), 20);
    for pair in static_arr.windows(2) {
        let a = &raw const pair[0] as usize;
        let b = &raw const pair[1] as usize;
        assert_eq!(b - a, size_of::<i32>());
    }

    // 2. Khởi tạo mảng 4 phần tử chứa `String` (không Copy) bằng inline const và array::from_fn
    let empty_labels: [String; 3] = [const { String::new() }; 3];
    let dynamic_tags: [NodeTag; 4] = array::from_fn(|i| NodeTag {
        id: format!("NODE-{i:02}"),
        slot: i as u16,
    });

    assert_eq!(empty_labels.len(), 3);
    assert_eq!(dynamic_tags[2].id, "NODE-02");
    assert_eq!(dynamic_tags[2].slot, 2);
    assert_eq!(align_of::<NodeTag>(), 8);
    println!("Stack array contiguous stride = {}B; tags = {:?}", size_of::<i32>(), dynamic_tags);
}
```

### Thí nghiệm 2: Quỹ đạo tăng trưởng `Vec<i32>` vs `Vec<u8>` vs `Vec<()>`, `with_capacity` & Đóng băng `Box<[T]>`

```rust
use std::mem::size_of;

fn collect_cap_steps<T: Default>(count: usize) -> Vec<usize> {
    let mut v: Vec<T> = Vec::new();
    let mut caps = Vec::new();
    for _ in 0..count {
        v.push(T::default());
        if caps.last().copied() != Some(v.capacity()) {
            caps.push(v.capacity());
        }
    }
    caps
}

fn main() {
    // Vec<i32> khởi đầu ở 4, còn Vec<u8> khởi đầu ở 8 trong RawVec!
    let caps_i32 = collect_cap_steps::<i32>(33);
    let caps_u8 = collect_cap_steps::<u8>(33);
    assert_eq!(caps_i32, vec![4, 8, 16, 32, 64]);
    assert_eq!(caps_u8, vec![8, 16, 32, 64]);

    // Cấp phát trước bằng with_capacity triệt tiêu hoàn toàn chuyển nhà
    let mut pre = Vec::with_capacity(128);
    let ptr_start = pre.as_ptr();
    for x in 0..128 {
        pre.push(x);
    }
    assert_eq!(pre.as_ptr(), ptr_start);
    assert_eq!(pre.capacity(), 128);

    // Đóng băng thành Box<[i32]> thu nhỏ Stack header từ 24B -> 16B và xóa dung lượng dư
    pre.truncate(10);
    let frozen: Box<[i32]> = pre.into_boxed_slice();
    assert_eq!(frozen.len(), 10);
    assert_eq!(size_of::<Vec<i32>>(), 24);
    assert_eq!(size_of::<Box<[i32]>>(), 16);

    // Kiểu kích thước không ZST: cap = usize::MAX, 0 lần cấp phát Heap
    let mut zst: Vec<()> = Vec::new();
    let zst_ptr = zst.as_ptr();
    for _ in 0..1_000 {
        zst.push(());
    }
    assert_eq!(zst.capacity(), usize::MAX);
    assert_eq!(zst.as_ptr(), zst_ptr);
    println!("i32={caps_i32:?}, u8={caps_u8:?}, Box<[i32]>={}B", size_of::<Box<[i32]>>());
}
```

### Thí nghiệm 3: Quyền lực của Lát cắt `&[T]`, Deref Coercion, `get()` & Khớp mẫu Lát cắt

```rust
fn summarize_slice(data: &[i64]) -> Option<(i64, usize, i64)> {
    match data {
        [] => None,
        [only] => Some((*only, 1, *only)),
        [first, middle @ .., last] => {
            let total = first + middle.iter().sum::<i64>() + last;
            Some((*first, total as usize, *last))
        }
    }
}

fn main() {
    // Cùng một hàm `summarize_slice(&[i64])` dùng chung cho Array, Vec, Box<[i64]> và sub-slice!
    let stack_arr = [10i64, 20, 30, 40];
    let heap_vec = vec![5i64, 15, 25];
    let boxed: Box<[i64]> = vec![99i64].into_boxed_slice();

    assert_eq!(summarize_slice(&stack_arr), Some((10, 100, 40)));
    assert_eq!(summarize_slice(&heap_vec[1..]), Some((15, 40, 25)));
    assert_eq!(summarize_slice(&boxed), Some((99, 1, 99)));
    assert_eq!(summarize_slice(&[]), None);

    // Truy xuất an toàn bằng .get() trả Option thay vì panic
    assert_eq!(stack_arr.get(2), Some(&30));
    assert_eq!(stack_arr.get(99), None);
    println!("Deref Coercion & Slice Patterns verified!");
}
```

### Thí nghiệm 4: Chia tách độc quyền bằng `split_at_mut` và Xóa $O(1)$ với `swap_remove`

```rust
fn split_and_adjust(buf: &mut [i32], mid: usize, delta_left: i32, delta_right: i32) {
    let (left, right) = buf.split_at_mut(mid);
    for x in left {
        *x += delta_left;
    }
    for x in right {
        *x += delta_right;
    }
}

fn main() {
    let mut scores = [10, 20, 30, 40, 50];
    split_and_adjust(&mut scores, 2, 1, 100);
    assert_eq!(scores, [11, 21, 130, 140, 150]);

    // So sánh retain (giữ thứ tự) vs swap_remove (O(1) nhưng đổi thứ tự)
    let mut ordered = vec![5, 20, 3, 40, 8, 50];
    ordered.retain(|&x| x >= 20);
    assert_eq!(ordered, vec![20, 40, 50]);

    let mut fast = vec![5, 20, 3, 40, 8, 50];
    let mut i = 0;
    while i < fast.len() {
        if fast[i] < 20 {
            fast.swap_remove(i); // KHÔNG tăng `i` vì phần tử cuối vừa nhảy vào ô `i`!
        } else {
            i += 1;
        }
    }
    fast.sort();
    assert_eq!(fast, vec![20, 40, 50]);
    println!("split_at_mut={scores:?}, swap_remove_sorted={fast:?}");
}
```

### Thí nghiệm 5: `as_chunks::<4>()`, Cửa sổ trượt `windows(3)` & So sánh Mật độ Cache AoS vs SoA

```rust
#[derive(Clone, Copy)]
struct EventAoS {
    _ts: u64,
    value: i64,
    _flag: u8,
}

struct EventSoA {
    _ts: Vec<u64>,
    values: Vec<i64>,
    _flags: Vec<u8>,
}

fn sum_4_lanes(data: &[i64]) -> i64 {
    let (chunks, remainder) = data.as_chunks::<4>();
    let rem_sum: i64 = remainder.iter().sum();
    let mut lanes = [0i64; 4];
    for c in chunks {
        lanes[0] += c[0];
        lanes[1] += c[1];
        lanes[2] += c[2];
        lanes[3] += c[3];
    }
    lanes.iter().sum::<i64>() + rem_sum
}

fn main() {
    let values = vec![3, 7, 2, 9, 4, 1, 8, 5, 10];
    let peak_win3 = values.windows(3).map(|w| w.iter().sum::<i64>()).max().unwrap();
    assert_eq!(peak_win3, 23); // [8, 5, 10]
    assert_eq!(sum_4_lanes(&values), values.iter().sum());

    // Mật độ dữ liệu trên 1 dòng cache 64 byte: AoS = 24B/item vs SoA values = 8B/item
    assert_eq!(std::mem::size_of::<EventAoS>(), 24);
    let aos: Vec<EventAoS> = values
        .iter()
        .map(|&v| EventAoS { _ts: 1, value: v, _flag: 0 })
        .collect();
    let soa = EventSoA {
        _ts: vec![1; values.len()],
        values: values.clone(),
        _flags: vec![0; values.len()],
    };
    let aos_sum: i64 = aos.iter().map(|e| e.value).sum();
    assert_eq!(sum_4_lanes(&soa.values), aos_sum);
    println!(
        "peak_win3={peak_win3}, sum_4_lanes={}, AoS={}B vs SoA_val={}B",
        sum_4_lanes(&soa.values),
        std::mem::size_of::<EventAoS>(),
        std::mem::size_of::<i64>()
    );
}
```

> **Crate thực hành hoàn chỉnh (`code/ch26/src/main.rs`)**: Dự án chạy tất định ngoại tuyến thuần thư viện chuẩn `std`, khóa chặt an toàn bộ nhớ (`#![forbid(unsafe_code)]`), không chứa bất kỳ `#[allow(dead_code)]` hay cảnh báo biên dịch nào, kèm **`23` bài kiểm thử đơn vị (`t01`–`t23`)** kiểm chứng mọi bất biến bộ nhớ và xử lý lỗi biên. Bạn có thể chạy trực tiếp bằng `rustc --edition 2024 --test -D warnings -o /tmp/wf_ch26 code/ch26/src/main.rs && /tmp/wf_ch26` hoặc qua Workspace Cargo ở bước tổng hợp.

---

### Giải phẫu Kiến trúc Crate `ch26` & Bất biến Cần Kiểm chứng

Crate `code/ch26/src/main.rs` tái xuất hai hàm nền tảng `sum_slice` và `reverse_in_place` ngay tại gốc crate và tổ chức toàn bộ hệ thống lưu trữ liền kề thành hai mô-đun có ranh giới trách nhiệm rõ ràng:

1. **Mô-đun `layout` (Kiểm chứng Vật lý, Tăng trưởng `Vec<T>`, Mảng `Const Generic` & Thuật toán Lát cắt Zero-Copy)**:
   - `BufferError` chuẩn hóa bảy tình huống lỗi tường minh (`ZeroCapacity`, `ZeroWindow`, `ArithmeticOverflow`, `WindowTooLarge`, `CapacityOverflow`, `UnsortedInput`, `OutOfBounds`), cài đầy đủ `Display` và `std::error::Error` (`t08`, `t09`, `t11`, `t14`, `t23`).
   - `inspect_contiguous_stride<T>(&[T]) -> StrideReport` đo khoảng cách byte thực tế giữa hai phần tử liền kề trên Stack lẫn Heap bằng phép ép con trỏ an toàn `&raw const` (không `unsafe`) để chứng minh `stride == size_of::<T>()` (`t05`).
   - `trace_vec_growth(count, preallocate) -> GrowthReport` ghi nhận chuỗi mở rộng `capacity()` (`4 -> 8 -> 16 -> ... -> 1024`) và phân biệt cấp phát ban đầu với số lần di dời địa chỉ `as_ptr()` thực tế (`realloc` tại chỗ), chứng minh `with_capacity` đạt `0` tái cấp phát và `0` byte dư thừa (`t06`), đồng thời kiểm chứng hành vi không cấp phát của `Vec<()>` (`t07`) và thu hồi dung lượng bằng `shrink_to_fit` (`t21`).
   - `FixedHistogram<const N: usize>` gói `[u64; N]` trên Stack kèm kiểm tra biên qua `.get_mut()` không `panic!`, cho phép cộng dồn hai biểu đồ cùng kích thước `N` mà không tốn 1 byte Heap nào (`t08`).
   - Bộ năm thuật toán lát cắt không sao chép thừa: `sum_slice` & `reverse_in_place` (`t01`–`t04`), `max_window_sum` tìm cực đại cửa sổ trượt trong 1 lượt $O(N)$ dùng thanh ghi trung gian `i128` chống tràn phép trừ/cộng cục bộ và bắt tràn kết quả `ArithmeticOverflow` (`t09`), `partition_below_pivot` tách hai lát cắt khả biến rời nhau qua `split_at_mut` (`t10`), `merge_sorted_slices` kiểm tra bất biến sắp xếp trước khi trộn bằng một cấp phát `Vec::with_capacity` duy nhất kết hợp slice patterns `[head, tail @ ..]` (`t11`, `t22`), `binary_search_lower_bound` (`t12`), và `sum_exact_chunks_of_4` dùng `.as_chunks::<4>()` tối ưu cho SIMD (`t13`).
2. **Mô-đun `engine` (Kho Sự kiện Liền kề `BoundedBatchBuffer`, Đóng băng `Box<[Sample]>` & Cột `SoaBatch`)**:
   - `BoundedBatchBuffer` cam kết bất biến **không bao giờ tái cấp phát sau khởi tạo**: `with_capacity` chặn `0` (`ZeroCapacity`), `try_push` từ chối vượt trần bằng `CapacityOverflow` giúp con trỏ `buffer_ptr()` bất biến suốt vòng đời (`t14`).
   - `split_halves_mut` chia đôi vùng đệm khả biến qua `split_at_mut` để xử lý độc lập hai nửa (`t15`).
   - Đối chiếu trực tiếp `evict_below_unordered` (dùng `swap_remove` $O(1)$ không tăng chỉ số khi tráo) với `retain_ordered` (dùng `Vec::retain` một lượt $O(N)$ bảo toàn thứ tự) trên cùng tập dữ liệu đa tập (*multiset*) (`t16`, `t17`).
   - `freeze(self) -> Box<[Sample]>` chuyển `Vec<Sample>` thành lát cắt sở hữu bất biến, rút ngắn kích thước tiêu đề từ 24 byte xuống 16 byte và trả lại toàn bộ dung lượng thừa (`t18`, `t20`).
   - `SoaBatch` tách `Sample` (`24` byte AoS) thành ba vector cột liền kề (`Vec<u64>`, `Vec<i64>`, `Vec<u8>`) có độ dài đồng bộ, đạt độ tương đương kết quả tuyệt đối với AoS trong khi nén gấp 3 lần số lượng `metric` trên mỗi dòng cache 64 byte (`t19`, `t23`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Bảng dưới đây tổng hợp năm lỗi biên dịch kinh điển nhất khi thao tác với `[T; N]`, `Vec<T>` và `&[T]` trong Rust 2024:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn |
|---|---|---|---|
| **E0277** | `the size for values of type '[i32]' cannot be known at compilation time` hoặc `the trait bound 'String: Copy' is not satisfied` | Truyền trực tiếp kiểu DST `[T]` không có con trỏ bao bọc; hoặc dùng cú pháp lặp `[expr; N]` cho kiểu không cài `Copy` như `String`. | Đổi tham số thành lát cắt `&[T]` (hoặc `Box<[T]>`); khi khởi tạo mảng lặp, bọc trong `[const { ... }; N]` hoặc dùng `std::array::from_fn`. |
| **E0308** | `mismatched types` (`expected an array with a size of 4, found one with a size of 5`) | Chiều dài `N` là một phần cứng của kiểu `[T; N]`; mảng 4 phần tử và mảng 5 phần tử là hai kiểu khác nhau hoàn toàn. | Đổi chữ ký hàm nhận `&[T]` để chấp nhận mọi độ dài, hoặc dùng tham số hằng tổng quát `const N: usize`. |
| **E0502** | `cannot borrow 'buf' as mutable because it is also borrowed as immutable` | Đang giữ một lát cắt `&buf[..]` hay `&buf[0]` mà lại gọi `.push()`, `.clear()`, `.remove()` lên `buf` — có nguy cơ tái cấp phát tạo *dangling pointer*. | Đọc xong lát cắt hoặc sao chép giá trị cần thiết trước khi gọi phương thức làm thay đổi kích thước `Vec`. |
| **E0499** | `cannot borrow 'data' as mutable more than once at a time` | Tự cắt hai lát cắt khả biến `&mut data[0..2]` và `&mut data[2..4]` trên cùng một biến gốc; Borrow Checker không tự suy luận tính rời nhau qua biểu thức chỉ số. | Dùng `data.split_at_mut(mid)`, `split_first_mut()`, hoặc `.chunks_exact_mut(k)` của thư viện chuẩn. |
| **E0508** | `cannot move out of type '[String; 2]', a non-copy array` | Cố gắng di chuyển quyền sở hữu một phần tử không `Copy` ra khỏi mảng bằng chỉ số `arr[0]`, để lại ô nhớ trống khiến trình biên dịch không thể hủy mảng an toàn. | Chỉ mượn `&arr[0]`, nhân bản `arr[0].clone()`, tráo thế bằng `std::mem::take(&mut arr[0])`, hoặc tiêu thụ toàn mảng với `let [a, b] = arr;`. |

### Chẩn đoán Thực tế: Lỗi DST/Copy (`E0277`), Lệch kích thước Mảng (`E0308`), Vô hiệu hóa Lát cắt (`E0502`), Mượn `&mut` Kép (`E0499`) & Di chuyển Khỏi Mảng (`E0508`)

Đoạn mã minh họa lỗi bên dưới cố tình tổng hợp cả sáu vi phạm phổ biến nhất để quan sát phản ứng thực tế của trình biên dịch Rust 2024:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (minh họa trực tiếp E0277, E0308, E0502, E0499 và E0508):
fn take_unsized(s: [i32]) {}

fn fixed_mismatch() -> [i32; 4] {
    [1, 2, 3, 4, 5]
}

fn non_copy_repeat() {
    let _labels = [String::new(); 3];
}

fn slice_invalidated_by_push() {
    let mut buf = vec![10, 20, 30];
    let head = &buf[0..2];
    buf.push(40);
    println!("{:?}", head);
}

fn two_mut_slices() {
    let mut data = [1, 2, 3, 4];
    let left = &mut data[0..2];
    let right = &mut data[2..4];
    left[0] += 1;
    right[0] += 1;
}

fn move_from_array_index() {
    let names = [String::from("an"), String::from("binh")];
    let _first = names[0];
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0277]: the size for values of type `[i32]` cannot be known at compilation time
 --> src/main.rs:1:20
  |
1 | fn take_unsized(s: [i32]) {}
  |                    ^^^^^ doesn't have a size known at compile-time
  |
  = help: the trait `Sized` is not implemented for `[i32]`
help: function arguments must have a statically known size, borrowed slices always have a known size
  |
1 | fn take_unsized(s: &[i32]) {}
  |                    +

error[E0308]: mismatched types
 --> src/main.rs:4:5
  |
3 | fn fixed_mismatch() -> [i32; 4] {
  |                        -------- expected `[i32; 4]` because of return type
4 |     [1, 2, 3, 4, 5]
  |     ^^^^^^^^^^^^^^^ expected an array with a size of 4, found one with a size of 5

error[E0277]: the trait bound `String: Copy` is not satisfied
 --> src/main.rs:8:20
  |
8 |     let _labels = [String::new(); 3];
  |                    ^^^^^^^^^^^^^ the trait `Copy` is not implemented for `String`
  |
  = note: the `Copy` trait is required because this value will be copied for each element of the array
help: create an inline `const` block
  |
8 |     let _labels = [const { String::new() }; 3];
  |                    +++++++               +

error[E0502]: cannot borrow `buf` as mutable because it is also borrowed as immutable
  --> src/main.rs:14:5
   |
13 |     let head = &buf[0..2];
   |                 --- immutable borrow occurs here
14 |     buf.push(40);
   |     ^^^^^^^^^^^^ mutable borrow occurs here
15 |     println!("{:?}", head);
   |                      ---- immutable borrow later used here

error[E0499]: cannot borrow `data` as mutable more than once at a time
  --> src/main.rs:21:22
   |
20 |     let left = &mut data[0..2];
   |                     ---- first mutable borrow occurs here
21 |     let right = &mut data[2..4];
   |                      ^^^^ second mutable borrow occurs here
22 |     left[0] += 1;
   |     ------- first borrow later used here
   |
   = help: use `.split_at_mut(position)` to obtain two mutable non-overlapping sub-slices

error[E0508]: cannot move out of type `[String; 2]`, a non-copy array
  --> src/main.rs:28:18
   |
28 |     let _first = names[0];
   |                  ^^^^^^^^
   |                  |
   |                  cannot move out of here
   |                  move occurs because `names[_]` has type `String`, which does not implement the `Copy` trait
   |
help: consider borrowing here
   |
28 |     let _first = &names[0];
   |                  +
help: consider cloning the value if the performance cost is acceptable
   |
28 |     let _first = names[0].clone();
   |                          ++++++++
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Phần cứng ưu ái vùng nhớ liền kề**: Dữ liệu đặt nối tiếp trên RAM cho phép CPU kéo trọn dòng cache 64 byte và kích hoạt bộ nạp trước phần cứng; chuyển từ AoS sang SoA còn nhân mật độ dòng cache lên gấp nhiều lần và mở đường cho vector hóa SIMD.
2. **Mảng tĩnh `[T; N]` gắn liền với kích thước cố định**: Độ dài `N` nằm trong kiểu dữ liệu, sống trên Stack (`0` cấp phát Heap), hỗ trợ *Const Generics*, nhưng yêu cầu `[const { ... }; N]` hoặc `std::array::from_fn` cho kiểu không `Copy` và tránh mảng nhiều megabyte làm tràn Stack.
3. **Cơ chế tăng trưởng khấu hao $O(1)$ của `Vec<T>`**: Tiêu đề `24` byte `(ptr, len, cap)` điều khiển vùng đệm Heap với cấp số nhân (`4 -> 8 -> 16...` cho `i32`, `8 -> 16...` cho `u8`, và `0` cấp phát cho ZST); luôn tận dụng `with_capacity` cho đường dẫn nóng và `shrink_to_fit` / `into_boxed_slice()` khi chốt kích thước.
4. **Lát cắt `&[T]` / `&mut [T]` là cầu nối không chi phí**: Con trỏ béo `16` byte `(ptr, len)` chuẩn hóa giao tiếp cho `[T; N]`, `Vec<T>` và `Box<[T]>` qua *Deref Coercion*, bảo vệ ranh giới an toàn và kết hợp `.chunks_exact` / slice patterns để triệt tiêu kiểm tra biên.
5. **Quy tắc `R/W/O` ngăn vô hiệu hóa con trỏ tĩnh**: Borrow Checker chặn mọi thao tác co giãn làm hỏng lát cắt đang mượn (`E0502`), trong khi `split_at_mut` chia vùng nhớ liền kề thành nhiều lát cắt khả biến tách rời an toàn mà không cần một dòng `unsafe` nào.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Tổng hợp an toàn bằng Lát cắt & Cửa sổ trượt)**:
   Viết hai hàm nhận lát cắt `&[i32]` và `&[i64]`:
   - `max_of(data: &[i32]) -> Option<i32>` trả về phần tử lớn nhất hoặc `None` nếu lát cắt rỗng (không `panic!`).
   - `window_averages(samples: &[i64], window: usize) -> Vec<f64>` trả về trung bình cộng từng cửa sổ kích thước `window` bằng `.windows(window)` (trả về `Vec::new()` nếu `window == 0` hoặc `window > samples.len()`), cấp phát đúng `samples.len() - window + 1` chỗ từ đầu.
2. **Bài tập 2 (Trung bình — Đo đạc Tái cấp phát & Phân tách tại chỗ với `split_at_mut`)**:
   - Viết hàm `count_reallocations(preallocate: bool) -> (usize, usize, usize)` nạp `1.000` số chẵn từ `2..=2000` vào `Vec<u32>` bằng `Vec::new()` so với `Vec::with_capacity(1000)`, trả về `(số_lần_capacity_đổi, số_lần_ptr_đổi, capacity_cuối)`.
   - Viết hàm `partition_even_odd_in_place(data: &mut [i32]) -> (&mut [i32], &mut [i32])` đưa toàn bộ số chẵn về nửa đầu và số lẻ về nửa sau tại chỗ mà không cấp phát Heap, trả về hai lát cắt khả biến tách rời nhau qua `split_at_mut`.
3. **Bài tập 3 (Nâng cao — Tích hợp API `ch26`: Mô-đun `batch_pipeline`)**:
   Tạo một mô-đun `mod batch_pipeline` tích hợp trực tiếp với `layout` (`BufferError`, `FixedHistogram`, `max_window_sum`, `sum_exact_chunks_of_4`, `WindowPeak`) và `engine` (`Sample`, `BoundedBatchBuffer`, `SoaBatch`) trong `code/ch26/src/main.rs`:
   - Viết hàm `run_telemetry_stage(raw: &[Sample], cap: usize, min_metric: i64, window: usize) -> Result<StageReport, BufferError>` thực hiện: (1) nạp mẫu vào `BoundedBatchBuffer::with_capacity(cap)` qua `try_push`, (2) loại bỏ các mẫu dưới ngưỡng `min_metric` bằng `evict_below_unordered`, (3) phân loại số lượng mẫu giữ lại vào 4 ngăn mức độ trên Stack qua `FixedHistogram<4>`, (4) trích xuất `SoaBatch::from_aos`, tính tổng qua `sum_exact_chunks_of_4` và tìm `max_window_sum` trên lát cắt `soa.metrics()`, rồi (5) đóng băng bộ đệm sang `Box<[Sample]>` bất biến kích thước 16 byte.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `.iter().copied().max()` để nhận `Option<i32>` an toàn cho `max_of`. Với `window_averages`, kiểm tra `if window == 0 || window > samples.len() { return Vec::new(); }`, sau đó tính trước `let out_len = samples.len() - window + 1;`, tạo `Vec::with_capacity(out_len)` rồi duyệt `samples.windows(window)`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn max_of(data: &[i32]) -> Option<i32> {
    data.iter().copied().max()
}

pub fn window_averages(samples: &[i64], window: usize) -> Vec<f64> {
    if window == 0 || window > samples.len() {
        return Vec::new();
    }
    let out_len = samples.len() - window + 1;
    let mut out = Vec::with_capacity(out_len);
    for w in samples.windows(window) {
        let sum: i128 = w.iter().map(|&x| x as i128).sum();
        out.push(sum as f64 / window as f64);
    }
    out
}

fn main() {
    let arr = [10, 50, 30];
    assert_eq!(max_of(&arr), Some(50));
    let v = vec![-5, -1, -99];
    assert_eq!(max_of(&v), Some(-1));
    assert_eq!(max_of(&[]), None);

    let avgs = window_averages(&[10, 20, 30, 50], 2);
    assert_eq!(avgs, vec![15.0, 25.0, 40.0]);
    assert!(window_averages(&[1, 2], 0).is_empty());
    assert!(window_averages(&[1, 2], 5).is_empty());
    println!("max_of & window_averages hợp lệ: {:?}", avgs);
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Khi theo dõi `Vec::push`, kiểm tra `let had_heap = old_cap > 0;` *trước* khi cập nhật `old_cap = v.capacity();` để phân biệt lần cấp phát đầu tiên với các lần thực sự đổi địa chỉ dữ liệu cũ. Với `partition_even_odd_in_place`, duy trì con trỏ ghi `even_end` tăng dần mỗi khi thấy `data[i] % 2 == 0` rồi gọi `data.split_at_mut(even_end)`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn count_reallocations(preallocate: bool) -> (usize, usize, usize) {
    let mut v: Vec<u32> = if preallocate {
        Vec::with_capacity(1000)
    } else {
        Vec::new()
    };
    let mut old_cap = v.capacity();
    let mut old_ptr = v.as_ptr();
    let mut cap_changes = 0usize;
    let mut ptr_relocations = 0usize;

    for x in (2..=2000).step_by(2) {
        let had_heap = old_cap > 0;
        v.push(x);
        if v.capacity() != old_cap {
            cap_changes += 1;
            old_cap = v.capacity();
        }
        if v.as_ptr() != old_ptr {
            if had_heap {
                ptr_relocations += 1;
            }
            old_ptr = v.as_ptr();
        }
    }
    (cap_changes, ptr_relocations, v.capacity())
}

pub fn partition_even_odd_in_place(data: &mut [i32]) -> (&mut [i32], &mut [i32]) {
    let mut even_end = 0usize;
    for read in 0..data.len() {
        if data[read] % 2 == 0 {
            data.swap(even_end, read);
            even_end += 1;
        }
    }
    data.split_at_mut(even_end)
}

fn main() {
    let (caps_no, relocs_no, final_no) = count_reallocations(false);
    let (caps_pre, relocs_pre, final_pre) = count_reallocations(true);
    assert_eq!(caps_no, 9);
    assert_eq!(final_no, 1024);
    assert_eq!(caps_pre, 0);
    assert_eq!(relocs_pre, 0);
    assert_eq!(final_pre, 1000);
    assert!(relocs_no < caps_no);

    let mut nums = [7, 2, 9, 4, 6, 1, 8];
    let (evens, odds) = partition_even_odd_in_place(&mut nums);
    assert!(evens.iter().all(|x| x % 2 == 0));
    assert!(odds.iter().all(|x| x % 2 != 0));
    assert_eq!(evens.len(), 4);
    assert_eq!(odds.len(), 3);
    println!("Reallocs={caps_no}/{relocs_no} vs 0/0; evens={evens:?}, odds={odds:?}");
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Bên trong `mod batch_pipeline`, dùng `use super::engine::{BoundedBatchBuffer, Sample, SoaBatch};` và `use super::layout::{BufferError, FixedHistogram, WindowPeak, max_window_sum, sum_exact_chunks_of_4};`. Sau khi `evict_below_unordered`, dựng `SoaBatch::from_aos(buf.as_slice())` trước khi gọi `buf.freeze()` để lấy `Box<[Sample]>`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
mod batch_pipeline {
    use super::engine::{BoundedBatchBuffer, Sample, SoaBatch};
    use super::layout::{
        BufferError, FixedHistogram, WindowPeak, max_window_sum, sum_exact_chunks_of_4,
    };

    #[derive(Debug)]
    pub struct StageReport {
        pub evicted_count: usize,
        pub histogram: FixedHistogram<4>,
        pub total_metric: i64,
        pub peak_window: WindowPeak,
        pub frozen_batch: Box<[Sample]>,
    }

    pub fn run_telemetry_stage(
        raw: &[Sample],
        cap: usize,
        min_metric: i64,
        window: usize,
    ) -> Result<StageReport, BufferError> {
        let mut buf = BoundedBatchBuffer::with_capacity(cap)?;
        for &sample in raw {
            buf.try_push(sample)?;
        }

        let evicted_count = buf.evict_below_unordered(min_metric);

        let mut histogram = FixedHistogram::<4>::new();
        for sample in buf.as_slice() {
            let bucket = match sample.metric {
                ..0 => 0,
                0..50 => 1,
                50..100 => 2,
                100.. => 3,
            };
            histogram.record(bucket)?;
        }

        let soa = SoaBatch::from_aos(buf.as_slice());
        let (chunk_sum, rem) = sum_exact_chunks_of_4(soa.metrics());
        let total_metric = chunk_sum + rem.iter().sum::<i64>();
        let peak_window = max_window_sum(soa.metrics(), window)?;
        let frozen_batch = buf.freeze();

        Ok(StageReport {
            evicted_count,
            histogram,
            total_metric,
            peak_window,
            frozen_batch,
        })
    }
}

fn main() {
    use batch_pipeline::run_telemetry_stage;
    use engine::Sample;
    use layout::BufferError;

    let samples = [
        Sample { ts_ms: 1, metric: 10, flags: 1 },
        Sample { ts_ms: 2, metric: 40, flags: 1 },
        Sample { ts_ms: 3, metric: 80, flags: 2 },
        Sample { ts_ms: 4, metric: 120, flags: 1 },
        Sample { ts_ms: 5, metric: 5, flags: 0 },
        Sample { ts_ms: 6, metric: 90, flags: 1 },
    ];

    let report = run_telemetry_stage(&samples, 8, 25, 2).expect("giai đoạn chạy hợp lệ");
    assert_eq!(report.evicted_count, 2);
    assert_eq!(report.frozen_batch.len(), 4);
    assert_eq!(report.histogram.as_slice(), &[0, 1, 2, 1]);
    assert_eq!(report.total_metric, 40 + 80 + 120 + 90);
    assert!(report.peak_window.sum >= 200);

    // Kiểm chứng bảo vệ tràn dung lượng cứng
    assert!(matches!(
        run_telemetry_stage(&samples, 2, 0, 1),
        Err(BufferError::CapacityOverflow { capacity: 2, current_len: 2 })
    ));

    println!(
        "StageReport: retained={}, total={}, peak={:?}",
        report.frozen_batch.len(),
        report.total_metric,
        report.peak_window
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Thomas H. Cormen, Charles E. Leiserson, Ronald L. Rivest & Clifford Stein — *Introduction to Algorithms (CLRS)*, 4th ed. (MIT Press, 2022): Tiệm cận Big-O, Cấu trúc dữ liệu cơ bản, Bảng băm & Đồ thị.
2. Alexis Beingessner — *Learn Rust With Entirely Too Many Linked Lists* (<https://rust-unofficial.github.io/too-many-lists/>): sở hữu con trỏ thông minh `Box`, `Rc` và `RefCell`.
3. Rust Standard Library Docs — *`std::collections` (`VecDeque`, `BTreeMap`, `HashMap`)* (<https://doc.rust-lang.org/std/collections/>).
