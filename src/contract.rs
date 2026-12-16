//! What every mettr SDK shares, from the app's `sdk-contract.json`
//! (`tests/contract.rs` holds the two together).

/// Where mettr runs.
pub const ENDPOINT: &str = "https://mettr.app";

/// The path events go to.
pub const PATH_EVENTS: &str = "/api/v1/events";
/// The path history goes to.
pub const PATH_IMPORT: &str = "/api/v1/import";
/// The path subscriptions go to.
pub const PATH_SUBSCRIPTIONS: &str = "/api/v1/subscriptions";
/// The path notes under the traffic chart go to.
pub const PATH_ANNOTATIONS: &str = "/api/v1/annotations";

/// Events a request may carry.
pub const BATCH: usize = 100;
/// Events a request of history may carry.
pub const IMPORT_BATCH: usize = 1000;
/// Subscriptions a request may carry.
pub const SUBSCRIPTIONS_BATCH: usize = 100;
/// Props an event may have.
pub const MAX_PROPS: usize = 30;
/// The longest text a prop may be, in characters.
pub const MAX_PROP_LENGTH: usize = 500;

/// How long a request waits for mettr.
pub const TIMEOUT_SECONDS: u64 = 3;
