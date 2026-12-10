# Tài liệu 6 — Dữ liệu, cơ sở dữ liệu và API

Dự án: **context-engine** · Commit `7039b49` · Giai đoạn phân tích: 4
Quy ước: **[XN]** Đã xác nhận (đọc mã) · **[CT]** Đã chạy/truy vấn thật ngày 09/12/2026 · **[NĐ]** Nhận định · **[GĐ]** Giả định · **[CĐTT]** Chưa đủ thông tin.

**Nguồn số liệu thực tế:** bản sao `~/.context-engine/index.db` (kèm WAL) sang `/tmp/ce-flow/idx-copy.db`, truy vấn chỉ đọc; `embed-cache.db` đọc trực tiếp. Không sửa dữ liệu thật. Bản sao đã được xoá sau khi phân tích, vì nó chứa văn bản mã nguồn.

---

## 1. Hệ quản trị CSDL

| Mục | Giá trị | Căn cứ |
|---|---|---|
| HQTCSDL | SQLite 3 nhúng trong Python (bản dựng của uv có FTS5) | [XN] `design.md` Context |
| Số CSDL | 2 tệp: `index.db` (chỉ mục), `embed-cache.db` (vector) | [XN] `config.py:11-12` |
| Chế độ ghi | WAL, `synchronous=NORMAL`, chờ khoá tối đa 30 s | [XN] `store/connection.py`; [CT] `journal_mode = wal` |
| Khoá ngoại | Khai báo cho `chunks.file_id`, **không bật** (`PRAGMA foreign_keys = 0`) | [CT] |
| Quản lý phiên bản | `index.db`: `meta.schema_version` = "8". `embed-cache.db`: `PRAGMA user_version` = 1. Lệch phiên bản → xoá và tạo lại | [XN][CT] |
| Kích thước thực tế | `index.db` 9,7 MB; `embed-cache.db` 32,6 MB | [CT] |

> **Giải thích:**
> - **WAL** (ghi nhật ký trước) cho phép đọc song song trong lúc ghi.
> - **`synchronous=NORMAL`**: nếu mất điện, có thể mất vài giao dịch cuối nhưng CSDL không hỏng. Với dữ liệu dẫn xuất như ở đây, đánh đổi này hợp lý.

## 2. Danh mục bảng

### 2.1 `index.db`

| Bảng | Khoá | Trường chính | Ý nghĩa | Số dòng thực tế [CT] |
|---|---|---|---|---|
| `files` | `id` PK; UNIQUE(`repo`,`path`) | repo, path, size, mtime_ns, sha1, lang, kind, indexed_at | Một dòng mỗi tệp đã lập chỉ mục | 1.528 |
| `chunks` | `id` PK; `file_id` → files | start_line, end_line, kind, symbol, hash | Đoạn mã; `hash` = SHA-1 của văn bản đưa vào embedding | 1.865 |
| `chunks_fts` | rowid = `chunks.id` | path, body, idents (FTS5, `unicode61 remove_diacritics 2`) | Chỉ mục toàn văn BM25, **có lưu văn bản** | 1.865 |
| `symbols` | `id` PK; idx `file_id`, `lname` | name, lname, qual, kind, start/end_line | Định nghĩa lớp/phương thức (Java) | 4.057 |
| `edges` | idx `file_id`, `dst` | kind (call/inherit/import), src, dst, hint, line | Cạnh đồ thị, lưu **theo tên đích**, phân giải khi truy vấn | 21.607 (call 12.195; import 8.869; inherit 543) |
| `routes` | `id` PK; idx `file_id`, `norm` | role (server/client), method, base, expr, path, norm, symbol, line | Route HTTP | 139 (server 36; client 103) |
| `consts` | idx `file_id`, `name` | name, expr | Hằng chuỗi Java, dùng để tính route | 465 |
| `meta` | `key` PK | value | `schema_version`, `scan:<repo>` | 5 |
| `repos` | `name` PK | path, added_at | **Không dùng** (M5) | **0** |

Phân bố tệp theo ngôn ngữ [CT]: java 1.457; xml 26; yaml 15; text 13; properties 11; khác 6. Toàn bộ 1.865 đoạn có `kind = code`, tức **corpus hiện tại không có tệp OpenAPI nào**, nên nhánh `kind = "api"` chưa được kiểm trên dữ liệu thật.

### 2.2 `embed-cache.db`

| Bảng | Khoá | Trường | Thực tế [CT] |
|---|---|---|---|
| `vectors` (WITHOUT ROWID) | `hash` PK = SHA-1(tên mô hình @ revision + hash đoạn) | `vec` BLOB int8, `last_used` (ngày) | 9.954 vector, mỗi vector 1.024 byte (1.024 chiều), last_used 08–09/12/2026 |

**[NĐ]** Bộ đệm chứa khoảng **5,3 lần** số đoạn hiện có. Lý do: vector của các mô hình đã thử ở bake-off và của các phiên bản đoạn mã cũ. Chúng sẽ bị dọn khi quá 30 ngày không dùng. Đây là đúng thiết kế, nhưng cũng có nghĩa là dữ liệu dẫn xuất từ mã đã xoá hoặc đã gỡ vẫn nằm trên đĩa tới 30 ngày (xem tài liệu 7).

## 3. ERD

```mermaid
erDiagram
  files ||--o{ chunks : "file_id (FK khai báo, không cưỡng chế)"
  chunks ||--|| chunks_fts : "rowid = chunks.id (gắn bằng mã)"
  files ||--o{ symbols : "file_id"
  files ||--o{ edges : "file_id"
  files ||--o{ routes : "file_id"
  files ||--o{ consts : "file_id"
  meta { text key PK
    text value }
  files { int id PK
    text repo "UNIQUE(repo,path)"
    text path
    int size
    int mtime_ns
    text sha1
    text lang
    text kind
    text indexed_at }
  chunks { int id PK
    int file_id FK
    int start_line
    int end_line
    text kind
    text symbol
    text hash }
  chunks_fts { text path
    text body
    text idents }
  symbols { int id PK
    int file_id
    text name
    text lname
    text qual
    text kind }
  edges { int file_id
    text kind
    text src
    text dst
    text hint
    int line }
  routes { int id PK
    int file_id
    text role
    text method
    text expr
    text path
    text norm }
  consts { int file_id
    text name
    text expr }
```

Quan hệ ngoài CSDL (logic, không có ràng buộc):
- `files.repo` ↔ `[[repos]].name` trong `config.toml`.
- `chunks.hash` ↔ `vectors.hash` ở CSDL khác, qua hàm `embedding.key`.
- `edges.dst` ↔ `symbols.name` (khớp tên, khi truy vấn).
- `routes.norm` (client) ↔ `routes.norm` (server).

## 4. Cơ chế truy vấn và cập nhật

| Thao tác | Hàm | Giao dịch | Ghi chú |
|---|---|---|---|
| Thêm/sửa một tệp | `delete_file` + `insert_file` + `insert_chunks` + `insert_graph` | 1 giao dịch/tệp, commit ở `sync.py` | [XN] |
| Xoá repo | `delete_repo` | 1 giao dịch (CLI) | [XN] |
| Tính lại route | `resolve.resolve_routes` → `set_route_path` | Sau lượt quét có thay đổi; **toàn bộ** route | [XN] (M6) |
| Tìm BM25 | `fts_search` | Đọc | `bm25(chunks_fts, 2.0, 1.0, 0.5)`, các token nối bằng OR, LIMIT 100 |
| Tìm symbol | `symbol_chunks` | Đọc | `lname IN (...)` + `lname LIKE 'x%'`, nối với `chunks` theo khoảng dòng |
| Vector | `get_vectors` | Đọc | Mỗi lần tối đa 500 khoá trong `IN (...)` |
| Ghi vector | `put_vectors` | Commit mỗi 64 đoạn | `INSERT OR IGNORE` |
| Dọn cache | `prune_vectors` | Khi daemon khởi động | `last_used` < hôm nay − 30 ngày |

**Chỉ mục (index) [XN `schema.py`]:** có index cho mọi cột `file_id` của bảng con, `symbols.lname`, `edges.dst`, `routes.norm`, `consts.name`. **[NĐ]** Đủ cho các truy vấn hiện có. Riêng `files.repo` chỉ được phục vụ qua UNIQUE(`repo`,`path`), mà `repo` là cột đứng đầu, nên vẫn dùng được.

## 5. Ràng buộc và tính toàn vẹn

| Kiểm tra | Kết quả [CT] |
|---|---|
| `PRAGMA integrity_check` | `ok` |
| Chunk không có tệp cha | 0 |
| Dòng FTS không có chunk | 0 |
| Symbol không có tệp cha | 0 |
| Số dòng FTS = số chunk | 1.865 = 1.865 |

**[NĐ]** Toàn vẹn hiện được giữ **bằng mã**: `delete_file` / `delete_repo` xoá kèm bảng con theo `GRAPH_TABLES`. Khoá ngoại không được cưỡng chế, nên một lỗi lập trình sau này có thể để lại dòng mồ côi mà CSDL không chặn. Rủi ro thấp vì chỉ mục dựng lại được.

**Chất lượng dữ liệu đồ thị [CT]:**
- **74/103 route client (72%) có `method = null`**: không suy ra được phương thức HTTP, nên khớp mọi phương thức trong `related`.
- **38/103 route client có `norm = null`**: biểu thức `+` không tính được thành đường dẫn, nên không bao giờ khớp.

Đây là dữ liệu thật, cho thấy độ phủ của việc nhận diện client còn hạn chế ngoài 33 route mẫu nhà thầu đã đo.

## 6. Sao lưu và phục hồi

| Dữ liệu | Có cơ chế sao lưu? | Phục hồi | Đánh giá [NĐ] |
|---|---|---|---|
| `config.toml` (danh sách repo) | **Không** | `repo add` lại bằng tay | Chấp nhận được với 1 người dùng; nên ghi vào README |
| `index.db` | Không cần | Tự dựng lại (`reindex --all`, hoặc đổi schema) | Phù hợp |
| `embed-cache.db` | Không | Tính lại (~2 đoạn/s trên CPU) | Với kho lớn có thể mất nhiều giờ (K2); nên khuyến nghị sao lưu tệp này khi chuyển máy |
| Mô hình | Không | `download-models` | Phù hợp |

Không có bằng chứng về quy trình sao lưu hay di chuyển máy trong tài liệu [CĐTT].

---

## 7. API — Danh sách công cụ MCP

**Giao thức:** MCP qua streamable HTTP, `POST http://127.0.0.1:6700/mcp`, JSON (`json_response=True`). Không có REST endpoint nào khác. Không xác thực. Schema đầu vào dưới đây lấy **trực tiếp từ hệ thống** (`mcp.list_tools()`) [CT]. **Không công cụ nào khai báo schema đầu ra** (`output_schema` rỗng): Claude chỉ biết cấu trúc kết quả qua docstring.

### 7.1 `search`

| Tham số | Kiểu | Mặc định | Ràng buộc | Lỗi khi sai |
|---|---|---|---|---|
| `query` | string | `""` | Không được rỗng **cùng lúc với** `keywords` | `query and keywords are both empty` |
| `keywords` | string[] \| null | null | — | |
| `repos` | string[] \| null | null | Phải là repo đã đăng ký | `unknown repo: X; known: ...` |
| `langs` | string[] \| null | null | **Không kiểm tra**; giá trị lạ → 0 kết quả | — |
| `path_glob` | string \| null | null | Không rỗng, `[` `]` cân bằng | `path_glob is not a valid glob` |
| `kind` | `code` \| `api` \| null | null | Enum (pydantic) | `kind must be one of code, api` |
| `k` | integer | 10 | 1–50 | `k must be between 1 and 50` |

Phản hồi:
```json
{
  "results": [{"repo": "pay", "path": "src/pay/RefundApi.java", "start_line": 1, "end_line": 9,
               "symbol": "RefundApi", "kind": "code", "score": 0.0327, "why": ["bm25", "sym"],
               "snippet": "3: @Path(RefundService.ROOT)\n..."}],
  "truncated": false,
  "status": {"indexing": false, "stale": false, "last_indexed_at": "2026-12-09T17:20:01", "semantic": "ready"}
}
```

### 7.2 `related`

| Tham số | Kiểu | Bắt buộc | Ràng buộc |
|---|---|---|---|
| `repo` | string | Có | Repo đã đăng ký |
| `symbol` | string \| null | Đúng một trong hai | `method`, `Class` hoặc `Class.method` |
| `route` | string \| null | | `[METHOD] /path` |

Phản hồi:
- theo symbol: `{found, definitions[], callers[], callees[], inherited_by[], imported_by[]}`;
- theo route: `{found, route, handlers[], clients[]}`.

Phần tử: `{repo, path, line, symbol, kind? | method?, route? | literal?}`. Mỗi danh sách tối đa 50. Không tìm thấy → `found: false`, không phải lỗi.

### 7.3 `index_status`

Không có tham số. Phản hồi:
```json
{"repos": [{"repo": "...", "files": 0, "chunks": 0, "embedded": 0, "last_scan": "...", "error": null}],
 "indexing": false, "unparsed_files": [], "semantic": "ready|building|unavailable", "hint": "chỉ khi unavailable"}
```

### 7.4 Xử lý lỗi và timeout

| Loại | Hành vi | Căn cứ |
|---|---|---|
| Đầu vào sai | `ToolError` kèm thông điệp nêu trường sai | [XN][CT] tài liệu 5, T13 |
| Lỗi nội bộ | Log traceback; `ToolError("internal error, see daemon.log")` | [XN] `mcp_app.py` |
| Timeout phía server | **Không có** giới hạn thời gian cho một lần gọi công cụ | [XN] (không thấy cấu hình) |
| Đồng thời | Thread pool của anyio (mặc định 40 luồng [GĐ theo mặc định anyio]); truy vấn vector xếp hàng qua `_lock` | [XN] |
| Host không có cổng | 421 (chống DNS-rebinding của thư viện MCP) | [XN] README; chưa tự thử → tài liệu 7 |
| Kích thước phản hồi | `search` ≤ 16.000 ký tự; `related`, `index_status` không giới hạn (mỗi danh sách ≤ 50) | [XN] |

### 7.5 Tích hợp khác (không phải API phục vụ)

| Bên | Cách gọi | Lỗi / timeout |
|---|---|---|
| git | `subprocess.run([... "ls-files" ...])`, **không có timeout** | returncode ≠ 0 → lỗi repo. Git bị treo (ví dụ ổ mạng) sẽ treo luồng indexer [NĐ] |
| Hugging Face | `hf_hub_download(repo, file, revision=<commit cố định>)` | Lỗi mạng ném thẳng ra người dùng |

## 8. Đối chiếu API với đặc tả `specs/mcp-server/spec.md`

| Yêu cầu trong spec | Thực tế | Kết quả |
|---|---|---|
| Daemon 127.0.0.1, `/mcp`, không đổi được sang địa chỉ khác | `HOST` cố định | Khớp |
| Cổng bận → thoát với thông điệp | `daemon.py:34` | Khớp |
| `search` nhận đủ tham số, mô tả `keywords` hướng dẫn tiếng Anh | Có | Khớp |
| Kết quả có `locator?` | **Không có** | Lệch nhẹ (trường tuỳ chọn) |
| Kiểm tra đầu vào: rỗng, k, repo, glob, kind | Có | Khớp |
| `status.indexing = true` khi **một lượt quét hoặc lập chỉ mục ban đầu** đang chạy | Chỉ `true` cho tới lượt quét đầu; các lượt sau và **reindex** không bật cờ | **Lệch** (liên quan K8) |
| `status.stale = true` **cho repo lỗi** | Một cờ chung, không biết repo nào | Lệch nhẹ (`index_status` có chi tiết) |
| `index_status` có `unparsed_files` (đường dẫn + lý do, ≤100) | Luôn `[]` | **Chưa đạt** (M3) |
| `related`: tên không có → `found: false` | Có | Khớp |
| Lỗi nội bộ → ToolError, daemon tiếp tục | Có | Khớp (chưa thử lỗi thật qua HTTP) |
| CLI đủ lệnh; chỉ `download-models` dùng mạng | Đủ lệnh; khả năng tải grammar lúc chạy (M10) | [CĐTT] cần thử ngắt mạng |
| Ví dụ trong spec dùng câu hỏi tiếng Việt `"chỗ xử lý hoàn tiền"` | Phạm vi đã đổi sang chỉ tiếng Anh | Spec **chưa cập nhật** theo quyết định phạm vi |

## 9. Rủi ro dữ liệu và tích hợp (tóm tắt)

| # | Rủi ro | Mức | Kiến nghị |
|---|---|---|---|
| D1 | Khoá ngoại không bật; toàn vẹn dựa vào mã | Thấp | Bật `PRAGMA foreign_keys=ON` + `ON DELETE CASCADE`, hoặc thêm test kiểm tra mồ côi |
| D2 | 72% route client không biết phương thức, 37% không tính được đường dẫn | Trung bình | Đo precision/recall của `related` trên mẫu lớn hơn, chọn ngẫu nhiên |
| D3 | Không có schema đầu ra cho công cụ MCP | Thấp | Khai báo kiểu trả về để client kiểm tra được |
| D4 | Không timeout cho git và cho công cụ | Thấp–TB | Thêm timeout cho `subprocess.run` |
| D5 | `status` không phản ánh reindex và các lượt quét sau | TB | Xem K8 |
| D6 | Không có sao lưu `config.toml` / `embed-cache.db` | Thấp | Ghi hướng dẫn chuyển máy |
| D7 | Spec chưa cập nhật theo phạm vi mới; `locator` chưa có | Thấp | Nhà thầu cập nhật spec |

## Danh mục tiến độ
| Nội dung | Trạng thái |
|---|---|
| Bảng, khoá, ERD, số dòng thật, toàn vẹn | Xong |
| Truy vấn, cập nhật, sao lưu | Xong |
| Danh sách API, tham số, lỗi (lấy từ hệ thống) | Xong |
| Gọi API qua HTTP thật | Chưa → kiểm thử nghiệm thu |
