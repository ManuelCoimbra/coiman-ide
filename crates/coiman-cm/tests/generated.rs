//! Whether `generated/coiman.c` was made from the CM code that is in `cm/` now. If not: `python scripts/build-cm.py`.

use sha2::{Digest, Sha256};

#[test]
fn the_c_code_is_that_of_the_cm_code() {
    let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<_> = std::fs::read_dir(crate_dir.join("cm"))
        .expect("cm/")
        .map(|entry| entry.expect("a file").path())
        .filter(|path| path.extension().is_some_and(|e| e == "cm"))
        .collect();
    files.sort();
    let mut digest = Sha256::new();
    for path in files {
        let name = path.file_name().expect("a name").to_string_lossy().into_owned();
        digest.update(format!("{name}\n"));
        // The same on Windows, where Git may change the ends of lines.
        digest.update(std::fs::read_to_string(&path).expect("text").replace("\r\n", "\n"));
    }
    let sources: String = digest.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let version = include_str!("../cm-version").trim();
    let head = include_str!("../generated/coiman.c").lines().next().expect("a line");
    assert!(
        head.contains(&sources),
        "the CM code has changed: run `python scripts/build-cm.py`\n{head}\nnow {sources}"
    );
    assert!(head.contains(&format!("with cm {version},")), "{head}\nis not from CM {version}");
}
