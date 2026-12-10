# Tài liệu 3 — Phân tích cấu trúc mã nguồn

Dự án: **context-engine** · Commit `7039b49` · Giai đoạn phân tích: 2
Quy ước: **[XN]** Đã xác nhận · **[NĐ]** Nhận định · **[GĐ]** Giả định · **[CĐTT]** Chưa đủ thông tin.

---

## 1. Ngôn ngữ, framework, thư viện [XN]

| Hạng mục | Giá trị | Dùng ở đâu |
|---|---|---|
| Ngôn ngữ | Python ≥ 3.14 (`pyproject.toml`, `.python-version`) | toàn bộ |
| Framework web | Không dùng framework riêng. Thư viện `mcp` 2.x tạo ứng dụng ASGI (Starlette), chạy bằng `uvicorn` | `server/daemon.py`, `server/mcp_app.py` |
| CSDL | `sqlite3` (thư viện chuẩn), FTS5 | chỉ trong `store/` |
| Phân tích cú pháp | `tree-sitter`, `tree-sitter-language-pack` (grammar + truy vấn tags) | `ingest/chunk/code.py`, `ingest/graph.py` |
| YAML | `pyyaml` (`CSafeLoader`, nạp an toàn) | `ingest/chunk/openapi.py` |
| Học máy | `onnxruntime`, `tokenizers`, `numpy` | `embedding.py`, `retrieve/semantic.py` |
| Tải mô hình | `huggingface-hub` | `embedding.download` |
| Kiểm tra kiểu dữ liệu đầu vào | `pydantic` (đi kèm `mcp`) | `server/tools/*.py` |
| Kiểm thử | `pytest` | `tests/` |

## 2. Cây thư mục và số dòng [XN]

```
src/context_engine/                 dòng  vai trò
├── __init__.py                        8  main() → cli.main (điểm vào console script)
├── cli.py                            74  dòng lệnh
├── config.py                        148  cấu hình + toàn bộ hằng số
├── text.py                           45  fold / parts / idents / drop_vi / route_norm
├── embedding.py                     139  Embedder, Reranker (ONNX), download, key, to_int8
├── sources/   __init__ git files paths      đọc tệp, stat, git, khoá, glob
├── store/     connection schema repos files chunks vectors graph   (toàn bộ SQL)
├── ingest/
│   ├── select.py                     27  chính sách chọn tệp
│   ├── sync.py                      146  đồng bộ tăng dần, STATE, poll_forever
│   ├── embed.py                      83  luồng embedding nền
│   ├── graph.py                      76  symbol + cạnh (tags query, import)
│   ├── routes.py                    188  route JAX-RS / OpenAPI / client, hằng số
│   ├── resolve.py                    83  tính đường dẫn route từ hằng số
│   └── chunk/  base code openapi fallback
├── retrieve/
│   ├── lexical.py 23 · symbol.py 23 · semantic.py 88      ba "bộ tìm"
│   ├── fusion.py 46 · rerank.py · assemble.py 25 · localise.py      hợp nhất, cắt, trích đoạn
│   └── related.py                    67  truy vấn đồ thị
└── server/
    ├── daemon.py 38 · mcp_app.py 20
    └── tools/  search.py 44 · related.py 28 · index_status.py 25
```

**[NĐ]** Mã rất gọn: khoảng 2.600 dòng, tệp lớn nhất 188 dòng. Mỗi tệp có docstring đầu tệp giải thích vai trò và tham chiếu mục thiết kế (D5, D7...). Đây là mức tài liệu hoá trong mã tốt. Đổi lại, mật độ logic mỗi dòng cao (nhiều biểu thức lồng nhau, xem mục 6), nên người tiếp nhận cần thời gian làm quen.

## 3. Phân loại mã [XN]

| Loại | Vị trí | Phát hành cùng sản phẩm? |
|---|---|---|
| Mã thực thi | `src/context_engine/` | Có |
| Cấu hình mặc định | `src/context_engine/config.py` (hằng số); `~/.context-engine/config.toml` (người dùng) | Có / tạo khi chạy |
| Mã dùng chung | `text.py`, `embedding.py`, `sources/`, `store/` | Có |
| Mã kiểm thử | `tests/` (23 tệp, 47 test) | Không |
| Công cụ đánh giá | `eval/*.py`, `eval/*.jsonl`, `eval/results/` | Không |
| Đặc tả, thiết kế | `openspec/` | Không |

Quy ước "`src/` không chứa test hay self-check" được tuân thủ: grep `selfcheck|__main__` trong `src` cho 0 kết quả.

## 4. Điểm khởi chạy [XN]

| Điểm vào | Khai báo | Đi tới |
|---|---|---|
| Lệnh `context-engine` | `pyproject.toml` `[project.scripts] context-engine = "context_engine:main"` | `__init__.main` → `cli.main` |
| `context-engine serve` | `cli.py:26-28` | `server.serve` → kiểm tra cổng → logging → `uvicorn.run(build_app())` |
| Khởi động ứng dụng HTTP | `daemon.build_app` (lifespan) | `start_indexer()`: 2 luồng nền `indexer` (`ingest.poll_forever`) và `embedder` (`ingest.embed_forever`) |
| Đăng ký công cụ MCP | `server/__init__.py:6` import `tools` | decorator `@mcp.tool()` trong 3 tệp `tools/*.py` |
| Gọi công cụ | thư viện `mcp` chạy hàm đồng bộ qua `anyio.to_thread.run_sync` | `search` / `related` / `index_status` |

## 5. Sơ đồ phụ thuộc giữa module

```mermaid
flowchart LR
  subgraph server
    tools_search[tools/search] & tools_related[tools/related] & tools_status[tools/index_status]
    daemon
  end
  tools_search --> fusion & assemble & semantic
  tools_search -. STATE .-> sync
  tools_status -. STATE .-> sync
  tools_status --> semantic
  tools_related --> related
  daemon --> sync & embed
  subgraph retrieve
    fusion --> lexical & symbol & semantic & rerank & assemble & localise
    related
  end
  subgraph ingest
    sync --> select & chunk & graph & resolve
    embed --> chunk
    embed -. chunk_hash, embed_text .-> sync
    graph --> routes & chunk
  end
  retrieve & ingest --> store & sources & text & embedding
  store & sources & text & embedding --> config
```

Kiểm tra phụ thuộc [XN, chạy grep ngày 09/12/2026]:

| Quy tắc (CLAUDE.md) | Kết quả |
|---|---|
| SQL chỉ trong `store/` | Đạt (0 vi phạm) |
| `uvicorn` / `threading.Thread` chỉ trong `server/` | Đạt |
| Hằng số chỉ trong `config.py` (trừ `schema.py`, `sync.py`) | Đạt |
| `ingest` ↔ `retrieve` không import lẫn nhau | Đạt (kiểm tay, chưa có lệnh kiểm tự động) |
| I/O tệp chỉ trong `sources/` (trừ `config.py`) | Đạt về mặt chữ. Ghi chú: `config.py` có `CONFIG.exists()`/`read_text()` — ngoại lệ được phép |

## 6. Mã đáng ngờ, thiếu xử lý hoặc có nguy cơ gây lỗi

Mức độ: **C** cao · **TB** trung bình · **T** thấp. Các mục [XN*] đã được tái hiện bằng lệnh chạy thật.

| # | Vị trí | Vấn đề | Bằng chứng | Mức | Tác động |
|---|---|---|---|---|---|
| M1 | `store/chunks.py:25`, `store/graph.py:39` vs `retrieve/semantic.py:84` | **Bộ lọc `path_glob` không nhất quán giữa các nhánh tìm kiếm.** BM25 và symbol dùng `GLOB` của SQLite (`*` vượt qua `/`, khớp toàn đường dẫn, phân biệt hoa thường). Vector dùng `sources.matches` (`*` không vượt `/`, mẫu không có `/` thì khớp tên tệp ở mọi cấp) | [XN*] `B.java` khớp `src/B.java`: SQLite **0**, glob_re **1**. `src/*.java` khớp `src/a/B.java`: SQLite **1**, glob_re **0** | TB | Khi lọc theo đường dẫn, kết quả chỉ đến từ một phần bộ tìm; xếp hạng sai mà người dùng không biết. Đặc tả `path_glob` không có test |
| M2 | `store/graph.py:29-30` | **Ký tự `_` trong truy vấn LIKE tiền tố không được thoát.** Chú thích ghi "terms are [a-z0-9_] only, so no LIKE escaping", nhưng `_` chính là ký tự đại diện của LIKE | [XN*] `'refundxsvc' LIKE 'refund_svc%'` = 1 | T | Khớp thừa symbol khi từ khoá có `_`; ảnh hưởng nhỏ đến xếp hạng |
| M3 | `server/tools/index_status.py:24` | **`unparsed_files` luôn là danh sách rỗng (gán cứng).** Đặc tả `specs/mcp-server/spec.md:36` yêu cầu liệt kê tệp không phân tích được (đường dẫn + lý do, tối đa 100) | [XN] mã + spec | TB | Yêu cầu trong đặc tả chưa thực hiện, nhưng trả về giống như đã có → dễ bị nghiệm thu nhầm |
| M4 | `config.py:38-39` | `POLL_CPU_LIMIT` và cơ chế lùi chu kỳ quét về 15 s **không được dùng ở đâu** | [XN] grep chỉ ra dòng khai báo. *Cập nhật ở giai đoạn 6:* `phase3-gate.md` cho thấy đây là ngưỡng của một lần đo (43 ms < 200 ms), không phải cơ chế chạy | T | Hằng số gây hiểu nhầm; với corpus lớn cần đo lại |
| M5 | `store/schema.py:7` | Bảng `repos` được tạo nhưng không bao giờ được ghi hay đọc | [XN] grep | T | Mã thừa, gây hiểu nhầm |
| M6 | `ingest/resolve.py:65-83` gọi từ `sync.py:98` | **Mỗi lượt quét có thay đổi** (dù chỉ 1 tệp ở 1 repo) đều nạp **toàn bộ** hằng số và tính lại **toàn bộ** route của mọi repo | [XN] mã | TB (quy mô lớn) | Chi phí tăng theo kích thước toàn kho mã, không theo kích thước thay đổi; chưa đo ở quy mô lớn |
| M7 | `ingest/embed.py:21-36` | Mỗi lượt embedding đọc **toàn bộ** bảng chunks và toàn bộ khoá cache vào RAM, rồi **đọc lại tệp và cắt đoạn lại** để lấy văn bản (dù FTS5 đã lưu văn bản từ schema 7) | [XN] mã | TB (quy mô lớn) | Tốn I/O và CPU gấp đôi; với 100k+ đoạn, mỗi lần có thay đổi sẽ tốn đáng kể [GĐ] |
| M8 | `ingest/sync.py:22` và `ingest/graph.py:70` | Tệp Java được phân tích cú pháp **hai lần** (lần cắt đoạn và lần trích đồ thị), lần thứ ba khi embedding | [XN] mã | T | Lãng phí CPU khi lập chỉ mục |
| M9 | `retrieve/localise.py:8` | Đoạn trích (snippet) đọc tệp **hiện tại** trên đĩa, trong khi dòng bắt đầu/kết thúc lấy từ chỉ mục. Nếu tệp vừa sửa mà chưa quét lại (≤ 5 s), snippet có thể lệch dòng | [XN] mã | T | Kết quả hiển thị lệch tạm thời |
| M10 | `ingest/chunk/code.py:16`, README | README nói "chỉ `download-models` dùng mạng", nhưng chú thích mã nói `tree-sitter-language-pack` **tự tải grammar thiếu khi dùng lần đầu**. Nếu chưa chạy `download-models` thì daemon có thể truy cập mạng | [XN] chú thích mã; [CĐTT] chưa thử ngắt mạng | T–TB | Mâu thuẫn với cam kết "không dùng mạng khi chạy"; xem tài liệu 7 |
| M11 | `ingest/sync.py:62-92` | `reindex` xoá rồi ghi lại từng tệp, mỗi tệp commit riêng; daemon đọc được index dở dang | [XN] mã | T | Đã nêu ở tài liệu 2, K8 |
| M12 | `ingest/graph.py:29` | `_tag_rows` gán cứng grammar `"java"`, bỏ qua bảng `TS_LANGS` | [XN] mã | T | Thêm ngôn ngữ mới vào `TS_LANGS` sẽ chạy truy vấn Java trên cây của ngôn ngữ khác; phải sửa mã |
| M13 | `ingest/chunk/openapi.py:38-39` | Nạp YAML an toàn (không thực thi mã), nhưng YAML có alias lồng nhau ("billion laughs") có thể làm `_refs` duyệt rất lâu | [NĐ] | T | Chỉ xảy ra với tệp độc hại trong repo của chính người dùng |
| M14 | `server/daemon.py:30-34` | Kiểm tra cổng rồi đóng socket trước khi uvicorn mở lại (khe TOCTOU) | [XN] mã | T | Đã nêu ở tài liệu 2 |

**Mã trùng lặp [XN]:**
- Đoạn ghép điều kiện lọc `repo / lang / kind / path_glob` lặp gần nguyên văn ở `store/chunks.py:19-26` và `store/graph.py:34-40`.
- Khởi tạo phiên ONNX lặp giữa `Embedder` và `Reranker`.

Mức độ trùng nhỏ. Rủi ro chính là sửa một chỗ mà quên chỗ kia; lỗi M1 là ví dụ cùng loại.

**Xử lý ngoại lệ [XN]:** có 7 khối `except Exception`, khối nào cũng có log và có lý do ghi rõ (lỗi đồ thị không làm mất đoạn mã, lỗi mô hình không làm sập tìm kiếm từ khoá...). Không có `except:` trống hay nuốt lỗi im lặng. **[NĐ] Đạt yêu cầu.**

## 7. Mức độ kiểm thử theo module [XN]

| Module | Số test | Ghi chú |
|---|---|---|
| `text` | 5 | |
| `config`, `cli` | 2 + 3 | |
| `sources` (glob, lock) | 1 + 1 | Không có test cho `git.list_files`, `read_text` |
| `ingest/select`, `chunk`, `sync`, `embed`, `graph` | 1 + 4 + 6 + 3 + 2 | `resolve` được kiểm gián tiếp qua `test_related` |
| `retrieve` (lexical, semantic, fusion, related, rerank, assemble) | 3 + 1 + 3 + 6 + 2 + 2 | **Không có test** cho `symbol.py`, `localise.py`, `path_glob` |
| `server` | 2 (ngân sách 16.000 ký tự; đăng ký đủ công cụ) | **Không có test** cho kiểm tra đầu vào của `search` / `related`, `index_status` |
| `store/schema` (dựng lại khi đổi version) | — | Chưa thấy test riêng [CĐTT — kiểm ở giai đoạn 6] |

Đánh giá chi tiết chất lượng kiểm thử: tài liệu 8.

## 8. Danh mục tiến độ

| Nội dung | Trạng thái |
|---|---|
| Đọc toàn bộ 45 tệp `src/` | Xong |
| Phụ thuộc, điểm vào, phân loại mã | Xong |
| Mã đáng ngờ (M1–M14) | Xong; M1, M2 tái hiện bằng lệnh |
| Đọc nội dung từng test | → Giai đoạn 6 |
