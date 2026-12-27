//! The modes the file commands give depend on the caller's umask. This file holds ONE test
//! because it changes the umask of the process, which every other test would see.

use mx_install::coreutils::{chmod_x, cp, mkdir_p, touch, umask};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Barrier};

#[test]
fn under_a_umask_of_077_cp_chmod_x_touch_and_mkdir_leave_no_bit_for_group_or_others() {
    let dir = std::env::temp_dir().join(format!("mx-install-umask-{}", std::process::id()));
    drop(fs::remove_dir_all(&dir));
    fs::create_dir_all(&dir).unwrap();
    let original = rustix::process::umask(rustix::fs::Mode::from_bits_truncate(0o022));
    let start = Arc::new(Barrier::new(3));
    let readers = (0..2)
        .map(|_| {
            let start = Arc::clone(&start);
            std::thread::spawn(move || {
                start.wait();
                (0..200_000).filter(|_| umask() != 0o022).count()
            })
        })
        .collect::<Vec<_>>();
    start.wait();
    let wrong_reads = readers.into_iter().map(|reader| reader.join().unwrap()).collect::<Vec<_>>();
    assert_eq!(wrong_reads, vec![0, 0], "concurrent reads returned a different umask");
    assert_eq!(umask(), 0o022, "concurrent reads changed the process umask");

    rustix::process::umask(rustix::fs::Mode::from_bits_truncate(0o077));
    let mode = |name: &str| fs::metadata(dir.join(name)).unwrap().permissions().mode() & 0o7777;

    fs::write(dir.join("src"), "x").unwrap();
    fs::set_permissions(dir.join("src"), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(cp(&dir.join("src"), &dir.join("copy")).status, 0);
    assert_eq!(mode("copy"), 0o700, "a new file takes its source's mode under the umask");

    fs::write(dir.join("plain"), "x").unwrap();
    fs::set_permissions(dir.join("plain"), fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(chmod_x(&[dir.join("plain")]).status, 0);
    assert_eq!(mode("plain"), 0o700, "chmod +x adds only the execute bits the umask allows");

    assert_eq!(touch(&dir.join("stamp")).status, 0);
    assert_eq!(mode("stamp"), 0o600);
    assert_eq!(mkdir_p(&[dir.join("made")]).status, 0);
    assert_eq!(mode("made"), 0o700);
    assert_eq!(mx_install::coreutils::umask(), 0o077);

    rustix::process::umask(original);
    drop(fs::remove_dir_all(&dir));
}
