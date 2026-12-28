use std::fs::{File, OpenOptions};
use std::path::Path;
use std::time::{Duration, SystemTime};

pub(crate) const HOUR: Duration = Duration::from_secs(60 * 60);

/// An environment directory with a use marker last touched `hours` ago.
pub(crate) fn environment(root: &Path, name: &str, hours: u64) {
    let path = root.join(name);
    std::fs::create_dir_all(path.join("bin")).expect("create environment");
    std::fs::write(path.join("bin/python"), b"").expect("write interpreter");
    let marker = File::create(path.join(".used")).expect("create marker");
    marker
        .set_modified(SystemTime::now() - HOUR * u32::try_from(hours).expect("hours"))
        .expect("age marker");
}

/// The environment's lock file, held as a preparing task process holds it when `held`.
pub(crate) fn lock(path: &Path, held: bool) -> File {
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .expect("open lock");
    held.then(|| lock.lock().expect("hold lock"));
    lock
}
