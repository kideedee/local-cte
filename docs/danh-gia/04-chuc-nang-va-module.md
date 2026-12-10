# Tài liệu 4 — Mô tả chức năng và các module

Dự án: **context-engine** · Commit `7039b49` · Giai đoạn phân tích: 2
Quy ước: **[XN]** Đã xác nhận · **[NĐ]** Nhận định · **[GĐ]** Giả định · **[CĐTT]** Chưa đủ thông tin.

Tài liệu này mô tả **mã làm gì**, dựa trên việc đọc mã. Mã có mặt **không có nghĩa** chức năng đã đúng hay đã hoàn thiện. Mỗi chức năng có cột "Hoàn thiện theo mã", còn kiểm chứng hành vi để ở tài liệu 8 và 10.

---

## 1. Bảng tổng hợp chức năng

| # | Chức năng | Module chính | Đặc tả tương ứng | Hoàn thiện theo mã | Có test? |
|---|---|---|---|---|---|
| F1 | Quản lý repo (thêm/xoá/liệt kê) | `cli.py`, `config.py` | repo-indexing | Có | Có (`test_cli`) |
| F2 | Chọn tệp để lập chỉ mục | `ingest/select.py`, `sources/` | repo-indexing | Có | Có |
| F3 | Cắt đoạn mã (Java / OpenAPI / cửa sổ dòng) | `ingest/chunk/` | code-chunking | Có (chỉ Java theo cú pháp) | Có |
| F4 | Đồng bộ tăng dần + dựng lại | `ingest/sync.py` | repo-indexing | Có; **thiếu cơ chế lùi chu kỳ theo CPU (M4)** | Có |
| F5 | Embedding nền + bộ đệm vector | `ingest/embed.py`, `embedding.py`, `store/vectors.py` | hybrid-retrieval | Có | Có |
| F6 | Đồ thị mã: symbol, cạnh gọi/kế thừa/import | `ingest/graph.py` | code-graph | Có (chỉ Java) | Có |
| F7 | Route HTTP server/client + hằng số | `ingest/routes.py`, `resolve.py` | code-graph | Có (JAX-RS, OpenAPI, client Java) | Có |
| F8 | Tìm kiếm lai (`search`) | `retrieve/*`, `server/tools/search.py` | hybrid-retrieval, mcp-server | Có; **lỗi lọc `path_glob` (M1)** | Một phần |
| F9 | Rerank | `retrieve/rerank.py` | hybrid-retrieval | Có, **tắt mặc định** | Có |
| F10 | Truy vấn đồ thị (`related`) | `retrieve/related.py`, `server/tools/related.py` | code-graph, mcp-server | Có | Có (phần retrieve) |
| F11 | Trạng thái (`index_status`, CLI `status`) | `server/tools/index_status.py`, `cli.py` | mcp-server | **Thiếu `unparsed_files` (M3)** | Không |
| F12 | Tải mô hình | `embedding.download`, `cli.py` | mcp-server (CLI) | Có | Không [CĐTT] |
| F13 | Daemon, xử lý lỗi công cụ | `server/daemon.py`, `mcp_app.py` | mcp-server | Có | Một phần |

## 2. Mô tả theo module

### 2.1 `config.py` — cấu hình và hằng số
- **Nhiệm vụ:**
  - đường dẫn dữ liệu (`HOME`, mặc định `~/.context-engine`, đổi được bằng biến `CONTEXT_ENGINE_HOME`);
  - thư mục mô hình;
  - toàn bộ ngưỡng và tham số;
  - đọc/ghi `config.toml`.
- **Hàm quan trọng:**
  - `load()`: trả về `port`, `repos`, `model`, `device`, `threads`, `rerank`. Biến môi trường được ưu tiên hơn tệp.
  - `add_repo(path, name)`: chuẩn hoá đường dẫn tuyệt đối; từ chối nếu trùng tên hoặc nếu không phải repo git.
  - `remove_repo(name)`.
  - `_save()`: ghi lại tệp, giữ các khoá người dùng đã đặt.
- **Tham số nghiệp vụ chính [XN `config.py`]:**

| Tham số | Giá trị | Ý nghĩa |
|---|---|---|
| `HOST` | 127.0.0.1 (không đổi được) | Chỉ nghe trong máy |
| `MAX_SIZE` | 1 MiB | Tệp lớn hơn bị bỏ qua |
| `POLL_SECONDS` | 5 | Chu kỳ quét |
| `CHUNK_MAX` / `WIN`, `OVERLAP` | 150 dòng / 60, 10 | Kích thước đoạn |
| `ERR_RATIO` | 0,3 | Quá 30% dòng lỗi cú pháp → cắt theo cửa sổ dòng |
| `RRF_WEIGHTS` | bm25 0,5 · vec 2,0 · sym 1,0 | Trọng số hợp nhất (chỉnh ở phase 7) |
| `RESPONSE_CHARS` | 16.000 | Giới hạn kích thước phản hồi `search` |
| `EMBED_BATCH` | 4 | Giảm từ 16 để RAM đỉnh < 2 GB |
| `CACHE_PRUNE_DAYS` | 30 | Xoá vector không dùng |
| `MIN_SYMBOL`, `STOP_NAMES` | 4; get, set, run, handle... | Lọc tên quá chung khỏi đồ thị |
| `TS_LANGS` | chỉ `java` | Ngôn ngữ được phân tích cú pháp |

**[NĐ] Ghi chú:**
- `config.load()` đọc lại `config.toml` ở **mỗi** lần gọi công cụ và mỗi lượt quét. Nhờ vậy thêm/xoá repo có hiệu lực ngay mà không phải khởi động lại daemon.
- Mặt trái: thay đổi `model` hoặc `threads` cũng có hiệu lực một phần ngay lập tức. Mô hình đã nạp được giữ theo tên, nên hành vi khi đổi mô hình lúc đang chạy chưa được kiểm chứng [CĐTT].

### 2.2 `text.py` — xử lý chữ dùng chung
| Hàm | Làm gì | Ví dụ |
|---|---|---|
| `fold` | Bỏ dấu, chữ thường | `Đơn` → `don` |
| `parts` | Tách camelCase / snake_case | `getRefundById` → get, refund, by, id |
| `idents` | Tập từ con của mọi định danh ghép (cột `idents` của FTS) | |
| `drop_vi` | Xoá các từ chứa chữ cái riêng của tiếng Việt | `log.error("Lỗi xử lý")` → `log.error(" ")` |
| `route_norm` | Chuẩn hoá đường dẫn HTTP | `https://h/refunds/{id}?x` → `/refunds/{}` |

**Quy tắc nghiệp vụ quan trọng [XN]:** chú thích, chuỗi và log tiếng Việt **bị loại hoàn toàn** khỏi chỉ mục và embedding. Đây là quyết định phạm vi ngày 09/12/2026.

**[NĐ] Ý nghĩa quản lý:** nếu đội ngũ có thói quen viết chú thích hoặc tên nghiệp vụ bằng tiếng Việt, phần tri thức đó sẽ **không tìm được**. Cần chủ đầu tư xác nhận chấp nhận điều này.

### 2.3 `sources/` — I/O tệp và git
- `git.list_files(root)`: `git ls-files -co --exclude-standard -z` (tệp đã theo dõi + tệp mới chưa bị ignore). Lỗi → `RuntimeError("path not found" | "not a git working tree")`.
- `files.read_text(path, max)`: trả `None` khi là thư mục, symlink, tệp không tồn tại, quá lớn, nhị phân (có byte 0 trong 8 KiB đầu) hoặc không đọc được. Giải mã UTF-8, ký tự lỗi được thay thế.
- `files.index_lock(wait)`: khoá `flock` liên tiến trình.
- `paths.glob_re`, `matches`: chuyển glob thành regex (dùng cho chọn tệp và lọc vector). `file_meta`: ngôn ngữ theo đuôi tệp; `kind="api"` khi tên tệp yaml/json bắt đầu bằng `openapi` hoặc `swagger`.

**Quy tắc [XN]:** symlink **không** được đọc. Đây là điểm tốt cho an toàn: tránh đọc tệp ngoài repo qua liên kết.

### 2.4 `store/` — lưu trữ
| Tệp | Hàm chính |
|---|---|
| `connection.py` | `connect()` / `connect_cache()`: mở SQLite WAL, `synchronous=NORMAL`, timeout 30 s, đảm bảo schema |
| `schema.py` | `ensure_schema`: khác `SCHEMA_VERSION` (hiện "8") → **xoá mọi bảng, tạo lại** trong một giao dịch `BEGIN IMMEDIATE` |
| `files.py` | `insert_file`, `delete_file` (xoá kèm chunks, FTS, đồ thị), `touch_file`, `repo_files` |
| `chunks.py` | `insert_chunks`, `fts_search` (BM25 có trọng số cột path 2 / body 1 / idents 0,5), `chunk_rows`, `chunk_sig` |
| `vectors.py` | `cached_keys`, `get_vectors`, `put_vectors` (INSERT OR IGNORE), `touch_vectors`, `prune_vectors` |
| `graph.py` | `insert_graph`, `symbol_chunks`, `symbols_named`, `edges_to/from`, `route_rows`, ... |
| `repos.py` | `delete_repo`, `set_scan_time`/`last_scan` (lưu trong bảng `meta`), `repo_stats` |

Mọi giá trị người dùng truyền vào đều đi qua tham số `?`. Tên bảng ghép bằng f-string chỉ lấy từ hằng số. **[XN] Không thấy nguy cơ SQL injection.** Truy vấn FTS: mỗi token được bao trong dấu `"`, và token chỉ chứa ký tự chữ/số (`lexical.py:10`).

### 2.5 `ingest/` — lập chỉ mục

**`select.read_if_indexable`** — quy tắc chọn tệp, theo thứ tự [XN `select.py:14-26`]:
1. Đuôi tài liệu (`.md .txt .rst .adoc .pdf .docx .doc ...`) → bỏ.
2. Không đọc được, quá 1 MiB hoặc nhị phân → bỏ.
3. Khớp `exclude` của repo (tệp `.context-engine.toml`) → bỏ.
4. Không khớp `include` mà khớp danh sách loại trừ sẵn (node_modules, build, target, *.min.js, lock...) → bỏ.
5. Không khớp `include` mà 5 dòng đầu có "generated / do not edit" → bỏ.
6. Còn lại → lập chỉ mục. (`include` thắng danh sách loại trừ sẵn, nhưng không thắng giới hạn kích thước/nhị phân.)

**`chunk/`** — cắt đoạn:
| Trường hợp | Cách cắt | Symbol |
|---|---|---|
| Java, lỗi cú pháp ≤ 30% dòng | Theo nút cú pháp, đoạn ≤ 150 dòng; nút lớn tách đệ quy; nút nhỏ liền kề gộp lại; javadoc dính vào khai báo sau nó | Tên đầy đủ `Outer.Inner.method` |
| YAML/JSON có khoá `openapi`/`swagger` và `paths` | Mỗi cặp phương thức + đường dẫn một đoạn; văn bản = method, path, operationId, summary, description, tên tham số, tên schema | `POST /refunds` |
| Còn lại hoặc thất bại | Cửa sổ 60 dòng, chồng 10 dòng | không có |

**`sync`** — xem luồng chi tiết ở tài liệu 5. Quy tắc chính:
- so stat (kích thước, mtime) trước; nếu đổi thì so SHA-1 nội dung;
- mỗi tệp một giao dịch;
- lỗi của một repo không chặn repo khác.

**`graph` + `routes` + `resolve`** — đồ thị (chỉ Java):
- **Symbol:** định nghĩa lớp/phương thức từ truy vấn tags. Tên < 4 ký tự hoặc thuộc stop-list bị bỏ.
- **Cạnh:** `call` (kèm gợi ý receiver: `refundService.create()` → `refundService`), `inherit`, `import` (bỏ `java.*`, `javax.*` và import dấu `*`).
- **Route server:** annotation JAX-RS (`@Path` lớp + `@GET/@POST...` + `@Path` phương thức). Hằng số trong `@Path(Uri.ROOT)` được tính sau mỗi lượt quét bởi `resolve`.
- **Route client:** chuỗi hằng trông giống đường dẫn và biểu thức nối `+` có hằng số. Phương thức HTTP suy ra từ lời gọi nhận chuỗi đó: đối số `HttpMethod.X`, hoặc tên kiểu `getMono`/`postAbs`. Không suy ra được → `method = null`, khớp mọi phương thức.

**[NĐ] Giới hạn cần biết:** đây là liên kết **theo tên**, không phải phân giải kiểu chính xác (thiết kế đã ghi Non-goal: không dùng SCIP/LSP). Hệ quả:
- trùng tên lớp/phương thức giữa các repo có thể sinh cạnh sai;
- route client chỉ nhận ra khi đường dẫn nằm trong cùng tệp và đi qua các mẫu đã biết.

Nhà thầu báo độ chính xác/độ phủ = 1,0 trên 33 route mẫu (`SUMMARY.md`). Bộ mẫu này nhỏ và do phía dự án chọn.

**`embed`** — luồng nền:
- tìm các đoạn chưa có vector trong bộ đệm;
- đọc lại tệp, cắt đoạn lại, nhận diện đoạn theo hash;
- embedding theo lô 4, commit sau mỗi 64 đoạn;
- chỉ chạy lại khi số đoạn hoặc số vector thay đổi;
- mỗi giờ cập nhật `last_used`; khi khởi động thì xoá vector không dùng quá 30 ngày.

### 2.6 `embedding.py` — mô hình cục bộ
- `Embedder.embed(texts, query)`: thêm tiền tố truy vấn hoặc tài liệu, token hoá (cắt ở 512 token), chạy ONNX, gộp vector (mean / cls / last token tuỳ mô hình), chuẩn hoá L2.
- `key(model, chunk_hash)`: khoá bộ đệm = SHA-1(tên mô hình @ revision + hash văn bản). Đổi mô hình hoặc trọng số sẽ không dùng nhầm vector cũ.
- `to_int8`: lượng tử hoá để lưu trữ.
- `get()` / `get_reranker()`: nạp một lần cho mỗi tiến trình, trả `None` nếu thiếu tệp mô hình.

### 2.7 `retrieve/` — truy vấn

```mermaid
flowchart LR
  Q[query + keywords] --> T[lexical.tokens<br/>tách, bỏ dấu, ≤64 token]
  T --> L[BM25 top 100]
  Q --> S[symbol: tên định danh<br/>khớp chính xác / tiền tố, top 50]
  Q --> V[vector: embed câu hỏi<br/>dot product, top 100]
  L & S & V --> F[RRF: Σ trọng số / 60+hạng]
  F --> R{rerank bật?}
  R -- có --> RR[cross-encoder top 20]
  R -- không --> D
  RR --> D[dedupe đoạn chồng lấn]
  D --> G[gom theo tệp: k tệp, ≤3 đoạn/tệp]
  G --> SN[snippet ≤3 dòng/đoạn]
  SN --> A[assemble.fit ≤16.000 ký tự]
```

| Module | Quy tắc chính |
|---|---|
| `lexical` | Token = từ chữ/số trong câu hỏi và từ khoá, cộng các phần tách camelCase, bỏ dấu, dài > 1 ký tự, tối đa 64. Nối bằng OR |
| `symbol` | Từ có dạng định danh trong câu hỏi (camelCase, có `_`) và mọi từ khoá ≥ 4 ký tự phải trùng tên symbol. Từ khoá còn khớp theo tiền tố. Từ tiếng Anh thường trong câu hỏi bị bỏ qua (vì làm giảm MRR) |
| `semantic` | Ma trận float32 trong RAM, dựng lại khi số đoạn hoặc số vector đổi. Lọc repo/lang/kind/path sau khi tính điểm. Trạng thái `ready`/`building`/`unavailable` |
| `fusion` | Lỗi vector hoặc rerank → ghi log, tiếp tục với các nhánh còn lại. Hoà điểm phá bằng (repo, path, dòng) để kết quả ổn định |
| `assemble` | Bỏ đoạn chồng dòng với đoạn tốt hơn cùng tệp. Cắt kết quả từ cuối cho tới khi JSON (thụt lề 2) ≤ 16.000 ký tự |
| `localise.snippet` | Tối đa 3 dòng chứa nhiều token nhất, mỗi dòng ≤ 200 ký tự; không có dòng khớp → lấy các dòng đầu đoạn |
| `related.symbol` | Tìm định nghĩa trong repo. Callers/inherited_by: cạnh trỏ tới tên đó, giữ lại nếu định nghĩa này thuộc nhóm "tốt nhất" (khớp receiver > cùng tệp > cùng repo). imported_by: theo FQN. Callees: cạnh xuất phát từ symbol đó. Mỗi danh sách ≤ 50 |
| `related.route` | Chuẩn hoá đường dẫn. Handlers: route server **trong repo đã cho**. Clients: route client **mọi repo** có cùng đường dẫn chuẩn hoá, khớp phương thức hoặc phương thức không xác định |

### 2.8 `server/` — giao tiếp

**Công cụ MCP** (đặc tả đầy đủ ở tài liệu 6):

| Công cụ | Kiểm tra đầu vào [XN] | Đầu ra |
|---|---|---|
| `search` | `query` và `keywords` không được cùng rỗng; `k` trong 1–50; `repos` phải là repo đã đăng ký; `kind` ∈ {code, api}; `path_glob` không rỗng và cân ngoặc `[ ]`. **Không** kiểm tra `langs` (giá trị lạ → không có kết quả) | `{results[], truncated, status{indexing, stale, last_indexed_at, semantic}}` |
| `related` | `repo` phải đã đăng ký; đúng **một** trong `symbol` / `route` | `{found, definitions, callers, callees, inherited_by, imported_by}` hoặc `{found, route, handlers, clients}` |
| `index_status` | — | `{repos[{repo, files, chunks, embedded, last_scan, error}], indexing, unparsed_files: [] (gán cứng), semantic, hint?}` |

**Xử lý lỗi [XN `mcp_app.py:10-20`]:**
- lỗi đầu vào → `ToolError` kèm thông điệp rõ (ví dụ liệt kê các repo hợp lệ);
- lỗi khác → ghi traceback vào `daemon.log`, trả `"internal error, see daemon.log"`, không lộ chi tiết.

**Dòng lệnh** (`cli.py`):

| Lệnh | Điều kiện / nhánh |
|---|---|
| `serve` | Cổng bận → thoát với thông báo |
| `status` | In số tệp, lần quét cuối mỗi repo, kích thước DB |
| `reindex NAME \| --all` | Thiếu cả hai → lỗi; tên lạ → lỗi; chờ khoá tối đa 30 s, quá hạn → "indexer is busy" |
| `repo add PATH [--name]` | Trùng tên / không phải repo git → lỗi |
| `repo remove NAME` | Lấy khoá (chờ 30 s) → xoá khỏi config → xoá dòng trong DB → commit |
| `repo list` | In tên + đường dẫn |
| `download-models [tên...\|all]` | Tên lạ → lỗi; tải grammar + mô hình theo revision cố định |

## 3. Điều nhà thầu cần giải trình (chuyển sang tài liệu 9)
1. M3: vì sao `unparsed_files` gán cứng rỗng trong khi đặc tả yêu cầu? Kế hoạch thực hiện?
2. M1: hành vi mong muốn của `path_glob` là gì? Vì sao các nhánh dùng hai cách khớp khác nhau?
3. M4: cơ chế lùi chu kỳ quét theo CPU (D8) có còn trong phạm vi không?
4. Chú thích và chuỗi tiếng Việt bị loại khỏi chỉ mục: đã đánh giá tác động lên kho mã thực tế chưa?
5. M10: daemon có thể tải grammar qua mạng khi chạy lần đầu. Có trái cam kết "chỉ `download-models` dùng mạng" không?

## 4. Danh mục tiến độ
| Nội dung | Trạng thái |
|---|---|
| Mô tả 13 chức năng, 8 nhóm module | Xong |
| Quy tắc nghiệp vụ, điều kiện, nhánh lỗi ở mức hàm | Xong (mức tổng thể); chi tiết từng luồng → tài liệu 5 |
| Kiểm chứng hành vi bằng chạy thử | Mới làm cho M1, M2; còn lại → giai đoạn 6 |
