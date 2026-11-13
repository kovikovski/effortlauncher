//! Сведения о компьютере для настроек: сколько всего оперативной памяти — чтобы ползунок
//! «память для игры» не предлагал больше, чем есть.

/// Вся оперативная память, МБ. `None` — система не сказала.
#[cfg(target_os = "linux")]
pub fn total_memory_mb() -> Option<u64> {
    let meminfo = std::fs::read_to_string("/proc/meminfo").ok()?;
    parse_meminfo(&meminfo)
}

#[cfg(windows)]
pub fn total_memory_mb() -> Option<u64> {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut status = MEMORYSTATUSEX {
        dwLength: u32::try_from(std::mem::size_of::<MEMORYSTATUSEX>()).ok()?,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
    Some(status.ullTotalPhys / 1024 / 1024)
}

#[cfg(target_os = "macos")]
pub fn total_memory_mb() -> Option<u64> {
    let mut bytes: u64 = 0;
    let mut size = std::mem::size_of::<u64>();
    let name = c"hw.memsize";
    // SAFETY: sysctlbyname пишет не больше `size` байт в `bytes`, размер — ровно u64.
    let result = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&raw mut bytes).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (result == 0).then_some(bytes / 1024 / 1024)
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
pub fn total_memory_mb() -> Option<u64> {
    None
}

/// `MemTotal:       32768000 kB` → 32000 МБ.
#[cfg(any(target_os = "linux", test))]
fn parse_meminfo(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find(|line| line.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib / 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meminfo_is_understood() {
        let meminfo = "MemTotal:       32768000 kB\nMemFree:         1000000 kB\n";
        assert_eq!(parse_meminfo(meminfo), Some(32_000));
        assert_eq!(parse_meminfo("что-то другое"), None);
    }

    #[test]
    fn this_computer_reports_its_memory() {
        let total = total_memory_mb().expect("память системы");
        assert!(total >= 512, "{total} МБ");
    }
}
