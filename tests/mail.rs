//! A real mailable sent through the framework, to a transport that keeps what it's given.

use std::collections::BTreeSet;
use std::io;
use std::sync::{Arc, Mutex};

use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::mail::{self, Attachment, Email, Mailable, Message, SentMessage, Transport};
use laravel::testing::prelude::*;
use laravel::view::{data, view};
use laravel_mail_css_inliner::CssInlinerServiceProvider;

/// Keeps every email it's given.
#[derive(Clone, Default)]
struct Outbox(Arc<Mutex<Vec<Email>>>);

impl Outbox {
    #[track_caller]
    fn only(&self) -> Email {
        let mut emails = self.0.lock().unwrap();
        assert_eq!(emails.len(), 1, "expected one email");

        emails.remove(0)
    }
}

impl Transport for Outbox {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        self.0.lock().unwrap().push(email.clone());

        Ok(SentMessage::default())
    }
}

struct OrderShipped;

impl Mailable for OrderShipped {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .subject("Order #42 shipped")
            .view(view(
                "mail.order-shipped",
                data! { order_id => 42, url => "https://acme.test/orders/42" },
            ))
            .attach(Attachment::from_bytes(
                &b"%PDF-1.7 invoice"[..],
                "invoice.pdf",
            ))
            .embed(
                "logo",
                Attachment::from_bytes(&b"\x89PNG logo"[..], "logo.png"),
            )
            .header("List-Unsubscribe", "<https://acme.test/unsubscribe>")
            .tag("category", "shipping"))
    }
}

async fn preview() -> laravel::Result<Email> {
    mail::render(OrderShipped)
}

/// An application whose mail goes to `outbox`, with the provider unless `inliner` is false.
fn configure(outbox: &Outbox, inliner: bool) -> ApplicationBuilder {
    let outbox = outbox.clone();

    Application::configure()
        .for_testing(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/app"))
        // Production caches each view environment, which is where the layout is wrapped.
        .with_env("APP_DEBUG", "false")
        .with_env("MAIL_MAILER", "outbox")
        .with_providers(|providers| {
            if inliner {
                providers.add(CssInlinerServiceProvider);
            }
        })
        .with_config(|config, _| {
            config
                .mail
                .add_mailer("outbox", MailerConfig::custom("outbox"));
        })
        .with_services(move |app| {
            app.mail()
                .extend("outbox", move |_, _| std::future::ready(Ok(outbox.clone())));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/mail/order-shipped", preview);
            });
        })
}

/// Send the mailable through the application and return the email the transport received.
async fn send(app: ApplicationBuilder, outbox: &Outbox) -> Email {
    let app = app.create();
    app.scope(async || mail::to("taylor@laravel.com").send(OrderShipped).await)
        .await
        .unwrap();

    outbox.only()
}

async fn original_html() -> String {
    let outbox = Outbox::default();

    send(configure(&outbox, false), &outbox)
        .await
        .html()
        .unwrap()
        .to_owned()
}

/// The opening tag of the first element with this class.
fn tag<'a>(html: &'a str, class: &str) -> &'a str {
    let class = html
        .find(&format!(r#"class="{class}""#))
        .unwrap_or_else(|| panic!("no element has the class {class}:\n{html}"));
    let start = html[..class].rfind('<').unwrap();
    let end = class + html[class..].find('>').unwrap();

    &html[start..=end]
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

#[laravel::test]
async fn a_sent_email_has_its_css_inlined() {
    let outbox = Outbox::default();

    let email = send(configure(&outbox, true), &outbox).await;
    let html = email.html().unwrap();

    // The layout's rule for every heading, and the base view's rule that replaces its size.
    assert!(html.contains(">Order #42 shipped</h1>"), "{html}");
    assert_eq!(
        declarations(html, "<h1 style=\""),
        BTreeSet::from([
            "color: #09090b",
            "font-size: 22px",
            "font-weight: 600",
            "letter-spacing: -0.02em",
            "line-height: 1.3",
            "margin: 0 0 24px",
        ]),
        "{html}"
    );
    assert_eq!(
        declarations(html, r#"<p class="notice""#),
        BTreeSet::from(["color: #b91c1c", "margin: 0 0 16px"]),
        "{html}"
    );
    // The button keeps its own color, and no underline, over the layout's rule for links.
    let button = tag(html, "button button-primary");
    assert!(button.contains("color: #ffffff;"), "{button}");
    assert!(button.contains("text-decoration: none"), "{button}");
    assert!(!button.contains("underline"), "{button}");
    // What a `style` attribute can't hold stays in the head, and what was inlined doesn't.
    let head = &html[..html.find("</head>").unwrap()];
    for kept in [
        "@media only screen and (max-width: 600px) {\n.inner { width: 100% !important; }",
        "@media only screen and (max-width: 600px) { .notice { font-size: 18px !important; } }",
        r#"@font-face { font-family: "Inter"; src: url("https://acme.test/fonts/inter.woff2") format("woff2"); }"#,
        ".button:hover { opacity: 0.8; }",
    ] {
        assert!(head.contains(kept), "{head}");
    }
    assert!(!head.contains(".content h1"), "{head}");
}

#[laravel::test]
async fn only_the_html_changes() {
    let outbox = Outbox::default();
    let inlined = send(configure(&outbox, true), &outbox).await;
    let original = send(configure(&outbox, false), &outbox).await;

    assert_ne!(inlined.html(), original.html());
    assert_eq!(inlined.text(), original.text());
    assert!(
        inlined
            .text()
            .unwrap()
            .contains("Track your order: https://acme.test/orders/42")
    );
    assert_eq!(inlined.subject(), original.subject());
    assert_eq!(inlined.headers(), original.headers());
    assert_eq!(inlined.tags(), original.tags());
    assert_eq!(inlined.attachments().len(), 2);
    for (inlined, original) in inlined.attachments().iter().zip(original.attachments()) {
        assert_eq!(inlined.file_name(), original.file_name());
        assert_eq!(inlined.mime_type(), original.mime_type());
        assert_eq!(inlined.content_id(), original.content_id());
        assert_eq!(
            inlined.bytes().await.unwrap(),
            original.bytes().await.unwrap()
        );
    }
    // The inline image still points at its attachment.
    assert!(inlined.html().unwrap().contains(r#"src="cid:logo""#));
}

#[laravel::test]
async fn turned_off_it_sends_the_original_html() {
    let outbox = Outbox::default();
    let app = configure(&outbox, true).with_env("MAIL_CSS_INLINER_ENABLED", "false");

    let email = send(app, &outbox).await;

    assert_eq!(email.html().unwrap(), original_html().await);
}

#[laravel::test]
async fn a_local_stylesheet_is_inlined_too() {
    let outbox = Outbox::default();
    let app = configure(&outbox, true).with_env("MAIL_CSS_INLINER_FILES", "resources/css/mail.css");

    let email = send(app, &outbox).await;
    let html = email.html().unwrap();

    assert!(
        tag(html, "notice").contains("text-transform: uppercase;"),
        "{html}"
    );
    assert!(
        html.contains("<style>.notice:hover { text-decoration: underline; }</style></head>"),
        "{html}"
    );
}

#[laravel::test]
async fn old_mail_clients_can_get_the_css_as_html_attributes() {
    let outbox = Outbox::default();
    let app = configure(&outbox, true).with_env("MAIL_CSS_INLINER_CSS_TO_ATTRIBUTES", "true");

    let email = send(app, &outbox).await;
    let html = email.html().unwrap();

    // The layout's background color and alignment, for the mail clients that ignore CSS.
    assert!(
        tag(html, "wrapper").contains(r##"bgcolor="#ffffff""##),
        "{html}"
    );
    assert!(
        tag(html, "inner-cell").contains(r#"align="left""#),
        "{html}"
    );
}

/// Collects what is logged on this thread.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[laravel::test]
async fn an_email_that_cant_be_inlined_is_sent_as_it_is_with_a_warning() {
    let log = Log::default();
    let _logging = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_writer({
                let log = log.clone();
                move || log.clone()
            })
            .with_ansi(false)
            .finish(),
    );
    let outbox = Outbox::default();
    let app =
        configure(&outbox, true).with_env("MAIL_CSS_INLINER_FILES", "resources/css/missing.css");

    let email = send(app, &outbox).await;

    assert_eq!(email.html().unwrap(), original_html().await);
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("WARN"), "{log}");
    assert!(
        log.contains("The email's CSS couldn't be inlined, so it is sent as it is"),
        "{log}"
    );
    assert!(
        log.contains("resources/css/missing.css can't be read"),
        "{log}"
    );
}

#[laravel::test]
async fn the_preview_is_inlined_as_the_email_is() {
    let outbox = Outbox::default();
    let sent = send(configure(&outbox, true), &outbox).await;
    // In debug mode, as you'd preview, each render builds its view environment again.
    let app = configure(&outbox, true)
        .with_env("APP_DEBUG", "true")
        .create();

    let response = app.get("/mail/order-shipped").await;

    response.assert_ok();
    assert_eq!(response.text(), sent.html().unwrap());
}
