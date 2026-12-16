use std::time::SystemTime;

use serde::Serialize;

use crate::time::utc;

/// How a subscription stands. Active and past due ones count in MRR.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Paid for.
    Active,
    /// In a free trial.
    Trialing,
    /// A payment failed and is tried again.
    PastDue,
    /// On hold, not billed.
    Paused,
    /// Over.
    Canceled,
}

/// What a subscription is billed by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Interval {
    /// Each day.
    Day,
    /// Each week.
    Week,
    /// Each month.
    Month,
    /// Each year.
    Year,
}

/// A subscription of your own billing, as it is now. Billed monthly unless
/// [`every`](Self::every) says otherwise.
///
/// ```
/// use mettr::{Interval, Status, Subscription};
///
/// let subscription = Subscription::new("sub_1", Status::Active, 190.0, "USD")
///     .every(1, Interval::Year)
///     .user_id("42")
///     .plan("Pro");
/// ```
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Subscription {
    id: String,
    status: Status,
    amount: f64,
    currency: String,
    interval: Interval,
    interval_count: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plan: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    started_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    canceled_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    changed_at: Option<String>,
}

impl Subscription {
    /// A subscription by your billing's id, with what it bills each cycle
    /// before tax, in the currency's main unit (19.00).
    pub fn new(
        id: impl ToString,
        status: Status,
        amount: f64,
        currency: impl Into<String>,
    ) -> Self {
        Self {
            id: id.to_string(),
            status,
            amount,
            currency: currency.into(),
            interval: Interval::Month,
            interval_count: 1,
            user_id: None,
            plan: None,
            started_at: None,
            canceled_at: None,
            changed_at: None,
        }
    }

    /// How often it is billed: `every(3, Interval::Month)` is each quarter.
    #[must_use]
    pub fn every(mut self, count: u32, interval: Interval) -> Self {
        self.interval = interval;
        self.interval_count = count;
        self
    }

    /// Your own id of its user.
    #[must_use]
    pub fn user_id(mut self, id: impl ToString) -> Self {
        self.user_id = Some(id.to_string());
        self
    }

    /// The plan's name.
    #[must_use]
    pub fn plan(mut self, plan: impl Into<String>) -> Self {
        self.plan = Some(plan.into());
        self
    }

    /// When it began.
    #[must_use]
    pub fn started_at(mut self, at: impl Into<SystemTime>) -> Self {
        self.started_at = Some(utc(at.into()));
        self
    }

    /// When it stopped paying.
    #[must_use]
    pub fn canceled_at(mut self, at: impl Into<SystemTime>) -> Self {
        self.canceled_at = Some(utc(at.into()));
        self
    }

    /// When it became as sent, if not now.
    #[must_use]
    pub fn changed_at(mut self, at: impl Into<SystemTime>) -> Self {
        self.changed_at = Some(utc(at.into()));
        self
    }
}
