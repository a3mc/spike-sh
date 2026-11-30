<p align="center">
  <img src="https://raw.githubusercontent.com/a3mc/spike-sh/main/assets/repo_header.png" alt="spike-sh">
</p>

<p align="center">
  <a href="https://crates.io/crates/spike-sh"><img src="https://img.shields.io/crates/v/spike-sh.svg" alt="crates.io"></a>
  <a href="https://docs.rs/spike-sh"><img src="https://docs.rs/spike-sh/badge.svg" alt="docs.rs"></a>
</p>

Async Rust client for the [Spike.sh](https://spike.sh) incident API. It triggers an incident, acknowledges it, resolves it, and reads its state and activity log.

The crate is written for monitoring daemons that page on-call engineers. It covers the incident lifecycle only. Status pages, subscribers, schedules, and escalation-policy editing are out of scope.

## Usage

```rust
use spike_sh::{Alert, ApiKey, ClientConfig, SpikeClient, SpokenTitle, TriggerOutcome};

async fn page() -> Result<(), Box<dyn std::error::Error>> {
    let key = ApiKey::new(std::env::var("SPIKE_API_KEY")?)?;
    let client = SpikeClient::connect(key, &ClientConfig::default()).await?;

    let integrations = client.integrations().await?;
    let integration = integrations
        .items()
        .iter()
        .find(|integration| integration.is_active())
        .ok_or("no active integration")?;

    let alert = Alert::new(SpokenTitle::new("Node seven offline")?);
    match client.trigger(integration.token(), &alert).await? {
        TriggerOutcome::Created(incident) | TriggerOutcome::JoinedOpenIncident(incident) => {
            let state = client.incident(incident.id()).await?;
            println!("{:?}", state.status());
            client.resolve(incident.id()).await?;
        }
        _ => return Err("the API accepted the request and opened no incident".into()),
    }
    Ok(())
}
```

`SpikeClient::connect` needs the API key only and finds the team through the API. A key that sees several teams returns `Error::AmbiguousTeam`; use `SpikeClient::with_team` in that case.

## Behaviour

- **Runtime.** Tokio 1.x with the IO and time drivers. A call outside a Tokio runtime returns `Error::NoRuntime`.
- **Timeouts.** 10 s per attempt and 3 s to connect by default, set through `ClientConfig`.
- **Retries.** At most 4 attempts by default, with exponential backoff and jitter. Reads are repeated after any transient failure. A trigger, acknowledge, or resolve is repeated only after a connect failure or HTTP 429, when the API cannot have processed it.
- **Uncertain writes.** A write whose response was lost returns `Error::ResponseLost`. A write the API accepted with an unreadable response returns `Error::AcceptedUnreadable`. In both cases the write may have been applied.
    - Acknowledge or resolve: read the incident, then repeat the call when its state is not the one requested.
    - Trigger: `ResponseLost` carries no incident identifier. Trigger again with the same title. Spike.sh documents that a title matching an open incident on the integration is attached to that incident; the call then returns `TriggerOutcome::JoinedOpenIncident` with the incident.
- **No silent no-ops.** `TriggerOutcome::NotCreated` is returned only when the response states it. An acknowledge or resolve that changed nothing reads the incident: `Error::NoChange { status }` carries the state found, and an identifier the API does not know returns `Error::NotFound`.
- **Bounded responses.** A response over 4 MiB returns `Error::ResponseTooLarge`.
- **Titles.** The phone call reads the service name, the integration name, and the incident title through text-to-speech. `SpokenTitle` accepts ASCII letters, digits, and single spaces, up to 80 bytes, so the title is read as words.
- **Delivery.** The activity log reports an alert as `sent` when Spike.sh dispatched it. That is not proof that it reached a person. An acknowledgement by a member is.

## Security

- HTTPS only. Redirects are not followed, and proxy variables in the environment are ignored.
- The API key and integration tokens are absent from `Debug` output, error messages, and logs, and are wiped from the crate's buffers on drop.
- A trigger sends the integration token, the title, and the optional priority and severity. `Alert` has no free-form body or metadata field.
- Response decoding keeps only the fields the crate uses. Member names, email addresses, and phone numbers that the API embeds in responses are dropped.
- Spike.sh stores the trigger request body, integration token included, in the incident's metadata.

## Development

Minimum supported Rust version: 1.88.

```bash
cargo fmt --all
cargo xtask lint-prod
cargo test --workspace
```

`tests/live_read_only.rs` runs `GET` requests against the production API. It is ignored by default and needs `SPIKE_API_KEY`.

Module map: [ARCHITECTURE.md](ARCHITECTURE.md).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
