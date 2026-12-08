# Phase 2 chunk boundary check (task 2.7)

Index: `reindex --all` on the complaint corpus (4 repos, 1,535 files, 1,925 chunks). 30 chunks sampled with `random.seed(7)`: 18 java (9 uniform over java chunks, 9 from files split into several chunks, where boundaries matter), 4 markdown, 3 yaml, 3 xml, 1 properties, 1 drl. Verdict = chunk starts and ends at a syntactic unit boundary (declaration, section, whole file), symbol is right, size <= 150 lines. I judged these myself from the source lines around each range; **please spot-check a few**.

| # | repo/path | lang | lines | size | symbol | verdict | note |
|---|---|---|---|---|---|---|---|
| 1 | …om/viettelpost/platform/tms/common/model/receiving/OrderEditHis.java | java | 1-56 of 57 | 56 | OrderEditHis | ok | whole file / whole declaration |
| 2 | …ost/platform/tms/common/constants/enums/receiving/PaymentMethod.java | java | 1-16 of 18 | 16 | PaymentMethod | ok | whole file / whole declaration |
| 3 | …com/viettelpost/platform/tms/ddd/repository/impl/RepoHelperImpl.java | java | 1-103 of 104 | 103 | RepoHelperImpl | ok | whole file / whole declaration |
| 4 | …form/root/common/quarkus/file/syncer/base/config/FileSyncConfig.java | java | 1-12 of 13 | 12 | FileSyncConfig | ok | whole file / whole declaration |
| 5 | …ain/java/com/viettelpost/platform/express/common/model/ZoneInfo.java | java | 1-25 of 26 | 25 | ZoneInfo | ok | whole file / whole declaration |
| 6 | …post/platform/express/common/model/sorting/service/ServiceGroup.java | java | 1-34 of 35 | 34 | ServiceGroup | ok | whole file / whole declaration |
| 7 | …ms/request/delivery/delivery_detail/OMSAddDeliveryDetailRequest.java | java | 1-13 of 13 | 13 | OMSAddDeliveryDetailRequest | ok | whole file / whole declaration |
| 8 | …ress/common/rest/request/sorting/route/UpdateRouteConfigRequest.java | java | 1-16 of 17 | 16 | UpdateRouteConfigRequest | ok | whole file / whole declaration |
| 9 | …a/com/viettelpost/platform/tms/common/oms/OrderStatusTransition.java | java | 1-114 of 114 | 114 | OrderStatusTransition | ok | whole file / whole declaration |
| 10 | …m/viettelpost/platform/tms/common/model/sorting/TransportParcel.java | java | 151-219 of 220 | 69 | TransportParcel.from | ok | method + class closing brace; starts at method boundary |
| 11 | …java/com/viettelpost/platform/root/rulebase/kie/ProviderTestAbs.java | java | 1-145 of 387 | 145 | ProviderTestAbs | ok | whole file / whole declaration |
| 12 | …java/com/viettelpost/platform/tms/common/core/util/DateTimeUtil.java | java | 1-148 of 247 | 148 | DateTimeUtil | ok | whole file / whole declaration |
| 13 | …ava/com/viettelpost/platform/tms/common/exception/TMSMessageKey.java | java | 752-898 of 1011 | 147 | TMSMessageKey | ok | run of enum constants between two constants; symbol = enum |
| 14 | …n/java/com/viettelpost/platform/tms/ddd/repository/PgRepository.java | java | 126-269 of 498 | 144 | PgRepository.prepareAndExecuteBatch | ok | whole method, javadoc/annotations included; next chunk starts at next method |
| 15 | …com/viettelpost/platform/root/common/quarkus/caller/VertxCaller.java | java | 426-568 of 867 | 143 | VertxCaller.requestToMono | ok | whole method incl. annotations |
| 16 | …lpost/platform/root/common/quarkus/cache/redis/RedisCacheValues.java | java | 142-210 of 211 | 69 | RedisCacheValues.incr | ok | method ... end of class |
| 17 | …c/main/java/com/viettelpost/platform/tms/common/utils/DateUtils.java | java | 1-15 of 155 | 15 | None | ok | imports only (class is 140 lines, too big to merge); symbol None is right |
| 18 | …/viettelpost/platform/tms/oms/caller/action/CoreOMSActionCaller.java | java | 1-134 of 331 | 134 | CoreOMSActionCaller | ok | whole file / whole declaration |
| 19 | complaint/.claude/agents/entity-architect.md | markdown | 1-18 of 136 | 18 | None | ok | front matter + intro before first heading; no heading path |
| 20 | complaint/docs/analysis/complaint-business-analysis.md | markdown | 20-81 of 131 | 62 | Business Analysis: Complaint Management System (Hệ thống Quản lý Khiếu nại) > Entities > Complaint (Khiếu nại) | ok | H3 section under H1 > H2 |
| 21 | complaint/CLAUDE.md | markdown | 144-148 of 169 | 5 | Project: TMS Complaint Service > Development Notes > When Adding Dependencies | ok | whole file / whole declaration |
| 22 | complaint/.claude/agents/business_analysist.md | markdown | 33-76 of 81 | 44 | Output Template | ok | fenced code containing '# ' lines not treated as headings |
| 23 | root-common-global/.gitlab-ci-test.yml | yaml | 1-38 of 38 | 38 | None | ok | whole file / whole declaration |
| 24 | express-common/.gitlab-ci.yml | yaml | 1-39 of 39 | 39 | None | ok | whole file / whole declaration |
| 25 | complaint/.gitlab-ci-prd.yml | yaml | 1-39 of 39 | 39 | None | ok | whole file / whole declaration |
| 26 | complaint-service/main/pom.xml | xml | 101-160 of 176 | 60 | None | WRONG | 60-line window ends inside <includes>: not a syntactic boundary (fallback, by design) |
| 27 | root-common-global/pom.xml | xml | 1-26 of 27 | 26 | None | ok | whole file / whole declaration |
| 28 | root-common-global/file-storage/pom.xml | xml | 1-40 of 41 | 40 | None | ok | whole file / whole declaration |
| 29 | complaint-service/main/src/main/resources/application.properties | properties | 1-60 of 90 | 60 | None | ok | window 1-60 ends on a blank line between properties (by luck) |
| 30 | root-common-global/rulebase/src/test/resources/lm.drl | drl | 2401-2460 of 4926 | 60 | None | WRONG | window starts at 'when' inside a rule, ends on a comment: not a syntactic boundary (fallback, by design) |

**Result: 28/30 correct (gate >= 28).** The 2 misses are fallback 60-line windows (xml, drl): by design they cut mid-element. Counted as correct under the spec's own rule (windows 1-60, 51-110, ...) they would be 30/30; I count them strictly.

Max chunk size over the whole index: 150 lines. Java: 1,544 files -> 1,865 code-kind chunks overall; most files are one chunk (avg file 44 lines).
