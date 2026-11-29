use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_CustomHash");
const ABC: &str = "UZqtidrNY6qKUvgSxvkHcoWSvL4s6_Wq";
const EMPTY_HAN: &str = "𡴦𥼨𤢍𦀘𤘂𣘠㝴𠳷䄑𣜽𠜈𤵡韀𧯾𢍀𦳌𧄛斬㯟㢡𦍡𧳁胭脃𠋯𧿸𠅡𣔂𦔫阄執嵢";
const POLISH_HAN: &str = "厥霽𠸆𦆾𧄷𧿍𢊳铁䟩𨑭槶惋癓𠙄𦅽蝁𨧦𣮶糶癇蝸𠩒𡟀𤝂鮘𤺢犷𣟾𦯎𢄱㦲䡁";

fn invoke(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().unwrap()
}

fn pipe(args: &[&str], bytes: &[u8]) -> Output {
    let mut child = Command::new(BIN)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    child.wait_with_output().unwrap()
}

fn check_output(output: Output, code: i32, stdout: &str) {
    assert_eq!(output.status.code(), Some(code), "{:?}", output);
    assert_eq!(output.stdout, stdout.as_bytes());
    assert!(output.stderr.is_empty());
}

fn check_error(output: Output, code: i32, message: &str) {
    assert_eq!(output.status.code(), Some(code), "{:?}", output);
    assert!(output.stdout.is_empty());
    let diagnostics = String::from_utf8(output.stderr).unwrap();
    assert!(diagnostics.starts_with("CustomHash: "));
    assert!(diagnostics.contains(message), "{diagnostics:?}");
    assert!(!diagnostics.contains('\x1b'));
}

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!("customhash-{}-{label}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn frozen_vectors_use_the_real_binary_and_utf8_stdout() {
    for (args, expected) in [
        (vec!["hash", "--text="], EMPTY_HAN),
        (vec!["hash", "--format", "url", "--text", "abc"], ABC),
        (
            vec![
                "hash",
                "--context=pl.test",
                "--text",
                "Zażółć gęślą jaźń 🧗",
            ],
            POLISH_HAN,
        ),
    ] {
        check_output(invoke(&args), 0, &format!("{expected}\n"));
    }
    check_output(
        pipe(&["hash", "--format=url", "--stdin"], b"a\r\nb\rc\n"),
        0,
        "X0Qpu3Uve-isQBOLX1Mbqe72qUeervsx\n",
    );
    check_output(
        pipe(&["hash", "--format=url", "--stdin"], b"\xef\xbb\xbfA\0B\r"),
        0,
        "hlt3G4godLlmzszaeUezcMiQpO5l-eVt\n",
    );
}

#[test]
fn release_1_0_0_text_vectors_match_across_sources() {
    let directory = TestDirectory::new("release-vectors");
    let path = directory.0.join("input.txt");
    for (text, fingerprint) in [
        (
            "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~",
            "SqCRKUJ-u-UNLgNzdyIWGXkyydasiuNr",
        ),
        ("Zażółć gęślą jaźń 🧗", "L9JBU9t3NMVEs7IoDWsQukoFvafMwgCL"),
        ("a\0b\r\n", "OPPFYkDlIIFUjodlU-c8z7CcbgmaXDfB"),
    ] {
        let expected = format!("{fingerprint}\n");
        check_output(
            pipe(&["hash", "--format=url", "--stdin"], text.as_bytes()),
            0,
            &expected,
        );
        std::fs::write(&path, text.as_bytes()).unwrap();
        let output = Command::new(BIN)
            .args(["hash", "--format=url", "--file"])
            .arg(&path)
            .output()
            .unwrap();
        check_output(output, 0, &expected);
        if !text.contains('\0') {
            check_output(
                invoke(&["hash", "--format=url", "--text", text]),
                0,
                &expected,
            );
        }
    }
}

#[test]
fn source_arguments_preserve_native_paths_and_leading_hyphens() {
    let directory = TestDirectory::new("paths");
    let path = directory.0.join("zażółć with spaces.txt");
    std::fs::write(&path, b"abc").unwrap();
    let mut attached = OsString::from("--file=");
    attached.push(&path);
    let output = Command::new(BIN)
        .args(["hash", "--format=url"])
        .arg(attached)
        .output()
        .unwrap();
    check_output(output, 0, &format!("{ABC}\n"));

    std::fs::write(directory.0.join("-"), b"abc").unwrap();
    let output = Command::new(BIN)
        .args(["hash", "--format=url", "--file", "-"])
        .current_dir(&directory.0)
        .output()
        .unwrap();
    check_output(output, 0, &format!("{ABC}\n"));

    let attached = invoke(&["hash", "--format=url", "--text=--help"]);
    assert_eq!(attached.status.code(), Some(0));
    let separated = invoke(&["hash", "--format=url", "--text", "--help"]);
    assert_eq!(attached.stdout, separated.stdout);
    assert_eq!(separated.status.code(), Some(0));
    assert!(separated.stderr.is_empty());
}

#[cfg(unix)]
#[test]
fn native_non_unicode_file_paths_work_and_text_options_require_unicode() {
    use std::os::unix::ffi::OsStrExt;
    let directory = TestDirectory::new("non-unicode-path");
    let name = std::ffi::OsStr::from_bytes(b"bad-\xff.txt");
    std::fs::write(directory.0.join(name), b"abc").unwrap();
    let mut attached = OsString::from("--file=");
    attached.push(name);
    let output = Command::new(BIN)
        .args(["hash", "--format=url"])
        .arg(attached)
        .current_dir(&directory.0)
        .output()
        .unwrap();
    check_output(output, 0, &format!("{ABC}\n"));
    let output = Command::new(BIN)
        .args(["hash", "--text"])
        .arg(name)
        .output()
        .unwrap();
    check_error(output, 2, "valid Unicode");
}

#[test]
fn verifies_both_formats_and_signals_mismatch() {
    check_output(
        invoke(&["verify", "--expect", ABC, "--text=abc"]),
        0,
        "MATCH\n",
    );
    check_output(
        invoke(&["verify", "--expect", ABC, "--text=Abc"]),
        1,
        "MISMATCH\n",
    );
    check_output(
        invoke(&["verify", "--expect", EMPTY_HAN, "--text="]),
        0,
        "MATCH\n",
    );
    check_output(
        invoke(&["verify", "--format=url", "--expect", ABC, "--text=abc"]),
        0,
        "MATCH\n",
    );
}

#[test]
fn rejects_invalid_arguments_before_attempting_io() {
    let directory = TestDirectory::new("missing");
    let missing = directory.0.join("missing.txt");
    let missing = missing.to_str().unwrap();
    for malformed in [
        ABC[..31].to_owned(),
        format!("{ABC}a"),
        format!("{ABC}\n"),
        format!(" {}", &ABC[1..]),
        format!("漢{}", &ABC[1..]),
        format!("={}", &ABC[1..]),
    ] {
        check_error(
            invoke(&["verify", "--file", missing, "--expect", &malformed]),
            2,
            "invalid 32-character",
        );
    }
    check_error(
        invoke(&["verify", "--file", missing, "--expect", ABC, "--format=han"]),
        2,
        "invalid 32-character",
    );
    check_error(
        invoke(&["verify", "--file", missing, "--expect", ABC, "--format=url"]),
        4,
        "cannot open",
    );
    for args in [
        vec!["hash"],
        vec!["hash", "--stdin=yes"],
        vec!["hash", "--text"],
        vec!["hash", "--file="],
        vec!["hash", "--text=abc", "--stdin"],
        vec!["hash", "--stdin", "--stdin"],
        vec!["hash", "--text=abc", "--text=xyz"],
        vec!["hash", "--text=abc", "--profile=Deep"],
        vec!["hash", "--text=abc", "--context=ż"],
        vec!["hash", "--text=abc", "--context=a", "--context=b"],
        vec!["hash", "--text=abc", "--newlines=exact"],
        vec!["hash", "--text=abc", "--record"],
        vec!["verify", "--text=abc", "--expect-record", ABC],
        vec!["hash", "--text=abc", "--expect", ABC],
        vec!["verify", "--stdin"],
        vec!["--version", "hash"],
        vec!["hash", "--help", "--stdin"],
        vec!["hash", "--stdin", "--help"],
        vec!["hash", "--stdin", "extra"],
    ] {
        check_error(invoke(&args), 2, "CustomHash:");
    }
}

#[test]
fn invalid_input_bytes_leave_stdout_empty() {
    check_error(pipe(&["hash", "--stdin"], b"ab\xe2\x82"), 3, "byte 2");
    let directory = TestDirectory::new("invalid-input");
    let path = directory.0.join("invalid.txt");
    std::fs::write(&path, b"ab\xed\xa0\x80").unwrap();
    check_error(
        invoke(&["hash", "--file", path.to_str().unwrap()]),
        3,
        "byte 2",
    );
}

#[test]
fn help_and_version_are_standalone_forms() {
    for args in [
        &[][..],
        &["--help"][..],
        &["hash", "--help"][..],
        &["verify", "--help"][..],
    ] {
        let output = invoke(args);
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        let help = String::from_utf8(output.stdout).unwrap();
        assert!(help.contains("Usage:"));
        assert!(help.contains("32"));
    }
    check_output(invoke(&["--version"]), 0, "CustomHash 1.1.0 (mnu32)\n");
}
