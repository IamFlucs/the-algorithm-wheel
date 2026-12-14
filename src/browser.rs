//! Opens the wheel in a dedicated window tied to the server process.
//!
//! A Chromium browser (Edge, Chrome, Brave, Vivaldi) is started in app mode (`--app`, no address
//! bar) with its own profile, so it is a process of ours. It is put in a Windows Job Object set
//! to kill its processes when the job closes. The job closes when the server dies, whatever the
//! cause (console close button, Ctrl+C, Task Manager): the window closes with it.

use std::{path::PathBuf, process::{Child, Command}};

const BROWSERS: [(&str, &str); 4] = [
    ("msedge.exe", r"Microsoft\Edge\Application\msedge.exe"),
    ("chrome.exe", r"Google\Chrome\Application\chrome.exe"),
    ("brave.exe", r"BraveSoftware\Brave-Browser\Application\brave.exe"),
    ("vivaldi.exe", r"Vivaldi\Application\vivaldi.exe"),
];

/// Opens the wheel window. `None` if no compatible browser is found.
pub fn open_app_window(url: &str, port: u16) -> Option<Child> {
    let exe = find_browser()?;
    // Profile of its own: the player's usual browser is left alone, and the window does not
    // attach to an already running instance.
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let profile = base.join("the-algorithm-wheel").join(format!("browser-{port}"));
    let child = Command::new(exe)
        .arg(format!("--app={url}"))
        .arg(format!("--user-data-dir={}", profile.display()))
        .args(["--no-first-run", "--no-default-browser-check", "--window-size=1100,820"])
        .spawn()
        .ok()?;
    close_with_this_process(&child);
    Some(child)
}

fn find_browser() -> Option<PathBuf> {
    BROWSERS.iter().find_map(|(name, rel)| {
        registry_app_path(name).filter(|p| p.exists()).or_else(|| {
            ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
                .iter()
                .filter_map(std::env::var_os)
                .map(|base| PathBuf::from(base).join(rel))
                .find(|p| p.exists())
        })
    })
}

#[cfg(windows)]
fn registry_app_path(exe: &str) -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
    };
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let key = wide(&format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}"));
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| {
        let mut buf = [0u16; 1024];
        let mut len = std::mem::size_of_val(&buf) as u32;
        // SAFETY: buffer and length match; default value (NULL name) of type REG_SZ.
        let rc = unsafe {
            RegGetValueW(root, key.as_ptr(), std::ptr::null(), RRF_RT_REG_SZ, std::ptr::null_mut(),
                buf.as_mut_ptr().cast(), &mut len)
        };
        if rc != 0 {
            return None;
        }
        let chars = (len as usize / 2).saturating_sub(1);
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..chars]).trim_matches('"')))
    })
}

#[cfg(not(windows))]
fn registry_app_path(_: &str) -> Option<PathBuf> {
    None
}

#[cfg(windows)]
fn close_with_this_process(child: &Child) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    // SAFETY: plain Win32 calls on valid handles. The job handle is never closed on purpose:
    // Windows closes it when the process ends, which kills the browser.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const info).cast(),
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        AssignProcessToJobObject(job, child.as_raw_handle());
    }
}

#[cfg(not(windows))]
fn close_with_this_process(_: &Child) {}
