#![cfg(any(unix, windows))]
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn cli_stdout_is_machine_readable() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_qs-factor"))
        .args(["--progress", "never"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"360\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "2\n2\n2\n3\n3\n5\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn cli_reports_elapsed_time_to_stderr() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_qs-factor"))
        .args(["--progress", "always"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"360\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    // Factors still go to stdout, machine-readable.
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "2\n2\n2\n3\n3\n5\n"
    );
    // Elapsed time is reported on stderr as the final line.
    let stderr = String::from_utf8(output.stderr).unwrap();
    let last = stderr.lines().last().unwrap_or("");
    assert!(
        last.starts_with("elapsed: ") && last.ends_with(" s"),
        "stderr did not end with an elapsed-time line: {stderr:?}"
    );
}

#[test]
fn cli_rejects_non_decimal_input() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_qs-factor"))
        .args(["--progress", "never"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"12 34\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
}

/// The generation modes read no input at all, so they are driven with stdin closed: a mode that
/// still blocked on stdin would hang here rather than pass.
#[cfg(feature = "rand")]
fn generate(arguments: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_qs-factor"))
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
        .wait_with_output()
        .unwrap()
}

#[cfg(feature = "rand")]
fn generated_line(arguments: &[&str]) -> String {
    let output = generate(arguments);
    assert!(
        output.status.success(),
        "{arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let mut lines = stdout.lines();
    let value = lines.next().expect("one decimal on stdout").to_owned();
    assert_eq!(lines.next(), None, "stdout must hold exactly one integer");
    value
}

/// Widths where the padded leading pair leaves exactly one candidate, so the expected value can be
/// written down rather than inferred. This pins the padding rule itself: without the second-highest
/// bit a 4-bit draw would also reach 11, and a 3-bit draw 5.
#[cfg(feature = "rand")]
#[test]
fn cli_generates_primes_at_the_widths_with_a_single_answer() {
    assert_eq!(generated_line(&["--gen-prime", "3"]), "7");
    assert_eq!(generated_line(&["--gen-prime", "4"]), "13");
    for _ in 0..8 {
        let two = generated_line(&["--gen-prime", "2"]);
        assert!(two == "2" || two == "3", "2-bit draw returned {two}");
        let five = generated_line(&["--gen-prime", "5"]);
        assert!(five == "29" || five == "31", "5-bit draw returned {five}");
    }
}

/// Round trip through the factorizer: the modulus is exactly the requested width, and the two
/// primes reported on stderr are the ones it actually splits into.
#[cfg(feature = "rand")]
#[test]
fn cli_generated_moduli_factor_back_to_the_reported_primes() {
    let output = generate(&["--gen-rsa", "96", "--progress", "always"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let modulus = String::from_utf8(output.stdout).unwrap();
    let modulus = modulus.trim();
    let stderr = String::from_utf8(output.stderr).unwrap();
    let reported: Vec<&str> = stderr
        .lines()
        .filter_map(|line| {
            line.strip_prefix("p = ")
                .or_else(|| line.strip_prefix("q = "))
        })
        .collect();
    assert_eq!(
        reported.len(),
        2,
        "stderr did not name both primes: {stderr}"
    );
    assert_ne!(reported[0], reported[1], "an RSA modulus needs two primes");

    let mut child = Command::new(env!("CARGO_BIN_EXE_qs-factor"))
        .args(["--progress", "never"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(format!("{modulus}\n").as_bytes())
        .unwrap();
    let factored = child.wait_with_output().unwrap();
    assert!(factored.status.success());
    let factors = String::from_utf8(factored.stdout).unwrap();
    assert_eq!(factors.lines().collect::<Vec<_>>(), reported);
}

/// Without `--progress always` the primes must not appear: stdout carries the modulus and stderr
/// carries nothing, which is what makes `--gen-rsa BITS | qs-factor` a real factorization rather
/// than a lookup.
#[cfg(feature = "rand")]
#[test]
fn cli_keeps_the_primes_off_a_quiet_generation() {
    let output = generate(&["--gen-rsa", "64", "--progress", "never"]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty(), "quiet generation wrote to stderr");
    assert_eq!(String::from_utf8(output.stdout).unwrap().lines().count(), 1);
}

/// A closed pipe is an ordinary way to stop reading — `qs-factor --gen-rsa 512 | head -1` — and the
/// factoring path already treats it as the end of output rather than a failure. Generation must
/// agree: `println!` panics on `EPIPE`, which would exit 101 with a panic message where the rest of
/// the tool exits 0. The width is chosen so generation is slow enough for the read end to be closed
/// first; if the race is ever lost the write simply succeeds and the assertions still hold.
#[cfg(feature = "rand")]
#[test]
fn cli_generation_survives_a_closed_stdout() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_qs-factor"))
        .args(["--gen-prime", "1024"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take().expect("stdout was piped"));
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("panicked"),
        "generation panicked: {stderr}"
    );
    assert!(
        output.status.success(),
        "closed stdout gave status {:?}: {stderr}",
        output.status.code()
    );
}

#[cfg(feature = "rand")]
#[test]
fn cli_rejects_unusable_generation_widths() {
    for arguments in [
        ["--gen-prime", "1"].as_slice(),
        ["--gen-prime", "1025"].as_slice(),
        ["--gen-prime", "twelve"].as_slice(),
        ["--gen-prime"].as_slice(),
        // Below ten bits one half has a single candidate, so the two primes cannot be distinct.
        ["--gen-rsa", "9"].as_slice(),
        ["--gen-rsa", "1025"].as_slice(),
        ["--gen-prime", "8", "--gen-rsa", "16"].as_slice(),
    ] {
        let output = generate(arguments);
        assert!(!output.status.success(), "{arguments:?} was accepted");
        assert!(output.stdout.is_empty(), "{arguments:?} wrote to stdout");
    }
}
