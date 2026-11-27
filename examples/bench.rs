//! Times this crate against `email_reply_parser` 0.1.2 on email threads of
//! five sizes and prints a Markdown table.
//!
//! cargo run --release --example bench [-- --timeout-secs 600]
//!
//! Each size is a reply on top of a thread of earlier messages, each quoted
//! under an "On <date>, <name> <address> wrote:" header, until the text
//! reaches the size: how a long back-and-forth looks when it reaches the
//! inbox. Each crate runs in its own process, so a run of the original that
//! takes too long can be stopped.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const SIZES: [(&str, usize); 6] = [
    ("Small", 2 * 1024),
    ("Medium", 32 * 1024),
    ("Large", 256 * 1024),
    ("Largest the original survives", 950 * 1024),
    ("Very large", 2 * 1024 * 1024),
    ("Largest allowed (SES inbound limit)", 40 * 1024 * 1024),
];

enum Outcome {
    /// Seconds per call, and the reply's length and byte sum.
    Done(f64, String),
    Panicked,
    TimedOut,
}

/// A thread of `size` bytes.
fn thread(size: usize) -> String {
    let mut text = String::from(
        "Hi Ann,\n\nThanks for the quote. We'd like to go ahead with the white quartz \
         and the undermount sink. Could the crew come on Tuesday?\n\nBest,\nJohn\n\n",
    );
    let mut depth = 1;
    let mut n = 0;
    while text.len() < size {
        n += 1;
        let quote = ">".repeat(depth);
        text.push_str(&format!(
            "On Mon, Nov {}, 2026 at 9:{:02} AM Person {n} <person{n}@example.com> wrote:\n",
            1 + n % 28,
            n % 60
        ));
        for line in [
            "Hello,",
            "",
            "Here are the measurements for the kitchen and the bathroom vanity.",
            "Let me know if the template date works for you, or pick another one.",
            "",
            "Thanks,",
            "Person",
            "",
        ] {
            text.push_str(&quote);
            if !line.is_empty() {
                text.push(' ');
                text.push_str(line);
            }
            text.push('\n');
        }
        depth = depth % 6 + 1;
    }
    text.truncate(size);
    text
}

/// Runs one crate on one size in this process and prints the seconds per
/// call and a hash of the reply.
fn child(which: &str, size: usize) {
    let text = thread(size);
    let parse: fn(&str) -> String = match which {
        "fast" => fast_email_reply_parser::parse_reply,
        _ => email_reply_parser::EmailReplyParser::parse_reply,
    };
    let reply = parse(&text);
    let start = Instant::now();
    let mut runs = 0u32;
    while runs < 3 || (start.elapsed() < Duration::from_secs(2) && runs < 100_000) {
        std::hint::black_box(parse(std::hint::black_box(&text)));
        runs += 1;
        if start.elapsed() > Duration::from_secs(20) {
            break;
        }
    }
    let per_call = start.elapsed().as_secs_f64() / f64::from(runs);
    println!(
        "{per_call} {} {}",
        reply.len(),
        reply.bytes().map(u64::from).sum::<u64>()
    );
}

fn run(which: &str, size: usize, timeout: Duration) -> Outcome {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--child", which, &size.to_string()])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            if !status.success() {
                return Outcome::Panicked;
            }
            let out = child.wait_with_output().unwrap();
            let out = String::from_utf8(out.stdout).unwrap();
            let (secs, reply) = out.trim().split_once(' ').unwrap();
            return Outcome::Done(secs.parse().unwrap(), reply.to_string());
        }
        if start.elapsed() > timeout {
            child.kill().ok();
            child.wait().ok();
            return Outcome::TimedOut;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn time(secs: f64) -> String {
    if secs < 1e-3 {
        format!("{:.1} µs", secs * 1e6)
    } else if secs < 1.0 {
        format!("{:.1} ms", secs * 1e3)
    } else {
        format!("{secs:.1} s")
    }
}

fn size(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{} MB", bytes / 1024 / 1024)
    } else {
        format!("{} KB", bytes / 1024)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--child") {
        child(&args[2], args[3].parse().unwrap());
        return;
    }
    let timeout = args
        .iter()
        .position(|a| a == "--timeout-secs")
        .map_or(600, |i| args[i + 1].parse().unwrap());
    let timeout = Duration::from_secs(timeout);

    println!("| Email | Size | email_reply_parser | fast_email_reply_parser | Faster |");
    println!("|---|---|---|---|---|");
    for (name, bytes) in SIZES {
        let Outcome::Done(fast_secs, fast_reply) = run("fast", bytes, timeout) else {
            panic!("this crate did not finish {name}");
        };
        let fast = (fast_secs, fast_reply);
        let line = match run("original", bytes, timeout) {
            Outcome::Done(secs, reply) => {
                let original = (secs, reply);
                assert_eq!(original.1, fast.1, "same reply for {name}");
                format!(
                    "{} | {} | ×{:.0}",
                    time(original.0),
                    time(fast.0),
                    original.0 / fast.0
                )
            }
            Outcome::Panicked => format!("crashes (panic) | {} | it works", time(fast.0)),
            Outcome::TimedOut => format!(
                "did not finish in {} | {} | over ×{:.0}",
                time(timeout.as_secs_f64()),
                time(fast.0),
                timeout.as_secs_f64() / fast.0
            ),
        };
        println!("| {name} | {} | {line} |", size(bytes));
    }
}
