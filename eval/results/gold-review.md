# Gold set review (code + api only)

Corpus: `/Users/sonvuquang/Projects/VTP/SLP/complaint`. Validator: `uv run python eval/gold.py --corpus <corpus>` prints `ok: 41 queries`.

Scope change applied: the three `doc` lines (q042, q046, q049) were REMOVED (docs are no longer indexed); no doc queries and no .md/.txt/.rst/.adoc answers. 15 existing + 26 new = 41 queries (new: 19 code, 7 api). `eval/gold.py` and QUICK were not touched (QUICK still lists q042/q046/q049 and needs the coordinator's update).

## Existing queries (15)

| id | verdict | notes |
|---|---|---|
| q003 | ok | DlqConsumerManager 46-124 covers detectDlqTopics, subscribe and the insert into the DLQ table. |
| q006 | fixed | Added `quarkus-common/.../job/JobAbs.java` 37-63 (`executeTask` also calls `nodeCanExecuteJob`, equally valid for the non-programmatic cron base class). Other two answers verified. |
| q007 | ok | HasPermissionInterceptor 45-85 reads Authorization / x-access-token and calls the SSO parser. No other interceptor does this. |
| q011 | ok | RedisCacheObjects.putAll 47-60 (hash commands in `startTxn`). The string-value cache has no hash transaction. |
| q013 | ok | JschSftpFileRepo.downloadFile(OutputStream) 134-149 wraps SftpException in CommonException. |
| q015 | ok | MongoTransaction.exec 21-42 (startSession, commit, close in doOnTerminate). Only startSession user. |
| q018 | ok | AuthUtils.buildHeaderMap 13-36 (base64 full name) is the real answer; AbsCaller 11-40 is the consumer that merges them into headers, kept as accepted alternative. |
| q022 | ok | NamedParamParser.parse 46-70 (13-44 is commented-out older version, correctly excluded). PgRepository only builds $n for inserts, not a converter. |
| q024 | fixed | Range 33-79 covered only the Mono variant; the identical Uni variant (86-137) also adds `event_type`. Now 33-137. |
| q027 | ok | CoreAPI.payload(true) 69-134 checks tenant/branch/department/user. CoreService.verify lacks branch; TenantRootUser is not a base class. |
| q029 | ok | LockOMSOrderServiceImpl.verify 37-68 matches (order no mandatory, uuid default, actor from payload). |
| q031 | ok | ClusterAPI.getMembersApi 30-39 (`/cluster/instances`). |
| q035 | ok | OMSOrderAPI.unlock 61-84 is the only active `@DELETE` in the corpus. |
| q038 | ok | JobApi.getListJobsApi 15-29. ClusterAPI `/instances/jobs` returns job-to-node assignments, not the job list, so not added. |
| q040 | ok | SortingAPI route constants 8-36 (PRESORT_PARCEL at line 9). |

## New queries (26)

| id | kind | diff | answer files | verification |
|---|---|---|---|---|
| q101 | code | easy | root-common-global VertxCaller.java 825-850 | Read configRetry/needToRetry; only generic retry for outbound calls (other `Retry` hits are mongo or kafka annotations). |
| q102 | api | hard | express-common SyncAPI 52-60; DepartmentServiceImpl 32-37; VTPUserCallerImpl 61-77 | Followed PATCH route -> syncDepartment -> callGetSyncDepartment + merge. GET twin of the route is not the answer. |
| q103 | code | medium | root-common-global RsaTokenParser 35-56 | Read: RS256 jose4j consumer plus exp check. JWSVerifier has no expiry check. |
| q104 | code | medium | root-common-global AesTokenParser 32-59 | Read: verify JWS with AES key then decrypt JWE to map. |
| q105 | code | medium | root-common-global RootConfigSource 12-41 | Static map of micrometer/otel defaults; complaint-service properties only has a commented line. |
| q106 | code | easy | root-common-global LoggingFilter 29-41 | Read request filter (remote address, user-id header, method, uri). |
| q107 | code | easy | root-common-global ZipUtils 59-72 | Only zip writer in repo (grep ZipOutputStream). |
| q108 | code | hard | root-common-global FileSyncerAbs 150-171 | Read downloadToProcessing: download, atomic move, else unzip fallback. |
| q109 | code | medium | root-common-global FilePoppingStrategySync 23-32; PoppingFileServer 29-42 | Read both: pickOneFile (sorted first) and backupFile (move on server). |
| q110 | code | medium | root-common-global HazelcastService 102-137 | Read memberAdded/memberRemoved leader re-election and delayed partitionJobs. |
| q111 | code | medium | root-common-global JobApiHandler 31-81 | Only implementer of JobApi; IMap keyed by `<service>_jobs`, validator, isExisted check. |
| q112 | code | medium | root-common-global TracedInterceptor 30-52; KeepTracedContextInterceptor 31-56 | Both wrap Mono/Flux in a span and end it in doFinally; both are valid. |
| q113 | code | hard | express-common ddd/kafka/consumer/CoreKafkaConsumer 41-103 | Read: blank-key ignore, event_type filter, ack/nack. The same-named class under tms/common/core/kafka is an empty stub. |
| q114 | code | hard | express-common UserKafkaConsumerImpl 40-52; UserRepositoryImpl 169-177 | Traced @Incoming user topic -> repository.merge -> upsert SQL. Sibling consumers target other tables. |
| q115 | code | medium | express-common LockFlowHandlerImpl 64-138; LockFlowHandler 34-40 | Read lockAndExecute (tryLock, event, unlock on error) and the interface signature. |
| q116 | code | medium | express-common OMSOrderKafkaConsumerImpl 35-39; OMSUnlockOrderKafkaConsumerImpl 35-39 | Both have identical `@Retry`/`@Fallback`; no other listener has them. |
| q117 | code | medium | root-common-global MongoRepository 42-71 | Only place with `Retry.indefinitely()` (index/capped collection creation in constructors). |
| q118 | code | medium | express-common I18nProcessor 24-113 | Read apply/applyInternal/processObject/translateAndSet. |
| q119 | code | medium | express-common CommaSeparatedArrayDeserializer 31-44 | Read deserialize; used by ListServicesOfGroupDto. |
| q120 | code | medium | root-common-global fw-repo PgRepository 57-93 | Read insert: `$n` placeholders, `::jsonb`, executeBatch. |
| q121 | api | easy | root-common-global ClusterAPI 41-50 | `/cluster/this`; route constants checked in ClusterUri. |
| q122 | api | medium | root-common-global HealthCheckAPI 26-31 | `/root/terminate` calls Quarkus.asyncExit (only occurrence). |
| q123 | api | medium | express-common DevAPI 22-40 | `@IfBuildProfile("dev")` `/dev/department/names`. |
| q124 | api | easy | complaint-service HealthController 24-35 | `/health-check/ping` returns "pong". |
| q125 | api | hard | express-common OMSOrderUTAPI 33-44 | POST `/tms-oms/orders/ut`, `payload(false)` = token optional. |
| q126 | api | medium | express-common lock OMSOrderLockCaller 44-111 | Read lock/unlock/getLockStatus on the `lock_info` path; the tms-oms `LockOMSOrderCallerImpl` uses a different path (`/order/%s/lock`), so not listed. |

Keywords added to 9 of the 26 new queries (q101, q102, q103, q107, q110, q113, q117, q120, q121).

## Flags / doubtful

- The corpus root contains a repo `complaint/` that holds full copies of express-common, root-common-global and complaint-service (1,457 Java files; only `.git` differs). Every answer path also exists under `complaint/<repo>/...`; gold lists only the canonical sibling repos, so a run that returns the copy under `complaint/` would be scored as a miss. Worth excluding or deduplicating in the index.
- q018: AbsCaller is a consumer of AuthUtils, not strictly the place headers are "rebuilt"; kept as alternative.
- q116: relies on both listeners being the only `@Retry` listeners (verified by grep); the fallback handler classes are not listed.
- q112 and q116 are two-answer on structural twins; q102 and q114 are relation chains and may under-score if the retriever returns only the route/consumer file.
- q122 intentionally avoids the word "terminate"; difficulty comes from the class being named HealthCheckAPI.
- q105 depends on RootConfigSource being a code file; the complaint-service properties file was checked and does not set these values.
- Not checked: hard-coded default credentials in `OMSTokenCallerImpl` (not used in any query).
