//! Holds the crate to the contract every mettr SDK shares.

use mettr::{contract, Interval, Status};
use serde_json::{json, Value};

#[test]
fn the_shared_contract() {
    let shared: Value = serde_json::from_str(include_str!("../sdk-contract.json")).unwrap();

    assert_eq!(shared["endpoint"], contract::ENDPOINT);
    assert_eq!(shared["paths"]["events"], contract::PATH_EVENTS);
    assert_eq!(shared["paths"]["import"], contract::PATH_IMPORT);
    assert_eq!(
        shared["paths"]["subscriptions"],
        contract::PATH_SUBSCRIPTIONS
    );
    assert_eq!(shared["paths"]["annotations"], contract::PATH_ANNOTATIONS);
    assert_eq!(
        shared["limits"],
        json!({
            "batch": contract::BATCH,
            "import_batch": contract::IMPORT_BATCH,
            "subscriptions_batch": contract::SUBSCRIPTIONS_BATCH,
            "props": contract::MAX_PROPS,
            "prop_length": contract::MAX_PROP_LENGTH,
        })
    );
    assert_eq!(shared["timeout_seconds"], contract::TIMEOUT_SECONDS);
    assert_eq!(
        shared["subscription"],
        json!({
            "statuses": [Status::Active, Status::Trialing, Status::PastDue, Status::Paused, Status::Canceled],
            "intervals": [Interval::Day, Interval::Week, Interval::Month, Interval::Year],
        })
    );
}
