use std::collections::BTreeMap;
use std::time::SystemTime;

use serde::Serialize;
use serde_json::Value;

use crate::place::Place;
use crate::time::utc;

/// The longest referrer mettr takes: a longer one is left out.
const MAX_REFERRER: usize = 8000;

/// A prop's value: a text, a number, a yes or no, or nothing. Made from the
/// usual types, so `prop("plan", "pro")` and `prop("seats", 3)` just work.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Prop(Value);

macro_rules! props {
    ($($from:ty),+) => {$(
        impl From<$from> for Prop {
            fn from(value: $from) -> Self {
                Self(value.into())
            }
        }
    )+};
}

props!(&str, String, bool, i32, i64, u32, u64, usize, f32, f64);

impl<T: Into<Prop>> From<Option<T>> for Prop {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self(Value::Null), Into::into)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Revenue {
    amount: f64,
    currency: String,
}

/// Something that happened, as mettr's [Events API] takes it.
///
/// ```
/// use mettr::Event;
///
/// let event = Event::new("signup").prop("plan", "pro").user_id("42");
/// ```
///
/// [Events API]: https://mettr.app/docs/events-api
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Event {
    #[serde(rename = "type")]
    kind: &'static str,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    referrer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ts: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ip: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    user_agent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    place: Option<Place>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    props: BTreeMap<String, Prop>,
    #[serde(skip_serializing_if = "Option::is_none")]
    revenue: Option<Revenue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_id: Option<String>,
}

impl Event {
    /// An event of your product's own: a sign-up, an export, an upgrade.
    pub fn new(name: impl Into<String>) -> Self {
        Self::of("event", name)
    }

    /// Something that broke: `Event::error("404")`.
    pub fn error(name: impl Into<String>) -> Self {
        Self::of("error", name)
    }

    /// An error you handled, by its type alone: never its message, which
    /// may hold what your users typed.
    pub fn exception<E: std::error::Error>(_error: &E) -> Self {
        Self::error("exception").prop("class", std::any::type_name::<E>())
    }

    /// A payment: an amount in the currency's main unit (49.50), negative
    /// for a refund, and the currency's three letters (`"EUR"`).
    pub fn revenue(name: impl Into<String>, amount: f64, currency: impl Into<String>) -> Self {
        Self {
            revenue: Some(Revenue {
                amount,
                currency: currency.into(),
            }),
            ..Self::of("revenue", name)
        }
    }

    fn of(kind: &'static str, name: impl Into<String>) -> Self {
        Self {
            kind,
            name: name.into(),
            url: None,
            referrer: None,
            ts: None,
            user_id: None,
            ip: None,
            user_agent: None,
            place: None,
            props: BTreeMap::new(),
            revenue: None,
            source_id: None,
        }
    }

    /// A detail of the event: up to 30, each a text of at most 500
    /// characters, a number, a bool or an `Option` of one.
    #[must_use]
    pub fn prop(mut self, name: impl Into<String>, value: impl Into<Prop>) -> Self {
        self.props.insert(name.into(), value.into());
        self
    }

    /// Your own id of the signed-in user.
    #[must_use]
    pub fn user_id(mut self, id: impl ToString) -> Self {
        self.user_id = Some(id.to_string());
        self
    }

    /// The page it happened on, in full.
    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// The page the visitor came from (the request's `Referer`). With an
    /// error, it tells a broken link on your site from a scanner's guess.
    #[must_use]
    pub fn referrer(mut self, referrer: impl Into<String>) -> Self {
        self.referrer = Some(referrer.into()).filter(|url| url.chars().count() <= MAX_REFERRER);
        self
    }

    /// The visitor's address: not your proxy's. mettr reads the place from
    /// it, tells visitors apart by it, and keeps nothing of it.
    #[must_use]
    pub fn ip(mut self, ip: impl ToString) -> Self {
        self.ip = Some(ip.to_string());
        self
    }

    /// The visitor's browser (the request's `User-Agent`).
    #[must_use]
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = Some(user_agent.into());
        self
    }

    /// Where the visitor is, when you know better than the address says;
    /// otherwise mettr finds it by the address.
    #[must_use]
    pub fn place(mut self, place: Place) -> Self {
        self.place = Some(place);
        self
    }

    /// When it happened, if not now: at most 7 days ago, further back only
    /// through [`Mettr::import`](crate::Mettr::import).
    #[must_use]
    pub fn at(mut self, at: impl Into<SystemTime>) -> Self {
        self.ts = Some(utc(at.into()));
        self
    }

    /// The source's own id of it, for [`Mettr::import`](crate::Mettr::import)
    /// alone: a second run adds nothing.
    #[must_use]
    pub fn source_id(mut self, id: impl ToString) -> Self {
        self.source_id = Some(id.to_string());
        self
    }
}
