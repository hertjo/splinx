//! Help → community and project links (the Jonzier GitHub, website, this app's page and its
//! GitHub repository). The commands return the URL; the frontend opens it.

use serde_json::{Value, json};

use super::*;

/// The app's id on github.com/hertjo/jonzier and GitHub.
pub const APP_ID: &str = "jonzier";
pub const GITHUB_URL: &str = "https://github.com/hertjo/jonzier";
pub const WEBSITE_URL: &str = "https://github.com/hertjo/jonzier";

/// This app's page on the website.
pub fn app_page_url() -> String {
    format!("{WEBSITE_URL}/apps/{APP_ID}")
}

/// This app's source repository.
pub fn github_url() -> String {
    format!("https://github.com/hertjo/{APP_ID}")
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "help.github", "Join Our GitHub", ["Help"], None, "{} → {url} the Jonzier community GitHub", always, |_, _| url(GITHUB_URL.into())),
        cmd!(query "help.website", "Jonzier Website", ["Help"], None, "{} → {url}", always, |_, _| url(WEBSITE_URL.into())),
        cmd!(query "help.appPage", "Jonzier on github.com/hertjo/jonzier", ["Help"], None, "{} → {url} this app's page", always, |_, _| url(app_page_url())),
        cmd!(query "help.github", "Jonzier on GitHub", ["Help"], None, "{} → {url} source code, issues and releases", always, |_, _| url(github_url())),
        cmd!(query "help.links", "Links", [], None, "{} → {github, website, appPage, github}", always, |_, _| {
            Ok(json!({ "github": GITHUB_URL, "website": WEBSITE_URL, "appPage": app_page_url(), "github": github_url() }))
        }),
    ]
}

fn url(u: String) -> Result<Value> {
    Ok(json!({ "url": u }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        let mut s = Session::new();
        assert_eq!(s.execute("help.github", &json!({})).unwrap()["url"], "https://github.com/hertjo/jonzier");
        assert_eq!(s.execute("help.appPage", &json!({})).unwrap()["url"], "https://github.com/hertjo/jonzier");
        assert_eq!(s.execute("help.github", &json!({})).unwrap()["url"], "https://github.com/hertjo/jonzier");
        assert_eq!(s.execute("help.links", &json!({})).unwrap()["website"], "https://github.com/hertjo/jonzier");
    }
}
