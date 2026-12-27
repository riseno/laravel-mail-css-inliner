# laravel-mail-css-inliner

Inlines the CSS of every HTML email [Laravel Rust](https://laravel.com/rust) sends.

## Why

Some mail clients ignore `<style>` tags, so the [mail docs](https://laravel.com/rust/docs/mail#customizing-the-layout) warn that CSS in a mail view's `head` block can't be relied on.
This crate moves that CSS, and the layout's own, into the `style` attributes of the elements it matches, with [css-inline](https://crates.io/crates/css-inline), every time an email renders.
It is the counterpart of [fedeisas/laravel-mail-css-inliner](https://github.com/fedeisas/laravel-mail-css-inliner) for PHP.

## Requirements

- Rust 1.99 or newer.
- `laravel-rust` 0.7.0 with its `minijinja` feature, which is on by default. For `laravel-rust` 0.5, use `laravel-mail-css-inliner = "0.5"`; for `laravel-rust` 0.4, use `laravel-mail-css-inliner = "0.4"`; for `laravel-rust` 0.3, use `laravel-mail-css-inliner = "0.2"`; for 0.2, use `"0.1"`.

## Install

```toml
laravel-mail-css-inliner = "0.6"
```

## At a glance

```rust
// src/app.rs: inline every email that extends the mail layout.
.with_providers(|providers| {
    providers.add(laravel_mail_css_inliner::CssInlinerServiceProvider);
})
```

```sh
# .env: inline local stylesheets too, separated by commas.
MAIL_CSS_INLINER_FILES=resources/css/mail.css
# Repeat the CSS in attributes such as bgcolor, for classic Outlook.
MAIL_CSS_INLINER_CSS_TO_ATTRIBUTES=true
# Or turn inlining off.
MAIL_CSS_INLINER_ENABLED=false
```

```jinja
{# A view that doesn't extend the mail layout opts in with the filter. #}
{% filter inline_css %}<style>p { margin: 0; }</style><p>Hi</p>{% endfilter %}
```

Nothing else changes: mailables, mailers and tests stay as they are.

## Contents

- [Configure](#configure)
- [What is inlined](#what-is-inlined)
- [Inline other views](#inline-other-views)
- [Test your mail](#test-your-mail)
- [Failures and remote stylesheets](#failures-and-remote-stylesheets)
- [Limits](#limits)
- [License](#license)

## Configure

Three environment variables add stylesheets to every email, repeat the CSS in HTML attributes, or turn inlining off.

```sh
MAIL_CSS_INLINER_FILES=resources/css/mail.css,resources/css/brand.css
```

| Variable | Default | What it sets |
| --- | --- | --- |
| `MAIL_CSS_INLINER_ENABLED` | `true` | Whether email is inlined. With `false` the provider does nothing |
| `MAIL_CSS_INLINER_FILES` | *none* | Local stylesheets inlined into every email, separated by commas. A relative path resolves against the application's base path |
| `MAIL_CSS_INLINER_CSS_TO_ATTRIBUTES` | `false` | Whether the inlined CSS is repeated in HTML attributes, such as `bgcolor`, `align`, `valign`, `width` and `height`, for the mail clients that ignore CSS, such as classic Outlook. Attributes already on an element stay as they are |

- The stylesheets are read each time an email renders, so an edited file shows on the next email without a restart.
- They are inlined after the email's own CSS, so a rule in them wins over an equally specific rule of the layout's. What of them a `style` attribute can't hold goes in a `<style>` tag at the end of the email's `<head>`.
- `CssInlinerConfig` is an ordinary [configuration section](https://laravel.com/rust/docs/configuration), so `with_config` can change any of these settings.

## What is inlined

Every email whose view extends `laravel::mail.message` or `laravel::mail.layout`, or your copy of them in `resources/views/vendor/laravel/mail/`, has its CSS inlined as it renders. Before and after, from this crate's tests:

```html
<h1>Order #42 shipped</h1>
<p class="notice">It arrives on Friday.</p>

<h1 style="margin: 0 0 24px;color: #09090b;font-size: 22px;font-weight: 600;line-height: 1.3;letter-spacing: -0.02em;">Order #42 shipped</h1>
<p class="notice" style="color: #b91c1c;margin: 0 0 16px;">It arrives on Friday.</p>
```

- **The CSS:** the layout's own `<style>` tag, the `head` block of your views, and the stylesheets in `MAIL_CSS_INLINER_FILES`.
- **The email:** whichever mailer sends it (Resend, SES, `log`, `failover` or your own transport), whether it is sent, queued or sent in the background, what `mail::fake()` records, and [previews](https://laravel.com/rust/docs/mail#previewing-mail).
- **Styles already inline**, such as the components', win over the stylesheet's, unless only the stylesheet's is `!important`. So the button stays white on black, though the layout underlines links.
- **Rules a `style` attribute can't hold** stay in their `<style>` tag for the mail clients that read it: at-rules such as `@media` and `@font-face`, pseudo-classes and pseudo-elements such as `a:hover` and `p::before`, and rules that match nothing in this email.
- **Rules that were inlined** are taken out of the `<style>` tag, and a tag left empty is removed.

## Inline other views

The `inline_css` filter inlines a view that doesn't extend the mail layout.

```jinja
{% filter inline_css %}
<style>p { margin: 0; }</style>
<p>Hi</p>
{% endfilter %}
```

The provider adds the filter to every MiniJinja environment and wraps `laravel::mail.layout` in it. In a text body, such as a view given to `Message::text`, the filter leaves the text as it is.

## Test your mail

`mail::fake()` records the email as it rendered, so `html()` in your mail assertions returns the inlined HTML. To assert on the HTML before inlining, add this entry to `with_envs` in `src/testing.rs`:

```rust
("MAIL_CSS_INLINER_ENABLED", "false"),
```

This crate's own tests run with `cargo test`: unit tests sit next to the code, and `tests/mail.rs` sends a real mailable through a transport that keeps what it is given. None of them reach the network.

## Failures and remote stylesheets

Inlining never stops an email, and never makes the server fetch a URL.

| When | What happens |
| --- | --- |
| A stylesheet in `MAIL_CSS_INLINER_FILES` can't be read | The email is sent as it rendered, with the warning "The email's CSS couldn't be inlined, so it is sent as it is" |
| css-inline fails or panics | The same |
| css-inline can't parse a rule | It skips the rule, without a warning, and inlines the rest |
| The email has a `<link rel="stylesheet">` | It isn't fetched, and the tag stays for the mail clients that fetch it themselves |

css-inline is built without its `http` and `file` features. The only files the crate reads are the ones in `MAIL_CSS_INLINER_FILES`.

## Limits

What the crate leaves alone, and what it can't reach yet.

- **Untouched:** the text body, attachments, inline images, headers and tags stay byte for byte as Laravel rendered them.
- **HTML given as a string**, as in `Message::new().html("<p>..</p>")`, isn't inlined. Laravel Rust 0.7.0 has no hook before an email is sent, and a `Transport` gets an `Email` it can't change, so the crate works on the views through `ViewConfig::minijinja`.
- **Other view engines:** `.html` views rendered by an engine other than MiniJinja aren't inlined.
- **Rewritten HTML:** css-inline parses the email as a browser does and writes it out again, so tables gain `<tbody>`, entities such as `&copy;` become characters, and attributes come in css-inline's order. Most comments in `<style>` tags are dropped, and of two declarations of one property in different letter case, such as Foundation's `margin` and `Margin`, only the one that wins is kept.

## License

MIT. See [LICENSE](LICENSE).
