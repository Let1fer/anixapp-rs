//! Свободное место на диске каталога загрузок.
//!
//! Платформенный вызов, поэтому живёт здесь, а не в `anix-download`
//! (CLAUDE.md, «Соглашения»): на Unix и Android — `statvfs`, на Windows —
//! `GetDiskFreeSpaceExW`. Что считать «мало места», решает
//! `anix_download::estimate` — сюда за этим не ходят.

use std::path::Path;

/// Сколько байт может занять приложение на диске, где лежит `path`.
///
/// Каталога может ещё не быть (ничего не скачано) — тогда спрашиваем
/// ближайшего существующего предка: диск у них один. `None` — система не
/// ответила; место тогда считается неизвестным, а не кончившимся.
pub fn free_bytes(path: &Path) -> Option<u64> {
    let existing = path.ancestors().find(|candidate| candidate.exists())?;
    platform::free_bytes(existing)
}

#[cfg(unix)]
mod platform {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    pub fn free_bytes(path: &Path) -> Option<u64> {
        let path = CString::new(path.as_os_str().as_bytes()).ok()?;
        let mut stat = std::mem::MaybeUninit::<libc::statvfs>::zeroed();
        // SAFETY: `path` — строка с завершающим нулём, живущая до конца
        // вызова; `stat` — место под структуру, которую `statvfs` заполняет
        // целиком при коде возврата 0, и читаем мы её только тогда.
        let stat = unsafe {
            if libc::statvfs(path.as_ptr(), stat.as_mut_ptr()) != 0 {
                return None;
            }
            stat.assume_init()
        };
        // `f_bavail` — блоки, доступные непривилегированному процессу, в
        // единицах `f_frsize`. Типы полей на разных системах разной ширины.
        #[allow(clippy::unnecessary_cast)]
        let (blocks, size) = (stat.f_bavail as u64, stat.f_frsize as u64);
        Some(blocks.saturating_mul(size))
    }
}

#[cfg(windows)]
mod platform {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    pub fn free_bytes(path: &Path) -> Option<u64> {
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut available = 0u64;
        // SAFETY: `wide` — строка UTF-16 с завершающим нулём, живущая до
        // конца вызова; `available` — действительный указатель на `u64`;
        // два остальных выхода необязательны и переданы нулевыми.
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut available,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        (ok != 0).then_some(available)
    }
}

#[cfg(not(any(unix, windows)))]
mod platform {
    use std::path::Path;

    pub fn free_bytes(_path: &Path) -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_directory_reports_some_free_space() {
        let dir = tempfile::tempdir().unwrap();
        let free = free_bytes(dir.path()).expect("система отвечает про свой диск");
        assert!(free > 0);
    }

    #[test]
    fn missing_directory_is_asked_through_its_ancestor() {
        let dir = tempfile::tempdir().unwrap();
        let deep = dir.path().join("ещё").join("нет").join("такого");
        assert!(free_bytes(&deep).is_some());
    }
}
