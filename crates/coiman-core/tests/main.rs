//! The tests that use Coiman's core from outside, above all the extensions in the real plugin host.
//!
//! They are one program: each file for itself would be a program with a whole copy of the core in it, over
//! 100 MB, and 42 of them filled gigabytes of `target/`. Every test still runs in a process of its own
//! (`alone!`), one after another, since many set the environment and count on nobody else reading it.
//!
//! One file: `cargo test --workspace vim_golden`.

use std::fs::File;
use std::process::{Command, Stdio};
use std::sync::Mutex;

/// The first line of every test here: the rest of it runs in a process of its own.
macro_rules! alone {
    () => {
        fn here() {}
        if crate::ran_alone(std::any::type_name_of_val(&here)) {
            return;
        }
    };
}

mod agents_extension;
mod android_extension;
mod apidocs_extension;
mod architecture_build;
mod architecture_extension;
mod architecture_since;
mod benchmarks_extension;
mod buildinfo_extension;
mod class_diagram_extension;
mod code_health_extension;
mod convert_extension;
#[cfg(feature = "cm")]
mod css_in_cm;
mod data_viewers_extension;
#[cfg(feature = "cm")]
mod dbgout_in_cm;
mod docker_extension;
mod docs_extension;
mod embedded_extensions;
#[cfg(feature = "cm")]
mod emmet_in_cm;
mod fetched_maven;
mod git_graph_extension;
mod git_tools_extension;
mod github_actions_extension;
#[cfg(feature = "cm")]
mod html_in_cm;
mod infra_extension;
mod java_maven;
#[cfg(feature = "cm")]
mod light_in_cm;
mod metadata_extension;
mod nosql_extensions;
mod plugin_testing;
mod plugins;
mod pycalls_extension;
mod remote_debug_extension;
mod remote_extension;
mod review_extension;
mod routines_extension;
mod scripts_extension;
mod shaders_extension;
mod snapshots_extension;
mod sql_compare_extension;
mod sql_extension;
#[cfg(feature = "cm")]
mod stacktrace_in_cm;
mod status_extension;
#[cfg(feature = "cm")]
mod table_in_cm;
mod terminal_extension;
mod testing_extras_extension;
#[cfg(feature = "cm")]
mod tree_in_cm;
mod trust;
mod vim_golden;
mod web_extensions;
mod web_extras_extension;

/// Which test a process was started for.
const ALONE: &str = "COIMAN_TEST_ALONE";

/// Runs the test that `here` is in as a process of its own and passes its result on. False in that process.
fn ran_alone(here: &str) -> bool {
    // "integration::file::test::here"
    let name = here.split_once("::").and_then(|(_, rest)| rest.rsplit_once("::")).expect("a test's path").0;
    if std::env::var(ALONE).is_ok_and(|test| test == name) {
        return false;
    }
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|failed| failed.into_inner());
    // What it says goes to files: a pipe stays open as long as anything that the test started still runs.
    let file = |what: &str| {
        std::env::temp_dir().join(format!("coiman-{}-{}-{what}", std::process::id(), name.replace("::", "-")))
    };
    let (said, errors) = (file("said.txt"), file("errors.txt"));
    let status = Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--include-ignored", "--nocapture"])
        .env(ALONE, name)
        .stdin(Stdio::null())
        .stdout(File::create(&said).unwrap())
        .stderr(File::create(&errors).unwrap())
        .status()
        .unwrap();
    let [said, errors] = [said, errors].map(|path| {
        let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
        let _ = std::fs::remove_file(path);
        text
    });
    print!("{said}");
    eprint!("{errors}");
    assert!(status.success(), "{name} failed: what it said is above ({status})");
    assert!(said.contains("1 passed"), "{name} did not run");
    true
}

/// A file that isn't listed above would never run, and a test without `alone!` would disturb others.
#[test]
fn every_file_is_listed_and_every_test_runs_alone() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let main = include_str!("main.rs");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        if path.extension().is_none_or(|e| e != "rs") || name == "main" {
            continue;
        }
        assert!(main.lines().any(|line| line == format!("mod {name};")), "tests/main.rs needs `mod {name};`");
        let text = std::fs::read_to_string(&path).unwrap();
        let count = |what: &str| text.lines().filter(|line| line.trim_end() == what).count();
        assert_eq!(count("#[test]"), count("    alone!();"), "{name}.rs: each test starts with `alone!();`");
    }
}
