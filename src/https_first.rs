//! Which http pages to ask for over https first.

use crate::url_input::{host_of, is_local_host};

/// Names that only exist inside a home or an office, where https is seldom set up.
const LOCAL_ENDINGS: [&str; 7] = [".local", ".lan", ".home", ".internal", ".intranet", ".test", ".arpa"];

/// The same page over https; `None` when it already is, or when it is on a machine nearby or a port
/// of its own, which would not answer.
pub fn upgraded(url: &str) -> Option<String> {
    let rest = url.strip_prefix("http://")?;
    let host = host_of(url)?;
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    let local = is_local_host(&host) || host.contains(':') || !host.contains('.') || LOCAL_ENDINGS.iter().any(|e| host.ends_with(e));
    let own_port = authority.rsplit('@').next().is_some_and(|h| h.contains(':'));
    (!local && !own_port).then(|| format!("https://{rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_sites_are_asked_over_https() {
        assert_eq!(upgraded("http://a.fr/p?q#f").as_deref(), Some("https://a.fr/p?q#f"));
        for url in [
            "https://a.fr/",
            "http://localhost/",
            "http://192.168.1.1/",
            "http://[::1]/",
            "http://nas/",
            "http://box.lan/",
            "http://a.fr:8080/",
            "file:///C:/a.html",
        ] {
            assert_eq!(upgraded(url), None, "{url}");
        }
    }
}
