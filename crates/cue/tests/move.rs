mod helpers;

use serde_json::Value;

const CTX: &str = "palekiwi-labs/cue/mutation-api";
const FOO: &str = "palekiwi-labs/cue/mutation-api/task/foo.md";
const IMPL: &str = "palekiwi-labs/cue/mutation-api/plan/impl.md";
const CHILD: &str = "palekiwi/palekiwi/child";

fn write(env: &helpers::TestEnv, address: &str, text: &str) {
    let path = env.cue_store().join(address);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn read(env: &helpers::TestEnv, address: &str) -> String {
    std::fs::read_to_string(env.cue_store().join(address)).unwrap()
}

fn fixture() -> helpers::TestEnv {
    let env = helpers::TestEnv::new();
    write(
        &env,
        &format!("{CTX}/context.md"),
        "---\ncreated_at: 1\n---\n",
    );
    write(
        &env,
        &format!("{CHILD}/context.md"),
        &format!("---\nparent: {CTX}\n---\n"),
    );
    write(&env, FOO, "---\nmetadata:\n  status: open\n---\n");
    write(&env, IMPL, &format!("---\nparent: {FOO}\n---\n"));
    env
}

fn cue_move(env: &helpers::TestEnv, args: &[&str]) -> assert_cmd::assert::Assert {
    env.command().arg("move").args(args).assert()
}

#[test]
fn an_artifact_moves_and_its_children_follow() {
    let env = fixture();
    let new = "palekiwi-labs/cue/mutation-api/task/bar.md";
    let output = cue_move(&env, &[FOO, new]).success();
    let stdout = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert_eq!(stdout, format!("{FOO} moved to {new}\n  rewrote {IMPL}\n"));
    assert!(!env.cue_store().join(FOO).exists());
    assert_eq!(read(&env, IMPL), format!("---\nparent: {new}\n---\n"));
}

#[test]
fn a_context_moves_with_json_output() {
    let env = fixture();
    let new = "palekiwi/palekiwi/moved";
    let output = cue_move(&env, &[CTX, new, "--json"]).success();
    let json: Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
    assert_eq!(json["kind"], "context");
    assert_eq!(json["old"], CTX);
    assert_eq!(json["new"], new);
    assert!(json["mutation_id"].is_string());
    assert_eq!(
        read(&env, "palekiwi/palekiwi/moved/plan/impl.md"),
        "---\nparent: palekiwi/palekiwi/moved/task/foo.md\n---\n"
    );
    assert_eq!(
        read(&env, &format!("{CHILD}/context.md")),
        format!("---\nparent: {new}\n---\n")
    );
}

#[test]
fn a_dry_run_changes_nothing() {
    let env = fixture();
    let output = cue_move(&env, &[CTX, "palekiwi/palekiwi/moved", "--dry-run"]).success();
    let stdout = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert!(stdout.contains("would move to"), "{stdout}");
    assert!(env.cue_store().join(FOO).exists());
    assert_eq!(
        read(&env, &format!("{CHILD}/context.md")),
        format!("---\nparent: {CTX}\n---\n")
    );
}

#[test]
fn a_refused_move_fails() {
    let env = fixture();
    let output = cue_move(&env, &[FOO, CHILD]).failure();
    let stderr = String::from_utf8(output.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("between a context and an artifact"),
        "{stderr}"
    );
}
