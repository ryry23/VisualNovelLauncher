use std::time::{Duration, Instant};
use vnl_app::ClockPort;

pub struct WindowsClockAdapter {
    epoch: Instant,
}

impl Default for WindowsClockAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowsClockAdapter {
    pub fn new() -> Self {
        Self {
            epoch: Instant::now(),
        }
    }
}

impl ClockPort for WindowsClockAdapter {
    fn current_local_timestamp(&self) -> String {
        // SAFETY: `GetLocalTime` writes the current local system time into a stack-allocated `SYSTEMTIME`.
        let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
        )
    }

    fn now_monotonic_ms(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64
    }

    fn sleep(&self, duration: Duration) {
        std::thread::sleep(duration);
    }
}
