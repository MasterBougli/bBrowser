//! Sees an engine out as it closes, so that opening bBrowser again is quick.
//!
//! WebView2 gives a new bBrowser no page until the engine of the earlier one has ended. That engine is
//! done within a second or two, but the thread that ends a process of it has background priority: on a
//! busy PC it then waited behind every other program, for up to ten seconds. The main process also waits
//! for the others. Once a process is ending, with all its work done, its last threads get a priority
//! with which they finish at once.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, STILL_ACTIVE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, OpenThread, SetThreadPriority, WaitForSingleObject,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, THREAD_PRIORITY_HIGHEST, THREAD_SET_INFORMATION,
};

/// An engine that takes longer than this is left to itself.
const PATIENCE: Duration = Duration::from_secs(20);
const STEP_MS: u32 = 50;

/// The processes of an engine about to close, the main one first. Take them before the pages are closed.
pub struct ClosingEngine(Vec<Process>);

impl ClosingEngine {
    pub fn open(ids: &[u32]) -> Option<Self> {
        let processes: Vec<_> = ids.iter().filter_map(|&id| Process::open(id)).collect();
        (!processes.is_empty()).then_some(Self(processes))
    }

    /// Returns once the main process has ended. `meanwhile` is called every now and then until it has.
    pub fn see_out(self, mut meanwhile: impl FnMut()) {
        let Some(main) = self.0.first() else { return };
        let since = Instant::now();
        while since.elapsed() < PATIENCE && !main.ends_within(STEP_MS) {
            let ending: Vec<u32> = self.0.iter().filter(|p| p.is_ending()).map(|p| p.id).collect();
            if !ending.is_empty() {
                hurry(&ending);
            }
            meanwhile();
        }
    }
}

struct Process {
    handle: HANDLE,
    id: u32,
}

// A process handle may be used from any thread.
unsafe impl Send for Process {}

impl Process {
    fn open(id: u32) -> Option<Self> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, id) }.ok()?;
        Some(Self { handle, id })
    }

    fn ends_within(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.handle, ms) == WAIT_OBJECT_0 }
    }

    /// Whether the process has called for its own end: it has an exit code, but is still there.
    fn is_ending(&self) -> bool {
        let mut code = 0;
        unsafe { GetExitCodeProcess(self.handle, &mut code) }.is_ok() && code != STILL_ACTIVE.0 as u32 && !self.ends_within(0)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}

/// Raises the threads left in these processes.
fn hurry(processes: &[u32]) {
    unsafe {
        let Ok(threads) = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) else { return };
        let mut entry = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut more = Thread32First(threads, &mut entry).is_ok();
        while more {
            if processes.contains(&entry.th32OwnerProcessID) {
                if let Ok(thread) = OpenThread(THREAD_SET_INFORMATION, false, entry.th32ThreadID) {
                    let _ = SetThreadPriority(thread, THREAD_PRIORITY_HIGHEST);
                    let _ = CloseHandle(thread);
                }
            }
            more = Thread32Next(threads, &mut entry).is_ok();
        }
        let _ = CloseHandle(threads);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_the_process_to_end_and_no_longer() {
        let mut child = std::process::Command::new("cmd").args(["/c", "ping -n 2 127.0.0.1 >nul"]).spawn().unwrap();
        let since = Instant::now();
        ClosingEngine::open(&[child.id()]).unwrap().see_out(|| {});
        assert!(since.elapsed() < PATIENCE);
        assert!(child.try_wait().unwrap().is_some());
    }

    #[test]
    fn a_running_process_is_not_ending() {
        assert!(!Process::open(std::process::id()).unwrap().is_ending());
    }
}
