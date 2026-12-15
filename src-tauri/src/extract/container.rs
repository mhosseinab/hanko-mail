//! Windows only: starts the child in an AppContainer with no capabilities, which reaches neither the
//! user's files nor the network. A process is in a container from its start or never, so this is the
//! parent's part; the other limits are in `limit.rs`. When there is no container, there is no child.

use std::io::{self, PipeReader, PipeWriter};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::ExitStatusExt;
use std::path::Path;
use std::process::ExitStatus;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use windows_sys::core::{w, BOOL};
use windows_sys::Win32::Foundation::{LocalFree, SetHandleInformation, ERROR_ALREADY_EXISTS, HANDLE, HANDLE_FLAG_INHERIT, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::Security::Authorization::*;
use windows_sys::Win32::Security::Isolation::{CreateAppContainerProfile, DeriveAppContainerSidFromAppContainerName};
use windows_sys::Win32::Security::{FreeSid, DACL_SECURITY_INFORMATION, NO_INHERITANCE, PSID, SECURITY_CAPABILITIES};
use windows_sys::Win32::Storage::FileSystem::{FILE_GENERIC_EXECUTE, FILE_GENERIC_READ};
use windows_sys::Win32::System::Threading::*;

/// What `child.rs` uses of `std::process::Child`, which cannot be made for a process started here.
pub struct Child {
    pub stdin: Option<PipeWriter>,
    pub stdout: Option<PipeReader>,
    process: OwnedHandle,
}

impl Child {
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        match unsafe { WaitForSingleObject(self.process.as_raw_handle(), 0) } {
            WAIT_OBJECT_0 => {
                let mut code = 0;
                check(unsafe { GetExitCodeProcess(self.process.as_raw_handle(), &mut code) })?;
                Ok(Some(ExitStatus::from_raw(code)))
            }
            WAIT_TIMEOUT => Ok(None),
            _ => Err(io::Error::last_os_error()),
        }
    }

    pub fn kill(&mut self) -> io::Result<()> {
        check(unsafe { TerminateProcess(self.process.as_raw_handle(), 1) })
    }

    pub fn wait(&mut self) -> io::Result<()> {
        match unsafe { WaitForSingleObject(self.process.as_raw_handle(), INFINITE) } {
            WAIT_OBJECT_0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

/// The container as Windows knows it. Windows starts nothing in one that was not made before: it
/// keeps an empty folder of its own for each, and the app makes this one the first time.
struct Container(PSID);

impl Container {
    fn new() -> io::Result<Self> {
        const MADE_BEFORE: i32 = (0x8007_0000 | ERROR_ALREADY_EXISTS) as i32;
        static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
        let _turn = ONE_AT_A_TIME.lock();
        let (name, mut sid) = (w!("HankoMail.AttachedFile"), null_mut());
        let made = unsafe { CreateAppContainerProfile(name, w!("HankoMail"), w!("Reads attached files"), null(), 0, &mut sid) };
        let known = if made == MADE_BEFORE { unsafe { DeriveAppContainerSidFromAppContainerName(name, &mut sid) } } else { made };
        match known {
            0 => Ok(Container(sid)),
            error => Err(io::Error::from_raw_os_error(error)),
        }
    }
}

impl Drop for Container {
    fn drop(&mut self) {
        unsafe { FreeSid(self.0) };
    }
}

/// `args` are the app's own words, without spaces or quotes in them.
pub fn start(program: &Path, args: &[&str]) -> io::Result<Child> {
    let container = Container::new()?;
    let path: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
    // Where the app may not change this, as in Program Files, Windows has mostly allowed it already.
    // Without it the child does not start, which the caller sees.
    let _ = allow_to_run(&path, &container);

    let (input, stdin) = io::pipe()?;
    let (stdout, output) = io::pipe()?;
    let process = create(&path, args, &container, [input.as_raw_handle(), output.as_raw_handle()])?;
    // The child's ends close here, so that the answer ends when the child does.
    Ok(Child { stdin: Some(stdin), stdout: Some(stdout), process })
}

/// Lets the container read and run the program, which lies in a folder of the user.
fn allow_to_run(path: &[u16], container: &Container) -> io::Result<()> {
    let entry = EXPLICIT_ACCESS_W {
        grfAccessPermissions: FILE_GENERIC_READ | FILE_GENERIC_EXECUTE,
        grfAccessMode: GRANT_ACCESS,
        grfInheritance: NO_INHERITANCE,
        Trustee: TRUSTEE_W { TrusteeForm: TRUSTEE_IS_SID, ptstrName: container.0.cast(), ..Default::default() },
    };
    let (mut old, mut new, mut descriptor) = (null_mut(), null_mut(), null_mut());
    let (path, what) = (path.as_ptr(), DACL_SECURITY_INFORMATION);
    unsafe {
        let mut error = GetNamedSecurityInfoW(path, SE_FILE_OBJECT, what, null_mut(), null_mut(), &mut old, null_mut(), &mut descriptor);
        if error == 0 {
            error = SetEntriesInAclW(1, &entry, old, &mut new);
        }
        if error == 0 {
            error = SetNamedSecurityInfoW(path, SE_FILE_OBJECT, what, null_mut(), null_mut(), new, null());
        }
        LocalFree(new.cast());
        LocalFree(descriptor);
        if error == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(error as i32)) }
    }
}

/// Starts the program with `ends` as its input and output, and no other handle of the app.
fn create(path: &[u16], args: &[&str], container: &Container, ends: [HANDLE; 2]) -> io::Result<OwnedHandle> {
    let mut line: Vec<u16> = [&[u16::from(b'"')], &path[..path.len() - 1], &[u16::from(b'"')]].concat();
    args.iter().for_each(|arg| line.extend(format!(" {arg}").encode_utf16()));
    line.push(0);
    for end in ends {
        check(unsafe { SetHandleInformation(end, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) })?;
    }
    let nothing = SECURITY_CAPABILITIES { AppContainerSid: container.0, ..Default::default() };

    unsafe {
        let mut size = 0;
        InitializeProcThreadAttributeList(null_mut(), 2, 0, &mut size);
        let mut room = vec![0usize; size.div_ceil(size_of::<usize>())];
        let list: LPPROC_THREAD_ATTRIBUTE_LIST = room.as_mut_ptr().cast();
        check(InitializeProcThreadAttributeList(list, 2, 0, &mut size))?;

        let mut startup = STARTUPINFOEXW { lpAttributeList: list, ..Default::default() };
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        [startup.StartupInfo.hStdInput, startup.StartupInfo.hStdOutput] = ends;
        let mut started = PROCESS_INFORMATION::default();
        let set = |what: u32, value, size| {
            check(UpdateProcThreadAttribute(list, 0, what as usize, value, size, null_mut(), null()))
        };
        let result = set(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, (&raw const nothing).cast(), size_of_val(&nothing))
            .and_then(|()| set(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, ends.as_ptr().cast(), size_of_val(&ends)))
            .and_then(|()| {
                check(CreateProcessW(
                    path.as_ptr(),
                    line.as_mut_ptr(),
                    null(),
                    null(),
                    1,
                    EXTENDED_STARTUPINFO_PRESENT | DETACHED_PROCESS,
                    null(),
                    null(),
                    (&raw const startup).cast(),
                    &mut started,
                ))
            });
        DeleteProcThreadAttributeList(list);
        result?;
        drop(OwnedHandle::from_raw_handle(started.hThread));
        Ok(OwnedHandle::from_raw_handle(started.hProcess))
    }
}

fn check(done: BOOL) -> io::Result<()> {
    if done == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
