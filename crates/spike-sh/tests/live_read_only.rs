//! Read-only run against the production API.
//!
//! Ignored by default. Sends `GET` requests only: no incident is created,
//! acknowledged, or resolved, and nobody is paged. Prints counts and states,
//! never tokens or identifiers.
//!
//! ```text
//! SPIKE_API_KEY=... SPIKE_TEST_INCIDENT=<counter id> \
//!     cargo test -p spike-sh --test live_read_only -- --ignored --nocapture
//! ```

use std::env;

use spike_sh::{ApiKey, ClientConfig, IncidentId, SpikeClient};

#[tokio::test]
#[ignore = "contacts the production API; needs SPIKE_API_KEY"]
async fn reads_account_and_one_incident() {
    let key = env::var("SPIKE_API_KEY").expect("SPIKE_API_KEY is not set");
    let client = SpikeClient::connect(ApiKey::new(key).unwrap(), &ClientConfig::default())
        .await
        .expect("team discovery failed");

    let integrations = client
        .integrations()
        .await
        .expect("integration listing failed");
    println!(
        "integrations: {} listed, {} skipped, truncated: {}",
        integrations.items().len(),
        integrations.skipped(),
        integrations.is_truncated()
    );
    assert_ne!(integrations.items().len(), 0);
    assert_eq!(integrations.skipped(), 0);

    let Ok(id) = env::var("SPIKE_TEST_INCIDENT") else {
        println!("SPIKE_TEST_INCIDENT is not set; incident checks skipped");
        return;
    };
    let id = IncidentId::new(id).unwrap();

    let incident = client.incident(&id).await.expect("incident query failed");
    println!(
        "incident: status {:?}, title present: {}, escalation: {:?}",
        incident.status(),
        incident.title().is_some(),
        incident
            .escalation()
            .and_then(|escalation| escalation.status())
    );
    assert_eq!(incident.id(), &id);

    let log = client.activity(&id).await.expect("activity query failed");
    println!(
        "activity: {} entries, {} skipped, {} alerts, truncated: {}",
        log.entries().len(),
        log.skipped(),
        log.alerts().count(),
        log.is_truncated()
    );
    assert_ne!(log.entries().len(), 0);
    assert_eq!(log.skipped(), 0);
}
