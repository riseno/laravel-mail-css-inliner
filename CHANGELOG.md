# Changelog

## 0.6.1

Released on 2026-12-30.

- The declarations in a `style` attribute can come in a different order: css-inline 1.0.3 writes them differently from 1.0.0. The same declarations are kept, and nothing in this crate depends on their order. If you snapshot inlined HTML, compare declarations rather than strings.

## 0.6.0

Released on 2026-12-27.

- Supports `laravel-rust` 0.7.0, which it now requires. For `laravel-rust` 0.5, stay on 0.5. There is no release for `laravel-rust` 0.6.
- No changes to the API: the breaking changes of 0.6.0 and 0.7.0 don't touch this crate.

## 0.5.0

Released on 2026-12-23.

- Supports `laravel-rust` 0.5.0, which it now requires. For `laravel-rust` 0.4, stay on 0.4.
- No changes to the API: 0.5.0's breaking changes (job dispatch returning an `Option`, `retry_on_lost_connection` removed, new fields on `App`) don't touch this crate.

## 0.4.0

Released on 2026-12-21.

- Moves to css-inline 1.0, from 0.27. An email nested a few thousand elements deep no longer overflows the stack, which aborted the process instead of sending the email as it is, and inlining takes less memory.
- `MAIL_CSS_INLINER_CSS_TO_ATTRIBUTES=true` (`CssInlinerConfig::css_to_attributes`, off by default) repeats the inlined CSS in HTML attributes, such as `bgcolor`, `align` and `width`, for the mail clients that ignore CSS, such as classic Outlook.
- An email on the framework's mail layout, as in this crate's tests, is inlined byte for byte as with 0.3.0. Other HTML can change where css-inline fixed bugs:
  - In HTML without a `<head>`, the rules of `MAIL_CSS_INLINER_FILES` that a `style` attribute can't hold, such as `:hover` and `@media`, stay in a `<style>` tag instead of being lost.
  - An unclosed rule, such as `h2 { color: blue`, no longer swallows the CSS after it into one `style` attribute.
  - Of two declarations of one property in different letter case, such as `margin` and Foundation's `Margin`, only the one that wins is kept.
  - `!important` written without a space or in capitals, such as `red!IMPORTANT`, becomes `red !important`, which more mail clients read.
  - A `<style data-css-inline="keep">` tag stays as written, and a `<style data-css-inline="ignore">` tag is removed like the other inlined tags.
  - A leading blank line in `<pre>` and `<textarea>` is kept, `.a\ b` no longer matches `class="a b"`, and a few more comments in `<style>` tags are dropped.
  - The `<style>` tag that holds what can't be inlined from `MAIL_CSS_INLINER_FILES` is added after inlining, so a `*` rule no longer gives it a `style` attribute.

### Upgrading

- `CssInlinerConfig` has a new public field, `css_to_attributes`. Code that builds it with a struct literal adds `css_to_attributes: false`; code that sets its fields in `with_config` needs no change.
- If you snapshot your HTML email, check it against the list above.

## 0.3.0

- Requires `laravel-rust` 0.4.0. For `laravel-rust` 0.3, stay on 0.2.
- No other changes: the provider, its configuration and the `inline_css` filter are the same.
- Added the packages.atomesh.io page as the crate's homepage on crates.io.

## 0.2.1

- Rewrote the README; the source stays flat; no API changes.

## 0.2.0

- Requires `laravel-rust` 0.3.0. For `laravel-rust` 0.2, stay on 0.1.
- No other changes: the provider, its configuration and the `inline_css` filter are the same.

## 0.1.0

- First release: inlines the CSS of every email that extends the mail layout, and of its preview.
