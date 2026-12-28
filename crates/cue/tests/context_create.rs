mod helpers;

use predicates::prelude::*;
use serde_yaml::Value;

#[test]
fn context_create_writes_a_context_record_to_the_central_store() -> anyhow::Result<()> {
    let env = helpers::TestEnv::new();
    env.setup_repo_with_origin();
    assert!(!env.cue_store().join("acme/widgets").exists());

    env.command()
        .args(["context", "create", "data-model-spike"])
        .assert()
        .success()
        .stdout("Created acme/widgets/data-model-spike\n");

    let path = env
        .cue_store()
        .join("acme/widgets/data-model-spike/context.md");
    let content = std::fs::read_to_string(path)?;
    let frontmatter = content
        .strip_prefix("---\n")
        .and_then(|content| content.split_once("---\n"))
        .map(|(frontmatter, _)| frontmatter)
        .expect("context.md should contain YAML frontmatter");
    let metadata: Value = serde_yaml::from_str(frontmatter)?;

    assert!(metadata["created_at"].as_u64().is_some());
    assert_eq!(metadata.as_mapping().map(|fields| fields.len()), Some(1));
    assert!(!env.root().join(".cue").exists());

    Ok(())
}

#[test]
fn context_create_honors_global_store_flag() -> anyhow::Result<()> {
    let env = helpers::TestEnv::new();
    env.setup_repo_with_origin();
    let flag_store = env.root().join("flag-home");

    env.command()
        .args(["--store"])
        .arg(&flag_store)
        .args(["context", "create", "spike"])
        .assert()
        .success();

    assert!(flag_store.join("acme/widgets/spike/context.md").is_file());
    assert!(
        !env.cue_store().join("acme").exists(),
        "--store must override $CUE_STORE for context creation"
    );

    Ok(())
}

#[test]
fn context_create_sets_metadata_kind() -> anyhow::Result<()> {
    let env = helpers::TestEnv::new();
    env.setup_repo_with_origin();

    env.command()
        .args(["context", "create", "launch", "--set", "kind=project"])
        .assert()
        .success();

    let content = std::fs::read_to_string(env.cue_store().join("acme/widgets/launch/context.md"))?;
    assert!(content.contains("metadata:\n  kind: project\n"));

    Ok(())
}

#[test]
fn context_create_rejects_malformed_metadata_and_removed_flags() {
    let env = helpers::TestEnv::new();
    env.setup_repo_with_origin();

    for flag in [
        ["--set", "novalue"],
        ["--set", "=empty"],
        ["--kind", "project"],
        ["--title", "Spike"],
        ["--mode", "build"],
    ] {
        env.command()
            .args(["context", "create", "spike"])
            .args(flag)
            .assert()
            .failure();
    }
    assert!(!env.cue_store().join("acme/widgets/spike").exists());
}

#[test]
fn context_create_accepts_presentation_metadata() -> anyhow::Result<()> {
    let env = helpers::TestEnv::new();
    env.setup_repo_with_origin();

    env.command()
        .args([
            "context",
            "create",
            "delivery",
            "--set",
            "title=Release delivery",
            "--set",
            "description=Coordinate the release",
        ])
        .assert()
        .success();

    let content =
        std::fs::read_to_string(env.cue_store().join("acme/widgets/delivery/context.md"))?;
    assert!(content.contains("metadata:\n"));
    assert!(content.contains("\n  title: Release delivery\n"));
    assert!(content.contains("\n  description: Coordinate the release\n"));

    Ok(())
}

#[test]
fn context_create_accepts_relationship_metadata() -> anyhow::Result<()> {
    let env = helpers::TestEnv::new();
    env.setup_repo_with_origin();
    for slug in ["parent", "reference"] {
        env.command()
            .args(["context", "create", slug])
            .assert()
            .success();
    }
    // A reference may cross into another repository scope, which has no
    // `cue context create` path from this checkout.
    let foreign = env.cue_store().join("other/project/context");
    std::fs::create_dir_all(&foreign)?;
    std::fs::write(foreign.join("context.md"), "---\ncreated_at: 1\n---\n")?;

    env.command()
        .args([
            "context",
            "create",
            "child",
            "--parent",
            "acme/widgets/parent",
            "--ref",
            "acme/widgets/reference/spec/index",
            "--ref",
            "other/project/context",
        ])
        .assert()
        .success();

    let content = std::fs::read_to_string(env.cue_store().join("acme/widgets/child/context.md"))?;
    let frontmatter = content
        .strip_prefix("---\n")
        .and_then(|content| content.split_once("---\n"))
        .map(|(frontmatter, _)| frontmatter)
        .expect("context.md should contain YAML frontmatter");
    let metadata: Value = serde_yaml::from_str(frontmatter)?;

    assert_eq!(metadata["parent"], "acme/widgets/parent");
    assert_eq!(
        metadata["refs"],
        Value::Sequence(vec![
            Value::String("acme/widgets/reference/spec/index".into()),
            Value::String("other/project/context".into()),
        ])
    );

    Ok(())
}

#[test]
fn context_create_rejects_non_canonical_relationship_metadata() {
    let env = helpers::TestEnv::new();
    env.setup_repo_with_origin();
    env.command()
        .args(["context", "create", "parent"])
        .assert()
        .success();

    for invalid in [
        "/home/operator/cue/acme/widgets/parent",
        "~/cue/acme/widgets/parent",
        "parent",
        "acme/widgets/unknown",
    ] {
        env.command()
            .args(["context", "create", "child", "--parent", invalid])
            .assert()
            .failure()
            .stderr(predicate::str::contains("<org>/<repo>/<context>"));
        env.command()
            .args([
                "context",
                "create",
                "child",
                "--parent",
                "acme/widgets/parent",
                "--ref",
                invalid,
            ])
            .assert()
            .failure()
            .stderr(predicate::str::contains("<org>/<repo>/<context>"));
    }

    assert!(!env.cue_store().join("acme/widgets/child").exists());
}
