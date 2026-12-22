use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct WordyConfig {
    #[env("WORDY_WORDLISTS_DIR", default = "resources/wordlists")]
    pub wordlists_dir: String,
}
