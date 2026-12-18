//! Built-in stamp presets.
//!
//! Stamps convey a review verdict from a fixed library rather than free text.
//! The set mixes status marks (`Approved`, `Rejected`, `Draft`), which draw
//! their word, with utility marks (`Check`, `Cross`), which draw a glyph.

use serde::{Deserialize, Serialize};

use super::style::{palette, Color};

/// Maximum length of a custom stamp text (spec R6).
pub const CUSTOM_STAMP_MAX_CHARS: usize = 32;

/// Colour a custom-text stamp draws with: the amber the built-in presets use
/// for in-progress marks (spec R8).
pub const CUSTOM_STAMP_COLOR: Color = palette::AMBER;

/// Why custom stamp text was rejected (spec R6 / AC6).
///
/// Returned by [`validate_custom_stamp_text`] and [`StampContent::custom`];
/// the picker shows the message inline and never panics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StampValidationError {
    /// The text is empty (or only whitespace).
    Empty,
    /// The text exceeds [`CUSTOM_STAMP_MAX_CHARS`] characters.
    TooLong { len: usize },
    /// The text contains a newline, carriage return or other control character.
    ControlChars,
}

impl std::fmt::Display for StampValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StampValidationError::Empty => {
                write!(f, "stamp text must not be empty")
            }
            StampValidationError::TooLong { len } => write!(
                f,
                "stamp text is {len} characters (maximum {CUSTOM_STAMP_MAX_CHARS})"
            ),
            StampValidationError::ControlChars => {
                write!(
                    f,
                    "stamp text must not contain newlines or control characters"
                )
            }
        }
    }
}

/// Trim and validate custom stamp text (spec R6).
///
/// Accepts 1..=[`CUSTOM_STAMP_MAX_CHARS`] characters after trimming, with no
/// newline, carriage return or other control character. Returns the trimmed
/// text to store, or the reason the picker must reject it inline.
pub fn validate_custom_stamp_text(text: &str) -> Result<String, StampValidationError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(StampValidationError::Empty);
    }
    let len = trimmed.chars().count();
    if len > CUSTOM_STAMP_MAX_CHARS {
        return Err(StampValidationError::TooLong { len });
    }
    if trimmed
        .chars()
        .any(|c| c == '\n' || c == '\r' || c.is_control())
    {
        return Err(StampValidationError::ControlChars);
    }
    Ok(trimmed.to_string())
}

/// Token a custom stamp text may carry for render-time date expansion
/// (v0.8.4 spec R7).
pub const DATE_TOKEN: &str = "%DATE%";

/// Expand `%DATE%` tokens to the stamp markup's creation date (v0.8.4 spec
/// R7 / NFR5).
///
/// Pure and deterministic: the same stored text and creation date always
/// produce the same drawn string, so every renderer (canvas screen draw,
/// export, future surfaces) can call this single helper. The stored text
/// itself is never rewritten: callers keep the literal `%DATE%` token and
/// expand only at paint time.
pub fn expand_stamp_date(text: &str, created: chrono::DateTime<chrono::Utc>) -> String {
    text.replace(DATE_TOKEN, &created.format("%Y-%m-%d").to_string())
}

/// What a stamp markup draws (spec R6-R8): one of the built-in presets,
/// reviewer-supplied text, or a user-loaded image.
///
/// The stored representation on [`super::markup::Markup`] keeps the parts
/// in separate fields (`stamp: Option<StampPreset>` plus the custom text
/// and optional image path), so v0.8.2 project JSON loads unchanged; this enum
/// is the single domain view renderers and the inspector consume, and its
/// serialisation is the stable tagged form if a standalone value is ever persisted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StampContent {
    /// One of the built-in presets (unchanged from v0.8.2).
    Preset { preset: StampPreset },
    /// Reviewer-supplied text, validated by [`StampContent::custom`].
    Custom { text: String },
    /// User-loaded image (logo, signature, symbol). Holds the file path.
    Image { path: String },
}

impl StampContent {
    /// Wrap a built-in preset.
    pub fn from_preset(preset: StampPreset) -> Self {
        Self::Preset { preset }
    }

    /// Validate and wrap custom stamp text (spec R6).
    pub fn custom(text: &str) -> Result<Self, StampValidationError> {
        Ok(Self::Custom {
            text: validate_custom_stamp_text(text)?,
        })
    }

    /// Wrap an image stamp with the given file path.
    pub fn image(path: String) -> Self {
        Self::Image { path }
    }

    /// Content a renderer draws, centred in the stamp bounds.
    pub fn drawn_text(&self) -> &str {
        match self {
            StampContent::Preset { preset } => preset.glyph(),
            StampContent::Custom { text } => text,
            StampContent::Image { .. } => "", // Image renders via texture, not text
        }
    }

    /// Colour the drawn content uses (spec R8: custom stamps are amber).
    pub fn color(&self) -> Color {
        match self {
            StampContent::Preset { preset } => preset.color(),
            StampContent::Custom { .. } => CUSTOM_STAMP_COLOR,
            StampContent::Image { .. } => palette::AMBER, // Neutral for image stamps
        }
    }

    /// Returns the image file path if this is an image stamp.
    pub fn image_path(&self) -> Option<&str> {
        match self {
            StampContent::Image { path } => Some(path),
            _ => None,
        }
    }
}

/// Built-in stamp presets (spec F-111).
///
/// Colours are grouped by meaning rather than being pairwise-distinct:
/// affirmative marks are green, negative marks red, and in-progress marks
/// amber. This mirrors the visual convention of check/cross marks and does
/// not try to give every preset a unique hue (contrast
/// [`crate::domain::ReviewStatus`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StampPreset {
    /// Signed-off status mark; draws its word.
    Approved,
    /// Not-accepted status mark; draws its word.
    Rejected,
    /// Work-in-progress status mark; draws its word.
    Draft,
    /// Affirmative utility mark; draws a tick glyph.
    Check,
    /// Negative utility mark; draws a cross glyph.
    Cross,
    /// User-loaded image (logo, signature, symbol). Draws the image.
    Image,
}

impl StampPreset {
    /// All presets in display order (stamp picker).
    pub const ALL: [StampPreset; 6] = [
        StampPreset::Approved,
        StampPreset::Rejected,
        StampPreset::Draft,
        StampPreset::Check,
        StampPreset::Cross,
        StampPreset::Image,
    ];

    /// Word label used in menus, pickers and accessibility text.
    ///
    /// Always a word, even for [`StampPreset::Check`] and
    /// [`StampPreset::Cross`], so UI controls stay readable. Use
    /// [`StampPreset::glyph`] for the content a renderer draws.
    pub fn label(self) -> &'static str {
        match self {
            StampPreset::Approved => "APPROVED",
            StampPreset::Rejected => "REJECTED",
            StampPreset::Draft => "DRAFT",
            StampPreset::Check => "CHECK",
            StampPreset::Cross => "CROSS",
            StampPreset::Image => "IMAGE",
        }
    }

    /// Content a renderer draws for this preset.
    ///
    /// Status marks draw their word; check/cross draw a glyph. Renderers should
    /// centre this within the stamp's bounds.
    pub fn glyph(self) -> &'static str {
        match self {
            StampPreset::Approved => "APPROVED",
            StampPreset::Rejected => "REJECTED",
            StampPreset::Draft => "DRAFT",
            StampPreset::Check => "✓",
            StampPreset::Cross => "✗",
            StampPreset::Image => "", // Image renders via texture, not glyph
        }
    }

    /// Stamp colour, grouped by meaning (not pairwise-distinct).
    pub fn color(self) -> Color {
        match self {
            StampPreset::Approved => palette::GREEN,
            StampPreset::Rejected => palette::RED,
            StampPreset::Draft => palette::AMBER,
            StampPreset::Check => palette::GREEN,
            StampPreset::Cross => palette::RED,
            StampPreset::Image => palette::AMBER, // Neutral colour for image stamps
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamp_preset_all_matches_spec_set() {
        assert_eq!(
            StampPreset::ALL,
            [
                StampPreset::Approved,
                StampPreset::Rejected,
                StampPreset::Draft,
                StampPreset::Check,
                StampPreset::Cross,
                StampPreset::Image,
            ]
        );
        assert_eq!(StampPreset::ALL.len(), 6);
    }

    #[test]
    fn stamp_preset_labels_are_words_glyphs_are_drawn_content() {
        for preset in StampPreset::ALL {
            assert!(!preset.label().is_empty());
            // Image glyph is empty string since it renders via texture
            if preset != StampPreset::Image {
                assert!(!preset.glyph().is_empty());
            }
        }
        assert_eq!(StampPreset::Approved.label(), "APPROVED");
        assert_eq!(StampPreset::Rejected.label(), "REJECTED");
        assert_eq!(StampPreset::Draft.label(), "DRAFT");
        assert_eq!(StampPreset::Check.label(), "CHECK");
        assert_eq!(StampPreset::Cross.label(), "CROSS");
        assert_eq!(StampPreset::Image.label(), "IMAGE");
        // Status marks draw their word; utility marks draw a glyph.
        assert_eq!(StampPreset::Approved.glyph(), "APPROVED");
        assert_eq!(StampPreset::Rejected.glyph(), "REJECTED");
        assert_eq!(StampPreset::Draft.glyph(), "DRAFT");
        assert_eq!(StampPreset::Check.glyph(), "✓");
        assert_eq!(StampPreset::Cross.glyph(), "✗");
        assert_eq!(StampPreset::Image.glyph(), ""); // Image renders via texture
    }

    #[test]
    fn stamp_preset_colors_group_by_meaning() {
        // Affirmative green, negative red, in-progress amber. Unlike
        // ReviewStatus, stamp presets are intentionally not pairwise-distinct.
        assert_eq!(StampPreset::Approved.color(), palette::GREEN);
        assert_eq!(StampPreset::Check.color(), palette::GREEN);
        assert_eq!(StampPreset::Rejected.color(), palette::RED);
        assert_eq!(StampPreset::Cross.color(), palette::RED);
        assert_eq!(StampPreset::Draft.color(), palette::AMBER);
        assert_eq!(StampPreset::Image.color(), palette::AMBER); // Neutral for image stamps
    }

    #[test]
    fn stamp_preset_serde_uses_snake_case() {
        let cases = [
            (StampPreset::Approved, "\"approved\""),
            (StampPreset::Rejected, "\"rejected\""),
            (StampPreset::Draft, "\"draft\""),
            (StampPreset::Check, "\"check\""),
            (StampPreset::Cross, "\"cross\""),
            (StampPreset::Image, "\"image\""),
        ];
        for (preset, json) in cases {
            assert_eq!(serde_json::to_string(&preset).expect("serialize"), json);
            let back: StampPreset = serde_json::from_str(json).expect("deserialize");
            assert_eq!(back, preset);
        }
    }

    // =========================================================================
    // v0.8.3 P3: custom text stamp (spec R6-R8, AC5/AC6)
    // =========================================================================

    #[test]
    fn custom_stamp_validation_accepts_trimmed_text() {
        // Whitespace is trimmed before storing (spec R6).
        assert_eq!(
            validate_custom_stamp_text("  AS NOTED  ").expect("valid text"),
            "AS NOTED"
        );
        // The maximum is inclusive: exactly 32 characters is accepted.
        let at_max = "x".repeat(CUSTOM_STAMP_MAX_CHARS);
        assert_eq!(
            validate_custom_stamp_text(&at_max).expect("32 chars is accepted"),
            at_max
        );
        // Non-ASCII counts by characters, not bytes.
        let unicode = "NCR \u{2013} 2";
        assert_eq!(
            validate_custom_stamp_text(unicode).expect("unicode text is accepted"),
            unicode
        );
    }

    #[test]
    fn custom_stamp_validation_rejects_empty_long_and_control() {
        // AC6: empty, >32 chars, newline; no panic on any of them.
        assert_eq!(
            validate_custom_stamp_text(""),
            Err(StampValidationError::Empty)
        );
        assert_eq!(
            validate_custom_stamp_text("   "),
            Err(StampValidationError::Empty)
        );
        let too_long = "x".repeat(CUSTOM_STAMP_MAX_CHARS + 1);
        assert_eq!(
            validate_custom_stamp_text(&too_long),
            Err(StampValidationError::TooLong {
                len: CUSTOM_STAMP_MAX_CHARS + 1
            })
        );
        assert_eq!(
            validate_custom_stamp_text("two\nlines"),
            Err(StampValidationError::ControlChars)
        );
        assert_eq!(
            validate_custom_stamp_text("two\rlines"),
            Err(StampValidationError::ControlChars)
        );
        assert_eq!(
            validate_custom_stamp_text("tab\there"),
            Err(StampValidationError::ControlChars)
        );
        // Errors render as readable inline feedback.
        assert_eq!(
            StampValidationError::Empty.to_string(),
            "stamp text must not be empty"
        );
    }

    #[test]
    fn stamp_content_view_maps_preset_and_custom() {
        // Built-in presets keep their word/glyph and colour through the view.
        let preset = StampContent::from_preset(StampPreset::Approved);
        assert_eq!(preset.drawn_text(), "APPROVED");
        assert_eq!(preset.color(), StampPreset::Approved.color());

        // Check/Cross keep drawing their glyph through the view.
        let check = StampContent::from_preset(StampPreset::Check);
        assert_eq!(check.drawn_text(), "\u{2713}");

        // Custom stamps draw the stored text in amber (spec R8).
        let custom = StampContent::custom("NCR-2").expect("valid custom text");
        assert_eq!(custom.drawn_text(), "NCR-2");
        assert_eq!(custom.color(), palette::AMBER);
        assert_eq!(custom.color(), StampPreset::Draft.color());

        // Image stamp draws empty text (renders via texture) and uses amber.
        let image = StampContent::image("/path/to/logo.png".to_string());
        assert_eq!(image.drawn_text(), "");
        assert_eq!(image.color(), palette::AMBER);
        assert_eq!(image.image_path(), Some("/path/to/logo.png"));
    }

    #[test]
    fn stamp_content_rejects_invalid_text() {
        assert!(StampContent::custom("").is_err());
        assert!(StampContent::custom("   ").is_err());
        assert!(StampContent::custom("line\nbreak").is_err());
        assert!(StampContent::custom(&"x".repeat(CUSTOM_STAMP_MAX_CHARS + 1)).is_err());
    }

    #[test]
    fn stamp_content_serialises_as_tagged_variants() {
        // Preset variant: stable tagged form.
        let preset = StampContent::from_preset(StampPreset::Draft);
        let json = serde_json::to_string(&preset).expect("serialize preset content");
        assert_eq!(json, "{\"type\":\"preset\",\"preset\":\"draft\"}");
        let back: StampContent = serde_json::from_str(&json).expect("deserialize preset content");
        assert_eq!(back, preset);

        // Custom variant roundtrips through save/load (spec R7).
        let custom = StampContent::custom("AS NOTED").expect("valid custom text");
        let json = serde_json::to_string(&custom).expect("serialize custom content");
        assert_eq!(json, "{\"type\":\"custom\",\"text\":\"AS NOTED\"}");
        let back: StampContent = serde_json::from_str(&json).expect("deserialize custom content");
        assert_eq!(back, custom);

        // Image variant roundtrips through save/load.
        let image = StampContent::image("/path/to/logo.png".to_string());
        let json = serde_json::to_string(&image).expect("serialize image content");
        assert_eq!(json, "{\"type\":\"image\",\"path\":\"/path/to/logo.png\"}");
        let back: StampContent = serde_json::from_str(&json).expect("deserialize image content");
        assert_eq!(back, image);
    }

    #[test]
    fn v082_stamp_preset_json_still_deserializes() {
        // Spec R7 / AC5: a v0.8.2 project stores plain preset strings; they
        // must keep deserialising unchanged (StampPreset itself is untouched).
        let cases = [
            ("\"approved\"", StampPreset::Approved),
            ("\"rejected\"", StampPreset::Rejected),
            ("\"draft\"", StampPreset::Draft),
            ("\"check\"", StampPreset::Check),
            ("\"cross\"", StampPreset::Cross),
        ];
        for (json, expected) in cases {
            let back: StampPreset = serde_json::from_str(json).expect("v0.8.2 stamp string");
            assert_eq!(back, expected);
        }
    }

    // =========================================================================
    // v0.8.4 P3: %DATE% render-time expansion (spec R7, AC7-AC8)
    // =========================================================================

    fn fixed_created() -> chrono::DateTime<chrono::Utc> {
        "2026-12-16T23:45:00Z".parse().expect("fixed created date")
    }

    #[test]
    fn custom_stamp_with_date_token_draws_creation_date() {
        // AC7: "CHECKED %DATE%" created 2026-12-16 draws "CHECKED 2026-12-16".
        assert_eq!(
            expand_stamp_date("CHECKED %DATE%", fixed_created()),
            "CHECKED 2026-12-16"
        );
        // The UTC date is used regardless of the time of day (error-handling
        // table: same-day renders are identical).
        let morning = "2026-12-16T00:30:00Z".parse().expect("morning stamp");
        assert_eq!(
            expand_stamp_date("CHECKED %DATE%", morning),
            "CHECKED 2026-12-16"
        );
    }

    #[test]
    fn custom_stamp_with_multiple_date_tokens_expands_every_occurrence() {
        // Spec section 7 P3 checklist: multiple tokens all expand.
        assert_eq!(
            expand_stamp_date("%DATE% / %DATE%", fixed_created()),
            "2026-12-16 / 2026-12-16"
        );
        // A bare token alone still expands.
        assert_eq!(expand_stamp_date("%DATE%", fixed_created()), "2026-12-16");
    }

    #[test]
    fn custom_stamp_without_date_token_is_drawn_unchanged() {
        // Text without the token passes through byte-for-byte; partial
        // overlaps like "%DATA%" or a lowercase token are not expanded.
        assert_eq!(expand_stamp_date("AS NOTED", fixed_created()), "AS NOTED");
        assert_eq!(expand_stamp_date("", fixed_created()), "");
        assert_eq!(expand_stamp_date("%DATA%", fixed_created()), "%DATA%");
        assert_eq!(expand_stamp_date("%date%", fixed_created()), "%date%");
    }

    #[test]
    fn custom_stamp_validation_limit_counts_the_token() {
        // AC7 / error-handling table: the 32-character limit applies to the
        // raw stored text including the token ("X%DATE%" at 33 raw chars is
        // rejected at creation exactly like any other long text).
        let mut at_limit = String::from("X");
        at_limit.push_str(DATE_TOKEN); // "X%DATE%" = 7 chars
        while at_limit.chars().count() < CUSTOM_STAMP_MAX_CHARS {
            at_limit.push('y');
        }
        assert_eq!(at_limit.chars().count(), CUSTOM_STAMP_MAX_CHARS);
        assert!(validate_custom_stamp_text(&at_limit).is_ok());

        let over = format!("{at_limit}z"); // 33 raw chars including the token
        assert_eq!(
            validate_custom_stamp_text(&over),
            Err(StampValidationError::TooLong {
                len: CUSTOM_STAMP_MAX_CHARS + 1
            })
        );
    }

    #[test]
    fn v083_project_json_roundtrips_date_token_intact() {
        // AC8: a v0.8.3 project whose stored text already contains the literal
        // characters %DATE% loads unchanged (stored text is never rewritten,
        // so expansion happens at paint time and old files stay byte-stable).
        let mut m = crate::domain::Markup::new(
            0,
            crate::domain::MarkupKind::Stamp,
            crate::domain::MarkupGeometry::Bounds(crate::domain::Rect::new(0.0, 0.0, 40.0, 24.0)),
            "t",
        );
        m.stamp = Some(StampPreset::Approved);
        m.custom_stamp = Some("CHECKED %DATE%".to_string());
        let json = serde_json::to_string(&m).expect("serialize markup");
        assert!(
            json.contains("CHECKED %DATE%"),
            "token stays literal on disk"
        );
        let back: crate::domain::Markup = serde_json::from_str(&json).expect("deserialize markup");
        assert_eq!(back.custom_stamp.as_deref(), Some("CHECKED %DATE%"));

        // A hand-written v0.8.3 markup JSON with the token (as the feature
        // predates v0.8.4) also deserialises with the token intact.
        let v083 = format!(
            "{{\"id\":\"{}\",\"page\":0,\"kind\":\"stamp\",\"geometry\":{{\"bounds\":{{\"x\":0.0,\"y\":0.0,\"w\":40.0,\"h\":24.0}}}},\"style\":{},\"author\":\"t\",\"subject\":\"Stamp\",\"stamp\":\"approved\",\"custom_stamp\":\"CHECKED %DATE%\",\"created\":\"2026-12-15T12:00:00Z\",\"modified\":\"2026-12-15T12:00:00Z\"}}",
            uuid::Uuid::new_v4(),
            serde_json::to_string(&crate::domain::MarkupKind::Stamp.default_style())
                .expect("style json")
        );
        let back: crate::domain::Markup = serde_json::from_str(&v083).expect("v0.8.3 markup");
        assert_eq!(back.custom_stamp.as_deref(), Some("CHECKED %DATE%"));
        // ...and now renders the creation date (AC8).
        assert_eq!(
            expand_stamp_date(
                back.custom_stamp.as_deref().expect("custom stamp"),
                back.created
            ),
            "CHECKED 2026-12-15"
        );
    }
}
