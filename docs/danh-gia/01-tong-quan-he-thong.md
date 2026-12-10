# Tài liệu 1 — Báo cáo tổng quan hệ thống

Dự án: **context-engine** · Phiên bản phân tích: commit `7039b49` (09/12/2026) · Giai đoạn phân tích: 1
Quy ước: **[XN]** Đã xác nhận · **[NĐ]** Nhận định · **[GĐ]** Giả định · **[CĐTT]** Chưa đủ thông tin.

---

## 1. Mục tiêu và bài toán

**Bài toán (theo `openspec/.../proposal.md`) [XN]:** trợ lý lập trình Claude Code chỉ tìm mã bằng grep/glob/đọc tệp. Cách này kém khi:
- câu hỏi viết bằng ngôn ngữ tự nhiên ("refund được xử lý ở đâu?");
- không biết từ khoá chính xác;
- câu trả lời nằm rải rác trong nhiều repo microservice (ai gọi `POST /refunds`?).

Các giải pháp có sẵn hoặc gửi mã lên dịch vụ ngoài, hoặc là sản phẩm đóng. Dự án đặt mục tiêu làm một **công cụ chạy hoàn toàn trên máy**, không gọi API bên ngoài khi vận hành.

**Hệ thống làm gì (một câu):** lập chỉ mục mã nguồn của các repo git, rồi trả lời câu hỏi "đoạn code nào liên quan" bằng danh sách vị trí (repo, tệp, dòng) được xếp hạng, phục vụ cho Claude Code qua giao thức MCP.

> **Giải thích thuật ngữ**
> - **MCP (Model Context Protocol):** chuẩn để trợ lý AI gọi "công cụ" bên ngoài, tương tự một API.
> - **Lập chỉ mục (index):** đọc trước toàn bộ mã, cắt thành đoạn và lưu dưới dạng tra cứu nhanh, giống mục lục của một cuốn sách.
> - **BM25:** thuật toán xếp hạng theo từ khoá, giống công cụ tìm kiếm truyền thống.
> - **Embedding / tìm theo nghĩa:** chuyển đoạn mã và câu hỏi thành vector số, để tìm được đoạn "cùng nghĩa" dù không trùng từ.

## 2. Phạm vi và đối tượng sử dụng

| Mục | Nội dung | Mức |
|---|---|---|
| Người dùng trực tiếp | Trợ lý Claude Code, chạy trên máy lập trình viên | [XN] |
| Người vận hành | Chính lập trình viên đó: cài, thêm repo, chạy daemon qua dòng lệnh | [XN] |
| Số người dùng | Một máy, một người. Daemon chỉ nghe `127.0.0.1`, không có xác thực | [XN] `config.py:28` |
| Dữ liệu đầu vào | Repo git cục bộ. Chỉ mã nguồn; tài liệu (md, txt, pdf, docx) bị loại | [XN] `config.py:83` |
| Ngôn ngữ câu hỏi | Tiếng Anh. Từ tiếng Việt bị loại khỏi văn bản được lập chỉ mục | [XN] `config.py:88` |
| Ngôn ngữ lập trình | Nhiều loại được tìm theo từ khoá. **Chỉ Java** được phân tích cú pháp đầy đủ (symbol, đồ thị gọi hàm, route HTTP) | [XN] `config.py:43` |
| Máy mục tiêu | Thiết kế: máy A (CPU, ≥32 GB), máy B (GPU 16 GB). Đo thực tế: M1 Pro 16 GB; máy B được "miễn" | [XN] `design.md`, `phase8-gate.md` |

**Ý nghĩa quản lý [NĐ]:** đây là **công cụ hỗ trợ năng suất lập trình**, không phải hệ thống nghiệp vụ. Vì vậy các tiêu chí thông thường (người dùng, phân quyền, phiên đăng nhập, sao lưu dữ liệu nghiệp vụ) chỉ áp dụng một phần. Rủi ro chính nằm ở **độ chính xác tìm kiếm, khả năng mở rộng theo quy mô mã nguồn và an toàn của máy lập trình viên**.

## 3. Các phân hệ và chức năng chính

| # | Phân hệ | Chức năng | Điểm vào | Mức |
|---|---|---|---|---|
| 1 | Quản lý repo | Thêm, xoá, liệt kê repo (lưu trong `config.toml`) | CLI `repo add/remove/list` | [XN] `cli.py:39-53` |
| 2 | Lập chỉ mục tăng dần | Quét 5 giây/lần, chỉ xử lý tệp thay đổi, mỗi tệp một giao dịch | Luồng `indexer` | [XN] `ingest/sync.py:133` |
| 3 | Cắt đoạn mã | Java theo cấu trúc cú pháp (tree-sitter); OpenAPI theo endpoint; ngôn ngữ khác theo cửa sổ 60 dòng | Gọi từ (2) | [XN] `ingest/chunk/`, `config.py:40-43` |
| 4 | Embedding nền | Tính vector cho đoạn mới, lưu bộ đệm theo nội dung (không tính lại khi không đổi) | Luồng `embedder` | [XN] `ingest/embed.py:64` |
| 5 | Đồ thị mã | Symbol, quan hệ gọi/kế thừa/import, route HTTP phía server (JAX-RS, OpenAPI) và phía client | Gọi từ (2) | [XN] `ingest/graph.py`, `routes.py`, `resolve.py` |
| 6 | Tìm kiếm lai | BM25 + vector + symbol, hợp nhất RRF, gom theo tệp, cắt theo ngân sách 16.000 ký tự | Công cụ MCP `search` | [XN] `server/tools/search.py` |
| 7 | Truy vấn đồ thị | Ai gọi/bị gọi, ai kế thừa; server và client của một route | Công cụ MCP `related` | [XN] `server/tools/related.py` |
| 8 | Trạng thái | Số tệp, đoạn, đoạn đã có vector, lần quét cuối, lỗi | MCP `index_status`, CLI `status` | [XN] |
| 9 | Vận hành | `serve`, `reindex`, `download-models` | CLI | [XN] `cli.py` |
| 10 | Bộ đánh giá | Bộ câu hỏi chuẩn, chạy Claude có/không có engine, chấm điểm | `eval/*.py` (không thuộc sản phẩm) | [XN] |
| — | Rerank (sắp xếp lại bằng mô hình thứ hai) | Có mã, **tắt mặc định** vì không đạt gate phase 7 | `retrieve/rerank.py` | [XN] `config.py:77`, README |

*Lưu ý: tìm thấy mã của một chức năng chưa có nghĩa chức năng đó chạy đúng. Hành vi từng chức năng sẽ được kiểm chứng ở giai đoạn 3 (luồng) và giai đoạn 6 (kiểm thử).*

## 4. Công nghệ và nền tảng [XN `pyproject.toml`, `uv.lock`]

| Lớp | Công nghệ | Vai trò | Giấy phép (theo tài liệu dự án) |
|---|---|---|---|
| Ngôn ngữ | Python 3.14 (bản rất mới) | Toàn bộ mã | PSF |
| Quản lý gói | uv | Cài đặt, khoá phiên bản | — |
| CSDL | SQLite (WAL, FTS5) — đi kèm Python | Chỉ mục + bộ đệm vector | Public domain |
| Phân tích cú pháp | tree-sitter, tree-sitter-language-pack | Cắt đoạn Java, đồ thị | MIT |
| AI cục bộ | onnxruntime, tokenizers, numpy | Chạy mô hình embedding | MIT / Apache-2.0 / BSD |
| Mô hình | Qwen3-Embedding-0.6B int8 (~600 MB) | Vector ngữ nghĩa (thắng bake-off phase 4) | Apache-2.0 *(repo ONNX không khai báo, xem README)* |
| Giao tiếp | mcp 2.x, uvicorn | Máy chủ MCP qua HTTP | MIT / BSD |
| Tải mô hình | huggingface-hub | Chỉ dùng trong `download-models` | Apache-2.0 |
| Kiểm thử | pytest | 47 test | MIT |

**Ghi chú [NĐ]:**
- Python 3.14 mới phát hành, nên một số thư viện có thể chưa có bản dựng sẵn. Thiết kế đã nêu phương án lùi về 3.13.
- Theo `phase8-gate.md`, lệnh `uv tool install` bỏ qua `uv.lock`, nên bản cài cho người dùng có thể khác phiên bản thư viện với bản đã kiểm thử (đã ghi nhận một trường hợp: tree-sitter-language-pack 2.1.0 so với 2.0.0).

## 5. Tổ chức tổng thể dự án

```
context-engine/
├── src/context_engine/   mã sản phẩm (~2.600 dòng), 7 package phân tầng
├── tests/                47 test pytest, cấu trúc soi gương src/
├── eval/                 bộ đánh giá (không phát hành cùng sản phẩm) + 139 tệp kết quả
├── openspec/             đề xuất, thiết kế (D1–D15), danh sách nhiệm vụ, 6 đặc tả
├── models/               mô hình đã tải (3,7 GB, không đưa vào git)
├── README.md             hướng dẫn cài đặt, vận hành, xử lý sự cố
└── CLAUDE.md             quy ước kiến trúc + lệnh kiểm tra tự động
~/.context-engine/        dữ liệu chạy: config.toml, index.db, embed-cache.db, daemon.log, index.lock
```

**Quy trình phát triển [XN từ `proposal.md`, `tasks.md`, `eval/results/`]:** dự án chia theo pha 0–5, 7, 8 (không có pha 6). Mỗi pha phải qua "gate" đo trên bộ câu hỏi chuẩn mới được sang pha sau. Đã có báo cáo gate cho pha 1, 2, 3, 4, 5, 7, 8. Toàn bộ dự án được làm trong 3 ngày (07–09/12/2026), 12 commit.

## 6. Kết quả nhà thầu công bố (chưa kiểm chứng độc lập)

Trích `eval/results/SUMMARY.md` (tệp **chưa commit**). Bộ SmartPort 60 câu, mỗi câu chạy 1 lần:

| Chỉ số | Sonnet, không engine | Sonnet + engine | Opus, không engine | Opus + engine |
|---|---|---|---|---|
| Tỉ lệ tìm đúng tệp trong 10 kết quả đầu (R@10) | 0,858 | 0,950 | 0,842 | 0,983 |
| Thời gian trung vị | 14,9 s | 5,7 s | 21,8 s | 8,8 s |
| Token / câu | 297.723 | 122.212 (−59%) | 362.540 | 159.004 (−56%) |
| Đường dẫn bịa (tệp không tồn tại) | 27 | 1 | 48 | 4 |

**Đánh giá sơ bộ [NĐ]:**
- Kết quả rất tích cực và nhất quán giữa hai mô hình.
- Tuy vậy, có bốn hạn chế:
  - bộ câu hỏi do phía dự án soạn;
  - mỗi câu chỉ chạy 1 lần (kết quả AI dao động giữa các lần chạy);
  - corpus nhỏ: khoảng 1.550 tệp và 2.000 đoạn mã, trong khi bối cảnh dự án nêu là ">1 triệu dòng";
  - không thể chạy lại vì corpus không có trong repo.
- Vì vậy chưa nên dùng các số này làm căn cứ nghiệm thu mà chưa đo lặp lại, đo độc lập (xem tài liệu 8 và 10).

## 7. Tóm tắt cho Chủ đầu tư

| Câu hỏi | Trả lời ngắn | Mức |
|---|---|---|
| Hệ thống đã có đủ các chức năng chính chưa? | Có mã cho 9/9 phân hệ dự kiến (trừ rerank, bị tắt có chủ đích). Chưa kiểm chứng hành vi | [XN] mã; [CĐTT] hành vi |
| Có chạy được không? | 47 test qua; nhà thầu có báo cáo cài đặt mới → lập chỉ mục → truy vấn trên máy A | [XN] test; [CĐTT] chưa tự chạy daemon |
| Có đúng phạm vi ban đầu không? | Phạm vi đã **thu hẹp**: bỏ tài liệu docx/pdf, chỉ tiếng Anh, chỉ Java phân tích sâu, miễn máy GPU | [XN] — cần chủ đầu tư xác nhận |
| Có rủi ro lớn chưa được đo? | Quy mô: mới đo ~2.000 đoạn, mục tiêu có thể gấp 50–100 lần | [NĐ] — xem tài liệu 2, mục 7 |
| Có an toàn không? | Chỉ nghe localhost, không gửi mã ra ngoài khi chạy. Chưa có xác thực (chủ ý) | [XN] — đánh giá sâu ở tài liệu 7 |
