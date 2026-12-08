# laravel-mail-css-inliner

CSS inlining for [Laravel Rust](https://laravel.com/rust) mail, the counterpart of [fedeisas/laravel-mail-css-inliner](https://github.com/fedeisas/laravel-mail-css-inliner) for PHP. Some mail clients ignore `<style>` tags, so the [mail docs](https://laravel.com/rust/docs/mail#customizing-the-layout) warn that CSS in a mail view's `head` block can't be relied on. This crate moves that CSS, and the layout's own, into the `style` attributes of the elements it matches, with [css-inline](https://crates.io/crates/css-inline), every time an email renders.

Requires Rust 1.99 or newer and `laravel-rust` 0.2.0 with its `minijinja` feature, which is on by default. The crate isn't on crates.io yet, so add it from git:

```toml
laravel-mail-css-inliner = { git = "https://github.com/riseno/laravel-mail-css-inliner" }
```

Then register the provider in `src/app.rs`:

```rust
.with_providers(|providers| {
    providers.add(laravel_mail_css_inliner::CssInlinerServiceProvider);
})
```

Nothing else changes in your application: mailables, mailers and tests stay as they are.

## Configuration

| Variable | Default | What it sets |
| --- | --- | --- |
| `MAIL_CSS_INLINER_ENABLED` | `true` | Whether email is inlined. With `false` the provider does nothing |
| `MAIL_CSS_INLINER_FILES` | *none* | Local stylesheets to inline into every email, separated by commas, such as `resources/css/mail.css`. A relative path resolves against the application's base path |

The stylesheets are read each time an email renders, so an edited file shows on the next email without a restart. They go in a `<style>` tag at the end of the email's `<head>`, after its own, so a rule in them wins over an equally specific rule of the layout's. `CssInlinerConfig` is an ordinary [configuration section](https://laravel.com/rust/docs/configuration), so `with_config` can change either setting.

## What is inlined

The provider wraps `laravel::mail.layout`, the frame of every email, in an `inline_css` filter. So the CSS is inlined in every email whose view extends `laravel::mail.message` or `laravel::mail.layout`, or your copy of them in `resources/views/vendor/laravel/mail/`:

- the layout's own `<style>` tag, the `head` block of your views, and the stylesheets in `MAIL_CSS_INLINER_FILES`
- whichever mailer sends the email: Resend, SES, `log`, `failover` and your own transports, because the CSS is inlined when the email renders, before a mailer sees it
- email that is sent, queued, or sent in the background, and the email that `mail::fake()` records
- [previews](https://laravel.com/rust/docs/mail#previewing-mail), so the browser shows what is sent

Before and after, from this crate's tests:

```html
<h1>Order #42 shipped</h1>
<p class="notice">It arrives on Friday.</p>

<h1 style="margin: 0 0 24px;color: #09090b;font-size: 22px;font-weight: 600;line-height: 1.3;letter-spacing: -0.02em;">Order #42 shipped</h1>
<p class="notice" style="color: #b91c1c;margin: 0 0 16px;">It arrives on Friday.</p>
```

Styles that are already inline, such as the components', keep their place: a declaration in a `style` attribute wins over the stylesheet's, unless only the stylesheet's is `!important`. So the button stays white on black, though the layout underlines links in the content.

A rule that a `style` attribute can't hold stays in its `<style>` tag, for the mail clients that read it:

- at-rules, such as `@media`, which responsive email depends on, and `@font-face`
- rules with pseudo-classes and pseudo-elements, such as `a:hover`, `a:focus` and `p::before`
- rules that match nothing in this email, such as the layout's rule for `h2` in an email without one

A rule that was inlined is taken out of the `<style>` tag, and a tag left empty is removed.

## What isn't

- The text body, attachments, inline images, headers and tags. They stay byte for byte as Laravel rendered them.
- HTML given as a string, as in `Message::new().html("<p>..</p>")`, and views that don't extend the mail layout. A view of your own can opt in by wrapping its markup in the filter: `{% filter inline_css %}..{% endfilter %}`.
- Rules css-inline can't parse. It skips them and inlines the rest.

css-inline parses the email as a browser does and writes it out again. So the HTML that is sent has `<tbody>` in its tables, characters in place of entities such as `&copy;`, and attributes in css-inline's order.

## Security

Remote stylesheets are never fetched, so an email can't make the server request a URL. css-inline is built without its `http` and `file` features, and `<link>` stylesheets aren't loaded. The `<link>` tags stay in the email for the mail clients that fetch them themselves. The only files the crate reads are the ones you list in `MAIL_CSS_INLINER_FILES`.

## Errors

Inlining never stops an email. When a stylesheet in `MAIL_CSS_INLINER_FILES` can't be read, or css-inline fails or panics, the crate logs a warning and the email is sent with its HTML as it was rendered.

## Why the views

Laravel Rust 0.2.0 has no event before an email is sent, and a `Transport` receives an `Email` it can't change. A wrapper around a transport could only rewrite the HTML of a transport it builds itself, never Resend's, SES's or a failover mailer's. So the crate works on the views instead, through `ViewConfig::minijinja`, which every MiniJinja environment applies after Laravel's own setup. An application that renders `.html` views with an engine other than MiniJinja isn't inlined.

## Testing

`mail::fake()` records the email as it rendered, so `html()` in your mail assertions returns the inlined HTML. To assert on the HTML before inlining, add this override to `with_envs` in `src/testing.rs`:

```rust
("MAIL_CSS_INLINER_ENABLED", "false"),
```

This crate's own unit tests sit next to the code they test: selectors, media queries, the rules that stay in `<style>`, inline styles, remote and local stylesheets, malformed CSS, failures, and the layout wrapper and its text render. `tests/mail.rs` sends a real mailable, with an attachment, an inline image, a header and a tag, through a transport that keeps what it is given. It checks the inlined HTML, that everything else is the same as without the crate, the setting that turns it off, a stylesheet that can't be read, and the preview. Nothing in them reaches the network.

## License

MIT. See [LICENSE](LICENSE).
