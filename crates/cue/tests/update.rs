mod helpers;

use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const FOO: &str = "palekiwi-labs/cue/mutation-api/task/foo.md";
const IMPL: &str = "palekiwi-labs/cue/mutation-api/plan/impl.md";
const IDEA: &str = "palekiwi-labs/cue/mutation-api/note/idea.md";
const CTX: &str = "palekiwi-labs/cue/mutation-api";
const CHILD: &str = "palekiwi-labs/cue/design-frontmatter-edit-api";
const HOOKS: &str = "palekiwi/palekiwi/cue-hooks";
const INBOX: &str = "palekiwi/palekiwi/inbox-coordinator";

const FOO_TEXT: &str = "---\nrefs:\n\
- palekiwi/palekiwi/inbox-coordinator\n- palekiwi/palekiwi/cue-hooks\n\
metadata:\n  status: open\n  priority: normal\ncreated_at: 1\n---\n# Foo\n\n---\nbody: kept\n";

fn write(env: &helpers::TestEnv, address: &str, text: &str) {
    let path = env.cue_store().join(address);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn read_raw(env: &helpers::TestEnv, address: &str) -> String {
    std::fs::read_to_string(env.cue_store().join(address)).unwrap()
}

fn read(env: &helpers::TestEnv, address: &str) -> String {
    read_raw(env, address)
        .split_inclusive('\n')
        .filter(|line| !line.starts_with("updated_at: "))
        .collect()
}

fn fixture() -> helpers::TestEnv {
    let env = helpers::TestEnv::new();
    write(
        &env,
        &format!("{CTX}/context.md"),
        "---\nmetadata:\n  description: Old\n\
parent: palekiwi/palekiwi/session-events\ncreated_at: 1\n---\nbriefing\n",
    );
    write(
        &env,
        &format!("{CHILD}/context.md"),
        "---\nparent: palekiwi-labs/cue/mutation-api\ncreated_at: 1\n---\n",
    );
    for context in [HOOKS, INBOX, "palekiwi/palekiwi/session-events"] {
        write(
            &env,
            &format!("{context}/context.md"),
            "---\ncreated_at: 1\n---\n",
        );
    }
    write(&env, FOO, FOO_TEXT);
    write(&env, IMPL, "---\ncreated_at: 1\n---\n# Impl\n");
    write(
        &env,
        IDEA,
        "---\nmetadata:\n  status: open\nrefs:\n- palekiwi/palekiwi/cue-hooks\n---\n# Idea\n",
    );
    write(
        &env,
        "palekiwi-labs/cue/mutation-api/trace/handoff.md",
        "---\nmetadata:\n  repo_id: x\n---\n",
    );
    env
}

fn update(env: &helpers::TestEnv, args: &[&str]) -> assert_cmd::assert::Assert {
    env.command().arg("update").args(args).assert()
}

fn stdout(env: &helpers::TestEnv, args: &[&str]) -> String {
    let output = update(env, args).success();
    String::from_utf8(output.get_output().stdout.clone()).unwrap()
}

fn snapshot(env: &helpers::TestEnv) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, files);
            } else {
                files.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(env.cue_store(), &mut files);
    files.retain(|path, _| !path.starts_with(env.cue_store().join(".state")));
    files
}

fn fails(env: &helpers::TestEnv, args: &[&str], message: &str) {
    let before = snapshot(env);
    let output = update(env, args).failure();
    let stderr = String::from_utf8(output.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains(message),
        "expected '{message}' in stderr:\n{stderr}"
    );
    assert_eq!(snapshot(env), before);
}

#[test]
fn set_replaces_a_metadata_value_in_place() {
    let env = fixture();
    let out = stdout(&env, &[FOO, "--set", "status=complete"]);
    assert_eq!(out, format!("{FOO} metadata.status: open -> complete\n"));
    assert_eq!(
        read(&env, FOO),
        FOO_TEXT.replace("status: open", "status: complete")
    );
}

#[test]
fn every_update_stamps_updated_at() {
    let env = fixture();
    stdout(&env, &[FOO, "--set", "status=complete"]);
    let text = read_raw(&env, FOO);
    let stamp = text
        .lines()
        .find_map(|line| line.strip_prefix("updated_at: "))
        .expect("updated_at stamped");
    assert!(stamp.parse::<u64>().unwrap() > 1);
}

#[test]
fn set_adds_keys_and_unset_removes_them_in_one_write() {
    let env = fixture();
    let out = stdout(
        &env,
        &[
            FOO,
            "--set",
            "icon=1",
            "--set",
            "merge=squash",
            "--unset",
            "priority",
        ],
    );
    assert_eq!(
        out,
        format!(
            "{FOO} metadata.icon: (none) -> 1\n{FOO} metadata.merge: (none) -> squash\n\
             {FOO} metadata.priority: normal -> (none)\n"
        )
    );
    let text = read(&env, FOO);
    assert!(
        text.contains("metadata:\n  status: open\n  icon: '1'\n  merge: squash\ncreated_at: 1\n"),
        "{text}"
    );
    assert!(text.ends_with("---\n# Foo\n\n---\nbody: kept\n"));
}

#[test]
fn set_and_unset_of_one_key_is_refused() {
    fails(
        &fixture(),
        &[FOO, "--set", "status=x", "--unset", "status"],
        "--set and --unset both name status",
    );
}

#[test]
fn metadata_keys_must_be_plain_words() {
    let env = fixture();
    for bad in [
        "Status",
        "two words",
        "a#b",
        "-x",
        "true",
        "null",
        "1",
        "_a",
        "a.b",
    ] {
        fails(
            &env,
            &[CTX, &format!("--set={bad}=x")],
            "invalid metadata key",
        );
        fails(
            &env,
            &[CTX, &format!("--unset={bad}")],
            "invalid metadata key",
        );
    }
}

#[test]
fn top_level_keys_cannot_be_set_as_metadata() {
    let env = fixture();
    for key in ["parent", "refs", "metadata", "created_at", "updated_at"] {
        fails(
            &env,
            &[FOO, "--set", &format!("{key}=x")],
            &format!("'{key}' is a top-level key, not a metadata key"),
        );
    }
}

#[test]
fn files_with_unknown_top_level_keys_are_refused() {
    let env = fixture();
    let old = "palekiwi-labs/cue/mutation-api/task/old.md";
    write(&env, old, "---\nstatus: open\n---\n");
    fails(
        &env,
        &[old, "--set", "status=closed"],
        "top-level key 'status' is not allowed; move it under metadata",
    );
}

#[test]
fn a_plan_is_attached_to_a_task() {
    let env = fixture();
    let out = stdout(&env, &[IMPL, "--parent", FOO]);
    assert_eq!(out, format!("{IMPL} parent: (none) -> {FOO}\n"));
    assert_eq!(
        read(&env, IMPL),
        format!("---\ncreated_at: 1\nparent: {FOO}\n---\n# Impl\n")
    );
}

#[test]
fn refs_are_added_and_removed_keeping_the_rest() {
    let env = fixture();
    stdout(&env, &[FOO, "--add-ref", IDEA, "--remove-ref", INBOX]);
    assert!(read(&env, FOO).contains(&format!("refs:\n- {HOOKS}\n- {IDEA}\nmetadata:\n")));
}

#[test]
fn refs_are_replaced_with_exactly_the_given_entries() {
    let env = fixture();
    stdout(&env, &[FOO, "--set-refs", IDEA, "--set-refs", HOOKS]);
    assert!(read(&env, FOO).contains(&format!("refs:\n- {IDEA}\n- {HOOKS}\nmetadata:\n")));
}

#[test]
fn a_note_is_closed_and_its_refs_dropped() {
    let env = fixture();
    let out = stdout(&env, &[IDEA, "--set", "status=closed", "--clear-refs"]);
    assert_eq!(
        out,
        format!("{IDEA} refs: [{HOOKS}] -> (none)\n{IDEA} metadata.status: open -> closed\n")
    );
    assert_eq!(
        read(&env, IDEA),
        "---\nmetadata:\n  status: closed\n---\n# Idea\n"
    );
}

#[test]
fn dry_run_reports_without_writing() {
    let env = fixture();
    let out = stdout(&env, &[FOO, "--set", "status=closed", "--dry-run"]);
    assert_eq!(out, format!("{FOO} metadata.status: open -> closed\n"));
    assert_eq!(read_raw(&env, FOO), FOO_TEXT);
}

#[test]
fn a_context_is_reparented() {
    let env = fixture();
    stdout(&env, &[CHILD, "--no-parent"]);
    let out = stdout(&env, &[CHILD, "--parent", CTX]);
    assert_eq!(out, format!("{CHILD} parent: (none) -> {CTX}\n"));
    assert!(read(&env, &format!("{CHILD}/context.md")).contains(&format!("parent: {CTX}\n")));
}

#[test]
fn a_context_is_made_a_root() {
    let env = fixture();
    let out = stdout(&env, &[CTX, "--no-parent"]);
    assert_eq!(
        out,
        format!("{CTX} parent: palekiwi/palekiwi/session-events -> (none)\n")
    );
    assert!(!read(&env, &format!("{CTX}/context.md")).contains("parent"));
}

#[test]
fn json_output_carries_the_mutation() {
    let env = fixture();
    let out = stdout(&env, &[FOO, "--set", "status=complete", "--json"]);
    let json: Value = serde_json::from_str(&out).unwrap();
    assert!(
        json["mutation_id"]
            .as_str()
            .is_some_and(|id| !id.is_empty())
    );
    assert_eq!(json["address"], FOO);
    assert_eq!(
        json["changes"],
        serde_json::json!([{ "field": "metadata.status", "old": "open", "new": "complete" }])
    );
}

#[test]
fn an_update_that_changes_nothing_writes_nothing() {
    let env = fixture();
    let out = stdout(
        &env,
        &[
            FOO,
            "--set",
            "status=open",
            "--unset",
            "gone",
            "--add-ref",
            HOOKS,
        ],
    );
    assert_eq!(out, "");
    assert_eq!(read_raw(&env, FOO), FOO_TEXT);
    let json: Value =
        serde_json::from_str(&stdout(&env, &[FOO, "--set", "status=open", "--json"])).unwrap();
    assert_eq!(json["changes"], serde_json::json!([]));
}

#[test]
fn removed_field_flags_are_gone() {
    let env = fixture();
    for flag in [
        "--title",
        "--status",
        "--priority",
        "--description",
        "--kind",
    ] {
        fails(
            &env,
            &[FOO, flag, "x"],
            &format!("unexpected argument '{flag}'"),
        );
    }
    fails(
        &env,
        &[FOO, "--clear-kind"],
        "unexpected argument '--clear-kind'",
    );
}

#[test]
fn a_missing_parent_is_rejected() {
    let missing = "palekiwi-labs/cue/mutation-api/task/missing.md";
    fails(
        &fixture(),
        &[FOO, "--parent", missing],
        &format!("parent not found: {missing}"),
    );
}

#[test]
fn a_plan_cannot_be_parented_to_a_note() {
    fails(
        &fixture(),
        &[IMPL, "--parent", IDEA],
        "a plan's parent must be a task or a context",
    );
}

#[test]
fn context_parent_cycles_are_rejected() {
    fails(
        &fixture(),
        &[CTX, "--parent", CHILD],
        &format!("cycle: {CHILD} is below {CTX}"),
    );
}

#[test]
fn a_context_cannot_be_parented_to_an_artifact() {
    fails(
        &fixture(),
        &[CTX, "--parent", FOO],
        "a context's parent must be a context",
    );
}

#[test]
fn partial_addresses_are_rejected() {
    fails(
        &fixture(),
        &["task/foo.md", "--set", "status=complete"],
        "expected a canonical address\n  (<org>/<repo>/<context> or <org>/<repo>/<context>/<type>/<name>)",
    );
}

#[test]
fn additive_and_replacing_refs_flags_do_not_mix() {
    fails(
        &fixture(),
        &[FOO, "--add-ref", HOOKS, "--set-refs", IDEA],
        "--add-ref cannot be used with --set-refs",
    );
    fails(
        &fixture(),
        &[FOO, "--set-refs", IDEA, "--clear-refs"],
        "--set-refs cannot be used with --clear-refs",
    );
}

#[test]
fn added_refs_must_exist() {
    let missing = "palekiwi-labs/cue/mutation-api/note/missing.md";
    fails(
        &fixture(),
        &[FOO, "--add-ref", missing],
        &format!("ref not found: {missing}"),
    );
}

#[test]
fn stamped_fields_have_no_flags() {
    let env = fixture();
    fails(
        &env,
        &[FOO, "--created-at", "0"],
        "unexpected argument '--created-at'",
    );
    fails(
        &env,
        &[FOO, "--updated-at", "0"],
        "unexpected argument '--updated-at'",
    );
}

#[test]
fn parent_cannot_be_set_and_cleared_together() {
    fails(
        &fixture(),
        &[FOO, "--parent", CTX, "--no-parent"],
        "cannot be used with",
    );
}

const SPEC: &str = "palekiwi-labs/cue/mutation-api/spec/index.md";

#[test]
fn spec_frontmatter_is_updated_keeping_created_at_and_body() {
    let env = fixture();
    write(
        &env,
        SPEC,
        "---\ncreated_at: 1\nmetadata:\n  title: Old\n  scope: x\n---\n# Spec\n\nbody\n",
    );
    update(
        &env,
        &[
            SPEC,
            "--set",
            "title=New",
            "--unset",
            "scope",
            "--parent",
            CTX,
            "--add-ref",
            HOOKS,
        ],
    )
    .success();
    let text = read(&env, SPEC);
    assert!(text.contains("created_at: 1\n"), "{text}");
    assert!(text.contains("title: New\n"), "{text}");
    assert!(!text.contains("scope:"), "{text}");
    assert!(text.contains(&format!("parent: {CTX}\n")), "{text}");
    assert!(text.contains(&format!("refs:\n- {HOOKS}\n")), "{text}");
    assert!(text.ends_with("---\n# Spec\n\nbody\n"), "{text}");
    // `read` strips updated_at lines, so check the raw file.
    assert!(read_raw(&env, SPEC).contains("updated_at: "));
}

#[test]
fn trace_artifacts_cannot_be_updated() {
    fails(
        &fixture(),
        &[
            "palekiwi-labs/cue/mutation-api/trace/handoff.md",
            "--set",
            "status=complete",
        ],
        "trace artifacts cannot be updated",
    );
}

/// Entries that, with their key line, fill 62 of the 63 frontmatter lines an
/// update may write: adding one entry plus the updated_at stamp then
/// overflows the cap.
const ENTRIES_AT_CAP: usize = 61;

#[test]
fn refs_that_push_frontmatter_past_the_read_cap_are_refused() {
    let env = fixture();
    let long = "palekiwi-labs/cue/mutation-api/note/long.md";
    let refs: String = (0..ENTRIES_AT_CAP)
        .map(|i| format!("- palekiwi/palekiwi/gone-{i}\n"))
        .collect();
    write(&env, long, &format!("---\nrefs:\n{refs}---\n# Long\n"));
    fails(
        &env,
        &[long, "--add-ref", HOOKS],
        "frontmatter would exceed 63 lines; artifact would be hidden from listings",
    );
}

#[test]
fn metadata_that_pushes_frontmatter_past_the_read_cap_is_refused() {
    let env = fixture();
    let long = "palekiwi-labs/cue/mutation-api/note/long.md";
    let keys: String = (0..ENTRIES_AT_CAP)
        .map(|i| format!("  key{i}: x\n"))
        .collect();
    write(&env, long, &format!("---\nmetadata:\n{keys}---\n# Long\n"));
    fails(
        &env,
        &[long, "--set", "extra=x", "--dry-run"],
        "frontmatter would exceed 63 lines; artifact would be hidden from listings",
    );
    fails(
        &env,
        &[long, "--set", "extra=x"],
        "frontmatter would exceed 63 lines; artifact would be hidden from listings",
    );
}

#[test]
fn a_context_is_given_a_kind_that_context_list_then_finds() {
    let env = fixture();
    let path = format!("{CTX}/context.md");
    let out = stdout(&env, &[CTX, "--set", "kind=project"]);
    assert_eq!(out, format!("{CTX} metadata.kind: (none) -> project\n"));
    assert!(read(&env, &path).starts_with("---\nmetadata:\n  description: Old\n  kind: project\n"));

    let output = env
        .command()
        .args([
            "context",
            "list",
            "--scope",
            "store",
            "--filter",
            "metadata.kind=project",
        ])
        .assert()
        .success();
    let listed = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert!(listed.contains(CTX), "{listed}");
    assert!(!listed.contains(HOOKS), "{listed}");

    let out = stdout(&env, &[CTX, "--unset", "kind"]);
    assert_eq!(out, format!("{CTX} metadata.kind: project -> (none)\n"));
    assert!(!read(&env, &path).contains("kind"));
}
