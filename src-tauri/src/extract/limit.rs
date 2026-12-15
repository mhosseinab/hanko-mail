//! Limits that the child process puts on itself before it looks at a file. Reading or drawing a
//! file needs memory and the two pipes that are already open, and nothing else.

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
    // Where crashes go to a program, the kernel does not keep to the limit above.
    #[cfg(target_os = "linux")]
    unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0) };
    limit(libc::RLIMIT_FSIZE, 0);
    // Needs a descriptor of its own, so it comes before the next line.
    #[cfg(target_os = "linux")]
    let _ = refuse_files_and_connections();
    #[cfg(target_os = "macos")]
    refuse_everything();
    // No more than the three that are open: no files, and no connections.
    limit(libc::RLIMIT_NOFILE, 3);
    #[cfg(target_os = "linux")]
    let _ = allow_only_what_reading_needs();
}

/// The kernel refuses this process every file and every connection, whatever the process does
/// later. A kernel that cannot do (all of) it leaves the other limits.
#[cfg(target_os = "linux")]
fn refuse_files_and_connections() -> Result<(), landlock::RulesetError> {
    use landlock::{Access, AccessFs, AccessNet, Ruleset, RulesetAttr, Scope, ABI};

    Ruleset::default()
        .handle_access(AccessFs::from_all(ABI::V6))?
        .handle_access(AccessNet::from_all(ABI::V6))?
        .scope(Scope::from_all(ABI::V6))?
        .create()?
        .restrict_self()?;
    Ok(())
}

/// The kernel answers every other call as if it did not know it. That makes the C library start
/// threads with `clone`, where a new process can be told from a thread, and not with `clone3`.
#[cfg(target_os = "linux")]
fn allow_only_what_reading_needs() -> Result<(), Box<dyn std::error::Error>> {
    use libc::*;
    use seccompiler::{
        apply_filter, BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition,
        SeccompFilter, SeccompRule,
    };

    let calls = [
        // The two pipes.
        SYS_read, SYS_readv, SYS_write, SYS_writev, SYS_close,
        // Memory.
        SYS_brk, SYS_mmap, SYS_mremap, SYS_munmap, SYS_mprotect, SYS_madvise,
        // Threads, and the end of them and of the process.
        SYS_futex, SYS_set_robust_list, SYS_rseq, SYS_sched_getaffinity, SYS_sched_yield,
        SYS_getpid, SYS_gettid, SYS_exit, SYS_exit_group,
        // Signals, for a stack that overflows.
        SYS_sigaltstack, SYS_rt_sigaction, SYS_rt_sigprocmask, SYS_rt_sigreturn, SYS_restart_syscall,
        // Time and chance.
        SYS_clock_gettime, SYS_gettimeofday, SYS_nanosleep, SYS_clock_nanosleep, SYS_getrandom,
    ];
    let thread = CLONE_THREAD as u64;
    let only_threads = SeccompRule::new(vec![SeccompCondition::new(
        0,
        SeccompCmpArgLen::Dword,
        SeccompCmpOp::MaskedEq(thread),
        thread,
    )?])?;
    let mut rules: std::collections::BTreeMap<i64, Vec<SeccompRule>> =
        calls.into_iter().map(|call| (call, vec![])).collect();
    rules.insert(SYS_clone, vec![only_threads]);
    let filter: BpfProgram = SeccompFilter::new(
        rules,
        SeccompAction::Errno(ENOSYS as u32),
        SeccompAction::Allow,
        std::env::consts::ARCH.try_into()?,
    )?
    .try_into()?;
    apply_filter(&filter)?;
    Ok(())
}

/// The kernel refuses this process files, connections, other programs and the services of the system.
/// What is open already stays so: the two pipes. Apple calls the function deprecated and has no other
/// for a process that locks itself; the sandboxes of browsers are made with it.
#[cfg(target_os = "macos")]
fn refuse_everything() {
    use std::ffi::{c_char, c_int};
    extern "C" {
        fn sandbox_init(profile: *const c_char, flags: u64, error: *mut *mut c_char) -> c_int;
    }
    let mut error = std::ptr::null_mut();
    // A system that does not take the profile leaves the other limits.
    unsafe { sandbox_init(c"(version 1)(deny default)".as_ptr(), 0, &mut error) };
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
