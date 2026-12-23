//! The client against an HTTP server of the test's own.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use mettr::{Annotation, Error, Event, Interval, Mettr, Place, Status, Subscription};
use serde_json::{json, Value};

const NEVER: Duration = Duration::from_secs(3600);

#[derive(Clone, Debug)]
struct Request {
    line: String,
    headers: Vec<String>,
    body: Value,
}

/// A server that keeps what it is sent and answers each with the next of
/// the statuses (the last one from then on), after a pause.
struct Server {
    address: String,
    requests: Arc<Mutex<Vec<Request>>>,
}

impl Server {
    fn new(statuses: &'static [u16]) -> Self {
        Self::slow(statuses, Duration::ZERO)
    }

    fn slow(statuses: &'static [u16], pause: Duration) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let requests: Arc<Mutex<Vec<Request>>> = Arc::default();
        let kept = Arc::clone(&requests);

        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut reader = BufReader::new(stream.unwrap());
                let mut lines = Vec::new();
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line.trim().is_empty() {
                        break;
                    }
                    lines.push(line.trim().to_owned());
                }
                if lines.is_empty() {
                    continue;
                }
                let length = lines
                    .iter()
                    .find_map(|line| {
                        line.to_lowercase()
                            .strip_prefix("content-length: ")
                            .map(|length| length.parse().unwrap())
                    })
                    .unwrap_or(0);
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                thread::sleep(pause);

                let mut requests = kept.lock().unwrap();
                let status = statuses[requests.len().min(statuses.len() - 1)];
                requests.push(Request {
                    line: lines.remove(0),
                    headers: lines,
                    body: serde_json::from_slice(&body).unwrap_or(Value::Null),
                });
                drop(requests);
                let _ = write!(
                    reader.get_mut(),
                    "HTTP/1.1 {status} x\r\nLocation: /elsewhere\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
            }
        });

        Self { address, requests }
    }

    fn client(&self) -> mettr::Builder {
        Mettr::builder()
            .secret_key("sk_test")
            .endpoint(format!("{}/", self.address))
            .flush_interval(NEVER)
    }

    fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }

    /// The requests, once there are as many.
    fn wait(&self, count: usize) -> Vec<Request> {
        let until = Instant::now() + Duration::from_secs(10);
        while self.requests().len() < count {
            assert!(Instant::now() < until, "{:?}", self.requests());
            thread::sleep(Duration::from_millis(5));
        }
        self.requests()
    }
}

/// Errors told to `on_error`, and the function that tells them.
#[allow(clippy::type_complexity)]
fn told() -> (Arc<Mutex<Vec<Error>>>, impl Fn(&Error) + Send + Sync) {
    let errors: Arc<Mutex<Vec<Error>>> = Arc::default();
    let kept = Arc::clone(&errors);
    (errors, move |error: &Error| {
        kept.lock().unwrap().push(error.clone());
    })
}

#[test]
fn events_go_with_the_key_in_the_apis_words() {
    let server = Server::new(&[202]);
    let mettr = server.client().build();
    let failure = "x".parse::<i32>().unwrap_err();

    mettr.event(
        Event::new("signup")
            .prop("plan", "pro")
            .prop("seats", 3)
            .prop("share", 0.5)
            .prop("trial", false)
            .prop("coupon", None::<String>)
            .prop("source", Some("ad"))
            .user_id(42)
            .url("https://example.com/join")
            .ip("203.0.113.7")
            .user_agent("Browser")
            .place(
                Place::new("UA")
                    .region("Kyiv City")
                    .region_code("30")
                    .city("Kyiv")
                    .at(50.45, 30.52)
                    .timezone("Europe/Kyiv"),
            )
            .at(UNIX_EPOCH + Duration::from_secs(1_796_746_408)),
    );
    mettr.event(Event::revenue("order", -49.5, "EUR"));
    mettr.event(Event::error("404").referrer("https://example.com/"));
    mettr.event(Event::error("404").referrer("x".repeat(8001)));
    mettr.event(Event::exception(&failure));
    assert_eq!(mettr.flush(), Ok(()));

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].line, "POST /api/v1/events HTTP/1.1");
    let headers = requests[0].headers.join("\n").to_lowercase();
    assert!(headers.contains("authorization: bearer sk_test"));
    assert!(headers.contains("content-type: application/json"));
    assert!(headers.contains("user-agent: mettr-rust/"));
    assert_eq!(
        requests[0].body,
        json!({"events": [
            {
                "type": "event",
                "name": "signup",
                "props": {"plan": "pro", "seats": 3, "share": 0.5, "trial": false, "coupon": null, "source": "ad"},
                "user_id": "42",
                "url": "https://example.com/join",
                "ip": "203.0.113.7",
                "user_agent": "Browser",
                "place": {"country": "UA", "region": "Kyiv City", "region_code": "30", "city": "Kyiv", "lat": 50.45, "lon": 30.52, "timezone": "Europe/Kyiv"},
                "ts": "2026-12-08T16:13:28Z",
            },
            {"type": "revenue", "name": "order", "revenue": {"amount": -49.5, "currency": "EUR"}},
            {"type": "error", "name": "404", "referrer": "https://example.com/"},
            {"type": "error", "name": "404"},
            {"type": "error", "name": "exception", "props": {"class": "core::num::error::ParseIntError"}},
        ]})
    );
}

#[test]
fn subscriptions_go_to_their_own_path() {
    let server = Server::new(&[200]);
    let mettr = server.client().build();
    let at = UNIX_EPOCH + Duration::from_secs(951_782_400);

    mettr.subscription(Subscription::new("sub_1", Status::PastDue, 19.0, "USD"));
    mettr.subscription(
        Subscription::new(2, Status::Canceled, 190.0, "USD")
            .every(3, Interval::Year)
            .user_id(42)
            .plan("Pro")
            .started_at(at)
            .canceled_at(at)
            .changed_at(at),
    );
    assert_eq!(mettr.flush(), Ok(()));

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].line, "POST /api/v1/subscriptions HTTP/1.1");
    assert_eq!(
        requests[0].body,
        json!({"subscriptions": [
            {"id": "sub_1", "status": "past_due", "amount": 19.0, "currency": "USD", "interval": "month", "interval_count": 1},
            {
                "id": "2", "status": "canceled", "amount": 190.0, "currency": "USD", "interval": "year", "interval_count": 3,
                "user_id": "42", "plan": "Pro",
                "started_at": "2000-02-29T00:00:00Z", "canceled_at": "2000-02-29T00:00:00Z", "changed_at": "2000-02-29T00:00:00Z",
            },
        ]})
    );
}

#[test]
fn events_go_together_after_a_moment_and_at_once_when_a_batch_is_full() {
    let server = Server::new(&[202]);
    let mettr = server
        .client()
        .flush_interval(Duration::from_millis(100))
        .build();
    mettr.event(Event::new("one"));
    mettr.event(Event::new("two"));
    let requests = server.wait(1);
    assert_eq!(requests[0].body["events"].as_array().unwrap().len(), 2);

    let server = Server::new(&[202]);
    let mettr = server.client().build();
    for _ in 0..100 {
        mettr.event(Event::new("many"));
    }
    let requests = server.wait(1);
    assert_eq!(requests[0].body["events"].as_array().unwrap().len(), 100);
}

#[test]
fn the_last_clone_dropped_sends_what_is_left() {
    let server = Server::new(&[202]);
    let mettr = server.client().build();
    let clone = mettr.clone();

    thread::spawn(move || clone.event(Event::new("from a clone")))
        .join()
        .unwrap();
    assert!(server.requests().is_empty());

    drop(mettr);
    assert_eq!(server.requests().len(), 1);
}

#[test]
fn a_flush_waits_for_a_batch_already_on_its_way() {
    let server = Server::slow(&[202], Duration::from_millis(200));
    let mettr = server.client().flush_interval(Duration::ZERO).build();

    mettr.event(Event::new("first"));
    thread::sleep(Duration::from_millis(100));
    mettr.event(Event::new("second"));
    assert_eq!(mettr.flush(), Ok(()));

    let names: Vec<_> = server
        .requests()
        .iter()
        .map(|request| request.body["events"][0]["name"].clone())
        .collect();
    assert_eq!(names, ["first", "second"]);
}

#[test]
fn a_refused_batch_is_told_and_the_rest_still_go() {
    let server = Server::new(&[302, 202]);
    let (errors, tell) = told();
    let mettr = server.client().on_error(tell).build();
    let refused = Error::Refused(302, "/api/v1/import");

    let history: Vec<_> = (0..1001)
        .map(|id| Event::new("signup").at(UNIX_EPOCH).source_id(id))
        .collect();
    assert_eq!(mettr.import(&history), Err(refused.clone()));

    // The redirect was not followed: the key stays with mettr.
    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].line, "POST /api/v1/import HTTP/1.1");
    assert_eq!(
        requests[1].body,
        json!({"events": [{"type": "event", "name": "signup", "ts": "1970-01-01T00:00:00Z", "source_id": "1000"}]})
    );
    assert_eq!(refused.to_string(), "mettr answered 302 on /api/v1/import");
    assert_eq!(*errors.lock().unwrap(), [refused]);
}

#[test]
fn a_change_is_noted() {
    let server = Server::new(&[201]);
    let mettr = server.client().build();

    let note = Annotation::new("Deployed v2.4");
    assert_eq!(mettr.annotation(&note), Ok(()));
    let note = note.url("https://example.com/v2.4").at(UNIX_EPOCH);
    assert_eq!(mettr.annotation(&note), Ok(()));

    let requests = server.requests();
    assert_eq!(requests[0].line, "POST /api/v1/annotations HTTP/1.1");
    assert_eq!(requests[0].body, json!({"title": "Deployed v2.4"}));
    assert_eq!(
        requests[1].body,
        json!({"title": "Deployed v2.4", "url": "https://example.com/v2.4", "ts": "1970-01-01T00:00:00Z"})
    );
}

#[test]
fn a_failure_no_one_listens_to_is_only_answered() {
    let server = Server::new(&[422]);
    let mettr = server.client().build();

    mettr.event(Event::new("signup"));

    assert_eq!(mettr.flush(), Err(Error::Refused(422, "/api/v1/events")));
}

#[test]
fn mettr_away_never_breaks_the_app() {
    // Takes the connection and never answers.
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let mettr = Mettr::builder()
        .secret_key("sk_test")
        .endpoint(format!("http://{}", silent.local_addr().unwrap()))
        .timeout(Duration::from_millis(50))
        .flush_interval(Duration::ZERO)
        .on_error(|_| panic!("the app's own"))
        .build();

    let away = Error::Unreachable("/api/v1/annotations");
    assert_eq!(mettr.annotation(&Annotation::new("x")), Err(away.clone()));
    assert_eq!(
        away.to_string(),
        "mettr could not be reached on /api/v1/annotations"
    );
    mettr.event(Event::new("one"));
    mettr.event(Event::new("two"));
    let _ = mettr.flush();
    drop(mettr);
}

#[test]
fn no_more_than_ten_thousand_wait() {
    let server = Server::slow(&[202], Duration::from_millis(300));
    let (errors, tell) = told();
    let mettr = server
        .client()
        .flush_interval(Duration::ZERO)
        .on_error(tell)
        .build();

    mettr.subscription(Subscription::new(1, Status::Active, 1.0, "USD"));
    // Once the thread is busy sending that one.
    thread::sleep(Duration::from_millis(150));
    for id in 0..=10_000 {
        mettr.subscription(Subscription::new(id, Status::Active, 1.0, "USD"));
    }

    assert_eq!(*errors.lock().unwrap(), [Error::Full]);
    assert_eq!(
        Error::Full.to_string(),
        "too many events wait for mettr: one was dropped"
    );
    // Not sent one slow batch at a time while the test waits.
    std::mem::forget(mettr);
}

#[test]
fn without_a_key_or_turned_off_nothing_is_sent() {
    let server = Server::new(&[202]);

    for builder in [
        server.client().enabled(false),
        server.client().secret_key(""),
    ] {
        let mettr = builder.build();
        mettr.event(Event::new("signup"));
        assert!(!mettr.enabled());
        assert_eq!(mettr.flush(), Ok(()));
        assert_eq!(mettr.annotation(&Annotation::new("x")), Err(Error::Off));
    }

    assert!(server.requests().is_empty());
    assert_eq!(
        Error::Off.to_string(),
        "mettr is off: no secret key, or METTR_ENABLED is false"
    );
}

#[test]
fn the_key_is_never_printed() {
    let mettr = Mettr::builder()
        .secret_key("sk_test")
        .endpoint("http://127.0.0.1:1")
        .build();

    assert_eq!(
        format!("{mettr:?}"),
        "Mettr { endpoint: \"http://127.0.0.1:1\", enabled: true, .. }"
    );
}
