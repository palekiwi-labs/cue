mod helpers;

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
