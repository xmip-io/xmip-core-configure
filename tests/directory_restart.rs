//! Each check uses a new process. No cached role or in-memory clock survives.
use std::process::Command;

use file::temporary::Folder;
use xmip_core_configure::directory::{INSTALLED, Identity, distribution};

const FIRST: &str = r#"
directory_id = "offline"
issued = 100
expires = 4102444800
[[bindings]]
group_id = "admins"
scope = "Directory"
role = "Administrator"
[[members]]
account = "member"
groups = ["admins"]
"#;

#[test]
fn fresh_process() {
    if let Ok(case) = std::env::var("XMIP_TEST_RESTART") {
        let directory = INSTALLED
            .as_ref()
            .expect("settings")
            .as_ref()
            .expect("directory");
        let start = std::env::var("XMIP_TEST_EPOCH")
            .expect("epoch")
            .parse::<i64>()
            .expect("time");
        let (wall, expected) = match case.as_str() {
            "initial" => (start, Some(3)),
            "downgrade" => (start + 1, Some(0)),
            "backwards" => (start - 1, None),
            "expired" => (4_102_444_800, None),
            _ => (start + 2, None),
        };
        assert_eq!(
            directory.role(Identity::Account("member"), "orders", wall),
            expected
        );
        return;
    }

    let folder = Folder::new("directory-restart");
    let path = folder.join("members.toml");
    std::fs::write(&path, FIRST).expect("baseline");
    distribution::initialize(&path, "offline").expect("initialize");
    let start = xcore::Clock::unix_seconds(&xcore::SystemClock);
    let check = |case: &str, text: &str| {
        std::fs::write(&path, text).expect("install");
        let output = Command::new(std::env::current_exe().expect("executable"))
            .args(["--exact", "fresh_process"])
            .env("XMIP_DIRECTORY_ID", "offline")
            .env("XMIP_DIRECTORY_SNAPSHOT", &path)
            .env("XMIP_TEST_RESTART", case)
            .env("XMIP_TEST_EPOCH", start.to_string())
            .output()
            .expect("run process");
        assert!(
            output.status.success(),
            "{case}: {}",
            String::from_utf8_lossy(&output.stdout)
        );
    };
    check("initial", FIRST);
    let next = FIRST
        .replace("issued = 100", "issued = 101")
        .replace("Administrator", "Observer");
    check("downgrade", &next);
    check("replay", FIRST);
    check("conflict", &next.replace("Observer", "Administrator"));
    check("backwards", &next);
    check("expired", &next);
    check("revived", &next);
}

#[test]
fn the_receiver_requires_a_complete_transfer_and_confirms_exact_retries() {
    use std::io::Write;
    use std::process::Stdio;

    let folder = Folder::new("directory-transfer");
    let path = folder.join("members.toml");
    std::fs::write(&path, FIRST).expect("baseline");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).expect("private");
    }
    let command = |verb: &str| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_xmip-directory"));
        command
            .arg(verb)
            .env("XMIP_DIRECTORY_ID", "offline")
            .env("XMIP_DIRECTORY_SNAPSHOT", &path);
        command
    };
    assert!(command("init").output().expect("init").status.success());
    let next = FIRST.replace("issued = 100", "issued = 101");
    let digest = distribution::receipt(&next, "offline").expect("digest");
    let apply = |body: &str| {
        let mut child = command("apply")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("receiver");
        write!(child.stdin.take().expect("pipe"), "{digest}\n{body}").expect("transfer");
        child.wait_with_output().expect("reply")
    };
    assert!(!apply(next.trim_end()).status.success());
    assert_eq!(std::fs::read_to_string(&path).expect("old"), FIRST);
    for _ in 0..2 {
        let result = apply(&next);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.stdout, format!("{digest}\n").as_bytes());
    }
    assert_eq!(std::fs::read_to_string(&path).expect("installed"), next);
}
