//! Windows Hello before a saved password is shown or copied.

use super::*;
use crate::hello::{self, Answer};

/// How long one check is good for, so that copying three passwords asks once.
const GOOD_FOR_MS: u64 = 60_000;

/// What waits for the user to be recognized.
#[derive(Clone, Copy, Debug)]
pub enum Guarded {
    ShowPassword(usize),
    CopyPassword(usize),
    /// Without this, whoever sits at the PC could simply turn the question off.
    StopAsking,
}

impl App {
    pub(super) fn after_hello(&mut self, what: Guarded) {
        let Some(hwnd) = self.hwnd.filter(|_| self.cfg.hello && self.now_ms() >= self.hello_until_ms) else {
            return self.run_guarded(what);
        };
        hello::ask(hwnd, tr!("hello_reason"), move |answer| {
            let _ = slint::invoke_from_event_loop(move || post(Event::Hello { what, answer }));
        });
    }

    pub(super) fn on_hello(&mut self, what: Guarded, answer: Answer) {
        match answer {
            Answer::Yes => self.hello_until_ms = self.now_ms() + GOOD_FOR_MS,
            Answer::Unavailable => self.set_status(tr!("hello_unavailable")),
            Answer::No => {
                self.refresh_switches();
                return self.set_status(tr!("hello_refused"));
            }
        }
        self.run_guarded(what);
    }

    fn run_guarded(&mut self, what: Guarded) {
        match what {
            // The page may have been left while Windows asked: its passwords are forgotten then.
            Guarded::ShowPassword(id) => self.toggle_password(id),
            Guarded::CopyPassword(id) => self.copy_password(id),
            Guarded::StopAsking => {
                self.cfg.hello = false;
                self.save_switches();
            }
        }
    }
}
