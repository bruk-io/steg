//! What macOS says about a running process: its name and its working directory. The one module
//! that calls `libproc`; everything here is `None` for a process that is gone, or that belongs
//! to someone who does not let us look.

use std::ffi::{CStr, c_void};
use std::mem::size_of;
use std::path::Path;

use nix::libc;

/// Longer than any name `proc_name` gives (32 bytes), and `proc_pidpath`'s own largest answer.
const TEXT_BYTES: usize = libc::PROC_PIDPATHINFO_MAXSIZE as usize;

/// What to call the process group `leader` leads: its leader's name or, in a pipeline whose
/// leader has already ended, another member's.
pub(crate) fn group_name(leader: i32) -> Option<String> {
    name(leader).or_else(|| group_members(leader).into_iter().find_map(name))
}

/// `proc_name` answers only for the user's own processes, so one such as `sudo`, which runs as
/// root, is named from its program's path instead.
fn name(pid: i32) -> Option<String> {
    text(|buffer, bytes| {
        // SAFETY: `buffer` is `bytes` long and writable, and is only written to in this call.
        unsafe { libc::proc_name(pid, buffer, bytes) }
    })
    .or_else(|| {
        let path = text(|buffer, bytes| {
            // SAFETY: as above.
            unsafe { libc::proc_pidpath(pid, buffer, bytes) }
        })?;
        Some(Path::new(&path).file_name()?.to_str()?.to_owned())
    })
}

/// The text a call writes into a buffer it is given, which returns 0 or less when it fails.
fn text(write: impl FnOnce(*mut c_void, u32) -> i32) -> Option<String> {
    let mut buffer = [0_u8; TEXT_BYTES];
    if write(buffer.as_mut_ptr().cast(), TEXT_BYTES as u32) <= 0 {
        return None;
    }
    let text = CStr::from_bytes_until_nul(&buffer).ok()?;
    Some(text.to_string_lossy().into_owned()).filter(|text| !text.is_empty())
}

fn group_members(leader: i32) -> Vec<i32> {
    let mut pids = [0_i32; 64];
    // SAFETY: the buffer is `size_of_val(&pids)` long and writable, and is only written to in
    // this call.
    let _ = unsafe {
        libc::proc_listpgrppids(
            leader,
            pids.as_mut_ptr().cast(),
            size_of_val(&pids) as libc::c_int,
        )
    };
    pids.into_iter().filter(|pid| *pid > 0).collect()
}

/// The working directory of `pid`, with every symbolic link in it resolved.
pub(crate) fn folder(pid: i32) -> Option<String> {
    let bytes = size_of::<libc::proc_vnodepathinfo>() as libc::c_int;
    // SAFETY: the struct is plain numbers and byte arrays, for which all zeroes is a value.
    let mut info: libc::proc_vnodepathinfo = unsafe { std::mem::zeroed() };
    // SAFETY: `info` is `bytes` long and writable, and is what this flavour writes.
    let written = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDVNODEPATHINFO,
            0,
            (&raw mut info).cast(),
            bytes,
        )
    };
    if written != bytes {
        return None;
    }
    let path: Vec<u8> = info
        .pvi_cdir
        .vip_path
        .as_flattened()
        .iter()
        .map(|byte| byte.cast_unsigned())
        .take_while(|byte| *byte != 0)
        .collect();
    String::from_utf8(path).ok().filter(|path| !path.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{folder, group_name, name};

    #[test]
    fn this_process_has_a_name_and_its_own_folder() {
        let pid = i32::try_from(std::process::id()).unwrap();
        assert!(name(pid).is_some());
        let here = std::env::current_dir().unwrap().canonicalize().unwrap();
        assert_eq!(folder(pid).as_deref(), here.to_str());
    }

    #[test]
    fn a_process_of_another_user_is_named_from_its_path() {
        assert_eq!(name(1).as_deref(), Some("launchd"));
    }

    #[test]
    fn no_process_has_neither() {
        assert_eq!(group_name(i32::MAX), None);
        assert_eq!(folder(i32::MAX), None);
    }
}
