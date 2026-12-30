//! The site of a page, which an Agent may use once the Person says so
//! (ADR 0029, decision 7, B), in a window's tab and in a machine's alike.
//! The window's main process and the machine's driver find only its host
//! (`hostAt`, `apps/browser/driver/src/page.ts`), which must be the same.

use crate::settings::SiteRule;
use std::collections::BTreeMap;

/// Where a web page is: its host, which a rule may name, and its site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Site {
    pub host: String,
    /// Its domain, as a browser takes a site to be, by the Public Suffix
    /// List with its private part: github.com covers gist.github.com, and
    /// each `*.github.io` is a site of its own. A host with no such domain,
    /// as an IP address or a bare name, is its own site.
    pub site: String,
}

/// The site of the page at `url`. None for this computer's own pages,
/// which never ask, nor for a page not of the web.
pub(crate) fn at(url: &str) -> Option<Site> {
    let mut address = url::Url::parse(url).ok()?;
    // A page a site made of its own is that site's.
    if address.scheme() == "blob" {
        address = url::Url::parse(address.path()).ok()?;
    }
    if !matches!(address.scheme(), "http" | "https") {
        return None;
    }
    // As a browser names it: lowercase, an IPv6 one in [].
    let host = address.host_str()?.to_owned();
    if ["localhost", "127.0.0.1", "[::1]"].contains(&host.as_str()) {
        return None;
    }
    let site = match address.host()? {
        url::Host::Domain(name) => {
            // A name that ends in a dot is the same name.
            let name = name.strip_suffix('.').unwrap_or(name);
            psl::domain_str(name).unwrap_or(name).to_owned()
        }
        url::Host::Ipv4(_) | url::Host::Ipv6(_) => host.clone(),
    };
    Some(Site { host, site })
}

/// The host of the page at `url`, as [`at`] has it: empty where it has no
/// site.
pub(crate) fn host(url: &str) -> String {
    at(url).map(|at| at.host).unwrap_or_default()
}

/// The address of the site's host that the page at `url` is on, with
/// nothing of the page itself.
pub(crate) fn root(url: &str) -> String {
    let address = url::Url::parse(url);
    address.map_or_else(
        |_| String::new(),
        |url| format!("{}/", url.origin().ascii_serialization()),
    )
}

/// The rule of `rules` for a page at `at`: its host's, or the nearest
/// domain's above it, up to its site's.
pub(crate) fn rule(rules: &BTreeMap<String, SiteRule>, at: &Site) -> Option<SiteRule> {
    // A name that ends in a dot is the same name.
    let mut name = at.host.strip_suffix('.').unwrap_or(&at.host);
    loop {
        let rule = rules.get(name).copied();
        if rule.is_some() || name == at.site {
            return rule;
        }
        name = name.split_once('.')?.1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    /// The cases the window's `hands.test.ts` runs too.
    #[derive(Deserialize)]
    struct Cases {
        sites: Vec<SiteCase>,
        rules: RuleCases,
    }

    #[derive(Deserialize)]
    struct SiteCase {
        url: String,
        host: Option<String>,
        site: Option<String>,
    }

    #[derive(Deserialize)]
    struct RuleCases {
        set: BTreeMap<String, SiteRule>,
        cases: Vec<RuleCase>,
    }

    #[derive(Deserialize)]
    struct RuleCase {
        url: String,
        rule: Option<SiteRule>,
    }

    fn cases() -> Cases {
        serde_json::from_str(include_str!("../../cases/sites.json")).expect("the cases read")
    }

    #[test]
    fn a_page_s_site_is_its_domain_and_its_host_the_window_s() {
        for case in cases().sites {
            let at = at(&case.url);
            let host = at.as_ref().map(|at| at.host.clone());
            assert_eq!(host, case.host, "{}", case.url);
            let said = super::host(&case.url);
            assert_eq!(said, case.host.unwrap_or_default(), "{}", case.url);
            assert_eq!(at.map(|at| at.site), case.site, "{}", case.url);
        }
    }

    #[test]
    fn a_rule_is_the_host_s_or_the_nearest_domain_s_up_to_the_site() {
        let rules = cases().rules;
        for case in rules.cases {
            let at = at(&case.url).expect("a site");
            assert_eq!(rule(&rules.set, &at), case.rule, "{}", case.url);
        }
    }
}
