# Giai đoạn 0 — Kiểm kê đầu vào và kế hoạch phân tích

Dự án: **context-engine** · Ngày kiểm kê: 09/12/2026 · Căn cứ: nhánh `master`, commit `7039b49` + 7 tệp chưa commit trong `eval/results/`.

Quy ước mức độ tin cậy dùng trong toàn bộ bộ tài liệu:
**[XN]** Đã xác nhận (đọc mã/chạy lệnh) · **[NĐ]** Nhận định của chuyên gia · **[GĐ]** Giả định · **[CĐTT]** Chưa đủ thông tin.

---

## 1. Kiểm kê tài liệu và thành phần

### 1.1 Tổng quan khối lượng [XN]

| Nhóm | Vị trí | Số tệp | Dòng (ước) | Ghi chú |
|---|---|---|---|---|
| Mã nguồn thực thi | `src/context_engine/` | 45 | ~2.600 | Python 3.14 |
| Mã kiểm thử | `tests/` | 23 | ~870 | pytest, **47 test, chạy pass trong 6 s** (chạy ngày 09/12/2026) |
| Công cụ đánh giá | `eval/*.py` | 8 | ~650 | runner gọi Claude Code / gọi engine, chấm điểm |
| Bộ câu hỏi chuẩn (gold) | `eval/*.jsonl` | 8 | — | 41 câu (Java), 60 câu (SmartPort), 33 route |
| Kết quả đo | `eval/results/` | 139 | — | 132 đã commit; 10 báo cáo gate `phaseN-gate.md` |
| Đặc tả / thiết kế | `openspec/changes/local-context-engine/` | 10 | ~640 | proposal, design (D1–D15), tasks, 6 spec |
| Hướng dẫn | `README.md`, `CLAUDE.md` | 2 | ~240 | cài đặt/vận hành; quy ước kiến trúc + lệnh kiểm tra |
| Cấu hình dự án | `pyproject.toml`, `uv.lock`, `.python-version`, `.gitignore` | 4 | — | 9 thư viện runtime, 1 dev (pytest) |
| Mô hình AI (không trong git) | `models/` | 5 thư mục | 3,7 GB | tải bằng `download-models`; bị `.gitignore` |
| Dữ liệu chạy thật (ngoài repo) | `~/.context-engine/` | — | — | `index.db`, `embed-cache.db`, `daemon.log`, `config.toml` — có tồn tại trên máy |

Lịch sử: 12 commit, từ 07/12 đến 09/12/2026 (3 ngày), một tác giả.

### 1.2 Danh mục module mã nguồn [XN]

| Module | Tệp chính | Vai trò (tóm tắt) |
|---|---|---|
| `config.py`, `cli.py` | 2 | Cấu hình, hằng số; dòng lệnh (`repo add/list/remove`, `serve`, `status`, `reindex`, `download-models`) |
| `text.py`, `embedding.py` | 2 | Xử lý chữ dùng chung; chạy mô hình embedding ONNX cục bộ |
| `sources/` | 4 | Đọc tệp, gọi git, lọc đường dẫn |
| `store/` | 8 | SQLite: schema, repos, files, chunks + FTS5, vectors (DB thứ hai), graph |
| `ingest/` | 7 + `chunk/` 5 | Chọn tệp, cắt đoạn (tree-sitter/OpenAPI), đồng bộ tăng dần, embedding nền, đồ thị code, route HTTP |
| `retrieve/` | 9 | Tìm theo từ khoá, theo nghĩa, theo symbol; hợp nhất RRF; rerank (tắt); cắt ngân sách đầu ra; truy vấn đồ thị |
| `server/` | 3 + `tools/` 4 | Daemon HTTP (uvicorn) + 3 công cụ MCP: `search`, `related`, `index_status` |

### 1.3 Công nghệ và kiến trúc sơ bộ [XN từ mã + design.md]

- **Loại hệ thống:** công cụ cho lập trình viên, chạy **trên một máy, một người dùng**; không phải hệ thống nghiệp vụ nhiều người dùng.
- **Chức năng:** đánh chỉ mục mã nguồn các repo git, trả lời câu hỏi "đoạn code nào xử lý X" cho trợ lý Claude Code qua giao thức MCP.
- **Nền tảng:** Python 3.14; SQLite (WAL, FTS5/BM25); onnxruntime + numpy (vector); tree-sitter (phân tích cú pháp, **chỉ Java**); thư viện `mcp` 2.x + uvicorn (HTTP chỉ trên `127.0.0.1:6700`).
- **Kiến trúc:** một tiến trình daemon gồm luồng HTTP phục vụ truy vấn + luồng quét chỉ mục 5 s/lần + luồng embedding nền; phân tầng một chiều `server → ingest/retrieve → store/sources/text/embedding → config` (CLAUDE.md quy định, có lệnh grep kiểm tra).
- **Mạng ra ngoài:** chỉ khi tải mô hình (Hugging Face). Không có xác thực (chủ ý, vì chỉ nghe localhost).

```mermaid
flowchart LR
  CC[Claude Code] -- MCP/HTTP 127.0.0.1:6700 --> SRV[server: search / related / index_status]
  SRV --> RET[retrieve]
  IDX[ingest: quét 5s + embed nền] --> ST[(index.db / embed-cache.db)]
  RET --> ST
  IDX --> SRC[sources: git, tệp]
  SRC --> REPO[(Các repo git)]
  RET --> EMB[embedding ONNX]
  IDX --> EMB
```

### 1.4 Kiểm tra nhanh đã chạy [XN]

| Kiểm tra | Kết quả |
|---|---|
| `uv run pytest` | 47 passed |
| SQL chỉ nằm trong `store/` (grep theo CLAUDE.md) | Đạt (0 vi phạm) |
| Luồng/uvicorn chỉ trong `server/` | Đạt |
| Không có selfcheck/`__main__` trong `src/` | Đạt |
| Hằng số chỉ trong `config.py` (trừ 2 ngoại lệ cho phép) | Đạt |
| Nhiệm vụ trong `tasks.md` | 53 xong / 1 mở (0.10 baseline đầy đủ — chỉ chạy khi chủ đầu tư yêu cầu) |

---

## 2. Đánh giá mức độ đầy đủ của dữ liệu đầu vào

| Nội dung | Có? | Nhận xét |
|---|---|---|
| Mã nguồn, cấu hình, test | Có, đầy đủ | Đủ để phân tích phần C, D, E, F |
| Thiết kế, đặc tả theo capability | Có (`design.md`, 6 `spec.md`) | Là căn cứ kỹ thuật tốt; **do chính nhà thầu viết** |
| Tiêu chí nghiệm thu từng giai đoạn | Có dạng *đề xuất* (`design.md` D15) | Ghi rõ "proposed defaults; user confirms" — **chưa thấy văn bản xác nhận của chủ đầu tư** |
| Bằng chứng đo kiểm | Có (`eval/results/phaseN-gate.md`, `SUMMARY.md`) | Do nhà thầu tự đo, mỗi câu chạy 1 lần; 7 tệp kết quả cuối (`engine-final*`, `SUMMARY.md`) **chưa commit** |
| Hợp đồng / yêu cầu nghiệp vụ gốc | **Không có** | Không biết phạm vi đã ký → không thể kết luận "đúng hợp đồng" |
| Kho mã được index để đo (corpus SmartPort, Java) | Không trong repo | Không tự chạy lại được bộ đo |
| Tài liệu vận hành / triển khai | README (chạy tay, mẫu launchd/systemd) | Không có CI, không có quy trình phát hành |
| Sao lưu/phục hồi | Không có tài liệu riêng | Thiết kế coi chỉ mục là dữ liệu dẫn xuất, dựng lại được (`reindex --all`) |
| Đánh giá bảo mật, giấy phép | Có ghi chú giấy phép mô hình trong README/design | Chưa có rà soát giấy phép thư viện phụ thuộc |

### Điểm lệch sơ bộ giữa tài liệu và thực tế (cần kiểm chứng ở các giai đoạn sau) [NĐ]

1. **Máy mục tiêu:** design.md đặt máy A "CPU, ≥32 GB RAM"; báo cáo kết quả ghi đo trên "M1 Pro 16 GB". Gate phase 8 cho máy B (GPU) được "miễn" ngày 09/12/2026.
2. **Kiểm thử:** design.md ghi Non-goal "không có bộ pytest (quyết định của người dùng)", nhưng repo đã có 47 test pytest → tài liệu chưa cập nhật.
3. **Phạm vi bị thu hẹp:** đề xuất ban đầu nêu đọc docx/pdf và nhiều ngôn ngữ; quyết định 09/12/2026 chuyển sang *chỉ code, câu hỏi tiếng Anh*; chỉ Java được phân tích cú pháp đầy đủ (đồ thị, route). Cần chủ đầu tư xác nhận thay đổi phạm vi này.
4. **Độ tin cậy số đo:** kết quả tích cực (vd. Sonnet R@10 0,858 → 0,950; token −59%) nhưng mỗi câu chạy 1 lần, bộ câu hỏi do phía dự án soạn → cần đo lặp lại/độc lập trước khi dùng làm căn cứ nghiệm thu.

---

## 3. Kế hoạch phân tích theo giai đoạn

| GĐ | Nội dung | Sản phẩm (theo mục 4 yêu cầu) | Nguồn chính |
|---|---|---|---|
| 1 | Tổng quan + kiến trúc (ứng dụng, dữ liệu, tích hợp, triển khai), luồng thread và khoá | Tài liệu 1, 2 | `design.md`, `server/`, `config.py`, `cli.py` |
| 2 | Cấu trúc mã, từng module/hàm quan trọng, phụ thuộc, mã đáng ngờ | Tài liệu 3, 4 | `src/` toàn bộ |
| 3 | Luồng xử lý: thêm repo, quét/đồng bộ tăng dần, embedding nền, `search`, `related`, `reindex`, khởi động/lỗi — kèm sequence/activity | Tài liệu 5 | `ingest/sync.py`, `embed.py`, `retrieve/`, `server/tools/` |
| 4 | CSDL (2 DB SQLite, ERD, version schema, khoá ghi), API MCP (tham số, lỗi, giới hạn) | Tài liệu 6 | `store/schema.py`, `server/tools/`, spec `mcp-server` |
| 5 | Bảo mật: localhost/DNS-rebinding, không xác thực, tải mô hình, chuỗi cung ứng, đọc tệp, log | Tài liệu 7 | `server/daemon.py`, `embedding.py`, `sources/` |
| 6 | Chất lượng/vận hành: test coverage so với spec, hiệu năng, chịu lỗi, đối chiếu gate D15 với bằng chứng | Tài liệu 8 | `tests/`, `eval/results/*gate*.md` |
| 7 | Tổng hợp: danh mục câu hỏi cho nhà thầu, bộ tiêu chí + ma trận nghiệm thu (tiêu chí *đề xuất*, chờ xác nhận) | Tài liệu 9, 10 | Kết quả GĐ 1–6 |

Mỗi giai đoạn có danh mục "đã/chưa phân tích" ở cuối tài liệu tương ứng.

---

## 4. Tài liệu đề nghị bổ sung

| # | Tài liệu | Dùng cho | Mức cần thiết |
|---|---|---|---|
| 1 | Hợp đồng / đề bài / yêu cầu nghiệp vụ gốc | Căn cứ nghiệm thu, xác định phạm vi đã ký | **Bắt buộc** |
| 2 | Văn bản chủ đầu tư xác nhận các gate D15 và các quyết định đổi phạm vi (chỉ code, chỉ tiếng Anh, miễn máy B, máy 16 GB) | Tránh tranh chấp phạm vi | **Bắt buộc** |
| 3 | Quyền truy cập (hoặc bản sao) corpus dùng để đo | Đo lại độc lập | Cao |
| 4 | Thông tin môi trường đích (số repo, số dòng, loại máy người dùng thật) | Đánh giá hiệu năng/khả năng mở rộng | Cao |
| 5 | Yêu cầu bảo mật nội bộ (có cho phép daemon không xác thực trên máy dev? chính sách tải mô hình từ Internet?) | Đánh giá bảo mật | Trung bình |
| 6 | Kế hoạch bàn giao/vận hành (ai cài đặt, cập nhật, hỗ trợ) | Đánh giá vận hành | Trung bình |
| 7 | Yêu cầu commit 7 tệp kết quả cuối và nhật ký đo | Bằng chứng nghiệm thu đầy đủ | Thấp (việc nhỏ) |

---

*Chưa đưa ra kết luận đánh giá ở giai đoạn này. Mọi nhận định ở mục 2 là sơ bộ, sẽ kiểm chứng ở GĐ 1–6.*
