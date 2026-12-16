//! The settings from the environment: one test in a process of its own, as
//! the environment is the whole process's.

use mettr::Mettr;
use std::env;

#[test]
fn settings_come_from_the_environment_unless_given() {
    for name in ["METTR_SECRET_KEY", "METTR_ENABLED", "METTR_ENDPOINT"] {
        env::remove_var(name);
    }
    assert_eq!(
        format!("{:?}", Mettr::from_env()),
        "Mettr { endpoint: \"https://mettr.app\", enabled: false, .. }"
    );

    env::set_var("METTR_SECRET_KEY", "sk_test");
    env::set_var("METTR_ENDPOINT", "https://mettr.test/");
    assert_eq!(
        format!("{:?}", Mettr::from_env()),
        "Mettr { endpoint: \"https://mettr.test\", enabled: true, .. }"
    );

    for (value, enabled) in [("false", false), ("0", false), ("True", true), ("", true)] {
        env::set_var("METTR_ENABLED", value);
        assert_eq!(Mettr::from_env().enabled(), enabled, "{value}");
    }

    env::set_var("METTR_ENABLED", "false");
    assert!(Mettr::builder().enabled(true).build().enabled());
}
