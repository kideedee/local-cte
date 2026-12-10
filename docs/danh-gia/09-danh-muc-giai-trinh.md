# Tài liệu 9 — Danh mục vấn đề cần nhà thầu giải trình

Dự án: **context-engine** · Commit `7039b49` · Giai đoạn phân tích: 7 · Ngày: 10/12/2026

**Cách dùng:** gửi cho nhà thầu, yêu cầu trả lời bằng văn bản theo từng mã. Mỗi câu trả lời gồm:
- (a) giải trình;
- (b) bằng chứng: tệp, commit, số đo;
- (c) cam kết xử lý và thời hạn, nếu có.

Cột "Tham chiếu" trỏ tới tài liệu đánh giá chứa phân tích chi tiết.

Mức ưu tiên:
- **P1** — ảnh hưởng nghiệm thu hoặc an toàn, cần trả lời trước nghiệm thu.
- **P2** — cần xử lý hoặc có kế hoạch.
- **P3** — làm rõ, cải tiến.

---

## A. Phạm vi và căn cứ nghiệm thu

| Mã | Ưu tiên | Câu hỏi | Tham chiếu |
|---|---|---|---|
| A1 | P1 | Cung cấp hợp đồng, đề bài hoặc yêu cầu gốc. Các gate trong `design.md` D15 ghi "proposed defaults; user confirms": đã có văn bản xác nhận của chủ đầu tư chưa? | TL0 §2 |
| A2 | P1 | Các quyết định thu hẹp phạm vi ngày 09/12/2026 do ai phê duyệt, có biên bản không? Gồm: (1) bỏ lập chỉ mục tài liệu docx/pdf/md, (2) chỉ câu hỏi tiếng Anh, loại từ tiếng Việt khỏi chỉ mục, (3) chỉ Java được phân tích cú pháp và đồ thị, (4) miễn kiểm máy B (GPU) | TL1 §2, TL4 §2.2 |
| A3 | P1 | Thiết kế đặt máy A "CPU, ≥ 32 GB"; mọi số đo chạy trên M1 Pro 16 GB. Cấu hình máy người dùng thật là gì? | TL0 §2 |
| A4 | P1 | Bối cảnh dự án nêu kho mã ">1M dòng, nhiều repo". Quy mô thật của kho mã sẽ dùng là bao nhiêu (số repo, tệp, dòng)? Corpus đo chỉ ~1.550 tệp / ~2.000 đoạn | TL2 K1 |
| A5 | P2 | Hệ điều hành của người dùng? Hệ thống dùng `fcntl`, không chạy trên Windows | TL2 K5 |

## B. Khả năng mở rộng và hiệu năng

| Mã | Ưu tiên | Câu hỏi | Tham chiếu |
|---|---|---|---|
| B1 | P1 | Embedding đo được ~2,3 đoạn/s trên CPU. Với kho thật (ước 50–150 nghìn đoạn), thời gian embedding lần đầu là bao nhiêu? Có đạt gate "≤ 4 h" không? Đề nghị đo thực tế | TL2 K2, TL8 §3 |
| B2 | P1 | Độ trễ `search` và RAM khi ma trận vector cỡ 100 nghìn đoạn? Ma trận dựng lại toàn bộ sau mỗi thay đổi (chú thích mã: "fine up to ~100k chunks") | TL2 K3, `retrieve/semantic.py:30` |
| B3 | P2 | Mỗi lượt quét có thay đổi đều tính lại **toàn bộ** route mọi repo (`resolve_routes`); mỗi lượt embedding đọc toàn bộ bảng chunk và đọc lại tệp. Chi phí ở quy mô lớn? Có kế hoạch làm tăng dần? | TL3 M6, M7 |
| B4 | P2 | Lượt quét đầu sau khởi động đọc và hash mọi tệp. Thời gian trên kho thật? | TL5 L4 |
| B5 | P3 | Tệp Java được phân tích cú pháp 2–3 lần mỗi lần lập chỉ mục. Có tối ưu không? | TL3 M8 |

## C. Lỗi và chức năng chưa đúng đặc tả

| Mã | Ưu tiên | Câu hỏi | Tham chiếu |
|---|---|---|---|
| C1 | P1 | `index_status.unparsed_files` luôn trả `[]` (gán cứng), trong khi `specs/mcp-server/spec.md` yêu cầu danh sách tệp + lý do, tối đa 100. Vì sao? Khi nào làm? | TL3 M3, TL6 §8 |
| C2 | P1 | `path_glob` được hiểu khác nhau giữa nhánh BM25/symbol (SQLite GLOB) và nhánh vector (`glob_re`). Đã tái hiện: `path_glob="RefundApi.java"` trả 0 kết quả. Hành vi đúng là gì? Bổ sung test | TL3 M1, TL5 T4 |
| C3 | P2 | Trong lúc `reindex`, `search` trả kết quả từ chỉ mục dở dang mà `status.indexing` vẫn `false` (đã tái hiện). Spec yêu cầu `indexing = true` khi có lượt quét/lập chỉ mục | TL5 L5, TL6 §8 |
| C4 | P2 | `status.stale` là một cờ chung, không cho biết repo nào lỗi; CLI `status` không hiện lỗi repo | TL6 §8, TL5 L9 |
| C5 | P3 | `_` trong từ khoá thành ký tự đại diện của LIKE (đã tái hiện) | TL3 M2 |
| C6 | P3 | Trường `locator?` trong spec chưa có. Bỏ khỏi spec hay sẽ làm? | TL6 §8 |
| C7 | P3 | Bảng `repos` được tạo nhưng không dùng; `POLL_CPU_LIMIT` chỉ là ngưỡng của một lần đo (không phải cơ chế chạy). Đề nghị xoá hoặc ghi rõ | TL3 M4, M5 |
| C8 | P3 | `_tag_rows` gán cứng grammar `java`; thêm ngôn ngữ mới cần sửa mã ở đâu? | TL3 M12 |

## D. Độ chính xác và bằng chứng đo

| Mã | Ưu tiên | Câu hỏi | Tham chiếu |
|---|---|---|---|
| D1 | P1 | Bộ câu hỏi chuẩn (41 + 60 câu) do ai soạn, ai duyệt đáp án? Mỗi câu chạy 1 lần: đề nghị chạy lặp (≥ 3 lần) để có khoảng tin cậy, hoặc cho phép chủ đầu tư chạy với bộ câu hỏi độc lập | TL1 §6, TL8 §1 |
| D2 | P1 | Trên dữ liệu thật, 72% route client không xác định được phương thức HTTP và 37% không tính được đường dẫn. Kết quả 1,0/1,0 của gate 5 đo trên mẫu do nhà thầu chọn. Đề nghị đo trên mẫu chọn ngẫu nhiên | TL6 §5 |
| D3 | P2 | Corpus đo không có tệp OpenAPI. Nhánh `kind="api"` đã được kiểm trên dữ liệu thật nào? | TL6 §2.1 |
| D4 | P2 | Đề nghị commit 7 tệp kết quả cuối (`SUMMARY.md`, `engine-final*`) và cung cấp quyền truy cập corpus để đo lại | TL0 §1 |
| D5 | P2 | Mẫu 30 đoạn của gate 2 do nhà thầu tự chấm, gồm cả markdown nay đã ngoài phạm vi. Đề nghị lấy lại mẫu theo phạm vi mới | TL8 §1 |
| D6 | P3 | Tìm `refund` không khớp `refunds` (không stemming). Khi chưa có vector (đang build), độ phủ giảm bao nhiêu? | TL5 §0 |

## E. Bảo mật

| Mã | Ưu tiên | Câu hỏi | Tham chiếu |
|---|---|---|---|
| E1 | P1 | Tệp cấu hình chứa mật khẩu (`.properties`, `.env*`) được lập chỉ mục và **trả nguyên văn** trong `snippet` (đã tái hiện với giá trị giả). Tệp `.env` chưa commit, chưa ignore cũng bị lập chỉ mục. Kế hoạch loại trừ/che giá trị? | TL7 §3.1 |
| E2 | P1 | Grammar tree-sitter có thể tự tải qua mạng lúc daemon chạy (chính `phase2-gate.md` ghi nhận). Có trái cam kết "chỉ `download-models` dùng mạng" không? Đề nghị bằng chứng chạy hoàn toàn offline | TL3 M10, TL7 S4 |
| E3 | P2 | `~/.context-engine` và `index.db` (chứa toàn văn mã) có quyền đọc cho mọi người dùng trên máy (755/644) | TL7 §3.2 |
| E4 | P2 | Lớp chặn DNS-rebinding/Origin/CSRF hoàn toàn dựa vào mặc định của thư viện `mcp`, không có test hồi quy | TL7 §2 |
| E5 | P2 | Không có checksum cho mô hình tải về; `uv tool install` bỏ qua `uv.lock`. Đã quét lỗ hổng phụ thuộc chưa? | TL7 §6 |
| E6 | P2 | Mô hình Qwen3 ONNX lấy từ repo cộng đồng không khai báo giấy phép. Đánh giá pháp lý? | TL7 §6 |
| E7 | P3 | Vector của repo đã gỡ còn trong `embed-cache.db` tới 30 ngày. Có cần tuỳ chọn xoá ngay? | TL7 §3.3 |

## F. Vận hành và bàn giao

| Mã | Ưu tiên | Câu hỏi | Tham chiếu |
|---|---|---|---|
| F1 | P2 | Không có CI. Kế hoạch chạy test tự động cho mỗi thay đổi? | TL8 §2 |
| F2 | P2 | Thiếu test cho daemon (phủ 28%), `index_status`, `related` tầng công cụ, CLI, `path_glob`, mã 421/403 | TL8 §2.1 |
| F3 | P2 | Quy trình phát hành, đánh số phiên bản, nâng cấp cho người dùng? Ai hỗ trợ sau bàn giao? | TL2 §5 |
| F4 | P3 | Không xoay vòng log; không timeout cho `git` và cho lời gọi công cụ | TL6 §7, TL7 C5 |
| F5 | P3 | Hướng dẫn chuyển máy và sao lưu `config.toml`, `embed-cache.db` | TL6 §6 |
| F6 | P3 | Cập nhật tài liệu lỗi thời: `design.md` ("không pytest"), ví dụ tiếng Việt trong spec, `proposal.md` (docx/pdf) | TL8 §2.2 |

---

**Tổng hợp:** 37 mục, gồm 12 P1, 15 P2, 10 P3. Các mục P1 nhóm A và D là điều kiện để có căn cứ nghiệm thu. B1, B2, E1, E2 là rủi ro kỹ thuật lớn nhất.
