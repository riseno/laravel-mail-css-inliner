use laravel::config::Section;

/// Whether email is inlined, the stylesheets added to every email, and whether the CSS is repeated
/// in HTML attributes.
///
/// Set fields in `with_config` to override the environment.
#[derive(Debug, Clone, Section)]
pub struct CssInlinerConfig {
    /// Whether the CSS of HTML email is inlined.
    #[env("MAIL_CSS_INLINER_ENABLED", default = true)]
    pub enabled: bool,
    /// Local stylesheets inlined into every email, such as `resources/css/mail.css`. A relative
    /// path resolves against the application's base path.
    #[env("MAIL_CSS_INLINER_FILES", separator = ",")]
    pub css_files: Vec<String>,
    /// Whether HTML attributes that repeat the inlined CSS, such as `bgcolor`, `align` and
    /// `width`, are added for the mail clients that ignore CSS, such as classic Outlook.
    #[env("MAIL_CSS_INLINER_CSS_TO_ATTRIBUTES", default = false)]
    pub css_to_attributes: bool,
}

#[cfg(test)]
mod tests {
    use laravel::config::Env;

    use super::*;

    #[test]
    fn inlining_is_on_without_extra_stylesheets_by_default() {
        let config = CssInlinerConfig::from_env(&Env::default());

        assert!(config.enabled);
        assert!(config.css_files.is_empty());
        assert!(!config.css_to_attributes);
    }

    #[test]
    fn the_settings_come_from_the_environment() {
        let env = Env::from_iter([
            ("MAIL_CSS_INLINER_ENABLED", "false"),
            (
                "MAIL_CSS_INLINER_FILES",
                "resources/css/mail.css, /srv/brand.css",
            ),
            ("MAIL_CSS_INLINER_CSS_TO_ATTRIBUTES", "true"),
        ]);
        let config = CssInlinerConfig::from_env(&env);

        assert!(!config.enabled);
        assert_eq!(
            config.css_files,
            ["resources/css/mail.css", "/srv/brand.css"]
        );
        assert!(config.css_to_attributes);
    }
}
