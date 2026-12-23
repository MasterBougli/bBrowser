//! The passwords page.

use super::*;

impl App {
    /// Reads WebView2's saved logins from a copy of `Login Data` (WebView2 keeps the file locked
    /// while it runs, but copying it works). Passwords stay encrypted until one is revealed.
    pub(super) fn load_passwords(&mut self) {
        self.password_query.clear();
        self.ui.set_passwords_message(SharedString::new());
        self.saved_logins = self.read_logins().unwrap_or_else(|e| {
            log!("cannot read saved passwords: {e}");
            self.ui.set_passwords_message(tr!("cannot_read_passwords_try_again").into());
            Vec::new()
        });
        self.password_key = if self.saved_logins.is_empty() { None } else { webview_password_key(&self.paths) };
        debug!("passwords page: {} saved logins, key {}", self.saved_logins.len(), self.password_key.is_some());
        self.refresh_passwords();
    }

    /// The saved logins, their passwords still encrypted.
    pub(super) fn read_logins(&self) -> Result<Vec<import::login_db::SavedLogin>, String> {
        let login_data = login_data_path(&self.paths);
        if !login_data.is_file() {
            return Ok(Vec::new());
        }
        let scratch = self.paths.root.join("passwords-tmp");
        let read = import::copy_db(&login_data, &scratch, "Login Data").and_then(|db| import::login_db::read(&db));
        // The copy holds every saved password, encrypted; don't leave it lying around.
        let _ = std::fs::remove_dir_all(&scratch);
        read
    }

    pub(super) fn refresh_passwords(&mut self) {
        let query = self.password_query.trim().to_lowercase();
        let mut rows: Vec<PasswordData> = self
            .saved_logins
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                query.is_empty()
                    || import::login_db::site_of(&l.realm).to_lowercase().contains(&query)
                    || l.username.to_lowercase().contains(&query)
            })
            .map(|(i, l)| PasswordData {
                id: i as i32,
                site: import::login_db::site_of(&l.realm).into(),
                username: l.username.as_str().into(),
                password: SharedString::new(),
                revealed: false,
                leaked: leaks::label(&self.leaked_logins, l).into(),
                favicon: self.favicons.get(&l.realm).unwrap_or_default(),
            })
            .collect();
        // The ones to change come first.
        rows.sort_by_key(|row| row.leaked.is_empty());
        self.models.passwords.set_vec(rows);
    }

    /// Drops every saved login and the key once the passwords page is no longer showing.
    pub(super) fn forget_passwords(&mut self) {
        self.saved_logins = Vec::new();
        self.password_key = None;
        self.models.passwords.set_vec(Vec::new());
    }

    pub(super) fn decrypt_password(&self, id: usize) -> Option<String> {
        let login = self.saved_logins.get(id)?;
        let plain = import::crypto::decrypt_v10(self.password_key.as_ref()?, &login.password_value)?;
        String::from_utf8(plain).ok()
    }

    pub(super) fn shows_password(&self, id: usize) -> bool {
        self.models.passwords.iter().any(|row| row.id as usize == id && row.revealed)
    }

    pub(super) fn toggle_password(&mut self, id: usize) {
        let model = &self.models.passwords;
        let Some((row, mut data)) =
            (0..model.row_count()).filter_map(|r| model.row_data(r).map(|d| (r, d))).find(|(_, d)| d.id as usize == id)
        else {
            return;
        };
        if data.revealed {
            data.password = SharedString::new();
        } else {
            data.password = self.decrypt_password(id).unwrap_or_else(|| tr!("cannot_decrypt").into()).into();
        }
        data.revealed = !data.revealed;
        self.models.passwords.set_row_data(row, data);
    }

    pub(super) fn copy_password(&mut self, id: usize) {
        let Some(hwnd) = self.hwnd else { return };
        match self.decrypt_password(id) {
            Some(password) if platform::copy_secret_to_clipboard(hwnd, &password) => self.set_status(tr!("password_copied")),
            Some(_) => self.set_status(tr!("clipboard_unavailable_try_again")),
            None => self.set_status(tr!("cannot_decrypt_password")),
        }
    }
}
