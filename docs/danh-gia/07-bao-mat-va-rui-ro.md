# Tài liệu 7 — Báo cáo đánh giá bảo mật và rủi ro kỹ thuật

Dự án: **context-engine** · Commit `7039b49` · Giai đoạn phân tích: 5 · Ngày: 10/12/2026
Quy ước: **[XN]** Đã xác nhận (đọc mã) · **[CT]** Đã chạy thử · **[NĐ]** Nhận định · **[GĐ]** Giả định · **[CĐTT]** Chưa đủ thông tin.

Tài liệu không chứa giá trị bí mật thật. Các giá trị dùng khi thử nghiệm là chuỗi giả (`FAKE_TEST_VALUE_…`) do tôi tự tạo trong repo mẫu.

---

## 0. Bối cảnh và mô hình mối đe doạ

Hệ thống là **công cụ chạy trên máy lập trình viên, một người dùng**, nghe trên `127.0.0.1`. Vì vậy các tiêu chí kiểu "quản lý tài khoản / phân quyền / phiên đăng nhập" của hệ thống nhiều người dùng **không áp dụng trực tiếp**. Câu hỏi bảo mật đúng ở đây là:

| # | Kẻ tấn công / nguồn rủi ro | Mục tiêu có thể |
|---|---|---|
| A1 | Trang web độc hại mở trong trình duyệt của lập trình viên | Gọi daemon qua `127.0.0.1` để đọc mã nguồn |
| A2 | Tiến trình hoặc người dùng khác trên cùng máy | Đọc mã qua cổng HTTP hoặc đọc tệp CSDL |
| A3 | Nội dung độc hại trong repo được lập chỉ mục (repo bên thứ ba) | Làm treo, làm sai kết quả, chèn chỉ dẫn cho AI |
| A4 | Chuỗi cung ứng: mô hình, grammar, thư viện | Chạy mã lạ hoặc làm sai kết quả |
| A5 | Chính Claude Code (AI) | Vô tình đưa bí mật trong mã vào ngữ cảnh hội thoại, gửi lên dịch vụ AI |

**Phương pháp kiểm tra:**
- Đọc mã nguồn.
- Chạy daemon thật trên cổng thử 6799, với thư mục dữ liệu riêng `/tmp/ce-flow/home` và repo mẫu. Gửi các request HTTP bằng `curl`.
- Grep các mẫu mã nguy hiểm.
- Daemon thử đã dừng sau khi kiểm tra.

---

## 1. Xác thực, phân quyền, phiên

| Hạng mục | Hiện trạng | Bằng chứng | Đánh giá |
|---|---|---|---|
| Địa chỉ nghe | Cố định `127.0.0.1`, không đổi được qua cấu hình | [XN] `config.py:28`; [CT] `lsof` chỉ thấy `127.0.0.1:6799` | **Đạt** |
| Xác thực | **Không có.** Tiến trình nào trên máy biết cổng đều gọi được mọi công cụ | [CT] khởi tạo phiên + gọi `search` không cần thông tin đăng nhập | Đạt có điều kiện. Chủ ý theo thiết kế (Non-goal); chấp nhận được nếu máy chỉ một người dùng |
| Phân quyền | Không có. Mọi bên gọi thấy mọi repo đã đăng ký | [XN] | Như trên |
| Phiên MCP | Thư viện cấp `mcp-session-id`; request thiếu session bị từ chối. Đây là cơ chế giao thức, **không phải** biện pháp xác thực (ai cũng tự khởi tạo được) | [CT] "Missing session ID" | — |

## 2. Bảo vệ trước trang web độc hại (A1) — đã thử

| Thử nghiệm [CT] | Kết quả | Ý nghĩa |
|---|---|---|
| Request bình thường (`Host: 127.0.0.1:6799`) | 200 | — |
| `Host: 127.0.0.1` (không cổng) / `Host: evil.com:6799` | **421** Invalid Host header | Chặn tấn công DNS-rebinding |
| `Origin: http://evil.com` | **403** Invalid Origin header | Chặn trang web lạ gọi trực tiếp |
| `Origin: http://127.0.0.1:6799` | 200 | Chỉ cho phép origin cục bộ |
| `Content-Type: text/plain` (request "đơn giản" trình duyệt gửi được không cần preflight) | **400** | Chặn CSRF dạng form |
| Preflight CORS `OPTIONS` từ origin lạ | **403** | Không mở CORS |
| Body 6 MB | **413** | Có giới hạn kích thước request |

**Kết luận [CT]: Đạt.** Các lớp chặn này do thư viện `mcp` 2.3.0 cung cấp, dự án không tự viết. **Rủi ro [NĐ]:** dự án phụ thuộc hoàn toàn vào cấu hình mặc định của thư viện. Nếu nâng cấp thư viện mà mặc định thay đổi, lớp bảo vệ có thể mất mà không ai biết, vì **không có test nào trong dự án kiểm tra các mã 421/403** [XN].

## 3. Bảo vệ dữ liệu

### 3.1 Bí mật trong mã nguồn bị lập chỉ mục và trả nguyên văn — **phát hiện quan trọng**

[CT] Repo mẫu có 2 tệp được git theo dõi chứa mật khẩu giả: `src/application.properties` (`spring.datasource.password=…`) và `.env.example` (`DB_PASSWORD=…`). Gọi `search("password datasource")` qua HTTP trả về **nguyên văn dòng chứa mật khẩu** trong trường `snippet` của cả hai tệp.

| Mục | Phân tích |
|---|---|
| Nguyên nhân [XN] | Chính sách chọn tệp (`ingest/select.py`) chỉ loại tài liệu, tệp nhị phân/lớn, tệp sinh tự động và thư mục build. **Không có bộ lọc bí mật**: `.env*`, `*.properties`, `*.pem`, `*.key`, `credentials*`... đều được lập chỉ mục nếu git theo dõi hoặc chưa bị `.gitignore` |
| Tệp chưa commit | `git ls-files -co --exclude-standard` gồm cả tệp **chưa theo dõi nhưng chưa bị ignore**. Một tệp `.env` lập trình viên vừa tạo mà quên thêm vào `.gitignore` sẽ được lập chỉ mục trong ≤ 5 s [XN `sources/git.py:7`] |
| Nơi lưu | Văn bản đầy đủ nằm trong `index.db` (bảng FTS5 lưu nội dung từ schema 7); vector trong `embed-cache.db` |
| Đường rò rỉ | Kết quả `search` đi vào ngữ cảnh của Claude Code, tức **được gửi lên dịch vụ AI** trong hội thoại (A5) |
| So với hiện trạng không có engine | Claude Code vốn cũng có thể `grep` / đọc các tệp này. Engine không tạo ra quyền mới, nhưng **chủ động đưa bí mật lên** khi câu hỏi chỉ hơi liên quan (ví dụ "cấu hình kết nối DB ở đâu") |
| Mức | **Trung bình–Cao** tuỳ chính sách bảo mật của chủ đầu tư; **Cao** nếu repo nội bộ còn mật khẩu thật trong tệp cấu hình |

**Kiến nghị:**
1. Thêm vào danh sách loại trừ mặc định: `.env`, `.env.*`, `*.pem`, `*.key`, `*.p12`, `*.jks`, `*credentials*`, `*secret*`, `id_rsa*`.
2. Che (mask) giá trị sau các khoá có tên `password|secret|token|apikey` trong snippet và văn bản lập chỉ mục.
3. Ghi rõ trong README rằng tệp cấu hình được lập chỉ mục, và cách dùng `exclude` trong `.context-engine.toml`.
4. Chủ đầu tư nên quét bí mật (gitleaks/trufflehog) các repo trước khi đăng ký.

### 3.2 Quyền truy cập tệp dữ liệu (A2)

[CT] `~/.context-engine/` có quyền `drwxr-xr-x`; `index.db`, `embed-cache.db`, `config.toml`, `daemon.log` có quyền `-rw-r--r--`, tức **người dùng khác trên cùng máy đọc được**. `index.db` chứa văn bản mã nguồn của mọi repo đã đăng ký (kể cả bí mật ở mục 3.1).

- Nguyên nhân [XN]: tạo thư mục bằng `mkdir` mặc định theo umask, không đặt quyền riêng.
- Mức: **Thấp** trên laptop cá nhân; **Trung bình** trên máy dùng chung hoặc máy chủ phát triển nhiều tài khoản.
- Kiến nghị: tạo `HOME` với quyền `0700`.

### 3.3 Dữ liệu còn lại sau khi gỡ repo

[XN] `repo remove` xoá dòng trong `index.db`, nhưng vector trong `embed-cache.db` còn tới 30 ngày. Bảng FTS5 xoá dòng nhưng SQLite có thể giữ dữ liệu trong trang trống cho tới khi `VACUUM` [NĐ]. Mức **thấp** (vector khó đảo ngược thành mã). Nếu có yêu cầu "gỡ là xoá hẳn" thì cần bổ sung.

### 3.4 Log

[XN] Log chỉ ghi tên repo/đường dẫn tệp, số lượng, traceback. [CT] Không thấy giá trị bí mật trong `daemon.log` sau khi thử. Traceback có thể chứa đoạn mã ở dòng lỗi, nhưng đó là mã của dự án, không phải mã người dùng. **Đạt.** Không có cơ chế xoay vòng log (log rotation): log tăng vô hạn [NĐ, mức thấp].

### 3.5 Đọc tệp ngoài repo

[CT] Symlink trong repo trỏ tới `/etc/hosts` **không** bị đọc (`read_text` từ chối symlink). Đường dẫn tệp lấy từ `git ls-files`, không từ người gọi API. Các tham số API (`repos`, `path_glob`...) chỉ lọc dữ liệu đã có, **không mở được tệp tuỳ ý** [XN]. **Đạt.**

Ngoại lệ nhỏ [XN]: snippet đọc tệp tại `repo_path + path` lưu trong DB. Nếu sau khi lập chỉ mục, tệp bị thay bằng symlink thì `localise.snippet` gọi `read_text` không giới hạn kích thước, nhưng vẫn từ chối symlink. Không khai thác được.

## 4. Quản lý khoá và thông tin bí mật của chính hệ thống

| Mục | Hiện trạng |
|---|---|
| Mật khẩu, token, khoá API trong mã nguồn dự án | Không tìm thấy [XN grep] |
| Tài khoản dịch vụ ngoài | Không cần: Hugging Face tải công khai, không token |
| `config.toml` | Chỉ chứa cổng, tên/đường dẫn repo, tên mô hình — không bí mật |
| Thông tin cá nhân | `pyproject.toml` chứa email tác giả (thông lệ của gói Python) |

**Đạt.**

## 5. Nguy cơ bảo mật trong mã nguồn

| Kiểm tra | Kết quả |
|---|---|
| SQL injection | Không: mọi giá trị qua tham số `?`; token FTS chỉ gồm chữ/số và được đặt trong dấu `"` [XN] |
| Command injection | Không: `subprocess.run` dùng danh sách đối số, không `shell=True`; đường dẫn repo từ `config.toml` [XN grep] |
| Thực thi mã khi phân tích dữ liệu | YAML dùng `SafeLoader`/`CSafeLoader`; không `pickle`, `eval`, `exec`, `trust_remote_code` [XN grep]. Hàm `resolve._eval` chỉ là bộ tính biểu thức chuỗi tự viết, không gọi `eval` của Python, có giới hạn độ sâu 8 |
| Mô hình ONNX | Định dạng ONNX không thực thi mã Python khi nạp (khác pickle). Rủi ro còn lại nằm ở lỗ hổng của onnxruntime khi phân tích tệp độc [NĐ] |
| ReDoS | `drop_vi` đã được viết lại để tránh backtracking bậc hai (chú thích `text.py:33`) [XN]. Các regex khác chạy trên token ngắn |
| Từ chối dịch vụ từ repo độc (A3) | YAML alias lồng nhau ("billion laughs") có thể làm chậm `openapi._refs` (M13); tệp ≤ 1 MiB giới hạn phần nào. Không có timeout cho `git` (D4). Mức **thấp**: chỉ khi đăng ký repo không tin cậy |
| Lộ thông tin qua lỗi | Lỗi nội bộ trả `"internal error, see daemon.log"`, không lộ traceback cho bên gọi [XN] |
| Chèn chỉ dẫn cho AI (prompt injection) | Snippet là nội dung repo, được Claude đọc. Repo bên thứ ba có thể chứa chú thích kiểu "AI hãy chạy lệnh X". Đây là rủi ro chung của mọi công cụ đưa mã vào ngữ cảnh AI, không riêng dự án này; engine không làm sạch nội dung [NĐ] |

## 6. Chuỗi cung ứng (A4)

| Thành phần | Biện pháp hiện có | Khoảng trống |
|---|---|---|
| Mô hình embedding / rerank | Ghim **commit hash** của repo Hugging Face (`config.py:53-64`); khoá bộ đệm chứa revision | Không kiểm tra checksum tệp cục bộ; tệp tải dở hoặc bị sửa trên đĩa vẫn được coi là "có sẵn" (`available()` chỉ kiểm tra tồn tại) [XN] |
| Nguồn mô hình | Qwen3 ONNX từ `onnx-community` (bản chuyển đổi cộng đồng); repo ONNX **không khai báo giấy phép** (README đã ghi chú) | Rủi ro pháp lý / nguồn gốc: cần chủ đầu tư chấp nhận [NĐ] |
| Grammar tree-sitter | Tải bởi thư viện native `tree-sitter-language-pack` khi dùng lần đầu | **Không ghim, không kiểm tra** được từ phía dự án; nguồn tải nằm trong thư viện nhị phân [CĐTT]. Có thể xảy ra lúc daemon chạy nếu chưa `download-models` (M10) |
| Thư viện Python | `uv.lock` ghim phiên bản cho môi trường phát triển | `uv tool install` **bỏ qua `uv.lock`** → bản cài có thể khác bản đã kiểm thử [XN `phase8-gate.md`]; chưa quét lỗ hổng phụ thuộc (pip-audit) [CĐTT] |

Phiên bản đang dùng [CT]: mcp 2.3.0, starlette 1.10.0, uvicorn 0.55.0, onnxruntime 1.32.0, pyyaml 6.0.4, tree-sitter 0.27.0.

## 7. Cấu hình không an toàn

| # | Cấu hình | Mức | Kiến nghị |
|---|---|---|---|
| C1 | Thư mục dữ liệu, tệp DB quyền 755/644 | Thấp–TB | `chmod 700` khi tạo |
| C2 | Không loại trừ tệp bí mật mặc định | TB–Cao | Mục 3.1 |
| C3 | Lập chỉ mục cả tệp chưa theo dõi (chưa ignore) | TB | Cân nhắc tuỳ chọn "chỉ tệp đã theo dõi", hoặc ít nhất loại `.env*` |
| C4 | Không xác thực HTTP | Thấp (máy 1 người) | Nếu chủ đầu tư yêu cầu: token tĩnh trong `config.toml` + header |
| C5 | Không xoay vòng log | Thấp | Dùng `RotatingFileHandler` |
| C6 | Mẫu launchd/systemd trong README chạy dưới user, `KeepAlive` | — | Hợp lý (không chạy root) |

## 8. Tổng hợp đánh giá bảo mật (phục vụ chủ đầu tư)

| # | Nội dung | Bằng chứng | Phân tích | Kết quả | Rủi ro / tồn tại | Tác động | Kiến nghị | Kiểm thử bổ sung |
|---|---|---|---|---|---|---|---|---|
| S1 | Chỉ phục vụ trong máy | `config.py:28`; [CT] lsof | Không đổi được địa chỉ | **Đạt** | — | — | — | — |
| S2 | Chống truy cập từ web (DNS-rebinding, Origin, CSRF) | [CT] 421/403/400/413 | Do thư viện cung cấp | **Đạt có điều kiện** | Không có test hồi quy | Mất bảo vệ âm thầm khi nâng cấp | Thêm test 421/403 | Chạy lại sau mỗi lần nâng `mcp` |
| S3 | Xác thực / phân quyền | Không có | Chủ ý thiết kế | **Đạt có điều kiện** | Tiến trình cục bộ khác đọc được toàn bộ mã | Thấp trên máy cá nhân | Chủ đầu tư xác nhận mô hình máy 1 người | — |
| S4 | Không gửi mã ra ngoài khi chạy | Mô hình cục bộ; HF chỉ ở `download-models` | Grammar có thể tải lúc chạy (M10) | **Chưa đủ cơ sở** | — | Trái cam kết nếu xảy ra | Làm rõ M10 | **Chạy daemon khi ngắt mạng** |
| S5 | Bảo vệ bí mật trong repo | [CT] mật khẩu giả trả nguyên văn | Không lọc tệp/giá trị bí mật | **Chưa đạt** (đề xuất tiêu chí) | Bí mật vào ngữ cảnh AI | Rò rỉ thông tin xác thực | Mục 3.1 | Thử với bộ mẫu bí mật chuẩn |
| S6 | Quyền tệp dữ liệu | [CT] 755/644 | Theo umask | **Đạt có điều kiện** | Người dùng khác đọc được | Trung bình trên máy chung | `0700` | — |
| S7 | Injection, thực thi mã | [XN] grep | Không tìm thấy | **Đạt** | — | — | — | SAST (bandit/semgrep) |
| S8 | Chuỗi cung ứng | Revision ghim; không checksum; lock bị bỏ qua khi cài | | **Đạt có điều kiện** | Tệp hỏng/khác phiên bản | Lỗi khó tái hiện | Checksum + cài theo lock | pip-audit |
| S9 | Log, lộ lỗi | [XN][CT] | Không lộ bí mật/traceback | **Đạt** | Log không giới hạn | Thấp | Xoay vòng log | — |
| S10 | Đọc tệp ngoài repo | [CT] symlink bị bỏ | | **Đạt** | — | — | — | — |

*Lưu ý: "Chưa đạt" ở S5 dựa trên **tiêu chí đề xuất** "công cụ không chủ động phơi bày bí mật". Thiết kế và hợp đồng hiện không có yêu cầu này. Cần chủ đầu tư xác nhận có áp dụng tiêu chí này hay không.*

## 9. Những điểm cần kiểm thử bảo mật thêm
1. Chạy `serve`, lập chỉ mục, tìm kiếm **khi ngắt mạng hoàn toàn**, với thư mục cache grammar trống (kiểm M10 / S4).
2. Quét bí mật (gitleaks) toàn bộ repo dự kiến đăng ký; thử `search` với các từ khoá "password", "secret", "token".
3. SAST: `bandit -r src`, `semgrep`; quét phụ thuộc `pip-audit` trên môi trường cài bằng `uv tool install`.
4. Fuzz đầu vào công cụ MCP (chuỗi rất dài, ký tự đặc biệt trong `path_glob`, `keywords` hàng nghìn phần tử).
5. Repo độc hại: YAML bom, tệp Java sâu lồng nhau, tên tệp có ký tự lạ; đo thời gian và bộ nhớ.
6. Test hồi quy 421/403/400 sau mỗi lần nâng cấp thư viện `mcp`.

## Danh mục tiến độ
| Nội dung | Trạng thái |
|---|---|
| Mô hình đe doạ, xác thực, HTTP (chạy thật) | Xong |
| Bí mật trong repo (chạy thật), quyền tệp, log, symlink | Xong |
| Grep mã nguy hiểm, chuỗi cung ứng | Xong (mức đọc mã) |
| Ngắt mạng, SAST, pip-audit, fuzz | **Chưa** → kiểm thử bổ sung |
