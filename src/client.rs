use std::env;
use std::fmt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};

use crate::contract::{
    BATCH, ENDPOINT, IMPORT_BATCH, PATH_ANNOTATIONS, PATH_EVENTS, PATH_IMPORT, PATH_SUBSCRIPTIONS,
    SUBSCRIPTIONS_BATCH, TIMEOUT_SECONDS,
};
use crate::{Annotation, Error, Event, Subscription};

/// How many events and subscriptions wait at most while a batch is on its
/// way.
const WAITING: usize = 10_000;

type OnError = Box<dyn Fn(&Error) + Send + Sync>;

/// The client's settings: what is not set comes from the environment
/// (`METTR_SECRET_KEY`, `METTR_ENABLED`, `METTR_ENDPOINT`), then the
/// defaults. Made by [`Mettr::builder`].
#[derive(Default)]
#[must_use]
pub struct Builder {
    secret_key: Option<String>,
    endpoint: Option<String>,
    enabled: Option<bool>,
    timeout: Option<Duration>,
    flush_interval: Option<Duration>,
    on_error: Option<OnError>,
}

impl Builder {
    /// The site's secret key. Keep it on the server.
    pub fn secret_key(mut self, key: impl Into<String>) -> Self {
        self.secret_key = Some(key.into());
        self
    }

    /// Where mettr runs, `https://mettr.app` by default.
    pub fn endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint = Some(endpoint.into());
        self
    }

    /// Whether anything is sent: by default once there is a key.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = Some(enabled);
        self
    }

    /// How long each request waits for mettr, 3 seconds by default.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// How long events wait to go together, 1 second by default.
    pub fn flush_interval(mut self, interval: Duration) -> Self {
        self.flush_interval = Some(interval);
        self
    }

    /// Told of each batch sent in the background that did not arrive.
    pub fn on_error(mut self, tell: impl Fn(&Error) + Send + Sync + 'static) -> Self {
        self.on_error = Some(Box::new(tell));
        self
    }

    /// The client, with its background thread unless it is off.
    pub fn build(self) -> Mettr {
        let secret_key = self
            .secret_key
            .or_else(|| variable("METTR_SECRET_KEY"))
            .unwrap_or_default();
        let told = variable("METTR_ENABLED")
            .map(|value| ["1", "true", "yes", "on"].contains(&value.to_ascii_lowercase().as_str()));
        let enabled = !secret_key.is_empty() && self.enabled.or(told).unwrap_or(true);
        let endpoint = self
            .endpoint
            .or_else(|| variable("METTR_ENDPOINT"))
            .unwrap_or_else(|| ENDPOINT.to_owned());
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(
                self.timeout.unwrap_or(Duration::from_secs(TIMEOUT_SECONDS)),
            ))
            // The key stays with mettr: a redirect is answered as its status.
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .user_agent(concat!("mettr-rust/", env!("CARGO_PKG_VERSION")))
            .build()
            .new_agent();

        let shared = Arc::new(Shared {
            secret_key,
            endpoint: endpoint.trim_end_matches('/').to_owned(),
            enabled,
            flush_interval: self.flush_interval.unwrap_or(Duration::from_secs(1)),
            on_error: self.on_error,
            agent,
            queue: Mutex::default(),
            changed: Condvar::new(),
        });
        // Without its thread (the system has none left), events go on flush
        // and when the client is dropped.
        let worker = enabled.then(|| Arc::clone(&shared)).and_then(|shared| {
            thread::Builder::new()
                .name("mettr".to_owned())
                .spawn(move || shared.work())
                .ok()
        });

        Mettr(Arc::new(Handle { shared, worker }))
    }
}

/// A variable of the environment, an empty one read as none.
fn variable(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

/// Sends your app's events to mettr.
///
/// [`event`](Self::event) and [`subscription`](Self::subscription) only
/// queue: a thread of the client's own sends them in batches, so a request
/// never waits, in async code and out of it. Make one client and clone it
/// (clones share the queue); the last one dropped sends what is left.
#[derive(Clone)]
pub struct Mettr(Arc<Handle>);

impl Mettr {
    /// A client with its settings from the environment; off, and quiet,
    /// while `METTR_SECRET_KEY` is not set.
    pub fn from_env() -> Self {
        Self::builder().build()
    }

    /// A client with settings of your own.
    pub fn builder() -> Builder {
        Builder::default()
    }

    /// Whether anything is sent.
    pub fn enabled(&self) -> bool {
        self.0.shared.enabled
    }

    /// Queues an event.
    ///
    /// ```
    /// use mettr::{Event, Mettr};
    ///
    /// let mettr = Mettr::from_env();
    /// mettr.event(Event::new("signup").prop("plan", "pro").user_id("42"));
    /// ```
    pub fn event(&self, event: Event) {
        self.0.shared.add(Item::Event(Box::new(event)));
    }

    /// Queues a subscription of your own billing (anything mettr does not
    /// read itself), as it is now: send it whenever it changes, and every
    /// one once for the history.
    pub fn subscription(&self, subscription: Subscription) {
        self.0.shared.add(Item::Subscription(subscription));
    }

    /// Sends what is queued and waits for it. Answers the first failure.
    ///
    /// This blocks: in async code, call it from `spawn_blocking`. A client
    /// in a `static` is never dropped, so flush before your program ends.
    pub fn flush(&self) -> Result<(), Error> {
        self.0.shared.drain()
    }

    /// Sends history ([Import API]), in batches of 1,000, and waits: each
    /// event with its [`at`](Event::at) and [`source_id`](Event::source_id),
    /// so a second run adds nothing. Every batch is sent, even after one
    /// fails; answers the first failure.
    ///
    /// This blocks: in async code, call it from `spawn_blocking`.
    ///
    /// [Import API]: https://mettr.app/docs/import-api
    pub fn import(&self, events: &[Event]) -> Result<(), Error> {
        self.0
            .shared
            .batches(PATH_IMPORT, "events", events, IMPORT_BATCH)
    }

    /// Notes a change under the traffic chart, and waits.
    ///
    /// This blocks: in async code, call it from `spawn_blocking`.
    pub fn annotation(&self, annotation: &Annotation) -> Result<(), Error> {
        self.0.shared.post(PATH_ANNOTATIONS, &json!(annotation))
    }
}

impl fmt::Debug for Mettr {
    /// Without the key.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mettr")
            .field("endpoint", &self.0.shared.endpoint)
            .field("enabled", &self.enabled())
            .finish_non_exhaustive()
    }
}

/// What the clones share; dropped with the last of them.
struct Handle {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.shared.queue().closed = true;
        self.shared.changed.notify_all();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        // What is left when there was no thread; its failures are told.
        let _ = self.shared.drain();
    }
}

enum Item {
    Event(Box<Event>),
    Subscription(Subscription),
}

#[derive(Default)]
struct Queue {
    events: Vec<Event>,
    subscriptions: Vec<Subscription>,
    /// Someone is sending: one at a time, so batches keep their order.
    sending: bool,
    closed: bool,
}

impl Queue {
    fn is_empty(&self) -> bool {
        self.events.is_empty() && self.subscriptions.is_empty()
    }
}

struct Shared {
    secret_key: String,
    endpoint: String,
    enabled: bool,
    flush_interval: Duration,
    on_error: Option<OnError>,
    agent: ureq::Agent,
    queue: Mutex<Queue>,
    changed: Condvar,
}

impl Shared {
    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, item: Item) {
        if !self.enabled {
            return;
        }

        let mut queue = self.queue();
        let full = queue.events.len() + queue.subscriptions.len() >= WAITING;
        match item {
            _ if full => {}
            Item::Event(event) => queue.events.push(*event),
            Item::Subscription(subscription) => queue.subscriptions.push(subscription),
        }
        drop(queue);

        if full {
            self.tell(&Error::Full);
        }
        self.changed.notify_all();
    }

    /// The thread: waits for something to send, lets more join it for a
    /// moment (unless a batch is full or the client is going), and sends.
    fn work(&self) {
        loop {
            let mut queue = self
                .changed
                .wait_while(self.queue(), |queue| queue.is_empty() && !queue.closed)
                .unwrap_or_else(PoisonError::into_inner);
            let until = Instant::now() + self.flush_interval;

            while !queue.closed && !queue.is_empty() && queue.events.len() < BATCH {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                queue = self
                    .changed
                    .wait_timeout(queue, left)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }

            let closed = queue.closed;
            drop(queue);
            let _ = self.drain();
            if closed {
                return;
            }
        }
    }

    /// Sends what is queued now, after whoever is sending already.
    fn drain(&self) -> Result<(), Error> {
        let mut queue = self
            .changed
            .wait_while(self.queue(), |queue| queue.sending)
            .unwrap_or_else(PoisonError::into_inner);
        if queue.is_empty() {
            return Ok(());
        }
        let events = std::mem::take(&mut queue.events);
        let subscriptions = std::mem::take(&mut queue.subscriptions);
        queue.sending = true;
        drop(queue);

        let sent = self.batches(PATH_EVENTS, "events", &events, BATCH);
        let sent = sent.and(self.batches(
            PATH_SUBSCRIPTIONS,
            "subscriptions",
            &subscriptions,
            SUBSCRIPTIONS_BATCH,
        ));

        self.queue().sending = false;
        self.changed.notify_all();

        sent
    }

    /// Every batch, even after one fails: each failure is told, the first
    /// answered.
    fn batches<T: Serialize>(
        &self,
        path: &'static str,
        key: &'static str,
        items: &[T],
        size: usize,
    ) -> Result<(), Error> {
        let mut sent = Ok(());
        for batch in items.chunks(size) {
            sent = sent.and(self.post(path, &json!({ key: batch })));
        }
        sent
    }

    fn post(&self, path: &'static str, body: &Value) -> Result<(), Error> {
        if !self.enabled {
            return Err(Error::Off);
        }

        let answer = self
            .agent
            .post(format!("{}{path}", self.endpoint))
            .header("Authorization", format!("Bearer {}", self.secret_key))
            .header("Accept", "application/json")
            .content_type("application/json")
            .send(body.to_string());
        let sent = match answer {
            Ok(answer) if answer.status().is_success() => Ok(()),
            Ok(answer) => Err(Error::Refused(answer.status().as_u16(), path)),
            Err(_) => Err(Error::Unreachable(path)),
        };

        sent.inspect_err(|error| self.tell(error))
    }

    /// A panic of the app's own `on_error` stops nothing here.
    fn tell(&self, error: &Error) {
        if let Some(tell) = &self.on_error {
            let _ = catch_unwind(AssertUnwindSafe(|| tell(error)));
        }
    }
}
