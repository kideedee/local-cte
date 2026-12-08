# Phase 3 gate: incremental updates

Design: `ingest/sync.py` polls every 5 s (`git ls-files` + stat); changed size/mtime -> read + sha1; same sha1 -> stat-only update; one transaction per file. The daemon's indexer thread runs `poll_forever`, whose first pass is the initial index (resumes after a crash with no full rebuild). `reindex` still does a full rebuild. No schema change (`files.sha1` already existed; SCHEMA_VERSION stays "2"; existing rows have NULL sha1 until a file changes, which then reindexes once).

## Edit / add / delete latency (throwaway repo /tmp/ce-gate, daemon running, search polled every 0.25 s)
| action | visible in search after |
|---|---|
| edit (add `chargebackWindow`) | 4.5 s |
| add new file | 4.8 s |
| delete file (rm) | 4.8 s |
| delete file (git rm --cached + rm) | 4.5 s |

All within 10 s (bounded by the 5 s poll).

## Repo error handling
Repo dir moved away: `index_status` error "path not found", rows kept, search returns old files with `stale: true`. Moved back: error cleared, `stale: false` after next poll.

## Crash test
Throwaway repo of 30,000 small .java files (ce-big) + the 4 corpus repos + ce-gate; daemon SIGKILLed 8 s after start while indexing (ce-big had 11,173 of 30,000 files). Restarted, waited 40 s, compared with a fresh `reindex --all` (daemon stopped):

| | after restart | fresh reindex --all |
|---|---|---|
| complaint | 17 files / 70 chunks | 17 / 70 |
| complaint-service | 13 / 19 | 13 / 19 |
| express-common | 1260 / 1329 | 1260 / 1329 |
| root-common-global | 245 / 507 | 245 / 507 |
| ce-gate | 3 / 3 | 3 / 3 |
| ce-big | 30000 / 30000 | 30000 / 30000 |
| chunks_fts rows | 31928 | 31928 |

PRAGMA integrity_check: ok. Equal. Temp repos removed afterwards; DB back to 1535 files / 1925 chunks.

## Poll cost (task 3.3), full real corpus, 4 repos / 1535 files, read-only
5 consecutive warm polls: 43-44 ms CPU (10 ms Python + ~34 ms git child), 47-48 ms wall. Well under 200 ms, so the interval stays **5 s** (`config.POLL_SECONDS`, `POLL_CPU_LIMIT`). Files rejected by selection are remembered by (size, mtime) so they are not re-read each poll.

## Quick regression (engine-direct, 5 quick queries; vs engine-phase2-quick.md)
| variant | phase 2 R@5 / R@10 / MRR | phase 3 R@5 / R@10 / MRR |
|---|---|---|
| engine-kw | 0.600 / 1.000 / 0.662 | 0.800 / 1.000 / 0.679 |
| engine-nokw | 0.500 / 0.800 / 0.542 | 0.500 / 0.800 / 0.539 |

No regression (small kw/nokw MRR movement from chunk-id ordering ties after rebuild). 15 runs, 0 errors, p95 0.2 s. Search code unchanged, so no Sonnet+MCP rerun.

## Follow-up: index lock (3.5) and chunk hash (3.6)
- Lock: `reindex --all` run twice against a running daemon on the real corpus (read-only): 0.6 s each, daemon.log has 0 lines matching UNIQUE/error/Traceback, counts unchanged (1535 files / 1925 chunks, 70/19/1329/507 chunks per repo). The reindex finished within one poll interval, so true overlap with a daemon pass was not observed live; skip-when-held is covered by the lock test only.
- Lock held by another process: `reindex --all` exited 1 after 30.3 s with "indexer is busy (daemon initial index in progress), try again later". Unit test: holder SIGKILLed, lock free immediately.
- Chunk hash test: editing one of 5 methods changes exactly one chunk hash.
- Quick engine regression after SCHEMA_VERSION 3 (`engine-phase3b-quick.*`): 15 runs, 0 errors, p95 0.2 s.

| variant | phase 2 R@5/R@10/MRR | phase 3 | phase 3b (schema 3) |
|---|---|---|---|
| engine-kw | 0.600/1.000/0.662 | 0.800/1.000/0.679 | 0.800/1.000/0.669 |
| engine-nokw | 0.500/0.800/0.542 | 0.500/0.800/0.539 | 0.500/0.800/0.540 |
