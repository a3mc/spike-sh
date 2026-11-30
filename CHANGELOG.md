# Changelog

All notable changes to this crate are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `SpikeClient`: team discovery from the API key, integration listing, trigger, acknowledge, resolve, incident state, and activity log.
- `ClientConfig` and `RetryPolicy`: timeouts and bounded retries with exponential backoff and jitter.
- `Error::ResponseLost` and `Error::AcceptedUnreadable` for writes whose outcome is not confirmed.
- `SpokenTitle`: incident titles restricted to what text-to-speech reads as words.
