//! Telling when a saved password has leaked: on demand from the passwords page, and once a week.

use super::*;
use crate::leaks;

const EVERY: Duration = Duration::from_secs(7 * 24 * 3600);
/// Left alone while bBrowser starts, and after a check that failed.
const FIRST_AFTER_MS: u64 = 2 * 60 * 1000;
const RETRY_MS: u64 = 6 * 3600 * 1000;

/// A saved login: its site and user name.
pub(super) type Login = (String, String);

pub struct LeakReport {
    checked: usize,
    leaked: HashMap<Login, u64>,
}

impl App {
    /// Called every tick: cheap when not due.
    pub(super) fn watch_leaks_if_due(&mut self) {
        let now = self.now_ms();
        if !self.cfg.watch_leaks || now < self.leaks_due_ms.max(FIRST_AFTER_MS) || self.leaks_checking {
            return;
        }
        self.leaks_due_ms = now + RETRY_MS;
        let age = std::fs::metadata(self.paths.leaks_checked()).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_none_or(|age| age > EVERY) {
            self.check_leaks(false);
        }
    }

    pub(super) fn check_leaks(&mut self, by_user: bool) {
        if self.leaks_checking {
            return;
        }
        let logins = self.read_logins().unwrap_or_default();
        let key = if logins.is_empty() { None } else { webview_password_key(&self.paths) };
        let known: Vec<(Login, String)> = logins
            .into_iter()
            .filter_map(|l| {
                let plain = import::crypto::decrypt_v10(key.as_ref()?, &l.password_value)?;
                Some(((l.realm, l.username), String::from_utf8(plain).ok().filter(|p| !p.is_empty())?))
            })
            .collect();
        self.leaks_checking = true;
        self.ui.set_leaks_checking(true);
        self.ui.set_leaks_status(tr!("checking").into());
        std::thread::spawn(move || {
            let (logins, passwords): (Vec<Login>, Vec<String>) = known.into_iter().unzip();
            let result = leaks::seen(&passwords).map(|counts| LeakReport {
                checked: logins.len(),
                leaked: logins.into_iter().zip(counts).filter(|(_, count)| *count > 0).collect(),
            });
            let _ = slint::invoke_from_event_loop(move || post(Event::LeaksChecked { by_user, result }));
        });
    }

    pub(super) fn on_leaks_checked(&mut self, by_user: bool, result: Result<LeakReport, String>) {
        self.leaks_checking = false;
        self.ui.set_leaks_checking(false);
        let status = match result {
            Ok(report) => {
                log!("passwords checked for leaks: {} of {}", report.leaked.len(), report.checked);
                let _ = std::fs::write(self.paths.leaks_checked(), b"");
                let count = report.leaked.len();
                self.leaked_logins = report.leaked;
                if count > 0 && !by_user {
                    self.ui.set_notice(tr!("leaked_passwords_notice", count = count).into());
                    self.ui.set_update_ready(false);
                    self.ui.set_notice_by_hand(false);
                    self.ui.set_notice_animes(false);
                }
                if count == 0 { tr!("no_leaked_password", checked = report.checked) } else { tr!("leaked_passwords", count = count, checked = report.checked) }
            }
            Err(e) => {
                log!("cannot check passwords for leaks: {e}");
                tr!("check_failed", e = e)
            }
        };
        self.ui.set_leaks_status(status.into());
        if self.page() == Page::Passwords {
            self.refresh_passwords();
        }
    }
}

/// What the passwords page says of a login that has leaked; nothing of the others.
pub(super) fn label(leaked: &HashMap<Login, u64>, login: &import::login_db::SavedLogin) -> String {
    let found = leaked.contains_key(&(login.realm.clone(), login.username.clone()));
    if found { tr!("password_leaked", user = login.username) } else { String::new() }
}
