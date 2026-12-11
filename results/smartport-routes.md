| route | repo | expected | found | precision | recall | verdict | missing | extra |
|---|---|---|---|---|---|---|---|---|
| `GET /root/health` | root-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /jobs` | root-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /cluster/instances` | root-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /cluster/instances/jobs` | root-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /bills` | smp-billing | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `POST /bills/service-usages/completed` | smp-billing | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `DELETE /statements/{id}/bills/{billId}` | smp-billing | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `POST /statements/{id}/pay` | smp-billing | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /sync/event-types/{eventType}/snapshot` | smp-common | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /areas/{areaId}/locations` | smp-core | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `PATCH /power-supplies/{id}/status` | smp-core | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `POST /sync/bookings/snapshot-from-booking` | smp-core | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `POST /vehicle-visits/get-in` | smp-core | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /vehicle-visits/{id}/journey` | smp-core | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /weighings/vehicle-visits/{vehicleVisitId}/histories` | smp-core | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `PUT /auth/users/{userId}/roles` | smp-grant | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `POST /api-resources/cache/backup` | smp-grant | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /auth/internal/sessions/{sid}/revoked` | smp-grant | 1h 1c | 1h 1c | 1.00 | 1.00 | OK | - | - |
| `POST /auth/refresh-token` | smp-grant | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `DELETE /roles/{id}` | smp-grant | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `POST /auth/sessions/{sid}/revoke` | smp-grant | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `POST /events` | smp-notification | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /topic-codes/by-code/{code}` | smp-notification | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `DELETE /topics/{topicId}/role-subscriptions/{roleId}` | smp-notification | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /roles/notification-configs` | smp-notification | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `PUT /me/notifications/read-all` | smp-notification | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `POST /services/manual-quote` | smp-pricing | 1h 1c | 1h 1c | 1.00 | 1.00 | OK | - | - |
| `PUT /services/{id}/status` | smp-pricing | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /auth/internal/users/{username}` | smp-grant | 1h 1c | 1h 1c | 1.00 | 1.00 | OK | - | - |
| `GET /auth/internal/api-resources` | smp-grant | 1h 1c | 1h 1c | 1.00 | 1.00 | OK | - | - |
| `GET /sync/event-types/{eventType}/changes` | smp-common | 1h 2c | 1h 2c | 1.00 | 1.00 | OK | - | - |
| `POST /internal/devices/disable-push` | smp-notification | 1h 0c | 1h 0c | 1.00 | 1.00 | OK | - | - |
| `GET /bills/archive` | smp-billing | 0h 0c | 0h 0c | 1.00 | 1.00 | OK | - | - |
| **total (33 routes)** | | 38 locations | 38 | **1.000** | **1.000** | PASS | | |
