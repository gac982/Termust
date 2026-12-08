use std::collections::HashMap;

use gtk::prelude::*;
use gtk4 as gtk;
use termust_syntax::HighlightKind;
use termust_text_render::Theme;

/// Colores del resaltado derivados del tema del terminal.
#[derive(Clone, Debug)]
pub struct ViewerColors {
    keyword: String,
    string: String,
    comment: String,
    function: String,
    type_: String,
    number: String,
    constant: String,
    property: String,
    variable: String,
    operator: String,
    punctuation: String,
    escape: String,
    attribute: String,
}

impl ViewerColors {
    pub fn from_theme(theme: &Theme) -> Self {
        let hex =
            |rgb: termust_core::terminal::Rgb| format!("#{:02x}{:02x}{:02x}", rgb.r, rgb.g, rgb.b);
        let blend = termust_core::theme::blend;
        Self {
            keyword: hex(theme.palette[4]),
            string: hex(theme.palette[2]),
            comment: hex(blend(theme.bg, theme.fg, 0.55)),
            function: hex(theme.palette[5]),
            type_: hex(theme.palette[6]),
            number: hex(theme.palette[3]),
            constant: hex(theme.palette[5]),
            property: hex(theme.palette[7]),
            variable: hex(theme.fg),
            operator: hex(theme.fg),
            punctuation: hex(blend(theme.bg, theme.fg, 0.65)),
            escape: hex(theme.palette[3]),
            attribute: hex(theme.palette[6]),
        }
    }

    pub(super) fn color(&self, kind: HighlightKind) -> &str {
        match kind {
            HighlightKind::Keyword => &self.keyword,
            HighlightKind::String => &self.string,
            HighlightKind::Comment => &self.comment,
            HighlightKind::Function => &self.function,
            HighlightKind::Type => &self.type_,
            HighlightKind::Number => &self.number,
            HighlightKind::Constant => &self.constant,
            HighlightKind::Property => &self.property,
            HighlightKind::Variable => &self.variable,
            HighlightKind::Operator => &self.operator,
            HighlightKind::Punctuation => &self.punctuation,
            HighlightKind::Escape => &self.escape,
            HighlightKind::Attribute => &self.attribute,
        }
    }
}

pub(super) fn create_tags(
    buffer: &gtk::TextBuffer,
    colors: &ViewerColors,
) -> HashMap<HighlightKind, gtk::TextTag> {
    use HighlightKind as K;
    let mut tags = HashMap::new();
    for kind in [
        K::Keyword,
        K::String,
        K::Comment,
        K::Function,
        K::Type,
        K::Number,
        K::Constant,
        K::Property,
        K::Variable,
        K::Operator,
        K::Punctuation,
        K::Escape,
        K::Attribute,
    ] {
        let tag = gtk::TextTag::builder()
            .name(format!("termust-syntax-{kind:?}"))
            .build();
        tag.set_foreground(Some(colors.color(kind)));
        if kind == K::Comment {
            tag.set_style(gtk::pango::Style::Italic);
        }
        if kind == K::Keyword {
            tag.set_weight(600);
        }
        buffer.tag_table().add(&tag);
        tags.insert(kind, tag);
    }
    tags
}
