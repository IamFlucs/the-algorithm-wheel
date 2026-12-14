//! Ouvre la roue dans une fenêtre dédiée, liée au processus du serveur.
//!
//! Un navigateur Chromium (Edge, Chrome, Brave, Vivaldi) est lancé en mode application
//! (`--app`, sans barre d'adresse) avec son propre profil : c'est donc un processus à nous.
//! Il est placé dans un « Job Object » Windows réglé pour tuer ses processus quand le job se
//! ferme. Le job se ferme à la mort du serveur, quelle qu'en soit la cause (croix de la console,
//! Ctrl+C, gestionnaire des tâches) : la fenêtre se ferme avec lui.

use std::{path::PathBuf, process::{Child, Command}};

const BROWSERS: [(&str, &str); 4] = [
    ("msedge.exe", r"Microsoft\Edge\Application\msedge.exe"),
    ("chrome.exe", r"Google\Chrome\Application\chrome.exe"),
    ("brave.exe", r"BraveSoftware\Brave-Browser\Application\brave.exe"),
    ("vivaldi.exe", r"Vivaldi\Application\vivaldi.exe"),
];

/// Lance la fenêtre de la roue. `None` si aucun navigateur compatible n'est trouvé.
pub fn open_app_window(url: &str, port: u16) -> Option<Child> {
    let exe = find_browser()?;
    // Profil propre à la roue : le navigateur habituel du joueur n'est pas touché, et la
    // fenêtre ne se greffe pas sur une instance déjà ouverte.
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
        // SAFETY: tampon et longueur cohérents ; valeur par défaut (nom NULL) de type REG_SZ.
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
    // SAFETY: appels Win32 simples sur des handles valides. Le handle du job n'est jamais fermé
    // volontairement : Windows le ferme à la fin du processus, ce qui tue le navigateur.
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
