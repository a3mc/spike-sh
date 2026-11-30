# Changelog

All notable changes to this crate are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- `Error::NoChange` carries `status`, the incident state read after an acknowledge or resolve that changed nothing. Breaking: the variant had no fields.
- Acknowledge and resolve send one read request when the API reports no change.

### Fixed

- Acknowledge or resolve with an identifier the API does not know returned `Error::NoChange`, the same result as for an incident already in the requested state. It returns `Error::NotFound`.
- Documentation told callers to read the incident after a trigger failed with `Error::ResponseLost`, which carries no identifier. It describes repeating the trigger with the same title.

## [0.1.0] - 2026-11-30

### Added

- `SpikeClient`: team discovery from the API key, integration listing, trigger, acknowledge, resolve, incident state, and activity log.
- `ClientConfig` and `RetryPolicy`: timeouts and bounded retries with exponential backoff and jitter.
- `Error::ResponseLost` and `Error::AcceptedUnreadable` for writes whose outcome is not confirmed.
- `SpokenTitle`: incident titles restricted to what text-to-speech reads as words.
