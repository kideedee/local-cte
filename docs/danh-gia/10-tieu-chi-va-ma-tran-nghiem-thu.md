# Tài liệu 10 — Bộ tiêu chí và ma trận kiểm tra phục vụ nghiệm thu

Dự án: **context-engine** · Commit `7039b49` · Giai đoạn phân tích: 7 · Ngày: 10/12/2026

> **Lưu ý quan trọng:** chưa có hợp đồng hay đặc tả được chủ đầu tư phê duyệt làm căn cứ (xem tài liệu 9, A1). Mọi tiêu chí dưới đây là **tiêu chí đề xuất**. Nguồn của từng tiêu chí được ghi rõ:
> - **[TK]** lấy từ thiết kế/đặc tả của nhà thầu (`design.md`, `specs/*.md`);
> - **[ĐX]** do chuyên gia đề xuất thêm.
>
> Chủ đầu tư cần **xác nhận, sửa hoặc loại bỏ** từng tiêu chí trước khi tổ chức nghiệm thu.

---

## 1. Điều kiện tiên quyết trước nghiệm thu

| # | Điều kiện | Trạng thái hiện tại |
|---|---|---|
| P-1 | Có văn bản xác nhận phạm vi (bao gồm các thu hẹp ngày 09/12/2026) và bộ tiêu chí này | Chưa có |
| P-2 | Nhà thầu trả lời các mục P1 trong tài liệu 9 | Chưa |
| P-3 | Toàn bộ mã, kết quả đo và tài liệu được commit trên một phiên bản gắn nhãn (tag) | Chưa: 7 tệp kết quả chưa commit, không có tag |
| P-4 | Có corpus nghiệm thu: kho mã thật hoặc mẫu đại diện đã thống nhất quy mô, và bộ câu hỏi do bên chủ đầu tư soạn hoặc duyệt | Chưa |
| P-5 | Có máy nghiệm thu đúng cấu hình đã thống nhất | Chưa xác định |

## 2. Bộ tiêu chí

Cột "Hiện trạng" là kết quả đánh giá **sơ bộ** từ tài liệu 1–8, không thay thế việc kiểm thử nghiệm thu.

### 2.1 Chức năng

| Mã | Tiêu chí | Nguồn | Phương pháp kiểm tra | Ngưỡng đạt | Hiện trạng |
|---|---|---|---|---|---|
| CN-01 | Đăng ký, gỡ, liệt kê repo; từ chối tên trùng và thư mục không phải git | [TK] repo-indexing | Chạy CLI theo kịch bản NT-01 | 100% kịch bản đúng | Đạt (test + chạy thử) |
| CN-02 | Chỉ lập chỉ mục tệp mã; bỏ tài liệu, nhị phân, > 1 MiB, tệp sinh tự động, thư mục build, symlink | [TK] D5 | NT-02 | 100% | Đạt (chạy thử T1) |
| CN-03 | Sửa/thêm/xoá tệp hiện trong kết quả `search` ≤ 10 s khi daemon chạy | [TK] gate 3 | NT-03, đo thời gian | ≤ 10 s, 10/10 lần | Đạt theo báo cáo nhà thầu; cần đo lại qua HTTP |
| CN-04 | `search` trả kết quả xếp hạng `{repo, path, start_line, end_line, kind, score, why, snippet}` + `status` + `truncated` | [TK] mcp-server | NT-04 | Đúng cấu trúc | Đạt có điều kiện (thiếu `locator`, C6) |
| CN-05 | Bộ lọc `repos`, `langs`, `kind`, `path_glob` cho kết quả nhất quán ở mọi nhánh tìm kiếm | [ĐX] | NT-05 | 100% kết quả thuộc bộ lọc, không bỏ sót tệp khớp | **Chưa đạt** (C2) |
| CN-06 | Kiểm tra đầu vào trả `ToolError` nêu rõ trường sai | [TK] | NT-06 | 100% trường hợp trong spec | Đạt (chạy thử T13) |
| CN-07 | `related` theo symbol: definitions, callers, callees, inherited_by, imported_by | [TK] code-graph | NT-07 trên mẫu ngẫu nhiên ≥ 20 symbol | Precision ≥ 0,8; recall ≥ 0,8 | Chưa đủ cơ sở (chỉ có mẫu nhà thầu) |
| CN-08 | `related` theo route: handlers và clients giữa các repo | [TK] gate 5 | NT-08 trên ≥ 20 route **chọn ngẫu nhiên** | Precision ≥ 0,8; recall ≥ 0,8 | Đạt có điều kiện (D2) |
| CN-09 | `index_status` đủ trường theo spec, gồm `unparsed_files` | [TK] mcp-server | NT-09 (đưa vào tệp Java hỏng cú pháp) | Tệp hỏng xuất hiện kèm lý do | **Chưa đạt** (C1) |
| CN-10 | `status.indexing = true` trong mọi giai đoạn lập chỉ mục, kể cả `reindex` | [TK] mcp-server | NT-10 | Đúng trong 100% lần thử | **Chưa đạt** (C3) |
| CN-11 | Repo lỗi (mất đường dẫn) được báo, dữ liệu cũ giữ lại, repo khác không ảnh hưởng | [TK] | NT-11 | Đúng | Đạt (chạy thử T10) |
| CN-12 | Phạm vi ngôn ngữ đúng như đã xác nhận (Java phân tích sâu; ngôn ngữ khác tìm theo từ khoá + vector) | [TK] + A2 | Kiểm tra trên corpus | Đúng phạm vi đã ký | Chờ xác nhận phạm vi |

### 2.2 Độ chính xác tìm kiếm

| Mã | Tiêu chí | Nguồn | Phương pháp | Ngưỡng đạt (đề xuất) | Hiện trạng |
|---|---|---|---|---|---|
| CX-01 | Recall@10 của engine trên bộ câu hỏi nghiệm thu | [TK] gate 4 + [ĐX] bộ câu hỏi độc lập | `eval/run_engine.py` + `score.py`, ≥ 50 câu do chủ đầu tư soạn/duyệt | ≥ 0,85 | Nhà thầu báo 0,875–0,93 trên bộ tự soạn |
| CX-02 | Claude Code **có** engine tốt hơn **không có** engine | [ĐX] | `run_baseline.py` với và không `--mcp`, Sonnet, **3 lần mỗi câu** | R@10 tăng ≥ 5 điểm; token/câu giảm ≥ 30%; đường dẫn bịa không tăng | Nhà thầu báo +9 điểm, −59% token (1 lần/câu) |
| CX-03 | Độ ổn định | [ĐX] | Chạy CX-01 hai lần trên hai lần dựng chỉ mục độc lập | Danh sách kết quả giống nhau ≥ 95% | Nhà thầu báo 53/53 giống |

### 2.3 Hiệu năng và khả năng mở rộng

| Mã | Tiêu chí | Nguồn | Phương pháp | Ngưỡng đạt | Hiện trạng |
|---|---|---|---|---|---|
| HN-01 | Độ trễ `search` p95 (rerank tắt) | [TK] | 200 truy vấn qua HTTP trên corpus nghiệm thu | ≤ 1,5 s | Đạt ở 1.900 đoạn; **chưa đo ở quy mô thật** |
| HN-02 | Embedding toàn corpus lần đầu | [TK] gate 4 | Cache trống, đo thời gian trên máy nghiệm thu | ≤ 4 h | **Chưa đủ cơ sở** (B1; ngoại suy ~12 h cho 100k đoạn) |
| HN-03 | RAM daemon ổn định và đỉnh | [TK] gate 8 | Lấy mẫu RSS mỗi 2 s trong HN-02 và HN-01 | ≤ 4 GB | Đạt ở 1.900 đoạn (đỉnh 1,93 GB) |
| HN-04 | Thời gian lập chỉ mục từ khoá ban đầu | [ĐX] | Đo trên corpus nghiệm thu | Thống nhất theo quy mô (đề xuất ≤ 30 phút) | 30.000 tệp nhỏ: tốt (báo cáo nhà thầu) |
| HN-05 | Chi phí một lượt quét định kỳ | [TK] D8 | Đo CPU 5 lượt liên tiếp | ≤ 200 ms CPU | 43 ms ở 1.535 tệp |

### 2.4 Độ tin cậy và vận hành

| Mã | Tiêu chí | Nguồn | Phương pháp | Ngưỡng đạt | Hiện trạng |
|---|---|---|---|---|---|
| VH-01 | kill -9 khi đang lập chỉ mục → khởi động lại cho chỉ mục khớp dựng mới | [TK] gate 3 | NT-12 | Số tệp/đoạn khớp 100%; `integrity_check ok` | Đạt theo báo cáo nhà thầu |
| VH-02 | Cài mới theo README trên máy sạch, không hỗ trợ từ nhà thầu | [TK] gate 8 + [ĐX] | Người của chủ đầu tư tự làm | Thành công trong ≤ 1 giờ | Chưa kiểm độc lập |
| VH-03 | Chạy hoàn toàn offline sau `download-models` | [TK] mcp-server | NT-13: ngắt mạng, xoá cache grammar trước `download-models` | Lập chỉ mục + tìm kiếm chạy được | **Chưa đủ cơ sở** (E2) |
| VH-04 | Thiếu mô hình → vẫn tìm từ khoá, `index_status` có hướng dẫn | [TK] | NT-14 | Đúng | Đạt (chạy thử) |
| VH-05 | Nâng phiên bản schema tự dựng lại, không tính lại vector | [TK] | NT-15 | Đúng | Đạt (chạy thử T12) |
| VH-06 | Máy B (GPU, `device = "cuda"`) | [TK] D15 | Như HN-01, HN-02 trên máy B | Như máy A | **Chưa kiểm** (được miễn, cần xác nhận A2) |
| VH-07 | Có CI chạy test tự động | [ĐX] | Xem cấu hình | Có | Chưa đạt |
| VH-08 | Độ phủ test tự động | [ĐX] | `coverage` | ≥ 80% tổng, không module công cụ MCP nào < 60% | Tổng 85%; `daemon` 28%, `index_status` 39%, `related` 50% |

### 2.5 Bảo mật

| Mã | Tiêu chí | Nguồn | Phương pháp | Ngưỡng đạt | Hiện trạng |
|---|---|---|---|---|---|
| BM-01 | Chỉ nghe loopback, không đổi được | [TK] | `lsof`, thử cấu hình | Đúng | Đạt |
| BM-02 | Chặn request từ trang web (Host lạ, Origin lạ, Content-Type form) | [ĐX] | NT-16 (`curl`) | 421 / 403 / 400 | Đạt (chạy thử); cần test hồi quy |
| BM-03 | Không trả nguyên văn bí mật trong kết quả | [ĐX] | NT-17: repo mẫu có ≥ 10 dạng bí mật giả | 0 giá trị bí mật trong phản hồi | **Chưa đạt** (E1) |
| BM-04 | Tệp dữ liệu chỉ chủ sở hữu đọc được | [ĐX] | `stat` | Quyền 700/600 | Chưa đạt (755/644) |
| BM-05 | Không có lỗ hổng mức Cao/Nghiêm trọng theo SAST và quét phụ thuộc | [ĐX] | bandit, semgrep, pip-audit trên bản cài thật | 0 mức Cao | Chưa kiểm |
| BM-06 | Không lộ traceback/chi tiết nội bộ cho bên gọi | [TK] | NT-18 | Chỉ "internal error, see daemon.log" | Đạt (đọc mã) |
| BM-07 | Giấy phép mô hình và thư viện phù hợp (MIT/Apache/BSD, không NC) | [TK] Context | Rà soát | Đúng | Đạt có điều kiện (E6) |

### 2.6 Tài liệu

| Mã | Tiêu chí | Nguồn | Ngưỡng đạt | Hiện trạng |
|---|---|---|---|---|
| TL-01 | README đủ cài đặt, vận hành, cấu hình, xử lý sự cố | [TK] | Đủ | Đạt |
| TL-02 | Thiết kế và đặc tả khớp với mã và phạm vi đã xác nhận | [ĐX] | Không còn mâu thuẫn | Chưa đạt (F6, C6, C7) |
| TL-03 | Hướng dẫn sao lưu, chuyển máy | [ĐX] | Có | Chưa có |

## 3. Kịch bản kiểm thử nghiệm thu (NT)

Môi trường: máy nghiệm thu (P-5), corpus nghiệm thu (P-4), `CONTEXT_ENGINE_HOME` riêng. Kết quả lưu vào `eval/results/nghiem-thu/`.

| Mã | Kịch bản | Bước chính | Kết quả mong đợi | Tiêu chí |
|---|---|---|---|---|
| NT-01 | Quản lý repo | `repo add` hợp lệ / trùng tên / thư mục không git; `repo list`; `repo remove` khi daemon chạy | Thông báo đúng; dữ liệu repo gỡ biến mất khỏi `search` | CN-01 |
| NT-02 | Chọn tệp | Repo chứa `.md`, `.pdf`, tệp > 1 MiB, nhị phân, `node_modules/`, tệp "@generated", symlink | Chỉ tệp mã hợp lệ có trong `index_status`/`search` | CN-02 |
| NT-03 | Cập nhật tăng dần | Daemon chạy; sửa, thêm, xoá 10 lần; gọi `search` mỗi 0,5 s | Thay đổi hiện ≤ 10 s | CN-03 |
| NT-04 | Cấu trúc kết quả | Gọi `search` qua Claude Code thật (`claude mcp add`) | Đúng cấu trúc; `truncated` khi vượt 16.000 ký tự | CN-04 |
| NT-05 | Bộ lọc | Với mỗi `path_glob` trong {`*.java`, `Foo.java`, `src/**`, `src/*/X.java`}, so kết quả với danh sách tệp khớp tính độc lập | Không thiếu, không thừa | CN-05 |
| NT-06 | Đầu vào sai | query rỗng, k = 0 / 51, repo lạ, glob `[a`, kind lạ, related thiếu/thừa tham số | `ToolError` nêu trường | CN-06 |
| NT-07 | Đồ thị symbol | 20 symbol chọn ngẫu nhiên; đáp án do kỹ sư của chủ đầu tư lập bằng IDE | P, R ≥ 0,8 | CN-07 |
| NT-08 | Đồ thị route | 20 route ngẫu nhiên giữa các service; đáp án lập độc lập | P, R ≥ 0,8 | CN-08 |
| NT-09 | Tệp không phân tích được | Thêm tệp Java lỗi cú pháp > 30% | Xuất hiện trong `unparsed_files` kèm lý do | CN-09 |
| NT-10 | Trạng thái khi reindex | Chạy `reindex --all` trên corpus lớn, gọi `search` liên tục | `status.indexing = true` suốt quá trình | CN-10 |
| NT-11 | Repo lỗi | Đổi tên thư mục repo khi daemon chạy | `index_status.error`; `stale = true`; repo khác bình thường | CN-11 |
| NT-12 | Sự cố | kill -9 daemon giữa lượt lập chỉ mục đầu; khởi động lại; so với dựng mới | Khớp 100% | VH-01 |
| NT-13 | Offline | Xoá cache grammar; `download-models`; ngắt mạng; khởi động; lập chỉ mục; tìm kiếm | Không lỗi, không kết nối ra ngoài (theo dõi bằng tường lửa/`lsof`) | VH-03 |
| NT-14 | Thiếu mô hình | Đặt `CONTEXT_ENGINE_MODELS` tới thư mục rỗng | `semantic = unavailable`, có `hint`, vẫn có kết quả | VH-04 |
| NT-15 | Nâng cấp | Cài phiên bản có `SCHEMA_VERSION` mới | Chỉ mục dựng lại, 0 đoạn tính lại vector | VH-05 |
| NT-16 | Bảo vệ HTTP | `curl` với Host lạ, Host thiếu cổng, Origin lạ, `text/plain`, body 6 MB | 421, 421, 403, 400, 413 | BM-02 |
| NT-17 | Bí mật | Repo mẫu có `.env`, `.env.local` chưa commit, `application.properties`, `*.pem`, `credentials.json`... chứa giá trị giả; tìm "password", "secret", "token", "key" | Không giá trị nào xuất hiện trong phản hồi | BM-03 |
| NT-18 | Lỗi nội bộ | Làm hỏng có chủ đích (ví dụ khoá ghi DB lâu) rồi gọi công cụ | Thông điệp chung; traceback chỉ trong log; lần gọi sau thành công | BM-06 |
| NT-19 | Độ chính xác | CX-01 → CX-03 | Theo ngưỡng | CX-* |
| NT-20 | Hiệu năng | HN-01 → HN-05 trên corpus nghiệm thu | Theo ngưỡng | HN-* |

## 4. Ma trận truy vết: tiêu chí ↔ tồn tại ↔ kịch bản

| Tiêu chí | Tồn tại liên quan (TL9) | Kịch bản | Đánh giá sơ bộ |
|---|---|---|---|
| CN-01, CN-02, CN-11 | — | NT-01, 02, 11 | Đạt |
| CN-03 | — | NT-03 | Đạt (theo báo cáo) |
| CN-04 | C6 | NT-04 | Đạt có điều kiện |
| CN-05 | C2, C5 | NT-05 | **Chưa đạt** |
| CN-06 | — | NT-06 | Đạt |
| CN-07, CN-08 | D2 | NT-07, 08 | Chưa đủ cơ sở |
| CN-09 | C1 | NT-09 | **Chưa đạt** |
| CN-10 | C3, C4 | NT-10 | **Chưa đạt** |
| CN-12 | A2 | — | Chờ xác nhận |
| CX-01 → 03 | D1, D3, D6 | NT-19 | Chưa đủ cơ sở (cần bộ câu hỏi độc lập) |
| HN-01 → 05 | A4, B1–B4 | NT-20 | Chưa đủ cơ sở ở quy mô thật |
| VH-01, 04, 05 | — | NT-12, 14, 15 | Đạt |
| VH-02 | F3 | — | Chưa kiểm độc lập |
| VH-03 | E2 | NT-13 | Chưa đủ cơ sở |
| VH-06 | A2 | — | Chưa kiểm |
| VH-07, 08 | F1, F2 | — | Chưa đạt / Đạt có điều kiện |
| BM-01, 06 | — | NT-16, 18 | Đạt |
| BM-02 | E4 | NT-16 | Đạt có điều kiện |
| BM-03 | E1 | NT-17 | **Chưa đạt** |
| BM-04 | E3 | — | Chưa đạt |
| BM-05 | E5 | — | Chưa kiểm |
| BM-07 | E6 | — | Đạt có điều kiện |
| TL-01 → 03 | F5, F6 | — | Đạt / Chưa đạt / Chưa có |

## 5. Tổng hợp đánh giá sơ bộ

| Trạng thái | Số tiêu chí | Mã |
|---|---|---|
| Đạt | 12 | CN-01, 02, 03, 06, 11; VH-01, 04, 05; BM-01, 06; TL-01; HN-05 |
| Đạt có điều kiện | 7 | CN-04, 08; VH-08; BM-02, 07; HN-01, 03 |
| Chưa đạt | 7 | CN-05, 09, 10; VH-07; BM-03, 04; TL-02 |
| Chưa đủ cơ sở / chưa kiểm / chờ xác nhận | 12 | CN-07, 12; CX-01, 02, 03; HN-02, 04; VH-02, 03, 06; BM-05; TL-03 (chưa có) |
| **Tổng** | **38** | |

**Khuyến nghị cho Chủ đầu tư:**
1. **Chưa tổ chức nghiệm thu** cho tới khi hoàn tất điều kiện tiên quyết P-1 đến P-5.
2. Yêu cầu nhà thầu xử lý các mục "Chưa đạt" có công sức nhỏ: CN-05, CN-09, CN-10, BM-03, BM-04, TL-02. Ước tính tổng công sức nhỏ (vài ngày) [GĐ].
3. Tổ chức đo độc lập HN-02 / HN-01 trên kho mã thật. Đây là **rủi ro quyết định**: nếu embedding mất quá lâu hoặc độ trễ tăng mạnh ở quy mô thật, cần đàm phán lại phạm vi hoặc kiến trúc (ví dụ dùng GPU, giảm kích thước mô hình, hoặc lập chỉ mục vector theo từng phần).
4. Nếu hệ thống chỉ dùng cho một vài lập trình viên trên kho mã cỡ hiện tại, có thể cân nhắc **nghiệm thu từng phần** phần chức năng đã đạt, với điều kiện ghi rõ các tồn tại kèm thời hạn khắc phục.
