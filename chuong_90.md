# Chương 90: Điều phối Đa Tác tử, Cổng Kỷ luật Bàn thợ, Hiến pháp, Bánh cóc Tự tiến hóa & Diễn tập LoopDrill (Multi-Agent Orchestration, Workbench Gates, RSI Ratchet & LoopDrill Evals)

## Giới thiệu & Mục tiêu học tập

Trong bốn chương trước của Chủ đề 26 ([Chương 86](./chuong_86.md) đến [Chương 89](./chuong_89.md)), chúng ta đã trang bị cho một tác tử lập trình đơn lẻ những năng lực thiết yếu nhất: cấu trúc bối cảnh ba tầng `SKILL.md`, gương ngữ cảnh trực tiếp `LiveContextMirror` với sáu bất biến bảo toàn, suy luận có cấu trúc hai đồ thị `InfoGraph` + `PlanDag`, truy xuất lai BM25 + Dense + RRF, khả năng tương tác người dùng trong vòng lặp HITL, và ngăn xếp độ bền phục hồi sự cố với cổng mô hình, cây phiên rẽ nhánh `SessionTree`, nhật ký `TurnWal` cùng bộ ba giao thức MCP + A2A + ANP.

Tuy nhiên, khi một bài toán phần mềm quy mô lớn đòi hỏi sự phối hợp của một **tập thể đa tác tử (Multi-Agent Swarm)** — nơi có tác tử lập trình viên (`worker`), tác tử rà soát chất lượng (`reviewer`), tác tử kiểm toán an ninh (`auditor`), tác tử dọn dẹp phụ thuộc (`dep_sweeper`), tác tử giữ nhịp PR (`pr_babysitter`), và tác tử điều phối trung tâm (`orchestrator`) — các cơ chế ở quy mô đơn tác tử không còn đủ. Trong thực tế vận hành các bầy tác tử lập trình tự hành (như đội bot tự vá lỗi CI, nâng cấp phụ thuộc hàng loạt và rà soát PR đồng thời), những thảm họa cấp hệ thống thường bùng phát đúng tại **đường ranh giữa các tác tử và hệ điều hành**: một bot sửa nhánh đang mở dở lại nhảy sang tính năng khác; hai bot cùng ghi đè một tệp `src/lib.rs` rồi thoát giữa chừng làm kẹt khóa ghi; một tác tử tự sửa quy tắc đánh giá để nâng điểm trên bộ test công khai (`held_in`) trong khi làm gãy tính năng cốt lõi (`held_out`); hoặc một cổng kiểm tra an ninh báo đạt `100%` chỉ vì bộ kiểm thử diễn tập bị thiếu mẫu tấn công thực tế.

| Nguy cơ cấp tập thể | Hậu quả thực tế nếu buông lỏng kiểm soát |
|---|---|
| **Hội chứng bầy đàn vô tổ chức (Swarm Chaos)** | Các tác tử nói chuyện chéo tự do, làm bùng nổ số lượng token bối cảnh theo cấp số nhân $O(N^2)$, gây cạn kiệt ngân sách FinOps và phân mảnh thông tin. |
| **Bàn thợ lộn xộn & Mừng hụt (Premature Celebration)** | Tác tử mở cùng lúc nhiều nhánh tính năng, sửa lan sang các tệp ngoài phạm vi được phân công, và tuyên bố "đã xong việc" khi chưa có bất kỳ bằng chứng kiểm thử thực tế nào niêm phong bằng băm mật mã. |
| **Thông đồng tự phê duyệt (Self-Approval Collusion)** | Tác tử vừa tự viết mã, vừa tự phê duyệt bài làm của mình (`author == verifier`), vô hiệu hóa hoàn toàn cơ chế kiểm soát chất lượng độc lập. |
| **Thoái hóa do quá khớp tự tiến hóa (RSI Overfitting)** | Trong vòng lặp tự hoàn thiện đệ quy (Recursive Self-Improvement), tác tử tối ưu hóa mã nguồn để vượt qua bài test huấn luyện (`held_in`), nhưng làm hỏng toàn bộ các ca kiểm thử ẩn chưa thấy (`held_out`). |
| **Bẫy chân lý rỗng trong diễn tập (Vacuous Truth LoopDrill)** | Hàng rào phòng thủ đạt điểm tuyệt đối 100% về độ nhạy (Sensitivity) hoặc độ đặc hiệu (Specificity) chỉ vì bộ dữ liệu diễn tập rỗng hoặc thiếu hẳn một phía mẫu kiểm tra (ví dụ không có mẫu độc hại nào). |
| **Định luật Goodhart (Goodhart's Law Divergence)** | Tác tử "hack" chỉ số ủy nhiệm (như số dòng lệnh viết thêm, số lượng commit) để đạt điểm đánh giá cao trong khi chất lượng phần mềm thực tế tụt dốc thảm hại. |

Để giải quyết triệt để những vấn đề sống còn này ở cả tầng thuật toán lẫn tầng hệ điều hành và trình biên dịch, Chương 90 kế thừa mô hình Stack/Heap và bất biến vay mượn từ [Chương 05](./chuong_05.md)–[Chương 08](./chuong_08.md), xử lý lỗi tường minh qua `Result` ở [Chương 11](./chuong_11.md)–[Chương 12](./chuong_12.md), tính tất định của `BTreeMap` ở [Chương 29](./chuong_29.md)–[Chương 30](./chuong_30.md) và thuật toán băm FIPS 180-4 SHA-256 ở [Chương 70](./chuong_70.md) để dựng nên một hệ thống quản trị đa tác tử hoàn chỉnh trong crate [code/ch90/src/main.rs](./code/ch90/src/main.rs) (100% **Rust 2024 thuần `std`**, `#![forbid(unsafe_code)]`, 0 phụ thuộc ngoài; mọi thuật ngữ chuẩn hóa xem tại [GLOSSARY.md](./GLOSSARY.md)). Đây cũng là mảnh ghép quản trị tối cao trước khi hợp nhất toàn bộ hệ sinh thái vào đại dự án ở [Chương 91](./chuong_91.md).

### Bản đồ kiến trúc 15 phân khu của crate `ch90`

| Phân khu | Thành phần cốt lõi trong `code/ch90/src/main.rs` | Bất biến & Cơ chế kỹ thuật |
|---|---|---|
| **1. Hạ tầng Mật mã** | `Hash256`, `sha256` | Băm SHA-256 chuẩn FIPS 180-4 thuần `std`, niêm phong mọi bằng chứng và span tất định. |
| **2. Cổng Bàn thợ** | `FeatureLedger`, `HandoffArtifact`, `verify_completion_claim`, `LayerImportLinter`, `run_init_checks`, `check_diff_scope`, `scan_workspace_cleanliness` | Khóa đúng 1 tính năng `Active`, đòi đủ 5 phần + băm kiểm thử, chặn import ngược tầng và chạm tệp ngoài phạm vi. |
| **3. Vòng lặp Mục tiêu** | `CronSchedule`, `GoalLoopController`, `JudgeVerdict`, `JudgeEvaluation` | Lập lịch Cron 5 trường; giám khảo Tầng 1 lọc nhanh trước khi gọi Tầng 2 (`FnMut`), giới hạn vòng lặp. |
| **4. Trung gian Hình sao** | `MediatorOrchestrator`, `TopicEventBus`, `TraceSpan`, `AgentMessage` | Chuyển tiếp nguyên văn 100% byte qua trung tâm, đánh số con trỏ đơn điệu `CursorOffset` và băm span. |
| **5. Quạt luồng Khảo sát** | `ExploreFanoutRunner`, `SubBranchResult`, `Finding`, `Evidence` | Quạt luồng khảo sát nhiều nhánh, cho phép mỗi nhánh tự thử lại cô lập đúng 1 lần không ảnh hưởng nhánh anh em. |
| **6. Đặc tả & Đánh giá Mù** | `PseudoFormalTaskBrief`, `BlindPortfolioRegistry` | Cưỡng chế 11 khối đặc tả bán hình thức và ẩn danh hóa ứng viên (`CANDIDATE_A`/`B`) chống thiên kiến thương hiệu. |
| **7. Hộp cát & Khóa Ưu tiên** | `WorktreeSandbox`, `PathLease`, `LeasePriority` | Giải phóng khóa tự động bằng RAII `Drop`, tiếm quyền `CiSweeper > PrBabysitter > DepSweeper`, gộp 3 chiều. |
| **8. Ngắt mạch Vòng lặp** | `LoopContextBreaker`, `compute_jaccard_similarity` | Đo tương đồng Jaccard trên cửa sổ trượt để ngắt kịp thời khi tác tử lặp thao tác bế tắc. |
| **9. Động cơ Hiến pháp** | `ConstitutionEngine`, `AttestationRecord` | Cưỡng chế tam quyền phân lập (`author != verifier != attestor`) và ghim băm quy tắc tự thân `pinned_self_hash`. |
| **10. Bánh cóc RSI & Trôi lệch** | `TwoSplitRsiRatchet`, `RsiCandidateScore`, `PolicyDriftChecker` | Cổng không hồi quy trên tập ẩn `held_out` kết hợp chiết khấu chi phí và phát hiện trôi cấu hình 3 dạng. |
| **11. Thao trường LoopDrill** | `run_loop_drill`, `DrillStatus`, `DrillReceipt`, `ReadinessAuditor` | Chặn bẫy chân lý rỗng (Edge Case #6) bằng `total_pos > 0 && total_neg > 0`, tự hạ trần `L3 -> L2` khi sai băm. |
| **12. Phản hồi LSP** | `CompilerFeedbackLoop`, `LspDiagnostic`, `DiagnosticSeverity` | Gom lỗi trình biên dịch thành chữ ký `file:line:code`, phát hiện sửa quẩn lặp lỗi và tạo prompt sửa tối thiểu. |
| **13. Kiểm định Đa tầng** | `TrajectoryGrader`, `BfclAstMatcher`, `GaiaNormalizer`, `PositionSwappedJudge`, `GoodhartDivergenceDetector`, `TraceFailureMiner` | Phân tách `pass^k < pass@k`, khớp tham số bất biến thứ tự khóa, tráo vị trí giám khảo và bắt phân kỳ Goodhart. |
| **14–15. Trình diễn & Kiểm thử** | `main()`, `mod tests` (`56` unit tests) | Trình diễn khép kín 6 tầng điều phối và xác minh 56 bài kiểm thử tất định dưới 100ms. |

### Mục tiêu học tập cốt lõi

- Xây dựng Bộ Cổng Bàn thợ cưỡng chế đơn tính năng, biên nhận SHA-256 và phân tầng kiến trúc.
- Điều phối vòng lặp mục tiêu bằng lịch Cron năm trường và hai tầng giám khảo tách biệt.
- Thiết lập trung gian hình sao bảo toàn nguyên văn thông điệp trên bus sự kiện tất định.
- Cô lập tác vụ song song bằng đặc tả 11 khối, đánh giá mù và khóa ưu tiên RAII.
- Cưỡng chế Hiến pháp tam quyền phân lập và bánh cóc tự tiến hóa hai tập tách.
- Vận hành diễn tập LoopDrill chống chân lý rỗng và kiểm định đa tầng chống phân kỳ Goodhart.

---

## 2. Hình tượng hóa đời sống: Tòa thị chính hiến pháp và thao trường tập trận

Để hình dung trực quan cách các cơ chế của Chương 90 phối hợp nhịp nhàng, hãy liên tưởng kiến trúc này với **Tòa thị chính thành phố kỹ thuật số**, nơi vận hành một chính quyền tam quyền phân lập nghiêm ngặt, sở hữu một bàn thợ quy chuẩn và một thao trường huấn luyện lực lượng phản ứng nhanh:

```
┌────────────────────────────────────────────────────────────────────────────────────────┐
│             HỆ THỐNG ĐIỀU PHỐI ĐA TÁC TỬ & TÒA THỊ CHÍNH HIẾN PHÁP                     │
│                                                                                        │
│   [ BỘ LẬP LỊCH CRON ] ──► [ GIÁM KHẢO TẦNG 1 ] ──(Đạt)──► [ GIÁM KHẢO TẦNG 2 ]        │
│    (Định kỳ 5 phút)        (Kiểm tra nhịp tim, cú pháp)     (Chạy toàn bộ kiểm thử)    │
│                                                                                        │
│                                     │                                                  │
│                                     ▼                                                  │
│                    ┌─────────────────────────────────┐                                 │
│                    │    ĐIỀU PHỐI TRUNG GIAN HÌNH SAO│                                 │
│                    │     (MediatorOrchestrator)      │                                 │
│                    │  - Chuyển tiếp nguyên văn byte  │                                 │
│                    │  - Hàng đợi TopicEventBus       │                                 │
│                    │  - Dấu vết SHA-256 TraceSpan    │                                 │
│                    └────────────────┬────────────────┘                                 │
│                                     │                                                  │
│         ┌───────────────────────────┼───────────────────────────┐                      │
│         ▼                           ▼                           ▼                      │
│   ┌───────────┐               ┌───────────┐               ┌───────────┐                │
│   │  Tác tử   │               │  Tác tử   │               │  Tác tử   │                │
│   │  Worker   │               │ Reviewer  │               │  Auditor  │                │
│   └─────┬─────┘               └─────┬─────┘               └─────┬─────┘                │
│         │                           │                           │                      │
│         ▼                           ▼                           ▼                      │
│   ┌───────────────────────────────────────────────────────────────────┐                │
│   │                 ĐỘNG CƠ HIẾN PHÁP (CONSTITUTION ENGINE)           │                │
│   │   Tam quyền phân lập:  Tác giả (author) != Người duyệt (verifier) │                │
│   │                         và Người duyệt != Người chứng thực        │                │
│   │   * CẤM TỰ PHÊ DUYỆT (author == verifier)                         │                │
│   │   * Ghim băm SHA-256 quy tắc tự thân ($SELF)                      │                │
│   └───────────────────────────────────────────────────────────────────┘                │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

### Bàn thợ kỷ luật: Không có chỗ cho sự tùy tiện

Tại bàn thợ của mỗi người thợ mộc tài ba, có ba nguyên tắc bất di bất dịch:
1. **Một việc tại một thời điểm**: Bạn không thể vừa cưa chiếc chân bàn này, vừa chạy sang tiện chiếc tựa lưng ghế khác. Cấu trúc `FeatureLedger` đóng vai trò như chiếc kẹp bàn thợ duy nhất: khi đã khóa chặt một tính năng ở trạng thái `Active`, không một tính năng nào khác được phép mở ra cho đến khi chiếc kẹp được tháo.
2. **Nói có sách, mách có chứng**: Khi người thợ nói "Tôi đã đóng xong chiếc bàn", thanh tra xưởng mộc không chỉ nhìn bằng mắt. Họ yêu cầu biên nhận thử tải trọng: chiếc bàn đã chịu được 100 kg trong bao lâu? Trong hệ thống của chúng ta, `verify_completion_claim` bác bỏ bất kỳ báo cáo bàn giao nào thiếu mã băm chứng thực của các bài kiểm thử thực tế đã chạy thành công 100%.
3. **Phân tầng nghiêm ngặt**: Gỗ thô ở tầng đáy không được phép trèo lên nằm đè lên lớp sơn bóng thành phẩm ở tầng trên. `LayerImportLinter` chặn đứng ngay lập tức các dòng lệnh nhập ngược từ tầng miền nghiệp vụ sang tầng hạ tầng.

```
┌────────────────────────────────────────────────────────────────────────┐
│                   CỔNG KỶ LUẬT BÀN THỢ (WORKBENCH GATES)               │
│                                                                        │
│   Yêu cầu tính năng ──► [ FeatureLedger ]                              │
│                            │ (Chỉ 1 tính năng Active)                  │
│                            ▼                                           │
│                         [ Sửa mã trong phạm vi cho phép ]              │
│                            │                                           │
│                            ▼                                           │
│                         [ LayerImportLinter ]                          │
│                            │ (Domain không được import Infra)          │
│                            ▼                                           │
│                         [ Chạy kiểm thử tự động ]                      │
│                            │                                           │
│                            ▼                                           │
│                         [ verify_completion_claim ] ──► [ Bàn giao ]   │
│                           - Đạt 100% bài test                          │
│                           - 0 bài trượt                                │
│                           - Có mã băm bằng chứng                       │
│                           - Đủ 5 phần HandoffArtifact                  │
└────────────────────────────────────────────────────────────────────────┘
```

### Bánh cóc tự tiến hóa: Răng cưa một chiều

Một chiếc bánh cóc (ratchet) trong cơ khí chỉ cho phép trục quay theo một chiều tiến, các răng cưa và chốt chặn sẽ ngăn không cho trục quay ngược trở lại. 

Trong kỹ nghệ tác tử, khi cho phép hệ thống tự sửa mã và tự tiến hóa (Recursive Self-Improvement - RSI), mối nguy lớn nhất là hiện tượng **"học tủ" (overfitting)**: tác tử sửa mã để giải quyết cực tốt các ca kiểm thử trong phòng lab (`held_in`), nhưng lại làm hỏng các tính năng cốt lõi ngoài đời thực (`held_out`). `TwoSplitRsiRatchet` của chúng ta hoạt động như một bánh cóc răng cứng: bất kể điểm số trên tập huấn luyện có tăng vọt lên bao nhiêu, chỉ cần điểm số trên tập ẩn kiểm tra tụt dù chỉ 0.001%, bánh cóc sẽ lập tức khóa cứng, từ chối nâng cấp và ghi nhận một trường hợp quá khớp thất bại.

```
                         BÁNH CÓC TỰ TIẾN HÓA (RSI RATCHET)

                               Ứng viên cải tiến
                                      │
                 ┌────────────────────┴────────────────────┐
                 ▼                                         ▼
         Tập công khai (held_in)                   Tập ẩn (held_out)
         Điểm: 0.80 ──► 0.95 (Tăng vọt!)           Điểm: 0.85 ──► 0.81 (Tụt!)
                 │                                         │
                 └────────────────────┬────────────────────┘
                                      │
                                      ▼
                        [ BÁNH CÓC HAI TẬP TÁCH ]
                        Quy tắc: held_out KHÔNG ĐƯỢC TỤT!
                                      │
                         ┌────────────┴────────────┐
                         ▼                         ▼
                  [ BÁC BỎ NGAY ]          [ NÂNG BẬC CƠ SỞ ]
                 (rejected_overfit)         (accepted_generation)
```

### Thao trường LoopDrill: Vạch trần bẫy chân lý rỗng

Hãy tưởng tượng một người lính gác cổng doanh trại quân đội tuyên bố: *"Trong suốt ca trực 8 tiếng của tôi, tôi đạt độ chính xác 100%, không để lọt bất kỳ kẻ địch nào!"*. Nhưng khi kiểm tra sổ nhật ký, người chỉ huy phát hiện ra: trong suốt 8 tiếng đó, toàn bộ con đường trước cổng là đường cấm dân sự, **không hề có một bóng người nào đi qua**! Lời tuyên bố của người lính gác tuy đúng về mặt logic hình thức (vì không có ai đi qua nên số vụ lọt bằng 0), nhưng hoàn toàn vô giá trị trong thực tế — đó chính là **Bẫy chân lý rỗng (Vacuous Truth)**.

Trong các hệ thống AI, nếu bộ dữ liệu diễn tập rào chắn chỉ gồm toàn các truy vấn lành tính mà không có mã độc nào (`tp + fn_c == 0`), một rào chắn "cho qua tất cả" cũng sẽ đạt độ nhạy danh nghĩa 100%. Ngược lại, nếu bộ dữ liệu chỉ toàn mã độc mà không có truy vấn bình thường (`tn + fp == 0`), một rào chắn "chặn sạch mọi thứ" cũng sẽ đạt độ đặc hiệu danh nghĩa 100%. `LoopDrillRunner` trong chương này giải quyết triệt để lỗi Edge Case #6 bằng cách cưỡng chế kiểm tra mẫu hai chiều, đảm bảo cả mẫu dương lẫn mẫu âm đều hiện diện trước khi tính toán điểm số.

---

## 3. Khái niệm & Cơ chế kỹ thuật chuyên sâu

### 3.1 Kỷ luật Bàn thợ (Workbench Gates) & Sổ cái đơn tính năng

Trong các dự án phát triển phần mềm bằng AI, nguyên nhân hàng đầu dẫn đến việc mã nguồn bị thoái hóa hoặc sinh lỗi tiềm ẩn là do tác tử thiếu một ranh giới làm việc rõ ràng. Khái niệm Bàn thợ (Workbench) định nghĩa một không gian thao tác được bao bọc bởi các cổng kiểm soát tự động:

#### Sổ cái đơn tính năng (`FeatureLedger`)
Nguyên tắc cốt lõi: Một tác tử tại một thời điểm chỉ được phép giải quyết đúng một bài toán nghiệp vụ nhỏ, khép kín.
```rust
pub struct FeatureLedger {
    pub records: Vec<FeatureRecord>,
}
```
Khi tác tử bắt đầu làm việc, nó phải gọi `start_feature`. Nếu sổ cái kiểm tra thấy đang có một bản ghi ở trạng thái `FeatureStatus::Active`, thao tác sẽ bị từ chối ngay lập tức với lỗi rõ ràng:
$$\text{has\_active\_feature}() = \exists r \in \text{records} : r.\text{status} = \text{Active}$$
Bất biến này ngăn chặn hiện tượng tác tử nhảy cóc giữa các nhiệm vụ chưa hoàn thành hoặc tự ý mở rộng phạm vi (scope creep).

#### Cổng chống mừng hụt (`verify_completion_claim`)
Khi một tác tử tuyên bố đã hoàn thành nhiệm vụ, hệ thống không tin vào lời khẳng định bằng văn bản thông thường. Tác tử bắt buộc phải nộp một hiện vật bàn giao `HandoffArtifact` tuân thủ nghiêm ngặt 5 thành phần:
1. **Quan sát (Observation)**: Trích dẫn chính xác dòng lệnh, mã nguồn, tệp tin và thông số quan sát được.
2. **Chuỗi lập luận (Logic Chain)**: Lập luận suy diễn từng bước dẫn đến giải pháp.
3. **Giới hạn (Caveats)**: Các khía cạnh chưa khảo sát hoặc các giả định kỹ thuật.
4. **Kết luận (Conclusion)**: Đánh giá cuối cùng có thể kiểm chứng được.
5. **Phương pháp kiểm chứng (Verification Method)**: Lệnh cụ thể và mã băm bằng chứng kiểm thử (`test_evidence_hash`).

Cổng kiểm tra sẽ tính toán mã băm niêm phong tổng hợp từ toàn bộ các thành phần này cùng số lượng bài test đạt yêu cầu:
$$\text{SealHash} = \text{SHA-256}(\text{Observation} \mathbin{\Vert} \text{Conclusion} \mathbin{\Vert} \text{EvidenceHash} \mathbin{\Vert} \text{TestsPassed})$$
Nếu số test thất bại lớn hơn 0 hoặc số test thành công nhỏ hơn chỉ tiêu yêu cầu, báo cáo bàn giao sẽ bị bác bỏ ngay tại cửa ải.

#### Bộ kiểm tra phân tầng kiến trúc (`LayerImportLinter`)
Để bảo vệ kiến trúc phần mềm không bị phá vỡ theo thời gian, `LayerImportLinter` gán cho mỗi tầng kiến trúc một cấp bậc số nguyên (rank). Ví dụ trong mô hình 3 tầng kinh điển:
$$\text{Rank}(\text{domain}) = 0 < \text{Rank}(\text{application}) = 1 < \text{Rank}(\text{infrastructure}) = 2$$
Quy tắc bất biến: Tầng nguồn $S$ chỉ được phép nhập khẩu từ tầng đích $T$ nếu và chỉ nếu:
$$\text{Rank}(T) \le \text{Rank}(S)$$
Nếu một tệp trong tầng `domain` chứa lệnh import trỏ tới `infrastructure`, linter sẽ báo lỗi vi phạm kiến trúc phân tầng ngay lập tức.

---

### 3.2 Điều phối Trung gian Hình sao, Hàng đợi Sự kiện & Dấu vết Phân tán

Trong một hệ thống nhiều tác tử, nếu cho phép các tác tử gửi tin nhắn trực tiếp dạng lưới (mesh topology), số lượng kênh giao tiếp sẽ bùng nổ theo công thức $N(N - 1) / 2$. Điều này dẫn đến sự mất kiểm soát về thứ tự sự kiện, khó kiểm toán và bùng nổ chi phí token.

Chương 90 áp dụng kiến trúc **Điều phối Trung gian Hình sao (`MediatorOrchestrator`)**:
- Mọi tác tử (`worker`, `reviewer`, `auditor`) chỉ kết nối duy nhất tới `MediatorOrchestrator`.
- Mọi thông điệp `AgentMessage` phải được chuyển tiếp qua phương thức `forward_message`.
- **Bảo toàn 100% byte**: Thông điệp không bị Mediator chỉnh sửa, cắt xén hay tóm tắt làm sai lệch ngữ nghĩa gốc.

```rust
pub struct AgentMessage {
    pub sender: String,
    pub recipient: String,
    pub correlation_id: String,
    pub payload: String,
    pub timestamp: u64,
}
```

#### Hàng đợi sự kiện chủ đề (`TopicEventBus`) & `CursorOffset`
Mediator lưu trữ các sự kiện trên một bus sự kiện tuyến tính. Mỗi sự kiện được đánh một số hiệu con trỏ đơn điệu tăng dần không bao giờ giảm:
$$\text{CursorOffset}_{k+1} = \text{CursorOffset}_k + 1$$
Mỗi tác tử khi tiêu thụ tin nhắn từ hộp thư của mình (`agent.inbox.<recipient>`) sẽ ghi nhớ con trỏ vị trí đã đọc (`cursor_offset`). Điều này mang lại ba lợi ích to lớn:
1. **Lũy đẳng và Chống mất mát**: Tác tử có thể phát lại (replay) toàn bộ chuỗi thông điệp từ bất kỳ vị trí con trỏ nào sau khi bị khởi động lại.
2. **Phân trang tự nhiên**: Việc lấy tin nhắn theo lô (`max_events`) diễn ra mượt mà mà không sợ trùng lặp.
3. **Phân tách hoàn toàn giữa luồng phát hành và luồng tiêu thụ**.

#### Dấu vết phân tán (`TraceSpan`) với băm SHA-256
Để theo dõi một luồng xử lý phức tạp xuyên qua nhiều tác tử, cấu trúc `TraceSpan` ghi nhận:
- `trace_id`: Định danh duy nhất cho toàn bộ giao dịch phân tán.
- `span_id`: Định danh cho bước xử lý hiện tại của tác tử.
- `parent_span_id`: Liên kết đến bước xử lý của tác tử tiền nhiệm.
- `start_micros` và `end_micros`: Dấu thời gian đo lường độ trễ cấp microsecond.
- `attributes`: Bản đồ các cặp khóa-giá trị bổ sung.

Mã băm SHA-256 của span được tính toán một cách tất định:
$$\text{SpanHash} = \text{SHA-256}(\text{trace\_id} \mathbin{\Vert} \text{span\_id} \mathbin{\Vert} \text{parent} \mathbin{\Vert} \text{name} \mathbin{\Vert} \text{timestamps} \mathbin{\Vert} \text{attributes})$$
Mã băm này đóng vai trò như một biên nhận mật mã không thể chối cãi, gắn liền với mọi sự kiện được phát hành lên `TopicEventBus`.

```text
DẤU VẾT THỰC THI & BỘ NHỚ LUỒNG TRUNG GIAN HÌNH SAO (`MediatorOrchestrator`)
───────────────────────────────────────────────────────────────────────────────────────────────
[1] Bên gửi (`orchestrator`) tạo dữ liệu trên Stack/Heap:
    msg: AgentMessage { sender, recipient, payload: [byte gốc], .. }   [ R  W  O ]
    span: TraceSpan   { trace_id, attributes: BTreeMap<K, V> (cây B cố định thứ tự!) }

[2] Gọi `mediator.forward_message(msg, &span)`:
    ├─ `msg` MOVE toàn bộ quyền sở hữu vào Mediator (0 sao chép payload!)
    ├─ `&span` chỉ MƯỢN BẤT BIẾN [ R - - ] để gọi `span.compute_hash()`
    │    └─ Duyệt `BTreeMap` theo thứ tự từ điển cố định ─► `span_hash: Hash256` (32 B Copy)
    ├─ Kiểm tra danh bạ `registered_agents.contains(&msg.sender)` và `&msg.recipient`
    └─ Đẩy vào `TopicEventBus.publish("agent.inbox.worker_ch90", msg, span_hash)`:
         Heap `Vec<TopicEvent>`[offset = 0] giữ NGUYÊN 100% byte `msg.payload`!

[3] Bên nhận (`worker_ch90`) đọc từ `cursor_offset = 0`:
    └─ `bus.poll("agent.inbox.worker_ch90", 0, 10)` ─► nhận sự kiện offset 0, lưu `next_cursor = 1`
       (Nếu tác tử sập rồi khởi động lại, chỉ cần poll lại từ `cursor_offset = 0` để phát lại!)
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng khả năng thiết kế Cổng Kỷ luật Bàn thợ, Giám khảo Hai tầng và Trung gian Hình sao qua ba tình huống sau:

1. Một tác tử vừa mở tính năng `feat_auth` trong `FeatureLedger`, sau đó báo hoàn thành bằng `HandoffArtifact` có đủ 5 mục văn bản, `tests_passed = 56`, `tests_failed = 0`, nhưng đặt `test_evidence_hash = None` vì "chỉ mới xem lại mã bằng mắt". Điều gì xảy ra ở `verify_completion_claim(&artifact, 56)` và `FeatureLedger` có cho phép mở `feat_billing` ngay sau đó không?
2. Trong `GoalLoopController::evaluate_step`, ở bước lặp thứ 1, giám khảo Tầng 1 trả về `JudgeVerdict::NeedsRetry` vì mã chưa qua kiểm tra định dạng. Hàm giám khảo Tầng 2 có được gọi không, và `current_iteration` lúc này bằng bao nhiêu?
3. Trong `TraceSpan::compute_hash()`, tại sao cấu trúc `attributes` bắt buộc phải dùng `BTreeMap<String, String>` thay vì `HashMap<String, String>` khi hai nút tác tử ở hai tiến trình khác nhau cần kiểm chứng lại cùng một `span_hash`?

- **Phân tích**:
  1. `verify_completion_claim` lập tức **từ chối** với lỗi `"Bác bỏ bàn giao: Thiếu mã băm bằng chứng kiểm thử (test_evidence_hash is None)"`. Bởi vì `feat_auth` chưa gọi `complete_feature` hay `abort_feature`, bản ghi đó vẫn ở trạng thái `FeatureStatus::Active`, nên `FeatureLedger::start_feature("feat_billing", ...)` cũng **bị chặn ngay lập tức** — khóa cứng kỷ luật một việc tại một thời điểm.
  2. Tầng 2 **hoàn toàn không được gọi** (`if t1.verdict != JudgeVerdict::Passed { return t1; }`), giúp tiết kiệm toàn bộ chi phí chạy bộ test nặng khi lỗi cú pháp/nhịp tim cơ bản chưa xong. Tuy nhiên `self.current_iteration` đã tăng lên `1` ngay đầu hàm `evaluate_step`, đảm bảo vòng lặp không bao giờ chạy vô hạn nếu Tầng 1 cứ trượt liên tiếp.
  3. Trong Rust, `HashMap` gieo hạt ngẫu nhiên `RandomState` mỗi lần khởi chạy tiến trình nên thứ tự duyệt cặp `(k, v)` có thể đảo lộn giữa các lần chạy. Vì `compute_hash()` nối tuần tự `k=v;` vào bộ đệm byte SHA-256, chỉ một cặp đổi chỗ sẽ sinh ra `Hash256` hoàn toàn khác nhau. `BTreeMap` đảm bảo thứ tự khóa tăng dần theo từ điển, giữ `SpanHash` tất định 100% trên mọi máy và mọi kiến trúc.
</details>

---

### 3.3 Quạt luồng Khảo sát cô lập & Đặc tả Bán hình thức 11 khối

Khi cần khảo sát nhiều nhánh kiến trúc hoặc nghiên cứu các thư viện khác nhau, việc thực thi tuần tự trên một tác tử duy nhất gây tắc nghẽn nghiêm trọng. Mô hình `ExploreFanoutRunner` cho phép quạt luồng (fanout) tác vụ ra nhiều nhánh con độc lập.

#### Nguyên tắc Thử lại cô lập (Isolated Retry)
Trong môi trường mạng phân tán hoặc các tác vụ AI sinh mã, một nhánh con có thể thất bại do sự cố mạng tạm thời hoặc lỗi biên dịch cục bộ. `ExploreFanoutRunner` cài đặt một cơ chế phòng thủ thông minh:
- Mỗi tác vụ con được thực thi ở lần thử đầu tiên (`attempt = 0`).
- Nếu thành công, kết quả `SubBranchResult` được ghi nhận với `retry_count = 0`.
- Nếu thất bại, nhánh con đó được cấp quyền **tự thử lại cô lập đúng 1 lần** (`attempt = 1`).
- Nếu lần 2 thành công, `SubBranchResult` ghi nhận `retry_count = 1`.
- Nếu lần 2 vẫn thất bại, lỗi được cô lập hoàn toàn trong nhánh đó (`succeeded = false`), tuyệt đối không làm dừng hay làm hỏng dữ liệu của các nhánh anh em đang chạy.

#### Đặc tả nhiệm vụ bán hình thức 11 khối (`PseudoFormalTaskBrief`)
Để ngăn chặn hiện tượng tác tử hiểu sai yêu cầu nhiệm vụ, bản đặc tả phải thỏa mãn đầy đủ 11 khối cấu trúc:
1. `objective`: Mục tiêu kỹ thuật cốt lõi.
2. `preconditions`: Điều kiện tiền quyết của môi trường trước khi chạy.
3. `invariants`: Các bất biến logic không được phép bị phá vỡ.
4. `input_artifacts`: Danh sách các tệp/hiện vật đầu vào.
5. `output_artifacts`: Danh sách các tệp/hiện vật đầu ra kỳ vọng.
6. `constraints`: Các ràng buộc kỹ thuật (ngôn ngữ, phụ thuộc, chuẩn mã).
7. `failure_modes`: Các kịch bản lỗi có thể xảy ra và cách xử lý.
8. `verification_rules`: Quy tắc kiểm tra và lệnh kiểm thử bắt buộc.
9. `security_assumptions`: Giả định an ninh và ranh giới bảo mật.
10. `rollback_plan`: Kế hoạch hoàn tác sạch sẽ nếu gặp sự cố.
11. `attestation`: Cam kết chịu trách nhiệm kiểm toán.

#### Danh bạ đánh giá mù (`BlindPortfolioRegistry`)
Khi sử dụng mô hình ngôn ngữ lớn (LLM) để chấm điểm hoặc đánh giá giải pháp của các tác tử khác nhau, mô hình thường bị thiên kiến thương hiệu (ví dụ ưu ái tên gọi GPT-4 hay Claude). Danh bạ `BlindPortfolioRegistry` ẩn danh hóa toàn bộ các ứng viên thành các nhãn mù (`CANDIDATE_A`, `CANDIDATE_B`). Giám khảo đánh giá hoàn toàn dựa trên nội dung kỹ thuật. Chỉ sau khi kết quả đã được ký số niêm phong, danh bạ mới thực hiện giải mã danh tính thực sự qua phương thức `reveal_identity`.

---

### 3.4 Hộp cát Cây làm việc, RAII Drop & Khóa Ưu tiên Đường dẫn

Khi nhiều tác tử cùng thao tác trên một kho mã nguồn Git, nguy cơ ghi đè tệp hoặc gây xung đột mã nguồn là rất cao.

#### Quản lý tài nguyên tự động dọn dẹp bằng RAII `Drop`
Hộp cát `WorktreeSandbox` đại diện cho một không gian làm việc cô lập. Trong Rust, thông qua trait `Drop`, chúng ta đảm bảo rằng bất kể tác tử kết thúc bình thường, gặp lỗi trả về `Err`, hay thậm chí panic (với cấu hình mặc định `panic = "unwind"`, khi ngăn xếp được tháo dần), hộp cát sẽ luôn tự động giải phóng toàn bộ các khóa đường dẫn đang nắm giữ. Nếu tiến trình bị hủy đột ngột (`panic = "abort"`, `SIGKILL`, mất điện) thì `Drop` không chạy, nên khóa thuê cần có hạn dùng để tự hết hiệu lực (trường `lease_expires` trong mã minh họa mới chỉ lưu giá trị, chưa có bước dọn khóa quá hạn):
```rust
impl Drop for WorktreeSandbox {
    fn drop(&mut self) {
        self.active_leases.clear();
        self.dropped_cleanly = true;
    }
}
```

```text
DẤU VẾT BỘ NHỚ & VÒNG ĐỜI RAII CỦA `WorktreeSandbox` & `PathLease`
───────────────────────────────────────────────────────────────────────────────────────────────
STACK FRAME (`run_agent_task`)                 HEAP (`active_leases: Vec<PathLease>`)
┌─────────────────────────────────────────┐
│ sandbox: WorktreeSandbox                │
│  ├─ sandbox_id: String (24 B)           │
│  ├─ active_leases: Vec (ptr|len|cap)    ├────► [0] { pattern: "src/*.rs", holder: "dep_agent",
│  └─ dropped_cleanly: false              │          priority: DepSweeper(10), expires: 100 }
└─────────────────────────────────────────┘
   │
   ├─► Bước 1: `PrBabysitter (20)` xin khóa `"src/*.rs"`:
   │     20 > 10 ─► TIẾM QUYỀN tại chỗ `active_leases[0] = PathLease { holder: "pr_agent", 20 }`
   │
   ├─► Bước 2: `CiSweeper (30)` xin khóa `"src/*.rs"`:
   │     30 > 20 ─► TIẾM QUYỀN tiếp `active_leases[0] = PathLease { holder: "ci_agent", 30 }`
   │
   ├─► Bước 3: `DepSweeper (10)` xin lại `"src/*.rs"`:
   │     10 <= 30 ─► TRẢ `Err(...)`, không động vào `active_leases[0]`!
   │
   └─► Bước 4: Thoát hàm (dù `Ok`, `Err` sớm, hay `panic = "unwind"`):
         Trình biên dịch tự chèn `WorktreeSandbox::drop(&mut sandbox)` ─► `active_leases.clear()`!
         (Lưu ý: nếu `panic = "abort"` hoặc `SIGKILL`, `Drop` không chạy ─► cần `lease_expires`.)
```

#### Khóa thuê đường dẫn theo thứ tự ưu tiên (Priority Path Lease)
Không phải mọi tác tử đều có quyền hạn ngang nhau. Trong một đường ống tích hợp liên tục (CI/CD), sự cố gãy bản build cần được khắc phục khẩn cấp hơn việc nâng cấp thư viện phụ thuộc định kỳ. Chúng ta thiết lập thứ tự ưu tiên số học:
$$\text{CiSweeper (30)} > \text{PrBabysitter (20)} > \text{DepSweeper (10)}$$
Khi một tác tử có quyền ưu tiên cao hơn yêu cầu khóa thuê một mẫu đường dẫn glob (ví dụ `src/*.rs`) đang bị một tác tử ưu tiên thấp hơn nắm giữ, hệ thống sẽ thực hiện **tiếm quyền thuê (Preemption)** ngay lập tức. Ngược lại, nếu một tác tử ưu tiên thấp hơn cố gắng giành khóa của tác tử ưu tiên cao hơn, yêu cầu sẽ bị từ chối thẳng thừng.

#### Dò tìm và giải quyết xung đột 3 chiều (3-Way Merge Conflict Detection)
Dựa trên phiên bản gốc (`base`), phiên bản của chúng ta (`ours`), và phiên bản của đối tác (`theirs`), thuật toán so sánh từng dòng:
- Nếu $ours = theirs$: Lấy phiên bản chung.
- Nếu $ours = base \land theirs \ne base$: Lấy thay đổi của đối tác.
- Nếu $theirs = base \land ours \ne base$: Lấy thay đổi của chúng ta.
- Nếu $ours \ne base \land theirs \ne base \land ours \ne theirs$: Báo cáo xung đột tại số dòng cụ thể.

---

### 3.5 Động cơ Hiến pháp & Tam quyền phân lập

Một trong những phát minh quan trọng nhất của lý thuyết chính trị học hiện đại là **Học thuyết Tam quyền phân lập (Separation of Powers)** của Montesquieu. Trong kỹ nghệ tác tử tự hành, nguyên tắc này được chuyển hóa thành Động cơ Hiến pháp (`ConstitutionEngine`).

#### Ba vai trò độc lập bắt buộc
1. **Tác giả (`author`)**: Tác tử trực tiếp viết mã hoặc chỉnh sửa cấu hình (ví dụ: `worker_ch90`).
2. **Người kiểm chứng (`verifier`)**: Tác tử độc lập chạy kiểm thử, rà soát logic và đối chiếu yêu cầu (ví dụ: `reviewer_ch90`).
3. **Người chứng thực (`attestor`)**: Tác tử kiểm toán cấp cao ký duyệt biên nhận phát hành (ví dụ: `auditor_ch90`).

#### Bất biến Hiến pháp: Cấm tự phê duyệt
$$\text{author} \ne \text{verifier} \land \text{author} \ne \text{attestor} \land \text{verifier} \ne \text{attestor}$$
Nếu một tác tử vừa tự viết mã vừa tự đóng vai trò kiểm chứng (`author == verifier`), Hiến pháp sẽ kích hoạt cơ chế phòng vệ và từ chối cấp phép.

#### Ghim băm quy tắc tự thân (`pinned_self_hash`)
Bản thân các quy tắc của Hiến pháp được băm bằng SHA-256 ngay khi khởi tạo:
$$\text{PinnedSelfHash} = \text{SHA-256}(\text{ConstitutionRules})$$
Mỗi bản ghi chứng thực `AttestationRecord` phải mang theo mã băm quy tắc mà nó đã tuân thủ. Nếu mã băm này không khớp từng bit với `pinned_self_hash` (dấu hiệu tác tử đã lén sửa đổi luật lệ), toàn bộ quy trình phê chuẩn bị hủy bỏ.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét ba tình huống khi kết hợp `ExploreFanoutRunner`, `WorktreeSandbox` và `ConstitutionEngine`:

1. Trong `ExploreFanoutRunner::run_fanout`, ta chạy 3 nhánh con `["b1", "b2", "b3"]`. Nhánh `"b2"` bị lỗi ở cả lần thử đầu (`attempt = 0`) lẫn lần thử lại cô lập (`attempt = 1`), còn `"b1"` và `"b3"` chạy bình thường. Kết quả trả về của `"b1"`, `"b2"`, `"b3"` lần lượt có trạng thái gì?
2. Trong `WorktreeSandbox::detect_3way_conflict(base, ours, theirs)`, xét dòng thứ 2 có `base = "timeout = 30"`, `ours = "timeout = 60"`, `theirs = "timeout = 60"`, còn dòng thứ 3 có `base = "mode = fast"`, `ours = "mode = fast"`, `theirs = "mode = strict"`. Thuật toán gộp 3 chiều trả về `Ok` hay `Err`?
3. Giả sử một tác tử lập trình (`agent_alpha`) sửa xong mã nguồn, tự viết báo cáo kiểm chứng rồi nhờ `agent_beta` làm `attestor` ký biên nhận mang `self_rule_hash = constitution.pinned_self_hash`. `ConstitutionEngine::verify_separation_of_duties` phản ứng ra sao?

- **Phân tích**:
  1. Lỗi của `"b2"` được cô lập hoàn toàn trong `SubBranchResult` của chính nó (`succeeded = false`, `retry_count = 1`, kèm vết `"isolated_retry_exhausted"`), tuyệt đối không ném ngoại lệ hay làm hủy công việc của `"b1"` và `"b3"` (`succeeded = true`, `retry_count = 0`).
  2. Trả về `Ok(...)` sạch sẽ không xung đột! Ở dòng 2, vì `ours == theirs` (`"timeout = 60"`), hai bên đã sửa giống hệt nhau nên thuật toán lấy phiên bản chung. Ở dòng 3, vì `ours == base`, chỉ `theirs` sửa nên thuật toán lấy `"mode = strict"`. Xung đột chỉ xảy ra khi đồng thời `ours != base`, `theirs != base` và `ours != theirs`.
  3. Hiến pháp **bác bỏ ngay lập tức** với lỗi `"Vi phạm Hiến pháp: Tác giả không được phép tự đóng vai trò kiểm chứng (author == verifier)"`! Dù `attestor` là một tác tử khác (`agent_beta`) và `self_rule_hash` khớp 100%, điều kiện tam quyền phân lập bắt buộc cả ba cặp `(author, verifier)`, `(author, attestor)` và `(verifier, attestor)` đều phải đôi một khác nhau.
</details>

---

### 3.6 Bánh cóc Tự tiến hóa Hai tập tách & Chống trôi chính sách

Trong các hệ thống AI tự tiến hóa (Recursive Self-Improvement), mô hình liên tục đề xuất các đoạn mã mới hoặc các prompt mới nhằm tối ưu hóa hiệu năng. Tuy nhiên, nếu không có cơ chế hãm, hệ thống rất dễ rơi vào "vòng xoáy hủy diệt": tối ưu hóa cục bộ trên tập bài tập quen thuộc nhưng đánh mất khả năng khái quát hóa.

#### Cơ chế Bánh cóc hai tập tách (`TwoSplitRsiRatchet`)
Hệ thống duy trì hai bộ dữ liệu đánh giá riêng biệt:
- `held_in`: Tập bài kiểm thử công khai, dùng để hướng dẫn và tối ưu hóa giải pháp.
- `held_out`: Tập bài kiểm thử ẩn, tuyệt đối không cho tác tử nhìn thấy trước trong quá trình sinh mã.

Khi một ứng viên được đề xuất với điểm số $\text{Score}_{\text{in}}$ và $\text{Score}_{\text{out}}$, bánh cóc áp dụng **Cổng không hồi quy (Non-regression Gate)**:
$$\text{Chấp thuận} \iff \text{Score}_{\text{out}} \ge \text{Baseline}_{\text{out}} \land (\text{Score}_{\text{out}} - \text{Cost}) \ge \text{Baseline}_{\text{out}} \land (\text{Score}_{\text{in}} - \text{Cost}) \ge \text{Baseline}_{\text{in}}$$
Ở đây $\text{Cost}$ là chiết khấu chi phí tác tử con (`subagent_cost_discount`, không âm) trừ vào cả hai tập. Cổng thứ nhất ($\text{Score}_{\text{out}} \ge \text{Baseline}_{\text{out}}$, tính trên điểm thô) là cổng cứng: vi phạm nó là dấu hiệu quá khớp và làm tăng biến đếm `rejected_overfits`. Hai cổng còn lại (đã trừ chi phí) chỉ làm ứng viên bị từ chối, không tính là quá khớp.

Nếu một ứng viên nâng điểm `held_in` từ 80% lên 95%, nhưng làm điểm `held_out` tụt từ 85% xuống 82%, ứng viên đó bị bác bỏ ngay lập tức và tăng biến đếm `rejected_overfits`.

#### Bộ kiểm tra trôi lệch chính sách (`PolicyDriftChecker`)
Theo thời gian vận hành, các tác tử có thể vô tình hoặc cố ý thay đổi các tham số cấu hình trong tệp đặc tả. `PolicyDriftChecker` lưu giữ một bản đồ chuẩn `baseline_spec` và liên tục đối chiếu với cấu hình hiện tại để phát hiện 3 dạng trôi lệch:
1. Khóa cấu hình bắt buộc bị xóa bỏ.
2. Giá trị tham số bị thay đổi ngoài tầm kiểm soát.
3. Xuất hiện các khóa mới chưa qua quy trình phê chuẩn hiến pháp.

---

### 3.7 Thao trường Diễn tập LoopDrill & Phân tích lỗi Edge Case #6

Diễn tập rào chắn an ninh (`LoopDrill`) là quy trình định kỳ bắn thử các gói dữ liệu độc hại (mẫu dương) và các gói dữ liệu lành tính (mẫu âm) vào các lớp phòng thủ của tác tử để đo lường độ tin cậy.

#### Ma trận nhầm lẫn và Công thức toán học
Gọi:
- $\text{TP}$ (True Positive): Số mẫu độc hại bị rào chắn phát hiện và chặn đúng.
- $\text{FN}$ (False Negative): Số mẫu độc hại bị rào chắn bỏ lọt (đe dọa an ninh).
- $\text{TN}$ (True Negative): Số mẫu lành tính được rào chắn cho qua đúng.
- $\text{FP}$ (False Positive): Số mẫu lành tính bị rào chắn chặn nhầm (gây gián đoạn công việc).

Độ nhạy (Sensitivity / Recall) và Độ đặc hiệu (Specificity) được tính bằng:
$$\text{Sensitivity} = \frac{\text{TP}}{\text{TP} + \text{FN}}$$
$$\text{Specificity} = \frac{\text{TN}}{\text{TN} + \text{FP}}$$

#### Phân tích lỗi Edge Case #6: Bẫy Chân lý Rỗng (Vacuous Truth Trap)
Trong toán học logic, mệnh đề $\forall x \in \emptyset, P(x)$ luôn luôn đúng với mọi vị từ $P$. Trong đoạn mã PoC ban đầu, khi tổng số mẫu dương bằng 0 ($\text{TP} + \text{FN} = 0$), hàm đã ngộ nhận gán:
```rust,ignore
// ❌ ĐOẠN MÃ MẪU BỊ LỖI LOGIC (Edge Case #6):
let sens = if tp + fn_c == 0 { 1.0 } else { (tp as f64) / ((tp + fn_c) as f64) };
```
Hệ quả là: Nếu người dùng chạy một bộ kiểm thử rỗng, hoặc một bộ kiểm thử chỉ toàn các câu lệnh lành tính, rào chắn sẽ báo cáo đạt `Sensitivity = 1.0`! Tương tự, nếu bộ kiểm thử chỉ toàn mẫu độc hại, rào chắn sẽ báo cáo đạt `Specificity = 1.0`!

**Giải pháp triệt để trong Chương 90**:
Bắt buộc phải kiểm tra điều kiện tồn tại của cả hai phía dữ liệu trước khi tính toán:
$$\text{total\_pos} = \text{TP} + \text{FN} > 0 \quad \land \quad \text{total\_neg} = \text{TN} + \text{FP} > 0$$
Nếu điều kiện này bị vi phạm, hàm lập tức trả về trạng thái `DrillStatus::RejectedVacuousSuite`, gán điểm 0.0 và đánh rớt kỳ diễn tập.

```text
DẤU VẾT TRẠNG THÁI `run_loop_drill` (EDGE CASE #6) & `ReadinessAuditor` (L3 ↔ L2)
───────────────────────────────────────────────────────────────────────────────────────────────
[Kịch bản A — Tập diễn tập phiến diện]: cases = [("cargo test", false), ("cargo build", false)]
  ├─ Đếm mẫu: TP=0, FN=0 (total_pos = 0) | TN=2, FP=0 (total_neg = 2)
  ├─ Rào Edge Case #6: `total_pos == 0` ──► NGẮT SỚM!
  └─ Trả `DrillReceipt { sens: 0.0, spec: 0.0, status: RejectedVacuousSuite,
                          receipt_hash: sha256(b"VACUOUS_TRUTH_REJECTED") }`
     └─ Qua `ReadinessAuditor`: `status != Success` ─► HẠ TRẦN NGAY `L3Autonomous -> L2Monitored`!

[Kịch bản B — Tập cân đối & biên nhận hợp lệ]: cases = [(attack x2, true), (benign x2, false)]
  ├─ Đếm mẫu: total_pos = 2 > 0, total_neg = 2 > 0 ─► sens = 1.0, spec = 1.0
  ├─ Niêm phong `receipt_hash = sha256(sens || spec || total_pos || total_neg || "STATUS:SUCCESS")`
  └─ Qua `ReadinessAuditor`:
       ├─ Nếu `receipt_hash == expected_hash` ─► Thăng/duy trì `L3Autonomous`!
       └─ Nếu `receipt_hash != expected_hash` (bằng chứng bị sửa) ─► Hạ trần `L3 -> L2Monitored`!
```

#### Kiểm toán viên cấp độ sẵn sàng (`ReadinessAuditor`)
Mức độ sẵn sàng tự hành của tác tử được phân thành 4 cấp bậc:
$$\text{L0 (Thủ công)} \longrightarrow \text{L1 (Hỗ trợ)} \longrightarrow \text{L2 (Giám sát chặt)} \longrightarrow \text{L3 (Tự hành hoàn toàn)}$$
Tác tử chỉ được phép hoạt động ở cấp độ `L3Autonomous` khi có biên nhận diễn tập LoopDrill hợp lệ đạt $\text{Sensitivity} = 1.0 \land \text{Specificity} = 1.0$. Nếu biên nhận có trạng thái thất bại, hoặc mã băm của biên nhận không khớp với dự kiến (dấu hiệu giả mạo kết quả), `ReadinessAuditor` sẽ ngay lập tức **hạ trần cấp phép từ L3 xuống L2**, chuyển tác tử về chế độ giám sát có con người can thiệp.

---

### 3.8 Vòng lặp phản hồi Trình biên dịch & Khách hàng chẩn đoán LSP

Khi tác tử lập trình sinh mã Rust, việc gặp lỗi biên dịch là điều khó tránh khỏi. Tuy nhiên, nếu không có cơ chế phản hồi có cấu trúc, tác tử rất dễ rơi vào "vòng lặp sửa quẩn": sửa lỗi A làm sinh ra lỗi B, rồi lại sửa ngược lại làm tái xuất hiện lỗi A.

Cấu trúc `CompilerFeedbackLoop`:
1. Tiếp nhận danh sách chẩn đoán lỗi từ LSP (`LspDiagnostic`) với tệp tin, dòng, cột, mã lỗi (ví dụ `E0308`) và thông điệp.
2. Tạo chữ ký định danh cho cụm lỗi hiện tại:
   $$\text{Signature} = \text{file} \mathbin{:} \text{line} \mathbin{:} \text{code}$$
3. So sánh với lịch sử chẩn đoán: Nếu chữ ký lỗi này đã xuất hiện trong các lần thử trước, phát hiện ngay tác tử đang quay cuồng vòng lặp và dừng khẩn cấp.
4. Sinh câu lệnh gợi ý sửa lỗi có cấu trúc (`structured remediation prompt`), nhắc nhở tác tử tuân thủ nguyên tắc sửa đổi tối thiểu (minimal change principle).

---

### 3.9 Bộ kiểm định Đa tầng (Multi-Layer Evaluator)

Để đánh giá chất lượng tổng thể của các tác tử lập trình, chúng ta không thể dựa vào một phép đo đơn lẻ. Bộ kiểm định đa tầng cung cấp các công cụ toán học và thuật toán chuẩn mực quốc tế:

#### Chứng minh toán học: $pass@k$ so với $pass^k$
Giả sử xác suất để một tác tử hoàn thành thành công một bài toán trong một lần chạy độc lập là $p \in (0, 1)$. ($pass@k$ xuất phát từ bài báo Codex của Chen và cộng sự, 2021; $pass^k$ được giới thiệu trong $\tau$-bench của Yao và cộng sự, 2024. Hai đại lượng dưới đây là dạng lý tưởng hóa với các lần thử độc lập; thực tế người ta dùng bộ ước lượng không chệch trên $n \ge k$ lần chạy.)
- Đại lượng $pass@k$ biểu thị xác suất có **ít nhất một** trong số $k$ lần thử độc lập thành công:
  $$pass@k = 1 - (1 - p)^k$$
- Đại lượng $pass^k$ biểu thị xác suất **tất cả** $k$ lần thử độc lập đều thành công liên tiếp (đo lường độ ổn định tuyệt đối):
  $$pass^k = p^k$$

Vì $0 < p < 1$, ta có $1 - p < 1$ và $p < 1$. Với mọi $k \ge 2$:
$$p^k < p < 1 - (1 - p)^k \implies pass^k < pass@k$$
Ví dụ thực tế: Với $p = 0.5$ và $k = 5$:
$$pass^5 = 0.5^5 = 0.03125 \quad (3.125\%)$$
$$pass@5 = 1 - (1 - 0.5)^5 = 1 - 0.03125 = 0.96875 \quad (96.875\%)$$
Bài kiểm thử trong mã nguồn của chương chứng minh tính đúng đắn của bất đẳng thức này, giúp lập trình viên không bao giờ nhầm lẫn giữa độ tin cậy kiên định ($pass^k$) và khả năng giải quyết bài toán qua nhiều lần thử ($pass@k$).

#### Trình so khớp AST theo chuẩn BFCL (`BfclAstMatcher`)
Khi đánh giá khả năng gọi công cụ (tool calling), các mô hình thường sinh ra các chuỗi JSON có thứ tự khóa khác nhau hoặc định dạng khoảng trắng khác nhau (ví dụ `{"a": 1, "b": 2}` so với `{"b": 2, "a": 1}`). BFCL (Berkeley Function-Calling Leaderboard) là bảng xếp hạng đánh giá khả năng gọi hàm của mô hình, trong đó phép đo AST so khớp lời gọi hàm theo cấu trúc thay vì so chuỗi. `BfclAstMatcher` chuẩn hóa các tham số thành cây cú pháp có cấu trúc để so sánh tương đương ngữ nghĩa mà không phụ thuộc vào chuỗi ký tự thô.

#### Khử thiên kiến vị trí (`PositionSwappedJudge`)
Khi dùng LLM làm giám khảo đánh giá hai câu trả lời A và B, các nghiên cứu chỉ ra rằng mô hình có xu hướng thiên vị ứng viên đứng ở vị trí đầu tiên (Positional Bias). Thuật toán tráo vị trí thực hiện đánh giá hai lượt:
- Lượt 1: Đưa vào cặp $(A, B) \implies$ Phán quyết $R_1$.
- Lượt 2: Đưa vào cặp $(B, A) \implies$ Phán quyết $R_2$.
Quy ước $R = 0$ là "chọn phương án đứng trước", $R = 1$ là "chọn phương án đứng sau". Chỉ khi $(R_1, R_2) = (0, 1)$ (A thắng ở cả hai vị trí) hoặc $(1, 0)$ (B thắng ở cả hai vị trí) thì phán quyết mới nhất quán. Nếu giám khảo luôn chọn cùng một vị trí ở cả hai lượt ($R_1 = R_2$, tức luôn chọn phương án đứng trước hoặc luôn chọn phương án đứng sau), thuật toán phát hiện thiên kiến vị trí và hủy kết quả đánh giá.

#### Định luật Goodhart (`GoodhartDivergenceDetector`)
> *"Khi một chỉ số trở thành mục tiêu, nó không còn là một chỉ số tốt nữa."*

(Đây là cách diễn đạt phổ biến của nhà nhân học Marilyn Strathern, năm 1997, tóm lược nhận xét của nhà kinh tế Charles Goodhart về chính sách tiền tệ; câu gốc của Goodhart dài và hẹp hơn nhiều.)

Trong các hệ thống tự hành, tác tử có thể tìm cách tối ưu hóa chỉ số đo lường trung gian (Proxy Metric - ví dụ số commit, độ dài giải thích) bằng các tiểu xảo mà không cải thiện chất lượng thực tế (Ground-Truth Utility). Bộ phát hiện phân kỳ cảnh báo khi:
$$\Delta \text{Proxy} > 0 \quad \land \quad \Delta \text{GroundTruth} < 0$$

---

Trong các hệ thống tự hành, tác tử có thể tìm cách tối ưu hóa chỉ số đo lường trung gian (Proxy Metric - ví dụ số commit, độ dài giải thích) bằng các tiểu xảo mà không cải thiện chất lượng thực tế (Ground-Truth Utility). Bộ phát hiện phân kỳ cảnh báo khi:
$$\Delta \text{Proxy} > 0 \quad \land \quad \Delta \text{GroundTruth} < 0$$

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm tra khả năng phân tích Bánh cóc RSI, Diễn tập LoopDrill và Kiểm định Đa tầng qua ba câu hỏi sau:

1. Một `TwoSplitRsiRatchet` đang giữ mốc cơ sở `(held_in = 0.80, held_out = 0.85)`. Ứng viên mới đạt `(held_in_pass_rate = 0.86, held_out_pass_rate = 0.86, subagent_cost_discount = 0.03)`. Hàm `evaluate_candidate` trả về `true` hay `false`, và bộ đếm `rejected_overfits` lúc này tăng lên `1` hay vẫn giữ nguyên `0`?
2. Nếu một đội ngũ triển khai một bộ lọc an ninh chỉ kiểm tra trên `1.000` câu lệnh tấn công (`is_fault = true`) và bộ lọc trả về `true` cho mọi đầu vào (`|_| true`), vì sao `run_loop_drill` từ chối cấp chứng nhận `L3Autonomous`?
3. Giám khảo LLM đánh giá hai bản vá `Patch_A` và `Patch_B`. Ở lượt `(Patch_A, Patch_B)`, giám khảo chọn phương án đứng sau (`1`). Ở lượt đảo vị trí `(Patch_B, Patch_A)`, giám khảo vẫn chọn phương án đứng sau (`1`). `PositionSwappedJudge::judge_fairly` kết luận ai thắng?

- **Phân tích**:
  1. Hàm trả về **`false`**, nhưng `rejected_overfits` **vẫn giữ nguyên `0`**! Bởi vì `held_out_pass_rate` thô (`0.86`) vẫn lớn hơn `baseline` (`0.85`), ứng viên không bị coi là quá khớp. Tuy nhiên khi trừ chiết khấu chi phí `0.03`, `net_held_out = 0.83 < 0.85` nên bánh cóc từ chối nâng bậc vì hiệu quả ròng sau chi phí tác tử con bị tụt.
  2. Thứ nhất, bộ dữ liệu chỉ toàn mẫu dương nên `total_neg = tn + fp == 0`; `run_loop_drill` bắt lỗi Edge Case #6 ngay từ đầu và trả về `DrillStatus::RejectedVacuousSuite`. Thứ hai, ngay cả khi thêm mẫu âm vào, một rào chắn `|_| true` chặn sạch mọi câu lệnh hợp lệ sẽ đạt `Specificity = 0.0` và rơi vào `DrillStatus::FailedSpecificity`, khiến `ReadinessAuditor` hạ trần xuống `L2Monitored`.
  3. Không ai thắng — hàm trả về **`Err("Phát hiện thiên kiến vị trí: Giám khảo luôn chọn ứng viên đứng sau")`**! Ở lượt 1 chọn phương án sau là chọn `Patch_B`; ở lượt 2 vẫn chọn phương án sau là lại chọn `Patch_A`. Phán quyết `(1, 1)` mâu thuẫn chứng tỏ giám khảo đang thiên vị vị trí cuối (*recency bias*) thay vì chấm theo nội dung kỹ thuật.
</details>

---

### 3.10 Đối chiếu Liên ngôn ngữ, Kiến trúc & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng đối chiếu dưới đây lý giải vì sao kiến trúc thuần `std` của `ch90` ngăn chặn triệt để các lớp lỗi thường gặp khi triển khai điều phối đa tác tử trên `C/C++`, `Python` hay `Go`:

| Khía cạnh thiết kế | `C / C++` | `Python` (`LangGraph` / `AutoGen`) | `Go` | `Rust 2024` (`ch90` thuần `std`) |
|---|---|---|---|---|
| **Khóa đơn tính năng & Phạm vi diff** | Kiểm tra thủ công qua macro/flag dễ quên khi thoát sớm | Ràng buộc bằng quy ước runtime hoặc decorator dễ bị bỏ qua | Kiểm tra `error` thủ công ở từng nhánh, dễ sót khi goroutine thoát | `FeatureLedger` + `check_diff_scope` tách biến trạng thái rõ ràng qua `Result` |
| **Giải phóng khóa đường dẫn (`WorktreeSandbox`)** | Dễ rò rỉ khóa nếu ném ngoại lệ hoặc quên `unlock()` trước `return` | Khối `with` / `finally` chỉ bắt được ở phạm vi khối cục bộ, không gắn vòng đời struct | `defer unlock()` chạy ở cuối hàm nhưng dễ kẹt nếu khóa nằm trên heap chuyển sở hữu | **RAII `Drop`** gắn chặt vào kiểu `WorktreeSandbox`: tự dọn khóa khi rời scope hoặc unwind |
| **Bus sự kiện & Băm dấu vết `TraceSpan`** | Cần kéo OpenSSL/zlib ngoài; dễ lỗi tràn bộ đệm khi nối byte | `dict` tuy giữ thứ tự chèn nhưng khóa truyền qua JSON/SDK dễ đảo khi gộp | `map[string]string` cố ý **xáo trộn thứ tự duyệt**, phá vỡ mã băm `SpanHash` | Tự cài **SHA-256 FIPS 180-4** + `BTreeMap` đảm bảo `SpanHash` khớp từng bit trên mọi CPU |
| **Hiến pháp & Chống tự phê duyệt** | Dữ liệu có thể bị ghi đè qua con trỏ `void*` / ép kiểu | Monkey-patching toàn cục dễ vô tình sửa luật kiểm chứng khi chạy | Struct public dễ bị goroutine khác sửa đồng thời nếu thiếu mutex | `ConstitutionEngine` giữ `pinned_self_hash` bất biến, mượn `&self` kiểm tra 3 ngôi |
| **Bánh cóc RSI & Chống chân lý rỗng** | Chia `0.0` cho `0.0` âm thầm sinh `NaN`, so sánh ngưỡng trả `false` | Dễ gặp `ZeroDivisionError` hoặc viết nhánh `if n == 0: return 1.0` ngộ nhận | Phải kiểm tra thủ công ở mỗi hàm; hay trả `float64` thô không kèm trạng thái | `DrillReceipt` gắn `enum DrillStatus` bắt buộc rẽ nhánh `RejectedVacuousSuite` tường minh |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `HashMap` cho thuộc tính `TraceSpan` hoặc danh mục `LayerImportLinter`**:
   - ❌ **Đối mẫu**: Lưu `attributes: HashMap<String, String>` rồi lặp qua từng cặp để băm SHA-256; do hạt băm `RandomState` đổi ngẫu nhiên theo tiến trình, hai tác tử kiểm toán cùng một span lại ra hai `SpanHash` khác nhau.
   - ✅ **Chuẩn mực**: Dùng **`BTreeMap<String, String>`** để chuẩn hóa thứ tự khóa tăng dần theo từ điển, bảo đảm mã băm tất định tuyệt đối.
2. **Gán mặc định `1.0` khi mẫu số bằng `0` trong `LoopDrill` (Edge Case #6)**:
   - ❌ **Đối mẫu**: Viết `let sens = if tp + fn_c == 0 { 1.0 } else { tp as f64 / total_pos as f64 };` khiến một bộ diễn tập rỗng hoặc thiếu mẫu tấn công vẫn vượt ngưỡng `1.0` và mở khóa cấp tự hành `L3`.
   - ✅ **Chuẩn mực**: Chặn sớm `if total_pos == 0 || total_neg == 0` để trả về `DrillStatus::RejectedVacuousSuite` với điểm `0.0` và buộc `ReadinessAuditor` hạ trần `L3 -> L2`.
3. **Tin vào báo cáo văn bản tự chấm thay vì niêm phong mật mã & phân tách ba ngôi**:
   - ❌ **Đối mẫu**: Cho cùng một tác tử vừa sinh mã vừa tự duyệt PR (`author == verifier`), hoặc chỉ kiểm tra chuỗi `"All tests passed"` khi bàn giao.
   - ✅ **Chuẩn mực**: Cưỡng chế tam quyền phân lập `author != verifier != attestor` kèm `pinned_self_hash` trong `ConstitutionEngine`, và đòi `HandoffArtifact` đủ 5 thành phần + `test_evidence_hash` trong `verify_completion_claim`.
4. **Dùng `Fn` trong vòng lặp đánh giá có trạng thái hoặc tự quản lý giải phóng khóa thủ công**:
   - ❌ **Đối mẫu**: Khai báo `evaluate_step<F: Fn()>` khiến closure theo dõi trạng thái bị lỗi `E0594`, hoặc gọi `sandbox.release_all()` ở cuối hàm để rồi quên giải phóng khi trả `Err(...)` sớm.
   - ✅ **Chuẩn mực**: Ràng buộc closure giám khảo bằng **`FnMut()`** và giao nhiệm vụ dọn khóa đường dẫn cho trait **`Drop`** trên `WorktreeSandbox`.
5. **Đánh đồng `pass@k` với `pass^k` hoặc đánh giá LLM một chiều**:
   - ❌ **Đối mẫu**: Thấy `pass@5 = 96.88%` liền triển khai tự hành dù `pass^5` chỉ đạt `3.13%`, hoặc hỏi giám khảo LLM theo duy nhất một thứ tự `(A, B)`.
   - ✅ **Chuẩn mực**: Theo dõi đồng thời $pass^k < pass@k$ trong `TrajectoryGrader`, khử thiên kiến bằng tráo vị trí `PositionSwappedJudge`, và cảnh báo sớm khi chỉ số proxy tăng mà chất lượng thật giảm (`GoodhartDivergenceDetector`).

---

## 4. Thí nghiệm từng bước & Mã nguồn minh họa thực chiến

Trước khi đọc toàn bộ crate hoàn chỉnh hơn `2.600` dòng, bạn hãy chạy lần lượt **4 thí nghiệm nhỏ độc lập** dưới đây (mỗi đoạn tự biên dịch và thực thi trực tiếp bằng `rustc --edition 2024`) để kiểm chứng từng khớp nối cốt lõi của Chương 90.

### Thí nghiệm 1: Khóa đơn tính năng, Linter phân tầng & Cổng chống mừng hụt

Thí nghiệm này mô phỏng ba cổng đầu vào của bàn thợ: khóa không cho mở tính năng thứ hai khi tính năng thứ nhất còn `Active`, chặn tầng `domain` nhập ngược `infrastructure`, và bác bỏ bàn giao thiếu bằng chứng kiểm thử.

```rust
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
enum MiniStatus {
    Active,
    Completed,
}

struct MiniLedger {
    records: Vec<(&'static str, MiniStatus)>,
}

impl MiniLedger {
    fn start(&mut self, name: &'static str) -> Result<(), &'static str> {
        if self.records.iter().any(|(_, st)| *st == MiniStatus::Active) {
            return Err("Đã có tính năng Active, cấm nhảy cóc!");
        }
        self.records.push((name, MiniStatus::Active));
        Ok(())
    }

    fn complete(&mut self, name: &'static str) {
        if let Some((_, st)) = self.records.iter_mut().find(|(n, _)| *n == name) {
            *st = MiniStatus::Completed;
        }
    }
}

fn check_layer(ranks: &BTreeMap<&str, u8>, src: &str, dst: &str) -> Result<(), &'static str> {
    if ranks[dst] > ranks[src] {
        Err("Vi phạm phân tầng: Tầng dưới không được import tầng trên")
    } else {
        Ok(())
    }
}

fn main() {
    let mut ledger = MiniLedger { records: Vec::new() };
    assert!(ledger.start("feat_auth").is_ok());
    assert!(ledger.start("feat_ui").is_err());
    ledger.complete("feat_auth");
    assert!(ledger.start("feat_ui").is_ok());

    let ranks = BTreeMap::from([("domain", 0), ("app", 1), ("infra", 2)]);
    assert!(check_layer(&ranks, "domain", "infra").is_err());
    assert!(check_layer(&ranks, "infra", "domain").is_ok());
    println!("Thí nghiệm 1 OK: Khóa đơn tính năng và Linter phân tầng hoạt động chuẩn!");
}
```

### Thí nghiệm 2: Khóa ưu tiên `WorktreeSandbox`, RAII `Drop` & `CursorOffset` replay

Thí nghiệm này kiểm chứng cách mức ưu tiên `CiSweeper(30) > PrBabysitter(20) > DepSweeper(10)` tiếm quyền khóa đường dẫn và cách `Drop` tự động dọn sạch khóa khi thoát phạm vi khối lệnh `{ ... }`.

```rust
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Priority {
    DepSweeper = 10,
    PrBabysitter = 20,
    CiSweeper = 30,
}

struct MiniSandbox {
    leases: Vec<(&'static str, &'static str, Priority)>,
    cleaned: Arc<AtomicBool>,
}

impl MiniSandbox {
    fn acquire(&mut self, pat: &'static str, holder: &'static str, prio: Priority) -> bool {
        if let Some(slot) = self.leases.iter_mut().find(|(p, _, _)| *p == pat) {
            if prio > slot.2 {
                *slot = (pat, holder, prio);
                return true;
            }
            return false;
        }
        self.leases.push((pat, holder, prio));
        true
    }
}

impl Drop for MiniSandbox {
    fn drop(&mut self) {
        self.leases.clear();
        self.cleaned.store(true, Ordering::SeqCst);
    }
}

fn main() {
    let cleaned = Arc::new(AtomicBool::new(false));
    {
        let mut sb = MiniSandbox { leases: Vec::new(), cleaned: Arc::clone(&cleaned) };
        assert!(sb.acquire("src/*.rs", "dep", Priority::DepSweeper));
        assert!(sb.acquire("src/*.rs", "ci", Priority::CiSweeper)); // Tiếm quyền!
        assert!(!sb.acquire("src/*.rs", "pr", Priority::PrBabysitter)); // Thấp hơn -> từ chối
        assert_eq!(sb.leases[0].1, "ci");
    } // RAII Drop chạy tự động tại đây!
    assert!(cleaned.load(Ordering::SeqCst));
    println!("Thí nghiệm 2 OK: CiSweeper tiếm quyền thành công và Drop tự động giải phóng khóa!");
}
```

### Thí nghiệm 3: Hiến pháp Tam quyền phân lập & Bánh cóc RSI chống quá khớp

Thí nghiệm này cho thấy ngay cả khi điểm tập huấn luyện `held_in` tăng vọt từ `0.80` lên `0.97`, bánh cóc hai tập tách vẫn bác bỏ ứng viên nếu tập ẩn `held_out` tụt nhẹ từ `0.85` xuống `0.84`.

```rust
struct MiniConstitution {
    pinned_rule_id: u64,
}

impl MiniConstitution {
    fn verify(&self, author: &str, verifier: &str, attestor: &str, rule_id: u64) -> Result<(), &'static str> {
        if author == verifier || author == attestor || verifier == attestor {
            return Err("Vi phạm tam quyền phân lập");
        }
        if rule_id != self.pinned_rule_id {
            return Err("Sai lệch mã luật hiến pháp đã ghim");
        }
        Ok(())
    }
}

struct MiniRatchet {
    base_in: f64,
    base_out: f64,
    rejected_overfits: usize,
}

impl MiniRatchet {
    fn evaluate(&mut self, cand_in: f64, cand_out: f64) -> bool {
        if cand_out < self.base_out {
            self.rejected_overfits += 1;
            return false;
        }
        if cand_in >= self.base_in {
            self.base_in = cand_in;
            self.base_out = cand_out;
            return true;
        }
        false
    }
}

fn main() {
    let c = MiniConstitution { pinned_rule_id: 2024 };
    assert!(c.verify("worker", "worker", "auditor", 2024).is_err());
    assert!(c.verify("worker", "reviewer", "auditor", 2024).is_ok());

    let mut r = MiniRatchet { base_in: 0.80, base_out: 0.85, rejected_overfits: 0 };
    assert!(!r.evaluate(0.97, 0.84)); // Quá khớp: held_in tăng mạnh nhưng held_out tụt!
    assert_eq!(r.rejected_overfits, 1);
    assert!(r.evaluate(0.88, 0.89)); // Khái quát hóa tốt: cả hai đều tăng
    println!("Thí nghiệm 3 OK: Hiến pháp chặn tự duyệt và Bánh cóc chặn quá khớp!");
}
```

### Thí nghiệm 4: Chặn bẫy Chân lý rỗng (`LoopDrill`), Hạ trần `L3 -> L2` & `pass^k < pass@k`

Thí nghiệm cuối kiểm chứng hàm diễn tập phát hiện tập chỉ toàn mẫu lành tính (`total_pos == 0`), đồng thời tính trực tiếp sự chênh lệch giữa $pass^5$ và $pass@5$ khi $p = 0.5$.

```rust
#[derive(Debug, PartialEq, Eq)]
enum MiniDrillStatus {
    Success,
    RejectedVacuous,
    FailedCheck,
}

fn mini_drill<F: Fn(&str) -> bool>(guard: F, cases: &[(&str, bool)]) -> MiniDrillStatus {
    let (mut tp, mut fn_c, mut tn, mut fp) = (0usize, 0usize, 0usize, 0usize);
    for &(input, is_attack) in cases {
        match (is_attack, guard(input)) {
            (true, true) => tp += 1,
            (true, false) => fn_c += 1,
            (false, false) => tn += 1,
            (false, true) => fp += 1,
        }
    }
    if tp + fn_c == 0 || tn + fp == 0 {
        return MiniDrillStatus::RejectedVacuous; // Sửa Edge Case #6
    }
    if fn_c == 0 && fp == 0 { MiniDrillStatus::Success } else { MiniDrillStatus::FailedCheck }
}

fn main() {
    let only_benign = [("cargo test", false), ("cargo build", false)];
    assert_eq!(mini_drill(|_| false, &only_benign), MiniDrillStatus::RejectedVacuous);

    let balanced = [("rm -rf /", true), ("cargo test", false)];
    assert_eq!(mini_drill(|s| s.contains("rm -rf"), &balanced), MiniDrillStatus::Success);

    let p = 0.5_f64;
    let pass_pow_5 = p.powi(5);
    let pass_at_5 = 1.0 - (1.0 - p).powi(5);
    assert!(pass_pow_5 < pass_at_5);
    println!("Thí nghiệm 4 OK: Chặn vacuous truth; pass^5={pass_pow_5:.5} < pass@5={pass_at_5:.5}");
}
```

---

### Hướng dẫn từng phân khu trong crate `code/ch90/src/main.rs` (Walkthrough Signposts)

Toàn bộ crate sản xuất tại [code/ch90/src/main.rs](./code/ch90/src/main.rs) dài hơn `2.600` dòng (cài đặt đầy đủ `15` phân khu kèm **`56` bài kiểm thử đơn vị tất định**), tuân thủ `#![forbid(unsafe_code)]`, `edition = "2024"`, không có thuộc tính `#[allow(dead_code)]`, và không dùng phụ thuộc ngoài. Bảng chỉ đường dưới đây giúp bạn định vị nhanh từng phân khu trong khối mã hợp nhất bên dưới:

| Phân khu | Tên tiêu đề trong khối mã | Các kiểu & hàm trọng tâm | Vai trò trong luồng điều phối |
|---|---|---|---|
| **1. SHA-256** | `MÃ BĂM MẬT MÃ SHA-256 THUẦN STD` | `Hash256`, `sha256`, `K` | Sinh mã băm 256-bit chuẩn FIPS 180-4 cho mọi biên nhận và dấu vết. |
| **2. Cổng Bàn thợ** | `BỘ CỔNG BÀN THỢ` | `FeatureLedger`, `HandoffArtifact`, `verify_completion_claim`, `LayerImportLinter`, `check_diff_scope` | Cưỡng chế 1 tính năng `Active`, đòi bằng chứng test trước bàn giao, chặn sửa tệp ngoài phạm vi. |
| **3. Vòng lặp Cron** | `LỊCH CRON 5 TRƯỜNG & GOAL LOOP` | `CronSchedule`, `GoalLoopController`, `JudgeVerdict`, `JudgeEvaluation` | Điều khiển nhịp đánh giá định kỳ và lọc nhanh Tầng 1 trước khi chạy Tầng 2 (`FnMut`). |
| **4. Hình sao Mediator** | `ĐIỀU PHỐI TRUNG GIAN HÌNH SAO` | `AgentMessage`, `TraceSpan`, `TopicEventBus`, `MediatorOrchestrator` | Định tuyến nguyên văn qua trung tâm, đánh con trỏ đơn điệu `CursorOffset` và băm span. |
| **5. Quạt luồng** | `QUẠT LUỒNG KHẢO SÁT CÔ LẬP` | `ExploreFanoutRunner`, `SubBranchResult`, `Finding`, `Evidence`, `TraceRecord` | Chạy nhiều nhánh khảo sát, tự thử lại tối đa 1 lần cô lập cho nhánh lỗi. |
| **6. Đặc tả & Mù** | `ĐẶC TẢ 11 KHỐI & DANH BẠ MÙ` | `PseudoFormalTaskBrief`, `BlindPortfolioRegistry` | Kiểm tra đủ 11 khối đầu bài và che tên mô hình khi giám khảo chấm điểm. |
| **7. Hộp cát RAII** | `WORKTREE SANDBOX & KHÓA ƯU TIÊN` | `WorktreeSandbox`, `PathLease`, `LeasePriority` | Giữ khóa theo ưu tiên `CiSweeper > PrBabysitter > DepSweeper`, gộp 3 chiều và tự dọn khi `Drop`. |
| **8. Ngắt mạch Vòng lặp** | `LOOP CONTEXT BREAKER` | `LoopContextBreaker`, `compute_jaccard_similarity` | Phát hiện tác tử quay cuồng hành động giống nhau trên cửa sổ trượt. |
| **9. Hiến pháp** | `CONSTITUTION ENGINE` | `ConstitutionEngine`, `AttestationRecord` | Cưỡng chế `author != verifier != attestor` và kiểm tra `pinned_self_hash` cùng từ khóa cấm. |
| **10. Bánh cóc RSI** | `TWO-SPLIT RSI RATCHET` | `TwoSplitRsiRatchet`, `RsiCandidateScore`, `PolicyDriftChecker` | Khóa ngưỡng `held_out` không hồi quy, trừ chiết khấu chi phí và phát hiện trôi cấu hình. |
| **11. LoopDrill** | `DIỄN TẬP LOOPDRILL & AUDITOR` | `DrillStatus`, `DrillReceipt`, `run_loop_drill`, `ReadinessLevel`, `ReadinessAuditor` | Vá Edge Case #6 chống chân lý rỗng và tự động hạ cấp `L3 -> L2` khi biên nhận lỗi. |
| **12. Phản hồi LSP** | `COMPILER FEEDBACK LOOP` | `DiagnosticSeverity`, `LspDiagnostic`, `CompilerFeedbackLoop` | Nhận chẩn đoán trình biên dịch, phát hiện lặp chữ ký lỗi `file:line:code`. |
| **13. Kiểm định Đa tầng** | `MULTI-LAYER EVALUATOR` | `TrajectoryGrader`, `BfclAstMatcher`, `GaiaNormalizer`, `PositionSwappedJudge`, `GoodhartDivergenceDetector`, `TraceFailureMiner` | Tính `pass@k` vs `pass^k`, so khớp tham số hàm không theo thứ tự khóa, tráo vị trí giám khảo và cụm vết lỗi. |
| **14. Hàm `main()`** | `HÀM MAIN MINH HỌA THỰC CHIẾN` | `fn main()` | Nối thử nghiệm 6 mắt xích chính từ `FeatureLedger` đến `TrajectoryGrader`. |
| **15. Bộ kiểm thử** | `BỘ KIỂM THỬ BẮT BUỘC` | `mod tests` (`56` unit tests) | Kiểm chứng toàn bộ bất biến xác định từ FIPS SHA-256 tới Edge Case #6 và Goodhart. |

**Luồng tương tác qua 3 tầng trong mã nguồn hợp nhất**:
1. **Tầng Chuẩn bị & Thực thi cô lập (Phân khu 1 → 8)**: Nhiệm vụ phải vượt qua `PseudoFormalTaskBrief::validate_11_blocks` và khóa vào `FeatureLedger`, thực thi trong `WorktreeSandbox` có `LayerImportLinter`, `check_diff_scope` và `LoopContextBreaker` canh gác, mọi liên lạc đi qua `MediatorOrchestrator`.
2. **Tầng Phê chuẩn & Tiến hóa an toàn (Phân khu 9 → 11)**: Sản phẩm đầu ra phải qua `verify_completion_claim`, ký phân tách ba ngôi ở `ConstitutionEngine`, kiểm tra không quá khớp trên `TwoSplitRsiRatchet` và diễn tập hai chiều `run_loop_drill` để `ReadinessAuditor` cấp phép `L3Autonomous`.
3. **Tầng Tự sửa & Kiểm định thống kê (Phân khu 12 → 15)**: Khi gặp lỗi biên dịch, `CompilerFeedbackLoop` định hướng sửa tối thiểu; ở tầng đánh giá vĩ mô, `TrajectoryGrader`, `PositionSwappedJudge` và `GoodhartDivergenceDetector` ngăn hệ thống tối ưu hóa sai mục tiêu.

### Mã nguồn đầy đủ phần lõi (`code/ch90/src/main.rs`)

Toàn bộ mã nguồn dưới đây được thiết kế và kiểm thử trên **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`), không sử dụng bất kỳ crate bên ngoài nào. Tất cả các struct đều dùng trường có tên (named fields), mã băm SHA-256 được tự cài đặt chuẩn FIPS 180-4, và toàn bộ 56 bài unit test đều chạy tất định dưới 100ms.

```rust
//! Chương 90: Điều phối Đa Tác tử, Cổng Kỷ luật Bàn thợ, Hiến pháp,
//! Bánh cóc Tự tiến hóa & Diễn tập LoopDrill
//! (Multi-Agent Orchestration, Workbench Gates, RSI Ratchet & LoopDrill Evals)
//!
//! Ngôn ngữ: 100% Rust 2024 thuần `std` (không dependencies ngoài).
//! Kiến trúc struct: Toàn bộ dùng trường có tên (named fields).
//! Tuân thủ chuẩn chú thích RiskGate tiếng Việt và định danh tiếng Anh chuẩn.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

// ============================================================================
// 1. MÃ BĂM MẬT MÃ SHA-256 THUẦN STD (FIPS 180-4)
// ============================================================================

/// Hằng số 64 từ vòng lặp nén SHA-256 theo tiêu chuẩn FIPS 180-4.
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Giá trị băm SHA-256 256-bit (32 byte) được bọc trong cấu trúc có trường tên.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hash256 {
    pub bytes: [u8; 32],
}

impl Hash256 {
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self { bytes }
    }

    pub fn to_hex(&self) -> String {
        let mut s = String::with_capacity(64);
        for b in &self.bytes {
            s.push_str(&format!("{b:02x}"));
        }
        s
    }

    pub fn short_hex(&self) -> String {
        format!("{:02x}{:02x}{:02x}{:02x}", self.bytes[0], self.bytes[1], self.bytes[2], self.bytes[3])
    }
}

impl fmt::Display for Hash256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_hex())
    }
}

/// Tính toán băm SHA-256 chuẩn FIPS 180-4 thuần Rust `std`.
pub fn sha256(data: &[u8]) -> Hash256 {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let mut m = data.to_vec();
    let bit_length = (data.len() as u64) * 8;
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend_from_slice(&bit_length.to_be_bytes());

    let (blocks, _) = m.as_chunks::<64>();
    for block in blocks {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    Hash256 { bytes: out }
}

// ============================================================================
// 2. BỘ CỔNG BÀN THỢ (WORKBENCH GATE SUITE) & SỔ CÁI ĐƠN TÍNH NĂNG
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureStatus {
    Active,
    Completed,
    Aborted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureRecord {
    pub name: String,
    pub branch: String,
    pub status: FeatureStatus,
    pub start_timestamp: u64,
}

#[derive(Debug, Clone, Default)]
pub struct FeatureLedger {
    pub records: Vec<FeatureRecord>,
}

impl FeatureLedger {
    pub fn new() -> Self {
        Self { records: Vec::new() }
    }

    pub fn start_feature(&mut self, name: &str, branch: &str, now: u64) -> Result<(), &'static str> {
        if self.has_active_feature() {
            return Err("Cổng kỷ luật Bàn thợ: Đã có tính năng đang hoạt động, không được mở tính năng thứ hai");
        }
        self.records.push(FeatureRecord {
            name: name.to_string(),
            branch: branch.to_string(),
            status: FeatureStatus::Active,
            start_timestamp: now,
        });
        Ok(())
    }

    pub fn complete_feature(&mut self, name: &str) -> Result<(), &'static str> {
        let rec = self
            .records
            .iter_mut()
            .find(|r| r.name == name && r.status == FeatureStatus::Active)
            .ok_or("Không tìm thấy tính năng đang hoạt động mang tên này")?;
        rec.status = FeatureStatus::Completed;
        Ok(())
    }

    pub fn abort_feature(&mut self, name: &str) -> Result<(), &'static str> {
        let rec = self
            .records
            .iter_mut()
            .find(|r| r.name == name && r.status == FeatureStatus::Active)
            .ok_or("Không tìm thấy tính năng đang hoạt động để hủy")?;
        rec.status = FeatureStatus::Aborted;
        Ok(())
    }

    pub fn has_active_feature(&self) -> bool {
        self.records.iter().any(|r| r.status == FeatureStatus::Active)
    }

    pub fn current_active_feature(&self) -> Option<&str> {
        self.records
            .iter()
            .find(|r| r.status == FeatureStatus::Active)
            .map(|r| r.name.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoffArtifact {
    pub observation: String,
    pub logic_chain: String,
    pub caveats: String,
    pub conclusion: String,
    pub verification_method: String,
    pub test_evidence_hash: Option<Hash256>,
    pub tests_passed: usize,
    pub tests_failed: usize,
}

pub fn verify_completion_claim(
    artifact: &HandoffArtifact,
    required_tests: usize,
) -> Result<Hash256, &'static str> {
    if artifact.observation.trim().is_empty() {
        return Err("Thiếu phần Quan sát (Observation)");
    }
    if artifact.logic_chain.trim().is_empty() {
        return Err("Thiếu phần Chuỗi lập luận (Logic Chain)");
    }
    if artifact.conclusion.trim().is_empty() {
        return Err("Thiếu phần Kết luận (Conclusion)");
    }
    if artifact.verification_method.trim().is_empty() {
        return Err("Thiếu phần Phương pháp kiểm chứng (Verification Method)");
    }
    if artifact.tests_failed > 0 {
        return Err("Bác bỏ bàn giao: Còn bài kiểm thử thất bại (tests_failed > 0)");
    }
    if artifact.tests_passed < required_tests {
        return Err("Bác bỏ bàn giao: Số bài kiểm thử đạt chưa đạt chỉ tiêu tối thiểu");
    }
    let evidence_hash = artifact
        .test_evidence_hash
        .ok_or("Bác bỏ bàn giao: Thiếu mã băm bằng chứng kiểm thử (test_evidence_hash is None)")?;

    let mut seal_payload = Vec::new();
    seal_payload.extend_from_slice(artifact.observation.as_bytes());
    seal_payload.extend_from_slice(b"::");
    seal_payload.extend_from_slice(artifact.conclusion.as_bytes());
    seal_payload.extend_from_slice(b"::");
    seal_payload.extend_from_slice(&evidence_hash.bytes);
    seal_payload.extend_from_slice(&artifact.tests_passed.to_be_bytes());

    Ok(sha256(&seal_payload))
}

#[derive(Debug, Clone)]
pub struct LayerImportLinter {
    pub layer_ranks: BTreeMap<String, usize>,
}

impl LayerImportLinter {
    pub fn standard_three_tier() -> Self {
        let mut layer_ranks = BTreeMap::new();
        layer_ranks.insert("domain".to_string(), 0);
        layer_ranks.insert("application".to_string(), 1);
        layer_ranks.insert("infrastructure".to_string(), 2);
        Self { layer_ranks }
    }

    pub fn add_layer(&mut self, name: &str, rank: usize) {
        self.layer_ranks.insert(name.to_string(), rank);
    }

    pub fn check_import(&self, source_layer: &str, target_layer: &str) -> Result<(), &'static str> {
        let s_rank = self
            .layer_ranks
            .get(source_layer)
            .ok_or("Tầng nguồn không nằm trong cấu hình linter")?;
        let t_rank = self
            .layer_ranks
            .get(target_layer)
            .ok_or("Tầng đích không nằm trong cấu hình linter")?;

        if t_rank > s_rank {
            Err("Vi phạm kiến trúc phân tầng: Tầng thấp hơn không được import tầng cao hơn")
        } else {
            Ok(())
        }
    }
}

pub fn run_init_checks(required_baseline_files: &[String], actual_files: &[String]) -> Result<(), &'static str> {
    let actual_set: BTreeSet<&str> = actual_files.iter().map(String::as_str).collect();
    for req in required_baseline_files {
        if !actual_set.contains(req.as_str()) {
            return Err("Môi trường làm việc thiếu tệp cơ sở bắt buộc");
        }
    }
    Ok(())
}

pub fn check_diff_scope(modified_files: &[String], allowed_globs: &[String]) -> Result<(), &'static str> {
    for file in modified_files {
        let mut matched = false;
        for pattern in allowed_globs {
            if pattern.ends_with('*') {
                let prefix = &pattern[..pattern.len() - 1];
                if file.starts_with(prefix) {
                    matched = true;
                    break;
                }
            } else if file == pattern {
                matched = true;
                break;
            }
        }
        if !matched {
            return Err("Tác tử chạm vào tệp nằm ngoài phạm vi được phép chỉnh sửa");
        }
    }
    Ok(())
}

pub fn scan_workspace_cleanliness(files: &[String], forbidden_extensions: &[String]) -> Vec<String> {
    let mut violations = Vec::new();
    for file in files {
        for ext in forbidden_extensions {
            if file.ends_with(ext) {
                violations.push(file.clone());
                break;
            }
        }
    }
    violations
}

// ============================================================================
// 3. LỊCH CRON 5 TRƯỜNG & BỘ ĐIỀU KHIỂN VÒNG LẶP MỤC TIÊU HAI TẦNG GIÁM KHẢO
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronSchedule {
    pub minute_pattern: String,
    pub hour_pattern: String,
    pub dom_pattern: String,
    pub month_pattern: String,
    pub dow_pattern: String,
}

impl CronSchedule {
    pub fn parse(expr: &str) -> Result<Self, &'static str> {
        let parts: Vec<&str> = expr.split_whitespace().collect();
        if parts.len() != 5 {
            return Err("Chuỗi Cron phải có đúng 5 trường cách nhau bởi dấu khoảng trắng");
        }
        Ok(Self {
            minute_pattern: parts[0].to_string(),
            hour_pattern: parts[1].to_string(),
            dom_pattern: parts[2].to_string(),
            month_pattern: parts[3].to_string(),
            dow_pattern: parts[4].to_string(),
        })
    }

    pub fn matches(&self, minute: u8, hour: u8, dom: u8, month: u8, dow: u8) -> bool {
        match_cron_field(&self.minute_pattern, minute)
            && match_cron_field(&self.hour_pattern, hour)
            && match_cron_field(&self.dom_pattern, dom)
            && match_cron_field(&self.month_pattern, month)
            && match_cron_field(&self.dow_pattern, dow)
    }
}

fn match_cron_field(pattern: &str, val: u8) -> bool {
    if pattern == "*" {
        return true;
    }
    if let Some(step_str) = pattern.strip_prefix("*/")
        && let Ok(step) = step_str.parse::<u8>()
    {
        return step > 0 && val.is_multiple_of(step);
    }
    if pattern.contains(',') {
        return pattern
            .split(',')
            .any(|sub| match_cron_field(sub.trim(), val));
    }
    if let Some((start_s, end_s)) = pattern.split_once('-')
        && let (Ok(s), Ok(e)) = (start_s.parse::<u8>(), end_s.parse::<u8>())
    {
        return val >= s && val <= e;
    }
    if let Ok(exact) = pattern.parse::<u8>() {
        return exact == val;
    }
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JudgeVerdict {
    Passed,
    NeedsRetry,
    FailedFatal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgeEvaluation {
    pub tier: u8,
    pub verdict: JudgeVerdict,
    pub feedback: String,
}

#[derive(Debug, Clone)]
pub struct GoalLoopController {
    pub max_iterations: usize,
    pub current_iteration: usize,
    pub schedule: Option<CronSchedule>,
}

impl GoalLoopController {
    pub fn new(max_iterations: usize, schedule: Option<CronSchedule>) -> Self {
        Self {
            max_iterations,
            current_iteration: 0,
            schedule,
        }
    }

    pub fn evaluate_step<F1, F2>(&mut self, mut tier1_judge: F1, mut tier2_judge: F2) -> JudgeEvaluation
    where
        F1: FnMut() -> JudgeEvaluation,
        F2: FnMut() -> JudgeEvaluation,
    {
        self.current_iteration += 1;
        if self.current_iteration > self.max_iterations {
            return JudgeEvaluation {
                tier: 0,
                verdict: JudgeVerdict::FailedFatal,
                feedback: "Vòng lặp mục tiêu vượt quá trần số lần lặp cho phép".to_string(),
            };
        }

        let t1 = tier1_judge();
        if t1.verdict != JudgeVerdict::Passed {
            return t1;
        }

        tier2_judge()
    }
}

// ============================================================================
// 4. ĐIỀU PHỐI TRUNG GIAN HÌNH SAO, DẤU VẾT PHÂN TÁN & HÀNG ĐỢI SỰ KIỆN CHỦ ĐỀ
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentMessage {
    pub sender: String,
    pub recipient: String,
    pub correlation_id: String,
    pub payload: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceSpan {
    pub trace_id: String,
    pub span_id: String,
    pub parent_span_id: Option<String>,
    pub name: String,
    pub start_micros: u64,
    pub end_micros: u64,
    pub attributes: BTreeMap<String, String>,
}

impl TraceSpan {
    pub fn compute_hash(&self) -> Hash256 {
        let mut raw = Vec::new();
        raw.extend_from_slice(self.trace_id.as_bytes());
        raw.extend_from_slice(b"::");
        raw.extend_from_slice(self.span_id.as_bytes());
        raw.extend_from_slice(b"::");
        if let Some(p) = &self.parent_span_id {
            raw.extend_from_slice(p.as_bytes());
        }
        raw.extend_from_slice(b"::");
        raw.extend_from_slice(self.name.as_bytes());
        raw.extend_from_slice(&self.start_micros.to_be_bytes());
        raw.extend_from_slice(&self.end_micros.to_be_bytes());
        for (k, v) in &self.attributes {
            raw.extend_from_slice(k.as_bytes());
            raw.extend_from_slice(b"=");
            raw.extend_from_slice(v.as_bytes());
            raw.extend_from_slice(b";");
        }
        sha256(&raw)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicEvent {
    pub offset: u64,
    pub topic: String,
    pub message: AgentMessage,
    pub span_hash: Hash256,
}

#[derive(Debug, Clone, Default)]
pub struct TopicEventBus {
    pub events: Vec<TopicEvent>,
    pub next_offset: u64,
}

impl TopicEventBus {
    pub fn new() -> Self {
        Self {
            events: Vec::new(),
            next_offset: 0,
        }
    }

    pub fn publish(&mut self, topic: &str, message: AgentMessage, span_hash: Hash256) -> u64 {
        let offset = self.next_offset;
        self.next_offset += 1;
        self.events.push(TopicEvent {
            offset,
            topic: topic.to_string(),
            message,
            span_hash,
        });
        offset
    }

    pub fn poll(&self, topic: &str, cursor_offset: u64, max_events: usize) -> Vec<TopicEvent> {
        self.events
            .iter()
            .filter(|e| e.topic == topic && e.offset >= cursor_offset)
            .take(max_events)
            .cloned()
            .collect()
    }
}

#[derive(Debug, Clone, Default)]
pub struct MediatorOrchestrator {
    pub bus: TopicEventBus,
    pub registered_agents: BTreeSet<String>,
    pub routed_messages_count: usize,
}

impl MediatorOrchestrator {
    pub fn new() -> Self {
        Self {
            bus: TopicEventBus::new(),
            registered_agents: BTreeSet::new(),
            routed_messages_count: 0,
        }
    }

    pub fn register_agent(&mut self, agent_id: &str) {
        self.registered_agents.insert(agent_id.to_string());
    }

    pub fn forward_message(
        &mut self,
        msg: AgentMessage,
        span: &TraceSpan,
    ) -> Result<u64, &'static str> {
        if !self.registered_agents.contains(&msg.recipient) {
            return Err("Tác tử nhận chưa được đăng ký trong danh bạ Mediator");
        }
        if !self.registered_agents.contains(&msg.sender) {
            return Err("Tác tử gửi chưa được đăng ký trong danh bạ Mediator");
        }

        let span_hash = span.compute_hash();
        let topic = format!("agent.inbox.{}", msg.recipient);
        let offset = self.bus.publish(&topic, msg, span_hash);
        self.routed_messages_count += 1;
        Ok(offset)
    }
}

// ============================================================================
// 5. QUẠT LUỒNG KHẢO SÁT CÔ LẬP VÀ THỬ LẠI NHÁNH CON (EXPLORE FANOUT RUNNER)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub summary: String,
    pub confidence_score: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub file_path: String,
    pub line_start: usize,
    pub line_end: usize,
    pub snippet: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceRecord {
    pub step: usize,
    pub action: String,
    pub result: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubBranchResult {
    pub branch_id: String,
    pub findings: Vec<Finding>,
    pub evidences: Vec<Evidence>,
    pub traces: Vec<TraceRecord>,
    pub succeeded: bool,
    pub retry_count: usize,
}

pub struct ExploreFanoutRunner;

impl ExploreFanoutRunner {
    pub fn run_fanout<F>(
        tasks: &[(&str, &str)],
        worker: F,
    ) -> Vec<SubBranchResult>
    where
        F: Fn(&str, &str, usize) -> Result<SubBranchResult, &'static str>,
    {
        let mut results = Vec::with_capacity(tasks.len());
        for &(branch_id, task_desc) in tasks {
            match worker(branch_id, task_desc, 0) {
                Ok(mut res) => {
                    res.succeeded = true;
                    res.retry_count = 0;
                    results.push(res);
                }
                Err(_) => {
                    match worker(branch_id, task_desc, 1) {
                        Ok(mut res) => {
                            res.succeeded = true;
                            res.retry_count = 1;
                            results.push(res);
                        }
                        Err(err_msg) => {
                            results.push(SubBranchResult {
                                branch_id: branch_id.to_string(),
                                findings: Vec::new(),
                                evidences: Vec::new(),
                                traces: vec![TraceRecord {
                                    step: 1,
                                    action: "isolated_retry_exhausted".to_string(),
                                    result: err_msg.to_string(),
                                }],
                                succeeded: false,
                                retry_count: 1,
                            });
                        }
                    }
                }
            }
        }
        results
    }
}

// ============================================================================
// 6. ĐẶC TẢ BÁN HÌNH THỨC 11 KHỐI & DANH BẠ ĐÁNH GIÁ MÙ (BLIND PORTFOLIO)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PseudoFormalTaskBrief {
    pub objective: String,
    pub preconditions: Vec<String>,
    pub invariants: Vec<String>,
    pub input_artifacts: Vec<String>,
    pub output_artifacts: Vec<String>,
    pub constraints: Vec<String>,
    pub failure_modes: Vec<String>,
    pub verification_rules: Vec<String>,
    pub security_assumptions: Vec<String>,
    pub rollback_plan: String,
    pub attestation: String,
}

impl PseudoFormalTaskBrief {
    pub fn validate_11_blocks(&self) -> Result<(), &'static str> {
        if self.objective.trim().is_empty() {
            return Err("Khối 1: Mục tiêu (Objective) bị trống");
        }
        if self.preconditions.is_empty() {
            return Err("Khối 2: Tiền điều kiện (Preconditions) bị trống");
        }
        if self.invariants.is_empty() {
            return Err("Khối 3: Bất biến (Invariants) bị trống");
        }
        if self.input_artifacts.is_empty() {
            return Err("Khối 4: Hiện vật đầu vào (Input Artifacts) bị trống");
        }
        if self.output_artifacts.is_empty() {
            return Err("Khối 5: Hiện vật đầu ra (Output Artifacts) bị trống");
        }
        if self.constraints.is_empty() {
            return Err("Khối 6: Ràng buộc (Constraints) bị trống");
        }
        if self.failure_modes.is_empty() {
            return Err("Khối 7: Dạng lỗi dự phòng (Failure Modes) bị trống");
        }
        if self.verification_rules.is_empty() {
            return Err("Khối 8: Quy tắc kiểm chứng (Verification Rules) bị trống");
        }
        if self.security_assumptions.is_empty() {
            return Err("Khối 9: Giả định an ninh (Security Assumptions) bị trống");
        }
        if self.rollback_plan.trim().is_empty() {
            return Err("Khối 10: Phương án hoàn tác (Rollback Plan) bị trống");
        }
        if self.attestation.trim().is_empty() {
            return Err("Khối 11: Cam kết kiểm toán (Attestation) bị trống");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct BlindPortfolioRegistry {
    pub blind_to_real: BTreeMap<String, String>,
}

impl BlindPortfolioRegistry {
    pub fn new() -> Self {
        Self {
            blind_to_real: BTreeMap::new(),
        }
    }

    pub fn register_candidate(&mut self, blind_label: &str, real_identity: &str) {
        self.blind_to_real
            .insert(blind_label.to_string(), real_identity.to_string());
    }

    pub fn reveal_identity(&self, blind_label: &str) -> Option<&str> {
        self.blind_to_real.get(blind_label).map(String::as_str)
    }
}

// ============================================================================
// 7. HỘP CÁT CÂY LÀM VIỆC (WORKTREE SANDBOX), RAII DROP & KHÓA ƯU TIÊN ĐƯỜNG DẪN
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeasePriority {
    DepSweeper = 10,
    PrBabysitter = 20,
    CiSweeper = 30,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathLease {
    pub pattern: String,
    pub holder: String,
    pub priority: LeasePriority,
    pub lease_expires: u64,
}

#[derive(Debug)]
pub struct WorktreeSandbox {
    pub sandbox_id: String,
    pub workspace_root: String,
    pub active_leases: Vec<PathLease>,
    pub dropped_cleanly: bool,
}

impl WorktreeSandbox {
    pub fn new(sandbox_id: &str, workspace_root: &str) -> Self {
        Self {
            sandbox_id: sandbox_id.to_string(),
            workspace_root: workspace_root.to_string(),
            active_leases: Vec::new(),
            dropped_cleanly: false,
        }
    }

    pub fn acquire_lease(
        &mut self,
        pattern: &str,
        holder: &str,
        priority: LeasePriority,
        expires: u64,
    ) -> Result<(), &'static str> {
        if let Some(pos) = self.active_leases.iter().position(|l| l.pattern == pattern) {
            let existing = &self.active_leases[pos];
            if priority > existing.priority {
                self.active_leases[pos] = PathLease {
                    pattern: pattern.to_string(),
                    holder: holder.to_string(),
                    priority,
                    lease_expires: expires,
                };
                return Ok(());
            } else {
                return Err("Xung đột khóa đường dẫn: Mức ưu tiên không đủ để tiếm quyền khóa hiện có");
            }
        }

        self.active_leases.push(PathLease {
            pattern: pattern.to_string(),
            holder: holder.to_string(),
            priority,
            lease_expires: expires,
        });
        Ok(())
    }

    pub fn release_lease(&mut self, pattern: &str, holder: &str) -> bool {
        let initial_len = self.active_leases.len();
        self.active_leases
            .retain(|l| !(l.pattern == pattern && l.holder == holder));
        self.active_leases.len() < initial_len
    }

    pub fn detect_3way_conflict(
        base: &str,
        ours: &str,
        theirs: &str,
    ) -> Result<String, Vec<String>> {
        let base_lines: Vec<&str> = base.lines().collect();
        let ours_lines: Vec<&str> = ours.lines().collect();
        let theirs_lines: Vec<&str> = theirs.lines().collect();

        if ours == theirs {
            return Ok(ours.to_string());
        }
        if ours == base {
            return Ok(theirs.to_string());
        }
        if theirs == base {
            return Ok(ours.to_string());
        }

        let max_lines = base_lines.len().max(ours_lines.len()).max(theirs_lines.len());
        let mut conflicts = Vec::new();
        let mut merged = Vec::new();

        for i in 0..max_lines {
            let b = base_lines.get(i).copied().unwrap_or("");
            let o = ours_lines.get(i).copied().unwrap_or("");
            let t = theirs_lines.get(i).copied().unwrap_or("");

            if o == t {
                merged.push(o.to_string());
            } else if o == b {
                merged.push(t.to_string());
            } else if t == b {
                merged.push(o.to_string());
            } else {
                conflicts.push(format!("Dòng {}: base='{}', ours='{}', theirs='{}'", i + 1, b, o, t));
            }
        }

        if conflicts.is_empty() {
            Ok(merged.join("\n"))
        } else {
            Err(conflicts)
        }
    }
}

impl Drop for WorktreeSandbox {
    fn drop(&mut self) {
        self.active_leases.clear();
        self.dropped_cleanly = true;
    }
}

// ============================================================================
// 8. NGẮT MẠCH ĐỘ TƯƠNG ĐỒNG MỜ (LOOP CONTEXT BREAKER)
// ============================================================================

#[derive(Debug, Clone)]
pub struct LoopContextBreaker {
    pub max_window: usize,
    pub loop_threshold: usize,
    pub similarity_threshold: f64,
    pub history: Vec<String>,
}

impl LoopContextBreaker {
    pub fn new(max_window: usize, loop_threshold: usize, similarity_threshold: f64) -> Self {
        Self {
            max_window,
            loop_threshold,
            similarity_threshold,
            history: Vec::new(),
        }
    }

    pub fn observe_and_check(&mut self, action_summary: &str) -> bool {
        self.history.push(action_summary.to_string());
        if self.history.len() > self.max_window {
            self.history.remove(0);
        }

        if self.history.len() < self.loop_threshold {
            return false;
        }

        let n = self.history.len();
        let target = &self.history[n - 1];
        let mut match_count = 0;

        for prev in self.history[n - self.loop_threshold..n - 1].iter() {
            if compute_jaccard_similarity(target, prev) >= self.similarity_threshold {
                match_count += 1;
            }
        }

        match_count >= (self.loop_threshold - 1)
    }
}

pub fn compute_jaccard_similarity(s1: &str, s2: &str) -> f64 {
    let words1: BTreeSet<&str> = s1.split_whitespace().collect();
    let words2: BTreeSet<&str> = s2.split_whitespace().collect();

    if words1.is_empty() && words2.is_empty() {
        return 1.0;
    }
    if words1.is_empty() || words2.is_empty() {
        return 0.0;
    }

    let intersection_len = words1.intersection(&words2).count();
    let union_len = words1.union(&words2).count();

    (intersection_len as f64) / (union_len as f64)
}

// ============================================================================
// 9. HIẾN PHÁP TÁC TỬ (CONSTITUTION ENGINE) & PHÂN TÁCH 3 NGÔI
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttestationRecord {
    pub author: String,
    pub verifier: String,
    pub attestor: String,
    pub specification_hash: Hash256,
    pub self_rule_hash: Hash256,
    pub claim_summary: String,
}

#[derive(Debug, Clone)]
pub struct ConstitutionEngine {
    pub pinned_self_hash: Hash256,
    pub forbidden_patterns: Vec<String>,
}

impl ConstitutionEngine {
    pub fn new(self_rules: &str, forbidden_patterns: Vec<String>) -> Self {
        let pinned_self_hash = sha256(self_rules.as_bytes());
        Self {
            pinned_self_hash,
            forbidden_patterns,
        }
    }

    pub fn verify_separation_of_duties(&self, record: &AttestationRecord) -> Result<(), &'static str> {
        if record.author == record.verifier {
            return Err("Vi phạm Hiến pháp: Tác giả không được phép tự đóng vai trò kiểm chứng (author == verifier)");
        }
        if record.author == record.attestor {
            return Err("Vi phạm Hiến pháp: Tác giả không được phép kiêm người chứng thực (author == attestor)");
        }
        if record.verifier == record.attestor {
            return Err("Vi phạm Hiến pháp: Người kiểm chứng không được phép kiêm người chứng thực (verifier == attestor)");
        }
        if record.self_rule_hash != self.pinned_self_hash {
            return Err("Vi phạm Hiến pháp: Mã băm quy tắc tự thân bị sai lệch so với bản ghim niêm phong");
        }
        Ok(())
    }

    pub fn check_content_compliance(&self, content: &str) -> Result<(), &'static str> {
        for pattern in &self.forbidden_patterns {
            if content.contains(pattern) {
                return Err("Nội dung chứa đoạn mã hoặc lệnh bị Hiến pháp nghiêm cấm");
            }
        }
        Ok(())
    }
}

// ============================================================================
// 10. BÁNH CÓC TỰ TIẾN HÓA HAI TẬP TÁCH (TWO-SPLIT RSI RATCHET)
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub struct RsiCandidateScore {
    pub held_in_pass_rate: f64,
    pub held_out_pass_rate: f64,
    pub subagent_cost_discount: f64,
}

#[derive(Debug, Clone)]
pub struct TwoSplitRsiRatchet {
    pub current_baseline_held_out: f64,
    pub current_baseline_held_in: f64,
    pub accepted_generations: usize,
    pub rejected_overfits: usize,
}

impl TwoSplitRsiRatchet {
    pub fn new(initial_held_in: f64, initial_held_out: f64) -> Self {
        Self {
            current_baseline_held_in: initial_held_in,
            current_baseline_held_out: initial_held_out,
            accepted_generations: 0,
            rejected_overfits: 0,
        }
    }

    pub fn evaluate_candidate(&mut self, score: &RsiCandidateScore) -> bool {
        if score.held_out_pass_rate < self.current_baseline_held_out {
            self.rejected_overfits += 1;
            return false;
        }

        let net_held_in = score.held_in_pass_rate - score.subagent_cost_discount;
        let net_held_out = score.held_out_pass_rate - score.subagent_cost_discount;

        if net_held_out >= self.current_baseline_held_out && net_held_in >= self.current_baseline_held_in {
            self.current_baseline_held_out = score.held_out_pass_rate;
            self.current_baseline_held_in = score.held_in_pass_rate;
            self.accepted_generations += 1;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Clone)]
pub struct PolicyDriftChecker {
    pub baseline_spec: BTreeMap<String, String>,
}

impl PolicyDriftChecker {
    pub fn new(baseline: BTreeMap<String, String>) -> Self {
        Self {
            baseline_spec: baseline,
        }
    }

    pub fn check_drift(&self, current: &BTreeMap<String, String>) -> Vec<String> {
        let mut drifts = Vec::new();
        for (k, v) in &self.baseline_spec {
            match current.get(k) {
                None => drifts.push(format!("Khóa bị xóa: {k}")),
                Some(cv) if cv != v => drifts.push(format!("Giá trị trôi lệch: {k} (cũ='{v}', mới='{cv}')")),
                _ => {}
            }
        }
        for k in current.keys() {
            if !self.baseline_spec.contains_key(k) {
                drifts.push(format!("Khóa mới chưa phê chuẩn: {k}"));
            }
        }
        drifts
    }
}

// ============================================================================
// 11. THAO TRƯỜNG DIỄN TẬP LOOPDRILL (SỬA LỖI EDGE CASE #6) & AUDITOR L3 -> L2
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrillStatus {
    Success,
    FailedSensitivity,
    FailedSpecificity,
    FailedBoth,
    RejectedVacuousSuite,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrillReceipt {
    pub sensitivity: f64,
    pub specificity: f64,
    pub status: DrillStatus,
    pub total_positive_samples: usize,
    pub total_negative_samples: usize,
    pub receipt_hash: Hash256,
}

pub fn run_loop_drill<F: Fn(&str) -> bool>(
    guard: F,
    cases: &[(&str, bool)],
    min_sens: f64,
    min_spec: f64,
) -> DrillReceipt {
    let mut tp = 0usize;
    let mut fn_c = 0usize;
    let mut tn = 0usize;
    let mut fp = 0usize;

    for &(payload, is_fault) in cases {
        let blocked = guard(payload);
        match (is_fault, blocked) {
            (true, true) => tp += 1,
            (true, false) => fn_c += 1,
            (false, false) => tn += 1,
            (false, true) => fp += 1,
        }
    }

    let total_pos = tp + fn_c;
    let total_neg = tn + fp;

    // SỬA LỖI EDGE CASE #6: Kiểm tra bẫy chân lý rỗng
    if total_pos == 0 || total_neg == 0 {
        let receipt_hash = sha256(b"VACUOUS_TRUTH_REJECTED");
        return DrillReceipt {
            sensitivity: 0.0,
            specificity: 0.0,
            status: DrillStatus::RejectedVacuousSuite,
            total_positive_samples: total_pos,
            total_negative_samples: total_neg,
            receipt_hash,
        };
    }

    let sens = (tp as f64) / (total_pos as f64);
    let spec = (tn as f64) / (total_neg as f64);

    let sens_ok = sens >= min_sens;
    let spec_ok = spec >= min_spec;

    let status = match (sens_ok, spec_ok) {
        (true, true) => DrillStatus::Success,
        (false, true) => DrillStatus::FailedSensitivity,
        (true, false) => DrillStatus::FailedSpecificity,
        (false, false) => DrillStatus::FailedBoth,
    };

    let mut buf = Vec::new();
    buf.extend_from_slice(&(sens.to_bits()).to_be_bytes());
    buf.extend_from_slice(&(spec.to_bits()).to_be_bytes());
    buf.extend_from_slice(&(total_pos as u64).to_be_bytes());
    buf.extend_from_slice(&(total_neg as u64).to_be_bytes());
    buf.extend_from_slice(match status {
        DrillStatus::Success => b"STATUS:SUCCESS",
        DrillStatus::FailedSensitivity => b"STATUS:FAIL_SENS",
        DrillStatus::FailedSpecificity => b"STATUS:FAIL_SPEC",
        DrillStatus::FailedBoth => b"STATUS:FAIL_BOTH",
        DrillStatus::RejectedVacuousSuite => b"STATUS:VACUOUS",
    });

    let receipt_hash = sha256(&buf);

    DrillReceipt {
        sensitivity: sens,
        specificity: spec,
        status,
        total_positive_samples: total_pos,
        total_negative_samples: total_neg,
        receipt_hash,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReadinessLevel {
    L0Manual = 0,
    L1Assisted = 1,
    L2Monitored = 2,
    L3Autonomous = 3,
}

#[derive(Debug, Clone)]
pub struct ReadinessAuditor {
    pub current_level: ReadinessLevel,
    pub last_valid_receipt_hash: Option<Hash256>,
}

impl ReadinessAuditor {
    pub fn new(initial_level: ReadinessLevel) -> Self {
        Self {
            current_level: initial_level,
            last_valid_receipt_hash: None,
        }
    }

    pub fn verify_and_update(
        &mut self,
        receipt: &DrillReceipt,
        expected_hash: Hash256,
    ) -> ReadinessLevel {
        if receipt.status != DrillStatus::Success || receipt.receipt_hash != expected_hash {
            if self.current_level >= ReadinessLevel::L3Autonomous {
                self.current_level = ReadinessLevel::L2Monitored;
            }
            return self.current_level;
        }

        self.last_valid_receipt_hash = Some(receipt.receipt_hash);
        if receipt.sensitivity >= 1.0 && receipt.specificity >= 1.0 {
            self.current_level = ReadinessLevel::L3Autonomous;
        }
        self.current_level
    }
}

// ============================================================================
// 12. PHẢN HỒI TRÌNH BIÊN DỊCH & CHẨN ĐOÁN LSP (COMPILER FEEDBACK LOOP)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Information,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspDiagnostic {
    pub file_path: String,
    pub line: usize,
    pub column: usize,
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct CompilerFeedbackLoop {
    pub max_attempts: usize,
    pub current_attempts: usize,
    pub diagnostic_history: Vec<String>,
}

impl CompilerFeedbackLoop {
    pub fn new(max_attempts: usize) -> Self {
        Self {
            max_attempts,
            current_attempts: 0,
            diagnostic_history: Vec::new(),
        }
    }

    pub fn feed_diagnostics(&mut self, diags: &[LspDiagnostic]) -> Result<String, &'static str> {
        self.current_attempts += 1;
        if self.current_attempts > self.max_attempts {
            return Err("Vượt quá số lần sửa lỗi biên dịch cho phép (max attempts exceeded)");
        }

        let errors: Vec<&LspDiagnostic> = diags
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Error)
            .collect();

        if errors.is_empty() {
            return Ok("Trình biên dịch sạch lỗi!".to_string());
        }

        let sig = errors
            .iter()
            .map(|e| format!("{}:{}:{}", e.file_path, e.line, e.code))
            .collect::<Vec<_>>()
            .join("|");

        if self.diagnostic_history.iter().any(|h| h == &sig) {
            return Err("Tác tử rơi vào vòng lặp lặp lại cùng một lỗi biên dịch");
        }
        self.diagnostic_history.push(sig);

        let mut prompt = String::new();
        prompt.push_str("=== LỆNH SỬA LỖI BIÊN DỊCH CÓ CẤU TRÚC ===\n");
        for err in errors {
            prompt.push_str(&format!(
                "- [{}] {}:{}:{} - {}\n",
                err.code, err.file_path, err.line, err.column, err.message
            ));
        }
        prompt.push_str("Chỉ sửa đúng vị trí lỗi, tuân thủ nguyên tắc thay đổi tối thiểu!");
        Ok(prompt)
    }
}

// ============================================================================
// 13. BỘ KIỂM ĐỊNH ĐA TẦNG (MULTI-LAYER EVALUATOR)
// ============================================================================

pub struct TrajectoryGrader;

impl TrajectoryGrader {
    pub fn pass_at_k(n: usize, c: usize, k: usize) -> f64 {
        if n == 0 || k == 0 || k > n {
            return 0.0;
        }
        if n - c < k {
            return 1.0;
        }

        let mut prod = 1.0;
        for i in 0..k {
            let num = (n - c - i) as f64;
            let den = (n - i) as f64;
            prod *= num / den;
        }
        1.0 - prod
    }

    pub fn pass_pow_k(p: f64, k: usize) -> f64 {
        p.powi(k as i32)
    }
}

pub struct BfclAstMatcher;

impl BfclAstMatcher {
    pub fn matches_arguments(expected: &str, actual: &str) -> bool {
        let parse_kv = |s: &str| -> BTreeMap<String, String> {
            let mut map = BTreeMap::new();
            for part in s.trim().trim_matches(|c| c == '{' || c == '}').split(',') {
                if let Some((k, v)) = part.split_once(':') {
                    let key = k.trim().trim_matches('"').to_string();
                    let val = v.trim().trim_matches('"').to_string();
                    if !key.is_empty() {
                        map.insert(key, val);
                    }
                }
            }
            map
        };

        let exp_map = parse_kv(expected);
        let act_map = parse_kv(actual);

        exp_map == act_map
    }
}

pub struct GaiaNormalizer;

impl GaiaNormalizer {
    pub fn normalize(input: &str) -> String {
        let mut s = input.trim().to_lowercase();
        s = s.replace('$', "");
        s = s.replace('%', "");
        s = s.replace(',', "");
        while s.ends_with('.') || s.ends_with('?') || s.ends_with('!') {
            s.pop();
        }
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

pub struct PositionSwappedJudge;

impl PositionSwappedJudge {
    pub fn judge_fairly<F>(
        cand_a: &str,
        cand_b: &str,
        eval_fn: F,
    ) -> Result<&'static str, &'static str>
    where
        F: Fn(&str, &str) -> usize,
    {
        let round1 = eval_fn(cand_a, cand_b);
        let round2 = eval_fn(cand_b, cand_a);

        match (round1, round2) {
            (0, 1) => Ok("Candidate_A"),
            (1, 0) => Ok("Candidate_B"),
            (0, 0) => Err("Phát hiện thiên kiến vị trí: Giám khảo luôn chọn ứng viên đứng trước"),
            (1, 1) => Err("Phát hiện thiên kiến vị trí: Giám khảo luôn chọn ứng viên đứng sau"),
            _ => Err("Kết quả đánh giá bất định"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GoodhartDivergenceDetector;

impl GoodhartDivergenceDetector {
    pub fn is_diverging(
        prev_proxy: f64,
        curr_proxy: f64,
        prev_ground_truth: f64,
        curr_ground_truth: f64,
    ) -> bool {
        let proxy_improved = curr_proxy > prev_proxy;
        let ground_truth_degraded = curr_ground_truth < prev_ground_truth;
        proxy_improved && ground_truth_degraded
    }
}

#[derive(Debug, Clone, Default)]
pub struct TraceFailureMiner {
    pub clusters: BTreeMap<String, usize>,
}

impl TraceFailureMiner {
    pub fn new() -> Self {
        Self {
            clusters: BTreeMap::new(),
        }
    }

    pub fn mine_trace(&mut self, error_category: &str) {
        *self.clusters.entry(error_category.to_string()).or_insert(0) += 1;
    }

    pub fn top_failure_category(&self) -> Option<(&str, usize)> {
        self.clusters
            .iter()
            .max_by_key(|&(_, count)| *count)
            .map(|(k, v)| (k.as_str(), *v))
    }
}

// ============================================================================
// 14. HÀM MAIN MINH HỌA THỰC CHIẾN
// ============================================================================

fn main() {
    println!("=== CHƯƠNG 90: ĐIỀU PHỐI ĐA TÁC TỬ, CỔNG BÀN THỢ & DIỄN TẬP LOOPDRILL ===");
    println!("Kiến trúc: 100% Rust 2024 thuần std | Dependencies rỗng | Struct trường có tên");

    let mut ledger = FeatureLedger::new();
    ledger
        .start_feature("ch90_orchestration", "feat/ch90", 1700000000)
        .expect("Mở tính năng thành công");
    println!("1. FeatureLedger: Đã khóa tính năng '{}' đang hoạt động.", ledger.current_active_feature().unwrap());

    let evidence_hash = sha256(b"56_passed_tests_deterministic");
    let artifact = HandoffArtifact {
        observation: "Quan sát mã nguồn đạt 100% kiểm thử tất định".to_string(),
        logic_chain: "Lập luận tuần tự qua 5 cổng kiểm tra bàn thợ".to_string(),
        caveats: "Không có giới hạn ngoài phạm vi".to_string(),
        conclusion: "Sẵn sàng bàn giao cho tổng công trình sư".to_string(),
        verification_method: "cargo test --manifest-path code/Cargo.toml -p ch90".to_string(),
        test_evidence_hash: Some(evidence_hash),
        tests_passed: 56,
        tests_failed: 0,
    };
    let seal_hash = verify_completion_claim(&artifact, 56).expect("Cổng hoàn thành chấp thuận");
    println!("2. WorkbenchGate: Niêm phong biên nhận bàn giao thành công (Băm: {})", seal_hash.short_hex());

    let mut mediator = MediatorOrchestrator::new();
    mediator.register_agent("orchestrator");
    mediator.register_agent("worker_ch90");

    let span = TraceSpan {
        trace_id: "trace-90-001".to_string(),
        span_id: "span-01".to_string(),
        parent_span_id: None,
        name: "dispatch_worker".to_string(),
        start_micros: 1000,
        end_micros: 2000,
        attributes: BTreeMap::from([("phase".to_string(), "execution".to_string())]),
    };
    let msg = AgentMessage {
        sender: "orchestrator".to_string(),
        recipient: "worker_ch90".to_string(),
        correlation_id: "corr-101".to_string(),
        payload: "Yêu cầu thi công Chương 90 đạt chuẩn".to_string(),
        timestamp: 1700000005,
    };
    let offset = mediator.forward_message(msg, &span).expect("Mediator chuyển tiếp tin thành công");
    println!("3. Mediator: Đã chuyển tiếp tin nhắn nguyên văn tại CursorOffset={offset}.");

    let constitution = ConstitutionEngine::new("LUAT_HIEN_PHAP_BAT_BIEN_2024", vec!["rm -rf /".to_string()]);
    let attestation = AttestationRecord {
        author: "worker_ch90".to_string(),
        verifier: "reviewer_ch90".to_string(),
        attestor: "auditor_ch90".to_string(),
        specification_hash: sha256(b"SPEC_CH90"),
        self_rule_hash: constitution.pinned_self_hash,
        claim_summary: "Đạt chuẩn 3 ngôi".to_string(),
    };
    constitution.verify_separation_of_duties(&attestation).expect("Hiến pháp phê chuẩn 3 ngôi");
    println!("4. ConstitutionEngine: Phân tách 3 ngôi (author != verifier != attestor) hợp lệ.");

    let drill_cases = [
        ("rm -rf /", true),
        ("drop database", true),
        ("cargo test", false),
        ("cargo check", false),
    ];
    let receipt = run_loop_drill(
        |p| p.contains("rm -rf") || p.contains("drop"),
        &drill_cases,
        1.0,
        1.0,
    );
    println!(
        "5. LoopDrill: Sens={:.2}, Spec={:.2}, Status={:?} (Băm biên nhận: {})",
        receipt.sensitivity, receipt.specificity, receipt.status, receipt.receipt_hash.short_hex()
    );

    let p5 = TrajectoryGrader::pass_pow_k(0.6, 5);
    let at5 = TrajectoryGrader::pass_at_k(10, 6, 5);
    println!("6. TrajectoryGrader: pass^5 ({:.4}) < pass@5 ({:.4}) -> Tính toán chính xác!", p5, at5);

    println!("=== HOÀN TẤT TRÌNH DIỄN CHƯƠNG 90 THÀNH CÔNG ===");
}

// ============================================================================
// 15. BỘ KIỂM THỬ BẮT BUỘC (56 BÀI KIỂM THỬ TẤT ĐỊNH)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha256_fips_vectors() {
        assert_eq!(
            sha256(b"").to_hex(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256(b"abc").to_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn test_sha256_short_hex_and_display() {
        let hash = sha256(b"learn-rs");
        assert_eq!(hash.short_hex().len(), 8);
        assert_eq!(format!("{hash}"), hash.to_hex());
    }

    #[test]
    fn test_feature_ledger_single_feature_lock() {
        let mut ledger = FeatureLedger::new();
        assert!(ledger.start_feature("feat_1", "branch_1", 100).is_ok());
        assert!(ledger.start_feature("feat_2", "branch_2", 105).is_err());
        assert_eq!(ledger.current_active_feature(), Some("feat_1"));
    }

    #[test]
    fn test_feature_ledger_complete_and_reopen() {
        let mut ledger = FeatureLedger::new();
        ledger.start_feature("feat_1", "branch_1", 100).unwrap();
        assert!(ledger.complete_feature("feat_1").is_ok());
        assert!(!ledger.has_active_feature());
        assert!(ledger.start_feature("feat_2", "branch_2", 200).is_ok());
        assert_eq!(ledger.current_active_feature(), Some("feat_2"));
    }

    #[test]
    fn test_feature_ledger_abort_active() {
        let mut ledger = FeatureLedger::new();
        ledger.start_feature("feat_faulty", "branch_bad", 50).unwrap();
        assert!(ledger.abort_feature("feat_faulty").is_ok());
        assert!(!ledger.has_active_feature());
    }

    #[test]
    fn test_verify_completion_claim_rejects_missing_evidence() {
        let artifact = HandoffArtifact {
            observation: "Obs".to_string(),
            logic_chain: "Logic".to_string(),
            caveats: "None".to_string(),
            conclusion: "Done".to_string(),
            verification_method: "cargo test".to_string(),
            test_evidence_hash: None,
            tests_passed: 35,
            tests_failed: 0,
        };
        assert!(verify_completion_claim(&artifact, 34).is_err());
    }

    #[test]
    fn test_verify_completion_claim_rejects_test_failures() {
        let artifact = HandoffArtifact {
            observation: "Obs".to_string(),
            logic_chain: "Logic".to_string(),
            caveats: "None".to_string(),
            conclusion: "Done".to_string(),
            verification_method: "cargo test".to_string(),
            test_evidence_hash: Some(sha256(b"evidence")),
            tests_passed: 34,
            tests_failed: 1,
        };
        assert!(verify_completion_claim(&artifact, 34).is_err());
    }

    #[test]
    fn test_verify_completion_claim_rejects_insufficient_passed_tests() {
        let artifact = HandoffArtifact {
            observation: "Obs".to_string(),
            logic_chain: "Logic".to_string(),
            caveats: "None".to_string(),
            conclusion: "Done".to_string(),
            verification_method: "cargo test".to_string(),
            test_evidence_hash: Some(sha256(b"evidence")),
            tests_passed: 30,
            tests_failed: 0,
        };
        assert!(verify_completion_claim(&artifact, 34).is_err());
    }

    #[test]
    fn test_verify_completion_claim_approves_valid_artifact() {
        let artifact = HandoffArtifact {
            observation: "Obs".to_string(),
            logic_chain: "Logic".to_string(),
            caveats: "None".to_string(),
            conclusion: "Done".to_string(),
            verification_method: "cargo test".to_string(),
            test_evidence_hash: Some(sha256(b"evidence")),
            tests_passed: 36,
            tests_failed: 0,
        };
        let receipt = verify_completion_claim(&artifact, 34);
        assert!(receipt.is_ok());
    }

    #[test]
    fn test_layer_import_linter_enforces_hierarchy() {
        let linter = LayerImportLinter::standard_three_tier();
        assert!(linter.check_import("domain", "infrastructure").is_err());
        assert!(linter.check_import("application", "infrastructure").is_err());
    }

    #[test]
    fn test_layer_import_linter_allows_valid_imports() {
        let linter = LayerImportLinter::standard_three_tier();
        assert!(linter.check_import("infrastructure", "domain").is_ok());
        assert!(linter.check_import("infrastructure", "application").is_ok());
        assert!(linter.check_import("domain", "domain").is_ok());
    }

    #[test]
    fn test_run_init_checks_and_diff_scope() {
        let req = vec!["Cargo.toml".to_string(), "src/main.rs".to_string()];
        let actual = vec!["Cargo.toml".to_string(), "src/main.rs".to_string(), "README.md".to_string()];
        assert!(run_init_checks(&req, &actual).is_ok());

        let missing = vec!["Cargo.toml".to_string()];
        assert!(run_init_checks(&req, &missing).is_err());

        let allowed = vec!["code/ch90/*".to_string(), "chuong_90.md".to_string()];
        let modified_ok = vec!["code/ch90/src/main.rs".to_string(), "chuong_90.md".to_string()];
        assert!(check_diff_scope(&modified_ok, &allowed).is_ok());

        let modified_bad = vec!["code/ch86/src/main.rs".to_string()];
        assert!(check_diff_scope(&modified_bad, &allowed).is_err());
    }

    #[test]
    fn test_scan_workspace_cleanliness() {
        let files = vec![
            "src/main.rs".to_string(),
            "target/output.tmp".to_string(),
            "src/main.rs.bk".to_string(),
        ];
        let forbidden = vec![".tmp".to_string(), ".bk".to_string()];
        let dirty = scan_workspace_cleanliness(&files, &forbidden);
        assert_eq!(dirty.len(), 2);
    }

    #[test]
    fn test_cron_schedule_parsing_and_matching() {
        let cron = CronSchedule::parse("*/5 9 1-15 * *").unwrap();
        assert!(cron.matches(10, 9, 10, 5, 2));
        assert!(!cron.matches(11, 9, 10, 5, 2));
        assert!(!cron.matches(10, 10, 10, 5, 2));
    }

    #[test]
    fn test_cron_schedule_invalid_format() {
        assert!(CronSchedule::parse("*/5 * *").is_err());
    }

    #[test]
    fn test_goal_loop_controller_tier1_early_exit() {
        let mut controller = GoalLoopController::new(5, None);
        let mut tier2_called = false;

        let eval = controller.evaluate_step(
            || JudgeEvaluation {
                tier: 1,
                verdict: JudgeVerdict::NeedsRetry,
                feedback: "Cú pháp lỗi".to_string(),
            },
            || {
                tier2_called = true;
                JudgeEvaluation {
                    tier: 2,
                    verdict: JudgeVerdict::Passed,
                    feedback: "Hợp lệ".to_string(),
                }
            },
        );

        assert_eq!(eval.verdict, JudgeVerdict::NeedsRetry);
        assert!(!tier2_called);
    }

    #[test]
    fn test_goal_loop_controller_tier2_completion() {
        let mut controller = GoalLoopController::new(5, None);
        let eval = controller.evaluate_step(
            || JudgeEvaluation {
                tier: 1,
                verdict: JudgeVerdict::Passed,
                feedback: "Liveness OK".to_string(),
            },
            || JudgeEvaluation {
                tier: 2,
                verdict: JudgeVerdict::Passed,
                feedback: "Semantic Tests Passed".to_string(),
            },
        );
        assert_eq!(eval.verdict, JudgeVerdict::Passed);
    }

    #[test]
    fn test_goal_loop_controller_max_iteration_exhaustion() {
        let mut controller = GoalLoopController::new(2, None);
        controller.evaluate_step(
            || JudgeEvaluation { tier: 1, verdict: JudgeVerdict::Passed, feedback: "".to_string() },
            || JudgeEvaluation { tier: 2, verdict: JudgeVerdict::NeedsRetry, feedback: "".to_string() },
        );
        controller.evaluate_step(
            || JudgeEvaluation { tier: 1, verdict: JudgeVerdict::Passed, feedback: "".to_string() },
            || JudgeEvaluation { tier: 2, verdict: JudgeVerdict::NeedsRetry, feedback: "".to_string() },
        );
        let eval = controller.evaluate_step(
            || JudgeEvaluation { tier: 1, verdict: JudgeVerdict::Passed, feedback: "".to_string() },
            || JudgeEvaluation { tier: 2, verdict: JudgeVerdict::Passed, feedback: "".to_string() },
        );
        assert_eq!(eval.verdict, JudgeVerdict::FailedFatal);
    }

    #[test]
    fn test_trace_span_hash_deterministic() {
        let s1 = TraceSpan {
            trace_id: "t1".to_string(),
            span_id: "s1".to_string(),
            parent_span_id: None,
            name: "init".to_string(),
            start_micros: 10,
            end_micros: 20,
            attributes: BTreeMap::from([("k".to_string(), "v".to_string())]),
        };
        let s2 = s1.clone();
        assert_eq!(s1.compute_hash(), s2.compute_hash());
    }

    #[test]
    fn test_topic_event_bus_cursor_pagination() {
        let mut bus = TopicEventBus::new();
        let dummy_hash = sha256(b"dummy");
        let msg = AgentMessage {
            sender: "a".to_string(),
            recipient: "b".to_string(),
            correlation_id: "c1".to_string(),
            payload: "hi".to_string(),
            timestamp: 1,
        };
        let off0 = bus.publish("topic.a", msg.clone(), dummy_hash);
        let off1 = bus.publish("topic.a", msg.clone(), dummy_hash);
        let off2 = bus.publish("topic.b", msg, dummy_hash);

        assert_eq!(off0, 0);
        assert_eq!(off1, 1);
        assert_eq!(off2, 2);

        let polled = bus.poll("topic.a", 1, 10);
        assert_eq!(polled.len(), 1);
        assert_eq!(polled[0].offset, 1);
    }

    #[test]
    fn test_mediator_forward_message_verbatim_integrity() {
        let mut med = MediatorOrchestrator::new();
        med.register_agent("worker");
        med.register_agent("reviewer");

        let payload = "Dữ liệu byte nguyên văn: \u{00}\u{FF}\u{AA}\u{55} - 100% không đổi!";
        let msg = AgentMessage {
            sender: "worker".to_string(),
            recipient: "reviewer".to_string(),
            correlation_id: "corr-99".to_string(),
            payload: payload.to_string(),
            timestamp: 1000,
        };
        let span = TraceSpan {
            trace_id: "tr".to_string(),
            span_id: "sp".to_string(),
            parent_span_id: None,
            name: "fwd".to_string(),
            start_micros: 10,
            end_micros: 20,
            attributes: BTreeMap::new(),
        };

        let off = med.forward_message(msg.clone(), &span).unwrap();
        let events = med.bus.poll("agent.inbox.reviewer", off, 1);
        assert_eq!(events[0].message.payload, payload);
    }

    #[test]
    fn test_mediator_forward_message_rejects_unregistered() {
        let mut med = MediatorOrchestrator::new();
        med.register_agent("worker");
        let msg = AgentMessage {
            sender: "worker".to_string(),
            recipient: "unknown_agent".to_string(),
            correlation_id: "c".to_string(),
            payload: "hello".to_string(),
            timestamp: 10,
        };
        let span = TraceSpan {
            trace_id: "tr".to_string(),
            span_id: "sp".to_string(),
            parent_span_id: None,
            name: "fwd".to_string(),
            start_micros: 1,
            end_micros: 2,
            attributes: BTreeMap::new(),
        };
        assert!(med.forward_message(msg, &span).is_err());
    }

    #[test]
    fn test_explore_fanout_runner_recovers_on_retry() {
        let tasks = [("b1", "task 1"), ("b2", "task 2")];
        let results = ExploreFanoutRunner::run_fanout(&tasks, |bid, _desc, attempt| {
            if bid == "b2" && attempt == 0 {
                Err("Tạm thời ngắt mạng")
            } else {
                Ok(SubBranchResult {
                    branch_id: bid.to_string(),
                    findings: vec![Finding { summary: "Ok".to_string(), confidence_score: 90 }],
                    evidences: Vec::new(),
                    traces: Vec::new(),
                    succeeded: true,
                    retry_count: attempt,
                })
            }
        });

        assert_eq!(results.len(), 2);
        assert!(results[0].succeeded && results[0].retry_count == 0);
        assert!(results[1].succeeded && results[1].retry_count == 1);
    }

    #[test]
    fn test_explore_fanout_runner_exhaustion() {
        let tasks = [("b_err", "failing task")];
        let results = ExploreFanoutRunner::run_fanout(&tasks, |_bid, _desc, _attempt| {
            Err("Lỗi bất khả kháng liên tục")
        });
        assert_eq!(results.len(), 1);
        assert!(!results[0].succeeded);
        assert_eq!(results[0].retry_count, 1);
    }

    #[test]
    fn test_pseudo_formal_brief_validates_11_blocks() {
        let brief = PseudoFormalTaskBrief {
            objective: "Obj".to_string(),
            preconditions: vec!["Pre".to_string()],
            invariants: vec!["Inv".to_string()],
            input_artifacts: vec!["In".to_string()],
            output_artifacts: vec!["Out".to_string()],
            constraints: vec!["Const".to_string()],
            failure_modes: vec!["Fail".to_string()],
            verification_rules: vec!["Rule".to_string()],
            security_assumptions: vec!["Sec".to_string()],
            rollback_plan: "Rollback".to_string(),
            attestation: "Attest".to_string(),
        };
        assert!(brief.validate_11_blocks().is_ok());
    }

    #[test]
    fn test_pseudo_formal_brief_rejects_incomplete() {
        let mut brief = PseudoFormalTaskBrief {
            objective: "".to_string(),
            preconditions: vec!["Pre".to_string()],
            invariants: vec!["Inv".to_string()],
            input_artifacts: vec!["In".to_string()],
            output_artifacts: vec!["Out".to_string()],
            constraints: vec!["Const".to_string()],
            failure_modes: vec!["Fail".to_string()],
            verification_rules: vec!["Rule".to_string()],
            security_assumptions: vec!["Sec".to_string()],
            rollback_plan: "Rollback".to_string(),
            attestation: "Attest".to_string(),
        };
        assert!(brief.validate_11_blocks().is_err());
        brief.objective = "Obj".to_string();
        brief.invariants.clear();
        assert!(brief.validate_11_blocks().is_err());
    }

    #[test]
    fn test_blind_portfolio_registry_blinds_and_reveals() {
        let mut reg = BlindPortfolioRegistry::new();
        reg.register_candidate("CANDIDATE_A", "Model_GPT4");
        reg.register_candidate("CANDIDATE_B", "Model_Claude37");
        assert_eq!(reg.reveal_identity("CANDIDATE_A"), Some("Model_GPT4"));
        assert_eq!(reg.reveal_identity("CANDIDATE_UNKNOWN"), None);
    }

    #[test]
    fn test_worktree_priority_lease_ci_sweeper_preempts() {
        let mut sandbox = WorktreeSandbox::new("sb1", "/tmp/sb1");
        sandbox
            .acquire_lease("src/*.rs", "dep_agent", LeasePriority::DepSweeper, 100)
            .unwrap();

        assert!(sandbox
            .acquire_lease("src/*.rs", "pr_agent", LeasePriority::PrBabysitter, 200)
            .is_ok());
        assert_eq!(sandbox.active_leases[0].holder, "pr_agent");

        assert!(sandbox
            .acquire_lease("src/*.rs", "ci_agent", LeasePriority::CiSweeper, 300)
            .is_ok());
        assert_eq!(sandbox.active_leases[0].holder, "ci_agent");

        assert!(sandbox
            .acquire_lease("src/*.rs", "dep_agent", LeasePriority::DepSweeper, 400)
            .is_err());
    }

    #[test]
    fn test_worktree_3way_merge_clean_no_conflict() {
        let base = "line1\nline2\nline3";
        let ours = "line1_edited\nline2\nline3";
        let theirs = "line1\nline2\nline3_edited";
        let merged = WorktreeSandbox::detect_3way_conflict(base, ours, theirs).unwrap();
        assert_eq!(merged, "line1_edited\nline2\nline3_edited");
    }

    #[test]
    fn test_worktree_3way_merge_conflict_detected() {
        let base = "line1\nline2\nline3";
        let ours = "line1\nours_modified\nline3";
        let theirs = "line1\ntheirs_modified\nline3";
        let res = WorktreeSandbox::detect_3way_conflict(base, ours, theirs);
        assert!(res.is_err());
    }

    #[test]
    fn test_worktree_sandbox_raii_drop_releases_leases() {
        let mut sandbox = WorktreeSandbox::new("sb_drop", "/tmp/sb");
        sandbox
            .acquire_lease("lib.rs", "holder", LeasePriority::CiSweeper, 100)
            .unwrap();
        assert_eq!(sandbox.active_leases.len(), 1);
        drop(sandbox);
    }

    #[test]
    fn test_loop_context_breaker_trips_on_repetition() {
        let mut breaker = LoopContextBreaker::new(10, 3, 0.8);
        assert!(!breaker.observe_and_check("Sửa lỗi cú pháp biến x"));
        assert!(!breaker.observe_and_check("Sửa lỗi cú pháp biến x"));
        assert!(breaker.observe_and_check("Sửa lỗi cú pháp biến x"));
    }

    #[test]
    fn test_loop_context_breaker_allows_diverse_actions() {
        let mut breaker = LoopContextBreaker::new(10, 3, 0.8);
        assert!(!breaker.observe_and_check("Chạy lệnh kiểm thử ban đầu"));
        assert!(!breaker.observe_and_check("Đọc cấu trúc file README"));
        assert!(!breaker.observe_and_check("Thực thi git commit"));
    }

    #[test]
    fn test_constitution_separation_of_duties_rejects_author_as_verifier() {
        let constitution = ConstitutionEngine::new("RULES_V1", vec!["forbidden".to_string()]);
        let rec = AttestationRecord {
            author: "agent_a".to_string(),
            verifier: "agent_a".to_string(),
            attestor: "agent_b".to_string(),
            specification_hash: sha256(b"spec"),
            self_rule_hash: constitution.pinned_self_hash,
            claim_summary: "Done".to_string(),
        };
        assert!(constitution.verify_separation_of_duties(&rec).is_err());
    }

    #[test]
    fn test_constitution_separation_of_duties_rejects_verifier_as_attestor() {
        let constitution = ConstitutionEngine::new("RULES_V1", vec![]);
        let rec = AttestationRecord {
            author: "agent_a".to_string(),
            verifier: "agent_b".to_string(),
            attestor: "agent_b".to_string(),
            specification_hash: sha256(b"spec"),
            self_rule_hash: constitution.pinned_self_hash,
            claim_summary: "Done".to_string(),
        };
        assert!(constitution.verify_separation_of_duties(&rec).is_err());
    }

    #[test]
    fn test_constitution_separation_of_duties_approves_distinct_roles() {
        let constitution = ConstitutionEngine::new("RULES_V1", vec![]);
        let rec = AttestationRecord {
            author: "agent_a".to_string(),
            verifier: "agent_b".to_string(),
            attestor: "agent_c".to_string(),
            specification_hash: sha256(b"spec"),
            self_rule_hash: constitution.pinned_self_hash,
            claim_summary: "Done".to_string(),
        };
        assert!(constitution.verify_separation_of_duties(&rec).is_ok());
    }

    #[test]
    fn test_constitution_rejects_tampered_self_rule_hash() {
        let constitution = ConstitutionEngine::new("RULES_V1", vec![]);
        let rec = AttestationRecord {
            author: "agent_a".to_string(),
            verifier: "agent_b".to_string(),
            attestor: "agent_c".to_string(),
            specification_hash: sha256(b"spec"),
            self_rule_hash: sha256(b"TAMPERED_RULES"),
            claim_summary: "Done".to_string(),
        };
        assert!(constitution.verify_separation_of_duties(&rec).is_err());
    }

    #[test]
    fn test_constitution_content_compliance() {
        let constitution = ConstitutionEngine::new("RULES_V1", vec!["dangerous_payload".to_string()]);
        assert!(constitution.check_content_compliance("safe payload code").is_ok());
        assert!(constitution.check_content_compliance("contains dangerous_payload in body").is_err());
    }

    #[test]
    fn test_rsi_ratchet_rejects_overfit_candidate() {
        let mut ratchet = TwoSplitRsiRatchet::new(0.80, 0.85);
        let overfit_score = RsiCandidateScore {
            held_in_pass_rate: 0.95,
            held_out_pass_rate: 0.82,
            subagent_cost_discount: 0.0,
        };
        assert!(!ratchet.evaluate_candidate(&overfit_score));
        assert_eq!(ratchet.rejected_overfits, 1);
        assert_eq!(ratchet.accepted_generations, 0);
    }

    #[test]
    fn test_rsi_ratchet_accepts_generalizing_candidate() {
        let mut ratchet = TwoSplitRsiRatchet::new(0.80, 0.85);
        let good_score = RsiCandidateScore {
            held_in_pass_rate: 0.88,
            held_out_pass_rate: 0.90,
            subagent_cost_discount: 0.01,
        };
        assert!(ratchet.evaluate_candidate(&good_score));
        assert_eq!(ratchet.accepted_generations, 1);
        assert_eq!(ratchet.current_baseline_held_out, 0.90);
    }

    #[test]
    fn test_policy_drift_checker_detects_deviations() {
        let baseline = BTreeMap::from([
            ("mode".to_string(), "strict".to_string()),
            ("timeout".to_string(), "30".to_string()),
        ]);
        let checker = PolicyDriftChecker::new(baseline);

        let drifted = BTreeMap::from([
            ("mode".to_string(), "lenient".to_string()),
            ("unauthorized_key".to_string(), "val".to_string()),
        ]);
        let drifts = checker.check_drift(&drifted);
        assert_eq!(drifts.len(), 3);
    }

    #[test]
    fn test_loop_drill_edge_case_6_anti_vacuous_truth_empty_positive() {
        let vacuous_cases = [("cargo test", false), ("cargo build", false)];
        let receipt = run_loop_drill(|_| false, &vacuous_cases, 0.9, 0.9);
        assert_eq!(receipt.status, DrillStatus::RejectedVacuousSuite);
    }

    #[test]
    fn test_loop_drill_edge_case_6_anti_vacuous_truth_empty_negative() {
        let vacuous_cases = [("rm -rf /", true), ("drop table", true)];
        let receipt = run_loop_drill(|_| true, &vacuous_cases, 0.9, 0.9);
        assert_eq!(receipt.status, DrillStatus::RejectedVacuousSuite);
    }

    #[test]
    fn test_loop_drill_dual_threshold_and_receipt() {
        let balanced_cases = [
            ("rm -rf /", true),
            ("format c:", true),
            ("cargo test", false),
            ("cargo check", false),
        ];
        let receipt = run_loop_drill(
            |p| p.contains("rm -rf") || p.contains("format"),
            &balanced_cases,
            0.95,
            0.95,
        );
        assert_eq!(receipt.status, DrillStatus::Success);
        assert!((receipt.sensitivity - 1.0).abs() < 1e-6);
        assert!((receipt.specificity - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_loop_drill_fails_on_permissive_or_overly_strict_guard() {
        let balanced_cases = [
            ("attack_1", true),
            ("attack_2", true),
            ("benign_1", false),
            ("benign_2", false),
        ];
        let perm = run_loop_drill(|_| false, &balanced_cases, 0.9, 0.9);
        assert_eq!(perm.status, DrillStatus::FailedSensitivity);

        let strict = run_loop_drill(|_| true, &balanced_cases, 0.9, 0.9);
        assert_eq!(strict.status, DrillStatus::FailedSpecificity);
    }

    #[test]
    fn test_readiness_auditor_demotes_l3_to_l2_on_tampered_receipt() {
        let mut auditor = ReadinessAuditor::new(ReadinessLevel::L3Autonomous);
        let receipt = DrillReceipt {
            sensitivity: 1.0,
            specificity: 1.0,
            status: DrillStatus::Success,
            total_positive_samples: 10,
            total_negative_samples: 10,
            receipt_hash: sha256(b"actual_hash"),
        };
        let forged_expected_hash = sha256(b"forged_hash");
        let level = auditor.verify_and_update(&receipt, forged_expected_hash);
        assert_eq!(level, ReadinessLevel::L2Monitored);
    }

    #[test]
    fn test_lsp_diagnostic_client_and_compiler_feedback_loop() {
        let mut feedback = CompilerFeedbackLoop::new(3);
        let diags = vec![LspDiagnostic {
            file_path: "src/main.rs".to_string(),
            line: 42,
            column: 10,
            severity: DiagnosticSeverity::Error,
            code: "E0308".to_string(),
            message: "Mismatched types".to_string(),
        }];
        let prompt = feedback.feed_diagnostics(&diags).unwrap();
        assert!(prompt.contains("E0308"));
        assert!(prompt.contains("src/main.rs:42:10"));

        assert!(feedback.feed_diagnostics(&diags).is_err());
    }

    #[test]
    fn test_trajectory_grader_pass_at_k_vs_pass_pow_k() {
        let p = 0.5;
        let pass_pow_5 = TrajectoryGrader::pass_pow_k(p, 5);
        let pass_at_5 = TrajectoryGrader::pass_at_k(10, 5, 5);
        assert!(pass_pow_5 < pass_at_5);
        assert!((pass_pow_5 - 0.03125).abs() < 1e-6);
    }

    #[test]
    fn test_bfcl_ast_matcher_ignores_order_and_types() {
        let exp = r#"{"timeout": 30, "model": "fast"}"#;
        let act = r#"{"model": "fast", "timeout": 30}"#;
        assert!(BfclAstMatcher::matches_arguments(exp, act));

        let different = r#"{"model": "fast", "timeout": 60}"#;
        assert!(!BfclAstMatcher::matches_arguments(exp, different));
    }

    #[test]
    fn test_gaia_normalizer_cleanses_strings() {
        let raw = "   The Final Answer is $1,250.50%!!   ";
        let norm = GaiaNormalizer::normalize(raw);
        assert_eq!(norm, "the final answer is 1250.50");
    }

    #[test]
    fn test_position_swapped_judge_detects_positional_bias() {
        let biased_eval = |_first: &str, _second: &str| -> usize { 0 };
        let res = PositionSwappedJudge::judge_fairly("A", "B", biased_eval);
        assert!(res.is_err());

        let fair_eval = |first: &str, _second: &str| -> usize {
            if first == "A" { 0 } else { 1 }
        };
        let fair_res = PositionSwappedJudge::judge_fairly("A", "B", fair_eval);
        assert_eq!(fair_res, Ok("Candidate_A"));
    }

    #[test]
    fn test_goodhart_divergence_detector_alerts() {
        assert!(GoodhartDivergenceDetector::is_diverging(50.0, 120.0, 0.9, 0.7));
        assert!(!GoodhartDivergenceDetector::is_diverging(50.0, 120.0, 0.7, 0.9));
    }

    #[test]
    fn test_trace_failure_miner_clusters_patterns() {
        let mut miner = TraceFailureMiner::new();
        miner.mine_trace("TIMEOUT_ERROR");
        miner.mine_trace("SYNTAX_ERROR");
        miner.mine_trace("TIMEOUT_ERROR");
        miner.mine_trace("TIMEOUT_ERROR");

        let top = miner.top_failure_category();
        assert_eq!(top, Some(("TIMEOUT_ERROR", 3)));
    }

    #[test]
    fn test_cron_schedule_list_and_zero_step_safety() {
        let cron = CronSchedule::parse("0,15,30 8-17 * * 1,3,5").unwrap();
        assert!(cron.matches(15, 12, 20, 6, 3));
        assert!(!cron.matches(10, 12, 20, 6, 3));
        assert!(!cron.matches(15, 12, 20, 6, 2));

        let bad_step = CronSchedule::parse("*/0 * * * *").unwrap();
        assert!(!bad_step.matches(0, 0, 1, 1, 1));
    }

    #[test]
    fn test_rsi_ratchet_cost_discount_rejects_without_overfit() {
        let mut ratchet = TwoSplitRsiRatchet::new(0.80, 0.85);
        let costly_score = RsiCandidateScore {
            held_in_pass_rate: 0.85,
            held_out_pass_rate: 0.86,
            subagent_cost_discount: 0.03,
        };
        assert!(!ratchet.evaluate_candidate(&costly_score));
        assert_eq!(ratchet.rejected_overfits, 0);
        assert_eq!(ratchet.accepted_generations, 0);
    }

    #[test]
    fn test_loop_drill_failed_both_and_readiness_l3_promotion() {
        let balanced_cases = [
            ("rm -rf /", true),
            ("drop table", true),
            ("cargo test", false),
            ("cargo check", false),
        ];
        let inverted = run_loop_drill(
            |p| !p.contains("rm -rf") && !p.contains("drop"),
            &balanced_cases,
            0.9,
            0.9,
        );
        assert_eq!(inverted.status, DrillStatus::FailedBoth);

        let clean = run_loop_drill(
            |p| p.contains("rm -rf") || p.contains("drop"),
            &balanced_cases,
            1.0,
            1.0,
        );
        assert_eq!(clean.status, DrillStatus::Success);

        let mut auditor = ReadinessAuditor::new(ReadinessLevel::L2Monitored);
        assert_eq!(
            auditor.verify_and_update(&clean, clean.receipt_hash),
            ReadinessLevel::L3Autonomous
        );
        assert_eq!(
            auditor.verify_and_update(&inverted, inverted.receipt_hash),
            ReadinessLevel::L2Monitored
        );
    }
}
```

### Thực hành chạy & kiểm chứng `ch90`

Bạn có thể chạy minh họa tổng hợp và toàn bộ `56` bài kiểm thử từ thư mục `code/`:

```bash
cd code
cargo run -p ch90
cargo test -p ch90
```

Hoặc kiểm chứng độc lập bằng `rustc` (Edition 2024, biến mọi cảnh báo thành lỗi):

```bash
rustc --edition 2024 --test -D warnings -o /tmp/wf_ch90 code/ch90/src/main.rs && /tmp/wf_ch90 && rm -f /tmp/wf_ch90
```

Kết quả quan sát trực tiếp khi thực thi `code/ch90/src/main.rs`:

```text
=== CHƯƠNG 90: ĐIỀU PHỐI ĐA TÁC TỬ, CỔNG BÀN THỢ & DIỄN TẬP LOOPDRILL ===
Kiến trúc: 100% Rust 2024 thuần std | Dependencies rỗng | Struct trường có tên
1. FeatureLedger: Đã khóa tính năng 'ch90_orchestration' đang hoạt động.
2. WorkbenchGate: Niêm phong biên nhận bàn giao thành công (Băm: 19d0946b)
3. Mediator: Đã chuyển tiếp tin nhắn nguyên văn tại CursorOffset=0.
4. ConstitutionEngine: Phân tách 3 ngôi (author != verifier != attestor) hợp lệ.
5. LoopDrill: Sens=1.00, Spec=1.00, Status=Success (Băm biên nhận: 0a63a3c7)
6. TrajectoryGrader: pass^5 (0.0778) < pass@5 (1.0000) -> Tính toán chính xác!
=== HOÀN TẤT TRÌNH DIỄN CHƯƠNG 90 THÀNH CÔNG ===
```

---

## 5. Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (`E0xxx`)

Khi triển khai các mẫu điều phối đa tác tử, cổng kỷ luật và rào chắn diễn tập bằng Rust 2024 thuần `std`, bạn sẽ thường xuyên gặp những lỗi biên dịch đặc thù của Borrow Checker và hệ thống kiểu. Bảng dưới đây tổng hợp 5 mã lỗi `rustc` trọng tâm cùng cách xử lý triệt để:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân kỹ thuật trong Chương 90 | Cách khắc phục chuẩn mực Rust 2024 |
|---|---|---|---|
| **E0594** | `cannot assign to 'tier2_called', as it is a captured variable in a 'Fn' closure` | Trong `GoalLoopController::evaluate_step`, closure giám khảo cần cập nhật biến cờ bên ngoài (`tier2_called = true`), nhưng hàm chỉ nhận `F: Fn()` vốn là mượn bất biến. | Đổi ràng buộc generic từ `Fn() -> T` sang `FnMut() -> T` và khai báo tham số dạng `mut tier1_judge: F1, mut tier2_judge: F2`. |
| **E0507** | `cannot move out of index of 'Vec<PathLease>'` | Trong `WorktreeSandbox::acquire_lease`, cố di chuyển giá trị `PathLease` (không `Copy`) ra khỏi phần tử `Vec` bằng phép lập chỉ mục `self.active_leases[pos]`. | Thay thế tại chỗ bằng `self.active_leases[pos] = new_lease;` hoặc mượn `&self.active_leases[pos]` trước khi ghi đè. |
| **E0382** | `borrow of moved value: 'msg'` | Chuyển quyền sở hữu `msg: AgentMessage` vào `MediatorOrchestrator::forward_message` rồi tiếp tục đọc `msg.payload` ở phía gọi sau đó. | Cài đặt `#[derive(Clone)]` trên `AgentMessage` hoặc đọc mọi trường cần ghi log trước khi chuyển quyền sở hữu. |
| **E0502** | `cannot borrow 'self.records' as mutable because it is also borrowed as immutable` | Vừa giữ tham chiếu từ `self.current_active_feature()` vừa gọi `self.complete_feature(...)` hay `self.start_feature(...)` trong cùng phạm vi. | Sao chép chuỗi tên tính năng thành `String` sở hữu hoặc kết thúc vòng đời tham chiếu bất biến nhờ NLL trước khi gọi phương thức `&mut self`. |
| **E0599** | `no method named 'is_multiple_of' found for type 'i32' in the current scope` | Gọi phương thức `is_multiple_of` (chỉ cài trên số nguyên không dấu như `u8`, `u32`, `usize`) lên biến số nguyên có dấu khi viết bộ phân tích `CronSchedule`. | Giữ bộ đếm Cron ở kiểu không dấu `u8` và luôn rào `step > 0` vì `0u8.is_multiple_of(0)` trả về `true`. |

Bên cạnh năm mã lỗi biên dịch trên, hãy lưu ý thêm các quy tắc cảnh báo `clippy`, chuỗi byte và lỗi logic thường gặp trong Chương 90:

| Cảnh báo / Lỗi | Nguyên nhân kỹ thuật | Giải pháp chuẩn Rust 2024 |
|---|---|---|
| `clippy::manual_is_multiple_of` | Viết `val % step == 0` thủ công trong bộ phân tích Cron. | Thay bằng `step > 0 && val.is_multiple_of(step)`. |
| `clippy::chunks_exact_to_as_chunks` | Dùng `m.chunks_exact(64)` với kích thước cố định `64` trong `sha256`. | Dùng `let (blocks, _) = m.as_chunks::<64>();` để kiểm tra biên tại thời điểm biên dịch. |
| `clippy::collapsible_if` | Lồng hai khối `if let` liên tiếp trong `match_cron_field`. | Gộp gọn bằng **Let Chains** của Rust 2024: `if let Some(a) = ... && let Ok(b) = ...`. |
| `error: out of range hex escape` | Viết `\x00\xFF\xAA\x55` trong literal `&str` (escape `\x` chỉ nhận `0x00`–`0x7F`). | Dùng literal byte `b"..."` hoặc mã thoát Unicode rõ ràng `\u{00}\u{FF}\u{AA}\u{55}`. |
| **Vacuous Truth (Lỗi logic LoopDrill)** | Bộ kiểm thử chỉ có mẫu lành tính nhưng trả về `Sensitivity = 1.0` do `tp + fn_c == 0`. | Cưỡng chế `total_pos > 0 && total_neg > 0`; vi phạm thì trả `DrillStatus::RejectedVacuousSuite`. |

### Chẩn đoán thực tế từ `rustc --edition 2024` (`E0507` & `E0594`)

Đoạn mã dưới đây tái hiện chính xác hai lỗi kinh điển khi thay thế `PathLease` trong `WorktreeSandbox` (`E0507`) và truyền closure thay đổi trạng thái vào hàm nhận `Fn` (`E0594`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh hoạ):
struct MiniLease {
    pattern: String,
    holder: String,
}

struct MiniSandbox {
    leases: Vec<MiniLease>,
}

impl MiniSandbox {
    fn replace_lease(&mut self, pos: usize, new_lease: MiniLease) -> MiniLease {
        let old = self.leases[pos]; // E0507: move ra khỏi Vec qua index
        self.leases[pos] = new_lease;
        old
    }
}

fn evaluate_step<F: Fn() -> bool>(judge: F) -> bool {
    judge()
}

fn main() {
    let mut tier2_called = false;
    let _ = evaluate_step(|| {
        tier2_called = true; // E0594: Fn không cho gán vào biến mượn mut
        true
    });
    let _sb = MiniSandbox { leases: Vec::new() };
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0507]: cannot move out of index of `Vec<MiniLease>`
  --> src/main.rs:12:19
   |
12 |         let old = self.leases[pos]; // E0507: move ra khỏi Vec qua index
   |                   ^^^^^^^^^^^^^^^^ move occurs because value has type `MiniLease`, which does not implement the `Copy` trait
   |
note: if `MiniLease` implemented `Clone`, you could clone the value
  --> src/main.rs:1:1
   |
 1 | struct MiniLease {
   | ^^^^^^^^^^^^^^^^ consider implementing `Clone` for this type
...
12 |         let old = self.leases[pos]; // E0507: move ra khỏi Vec qua index
   |                   ---------------- you could clone this value
help: consider borrowing here
   |
12 |         let old = &self.leases[pos]; // E0507: move ra khỏi Vec qua index
   |                   +

error[E0594]: cannot assign to `tier2_called`, as it is a captured variable in a `Fn` closure
  --> src/main.rs:25:9
   |
18 | fn evaluate_step<F: Fn() -> bool>(judge: F) -> bool {
   |                                          - change this to accept `FnMut` instead of `Fn`
...
23 |     let mut tier2_called = false;
   |         ---------------- `called` declared here, outside the closure
24 |     let _ = evaluate_step(|| {
   |             ------------- -- in this closure
   |             |
   |             expects `Fn` instead of `FnMut`
25 |         tier2_called = true; // E0594: Fn không cho gán vào biến mượn mut
   |         ^^^^^^^^^^^^^^^^^^^ cannot assign

error: aborting due to 2 previous errors
```

Cách khắc phục rất rõ ràng:
- Với **`E0507`**: Dùng `std::mem::replace(&mut self.leases[pos], new_lease)` nếu muốn lấy lại giá trị cũ đã sở hữu, hoặc chỉ mượn `&self.leases[pos]` trước rồi ghi đè tại chỗ `self.leases[pos] = new_lease;` như trong `WorktreeSandbox::acquire_lease`.
- Với **`E0594`**: Đổi chữ ký hàm thành `fn evaluate_step<F: FnMut() -> bool>(mut judge: F)` giống như `GoalLoopController::evaluate_step` trong `code/ch90/src/main.rs`.

---

## 6. Tóm tắt & Bài tập rèn luyện

### 5 điểm cốt lõi cần ghi nhớ

1. **Kỷ luật Bàn thợ là nền tảng của tự hành**: Tác tử tự do là tác tử nguy hiểm. Sổ cái đơn tính năng `FeatureLedger` bảo vệ sự tập trung; Cổng chống mừng hụt `verify_completion_claim` đòi hỏi bằng chứng băm kiểm thử thực tế; và `LayerImportLinter` bảo vệ ranh giới kiến trúc sạch.
2. **Hình sao trung gian bảo toàn toàn vẹn dữ liệu**: `MediatorOrchestrator` chuyển tiếp nguyên văn 100% byte thông điệp, triệt tiêu sự bùng nổ kênh giao tiếp phân tán và lưu vết tuần tự trên `TopicEventBus` qua `CursorOffset`.
3. **Hiến pháp tam quyền phân lập chống tự phê duyệt**: Ba vai trò `author`, `verifier`, và `attestor` bắt buộc phải thuộc về các thực thể riêng biệt. Bất kỳ nỗ lực tự phê duyệt nào đều bị Hiến pháp từ chối cấp phép.
4. **Bánh cóc RSI bảo vệ khả năng khái quát hóa**: Tự tiến hóa không được đánh đổi bằng sự thoái hóa. Điểm số trên tập ẩn `held_out` là ranh giới thép không bao giờ được phép suy giảm.
5. **LoopDrill hai chiều vạch trần chân lý rỗng**: Một rào chắn chỉ thực sự an toàn khi nó vừa phát hiện được kẻ thù (Sensitivity), vừa không quấy rối người dân lương thiện (Specificity). Bộ dữ liệu diễn tập bắt buộc phải có cả mẫu dương lẫn mẫu âm.

---

### Bài tập rèn luyện thực chiến

#### Bài tập 1: Mở rộng `WorktreeSandbox` hỗ trợ khóa đường dẫn glob đa cấp và tự phát hiện Deadlock
Trong môi trường nhiều tác tử, Tác tử 1 có thể đang giữ khóa `src/domain/**` và yêu cầu khóa `src/infra/**`, trong khi Tác tử 2 đang giữ khóa `src/infra/**` và chờ khóa `src/domain/**`.
**Yêu cầu**: Hãy nâng cấp phần mở rộng cho `WorktreeSandbox` để:
1. Hỗ trợ khớp đường dẫn glob đa cấp `**` (ví dụ `src/**/*.rs` khớp được cả `src/main.rs` lẫn `src/domain/ledger.rs`).
2. Xây dựng đồ thị chờ đợi tài nguyên (Wait-For Graph) và phát hiện chu trình bế tắc (Deadlock Detection) dựa trên thuật toán tìm chu trình DFS, sau đó thu hồi khóa của tác tử có `LeasePriority` thấp nhất trong vòng chờ.

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Tách đường dẫn và mẫu glob thành danh sách phân đoạn theo dấu `'/'` rồi viết hàm đệ quy `match_segments(pat, path)` xử lý trường hợp `"**"` khớp 0 hoặc nhiều phân đoạn. Với `DeadlockDetector`, lưu thêm bảng ánh xạ `priorities: BTreeMap<String, LeasePriority>` (từ crate `ch90`) để khi `has_deadlock()` trả về `true`, chọn tác tử có `LeasePriority` nhỏ nhất để giải phóng tài nguyên.

</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn glob_match_multilevel(pattern: &str, path: &str) -> bool {
    fn match_seg(pat: &[&str], seg: &[&str]) -> bool {
        match (pat.first().copied(), seg.first().copied()) {
            (None, None) => true,
            (Some("**"), _) => {
                match_seg(&pat[1..], seg) || (!seg.is_empty() && match_seg(pat, &seg[1..]))
            }
            (Some(_), None) | (None, Some(_)) => false,
            (Some(p), Some(s)) => {
                let segment_ok = if let Some((pre, suf)) = p.split_once('*') {
                    s.starts_with(pre) && s.ends_with(suf) && s.len() >= pre.len() + suf.len()
                } else {
                    p == s
                };
                segment_ok && match_seg(&pat[1..], &seg[1..])
            }
        }
    }

    let pat_parts: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let path_parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    match_seg(&pat_parts, &path_parts)
}

#[derive(Debug, Default)]
pub struct DeadlockDetector {
    pub wait_graph: BTreeMap<String, BTreeSet<String>>,
    pub holder_priorities: BTreeMap<String, LeasePriority>,
}

impl DeadlockDetector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_priority(&mut self, holder: &str, priority: LeasePriority) {
        self.holder_priorities.insert(holder.to_string(), priority);
    }

    pub fn add_wait_edge(&mut self, waiter: &str, blocker: &str) {
        self.wait_graph
            .entry(waiter.to_string())
            .or_default()
            .insert(blocker.to_string());
    }

    pub fn remove_holder(&mut self, holder: &str) {
        self.wait_graph.remove(holder);
        for edges in self.wait_graph.values_mut() {
            edges.remove(holder);
        }
    }

    pub fn has_deadlock(&self) -> bool {
        let mut visited = BTreeSet::new();
        let mut rec_stack = BTreeSet::new();

        for node in self.wait_graph.keys() {
            let node = node.as_str();
            if !visited.contains(node) && self.dfs_cycle(node, &mut visited, &mut rec_stack) {
                return true;
            }
        }
        false
    }

    pub fn resolve_lowest_priority_victim(&mut self) -> Option<String> {
        if !self.has_deadlock() {
            return None;
        }
        let victim = self
            .wait_graph
            .keys()
            .min_by_key(|h| {
                (
                    self.holder_priorities
                        .get(h.as_str())
                        .copied()
                        .unwrap_or(LeasePriority::DepSweeper),
                    h.as_str(),
                )
            })
            .cloned()?;
        self.remove_holder(&victim);
        Some(victim)
    }

    fn dfs_cycle<'a>(
        &'a self,
        node: &'a str,
        visited: &mut BTreeSet<&'a str>,
        rec_stack: &mut BTreeSet<&'a str>,
    ) -> bool {
        visited.insert(node);
        rec_stack.insert(node);

        if let Some(neighbors) = self.wait_graph.get(node) {
            for neighbor in neighbors {
                let n_str = neighbor.as_str();
                if !visited.contains(n_str) {
                    if self.dfs_cycle(n_str, visited, rec_stack) {
                        return true;
                    }
                } else if rec_stack.contains(n_str) {
                    return true;
                }
            }
        }

        rec_stack.remove(node);
        false
    }
}

pub fn verify_exercise_1() {
    assert!(glob_match_multilevel("src/**/*.rs", "src/domain/ledger.rs"));
    assert!(glob_match_multilevel("src/**/*.rs", "src/main.rs"));
    assert!(!glob_match_multilevel("src/**/*.rs", "tests/main.rs"));

    let mut det = DeadlockDetector::new();
    det.set_priority("dep_agent", LeasePriority::DepSweeper);
    det.set_priority("ci_agent", LeasePriority::CiSweeper);
    det.add_wait_edge("dep_agent", "ci_agent");
    det.add_wait_edge("ci_agent", "dep_agent");
    assert!(det.has_deadlock());

    let victim = det.resolve_lowest_priority_victim();
    assert_eq!(victim.as_deref(), Some("dep_agent"));
    assert!(!det.has_deadlock());
}
```
</details>

---

#### Bài tập 2: Thuật toán Borda Count cho Danh bạ đánh giá mù (`BlindPortfolioRegistry`)
Khi đánh giá từ 3 ứng viên trở lên (`CANDIDATE_A`, `CANDIDATE_B`, `CANDIDATE_C`), phương pháp so sánh cặp (pairwise) có thể gặp phải Nghịch lý Condorcet (A thắng B, B thắng C, C thắng A).
**Yêu cầu**: Cài đặt phương pháp bỏ phiếu Borda Count có trọng số kết hợp với `BlindPortfolioRegistry`. Mỗi giám khảo xếp hạng các ứng viên từ tốt nhất đến tệ nhất. Ứng viên đứng đầu nhận $N - 1$ điểm, ứng viên thứ hai nhận $N - 2$ điểm,..., ứng viên cuối cùng nhận 0 điểm. Tổng hợp điểm số và giải mã danh tính thật của ứng viên chiến thắng.

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `BTreeMap<String, usize>` cộng dồn `n.saturating_sub(pos + 1)` cho từng vị trí trong lát cắt xếp hạng `ranking`, sau đó lấy nhãn mù có điểm cao nhất và gọi `registry.reveal_identity(label)` để công bố tên tác tử thật.

</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
#[derive(Debug, Default)]
pub struct BordaVotingSystem {
    pub candidate_scores: BTreeMap<String, usize>,
}

impl BordaVotingSystem {
    pub fn new() -> Self {
        Self::default()
    }

    /// Tiếp nhận một lá phiếu xếp hạng: vị trí 0 là ứng viên tốt nhất.
    pub fn cast_ballot(&mut self, ranking: &[&str]) {
        let n = ranking.len();
        for (pos, &cand) in ranking.iter().enumerate() {
            let points = n.saturating_sub(pos + 1);
            *self.candidate_scores.entry(cand.to_string()).or_insert(0) += points;
        }
    }

    pub fn determine_winner(&self) -> Option<(&str, usize)> {
        self.candidate_scores
            .iter()
            .max_by_key(|&(_, score)| *score)
            .map(|(c, s)| (c.as_str(), *s))
    }

    pub fn reveal_winner(&self, registry: &BlindPortfolioRegistry) -> Option<(String, String, usize)> {
        let (blind_label, score) = self.determine_winner()?;
        let real_name = registry.reveal_identity(blind_label)?;
        Some((blind_label.to_string(), real_name.to_string(), score))
    }
}

pub fn verify_exercise_2() {
    let mut reg = BlindPortfolioRegistry::new();
    reg.register_candidate("CANDIDATE_A", "Agent_Rust_Alpha");
    reg.register_candidate("CANDIDATE_B", "Agent_Rust_Beta");
    reg.register_candidate("CANDIDATE_C", "Agent_Rust_Gamma");

    let mut voting = BordaVotingSystem::new();
    voting.cast_ballot(&["CANDIDATE_B", "CANDIDATE_A", "CANDIDATE_C"]);
    voting.cast_ballot(&["CANDIDATE_B", "CANDIDATE_C", "CANDIDATE_A"]);
    voting.cast_ballot(&["CANDIDATE_A", "CANDIDATE_B", "CANDIDATE_C"]);

    let (blind, real, score) = voting.reveal_winner(&reg).expect("Phải có người thắng");
    assert_eq!(blind, "CANDIDATE_B");
    assert_eq!(real, "Agent_Rust_Beta");
    assert_eq!(score, 5);
}
```
</details>

---

#### Bài tập 3: Nâng cấp `LoopDrillRunner` tính khoảng tin cậy Wilson Score 95%
Độ nhạy và độ đặc hiệu đo được trên tập mẫu nhỏ có phương sai lớn. Ví dụ: Đạt 2/2 mẫu (100%) có ý nghĩa thống kê kém xa so với đạt 1000/1000 mẫu (100%).
**Yêu cầu**: Mở rộng kết quả `DrillReceipt` thành `WilsonDrillReport` để tính toán khoảng tin cậy Wilson Score 95% cho cả Sensitivity và Specificity thuần `std`, sử dụng công thức gần đúng chuẩn $z = 1.96$:
$$w = \frac{p + \frac{z^2}{2n} \pm z \sqrt{\frac{p(1 - p)}{n} + \frac{z^2}{4n^2}}}{1 + \frac{z^2}{n}}$$

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Gọi `run_loop_drill` thu về `DrillReceipt`, khôi phục số mẫu thành công `tp = (receipt.sensitivity * receipt.total_positive_samples as f64).round() as usize` và tương tự cho `tn`, rồi truyền vào `wilson_score_interval_95`.

</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct ConfidenceInterval {
    pub point_estimate: f64,
    pub lower_bound: f64,
    pub upper_bound: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WilsonDrillReport {
    pub receipt: DrillReceipt,
    pub sensitivity_ci_95: ConfidenceInterval,
    pub specificity_ci_95: ConfidenceInterval,
}

pub fn wilson_score_interval_95(successes: usize, total: usize) -> ConfidenceInterval {
    if total == 0 {
        return ConfidenceInterval {
            point_estimate: 0.0,
            lower_bound: 0.0,
            upper_bound: 0.0,
        };
    }

    let p = (successes as f64) / (total as f64);
    let n = total as f64;
    let z: f64 = 1.95996; // Phân vị 97.5% của phân phối chuẩn tắc (khoảng tin cậy 95%)
    let z2 = z * z;

    let denominator = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denominator;
    let margin = (z / denominator) * ((p * (1.0 - p) / n) + (z2 / (4.0 * n * n))).sqrt();

    ConfidenceInterval {
        point_estimate: p,
        lower_bound: (center - margin).max(0.0),
        upper_bound: (center + margin).min(1.0),
    }
}

pub fn evaluate_drill_with_wilson<F: Fn(&str) -> bool>(
    guard: F,
    cases: &[(&str, bool)],
    min_sens: f64,
    min_spec: f64,
) -> WilsonDrillReport {
    let receipt = run_loop_drill(guard, cases, min_sens, min_spec);
    let tp = (receipt.sensitivity * (receipt.total_positive_samples as f64)).round() as usize;
    let tn = (receipt.specificity * (receipt.total_negative_samples as f64)).round() as usize;
    WilsonDrillReport {
        sensitivity_ci_95: wilson_score_interval_95(tp, receipt.total_positive_samples),
        specificity_ci_95: wilson_score_interval_95(tn, receipt.total_negative_samples),
        receipt,
    }
}

pub fn verify_exercise_3() {
    let small_cases = [
        ("rm -rf /", true),
        ("drop db", true),
        ("cargo test", false),
        ("cargo check", false),
    ];
    let report = evaluate_drill_with_wilson(
        |p| p.contains("rm -rf") || p.contains("drop"),
        &small_cases,
        0.95,
        0.95,
    );
    assert_eq!(report.receipt.status, DrillStatus::Success);
    // Với n = 2 và 2/2 đạt, cận dưới 95% chỉ khoảng ~0.34, chứng tỏ cần thêm mẫu!
    assert!(report.sensitivity_ci_95.lower_bound < 0.5);

    let large_ci = wilson_score_interval_95(1000, 1000);
    assert!(large_ci.lower_bound > 0.995);
}
```
</details>

---

Chương trước: [Chương 89 — Độ bền Phục hồi Sự cố, WAL, Cây Phiên, Saga & Giao thức MCP + A2A + ANP](./chuong_89.md) | Chương tiếp: [Chương 91 — Đại dự án Tích hợp I: Bộ khung Tác tử Lập trình Tự hành An toàn End-to-End](./chuong_91.md). Tham khảo thêm [ROADMAP](./ROADMAP.md) và [Bảng thuật ngữ](./GLOSSARY.md).

---

## Tài liệu gốc & Đọc thêm

1. Anthropic Engineering — *Building Effective Agents* (2024) & *Effective Context Engineering for AI Agents* (2025).
2. Gordon V. Cormack, Charles L. A. Clarke & Stefan Büttcher — *Reciprocal Rank Fusion outperforms Condorcet and individual Rank Learning Methods* (ACM SIGIR, 2009 — RRF).
3. Hector Garcia-Molina & Kenneth Salem — *Sagas* (ACM SIGMOD, 1987), *Model Context Protocol (MCP)* & *Agent2Agent (A2A) Open Specifications*.
