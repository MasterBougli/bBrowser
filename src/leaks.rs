//! Whether a password is in a list of stolen ones, asked of Have I Been Pwned without telling it the
//! password: it is sent five characters of the password's fingerprint, shared by hundreds of others,
//! and answers with all of those. The comparison is made here.

use std::collections::BTreeMap;

const SERVICE: &str = "https://api.pwnedpasswords.com/range/";
const SENT: usize = 5;

/// How many times each of these passwords was found, in the same order.
pub fn seen(passwords: &[String]) -> Result<Vec<u64>, String> {
    // Each beginning is asked for once, however many accounts share a password.
    let mut answers: BTreeMap<String, String> = BTreeMap::new();
    let mut counts = Vec::new();
    for password in passwords {
        let print = fingerprint(password).ok_or("SHA-1")?;
        let (start, rest) = print.split_at(SENT);
        if !answers.contains_key(start) {
            // The second header makes all answers about as long, so that not even their size tells.
            let body = crate::net::get(&format!("{SERVICE}{start}"), "text/plain\r\nAdd-Padding: true", 1 << 20)?;
            answers.insert(start.to_string(), String::from_utf8_lossy(&body).into_owned());
        }
        counts.push(count_of(rest, &answers[start]));
    }
    Ok(counts)
}

/// Reads `REST:COUNT` lines. Those added to pad the answer have a count of 0.
fn count_of(rest: &str, answer: &str) -> u64 {
    let line = answer.lines().filter_map(|l| l.trim().split_once(':')).find(|(r, _)| r.eq_ignore_ascii_case(rest));
    line.and_then(|(_, count)| count.parse().ok()).unwrap_or(0)
}

/// SHA-1, in uppercase hexadecimal: what that service sorts passwords by.
fn fingerprint(password: &str) -> Option<String> {
    use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA1_ALG_HANDLE};
    let mut hash = [0u8; 20];
    unsafe { BCryptHash(BCRYPT_SHA1_ALG_HANDLE, None, password.as_bytes(), &mut hash) }.is_ok().then(|| hash.iter().map(|b| format!("{b:02X}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_password_in_an_answer() {
        let print = fingerprint("password").unwrap();
        assert_eq!(print, "5BAA61E4C9B93F3F0682250B6CF8331B7EE68FD8");
        let answer = "0018A45C4D1DEF81644B54AB7F969B88D65:0\r\n1E4C9B93F3F0682250B6CF8331B7EE68FD8:42\r\n";
        assert_eq!(count_of(&print[SENT..], answer), 42);
        assert_eq!(count_of("0018A45C4D1DEF81644B54AB7F969B88D65", answer), 0);
        assert_eq!(count_of("FFFF", answer), 0);
    }
}
