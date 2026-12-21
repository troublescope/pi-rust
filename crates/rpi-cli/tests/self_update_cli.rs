#![cfg(unix)]

use std::{fs, os::unix::fs::symlink, process::Command};

#[test]
fn non_termux_update_prints_the_termux_install_instruction() {
    let root = tempfile::tempdir().unwrap();
    let keg = root.path().join("Cellar/rpi/1.2.3_1");
    fs::create_dir_all(keg.join("bin")).unwrap();
    let executable = keg.join("bin/rpi");
    fs::copy(env!("CARGO_BIN_EXE_rpi"), &executable).unwrap();

    let link = root.path().join("bin/rpi");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    symlink("../Cellar/rpi/1.2.3_1/bin/rpi", &link).unwrap();

    let agent = root.path().join("agent");
    let run_update = |args: &[&str]| {
        Command::new(&link)
            .env_clear()
            .env("RPI_CODING_AGENT_DIR", &agent)
            .current_dir(root.path())
            .arg("update")
            .args(args)
            .output()
            .unwrap()
    };

    let output = run_update(&["--check"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("Termux only"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("install.sh"));
    assert!(!agent.join("self-update").exists());
}
