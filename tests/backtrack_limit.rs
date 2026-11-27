//! The original's regex engine (fancy-regex) gives up after 1,000,000
//! backtracks. On its multi-line "On ... wrote:" regex the original then
//! leaves the header as it is; this crate must do the same, to the backtrack.
//! On its Outlook regex the original panics; this crate must not.
//!
//! The original is slow on these texts: `cargo test --release`.

use email_reply_parser::EmailReplyParser as Original;
use fast_email_reply_parser::parse_reply;

fn original(text: &str) -> Option<String> {
    let text = text.to_string();
    std::panic::catch_unwind(move || Original::parse_reply(&text)).ok()
}

/// A text whose header match costs fancy-regex `2 * filler + extra`
/// backtracks: 2 per filler character before the match, 1 less per "On" in
/// it, and 1 per character between "On " and "wrote:".
fn header_after(filler: &str, count: usize) -> String {
    format!("{}\nOn x\nwrote:\n> quoted", filler.repeat(count))
}

#[test]
fn the_header_is_joined_up_to_the_limit_and_not_past_it() {
    // 2 * 499_999 for "y"s, 2 for "\n", "x\n" for the lazy part = 1_000_002.
    // Each case: the filler, how many, and whether the original gives up.
    for (filler, count) in [
        ("y", 499_997),
        ("y", 499_998),
        ("y", 499_999),
        ("é", 499_998),
        ("é", 499_999),
        ("On", 333_333),
        ("On", 333_334),
        ("Onyy", 199_999),
        ("Onyy", 200_000),
    ] {
        let text = header_after(filler, count);
        let original = original(&text).expect("the original does not panic here");
        assert_eq!(parse_reply(&text), original, "{filler} x {count}");
    }
}

#[test]
fn both_sides_of_the_limit_are_tested() {
    // The cases above straddle it: the original joins the header for some
    // and not others.
    let joined = |text: &str| !original(text).unwrap().contains("On x");
    assert!(joined(&header_after("y", 499_997)));
    assert!(!joined(&header_after("y", 499_999)));
}

#[test]
fn no_panic_where_the_original_panics() {
    let text = "x".repeat(1_000_000);
    assert!(original(&text).is_none(), "the original panics");
    assert_eq!(parse_reply(&text), text);
    let text = format!(
        "Reply\n\nOn Mon, Ann wrote:\n{}",
        "> quoted\n".repeat(120_000)
    );
    assert!(original(&text).is_none(), "the original panics");
    assert_eq!(parse_reply(&text), "Reply");
}

/// Long texts of the kinds that cost the original most, up to just under
/// the size where it panics. Words starting "On" are quadratic for the
/// original, so those stop at 200 KB.
#[test]
fn long_texts() {
    let sizes = [
        100_000, 300_000, 450_000, 520_000, 600_000, 800_000, 950_000, 990_000,
    ];
    std::thread::scope(|scope| {
        for n in sizes {
            scope.spawn(move || {
                let x = "x".repeat(n);
                for text in [
                    format!("Hi\n\nOn {x}\nwrote:\n> q"),
                    format!("Hi\nOn Mon\n{}\nwrote:\n> q", "ab\n".repeat(n / 3)),
                    format!("Hi\n{}wrote:\n> q", "On a\n".repeat(n / 5)),
                    format!("Hi\n{}On b wrote:\n> q", "On a\n".repeat(n / 5)),
                    format!("{}\n-------\nsig", "Line\n".repeat(n / 5)),
                ] {
                    same_or_panic(&text, n);
                }
                if n <= 200_000 {
                    same_or_panic(
                        &format!(
                            "{}\n\nOn Mon, Ann wrote:\n> q",
                            "Once upon a time.\n".repeat(n / 18)
                        ),
                        n,
                    );
                }
            });
        }
    });
}

fn same_or_panic(text: &str, n: usize) {
    match original(text) {
        Some(original) => assert_eq!(parse_reply(text), original, "{n}"),
        None => panic!("the original panicked at {n}"),
    }
}
