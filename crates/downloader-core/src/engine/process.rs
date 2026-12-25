use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::{ExitStatus, Stdio};
#[cfg(unix)]
use std::time::Duration;

use tokio::process::{Child, ChildStderr, ChildStdout, Command};

use crate::error::CoreError;

#[cfg(unix)]
const GRACEFUL_SHUTDOWN_TIMEOUT: Duration = Duration::from_millis(1500);

/// Managed subprocess handle that guarantees clean process-tree termination on cancellation:
/// - Unix: spawns child in its own process group (`process_group(0)`), sends `SIGTERM` -> 1500ms -> `SIGKILL` to `-pgid`.
/// - Windows: spawns with `CREATE_NO_WINDOW` and binds to a Win32 Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
pub struct ManagedProcess {
    child: Child,
    #[cfg(unix)]
    pgid: Option<libc::pid_t>,
    #[cfg(windows)]
    job: Option<WindowsJobObject>,
}

impl ManagedProcess {
    /// Start `program` in `working_dir`, or in the current folder if `None`.
    pub fn spawn(
        program: &Path,
        args: impl IntoIterator<Item = impl AsRef<OsStr>>,
        working_dir: Option<&Path>,
    ) -> io::Result<Self> {
        let mut cmd = Command::new(program);
        if let Some(dir) = working_dir {
            cmd.current_dir(dir);
        }
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        #[cfg(unix)]
        {
            cmd.process_group(0);
        }

        // Under an older locale such as ISO-8859-1, yt-dlp would name files and print paths in it.
        #[cfg(target_os = "linux")]
        cmd.env("LC_ALL", "C.UTF-8");

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let child = cmd.spawn()?;

        #[cfg(unix)]
        let pgid = child.id().map(|pid| pid as libc::pid_t);

        #[cfg(windows)]
        let job = WindowsJobObject::attach_child(&child);

        Ok(Self {
            child,
            #[cfg(unix)]
            pgid,
            #[cfg(windows)]
            job,
        })
    }

    pub fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.child.stdout.take()
    }

    pub fn take_stderr(&mut self) -> Option<ChildStderr> {
        self.child.stderr.take()
    }

    pub async fn wait(&mut self) -> Result<ExitStatus, CoreError> {
        self.child
            .wait()
            .await
            .map_err(|err| CoreError::InternalIo(format!("Failed waiting on child process: {err}")))
    }

    /// Cleanly terminate the entire child process tree (`yt-dlp`, `ffmpeg`, `deno`).
    pub async fn terminate_tree(&mut self) {
        #[cfg(unix)]
        {
            if let Some(pgid) = self.pgid {
                // SAFETY: sending SIGTERM to our own child process group `-pgid`.
                unsafe {
                    libc::kill(-pgid, libc::SIGTERM);
                }
                if tokio::time::timeout(GRACEFUL_SHUTDOWN_TIMEOUT, self.child.wait())
                    .await
                    .is_ok()
                {
                    return;
                }
                // Escalate to SIGKILL for the entire process group if it did not exit in time.
                unsafe {
                    libc::kill(-pgid, libc::SIGKILL);
                }
            }
            let _ = self.child.kill().await;
        }

        #[cfg(windows)]
        {
            if let Some(job) = self.job.take() {
                job.terminate();
            }
            let _ = self.child.kill().await;
        }
    }
}

#[cfg(unix)]
impl Drop for ManagedProcess {
    fn drop(&mut self) {
        if let Some(pgid) = self.pgid {
            // Best-effort process group cleanup if dropped unexpectedly while still running.
            if let Ok(None) = self.child.try_wait() {
                unsafe {
                    libc::kill(-pgid, libc::SIGKILL);
                }
            }
        }
    }
}

#[cfg(windows)]
struct WindowsJobObject {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
unsafe impl Send for WindowsJobObject {}
#[cfg(windows)]
unsafe impl Sync for WindowsJobObject {}

#[cfg(windows)]
impl WindowsJobObject {
    fn attach_child(child: &Child) -> Option<Self> {
        use std::mem::{size_of, zeroed};
        use std::ptr::null;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };

        let raw_process = child.raw_handle()?;
        unsafe {
            let handle = CreateJobObjectW(null(), null());
            if handle.is_null() {
                return None;
            }

            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

            let set_ok = SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if set_ok == 0 {
                CloseHandle(handle);
                return None;
            }

            let assign_ok = AssignProcessToJobObject(handle, raw_process);
            if assign_ok == 0 {
                CloseHandle(handle);
                return None;
            }

            Some(Self { handle })
        }
    }

    fn terminate(self) {
        use windows_sys::Win32::System::JobObjects::TerminateJobObject;
        unsafe {
            TerminateJobObject(self.handle, 1);
        }
        // Drop closes handle.
    }
}

#[cfg(windows)]
impl Drop for WindowsJobObject {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        unsafe {
            CloseHandle(self.handle);
        }
    }
}
