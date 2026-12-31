//! Win32 shared memory reader (`OpenFileMappingW` / `MapViewOfFile`) and writer
//! (`CreateFileMappingW`) for RaceRoom `$R3E`.

use std::ffi::OsStr;
use std::mem::{size_of, MaybeUninit};
use std::os::windows::ffi::OsStrExt;
use std::ptr;

use thiserror::Error;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, VirtualQuery,
    FILE_MAP_ALL_ACCESS, FILE_MAP_READ, MEMORY_BASIC_INFORMATION, PAGE_READWRITE,
};

use super::r3e_binding::R3eShared;

/// Minimum plausible backing size for any RaceRoom `$R3E` v2.x/v3.x shared memory block.
/// Real layouts include `all_drivers_data_1[128]` and exceed 35 KB (~43.6 KB in v3.6);
/// checking against 32 KB also catches undersized mappings rounded up to Windows' 4 KB page size.
pub const MIN_R3E_MAPPING_BYTES: usize = 32 * 1024;

#[derive(Debug, Error)]
pub enum SharedMemoryError {
    #[error("Failed to map shared memory '{name}' (Win32 error {code})")]
    MapFailed { name: String, code: u32 },
    #[error("Failed to create shared memory '{name}' (Win32 error {code})")]
    CreateFailed { name: String, code: u32 },
    #[error("Mapped region for '{name}' is too small: {actual} bytes (minimum {minimum})")]
    RegionTooSmall {
        name: String,
        actual: usize,
        minimum: usize,
    },
    #[error("Shared memory reader is not connected")]
    NotConnected,
}

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

/// Checks whether a named Win32 file mapping already exists without keeping it open.
pub fn mapping_exists(name: &str) -> bool {
    let wide = to_wide_null(name);
    unsafe {
        let handle = OpenFileMappingW(FILE_MAP_READ, 0, wide.as_ptr());
        if handle.is_null() {
            false
        } else {
            CloseHandle(handle);
            true
        }
    }
}

/// Read-only handle wrapper around RaceRoom's `$R3E` Win32 file mapping.
pub struct SharedMemoryReader {
    mapping_name: String,
    wide_name: Vec<u16>,
    handle: HANDLE,
    view_ptr: *const u8,
    mapped_size: usize,
}

// Win32 file mapping handles and read-only mapped views are process-wide and safe to move
// across threads when exclusively owned (`&mut self` for connect/disconnect).
unsafe impl Send for SharedMemoryReader {}

impl SharedMemoryReader {
    pub fn new(mapping_name: impl Into<String>) -> Self {
        let mapping_name = mapping_name.into();
        let wide_name = to_wide_null(&mapping_name);
        Self {
            mapping_name,
            wide_name,
            handle: ptr::null_mut(),
            view_ptr: ptr::null(),
            mapped_size: 0,
        }
    }

    pub fn mapping_name(&self) -> &str {
        &self.mapping_name
    }

    pub fn is_connected(&self) -> bool {
        !self.handle.is_null() && !self.view_ptr.is_null()
    }

    pub fn mapped_size(&self) -> usize {
        self.mapped_size
    }

    /// Attempts to open and map the shared memory section.
    ///
    /// Returns `Ok(false)` when the mapping does not exist yet (e.g., `RRRE.exe` not running).
    pub fn try_connect(&mut self) -> Result<bool, SharedMemoryError> {
        if self.is_connected() {
            return Ok(true);
        }

        unsafe {
            let handle = OpenFileMappingW(FILE_MAP_READ, 0, self.wide_name.as_ptr());
            if handle.is_null() {
                return Ok(false);
            }

            let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, 0);
            if view.Value.is_null() {
                let code = GetLastError();
                CloseHandle(handle);
                return Err(SharedMemoryError::MapFailed {
                    name: self.mapping_name.clone(),
                    code,
                });
            }

            let mut mbi = MaybeUninit::<MEMORY_BASIC_INFORMATION>::zeroed();
            let queried = VirtualQuery(
                view.Value,
                mbi.as_mut_ptr(),
                size_of::<MEMORY_BASIC_INFORMATION>(),
            );
            let region_size = if queried == 0 {
                0
            } else {
                mbi.assume_init().RegionSize
            };

            if region_size < MIN_R3E_MAPPING_BYTES {
                UnmapViewOfFile(view);
                CloseHandle(handle);
                return Err(SharedMemoryError::RegionTooSmall {
                    name: self.mapping_name.clone(),
                    actual: region_size,
                    minimum: MIN_R3E_MAPPING_BYTES,
                });
            }

            self.handle = handle;
            self.view_ptr = view.Value as *const u8;
            self.mapped_size = region_size;
            Ok(true)
        }
    }

    /// Verifies that the external mapping is still accessible.
    ///
    /// Used to detect abrupt simulator termination even if our mapped view remains valid.
    pub fn is_backing_alive(&self) -> bool {
        mapping_exists(&self.mapping_name)
    }

    /// Copies the current shared memory block into an owned `R3eShared` value.
    pub fn read_raw(&self) -> Result<R3eShared, SharedMemoryError> {
        if !self.is_connected() {
            return Err(SharedMemoryError::NotConnected);
        }

        let copy_len = self.mapped_size.min(size_of::<R3eShared>());
        let mut out = MaybeUninit::<R3eShared>::zeroed();
        unsafe {
            ptr::copy_nonoverlapping(self.view_ptr, out.as_mut_ptr() as *mut u8, copy_len);
            Ok(out.assume_init())
        }
    }

    /// Unmaps the view and closes the Win32 handle. Safe to call repeatedly.
    pub fn disconnect(&mut self) {
        unsafe {
            if !self.view_ptr.is_null() {
                let view = windows_sys::Win32::System::Memory::MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: self.view_ptr as *mut _,
                };
                UnmapViewOfFile(view);
                self.view_ptr = ptr::null();
            }
            if !self.handle.is_null() {
                CloseHandle(self.handle);
                self.handle = ptr::null_mut();
            }
        }
        self.mapped_size = 0;
    }
}

impl Drop for SharedMemoryReader {
    fn drop(&mut self) {
        self.disconnect();
    }
}

/// Read-write shared memory wrapper used by the 60 Hz mock telemetry generator and tests.
pub struct SharedMemoryWriter {
    mapping_name: String,
    handle: HANDLE,
    view_ptr: *mut u8,
    size: usize,
}

unsafe impl Send for SharedMemoryWriter {}

impl SharedMemoryWriter {
    pub fn create(mapping_name: impl Into<String>) -> Result<Self, SharedMemoryError> {
        let mapping_name = mapping_name.into();
        let wide_name = to_wide_null(&mapping_name);
        let size = size_of::<R3eShared>();

        unsafe {
            let handle = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                ptr::null(),
                PAGE_READWRITE,
                0,
                size as u32,
                wide_name.as_ptr(),
            );
            if handle.is_null() {
                return Err(SharedMemoryError::CreateFailed {
                    name: mapping_name,
                    code: GetLastError(),
                });
            }

            let view = MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, size);
            if view.Value.is_null() {
                let code = GetLastError();
                CloseHandle(handle);
                return Err(SharedMemoryError::MapFailed {
                    name: mapping_name,
                    code,
                });
            }

            let view_ptr = view.Value as *mut u8;
            ptr::write_bytes(view_ptr, 0, size);

            Ok(Self {
                mapping_name,
                handle,
                view_ptr,
                size,
            })
        }
    }

    pub fn mapping_name(&self) -> &str {
        &self.mapping_name
    }

    pub fn write_raw(&mut self, data: &R3eShared) {
        unsafe {
            ptr::copy_nonoverlapping(data as *const R3eShared as *const u8, self.view_ptr, self.size);
        }
    }
}

impl Drop for SharedMemoryWriter {
    fn drop(&mut self) {
        unsafe {
            if !self.view_ptr.is_null() {
                let view = windows_sys::Win32::System::Memory::MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: self.view_ptr as *mut _,
                };
                UnmapViewOfFile(view);
                self.view_ptr = ptr::null_mut();
            }
            if !self.handle.is_null() {
                CloseHandle(self.handle);
                self.handle = ptr::null_mut();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::telemetry::r3e_binding::{
        decode_c_utf8, encode_c_utf8, R3E_VERSION_MAJOR, R3E_VERSION_MINOR,
    };

    fn unique_mapping_name(tag: &str) -> String {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        format!("Local\\$R3E_TEST_{tag}_{}_{nanos}", std::process::id())
    }

    #[test]
    fn connect_returns_false_when_mapping_absent() {
        let name = unique_mapping_name("ABSENT");
        let mut reader = SharedMemoryReader::new(name);
        assert!(!reader.try_connect().unwrap());
        assert!(!reader.is_connected());
        assert!(reader.read_raw().is_err());
    }

    #[test]
    fn writer_reader_roundtrip_and_handle_lifecycle() {
        let name = unique_mapping_name("ROUNDTRIP");
        let mut writer = SharedMemoryWriter::create(&name).unwrap();
        let mut sample = R3eShared::zeroed();
        sample.version_major = R3E_VERSION_MAJOR;
        sample.version_minor = R3E_VERSION_MINOR;
        sample.track_name = encode_c_utf8("Monza");
        sample.layout_length = 5793.0;
        sample.car_speed = 70.5;
        writer.write_raw(&sample);

        let mut reader = SharedMemoryReader::new(&name);
        for _ in 0..100 {
            assert!(reader.try_connect().unwrap());
            assert!(reader.is_connected());
            let read_back = reader.read_raw().unwrap();
            let v_maj = { read_back.version_major };
            let v_min = { read_back.version_minor };
            let len = { read_back.layout_length };
            let spd = { read_back.car_speed };
            assert_eq!(v_maj, R3E_VERSION_MAJOR);
            assert_eq!(v_min, R3E_VERSION_MINOR);
            assert_eq!(decode_c_utf8(&read_back.track_name), "Monza");
            assert!((len - 5793.0).abs() < 1e-4);
            assert!((spd - 70.5).abs() < 1e-4);
            reader.disconnect();
            // Double disconnect must be a safe no-op
            reader.disconnect();
            assert!(!reader.is_connected());
        }

        drop(writer);
        assert!(!mapping_exists(&name));
    }

    #[test]
    fn rejects_undersized_mapping() {
        let name = unique_mapping_name("SMALL");
        let wide = to_wide_null(&name);
        let handle = unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                ptr::null(),
                PAGE_READWRITE,
                0,
                128,
                wide.as_ptr(),
            )
        };
        assert!(!handle.is_null());

        let mut reader = SharedMemoryReader::new(&name);
        let err = reader.try_connect().unwrap_err();
        assert!(matches!(err, SharedMemoryError::RegionTooSmall { .. }));
        assert!(!reader.is_connected());

        unsafe {
            CloseHandle(handle);
        }
    }
}
