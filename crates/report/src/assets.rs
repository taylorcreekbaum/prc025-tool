//! The requirements on the one-line diagram of `ReportAssets`
//! (architecture 21.1, item 4): one SVG document, no `foreignObject`, no
//! script, no external reference. A drawing that does not meet them is
//! refused with the reason; nothing of it is repaired or dropped.
//!
//! The check reads the text of the drawing and no more: it does not
//! render it. Whether the text of the drawing is set in the font bundled
//! with the report is seen where the drawing is typeset.

/// The reason why a drawing is refused, or nothing.
pub(crate) fn check_diagram(svg: &str) -> Result<(), String> {
    let text = svg.to_ascii_lowercase();
    one_document(&text)?;
    for (mark, reason) in [
        ("<foreignobject", "it holds a foreignObject"),
        ("<script", "it holds a script"),
        ("javascript:", "it holds a script"),
        (
            "<!doctype",
            "it names a document type, which is an external reference",
        ),
        ("<!entity", "it declares an entity"),
        (
            "@import",
            "it imports a style sheet, which is an external reference",
        ),
    ] {
        if text.contains(mark) {
            return Err(refused(reason));
        }
    }
    for tag in tags(&text) {
        if has_event_handler(tag) {
            return Err(refused("it holds a script in an event attribute"));
        }
    }
    // A reference is to a part of the drawing itself (`#id`) or to data
    // held in the drawing (`data:`); every other one leaves the document.
    for (mark, inside) in [("href", true), ("src", true), ("url(", false)] {
        for target in targets(&text, mark, inside) {
            if !(target.starts_with('#') || target.starts_with("data:")) {
                return Err(refused("it holds an external reference"));
            }
        }
    }
    Ok(())
}

fn refused(reason: &str) -> String {
    format!("the one-line diagram is not used: {reason}")
}

/// One SVG document: after an XML declaration and comments the first
/// element is `svg`, and nothing follows its end.
fn one_document(text: &str) -> Result<(), String> {
    let mut rest = text.trim_start();
    loop {
        let skipped = if rest.starts_with("<?") {
            rest.split_once("?>")
        } else if rest.starts_with("<!--") {
            rest.split_once("-->")
        } else {
            None
        };
        match skipped {
            Some((_, after)) => rest = after.trim_start(),
            None => break,
        }
    }
    if !opens_svg(rest) {
        return Err(refused("it is not an SVG document"));
    }
    // Every `svg` element that opens closes again; the document ends with
    // the one that opened first.
    let incomplete = || refused("it is not a complete SVG document");
    let mut open: u32 = 0;
    loop {
        let start = rest
            .find("<svg")
            .filter(|at| rest.get(*at..).is_some_and(opens_svg));
        let end = rest.find("</svg");
        let (at, opening) = match (start, end) {
            (Some(start), Some(end)) if start < end => (start, true),
            (_, Some(end)) => (end, false),
            (Some(start), None) => (start, true),
            (None, None) => break,
        };
        let (head, after) = rest
            .get(at..)
            .and_then(|tag| tag.split_once('>'))
            .ok_or_else(incomplete)?;
        if !opening {
            open = open.checked_sub(1).ok_or_else(incomplete)?;
        } else if !head.ends_with('/') {
            open = open.saturating_add(1);
        }
        rest = after;
        if open == 0 {
            return if rest.trim().is_empty() {
                Ok(())
            } else {
                Err(refused("it holds more than one SVG document"))
            };
        }
    }
    Err(incomplete())
}

/// Whether the text begins with the start tag of an `svg` element.
fn opens_svg(text: &str) -> bool {
    text.strip_prefix("<svg").is_some_and(|after| {
        after.starts_with(|next: char| next.is_ascii_whitespace() || next == '>' || next == '/')
    })
}

/// The inside of every tag of the drawing.
fn tags(text: &str) -> impl Iterator<Item = &str> {
    text.split('<')
        .skip(1)
        .map(|piece| piece.split_once('>').map_or(piece, |(tag, _)| tag))
}

/// Whether a tag holds an attribute whose name begins with `on`: an event
/// handler. The name follows white space or the quote that ends the
/// attribute before it, and its `=` may stand apart from it.
fn has_event_handler(tag: &str) -> bool {
    tag.match_indices("on").any(|(at, _)| {
        let Some((before, rest)) = tag.split_at_checked(at) else {
            return false;
        };
        let event = rest.strip_prefix("on").unwrap_or_default();
        before.ends_with(|c: char| c.is_ascii_whitespace() || c == '"' || c == '\'')
            && event.starts_with(|c: char| c.is_ascii_lowercase())
            && event
                .trim_start_matches(|c: char| c.is_ascii_lowercase())
                .trim_start()
                .starts_with('=')
    })
}

/// What every reference with this mark points to: for an attribute
/// (`inside` a tag, `href` and `src`) its value without the quotes, for
/// `url(` the text up to the closing bracket.
fn targets<'a>(text: &'a str, mark: &'a str, attribute: bool) -> impl Iterator<Item = &'a str> {
    text.split(mark).skip(1).filter_map(move |after| {
        let after = after.trim_start();
        let value = if attribute {
            // `href` inside a word (an id, a text) is no attribute.
            after.strip_prefix('=')?.trim_start()
        } else {
            after
        };
        Some(value.trim_start_matches(['"', '\'']).trim_start())
    })
}
