# context-engine — bảng kết quả tổng hợp (09/12/2026, chấm lại 10/12/2026)

Công cụ tìm kiếm code chạy trên máy cho Claude Code: kết hợp BM25 (tìm theo từ khoá) + vector Qwen3-Embedding-0.6B (tìm theo
nghĩa) + đồ thị code (symbol, quan hệ gọi hàm, route HTTP), phục vụ qua MCP. Chỉ index code (không index tài liệu), câu hỏi
bằng tiếng Anh. Máy A: Apple M1 Pro, 16 GB RAM, chạy bằng CPU.

Chỉ số:
- **R@k**: tỉ lệ file đáp án nằm trong k kết quả đầu.
- **MRR**: trung bình nghịch đảo thứ hạng của file đúng đầu tiên (1,0 = file đúng luôn đứng đầu).
- **Token**: tính đủ mọi loại (input không cache + đọc cache + ghi cache + output), lấy từ `modelUsage` của Claude.
- Mỗi câu chạy **1 lần** cho mỗi model.
- **Chấm lại 10/12/2026** bằng `score.py` mới: đường dẫn Claude trả về từ bên trong một repo con (thiếu tên repo) được ghép
  tên repo khi đường dẫn đó chỉ có trong đúng một repo; dòng văn xuôi không còn bị tính là đường dẫn bịa. Việc này chủ yếu
  nâng điểm của Claude **không** engine (trước đây bị chấm thấp oan). Token, thời gian, chi phí không đổi.
- **Khoảng tin cậy 95%**: bootstrap ghép cặp theo câu, 10.000 lần lấy mẫu.

## 1. Claude Code có và không có engine — bộ smartport (60 câu, do bạn viết)

| Model | Engine | R@10 | MRR | p50 | p95 | Số lượt | Token/câu | Chi phí/câu | Đường dẫn bịa |
|---|---|---|---|---|---|---|---|---|---|
| Sonnet | không | 0,892 | 0,867 | 14,9 s | 23,9 s | 7,3 | 297.723 | $0,126 | 2 |
| Sonnet | **có** | **0,950** | **0,920** | **5,7 s** | **12,2 s** | **2,9** | **122.212** | **$0,105** | **1** |
| Opus | không | 0,900 | 0,908 | 21,8 s | 30,7 s | 8,5 | 362.540 | $0,300 | 2 |
| Opus | **có** | **0,983** | **0,987** | **8,8 s** | **15,7 s** | **3,5** | **159.004** | **$0,236** | **2** |

| Tác dụng của engine | Sonnet | Opus |
|---|---|---|
| R@10 | +0,058 (KTC 95%: −0,008 – +0,133; tốt hơn 6 câu, kém hơn 3) | **+0,083** (KTC 95%: +0,017 – +0,150; tốt hơn 5, kém hơn 0) |
| MRR | +0,053 (KTC 95%: −0,026 – +0,139) | **+0,078** (KTC 95%: +0,007 – +0,158) |
| Thời gian p50 | nhanh hơn 2,6 lần | nhanh hơn 2,5 lần |
| Số lượt gọi tool | −60% | −59% |
| Token mỗi câu (tổng) | **−59%** (khoảng tin cậy 95%: 52–65%) | **−56%** (khoảng tin cậy 95%: 50–61%) |
| Số câu engine dùng ít token hơn | 55 / 60 | 59 / 60 |
| Chi phí mỗi câu | −17% | −21% |
| Đường dẫn bịa | 2 → 1 | 2 → 2 |

Kết luận đọc được: engine **chắc chắn** giảm token (~57%), thời gian (~2,5 lần) và số lượt gọi tool. Về độ chính xác, với
Opus engine tốt hơn rõ; với Sonnet có xu hướng tốt hơn nhưng khoảng tin cậy còn chạm 0 — chưa đủ để khẳng định. Trước khi
chấm lại, bảng này ghi R@10 baseline 0,858 / 0,842 và 27 / 48 đường dẫn bịa: phần lớn là đường dẫn thiếu tên repo, không phải bịa.

## 2. Claude Code có và không có engine — bộ complaint (bộ nhỏ, 10 câu khó, Sonnet)

| Cách chạy | R@10 | MRR | p95 | Số lượt | Token/câu | Chi phí/câu | Đường dẫn bịa |
|---|---|---|---|---|---|---|---|
| Sonnet, không engine | 0,900 | 0,900 | 26,2 s | 5,7 | 209.764 | $0,102 | 0 |
| **Sonnet + engine** | **1,000** | **1,000** | **11,5 s** | **2,8** | **112.580 (−46%)** | $0,098 | 0 |

Khác biệt độ chính xác chỉ là 1 câu trên 10 (KTC 95% của ΔR@10: 0 – +0,3); chỉ token và thời gian là khác biệt rõ.

## 3. Engine chạy riêng (không có LLM), chỉ đưa câu hỏi

| Corpus | Số câu | R@5 | R@10 | MRR | p95 |
|---|---|---|---|---|---|
| complaint (1.528 file, 1.865 chunk) — **bộ đã dùng để tune** | 41 (30 code, 11 api) | 0,894 | 0,931 | 0,739 | 0,2 s |
| complaint, bộ nhỏ | 10 | 0,717 | 0,717 | 0,653 | 0,2 s |
| smartport (1.556 file, 1.986 chunk, 15 repo) | 60 (48 code, 12 api) | 0,783 | 0,875 | 0,667 | 0,2 s |
| complaint, có keyword của bộ gold | 12 | 0,972 | 0,972 | 1,000 | 0,2 s |

Điểm yếu: câu hỏi về api không dùng từ liên quan tới route (complaint api R@10 0,788). Khi dùng qua Claude, Claude tự thêm
keyword nên bù được phần này.

## 4. Tool `related` — route HTTP (handler phía server + nơi gọi phía client)

| Corpus | Số route | Số vị trí | Precision | Recall |
|---|---|---|---|---|
| complaint | 26 | 38 | 1,000 | 1,000 |
| smartport | 33 | 38 | 1,000 | 1,000 |

Smartport đo lần đầu được recall 0,842; code tách route được sửa dựa trên chính các lỗi của bộ này rồi đo lại ra 1,000.
Đây là kết quả trên dữ liệu đã thấy, không phải ước lượng cho repo mới.

## 5. Tài nguyên (máy A)

| Hạng mục | Giá trị |
|---|---|
| Index lại toàn bộ (BM25 + đồ thị), complaint / smartport | ~2,5 s / ~3 s |
| Embed toàn bộ khi cache trống (Qwen3 int8, ~1.900 chunk) | ~14 phút; các lần sau dùng lại cache theo hash nội dung (0 s) |
| Cập nhật khi sửa file | thay đổi xuất hiện trong kết quả tìm kiếm sau ~5 s; mỗi lần kiểm tra tốn ~44 ms CPU |
| RAM của daemon | 0,85–1,5 GB khi rảnh, cao nhất 1,93 GB khi embed lúc cache trống (giới hạn 4 GB) |
| Dung lượng | index.db 9,7 MB (complaint), 12,1 MB (smartport); model 3,4 GB trong `./models` |

## 6. Tiến bộ của engine qua các phase (complaint, engine chạy riêng)

Bộ gold đã thay đổi giữa chừng, nên chỉ so được các dòng cùng một bộ:

| Phase | Thay đổi | Bộ gold | R@10 | MRR |
|---|---|---|---|---|
| 1 | BM25 trên toàn file | 18 câu tiếng Anh | 0,667 | 0,371 |
| 2 | Chia chunk bằng tree-sitter | 18 câu tiếng Anh | 0,778 | 0,434 |
| 4 | + vector Qwen3 (gộp RRF) | 18 câu tiếng Anh | 0,917 | 0,595 |
| 5 | + đồ thị code / symbol | 41 câu code | 0,915 | 0,706 |
| 7 | RRF có trọng số, bỏ chunk trùng, giới hạn 16k ký tự | 41 câu code | 0,939 | 0,742 |
| 8 | Sửa thống kê BM25, cố định thứ tự khi điểm bằng nhau | 41 câu code | 0,931 | 0,739 |

Phase 7 được đo trên thống kê BM25 bị lệch (đã sửa ở phase 8). 0,931 / 0,739 là kết quả ổn định của engine hiện tại, dựng
lại index bao nhiêu lần cũng ra như vậy.

Reranker (bge-reranker-v2-m3) đã được đo ở phase 7: MRR không tăng trên 41 câu, p95 khoảng 9 s; đã gỡ khỏi code (10/12/2026).

## Giới hạn

- Mỗi câu chỉ chạy 1 lần cho mỗi model; sai một câu làm R@10 lệch 0,017 (60 câu) hoặc 0,1 (10 câu). Chạy lặp 3 lần
  (thêm ~240 lượt Sonnet, ước tính ~$28 theo $0,105–0,126/câu ở bảng 1) sẽ thu hẹp khoảng tin cậy; chưa chạy.
- Bộ complaint 41 câu là bộ dùng để tune trọng số (`eval/tune.py`); phần tune góp khoảng +0,02 R@10 / +0,03 MRR (phase 5
  0,915 / 0,706 → phase 8 0,931 / 0,739), nên số engine trên complaint hơi lạc quan. Smartport không được dùng để tune
  trọng số tìm kiếm (chỉ dùng để sửa phần tách route, xem mục 4).
- Cả hai corpus đều là Java của cùng một công ty; chưa đo trên ngôn ngữ khác.
- Mức tiết kiệm token là của bước *tìm code* (prompt đánh giá chỉ yêu cầu liệt kê file); một nhiệm vụ trọn vẹn (đọc + sửa
  code) sẽ tiết kiệm ít hơn.
- Đáp án do người viết (smartport do bạn viết; complaint một phần do agent viết và đã được kiểm tra ngẫu nhiên).
- Chưa kiểm tra trên máy B (máy thứ hai).

Nguồn: smartport.md, code-scope.md, phase7-gate.md, phase8-gate.md, engine-final*.md, en-scope.md.
