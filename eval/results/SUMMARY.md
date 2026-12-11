# context-engine — bảng kết quả tổng hợp (cập nhật 11/12/2026, lần chạy v9)

Công cụ tìm kiếm code chạy trên máy cho Claude Code: kết hợp BM25 (tìm theo từ khoá) + vector Qwen3-Embedding-0.6B (tìm theo
nghĩa) + đồ thị code (symbol, quan hệ gọi hàm, route HTTP), phục vụ qua MCP. Chỉ index code (không index tài liệu), câu hỏi
bằng tiếng Anh. Máy A: Apple M1 Pro, 16 GB RAM, chạy bằng CPU.

Chỉ số:
- **R@k**: tỉ lệ file đáp án nằm trong k kết quả đầu.
- **MRR**: trung bình nghịch đảo thứ hạng của file đúng đầu tiên (1,0 = file đúng luôn đứng đầu).
- **Token**: tính đủ mọi loại (input không cache + đọc cache + ghi cache + output), lấy từ `modelUsage` của Claude.
- **Lần chạy v9 (10–11/12/2026)**: code sau đợt sửa lỗi (schema 9), mỗi câu chạy **3 lần** cho mỗi model (Sonnet, Opus),
  1.212 lượt, 0 lỗi, tổng chi phí **$181,80** (complaint $61,89, smartport $119,91). File: `v9-*.jsonl`.
- **Khoảng tin cậy 95% (KTC)**: bootstrap ghép cặp theo (câu, model, lần chạy), 10.000 lần lấy mẫu.
- `score.py` ghép tên repo vào đường dẫn Claude trả về từ bên trong một repo con, khi đường dẫn đó chỉ có trong đúng một repo,
  và không tính dòng văn xuôi là đường dẫn bịa.

## 1. Claude Code có và không có engine — bộ smartport (60 câu × 3 lần, do bạn viết)

| Model | Engine | R@10 | MRR | p50 | p95 | Số lượt | Token/câu | Chi phí/câu | Đường dẫn bịa |
|---|---|---|---|---|---|---|---|---|---|
| Sonnet | không | 0,897 | 0,876 | 14,5 s | 27,6 s | 6,9 | 285.894 | $0,105 | 14 |
| Sonnet | **có** | **0,939** | **0,941** | **5,8 s** | **13,7 s** | **3,1** | **128.532** | **$0,086** | **5** |
| Opus | không | 0,944 | 0,956 | 20,9 s | 31,7 s | 8,7 | 372.751 | $0,267 | 6 |
| Opus | **có** | **0,978** | **0,984** | **10,7 s** | **17,4 s** | **4,0** | **181.274** | **$0,208** | **5** |

| Tác dụng của engine (ghép cặp, n = 180) | Sonnet | Opus |
|---|---|---|
| R@10 | **+0,042** (KTC: +0,003 – +0,086; tốt hơn 15 lượt, kém hơn 10) | **+0,033** (KTC: +0,006 – +0,067; tốt hơn 8, kém hơn 2) |
| MRR | **+0,065** (KTC: +0,020 – +0,114) | +0,029 (KTC: −0,003 – +0,064) |
| Token mỗi lượt | **−49%** (KTC: −54% – −44%) | **−48%** (KTC: −51% – −44%) |
| Thời gian mỗi lượt | **−8,1 s** (KTC: −9,1 – −7,2) | **−10,9 s** (KTC: −11,9 – −10,0) |
| Chi phí mỗi lượt | **−$0,019** (−18%) | **−$0,059** (−22%) |
| Đường dẫn bịa | 14 → 5 | 6 → 5 |

Kết luận đọc được: engine giảm token khoảng một nửa, nhanh hơn khoảng 2 lần, rẻ hơn ~20%, và tăng R@10 với cả hai model
(khoảng tin cậy không chạm 0). Mức tăng độ chính xác nhỏ (+0,03 – +0,04) vì Claude không engine vốn đã tìm được ~90%.

## 2. Claude Code có và không có engine — bộ complaint (41 câu × 3 lần; **bộ đã dùng để tune**)

| Model | Engine | R@10 | MRR | p50 | Số lượt | Token/câu | Chi phí/câu | Đường dẫn bịa |
|---|---|---|---|---|---|---|---|---|
| Sonnet | không | 0,955 | 0,949 | 8,8 s | 4,4 | 161.133 | $0,077 | 5 |
| Sonnet | **có** | **0,988** | **0,975** | **5,3 s** | **2,3** | **91.324** | $0,074 | **0** |
| Opus | không | 1,000 | 0,989 | 13,4 s | 5,2 | 201.508 | $0,184 | 1 |
| Opus | có | 0,992 | 0,978 | **7,7 s** | **2,9** | **116.774** | **$0,168** | **0** |

| Tác dụng của engine (ghép cặp, n = 123) | Sonnet | Opus |
|---|---|---|
| R@10 | **+0,033** (KTC: +0,004 – +0,069) | −0,008 (KTC: −0,024 – 0; kém hơn 1 lượt) |
| MRR | +0,026 (KTC: −0,005 – +0,064) | −0,012 (KTC: −0,037 – +0,009) |
| Token mỗi lượt | **−39%** | **−37%** |
| Thời gian mỗi lượt | **−4,2 s** | **−7,3 s** |
| Chi phí mỗi lượt | −$0,003 (KTC chạm 0) | **−$0,016** |

Trên bộ này Opus không engine đã đạt R@10 1,000, nên engine chỉ còn giúp được token và thời gian. Bộ này dùng để tune trọng
số tìm kiếm, nên đây không phải ước lượng cho repo mới; smartport (mục 1) là số đáng tin hơn.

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

- Kết quả Claude trước v9 (1 lần/câu, code trước đợt sửa lỗi) nằm trong `smartport-*.jsonl`, `baseline-quick.jsonl`,
  `sonnet-mcp-quick.jsonl`; bảng mục 1–2 đã thay bằng v9.
- Bộ complaint 41 câu là bộ dùng để tune trọng số (`eval/tune.py`); phần tune góp khoảng +0,02 R@10 / +0,03 MRR (phase 5
  0,915 / 0,706 → phase 8 0,931 / 0,739), nên số engine trên complaint hơi lạc quan. Smartport không được dùng để tune
  trọng số tìm kiếm (chỉ dùng để sửa phần tách route, xem mục 4).
- Cả hai corpus đều là Java của cùng một công ty; chưa đo trên ngôn ngữ khác.
- Mức tiết kiệm token là của bước *tìm code* (prompt đánh giá chỉ yêu cầu liệt kê file); một nhiệm vụ trọn vẹn (đọc + sửa
  code) sẽ tiết kiệm ít hơn.
- Đáp án do người viết (smartport do bạn viết; complaint một phần do agent viết và đã được kiểm tra ngẫu nhiên).
- Chưa kiểm tra trên máy B (máy thứ hai).

Nguồn: smartport.md, code-scope.md, phase7-gate.md, phase8-gate.md, engine-final*.md, en-scope.md.
