use std::path::PathBuf;

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;
pub const RECURSIVE_PROBE: (&str, &str, &str) = (
    "bbox_probe::recursive_probe::records_public_recursive_in_isolated_font_options",
    "KRR_RECURSIVE_PROBE_SFNT_PATH",
    "KRR_RECURSIVE_PROBE_JSON_PATH",
);
pub const HTML_PNG_PROBE: (&str, &str, &str) = (
    "html_png_probe::records_html_raster_route_for_verified_native_svg",
    "KRR_HTML_RASTER_PROBE_SVG_PATH",
    "KRR_HTML_RASTER_PROBE_PNG_PATH",
);

pub fn run_exact_probe(
    fqn: &str,
    environment: &[(&str, &PathBuf)],
) -> TestResult<std::process::Output> {
    let output = execute_probe(fqn, environment)?;
    validate_probe_output(fqn, &output)?;
    Ok(output)
}

pub fn execute_probe(
    fqn: &str,
    environment: &[(&str, &PathBuf)],
) -> TestResult<std::process::Output> {
    let mut command = crate::process::ProcessService::create_command(std::env::current_exe()?);
    command.args([
        "--ignored",
        "--exact",
        fqn,
        "--test-threads=1",
        "--quiet",
        "--nocapture",
    ]);
    for (_, input_key, output_key) in [RECURSIVE_PROBE, HTML_PNG_PROBE] {
        command.env_remove(input_key);
        command.env_remove(output_key);
    }
    for (key, value) in environment {
        command.env(key, value);
    }
    Ok(command.output()?)
}

fn validate_probe_output(fqn: &str, output: &std::process::Output) -> TestResult<()> {
    let stdout = std::str::from_utf8(&output.stdout)?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "isolated probe {fqn} failed: {stdout}\n{stderr}"
    );
    let summaries: Vec<_> = stdout
        .lines()
        .filter(|line| line.starts_with("test result:"))
        .collect();
    assert_eq!(
        summaries.len(),
        1,
        "unexpected summaries for {fqn}: {stdout}\n{stderr}"
    );
    assert!(
        summaries[0].starts_with("test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; "),
        "isolated probe {fqn} did not run exactly one test: {stdout}\n{stderr}"
    );
    Ok(())
}

#[test]
fn exact_probe_runs_a_real_ignored_child_and_validates_one_result() -> TestResult<()> {
    let fqn = "test_support::probe_process::probe_process_success_child";
    let directory = tempfile::tempdir()?;
    let fixture = directory.path().join("probe.txt");
    std::fs::write(&fixture, b"probe child completed")?;
    let output = run_exact_probe(fqn, &[("KRR_TEST_PROBE_INPUT", &fixture)])?;
    assert!(
        std::str::from_utf8(&output.stdout)?.contains("probe child completed"),
        "probe did not read its input"
    );
    Ok(())
}

#[test]
fn execute_probe_preserves_failed_child_diagnostics() -> TestResult<()> {
    let fqn = "test_support::probe_process::probe_process_failure_child";
    let output = execute_probe(fqn, &[])?;
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("probe diagnostic"), "{stderr}");
    Ok(())
}

#[test]
#[ignore = "started as an exact child by exact_probe_runs_a_real_ignored_child_and_validates_one_result"]
fn probe_process_success_child() -> TestResult<()> {
    let fixture = std::env::var_os("KRR_TEST_PROBE_INPUT").ok_or("missing probe path")?;
    println!("{}", std::fs::read_to_string(fixture)?);
    Ok(())
}

#[test]
#[ignore = "started as an exact child by execute_probe_preserves_failed_child_diagnostics"]
fn probe_process_failure_child() {
    panic!("probe diagnostic");
}
