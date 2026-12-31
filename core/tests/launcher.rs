//! The `slate` command slate puts in `~/.local/bin`, in a temp home.

use std::path::{Path, PathBuf};

use slate_core::launcher::{install, target};
use slate_core::platform::Os;

#[test]
fn only_a_slate_no_installer_put_on_the_path_gets_one() {
    let image = Path::new("/home/me/slate_0.2.0.AppImage");
    let exe = Path::new("/usr/bin/slate");
    assert_eq!(target(Os::Linux, exe, None), None);
    assert_eq!(
        target(Os::Linux, Path::new("/tmp/.mount_x/slate"), Some(image)),
        Some(image.to_path_buf())
    );
    let mac = |path: &str| target(Os::Mac, Path::new(path), None);
    let app = "/Applications/slate.app/Contents/MacOS/slate";
    assert_eq!(mac(app), Some(PathBuf::from(app)));
    assert_eq!(mac("/Volumes/slate/slate.app/Contents/MacOS/slate"), None);
    assert_eq!(
        mac("/private/var/folders/x/AppTranslocation/1/d/slate.app/Contents/MacOS/slate"),
        None
    );
    assert_eq!(mac("/work/slate/target/debug/slate"), None);
}

#[test]
fn on_windows_it_is_a_script_for_git_bash_and_one_for_cmd() {
    let home = tempfile::TempDir::new().unwrap();
    let bin = home.path().join(".local/bin");
    let exe = Path::new(r"C:\Users\O'Neil\AppData\Local\slate\slate.exe");

    assert!(install(Os::Windows, home.path(), exe).unwrap());

    let read = |name: &str| std::fs::read_to_string(bin.join(name)).unwrap();
    assert_eq!(
        read("slate"),
        "#!/bin/sh\n# Written by slate\nexec 'C:/Users/O'\\''Neil/AppData/Local/slate/slate.exe' \"$@\"\n"
    );
    assert_eq!(
        read("slate.cmd"),
        "@rem Written by slate\r\n@\"C:\\Users\\O'Neil\\AppData\\Local\\slate\\slate.exe\" %*\r\n"
    );
    assert!(!install(Os::Windows, home.path(), exe).unwrap(), "the same");
    // Moved: its own scripts follow; one it didn't write stays.
    std::fs::write(bin.join("slate"), "#!/bin/sh\nmine\n").unwrap();
    assert!(install(Os::Windows, home.path(), Path::new(r"D:\slate.exe")).unwrap());
    assert_eq!(read("slate"), "#!/bin/sh\nmine\n");
    assert!(read("slate.cmd").contains(r"D:\slate.exe"));
}

#[cfg(unix)]
#[test]
fn on_unix_it_is_a_link_that_follows_a_newer_appimage_and_leaves_others_alone() {
    let home = tempfile::TempDir::new().unwrap();
    let slate = home.path().join(".local/bin/slate");
    let image = |name: &str| {
        let file = home.path().join(name);
        std::fs::write(&file, "x").unwrap();
        file
    };
    let (old, new) = (image("slate_1.AppImage"), image("slate_2.AppImage"));

    assert!(install(Os::Linux, home.path(), &old).unwrap());
    assert_eq!(std::fs::read_link(&slate).unwrap(), old);
    assert!(!install(Os::Linux, home.path(), &old).unwrap());
    assert!(install(Os::Linux, home.path(), &new).unwrap());
    assert_eq!(std::fs::read_link(&slate).unwrap(), new);

    // `make install`'s link to a slate that is there, and a file, stay.
    let made = image("slate");
    std::fs::remove_file(&slate).unwrap();
    std::os::unix::fs::symlink(&made, &slate).unwrap();
    assert!(!install(Os::Linux, home.path(), &new).unwrap());
    assert_eq!(std::fs::read_link(&slate).unwrap(), made);
    // Once that is gone, the link is no use to anyone.
    std::fs::remove_file(&made).unwrap();
    assert!(install(Os::Linux, home.path(), &new).unwrap());
    std::fs::remove_file(&slate).unwrap();
    std::fs::write(&slate, "mine").unwrap();
    assert!(!install(Os::Linux, home.path(), &new).unwrap());
    assert_eq!(std::fs::read_to_string(&slate).unwrap(), "mine");
}
