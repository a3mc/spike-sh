//! Response decoding: crate-private wire structs and their conversion into domain types.
//!
//! Owns every rule for reading API responses: field names, which fields are
//! strict and which lenient, per-element skipping in lists, and the response
//! data that is dropped. Public domain types carry no decoding rules. Depends
//! on `domain`.

mod activity_record;
mod escalation_record;
mod incident_record;
mod integration_list_record;
mod integration_record;
mod lenient;
mod value_decoder;

pub use activity_record::ActivityLogRecord;
pub use incident_record::IncidentRecord;
pub use integration_list_record::IntegrationListRecord;
pub use lenient::{Lenient, lenient};
pub use value_decoder::team_id;
