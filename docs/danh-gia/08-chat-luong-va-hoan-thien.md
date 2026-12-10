# Tài liệu 8 — Báo cáo đánh giá chất lượng và mức độ hoàn thiện

Dự án: **context-engine** · Commit `7039b49` · Giai đoạn phân tích: 6 · Ngày: 10/12/2026
Quy ước: **[XN]** Đã xác nhận (đọc mã/tài liệu) · **[CT]** Tôi đã chạy/đo · **[NT]** Số liệu do nhà thầu tự đo (chưa kiểm chứng độc lập) · **[NĐ]** Nhận định · **[GĐ]** Giả định · **[CĐTT]** Chưa đủ thông tin.

---

## 1. Đối chiếu các gate (design.md D15) với bằng chứng

Các gate là **tiêu chí do nhà thầu đề xuất** ("proposed defaults; user confirms"). Tôi chưa thấy văn bản xác nhận của chủ đầu tư. Bảng dưới đây chỉ kiểm tra xem báo cáo của nhà thầu có khớp với gate không. Đây **không phải** nghiệm thu.

| Pha | Gate | Bằng chứng (`eval/results/`) | Số đo [NT] | Đánh giá |
|---|---|---|---|---|
| 0 | Baseline nhanh 10 câu × Sonnet | `baseline-quick*.md` | Có | Đạt. Baseline đầy đủ (task 0.10) **chưa chạy**, chỉ chạy khi chủ đầu tư yêu cầu |
| 1 | Claude Code gọi được `search` qua MCP; ghi nhận số đo | `phase1-gate.md` | Có | Đạt |
| 2 | ≥ 28/30 đoạn cắt đúng; Recall@10 ≥ pha 1 | `phase2-gate.md`, `phase2-chunks-sample.md` | 28/30; R@10 tăng | Đạt có điều kiện: nhà thầu **tự chấm**, đề nghị chủ đầu tư kiểm tra lại danh sách. Mẫu gồm cả markdown, nay đã ngoài phạm vi |
| 3 | Sửa/thêm/xoá hiện trong ≤ 10 s; kill -9 → dựng lại nhất quán | `phase3-gate.md` | ≤ 10 s; kill -9 khi đang lập 30.000 tệp → khớp hoàn toàn với dựng mới, `integrity_check ok` | Đạt. [CT] tôi xác nhận độc lập phần sửa/xoá (tài liệu 5, T7–T8) |
| 4 | Recall@10 lai ≥ pha 2 + 5 điểm; embedding toàn corpus ≤ 4 h; p95 ≤ 1,5 s | `phase4-gate.md`, `phase4-bakeoff.md` | 0,870 (+15 điểm); 13,7 phút cho 1.925 đoạn; p95 0,25 s | Đạt **trên corpus 1.925 đoạn**. "Toàn corpus" ở đây là corpus đo, không phải kho >1M dòng trong bối cảnh dự án (K1, K2) |
| 5 | `related` precision ≥ 0,8 và recall ≥ 0,8 trên ≥ 10 route | `phase5-gate.md`, `phase5-routes.md` | 1,000 / 1,000 (26 route); SmartPort 33 route 1,0 | Đạt có điều kiện: mẫu do nhà thầu chọn. [CT] dữ liệu thật có 72% client không rõ phương thức, 37% không tính được đường dẫn (tài liệu 6) |
| 7 | MRR tăng so với pha 5, p95 ≤ 3 s, phản hồi ≤ 16.000 ký tự | `phase7-gate.md`; test `test_search_text_sent_to_client_fits_budget` | MRR 0,706 → 0,742; p95 0,2 s | Đạt. Rerank bị tắt đúng quy tắc D10 (không đạt +3 điểm) |
| 8 | Cài mới → lập chỉ mục → truy vấn trên máy A (và B); RSS ≤ 4 GB | `phase8-gate.md` | Đạt trên M1 Pro 16 GB; RSS đỉnh 1,93 GB (sau khi giảm batch từ 16 xuống 4; trước đó 4,84 GB — vượt) | Đạt có điều kiện: **máy B chưa kiểm**; máy đo (16 GB) khác cấu hình thiết kế (≥ 32 GB) — số đo ở máy yếu hơn nên vẫn có ý nghĩa |

**[NĐ] Nhận xét chung về cách làm của nhà thầu:**
- Báo cáo trung thực ở mức đáng ghi nhận. Ví dụ: tự ghi "RSS 4,84 GB FAILS the 4 GB limit" rồi sửa; ghi rõ "Numbers do NOT match phase 7 exactly… I did not tune anything to hide it"; ghi máy B "unverified".
- Điểm yếu: mọi số đo do một bên tự thực hiện, bộ câu hỏi tự soạn (41 câu Java; 60 câu SmartPort do người dùng viết), phần lớn chạy 1 lần.

## 2. Mức độ đầy đủ của kiểm thử

### 2.1 Độ phủ mã [CT]

Chạy `coverage run -m pytest` ngày 10/12/2026: **47 test pass, độ phủ câu lệnh 85%** (1.488 câu lệnh, 223 chưa chạy).

| Nhóm | Độ phủ | Phần chưa được test đáng chú ý |
|---|---|---|
| `store/`, `text.py`, `sources/` | 87–100% | — |
| `ingest/chunk`, `graph`, `routes`, `select` | 95–100% | — |
| `ingest/sync.py` | 78% | `poll_forever`, nhánh lỗi không lường trước |
| `ingest/embed.py` | 69% | `embed_forever` (vòng lặp nền) |
| `ingest/resolve.py` | 83% | Nhánh biểu thức lỗi |
| `retrieve/*` | 82–100% | Nhánh lỗi mô hình trong `fusion` |
| `embedding.py` | 69% | Nạp mô hình thật (test dùng mô hình giả) |
| `cli.py` | 51% | `serve`, `status`, `download-models`, `repo add/list` |
| `server/daemon.py` | **28%** | Khởi động, kiểm tra cổng, lifespan |
| `server/tools/index_status.py` / `related.py` | **39% / 50%** | Gần như không có test ở tầng công cụ |

### 2.2 Đối chiếu test với đặc tả

Đặc tả có **60 kịch bản** (`#### Scenario`) trong 6 capability. 47 test tự động bao phủ chủ yếu phần lõi. Phần còn lại được nhà thầu kiểm bằng tay và ghi trong báo cáo gate.

| Capability | Kịch bản | Có test tự động | Kiểm tay trong gate [NT] | Chưa có bằng chứng |
|---|---|---|---|---|
| repo-indexing | 12 | Sửa/thêm/xoá, ghi trong lúc đọc, override, repo lỗi, khoá, BM25 sau sửa | kill -9 | — |
| code-chunking | 7 | Java nhỏ/lớn/lỗi, cửa sổ dòng, OpenAPI | Mẫu 30 đoạn | — |
| hybrid-retrieval | 13 | RRF, hoà điểm, dedupe, ngân sách, rerank, bộ lọc vector | Recall, p95 | **Bộ lọc `path_glob` ở nhánh BM25/symbol (lỗi M1 lọt qua vì không có test)** |
| code-graph | 5 | Route, hằng số, callers/callees, client template | 26 + 33 route | — |
| mcp-server | 9 | Đăng ký công cụ, ngân sách | Cổng bận, kết nối Claude Code | **Kiểm tra đầu vào `search`/`related`** (tôi đã chạy tay, đạt — tài liệu 5 T13); `unparsed_files` (M3); ngắt mạng |
| eval-harness | 14 | Không có test pytest | Chạy thực tế | Không kiểm (công cụ nội bộ) |

**[NĐ] Đánh giá:**
- Chất lượng test tốt ở chỗ: test hành vi thật (SQLite thật, git thật trong thư mục tạm), có test hồi quy cho lỗi đã sửa (BM25 drift, hoà điểm, khoá repo remove).
- Thiếu: test tầng HTTP/daemon, test bảo mật (421/403), test `path_glob`, test CLI đầy đủ.
- **Không có CI**: test chỉ chạy khi lập trình viên nhớ chạy.
- `design.md` vẫn ghi "không có pytest" — tài liệu lỗi thời.

## 3. Đánh giá chất lượng và vận hành

| Tiêu chí | Hiện trạng | Bằng chứng | Kết quả |
|---|---|---|---|
| **Khả năng triển khai** | `uv tool install .` + `download-models` + `repo add` + `serve`; README đầy đủ, có xử lý sự cố, mẫu dịch vụ hệ thống | [XN] README; [NT] cài mới trong `/tmp` mất 76 s | Đạt có điều kiện: bỏ qua `uv.lock` khi cài; chỉ macOS/Linux; không có gói phát hành có phiên bản |
| **Khả năng mở rộng — lập chỉ mục từ khoá** | 30.000 tệp lập chỉ mục được, tốc độ ~1.400 tệp/s [NT, suy từ 11.173 tệp trong 8 s] | `phase3-gate.md` | Đạt có điều kiện: tệp mẫu nhỏ, không phải mã thật |
| **Khả năng mở rộng — vector** | ~2,3 đoạn/s trên CPU; ma trận RAM dựng lại toàn bộ khi có thay đổi; đường dẫn "toàn bộ bảng" ở M6/M7 | [NT] `phase4-gate.md`; [XN] mã | **Chưa đủ cơ sở**: ngoại suy 100k đoạn ≈ 12 giờ [GĐ], vượt gate 4 h |
| **Hiệu năng truy vấn** | p50 ~0,1 s, p95 0,13–0,25 s trên ~1.900 đoạn | [NT] gate 4, 7, 8 | Đạt ở quy mô đã đo |
| **Chi phí quét định kỳ** | 43–44 ms CPU mỗi lượt trên 1.535 tệp; nhà thầu kết luận không cần lùi chu kỳ | [NT] `phase3-gate.md` | Đạt ở quy mô đã đo. Điều chỉnh nhận định M4: hằng số `POLL_CPU_LIMIT` là ngưỡng **đo một lần**, không phải cơ chế chạy; nên ghi rõ hoặc xoá |
| **Khả năng chịu lỗi** | Giao dịch theo tệp, WAL, flock tự nhả; lỗi từng repo cô lập; mất mô hình → vẫn tìm từ khoá | [XN], [CT] T10, [NT] kill -9 | Đạt. Tồn tại: reindex không báo trạng thái (K8) |
| **Giám sát, ghi log** | `daemon.log` + `index_status`; không metric, không xoay vòng log; CLI `status` không hiện lỗi repo | [XN] | Đạt có điều kiện (đủ cho công cụ cá nhân) |
| **Sao lưu, phục hồi** | Chỉ mục dựng lại được; `embed-cache.db` tốn thời gian tính lại; `config.toml` không sao lưu | Tài liệu 6 §6 | Đạt có điều kiện |
| **Khả năng bảo trì** | Mã ~2.600 dòng, phân tầng, quy ước có lệnh kiểm tra, docstring đầy đủ, 85% phủ test; 12 commit lớn trong 3 ngày | [XN][CT] | Đạt. Rủi ro: một tác giả, commit gộp nhiều thay đổi, logic dày đặc |
| **Khả năng nâng cấp** | Đổi schema tự dựng lại; vector giữ qua nâng cấp | [XN][CT] T12 | Đạt |
| **Mức độ đầy đủ kiểm thử** | Mục 2 | [CT] | Đạt có điều kiện |

## 4. Mức độ hoàn thiện theo chức năng

| # | Chức năng | Mức hoàn thiện [NĐ] | Ghi chú |
|---|---|---|---|
| F1–F2 | Quản lý repo, chọn tệp | 95% | Thiếu lọc tệp bí mật (S5) |
| F3 | Cắt đoạn | 90% | Chỉ Java theo cú pháp (đúng phạm vi đã thu hẹp) |
| F4 | Đồng bộ tăng dần | 90% | Reindex không báo trạng thái (K8) |
| F5 | Embedding nền | 85% | Chưa chứng minh ở quy mô lớn |
| F6–F7 | Đồ thị, route | 80% | Chỉ Java/JAX-RS; độ phủ client trên dữ liệu thật thấp |
| F8 | `search` | 90% | Lỗi `path_glob` (M1) |
| F9 | Rerank | Hoàn thành, tắt có căn cứ | — |
| F10 | `related` | 90% | — |
| F11 | `index_status` | 75% | `unparsed_files` chưa làm (M3); `indexing` không phản ánh reindex |
| F12–F13 | Tải mô hình, daemon | 90% | Chưa thử ngắt mạng (M10); chưa có checksum |

*Tỉ lệ % là ước lượng của chuyên gia để hỗ trợ ra quyết định, không phải số đo.*

**Đánh giá tổng thể [NĐ]:** hệ thống ở mức **sản phẩm thử nghiệm hoàn chỉnh (MVP chất lượng tốt)** cho một lập trình viên trên một kho mã cỡ vài nghìn tệp. Chưa đủ bằng chứng để kết luận dùng được cho kho mã cỡ triệu dòng hay cho triển khai rộng trong tổ chức.

## 5. Các tồn tại xếp theo ưu tiên xử lý

| Ưu tiên | Mã | Tồn tại | Ảnh hưởng | Công sức ước tính [GĐ] |
|---|---|---|---|---|
| 1 | K1/K2 | Chưa đo quy mô lớn (vector) | Có thể không dùng được trên kho thật | Đo: 1–2 ngày máy chạy |
| 2 | S5 | Bí mật trong repo bị trả nguyên văn | Rò rỉ thông tin xác thực | Nhỏ (danh sách loại trừ + che giá trị) |
| 3 | M1 | `path_glob` không nhất quán | Kết quả lọc sai | Nhỏ |
| 4 | M3 | `unparsed_files` chưa làm | Không đúng spec | Nhỏ |
| 5 | K8 | Reindex không báo `indexing` | Kết quả thiếu tạm thời | Nhỏ |
| 6 | S6 | Quyền tệp dữ liệu | Máy dùng chung | Rất nhỏ |
| 7 | — | Không CI; thiếu test HTTP/bảo mật/CLI | Hồi quy không phát hiện | Nhỏ–vừa |
| 8 | M10 | Grammar có thể tải lúc chạy | Trái cam kết offline | Kiểm thử + nhỏ |
| 9 | — | Tài liệu lỗi thời (design "không pytest", spec ví dụ tiếng Việt, `locator`) | Hiểu nhầm khi nghiệm thu | Nhỏ |

## Danh mục tiến độ
| Nội dung | Trạng thái |
|---|---|
| Đối chiếu 8 gate với báo cáo | Xong |
| Độ phủ test (chạy thật), đối chiếu 60 kịch bản ở mức capability | Xong |
| Đánh giá 11 tiêu chí vận hành | Xong |
| Đo lại độc lập hiệu năng và độ chính xác | **Chưa**: cần corpus (tài liệu 0, mục 4) |
