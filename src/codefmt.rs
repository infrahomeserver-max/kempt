//! Built-in formatters for the common text formats that cannot be streamed like JSON and XML: SQL, CSS/SCSS/Less, HTML,
//! YAML, TOML and Markdown. They are pure Rust and compiled into the program, so nothing has to be installed. They
//! work on the whole text in memory (the same size limit as the external tools applies).

use crate::jsonfmt::INDENT_TAB;
use anyhow::{Result, anyhow, bail};

/// Names shown in the Help window: (what it formats, file types).
pub const BUILTIN: [(&str, &str); 6] = [
    ("SQL", "sql"),
    ("CSS, SCSS, Less", "css, scss, less"),
    ("HTML", "html, htm, xhtml"),
    ("YAML", "yaml, yml"),
    ("TOML", "toml"),
    ("Markdown", "md, markdown"),
];

pub fn supports(ext: &str) -> bool {
    matches!(ext, "sql" | "css" | "scss" | "less" | "html" | "htm" | "xhtml" | "yaml" | "yml" | "toml" | "md" | "markdown")
}

fn width(indent: usize) -> usize {
    if indent == INDENT_TAB { 4 } else { indent.clamp(1, 16) }
}

fn css(text: &str, ext: &str, indent: usize) -> Result<String> {
    let syntax = match ext {
        "scss" => malva::Syntax::Scss,
        "less" => malva::Syntax::Less,
        _ => malva::Syntax::Css,
    };
    let mut o = malva::config::FormatOptions::default();
    o.layout.use_tabs = indent == INDENT_TAB;
    o.layout.indent_width = width(indent);
    malva::format_text(text, syntax, &o).map_err(|e| anyhow!("CSS: {e}"))
}

pub fn format(ext: &str, text: &str, indent: usize) -> Result<String> {
    let w = width(indent);
    let tabs = indent == INDENT_TAB;
    match ext {
        "sql" => {
            let o = sqlformat::FormatOptions {
                indent: if tabs { sqlformat::Indent::Tabs } else { sqlformat::Indent::Spaces(w as u8) },
                uppercase: Some(true),
                lines_between_queries: 2,
                ..Default::default()
            };
            let mut out = sqlformat::format(text, &sqlformat::QueryParams::None, &o);
            if !out.ends_with('\n') {
                out.push('\n');
            }
            Ok(out)
        }
        "css" | "scss" | "less" => css(text, ext, indent),
        "html" | "htm" | "xhtml" => {
            let mut o = markup_fmt::config::FormatOptions::default();
            o.layout.use_tabs = tabs;
            o.layout.indent_width = w;
            markup_fmt::format_text(text, markup_fmt::Language::Html, &o, |code, hints| -> Result<std::borrow::Cow<'_, str>> {
                // <style> blocks are formatted too; <script> blocks are left as written
                Ok(match hints.ext {
                    "css" | "scss" | "less" => css(code, hints.ext, indent).unwrap_or_else(|_| code.to_string()).into(),
                    _ => code.into(),
                })
            })
            .map_err(|e| anyhow!("HTML: {e}"))
        }
        "yaml" | "yml" => {
            let mut o = pretty_yaml::config::FormatOptions::default();
            o.layout.indent_width = w;
            pretty_yaml::format_text(text, &o).map_err(|e| anyhow!("YAML: {e}"))
        }
        "toml" => {
            let o = taplo::formatter::Options { indent_string: if tabs { "\t".into() } else { " ".repeat(w) }, ..Default::default() };
            // refuse to touch a file that is not valid TOML
            let parse = taplo::parser::parse(text);
            if let Some(e) = parse.errors.first() {
                bail!("TOML: {e}");
            }
            Ok(taplo::formatter::format(text, o))
        }
        "md" | "markdown" => {
            let cfg = dprint_plugin_markdown::configuration::ConfigurationBuilder::new().build();
            let pool = dprint_plugin_markdown::ArenaPool::default();
            match dprint_plugin_markdown::format_text(text, &cfg, &pool, |_, _, _| Ok(None)) {
                Ok(Some(s)) => Ok(s),
                Ok(None) => Ok(text.to_string()),
                Err(e) => bail!("Markdown: {e}"),
            }
        }
        _ => bail!("no built-in formatter for .{ext}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(ext: &str, s: &str) -> String {
        format(ext, s, 2).unwrap()
    }
    #[test]
    fn every_builtin_is_idempotent() {
        let cases = [
            ("sql", "select a,b from t where x=1 and y in (select 1) order by a"),
            ("css", "a{color:red;background:url(x.png)}\n@media (min-width:1px){b{margin:0 auto}}"),
            ("scss", "$c: red;\n.a{ .b{ color:$c } }"),
            ("less", "@c: red;\n.a{ .b{ color:@c } }"),
            ("html", "<div><p>hi <b>x</b></p><ul><li>a</li><li>b</li></ul><style>a{color:red}</style></div>"),
            ("yaml", "a:   1\nb:\n    - x\n    -   y # c\n"),
            ("toml", "a=1\n[x]\nb   =   [1,2]\n"),
            ("md", "# Title\nSome   text\n* a\n* b\n\n\n\n```js\nx\n```\n"),
        ];
        for (ext, src) in cases {
            let once = f(ext, src);
            assert_ne!(once, "", "{ext}");
            assert_eq!(f(ext, &once), once, "{ext} is not stable");
        }
    }
    #[test]
    fn content_is_kept() {
        assert!(f("yaml", "a:   1 # keep me\n").contains("# keep me"));
        assert!(f("toml", "a=1 # keep me\n").contains("# keep me"));
        assert!(f("css", "a{color:red}/* keep */").contains("/* keep */"));
        assert!(f("html", "<p>hello   world</p>").contains("hello"));
        assert!(f("sql", "select 'it''s' from t").contains("'it''s'"));
        assert!(f("md", "* a\n* b\n").contains("- a"));
    }
    #[test]
    fn broken_input_is_refused() {
        assert!(format("toml", "a = = 1\n", 2).is_err());
        assert!(format("yaml", "a: [1, 2\n", 2).is_err());
    }
    #[test]
    fn tabs_and_widths() {
        assert!(format("css", "a{color:red}", INDENT_TAB).unwrap().contains("\tcolor"));
        assert!(format("css", "a{color:red}", 4).unwrap().contains("    color"));
    }
}
