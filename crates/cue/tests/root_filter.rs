mod helpers;
use predicates::prelude::*;

use std::path::Path;

fn plant(store: &Path, address: &str, parent: Option<&str>, archived: bool) {
    let dir = store.join(address);
    std::fs::create_dir_all(&dir).unwrap();
    let mut frontmatter = String::from("created_at: 1\n");
    if let Some(parent) = parent {
        frontmatter.push_str(&format!("parent: {parent}\n"));
    }
    if archived {
        frontmatter.push_str("archived_at: 2\n");
    }
    std::fs::write(dir.join("context.md"), format!("---\n{frontmatter}---\n")).unwrap();
}

/// `home/top/program` <- `acme/widgets/mid` (archived) <- `acme/widgets/leaf`,
/// with `other/repo/stray` outside the subtree.
fn fixture() -> helpers::TestEnv {
    let env = helpers::TestEnv::new();
    let store = env.cue_store();
    plant(store, "home/top/program", None, false);
    plant(store, "acme/widgets/mid", Some("home/top/program"), true);
    plant(store, "acme/widgets/leaf", Some("acme/widgets/mid"), false);
    plant(store, "other/repo/stray", None, false);
    env
}

fn lines(env: &helpers::TestEnv, args: &[&str]) -> Vec<String> {
    let output = env.command().args(args).assert().success();
    String::from_utf8(output.get_output().stdout.clone())
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn context_list_root_selects_the_subtree_across_scopes_and_archived_middles() {
    let env = fixture();
    assert_eq!(
        lines(&env, &["context", "list", "--root", "home/top/program"]),
        ["acme/widgets/leaf", "home/top/program"]
    );
    assert_eq!(
        lines(
            &env,
            &[
                "context",
                "list",
                "--root",
                "home/top/program",
                "--archived"
            ]
        ),
        ["acme/widgets/leaf", "acme/widgets/mid", "home/top/program"]
    );
}

#[test]
fn root_must_name_an_existing_context() {
    let env = fixture();
    for root in ["home/top/missing", "home/top/program/task/x.md"] {
        env.command()
            .args(["context", "list", "--root", root])
            .assert()
            .failure();
    }
}

fn tree_lines(env: &helpers::TestEnv, args: &[&str]) -> String {
    let output = env
        .command()
        .args(["context", "tree"])
        .args(args)
        .assert()
        .success();
    String::from_utf8(output.get_output().stdout.clone()).unwrap()
}

#[test]
fn tree_root_bridges_hidden_middles_to_the_nearest_shown_ancestor() {
    let env = fixture();
    assert_eq!(
        tree_lines(&env, &["--root", "home/top/program"]),
        "home/top/program\n└─ acme/widgets/leaf\n"
    );
    assert_eq!(
        tree_lines(&env, &["--root", "home/top/program", "--archived"]),
        "home/top/program\n└─ acme/widgets/mid\n   └─ acme/widgets/leaf\n"
    );
}

#[test]
fn tree_root_hidden_itself_promotes_its_shown_descendants() {
    let env = fixture();
    assert_eq!(
        tree_lines(&env, &["--root", "acme/widgets/mid"]),
        "acme/widgets/leaf\n"
    );
}

fn seed_task(env: &helpers::TestEnv, context: &str, name: &str) {
    let dir = env.cue_store().join(context).join("task");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join(name),
        "---\ncreated_at: 1\nmetadata:\n  status: open\n---\n",
    )
    .unwrap();
}

#[test]
fn list_root_returns_artifacts_of_member_contexts() {
    let env = fixture();
    seed_task(&env, "home/top/program", "a.md");
    seed_task(&env, "acme/widgets/leaf", "b.md");
    seed_task(&env, "acme/widgets/mid", "c.md");
    seed_task(&env, "other/repo/stray", "d.md");

    let output = env
        .command()
        .args([
            "list",
            "--root",
            "home/top/program",
            "-t",
            "task",
            "--filter",
            "metadata.status=open",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let rows: serde_json::Value = serde_json::from_slice(&output).unwrap();
    let addresses: Vec<&str> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["address"].as_str().unwrap())
        .collect();
    assert_eq!(
        addresses,
        ["acme/widgets/leaf/task/b.md", "home/top/program/task/a.md"]
    );
}

#[test]
fn list_root_conflicts_with_context() {
    let env = fixture();
    env.command()
        .args([
            "list",
            "--root",
            "home/top/program",
            "--context",
            "home/top/program",
        ])
        .assert()
        .failure();
}

#[test]
fn cue_root_defaults_the_root_and_says_so_on_stderr() {
    let env = fixture();
    seed_task(&env, "acme/widgets/leaf", "b.md");
    seed_task(&env, "other/repo/stray", "d.md");

    env.command()
        .env("CUE_ROOT", "home/top/program")
        .args(["context", "list", "--json"])
        .assert()
        .success()
        .stderr("root: home/top/program\n");
    let output = env
        .command()
        .env("CUE_ROOT", "home/top/program")
        .args(["context", "list"])
        .assert()
        .success();
    assert_eq!(
        String::from_utf8_lossy(&output.get_output().stdout),
        "acme/widgets/leaf\nhome/top/program\n"
    );
    env.command()
        .env("CUE_ROOT", "home/top/program")
        .args(["context", "tree"])
        .assert()
        .success()
        .stdout("home/top/program\n└─ acme/widgets/leaf\n")
        .stderr("root: home/top/program\n");
    env.command()
        .env("CUE_ROOT", "home/top/program")
        .args(["list", "-t", "task"])
        .assert()
        .success()
        .stdout(predicate::str::contains("leaf/task/b.md"))
        .stdout(predicate::str::contains("stray").not())
        .stderr("root: home/top/program\n");
}

#[test]
fn no_root_widens_past_cue_root_and_conflicts_with_root() {
    let env = fixture();
    env.command()
        .env("CUE_ROOT", "home/top/program")
        .args(["context", "list", "--no-root", "--scope", "store"])
        .assert()
        .success()
        .stdout(predicate::str::contains("other/repo/stray"))
        .stderr("");
    for command in [&["context", "list"][..], &["context", "tree"], &["list"]] {
        env.command()
            .args(command)
            .args(["--root", "home/top/program", "--no-root"])
            .assert()
            .failure();
    }
}

#[test]
fn explicit_root_overrides_cue_root_silently() {
    let env = fixture();
    env.command()
        .env("CUE_ROOT", "home/top/program")
        .args(["context", "list", "--root", "other/repo/stray"])
        .assert()
        .success()
        .stdout("other/repo/stray\n")
        .stderr("");
}

#[test]
fn cue_root_must_be_an_existing_context_address() {
    let env = fixture();
    for value in ["program", "home/top/missing", "home/top/program/task/x.md"] {
        env.command()
            .env("CUE_ROOT", value)
            .args(["context", "list"])
            .assert()
            .failure()
            .stderr(predicate::str::contains("CUE_ROOT"));
    }
}

#[test]
fn cue_root_leaves_other_reads_alone() {
    let env = fixture();
    seed_task(&env, "other/repo/stray", "d.md");
    env.command()
        .env("CUE_ROOT", "home/top/program")
        .args(["list", "--context", "other/repo/stray"])
        .assert()
        .success()
        .stdout(predicate::str::contains("stray/task/d.md"));
}

#[test]
fn explicit_scope_narrows_an_active_root() {
    let env = fixture();
    env.command()
        .env("CUE_ROOT", "home/top/program")
        .args(["context", "list", "--scope", "acme/widgets"])
        .assert()
        .success()
        .stdout("acme/widgets/leaf\n");
}

#[test]
fn create_takes_its_parent_from_cue_root() {
    let env = fixture();
    env.setup_repo_with_origin();
    env.command()
        .env("CUE_ROOT", "home/top/program")
        .args(["context", "create", "fresh"])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "parent home/top/program from CUE_ROOT",
        ));
    let record =
        std::fs::read_to_string(env.cue_store().join("acme/widgets/fresh/context.md")).unwrap();
    assert!(record.contains("parent: home/top/program\n"), "{record}");

    env.command()
        .env("CUE_ROOT", "home/top/program")
        .args([
            "context",
            "create",
            "explicit",
            "--parent",
            "other/repo/stray",
        ])
        .assert()
        .success()
        .stderr("");
    let record =
        std::fs::read_to_string(env.cue_store().join("acme/widgets/explicit/context.md")).unwrap();
    assert!(record.contains("parent: other/repo/stray\n"), "{record}");

    env.command()
        .args(["context", "create", "bare"])
        .assert()
        .success();
    let record =
        std::fs::read_to_string(env.cue_store().join("acme/widgets/bare/context.md")).unwrap();
    assert!(!record.contains("parent:"), "{record}");
}

#[test]
fn create_no_root_ignores_cue_root() {
    let env = fixture();
    env.setup_repo_with_origin();
    env.command()
        .env("CUE_ROOT", "home/top/program")
        .args(["context", "create", "loose", "--no-root"])
        .assert()
        .success()
        .stderr("");
    let record =
        std::fs::read_to_string(env.cue_store().join("acme/widgets/loose/context.md")).unwrap();
    assert!(!record.contains("parent:"), "{record}");
}

#[test]
fn create_fails_on_unknown_cue_root() {
    let env = fixture();
    env.setup_repo_with_origin();
    env.command()
        .env("CUE_ROOT", "nobody/nowhere/missing")
        .args(["context", "create", "orphan"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("CUE_ROOT"));
    assert!(!env.cue_store().join("acme/widgets/orphan").exists());
}
