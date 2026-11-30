//! Public entry: the client handle and its configuration.
//!
//! Composes the HTTPS transport with the lifecycle operations. Builds no
//! HTTP requests and parses no response bodies. Depends on `lifecycle`,
//! `domain`, and, as the composition root, `transport`.

mod client_config;
mod spike_client;

pub use client_config::ClientConfig;
pub use spike_client::SpikeClient;
