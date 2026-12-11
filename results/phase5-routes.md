| route | repo | expected | found | precision | recall | verdict | missing | extra |
|---|---|---|---|---|---|---|---|---|
| `GET /internal/sync/department/code/{department-code}` | express-common | 1h 1c | 1h 1c | 1.00 | 1.00 | OK | - | - |
| `PATCH /internal/sync/department/code/{department-code}` | express-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /internal/sync/departments` | express-common | 1h 2c | 1h 2c | 1.00 | 1.00 | OK | - | - |
| `POST /internal/sync/departments` | express-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /internal/sync/user/username/{username}` | express-common | 1h 1c | 1h 1c | 1.00 | 1.00 | OK | - | - |
| `PATCH /internal/sync/user/username/{username}` | express-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /internal/sync/users` | express-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `POST /internal/sync/users` | express-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /internal/sync/user-department/id/{id}` | express-common | 1h 1c | 1h 1c | 1.00 | 1.00 | OK | - | - |
| `PATCH /internal/sync/user-department/id/{id}` | express-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /internal/sync/user-departments` | express-common | 1h 1c | 1h 1c | 1.00 | 1.00 | OK | - | - |
| `POST /internal/sync/user-departments` | express-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /internal/sync/department-address/id/{id}` | express-common | 1h 1c | 1h 1c | 1.00 | 1.00 | OK | - | - |
| `PATCH /internal/sync/department-address/id/{id}` | express-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /internal/sync/department-address` | express-common | 1h 1c | 1h 1c | 1.00 | 1.00 | OK | - | - |
| `POST /internal/sync/department-address` | express-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `POST /tms-oms/orders/{order-no}/lock` | express-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `DELETE /tms-oms/orders/{order-no}/lock/{transaction-id}` | express-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /beans` | express-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /cluster/this` | root-common-global | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /cluster/instances/jobs` | root-common-global | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /root/health` | root-common-global | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /health-check/ping` | complaint-service | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /internal/sync/package-header/code/{package-code}` | express-common | 0h 1c | 0h 1c | 1.00 | 1.00 | OK | - | - |
| `POST /oms-core/api/v1/order/{orderNo}/lock` | express-common | 0h 3c | 0h 3c | 1.00 | 1.00 | OK | - | - |
| `DELETE /oms-core/api/v1/order/{orderNo}/lock/{transactionId}` | express-common | 0h 3c | 0h 3c | 1.00 | 1.00 | OK | - | - |
| **total (26 routes)** | | 38 locations | 38 | **1.000** | **1.000** | PASS | | |

Notes
- Methods are checked on both sides. Every `VTPUserCallerImpl` client is a `caller.getMono(...)` (GET), so the write verbs of `SyncAPI` (PATCH, POST) correctly have no client. Hand-verified by reading the file.
- `syncGetAllUserEndpoint` (VTPUserCallerImpl.java:46, key `get-all-user`) defaults to `/internal/sync/departments`, the same path as `syncGetAllDepartmentEndpoint`. Probably a copy-paste bug in the corpus (it should be `/users`), which is why `/internal/sync/users` has no client. Reported only; the corpus is not touched.
- The two `oms-core` lock routes: `TmsCommonApiCaller` / `TmsDeliveryCaller` pass the verb as `HttpMethod.POST` / `HttpMethod.DELETE` to `requestToMono`; `LockOMSOrderCallerImpl` / `UnlockOMSOrderCallerImpl` build the URI in a local `uri` variable first (`omsCoreLockOrderPath.formatted(...)`), so their verb is unknown and they match any method (expected answer includes them).
