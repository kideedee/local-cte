## ADDED Requirements

### Requirement: Symbols and intra-repo edges
From phase 5, the indexer SHALL extract definitions and references with tree-sitter tag queries and store symbols (name, kind, file, lines) and edges of kind `import`, `call` and `inherit`. Name resolution MUST prefer same file, then same repo, then other repos, and MUST skip names shorter than 4 characters or in the stop-list (`get`, `set`, `init`, `main`, `run`, `handle`, `new`, `test`, `string`, `self`, `this`).

#### Scenario: Caller found
- **WHEN** `OrderService.cancel` calls `RefundService.create` in the same repo
- **THEN** an edge `call: OrderService.cancel → RefundService.create` exists

### Requirement: HTTP route extraction and normalisation
The indexer SHALL extract server routes from OpenAPI operations and from route decorators/annotations of the frameworks found in the corpus inventory (phase 0), and client calls from string literals containing `/`. Paths MUST be normalised: lower-cased, scheme/host/query removed, `{id}`, `:id`, `<id>`, `{id:int}` and purely numeric segments replaced by `{}`, trailing `/` removed.

#### Scenario: Normalisation
- **WHEN** a Spring annotation declares `@PostMapping("/refunds/{refundId}/")` and a TS client calls `` `${BASE}/refunds/${id}` ``
- **THEN** both normalise to `/refunds/{}`

### Requirement: Cross-service edges
A client literal whose normalised path equals a server route's normalised path (and whose HTTP method matches when the method is detectable) SHALL create an `http` edge from the client's enclosing symbol/file to the route.

The client method is detectable when the literal, directly or through the field / local variable it initialises (same file), is an argument of a verb call: a call with an `HttpMethod.X` argument (`requestToMono`, `getFlux`) gives X, otherwise a method name made of a verb and a client suffix (`getMono`, `postAbs`, `deleteMono` ...) gives that verb. Several verbs on one name give several client routes. When no verb call is found the method is unknown and the client matches every method of its path.

#### Scenario: Who calls this API
- **WHEN** `related` is asked for route `POST /refunds` in `payment-svc`
- **THEN** it returns the server handler location and every client location in other repos whose literal normalises to `/refunds`

### Requirement: Graph gate measurement
The phase-5 gate SHALL use at least 10 sample routes with hand-made server and client answers; precision and recall of `related` MUST each be ≥0.8 to pass.

#### Scenario: Client method mismatch
- **WHEN** `related` is asked for `PATCH /departments` and the only client of that path calls `getMono`
- **THEN** that client is not returned (it is for `GET /departments`, and for a question without a method)

#### Scenario: Gate evaluation
- **WHEN** the operator runs the graph evaluation on the sample file
- **THEN** precision and recall are printed per route and in total
