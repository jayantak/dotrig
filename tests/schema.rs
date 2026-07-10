use assert_cmd::Command;

#[test]
fn schema_manifest_emits_json_schema() {
    let out = Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "schema", "manifest"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("schema is valid JSON");
    let props = &v["properties"];
    assert!(
        props.get("codex_skills").is_some(),
        "schema names codex_skills"
    );
    assert!(
        props.get("path_entries").is_some(),
        "schema names path_entries"
    );

    let defs = v.get("definitions").or_else(|| v.get("$defs")).unwrap();
    let path_source = defs["PathEntry"]["properties"]["source"]["description"]
        .as_str()
        .expect("PathEntry.source has a description");
    assert!(
        path_source.contains("absolute") && path_source.contains("$HOME"),
        "PathEntry.source self-documents external sources, got: {path_source}"
    );
}
