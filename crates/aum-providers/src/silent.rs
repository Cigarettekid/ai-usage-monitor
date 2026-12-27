//! Windows provider checks need only the CLI itself. A hidden parent alone
//! cannot prevent an updater from opening a new console.
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::{ChildExt, CommandExt};
use std::process::{Child, Command};
use windows_sys::Win32::System::JobObjects::*;
use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED, ResumeThread};

/// Keep the returned job alive until the check finishes. Fail closed if
/// Windows cannot enforce the limit, including inside a restrictive outer job.
pub fn spawn(command: &mut Command, flags: u32) -> io::Result<(Child, OwnedHandle)> {
    // SAFETY: unnamed, non-inheritable job. Transfer its sole handle once.
    let job = unsafe {
        let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        OwnedHandle::from_raw_handle(raw)
    };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags =
        JOB_OBJECT_LIMIT_ACTIVE_PROCESS | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    // SAFETY: live job and matching information type, size and pointer.
    if unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let mut child = command
        .creation_flags(flags | CREATE_NO_WINDOW | CREATE_SUSPENDED)
        .show_window(0) // SW_HIDE
        .spawn()?;
    // SAFETY: all three handles are borrowed from live owners. Short circuit
    // before resume on assignment failure so no CLI code runs uncontained.
    if unsafe {
        AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) == 0
            || ResumeThread(child.main_thread_handle().as_raw_handle()) == u32::MAX
    } {
        let error = io::Error::last_os_error();
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    Ok((child, job))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Stdio;

    #[test]
    fn nested_launch_is_denied_before_provider_code_runs() {
        const MARKER: &str = "AUM_TEST_NESTED_LAUNCH";
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        if std::env::var_os(MARKER).is_some() {
            // Simulate a CLI immediately starting another copy of itself.
            let result = cmd.arg("--list").creation_flags(CREATE_NO_WINDOW).status();
            assert!(result.is_err());
            return;
        }
        cmd.args([
            "--exact",
            "silent::tests::nested_launch_is_denied_before_provider_code_runs",
        ])
        .env(MARKER, "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        let (child, _job) = spawn(&mut cmd, 0).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success(), "{out:?}");
        assert!(String::from_utf8_lossy(&out.stdout).contains("1 passed"));
    }
}
