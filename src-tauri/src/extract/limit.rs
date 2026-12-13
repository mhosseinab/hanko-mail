//! Limits that the child process puts on itself before it looks at a file. Text extraction needs
//! memory and the two pipes that are already open, and nothing else.

use std::time::Duration;

/// A PDF of 25 MB takes a few hundred megabytes.
const MEMORY: u64 = 1 << 30;

#[cfg(unix)]
pub fn this_process(time: Duration) {
    let limit = |what, most: u64| {
        let most = most as libc::rlim_t;
        let limit = libc::rlimit { rlim_cur: most, rlim_max: most };
        // A limit that cannot be set leaves the others, and the parent's clock.
        unsafe { libc::setrlimit(what, &limit) };
    };
    #[cfg(target_os = "linux")]
    limit(libc::RLIMIT_DATA, MEMORY);
    // macOS takes a memory limit but does not keep to it.
    #[cfg(not(target_os = "linux"))]
    watch_memory(MEMORY);
    limit(libc::RLIMIT_CPU, time.as_secs() + 1);
    limit(libc::RLIMIT_CORE, 0);
    limit(libc::RLIMIT_FSIZE, 0);
    // No more than the three that are open: no files, and no connections.
    limit(libc::RLIMIT_NOFILE, 3);
}

/// Ends the process soon after it has taken more than `most` bytes of memory.
#[cfg(unix)]
pub fn watch_memory(most: u64) {
    let used = || unsafe {
        let mut usage = std::mem::zeroed::<libc::rusage>();
        libc::getrusage(libc::RUSAGE_SELF, &mut usage);
        let unit = if cfg!(target_os = "macos") { 1 } else { 1024 };
        usage.ru_maxrss as u64 * unit
    };
    let start = used();
    std::thread::spawn(move || loop {
        if used() > start + most {
            unsafe { libc::_exit(9) };
        }
        std::thread::sleep(Duration::from_millis(50));
    });
}

#[cfg(windows)]
pub fn this_process(time: Duration) {
    use windows_sys::Win32::System::JobObjects::*;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    unsafe {
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_PROCESS_TIME
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        // In units of 100 nanoseconds.
        limits.BasicLimitInformation.PerProcessUserTimeLimit = (time.as_secs() as i64 + 1) * 10_000_000;
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        limits.ProcessMemoryLimit = MEMORY as usize;
        // The job stays for as long as the process, so its handle is never closed.
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        );
        AssignProcessToJobObject(job, GetCurrentProcess());
    }
}
