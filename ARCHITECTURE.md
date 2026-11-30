# Architecture

Module map for the workspace. One line per module: path, responsibility, what it must not do. Updated in the same change that adds, moves, or removes a module.

## Workspace

| Path | Responsibility | Must not |
|------|----------------|----------|
| `crates/spike-sh` | Async library: client for the Spike.sh incident lifecycle API | contain a binary, depend on `xtask` |
| `xtask` | Build tooling: lint gate, clippy dashboard, LOC report | be a runtime dependency of any crate |

## crates/spike-sh

Library crate, async on tokio, published to crates.io as `spike-sh` (imported as `spike_sh`).

Scope: trigger, acknowledge, resolve, and query incidents; read the activity log and on-call state needed to confirm that an alert reached a responder. Out of scope: status pages, subscribers, planned maintenance, schedule and escalation-policy editing.

Dependency direction: `api -> lifecycle -> domain`, and `transport -> domain`. `domain` imports nothing from the other areas. `api` is the composition root: it is the only area that constructs the `transport` adapter, and it hands it to `lifecycle` through the `Transport` trait.

| Module | Responsibility | Must not |
|--------|----------------|----------|
| `src/lib.rs` | Module tree, re-exports, crate docs | contain logic |
| `tests/live_read_only.rs` | Ignored test: `GET` requests against the production API | send a write request, print tokens or identifiers |
| `src/api/mod.rs` | Module tree and re-exports of the entry area | contain logic |
| `src/api/spike_client.rs` | `SpikeClient`: one method per supported operation, team scope, key rotation | build HTTP requests, parse response bodies, print the key in `Debug` |
| `src/api/client_config.rs` | `ClientConfig`: timeouts and retry schedule | hold credentials |
| `src/lifecycle/mod.rs` | Module tree and re-exports of the service area | contain logic |
| `src/lifecycle/json_body.rs` | JSON encode and decode with mapping to `Error`; an unreadable write response is `Error::AcceptedUnreadable` | return the serializer's message |
| `src/lifecycle/incident_trigger.rs` | `POST /incidents/create`: body and outcome interpretation | send any field beyond token, title, priority, severity; report `NotCreated` without the `isSuppressed` flag |
| `src/lifecycle/incident_action.rs` | `POST /incidents/acknowledge` and `/incidents/resolve`; a change list without the incident is followed by a read: `Error::NoChange` with the state, or `Error::NotFound` | treat HTTP 200 as proof of a state change; report `NoChange` for an identifier the API does not know |
| `src/lifecycle/incident_ref.rs` | `IncidentRef`: `counterId` and `_id` of a record in a write response | decide an operation's outcome |
| `src/lifecycle/incident_query.rs` | `GET /incidents/{id}` and its activity log | |
| `src/lifecycle/team_lookup.rs` | `GET /teams/get-all-teams`; selects the team when exactly one exists | guess between several teams, keep the team name |
| `src/lifecycle/integration_lookup.rs` | `GET /integrations`: source of integration tokens; logs skipped entries and truncation | |
| `src/lifecycle/recorded_transport.rs` | Test-only `Transport` double | be compiled outside tests |
| `src/lifecycle/wire/mod.rs` | Module tree and re-exports of the response decoding stage | contain logic |
| `src/lifecycle/wire/lenient.rs` | `Lenient`, `DecodedList`: tolerant decoding of optional fields and list elements | apply to `counterId` or `status`; drop a list element without counting it |
| `src/lifecycle/wire/value_decoder.rs` | Decoders from wire strings to identifier and enum types | quote the input in an error message |
| `src/lifecycle/wire/incident_record.rs` | `IncidentRecord`: wire form of `Incident`; strict `counterId` and `status` | keep tokens, metadata, or member data |
| `src/lifecycle/wire/escalation_record.rs` | `EscalationRecord`: wire form of `Escalation` | decode the responders of the current step |
| `src/lifecycle/wire/activity_record.rs` | `ActivityLogRecord`: wire form of `ActivityLog`; skips and counts unreadable entries | decode member name, email, or phone |
| `src/lifecycle/wire/integration_record.rs` | `IntegrationRecord`: wire form of `Integration` | |
| `src/lifecycle/wire/integration_list_record.rs` | `IntegrationListRecord`: wire form of `IntegrationList`; skips and counts unreadable entries | drop an entry without counting it |
| `src/transport/mod.rs` | Module tree and re-exports of the adapter area | contain logic |
| `src/transport/http_transport.rs` | `HttpTransport`: HTTPS client, `x-api-key` / `x-team-id` headers, status-to-error mapping, 4 MiB response cap, Tokio runtime check, retry loop | follow redirects, read proxy variables, log header values or bodies, copy credentials into unwiped buffers |
| `src/transport/http_transport_tests.rs` | Tests of `HttpTransport` against a local server | send a request off the machine |
| `src/transport/attempt_failure.rs` | `AttemptFailure`, `Stage`: how far a failed attempt got, the error to report, whether to retry | allow repeating a write that may have reached the API |
| `src/transport/retry_policy.rs` | `RetryPolicy`: attempt limit, exponential backoff with jitter, `Retry-After` | sleep or perform I/O |
| `src/domain/mod.rs` | Module tree and re-exports of the domain area | contain logic |
| `src/domain/api_key.rs` | `ApiKey`: organisation credential, wiped on drop | implement `Display` or serde traits, appear in `Debug` |
| `src/domain/integration_token.rs` | `IntegrationToken`: selects the integration an alert is raised on, wiped on drop | implement serde traits, appear in `Debug` |
| `src/domain/api_error.rs` | `Error`: failure of an API operation | carry a URL, header, or body |
| `src/domain/api_request.rs` | `ApiRequest`, `HttpMethod`: one request, independent of the HTTP library; body wiped on drop | print the body in `Debug` |
| `src/domain/transport.rs` | `Transport`, `ResponseBody`: trait between `lifecycle` and the network | name an HTTP library type |
| `src/domain/alert.rs` | `Alert`: title, optional priority and severity | gain a free-form body or metadata field |
| `src/domain/trigger_outcome.rs` | `TriggerOutcome`: created, joined an open incident, or not created | |
| `src/domain/integration.rs` | `Integration`: token, dashboard name, active state | |
| `src/domain/integration_list.rs` | `IntegrationList`: integrations, skipped count, truncation flag | |
| `src/domain/identifier_error.rs` | `IdentifierError`: why an identifier was rejected | carry the rejected input |
| `src/domain/incident_id.rs` | `IncidentId`: validated value for `/incidents/{id}` paths and `ids` arrays | accept bytes that alter a URL path |
| `src/domain/team_id.rs` | `TeamId`: validated 24-hex value for the `x-team-id` header | accept the team `uid` slug |
| `src/domain/incident_status.rs` | `IncidentStatus`: `NACK` / `ACK` / `RES` wire mapping | map unknown values to a default |
| `src/domain/priority.rs` | `Priority`: `p1`..`p5` wire mapping | |
| `src/domain/severity.rs` | `Severity`: `sev1`..`sev3` wire mapping | |
| `src/domain/spoken_title.rs` | `SpokenTitle`, `SpokenTitleError`: incident title limited to what text-to-speech reads as words | accept punctuation, underscores, or URLs |
| `src/domain/incident.rs` | `Incident`: the used subset of the API's incident object | |
| `src/domain/escalation.rs` | `Escalation`: policy state and time of the next alert step | keep the responders of the current step |
| `src/domain/activity.rs` | `Activity`, `ActivityLog`: activity entries, skipped count, truncation flag | keep member name, email, or phone |

Security constraints that apply to every area:

- Credentials and webhook tokens never appear in `Debug`, `Display`, error messages, or logs.
- Request bodies contain only fields the caller set explicitly; no host, environment, or process data is added.
- Every request has a timeout; retries are bounded. A write is repeated only after a connect failure or HTTP 429.
- `NotCreated` is reported only when the response states it. `NoChange` is reported only after a read found the incident, and carries its state; an unknown identifier is `NotFound`. Any other write response is `Error::AcceptedUnreadable`.
- Responses are decoded only by the private wire structs in `lifecycle/wire`, which read only the fields the crate uses. No public type implements a serde trait. Member names, emails, and phone numbers in responses are dropped at that boundary.
- Wiped on drop: `ApiKey`, `IntegrationToken`, the request body, the `x-api-key` header value, and the response buffer. Not wiped: the internal buffers of hyper, rustls, and serde_json.
- Tests, fixtures, and examples use synthetic identifiers and opaque incident titles. No identifier, token, or name from a real account is committed.

## xtask

Build tooling. Not part of the published crate.

| Module | Responsibility | Must not |
|--------|----------------|----------|
| `src/main.rs` | Subcommand dispatch and help text | contain command logic |
| `src/lint.rs` | Clippy gate `lint-prod`: CI arguments, summary grouped by lint | parse diagnostics by text prefix |
| `src/diagnostic.rs` | JSON model of cargo compiler messages | gate on anything |
| `src/loc_report.rs` | File size report, soft 500 / hard 800 | follow symlinks, fail on one unreadable entry |
