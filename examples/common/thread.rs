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

