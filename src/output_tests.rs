use super::RenderOutputFactory;
use super::RuntimeDescriptor;
use crate::legacy::DiagramResult;
use katana_render_contract::{
    DiagramKind, RenderConfig, RenderContext, RenderInput, RenderOutput, RenderPolicy,
};

use crate::baseline_test_support::{PACKAGE_VERSION, RUNTIME_BUNDLES_CHECKSUM, mode_guard};

fn mermaid_runtime() -> RuntimeDescriptor {
    RuntimeDescriptor {
        name: "Mermaid.js",
        version: "12.3.0-krr.pr6823.1",
        checksum: "2c1ab92dfbd9149c5eec9c1f9c18999063b1721ad7868163ea3f4fe4e9231eaf",
        profile_id: "katana-mermaid",
    }
}

fn plantuml_runtime() -> RuntimeDescriptor {
    RuntimeDescriptor {
        name: "PlantUML",
        version: "1.2026.10",
        checksum: "fb9e2711a860400317106bcbeb37f57595e7d1803af3b9d7892241fa3d2bddb8",
        profile_id: "katana-plantuml-jvm",
    }
}

fn output(
    input: &RenderInput,
    result: DiagramResult,
    runtime: RuntimeDescriptor,
) -> Result<katana_render_contract::RenderOutput, katana_render_contract::RenderError> {
    RenderOutputFactory::from_diagram_result(
        input,
        result,
        runtime,
        PACKAGE_VERSION,
        RUNTIME_BUNDLES_CHECKSUM,
    )
}

fn raw_string(
    input: &RenderInput,
    source: String,
    error: String,
    runtime: RuntimeDescriptor,
) -> katana_render_contract::RenderOutput {
    RenderOutputFactory::from_raw_string(
        input,
        source,
        error,
        runtime,
        PACKAGE_VERSION,
        RUNTIME_BUNDLES_CHECKSUM,
    )
}

#[test]
fn output_factory_maps_svg_dimensions_to_public_output() {
    let input = input();
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"></svg>"#;
    let output = output(
        &input,
        DiagramResult::Ok(svg.to_string()),
        mermaid_runtime(),
    );

    assert!(matches!(output, Ok(it) if it.width == 20.0 && it.view_box.is_empty()));
}

#[test]
fn output_factory_maps_runtime_checksum_to_public_output() {
    let input = input();
    let runtime = mermaid_runtime();
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"></svg>"#;
    let output = output(&input, DiagramResult::Ok(svg.to_string()), runtime);

    assert!(matches!(
        output,
        Ok(it) if it.runtime.version == runtime.version
            && it.runtime.checksum.as_deref() == Some(runtime.checksum)
    ));
}

#[test]
fn output_factory_maps_error_and_unexpected_outputs() {
    let input = input();
    let runtime = mermaid_runtime();
    let runtime_error = output(
        &input,
        DiagramResult::Err {
            source: input.source.clone(),
            error: "boom".to_string(),
        },
        runtime,
    );
    let unexpected = output(&input, DiagramResult::OkPng(vec![1, 2, 3]), runtime);

    assert!(runtime_error.is_err());
    assert!(unexpected.is_err());
}

#[test]
fn output_factory_maps_raw_code_fallback_to_diagnostics() {
    let input = input();
    let output = output(
        &input,
        DiagramResult::RawCode {
            source: "@startuml\n@enduml".to_string(),
            warning: "warning[plantuml-runtime-unavailable]: install JDK".to_string(),
        },
        plantuml_runtime(),
    );

    assert!(matches!(
        output,
        Ok(it) if it.svg.starts_with("```plantuml")
            && it.diagnostics.warnings[0].contains("plantuml-runtime-unavailable")
    ));
}

#[test]
fn raw_outputs_preserve_format_diagnostics_and_fingerprint() -> Result<(), String> {
    let input = input();
    let runtime = plantuml_runtime();
    let raw_string = raw_string(&input, "source\n".to_string(), "error".to_string(), runtime);
    let raw_code = output(
        &input,
        DiagramResult::RawCode {
            source: "source\n".to_string(),
            warning: "warning".to_string(),
        },
        runtime,
    )
    .map_err(|error| error.to_string())?;

    assert_eq!(raw_string.svg, "source\n");
    assert_eq!(raw_code.svg, "```plantuml\nsource\n```");
    assert_eq!(raw_string.diagnostics.errors, ["error"]);
    assert!(raw_string.diagnostics.warnings.is_empty());
    assert_eq!(raw_code.diagnostics.warnings, ["warning"]);
    assert!(raw_code.diagnostics.errors.is_empty());
    assert_raw_metadata_matches(&raw_string, &raw_code);
    Ok(())
}

fn assert_raw_metadata_matches(raw_string: &RenderOutput, raw_code: &RenderOutput) {
    assert_ne!(raw_string.cache_fingerprint, raw_code.cache_fingerprint);
    assert_eq!((raw_string.width, raw_string.height), (0.0, 0.0));
    assert_eq!((raw_code.width, raw_code.height), (0.0, 0.0));
    assert!(raw_string.view_box.is_empty() && raw_code.view_box.is_empty());
    assert_eq!(raw_string.runtime.checksum, raw_code.runtime.checksum);
    assert_eq!(raw_string.profile.id, raw_code.profile.id);
}

#[test]
fn plantuml_warning_fingerprint_distinguishes_recovery_and_warning_changes() -> Result<(), String> {
    let _guard = mode_guard();
    let mut input = input();
    input.kind = DiagramKind::PlantUml;
    let runtime = plantuml_runtime();
    let first = plantuml_fallback(&input, "runtime unavailable")?;
    let repeated = plantuml_fallback(&input, "runtime unavailable")?;
    let changed = plantuml_fallback(&input, "JVM unavailable")?;
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"></svg>"#;
    let recovered = output(&input, DiagramResult::Ok(svg.to_string()), runtime)
        .map_err(|error| error.to_string())?;

    assert_eq!(first.cache_fingerprint, repeated.cache_fingerprint);
    assert_ne!(first.cache_fingerprint, changed.cache_fingerprint);
    assert_ne!(first.cache_fingerprint, recovered.cache_fingerprint);
    assert!(recovered.diagnostics.warnings.is_empty());
    Ok(())
}

fn plantuml_fallback(input: &RenderInput, warning: &str) -> Result<RenderOutput, String> {
    output(
        input,
        DiagramResult::RawCode {
            source: input.source.clone(),
            warning: warning.to_string(),
        },
        plantuml_runtime(),
    )
    .map_err(|error| error.to_string())
}

#[test]
fn output_factory_maps_not_installed_and_invalid_svg() {
    let input = input();
    let runtime = mermaid_runtime();
    let not_installed = output(
        &input,
        DiagramResult::NotInstalled {
            kind: "Mermaid".to_string(),
            download_url: "https://example.com/mermaid.js".to_string(),
            install_path: "missing.js".into(),
        },
        runtime,
    );
    let invalid_svg = output(&input, DiagramResult::Ok("<svg>".to_string()), runtime);

    assert!(not_installed.is_err());
    assert!(invalid_svg.is_err());
}

fn input() -> RenderInput {
    RenderInput {
        kind: DiagramKind::Mermaid,
        source: "graph TD; A-->B".to_string(),
        config: RenderConfig::default(),
        policy: RenderPolicy::default(),
        context: RenderContext::default(),
    }
}
