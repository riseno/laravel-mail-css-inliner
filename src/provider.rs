use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::CssInlinerConfig;
use crate::inliner::Inliner;

/// Inlines the CSS of every email your application renders from a mail view.
///
/// Register it in `src/app.rs`:
///
/// ```no_run
/// use laravel::Application;
///
/// let app = Application::configure().with_providers(|providers| {
///     providers.add(laravel_mail_css_inliner::CssInlinerServiceProvider);
/// });
/// # let _ = app;
/// ```
///
/// With `MAIL_CSS_INLINER_ENABLED=false` it does nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct CssInlinerServiceProvider;

impl ServiceProvider for CssInlinerServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        let inliner = {
            let config = app.config();
            let section = config.section::<CssInlinerConfig>();
            if !section.enabled {
                return;
            }

            Inliner::new(
                section
                    .css_files
                    .iter()
                    .map(|path| config.app.base_path.join(path))
                    .collect(),
            )
            .css_to_attributes(section.css_to_attributes)
        };

        // Laravel calls this for each MiniJinja environment it builds, after its own setup, so
        // the layout it finds is the application's copy when there is one.
        app.views()
            .minijinja(move |environment| crate::views::install(environment, inliner.clone()));
    }
}
