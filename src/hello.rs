//! Windows Hello: has Windows check that it is the user who asks, by face, finger or PIN.

use windows::core::{factory, HSTRING};
use windows::Security::Credentials::UI::{UserConsentVerificationResult as Outcome, UserConsentVerifier};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
use windows_future::IAsyncOperation;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer {
    Yes,
    No,
    /// This PC or this account has neither Windows Hello nor a PIN.
    Unavailable,
}

/// Asks, over this window. `done` runs on a thread of Windows'.
pub fn ask(window: HWND, message: &str, done: impl FnOnce(Answer) + Send + 'static) {
    // Only builds for trying things out can do without the user.
    #[cfg(debug_assertions)]
    if let Ok(answer) = std::env::var("BBROWSER_HELLO") {
        return done(match answer.as_str() {
            "yes" => Answer::Yes,
            "no" => Answer::No,
            _ => Answer::Unavailable,
        });
    }
    let started = factory::<UserConsentVerifier, IUserConsentVerifierInterop>().and_then(|verifier| unsafe {
        verifier.RequestVerificationForWindowAsync::<IAsyncOperation<Outcome>>(window, &HSTRING::from(message))
    });
    match started {
        Ok(asked) => {
            // Waiting here would freeze the window the question is asked over.
            std::thread::spawn(move || done(asked.join().map_or(Answer::No, answer)));
        }
        Err(e) => {
            crate::logging::log!("cannot ask Windows Hello: {e}");
            done(Answer::No);
        }
    }
}

fn answer(outcome: Outcome) -> Answer {
    match outcome {
        Outcome::Verified => Answer::Yes,
        Outcome::DeviceNotPresent | Outcome::NotConfiguredForUser => Answer::Unavailable,
        _ => Answer::No,
    }
}
