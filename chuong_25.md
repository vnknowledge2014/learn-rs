# Chương 25: Độ phức tạp tính toán & Trực quan hóa Big-O (Computational Complexity & Big-O Visualized)

## Giới thiệu & Mục tiêu học tập

Ngày 2 tháng 7 năm 2019, một bản cập nhật quy tắc tường lửa ứng dụng web (WAF) của Cloudflare đã kích hoạt sự cố sập mạng toàn cầu kéo dài khoảng 27 phút. Thủ phạm không phải một cuộc tấn công mạng quy mô lớn hay lỗi rò rỉ bộ nhớ, mà là một biểu thức chính quy (regex) duy nhất rơi vào trạng thái quay lui thảm họa (*catastrophic backtracking*) với độ phức tạp hàm mũ $O(2^N)$: chỉ cần vài chục ký tự đầu vào phù hợp, CPU trên hàng loạt nút biên toàn cầu lập tức chạm trần 100% và đóng băng toàn bộ lưu lượng HTTP. Trước đó, năm 2016, Stack Overflow cũng từng tê liệt vì một hàm cắt khoảng trắng chạy ở bậc $O(N^2)$ trên bài đăng khoảng 20.000 ký tự; và năm 2021, cộng đồng phát hiện màn hình tải kéo dài hơn sáu phút của *GTA Online* bắt nguồn từ một vòng lặp đọc tệp JSON 10 MB gọi lại hàm đếm độ dài chuỗi `strlen` tốn $O(N)$ bên trong vòng lặp $O(N)$ — tạo ra nút thắt $O(N^2)$ hoàn toàn vô hình lúc thử nghiệm với dữ liệu nhỏ.

Trong hệ sinh thái Rust, việc biên dịch thành mã máy gốc không có bộ thu gom rác (*Garbage Collector*) không tự động miễn nhiễm bạn trước những thảm họa tương tự. Ngay cả ở pha biên dịch, một *TT Muncher* viết bằng `macro_rules!` như bạn đã khảo sát tại [Chương 22](./chuong_22.md) cũng có thể đẩy thời gian `cargo build` phình to theo bậc $O(N^2)$ nếu nuốt từng thẻ bài đệ quy mà không kiểm soát độ sâu. Viết một đoạn mã chạy đúng trên mười phần tử thử nghiệm chỉ mới đi được nửa chặng đường của kỹ sư hệ thống; nửa còn lại mang tính sống còn là trả lời trước được câu hỏi: **khi kích thước đầu vào $N$ tăng gấp 100 lần hay 1.000.000 lần, thời gian thực thi và mức tiêu thụ RAM sẽ co giãn theo đường thẳng dịu nhẹ hay vọt thẳng đứng làm sập tiến trình?**

Chương 25 mở đầu **Chủ đề 5: Cấu trúc dữ liệu & Giải thuật trong Rust (Data Structures & Algorithms — DSA)** bằng cách kết nối trực tiếp phần cứng CPU và phân cấp bộ nhớ đệm từ [Chương 01](./chuong_01.md), bố cục Ngăn xếp (*Stack*) và Vùng nhớ tự do (*Heap*) từ [Chương 05](./chuong_05.md), cơ chế quyền sở hữu (*ownership*) cùng lát cắt mượn `&[T]` từ [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md), cũng như tư duy bộ lặp lười biếng ở [Chương 14](./chuong_14.md). Sau khi làm chủ sáu lớp tăng trưởng tiệm cận, chi phí khấu hao và tính cục bộ phần cứng trong chương này, bạn sẽ có nền móng vững chắc để đi tiếp sang mảng và `Vec` ở [Chương 26](./chuong_26.md), danh sách liên kết và trượt bộ nhớ đệm ở [Chương 27](./chuong_27.md), ngăn xếp và hàng đợi ở [Chương 28](./chuong_28.md), cây nhị phân tìm kiếm ở [Chương 29](./chuong_29.md), cũng như bảng băm và đồ thị ở [Chương 30](./chuong_30.md). Toàn bộ thuật ngữ Việt–Anh trong bài được chuẩn hóa thống nhất theo [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân tích độ phức tạp thời gian và không gian bằng đếm bước thực thi thay vì đoán bằng mắt.
- Phân biệt sáu cấp tăng trưởng Big-O từ hằng số O(1) tới hàm mũ O(2^N) trên dữ liệu thực.
- Giải thích vì sao bộ nhớ đệm L1/L2/L3 tạo cách biệt lớn dù cùng độ phức tạp O(N).
- Đo hiệu năng trung thực trong Rust 2024 với `Instant`, `black_box` và bộ đếm thao tác tất định.
- Nhận diện đánh đổi thời gian với bộ nhớ, chi phí khấu hao và lỗ hổng ReDoS hoặc HashDoS.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy gác lại các công thức giải tích phức tạp và bước vào một **trung tâm tổ chức sự kiện và bếp tiệc quy mô công nghiệp**. Cùng một đội ngũ đầu bếp và phục vụ, tốc độ vận hành sụp đổ hay trơn tru hoàn toàn phụ thuộc vào *quy trình phối hợp* khi lượng khách $N$ tăng từ bàn tiệc nhỏ $10$ người lên đại tiệc $1.000$ người:

```text
┌────────────────────────────────────────────────────────────────────────────────────┐
│                 HÌNH TƯỢNG HÓA SÁU CẤP ĐỘ PHỨC TẠP BIG-O TRONG BẾP TIỆC            │
├────────────────────────────────────────────────────────────────────────────────────┤
│  KÝ HIỆU     │  QUY TRÌNH TRONG TRUNG TÂM SỰ KIỆN      │  KHI KHÁCH TĂNG 10 -> 1K  │
├──────────────┼─────────────────────────────────────────┼───────────────────────────┤
│  O(1)        │ Bấm 1 công tắc bật sáng cả hội trường   │ Vẫn đúng 1 giây duy nhất  │
│  O(log N)    │ Mở đôi sổ khách mời đã xếp thứ tự A-Z   │ Từ ~4 lần lật lên ~10 lần │
│  O(N)        │ Rửa lần lượt từng chiếc bát sau tiệc    │ Từ 10 phút lên 1.000 phút │
│  O(N log N)  │ Chia bát theo 2 nhánh, sắp xếp rồi gộp  │ Từ ~33 bước lên ~10.000   │
│  O(N^2)      │ Mọi khách đều đi bắt tay tất cả người   │ Từ 45 cái lên ~500.000!   │
│  O(2^N)      │ Thử mọi tổ hợp món ăn có/không cho N vị │ Vượt xa tuổi của vũ trụ   │
└──────────────┴─────────────────────────────────────────┴───────────────────────────┘
```

- **Cấp độ $O(1)$ — Thời gian hằng số (*Constant Time*)**: Bước vào hội trường và bấm công tắc đèn tổng, hoặc đọc số ghế in sẵn trên tấm vé khách đưa ngay tại cổng. Dù hội trường có $10$ khách hay $10.000$ khách, động tác bấm công tắc chỉ tiêu tốn đúng một nhịp thời gian cố định. Trong Rust, truy cập phần tử qua chỉ số mảng `slice.get(index)` chính là thao tác $O(1)$ vì CPU chỉ việc lấy địa chỉ nền cộng thêm độ dịch chuyển `index * size_of::<T>()` mà không cần bước qua bất kỳ phần tử nào đứng trước.
- **Cấp độ $O(\log N)$ — Thời gian logarit (*Logarithmic Time*)**: Cầm cuốn sổ danh bạ $1.024$ trang đã sắp xếp từ A đến Z để tìm tên một vị khách. Thay vì lật từng trang từ trang 1, bạn mở ngay giữa cuốn sách tại trang $512$. Chỉ với một ánh nhìn, bạn biết tên cần tìm nằm ở nửa sau và lập tức gạt bỏ toàn bộ $512$ trang đầu. Mỗi lần lật, một nửa không gian tìm kiếm bị xóa sổ. Vì $2^{10} = 1.024$, cuốn sổ $1.024$ trang chỉ tốn tối đa $10$–$11$ lần lật; kể cả sổ dày $1.048.576$ trang cũng chỉ cần đúng $20$–$21$ lần lật!
- **Cấp độ $O(N)$ — Thời gian tuyến tính (*Linear Time*)**: Thu dọn và rửa sạch $N$ chiếc bát đĩa sau bữa tiệc, hoặc thử từng chiếc chìa khóa trong một chùm $N$ chiếc chìa không gắn nhãn cho tới khi mở được cửa. Nếu quy mô bữa tiệc tăng gấp đôi, số bát cần rửa tăng đúng gấp đôi; khối lượng công việc tăng thẳng đều theo đường thẳng tỷ lệ thuận với $N$.
- **Cấp độ $O(N \log N)$ — Thời gian tuyến tính-logarit (*Linearithmic Time*)**: Sắp xếp lại toàn bộ phiếu gọi món của $N$ thực khách theo mã bàn bằng chiến lược **Chia để trị (*Divide and Conquer*)**. Bạn chia xấp phiếu làm đôi, mỗi phụ bếp lại chia tiếp thành từng xấp nhỏ hơn cho đến khi mỗi xấp chỉ còn một tờ, rồi ghép từng cặp xấp đã có thứ tự lại với nhau. Quá trình chia đôi diễn ra theo độ sâu $\log_2 N$ tầng, và ở mỗi tầng bạn xử lý tổng cộng đúng $N$ tờ phiếu, tạo nên mức chi phí chuẩn mực của hầu hết các thuật toán sắp xếp hiệu năng cao như Merge Sort hay Quicksort.
- **Cấp độ $O(N^2)$ — Thời gian bậc hai (*Quadratic Time*)**: Người dẫn chương trình yêu cầu tất cả $N$ vị khách phải đứng dậy bắt tay giao lưu với từng người khách còn lại. Với $10$ người, có $10 \times 9 / 2 = 45$ cái bắt tay diễn ra rôm rả trong vài chục giây. Nhưng với $1.000$ khách, tổng số cái bắt tay vọt lên $499.500$ lượt! Gấp đôi số khách không làm công việc gấp đôi mà làm công việc **gấp bốn lần**. Trong mã nguồn, hai vòng lặp `for` lồng nhau duyệt cùng tập dữ liệu thường là dấu hiệu trực diện của nút thắt $O(N^2)$.
- **Cấp độ $O(2^N)$ — Thời gian hàm mũ (*Exponential Time*)**: Đứng trước $N$ nguyên liệu và thử liệt kê mọi thực đơn có thể bằng cách quyết định *"có chọn hoặc không chọn"* từng món, hoặc viết một hàm đệ quy gọi lại chính nó hai lần cho hai bài toán con gần như trùng kích thước mà không ghi nhớ kết quả trung gian. Chỉ cần thêm $1$ nguyên liệu mới, số phương án lập tức nhân đôi; ở $N = 64$, số trạng thái vượt quá $1{,}8 \times 10^{19}$, khiến máy chủ nhanh nhất thế giới cũng phải tính hàng thế kỷ.
- **Ẩn dụ Kho hàng nhân đôi (*Amortized $O(1)$*) và Khay lấy sách hàng loạt (*Cache Locality*)**: Khi kho lưu trữ tạm của bếp hết chỗ chứa, quản lý không thuê thêm từng ô nhỏ lẻ một (khiến mỗi lần nhập thêm một thùng hàng lại phải bưng toàn bộ thùng cũ dời sang kho mới — tốn $O(N^2)$ công khuân vác!), mà luôn thuê hẳn kho mới lớn gấp đôi kho cũ. Số lần chuyển kho trở nên cực kỳ thưa thớt, giúp công khuân vác bình quân chia đều cho mỗi thùng hàng chỉ còn ở mức hằng số $O(1)$ khấu hao. Đồng thời, mỗi lần thủ thư đi lấy một cuốn sách trên kệ đặt liền kề nhau, họ tiện tay bưng luôn cả một khay $16$ cuốn liên tiếp về bàn làm việc — biến $15$ lượt tra cứu kế tiếp thành chạm tay tức thì không phải đi bộ quay lại kho!

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Bộ ba Ký hiệu Tiệm cận ($O$, $\Omega$, $\Theta$), Trường hợp Xấu nhất & Quy tắc Bỏ Hằng số

Khi đọc tài liệu kỹ thuật hoặc mã nguồn thư viện chuẩn Rust (`std::collections`, `slice::sort`), bạn sẽ bắt gặp ký hiệu độ phức tạp không phải lúc nào cũng viết chung một chữ cái $O$. Khoa học máy tính định nghĩa bộ ba cận tiệm cận để mô tả chặt chẽ đường bao của hàm chi phí $T(N)$ khi kích thước đầu vào $N$ tiến ra vô cùng:

1. **Ký hiệu Big-O — $O(f(N))$ (Cận trên tiệm cận / *Asymptotic Upper Bound*)**: Khẳng định rằng với mọi $N$ đủ lớn ($N \ge N_0$), số thao tác $T(N)$ **không bao giờ vượt quá** một hằng số dương $c$ nhân với $f(N)$ ($T(N) \le c \cdot f(N)$). Đây là bản cam kết an toàn tối đa: thuật toán không thể chạy chậm hơn tốc độ tăng trưởng của $f(N)$.
2. **Ký hiệu Big-Omega — $\Omega(f(N))$ (Cận dưới tiệm cận / *Asymptotic Lower Bound*)**: Khẳng định chi phí $T(N)$ **ít nhất phải bằng** $c \cdot f(N)$ với $N$ đủ lớn. Chẳng hạn, mọi thuật toán sắp xếp tổng quát chỉ dựa trên phép so sánh từng cặp phần tử đều bị chứng minh toán học có cận dưới $\Omega(N \log N)$ trong trường hợp xấu nhất — không có phép màu nào giúp sắp xếp so sánh tổng quát nhanh hơn ngưỡng này về mặt tiệm cận.
3. **Ký hiệu Big-Theta — $\Theta(f(N))$ (Cận chặt / *Tight Bound*)**: Khi một thuật toán bị kẹp chặt giữa cả cận trên $O(f(N))$ lẫn cận dưới $\Omega(f(N))$ bởi cùng một hàm $f(N)$ (ví dụ thuật toán tính tổng `sum_in_place_o1` luôn phải chạm qua từng phần tử đúng một lần nên vừa là $O(N)$ vừa là $\Omega(N)$), ta nói nó đạt độ phức tạp chính xác $\Theta(N)$. Trong giao tiếp kỹ sư hằng ngày, nhiều người quen miệng nói "$O(N)$" ngay cả khi muốn ám chỉ cận chặt $\Theta(N)$ cho trường hợp xấu nhất.

Vì sao kỹ sư hệ thống lại ám ảnh với **Trường hợp xấu nhất (*Worst-case*)** thay vì chỉ hài lòng với trường hợp trung bình (*Average-case*) hay trường hợp tốt nhất (*Best-case*)? Hãy nhìn thuật toán tìm kiếm tuyến tính `linear_search_on`: nếu phần tử cần tìm vô tình nằm ngay ở chỉ số `0`, hàm kết thúc sau đúng $1$ phép so sánh ($\Omega(1)$). Nhưng ngoài thực tế, kẻ tấn công hoặc một tập dữ liệu lỗi hoàn toàn có thể đẩy đúng trường hợp tệ nhất vào hệ thống của bạn — hiện tượng gọi là **Tấn công độ phức tạp thuật toán (*Algorithmic Complexity Attack*)**. Nếu một bộ định tuyến web tra bảng băm không được bảo vệ trước va chạm khóa có chủ đích (**HashDoS**), kẻ xấu gửi lên $10.000$ khóa có cùng giá trị băm sẽ ép toàn bộ thao tác tra cứu từ $O(1)$ kỳ vọng sụp đổ thành $O(N)$ mỗi lần, biến tác vụ chèn $N$ khóa thành $O(N^2)$ làm treo cứng tiến trình. Đó chính là lý do Rust chọn thuật toán băm mật mã học `SipHash 1-3` ngẫu nhiên hóa hạt giống cho `HashMap` mặc định thay vì các hàm băm không khóa chạy nhanh hơn vài nano giây.

Để quy một biểu thức đếm bước cụ thể về ký hiệu Big-O gọn sạch, bạn áp dụng đúng **hai quy tắc đại số**:
- **Bỏ các số hạng bậc thấp hơn**: Giữa $N^2 + 10N + 500$, khi $N = 1.000.000$, số hạng $N^2$ đạt $10^{12}$ trong khi $10N + 500$ chỉ là $10^7$ (chưa tới $0{,}001\%$ tổng khối lượng). Ta chỉ giữ lại số hạng thống trị $N^2$.
- **Bỏ hệ số hằng số đứng trước số hạng thống trị**: Cả $2N + 100$ lẫn $0{,}5N$ đều rút gọn thành $O(N)$ vì Big-O đo **hình dạng tăng trưởng tương đối** khi $N$ phình to, không phụ thuộc máy bạn chạy xung nhịp $2{,}4\text{ GHz}$ hay $5{,}0\text{ GHz}$.

Bảng đối chiếu dưới đây minh họa trực quan tốc độ phân kỳ khủng khiếp của sáu cấp bậc Big-O khi quy mô đầu vào $N$ tăng từ bài kiểm thử nhỏ lên tập dữ liệu sản xuất thật:

| Ký hiệu Big-O | $N = 10$ | $N = 100$ | $N = 1.000$ | $N = 1.000.000$ | Tác động khi nhân đôi $N \to 2N$ | Đánh giá vận hành |
|---|---|---|---|---|---|---|
| **$O(1)$** | $1$ | $1$ | $1$ | $1$ | Giữ nguyên $1\times$ | Tức thì, bất biến theo quy mô |
| **$O(\log N)$** | $\approx 4$ | $\approx 7$ | $\approx 10$ | $\approx 20$ | Cộng thêm đúng $+1$ bước | Siêu tốc cho tìm kiếm có trật tự |
| **$O(N)$** | $10$ | $100$ | $1.000$ | $1.000.000$ | Nhân đôi ($2\times$) | Chuẩn mực chấp nhận được cho duyệt đơn |
| **$O(N \log N)$** | $\approx 33$ | $\approx 664$ | $\approx 9.966$ | $\approx 19{,}9 \times 10^6$ | Khoảng $2{,}1\times$ tới $2{,}3\times$ | Giới hạn lý tưởng cho sắp xếp tổng quát |
| **$O(N^2)$** | $100$ | $10.000$ | $1.000.000$ | $10^{12}$ (một nghìn tỷ) | Nhân bốn ($4\times$) | Nguy hiểm, dễ phá vỡ ngưỡng SLA |
| **$O(2^N)$** | $1.024$ | $1{,}27 \times 10^{30}$ | Vượt $10^{301}$ | Không thể biểu diễn | Bình phương khối lượng | Thảm họa treo máy nếu không cắt nhánh |

```text
Số bước (Tỉ lệ khái niệm)
 ▲
 │   O(2^N)                                        O(N^2) [Vọt thẳng đứng]
 │    │                                          . '
 │    │                                      . '
 │    │                                   . '
 │    │                                . '       O(N log N) [Tăng vừa phải]
 │    │                            . '     . - '
 │    │                        . '   . - '       O(N) [Đường thẳng đều]
 │    │                    . ' . - '
 │    │                . - '                O(log N) [Tiệm cận phẳng]
 │    │           . - '             . - - - - - - - -
 │    │    . - - '      . - - - - -
 │────┴─────────────────────────────────────────── O(1) [Đường ngang bất biến]
 └────────────────────────────────────────────────────────► Kích thước đầu vào (N)
```

Tuy nhiên, đừng biến việc bỏ hằng số thành **Cạm bẫy mù quáng trước hằng số (*Constant Factor Blindness*)**. Big-O chỉ thắng tuyệt đối khi $N \to \infty$. Trên thực tế, nếu $N = 16$, một phép tìm kiếm tuyến tính $O(N)$ trên mảng liên tiếp trong bộ nhớ đệm L1 có thể hoàn thành trong $5\text{ ns}$, trong khi dựng một bảng băm `HashMap` $O(1)$ phải cấp phát Heap và chạy hàm băm mật mã SipHash mất tới $150\text{ ns}$ — chậm hơn gấp $30$ lần! Đó là lý do các thuật toán sắp xếp hiện đại như `slice::sort` (driftsort / ipnsort trong Rust) dùng thuật toán chia để trị $O(N \log N)$ cho mảng lớn, nhưng tự động chuyển xuống **Insertion Sort $O(N^2)$** ngay khi lát cắt con thu hẹp xuống dưới khoảng $20$–$32$ phần tử. Kỹ sư giỏi vừa nhìn đúng bậc tiệm cận lớn, vừa không quên hằng số phần cứng bên dưới.

### 2. Cơ chế Phần cứng: Phân cấp Bộ nhớ CPU, Cache Line 64 Byte & Nghịch lý "Cùng $O(N)$ Nhưng Chậm Hơn 16 Lần"

Tại sao hai hàm cùng có độ phức tạp lý thuyết là $\Theta(N)$ và cùng thực hiện đúng $1.000.000$ phép cộng trên `i32`, nhưng một hàm chạy mất $0{,}4\text{ ms}$ còn hàm kia lê lết tới hơn $6\text{ ms}$? Câu trả lời nằm ở **khoảng cách vật lý giữa nhân CPU và các tầng bộ nhớ**.

Một vi xử lý hiện đại chạy ở xung nhịp $3{,}0\text{ GHz}$ thực hiện một chu kỳ đồng hồ chỉ trong $0{,}33\text{ ns}$. Nhưng CPU không lấy từng số `i32` ($4$ byte) lẻ tẻ từ thanh RAM DDR5. Hệ thống bộ nhớ máy tính được xếp thành tháp phân cấp tốc độ chênh lệch hàng trăm lần:
- **Thanh ghi CPU (*Registers*)**: Dưới $0{,}5\text{ ns}$ (cùng nhịp thực thi lệnh).
- **Bộ nhớ đệm L1 (*L1 Cache*, $\sim 32\text{–}64\text{ KB}$ mỗi nhân)**: Khoảng $1\text{ ns}$ ($\sim 3\text{–}4$ chu kỳ).
- **Bộ nhớ đệm L2 (*L2 Cache*, $\sim 256\text{ KB–}2\text{ MB}$)**: Khoảng $3\text{–}5\text{ ns}$.
- **Bộ nhớ đệm L3 (*L3 Cache*, dùng chung hàng chục MB)**: Khoảng $12\text{–}20\text{ ns}$.
- **RAM chính (*DRAM*)**: Khoảng $60\text{–}100\text{ ns}$ (tương đương CPU phải ngồi không chờ $200\text{–}300$ chu kỳ đồng hồ!).

Mỗi khi CPU cần đọc một ô nhớ chưa có trong L1 (**Trượt bộ nhớ đệm — *Cache Miss***), bộ điều khiển bộ nhớ không bao giờ chỉ chuyển đúng $4$ byte của phần tử `list[i]`. Nó luôn nạp trọn vẹn một khối liền kề kích thước cố định gọi là **Đường đệm (*Cache Line*)**, thường rộng đúng **$64$ byte** trên hầu hết CPU x86-64 và ARM64 hiện đại — tương đương **$16$ phần tử `i32` nằm sát vách nhau**! Hơn thế nữa, bộ nạp trước phần cứng (*Hardware Prefetcher*) quan sát thấy bạn đang đọc tuần tự `Cache Line #0 -> #1 -> #2` sẽ âm thầm kéo sẵn `Cache Line #3` từ RAM lên L1 trước cả khi vòng lặp chạm tới nó.

```text
TRUY XUẤT TUẦN TỰ (Stride = 1) vs NHẢY CÓC (Stride = 16) TRÊN CACHE LINE 64-BYTE

[1] Vùng nhớ liền kề &[i32] trên Heap (mỗi Cache Line = 64B = 16 phần tử i32):
  Cache Line #0 [0x1000..0x103F]         Cache Line #1 [0x1040..0x107F]
  ┌───┬───┬───┬───┬─────┬────┐           ┌────┬────┬────┬────┬─────┬────┐
  │ 0 │ 1 │ 2 │ 3 │ ... │ 15 │           │ 16 │ 17 │ 18 │ 19 │ ... │ 31 │
  └───┴───┴───┴───┴─────┴────┘           └────┴────┴────┴────┴─────┴────┘
    ▲   ▲   ▲   ▲          ▲               ▲
    │   └───┴───┴──────────┴─ 15 L1 HITS   │
  MISS #1 (~80ns nạp trọn 64B)           MISS #2 (~80ns, prefetcher đã kéo sẵn!)
  => Tỷ lệ trúng Cache: 15/16 = 93,75%   => Chỉ 1 DRAM fetch cho mỗi 16 phần tử!

[2] Duyệt nhảy cóc mỗi lần +16 phần tử (hoặc nhảy con trỏ phân mảnh trên Heap):
  Đọc [0] (MISS Line #0) -> Bỏ phí 60 byte còn lại của Line #0!
  Đọc [16] (MISS Line #1) -> Bỏ phí 60 byte còn lại của Line #1!
  Đọc [32] (MISS Line #2) -> Bỏ phí 60 byte còn lại của Line #2!
  => Tỷ lệ trúng Cache: 0%                => 16 lần chạm DRAM đắt đỏ cho 16 phần tử!
```

Chính nguyên lý **Tính cục bộ không gian (*Spatial Locality*)** này giải thích vì sao ở [Chương 26](./chuong_26.md) và [Chương 27](./chuong_27.md), một mảng `Vec<T>` liền kề thường đánh bại hoàn toàn danh sách liên kết `LinkedList` ngay cả trên các phép toán có cùng cấp Big-O lý thuyết. Trong hàm `simulate_cache_line_fetches` của crate `ch25`, việc mô phỏng một cửa sổ đệm 4 dòng cho thấy ngay trên `256` lượt đọc: duyệt tuần tự chỉ phát sinh `16` lượt trượt Cache (tỷ lệ trúng `93,8%`), trong khi duyệt nhảy đúng bước `16` gây `256` lượt trượt Cache liên tiếp (`0,0%` tỷ lệ trúng) dù số bước Big-O đều là $O(N)$.

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử bạn có một mảng `data: Vec<i32>` gồm đúng $16.777.216$ phần tử ($64\text{ MB}$ — lớn hơn dung lượng L3 Cache thông thường). Xét hai vòng lặp cùng thực hiện đúng $1.048.576$ phép cộng tích lũy (cùng số lượng phép toán $K = 2^{20}$):
- **Vòng A**: Cộng liên tiếp các phần tử ở đầu mảng: `for i in 0..1_048_576 { sum += data[i] as i64; }`
- **Vòng B**: Cộng các phần tử cách đều nhau 16 ô (bước nhảy vừa khít 64 byte): `for i in 0..1_048_576 { sum += data[(i * 16) % data.len()] as i64; }`

Vòng nào chạy nhanh hơn rõ rệt khi biên dịch với `--release`, và vì sao?

- **Phân tích**: **Vòng A nhanh hơn Vòng B nhiều lần** (thường gấp $5$ tới $15$ lần tùy CPU), mặc dù cả hai thực hiện chính xác cùng số vòng lặp và cùng kiểu phép cộng số học!
- Ở Vòng A, `data[0..16]` nằm chung một Cache Line $64\text{ byte}$. Lần đọc `data[0]` chịu một lần nạp từ RAM/L3, nhưng $15$ lần đọc tiếp theo (`data[1]..data[15]`) ăn thẳng từ **L1 Cache** chỉ tốn ~1 ns, đồng thời bộ nạp trước phần cứng nhận ra quy luật địa chỉ tăng đều $+4\text{ byte}$ để kéo sẵn các khối tiếp theo.
- Ở Vòng B, mỗi bước nhảy tăng địa chỉ lên $16 \times 4 = 64\text{ byte}$, nghĩa là **100% số lần đọc đều nhảy sang một Cache Line hoàn toàn khác**. CPU phải vứt bỏ $60$ byte còn lại vừa tải về và gánh trọn độ trễ truy xuất bộ nhớ cho từng phần tử một. Đây là bài học cốt lõi: Big-O đếm *số phép toán logic*, nhưng phần cứng trả tiền theo *số lần trượt Cache Line*.
</details>

### 3. Độ phức tạp Không gian (*Space Complexity*) & Dấu vết Stack Frame vs Heap

Một thuật toán chạy nhanh chớp nhoáng nhưng ngốn sạch RAM và kích hoạt trình diệt tiến trình hết bộ nhớ (*OOM Killer*) của hệ điều hành cũng thất bại nặng nề không kém thuật toán chạy chậm. Khi đánh giá **Độ phức tạp không gian (*Space Complexity*)**, ta tách bạch hai khái niệm:
- **Không gian đầu vào (*Input Space*)**: Dung lượng mà dữ liệu caller truyền vào vốn đã chiếm giữ (ví dụ mảng `list: &[i32]` dài $N$).
- **Không gian phụ trợ (*Auxiliary Space*)**: Toàn bộ bộ nhớ **tăng thêm** mà thuật toán sử dụng trong lúc chạy, bao gồm cả bộ nhớ cấp phát động trên **Heap** (`Vec`, `HashSet`, `Box`) lẫn tổng kích thước các **Khung ngăn xếp (*Stack Frames*)** đang đồng thời tồn tại khi gọi hàm đệ quy!

Hãy quan sát sơ đồ dấu vết Stack và Heap (**Aquascope Execution Layout**) đối chiếu ba thuật toán tiêu biểu trong `code/ch25/src/main.rs` khi xử lý mảng `N = 8` (hoặc `n = 4` cho Fibonacci):

```text
TRẠNG THÁI BỘ NHỚ ĐỒNG THỜI KHI THỰC THI BA DẠNG THUẬT TOÁN

[1] binary_search_ologn(&list, target) — O(1) Auxiliary Space (Vòng lặp tại chỗ)
  STACK (Đỉnh duy nhất):                       HEAP:
  ┌──────────────────────────────────────┐     (0 byte cấp phát thêm!
  │ Frame: binary_search_ologn           │      chỉ đọc thẳng vào vùng nhớ caller)
  │   list: (&[i32]) ptr | len  (16 B)   │
  │   target: i32 (4 B) | left,right,mid │
  └──────────────────────────────────────┘

[2] merge_sort_profiled(&list) — O(N) Heap + O(log N) Stack Space
  STACK (Tối đa ~log2(N) + 1 khung):           HEAP:
  ┌──────────────────────────────────────┐     ┌────────────────────────────────┐
  │ Frame: merge_sort_rec (len=1, depth4)│     │ data: Vec<i32>    (N phần tử)  │
  ├──────────────────────────────────────┤     │ scratch: Vec<i32> (N phần tử)  │
  │ Frame: merge_sort_rec (len=2, depth3)│     │ -> Cấp phát 1 lần ở ngoài,     │
  ├──────────────────────────────────────┤     │    mượn &mut [i32] suốt đệ quy │
  │ Frame: merge_sort_rec (len=4, depth2)│     └────────────────────────────────┘
  ├──────────────────────────────────────┤
  │ Frame: merge_sort_rec (len=8, depth1)│
  └──────────────────────────────────────┘

[3] fib_naive_profiled(n = 4) — Thời gian O(2^N) NHƯNG Đỉnh Stack đồng thời chỉ O(N)!
  Khi tính fib(4) -> fib(3) -> fib(2) -> fib(1):
  STACK đạt cực đại 4 khung: [fib(4) | fib(3) | fib(2) | fib(1)]
  Sau đó fib(1) THOÁT -> nhả khung Stack! Tiếp theo fib(2) gọi fib(0)...
  Các nhánh bên phải TÁI SỬ DỤNG lại đúng vùng Stack vừa giải phóng của nhánh trái!
```

Điểm tinh tế ở trường hợp `[3]` rất hay gây nhầm lẫn: hàm `fib_naive_profiled(20)` thực hiện tới `21.891` lời gọi hàm ($O(2^N)$ về thời gian), nhưng tại bất kỳ thời khắc nào, chiều cao chồng khung Stack cực đại chỉ bằng đúng `20` khung ($O(N)$ về không gian)! Ngược lại, nếu một hàm đệ quy quên điều kiện dừng hoặc chạy trên cây suy biến sâu $N = 1.000.000$ tầng (chẳng hạn duyệt sâu đồ thị hoặc cây nhị phân lệch hẳn một bên ở [Chương 29](./chuong_29.md)), `1.000.000` khung Stack nhân mỗi khung vài chục byte sẽ chạm **Guard Page** giới hạn $2\text{–}8\text{ MB}$ của luồng và làm chương trình sập ngay với lỗi **Stack Overflow**!

Đồng thời, hãy để ý cách `merge_sort_profiled` tránh cái bẫy cấp phát Heap bên trong đệ quy: thay vì mỗi lần trộn hai nửa lại gọi `Vec::new()` tạo hàng nghìn mảng tạm rời rạc trên Heap, hàm cấp phát **duy nhất một mảng `scratch: Vec<i32>`** có độ dài $N$ ngay từ đầu và truyền các lát cắt khả biến rời nhau `&mut scratch[..mid]` cùng `&mut scratch[mid..]` xuống từng tầng đệ quy — vẫn là $O(N)$ không gian phụ nhưng giảm số lần gọi trình cấp phát hệ thống từ $O(N)$ xuống đúng $1$ lần duy nhất!

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy nhìn kỹ ba dòng mã bên trong `binary_search_ologn(list: &[i32], target: i32)`:

```rust,ignore
let mid = left + (right - left) / 2;
// ...
if mid == 0 { break; }
right = mid - 1;
```

1. Tại sao không viết đơn giản là `let mid = (left + right) / 2;` như công thức toán học phổ thông?
2. Chuyện gì xảy ra nếu bỏ dòng kiểm tra `if mid == 0 { break; }` khi tìm một giá trị nhỏ hơn `list[0]` (ví dụ tìm `3` trong `[5]`)?

- **Phân tích**:
  1. Nếu `left` và `right` đều là các chỉ số lớn hơn một nửa `usize::MAX` (trên hệ thống 32-bit hoặc các lát cắt cực lớn của vùng nhớ ảo), phép cộng `left + right` có thể **tràn số nguyên (*integer overflow*)** gây `panic!` ở chế độ debug hoặc cho ra chỉ số sai hoàn toàn ở chế độ release! Biểu thức `left + (right - left) / 2` cho kết quả toán học y hệt nhưng luôn đảm bảo mọi phép tính trung gian nằm gọn trong đoạn `[left, right]`, tuyệt đối không bao giờ tràn.
  2. Trong Rust, chỉ số `left`, `right`, `mid` bắt buộc mang kiểu không dấu `usize`. Khi tìm `target = 3` trong `[5]`, ở vòng đầu tiên `left = 0`, `right = 0`, `mid = 0`, và `list[0] = 5 > 3`. Nếu ta thực hiện thẳng `right = mid - 1;` tức `0_usize - 1`, `usize` sẽ bị **tràn ngược (*unsigned underflow*)**: ở chế độ debug chương trình lập tức `panic: attempt to subtract with overflow`, còn ở chế độ release `right` vòng ngược thành `usize::MAX` khiến vòng `while left <= right` truy cập ngoài biên và panic ở `list[mid]`! Câu lệnh `if mid == 0 { break; }` hoặc `checked_sub(1)` chặn đứng lỗi biên kinh điển này.
</details>

### 4. Chi phí Khấu hao (*Amortized Analysis*) & Đánh đổi Thời gian – Không gian (*Time–Space Trade-off*)

Khi đọc tài liệu của `Vec::push` ở [Chương 26](./chuong_26.md), bạn sẽ thấy Rust ghi chú thao tác đẩy một phần tử vào cuối Vector tốn **$O(1)$ khấu hao (*Amortized $O(1)$*)**. Nhưng ở [Chương 05](./chuong_05.md), ta lại vừa thấy khi `Vec` hoặc `String` hết `capacity`, trình cấp phát phải xin một vùng nhớ Heap mới to hơn và sao chép toàn bộ $N$ phần tử cũ sang nhà mới — một thao tác rõ ràng tốn $O(N)$! Vậy làm sao một hành động thỉnh thoảng tốn tới $O(N)$ lại được gọi là $O(1)$?

Đó chính là sức mạnh của **Phân tích Chi phí Khấu hao (*Amortized Analysis*)**: thay vì đo chi phí tệ nhất của *một lần gọi đơn lẻ cô lập*, ta đo **tổng chi phí của một chuỗi $N$ thao tác liên tiếp rồi chia đều cho $N$**. Ta có hai cách nhìn cực kỳ trực giác (không cần giải tích phức tạp):

1. **Phương pháp Tổng hợp (*Aggregate Method*)**: Giả sử bắt đầu từ sức chứa $4$ và mỗi khi đầy ta nhân đôi dung lượng ($4 \to 8 \to 16 \to \dots \to N$). Với $N = 1.024$ phần tử đẩy vào liên tục, số phần tử cũ phải sao chép qua các lần mở rộng chỉ là:
   $$4 + 8 + 16 + 32 + 64 + 128 + 256 + 512 = 1.020 \text{ lượt sao chép!}$$
   Cộng với $1.024$ lần ghi phần tử mới ban đầu, tổng số lượt ghi cho cả $1.024$ lần `push` là $2.044$ lượt — tính bình quân chỉ là $\frac{2.044}{1.024} \approx 2{,}00$ lượt ghi cho mỗi lần `push`, tức **hằng số $O(1)$**. Ngược lại, nếu ai đó viết hàm tự chế tăng `capacity` lên đúng `+1` ô mỗi khi đầy (`simulate_vec_linear_realloc`), $1.024$ lần `push` sẽ kích hoạt $1.024$ lần cấp phát và $0 + 1 + 2 + \dots + 1.023 = 523.776$ lượt sao chép — tương đương $512{,}5$ lượt ghi mỗi lần `push`, bùng nổ thành **$O(N^2)$**!
2. **Phương pháp Tích quỹ (*Accounting / Bank Method*)**: Hãy tưởng tượng mỗi lần bạn gọi `vec.push(x)`, bạn bỏ vào heo đất đúng **3 đồng xu chi phí**: `1` đồng trả ngay cho việc đặt `x` vào ô trống sẵn có, `1` đồng để dành cho chính `x` tự trả vé chuyển nhà cho mình ở lần nhân đôi tiếp theo, và `1` đồng phụ giúp một phần tử nửa đầu mảng đã tiêu hết xu của nó ở lần chuyển nhà trước! Vì sức chứa luôn tăng gấp đôi, nửa mảng mới chèn luôn gom đủ xu để trả trọn vẹn chi phí sao chép cho toàn bộ $N$ phần tử khi đầy tiếp theo mà heo đất không bao giờ âm.

```text
DẤU VẾT TÁI CẤP PHÁT & NGÂN SÁCH SAO CHÉP KHI ĐẨY VÀO VÙNG ĐỆM NHÂN ĐÔI (CAP = 4 -> 8 -> 16)

Push #1..4  : [■][■][■][■]                         | Cap=4  | Realloc #1 (từ 0->4) | Copy cũ: 0
Push #5     : Đầy! Xin Cap=8, copy 4 ô cũ sang!    | Cap=8  | Realloc #2             | Copy cũ: +4
              [■][■][■][■][■][ ][ ][ ]
Push #6..8  : Lấp đầy nốt 3 ô trống (0 copy!)      | Cap=8  | Không đổi              | Copy cũ: 0
Push #9     : Đầy! Xin Cap=16, copy 8 ô cũ sang!   | Cap=16 | Realloc #3             | Copy cũ: +8
              [■][■][■][■][■][■][■][■][■][ ][ ][ ][ ][ ][ ][ ]
-------------------------------------------------------------------------------------------
Tổng sau 16 lần push: Chỉ 3 lần tái cấp phát, tổng số lần copy = 0 + 4 + 8 = 12 (< 16)!
=> Chi phí trung bình mỗi lần push bị chặn chặt bởi hằng số O(1) suốt từ N=16 tới N=10^9!
```

Lưu ý cực kỳ quan trọng trong thiết kế hệ thống thời gian thực (*real-time / low-latency*): **chi phí khấu hao $O(1)$ khác với chi phí xấu nhất $O(1)$**. Dù bình quân mỗi lần `push` chỉ tốn hai phép ghi, đúng vào nhịp `push` chạm mốc $N = 1.000.000$ cần cấp phát lại, luồng đó vẫn phải dừng lại vài mili-giây để `memcpy` cả triệu phần tử — tạo ra **gai độ trễ (*latency spike*)** ở phân vị p99.9. Giải pháp trong Rust? Gọi `Vec::with_capacity(expected_len)` ngay từ đầu để ép số lần tái cấp phát bằng `0`!

Bên cạnh chi phí khấu hao, mọi quyết định tối ưu thuật toán đều xoay quanh **Đánh đổi Thời gian – Không gian (*Time–Space Trade-off*)**:
- Bài toán kiểm tra mảng có chứa phần tử trùng lặp không:
  - `find_first_duplicate_on2` dùng hai vòng lặp lồng nhau: chi phí thời gian **$O(N^2)$**, nhưng **không gian phụ bằng $O(1)$** (không tốn một byte Heap nào) và chỉ đòi kiểu dữ liệu cài đặt mỗi trait `PartialEq`.
  - `find_first_duplicate_on` dùng một bảng băm `HashSet::with_capacity(list.len())`: hạ chi phí thời gian xuống **$O(N)$ kỳ vọng**, nhưng phải đánh đổi bằng **$O(N)$ bộ nhớ trên Heap** và đòi kiểu dữ liệu thỏa `Eq + Hash` cộng thêm chi phí tính hàm băm `SipHash`.

### 5. Đo lường Trung thực trong Rust 2024: Trình tối ưu LLVM, `std::hint::black_box` & Bộ đếm Thao tác Tất định

Rất nhiều lập trình viên vừa học `std::time::Instant` liền viết một chương trình đo tốc độ vòng lặp $1.000.000$ lần, bấm chạy thử và kinh ngạc thấy đồng hồ báo **`0 ns`** — tưởng mình vừa phát minh ra phép tính $O(N)$ chạy tức thì như $O(1)$! Thực tế, trình tối ưu hóa phía sau `rustc` là **LLVM** thông minh hơn nhiều so với những gì một bài đo thô sơ ngờ tới. Có bốn cạm bẫy kinh điển khiến kết quả đo thời gian trở nên vô nghĩa:

1. **Đo trên bản Debug thay vì bản Release (`cargo run` vs `cargo run --release`)**: Ở chế độ Debug mặc định (`opt-level = 0`), `rustc` chèn đầy đủ kiểm tra tràn số học ở mọi phép `+`, `-`, `*`, không nội tuyến hóa (*inline*) các hàm nhỏ như `index_access_o1`, và không gỡ bỏ các bước bọc của `Iterator`. Tỷ lệ thời gian giữa hai thuật toán ở bản Debug có thể lệch hẳn hàng chục lần so với bản phát hành `-O`.
2. **Loại bỏ mã chết (*Dead Code Elimination — DCE*)**: Nếu LLVM chứng minh được kết quả của một hàm hoặc vòng lặp (như `let s = sum_in_place_o1(&list);`) không hề được in ra, trả về, hoặc ảnh hưởng đến bất kỳ trạng thái quan sát được nào, nó sẽ **xóa sạch cả vòng lặp đó khỏi mã máy**! Lời gọi `Instant::now()` đo đúng khoảng trống giữa hai câu lệnh rỗng.
3. **Gấp hằng lúc biên dịch (*Constant Folding*) & Khép kín vòng lặp (*Loop Closed-Form Reduction*)**: Khi bạn viết `let mut s = 0; for i in 1..=1_000_000 { s += i; }` với cận trên là hằng số biên dịch hoặc biểu thức đơn giản, LLVM nhận diện trực tiếp tổng cấp số cộng và thay cả vòng lặp một triệu bước bằng **một hằng số đơn lẻ `500_000_500_000` nạp thẳng vào thanh ghi** ngay lúc biên dịch!
4. **Nhiễu phần cứng & Hệ điều hành (*OS Jitter / Thermal Throttling*)**: Chạy một hàm chỉ tốn `300 ns` trên hệ điều hành đa nhiệm chịu ảnh hưởng bởi ngắt phần cứng, thay đổi xung nhịp *Turbo Boost*, hay chuyển ngữ cảnh luồng. Vì thế, **không bao giờ viết `assert!(elapsed_ns < 500)` trong unit test**, bởi nó sẽ làm vỡ CI ngẫu nhiên mỗi khi máy chủ chạy hơi bận (*flaky tests*).

Giải pháp chuẩn công nghiệp trong Rust 2024 gồm hai lớp phòng thủ phối hợp:
- **Khi đo thời gian tường thực (*Wall-clock timing*)**: Luôn biên dịch với `--release` (hoặc `-O`), bọc **cả đầu vào lẫn đầu ra** bằng **`std::hint::black_box(...)`** (từ Rust 1.66+). `black_box` đóng vai trò một "hộp đen bất khả xâm phạm" đối với LLVM: trình tối ưu buộc phải giả sử đầu vào có thể là bất kỳ giá trị nào tại thời điểm chạy và giá trị trả về có thể bị đọc bởi mã bên ngoài, nhờ đó bảo toàn trung thực toàn bộ thân thuật toán mà vẫn tối ưu hóa các phép tính bên trong như sản phẩm thật.
- **Khi kiểm thử tự động trong `#[test]` và phân tích tiệm cận**: Tách logic thuật toán khỏi đồng hồ vật lý bằng **Bộ đếm thao tác tất định (`OpProfile`)** — ghi nhận chính xác số phép so sánh (`comparisons`), số lượt đọc/ghi bộ nhớ (`memory_ops`), số lần gọi đệ quy (`calls`), kích thước vùng nhớ phụ cực đại (`peak_aux_elements`) và độ sâu ngăn xếp cực đại (`peak_stack_depth`). Những con số này bất biến 100% trên mọi hệ điều hành từ macOS ARM64, Linux x86-64 tới WebAssembly `wasm32-wasip1`, cho phép kiểm chứng trực diện tỷ lệ tăng trưởng khi nhân đôi $N \to 2N$ hoàn toàn chính xác!

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Quan sát đoạn mã đo hiệu năng lỗi sau khi chạy bằng `rustc -O`:

```rust,ignore
// ❌ ĐOẠN MÃ ĐO LƯỜNG SAI LỆCH (LLVM xóa bỏ vòng lặp khi chạy --release):
use std::time::Instant;

fn main() {
    let n: u64 = 1_000_000;
    let t0 = Instant::now();
    let mut sum = 0_u64;
    for i in 1..=n {
        sum += i; // E: `sum` không bao giờ được đọc -> Dead Code Elimination!
    }
    let dt = t0.elapsed();
    println!("dt = {:?}", dt);
}
```

Đoạn mã trên có hai lỗi đo lường nghiêm trọng khiến `dt` gần như luôn ra vài chục nano giây (bất chấp `n` là $1.000.000$ hay $1.000.000.000$). Hãy chỉ rõ hai lỗi đó và cách khắc phục.

- **Phân tích**:
  1. **Biến `sum` không hề được dùng sau vòng lặp**: LLVM thực hiện *Dead Code Elimination* và xóa bỏ hoàn toàn vòng lặp `for i in 1..=n` khỏi mã nhị phân sinh ra!
  2. **Kể cả nếu bạn in `sum` ra màn hình ở cuối `main()`, `n` vẫn là hằng số `1_000_000` đã biết tại thời điểm biên dịch**: LLVM tối ưu *Scalar Evolution / Closed-form Sum* để biến cả vòng lặp thành một lệnh nạp hằng số duy nhất lúc biên dịch (`O(1)` trong mã máy!).
  - **Cách khắc phục chuẩn Rust 2024**: Bọc `n` đầu vào qua `std::hint::black_box(n)` và đẩy kết quả `sum` vào `std::hint::black_box(sum)` trước khi dừng đo `t0.elapsed()`.
</details>

### 6. Quyền sở hữu trong API Thuật toán, Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khác với nhiều ngôn ngữ chỉ quan tâm tới cấu trúc dữ liệu thuần túy, thiết kế chữ ký hàm thuật toán trong Rust gắn chặt với hệ thống **Quyền sở hữu (Ownership)** và **Vay mượn (Borrowing)** mà bạn đã học từ [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md). Nếu viết sai một ký tự ở tham số hàm, bạn có thể vô tình biến chi phí truyền dữ liệu $O(1)$ thành chi phí sao chép bộ nhớ $O(N)$!

Khi một hàm thuật toán nhận `list: Vec<i32>` theo giá trị (by value), quyền sở hữu toàn bộ khối bộ nhớ trên Heap bị chuyển (*move*) vào hàm đó; nơi gọi mất quyền dùng tiếp `list` trừ khi phải gọi `.clone()` — kéo theo một lần cấp phát Heap mới và sao chép toàn bộ $N$ phần tử ($O(N)$ thời gian lẫn $O(N)$ không gian) chỉ để đọc! Ngược lại, khi hàm nhận **Lát cắt tham chiếu (`list: &[i32]`)**, giá trị truyền qua thanh ghi chỉ là một **Con trỏ Béo (*Fat Pointer*)** gồm đúng $2$ từ máy (`ptr` + `len` = $16$ byte trên 64-bit, $8$ byte trên 32-bit/`wasm32`). Chi phí truyền và cắt lát cắt con `&list[left..right]` hoàn toàn là **$O(1)$** với **0 byte Heap phát sinh**, đồng thời hàm phục vụ trơn tru cho cả mảng tĩnh `[i32; N]`, `Vec<i32>`, lẫn một đoạn con bên trong vector!

Bên cạnh chữ ký `&[T]`, ba cạm bẫy Big-O đặc trưng dễ gặp khi viết Rust hằng ngày gồm:
1. **Gọi `Vec::remove(0)` hoặc `Vec::insert(0, x)` trong vòng lặp**: Vì `Vec` lưu các phần tử liền kề trên Heap, xóa phần tử đầu tiên buộc `Vec` phải dời toàn bộ $N - 1$ phần tử còn lại sang trái một ô ($O(N)$). Làm việc này trong vòng lặp $N$ lần biến mã nguồn thành thảm họa **$O(N^2)$**! Nếu cần hàng đợi hai đầu, hãy dùng `VecDeque::pop_front` ($O(1)$) ở [Chương 28](./chuong_28.md), hoặc nếu thứ tự không quan trọng hãy dùng `Vec::swap_remove(0)` ($O(1)$).
2. **Truy cập ký tự chuỗi UTF-8 bằng `s.chars().nth(i)` bên trong vòng lặp**: Trong Rust, `String` và `&str` lưu chuỗi theo mã hóa UTF-8 có độ dài ký tự thay đổi ($1\text{–}4$ byte). Do không thể nhảy thẳng tới ký tự thứ `i` trong $O(1)$, lời gọi `s.chars().nth(i)` bắt buộc phải giải mã tuần tự từ byte đầu tiên (`0`) đếm tới đủ `i` ký tự! Đặt nó trong vòng `for i in 0..len` âm thầm biến việc duyệt một chuỗi tiếng Việt dài $100.000$ ký tự thành **$O(N^2)$** ($5$ tỷ bước giải mã)! Luôn duyệt một lượt bằng `for ch in s.chars()` hoặc `s.char_indices()` để giữ đúng $O(N)$.
3. **Cộng chuỗi bằng `acc = acc + item` hoặc `format!` nhiều lần không `with_capacity`**: Giống như tăng kích thước từng bước nhỏ mà không tái sử dụng bộ đệm, cộng chuỗi liên tiếp trên biến mới làm phình chi phí sao chép và cấp phát Heap lặp đi lặp lại; chuẩn mực là `String::with_capacity` kết hợp `push_str` hoặc `std::fmt::Write`.

Bảng dưới đây đối chiếu cách các ngôn ngữ xử lý cắt lát cắt, bảo vệ va chạm băm, kiểm tra tràn số và đo đạc chống tối ưu hóa mù:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JS / Go` | `Rust 2024` |
|---|---|---|---|
| **Chi phí cắt đoạn (Slice)** | `char*` mất $O(N)$ `strlen`; C++20 `std::span` đạt $O(1)$ nhưng không kiểm tra vòng đời lúc biên dịch | Python `arr[a:b]` **sao chép mới $O(K)$** âm thầm; Go slice đạt $O(1)$ (chia sẻ ngầm mảng nền dễ lỗi ghi đè) | **`&[T]` đạt $O(1)$ zero-copy** (16B Fat Pointer), Borrow Checker chặn đứng dùng sau giải phóng |
| **Kiểm tra biên mảng** | C/C++ `arr[i]` **không kiểm tra** (UB nếu vượt biên); `.at(i)` kiểm tra runtime | Python/JS/Go luôn kiểm tra biên runtime hoặc ném ngoại lệ | Kiểm tra biên an toàn; vòng lặp `iter()` cho phép LLVM khử nhánh kiểm tra (zero-cost) |
| **Bảng băm & HashDoS** | `std::unordered_map` dùng hàm băm định danh cho số nguyên $\to$ dễ suy biến $O(N^2)$ dưới tấn công | Python 3+ ngẫu nhiên hóa khóa băm; Go trộn seed mỗi bảng băm | `HashMap` mặc định dùng **`SipHash 1-3` có khóa ngẫu nhiên** chống HashDoS tuyệt đối |
| **Số nguyên & Tràn số** | Tràn số có dấu là **Undefined Behavior (UB)**; trình tối ưu có thể xóa nhánh kiểm tra | Python dùng `BigInt` co giãn — cộng hai số lớn tới $B$ bit tốn $O(B)$ chứ không phải $O(1)$! | `usize` cố định theo kiến trúc; panic khi tràn ở Debug, cung cấp `checked_*`/`saturating_*` rõ ràng |
| **Chặn trình tối ưu khi đo** | Phải ép `asm volatile` hoặc đọc/ghi `volatile` phụ thuộc trình biên dịch | Python `timeit` chạy diễn giải chậm; V8 JIT thay đổi độ tối ưu giữa các lần warm-up | Chuẩn hóa sẵn **`std::hint::black_box`** trong thư viện chuẩn, an toàn tuyệt đối |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Chữ ký hàm thuật toán nhận `Vec<T>` thay vì `&[T]`**:
   - ❌ **Đối mẫu**: `fn sum_elements(data: Vec<i32>) -> i64` — tước quyền sở hữu của nơi gọi, buộc họ phải gọi `.clone()` tốn $O(N)$ bộ nhớ và thời gian chỉ để đọc dữ liệu.
   - ✅ **Chuẩn mực**: `fn sum_elements(data: &[i32]) -> i64` — nhận mọi mảng tĩnh, `Vec`, hoặc lát cắt con `&v[a..b]` với chi phí truyền $O(1)$ và không cấp phát Heap.
2. **Lấy ký tự thứ `i` của chuỗi UTF-8 trong vòng lặp**:
   - ❌ **Đối mẫu**: `for i in 0..count { let c = text.chars().nth(i); ... }` — biến phép duyệt chuỗi thành thảm họa ẩn **$O(N^2)$**.
   - ✅ **Chuẩn mực**: `for (byte_idx, ch) in text.char_indices() { ... }` — duyệt một lượt duy nhất qua bộ đệm UTF-8 với độ phức tạp **$O(N)$** thời gian và $O(1)$ không gian.
3. **Xóa từ đầu `Vec` trong hàng đợi công việc**:
   - ❌ **Đối mẫu**: `while !queue.is_empty() { let item = queue.remove(0); ... }` — mỗi lần gọi `.remove(0)` dịch cả mảng sang trái, tổng chi phí **$O(N^2)$**.
   - ✅ **Chuẩn mực**: Dùng `VecDeque::pop_front()` ($O(1)$), hoặc duyệt theo lát cắt / xử lý từ cuối bằng `.pop()` ($O(1)$).
4. **Đo thời gian vòng lặp không chặn DCE và hằng số hóa**:
   - ❌ **Đối mẫu**: Gọi `Instant::now()` quanh vòng lặp tính toán trên hằng số mà kết quả không đi qua `black_box`, đo ra `0 ns` giả tạo ở chế độ `--release`.
   - ✅ **Chuẩn mực**: Truyền cả đầu vào lẫn đầu ra qua `std::hint::black_box(...)` khi đo thời gian thực, và dùng bộ đếm thao tác tất định (`OpProfile`) cho kiểm thử tự động không phụ thuộc nhiễu phần cứng.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự tay biên dịch và chạy lần lượt năm thí nghiệm nhỏ dưới đây (chạy độc lập được với `rustc --edition 2024 -O`) để tận mắt chứng kiến đường cong tăng trưởng Big-O, cạm bẫy Rust ẩn và hiệu ứng phần cứng trước khi đi sâu vào kiến trúc crate `ch25`:

### Thí nghiệm 1: Đối chiếu $O(1)$, $O(\log N)$ và $O(N)$ với `black_box` & Bộ đếm Bước

```rust
use std::hint::black_box;
use std::time::Instant;

fn binary_search_counted(list: &[i32], target: i32) -> (Option<usize>, usize) {
    if list.is_empty() {
        return (None, 0);
    }
    let (mut left, mut right, mut steps) = (0_usize, list.len() - 1, 0_usize);
    while left <= right {
        steps += 1;
        let mid = left + (right - left) / 2;
        if list[mid] == target {
            return (Some(mid), steps);
        } else if list[mid] < target {
            left = mid + 1;
        } else if mid == 0 {
            break;
        } else {
            right = mid - 1;
        }
    }
    (None, steps)
}

fn main() {
    let data: Vec<i32> = (0..1_000_000).collect();
    let target = 999_999;

    let t1 = Instant::now();
    let v_o1 = black_box(data.get(black_box(999_999)).copied());
    let d_o1 = t1.elapsed();

    let t2 = Instant::now();
    let (v_bin, bin_steps) = black_box(binary_search_counted(black_box(&data), black_box(target)));
    let d_bin = t2.elapsed();

    let t3 = Instant::now();
    let v_lin = black_box(black_box(&data).iter().position(|&x| x == black_box(target)));
    let d_lin = t3.elapsed();

    assert_eq!(v_o1, Some(target));
    assert_eq!(v_bin, Some(999_999));
    assert_eq!(v_lin, Some(999_999));
    println!("O(1)     : {:?} | 1 bước", d_o1);
    println!("O(log N) : {:?} | {} bước so sánh", d_bin, bin_steps);
    println!("O(N)     : {:?} | 1.000.000 bước so sánh", d_lin);
}
```

### Thí nghiệm 2: Lật tẩy Cạm bẫy $O(N^2)$ Ẩn trong `Vec::remove(0)` và `chars().nth(i)`

```rust
fn count_steps_remove_front(n: usize) -> usize {
    let mut vec: Vec<usize> = (0..n).collect();
    let mut shifts = 0;
    while !vec.is_empty() {
        shifts += vec.len().saturating_sub(1); // số phần tử bị dịch sang trái
        vec.remove(0);
    }
    shifts
}

fn count_steps_chars_nth_trap(text: &str) -> usize {
    let char_len = text.chars().count();
    let mut decoded_chars = 0;
    for i in 0..char_len {
        let _ch = text.chars().nth(i); // giải mã lại từ đầu i+1 lần!
        decoded_chars += i + 1;
    }
    decoded_chars
}

fn main() {
    let s1 = count_steps_remove_front(100);
    let s2 = count_steps_remove_front(200);
    println!("remove(0): N=100 -> {s1} dịch chuyển | N=200 -> {s2} (tỷ lệ {:.2}x)", s2 as f64 / s1 as f64);

    let vn_100 = "ă".repeat(100);
    let vn_200 = "ă".repeat(200);
    let c1 = count_steps_chars_nth_trap(&vn_100);
    let c2 = count_steps_chars_nth_trap(&vn_200);
    println!("chars().nth(i): N=100 -> {c1} bước giải mã | N=200 -> {c2} (tỷ lệ {:.2}x)", c2 as f64 / c1 as f64);
    assert!(s2 as f64 / s1 as f64 > 3.9); // Minh chứng tăng bậc 4x khi N gấp đôi!
    assert!(c2 as f64 / c1 as f64 > 3.9);
}
```

### Thí nghiệm 3: Đánh đổi Thời gian – Không gian ($O(N^2)$ vs $O(N)$) và Chia để trị $O(N \log N)$

```rust
use std::collections::HashSet;

fn count_dup_ops_on2(list: &[i32]) -> (bool, usize) {
    let mut ops = 0;
    for i in 0..list.len() {
        for j in (i + 1)..list.len() {
            ops += 1;
            if list[i] == list[j] {
                return (true, ops);
            }
        }
    }
    (false, ops)
}

fn count_dup_ops_on(list: &[i32]) -> (bool, usize, usize) {
    let mut seen = HashSet::with_capacity(list.len());
    let mut ops = 0;
    for &x in list {
        ops += 1;
        if !seen.insert(x) {
            return (true, ops, seen.len());
        }
    }
    (false, ops, seen.len())
}

fn main() {
    let unique: Vec<i32> = (0..1_000).collect();
    let (found2, ops2) = count_dup_ops_on2(&unique);
    let (found1, ops1, mem1) = count_dup_ops_on(&unique);
    assert_eq!(found2, found1);
    println!("N=1.000 không trùng: O(N^2) tốn {ops2} bước (0B Heap) vs O(N) tốn {ops1} bước ({mem1} mục Heap)");
}
```

### Thí nghiệm 4: Chứng minh Chi phí Khấu hao $O(1)$ khi `Vec` Nhân đôi Sức chứa

```rust
fn trace_amortized_pushes(pushes: usize) -> (usize, usize) {
    let (mut cap, mut len, mut reallocs, mut copies) = (0_usize, 0_usize, 0_usize, 0_usize);
    for _ in 0..pushes {
        if len == cap {
            copies += len;
            cap = if cap == 0 { 4 } else { cap * 2 };
            reallocs += 1;
        }
        len += 1;
    }
    (reallocs, copies)
}

fn main() {
    for &n in &[64_usize, 512, 4_096, 65_536] {
        let (reallocs, copies) = trace_amortized_pushes(n);
        let avg_writes = (copies + n) as f64 / n as f64;
        assert!(avg_writes < 2.1);
        println!("N={n:>6}: {reallocs:>2} lần chuyển nhà, {copies:>6} copy => bình quân {avg_writes:.3} writes/push (O(1) khấu hao)");
    }
}
```

### Thí nghiệm 5: Bùng nổ Hàm mũ $O(2^N)$ vs Tuyến tính $O(N)$ & Biểu đồ Đường cong ASCII

```rust
fn fib_exp_counted(n: u32, calls: &mut usize) -> u64 {
    *calls += 1;
    if n <= 1 { u64::from(n) } else { fib_exp_counted(n - 1, calls) + fib_exp_counted(n - 2, calls) }
}

fn fib_iter_counted(n: u32) -> (u64, usize) {
    if n <= 1 { return (u64::from(n), 1); }
    let (mut a, mut b, mut steps) = (0_u64, 1_u64, 1_usize);
    for _ in 2..=n {
        steps += 1;
        let next = a + b;
        a = b;
        b = next;
    }
    (b, steps)
}

fn main() {
    println!("  n |  Fib(n) | Lời gọi O(2^N) | Bước O(N) | Thanh trực quan log(lời gọi)");
    println!("----+---------+----------------+-----------+------------------------------");
    for n in [4, 8, 12, 16, 20, 24] {
        let mut exp_calls = 0;
        let val_exp = fib_exp_counted(n, &mut exp_calls);
        let (val_lin, lin_steps) = fib_iter_counted(n);
        assert_eq!(val_exp, val_lin);
        let bar_len = (exp_calls.ilog2() as usize) + 1;
        println!("{n:>3} | {val_exp:>7} | {exp_calls:>14} | {lin_steps:>9} | {}", "#".repeat(bar_len));
    }
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch25/src/main.rs`)**: Xây dựng trọn vẹn bộ **Định hình Độ phức tạp & Trực quan hóa Big-O** thuần `std` Rust 2024 (`#![forbid(unsafe_code)]`, không `#[allow(dead_code)]`) kèm **`22` unit tests** chạy tất định trong vài mili-giây. Chạy `cd code && cargo run -p ch25` và `cd code && cargo test -p ch25` để quan sát bảng tăng trưởng, phân loại lớp tự động và biểu đồ ASCII hoàn chỉnh.

### Giải phẫu Kiến trúc Crate `code/ch25/src/main.rs` & Bất biến An toàn

Crate [code/ch25/src/main.rs](./code/ch25/src/main.rs) tổ chức bài toán phân tích hiệu năng thành bốn tầng tách biệt rõ trách nhiệm, sẵn sàng chạy cả trên máy chủ native lẫn môi trường cô lập `wasm32-wasip1`:

1. **Tầng Mô hình Tăng trưởng & Hồ sơ Thao tác (`ComplexityClass`, `OpProfile`, `StepReport<T>`, `ScalePoint`)**:
   - `ComplexityClass` biểu diễn đầy đủ sáu lớp (`Constant`, `Logarithmic`, `Linear`, `Linearithmic`, `Quadratic`, `Exponential`) kèm mô tả tiếng Việt, quy luật khi nhân đôi đầu vào (`doubling_behavior`) và bộ dự báo lý thuyết `expected_ops(n) -> Option<u128>`. Lưu ý bất biến an toàn: phép tính $2^N$ kiểm tra chặt `exp >= 128` để trả về `None` thay vì tràn bit hay panic, còn $N \log N$ và $N^2$ dùng `checked_mul` trên `u128`.
   - `OpProfile` ghi nhận riêng biệt năm chiều chi phí (`comparisons`, `memory_ops`, `calls`, `peak_aux_elements`, `peak_stack_depth`) và tổng hợp bằng `saturating_add` qua `total_ops()`. Tách bạch *số lượt đọc/ghi* khỏi *bộ nhớ đỉnh* giúp bạn định lượng song song cả Time Complexity lẫn Space Complexity trong cùng một cấu trúc dữ liệu trả về `StepReport<T>`.
2. **Tầng Thuật toán Cốt lõi & Phiên bản Đếm Bước (`index_access_o1`, `linear_search_on`, `binary_search_ologn`, `sum_in_place_o1`, `grow_doubling` và các hàm `*_profiled`)**:
   - Bảo toàn nguyên vẹn năm hàm nền tảng truyền tham chiếu lát cắt `&[i32]` ($O(1)$ chi phí truyền tham số), trong đó `sum_in_place_o1` nâng bộ tích lũy lên `i64` để ngăn tràn số khi cộng các phần tử `i32::MAX`, và `binary_search_ologn` giữ nguyên hai chốt chặn an toàn là `left + (right - left) / 2` và `if mid == 0 { break; }`.
   - Các phiên bản đo đạc phủ kín cả sáu cấp: `binary_search_profiled` ($O(\log N)$), `linear_search_profiled` ($O(N)$), `merge_sort_profiled` ($O(N \log N)$ dùng một `scratch: Vec<i32>` duy nhất với `peak_stack_depth == O(log N)`), cặp đối chiếu Time–Space `find_first_duplicate_on2` ($O(N^2)$ time / $O(1)$ space) vs `find_first_duplicate_on` ($O(N)$ time / $O(N)$ space), và `fib_naive_profiled` ($O(2^N)$, giới hạn chặt `n <= 32`) đối sánh `fib_iterative_profiled` ($O(N)$ time / $O(1)$ space, giới hạn `n <= 93` chống tràn `u64`).
   - Hai bộ mô phỏng hệ thống là `simulate_vec_doubling_amortized` vs `simulate_vec_linear_realloc` và `simulate_cache_line_fetches` (mô hình hóa cửa sổ Cache Line 4 khe LRU) giúp minh chứng bằng con số chính xác cả chi phí khấu hao lẫn hiệu ứng bộ nhớ đệm phần cứng.
3. **Tầng Thực nghiệm, Phân loại Tự động & Phát hiện Vực trễ SLA (`measure_series`, `classify_doubling_growth`, `detect_latency_cliff`)**:
   - `measure_series` chạy hàm kiểm tra qua dải kích thước đầu vào, bọc đầu vào và hồ sơ trả về bằng `std::hint::black_box` để ngăn LLVM xóa bỏ mã khi đo `Instant`.
   - `classify_doubling_growth(ops_n, ops_2n)` tự động suy ra lớp `ComplexityClass` từ tỷ lệ nhân đôi số bước tất định (không bị nhiễu hệ điều hành), còn `detect_latency_cliff(points, budget_ops)` chỉ chính xác giá trị `N` đầu tiên vượt ngưỡng ngân sách thao tác gây vi phạm SLA.
4. **Tầng Trực quan hóa Báo cáo & Biểu đồ ASCII (`format_complexity_table`, `render_big_o_ascii_chart`)**:
   - Sinh bảng tỷ lệ tăng trưởng từng bậc và vẽ biểu đồ lưới tọa độ nhiều đường cong (`*`, `+`, `#`, `@`, `o`, `x`) chuẩn hóa theo `max(N)` và `max(Ops)` dùng `u128` tránh tràn số khi nhân tọa độ, đồng thời kẹp biên tối thiểu `width.max(20)` và `height.max(6)` để không bao giờ hoảng loạn với kích thước bảng nhỏ. Toàn bộ `22` unit tests kiểm tra cả trường hợp bình thường, ranh giới rỗng/1 phần tử, tràn số học, tính tương đồng tuyến tính-nhị phân, bất biến độ sâu Stack và biểu đồ ASCII.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi cài đặt thuật toán và bộ đo hiệu năng trong Rust, năm mã lỗi `rustc` dưới đây xuất hiện thường xuyên nhất quanh quy tắc mượn, di chuyển quyền sở hữu và an toàn kiểu chỉ số:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0382** | `borrow of moved value: 'data'` | Truyền một `Vec<i32>` theo giá trị vào hàm đếm/tìm kiếm khiến quyền sở hữu bị chuyển đi, sau đó lại đọc `data.len()` hoặc chạy thuật toán thứ hai trên `data`. | Sửa chữ ký hàm nhận lát cắt tham chiếu `&[T]` và truyền `&data` khi gọi. |
| **E0384** | `cannot assign twice to immutable variable 'left'` | Quên từ khóa `mut` khi khai báo các biến biên `left`, `right`, hoặc biến đếm `steps` cần cập nhật trong vòng lặp `while`. | Đổi khai báo thành `let mut left = 0;` hoặc `let (mut left, mut right) = ...;`. |
| **E0277** | `the type '[i32]' cannot be indexed by 'i32'` | Cố dùng chỉ số kiểu `i32` (hoặc `u32`) để truy cập lát cắt `list[mid]`, hoặc truyền kiểu `T` chưa cài `Hash + Eq` vào `HashSet<T>`. | Chỉ số mảng trong Rust luôn phải là `usize`; bổ sung ràng buộc trait `T: Eq + Hash` nếu dùng bảng băm. |
| **E0502** | `cannot borrow 'list' as mutable because it is also borrowed as immutable` | Đang giữ bộ lặp mượn bất biến `for &x in &list` hoặc lát cắt mượn `&list` mà bên trong thân vòng lặp lại gọi `list.push(...)` hoặc `list.remove(0)`. | Tách pha đọc và pha ghi, hoặc dùng chỉ số / xây dựng vector mới rồi gán lại sau vòng lặp. |
| **E0507** | `cannot move out of index of 'Vec<String>'` | Viết `let item = list[i];` trên một vector chứa phần tử không cài `Copy` (như `String`), cố rút giá trị ra khỏi ô nhớ đang mượn. | Dùng tham chiếu `let item = &list[i];`, `.get(i)`, hoặc `.swap_remove(i)` nếu muốn lấy quyền sở hữu. |

### Chẩn đoán Thực tế Khi Di chuyển `Vec`, Sai Kiểu Chỉ số & Rút Phần tử Không `Copy`

Đoạn mã cố tình sai dưới đây minh họa trực tiếp ba lỗi kinh điển `E0382`, `E0277` và `E0507` khi viết bộ đo tìm kiếm:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa):
fn consume_and_count(list: Vec<i32>) -> usize {
    list.len()
}

fn broken_complexity_lab() {
    let data = vec![10, 20, 30, 40];
    let _len = consume_and_count(data);
    let idx: i32 = 2;
    println!("Phần tử tại {idx} là {}", data[idx]); // E0382 (data đã move) + E0277 (chỉ số i32)!

    let logs = vec![String::from("ok"), String::from("err")];
    let first: String = logs[0]; // E0507: String không cài Copy!
    println!("{first}");
}
```

Đầu ra chẩn đoán verbatim mô phỏng từ `rustc`:

```text
error[E0382]: borrow of moved value: `data`
  --> src/main.rs:9:41
   |
6  |     let data = vec![10, 20, 30, 40];
   |         ---- move occurs because `data` has type `Vec<i32>`, which does not implement the `Copy` trait
7  |     let _len = consume_and_count(data);
   |                                  ---- value moved here
8  |     let idx: i32 = 2;
9  |     println!("Phần tử tại {idx} là {}", data[idx]);
   |                                         ^^^^ value borrowed here after move
   |
help: consider changing this parameter type in function `consume_and_count` to borrow instead if owning the value isn't necessary
   |
2  | fn consume_and_count(list: &[i32]) -> usize {
   |                            ~~~~~~

error[E0277]: the type `[i32]` cannot be indexed by `i32`
  --> src/main.rs:9:46
   |
9  |     println!("Phần tử tại {idx} là {}", data[idx]);
   |                                              ^^^ slice indices are of type `usize` or ranges of `usize`
   |
   = help: the trait `SliceIndex<[i32]>` is not implemented for `i32`

error[E0507]: cannot move out of index of `Vec<String>`
  --> src/main.rs:12:25
   |
12 |     let first: String = logs[0];
   |                         ^^^^^^^ move occurs because value has type `String`, which does not implement the `Copy` trait
   |
help: consider borrowing here
   |
12 |     let first: &String = &logs[0];
   |                +         +
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Big-O đo xu hướng tăng trưởng tiệm cận theo $N$**: Bỏ số hạng bậc thấp và hằng số đại số để nhìn rõ tốc độ phình to công việc ($O(1) < O(\log N) < O(N) < O(N \log N) < O(N^2) < O(2^N)$), nhưng luôn cảnh giác với hằng số ẩn khi $N$ còn nhỏ.
2. **Phần cứng quyết định tốc độ thực giữa hai thuật toán cùng cấp Big-O**: Một đường Cache Line $64\text{ byte}$ mang theo $16$ số `i32` liền kề; duyệt tuần tự đạt tỷ lệ trúng L1 cao gấp bội so với nhảy cóc hay đuổi con trỏ rải rác trên Heap.
3. **Không gian phụ trợ tính cả Heap lẫn Stack Frame đồng thời**: `merge_sort_profiled` tốn $O(N)$ Heap và $O(\log N)$ Stack, còn `fib_naive_profiled` tốn tới $O(2^N)$ lời gọi nhưng chiều cao Stack đồng thời chỉ là $O(N)$.
4. **Chi phí khấu hao & Đánh đổi Thời gian–Không gian**: Nhân đôi sức chứa `Vec` giúp mỗi lần `push` tốn trung bình dưới `2` lượt ghi ($O(1)$ khấu hao), còn đổi `HashSet` $O(N)$ RAM để hạ `O(N^2)` xuống `O(N)` là đòn bẩy chuẩn mực khi dữ liệu lớn.
5. **Đo trung thực và thiết kế API bằng `&[T]`**: Luôn truyền lát cắt `&[T]` ($O(1)$ zero-copy), bọc đầu vào/ra bằng `std::hint::black_box` khi dùng `Instant`, và dựa vào bộ đếm thao tác tất định khi viết kiểm thử tự động.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Nhận diện Big-O đời thực & Kiểm chứng bằng `ch25`)**:
   Xác định độ phức tạp thời gian của ba tình huống sau:
   - a) Tìm đúng chiếc chìa khóa mở cửa trong chùm $N$ chiếc chìa không đánh dấu.
   - b) Tra cứu số phòng in sẵn trên thẻ căn cước của khách hàng.
   - c) So sánh từng bức ảnh trong bộ sưu tập $N$ bức ảnh với mọi bức ảnh khác để tìm ảnh trùng lặp.
   Sau đó, viết một hàm `compare_dedup_profiles(items: &[i32]) -> (usize, usize, usize)` sử dụng trực tiếp `find_first_duplicate_on2` và `find_first_duplicate_on` trong `ch25` để trả về `(ops_on2, ops_on, aux_elems_on)` và khẳng định sự sụt giảm số bước khi đổi $O(N)$ bộ nhớ phụ.

2. **Bài tập 2 (Mở rộng — Phát hiện nút thắt $O(N^2)$, Kiểm chứng tương đương & Phân loại tự động)**:
   Cho hàm kiểm tra trùng lặp `has_duplicate_on2(list: &[i32]) -> bool` chạy ở bậc $O(N^2)$. Hãy viết phiên bản cải tiến `has_duplicate_on(list: &[i32]) -> bool` đạt $O(N)$ kỳ vọng bằng `HashSet`, viết hàm kiểm thử chéo `both_versions_agree` đối chiếu cả hai phiên bản trên nhiều tập mẫu (rỗng, 1 phần tử, âm, trùng ở biên), rồi gọi `measure_series` và `classify_doubling_growth` từ crate `ch25` để chứng minh sự chuyển dịch định lượng từ `ComplexityClass::Quadratic` sang `ComplexityClass::Linear`.

3. **Bài tập 3 (Thực chiến Đo đạc — `black_box`, Gauss $O(1)$ vs Vòng lặp $O(N)$ & Cảnh báo SLA)**:
   Viết chương trình dùng `std::time::Instant` và `std::hint::black_box` đo thời gian tính tổng $1 + 2 + \dots + N$ bằng vòng lặp `for` ($O(N)$) so với công thức Gauss $\frac{N(N+1)}{2}$ ($O(1)$) cho $N = 1.000.000$ (lưu ý truyền `N` qua `black_box` để tránh *constant folding* lúc biên dịch!). Đồng thời, tạo hai chuỗi đo bằng `measure_series` trên dải `[250, 500, 1000, 2000]` để xác minh với `classify_doubling_growth` và `detect_latency_cliff` rằng vòng lặp vượt ngân sách `budget_ops = 1_500` tại $N = 1.000$ trong khi Gauss giữ vững `ComplexityClass::Constant` ở mọi quy mô.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Hãy hỏi với mỗi tình huống: *khi $N$ tăng gấp đôi, số bước công việc thay đổi thế nào?* Với phần mã Rust, `find_first_duplicate_on2(items)` và `find_first_duplicate_on(items)` đều trả về `StepReport<Option<i32>>` có trường `.profile.total_ops()` và `.profile.peak_aux_elements`.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

| | Tình huống | Độ phức tạp | Lý do cốt lõi |
|---|---|---|---|
| a | Tìm chìa trong chùm $N$ chiếc không đánh dấu | **$O(N)$** | Trường hợp xấu nhất phải thử lần lượt cả $N$ chiếc. Gấp đôi $N$ thì gấp đôi số lần thử. |
| b | Tra số phòng in sẵn trên thẻ khách | **$O(1)$** | Đọc trực tiếp một vị trí cố định trên thẻ. Bất kể khách sạn có $10$ hay $10.000$ phòng vẫn tốn $1$ bước. |
| c | So từng bức ảnh với mọi ảnh còn lại | **$O(N^2)$** | Mỗi ảnh đối chiếu với $N - 1$ ảnh khác $\to \frac{N(N-1)}{2}$ phép so. Gấp đôi số ảnh làm công việc gấp bốn! |

Lưu ý ở (c): có thể hạ xuống $O(N)$ kỳ vọng bằng cách băm nội dung ảnh rồi đưa vào bảng băm (`HashSet`), đổi bộ nhớ lấy thời gian. Đoạn mã kiểm chứng trực tiếp bằng `ch25`:

```rust
pub fn compare_dedup_profiles(items: &[i32]) -> (usize, usize, usize) {
    let rep_on2 = find_first_duplicate_on2(items);
    let rep_on = find_first_duplicate_on(items);
    assert_eq!(rep_on2.result.is_some(), rep_on.result.is_some());
    (
        rep_on2.profile.total_ops(),
        rep_on.profile.total_ops(),
        rep_on.profile.peak_aux_elements,
    )
}

fn main() {
    let unique: Vec<i32> = (0..400).collect();
    let (ops2, ops1, aux1) = compare_dedup_profiles(&unique);
    assert!(ops2 > ops1 * 100);
    assert_eq!(aux1, 400);
    println!("Bài tập 1 OK: N=400 -> O(N^2)={ops2} ops (0 aux) vs O(N)={ops1} ops ({aux1} aux)");
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `HashSet::with_capacity(list.len())`: phương thức `seen.insert(x)` trả về `false` ngay khi gặp phần tử đã xuất hiện trước đó. Để kiểm chứng tăng trưởng, dùng `find_first_duplicate_on2` và `find_first_duplicate_on` trên dải `[256, 512]` truyền vào `classify_doubling_growth`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
/// Bản O(N^2) — không cấp phát thêm bộ nhớ Heap, chỉ cần PartialEq.
pub fn has_duplicate_on2(list: &[i32]) -> bool {
    for i in 0..list.len() {
        for j in (i + 1)..list.len() {
            if list[i] == list[j] {
                return true;
            }
        }
    }
    false
}

/// Bản O(N) kỳ vọng — đổi O(N) bộ nhớ Heap lấy tốc độ tuyến tính.
pub fn has_duplicate_on(list: &[i32]) -> bool {
    let mut seen = HashSet::with_capacity(list.len());
    !list.iter().all(|x| seen.insert(*x))
}

pub fn verify_both_versions_agree() {
    for sample in [
        vec![],
        vec![1],
        vec![1, 2, 3],
        vec![1, 2, 1],
        vec![-5, 0, -5],
        vec![5, 5],
    ] {
        assert_eq!(
            has_duplicate_on2(&sample),
            has_duplicate_on(&sample),
            "{sample:?}"
        );
    }
}

#[test]
fn both_versions_agree() {
    verify_both_versions_agree();
}

fn main() {
    verify_both_versions_agree();
    let pts_on2 = measure_series(&[256, 512], |n| {
        let v: Vec<i32> = (0..n as i32).collect();
        find_first_duplicate_on2(&v).profile
    });
    let pts_on = measure_series(&[256, 512], |n| {
        let v: Vec<i32> = (0..n as i32).collect();
        find_first_duplicate_on(&v).profile
    });
    assert_eq!(
        classify_doubling_growth(pts_on2[0].ops, pts_on2[1].ops),
        ComplexityClass::Quadratic
    );
    assert_eq!(
        classify_doubling_growth(pts_on[0].ops, pts_on[1].ops),
        ComplexityClass::Linear
    );
    println!("Bài tập 2 OK: Kiểm chứng tương đương và chuyển dịch Quadratic -> Linear!");
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `let n = black_box(1_000_000_u64);` trước hai khối đo `Instant::now()`. Với công thức Gauss, `n * (n + 1) / 2` viết trên `u128` hoặc `u64` (với `n = 1_000_000`, `10^6 * 10^6` vừa gọn trong `u64`). Kết hợp `OpProfile` truyền vào `measure_series` để đối chứng qua `classify_doubling_growth` và `detect_latency_cliff`.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
fn sum_loop_profiled(n: usize) -> (u64, OpProfile) {
    let n_dyn = black_box(n as u64);
    let mut sum = 0_u64;
    let mut ops = 0_usize;
    for i in 1..=n_dyn {
        sum += i;
        ops += 1;
    }
    let profile = OpProfile {
        comparisons: ops,
        memory_ops: ops,
        calls: 1,
        peak_aux_elements: 0,
        peak_stack_depth: 1,
    };
    (black_box(sum), profile)
}

fn sum_gauss_profiled(n: usize) -> (u64, OpProfile) {
    let n_dyn = black_box(n as u64);
    let sum = n_dyn * (n_dyn + 1) / 2;
    let profile = OpProfile {
        comparisons: 0,
        memory_ops: 2,
        calls: 1,
        peak_aux_elements: 0,
        peak_stack_depth: 1,
    };
    (black_box(sum), profile)
}

fn main() {
    let n_big = black_box(1_000_000_usize);

    let t0 = Instant::now();
    let (s_loop, _) = sum_loop_profiled(n_big);
    let dt_loop = t0.elapsed();

    let t1 = Instant::now();
    let (s_gauss, _) = sum_gauss_profiled(n_big);
    let dt_gauss = t1.elapsed();

    assert_eq!(s_loop, s_gauss);
    println!("Vòng lặp O(N) : {:?} | tổng = {}", dt_loop, s_loop);
    println!("Gauss    O(1) : {:?} | tổng = {}", dt_gauss, s_gauss);

    let sizes = [250, 500, 1_000, 2_000];
    let loop_pts = measure_series(&sizes, |n| sum_loop_profiled(n).1);
    let gauss_pts = measure_series(&sizes, |n| sum_gauss_profiled(n).1);

    assert_eq!(
        classify_doubling_growth(loop_pts[1].ops, loop_pts[2].ops),
        ComplexityClass::Linear
    );
    assert_eq!(
        classify_doubling_growth(gauss_pts[1].ops, gauss_pts[2].ops),
        ComplexityClass::Constant
    );
    assert_eq!(detect_latency_cliff(&loop_pts, 1_500), Some(1_000));
    assert_eq!(detect_latency_cliff(&gauss_pts, 1_500), None);
    println!("Bài tập 3 OK: Đã xác nhận O(N) vượt ngưỡng SLA tại N=1000, Gauss giữ O(1)!");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Thomas H. Cormen, Charles E. Leiserson, Ronald L. Rivest & Clifford Stein — *Introduction to Algorithms (CLRS)*, 4th ed. (MIT Press, 2022): Tiệm cận Big-O, Cấu trúc dữ liệu cơ bản, Bảng băm & Đồ thị.
2. Alexis Beingessner — *Learn Rust With Entirely Too Many Linked Lists* (<https://rust-unofficial.github.io/too-many-lists/>): sở hữu con trỏ thông minh `Box`, `Rc` và `RefCell`.
3. Rust Standard Library Docs — *`std::collections` (`VecDeque`, `BTreeMap`, `HashMap`)* (<https://doc.rust-lang.org/std/collections/>).
