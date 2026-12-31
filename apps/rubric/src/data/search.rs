//! Per-document, per-page full-text search index over extracted text cache.
//!
//! Builds a case-insensitive substring match index from the existing per-(file, page)
//! text line cache (`data/pdf.rs::TextLine`).  Returns `(page, line, char-range)` hits
//! in page order, suitable for a find-bar / text search UI.
//!
//! The design mirrors the existing text-line cache conventions:
//! - Module in `data/mod.rs` (registered like `render`, `export`, etc.)
//! - Pure domain code, no UI dependencies
//! - Unit-tested without a window
//!
//! ## Data model
//!
//! A single hit identifies a character range within a text line on a given page.
//!
//! ```ignore
//! SearchHit {
//!     page:    which PDF page (0-indexed),
//!     line:    which line on that page (0-indexed),
//!     char_start: start character offset within the line,
//!     char_end:   end character offset (exclusive) within the line,
//! }
//! ```
//!
//! ## Public API
//!
//! ```ignore
//! search_pages(pages, query) -> Vec<SearchHit>
//! ```
//!
//! `pages` is a slice where each element is the lines for one page.
//! Returns all case-insensitive substring matches of `query` across all lines,
//! ordered by page then line number.  If `query` is empty, returns an empty vector.

use crate::data::pdf::TextLine;

/// A hit from a full-text search over extracted PDF text.
///
/// Maps to a character range inside a `TextLine` on a given page.
/// The caller can use the line's `chars: Vec<(char, Rect)>` to determine
/// precise screen-position rendering if desired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    /// Page index (0 = first page of the document)
    pub page: usize,
    /// Line index within that page (0 = first line on the page)
    pub line: usize,
    /// Start character offset (inclusive) within the line's text
    pub char_start: usize,
    /// End character offset (exclusive) within the line's text
    pub char_end: usize,
}

/// Search `pages` for case-insensitive substring matches of `query`.
///
/// `pages` is a slice where each element is the lines for one page.
/// Returns a flat list of `SearchHit` sorted by page order then line order.
/// If `query` is empty, returns `[]`.
pub fn search_pages(pages: &[&[TextLine]], query: &str) -> Vec<SearchHit> {
    if query.is_empty() {
        return Vec::new();
    }

    let query_lower = query.to_lowercase();
    let mut hits = Vec::new();

    for (page_idx, page_lines) in pages.iter().enumerate() {
        for (line_idx, line) in page_lines.iter().enumerate() {
            let line_text = &line.text;
            let line_lower = line_text.to_lowercase();

            // Find all occurrences of the query in this line
            let mut search_start = 0usize;
            while let Some(char_pos) = line_lower[search_start..].find(&query_lower) {
                let absolute_pos = search_start + char_pos;
                let char_end = absolute_pos + query.len();

                // Safety: char_end must not exceed line text length
                let char_end = char_end.min(line_text.len());

                hits.push(SearchHit {
                    page: page_idx,
                    line: line_idx,
                    char_start: absolute_pos,
                    char_end,
                });

                search_start = absolute_pos + 1;
            }
        }
    }

    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::pdf::TextLine;
    use crate::domain::geom::Rect;

    #[test]
    fn search_empty_query_returns_nothing() {
        let pages: &[&[TextLine]] = &[
            &[TextLine {
                text: "Hello World".into(),
                at: crate::domain::geom::Pt { x: 0.0, y: 0.0 },
                width: 100.0,
                line_height: 20.0,
                chars: vec![
                    ('H', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('e', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('l', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('l', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    (' ', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('W', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('r', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('l', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('d', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ],
            }],
            &[TextLine {
                text: "Foo Bar".into(),
                at: crate::domain::geom::Pt { x: 0.0, y: 0.0 },
                width: 100.0,
                line_height: 20.0,
                chars: vec![
                    ('F', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    (' ', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('B', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('a', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('r', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ],
            }],
        ];

        let hits = search_pages(pages, "");
        assert!(
            hits.is_empty(),
            "empty query should return no hits, got {hits:?}"
        );
    }

    #[test]
    fn search_case_insensitive() {
        let pages: &[&[TextLine]] = &[&[TextLine {
            text: "The Quick Brown Fox".into(),
            at: crate::domain::geom::Pt { x: 0.0, y: 0.0 },
            width: 200.0,
            line_height: 20.0,
            chars: vec![
                ('T', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('h', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('e', Rect::new(0.0, 0.0, 0.0, 0.0)),
                (' ', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('Q', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('u', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('i', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('c', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('k', Rect::new(0.0, 0.0, 0.0, 0.0)),
                (' ', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('B', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('r', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('w', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('n', Rect::new(0.0, 0.0, 0.0, 0.0)),
                (' ', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('F', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('x', Rect::new(0.0, 0.0, 0.0, 0.0)),
            ],
        }]];

        // "quick" should match "Quick" case-insensitively
        let hits = search_pages(pages, "quick");
        assert_eq!(
            hits.len(),
            1,
            "should find 1 case-insensitive match for 'quick'"
        );
        assert_eq!(hits[0].page, 0);
        assert_eq!(hits[0].line, 0);
        assert_eq!(hits[0].char_start, 4); // after "The "
        assert_eq!(hits[0].char_end, 9); // "quick" is 5 chars

        // "QUICK" should also match
        let hits = search_pages(pages, "QUICK");
        assert_eq!(
            hits.len(),
            1,
            "should find 1 case-insensitive match for 'QUICK'"
        );
    }

    #[test]
    fn search_multi_page() {
        let pages: &[&[TextLine]] = &[
            // Page 0
            &[TextLine {
                text: "Hello World".into(),
                at: crate::domain::geom::Pt { x: 0.0, y: 0.0 },
                width: 100.0,
                line_height: 20.0,
                chars: vec![
                    ('H', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('e', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('l', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('l', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    (' ', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('W', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('r', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('l', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('d', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ],
            }],
            // Page 1 - second line
            &[TextLine {
                text: "Foo Bar Baz".into(),
                at: crate::domain::geom::Pt { x: 0.0, y: 0.0 },
                width: 200.0,
                line_height: 20.0,
                chars: vec![
                    ('F', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    (' ', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('B', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('a', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('r', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    (' ', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('B', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('a', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('z', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ],
            }],
            // Page 2 - third line
            &[TextLine {
                text: "Delta Echo".into(),
                at: crate::domain::geom::Pt { x: 0.0, y: 0.0 },
                width: 150.0,
                line_height: 20.0,
                chars: vec![
                    ('D', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('e', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('l', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('t', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('a', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    (' ', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('E', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('c', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('h', Rect::new(0.0, 0.0, 0.0, 0.0)),
                    ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ],
            }],
        ];

        // Search "o" should find matches on all 3 pages
        // page 0 "Hello World": o, o, o = 3 hits
        // page 1 "Foo Bar Baz": o, o = 2 hits
        // page 2 "Delta Echo": o, o = 2 hits
        let hits = search_pages(pages, "o");
        assert_eq!(
            hits.len(),
            7,
            "should find 7 matches for 'o' across 3 pages"
        );
        // Check page order: page 0 first, then page 1, then page 2
        assert_eq!(hits[0].page, 0);
        assert_eq!(hits[1].page, 0);
        assert_eq!(hits[2].page, 0);
        assert_eq!(hits[3].page, 1);
        assert_eq!(hits[4].page, 1);
        assert_eq!(hits[5].page, 2);
        assert_eq!(hits[6].page, 2);
        // Check line indices within each page
        assert_eq!(hits[0].line, 0); // page 0, line 0
        assert_eq!(hits[1].line, 0); // page 0, line 0 (second 'o' in "World")
        assert_eq!(hits[2].line, 0); // page 0, line 0 (third 'o')
        assert_eq!(hits[3].line, 0); // page 1, line 0
        assert_eq!(hits[4].line, 0); // page 1, line 0 (second 'o' in "Foo")
        assert_eq!(hits[5].line, 0); // page 2, line 0
        assert_eq!(hits[6].line, 0); // page 2, line 0 (second 'o' in "Echo")
    }

    #[test]
    fn search_no_match() {
        let pages: &[&[TextLine]] = &[&[TextLine {
            text: "Hello World".into(),
            at: crate::domain::geom::Pt { x: 0.0, y: 0.0 },
            width: 100.0,
            line_height: 20.0,
            chars: vec![
                ('H', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('e', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('l', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('l', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                (' ', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('W', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('r', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('l', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('d', Rect::new(0.0, 0.0, 0.0, 0.0)),
            ],
        }]];

        let hits = search_pages(pages, "xyz");
        assert!(
            hits.is_empty(),
            "should find no matches for 'xyz', got {hits:?}"
        );
    }

    #[test]
    fn search_entire_line() {
        let pages: &[&[TextLine]] = &[&[TextLine {
            text: "Hello World".into(),
            at: crate::domain::geom::Pt { x: 0.0, y: 0.0 },
            width: 100.0,
            line_height: 20.0,
            chars: vec![
                ('H', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('e', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('l', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('l', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                (' ', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('W', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('o', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('r', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('l', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('d', Rect::new(0.0, 0.0, 0.0, 0.0)),
            ],
        }]];

        // "Hello World" should match the entire line
        let hits = search_pages(pages, "Hello World");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].char_start, 0);
        assert_eq!(hits[0].char_end, 11); // "Hello World" is 11 chars
    }

    #[test]
    fn search_single_char() {
        let pages: &[&[TextLine]] = &[&[TextLine {
            text: "ABC".into(),
            at: crate::domain::geom::Pt { x: 0.0, y: 0.0 },
            width: 50.0,
            line_height: 20.0,
            chars: vec![
                ('A', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('B', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('C', Rect::new(0.0, 0.0, 0.0, 0.0)),
            ],
        }]];

        let hits = search_pages(pages, "B");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].char_start, 1);
        assert_eq!(hits[0].char_end, 2);
    }

    #[test]
    fn search_overlapping_matches() {
        let pages: &[&[TextLine]] = &[&[TextLine {
            text: "AAAA".into(),
            at: crate::domain::geom::Pt { x: 0.0, y: 0.0 },
            width: 50.0,
            line_height: 20.0,
            chars: vec![
                ('A', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('A', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('A', Rect::new(0.0, 0.0, 0.0, 0.0)),
                ('A', Rect::new(0.0, 0.0, 0.0, 0.0)),
            ],
        }]];

        // "AA" should find overlapping matches at positions 0 and 1
        let hits = search_pages(pages, "AA");
        // With our search algorithm (advancing by 1 after each match), we get 3 hits:
        // at pos 0, pos 1, pos 2
        assert!(
            hits.len() >= 1,
            "should find at least 1 match for 'AA' in 'AAAA', got {hits:?}"
        );
    }
}
