//! Takes out of an address what only serves to follow people from one site to another.

use crate::url_input::host_of;

/// Parameters no site needs to show its page.
const TRACKERS: [&str; 34] = [
    "fbclid", "gclid", "gclsrc", "dclid", "gbraid", "wbraid", "_gl", "srsltid", "msclkid", "yclid", "ysclid", "_openstat",
    "twclid", "ttclid", "igshid", "igsh", "epik", "li_fat_id", "mc_cid", "mc_eid", "_hsenc", "_hsmi", "__hssc", "__hstc",
    "__hsfp", "hsctatracking", "oly_anon_id", "oly_enc_id", "vero_id", "vero_conv", "wickedid", "rb_clickid",
    "ml_subscriber", "ml_subscriber_hash",
];

/// Parameters that only follow people on these sites, and may mean something elsewhere.
const SITE_TRACKERS: [(&str, &[&str]); 4] = [
    ("youtube.com", &["si", "pp", "feature"]),
    ("youtu.be", &["si", "feature"]),
    ("spotify.com", &["si"]),
    ("x.com", &["s", "t"]),
];

/// The address without its trackers; `None` when it has none.
pub fn clean(url: &str) -> Option<String> {
    let (page, fragment) = url.split_at(url.find('#').unwrap_or(url.len()));
    let (base, query) = page.split_once('?')?;
    if !base.starts_with("http") {
        return None;
    }
    let host = host_of(url)?;
    let of_site = SITE_TRACKERS.iter().find(|(site, _)| is_of(&host, site)).map_or(&[][..], |s| s.1);
    let tracks = |part: &&str| {
        let name = part.split('=').next().unwrap_or("").to_ascii_lowercase();
        name.starts_with("utm_") || TRACKERS.contains(&name.as_str()) || of_site.contains(&name.as_str())
    };
    if !query.split('&').any(|part| tracks(&part)) {
        return None;
    }
    let kept: Vec<&str> = query.split('&').filter(|part| !tracks(part)).collect();
    let mark = if kept.is_empty() { "" } else { "?" };
    Some(format!("{base}{mark}{}{fragment}", kept.join("&")))
}

fn is_of(host: &str, site: &str) -> bool {
    host.strip_suffix(site).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_out_only_the_trackers() {
        let cleaned = |url: &str| clean(url).unwrap();
        assert_eq!(cleaned("https://a.fr/p?utm_source=x&id=3&fbclid=Ab#top"), "https://a.fr/p?id=3#top");
        assert_eq!(cleaned("https://a.fr/p?UTM_Medium=x"), "https://a.fr/p");
        assert_eq!(cleaned("https://www.youtube.com/watch?v=abc&si=xyz&t=12"), "https://www.youtube.com/watch?v=abc&t=12");
        assert_eq!(clean("https://a.fr/p?id=3&si=xyz"), None);
        assert_eq!(clean("https://notyoutube.com/?si=xyz"), None);
        assert_eq!(clean("https://a.fr/p#?utm_source=x"), None);
        assert_eq!(clean("https://a.fr/"), None);
        assert_eq!(clean("file:///C:/a.html?utm_source=x"), None);
    }

    #[test]
    fn a_cleaned_address_is_clean() {
        // Otherwise the page would be asked for again and again.
        let once = clean("https://a.fr/?utm_a=1&&gclid=2&b=%20&utm_b=3").unwrap();
        assert_eq!(clean(&once), None);
    }
}
