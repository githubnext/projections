//! The Engine's boundary, and the only place it reads or writes JSON: strict
//! parsing within size limits, reading extractions and comparisons into the
//! typed model ([`crate::model`]) once, writing the model back, canonical
//! bytes and digests (which the protocol defines over JSON), and the request
//! ABI. The core works on the model alone.

mod api;
mod attribution;
mod comparison;
mod datum;
mod encode;
mod epoch;
mod extraction;
mod facts;
pub(crate) mod fields;
mod items;
mod json;
mod messages;
mod presentation;
mod request;
mod revision;
mod volatile;

pub use api::{
    Generated, basis_digest, canonical, canonicalize, check_comparison, content, content_value, count_changes, generated_values, normalize,
    parse_json, semantic, validate_comparison, vary,
};
pub use attribution::{attribution, attribution_json};
pub(crate) use epoch::{of as epoch_of, read as epoch};
pub(crate) use fields::{choice, object};
pub use json::DeferredJson;
pub use messages::{message_args, message_catalog, message_json};
pub use request::{diagnostic_response, handle};
pub use revision::revision;
