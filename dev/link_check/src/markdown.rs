//! Reads a Markdown file as mdBook does, and finds what the link check needs:
//! links, images, inline code, unsupported links and the anchors.

use std::cell::RefCell;
use std::collections::HashSet;
use std::ops::Range;
use std::sync::LazyLock;

use pulldown_cmark::{BrokenLink, Event, LinkType, Options, Parser, Tag, TagEnd};
use regex::Regex;

/// An anchor that HTML in the page defines: `<a id="x">` or `<a name="x">`.
static HTML_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<a\s[^>]*\b(?:id|name)="([^"]+)""#).unwrap());

/// What the link check found at a line of a page.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Item {
    /// An inline link, with its destination.
    Link(String),
    /// An inline image, with its destination.
    Image(String),
    /// Inline code, with its text.
    Code(String),
    /// A link that the check does not allow, with the problem.
    Unsupported(String),
}

/// What the link check needs from a page.
#[derive(Debug, Default)]
pub struct Page {
    /// Each item with its line number, in the order of the lines.
    pub items: Vec<(usize, Item)>,
    /// The ids that mdBook gives the headings and definition terms, and the
    /// anchors of HTML in the page.
    pub anchors: HashSet<String>,
}

/// The options with which mdBook 0.5.4 reads Markdown (`mdbook-markdown`'s
/// `new_cmark_parser`, with its default options).
pub fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_SMART_PUNCTUATION
        | Options::ENABLE_DEFINITION_LIST
        | Options::ENABLE_GFM
}

/// The line number of each byte offset of a text.
struct Lines(Vec<usize>);

impl Lines {
    fn new(text: &str) -> Lines {
        let starts = text.match_indices('\n').map(|(index, _)| index + 1);
        Lines(std::iter::once(0).chain(starts).collect())
    }

    fn of(&self, offset: usize) -> usize {
        self.0.partition_point(|&start| start <= offset)
    }
}

/// mdBook's `id_from_content`: the id of a heading with this text.
pub fn id_from_content(content: &str) -> String {
    content
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|ch| {
            if ch.is_alphanumeric() || ch == '_' || ch == '-' {
                Some(ch)
            } else if ch.is_whitespace() {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

/// mdBook's `unique_id`: the id, or the id with the first suffix `-1`, `-2`,
/// … that is not used yet.
pub fn unique_id(id: &str, used: &mut HashSet<String>) -> String {
    if used.insert(id.to_string()) {
        return id.to_string();
    }
    (1..)
        .map(|counter| format!("{id}-{counter}"))
        .find(|candidate| used.insert(candidate.clone()))
        .unwrap()
}

/// Text with each run of whitespace replaced by one space.
fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The destination of an inline link or image as it is written, and where in
/// the source its `](` is. The source is the whole link, such as
/// `[x](<y.md> "title")`.
fn written_destination(source: &str) -> (&str, usize) {
    let Some(bracket) = source.rfind("](") else {
        return ("", 0);
    };
    let rest = source[bracket + 2..].trim_start();
    let end = if rest.starts_with('<') {
        let mut escaped = false;
        rest.char_indices()
            .find(|&(_, ch)| {
                let end = ch == '>' && !escaped;
                escaped = ch == '\\' && !escaped;
                end
            })
            .map_or(rest.len(), |(index, _)| index + 1)
    } else {
        rest.find(char::is_whitespace)
            .unwrap_or(rest.len().saturating_sub(1))
    };
    (&rest[..end], bracket)
}

/// A heading or definition term whose text is being collected.
struct Heading {
    /// The id given with `{#id}`.
    given: Option<String>,
    text: String,
    /// How many images the text is in. Their text is not part of the id.
    images: usize,
}

/// Reads a page.
pub fn parse(text: &str) -> Page {
    let lines = Lines::new(text);
    let broken = RefCell::new(Vec::new());
    let callback = |link: BrokenLink<'_>| {
        if matches!(link.link_type, LinkType::Reference | LinkType::Collapsed) {
            broken.borrow_mut().push(link.span);
        }
        None
    };
    let parser = Parser::new_with_broken_link_callback(text, options(), Some(callback));
    let mut parser = parser.into_offset_iter();

    let mut page = Page::default();
    let mut used = HashSet::new();
    let mut heading: Option<Heading> = None;
    let mut html = String::new();

    for (event, range) in parser.by_ref() {
        match event {
            Event::Start(Tag::Heading { id, .. }) => {
                heading = Some(Heading {
                    given: id.map(|id| id.to_string()),
                    text: String::new(),
                    images: 0,
                });
            }
            Event::Start(Tag::DefinitionListTitle) => {
                heading = Some(Heading {
                    given: None,
                    text: String::new(),
                    images: 0,
                });
            }
            Event::End(TagEnd::Heading(_) | TagEnd::DefinitionListTitle) => {
                if let Some(done) = heading.take() {
                    // mdBook does not add a given id to the ids in use.
                    let id = match done.given {
                        Some(given) => given,
                        None => unique_id(&id_from_content(&done.text), &mut used),
                    };
                    page.anchors.insert(id);
                }
            }
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                ..
            }) => {
                page.items.extend(link(
                    text, &lines, range, link_type, &dest_url, &title, false,
                ));
            }
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                title,
                ..
            }) => {
                if let Some(heading) = &mut heading {
                    heading.images += 1;
                }
                page.items.extend(link(
                    text, &lines, range, link_type, &dest_url, &title, true,
                ));
            }
            Event::End(TagEnd::Image) => {
                if let Some(heading) = &mut heading {
                    heading.images -= 1;
                }
            }
            Event::Text(content) => {
                if let Some(heading) = &mut heading
                    && heading.images == 0
                {
                    heading.text.push_str(&content);
                }
            }
            Event::SoftBreak => {
                if let Some(heading) = &mut heading
                    && heading.images == 0
                {
                    heading.text.push('\n');
                }
            }
            Event::Code(code) => {
                if let Some(heading) = &mut heading
                    && heading.images == 0
                {
                    heading.text.push_str(&code);
                }
                page.items
                    .push((lines.of(range.start), Item::Code(code.to_string())));
            }
            Event::Html(part) => html.push_str(&part),
            Event::End(TagEnd::HtmlBlock) => {
                page.anchors.extend(html_ids(&html));
                html.clear();
            }
            Event::InlineHtml(tag) => page.anchors.extend(html_ids(&tag)),
            _ => {}
        }
    }

    for (_, definition) in parser.reference_definitions().iter() {
        let source = &text[definition.span.clone()];
        let label = source
            .strip_prefix('[')
            .and_then(|rest| rest.find("]:").map(|end| &rest[..end]))
            .unwrap_or(source);
        let problem = format!("definition of a reference link: [{}]", collapse(label));
        page.items
            .push((lines.of(definition.span.start), Item::Unsupported(problem)));
    }

    let mut seen = HashSet::new();
    for span in broken.into_inner() {
        let span = with_brackets(text, span);
        if !seen.insert(span.clone()) {
            continue;
        }
        let source = &text[span.clone()];
        let Some(label) = source.rfind("][") else {
            continue;
        };
        let content = &source[1..label];
        // `[x][y](z.md)` is the text `[x]` and the link `[y](z.md)`.
        let followed_by_link = text[span.end..].starts_with('(');
        if content.trim().is_empty() || content.starts_with('^') || followed_by_link {
            continue;
        }
        let problem = format!("reference link: {}", collapse(source));
        page.items
            .push((lines.of(span.start + label), Item::Unsupported(problem)));
    }

    page.items.sort_by_key(|(line, _)| *line);
    page
}

/// The anchors that HTML defines.
fn html_ids(html: &str) -> impl Iterator<Item = String> + '_ {
    HTML_ID
        .captures_iter(html)
        .map(|captures| captures[1].to_string())
}

/// The range of a reference link, with the `[]` of a collapsed one, which
/// `pulldown-cmark` leaves out.
fn with_brackets(text: &str, range: Range<usize>) -> Range<usize> {
    if text[range.end..].starts_with("[]") {
        range.start..range.end + 2
    } else {
        range
    }
}

/// The items for a link or an image that starts at `range`.
fn link(
    text: &str,
    lines: &Lines,
    range: Range<usize>,
    link_type: LinkType,
    destination: &str,
    title: &str,
    image: bool,
) -> Vec<(usize, Item)> {
    let source = &text[range.clone()];
    let source = source.strip_prefix('!').unwrap_or(source);
    let start = range.end - source.len();
    match link_type {
        LinkType::Inline => {
            let (written, bracket) = written_destination(source);
            let line = lines.of(start + bracket);
            let mut items = Vec::new();
            if !title.is_empty() {
                let problem = format!("link with a title: {written}");
                items.push((line, Item::Unsupported(problem)));
            }
            if written.starts_with('<') {
                let problem = format!("link in angle brackets: {written}");
                items.push((line, Item::Unsupported(problem)));
            } else if title.is_empty() {
                let item = if image {
                    Item::Image(destination.to_string())
                } else {
                    Item::Link(destination.to_string())
                };
                items.push((line, item));
            }
            items
        }
        LinkType::Reference | LinkType::Collapsed | LinkType::Shortcut => {
            let range = with_brackets(text, range);
            let source = &text[range.clone()];
            let source = source.strip_prefix('!').unwrap_or(source);
            let start = range.end - source.len();
            // The line of the `]` that ends the text, as for an inline link.
            let bracket = match link_type {
                LinkType::Shortcut => source.len().saturating_sub(1),
                _ => source.rfind("][").unwrap_or(0),
            };
            let problem = format!("reference link: {}", collapse(source));
            vec![(lines.of(start + bracket), Item::Unsupported(problem))]
        }
        _ => Vec::new(),
    }
}
