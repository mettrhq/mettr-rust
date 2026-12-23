# mettr for Rust

Live analytics for websites and SaaS products: who is on your site right
now, what they do, where they came from and what broke, with no delay.
This crate sends a Rust app's side of it to [mettr](https://mettr.app):
your product's own events, errors, payments and subscriptions.

```bash
cargo add mettr
```

Rust 1.85 or later. It works in Axum, Actix Web, Rocket, a worker or a
command-line tool, with async and without: events are queued and sent by a
thread of the client's own, so a request never waits on mettr.

## Use

Put the site's secret key (mettr, the site's settings, Tracking) in
`METTR_SECRET_KEY`, on the server only, and make one client:

```rust
use mettr::{Event, Mettr};

let mettr = Mettr::from_env();

mettr.event(Event::new("signup").prop("plan", "pro").user_id("42"));
mettr.event(Event::revenue("order", 49.5, "EUR").user_id("42"));
mettr.event(Event::error("404").url("https://example.com/old"));
```

Clone it wherever it is needed (Axum's `State`, Actix's `Data`): clones
share one queue. Props are flat: up to 30, each a text, a number, a bool or
an `Option` of one.

| variable | what |
|---|---|
| `METTR_SECRET_KEY` | the site's secret key; without it nothing is sent |
| `METTR_ENABLED` | `true` or `false`; by default on once the key is set |
| `METTR_ENDPOINT` | where mettr runs, `https://mettr.app` |

Or in code:

```rust
use std::time::Duration;
use mettr::Mettr;

let mettr = Mettr::builder()
    .secret_key("sk_your_secret_key")
    .flush_interval(Duration::from_secs(2))
    .on_error(|error| eprintln!("{error}"))
    .build();
```

## The visitor

To place an event where your visitor is (their country, device and visit),
send it with their address and browser. Behind a proxy or a CDN, that is
the visitor's address, not the proxy's:

```rust,ignore
mettr.event(Event::new("checkout").ip(address).user_agent(user_agent));
```

mettr uses the address to find the place and to tell visitors apart, then
drops it. When you know the place better, as behind Cloudflare (its
`CF-IPCountry` header, and `CF-IPCity` once the zone adds visitor location
headers), say it: `.place(Place::new("UA").city("Kyiv"))`.

## Errors

`Event::exception(&error)` sends an error you handled by its type alone,
never its message, which may hold what your users typed. With
`.referrer(…)`, mettr tells a broken link on your own site from a
scanner's guess.

## Subscriptions

For MRR when your billing is your own (anything but
[what mettr reads itself](https://mettr.app/docs/revenue)), send each
subscription whenever it changes, and every one once for the history:

```rust
use mettr::{Interval, Mettr, Status, Subscription};

let mettr = Mettr::from_env();

mettr.subscription(
    Subscription::new("sub_1", Status::Active, 19.0, "USD")
        .every(1, Interval::Month)
        .user_id("42")
        .plan("Pro"),
);
```

## History and deploys

Both wait for mettr's answer, so call them from a script, or from
`spawn_blocking` in async code:

```rust
use std::time::{Duration, SystemTime};
use mettr::{Annotation, Event, Mettr};

let mettr = Mettr::from_env();
let yesterday = SystemTime::now() - Duration::from_secs(86_400);

// Each with its time and its id where it comes from: a second run adds nothing.
let _ = mettr.import(&[Event::new("signup").at(yesterday).source_id(1042)]);
let _ = mettr.annotation(&Annotation::new("Deployed v2.4"));
```

A `chrono::DateTime` or a `jiff::Timestamp` goes where a `SystemTime` does.

## When it fails, and when it ends

Nothing panics into your app. A batch mettr refused or could not take is
dropped and told to `on_error`, without its events. While one is on its way,
up to 10,000 events wait.

The last clone dropped sends what is left and waits for it. A client in a `static` is never
dropped: call `mettr.flush()` before the program ends.

## License

MIT
