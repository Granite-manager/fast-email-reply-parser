//! Every result must be the same as the `email_reply_parser` crate's: the
//! reply and every public field of the message and of each fragment.

use email_reply_parser::EmailReplyParser as Original;
use fast_email_reply_parser::{EmailReplyParser, parse_reply};

/// Every public field of a message, comparable across the two crates.
#[derive(Debug, PartialEq)]
struct State {
    reply: String,
    text: String,
    found_visible: bool,
    fragment: bool,
    /// signature, headers, hidden, quoted, content, lines, content().
    fragments: Vec<(bool, bool, bool, bool, Option<String>, Vec<String>, String)>,
}

macro_rules! state {
    ($message:expr) => {{
        let m = $message;
        State {
            reply: m.reply(),
            text: m.text.clone(),
            found_visible: m.found_visible,
            fragment: m.fragment.is_some(),
            fragments: m
                .fragments
                .iter()
                .map(|f| {
                    (
                        f.signature,
                        f.headers,
                        f.hidden,
                        f.quoted,
                        f.content.clone(),
                        f.lines.clone(),
                        f.content().to_string(),
                    )
                })
                .collect(),
        }
    }};
}

fn same(text: &str) {
    assert_eq!(
        state!(EmailReplyParser::read(text)),
        state!(Original::read(text)),
        "{text:?}"
    );
    assert_eq!(parse_reply(text), Original::parse_reply(text), "{text:?}");
}

/// The emails of the original crate's own tests (tests/emails, MIT).
#[test]
fn the_original_crates_test_emails() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/emails");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        same(&text);
        same(&text.replace('\n', "\r\n"));
        count += 1;
    }
    assert!(count >= 20);
}

#[test]
fn made_up_emails() {
    for text in [
        "",
        "\n\n",
        "Thanks!\n\nOn Mon, Nov 3, 2026 at 9:00 AM Rep <rep@example.com> wrote:\n> Hi\n> there",
        "Sounds good\n\n--\nJohn\nSent from my iPhone",
        "Yes\r\n________________________________\r\nFrom: A\r\nSent: Monday\r\nTo: B\r\nSubject: C\r\n\r\nold",
        "---------- Forwarded message ---------\nFrom: X <x@example.com>\nSubject: Y\n\nBody",
        "On Tue someone\nwrote:\n> quoted\nOn Wed other wrote:\n>> more",
        "Price is $1 or $$2\n\nOn Mon, $1 Ann\nwrote:\n> ok",
        "On $0 $2 ${1} $$ $é $1é $_ ${} ${2 $ x\nwrote:\n> ok",
        "On\u{a0}$2 $02 $99999999999999999999 $٣ ${é}\nwrote:\n> ok",
        "*From:* Ann <ann@example.com>\n*Sent:* Monday\n\nhello",
        "Reply\n -------\nsig",
    ] {
        same(text);
    }
}

#[test]
fn the_original_entry_points() {
    let text = "Ok\n\nOn Mon, Ann wrote:\n> Hi";
    assert_eq!(
        EmailReplyParser::parse_reply(text),
        Original::parse_reply(text)
    );
    assert_eq!(
        state!(fast_email_reply_parser::EmailMessage::new(text).read()),
        state!(email_reply_parser::EmailMessage::new(text).read())
    );
}

/// The emails of the three tests the original has commented out (they fail
/// there): whatever the original gives, this crate gives too.
#[test]
fn the_original_crates_commented_out_tests() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/emails");
    for name in [
        "email_1_2",
        "greedy_on",
        "email_sig_delimiter_in_middle_of_line",
    ] {
        same(&std::fs::read_to_string(format!("{dir}/{name}.txt")).unwrap());
    }
}

/// Texts made of the pieces the original's regexes look for, in random order
/// (fixed seeds), on every core. `FUZZ_CASES=1000000 cargo test --release`
/// runs more.
#[test]
fn random_texts() {
    const PIECES: [&str; 35] = [
        "On",
        "On ",
        "On\u{a0}",
        "On\n",
        "wrote:",
        " wrote:",
        "\n",
        "\n\n",
        " ",
        "x",
        "Thanks",
        ">",
        "> ",
        "-------",
        "_______",
        "\n -------",
        "--",
        "From: a",
        "*Sent:* b",
        "To:",
        "Subject: c",
        "-- Forwarded message --",
        "Sent from my iPhone",
        "$1",
        "${2}",
        "$$",
        "$",
        "{",
        "}",
        "$x",
        "$3",
        "_",
        "0",
        "é",
        "\r\n",
    ];
    let cases: u64 = std::env::var("FUZZ_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5_000);
    let threads: u64 = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    std::thread::scope(|scope| {
        for thread in 0..threads {
            scope.spawn(move || {
                let mut seed: u64 =
                    0x9e37_79b9_7f4a_7c15 ^ (thread + 1).wrapping_mul(0x2545_f491_4f6c_dd1d);
                let mut next = move || {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    seed
                };
                for _ in 0..cases.div_ceil(threads) {
                    let len = 1 + next() % 40;
                    #[allow(clippy::cast_possible_truncation)]
                    let text: String = (0..len)
                        .map(|_| PIECES[(next() % PIECES.len() as u64) as usize])
                        .collect();
                    same(&text);
                }
            });
        }
    });
}
