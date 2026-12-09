//! The reply part of a plain-text email: the text above the quoted message,
//! without the quote header ("On ... wrote:"), the signature and forwarded
//! headers.
//!
//! The same results as the [`email_reply_parser`](https://crates.io/crates/email_reply_parser)
//! crate 0.1.2 (MIT, a Rust port of GitHub's Ruby library), without its cost:
//!
//! - It builds five regexes for every line of every email and two more for
//!   every email. Here the per-line tests are plain string tests and the one
//!   remaining regex (the signature test) is built once.
//! - Its multi-line "On ... wrote:" regex, `(?s)(?!On.*On\s.+?wrote:)(On\s(.+?)wrote:)`,
//!   is quadratic in the email's length (a lookahead to the end of the text
//!   at every "On"). This crate finds the same match in one pass.
//!
//! ```
//! let text = "Sounds good!\n\nOn Mon, Nov 3, 2026 at 9:00 AM Ann <ann@example.com> wrote:\n> Can we meet?";
//! assert_eq!(fast_email_reply_parser::parse_reply(text), "Sounds good!");
//! ```
//!
//! The tests compare every result with the original crate's, including
//! where the original's regex engine gives up on a long email (it then
//! leaves the quote header as it is, and this crate does the same). The one
//! difference: the original panics on texts from about 1,000,000 characters
//! (fancy-regex's backtrack limit, in its Outlook regex); this crate does not.

use regex::Regex;
use std::sync::LazyLock;

static SIGNATURE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(--|__|-\w)|(^Sent from my (\w+\s*){1,3})").expect("valid regex")
});

/// Where `(?s)(?!On.*On\s.+?wrote:)(On\s(.+?)wrote:)` matches first.
///
/// A start is "On" and a whitespace character. The lookahead rules out
/// every start followed by another start that still has a "wrote:" after
/// it, so the match starts at the last start before the last "wrote:"
/// (there is no match when no start has one), and ends with the first
/// "wrote:" at least one character after its whitespace.
fn multi_quote_header(text: &str) -> Option<(usize, usize)> {
    let last_wrote = text.rfind("wrote:")?;
    let start = text
        .match_indices("On")
        .filter_map(|(at, _)| {
            let space = text[at + 2..]
                .chars()
                .next()
                .filter(|c| c.is_whitespace())?;
            Some((at, at + 2 + space.len_utf8()))
        })
        .take_while(|&(_, after_space)| after_space < last_wrote)
        .last()?;
    let (at, after_space) = start;
    let wrote = text[after_space..]
        .match_indices("wrote:")
        .find(|&(offset, _)| offset > 0)
        .map(|(offset, _)| after_space + offset)?;
    if original_gives_up(text, at, after_space, wrote) {
        return None;
    }
    Some((at, wrote + "wrote:".len()))
}

/// `template` as fancy-regex's `replace` expands it, with `groups` the
/// match's capture groups by number (the original passes the joined quote
/// header as a replacement, so a `$` in it reads as a group reference).
///
/// `$$` is a `$`. `${id}` and `$id`, an id being the longest run of letters,
/// digits (any script) and `_`, are group `id` when `id` is a decimal number
/// below `groups.len()`, else nothing. Any other `$` stays as it is.
fn expand_like_fancy_regex(template: &str, groups: &[&str]) -> String {
    let is_id_char = |c: char| c.is_alphanumeric() || c == '_';
    let group = |id: &str| id.parse::<usize>().ok().and_then(|n| groups.get(n).copied());
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(dollar) = rest.find('$') {
        out.push_str(&rest[..dollar]);
        let tail = &rest[dollar + 1..];
        let braced = tail.strip_prefix('{').and_then(|inner| {
            let len = inner.find(|c| !is_id_char(c))?;
            (len > 0 && inner[len..].starts_with('}')).then(|| (&inner[..len], len + 2))
        });
        let bare_len = tail.find(|c| !is_id_char(c)).unwrap_or(tail.len());
        let skip = if tail.starts_with('$') {
            out.push('$');
            1
        } else if let Some((id, skip)) = braced {
            out.push_str(group(id).unwrap_or_default());
            skip
        } else if bare_len > 0 {
            out.push_str(group(&tail[..bare_len]).unwrap_or_default());
            bare_len
        } else {
            out.push('$');
            0
        };
        rest = &tail[skip..];
    }
    out.push_str(rest);
    out
}

/// fancy-regex's default backtrack limit, which the original crate keeps.
const BACKTRACK_LIMIT: usize = 1_000_000;

/// Whether fancy-regex stops with `BacktrackLimitExceeded` before it finds
/// the match at `at` (the original then ignores the error and joins
/// nothing).
///
/// Its program for the regex, after the `.*?` that moves the start one
/// character at a time, tries the lookahead body (`On.*On\s.+?wrote:`) and
/// then `On\s`, both run by the regex crate, and counts one backtrack for
/// each failure: at a start before `at`, 1 where the text holds "On" (the
/// lookahead body matches, as the match comes later) and 2 elsewhere. At
/// `at`, 1 for the lookahead and 1 for each character the lazy `.+?` adds
/// before "wrote:", the first one aside.
fn original_gives_up(text: &str, at: usize, after_space: usize, wrote: usize) -> bool {
    let before = &text[..at];
    let backtracks = 2 * before.chars().count() - before.matches("On").count()
        + text[after_space..wrote].chars().count();
    backtracks > BACKTRACK_LIMIT
}

/// The first `([^\n])(?=\n ?[_-]{7,})` replaced by `$1\n`: a newline more
/// before the first line of 7 or more `_` or `-` (Outlook's signature
/// boundary) that follows a non-empty line.
fn split_outlook_reply(text: &str) -> String {
    let boundary = text.match_indices('\n').map(|(at, _)| at).find(|&at| {
        let rest = &text[at + 1..];
        let rest = rest.strip_prefix(' ').unwrap_or(rest);
        at > 0
            && !text[..at].ends_with('\n')
            && rest
                .bytes()
                .take_while(|b| matches!(b, b'_' | b'-'))
                .count()
                >= 7
    });
    match boundary {
        Some(at) => format!("{}\n{}", &text[..at], &text[at..]),
        None => text.to_string(),
    }
}

/// `On.*wrote:$`
fn is_quote_header(line: &str) -> bool {
    line.strip_suffix("wrote:")
        .is_some_and(|before| before.contains("On"))
}

/// `^\*?(From|Sent|To|Subject):\*? .+`
fn is_header(line: &str) -> bool {
    let line = line.strip_prefix('*').unwrap_or(line);
    ["From:", "Sent:", "To:", "Subject:"].iter().any(|name| {
        line.strip_prefix(name).is_some_and(|rest| {
            let rest = rest.strip_prefix('*').unwrap_or(rest);
            rest.strip_prefix(' ')
                .is_some_and(|value| !value.is_empty())
        })
    })
}

/// `^[-]+ Forwarded message [-]+$`
fn is_forwarded_message(line: &str) -> bool {
    let rest = line.trim_start_matches('-');
    rest.len() < line.len()
        && rest
            .strip_prefix(" Forwarded message ")
            .is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|b| b == b'-'))
}

/// The visible reply of `text`: what the sender wrote, without the quoted
/// message, its "On ... wrote:" header, the signature or forwarded headers.
#[must_use]
pub fn parse_reply(text: &str) -> String {
    EmailMessage::new(text).read().reply()
}

/// An email split into fragments, as in the original crate: the same
/// public fields hold the same values after [`EmailMessage::read`].
pub struct EmailMessage {
    /// The fragments, top to bottom, after [`EmailMessage::read`].
    pub fragments: Vec<Fragment>,
    /// The fragment being read; `None` after [`EmailMessage::read`].
    pub fragment: Option<Fragment>,
    /// The text with `\r\n` as `\n` (and, after reading, the quote header
    /// joined on one line and Outlook's reply split from its boundary).
    pub text: String,
    /// Whether a visible fragment has been found yet.
    pub found_visible: bool,
}

impl EmailMessage {
    /// The email `text`, not read yet.
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self {
            fragments: Vec::new(),
            fragment: None,
            text: text.replace("\r\n", "\n"),
            found_visible: false,
        }
    }

    /// Splits the text into [`EmailMessage::fragments`].
    #[must_use]
    pub fn read(mut self) -> Self {
        if let Some((start, end)) = multi_quote_header(&self.text) {
            let header = &self.text[start..end];
            let mut joined = header.replace('\n', "");
            if joined.contains('$') {
                // The groups of `(?s)(?!On.*On\s.+?wrote:)(On\s(.+?)wrote:)`:
                // the match twice, then what lies between `On\s` and `wrote:`.
                let space = header[2..].chars().next().map_or(0, char::len_utf8);
                let name = &header[2 + space..header.len() - "wrote:".len()];
                joined = expand_like_fancy_regex(&joined, &[header, header, name]);
            }
            self.text = format!("{}{joined}{}", &self.text[..start], &self.text[end..]);
        }
        self.text = split_outlook_reply(&self.text);

        let lines: Vec<String> = self.text.lines().map(str::to_string).collect();
        for line in lines.iter().rev() {
            self.scan_line(line);
        }
        self.finish_fragment();
        self.fragments.reverse();
        self
    }

    /// The visible, unquoted fragments, joined by newlines.
    #[must_use]
    pub fn reply(&self) -> String {
        self.fragments
            .iter()
            .filter(|f| !(f.hidden || f.quoted))
            .map(Fragment::content)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn scan_line(&mut self, line: &str) {
        let is_quote_header = is_quote_header(line);
        let is_quoted = line.contains('>');
        let is_header = is_quote_header || is_header(line) || is_forwarded_message(line);

        if let Some(fragment) = &self.fragment
            && line.trim().is_empty()
            && fragment
                .lines
                .last()
                .is_some_and(|last_line| SIGNATURE.is_match(last_line.trim()))
        {
            if let Some(fragment) = self.fragment.as_mut() {
                fragment.signature = true;
            }
            self.finish_fragment();
        }

        if let Some(fragment) = &mut self.fragment {
            if (fragment.headers == is_header && fragment.quoted == is_quoted)
                || (fragment.quoted && (is_quote_header || line.trim().is_empty()))
            {
                fragment.lines.push(line.to_string());
            } else {
                self.finish_fragment();
                self.fragment = Some(Fragment::new(is_quoted, line, is_header));
            }
        } else {
            self.fragment = Some(Fragment::new(is_quoted, line, is_header));
        }
    }

    fn finish_fragment(&mut self) {
        if let Some(mut fragment) = self.fragment.take() {
            fragment.finish();
            if fragment.headers {
                self.found_visible = false;
                for frag in &mut self.fragments {
                    frag.hidden = true;
                }
            }
            if !self.found_visible {
                if fragment.quoted
                    || fragment.headers
                    || fragment.signature
                    || fragment.content().trim().is_empty()
                {
                    fragment.hidden = true;
                } else {
                    self.found_visible = true;
                }
            }
            self.fragments.push(fragment);
        }
    }
}

/// A run of lines of one kind, as in the original crate.
#[allow(clippy::struct_excessive_bools)]
pub struct Fragment {
    /// It is a signature.
    pub signature: bool,
    /// It is headers: "On ... wrote:", "From:"-style or "Forwarded message".
    pub headers: bool,
    /// It is not part of the reply.
    pub hidden: bool,
    /// Its lines hold `>`.
    pub quoted: bool,
    /// The lines joined and trimmed, without a trailing "wrote:".
    pub content: Option<String>,
    /// The lines while reading; empty once finished.
    pub lines: Vec<String>,
}

impl Fragment {
    fn new(quoted: bool, first_line: &str, headers: bool) -> Self {
        Self {
            signature: false,
            headers,
            hidden: false,
            quoted,
            content: None,
            lines: vec![first_line.to_string()],
        }
    }

    fn finish(&mut self) {
        self.lines.reverse();
        let mut content = self.lines.join("\n").trim().to_string();
        if content.ends_with("wrote:") {
            content = content.trim_end_matches("wrote:").trim_end().to_string();
        }
        self.content = Some(content);
        self.lines.clear();
    }

    /// [`Fragment::content`] trimmed, or "".
    #[must_use]
    pub fn content(&self) -> &str {
        self.content.as_deref().unwrap_or("").trim()
    }
}

/// The original crate's entry point, for a drop-in swap:
/// `EmailReplyParser::parse_reply(text)` gives what [`parse_reply`] gives.
pub struct EmailReplyParser;

impl EmailReplyParser {
    /// See [`EmailMessage::read`].
    #[must_use]
    pub fn read(text: &str) -> EmailMessage {
        EmailMessage::new(text).read()
    }

    /// See [`parse_reply`].
    #[must_use]
    pub fn parse_reply(text: &str) -> String {
        parse_reply(text)
    }
}
