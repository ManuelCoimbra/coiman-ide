//! The Maven Coiman fetched, which is in its tools folder and not on PATH: a test run must
//! call it by its path. Before, `which` found it in the tools folder, so the command said a
//! bare `mvn` and the shell answered "The term 'mvn' is not recognized".
//!
//! A test file of its own: it points the config folder (APPDATA, XDG_CONFIG_HOME) somewhere
//! else, which would disturb other tests in the same process.

use std::path::PathBuf;

use coiman_core::build::maven;
use coiman_core::launch::testing;

#[test]
fn a_fetched_maven_is_called_by_its_path() {
    alone!();
    let base = std::env::temp_dir().join(format!("coiman-fetched-maven-{}", std::process::id()));
    let bin = base.join("coiman-ide/tools/maven/apache-maven-3.9.16/bin");
    std::fs::create_dir_all(&bin).unwrap();
    let name = if cfg!(windows) { "mvn.cmd" } else { "mvn" };
    std::fs::write(bin.join(name), "").unwrap();
    let project = base.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("pom.xml"), "<project/>").unwrap();
    // SAFETY: the only test in this process, set before anything reads them.
    unsafe {
        std::env::set_var("APPDATA", &base);
        std::env::set_var("XDG_CONFIG_HOME", &base);
        std::env::set_var("PATH", base.join("nothing-here"));
    }

    let mvn = maven::find_mvn(&project, Some(&project)).expect("the fetched Maven is found");
    assert_eq!(mvn.program, bin.join(name));
    let call = mvn.command("");
    assert_ne!(call, "mvn", "a bare name the shell can't find");
    // By its path, quoted for the shell (the path's slashes as Coiman joined them).
    assert!(call.starts_with(if cfg!(windows) { "& '" } else { "'" }), "{call}");
    assert!(call.contains("coiman-fetched-maven") && call.contains(name), "{call}");

    let command = testing::with_maven("mvn -q test '-Dtest=CartTest#adds'", &call);
    assert!(command.ends_with(" -q test '-Dtest=CartTest#adds'"), "{command}");
    assert!(!command.starts_with("mvn "), "{command}");

    let _ = std::fs::remove_dir_all(PathBuf::from(&base));
}
