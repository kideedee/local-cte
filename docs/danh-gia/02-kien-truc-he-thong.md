# Tài liệu 2 — Kiến trúc và mô hình hệ thống

Dự án: **context-engine** · Commit `7039b49` · Giai đoạn phân tích: 1
Quy ước: **[XN]** Đã xác nhận · **[NĐ]** Nhận định · **[GĐ]** Giả định · **[CĐTT]** Chưa đủ thông tin.

---

## 1. Kiến trúc tổng thể

**Mô hình:** một **tiến trình nền (daemon)** chạy thường trực trên máy lập trình viên, phục vụ mọi phiên Claude Code trên máy đó. Daemon là bên ghi chỉ mục duy nhất. Cạnh nó là một **công cụ dòng lệnh** dùng để quản trị. Không có máy chủ trung tâm, không có cơ sở dữ liệu dùng chung giữa nhiều máy. [XN `design.md` D2, `server/daemon.py`]

```mermaid
flowchart TB
  subgraph Máy lập trình viên
    CC1[Claude Code phiên 1] & CC2[Claude Code phiên N] -- "MCP / HTTP<br/>127.0.0.1:6700/mcp" --> D
    CLI[CLI context-engine<br/>repo / reindex / status] -- "ghi config.toml<br/>ghi index.db (có khoá)" --> FS
    subgraph D[Daemon - 1 tiến trình Python]
      HTTP[uvicorn + MCP<br/>search / related / index_status]
      T1[Luồng indexer<br/>quét 5s]
      T2[Luồng embedder<br/>tính vector nền]
    end
    D --> FS[(~/.context-engine<br/>config.toml · index.db · embed-cache.db<br/>daemon.log · index.lock)]
    T1 -- "git ls-files, đọc tệp" --> R[(Các repo git)]
    T2 -- "đọc lại tệp" --> R
    D --> M[(models/<br/>ONNX ~600 MB)]
  end
  CLI -. "chỉ download-models" .-> HF[(Hugging Face)]
```

Đặc điểm chính:

| Đặc điểm | Thực hiện | Căn cứ |
|---|---|---|
| Không gửi dữ liệu ra ngoài khi chạy | Mô hình chạy cục bộ. Chỉ `download-models` dùng mạng | [XN] `embedding.py:30-34` |
| Một tiến trình, nhiều phiên | Mỗi lệnh gọi công cụ chạy trong luồng của thư viện MCP (`anyio.to_thread`); mô hình nạp 1 lần | [XN] `mcp/.../resolve.py:556`, `embedding.py:101` |
| Một bên ghi | Khoá tệp `index.lock` (`fcntl.flock`); daemon bỏ qua lượt quét nếu CLI đang giữ khoá | [XN] `sources/files.py:44`, `ingest/sync.py:138` |
| Tìm kiếm không chờ lập chỉ mục | `search` trả kết quả hiện có kèm `status` (indexing / stale / semantic) | [XN] `server/tools/search.py:42` |

## 2. Kiến trúc ứng dụng (phân tầng)

Quy ước trong `CLAUDE.md`: phụ thuộc **chỉ đi một chiều từ trên xuống**. `ingest` (ghi) và `retrieve` (đọc) không gọi lẫn nhau.

```mermaid
flowchart TB
  server["server/<br/>daemon, 3 công cụ MCP"] --> ingest["ingest/<br/>chọn tệp, cắt đoạn, đồng bộ,<br/>embedding nền, đồ thị, route"]
  server --> retrieve["retrieve/<br/>lexical, semantic, symbol,<br/>fusion, assemble, related"]
  cli["cli.py"] --> ingest & server
  ingest & retrieve --> store["store/<br/>SQLite (SQL chỉ ở đây)"]
  ingest & retrieve --> sources["sources/<br/>tệp, git, glob"]
  ingest & retrieve --> text["text.py"] & emb["embedding.py<br/>ONNX"]
  store & sources & text & emb --> config["config.py<br/>cấu hình + mọi hằng số"]
```

| Tầng | Trách nhiệm | Quy tắc ràng buộc | Kiểm tra tự động |
|---|---|---|---|
| `server` | Giao tiếp MCP, khởi động luồng | Công cụ chỉ kiểm tra đầu vào, gọi tầng dưới, định dạng phản hồi | grep `uvicorn\|threading.Thread` ngoài `server/` = 0 ✔ |
| `ingest` | Biến tệp thành dòng dữ liệu | Không import `retrieve` | — (chưa có kiểm tra tự động) |
| `retrieve` | Biến câu hỏi thành kết quả | Không import `ingest` | — |
| `store` | Toàn bộ SQL | Không commit/đóng kết nối; bên gọi quản lý giao dịch | grep `execute\|sqlite3` ngoài `store/` = 0 ✔ |
| `sources` | Mọi thao tác I/O tệp, git | Không chứa chính sách lập chỉ mục | grep I/O ngoài `sources/` (theo CLAUDE.md) |
| `config` | Hằng số, cấu hình | Hằng số chỉ khai báo ở đây (trừ 2 ngoại lệ) | grep hằng số ✔ |

**[NĐ] Điểm mạnh:** phân tầng rõ ràng, mỗi tệp nhỏ (tệp lớn nhất ~190 dòng), có lệnh grep để kiểm tra quy ước. Thiết kế này dễ bảo trì và dễ thay từng thành phần, ví dụ đổi mô hình embedding.

**[XN] Kiểm tra thủ công ngày 09/12/2026:** grep cho thấy `ingest/` không import `retrieve` và ngược lại. Luật này đang được tuân thủ, nhưng chưa có lệnh kiểm tra tự động trong CLAUDE.md, nên lần sửa sau có thể vô tình vi phạm. Ngoài ra `server/tools/search.py:7` import `STATE` từ `ingest`: tầng `server` được phép làm vậy, nhưng đây là trạng thái dùng chung giữa các luồng mà không có khoá.

## 3. Kiến trúc dữ liệu

Hai CSDL SQLite và một tệp cấu hình [XN `store/schema.py`, `config.py:9-12`]:

| Kho | Nội dung | Tính chất | Mất thì sao |
|---|---|---|---|
| `config.toml` | Cổng, danh sách repo (tên + đường dẫn), mô hình, số luồng | **Nguồn gốc duy nhất** của danh sách repo | Phải `repo add` lại; không có sao lưu tự động |
| `index.db` | files, chunks, chunks_fts (FTS5), symbols, edges, routes, consts, meta | **Dữ liệu dẫn xuất**: tự xoá và dựng lại khi `SCHEMA_VERSION` đổi | Dựng lại được bằng quét lại (vài chục giây ở quy mô đã đo) |
| `embed-cache.db` | vectors(hash, vec int8, last_used) | Bộ đệm theo nội dung; sống sót qua dựng lại index; xoá mục không dùng > 30 ngày | Phải tính lại vector (~15 phút cho 1.865 đoạn trên máy A, theo `phase8-gate.md`) |
| Bộ nhớ RAM | Ma trận vector float32 của mọi đoạn | Dựng lại khi số đoạn hoặc số vector thay đổi (kiểm tra mỗi truy vấn) | — |

```mermaid
erDiagram
  files ||--o{ chunks : "file_id"
  chunks ||--|| chunks_fts : "rowid = chunks.id"
  files ||--o{ symbols : "file_id"
  files ||--o{ edges : "file_id"
  files ||--o{ routes : "file_id"
  files ||--o{ consts : "file_id"
  chunks }o..o| vectors : "key = sha1(model@rev + chunks.hash) — CSDL khác"
  files { int id PK
    text repo
    text path
    int size
    int mtime_ns
    text sha1 }
  chunks { int id PK
    int file_id FK
    int start_line
    int end_line
    text symbol
    text hash }
  vectors { text hash PK
    blob vec
    text last_used }
```

**Phát hiện [XN]:**
- Bảng `repos` được tạo trong schema (`schema.py:7`) nhưng **không có câu lệnh nào ghi vào**. Danh sách repo thực tế nằm ở `config.toml`. Đây là mã thừa, nhỏ, nhưng gây hiểu nhầm cho người đọc thiết kế.
- Chỉ `chunks.file_id` khai báo khoá ngoại; các bảng đồ thị chỉ có cột `file_id` kèm chỉ mục. SQLite mặc định không cưỡng chế khoá ngoại. Tính toàn vẹn dựa vào mã xoá đồng bộ theo `GRAPH_TABLES` (`config.py:94`). Sẽ kiểm ở giai đoạn 4.

Chi tiết từng bảng và truy vấn: tài liệu 6.

## 4. Kiến trúc tích hợp

| Bên tích hợp | Giao thức | Hướng | Xác thực | Căn cứ |
|---|---|---|---|---|
| Claude Code | MCP qua streamable HTTP, JSON, `127.0.0.1:6700/mcp` | vào | Không có. Thư viện MCP chặn DNS-rebinding (trả 421 khi Host không kèm cổng) | [XN] `daemon.py:15`, README |
| Git | `git ls-files -co --exclude-standard` (tiến trình con) | ra | — | [XN] `design.md` D5; mã trong `sources/git.py` |
| Hệ thống tệp | Đọc tệp ≤ 1 MiB, stat | ra | Quyền của người dùng chạy daemon | [XN] `config.py:30` |
| Hugging Face Hub | HTTPS, tải tệp theo **commit cố định** (revision) | ra, chỉ khi `download-models` | Không | [XN] `config.py:53-64`, `embedding.py:33` |
| tree-sitter grammar | Tải qua `tree-sitter-language-pack` | ra, khi `download-models` | Không | [XN] `cli.py:34` |

Ba công cụ MCP: `search`, `related`, `index_status`. Đặc tả tham số và lỗi: tài liệu 6.

**[NĐ]** Ghim revision mô hình là thực hành tốt: tránh việc mô hình bị đổi âm thầm. Tuy nhiên chưa thấy kiểm tra mã băm (checksum) của tệp tải về. Sẽ đánh giá ở tài liệu 7.

## 5. Kiến trúc triển khai

```mermaid
flowchart LR
  A["uv tool install ."] --> B["context-engine download-models<br/>(~600 MB, cần Internet)"]
  B --> C["context-engine repo add PATH"]
  C --> D["context-engine serve<br/>(chạy tay, hoặc launchd / systemd theo mẫu README)"]
  D --> E["claude mcp add --transport http ..."]
```

| Mục | Hiện trạng | Mức |
|---|---|---|
| Đóng gói | Gói Python, cài bằng `uv tool install`. Nhà thầu đã thử cài mới vào thư mục tạm | [XN] `phase8-gate.md` §8.1 |
| Tài nguyên | RAM ổn định 1,3–1,5 GB, đỉnh 1,93 GB khi tính lại toàn bộ vector; ~1 GB đĩa cho mô hình | [XN] theo báo cáo nhà thầu; chưa tự đo |
| Tự khởi động | Chỉ có mẫu launchd/systemd trong README, không cài sẵn | [XN] |
| Nền tảng | Khoá tệp dùng `fcntl`, chỉ có trên macOS/Linux. **Không chạy được trên Windows** | [XN] `sources/files.py:52` — [NĐ] cần xác nhận yêu cầu |
| Máy B (GPU) | Có tuỳ chọn `device = "cuda"`, **chưa từng chạy thử** | [XN] `phase8-gate.md` |
| CI/CD, phát hành phiên bản | Không có | [XN] (không tìm thấy cấu hình CI) |
| Nâng cấp | Đổi schema → index tự dựng lại, vector lấy từ bộ đệm | [XN] `schema.py:37` |

## 6. Mô hình xử lý đồng thời (luồng và khoá)

```mermaid
sequenceDiagram
  participant CC as Claude Code
  participant H as Luồng HTTP (anyio pool)
  participant I as Luồng indexer
  participant E as Luồng embedder
  participant DB as index.db (WAL)
  participant VC as embed-cache.db
  loop mỗi 5 s
    I->>I: thử lấy index.lock (không chờ)
    I->>DB: ghi từng tệp thay đổi (1 giao dịch/tệp)
  end
  loop mỗi 5 s, khi có thay đổi
    E->>DB: đọc danh sách chunk + hash
    E->>E: đọc lại tệp, cắt đoạn, chạy mô hình (lô 4)
    E->>VC: ghi vector (lô 64)
  end
  CC->>H: search(query, keywords...)
  H->>DB: kết nối mới, BM25 + symbol
  H->>VC: (nếu đổi) nạp vector mới vào ma trận RAM, dưới khoá _lock
  H-->>CC: kết quả + status
```

| Cơ chế | Mục đích | Căn cứ |
|---|---|---|
| SQLite WAL, `timeout=30` | Đọc song song khi đang ghi | [XN] `store/connection.py:9-11` |
| `index.lock` (flock) | Một bên ghi index tại một thời điểm; HĐH tự nhả khi tiến trình chết | [XN] |
| `semantic._lock` | Bảo vệ ma trận vector trong RAM; mọi truy vấn vector đi tuần tự qua khoá này | [XN] `retrieve/semantic.py:12,76` |
| `embedding._lock` | Nạp mô hình một lần | [XN] `embedding.py:100` |
| `STATE` (dict toàn cục) | Cờ đang lập chỉ mục, lỗi theo repo; đọc bởi công cụ MCP | [XN] `ingest/sync.py:13` — không có khoá (chấp nhận được với GIL, ghi đơn giản) [NĐ] |

**Phát hiện cần theo dõi [NĐ, kiểm chứng ở giai đoạn 3]:**
1. **Reindex làm kết quả tìm kiếm thiếu tạm thời.** `reindex` (CLI) xoá toàn bộ dòng của repo rồi ghi lại từng tệp, mỗi tệp commit riêng (`sync.py:62-92`). Trong lúc đó, daemon vẫn trả lời `search` trên một index dở dang mà `status` không báo, vì `STATE` nằm ở tiến trình CLI chứ không ở daemon. Ở quy mô hiện tại quá trình này mất dưới 40 s, nhưng sẽ dài hơn nhiều với corpus lớn.
2. **Ngưỡng CPU không được dùng.** Hằng số `POLL_CPU_LIMIT` và ý định "lùi về 15 s nếu một lượt quét quá tốn CPU" có trong `config.py:38-39` và `design.md` D8, nhưng **không có mã nào sử dụng** (grep chỉ trả về chính dòng khai báo). Đây là chức năng thiết kế chưa thực hiện.
3. **Kiểm tra cổng không triệt để.** `serve` mở thử cổng rồi đóng ngay trước khi uvicorn mở lại (`daemon.py:30-34`). Có một khe thời gian nhỏ (TOCTOU); mức ảnh hưởng thấp.

## 7. Ưu điểm, hạn chế và rủi ro kiến trúc

### 7.1 Ưu điểm [NĐ]
- **Dữ liệu ở lại trên máy:** không gửi mã ra ngoài khi vận hành, phù hợp với mã nguồn nhạy cảm.
- **Thiết kế dữ liệu "dẫn xuất":** chỉ mục luôn dựng lại được; bộ đệm vector tách riêng nên nâng cấp không mất công tính lại. Rủi ro mất dữ liệu thấp.
- **Phân tầng rõ, mã gọn, có kiểm tra quy ước tự động.**
- **Chịu lỗi theo từng phần:**
  - thiếu mô hình thì vẫn tìm theo từ khoá;
  - một repo lỗi không chặn các repo khác (`sync.py:114-121`);
  - lỗi đồ thị không làm mất đoạn mã (`sync.py:27-30`).
- **Quyết định dựa trên đo đạc:** mỗi pha có gate; rerank bị tắt vì đo thấy không đáng (thay vì giữ cho "đủ tính năng").

### 7.2 Hạn chế và rủi ro

| # | Rủi ro | Căn cứ | Mức độ | Tác động quản lý |
|---|---|---|---|---|
| K1 | **Khả năng mở rộng chưa được chứng minh.** Mới đo trên ~1.550 tệp / ~2.000 đoạn. Bối cảnh thiết kế nêu ">1M dòng" (≈ ước 50–150 nghìn đoạn, [GĐ]). Chưa có số liệu ở quy mô này | `SUMMARY.md`, `design.md` D9 | **Cao** | Có thể không dùng được cho toàn bộ kho mã thật; cần đo trước nghiệm thu |
| K2 | **Thời gian tính vector:** ~15 phút cho 1.865 đoạn trên CPU (~2 đoạn/s). Ngoại suy tuyến tính cho 100 nghìn đoạn ≈ 13 giờ, vượt gate D15 "≤ 4 h" [GĐ — ngoại suy, chưa đo] | `phase8-gate.md` | **Cao** | Lần cài đầu trên kho lớn có thể mất cả ngày; ảnh hưởng trải nghiệm triển khai |
| K3 | Ma trận vector dựng lại **toàn bộ** mỗi khi có thay đổi (mã tự ghi chú "fine up to ~100k chunks") và mọi truy vấn vector xếp hàng qua một khoá | `semantic.py:30`, `:76` | Trung bình | Độ trễ có thể tăng khi kho lớn và đang có chỉnh sửa liên tục |
| K4 | Phân tích sâu (đồ thị, route) **chỉ cho Java/JAX-RS** | `config.py:43,96` | Trung bình | Repo Python/Go/TS chỉ được tìm theo từ khoá và vector, không có `related` |
| K5 | Không chạy được trên Windows (`fcntl`) | `sources/files.py` | Thấp–Trung bình, tuỳ đội ngũ | Cần xác nhận hệ điều hành của người dùng |
| K6 | Không có xác thực trên cổng HTTP; mọi tiến trình trên máy đều gọi được | `config.py:28` | Thấp–Trung bình | Đánh giá ở tài liệu 7 |
| K7 | Python 3.14 + bản cài bỏ qua `uv.lock` → phiên bản thư viện khi cài có thể khác bản đã kiểm thử | `phase8-gate.md` §8.1 | Trung bình | Lỗi khó tái hiện ở máy người dùng |
| K8 | Reindex làm index thiếu tạm thời mà không báo | mục 6 | Thấp | Kết quả sai tạm thời trong lúc reindex |
| K9 | Thiết kế chưa thực hiện: lùi chu kỳ quét theo CPU; bảng `repos` thừa | mục 3, 6 | Thấp | Lệch giữa tài liệu và mã |
| K10 | Máy B (GPU) chưa từng chạy | `phase8-gate.md` | Trung bình nếu có trong hợp đồng | Không thể nghiệm thu cấu hình GPU |

---

## 8. Danh mục tiến độ phân tích

| Nội dung giai đoạn 1 | Trạng thái |
|---|---|
| Tổng quan, mục tiêu, phạm vi, công nghệ | Xong (tài liệu 1) |
| Kiến trúc tổng thể, ứng dụng, dữ liệu, tích hợp, triển khai | Xong (mức tổng thể) |
| Mô hình luồng, khoá | Xong (mức tổng thể) |
| Chi tiết bảng, truy vấn, API | → Giai đoạn 4 |
| Kiểm chứng hành vi reindex, quét, embedding | → Giai đoạn 3 |
| Tự chạy daemon, đo quy mô lớn | **Chưa làm.** Cần corpus lớn (xem tài liệu bổ sung ở tài liệu 0) |
