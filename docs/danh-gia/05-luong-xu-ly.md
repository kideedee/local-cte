# Tài liệu 5 — Luồng nghiệp vụ và luồng xử lý kỹ thuật

Dự án: **context-engine** · Commit `7039b49` · Giai đoạn phân tích: 3
Quy ước: **[XN]** Đã xác nhận (đọc mã) · **[CT]** Đã chạy thử ngày 09/12/2026 · **[NĐ]** Nhận định · **[GĐ]** Giả định · **[CĐTT]** Chưa đủ thông tin.

---

## 0. Cách kiểm chứng

Ngoài đọc mã, tôi đã **chạy thử trực tiếp các hàm của hệ thống** trên một repo git mẫu trong `/tmp/ce-flow/`:
- dùng thư mục dữ liệu riêng (`CONTEXT_ENGINE_HOME=/tmp/ce-flow/home`), không đụng dữ liệu thật của người dùng;
- không có mô hình, nên nhánh vector ở trạng thái `unavailable`.

Repo mẫu gồm 3 tệp Java (service, API JAX-RS dùng hằng số trong `@Path`, client gọi `postMono`), 1 tệp README và 1 symlink trỏ ra `/etc/hosts`. Kịch bản nằm ở `/tmp/ce-flow/scripts/flow.py` và `flow2.py`.

**Giới hạn:**
- Chưa chạy daemon HTTP thật và chưa gọi qua Claude Code.
- Chưa có mô hình, nên các luồng embedding và vector chỉ được đọc mã, chưa chạy.

### Kết quả chạy thử

| # | Kịch bản | Kết quả | Đánh giá |
|---|---|---|---|
| T1 | Lập chỉ mục lần đầu | 3 tệp Java được lập; **README (tài liệu) và symlink bị bỏ** | Đúng quy tắc |
| T2 | Tìm "where are refunds created" + keywords `refund` | 3 tệp, `why` = bm25 + sym | Đúng |
| T3 | Tìm từ tiếng Việt "hoàn tiền" (có trong chú thích) | 0 kết quả | Đúng quy tắc loại tiếng Việt |
| T4 | `path_glob="RefundApi.java"` | **0 kết quả** dù tệp tồn tại | **Lỗi M1 xác nhận ở mức chức năng** |
| T5 | `related` route `POST /refunds/{id}` | Handler `RefundApi.create` (hằng `ROOT` ở tệp khác đã được tính); client `Client.call`, method POST | Đúng |
| T6 | `related` symbol `createRefund` | Caller `RefundApi.create`, callee `validateOrder` | Đúng |
| T7 | Sửa tệp (thêm lớp mới) rồi quét | 1 tệp thay đổi, 0,012 s; tìm được ngay | Đúng |
| T8 | Xoá `RefundApi.java` rồi quét | 1 thay đổi; route không còn | Đúng |
| T9 | Quét lại khi không có gì thay đổi | 0 thay đổi | Đúng |
| T10 | Repo có đường dẫn không tồn tại | `errors = {ghost: "path not found"}`, các repo khác vẫn chạy | Đúng |
| T11 | `reindex` toàn repo, đo từ một kết nối đọc song song | Số tệp thấy được: 2 → **1** → 2 | **Xác nhận K8/M11: tìm kiếm thấy chỉ mục dở dang** |
| T12 | Giả lập lệch `SCHEMA_VERSION` | Mọi bảng bị xoá, 0 tệp, `last_scan=None` cho tới lượt quét sau | Đúng thiết kế (dữ liệu dẫn xuất) |
| T13 | Đầu vào sai cho `search` / `related` | `ToolError` kèm thông điệp rõ cho: query rỗng, k=0, repo lạ, glob lỗi, thiếu hoặc thừa symbol/route | Đúng |
| T14 | `langs=["cobol"]` | Không báo lỗi, 0 kết quả | [NĐ] Chấp nhận được nhưng không nhất quán với cách xử lý `repos` |

**[NĐ] Quan sát thêm (T2):** tìm từ khoá `refund` **không** khớp `refunds`. Tokenizer `unicode61` không đưa từ về dạng gốc (stemming). Hệ thống bù bằng tách camelCase, từ khoá do Claude cung cấp và nhánh vector. Khi nhánh vector chưa sẵn sàng (đang build hoặc thiếu mô hình), độ phủ sẽ giảm.

---

## L1. Cài đặt và tải mô hình

| Mục | Nội dung |
|---|---|
| Ai kích hoạt | Lập trình viên (một lần) |
| Đầu vào | Mã nguồn; kết nối Internet |
| Các bước | `uv tool install .` → `context-engine download-models [tên\|all]` → tải grammar tree-sitter (`prefetch_grammars`) → với mỗi mô hình, tải tệp ONNX + tokenizer theo **revision cố định** vào `MODELS_DIR/<tên>` |
| Nhánh lỗi | Tên mô hình lạ → thoát với `unknown model: ...` (`cli.py:32`). Lỗi mạng → ngoại lệ của huggingface_hub, **không bắt riêng** [XN] |
| Lưu ở đâu | `MODELS_DIR` (biến `CONTEXT_ENGINE_MODELS` > `models_dir` trong config > `./models` cạnh mã nguồn > `~/.context-engine/models`) |
| Ngoại lệ | Tải dở dang: `available()` chỉ kiểm tra tệp **có tồn tại**, không kiểm tra kích thước hay checksum → tệp hỏng có thể bị coi là sẵn sàng [NĐ, CĐTT] |

## L2. Thêm, xoá, liệt kê repo

```mermaid
flowchart TD
  A[repo add PATH --name] --> B{Tên trùng?}
  B -- có --> E1[Lỗi: repo name already registered]
  B -- không --> C{Là thư mục + git work tree?}
  C -- không --> E2[Lỗi: not a git working tree]
  C -- có --> D[Ghi config.toml] --> F[Daemon tự nhận ở lượt quét sau ≤5s]
  R[repo remove NAME] --> L{Lấy index.lock trong 30s?}
  L -- không --> E3[Lỗi: indexer is busy]
  L -- có --> G{Tên tồn tại?}
  G -- không --> E4[Lỗi: unknown repo]
  G -- có --> H[Xoá khỏi config.toml] --> I[Xoá mọi dòng của repo trong index.db] --> J[commit]
```

- **Điều kiện:** `repo add` không cần khoá và không động vào CSDL. Daemon đọc lại `config.toml` ở mỗi lượt quét [XN `sync.py:108`].
- **Ngoại lệ [NĐ]:** `repo remove` ghi `config.toml` trước, xoá DB sau. Nếu xoá DB thất bại thì repo đã biến mất khỏi cấu hình nhưng dòng dữ liệu vẫn còn: vẫn xuất hiện trong kết quả tìm kiếm mà không còn trong danh sách repo. Xác suất thấp.
- **Vector của repo đã xoá** vẫn nằm trong `embed-cache.db` tới khi bị dọn sau 30 ngày không dùng. Dữ liệu (dạng vector) của mã đã gỡ còn trên đĩa thêm một thời gian [XN `embed.py:54`].

## L3. Khởi động daemon

```mermaid
sequenceDiagram
  participant U as Người dùng
  participant CLI as cli serve
  participant UV as uvicorn
  participant L as lifespan
  participant IX as luồng indexer
  participant EB as luồng embedder
  U->>CLI: context-engine serve
  CLI->>CLI: đọc port, thử bind 127.0.0.1:port
  alt cổng bận
    CLI-->>U: thoát "port N in use"
  else cổng trống
    CLI->>CLI: cấu hình log (daemon.log + màn hình)
    CLI->>UV: run(app)
    UV->>L: startup
    L->>IX: start (daemon thread)
    L->>EB: start (daemon thread)
    L->>L: MCP session manager
    Note over IX: STATE.indexing = True cho tới lượt quét đầu
    Note over EB: dọn vector >30 ngày, nạp mô hình nếu có
  end
```

**[NĐ]** Hai luồng nền là *daemon thread*: Ctrl-C dừng tiến trình mà không chờ chúng. Việc này an toàn nhờ mỗi tệp và mỗi lô vector là một giao dịch riêng. Không thấy cơ chế tự khởi động lại luồng nếu luồng chết; tuy vậy cả hai vòng lặp đều bắt mọi ngoại lệ, nên luồng khó chết [XN `sync.py:144`, `embed.py:81`].

## L4. Quét và lập chỉ mục tăng dần (luồng trung tâm)

| Mục | Nội dung |
|---|---|
| Ai kích hoạt | Luồng `indexer`, mỗi 5 s |
| Điều kiện bắt đầu | Lấy được `index.lock` không chờ; không được thì bỏ qua lượt này |
| Đầu vào | `config.toml` (danh sách repo), `git ls-files`, stat tệp, nội dung tệp |
| Lưu ở đâu | `files`, `chunks`, `chunks_fts`, `symbols`, `edges`, `routes`, `consts`, `meta(scan:<repo>)` |
| Đầu ra | `STATE.indexing = False` sau lượt đầu; `STATE.errors` theo repo |

```mermaid
flowchart TD
  S[Với mỗi repo trong config] --> G{git ls-files OK?}
  G -- không --> ER[STATE.errors repo = path not found / not a git working tree<br/>giữ nguyên dữ liệu cũ] --> NEXT
  G -- có --> RC{include/exclude đổi<br/>hoặc lượt đầu từ khi khởi động?}
  RC -- có --> RECHK[recheck = mọi tệp]
  RC -- không --> F
  RECHK --> F[Với mỗi tệp trong danh sách]
  F --> ST{stat được?}
  ST -- không --> F
  ST -- có --> SAME{recheck=false và<br/>size+mtime trùng dòng cũ?}
  SAME -- có --> F
  SAME -- không --> SK{Đã bị loại trước đó<br/>với cùng stat?}
  SK -- có --> F
  SK -- không --> RD{read_if_indexable}
  RD -- None --> DEL1[Có dòng cũ → xoá tệp + commit<br/>ghi nhớ đã loại] --> F
  RD -- văn bản --> H{SHA-1 trùng?}
  H -- có --> TOUCH[Chỉ cập nhật stat] --> CM
  H -- không --> IDX[Xoá dòng cũ → cắt đoạn → chèn chunks + FTS<br/>→ trích đồ thị, lỗi thì chỉ log] --> CM[commit tệp]
  CM --> F
  F -- hết --> GONE[Tệp trong DB nhưng không còn trong git → xoá, commit từng tệp]
  GONE --> CH{Có thay đổi?}
  CH -- có --> RES[resolve_routes cho TOÀN BỘ route mọi repo → commit]
  CH -- không --> NEXT
  RES --> TS[Ghi thời điểm quét] --> NEXT[Repo kế tiếp]
```

**Quy tắc then chốt [XN `sync.py`]:**
- **Stat trước khi đọc tệp.** Nếu tệp bị ghi trong lúc đọc, stat mới trên đĩa sẽ khác stat đã lưu, nên lượt sau quét lại (cùng nguyên tắc "racy-clean" của git).
- **Mỗi tệp một giao dịch.** Nếu tiến trình chết giữa chừng, tệp chưa commit đơn giản sẽ được phát hiện lại ở lượt sau.
- **Lỗi trích đồ thị không làm mất đoạn mã** (`sync.py:27-30`).
- **Danh sách tệp đã loại (`_skipped`) chỉ nằm trong RAM** và mất khi khởi động lại. Điều này có chủ đích: lượt đầu sau khởi động luôn kiểm tra lại toàn bộ.

**Ngoại lệ và rủi ro:**
| Tình huống | Hành vi | Mức |
|---|---|---|
| Repo bị xoá hoặc di chuyển | Báo lỗi trong `index_status`, **giữ dữ liệu cũ** (stale), `search.status.stale = true` | [XN][CT T10] |
| Tệp nhị phân / > 1 MiB / sinh tự động | Bỏ qua và ghi nhớ theo stat để không đọc lại | [XN] |
| Lỗi không lường trước | Ghi log traceback; `errors[repo] = "internal error, see daemon.log"` | [XN] |
| Lượt đầu sau khởi động trên kho lớn | Đọc và hash **mọi tệp** (recheck), dù chỉ mục đã có. Trong khi đó `STATE.indexing = true` | [XN] [NĐ] thời gian chưa đo ở quy mô lớn |
| Một thay đổi nhỏ trên kho lớn | `resolve_routes` vẫn duyệt toàn bộ hằng số và route của mọi repo (M6) | [XN] |
| Quét tốn CPU | Không có cơ chế lùi chu kỳ (M4) | [XN] |

## L5. Dựng lại chỉ mục (`reindex`)

```mermaid
sequenceDiagram
  participant U as Người dùng
  participant C as CLI reindex
  participant K as index.lock
  participant DB as index.db
  participant D as Daemon (search)
  U->>C: reindex NAME | --all
  C->>C: kiểm tra tham số, tên repo
  C->>K: chờ khoá ≤30s
  alt không lấy được
    C-->>U: "indexer is busy" (mã thoát ≠ 0)
  else lấy được
    C->>DB: DELETE mọi dòng của repo (chưa commit)
    loop từng tệp
      C->>DB: chèn tệp, COMMIT
      D->>DB: search đọc → thấy repo THIẾU tệp
    end
    C->>DB: resolve_routes, commit
    C-->>U: "reindexed in X s" + lỗi nếu có
  end
```

**[CT T11] Đã xác nhận:** sau commit đầu tiên, kết nối đọc chỉ thấy 1/2 tệp. Daemon không biết đang có reindex, vì `STATE` nằm ở tiến trình CLI, nên `search.status` vẫn báo bình thường.

**Tác động [NĐ]:** trong lúc reindex (dưới 40 s ở quy mô đã đo, có thể nhiều phút ở kho lớn [GĐ]), Claude nhận kết quả thiếu mà không có cảnh báo. README nói "khi daemon chạy hiếm khi cần reindex", nên tần suất thấp.

**Hướng xử lý gợi ý:**
- dựng lại trong một giao dịch duy nhất (đánh đổi: giữ khoá ghi lâu); hoặc
- ghi cờ "rebuilding" vào bảng `meta` để `search` báo `indexing = true`.

## L6. Embedding nền

```mermaid
flowchart TD
  A[Mỗi 5s] --> M{Mô hình có sẵn?}
  M -- không --> A
  M -- có --> SIG{chữ ký thay đổi?<br/>model, số chunk + max id, số vector}
  SIG -- không --> T
  SIG -- có --> P[Đọc mọi chunk + mọi khoá cache<br/>→ danh sách chunk thiếu vector theo tệp]
  P --> F[Với mỗi tệp: đọc lại tệp, cắt đoạn lại,<br/>giữ đoạn có hash cần tính]
  F --> B[Lô 4 → ONNX → int8;<br/>mỗi 64 đoạn: ghi cache + commit]
  B --> T{Đã quá 1 giờ từ lần touch?}
  T -- có --> U[Cập nhật last_used cho mọi vector đang dùng] --> A
  T -- không --> A
```

- **Điều kiện bỏ qua [XN `embed.py:5-7`]:** tệp đã đổi sau khi lập chỉ mục thì hash không khớp, đoạn bị bỏ qua cho tới khi indexer quét lại.
- **Ngoại lệ:** mọi lỗi đều được log và thử lại sau 5 s. Không có giới hạn số lần thử. Nếu một tệp luôn gây lỗi mô hình, lượt embedding sẽ thất bại lặp lại mỗi khi chữ ký thay đổi; `last_sig` không được cập nhật khi lỗi, nên **lượt sau quét lại toàn bộ** [XN `embed.py:75-82`] [NĐ].
- **Tài nguyên [XN theo báo cáo nhà thầu]:** cache trống, 1.865 đoạn mất ~14,7 phút; RAM đỉnh 1,93 GB.
- **Trong lúc embedding,** `search.status.semantic = "building"`, nhánh vector chỉ dùng các đoạn đã có vector.

## L7. Tìm kiếm (`search`) — luồng chính phục vụ Claude

| Mục | Nội dung |
|---|---|
| Ai kích hoạt | Claude Code gọi công cụ MCP |
| Đầu vào | `query`, `keywords[]`, `repos[]`, `langs[]`, `path_glob`, `kind`, `k` (1–50, mặc định 10) |
| Đầu ra | `results[{repo, path, start_line, end_line, symbol, kind, score, why[], snippet}]`, `truncated`, `status{indexing, stale, last_indexed_at, semantic}` |

```mermaid
sequenceDiagram
  participant CC as Claude Code
  participant T as tools/search
  participant FU as fusion
  participant LX as lexical (FTS5)
  participant SY as symbol
  participant SE as semantic
  participant AS as assemble
  CC->>T: search(...)
  T->>T: kiểm tra đầu vào (lỗi → ToolError)
  T->>FU: search
  FU->>LX: tokens → BM25 top 100
  FU->>SY: định danh → symbol top 50
  FU->>SE: embed câu hỏi → dot product top 100
  alt lỗi mô hình
    SE--xFU: exception → log, bỏ nhánh vector
  end
  FU->>FU: RRF (0,5 / 2,0 / 1,0), [rerank nếu bật]
  FU->>FU: dedupe, gom theo tệp (≤3 đoạn/tệp, k tệp), đọc tệp lấy snippet
  FU-->>T: kết quả
  T->>T: status (indexing, stale, last scan, semantic)
  T->>AS: fit ≤ 16.000 ký tự
  T-->>CC: {results, truncated, status}
```

**Các nhánh [XN]:**
| Điều kiện | Kết quả |
|---|---|
| Đầu vào sai | `ToolError` kèm thông điệp [CT T13] |
| Chỉ mục đang dựng | Trả kết quả hiện có, `status.indexing = true` (không chặn chờ) |
| Mô hình thiếu | `semantic = "unavailable"`, chỉ BM25 + symbol |
| Đang embedding | `semantic = "building"`, vector một phần |
| Một repo lỗi | `status.stale = true` (cờ chung, không nói repo nào) |
| Phản hồi > 16.000 ký tự | Cắt từ cuối, `truncated = true` |
| Lỗi nội bộ khác | `ToolError("internal error, see daemon.log")` |

**Hiệu năng [XN theo báo cáo nhà thầu, `phase8-gate.md`]:** p50 ≈ 0,1 s, p95 ≈ 0,13–0,17 s trên 1.865 đoạn. Đạt mục tiêu thiết kế p95 ≤ 1,5 s, **ở quy mô này**.

**[NĐ]** Mỗi truy vấn:
- mở một kết nối SQLite mới và một kết nối cache;
- đọc `config.toml` vài lần;
- đọc tệp nguồn để lấy snippet (tối đa 50 tệp × 3 đoạn).

Ở quy mô nhỏ thì không đáng kể. Khi ma trận vector cần dựng lại (có thay đổi), truy vấn đầu tiên sau thay đổi phải chịu chi phí dựng lại, dưới khoá `_lock`, chặn các truy vấn vector khác.

## L8. Truy vấn đồ thị (`related`)

**Theo symbol** (`related(repo, symbol="Class.method")`):
1. Tìm định nghĩa trùng tên ngắn **trong repo đã cho**; khớp `qual` bằng hoặc kết thúc bằng `.name`.
2. Callers / inherited_by: mọi cạnh trỏ tới tên đó **ở mọi repo**; giữ cạnh nếu định nghĩa đang xét thuộc nhóm ứng viên tốt nhất (khớp receiver > cùng tệp > cùng repo).
3. imported_by: cạnh import có FQN khớp đường dẫn tệp định nghĩa (chỉ cho lớp).
4. Callees: cạnh gọi xuất phát từ symbol, phân giải theo cùng quy tắc.
5. Mỗi danh sách tối đa 50; tên không có → `found: false` (không báo lỗi).

**Theo route** (`related(repo, route="POST /x/{id}")`):
1. Tách phương thức nếu có, chuẩn hoá đường dẫn.
2. Handlers: route server trong `repo` có cùng đường dẫn chuẩn hoá (và cùng phương thức, nếu có).
3. Clients: route client ở **mọi repo**, phương thức trùng hoặc `null`.

[CT T5, T6] chạy đúng trên ví dụ mẫu, kể cả trường hợp hằng số ở tệp khác.

**[NĐ] Giới hạn:**
- Repo không đăng ký là lỗi, nhưng symbol hoặc route không tồn tại chỉ trả `found: false`. Claude cần đọc trường này.
- Client có `method = null` được trả cho **mọi** phương thức → có thể nhiễu.
- Quan hệ dựa trên tên: lớp trùng tên ở nhiều repo có thể cho cạnh sai.

## L9. Trạng thái (`index_status`, CLI `status`)

- `index_status`: với mỗi repo trả files, chunks, embedded, last_scan, error; toàn cục trả `indexing`, `semantic` và `hint` khi thiếu mô hình.
- **`unparsed_files` luôn rỗng (M3).**
- CLI `status`: in số tệp và lần quét cuối, đọc trực tiếp DB, không cần daemon. **Không** hiển thị lỗi repo, vì `STATE` chỉ có trong daemon [XN `cli.py:66-72`].

## L10. Nâng cấp phiên bản (schema)

`store.connect()` → `ensure_schema`. Nếu `meta.schema_version` khác `SCHEMA_VERSION`, trong một giao dịch `BEGIN IMMEDIATE`: **xoá mọi bảng → tạo lại → ghi version**. Indexer dựng lại ở lượt đầu; vector lấy từ `embed-cache.db` (khoá theo nội dung) nên không phải tính lại [XN][CT T12].

**[NĐ]** Đây là lựa chọn đơn giản và an toàn, vì chỉ mục là dữ liệu dẫn xuất. Đổi lại, sau mỗi lần nâng cấp có một khoảng thời gian chỉ mục trống: `search` trả ít hoặc không có kết quả, kèm `indexing = true`.

## L11. Tổng hợp tình huống ngoại lệ

| # | Tình huống | Xử lý hiện tại | Đủ chưa? [NĐ] |
|---|---|---|---|
| E1 | Cổng bận | Thoát kèm hướng dẫn | Đủ |
| E2 | Thiếu mô hình | Tìm theo từ khoá, `hint` chạy download-models | Đủ |
| E3 | Mô hình tải dở hoặc hỏng | Chỉ kiểm tra tệp tồn tại; lỗi khi nạp → log, bỏ nhánh vector mỗi truy vấn | Chưa đủ: không có checksum |
| E4 | Repo bị xoá hoặc không còn là git | Báo lỗi, giữ dữ liệu cũ | Đủ |
| E5 | Daemon bị kill -9 | WAL + giao dịch theo tệp; flock tự nhả | Đủ (nhà thầu báo đã thử ở gate phase 3; chưa tự kiểm) |
| E6 | Hai daemon cùng chạy | Cổng thứ hai bận → thoát; nếu khác cổng (khác `config.toml`) nhưng cùng HOME thì khoá tệp bảo vệ việc ghi index, **nhưng hai luồng embedding vẫn chạy song song** | [NĐ] trường hợp hiếm |
| E7 | Đang reindex thì có truy vấn | Kết quả thiếu, không báo | **Chưa đủ** (K8) |
| E8 | Tệp sửa trong lúc đọc | Quét lại lượt sau | Đủ |
| E9 | Đĩa đầy | Không có xử lý riêng; ngoại lệ SQLite → log, thử lại | [CĐTT] chưa kiểm |
| E10 | `config.toml` lỗi cú pháp | `tomllib` ném lỗi ở mọi nơi gọi `config.load()`; trong daemon, mọi công cụ trả "internal error", indexer lỗi mỗi 5 s | [NĐ] thông báo chưa thân thiện |
| E11 | Repo rất lớn (hàng chục nghìn tệp) | Lượt quét đầu đọc và hash mọi tệp; không giới hạn | [CĐTT] chưa đo |

## Danh mục tiến độ

| Nội dung | Trạng thái |
|---|---|
| 11 luồng, có sơ đồ và nhánh điều kiện | Xong |
| Chạy thử 14 kịch bản trên repo mẫu | Xong (không có mô hình, không qua HTTP) |
| Luồng vector / embedding chạy thật | Chưa: cần mô hình ~600 MB và thời gian chạy |
| Gọi qua daemon HTTP thật + Claude Code | Chưa: đề xuất đưa vào kiểm thử nghiệm thu (tài liệu 10) |
| Kill -9, đĩa đầy, kho lớn | Chưa: đề xuất kiểm thử bổ sung |
