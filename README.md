# fast_email_reply_parser

The reply part of a plain-text email: what the sender wrote, without the
quoted message, its "On ... wrote:" header, the signature or forwarded
headers.

A drop-in replacement for
[`email_reply_parser`](https://crates.io/crates/email_reply_parser) 0.1.2:
the same API and the same results, thousands of times faster, and no crash
on large emails.

```toml
[dependencies]
fast_email_reply_parser = { git = "https://github.com/Granite-manager/fast-email-reply-parser" }
```

```rust
let text = "Sounds good!\n\nOn Mon, Nov 3, 2026 at 9:00 AM Ann <ann@example.com> wrote:\n> Can we meet?";
assert_eq!(fast_email_reply_parser::parse_reply(text), "Sounds good!");
```

To switch, change the crate name: `EmailReplyParser`, `EmailMessage` and
`Fragment` have the same fields and methods.

## Benchmark

| Email thread | email_reply_parser | fast_email_reply_parser | Faster |
|---|---|---|---|
| 2 KB | 41.8 ms | 5.2 µs | 8,000× |
| 256 KB | 5.2 s | 553 µs | 9,400× |
| 2 MB | crashes | 4.5 ms | — |
| 40 MB (Amazon SES inbound limit) | crashes | 91.9 ms | — |

![Time per email, log scale](docs/bench.svg)

A reply on top of a quoted thread, one core of an Apple M5 Pro. Run it
yourself with `cargo run --release --example bench`.

## Why it is faster

- **No regexes compiled per call.** The original builds several regexes for
  every line of every email; here the line checks are plain string tests.
- **Linear time.** The original's "On ... wrote:" regex rescans the rest of
  the email at every "On", so time grows with the square of the size; here
  it is one pass.
- **No crash.** The original panics on emails from about 1,000,000
  characters (a regex backtrack limit); this crate returns the reply.

Its only dependency is `regex`.

## Same results

The tests compare every result with the original's, field by field: the
original crate's own 18 tests, its test emails, edge cases, and random texts.

```sh
cargo test --release
```

## License

MIT, as the original. The test emails and `tests/email_message_tests.rs`
come from `email_reply_parser` 0.1.2 (Copyright (c) 2010-2018 Stripe); see
[LICENSE](LICENSE).
