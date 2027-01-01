use std::collections::BTreeMap;
use std::ffi::CStr;
use std::os::raw::c_char;
use std::path::Path;
use std::{fs, io, mem, ptr};

#[cfg(not(target_os = "macos"))]
compile_error!("hdspace only supports macOS");

#[derive(Debug, Clone, PartialEq)]
pub struct Drive {
    pub name: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

impl Drive {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.free_bytes)
    }

    pub fn used_ratio(&self) -> f64 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        self.used_bytes() as f64 / self.total_bytes as f64
    }
}

#[derive(Debug, Clone)]
struct Mount {
    device: String,
    path: String,
    name: String,
    is_apfs: bool,
    total_bytes: u64,
    free_bytes: u64,
}

pub fn read_drives() -> io::Result<Vec<Drive>> {
    let mounts = list_filesystems()?
        .iter()
        .filter(|filesystem| is_visible_drive(filesystem))
        .filter_map(|filesystem| read_mount(filesystem).transpose())
        .collect::<io::Result<Vec<_>>>()?;
    Ok(group_by_drive(mounts))
}

fn list_filesystems() -> io::Result<Vec<libc::statfs>> {
    // Mounts can appear between counting and reading, so leave room for a few more.
    const SPARE_ENTRIES: usize = 16;

    // MNT_NOWAIT keeps an unreachable network share from freezing the display.
    let count = unsafe { libc::getfsstat(ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    if count < 0 {
        return Err(io::Error::last_os_error());
    }

    let mut filesystems: Vec<libc::statfs> = Vec::with_capacity(count as usize + SPARE_ENTRIES);
    let buffer_bytes = filesystems.capacity() * mem::size_of::<libc::statfs>();
    let written = unsafe {
        libc::getfsstat(
            filesystems.as_mut_ptr(),
            buffer_bytes as libc::c_int,
            libc::MNT_NOWAIT,
        )
    };
    if written < 0 {
        return Err(io::Error::last_os_error());
    }
    unsafe { filesystems.set_len(written as usize) };
    Ok(filesystems)
}

fn is_visible_drive(filesystem: &libc::statfs) -> bool {
    let flags = filesystem.f_flags;
    flags & libc::MNT_LOCAL as u32 != 0
        && flags & libc::MNT_DONTBROWSE as u32 == 0
        && text(&filesystem.f_mntfromname).starts_with("/dev/")
}

/// Returns `None` when the drive was ejected after it was listed.
fn read_mount(listed: &libc::statfs) -> io::Result<Option<Mount>> {
    // MNT_NOWAIT sizes may be stale, so ask again for the drives being shown.
    let mut current: libc::statfs = unsafe { mem::zeroed() };
    if unsafe { libc::statfs(listed.f_mntonname.as_ptr(), &mut current) } != 0 {
        let error = io::Error::last_os_error();
        return match error.raw_os_error() {
            Some(libc::ENOENT | libc::ENXIO | libc::ENODEV) => Ok(None),
            _ => Err(error),
        };
    }

    let device = text(&listed.f_mntfromname);
    if text(&current.f_mntfromname) != device {
        return Ok(None);
    }

    let path = text(&current.f_mntonname);
    let block_bytes = u64::from(current.f_bsize);
    Ok(Some(Mount {
        name: volume_name(&path),
        is_apfs: text(&current.f_fstypename) == "apfs",
        total_bytes: current.f_blocks * block_bytes,
        free_bytes: current.f_bavail * block_bytes,
        device,
        path,
    }))
}

fn text(chars: &[c_char]) -> String {
    unsafe { CStr::from_ptr(chars.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

fn volume_name(path: &str) -> String {
    if path == "/" {
        return startup_volume_name().unwrap_or_else(|| "Startup Disk".to_string());
    }
    Path::new(path).file_name().map_or_else(
        || path.to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// macOS links the startup disk's name to `/` inside `/Volumes`.
fn startup_volume_name() -> Option<String> {
    fs::read_dir("/Volumes")
        .ok()?
        .flatten()
        .find(|entry| fs::read_link(entry.path()).is_ok_and(|target| target == Path::new("/")))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
}

/// APFS volumes in one container share free space, so they become one drive.
fn group_by_drive(mut mounts: Vec<Mount>) -> Vec<Drive> {
    mounts.sort_by_key(|mount| (mount.path != "/", mount.name.to_lowercase()));

    let mut positions = BTreeMap::new();
    let mut drives: Vec<Drive> = Vec::new();
    for mount in mounts {
        let key = if mount.is_apfs {
            apfs_container(&mount.device).to_string()
        } else {
            mount.device
        };
        if let Some(&position) = positions.get(&key) {
            let drive: &mut Drive = &mut drives[position];
            drive.name = format!("{} + {}", drive.name, mount.name);
        } else {
            positions.insert(key, drives.len());
            drives.push(Drive {
                name: mount.name,
                total_bytes: mount.total_bytes,
                free_bytes: mount.free_bytes,
            });
        }
    }
    drives
}

/// `/dev/disk3s1s1` -> `/dev/disk3`
fn apfs_container(device: &str) -> &str {
    const PREFIX: &str = "/dev/disk";
    let Some(rest) = device.strip_prefix(PREFIX) else {
        return device;
    };
    let digits = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    &device[..PREFIX.len() + digits]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mount(device: &str, path: &str, is_apfs: bool) -> Mount {
        Mount {
            device: device.to_string(),
            path: path.to_string(),
            name: path.rsplit('/').next().unwrap().to_string(),
            is_apfs,
            total_bytes: 1000,
            free_bytes: 250,
        }
    }

    fn names(drives: &[Drive]) -> Vec<&str> {
        drives.iter().map(|drive| drive.name.as_str()).collect()
    }

    #[test]
    fn apfs_volumes_in_one_container_are_one_drive() {
        let drives = group_by_drive(vec![
            mount("/dev/disk7s2", "/Volumes/Photos", true),
            mount("/dev/disk7s1", "/Volumes/Music", true),
        ]);
        assert_eq!(names(&drives), ["Music + Photos"]);
        assert_eq!(drives[0].total_bytes, 1000);
    }

    #[test]
    fn similar_container_numbers_stay_separate() {
        let drives = group_by_drive(vec![
            mount("/dev/disk1s1", "/Volumes/A", true),
            mount("/dev/disk11s1", "/Volumes/B", true),
        ]);
        assert_eq!(names(&drives), ["A", "B"]);
    }

    #[test]
    fn non_apfs_partitions_on_one_disk_stay_separate() {
        let drives = group_by_drive(vec![
            mount("/dev/disk6s1", "/Volumes/A", false),
            mount("/dev/disk6s2", "/Volumes/B", false),
        ]);
        assert_eq!(names(&drives), ["A", "B"]);
    }

    #[test]
    fn startup_drive_comes_first() {
        let mut startup = mount("/dev/disk3s3s1", "/", true);
        startup.name = "Macintosh HD".to_string();
        let drives = group_by_drive(vec![mount("/dev/disk7s1", "/Volumes/Alpha", true), startup]);
        assert_eq!(names(&drives), ["Macintosh HD", "Alpha"]);
    }

    #[test]
    fn snapshot_device_maps_to_its_container() {
        assert_eq!(apfs_container("/dev/disk3s3s1"), "/dev/disk3");
        assert_eq!(apfs_container("/dev/disk26"), "/dev/disk26");
    }

    #[test]
    fn empty_drive_has_no_used_space() {
        let drive = Drive {
            name: String::new(),
            total_bytes: 0,
            free_bytes: 0,
        };
        assert_eq!(drive.used_ratio(), 0.0);
    }
}
