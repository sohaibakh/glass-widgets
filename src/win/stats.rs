//! CPU, memory, drive, battery and uptime readings. Each read is a few
//! cheap system calls, done every two seconds while the System widget is
//! on screen.

use glass_widgets::data::{SysStats, HISTORY};
use windows::core::HSTRING;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, GetTickCount64, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Default)]
pub struct Stats {
    last: Option<(u64, u64)>,
    pub now: SysStats,
}

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

const GB: f64 = 1024.0 * 1024.0 * 1024.0;

impl Stats {
    pub fn read(&mut self) {
        let s = &mut self.now;
        unsafe {
            let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
                // Kernel time includes idle time.
                let busy_total = (ft(kernel) + ft(user), ft(idle));
                if let Some((t0, i0)) = self.last {
                    let dt = busy_total.0.saturating_sub(t0);
                    let di = busy_total.1.saturating_sub(i0);
                    if dt > 0 {
                        s.cpu = (1.0 - di as f64 / dt as f64).clamp(0.0, 1.0) as f32;
                        s.history.push(s.cpu);
                        if s.history.len() > HISTORY {
                            let extra = s.history.len() - HISTORY;
                            s.history.drain(..extra);
                        }
                    }
                }
                self.last = Some(busy_total);
            }
            let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut m).is_ok() && m.ullTotalPhys > 0 {
                let used = m.ullTotalPhys - m.ullAvailPhys;
                s.ram = (used as f64 / m.ullTotalPhys as f64) as f32;
                s.ram_used_gb = (used as f64 / GB) as f32;
                s.ram_total_gb = (m.ullTotalPhys as f64 / GB) as f32;
            }
            let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\";
            let (mut free, mut total) = (0u64, 0u64);
            s.disk = if GetDiskFreeSpaceExW(&HSTRING::from(drive), None, Some(&mut total), Some(&mut free)).is_ok() && total > 0 {
                Some((1.0 - free as f32 / total as f32, (free as f64 / GB) as f32))
            } else {
                None
            };
            let mut p = SYSTEM_POWER_STATUS::default();
            s.battery = if GetSystemPowerStatus(&mut p).is_ok() && p.BatteryFlag != 255 && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100 {
                Some((p.BatteryLifePercent, p.ACLineStatus == 1))
            } else {
                None
            };
            s.uptime_secs = GetTickCount64() / 1000;
        }
    }

    /// Forget the CPU history, after a pause.
    pub fn restart(&mut self) {
        self.last = None;
    }
}
