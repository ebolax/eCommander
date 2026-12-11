//! Read volume interface capabilities instead of guessing from a filesystem's name.
use std::{ffi::CString, io, os::unix::ffi::OsStrExt, path::Path};

#[repr(C)]
struct Attributes {
    count: u16,
    reserved: u16,
    common: u32,
    volume: u32,
    directory: u32,
    file: u32,
    fork: u32,
}
#[repr(C)]
#[derive(Default)]
struct Capabilities {
    length: u32,
    values: [u32; 4],
    valid: [u32; 4],
}
unsafe extern "C" {
    fn getattrlist(
        path: *const std::ffi::c_char,
        attrs: *mut Attributes,
        buffer: *mut std::ffi::c_void,
        size: usize,
        options: std::ffi::c_ulong,
    ) -> std::ffi::c_int;
}
const RENAME_EXCL: u32 = 0x0008_0000;

pub(super) fn atomic_publish_supported(mut path: &Path) -> bool {
    loop {
        let Ok(name) = CString::new(path.as_os_str().as_bytes()) else {
            return true;
        };
        let mut attrs = Attributes {
            count: 5,
            reserved: 0,
            common: 0,
            volume: 0x8002_0000,
            directory: 0,
            file: 0,
            fork: 0,
        };
        let mut result = Capabilities::default();
        // SAFETY: the NUL-terminated path, repr(C) attrlist and correctly sized output buffer
        // remain live for getattrlist. Only ATTR_VOL_INFO | ATTR_VOL_CAPABILITIES is requested.
        let status = unsafe {
            getattrlist(
                name.as_ptr(),
                &mut attrs,
                (&mut result as *mut Capabilities).cast(),
                std::mem::size_of::<Capabilities>(),
                0,
            )
        };
        if status == 0 {
            return result.valid[1] & RENAME_EXCL == 0 || result.values[1] & RENAME_EXCL != 0;
        }
        if io::Error::last_os_error().kind() != io::ErrorKind::NotFound {
            return true;
        }
        let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        else {
            return true;
        };
        path = parent;
    }
}

#[cfg(test)]
#[path = "volume_tests.rs"]
mod tests;
