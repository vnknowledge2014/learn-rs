# Chương 38: Tam đại hiểm họa tham nhũng bộ nhớ: Buffer Overflow, Use-After-Free & Format Strings (Memory Corruption: Buffer Overflow, UAF & Format Strings)

## Giới thiệu & Mục tiêu học tập

Trong lịch sử hơn năm thập kỷ của ngành kỹ nghệ phần mềm hệ thống, một dữ kiện thực nghiệm nhất quán đã buộc cả ngành công nghiệp bảo mật lẫn các hãng phần mềm lớn phải thay đổi hoàn toàn tư duy thiết kế ngôn ngữ: theo số liệu kiểm toán lỗ hổng dài hạn do **Microsoft Security Response Center (MSRC)** và **nhóm bảo mật Chromium của Google** công bố, **xấp xỉ `70%` toàn bộ các lỗ hổng bảo mật mức nghiêm trọng và khẩn cấp (CVE) trong mã nguồn C và C++ hàng năm đều bắt nguồn từ duy nhất một họ lỗi gốc: Tham nhũng Bộ nhớ (*Memory Corruption*)**. Những sự cố này không xuất hiện vì lập trình viên viết sai công thức nghiệp vụ hay quên kiểm tra quyền đăng nhập trên giao diện web; chúng nảy sinh ngay tại điểm giao cắt mong manh giữa **con trỏ bộ nhớ**, **ranh giới mảng** và **vòng đời cấp phát** trên thanh RAM.

Hãy nhìn vào ba thảm họa thực tế đã làm rung chuyển hạ tầng Internet toàn cầu, mỗi sự cố là gương mặt đại diện cho một nhánh của "Tam đại hiểm họa" mà chương này giải phẫu từ tầng phần cứng tới tầng trình biên dịch:

1. **Sự cố Tràn bộ đệm và Đọc vượt biên — Morris Worm (1988) tới Heartbleed (CVE-2014-0160)**: Năm 1988, sâu máy tính đầu tiên làm tê liệt một phần lớn mạng Internet sơ khai chỉ bằng cách gửi hơn `536` byte vào hàm `gets()` trong dịch vụ `fingerd`, tràn qua bộ đệm `512` byte trên ngăn xếp để ghi đè địa chỉ trả về và thực thi mã nạp từ xa. Hơn hai mươi lăm năm sau, tháng `4/2014`, lỗ hổng **Heartbleed** trong thư viện mật mã OpenSSL lại cho thấy mặt còn lại của cùng một lỗ hổng không gian: bộ đệm thông điệp nhịp tim (*Heartbeat*) chỉ nhận `1` byte dữ liệu thật nhưng khai báo độ dài phản hồi là `65.535` byte. Vì con trỏ `char *` trong C không mang theo độ dài thật của vùng nhớ đang trỏ, hàm `memcpy` ngoan ngoãn sao chép thêm hơn `64 KiB` bộ nhớ Heap lân cận trả về cho kẻ tấn công — làm lộ nguyên vẹn khóa bí mật TLS, mật khẩu người dùng và mã phiên đăng nhập của hàng trăm nghìn máy chủ trên toàn thế giới.
2. **Sự cố Sử dụng vùng nhớ sau giải phóng (Use-After-Free — UAF)**: Trong các trình duyệt web như Chromium, Firefox hay nhân hệ điều hành Linux, lớp lỗi chiếm tỷ trọng lớn nhất trong những năm gần đây không còn là tràn ngăn xếp cổ điển nữa mà là **UAF** trên vùng nhớ tự do (`Heap`). Khi một đối tượng phiên làm việc, phần tử DOM hoặc bộ mô tả tệp bị thu hồi bằng `free()` trong lúc một thành phần khác vẫn giữ lại bản sao con trỏ tới đúng địa chỉ đó, trình cấp phát hiện đại như `glibc ptmalloc2` (với hàng đợi LIFO `tcache` tối ưu bộ nhớ đệm CPU) sẽ cấp phát lại **chính xác ô nhớ vừa giải phóng** cho đối tượng kế tiếp. Kẻ tấn công chỉ cần tải lên một khối dữ liệu giả mạo có kích thước tương đương (*Heap Spraying*) để biến con trỏ cũ thành vũ khí ép CPU nhảy thẳng tới địa chỉ độc hại thông qua hiện tượng nhầm lẫn kiểu (*Type Confusion*).
3. **Sự cố Chuỗi định dạng (Format String — từ `wu-ftpd` CVE-2000-0573 tới dịch vụ nhật ký doanh nghiệp)**: Khi một lập trình viên viết `printf(user_input)` hoặc `syslog(LOG_INFO, msg)` bằng C thay vì `printf("%s", user_input)`, hàm có số lượng đối số biến thiên (*variadic function*) hoàn toàn không có siêu dữ liệu đếm số tham số thực sự được truyền vào. Chỉ bằng vài ký tự điều khiển như `%x`, `%p`, `%s` và đặc biệt là chỉ thị ghi ngược `%n`, kẻ tấn công ép hàm in tự động bước dọc qua các thanh ghi truyền tham số và các từ máy trên ngăn xếp để đánh cắp địa chỉ ngẫu nhiên ASLR, đọc trộm khóa bí mật, thậm chí **ghi giá trị tùy ý vào bất kỳ ô nhớ có quyền ghi nào**.

Tiếp nối bản đồ không gian địa chỉ ảo, khung ngăn xếp và vùng nhớ tự do ở [Chương 37](./chuong_37.md) cùng kiến thức nền về thanh ghi và Stack/Heap từ [Chương 05](./chuong_05.md), chương này bóc tách tận gốc rễ phần cứng, ABI và trình biên dịch của cả ba hiểm họa, đồng thời chứng minh cách bộ tứ lá chắn của **Rust 2024** — quy tắc sở hữu ([Chương 06](./chuong_06.md)), hệ thống vay mượn ([Chương 07](./chuong_07.md)), thời gian sống ([Chương 08](./chuong_08.md)), kiểu tùy chọn và xử lý lỗi tường minh ([Chương 10](./chuong_10.md)–[Chương 11](./chuong_11.md)), cùng lát cắt con trỏ béo ([Chương 26](./chuong_26.md)) và kho thế hệ an toàn ([Chương 27](./chuong_27.md)) — triệt tiêu trọn vẹn lớp lỗi này trước khi chúng kết nối sang tầng `unsafe` ở [Chương 39](./chuong_39.md), mô hình mối đe dọa ở [Chương 42](./chuong_42.md) và kỹ thuật khai thác nhị phân trong [Chương 98](./chuong_98.md). Bạn có thể đối chiếu thuật ngữ chuẩn xuyên suốt bài tại [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Giải phẫu cơ chế tràn bộ đệm trên Stack, Stack Canary và lỗi tràn số nguyên trước cấp phát.
- Phân tích Use-After-Free, Double Free và chiến lược tái sử dụng khe nhớ LIFO trên vùng nhớ Heap.
- Làm rõ cách hàm `printf` duyệt `va_list` để rò rỉ ngăn xếp và ghi tùy ý qua `%n`.
- Thiết kế lá chắn Rust 2024 bằng kiểm tra biên, kiểu tuyến tính, `GenerationalArena` và mẫu định dạng tĩnh.
- Kiểm chứng khả năng chặn đứng toàn bộ lớp lỗ hổng bằng `25` bài kiểm thử trong crate `ch38`.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để hình thành trực giác ngay lập tức trước khi đi vào địa chỉ hex và bảng byte, hãy ánh xạ cả ba lỗ hổng cùng ba biện pháp phòng thủ tương ứng của Rust sang ba tình huống quen thuộc trong đời sống hàng ngày:

```text
┌───────────────────────────────────────────────────────────────────────────────────────────┐
│           HÌNH TƯỢNG HÓA TAM ĐẠI HIỂM HỌA THAM NHŨNG BỘ NHỚ & LÁ CHẮN RUST                │
├───────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                           │
│ [1. BUFFER OVERFLOW vs KIỂM TRA BIÊN RUST]                                                │
│   Chiếc cốc 200 ml (buffer[16]) đặt sát cạnh chiếc Laptop (is_admin & Saved RIP)          │
│   ├─ C/C++ (`gets`/`strcpy`): Rót 500 ml không nắp chặn -> tràn ướt Laptop -> chập CPU!   │
│   └─ Rust (`SafeBufferManager`): Đo dung tích TRƯỚC KHI RÓT -> tràn? Từ chối (`Err`)!     │
│                                                                                           │
│ [2. USE-AFTER-FREE & DOUBLE FREE vs THẺ TỪ THẾ HỆ & QUYỀN SỞ HỮU]                         │
│   Thuê phòng số 5 (Heap slot #0) -> Trả phòng (`free`) nhưng lén giữ chìa cơ (`RawPtr`)   │
│   ├─ C/C++ (`tcache` LIFO): Khách VIP dọn vào ĐÚNG phòng #5 -> chìa cũ mở phăng vali!     │
│   └─ Rust (Ownership + `GenerationalArena`):                                              │
│      • Thẻ phòng 1 lần (`logout(self)`): trả phòng là thu hồi thẻ, cấm dùng lại (`E0382`) │
│      • Thẻ từ đổi mã (`generation: 1 -> 2`): quẹt thẻ cũ thế hệ 1 -> khóa từ chối ngay!   │
│                                                                                           │
│ [3. FORMAT STRING vs MẪU ĐỊNH DẠNG BIÊN DỊCH TĨNH]                                        │
│   Phiếu gọi món có ô Tên khách: kẻ gian ghi `"%x %x %s %6$n"`                             │
│   ├─ C (`printf(input)`): Anh bồi bàn đọc nhầm mã `%` thành lệnh móc túi đọc sổ két!      │
│   └─ Rust (`println!("{}", input)`): Loa chỉ đọc nguyên văn từng chữ, không diễn giải!    │
└───────────────────────────────────────────────────────────────────────────────────────────┘
```

### 1. Rót nước tràn cốc làm chập bo mạch Laptop (Buffer Overflow)

Hãy hình dung trên bàn làm việc của bạn có một chiếc cốc nhỏ dung tích `200` mililit (tương đương vùng đệm mảng ký tự cố định trên Stack), đặt sát ngay bên cạnh một chiếc máy tính xách tay đang mở chứa tài liệu mật tối quan trọng (tương đương biến trạng thái phân quyền `is_admin` và địa chỉ trả về `Saved RIP` của hàm đang chạy). Khi người dùng thông thường chỉ rót `120` mililit nước vào cốc, mọi thứ nằm gọn trong phạm vi thành cốc và mặt bàn hoàn toàn khô ráo. Nhưng nếu chiếc bình rót không có vạch đo thể tích và một kẻ xấu cố tình trút cả bình `500` mililit vào chiếc cốc `200` mililit đó, phần chất lỏng dư thừa sẽ trào qua mép cốc, chảy lênh láng khắp mặt bàn, thấm thẳng vào khe tản nhiệt của chiếc laptop kế bên và làm đoản mạch toàn bộ bo mạch điều khiển.

Trong ngôn ngữ C truyền thống, các hàm sao chép không kèm độ dài như `gets()`, `strcpy()` hay `sprintf()` hoạt động y hệt thao tác rót nước mù quáng: chúng cứ sao chép từng byte từ dữ liệu đầu vào sang địa chỉ đích cho tới khi gặp byte kết thúc chuỗi `\0`, bất chấp vùng đệm đích đã đầy từ lâu. Ngược lại, trong Rust, mọi lát cắt bộ nhớ đều mang theo kích thước thật ngay trong cấu trúc dữ liệu của mình. Trước khi rót một giọt dữ liệu nào vào cốc, trình quản lý kiểm tra ngay `input.len() > buffer.len()` để từ chối hoàn toàn (`Err`) hoặc dừng an toàn bằng `panic!` có kiểm soát, không bao giờ để một byte nào thấm sang biến hàng xóm.

### 2. Giữ lén chìa khóa cơ phòng trọ đã trả (Use-After-Free & Double Free)

Giả sử bạn thuê căn phòng trọ số `5` trong một khu nhà trọ (tương đương việc gọi `malloc()` xin cấp phát một khối nhớ cho cấu trúc phiên đăng nhập `UserSession` trên Heap). Cuối tháng, bạn ra quầy lễ tân làm thủ tục trả phòng (thao tác `free(session_ptr)`), nhưng trước đó bạn đã đánh thêm một chiếc chìa khóa cơ dự phòng giấu trong túi áo (**con trỏ lơ lửng** — *Dangling Pointer*) và quên không hủy bỏ. Vì muốn tiết kiệm thời gian dọn phòng và tận dụng phòng còn ấm, ông chủ nhà trọ luôn ưu tiên xếp khách mới vào **đúng căn phòng vừa trống gần nhất** (chính là cơ chế hàng đợi LIFO `tcache` của bộ cấp phát Heap!). Sáng hôm sau, một vị khách VIP mới dọn vào đúng căn phòng số `5` đó, mang theo chiếc két sắt và con dấu phê duyệt giao dịch. Nửa đêm, bạn rút chiếc chìa khóa cơ cũ ra, tra vào ổ khóa phòng số `5` — cánh cửa bật mở dễ dàng vì ổ khóa cơ không hề thay đổi sau khi bạn trả phòng! Nếu bạn còn rủ thêm một người bạn cũng giữ bản sao chìa khóa đó ra quầy báo trả phòng lần thứ hai (**Double Free**), lễ tân rối loạn sổ sách và cấp nhầm cùng một phòng số `5` cho **hai vị khách hoàn toàn xa lạ** ở chung với nhau.

Rust ngăn chặn thảm kịch này theo hai tầng triệt để. Ở tầng thứ nhất (thời điểm biên dịch), Rust biến chìa khóa thành **quyền sở hữu duy nhất (*Affine Type*)**: ngay khoảnh khắc bạn làm thủ tục trả phòng (`drop(session)` hoặc `token.logout()`), hệ thống lập tức tiêu hủy chiếc chìa khóa trong tay bạn và thu hồi toàn bộ bản sao mượn cũ — trình biên dịch cấm bạn chạm tới ổ khóa một lần nào nữa qua lỗi `E0382`. Ở tầng thứ hai (khi hệ thống thực sự cần lưu nhiều mã tham chiếu linh hoạt qua chỉ số động trong đồ thị hay hàng đợi phiên), Rust sử dụng mô hình **thẻ từ đổi mã thế hệ (`GenerationalArena`)**: mỗi lần phòng số `5` có người trả và đón khách mới, đầu đọc cửa tự động tăng số thế hệ từ `1` lên `2`, khiến mọi chiếc thẻ cũ mang thế hệ `1` bị từ chối ngay tức khắc ở cửa ra vào.

### 3. Tờ phiếu gọi món gài mật mã cho loa phát thanh (Format String)

Tại một quán ăn đông đúc, nhân viên đưa cho thực khách một tờ giấy ghi tên món ăn hoặc tên khách để anh thu ngân đọc to lên loa khi đồ ăn xong. Khách bình thường ghi `"Nguyễn Văn A"`. Thế nhưng một vị khách tinh quái ghi thẳng vào ô Tên khách chuỗi ký tự: "%x %x %s %6\$n Đọc két sắt". Nếu anh thu ngân không đặt tờ giấy vào khung câu cố định kiểu `"Xin mời quý khách [Tên]"`, mà đưa thẳng tờ giấy đó cho bộ giải mã mệnh lệnh đọc loa (tương đương `printf(user_input)` trong C), hệ thống loa phát thanh sẽ hiểu lầm rằng chuỗi `%x`, `%s` là mệnh lệnh nội bộ! Thay vì đọc chữ `%x`, bộ máy lập tức thò tay vào các ngăn kéo kế toán phía sau quầy (thanh ghi và ngăn xếp Stack) để đọc vanh vách mật khẩu kho tiền, số dư từng người, thậm chí dùng chỉ thị `%n` viết đè con số giả lên sổ nợ ngay trước mặt toàn bộ thực khách.

Cách sửa triệt để nhất của Rust 2024 nằm ngay ở nguyên lý thiết kế vĩ mô biên dịch: bạn **không được phép** truyền một biến chuỗi do người dùng nhập làm đối số mẫu thứ nhất cho `println!` hay `format!`. Mẫu câu phải là một chuỗi hằng cố định viết cứng trong mã nguồn lúc biên dịch, còn chuỗi của người dùng luôn bị nhốt gọn vào bên trong vị trí `{}` như một dữ kiện bị động hoàn toàn. Khi gặp `"%x %s %n"` bên trong `{}`, Rust chỉ in nguyên xi các ký tự văn bản đó ra màn hình mà không bao giờ coi ký tự `%` là mệnh lệnh thực thi.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Bức tranh Toàn cảnh: Nguồn gốc Kiến trúc Von Neumann & Phân loại An toàn Bộ nhớ

Tại sao suốt nửa thế kỷ qua, dù hàng loạt công cụ phân tích tĩnh và bộ dò lỗi động ra đời, lỗi tham nhũng bộ nhớ vẫn giữ vững vị thế nguồn gốc của khoảng `70%` các lỗ hổng bảo mật nghiêm trọng? Câu trả lời không nằm ở sự cẩu thả cá nhân của từng lập trình viên, mà nằm ở **hai giả định nền tảng** kết hợp với nhau giữa phần cứng máy tính và thiết kế của ngôn ngữ C từ thập niên 1970:

Thứ nhất, toàn bộ máy tính hiện đại từ điện thoại tới cụm máy chủ đều vận hành theo **kiến trúc Von Neumann** (hoặc biến thể *Modified Harvard* ở cấp L1 cache nhưng hợp nhất trong không gian địa chỉ ảo đã học ở [Chương 37](./chuong_37.md)): **dữ liệu người dùng**, **siêu dữ liệu điều khiển luồng chạy** (`Saved RBP`, `Saved RIP`, bảng địa chỉ hàm ảo `vtable`, bảng GOT/PLT) và **siêu dữ liệu quản lý trình cấp phát** (`chunk size`, `fd`/`bk` freelist) đều sống chung trong **cùng một dải địa chỉ byte phẳng** có thể đánh địa chỉ tuần tự. Không hề có tường ngăn vật lý tách rời mảng ký tự `password` với thanh ghi con trỏ lệnh tương lai `Saved RIP` đang nằm chờ trên Stack; ranh giới giữa "dữ liệu được phép sửa" và "lệnh nhảy điều khiển CPU" chỉ tồn tại ở dạng quy ước logic trong tâm trí người lập trình.

Thứ hai, trong C và C++, một con trỏ thô (`char *` hay `void *`) chỉ là **một số nguyên địa chỉ đơn lẻ (`8` byte trên kiến trúc 64-bit)**. Bản thân giá trị địa chỉ đó hoàn toàn mù tịt trước ba câu hỏi sống còn mà CPU cần biết trước khi đọc hoặc ghi:
- **Câu hỏi Không gian (*Spatial Safety*)**: Vùng nhớ hợp lệ bắt đầu từ địa chỉ nào và kéo dài bao nhiêu byte? Con trỏ `p` đang đứng ở đầu mảng `16` byte hay đang chạy lố sang byte thứ `40` nằm trong biến hàng xóm?
- **Câu hỏi Thời gian (*Temporal Safety*)**: Khối nhớ tại địa chỉ `p` hiện vẫn còn thuộc quyền sở hữu của chủ thể này hay đã bị trả lại cho hệ điều hành / trình cấp phát Heap để tái sử dụng cho một đối tượng khác?
- **Câu hỏi Kiểu và Giao diện ABI (*Type & Variadic ABI Safety*)**: Chuỗi byte tại địa chỉ đó thực sự là một chuỗi kết thúc bằng `\0`, một con trỏ hàm có thể nhảy tới, hay một tham số truyền qua danh sách biến thiên `va_list`?

Khi một ngôn ngữ đánh mất cả ba thông tin kiểm chứng này ở tầng con trỏ để đổi lấy tốc độ tối đa trên phần cứng PDP-11 năm 1972, ba nhánh lỗ hổng tham nhũng bộ nhớ lập tức hình thành một cách tất yếu:
1. **Vi phạm An toàn Không gian → Tràn bộ đệm (*Buffer Overflow*) & Đọc vượt biên (*Buffer Over-read*)**: Con trỏ ghi hoặc đọc vượt quá giới hạn biên trên hoặc biên dưới của khối bộ nhớ đã cấp phát.
2. **Vi phạm An toàn Thời gian → Use-After-Free (UAF) & Double Free**: Con trỏ giữ nguyên địa chỉ cũ nhưng vùng nhớ đích đã kết thúc vòng đời hoặc bị tái cấp phát cho kiểu dữ liệu khác.
3. **Vi phạm Kiểm tra Kiểu / Ranh giới Tham số Biến thiên → Format String Vulnerability**: Hàm `printf` tự diễn giải các thẻ `%` trong chuỗi dữ liệu thành lệnh đọc/ghi trên ngăn xếp và thanh ghi ABI mà không hề biết số lượng hay kiểu dữ liệu thực sự của các đối số mà hàm gọi đã đẩy lên.

### 2. Giải phẫu Tràn bộ đệm (*Stack* & *Heap Buffer Overflow*, *Stack Canary*, *Integer Wraparound* & Giáp Rust)

Để thấu hiểu tận từng byte lý do một mảng `16` byte có thể bẻ lái hoàn toàn CPU thực thi mã tùy ý, hãy đặt khung ngăn xếp của một hàm xác thực C kinh điển lên kính hiển vi. Xét hàm C sau đây khi biên dịch bằng `gcc -O0 -fno-stack-protector` trên kiến trúc x86-64:

```c
// ĐOẠN MÃ C NGUY HIỂM MINH HỌA CƠ CHẾ STACK OVERFLOW:
void authenticate_user(void) {
    int is_admin = 0;       // 4 byte biến cờ phân quyền
    char password[16];      // 16 byte bộ đệm mật khẩu
    gets(password);         // Đọc vô hạn từ stdin tới khi gặp '\n' hoặc EOF!
    if (is_admin != 0) {
        grant_root_shell();
    }
}
```

Như đã tìm hiểu ở [Chương 37](./chuong_37.md), ngăn xếp Stack trên kiến trúc x86-64 **phát triển từ địa chỉ cao xuống địa chỉ thấp** mỗi khi có lệnh `call` hoặc `sub rsp, N`. Tuy nhiên, thao tác ghi mảng `password[0]`, `password[1]`, ..., `password[19]` lại **tăng dần từ địa chỉ thấp lên địa chỉ cao** — tức là đi ngược chiều phát triển của Stack và hướng thẳng về phía đáy khung hàm nơi cất giữ địa chỉ trả về `Saved RIP`! Hãy quan sát sơ đồ bộ nhớ byte chi tiết ở hai chế độ biên dịch khác nhau của C đối chiếu trực tiếp với lá chắn kiểm tra biên của Rust:

```text
BẢN ĐỒ NGĂN XẾP x86-64 (44 BYTE TRONG `SimulatedStackFrame`) — ĐỊA CHỈ TĂNG TỪ TRÁI SANG PHẢI

[A] BỐ CỤC `-O0 -fno-stack-protector` (`StackLayoutOrder::BufferThenLocals`):
Địa chỉ ảo (ví dụ):  0x...E0D4        0x...E0E4    0x...E0E8       0x...E0F0       0x...E0F8
Offset trong Frame:  [0...........16) [16......20) [20.........28) [28.........36) [36.........44)
                    ┌────────────────┬────────────┬───────────────┬───────────────┬───────────────┐
Trạng thái sạch:    │ password[16]   │ is_admin=0 │ canary (tắt)  │ Saved RBP     │ Saved RIP     │
                    │ 00 00 ... 00   │ 00000000   │ ...           │ 7FFFFFFFE200  │ 555555551240  │
                    └────────────────┴────────────┴───────────────┴───────────────┴───────────────┘
Ghi 20 byte 'A' ───►│ AAAAAAAAAAAAAAAA│ 41414141   │ (chưa chạm!)  │ (chưa chạm!)  │ (chưa chạm!)  │
  (AuthBypassed!)   └────────────────┴────────────┴───────────────┴───────────────┴───────────────┘
                                        ▲ is_admin != 0 -> Cấp quyền root ngay!
Ghi 44 byte 'B'+RIP►│ BBBBBBBBBBBBBBBB│ 42424242   │ 424242424242  │ 424242424242  │ 000000401196  │
  (RIP Hijacked!)   └────────────────┴────────────┴───────────────┴───────────────┴───────────────┘
                                                                                    ▲ Lệnh `ret` nhảy
                                                                                      thẳng tới 0x401196!

[B] BỐ CỤC `-fstack-protector` (`StackLayoutOrder::LocalsThenBuffer` — TÁI SẮP XẾP BIẾN):
Offset trong Frame:  [0....4)  [4..............20) [20.........28) [28.........36) [36.........44)
                    ┌──────────┬───────────────────┬────────────────┬───────────────┬───────────────┐
Trình biên dịch C:  │is_admin  │ password[16]      │ Stack Canary   │ Saved RBP     │ Saved RIP     │
đảo biến cục bộ!    │ 00000000 │ BBBBBBBBBBBBBBBB  │ DEADBEEFCAFE.. │ (chưa tới)    │ (đã bị đè)    │
                    └──────────┴───────────────────┴────────────────┴───────────────┴───────────────┘
                    ▲ An toàn trước  ▲ Tràn qua 16B lập tức đập trúng `Canary`!
                      tràn `password`!   Khi hàm sắp `ret`, prologue/epilogue đối chiếu Canary != gốc
                                         -> gọi `__stack_chk_fail()` phát tín hiệu `SIGABRT`!

[C] LÁ CHẮN RUST 2024 (`&[u8]` Fat Pointer = `(ptr, len: 16)` + Bounds Check trước khi ghi):
  Trước mọi phép sao chép:  `if input.len() > self.buffer.len()`  (hoặc `copy_from_slice`)
  ├─ Nhánh `input.len() == 20 > 16`: Trả về `Err(BufferOverflowBlocked)` (hoặc `panic!` dừng luồng)
  └─ Toàn bộ 44 byte (`password`, `is_admin`, `Saved RBP`, `Saved RIP`) GIỮ NGUYÊN 100% KHÔNG ĐỔI MỘT BIT!
```

Từ sơ đồ trên, ta rút ra **bốn cơ chế phần cứng và trình biên dịch** cực kỳ quan trọng mà một kỹ sư bảo mật phải nắm chắc:

1. **Đầu độc luồng điều khiển thông qua `Saved RIP` vs Leo thang cục bộ qua `is_admin`**:
   - Trên x86-64, lệnh `call authenticate_user` đẩy địa chỉ của lệnh kế tiếp bên trong hàm gọi (*caller*) xuống đỉnh Stack làm `Saved RIP`. Sau đó, phần mở đầu (*prologue*) của hàm bị gọi đẩy `Saved RBP` xuống ngay bên dưới `Saved RIP`. Khi hàm kết thúc và chạy `leave; ret`, lệnh `ret` thực chất làm đúng một việc: lấy `8` byte trên đỉnh Stack nạp thẳng vào thanh ghi con trỏ lệnh `RIP`. CPU **không có bất kỳ cơ chế nào kiểm tra xem địa chỉ `8` byte đó có còn là địa chỉ trả về hợp lệ ban đầu hay đã bị chuỗi ký tự `'B'` ghi đè thành `0x0000_0000_0040_1196`**!
   - Thậm chí kẻ tấn công không phải lúc nào cũng cần đụng tới `Saved RIP` (vốn bị nhiều lớp bảo vệ như ASLR và NX canh giữ). Nếu trên Stack có một biến cờ như `is_admin` hoặc một con trỏ cấu trúc nằm ngay sau mảng đích (gọi là **Data-Only Attack**), chỉ cần ghi tràn đúng `4` byte để đổi `0x0000_0000` thành `0x4141_4141` là đủ vượt qua cửa kiểm tra phân quyền mà không làm sập tiến trình!
2. **Cách hoạt động thực chất và điểm mù của *Stack Canary*** (`-fstack-protector`):
   - Trình biên dịch hiện đại mặc định chèn một giá trị ngẫu nhiên `8` byte gọi là **Stack Canary** (lấy từ vùng Thread Local Storage tại `fs:0x28` trên Linux x86-64) nằm chắn giữa vùng biến cục bộ và `Saved RBP` / `Saved RIP`. Trước khi thực thi lệnh `ret`, đoạn mã epilogue so sánh giá trị canary trên Stack với bản gốc trong `fs:0x28`; nếu sai khác dù chỉ `1` bit, chương trình lập tức gọi `__stack_chk_fail()` hủy tiến trình (`SIGABRT`) **trước** khi nhảy tới `Saved RIP` đã bị hỏng.
   - Tuy nhiên, hãy chú ý **hai giới hạn chí mạng** của Stack Canary được tái hiện trong crate `ch38`: Thứ nhất, nếu biến `is_admin` nằm *giữa* `password` và `canary` (ví dụ cùng nằm chung trong một `struct` C không thể tách rời thứ tự trường, hoặc biên dịch ở chế độ không sắp xếp biến `BufferThenLocals`), kẻ tấn công ghi tràn vừa khít tới `is_admin` mà không chạm tới `canary` sẽ lọt qua hoàn toàn lớp kiểm tra epilogue! Thứ hai, Stack Canary thường mang byte thấp nhất bằng `0x00` (*Terminator Canary*) nhằm chặn các hàm chuỗi dừng ở byte rỗng như `strcpy`, nhưng hoàn toàn bất lực nếu kẻ tấn công không tràn trên Stack mà ghi tràn sang các khối **Heap** kế cận (**Heap Buffer Overflow**) — nơi không có bất kỳ Stack Canary nào đứng gác!
3. **Bẫy Tràn số nguyên trước Cấp phát (*Integer Overflow leading to Heap Overflow*)**:
   - Một nguồn sinh Buffer Overflow cực kỳ phổ biến ngay cả khi lập trình viên có viết câu lệnh kiểm tra kích thước là **phép tính kích thước bị tràn số nguyên**. Giả sử mã C nhận gói tin mạng với số lượng phần tử `count` (`uint32_t`) và tính tổng kích thước cần cấp phát: `size_t bytes = count * sizeof(Item) + 16;`. Nếu kẻ tấn công gửi `count = 0x1000_0001` với `sizeof(Item) = 16` trên hệ 32-bit (hoặc tính bằng biến `uint32_t` trước khi ép sang `size_t`), phép nhân `0x1000_0001 * 16` tràn qua $2^{32}$ quay vòng về `16`, cộng thêm `16` ra đúng `32` byte! Hàm `malloc(32)` thành công rực rỡ và cấp ra một mảnh Heap tí hon `32` byte; ngay sau đó vòng lặp chép `count` phần tử lại dùng số đếm khổng lồ ban đầu và ghi đè hàng gigabyte rác lên toàn bộ Heap!
   - Trong Rust, mọi hàm tính dung lượng chuẩn mực đều phải dùng **`checked_mul` / `checked_add`** (như hàm `checked_alloc_bytes` trong crate `ch38`) và **`TryFrom`** thay cho phép toán xoay vòng ngầm hay toán tử ép kiểu cắt cụt `as u32`.
4. **Cơ chế Giáp Kiểm tra Biên của Rust 2024 và Tối ưu hóa Không Chi phí (*Bounds Check Elimination*)**:
   - Trong Rust, mọi lát cắt `&[T]` hay `&mut [T]` đều là **con trỏ béo (*Fat Pointer*)** mang cặp `(ptr, len)` (như đã phân tích sâu ở [Chương 26](./chuong_26.md)). Mọi truy cập qua chỉ số `buf[i]` hay `buf[start..end]` đều được trình biên dịch phát sinh cặp lệnh so sánh biên (`cmp` + rẽ nhánh tới panic handler nếu vượt quá `len`). Không một lỗi ghi lố nào có thể chạm được sang biến bên cạnh.
   - Đáng chú ý hơn nữa: nhiều kỹ sư xuất thân từ C lo ngại việc kiểm tra biên sẽ làm chậm vòng lặp xử lý hàng triệu byte. Trên thực tế, khi bạn duyệt bằng **bộ lặp** (`for b in &buf`, `chunks_exact(4)`), kiểm chứng trước đoạn đầu (`if input.len() > buf.len()` rồi mới gọi `buf[..input.len()].copy_from_slice(input)`), hoặc dùng mẫu khớp lát cắt (`match slice { [a, b, ..] => ... }`), bộ tối ưu **LLVM** dễ dàng chứng minh về mặt toán học rằng chỉ số luôn nằm trong `[0, len)` và **xóa bỏ hoàn toàn lệnh nhảy kiểm tra biên bên trong vòng lặp** — đạt tốc độ ngang ngửa C thuần túy mà vẫn giữ vững `100%` an toàn bộ nhớ!

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Xét một hàm C dùng `memcpy(password, user_bytes, len)` trên một khung ngăn xếp `44` byte có `password[16]` ở `[0..16)`, `is_admin` ở `[16..20)`, `canary` (có byte thấp là `0x00`) ở `[20..28)`, `saved_rbp` ở `[28..36)`, `saved_rip` ở `[36..44)` (tương ứng `StackLayoutOrder::BufferThenLocals`), biên dịch với `-fstack-protector`.

1. Nếu kẻ tấn công gửi `20` byte `'A'`, chương trình có bị ngắt bởi `SIGABRT` từ Stack Canary không? Giá trị `is_admin` lúc kiểm tra điều kiện phân quyền là bao nhiêu?
2. Nếu trình biên dịch xếp lại `password` nằm sát `canary` (`LocalsThenBuffer`), và kẻ tấn công gửi `36` byte đè cả `canary` lẫn `saved_rip`, vì sao `0x00` ở byte thấp nhất của Terminator Canary vẫn **không** ngăn được việc `memcpy` ghi đè `canary` (khác với `strcpy`), nhưng Stack Canary lại vẫn chặn được `ControlFlowHijacked`?
3. Trong Rust, nếu hàm gọi `checked_alloc_bytes(usize::MAX / 2 + 1, 2, 16, 4096)` bằng phép nhân thường `(count * size) + 16` trên bản biên dịch `--release` thay vì `checked_mul`, điều gì có thể xảy ra?

- **Phân tích**:
  1. **Không** bị ngắt bởi `SIGABRT`! Đầu vào `20` byte chỉ phủ vùng `[0..20)` — vừa vặn ghi đè xong `password[16]` và `is_admin` thành `0x4141_4141` (`AuthBypassed`), chưa hề chạm tới byte thứ `20` của `canary`. Khi hàm `ret`, `canary` vẫn nguyên vẹn nên chương trình thoát bình thường sau khi đã trao quyền quản trị viên! (Đây chính là tình huống được kiểm chứng trực tiếp trong `test_08` của `ch38`.)
  2. `strcpy` dừng lại khi gặp byte `\0` trong chuỗi nguồn nên không thể giữ nguyên byte `0x00` của Terminator Canary nếu kẻ tấn công không gửi được byte rỗng. Ngược lại, `memcpy` hoặc `read` nhận dữ liệu nhị phân tùy ý (kể cả `0x00`), nên kẻ tấn công có thể ghi đè `canary` thành giá trị khác (hoặc bị lệch khi không biết trước `canary` ngẫu nhiên của tiến trình). Tuy vậy, miễn là kẻ tấn công **không đoán trúng** `64` bit `canary` ngẫu nhiên của tiến trình đang chạy, bước kiểm tra ở epilogue trước `ret` sẽ phát hiện `canary_corrupted == true` và kích hoạt `SIGABRT` **trước khi CPU thực thi lệnh `ret`** nhảy tới `saved_rip` giả!
  3. Ở bản biên dịch `--release` của Rust, phép toán nguyên `count * size` **quay vòng âm thầm (*two's complement wraparound*)** chứ không panic như ở bản debug! Với `count = usize::MAX / 2 + 1` và `size = 2`, tích `count * size` quay vòng thành `0`, cộng `16` thành `16 <= 4096` — vượt qua kiểm tra ngân sách giống hệt lỗi C! Vì thế, với mọi phép tính kích thước từ đầu vào bên ngoài, **luôn bắt buộc dùng `checked_mul` và `checked_add`**, không phụ thuộc vào chế độ debug panic.
</details>

### 3. Giải phẫu *Use-After-Free*, *Double Free* & Tái sử dụng LIFO trên Heap (+ Vết Quyền Aquascope `[R W O]`)

Khi chuyển sang vùng nhớ tự do **Heap** (nơi dữ liệu sống sót qua biên giới lời gọi hàm), câu chuyện bảo mật xoay quanh hai yếu tố đối nghịch nhau: **tính năng tái sử dụng ô nhớ để tiết kiệm RAM và tăng tốc bộ nhớ đệm CPU**, và **sự tồn tại của các con trỏ mồ côi vẫn trỏ tới ô nhớ đã trả về**.

Để hiểu tại sao lỗ hổng **Use-After-Free (UAF)** trong thực tế lại dễ khai thác và mang tính tất định cao đến mức đáng sợ (khác hẳn suy nghĩ ngây thơ rằng *"giải phóng rồi thì ô nhớ chắc chỉ chứa rác ngẫu nhiên"*), chúng ta cần hiểu kiến trúc của trình cấp phát Heap hiện đại như **`ptmalloc2` (`glibc`)** trên Linux hay **`jemalloc`**:

1. **Cơ chế hàng đợi LIFO (`tcache` / `fastbin`) vì L1/L2 Cache Locality**:
   - Khi một đối tượng kích thước vừa phải (ví dụ `64` byte cho một `UserSession`) được trả về qua lệnh `free(ptr)`, trình cấp phát **không** trả khối nhớ đó về ngay cho nhân hệ điều hành (vì gọi `munmap`/`brk` quá đắt đỏ). Thay vào đó, nó đẩy địa chỉ khối `64` byte đó lên **đỉnh của một danh sách rỗi theo thứ tự Vào-Sau Ra-Trước (*LIFO — Last-In, First-Out*)** ứng với lớp kích thước `64` byte (trong `glibc` gọi là `tcache` bin của từng luồng).
   - Lý do phần cứng hoàn toàn chính đáng: khối nhớ vừa mới bị `free` nhiều khả năng vẫn đang nằm **nóng hổi trong bộ nhớ đệm L1/L2 của chính lõi CPU đó**. Nếu lệnh `malloc(64)` tiếp theo bốc ngay chính khối ở đỉnh danh sách LIFO đó, chương trình sẽ hưởng tỷ lệ trúng cache (*cache hit*) tối đa!
2. **Cách Kẻ tấn công Biến `tcache` LIFO thành Cỗ máy *Type Confusion* & *RCE***:
   - Giả sử con trỏ `session_ptr` trỏ tới đối tượng `UserSession` nằm ở khe `0x6000_1000` trên Heap. Người dùng đăng xuất nên hệ thống gọi `free(session_ptr)`, đẩy khe `0x6000_1000` vào đỉnh `tcache_freelist`, nhưng lại quên đặt `session_ptr = NULL`.
   - Ngay sau đó, kẻ tấn công gọi một API khác trong hệ thống — chẳng hạn tải lên một chuỗi tên tệp hoặc một mảng byte cấu hình có độ dài cũng xấp xỉ `64` byte (*Heap Spraying* / *Heap Feng Shui*). Bộ cấp phát `malloc(64)` bốc ngay khe đỉnh `tcache_freelist`: **chính xác địa chỉ `0x6000_1000` cũ**!
   - Toàn bộ nội dung nhị phân của kẻ tấn công (`attacker_bytes`) nay nằm trọn tại `0x6000_1000`. Nếu ở `offset 0..8` của cấu trúc `UserSession` vốn là con trỏ hàm xác thực `auth_fn_addr`, còn ở `offset 8` là cờ `is_admin`, thì kẻ tấn công chỉ việc đặt `0x0000_DEAD_C0DE_1337` vào `8` byte đầu và byte `0x01` vào byte thứ `9` trong payload tải lên!
   - Cuối cùng, khi một đoạn mã sót lại nào đó gọi `session_ptr->authenticate()`, CPU mù quáng giải tham chiếu `0x6000_1000` và **hiểu nhầm mảng byte văn bản của kẻ tấn công thành đối tượng `UserSession` hợp lệ** (**Type Confusion**), đồng thời nhảy thẳng tới `0xDEAD_C0DE_1337`!
3. **Thảm họa *Double Free*** (`free(p)` hai lần liên tiếp):
   - Nếu cùng một địa chỉ `0x6000_1000` bị gọi `free(p)` hai lần khi chưa qua cấp phát lại, danh sách `tcache_freelist` sẽ chứa cùng một khe nhớ tới hai lần (hoặc trỏ vòng chính nó). Khi chương trình gọi `malloc(64)` lần 1 và lần 2, **hai đối tượng hoàn toàn độc lập ở hai mô-đun khác nhau sẽ cùng nhận về một địa chỉ Heap duy nhất**! Bất kỳ dữ liệu nào mô-đun A ghi vào trường của mình lập tức biến dạng cấu trúc dữ liệu nhạy cảm của mô-đun B.

Hãy đối chiếu đường đi thực thi thảm họa trên với **dấu vết quyền `[R W O]` theo phong cách Aquascope** của Rust 2024 trong sơ đồ dưới đây:

```text
ĐỐI CHIẾU VÒNG ĐỜI HEAP: C `tcache` LIFO UAF vs RUST BORROW CHECKER & GENERATIONAL ARENA

[A] C/C++ `tcache` LIFO HEAP SPRAYING (KHÔNG KIỂM TRA THỜI GIAN SỐNG):
  1. `p = malloc(UserSession)`  ──► Khe #0 (0x6000_1000): [auth_fn = LEGIT | is_admin = 0]
  2. `free(p)` (quên p = NULL)  ──► `tcache[64]`: đẩy `#0` lên đỉnh! `p` thành DANGLING PTR!
  3. `q = malloc(UploadBlob)`   ──► Bốc đỉnh `tcache` -> cấp ĐÚNG Khe #0 (0x6000_1000)!
                                    Ghi payload tấn công: [0xDEAD_C0DE_1337 | 0x01 | ...]
  4. `p->auth_fn()`             ──► Đọc Khe #0 qua kiểu cũ -> NHẢY TỚI 0xDEAD_C0DE_1337 (RCE)!

[B] LÁ CHẮN TĨNH RUST 2024 — QUYỀN `[R W O]` AQUASCOPE:
  ┌─ (1) Affine Move Semantics (`ActiveSessionToken`):
  │  let tok = ActiveSessionToken::new(...); // tok: [R W O]
  │  tok.logout();                           // logout(self) NUỐT tok -> tok: [- - -]
  │  tok.profile();                          // [X] E0382: borrow of moved value `tok`!
  │
  ├─ (2) Ngăn Con trỏ Treo từ Stack (`E0597`):
  │  let r: &str; { let s = String::from("k"); r = &s; } // s bị Drop ở `}` -> r: [- - -]
  │  println!("{r}");                                    // [X] E0597: `s` does not live long enough!
  │
  └─ (3) Ngăn UAF khi `Vec` Tái cấp phát (`E0502`):
     let mut v = vec![1, 2];
     let first = &v[0];       // v: [R - -] (đang mượn đọc vào vùng Heap cũ của Vec)
     v.push(3);               // ❌ E0502! `push` đòi v: [- W -] vì có thể realloc giải phóng Heap cũ!
     println!("{first}");     // (Trong C++, `&v[0]` sau `push_back` là UAF im lặng!)

[C] LÁ CHẮN ĐỘNG AN TOÀN RUST (`GenerationalArena<T>` — CHO ĐỒ THỊ & TAY CẦM ĐỘNG):
  Khe #0: `{ generation: u64, value: Option<T> }`   |  `ArenaHandle { index: 0, generation: 1 }`
  1. `h1 = arena.insert(alice)`  ──► Khe #0: gen = 1, Live     | h1 = (idx=0, gen=1)
  2. `arena.remove(h1)`          ──► Khe #0: gen = 2, Freed    | h1 = (idx=0, gen=1) vẫn mang gen=1!
  3. `h2 = arena.insert(bob)`    ──► Khe #0: gen = 3, Live     | h2 = (idx=0, gen=3)
  4. `arena.get(h1)`             ──► So sánh `h1.gen (1) != slot.gen (3)` -> Err(UseAfterFreeDetected)!
```

Quan sát bảng `[B]` và `[C]` để thấy sự kết hợp hoàn mỹ của Rust:
- Với **95% bài toán thông thường**, Rust giải quyết bài toán thời gian sống với **chi phí bằng 0 lúc chạy (*zero runtime cost*)**: quy tắc **Mỗi giá trị chỉ có một chủ sở hữu** triệt tiêu Double Free; quy tắc **Tham chiếu không bao giờ sống lâu hơn dữ liệu gốc** (`E0597`) và **Sở hữu Tuyến tính (*Move Semantics*)** (`E0382`) triệt tiêu Con trỏ Lơ lửng; và quy tắc ***Aliasing XOR Mutability*** ([Chương 07](./chuong_07.md), lỗi `E0502`) chặn đứng thảm họa giữ con trỏ vào phần tử của `Vec` hay `HashMap` xuyên qua lệnh chèn có khả năng tái cấp phát vùng Heap!
- Với **5% bài toán cấu trúc phức tạp** (như cây đồ thị có cạnh ngược, hệ thống thực thể trong game, bảng quản lý phiên truy cập qua ID rời rạc nơi nhiều nơi cần giữ tay cầm `Copy`), thay vì dùng con trỏ thô đầy rủi ro, kỹ sư Rust áp dụng mẫu **`GenerationalArena<T>`**: lưu tất cả đối tượng trong một mảng `Vec<ArenaSlot<T>>` liên tiếp thân thiện bộ nhớ đệm CPU và cấp phát tay cầm `ArenaHandle { index, generation }`. Chỉ bằng một phép so sánh `u64` duy nhất, mọi nỗ lực dùng lại tay cầm cũ sau khi xóa hoặc sau khi khe bị tái sử dụng cho đối tượng mới (**bài toán ABA / UAF**) đều bị phát hiện tức thì bằng `Err(UseAfterFreeDetected)` mà không cần một dòng `unsafe` nào!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy xem xét hai đoạn mã xử lý bộ nhớ động sau đây và dự đoán chính xác chuyện gì xảy ra ở mức Heap vật lý và trình biên dịch:

**Tình huống A (C++):**
```cpp
std::vector<std::string> sessions = {"alice", "bob"};
const std::string& first = sessions[0]; // trỏ vào vùng Heap hiện tại của vector
for (int i = 0; i < 64; ++i) {
    sessions.push_back("guest");        // làm vector vượt capacity và realloc!
}
std::cout << first << "\n";
```

**Tình huống B (`GenerationalArena` trong `ch38`):**
Một phiên `h1` được chèn vào khe `#0` (`generation = 1`). Sau đó `arena.remove(h1)` chạy, rồi `arena.insert(bob)` tái sử dụng chính khe `#0`. Hỏi:
1. Ở Tình huống A, tại sao đoạn mã C++ biên dịch không báo lỗi gì nhưng lại có thể in ra rác hoặc gây sập chương trình (`SIGSEGV`)? Nếu viết y hệt bằng Rust (`let first = &sessions[0]; sessions.push(...); println!("{first}");`), `rustc` chặn ở pha nào với mã lỗi gì?
2. Ở Tình huống B, tại sao `remove(h1)` trong `GenerationalArena` lại tăng `slot.generation` từ `1` lên `2` khi thu hồi, rồi `insert(bob)` tiếp tục tăng lên `3`, thay vì chỉ tăng `generation` duy nhất ở bước `insert`?

- **Phân tích**:
  1. Ở Tình huống A, khi `sessions.push_back` vượt sức chứa (`capacity`), `std::vector` cấp phát một vùng Heap mới rộng gấp đôi, di chuyển các `std::string` sang vùng mới, rồi gọi **`free()` giải phóng vùng Heap cũ**. Tham chiếu `first` vẫn trỏ vào địa chỉ vùng Heap cũ vừa bị thu hồi — tạo ra **Use-After-Free thuần túy**! Trong Rust, quy tắc *Aliasing XOR Mutability* của Borrow Checker chặn đứng ngay tại dòng `sessions.push(...)` bằng mã lỗi **`E0502`** (*cannot borrow `sessions` as mutable because it is also borrowed as immutable*) vì `first` vẫn còn được dùng ở dòng `println!`.
  2. Tăng `slot.generation` **ngay lúc `remove(h1)`** giúp phân biệt rạch ròi ba trạng thái ngay trên chỉ số thế hệ: thế hệ `1` (đã hết hiệu lực), thế hệ `2` (khe đang `Freed` chờ dùng lại — mọi `remove(h1)` lần thứ hai lập tức nhận ra `slot.generation (2) != h1.generation (1)` và báo `DoubleFreeDetected`), và thế hệ `3` (khe đã cấp mới cho `bob` — mọi `get(h1)` vẫn bị chặn với `UseAfterFreeDetected`!). Thiết kế này loại bỏ hoàn toàn bài toán **ABA** lẫn rủi ro sót kiểm tra trạng thái `Freed`.
</details>

### 4. Giải phẫu Lỗ hổng Chuỗi định dạng (*Format String* — ABI `va_list`, `%x`, `%s`, `%n`) & Hệ thống `format_args!` của Rust

Trong ba hiểm họa, lỗi **Format String** thường bị hiểu nhầm là nhẹ nhất vì trông giống một lỗi in văn bản đơn thuần. Trên thực tế, khi kết hợp với một lỗ hổng gọi `printf(user_input)` duy nhất, kẻ tấn công vừa có khả năng **đọc tùy ý bộ nhớ tiến trình** (phá vỡ hoàn toàn lớp bảo vệ ngẫu nhiên địa chỉ ASLR và đọc lén Stack Canary!) vừa có khả năng **ghi tùy ý tới bất kỳ địa chỉ nào có quyền ghi** mà không cần tạo ra bất kỳ byte tràn mảng nào!

Vì sao một hàm chỉ để in chuỗi lại sở hữu sức mạnh kinh hoàng như vậy? Bí mật nằm ở **cách truyền đối số biến thiên (`...`) theo chuẩn ABI phần cứng**:

```text
QUÁ TRÌNH `printf(user_input)` DUYỆT `va_list` TRÊN x86-64 SYSTEM V ABI (`SimulatedPrintfEnv`)

Hợp đồng bình thường:    printf("id=%d, name=%s", id, name);
                         └─ RDI = mẫu | RSI = id | RDX = name (Số % khớp số đối số!)

Lỗ hổng Format String:   printf(user_input);   // args_provided = 0!
                         └─ RDI = chuỗi do KẺ TẤN CÔNG KÉO VÀO: "%p|%x|%s|%p|%p|%64c%6$n"

Bộ đếm `va_list` mù quáng bước lần lượt qua từng khe khi gặp mỗi thẻ `%`:
  ┌────────┬─────────────────────┬──────────────────────────┬─────────────────────────────────────┐
  │ Khe #  │ Vị trí ABI (x64)    │ Giá trị đang nằm sẵn     │ Tác động khi `printf` đọc/ghi nhầm! │
  ├────────┼─────────────────────┼──────────────────────────┼─────────────────────────────────────┤
  │ Khe 1  │ `RSI`               │ `0x0000_0000_0000_002A`  │ `%p` -> Rò rỉ thanh ghi `RSI`       │
  │ Khe 2  │ `RDX`               │ `0x0000_0000_CAFE_BABE`  │ `%x` -> Lộ PIN cục bộ `cafebabe`    │
  │ Khe 3  │ `RCX`               │ `0x6000_0000_8800` (ptr) │ `%s` -> Giải tham chiếu ptr -> LỘ   │
  │        │                     │   └─► `"JWT_SECRET_..."` │         NGUYÊN CHUỖI BÍ MẬT HEAP!   │
  │ Khe 4  │ `R8`                │ `0xDEAD_BEEF_CAFE_BA00`  │ `%p` -> Lộ nguyên STACK CANARY!     │
  │ Khe 5  │ `R9`                │ `0x0000_5555_5555_1240`  │ `%p` -> Lộ `Saved RIP` -> PHÁ ASLR! │
  │ Khe 6  │ `[RSP + 0]` (Stack) │ `0x7FFF_FFE0_1004` (ptr) │ `%64c%6$n` -> GHI ĐÈ GIÁ TRỊ `64`   │
  │        │                     │   └─► biến `is_admin`!   │   VÀO ĐỊA CHỈ TRONG KHE #6!         │
  └────────┴─────────────────────┴──────────────────────────┴─────────────────────────────────────┘
```

Hãy giải phẫu kỹ thuật từng mảnh ghép trên sơ đồ ABI:
1. **Không có trường "đếm số đối số" trong hàm C `printf(const char *fmt, ...)`**:
   - Trên chuẩn System V x86-64 ABI, 6 đối số nguyên/con trỏ đầu tiên được đặt trong `RDI`, `RSI`, `RDX`, `RCX`, `R8`, `R9`, và từ đối số thứ 7 trở đi mới đẩy lên đỉnh Stack (`[RSP]`, `[RSP+8]`, ...).
   - Khi lập trình viên quên chuỗi định dạng cố định và viết `printf(user_input)`, đối số đầu tiên `RDI` chính là `user_input`, còn **`RSI`, `RDX`, `RCX`, `R8`, `R9` và các ô Stack phía sau vẫn chứa nguyên vẹn rác hoặc dữ liệu nhạy cảm còn sót lại từ các phép tính trước đó của hàm gọi**!
   - Vì hàm `printf` hoàn toàn mù tịt không biết có bao nhiêu đối số được truyền sau `RDI`, mỗi lần bộ phân tích chuỗi gặp một ký tự `%`, nó đơn giản lấy giá trị ở khe `va_list` tiếp theo để xử lý!
2. **Đọc tùy ý & Trực tiếp bằng `%x`, `%p`, `%s` và Chỉ thị vị trí**:
   - Các ký tự `%x` / `%p` ép `printf` in thô nội dung thanh ghi hoặc ô Stack dưới dạng hệ thập lục phân — phơi bày địa chỉ của phần mã `.text` và thư viện động để **vượt qua ASLR**, đồng thời làm lộ giá trị **Stack Canary** nếu nằm trong khung ngăn xếp lân cận.
   - Nguy hiểm hơn một bậc, `%s` coi giá trị `8` byte nằm tại khe đó là **một con trỏ địa chỉ** và đọc chuỗi ký tự cho tới byte `\0`. Nếu kẻ tấn công đặt được một địa chỉ bất kỳ (chẳng hạn địa chỉ vùng chứa khóa riêng hay bảng GOT) lên trên Stack — ví dụ chính ngay bên trong phần đầu của chuỗi đầu vào `user_input`! — rồi dùng chỉ thị chọn thẳng vị trí khe thứ `K` (dạng %K\$s trong văn bản chuẩn C), `printf` nhảy cóc thẳng tới ô Stack thứ `K` và xuất toàn bộ bí mật tại địa chỉ đó ra màn hình. (Lưu ý rằng nếu ô đó chứa giá trị không phải con trỏ hợp lệ như `0xCAFE_BABE`, chương trình lập tức văng lỗi `SIGSEGV` — gây tấn công từ chối dịch vụ ngay tức thì).
3. **Ghi tùy ý vào Bộ nhớ bằng Chỉ thị Quái vật `%n`**:
   - Khác với mọi thẻ `%` dùng để *đọc và hiển thị*, tiêu chuẩn C lịch sử giữ lại một chỉ thị kỳ dị: **`%n`**. Nó không in gì ra màn hình; thay vào đó, nó lấy **tổng số ký tự đã được in ra tính đến thời điểm gặp `%n`**, rồi **ghi giá trị số nguyên đó vào địa chỉ con trỏ `int *` nằm ở khe đối số hiện tại**!
   - Kết hợp chỉ thị độ rộng như `%64c` (ép `printf` đệm thêm đủ `64` khoảng trắng trước khi in) với chỉ thị vị trí như %6\$n, kẻ tấn công kiểm soát được chính xác *giá trị muốn ghi* (số ký tự đã in) lẫn *địa chỉ muốn ghi* (khe Stack thứ 6). Trong khai thác thực tế, chia làm 2 hoặc 4 lần ghi nửa từ (`%hn` ghi `16` bit, `%hhn` ghi `8` bit) còn cho phép viết trọn vẹn một địa chỉ `64` bit mới đè lên bảng nhảy **GOT (*Global Offset Table*)** để chuyển hướng hàm `puts` hay `exit` sang `system("/bin/sh")`! (Đây cũng là lý do các nền tảng hiện đại như macOS, Windows MSVC hoặc cờ `-D_FORTIFY_SOURCE=2` mặc định vô hiệu hóa hoặc kiểm tra khắt khe `%n` nếu chuỗi định dạng nằm trong vùng nhớ ghi được).

**Cách Rust 2024 xóa sổ hoàn toàn Format String Vulnerability ở thời điểm biên dịch:**
- Trong Rust, `println!`, `print!`, `eprintln!`, `format!` và `write!` **không phải là hàm runtime** nhận chuỗi `const char *` và `va_list`! Chúng là các **macro biên dịch tích hợp** mở rộng sang `std::fmt::format_args!` ngay tại giai đoạn phân tích cú pháp và kiểm tra AST ([Chương 21](./chuong_21.md)).
- Ràng buộc 1: Đối số thứ nhất **bắt buộc phải là một chuỗi hằng nguyên văn (*String Literal*)** nằm cứng trong mã nguồn tại thời điểm biên dịch. Nếu bạn truyền một biến kiểu `&str` hoặc `String` làm đối số đầu tiên (như `println!(user_input);`), trình biên dịch từ chối ngay lập tức với lỗi: **`error: format argument must be a string literal`**.
- Ràng buộc 2: Bộ mở rộng macro của `rustc` phân tích tĩnh tất cả các cặp ngoặc `{}` bên trong chuỗi hằng đó lúc biên dịch, đếm chính xác số lượng placeholder, khớp `1–1` với số đối số phía sau, và ép mỗi đối số phải triển khai đúng trait an toàn kiểu (`std::fmt::Display` cho `{}`, `Debug` cho `{:?}`, `LowerHex` cho `{:x}`).
- Ràng buộc 3: Rust **tuyệt đối không tồn tại bất kỳ chỉ thị nào có tác dụng phụ ghi ngược lại bộ nhớ giống `%n`**. Và ngay cả khi một ứng dụng thực sự cần cho phép quản trị viên cấu hình *chuỗi mẫu động lúc chạy* (ví dụ hệ thống đa ngôn ngữ i18n hoặc mẫu nhật ký tùy biến), bạn không bao giờ chuyển sang `va_list`; thay vào đó bạn sử dụng **bộ định dạng tham số có tên an toàn** (như `SafeMessageFormatter::safe_template_render` trong crate `ch38`), tách biệt rạch ròi giữa khung văn bản `{key}` với mảng dữ liệu `FormatArg` có kiểu rõ ràng (`Str`, `Int`, `Hex`, `Bool`).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Giả sử một dịch vụ viết bằng C có đoạn nhật ký lỗi: `fprintf(log_file, user_header);` trong đó `user_header` lấy từ HTTP Header do máy khách gửi lên. Ở hệ thống tương đương viết bằng Rust, kỹ sư định sửa thành `writeln!(log_file, user_header);` hoặc dùng trình kiểm tra `SafeMessageFormatter` trước khi ghi log.

1. Nếu kẻ tấn công gửi HTTP Header là "ERR_%08x_%64c%3\$n" và từ máy thứ 3 trên Stack lúc đó đang chứa địa chỉ biến `debug_mode = 0`, giả sử phần `ERR_%08x_` in ra đúng `12` ký tự (`"ERR_0000002a_"`). Khi chạy tới %3\$n, hàm `fprintf` sẽ ghi giá trị số nguyên nào vào `debug_mode`?
2. Khi viết `writeln!(log_file, user_header);` trong Rust 2024, chương trình có biên dịch được không? Cách viết chuẩn mực chỉ mất 1 dòng sửa là gì, và tại sao `format!("{user_header}")` vừa giữ được sự ngắn gọn của Rust 2021/2024 vừa tuyệt đối an toàn trước đầu vào `"%x %s %n"`?

- **Phân tích**:
  1. Giá trị ghi vào `debug_mode` sẽ là **`12 + 64 = 76`**! Vì chỉ thị `%n` luôn tính **tổng cộng dồn số ký tự đã được xuất ra kể từ đầu lệnh gọi `fprintf`** cho đến ngay trước vị trí `%n` (gồm `12` ký tự đầu cộng thêm `64` ký tự do `%64c` đệm ra). Lưu ý rằng việc đọc `%08x` không làm thay đổi biến `debug_mode`, nhưng mỗi ký tự in ra từ `%08x` đều cộng vào bộ đếm `chars_written` của `%n`!
  2. Đoạn `writeln!(log_file, user_header);` **thất bại ngay ở khâu biên dịch** với thông báo `error: format argument must be a string literal` kèm gợi ý sửa trực tiếp thành `writeln!(log_file, "{}", user_header);` (hoặc `writeln!(log_file, "{user_header}");`). Khi viết `format!("{user_header}")`, chuỗi hằng thực chất vẫn là `"{user_header}"` được `rustc` tách tại thời điểm biên dịch thành chuỗi định dạng literal `"{}"` đi kèm biến đối số `user_header: &str`. Lúc chạy, `Display::fmt` chỉ chép thẳng các byte UTF-8 của `user_header` ra bộ đệm đích mà không hề quét hay diễn giải ký tự `%` nào!
</details>

### 5. Phòng thủ Chiều sâu (*Defense-in-Depth*): ASLR, NX/DEP, RELRO, CFI & Giới hạn Thực tế của Lớp Bảo vệ C/C++

Một câu hỏi cực kỳ quan trọng dành cho các kỹ sư hệ thống khi bước sang lĩnh vực kiểm thử xâm nhập (như nội dung [Chương 42](./chuong_42.md) và [Chương 98](./chuong_98.md)) là: *"Nếu các trình biên dịch C/C++ hiện đại ngày nay đều đã trang bị hàng loạt lớp giáp như Stack Canary, ASLR, NX/DEP và RELRO, tại sao tỷ lệ CVE liên quan đến tham nhũng bộ nhớ vẫn cứ dao động quanh ngưỡng 70%?"*

Câu trả lời nằm ở sự khác biệt bản chất giữa **biện pháp giảm nhẹ xác suất (*probabilistic / reactive mitigation*)** của C/C++ và **biện pháp loại trừ nguyên nhân gốc mang tính tất định (*deterministic elimination*)** của Rust:

1. **NX / DEP (*Non-Executable Stack/Heap — W^X*)**:
   - Ở cấp độ bảng trang phần cứng MMU ([Chương 37](./chuong_37.md)), hệ điều hành đánh dấu các trang Stack và Heap là **Không được phép thực thi** (*No-Execute bit*). Nếu kẻ tấn công bơm mã máy (*shellcode*) vào bộ đệm `password` trên Stack rồi đổi `Saved RIP` trỏ về đó, CPU lập tức ném lỗi truy cập trang và giết tiến trình.
   - **Cách bị vượt qua (*Bypass*)**: Kẻ tấn công không cần thực thi mã trên Stack nữa — họ dùng kỹ thuật **ROP (*Return-Oriented Programming*, sẽ thực hành chi tiết ở [Chương 98](./chuong_98.md))**, ghép các mảnh lệnh hợp lệ có sẵn đuôi `ret` (*gadgets*) ngay trong vùng `.text` hoặc `libc` vốn đã có sẵn quyền thực thi!
2. **ASLR (*Address Space Layout Randomization*)**:
   - Mỗi lần tiến trình khởi động, nhân hệ điều hành đặt ngẫu nhiên địa chỉ gốc của Stack, Heap, vùng mã chính (PIE) và thư viện `libc`, khiến kẻ tấn công không biết trước địa chỉ nào để chèn vào `Saved RIP` hay chuỗi ROP.
   - **Cách bị vượt qua (*Bypass*)**: ASLR phụ thuộc hoàn toàn vào giả định **bí mật địa chỉ không bị rò rỉ**. Chỉ cần một lỗ hổng **đọc vượt biên (*Buffer Over-read*)** kiểu Heartbleed, một lỗi **Format String (`%p`)**, hoặc một con trỏ rò rỉ từ **UAF**, kẻ tấn công thu được đúng `1` địa chỉ trên `libc` hoặc Stack, trừ đi độ lệch tĩnh cố định là tính ra chính xác `100%` địa chỉ nền ASLR của toàn tiến trình!
3. **Full RELRO & CFI (*Control-Flow Integrity*)**:
   - Full RELRO khóa chặt bảng GOT thành chỉ-đọc ngay lúc khởi động (chặn đòn `%n` ghi đè GOT), còn CFI kiểm tra trước mỗi lệnh nhảy gián tiếp xem con trỏ hàm đích có nằm trong tập chữ ký hợp lệ hay không. Tuy nhiên, CFI không bảo vệ được **tấn công chỉ sửa dữ liệu (*Data-Only Attacks*)** như ghi đè biến `is_admin = 1`, khóa xác thực phiên hay đường dẫn tệp thực thi; đồng thời chi phí triển khai CFI toàn phần trên các mã C++ kế thừa phức tạp vẫn có những kẽ hở do phép ép kiểu đa hình.

Nói cách khác, hệ sinh thái C/C++ phải **xây thêm hết bức tường giảm nhẹ này đến bức tường giảm nhẹ khác** để làm khó kẻ tấn công khi lỗ hổng bộ nhớ *đã xảy ra*, trong khi một chương trình Safe Rust xóa bỏ ngay **điều kiện phát sinh lỗ hổng ngay từ mã nguồn**. Đồng thời, điều này không có nghĩa Rust coi thường Defense-in-Depth: tệp thực thi Rust mặc định trên Linux/macOS vẫn hưởng trọn ASLR (PIE), NX và Full RELRO để phòng vệ thêm cho những phần mã ngoại lai FFI hoặc các khối `unsafe` tối thiểu mà chúng ta sẽ khảo sát ở [Chương 39](./chuong_39.md).

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi lựa chọn công nghệ xây dựng hạ tầng mạng, phân tích gói tin, kho lưu trữ hay dịch vụ bảo mật, ba nhóm ngôn ngữ tiêu biểu xử lý Tam đại hiểm họa bộ nhớ theo ba triết lý đánh đổi hoàn toàn khác nhau:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JS / Go` | `Rust 2024` |
|---|---|---|---|
| **An toàn Không gian (Buffer Overflow / Over-read)** | Con trỏ thô tách rời độ dài; mặc định **không** kiểm tra biên; lỗi ghi lấn gây tham nhũng âm thầm hoặc RCE. | Kiểm tra biên tại **thời điểm chạy** (ném `IndexError` / `panic`), nhưng tốn bộ nhớ quản lý đối tượng và có rủi ro ngầm ở phần mở rộng C (*C-extensions*). | Fat pointer `(ptr, len)` kiểm tra biên tất định; trả `Option`/`Result` tường minh qua `.get()` và dùng `checked_*`; LLVM thường khử kiểm tra dư thừa trong vòng lặp. |
| **An toàn Thời gian (UAF & Double Free)** | Quản lý thủ công `malloc`/`free`; không có thông tin vòng đời trên con trỏ; dễ dính UAF, `tcache` Type Confusion và Double Free. | Dựa vào **Bộ thu gom rác (GC)** dọn dẹp theo chu kỳ; triệt tiêu UAF nhưng đánh đổi bằng chi phí RAM cao hơn và độ trễ dừng (*GC pause*) ở mức tải lớn. | **Không cần GC**: Ownership + Lifetime + Borrow Checker (`E0382`, `E0597`, `E0502`) chặn UAF/Double Free ngay lúc biên dịch; dùng `GenerationalArena` cho tay cầm động. |
| **An toàn Chuỗi định dạng (Format String)** | `printf` dùng `va_list` không đếm tham số; truyền chuỗi nhập vào `printf(s)` dẫn tới đọc/ghi Stack tùy ý (`%x`, `%s`, `%n`). | Kiểm tra số tham số lúc chạy (`TypeError` trong Python) hoặc dùng mẫu `f-string` / `fmt.Printf` có kiểm tra động (không có `%n` trong Go/Python). | `println!`, `format!` ép chuỗi đầu **bắt buộc là literal lúc biên dịch**; kiểm tra tĩnh từng placeholder theo trait `Display`/`Debug`; hoàn toàn **không có `%n`**. |
| **Tính toán Kích thước & Tràn số nguyên** | Tràn số nguyên không dấu quay vòng im lặng; tràn số nguyên có dấu là **Undefined Behavior** cho phép tối ưu xóa mất lệnh kiểm tra! | Python dùng số nguyên lớn tùy ý (tốn cấp phát); Go quay vòng im lặng (`uint`) không có `checked_*` chuẩn sẵn. | Debug tự phát hiện tràn; Release có quy tắc tất định hai pha và cung cấp bộ `checked_add`, `checked_mul`, `TryFrom` chuẩn mực ngay trên kiểu nguyên thủy. |
| **Chi phí Chạy & Ràng buộc Dự đoán** | Tốc độ tối đa nhưng rủi ro bảo mật cực cao; cần chạy fuzzing/ASan/MSan/TSan liên tục vẫn dễ sót đường nhánh. | Chi phí cấp phát Heap và GC khiến khó dùng trong nhân OS, nhúng siêu nhỏ hoặc dịch vụ độ trễ p99 siêu thấp. | Hiệu năng sát phần cứng tương đương C/C++, **100% an toàn bộ nhớ trong Safe Rust**, và cô lập rủi ro rõ ràng vào các khối `unsafe` kiểm toán được. |

#### Năm Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Truy cập mảng và lát cắt chuỗi bằng ngoặc vuông `[]` trên dữ liệu bên ngoài**:
   - ❌ **Đối mẫu**: Dùng thẳng `buf[idx]` hoặc `&text[start..start + 4]` khi `idx` hoặc `start` lấy từ gói tin mạng hay đầu vào người dùng. Tuy không tạo ra RCE như C, nhưng chỉ một `idx` vượt biên, cắt giữa ký tự UTF-8 tiếng Việt, hoặc phép cộng `start + 4` tràn `usize` sẽ kích hoạt `panic!` làm sập luồng xử lý (**Từ chối dịch vụ — DoS**).
   - ✅ **Chuẩn mực**: Dùng `buf.get(idx)`, `index.checked_add(len)`, và `text.get(index..end)` kết hợp trả về `Result<..., MemorySafetyError>` (như hàm `take_bounded_utf8` trong `ch38`), biến mọi chỉ số độc hại thành nhánh lỗi an toàn có kiểm soát.
2. **Dùng toán tử `+`, `*` và ép kiểu `as u32` khi tính kích thước bộ đệm từ đầu vào**:
   - ❌ **Đối mẫu**: Viết `let total = count * item_size + hdr;` hoặc `let len = input.len() as u32;` khiến bản `--release` quay vòng số học hoặc cắt cụt bit cao của `usize`, dễ gây sai lệch giao thức hoặc cấp phát thiếu bộ đệm ở biên giới FFI.
   - ✅ **Chuẩn mực**: Luôn đi qua `checked_mul`, `checked_add` (hoặc `saturating_*` tùy ngữ cảnh) và `u32::try_from(...)` để mọi phép tính kích thước đều được chứng minh không tràn trước khi chạm vào bước cấp phát.
3. **Tự quản lý bảng đối tượng bằng chỉ số `usize` trần không có bộ đếm thế hệ**:
   - ❌ **Đối mẫu**: Để tránh Borrow Checker khi làm đồ thị hoặc bảng phiên, lập trình viên lưu mọi phần tử vào `Vec<Option<Session>>` rồi trả về chỉ số `idx: usize` thô. Dù không có UB, nhưng khi một phiên cũ giải phóng khe `#0` và phiên admin mới chiếm lại khe `#0`, mọi mã cũ còn giữ số `0` sẽ truy cập nhầm sang tài khoản của người khác (**Lỗi Logic UAF / ABA**)!
   - ✅ **Chuẩn mực**: Dùng `ActiveSessionToken` tiêu thụ giá trị (`logout(self)`) cho vòng đời một-lần, hoặc dùng `GenerationalArena<T>` cấp phát `ArenaHandle { index, generation }` kiểm tra khớp thế hệ trong $O(1)$ ở mọi thao tác `get`/`get_mut`/`remove`.
4. **Cố vượt rào `println!(msg)` hoặc tự ghép chuỗi thô cho thông điệp động / câu truy vấn**:
   - ❌ **Đối mẫu**: Thấy `rustc` chặn `format!(user_template)` bèn đi đường vòng tự viết hàm thay thế chuỗi đơn giản bằng `.replace()`, nhưng lại thay nối tiếp khiến giá trị của tham số trước chứa chuỗi `{admin}` bị thay nhầm ở tham số sau, hoặc nuốt lỗi thiếu tham số âm thầm.
   - ✅ **Chuẩn mực**: Với in/ghi log thông thường, luôn truyền literal `println!("{user_input}")`. Nếu ứng dụng thực sự đòi hỏi mẫu định dạng động từ người dùng/cấu hình, dùng bộ quét một lượt (*single-pass parser*) với kiểu `FormatArg` tường minh như `SafeMessageFormatter::safe_template_render` — tuyệt đối không thay thế lặp nhiều vòng trên kết quả đã thay!
5. **Vội vã dùng `unsafe { slice.get_unchecked(i) }` vì sợ chi phí kiểm tra biên**:
   - ❌ **Đối mẫu**: Khi mới đọc tài liệu hiệu năng, lập trình viên gắn `unsafe { *buf.get_unchecked(i) }` vào các vòng lặp băm hay phân tích gói tin mà không đo đạc benchmark thực tế — tự tay mở lại chính lỗ hổng Buffer Overflow / Over-read của C ngay trong dự án Rust!
   - ✅ **Chuẩn mực**: Giữ `#![forbid(unsafe_code)]` ở đầu crate, viết vòng lặp trên iterator (`iter()`, `chunks_exact(N)`, `windows(N)`) hoặc kiểm tra điều kiện tiên quyết một lần ngoài vòng lặp (`assert!(slice.len() >= N)`) để LLVM tự động khử kiểm tra biên an toàn 100%.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi mổ xẻ kiến trúc crate `code/ch38/src/main.rs`, hãy lần lượt chạy `5` thí nghiệm độc lập dưới đây. Mỗi thí nghiệm bóc tách một khía cạnh cốt lõi của Tam đại hiểm họa và chứng minh cách Rust ngăn chặn nó bằng mã biên dịch được ngay trên `rustc --edition 2024`:

### Thí nghiệm 1: Mô phỏng Tràn ngăn xếp Stack Frame (`is_admin` & `Saved RIP`) vs Giáp kiểm tra biên Rust

Thí nghiệm này mô phỏng chính xác 44 byte của một Stack Frame C (`password[16]`, `is_admin`, `canary`, `saved_rbp`, `saved_rip`): ta thấy rõ cùng một payload `20` byte `'A'` lọt qua cả Stack Canary nếu `is_admin` nằm ngay sau `password`, trong khi hàm kiểm tra biên kiểu Rust chặn đứng ở byte đầu tiên mà không làm biến dạng một bit nào của ngăn xếp.

```rust
#[derive(Debug, PartialEq, Eq)]
enum Outcome { Normal, AuthBypassed, CanaryAbort, RipHijacked(u64), Blocked }

struct MiniStack { raw: [u8; 44] }

impl MiniStack {
    fn new() -> Self {
        let mut raw = [0u8; 44];
        raw[20..28].copy_from_slice(&0xDEAD_BEEF_CAFE_BA00u64.to_le_bytes()); // canary
        raw[36..44].copy_from_slice(&0x0000_5555_5555_1240u64.to_le_bytes()); // saved_rip
        Self { raw }
    }

    fn write_c_unchecked(&mut self, input: &[u8], check_canary: bool) -> Outcome {
        let n = input.len().min(self.raw.len());
        self.raw[..n].copy_from_slice(&input[..n]);
        let canary = u64::from_le_bytes(self.raw[20..28].try_into().unwrap());
        let is_admin = u32::from_le_bytes(self.raw[16..20].try_into().unwrap());
        let rip = u64::from_le_bytes(self.raw[36..44].try_into().unwrap());
        if check_canary && canary != 0xDEAD_BEEF_CAFE_BA00 {
            return Outcome::CanaryAbort;
        }
        if rip != 0x0000_5555_5555_1240 { return Outcome::RipHijacked(rip); }
        if is_admin != 0 { return Outcome::AuthBypassed; }
        Outcome::Normal
    }

    fn write_rust_safe(&mut self, input: &[u8]) -> Outcome {
        if input.len() > 16 { return Outcome::Blocked; }
        self.raw[..input.len()].copy_from_slice(input);
        Outcome::Normal
    }
}

fn main() {
    let mut s1 = MiniStack::new();
    assert_eq!(s1.write_c_unchecked(&[b'A'; 20], true), Outcome::AuthBypassed);

    let mut payload_rip = vec![b'B'; 36];
    payload_rip.extend_from_slice(&0x0040_1196u64.to_le_bytes());
    let mut s2 = MiniStack::new();
    assert_eq!(s2.write_c_unchecked(&payload_rip, false), Outcome::RipHijacked(0x0040_1196));
    let mut s3 = MiniStack::new();
    assert_eq!(s3.write_c_unchecked(&payload_rip, true), Outcome::CanaryAbort);

    let mut s_rust = MiniStack::new();
    let snapshot = s_rust.raw;
    assert_eq!(s_rust.write_rust_safe(&payload_rip), Outcome::Blocked);
    assert_eq!(s_rust.raw, snapshot); // 0 byte bị đè!
    println!("Thí nghiệm 1 OK: Stack Overflow bị chặn hoàn toàn bởi kiểm tra biên.");
}
```

### Thí nghiệm 2: Tránh Panic DoS & Bẫy UTF-8 Tiếng Việt bằng `get()` và `checked_add`

Một cái bẫy thường gặp khi chuyển từ C sang Rust là nghĩ rằng không tràn bộ đệm nghĩa là an toàn tuyệt đối. Trên thực tế, nếu một dịch vụ web viết `&text[i..i + 4]` cho chỉ số `i` lấy từ yêu cầu của người dùng, kẻ tấn công vẫn có thể đánh sập luồng máy chủ bằng ba cách: gửi `i` vượt độ dài, gửi `i = usize::MAX` gây tràn số cộng, hoặc chọn `i` rơi đúng giữa một ký tự tiếng Việt nhiều byte. Thí nghiệm này chứng minh hàm kiểm chứng an toàn xử lý trọn cả ba tình huống.

```rust
#[derive(Debug, PartialEq, Eq)]
enum SliceErr { Overflow, OutOfBounds, MidUtf8Char }

fn safe_slice_4(text: &str, index: usize) -> Result<&str, SliceErr> {
    let end = index.checked_add(4).ok_or(SliceErr::Overflow)?;
    if end > text.len() || index > text.len() {
        return Err(SliceErr::OutOfBounds);
    }
    text.get(index..end).ok_or(SliceErr::MidUtf8Char)
}

fn main() {
    // "Việt": 'V'(0..1) | 'i'(1..2) | 'ệ'(2..5, 3 byte UTF-8) | 't'(5..6)
    let word = "Việt";
    assert_eq!(safe_slice_4(word, 1), Ok("iệ"));
    assert_eq!(safe_slice_4(word, 0), Err(SliceErr::MidUtf8Char)); // Cắt ngang 'ệ' -> Err, không panic!
    assert_eq!(safe_slice_4(word, 4), Err(SliceErr::OutOfBounds));
    assert_eq!(safe_slice_4(word, usize::MAX), Err(SliceErr::Overflow));
    println!("Thí nghiệm 2 OK: Đã triệt tiêu panic DoS trên UTF-8 và tràn số usize.");
}
```

### Thí nghiệm 3: Mô phỏng `tcache` LIFO Reuse (UAF) vs `GenerationalArena` + Affine Ownership

Thí nghiệm thứ 3 tái hiện vòng đời của một lỗ hổng Use-After-Free thực thụ trên Heap: giải phóng `old_ptr`, cấp phát ngay một mảng byte giả mạo chứa địa chỉ nhảy độc hại để chiếm lại đúng khe `#0` nhờ hàng đợi LIFO, và đối chiếu với tay cầm thế hệ `(index, generation)` cùng thẻ phiên tuyến tính không `Clone`.

```rust
#[derive(Clone, Copy)]
struct Handle { idx: usize, gen_id: u64 }

struct Slot { gen_id: u64, data: Option<&'static str> }

struct MiniArena {
    slots: Vec<Slot>,
    free: Vec<usize>,
}

impl MiniArena {
    fn new() -> Self { Self { slots: Vec::new(), free: Vec::new() } }
    fn insert(&mut self, val: &'static str) -> Handle {
        if let Some(i) = self.free.pop() {
            let s = &mut self.slots[i];
            s.gen_id += 1;
            s.data = Some(val);
            return Handle { idx: i, gen_id: s.gen_id };
        }
        let i = self.slots.len();
        self.slots.push(Slot { gen_id: 1, data: Some(val) });
        Handle { idx: i, gen_id: 1 }
    }
    fn remove(&mut self, h: Handle) -> Option<&'static str> {
        let s = self.slots.get_mut(h.idx)?;
        if s.gen_id != h.gen_id { return None; }
        let out = s.data.take()?;
        s.gen_id += 1; // Tăng ngay lúc thu hồi -> chặn Double Remove & UAF!
        self.free.push(h.idx);
        Some(out)
    }
    fn get(&self, h: Handle) -> Option<&'static str> {
        let s = self.slots.get(h.idx)?;
        (s.gen_id == h.gen_id).then_some(s.data).flatten()
    }
}

fn main() {
    let mut arena = MiniArena::new();
    let old_ptr = arena.insert("user_guest");
    assert_eq!(arena.remove(old_ptr), Some("user_guest"));
    assert_eq!(arena.remove(old_ptr), None); // Chặn Double Free!

    // LIFO tái sử dụng đúng khe 0 cho phiên VIP mới!
    let new_ptr = arena.insert("vip_admin");
    assert_eq!(new_ptr.idx, old_ptr.idx);
    assert_eq!(arena.get(new_ptr), Some("vip_admin"));
    assert_eq!(arena.get(old_ptr), None); // Tay cầm cũ hoàn toàn vô hiệu dù khe 0 đang sống!
    println!("Thí nghiệm 3 OK: GenerationalArena chặn đứng cả UAF lẫn Double Free.");
}
```

### Thí nghiệm 4: Tái hiện Lỗ hổng `printf` (`%x`, `%s`, `%n`) & Định dạng Tham số hóa An toàn

Thí nghiệm này cài đặt một bộ diễn giải `printf` thu nhỏ chạy trên mảng thanh ghi/ngăn xếp giả lập để bạn tận mắt thấy chỉ thị `%x %s` đánh cắp bí mật và `%n` ghi đè biến `is_admin`, sau đó kiểm chứng cách bộ định dạng có khóa `{key}` và `format!("{input}")` vô hiệu hóa mọi ký tự `%`.

```rust
fn mini_printf(fmt: &str, stack: &[(&str, u64)], target: &mut u64) -> String {
    let mut out = String::new();
    let mut chars = fmt.chars();
    let mut idx = 0usize;
    while let Some(c) = chars.next() {
        if c != '%' { out.push(c); continue; }
        match chars.next() {
            Some('x') => {
                if let Some((_, v)) = stack.get(idx) { out.push_str(&format!("{v:x}")); }
                idx += 1;
            }
            Some('s') => {
                if let Some((s, _)) = stack.get(idx) { out.push_str(s); }
                idx += 1;
            }
            Some('n') => {
                *target = out.len() as u64; // Ghi số ký tự đã in vào biến đích!
                idx += 1;
            }
            Some(other) => { out.push('%'); out.push(other); }
            None => out.push('%'),
        }
    }
    out
}

fn main() {
    let stack = [("public", 7), ("JWT_SECRET=9941", 0x6000_8800)];
    let mut is_admin = 0u64;
    let leaked = mini_printf("%x|%s|%n", &stack, &mut is_admin);
    assert!(leaked.contains("JWT_SECRET=9941"));
    assert_eq!(is_admin, 18); // "%x|" -> "7|" (2B), "%s|" -> "JWT_SECRET=9941|" (16B) => tổng 18B!

    // Trong Rust: chuỗi người dùng chỉ là dữ liệu bên trong `{}`
    let user_input = "%x|%s|%n";
    let safe_rust = format!("[SAFE] {user_input}");
    assert_eq!(safe_rust, "[SAFE] %x|%s|%n");
    println!("Thí nghiệm 4 OK: C rò rỉ '{}' & is_admin={}, Rust giữ nguyên '{}'.",
        leaked, is_admin, safe_rust);
}
```

### Thí nghiệm 5: Tính toán Kích thước An toàn Chống Tràn Số Nguyên & Tái cấp phát `Vec`

Thí nghiệm cuối ghép hai bài học tinh tế: (1) phát hiện bẫy `count * size` quay vòng thành số nhỏ dẫn tới tràn Heap như các thư viện xử lý ảnh/mạng C hay gặp, và (2) quan sát cách `Vec` thực sự thay đổi địa chỉ con trỏ Heap (`as_ptr()`) khi vượt quá `capacity()` — giải thích vì sao quy tắc `E0502` của Rust thực sự cứu sống bạn khỏi lỗi Use-After-Free khi tái cấp phát!

```rust
fn safe_buffer_size(count: usize, elem_size: usize, max_bytes: usize) -> Option<usize> {
    let total = count.checked_mul(elem_size)?;
    (total <= max_bytes).then_some(total)
}

fn main() {
    // 1. Tràn số nguyên trước cấp phát bị chặn bởi checked_mul
    assert_eq!(safe_buffer_size(usize::MAX / 4 + 1, 8, 4096), None);
    assert_eq!(safe_buffer_size(16, 64, 4096), Some(1024));

    // 2. Chứng minh thực nghiệm: Vec thay đổi địa chỉ Heap khi tái cấp phát vượt lớp kích thước!
    let mut items = Vec::with_capacity(2);
    items.push(10u64);
    items.push(20u64);
    let addr_before = items.as_ptr() as usize;

    // Ép vượt nhiều ngưỡng sức chứa (> 64 KiB) để hệ điều hành cấp vùng Heap mới hoàn toàn!
    for i in 0..8192u64 {
        items.push(i);
    }
    let addr_after = items.as_ptr() as usize;
    assert_ne!(addr_before, addr_after);
    // Nếu trước đó Rust cho phép giữ `let r = &items[0];` xuyên qua vòng lặp `push`,
    // `r` sẽ trỏ vào `addr_before` đã bị free -> UAF! Borrow Checker chặn bằng E0502!
    println!(
        "Thí nghiệm 5 OK: Vec realloc chuyển Heap từ 0x{addr_before:x} sang 0x{addr_after:x}."
    );
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch38/src/main.rs`)**: Xây dựng trọn vẹn bộ mô phỏng và phòng thủ an toàn bộ nhớ trong **Pure-Std Rust 2024** (`#![forbid(unsafe_code)]`, `0` cảnh báo với `-D warnings`, `0` `#[allow(dead_code)]`) kèm **`25` unit tests** chạy tất định ngoại tuyến trên mọi nền tảng.

### Giải phẫu Kiến trúc Crate `ch38` & các Bất biến Thiết kế

Toàn bộ mã nguồn [`code/ch38/src/main.rs`](./code/ch38/src/main.rs) được tổ chức thành bốn khối kiến trúc gắn kết chặt chẽ, bảo đảm mọi kịch bản tấn công đều tái hiện được bằng số liệu byte chính xác mà không sử dụng bất kỳ dòng mã `unsafe` nào:

1. **Lớp Lỗi Tường minh & Giao ước Hằng số (`MemorySafetyError`, `SlotState`, `STACK_BUF_SIZE`, `DEFAULT_STACK_CANARY`)**:
   - Mọi vi phạm không gian, thời gian, cú pháp định dạng hoặc tràn số học đều đi qua `MemorySafetyError` cài đặt đầy đủ `fmt::Display` và `std::error::Error`.
   - Các địa chỉ nền ảo (`HEAP_BASE_ADDR`, `DEFAULT_SAVED_RBP`, `DEFAULT_SAVED_RIP`, `WRITABLE_ADMIN_FLAG_ADDR`) tách biệt rõ ràng giúp mọi thử nghiệm và kiểm thử cho ra dấu vết hoàn toàn tất định.
2. **Động cơ Stack Overflow & Giáp Kiểm tra Biên (`SimulatedStackFrame`, `StackLayoutOrder`, `StackWriteMode`, `SafeBufferManager`, `take_bounded_utf8`, `checked_alloc_bytes`)**:
   - `SimulatedStackFrame` mô phỏng hai bố cục ngăn xếp thực tế của trình biên dịch C (`BufferThenLocals` cho `-O0` và `LocalsThenBuffer` cho `-fstack-protector`), phản ánh đúng giới hạn thực tế của Stack Canary khi `is_admin` nằm trước canary so với khi tràn tới `saved_rip`.
   - `SafeBufferManager` áp dụng kiểm tra biên và `checked_add` ở cả `safe_write`, `safe_write_at` và `safe_read_slice` (ngăn cả lỗi Over-read kiểu Heartbleed lẫn ghi đè từng phần khi thất bại).
3. **Động cơ Heap UAF / Double Free & Phòng thủ Thế hệ (`SimulatedHeap`, `RawHeapPtr`, `ActiveSessionToken`, `GenerationalArena`, `ArenaHandle`)**:
   - `SimulatedHeap` cài đặt hàng đợi LIFO `tcache_freelist` kích thước `64` byte/khe, cho phép quan sát trực tiếp hiện tượng `alloc_spray_blob` chiếm lại chính xác địa chỉ vừa `free_raw` để kích hoạt `TypeConfusionHijack` trên `deref_session_unchecked`, trong khi `deref_session_checked` chặn đứng qua bộ đếm thế hệ.
   - Ở phía sản xuất an toàn, `ActiveSessionToken` khóa vòng đời bằng Move Semantics (không `Clone`, không `Copy`), còn `GenerationalArena<T>` tăng `generation` ở cả bước `remove` lẫn bước tái cấp phát `insert` để triệt tiêu cả UAF, ABA lẫn Double Free.
4. **Động cơ Format String & Bộ Định dạng An toàn (`SimulatedPrintfEnv`, `PrintfTrace`, `SafeMessageFormatter`, `FormatArg`)**:
   - `SimulatedPrintfEnv::unsafe_printf` mô phỏng trung thực cách `printf` bước qua `stack_words`, hỗ trợ cả `%x`, `%p`, `%d`, `%c`, `%s`, độ rộng đệm (`%64c`), chỉ thị vị trí (%6\$n) và ghi ngược vào `writable_mem`.
   - `SafeMessageFormatter` cung cấp ba tầng bảo vệ cho Rust thực chiến: `safe_literal_render`, bộ kiểm toán `audit_untrusted_format_input` / `reject_if_format_attack` phát hiện các chỉ thị C độc hại, và `safe_template_render` kết xuất mẫu động một lượt không bao giờ duyệt ngăn xếp hay cho phép ghi đè bộ nhớ.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình hệ thống bằng Rust 2024 để thay thế các đoạn mã C dễ dính Tam đại hiểm họa, trình biên dịch `rustc` chủ động chặn đứng những thao tác bộ nhớ nguy hiểm ngay từ lúc biên dịch qua năm mã lỗi `E0xxx` đặc trưng dưới đây (cùng phép kiểm tra chuỗi định dạng tĩnh cho macro `println!` / `format!`):

| Mã lỗi | Thông báo mẫu từ `rustc` | Liên hệ Bảo mật & Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0382** | ``borrow of moved value: `tok` `` | **Chặn Use-After-Free & Double Free**: Đã chuyển giao quyền sở hữu `ActiveSessionToken` vào `logout(self)` hoặc `drop()`, rồi lại cố truy cập hoặc đóng lần thứ hai. | Không giữ tham chiếu hay dùng lại tài nguyên đã đóng; nếu cần chia sẻ nhiều chủ sở hữu hợp lệ, hãy dùng `Rc`/`Arc` hoặc cấp phát lại phiên mới. |
| **E0597** | `` `local` does not live long enough `` | **Chặn Dangling Stack Pointer**: Tham chiếu mượn từ một biến cục bộ trên Stack (`local`) cố sống sót ra ngoài khối ngoặc nhọn sau khi biến đó đã bị hủy. | Trả về giá trị sở hữu (`String`, `Vec<u8>`) thay vì tham chiếu `&str`, hoặc khai báo biến chủ sở hữu ở phạm vi bao ngoài đủ dài. |
| **E0502** | ``cannot borrow `*buf` as mutable because it is also borrowed as immutable`` | **Chặn UAF khi Tái cấp phát Heap**: Đang giữ lát cắt `&buf[0..4]` trỏ vào vùng Heap cũ của `Vec`, nhưng lại gọi `buf.push(99)` có thể tái cấp phát và giải phóng vùng cũ. | Đọc xong lát cắt hoặc chép giá trị cần thiết trước khi gọi `push()`, nhờ đó trình kiểm tra mượn NLL kết thúc mượn đọc kịp thời. |
| **E0499** | ``cannot borrow `*buf` as mutable more than once at a time`` | **Chặn Xung đột Ghi Chồng lấn**: Tạo đồng thời hai lát cắt khả biến `&mut buf[0..4]` và `&mut buf[4..8]` từ cùng một đối tượng khả biến mà trình biên dịch chưa thấy sự tách rời. | Dùng `let (left, right) = buf.split_at_mut(4);` để chứng minh tĩnh rằng hai vùng nhớ hoàn toàn không giao nhau. |
| **E0507** | ``cannot move out of `*tok` which is behind a shared reference`` | **Chặn Nhân bản Lén Tài nguyên Tuyến tính**: Cố rút quyền sở hữu ra khỏi `&ActiveSessionToken` để gọi `logout(*tok)` trong khi kiểu dữ liệu cố ý không cài đặt `Copy` hay `Clone`. | Chỉ truyền `ActiveSessionToken` theo giá trị vào hàm thực sự nắm quyền kết thúc phiên; giữ các hàm đọc trung gian nhận `&ActiveSessionToken`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Khi Chặn Tam đại hiểm họa

Đoạn mã minh họa dưới đây gộp cả năm lỗi mượn/sở hữu lẫn lỗi truyền biến động vào `println!` — đây là những sai lầm điển hình trong C/C++ nếu chuyển thẳng tư duy sang Rust mà chưa tuân thủ kỷ luật bộ nhớ:

```rust,ignore
// ❌ ĐOẠN MÃ CỐ TÌNH GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
struct SessionToken {
    user: String,
}

fn close_session(_tok: SessionToken) {}

fn demo_e0382(tok: SessionToken) {
    close_session(tok);          // Quyền sở hữu bị Move -> giải phóng tại đây!
    println!("{}", tok.user);    // E0382: Chặn Use-After-Free!
}

fn demo_e0597() {
    let dangling: &str;
    {
        let local = String::from("secret_key");
        dangling = local.as_str(); // Mượn vùng nhớ Stack/Heap cục bộ
    }                              // `local` bị Drop -> E0597 chặn con trỏ lơ lửng!
    println!("{dangling}");
}

fn demo_e0502(buf: &mut Vec<u8>) {
    let head = &buf[0..4];       // Giữ tham chiếu trỏ vào vùng đệm cũ của Vec
    buf.push(99);                // E0502: `push` có thể realloc & free vùng cũ!
    println!("{:?}", head);
}

fn demo_e0499(buf: &mut [u8]) {
    let left = &mut buf[0..4];
    let right = &mut buf[4..8];  // E0499: hai `&mut` chồng lấn cùng mượn `*buf`!
    left[0] = right[0];
}

fn demo_e0507(tok: &SessionToken) {
    close_session(*tok);         // E0507: cấm di chuyển khỏi `&SessionToken`!
}

fn demo_fmt_literal(user_input: &str) {
    println!(user_input);        // Lỗi Format String: bắt buộc phải là chuỗi literal!
}
```

Đầu ra chẩn đoán nguyên bản thu được trực tiếp từ `rustc --edition 2024`:

```text
error: format argument must be a string literal
  --> /tmp/ch38_diag.rs:34:14
   |
34 |     println!(user_input);
   |              ^^^^^^^^^^
   |
help: you might be missing a string literal to format with
   |
34 |     println!("{}", user_input);
   |              +++++

error[E0382]: borrow of moved value: `tok`
 --> /tmp/ch38_diag.rs:9:20
  |
7 | fn demo_e0382(tok: SessionToken) {
  |               --- move occurs because `tok` has type `SessionToken`, which does not implement the `Copy` trait
8 |     close_session(tok);
  |                   --- value moved here
9 |     println!("{}", tok.user);
  |                    ^^^^^^^^ value borrowed here after move

error[E0597]: `local` does not live long enough
 --> /tmp/ch38_e0597.rs:5:20
  |
4 |         let local = String::from("secret_key");
  |             ----- binding `local` declared here
5 |         dangling = local.as_str();
  |                    ^^^^^ borrowed value does not live long enough
6 |     }
  |     - `local` dropped here while still borrowed
7 |     println!("{dangling}");
  |                -------- borrow later used here

error[E0502]: cannot borrow `*buf` as mutable because it is also borrowed as immutable
  --> /tmp/ch38_diag.rs:19:5
   |
18 |     let head = &buf[0..4];
   |                 --- immutable borrow occurs here
19 |     buf.push(99);
   |     ^^^^^^^^^^^^ mutable borrow occurs here
20 |     println!("{:?}", head);
   |                      ---- immutable borrow later used here

error[E0499]: cannot borrow `*buf` as mutable more than once at a time
  --> /tmp/ch38_diag.rs:25:22
   |
24 |     let left = &mut buf[0..4];
   |                     --- first mutable borrow occurs here
25 |     let right = &mut buf[4..8];
   |                      ^^^ second mutable borrow occurs here
26 |     left[0] = right[0];
   |     ------- first borrow later used here
   |
   = help: use `.split_at_mut(position)` to obtain two mutable non-overlapping sub-slices

error[E0507]: cannot move out of `*tok` which is behind a shared reference
  --> /tmp/ch38_diag.rs:30:19
   |
30 |     close_session(*tok);
   |                   ^^^^ move occurs because `*tok` has type `SessionToken`, which does not implement the `Copy` trait
```

Nhìn dòng chẩn đoán đầu tiên và năm lỗi `E0xxx` tiếp theo, ta thấy toàn bộ Tam đại hiểm họa bộ nhớ đã được trình biên dịch hóa giải thành **những thông điệp chỉ đích danh nguyên nhân và gợi ý sửa ngay tại chỗ** (`println!("{}", user_input);` hoặc `.split_at_mut(position)`). Thay vì âm thầm tạo ra một lỗ hổng RCE nằm chờ ngày bị khai thác trên máy chủ sản xuất, Rust ép mọi giả định sai về quyền sở hữu, vòng đời và chuỗi định dạng phải lộ mặt trước khi một tệp nhị phân nào kịp được tạo ra.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Nguồn gốc của ~70% CVE nghiêm trọng**: Cả ba lỗ hổng Buffer Overflow, Use-After-Free và Format Strings đều phát sinh khi một con trỏ thô bị tách khỏi siêu dữ liệu ranh giới không gian, dấu mốc vòng đời thời gian hoặc kiểm tra kiểu đối số trên vùng địa chỉ phẳng Von Neumann.
2. **Buffer Overflow & Over-read**: Trên Stack x86-64, ghi vượt biên mảng đi ngược chiều Stack tới đè lên biến cục bộ (`is_admin`), `Saved RBP` và `Saved RIP`; ngoài ra, đọc vượt biên kiểu Heartbleed và tràn số nguyên trước cấp phát (`count * size`) cũng nguy hiểm không kém. Rust triệt tiêu bằng con trỏ béo `(ptr, len)`, `.get()`, `copy_from_slice` và toán tử `checked_*`.
3. **Use-After-Free, Double Free & `tcache` LIFO**: Bộ cấp phát Heap tái sử dụng khe vừa giải phóng theo thứ tự LIFO để tối ưu cache CPU — vô tình biến UAF thành đòn *Type Confusion* hoàn hảo qua *Heap Spraying*. Rust diệt tận gốc bằng Ownership/Borrow Checker (`E0382`, `E0597`, `E0502`) kết hợp `GenerationalArena` khi cần tay cầm động.
4. **Format String & Hệ thống `format_args!`**: Hàm C `printf(user_input)` duyệt mù qua thanh ghi ABI và Stack khi gặp `%x`, `%s`, `%n` (ghi ngược số ký tự ra bộ nhớ). Rust bắt buộc mẫu định dạng của `println!` / `format!` là chuỗi literal kiểm tra tĩnh lúc biên dịch, loại bỏ `%n`, và dùng mẫu `{key}` tham số hóa khi cần định dạng động.
5. **Giới hạn của Giáp truyền thống & Giá trị của Safe Rust**: Stack Canary, ASLR và NX chỉ là biện pháp giảm nhẹ mang tính xác suất dễ bị vượt qua khi rò rỉ một địa chỉ; chỉ khi kết hợp thiết kế không `unsafe` (`#![forbid(unsafe_code)]`) làm mặc định, các lớp phòng thủ hệ điều hành mới thực sự phát huy tối đa vai trò tuyến cuối.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ đệm vòng bất khả tràn `SafeRingBuffer`)**:
   Xây dựng cấu trúc `pub struct SafeRingBuffer` có dung lượng cố định `CAP = 8` byte (`buf: [u8; 8]`, `head: usize`, `tail: usize`, `count: usize`). Cài đặt `new()`, `push(&mut self, byte: u8)` (ghi đè byte cũ nhất khi đầy, không bao giờ ghi ra ngoài mảng), `pop(&mut self) -> Option<u8>`, `peek(&self) -> Option<u8>`, `len(&self) -> usize`, `is_empty(&self) -> bool`, và `write_slice(&mut self, data: &[u8]) -> Result<usize, MemorySafetyError>` từ chối bằng `MemorySafetyError::BufferOverflowBlocked` (từ crate `ch38`) nếu `data.len() > CAP`. Viết `#[test]` kiểm chứng đẩy `100` byte liên tiếp vẫn giữ `len() == 8` và còn lại đúng `92..=99`.

2. **Bài tập 2 (Trung bình — Trích xuất UTF-8 an toàn `take_4_bytes` & Bộ giải mã gói tin chống Heartbleed)**:
   Sử dụng `MemorySafetyError` từ crate `ch38`, cài đặt:
   - Hàm `pub fn take_4_bytes(text: &str, index: usize) -> Result<&str, MemorySafetyError>` trích đúng `4` byte tại `index`, trả lỗi tường minh (tuyệt đối không `panic!`) cho cả ba tình huống: tràn số `index + 4` (`ArithmeticOverflow`), vượt độ dài (`InvalidSliceBounds`), và cắt đôi ký tự tiếng Việt nhiều byte (`InvalidUtf8Boundary`).
   - Hàm `pub fn parse_length_prefixed_packet(raw: &[u8], max_payload: usize) -> Result<&[u8], MemorySafetyError>` đọc 2 byte đầu (Little-Endian `u16`) làm độ dài khai báo của payload rồi trả về lát cắt payload thực tế — chặn đứng hoàn toàn kỹ thuật Heartbleed gửi độ dài khai báo lớn hơn số byte thực sự có trong `raw` hoặc lớn hơn `max_payload`. Viết `#[test]` kiểm chứng đủ các ca biên.

3. **Bài tập 3 (Nâng cao — Kho Phiên An toàn `SafeSessionVault` tích hợp `GenerationalArena` & `SafeMessageFormatter`)**:
   Kết hợp `GenerationalArena`, `ArenaHandle`, `SafeUserSession`, `SafeMessageFormatter`, `FormatArg` và `MemorySafetyError` của crate `ch38` để xây dựng `pub struct SafeSessionVault` quản lý phiên đăng nhập:
   - `open_session(&mut self, username: &str, is_admin: bool) -> Result<ArenaHandle, MemorySafetyError>`: từ chối ngay `username` chứa chỉ thị định dạng C nguy hiểm thông qua `SafeMessageFormatter::reject_if_format_attack` trước khi chèn vào `GenerationalArena`.
   - `render_banner(&self, handle: ArenaHandle, template: &str) -> Result<String, MemorySafetyError>`: tra cứu phiên qua `handle` (tự động chặn mọi `ArenaHandle` cũ sau khi thu hồi bằng `UseAfterFreeDetected`) và kết xuất thông điệp bằng `SafeMessageFormatter::safe_template_render` với các tham số `{user}` và `{admin}`.
   - `revoke_session(&mut self, handle: ArenaHandle) -> Result<SafeUserSession, MemorySafetyError>`: thu hồi phiên an toàn. Viết `#[test]` kiểm chứng trọn vẹn chuỗi: mở phiên có payload độc hại bị từ chối, mở phiên sạch -> kết xuất banner -> thu hồi -> chèn phiên mới vào cùng khe -> truy cập bằng `handle` cũ bị chặn với `UseAfterFreeDetected`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Mấu chốt an toàn nằm ở phép chia lấy dư `(idx + 1) % CAP` cho cả `head` và `tail`: dù bạn đẩy `100` hay `1.000.000` byte, chỉ số luôn nằm gọn trong `0..8`. Với `write_slice`, kiểm tra `data.len() > CAP` trước rồi mới lặp `push` từng byte để bảo đảm khi quá tải sẽ trả `Err(MemorySafetyError::BufferOverflowBlocked { ... })` mà không làm thay đổi trạng thái cũ của bộ đệm vòng.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
const RING_CAP: usize = 8;

/// Bộ đệm vòng cố định 8 byte: toán tử `% RING_CAP` bảo đảm không bao giờ vượt biên.
pub struct SafeRingBuffer {
    buf: [u8; RING_CAP],
    head: usize,
    tail: usize,
    count: usize,
}

impl SafeRingBuffer {
    pub fn new() -> Self {
        Self {
            buf: [0u8; RING_CAP],
            head: 0,
            tail: 0,
            count: 0,
        }
    }

    /// Ghi đè byte cũ nhất nếu đã đầy, tuyệt đối không bao giờ ghi ra ngoài mảng.
    pub fn push(&mut self, byte: u8) {
        self.buf[self.tail] = byte;
        self.tail = (self.tail + 1) % RING_CAP;
        if self.count == RING_CAP {
            self.head = (self.head + 1) % RING_CAP;
        } else {
            self.count += 1;
        }
    }

    /// Đọc và lấy byte cũ nhất ra khỏi hàng đợi.
    pub fn pop(&mut self) -> Option<u8> {
        if self.count == 0 {
            return None;
        }
        let b = self.buf[self.head];
        self.head = (self.head + 1) % RING_CAP;
        self.count -= 1;
        Some(b)
    }

    pub fn peek(&self) -> Option<u8> {
        (self.count > 0).then(|| self.buf[self.head])
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Ghi nguyên một lát cắt nếu độ dài không vượt sức chứa `RING_CAP`.
    pub fn write_slice(&mut self, data: &[u8]) -> Result<usize, MemorySafetyError> {
        if data.len() > RING_CAP {
            return Err(MemorySafetyError::BufferOverflowBlocked {
                attempted: data.len(),
                capacity: RING_CAP,
                offset: 0,
            });
        }
        for &b in data {
            self.push(b);
        }
        Ok(data.len())
    }
}

#[test]
fn ring_buffer_writing_100_bytes_never_overflows() {
    let mut ring = SafeRingBuffer::new();
    assert!(ring.is_empty());
    assert_eq!(ring.peek(), None);

    for b in 0..100u8 {
        ring.push(b);
    }
    assert_eq!(ring.len(), RING_CAP);
    assert_eq!(ring.peek(), Some(92));

    let remaining: Vec<u8> = std::iter::from_fn(|| ring.pop()).collect();
    assert_eq!(remaining, vec![92, 93, 94, 95, 96, 97, 98, 99]);
    assert!(ring.is_empty());

    // Ghi lát cắt vượt sức chứa -> chặn sạch, không ghi nửa vời
    assert_eq!(
        ring.write_slice(&[1u8; 9]).unwrap_err(),
        MemorySafetyError::BufferOverflowBlocked {
            attempted: 9,
            capacity: RING_CAP,
            offset: 0,
        }
    );
    assert!(ring.is_empty());
    assert_eq!(ring.write_slice(&[10, 20, 30]), Ok(3));
    assert_eq!(ring.pop(), Some(10));
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Với `take_4_bytes`, bạn có thể gọi trực tiếp `take_bounded_utf8(text, index, 4)` từ crate `ch38` hoặc tự kiểm tra `index.checked_add(4)` rồi đối chiếu `end > text.len()` trước khi gọi `text.get(index..end)`. Với `parse_length_prefixed_packet`, trước hết kiểm tra `raw.len() < 2` (`InvalidSliceBounds`), giải mã `declared_len = usize::from(u16::from_le_bytes([raw[0], raw[1]]))`, kiểm tra `declared_len > max_payload` (`BufferOverflowBlocked`), rồi dùng `raw.get(2..2 + declared_len)` để chặn đứng Over-read khi gói tin gửi khống độ dài!
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
/// Trích xuất đúng 4 byte bắt đầu tại `index`, không bao giờ panic ngay cả khi gặp UTF-8 hay usize::MAX.
pub fn take_4_bytes(text: &str, index: usize) -> Result<&str, MemorySafetyError> {
    take_bounded_utf8(text, index, 4)
}

/// Giải mã gói tin `[u16 LE declared_len][payload...]` có hàng rào chống đọc vượt biên kiểu Heartbleed.
pub fn parse_length_prefixed_packet(
    raw: &[u8],
    max_payload: usize,
) -> Result<&[u8], MemorySafetyError> {
    if raw.len() < 2 {
        return Err(MemorySafetyError::InvalidSliceBounds {
            index: 0,
            len: 2,
            total: raw.len(),
        });
    }
    let declared_len = usize::from(u16::from_le_bytes([raw[0], raw[1]]));
    if declared_len > max_payload {
        return Err(MemorySafetyError::BufferOverflowBlocked {
            attempted: declared_len,
            capacity: max_payload,
            offset: 2,
        });
    }
    let end = 2usize
        .checked_add(declared_len)
        .ok_or(MemorySafetyError::ArithmeticOverflow)?;
    raw.get(2..end).ok_or(MemorySafetyError::InvalidSliceBounds {
        index: 2,
        len: declared_len,
        total: raw.len(),
    })
}

#[test]
fn safe_slicing_and_heartbleed_packet_defense() {
    assert_eq!(take_4_bytes("abcdefgh", 0), Ok("abcd"));
    assert_eq!(take_4_bytes("abcdefgh", 4), Ok("efgh"));
    assert!(matches!(
        take_4_bytes("abc", 0),
        Err(MemorySafetyError::InvalidSliceBounds { .. })
    ));
    assert_eq!(
        take_4_bytes("abcdefgh", usize::MAX),
        Err(MemorySafetyError::ArithmeticOverflow)
    );
    let viet = "Việt";
    assert!(matches!(
        take_4_bytes(viet, 0),
        Err(MemorySafetyError::InvalidUtf8Boundary { index: 0, end: 4 })
    ));
    assert_eq!(take_4_bytes(viet, 1), Ok("iệ"));

    // Gói hợp lệ: độ dài 4, payload "PING"
    let valid_pkt = [4u8, 0, b'P', b'I', b'N', b'G'];
    assert_eq!(parse_length_prefixed_packet(&valid_pkt, 64), Ok(&b"PING"[..]));

    // Gói kiểu Heartbleed: chỉ gửi 1 byte 'A' nhưng khai báo độ dài 500 byte!
    let heartbleed_pkt = [244u8, 1, b'A']; // 500 = 0x01F4 LE
    assert!(matches!(
        parse_length_prefixed_packet(&heartbleed_pkt, 1024),
        Err(MemorySafetyError::InvalidSliceBounds {
            index: 2,
            len: 500,
            total: 3,
        })
    ));
    assert!(matches!(
        parse_length_prefixed_packet(&heartbleed_pkt, 64),
        Err(MemorySafetyError::BufferOverflowBlocked {
            attempted: 500,
            capacity: 64,
            offset: 2,
        })
    ));
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Khai báo `pub struct SafeSessionVault { arena: GenerationalArena<SafeUserSession> }`. Trong `open_session`, gọi `SafeMessageFormatter::reject_if_format_attack(username)?;` trước khi gọi `self.arena.insert(SafeUserSession::new(username, is_admin))`. Trong `render_banner`, gọi `let sess = self.arena.get(handle)?;` rồi gọi `SafeMessageFormatter::safe_template_render(template, &[("user", FormatArg::Str(&sess.username)), ("admin", FormatArg::Bool(sess.is_admin))])`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
/// Kho phiên kết hợp kiểm soát thế hệ (chống UAF/ABA) và lọc chuỗi định dạng an toàn.
#[derive(Default)]
pub struct SafeSessionVault {
    arena: GenerationalArena<SafeUserSession>,
}

impl SafeSessionVault {
    pub fn new() -> Self {
        Self {
            arena: GenerationalArena::new(),
        }
    }

    pub fn open_session(
        &mut self,
        username: &str,
        is_admin: bool,
    ) -> Result<ArenaHandle, MemorySafetyError> {
        SafeMessageFormatter::reject_if_format_attack(username)?;
        Ok(self.arena.insert(SafeUserSession::new(username, is_admin)))
    }

    pub fn render_banner(
        &self,
        handle: ArenaHandle,
        template: &str,
    ) -> Result<String, MemorySafetyError> {
        let session = self.arena.get(handle)?;
        SafeMessageFormatter::safe_template_render(
            template,
            &[
                ("user", FormatArg::Str(&session.username)),
                ("admin", FormatArg::Bool(session.is_admin)),
            ],
        )
    }

    pub fn revoke_session(&mut self, handle: ArenaHandle) -> Result<SafeUserSession, MemorySafetyError> {
        self.arena.remove(handle)
    }
}

#[test]
fn session_vault_blocks_format_attack_and_uaf_on_reuse() {
    let mut vault = SafeSessionVault::new();

    // 1. Chặn tên người dùng cài bẫy Format String
    assert!(matches!(
        vault.open_session("guest_%x_%6$n", false),
        Err(MemorySafetyError::FormatAttackBlocked { .. })
    ));

    // 2. Mở phiên sạch -> kết xuất banner động an toàn
    let h1 = vault.open_session("minh", false).unwrap();
    let msg = vault
        .render_banner(h1, "Xin chào {user} (admin={admin})")
        .unwrap();
    assert_eq!(msg, "Xin chào minh (admin=false)");

    // 3. Thu hồi phiên rồi chèn phiên admin mới vào ĐÚNG khe cũ (kích hoạt logic tái sử dụng LIFO)
    let removed = vault.revoke_session(h1).unwrap();
    assert_eq!(removed.username, "minh");
    let h2 = vault.open_session("root_admin", true).unwrap();
    assert_eq!(h2.index(), h1.index());

    // 4. Tay cầm cũ h1 tuyệt đối không thể đọc nhầm phiên admin mới!
    assert!(matches!(
        vault.render_banner(h1, "Xin chào {user}"),
        Err(MemorySafetyError::UseAfterFreeDetected {
            slot_index: 0,
            pointer_gen: 1,
            slot_gen: 3,
            state: SlotState::Live,
        })
    ));
    assert_eq!(
        vault.render_banner(h2, "Xin chào {user} (admin={admin})").unwrap(),
        "Xin chào root_admin (admin=true)"
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Remzi H. Arpaci-Dusseau & Andrea C. Arpaci-Dusseau — *Operating Systems: Three Easy Pieces (OSTEP)*: Ch. 13–23 (Virtual Memory & Address Spaces).
2. The Rustonomicon — *Meet Safe and Unsafe Rust & Foreign Function Interface (FFI)* (<https://doc.rust-lang.org/nomicon/>).
3. Aleph One (Elias Levy) — *Smashing The Stack For Fun And Profit* (Phrack 49, 1996) & Adam Shostack — *Threat Modeling: Designing for Security* (Wiley, 2014).
