//! Password check through PAM.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    path::Path,
    ptr,
    time::Duration,
};

use zeroize::Zeroizing;

const PAM_SUCCESS: c_int = 0;
const PAM_BUF_ERR: c_int = 5;
const PAM_AUTH_ERR: c_int = 7;
const PAM_MAXTRIES: c_int = 11;
const PAM_CONV_ERR: c_int = 19;
const PAM_PROMPT_ECHO_OFF: c_int = 1;
const PAM_REFRESH_CRED: c_int = 0x10;

#[repr(C)]
struct PamMessage {
    style: c_int,
    text: *const c_char,
}

#[repr(C)]
struct PamResponse {
    text: *mut c_char,
    code: c_int,
}

type Conversation = unsafe extern "C" fn(
    c_int,
    *mut *const PamMessage,
    *mut *mut PamResponse,
    *mut c_void,
) -> c_int;

#[repr(C)]
struct PamConv {
    conv: Conversation,
    data: *mut c_void,
}

enum PamHandle {}

#[link(name = "pam")]
unsafe extern "C" {
    #[cfg(not(test))]
    fn pam_start(
        service: *const c_char,
        user: *const c_char,
        conv: *const PamConv,
        handle: *mut *mut PamHandle,
    ) -> c_int;
    #[cfg(test)]
    fn pam_start_confdir(
        service: *const c_char,
        user: *const c_char,
        conv: *const PamConv,
        confdir: *const c_char,
        handle: *mut *mut PamHandle,
    ) -> c_int;
    fn pam_authenticate(handle: *mut PamHandle, flags: c_int) -> c_int;
    fn pam_setcred(handle: *mut PamHandle, flags: c_int) -> c_int;
    fn pam_end(handle: *mut PamHandle, status: c_int) -> c_int;
}

/// The PAM service to use. A service without a file is handled by `other`,
/// which rejects everybody, so without any of these the screen must not lock.
pub fn service() -> Option<&'static str> {
    ["sora-lock", "swaylock", "login"].into_iter().find(|name| {
        ["/etc/pam.d", "/usr/lib/pam.d"]
            .iter()
            .any(|dir| Path::new(dir).join(name).is_file())
    })
}

/// Login name of the user who runs the locker, not `$USER`.
pub fn user() -> Option<String> {
    // SAFETY: called once from the main thread before any other thread exists;
    // the result is copied right away.
    unsafe {
        let entry = libc::getpwuid(libc::getuid());
        if entry.is_null() {
            return None;
        }
        CStr::from_ptr((*entry).pw_name)
            .to_str()
            .ok()
            .map(str::to_string)
    }
}

/// Answers every hidden prompt with the password.
unsafe extern "C" fn converse(
    count: c_int,
    messages: *mut *const PamMessage,
    responses: *mut *mut PamResponse,
    password: *mut c_void,
) -> c_int {
    let Ok(count) = usize::try_from(count) else {
        return PAM_CONV_ERR;
    };
    // SAFETY: PAM passes `count` valid messages and takes ownership of the
    // malloc'ed answers; `password` is the C string given to `pam_start`.
    unsafe {
        let answers = libc::calloc(count.max(1), size_of::<PamResponse>()).cast::<PamResponse>();
        if answers.is_null() {
            return PAM_BUF_ERR;
        }
        for index in 0..count {
            if (**messages.add(index)).style == PAM_PROMPT_ECHO_OFF {
                (*answers.add(index)).text = libc::strdup(password.cast());
            }
        }
        *responses = answers;
    }
    PAM_SUCCESS
}

/// Blocks until PAM has decided; a wrong password usually takes 2 s.
pub fn check(service: &str, user: &str, password: Zeroizing<String>) -> bool {
    authenticate(service, user, password) == Some(PAM_SUCCESS)
}

/// The fingerprint has a service of its own, so that nobody has to wait for the
/// sensor before the password counts.
const FINGERPRINT: &str = "sora-lock-fingerprint";

/// Blocks until a known finger was on the sensor. False: there is no sensor, no
/// finger is enrolled, or the service is not installed.
pub fn finger(user: &str) -> bool {
    if !Path::new("/etc/pam.d").join(FINGERPRINT).is_file() {
        return false;
    }
    wait_for_finger(
        || authenticate(FINGERPRINT, user, Zeroizing::new(String::new())),
        std::thread::sleep,
    )
}

fn wait_for_finger(
    mut ask: impl FnMut() -> Option<c_int>,
    mut pause: impl FnMut(Duration),
) -> bool {
    /// Errors in a row at the beginning; after that there is no sensor.
    const HOPELESS: u32 = 3;
    let mut works = false;
    let mut errors = 0;
    loop {
        match ask() {
            Some(PAM_SUCCESS) => return true,
            // An unknown finger, or nobody came: ask again.
            Some(PAM_AUTH_ERR | PAM_MAXTRIES) => {
                works = true;
                errors = 0;
                pause(Duration::from_millis(500));
            }
            _ if !works && errors + 1 >= HOPELESS => return false,
            // The sensor is away during a suspend.
            _ => {
                errors += 1;
                pause(Duration::from_secs(u64::from(errors.min(15)) * 2));
            }
        }
    }
}

/// The answer of PAM; none when it did not even start.
fn authenticate(service: &str, user: &str, password: Zeroizing<String>) -> Option<c_int> {
    // `CString::new` would reallocate for the NUL and leave a copy behind.
    let mut secret = Zeroizing::new(Vec::with_capacity(password.len() + 1));
    secret.extend_from_slice(password.as_bytes());
    secret.push(0);
    let (Ok(service), Ok(user)) = (CString::new(service), CString::new(user)) else {
        return None;
    };
    let conv = PamConv {
        conv: converse,
        data: secret.as_ptr().cast_mut().cast(),
    };
    let mut handle = ptr::null_mut();
    // SAFETY: all pointers outlive the PAM transaction, which ends here.
    unsafe {
        #[cfg(not(test))]
        let status = pam_start(service.as_ptr(), user.as_ptr(), &conv, &mut handle);
        #[cfg(test)]
        let status = pam_start_confdir(
            service.as_ptr(),
            user.as_ptr(),
            &conv,
            tests::confdir().as_ptr(),
            &mut handle,
        );
        if status != PAM_SUCCESS {
            return None;
        }
        let status = pam_authenticate(handle, 0);
        if status == PAM_SUCCESS {
            // Renews e.g. Kerberos tickets; the password was right either way.
            pam_setcred(handle, PAM_REFRESH_CRED);
        }
        pam_end(handle, status);
        Some(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{os::unix::fs::PermissionsExt, sync::OnceLock};

    /// PAM services of our own; the real ones would need a real password.
    pub fn confdir() -> &'static CStr {
        static DIR: OnceLock<CString> = OnceLock::new();
        DIR.get_or_init(|| {
            let dir = std::env::temp_dir().join(format!("sora-lock-pam-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let script = dir.join("check.sh");
            std::fs::write(&script, "#!/bin/sh\n[ \"$(tr -d '\\0')\" = 'пароль 1' ]\n").unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
            let rule = format!(
                "auth required pam_exec.so quiet expose_authtok {}\n",
                script.display()
            );
            std::fs::write(dir.join("sora-lock"), rule).unwrap();
            std::fs::write(dir.join("other"), "auth required pam_deny.so\n").unwrap();
            CString::new(dir.to_str().unwrap()).unwrap()
        })
    }

    #[test]
    fn a_finger_is_asked_for_again_until_there_is_no_hope() {
        const UNAVAILABLE: Option<c_int> = Some(9);
        let run = |answers: &[Option<c_int>]| {
            let mut answers = answers.iter();
            let asked = std::cell::Cell::new(0);
            let known = wait_for_finger(
                || {
                    asked.set(asked.get() + 1);
                    *answers.next().expect("asked too often")
                },
                |_| {},
            );
            (known, asked.get())
        };
        let (ok, wrong) = (Some(PAM_SUCCESS), Some(PAM_AUTH_ERR));
        assert_eq!(run(&[ok]), (true, 1));
        assert_eq!(run(&[wrong, Some(PAM_MAXTRIES), ok]), (true, 3));
        // No sensor.
        assert_eq!(run(&[UNAVAILABLE, None, UNAVAILABLE]), (false, 3));
        // Asleep for a while.
        let mut nights = vec![wrong];
        nights.extend([UNAVAILABLE; 40]);
        nights.push(ok);
        assert_eq!(run(&nights), (true, 42));
    }

    #[test]
    fn only_the_right_password_is_accepted() {
        let user = user().unwrap();
        let check =
            |service: &str, text: &str| check(service, &user, Zeroizing::new(text.to_string()));
        assert!(check("sora-lock", "пароль 1"));
        assert!(!check("sora-lock", "пароль"));
        assert!(!check("sora-lock", ""));
        assert!(!check("no-such-service", "пароль 1"));
        std::fs::remove_dir_all(confdir().to_str().unwrap()).unwrap();
    }
}
