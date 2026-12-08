use laravel::config::Section;

/// Whether email is inlined, and the stylesheets added to every email.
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
    }

    #[test]
    fn the_settings_come_from_the_environment() {
        let env = Env::from_iter([
            ("MAIL_CSS_INLINER_ENABLED", "false"),
            (
                "MAIL_CSS_INLINER_FILES",
                "resources/css/mail.css, /srv/brand.css",
            ),
        ]);
        let config = CssInlinerConfig::from_env(&env);

        assert!(!config.enabled);
        assert_eq!(
            config.css_files,
            ["resources/css/mail.css", "/srv/brand.css"]
        );
    }
}
