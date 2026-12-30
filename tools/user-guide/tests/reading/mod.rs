//! A plain reader of the built guide, for the tests: its tags in order,
//! and the words of its blocks as a screen reader would come to them.

/// One tag of the page.
#[derive(Debug, Clone)]
pub(crate) struct Tag<'a> {
    /// Its name in lower case, such as `td`.
    pub(crate) name: &'a str,
    /// `</td>` rather than `<td>`.
    pub(crate) closes: bool,
    /// All that stands in it after the name.
    pub(crate) inside: &'a str,
    /// The words between it and the next tag.
    pub(crate) text: &'a str,
}

impl Tag<'_> {
    /// The value of one of its attributes, as written.
    pub(crate) fn attribute(&self, name: &str) -> Option<&str> {
        let mark = format!(" {name}=\"");
        let at = self.inside.find(&mark)? + mark.len();
        let len = self.inside[at..].find('"')?;
        Some(&self.inside[at..at + len])
    }
}

/// The tags of the page's main part.
pub(crate) fn tags(html: &str) -> Vec<Tag<'_>> {
    let start = html.find("<main").expect("the page has a main part");
    let end = html.find("</main>").expect("which ends");
    let mut out = Vec::new();
    let mut rest = &html[start..end];
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        let Some(close) = rest.find('>') else { break };
        let whole = &rest[..close];
        rest = &rest[close + 1..];
        let closes = whole.starts_with('/');
        let whole = whole.trim_start_matches('/');
        let name = whole.split([' ', '\n']).next().unwrap_or_default();
        out.push(Tag {
            name,
            closes,
            inside: &whole[name.len()..],
            text: &rest[..rest.find('<').unwrap_or(rest.len())],
        });
    }
    out
}

/// A paragraph, list item or cell: the page it is on and its own words
/// (not those of blocks inside it).
#[derive(Debug)]
pub(crate) struct Block {
    pub(crate) page: String,
    pub(crate) words: String,
}

/// Every block of words on the page. A line break in a table's cell starts
/// a new one, as it does for the eye.
pub(crate) fn blocks(tags: &[Tag<'_>]) -> Vec<Block> {
    let mut out = Vec::new();
    let mut open: Vec<String> = Vec::new();
    let mut page = String::from("welcome");
    let mut code = false;
    for tag in tags {
        let block = matches!(tag.name, "p" | "li" | "td" | "th" | "figcaption" | "div");
        match (tag.name, tag.closes) {
            ("section", false) if tag.inside.contains("\"topic\"") => {
                page = tag.attribute("id").unwrap_or_default().to_string();
            }
            ("pre", closes) => code = !closes,
            ("br", _) => {
                if let Some(words) = open.last_mut() {
                    out.push(Block {
                        page: page.clone(),
                        words: std::mem::take(words),
                    });
                }
            }
            // The one round everything: its words are other blocks'.
            ("div", false) if tag.inside.contains("\"guide\"") => {}
            (_, false) if block => open.push(String::new()),
            (_, true) if block => {
                if let Some(words) = open.pop() {
                    out.push(Block {
                        page: page.clone(),
                        words,
                    });
                }
            }
            _ => {}
        }
        let layout = matches!(
            tag.name,
            "main" | "section" | "ul" | "ol" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "footer"
        );
        if !(code || layout)
            && let Some(words) = open.last_mut()
        {
            words.push_str(tag.text);
        }
    }
    out.retain(|b| !b.words.trim().is_empty());
    out
}
