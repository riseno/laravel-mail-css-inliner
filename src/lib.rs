//! Inlines the CSS of Laravel Rust's HTML email.
//!
//! [`CssInlinerServiceProvider`] moves the rules of an email's `<style>` tags into the `style`
//! attributes of the elements they match, for the mail clients that ignore `<style>`. It works on
//! the rendered mail layout, so every email that extends `laravel::mail.message` is inlined,
//! whichever mailer sends it, and so is its preview. Rules a `style` attribute can't hold, such as
//! `@media` and `:hover`, stay in a `<style>` tag, the text body is left alone, remote stylesheets
//! are never fetched, and an email whose CSS can't be inlined is sent as it is.
//! [`CssInlinerConfig`] turns it off, adds local stylesheets, or repeats the CSS in HTML
//! attributes, such as `bgcolor`, for the mail clients that ignore CSS.

mod config;
mod inliner;
mod provider;
mod views;

pub use config::CssInlinerConfig;
pub use provider::CssInlinerServiceProvider;
