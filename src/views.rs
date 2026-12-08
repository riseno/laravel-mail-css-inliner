use laravel::view::minijinja::{AutoEscape, Environment, State, Value};

use crate::inliner::Inliner;

/// The frame of every email that extends `laravel::mail.message`, or your copy of it.
const LAYOUT: &str = "laravel::mail.layout";

/// Adds the `inline_css` filter, and wraps the mail layout in it, so the whole rendered email is
/// inlined.
pub(crate) fn install(environment: &mut Environment<'static>, inliner: Inliner) {
    environment.add_filter("inline_css", move |state: &State, html: String| {
        let html = if is_text(state) {
            html
        } else {
            inliner.inline_or_keep(html)
        };

        Value::from_safe_string(html)
    });

    let Ok(layout) = environment.get_template(LAYOUT) else {
        return;
    };
    let mut source = layout.source();
    // MiniJinja drops a template's last line break, which is no longer last once wrapped.
    if !environment.keep_trailing_newline() {
        source = source.strip_suffix('\n').unwrap_or(source);
        source = source.strip_suffix('\r').unwrap_or(source);
    }
    let wrapped = format!("{{% filter inline_css %}}{source}{{% endfilter %}}");
    // A layout that doesn't compile once wrapped fails as it is when it renders.
    let _ = environment.add_template_owned(LAYOUT, wrapped);
}

/// Whether this render makes a text body: the one `Message::view` generates, or a view given to
/// `Message::text`.
fn is_text(state: &State) -> bool {
    state.auto_escape() == AutoEscape::None
        || state.lookup("mail_text").is_some_and(|text| text.is_true())
}

#[cfg(test)]
mod tests {
    use laravel::view::minijinja::context;

    use super::*;

    fn environment() -> Environment<'static> {
        let mut environment = Environment::new();
        // As Laravel renders an HTML view.
        environment.set_auto_escape_callback(|_| AutoEscape::Html);
        environment
            .add_template(
                LAYOUT,
                "<style>h1 { color: red; }</style>{% block content %}{% endblock %}\n",
            )
            .unwrap();
        environment
            .add_template(
                "mail.shipped",
                r#"{% extends "laravel::mail.layout" %}{% block content %}<h1>Shipped</h1>{% endblock %}"#,
            )
            .unwrap();
        install(&mut environment, Inliner::new(Vec::new()));
        environment
    }

    #[test]
    fn the_layout_is_inlined_with_the_blocks_that_extend_it() {
        let environment = environment();

        let html = environment
            .get_template("mail.shipped")
            .unwrap()
            .render(context! { mail_text => false })
            .unwrap();

        assert!(
            html.contains(r#"<h1 style="color: red;">Shipped</h1>"#),
            "{html}"
        );
    }

    #[test]
    fn the_text_render_is_left_alone() {
        let environment = environment();

        let text = environment
            .get_template("mail.shipped")
            .unwrap()
            .render(context! { mail_text => true })
            .unwrap();

        assert_eq!(text, "<style>h1 { color: red; }</style><h1>Shipped</h1>");
    }

    #[test]
    fn views_outside_the_layout_can_use_the_filter() {
        let mut environment = environment();
        environment
            .add_template(
                "mail.standalone",
                "{% filter inline_css %}<style>p { margin: 0; }</style><p>Hi</p>{% endfilter %}",
            )
            .unwrap();

        let html = environment
            .get_template("mail.standalone")
            .unwrap()
            .render(context! {})
            .unwrap();

        assert!(html.contains(r#"<p style="margin: 0;">Hi</p>"#), "{html}");
    }
}
