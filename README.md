# fast_email_reply_parser

The reply part of a plain-text email: what the sender wrote, without the
quoted message, its "On ... wrote:" header, the signature or forwarded
headers.

It gives the same results as the
[`email_reply_parser`](https://crates.io/crates/email_reply_parser) crate
(0.1.2), with the same API, thousands of times faster, in linear time, and
without the panic the original hits on large emails.

```toml
[dependencies]
fast_email_reply_parser = { git = "https://github.com/Granite-manager/fast-email-reply-parser" }
```

```rust
let text = "Sounds good!\n\nOn Mon, Nov 3, 2026 at 9:00 AM Ann <ann@example.com> wrote:\n> Can we meet?";
assert_eq!(fast_email_reply_parser::parse_reply(text), "Sounds good!");
```

Switching from the original is a change of crate name: `EmailReplyParser::parse_reply`,
`EmailReplyParser::read`, `EmailMessage` and `Fragment` are there with the
same public fields and methods.

## Benchmark

| Email | Size | email_reply_parser 0.1.2 | fast_email_reply_parser | Faster |
|---|---|---|---|---|
| Small | 2 KB | 41.8 ms | 5.2 µs | 8,015× |
| Medium | 32 KB | 626 ms | 70.8 µs | 8,847× |
| Large | 256 KB | 5.2 s | 553 µs | 9,418× |
| Largest the original survives | 950 KB | 19.4 s | 2.0 ms | 9,869× |
| Very large | 2 MB | crashes (panic) | 4.5 ms | — |
| Largest allowed (Amazon SES inbound limit) | 40 MB | crashes (panic) | 91.9 ms | — |

![Time per email, log scale](docs/bench.svg)

Each email is a reply on top of a thread of earlier messages, each quoted
under an "On <date>, <name> <address> wrote:" header, cut to the size. The
largest is 40 MB, the most Amazon SES accepts for an inbound email. The
original panics from about
1,000,000 characters, so it has no time for the last two rows.

Time per call, `--release`, Apple M5 Pro, one core, Rust 1.100; both crates
give the same reply on every row where the original finishes.

Run it yourself:

```sh
cargo run --release --example bench
```

### Since dropping fancy-regex (b259ec0 → 441c254)

Earlier commits (up to b259ec0) depended on fancy-regex for one case: when
the joined "On ... wrote:" header holds a `$`, they ran the original's
regex again over the whole text, only so that fancy-regex's `replace` would
expand the `$` as the original does. That second search is quadratic. Since
441c254 the `$` is expanded in one pass over the header already found, so
every email is read in linear time. The results are the same.

Headers holding `$` (such as "Person (paid $5) wrote:"), time per call:

| Size | b259ec0 (fancy-regex) | 441c254 | Faster |
|---|---|---|---|
| 2 KB | 70.5 µs | 7.4 µs | 9.5× |
| 32 KB | 4.1 ms | 0.11 ms | 36× |
| 256 KB | 186 ms | 0.86 ms | 218× |
| 2 MB | 6.8 ms | 6.8 ms | same (the original leaves a header this far in unjoined, so neither runs the regex) |

Every other email takes the same code path in both, and runs at the same
speed (within 3%):

| Size | b259ec0 | 441c254 |
|---|---|---|
| 2 KB | 7.7 µs | 7.7 µs |
| 32 KB | 119 µs | 120 µs |
| 256 KB | 914 µs | 938 µs |
| 2 MB | 7.66 ms | 7.89 ms |

| | b259ec0 | 441c254 |
|---|---|---|
| Dependencies (crates in the tree, this one included) | 12 | 8 |
| Smallest program that calls `parse_reply` (release, thin LTO, stripped) | 1.71 MB | 1.45 MB (−15%) |
| Clean release build | 3.9 s | 2.4 s |
| Peak memory, 256 KB email holding `$` | 6.6 MB | 6.3 MB |

Measured on the same machine as the table above. Each case ran in its own
process: the time is the mean over 2 seconds of calls, and the peak memory
comes from `/usr/bin/time -l`. Both commits give the same reply on every
row.

The two commits were also run side by side, comparing every public field of
the message and of each fragment, and `parse_reply`: no difference on
20,000,016 random texts built from "On", "wrote:", `$`, `${1}`, `$$`, `{`,
`}`, non-ASCII letters and digits, and the like, or on 1,024 texts made from
256 email files (each as is, with CRLF, and with `$` put into its headers).

## Why it is faster

- **No regexes built per call.** The original compiles five regexes for every
  line of every email, and two more for every email. That is almost all of
  its time on a normal email: 43 ms for a 2 KB reply. Here the line tests
  are plain string checks and the one regex left (the signature) is built
  once, for the whole program.
- **Linear, not quadratic.** The original finds a multi-line "On ...
  wrote:" header with `(?s)(?!On.*On\s.+?wrote:)(On\s(.+?)wrote:)`: at every
  "On" a lookahead scans to the end of the text. This crate finds the same
  match in one pass (the last "On" + whitespace before the last "wrote:").
  A header holding `$`, which the original's `replace` expands as a group
  reference, is expanded in one pass over the header, not by running the
  regex again.

## Other benefits

- **It does not crash on big emails.** The original panics
  (`BacktrackLimitExceeded` from fancy-regex, unwrapped in its Outlook
  regex) on any email from about 1,000,000 characters: a long thread, a
  pasted log, a big forwarded message. In a server that is a failed request
  for an email that was sent to you; this crate returns the reply.
- **Safe on untrusted input.** Time grows with the email's size, not its
  square, so a crafted or simply long email cannot keep a worker busy for
  seconds or minutes (the original takes 5 s on a 256 KB thread).
- **Less CPU, lower bills.** On a server that reads every inbound email
  (a Lambda function, a queue worker) the parser was most of the CPU an
  email cost; now it is a few microseconds.
- **A drop-in swap.** Same API, same results, including the original's
  quirks: where its regex engine gives up on a long email without an error
  (fancy-regex's limit of 1,000,000 backtracks on the "On ... wrote:"
  regex) the original leaves the header unjoined, and this crate computes
  that same backtrack count in one pass and does the same.

Its only dependency is `regex`; the original also needs `fancy-regex`. Even
the original's quirk with a header holding `$` (its `replace` expands it as a
group reference, fancy-regex's way) is reproduced. Peak memory is the same as
the original's on the emails both can read.

## Conformance

The tests check that every result is the original's, not just the reply but
every public field of the message and of each fragment:

- `tests/email_message_tests.rs`: **all 18 of the original crate's own
  tests**, unchanged but for the crate name (and its test emails in
  `tests/emails`). The 3 tests it has commented out stay commented out.
- `tests/same_as_email_reply_parser.rs`: every one of those 24 test emails
  (with `\n` and `\r\n`), the emails of the 3 commented-out tests, made-up
  edge cases, and random texts built from the pieces the original's regexes
  look for, each compared field by field with the original.
- `tests/backtrack_limit.rs`: texts on both sides of fancy-regex's backtrack
  limit, compared with the original to the exact backtrack; long texts up to
  just under where the original panics; and that this crate does not panic
  where the original does.

```sh
cargo test --release
FUZZ_CASES=1000000 cargo test --release random_texts
```

The 1,000,000-text run passes (10 minutes on 18 cores; the original is
the slow side). `tests/backtrack_limit.rs` takes about 10 minutes too.

The one difference: where the original panics, this crate returns a reply.

## License

MIT, as the original. The test emails and `tests/email_message_tests.rs`
come from `email_reply_parser` 0.1.2 (Copyright (c) 2010-2018 Stripe); see
[LICENSE](LICENSE).
