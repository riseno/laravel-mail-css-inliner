use std::panic;
use std::path::PathBuf;

use css_inline::{CssInliner, KeepUninlinedCss, TagHandling};

/// Moves the CSS of an email's `<style>` tags, and of the configured stylesheets, into `style`
/// attributes.
#[derive(Debug, Clone)]
pub(crate) struct Inliner {
    css_files: Vec<PathBuf>,
    css_to_attributes: bool,
}

impl Inliner {
    pub(crate) const fn new(css_files: Vec<PathBuf>) -> Self {
        Self {
            css_files,
            css_to_attributes: false,
        }
    }

    /// Whether the HTML attributes that repeat the inlined CSS, such as `bgcolor`, are added.
    pub(crate) const fn css_to_attributes(mut self, enabled: bool) -> Self {
        self.css_to_attributes = enabled;
        self
    }

    /// The HTML with its CSS inlined, or the HTML as it is, with a warning, when inlining fails.
    pub(crate) fn inline_or_keep(&self, html: String) -> String {
        // A panic in the inliner mustn't keep the email from being sent either.
        let inlined = panic::catch_unwind(|| self.inline(&html))
            .unwrap_or_else(|_| Err("the inliner panicked".to_owned()));

        match inlined {
            Ok(inlined) => inlined,
            Err(error) => {
                tracing::warn!(%error, "The email's CSS couldn't be inlined, so it is sent as it is");
                html
            }
        }
    }

    fn inline(&self, html: &str) -> Result<String, String> {
        // Read on every email, so an edited stylesheet shows without a restart, as views do.
        let mut extra_css = String::new();
        for path in &self.css_files {
            let css = std::fs::read_to_string(path)
                .map_err(|error| format!("{} can't be read: {error}", path.display()))?;
            extra_css.push_str(&css);
            extra_css.push('\n');
        }

        let mut options = CssInliner::options()
            // A `link` tag could point anywhere the server can reach, so it's never fetched. The
            // tag stays for the mail clients that fetch it themselves.
            .link_tags(TagHandling::Keep)
            // The rules a `style` attribute can't hold, such as `@media`, `@font-face` and
            // `:hover`, stay in their `<style>` tag for the mail clients that read it.
            .keep_uninlined_css(KeepUninlinedCss::All)
            .css_to_attributes(self.css_to_attributes);
        if !extra_css.is_empty() {
            // It goes after the email's own CSS, and what of it can't be inlined goes in a
            // `<style>` tag at the end of `<head>`.
            options = options.extra_css(extra_css);
        }

        options
            .build()
            .inline(html)
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::io::ErrorKind;
    use std::net::TcpListener;

    use super::*;

    const STYLESHEET: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/app/resources/css/mail.css"
    );

    fn inline(html: &str) -> String {
        Inliner::new(Vec::new()).inline(html).unwrap()
    }

    /// The declarations of the `style` attribute of the element whose opening tag starts with
    /// `start`. A set, because css-inline's order for them isn't part of what the test checks.
    fn declarations<'a>(html: &'a str, start: &str) -> BTreeSet<&'a str> {
        let from = html
            .find(start)
            .unwrap_or_else(|| panic!("no {start} in:\n{html}"));
        let tag = &html[from..from + html[from..].find('>').unwrap()];
        let style = tag
            .split("style=\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();

        style
            .split(';')
            .map(str::trim)
            .filter(|declaration| !declaration.is_empty())
            .collect()
    }

    #[test]
    fn class_and_tag_selectors_become_inline_styles() {
        let html = inline(
            "<style>p { margin: 0; } .lead { color: #09090b; }</style>\
             <p class=\"lead\">Shipped</p>",
        );

        assert!(
            html.contains(r#"<p class="lead" style="margin: 0;color: #09090b;">Shipped</p>"#),
            "{html}"
        );
        assert!(!html.contains("<style>"), "{html}");
    }

    #[test]
    fn media_queries_stay_in_a_style_tag() {
        let html = inline(
            "<style>.inner { width: 560px; } \
             @media (max-width: 600px) { .inner { width: 100% !important; } }</style>\
             <table class=\"inner\"></table>",
        );

        assert!(
            html.contains(r#"<table class="inner" style="width: 560px;">"#),
            "{html}"
        );
        assert!(
            html.contains(
                "<style>@media (max-width: 600px) { .inner { width: 100% !important; } }"
            ),
            "{html}"
        );
    }

    #[test]
    fn rules_that_cant_be_inlined_stay_in_a_style_tag() {
        let html = inline(
            "<head><style>\
             @font-face { font-family: Inter; src: url(https://acme.test/inter.woff2); }\
             a { color: #09090b; } a:hover { color: #71717b; } a:focus { outline: 2px solid; }\
             p::before { content: \"→\"; }\
             </style></head><p><a href=\"/\">Track</a></p>",
        );

        assert!(
            html.contains(r#"<a href="/" style="color: #09090b;">"#),
            "{html}"
        );
        let (_, style) = html.split_once("<style>").unwrap();
        let (style, _) = style.split_once("</style>").unwrap();
        assert_eq!(
            style,
            "@font-face { font-family: Inter; src: url(https://acme.test/inter.woff2); }\n\
             a:hover { color: #71717b; }\n\
             a:focus { outline: 2px solid; }\n\
             p::before { content: \"→\"; }"
        );
    }

    #[test]
    fn inline_styles_win_unless_the_stylesheet_says_important() {
        let html = inline(
            "<style>a { color: blue; font-weight: 600; } \
             .button { background: white !important; }</style>\
             <a class=\"button\" style=\"color: red; background: black;\">Track</a>",
        );

        assert_eq!(
            declarations(&html, "<a class=\"button\""),
            BTreeSet::from([
                "font-weight: 600",
                "color: red",
                "background: white !important"
            ]),
            "{html}"
        );
    }

    #[test]
    fn remote_stylesheets_are_never_fetched() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        server.set_nonblocking(true).unwrap();
        let link = format!(
            r#"<link rel="stylesheet" href="http://{}/mail.css">"#,
            server.local_addr().unwrap()
        );

        let html = inline(&format!("{link}<p>Shipped</p>"));

        assert!(html.contains(&link), "{html}");
        let accepted = server.accept().map(drop).map_err(|error| error.kind());
        assert_eq!(accepted, Err(ErrorKind::WouldBlock));
    }

    #[test]
    fn local_stylesheets_are_added_to_the_head() {
        let html = Inliner::new(vec![STYLESHEET.into()])
            .inline(r#"<html><head><title>Shipped</title></head><p class="notice">Shipped</p>"#)
            .unwrap();

        assert!(
            html.contains(r#"<p class="notice" style="text-transform: uppercase;">"#),
            "{html}"
        );
        assert!(
            html.contains(
                "<title>Shipped</title><style>.notice:hover { text-decoration: underline; }</style></head>"
            ),
            "{html}"
        );
    }

    #[test]
    fn local_stylesheets_are_inlined_into_html_without_a_head() {
        let html = Inliner::new(vec![STYLESHEET.into()])
            .inline(r#"<p class="notice">Shipped</p>"#)
            .unwrap();

        assert!(
            html.contains(r#"<p class="notice" style="text-transform: uppercase;">"#),
            "{html}"
        );
        assert!(
            html.contains("<style>.notice:hover { text-decoration: underline; }</style></head>"),
            "{html}"
        );
    }

    #[test]
    fn css_can_be_repeated_in_html_attributes() {
        let html = Inliner::new(Vec::new())
            .css_to_attributes(true)
            .inline(
                "<style>td { background-color: #09090b; text-align: center; }</style>\
                 <table><tr><td>Track</td></tr></table>",
            )
            .unwrap();

        assert!(
            html.contains(
                r##"<td bgcolor="#09090b" align="center" style="background-color: #09090b;text-align: center;">"##
            ),
            "{html}"
        );
    }

    #[test]
    fn malformed_rules_are_skipped_and_the_rest_inlined() {
        let html = inline(
            "<style>p > > a { color: red; } p { margin: 0; } h2 { color: blue</style>\
             <p>Hi</p><h2>Shipped</h2>",
        );

        assert!(html.contains(r#"<p style="margin: 0;">Hi</p>"#), "{html}");
        assert!(
            html.contains(r#"<h2 style="color: blue;">Shipped</h2>"#),
            "{html}"
        );
    }

    #[test]
    fn deeply_nested_html_is_inlined() {
        let depth = 5_000;
        let html = format!(
            "<style>p {{ margin: 0; }}</style>{}<p>Shipped</p>{}",
            "<div>".repeat(depth),
            "</div>".repeat(depth)
        );

        let html = Inliner::new(Vec::new()).inline_or_keep(html);

        assert!(html.contains(r#"<p style="margin: 0;">Shipped</p>"#));
    }

    #[test]
    fn a_failure_keeps_the_html_as_it_is() {
        let html = "<style>h1 { color: red; }</style><h1>Shipped</h1>".to_owned();
        let inliner = Inliner::new(vec!["/missing/mail.css".into()]);

        assert!(
            inliner
                .inline(&html)
                .unwrap_err()
                .contains("/missing/mail.css")
        );
        assert_eq!(inliner.inline_or_keep(html.clone()), html);
    }
}
