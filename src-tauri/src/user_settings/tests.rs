use super::*;
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

struct Fx {
    _temp: tempfile::TempDir,
    root: PathBuf,
    dir: PathBuf,
    store: Store,
}
fn fx() -> Fx {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let dir = root.join("app");
    Fx {
        store: Store::new(dir.clone()),
        _temp: temp,
        root,
        dir,
    }
}
fn put(f: &Fx, text: &str) {
    fs::create_dir_all(&f.dir).unwrap();
    fs::set_permissions(&f.dir, fs::Permissions::from_mode(0o700)).unwrap();
    let file = f.dir.join(FILE);
    let _ = fs::remove_file(&file);
    fs::write(&file, text).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
}
fn codes(s: &Snapshot) -> Vec<(&'static str, &'static str)> {
    s.warnings.iter().map(|w| (w.section, w.code)).collect()
}
fn on_disk(f: &Fx) -> Value {
    serde_json::from_slice(&fs::read(f.dir.join(FILE)).unwrap()).unwrap()
}

#[test]
fn missing_file_gives_defaults_without_creating_anything() {
    let f = fx();
    let s = f.store.snapshot();
    assert_eq!(s.revision, "missing");
    assert!(s.warnings.is_empty() && !s.read_only && s.writing_locale.is_none());
    assert!(!f.dir.exists());
}

#[test]
fn bad_files_fall_back_with_a_message_and_stay_untouched() {
    let cases = [
        "{not json",
        r#"{"schema_version":2,"writing":{"locale":"en-US"},"writing":{"locale":"ja-JP"}}"#,
        r#"{"schema_version":2,"surprise":{}}"#,
        r#"{"writing":{"locale":"en-US"}}"#,
        r#"{"schema_version":"1"}"#,
        r#"[]"#,
    ];
    for text in cases {
        let f = fx();
        put(&f, text);
        let s = f.store.snapshot();
        assert_eq!(codes(&s), [("file", "file_invalid")], "{text}");
        assert!(s.recoverable && s.writing_locale.is_none());
        assert_eq!(
            f.store
                .update(&s.revision, Change::Writing("en-US".into()))
                .err(),
            Some(Error::FileInvalid)
        );
        assert_eq!(fs::read_to_string(f.dir.join(FILE)).unwrap(), text);
    }
    let f = fx();
    put(
        &f,
        &format!(
            r#"{{"schema_version":2,"keybindings":{{"a":["{}"]}}}}"#,
            "x".repeat(300_000)
        ),
    );
    assert_eq!(codes(&f.store.snapshot()), [("file", "file_invalid")]);
}

#[test]
fn newer_schema_is_read_only_and_rejects_updates_untouched() {
    let f = fx();
    let text = r#"{"schema_version":3,"future":true}"#;
    put(&f, text);
    let s = f.store.snapshot();
    assert!(s.read_only && s.recoverable);
    assert_eq!(codes(&s), [("file", "newer_schema")]);
    for change in [
        Change::Writing("en-US".into()),
        Change::Keybindings(json!({})),
    ] {
        assert_eq!(
            f.store.update(&s.revision, change).err(),
            Some(Error::ReadOnly)
        );
    }
    assert_eq!(fs::read_to_string(f.dir.join(FILE)).unwrap(), text);
}

#[test]
fn a_bad_section_degrades_alone_and_survives_other_updates() {
    let f = fx();
    put(
        &f,
        r#"{"schema_version":2,"keybindings":"nope","writing":{"locale":"ko-KR"}}"#,
    );
    let s = f.store.snapshot();
    assert_eq!(codes(&s), [("keybindings", "section_invalid")]);
    assert_eq!(s.writing_locale.as_deref(), Some("ko-KR"));
    assert_eq!(s.keybindings, json!({}));
    f.store
        .update(&s.revision, Change::Writing("en-US".into()))
        .unwrap();
    // The invalid keybindings payload is preserved byte for byte in meaning.
    assert_eq!(on_disk(&f)["keybindings"], json!("nope"));
    assert_eq!(on_disk(&f)["writing"], json!({"locale":"en-US"}));
}

#[test]
fn writes_create_a_private_directory_and_file_and_merge_sections() {
    let f = fx();
    let s = f.store.snapshot();
    let s = f
        .store
        .update(&s.revision, Change::Writing("ja_jp".into()))
        .unwrap();
    assert_eq!(s.writing_locale.as_deref(), Some("ja-JP"));
    let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode(&f.dir), 0o700);
    assert_eq!(mode(&f.dir.join(FILE)), 0o600);
    let s = f
        .store
        .update(
            &s.revision,
            Change::Keybindings(json!({"set":{"palette.open":["shift+command+k"]}})),
        )
        .unwrap();
    assert_eq!(s.writing_locale.as_deref(), Some("ja-JP"));
    assert_eq!(s.keybindings, json!({"palette.open":["Shift+Command+K"]}));
    assert_eq!(
        s.effective_keybindings["palette.open"],
        json!(["Shift+Command+K"])
    );
    assert_eq!(on_disk(&f)["schema_version"], 2);
    assert!(!f.dir.join(TEMP).exists());
}

#[test]
fn a_stale_revision_conflicts_without_overwriting() {
    let f = fx();
    let first = f.store.snapshot();
    let after = f
        .store
        .update(&first.revision, Change::Writing("en-US".into()))
        .unwrap();
    let other_window = f
        .store
        .update(&first.revision, Change::Writing("ko-KR".into()));
    assert_eq!(other_window.err(), Some(Error::Conflict));
    assert_eq!(f.store.snapshot().writing_locale.as_deref(), Some("en-US"));
    // A change made behind the store's back (another process) conflicts too.
    put(&f, r#"{"schema_version":2,"writing":{"locale":"fr-FR"}}"#);
    assert_eq!(
        f.store
            .update(&after.revision, Change::Writing("ko-KR".into()))
            .err(),
        Some(Error::Conflict)
    );
    assert_eq!(on_disk(&f)["writing"], json!({"locale":"fr-FR"}));
}

#[test]
fn a_failure_before_rename_keeps_the_old_file_and_leaves_no_temp() {
    let f = fx();
    let s = f.store.snapshot();
    let s = f
        .store
        .update(&s.revision, Change::Writing("en-US".into()))
        .unwrap();
    f.store.set_fault(Fault::BeforeRename);
    assert_eq!(
        f.store
            .update(&s.revision, Change::Writing("ko-KR".into()))
            .err(),
        Some(Error::Unavailable)
    );
    f.store.set_fault(Fault::None);
    assert_eq!(on_disk(&f)["writing"], json!({"locale":"en-US"}));
    assert!(!f.dir.join(TEMP).exists());
    // Not uncertain: the next attempt with the same revision goes through.
    f.store
        .update(&s.revision, Change::Writing("ko-KR".into()))
        .unwrap();
}

#[test]
fn a_failure_after_rename_is_uncertain_until_the_settings_are_reloaded() {
    let f = fx();
    let s = f.store.snapshot();
    f.store.set_fault(Fault::AfterRename);
    assert_eq!(
        f.store
            .update(&s.revision, Change::Writing("en-US".into()))
            .err(),
        Some(Error::Uncertain)
    );
    f.store.set_fault(Fault::None);
    assert_eq!(
        f.store
            .update("missing", Change::Writing("ko-KR".into()))
            .err(),
        Some(Error::Uncertain)
    );
    let reloaded = f.store.snapshot();
    assert_eq!(reloaded.writing_locale.as_deref(), Some("en-US"));
    f.store
        .update(&reloaded.revision, Change::Writing("ko-KR".into()))
        .unwrap();
}

#[test]
fn recovery_backs_up_the_original_first_and_ordinary_updates_never_do() {
    for text in ["{broken", r#"{"schema_version":3}"#] {
        let f = fx();
        put(&f, text);
        let s = f.store.snapshot();
        let fresh = f.store.update(&s.revision, Change::Recover).unwrap();
        assert!(fresh.warnings.is_empty() && !fresh.read_only);
        assert_eq!(fresh.migration, None);
        let backups: Vec<_> = fs::read_dir(&f.dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.contains(".bak-"))
            .collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read_to_string(f.dir.join(&backups[0])).unwrap(), text);
        assert_eq!(
            fs::metadata(f.dir.join(&backups[0]))
                .unwrap()
                .permissions()
                .mode()
                & 0o7777,
            0o600
        );
        assert_eq!(on_disk(&f), json!({"schema_version":2}));
    }
    let f = fx();
    let s = f.store.snapshot();
    assert_eq!(
        f.store.update(&s.revision, Change::Recover).err(),
        Some(Error::Invalid)
    );
}

#[test]
fn unsafe_locations_are_reported_and_never_followed() {
    let f = fx();
    put(&f, r#"{"schema_version":2}"#);
    fs::set_permissions(f.dir.join(FILE), fs::Permissions::from_mode(0o644)).unwrap();
    let s = f.store.snapshot();
    assert_eq!(codes(&s), [("file", "location_unsafe")]);
    assert_eq!(
        f.store
            .update(&s.revision, Change::Writing("en-US".into()))
            .err(),
        Some(Error::Unavailable)
    );
    let g = fx();
    let target = g.root.join("elsewhere");
    fs::create_dir(&target).unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o700)).unwrap();
    std::os::unix::fs::symlink(&target, &g.dir).unwrap();
    let s = g.store.snapshot();
    assert_eq!(codes(&s), [("file", "location_unsafe")]);
    assert_eq!(
        g.store
            .update(&s.revision, Change::Writing("en-US".into()))
            .err(),
        Some(Error::Unavailable)
    );
    assert!(fs::read_dir(&target).unwrap().next().is_none());
}

#[test]
fn first_run_stores_the_first_valid_system_language_once() {
    let f = fx();
    let s = f.store.snapshot();
    let s = f
        .store
        .update(
            &s.revision,
            Change::InitWriting(vec!["not a tag".into(), "ko_KR".into(), "en-US".into()]),
        )
        .unwrap();
    assert_eq!(s.writing_locale.as_deref(), Some("ko-KR"));
    // A saved choice is never inferred again, and nothing is rewritten.
    let again = f
        .store
        .update(&s.revision, Change::InitWriting(vec!["en-US".into()]))
        .unwrap();
    assert_eq!(again.revision, s.revision);
    assert_eq!(again.writing_locale.as_deref(), Some("ko-KR"));
}

#[test]
fn an_unresolved_language_is_an_error_and_writes_nothing() {
    let f = fx();
    let s = f.store.snapshot();
    for list in [vec![], vec!["???".to_string(), "x".to_string()]] {
        assert_eq!(
            f.store.update(&s.revision, Change::InitWriting(list)).err(),
            Some(Error::Unresolved)
        );
    }
    assert!(!f.dir.exists());
    // An invalid saved section is user data too: init leaves it alone.
    put(&f, r#"{"schema_version":2,"writing":{"locale":"???"}}"#);
    let s = f.store.snapshot();
    let after = f
        .store
        .update(&s.revision, Change::InitWriting(vec!["en-US".into()]))
        .unwrap();
    assert_eq!(codes(&after), [("writing", "section_invalid")]);
    assert_eq!(on_disk(&f)["writing"], json!({"locale":"???"}));
}

#[test]
fn invalid_input_is_rejected_before_any_write() {
    let f = fx();
    let s = f.store.snapshot();
    for change in [
        Change::Writing("english".into()),
        Change::Writing("en-US-x-private".into()),
        Change::Keybindings(json!([])),
        Change::Keybindings(json!({"a":"b"})),
        Change::Keybindings(json!({"a":[1]})),
    ] {
        assert_eq!(
            f.store.update(&s.revision, change).err(),
            Some(Error::Invalid)
        );
    }
    assert!(!f.dir.exists());
}

#[test]
fn language_tags_canonicalise_within_a_bounded_subset() {
    for (input, want) in [
        ("ja-JP", Some("ja-JP")),
        ("JA_jp", Some("ja-JP")),
        ("en", Some("en")),
        ("zh-hans-cn", Some("zh-Hans-CN")),
        ("es-419", Some("es-419")),
        ("de-DE-1996", Some("de-DE-1996")),
        ("", None),
        ("e", None),
        ("english", None),
        ("en-US-u-ca-gregory", None),
        ("en-x-private", None),
        ("en--US", None),
        ("日本語", None),
    ] {
        assert_eq!(canonical_tag(input).as_deref(), want, "{input}");
    }
    assert!(canonical_tag(&"a".repeat(40)).is_none());
}

#[test]
fn snapshots_hold_no_path_and_the_store_lives_outside_workspace_roots() {
    let f = fx();
    let s = f.store.snapshot();
    let text = serde_json::to_string(&s).unwrap();
    assert!(!text.contains(f.root.to_str().unwrap()));
    // The store only ever uses the one directory it was given (the Tauri app config dir).
    assert_eq!(f.store.dir, f.dir);
}

fn edit(f: &Fx, value: Value) -> Result<Snapshot, Error> {
    f.store
        .update(&f.store.snapshot().revision, Change::Keybindings(value))
}

#[test]
fn unknown_and_invalid_survive_single_edit_and_reset_all_discards() {
    let f = fx();
    put(
        &f,
        r#"{"schema_version":2,"keybindings":{"ghost.action":["Command+G"],"editor.save":["nope"]}}"#,
    );
    let s = f.store.snapshot();
    let issues: Vec<_> = s
        .keybinding_issues
        .iter()
        .map(|i| (i.id.as_str(), i.code))
        .collect();
    assert_eq!(
        issues,
        [
            ("editor.save", "invalid_shortcut"),
            ("ghost.action", "unknown_action")
        ]
    );
    assert!(edit(&f, json!({"set":{"settings.open":["Command+Comma"]}})).is_err());
    let s = edit(&f, json!({"set":{"settings.open":["Command+J"]}})).unwrap();
    assert_eq!(
        on_disk(&f)["keybindings"],
        json!({"ghost.action":["Command+G"],"editor.save":["nope"],"settings.open":["Command+J"]})
    );
    assert_eq!(
        s.effective_keybindings["settings.open"],
        json!(["Command+J"])
    );
    let s = edit(&f, json!({"reset_all":true})).unwrap();
    assert_eq!(on_disk(&f)["keybindings"], json!({}));
    assert!(s.keybinding_issues.is_empty());
}

#[test]
fn invalid_edits_and_corrupt_section() {
    let f = fx();
    for bad in [
        json!({"set":{"nope":["Command+J"]}}),
        json!({"set":{"editor.save":["Command+C"]}}),
        json!({"set":{"editor.save":["Shift+P"]}}),
        json!({"set":{"editor.save":"Command+J"}}),
        json!({"set":{}}),
        json!({"reset_all":false}),
        json!({"set":{"editor.save":[]},"reset_all":true}),
    ] {
        assert_eq!(edit(&f, bad.clone()).err(), Some(Error::Invalid), "{bad}");
    }
    assert!(!f.dir.join(FILE).exists());
    put(&f, r#"{"schema_version":2,"keybindings":["x"]}"#);
    let s = f.store.snapshot();
    assert_eq!(codes(&s), [("keybindings", "section_invalid")]);
    assert_eq!(s.effective_keybindings["editor.save"], json!(["Command+S"]));
    assert_eq!(
        edit(&f, json!({"set":{"editor.save":["Command+J"]}})).err(),
        Some(Error::Invalid)
    );
    edit(&f, json!({"reset_all":true})).unwrap();
    assert!(f.store.snapshot().warnings.is_empty());
}

#[test]
fn empty_list_unbinds_and_null_restores_the_default() {
    let f = fx();
    let s = edit(&f, json!({"set":{"editor.save":[]}})).unwrap();
    assert_eq!(s.effective_keybindings["editor.save"], json!([]));
    let s = edit(&f, json!({"set":{"editor.save":null}})).unwrap();
    assert_eq!(s.effective_keybindings["editor.save"], json!(["Command+S"]));
    assert_eq!(on_disk(&f)["keybindings"], json!({}));
}

#[test]
fn override_beats_a_default_and_new_defaults_do_not_steal() {
    let f = fx();
    put(
        &f,
        r#"{"schema_version":2,"keybindings":{"settings.open":["Command+S"]}}"#,
    );
    let s = f.store.snapshot();
    assert_eq!(
        s.effective_keybindings["settings.open"],
        json!(["Command+S"])
    );
    assert_eq!(s.effective_keybindings["editor.save"], json!([]));
    assert_eq!(
        s.keybinding_issues,
        [keybindings::Issue {
            id: "editor.save".into(),
            code: "conflict"
        }]
    );
    put(
        &f,
        r#"{"schema_version":2,"keybindings":{"settings.open":["Command+J"],"source.refresh":["Command+J"]}}"#,
    );
    let s = f.store.snapshot();
    assert_eq!(s.effective_keybindings["settings.open"], json!([]));
    assert_eq!(s.effective_keybindings["source.refresh"], json!([]));
    assert_eq!(s.keybinding_issues.len(), 2);
}

#[test]
fn app_and_snippet_tree_overlap_but_snippet_tree_alone_does_not() {
    let f = fx();
    let s = edit(
        &f,
        json!({"set":{"settings.open":["Command+ForwardDelete"]}}),
    )
    .err();
    assert_eq!(s, Some(Error::Invalid), "reserved in app scope");
    let s = edit(
        &f,
        json!({"set":{"source.trash":["Command+J"],"settings.open":["Command+J"]}}),
    )
    .unwrap();
    assert_eq!(s.effective_keybindings["source.trash"], json!([]));
    assert_eq!(s.effective_keybindings["settings.open"], json!([]));
    let s = edit(
        &f,
        json!({"set":{"source.trash":["Shift+Backspace"],"settings.open":null}}),
    )
    .unwrap();
    assert!(s.keybinding_issues.is_empty());
}

#[test]
fn stale_revision_conflicts() {
    let f = fx();
    let s = f.store.snapshot();
    edit(&f, json!({"reset_all":true})).unwrap();
    assert_eq!(
        f.store
            .update(&s.revision, Change::Keybindings(json!({"reset_all":true})))
            .err(),
        Some(Error::Conflict)
    );
}

#[test]
fn generation_defaults_and_bounds() {
    let f = fx();
    assert_eq!(f.store.snapshot().generation_count, 3);
    assert!(!f.dir.exists());
    for count in 1..=5 {
        let before = f.store.snapshot();
        let saved = f
            .store
            .update(&before.revision, Change::Generation(count))
            .unwrap();
        assert_eq!(saved.generation_count, count);
        assert_eq!(Store::new(f.dir.clone()).snapshot().generation_count, count);
        assert_eq!(on_disk(&f)["generation"], json!({"count": count}));
        assert_eq!(on_disk(&f)["schema_version"], 2);
    }
    let before = fs::read(f.dir.join(FILE)).unwrap();
    for count in [0, 6, u8::MAX] {
        assert_eq!(
            f.store
                .update(&f.store.snapshot().revision, Change::Generation(count))
                .err(),
            Some(Error::Invalid)
        );
    }
    for bad in [
        json!(null),
        json!(3),
        json!({}),
        json!({"count": 0}),
        json!({"count": 6}),
        json!({"count": -1}),
        json!({"count": 1.5}),
        json!({"count": 3.0}),
        json!({"count": "3"}),
        json!({"count": true}),
        json!({"count": 3, "extra": 1}),
        json!({"count": u64::MAX}),
    ] {
        assert_eq!(generation_count(&bad), None, "{bad}");
    }
    assert_eq!(fs::read(f.dir.join(FILE)).unwrap(), before);
}

#[test]
fn generation_invalid_section_preserved() {
    let f = fx();
    for bad in [
        json!(null),
        json!("bad"),
        json!({"count": 9}),
        json!({"count": 2, "future": true}),
    ] {
        put(
            &f,
            &json!({"schema_version": 2, "generation": bad, "writing": {"locale":"ko-KR"}})
                .to_string(),
        );
        let s = f.store.snapshot();
        assert_eq!(s.generation_count, 3);
        assert_eq!(s.writing_locale.as_deref(), Some("ko-KR"));
        assert_eq!(codes(&s), [("generation", "section_invalid")]);
        let s = f
            .store
            .update(&s.revision, Change::Writing("en-US".into()))
            .unwrap();
        assert_eq!(on_disk(&f)["generation"], bad);
        let s = f.store.update(&s.revision, Change::Generation(2)).unwrap();
        assert_eq!(s.generation_count, 2);
        assert!(s.warnings.is_empty());
    }
    put(
        &f,
        r#"{"schema_version":2,"keybindings":"bad","writing":null}"#,
    );
    let s = f
        .store
        .update(&f.store.snapshot().revision, Change::Generation(4))
        .unwrap();
    assert_eq!(s.generation_count, 4);
    assert_eq!(on_disk(&f)["keybindings"], "bad");
    assert_eq!(on_disk(&f)["writing"], Value::Null);
}

#[test]
fn generation_write_conflicts() {
    let f = fx();
    let first = f.store.snapshot();
    f.store
        .update(&first.revision, Change::Generation(1))
        .unwrap();
    let second_writer = Store::new(f.dir.clone());
    assert_eq!(
        second_writer
            .update(&first.revision, Change::Generation(5))
            .err(),
        Some(Error::Conflict)
    );
    assert_eq!(second_writer.snapshot().generation_count, 1);
}

#[test]
fn generation_newer_schema_untouched() {
    let f = fx();
    let text = r#"{"schema_version":3,"generation":{"count":5}}"#;
    put(&f, text);
    let s = f.store.snapshot();
    assert_eq!(s.generation_count, 3);
    assert_eq!(
        f.store.update(&s.revision, Change::Generation(2)).err(),
        Some(Error::ReadOnly)
    );
    assert_eq!(fs::read_to_string(f.dir.join(FILE)).unwrap(), text);
}

#[test]
fn status_line_defaults_validation_and_persistence() {
    let f = fx();
    assert_eq!(f.store.snapshot().status_line, StatusLine::default());
    let before = f.store.snapshot();
    let writing = f
        .store
        .update(&before.revision, Change::Writing("en-US".into()))
        .unwrap();
    let value = StatusLine {
        generate_ready: false,
        paragraph_review_ready: true,
        chat_ready: false,
    };
    let saved = f
        .store
        .update(&writing.revision, Change::StatusLine(value))
        .unwrap();
    assert_eq!(saved.status_line, value);
    let reopened = Store::new(f.dir.clone()).snapshot();
    assert_eq!(reopened.status_line, value);
    assert_eq!(reopened.writing_locale.as_deref(), Some("en-US"));
    for invalid in [
        json!({}),
        json!({"generate_ready": "false", "paragraph_review_ready": true, "chat_ready": true}),
        json!({"generate_ready": true, "paragraph_review_ready": true, "chat_ready": true, "extra": false}),
    ] {
        assert!(status_line(&invalid).is_none());
    }
}

#[test]
fn invalid_status_line_is_preserved_until_explicitly_replaced() {
    let f = fx();
    put(
        &f,
        r#"{"schema_version":2,"status_line":{"chat_ready":"bad"}}"#,
    );
    let before = f.store.snapshot();
    assert_eq!(before.status_line, StatusLine::default());
    assert!(codes(&before).contains(&("status_line", "section_invalid")));
    let next = f
        .store
        .update(&before.revision, Change::Generation(2))
        .unwrap();
    assert_eq!(on_disk(&f)["status_line"], json!({"chat_ready":"bad"}));
    f.store
        .update(&next.revision, Change::StatusLine(StatusLine::default()))
        .unwrap();
    assert!(f.store.snapshot().warnings.is_empty());
}

#[test]
fn agent_progress_defaults_persist_independently_and_conflict() {
    let f = fx();
    assert!(f.store.snapshot().agent_progress.is_empty());
    let initial = f.store.snapshot();
    let first = f
        .store
        .update(
            &initial.revision,
            Change::AgentProgress(BTreeMap::from([
                ("main".into(), false),
                ("local".into(), true),
            ])),
        )
        .unwrap();
    let writing = f
        .store
        .update(&first.revision, Change::Writing("ko-KR".into()))
        .unwrap();
    let reopened = Store::new(f.dir.clone()).snapshot();
    assert_eq!(reopened.agent_progress.get("main"), Some(&false));
    assert_eq!(reopened.agent_progress.get("local"), Some(&true));
    assert!(!reopened.agent_progress.contains_key("new-profile"));
    assert_eq!(reopened.writing_locale.as_deref(), Some("ko-KR"));
    assert!(matches!(
        f.store
            .update(&first.revision, Change::AgentProgress(BTreeMap::new())),
        Err(Error::Conflict)
    ));
    assert_eq!(writing.agent_progress, reopened.agent_progress);
}

#[test]
fn agent_progress_validation_and_invalid_section_preservation() {
    for invalid in [
        json!(null),
        json!([]),
        json!({"": false}),
        json!({"bad alias": true}),
        json!({"main": "false"}),
        json!({"main": null}),
        json!({"x".repeat(65): true}),
    ] {
        assert!(agent_progress(&invalid).is_none());
    }
    let oversized: Map<String, Value> = (0..513).map(|i| (format!("p{i}"), json!(false))).collect();
    assert!(agent_progress(&Value::Object(oversized)).is_none());
    let f = fx();
    put(
        &f,
        r#"{"schema_version":2,"agent_progress":{"main":"bad"}}"#,
    );
    let before = f.store.snapshot();
    assert!(before.agent_progress.is_empty());
    assert!(codes(&before).contains(&("agent_progress", "section_invalid")));
    let next = f
        .store
        .update(&before.revision, Change::Generation(2))
        .unwrap();
    assert_eq!(on_disk(&f)["agent_progress"], json!({"main":"bad"}));
    let repaired = f
        .store
        .update(
            &next.revision,
            Change::AgentProgress(BTreeMap::from([("main".into(), false)])),
        )
        .unwrap();
    assert!(repaired.warnings.is_empty());
    assert!(matches!(
        f.store.update(
            &repaired.revision,
            Change::AgentProgress(BTreeMap::from([("bad alias".into(), false)]))
        ),
        Err(Error::Invalid)
    ));
}

const OLD: &str = r#"{"schema_version":1,
  "keybindings":{"ai.activity.open":["shift+command+y"],"ghost.action":["Command+G"]},
  "writing":{"locale":"ko-KR"},"generation":{"count":5},
  "status_line":{"generate_ready":true,"review_ready":false,"chat_ready":true},
  "agent_progress":{"main":false}}"#;
const EXTERNAL: &str = r#"{"schema_version":1,"writing":{"locale":"fr-FR"}}"#;

fn bytes(f: &Fx) -> Vec<u8> {
    fs::read(f.dir.join(FILE)).unwrap()
}
/// Backup contents, sorted; every backup must be private.
fn backups(f: &Fx) -> Vec<String> {
    let mut all: Vec<_> = fs::read_dir(&f.dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_str().unwrap().contains(".bak-"))
        .map(|p| {
            let mode = fs::metadata(&p).unwrap().permissions().mode();
            assert_eq!(mode & 0o7777, 0o600);
            fs::read_to_string(p).unwrap()
        })
        .collect();
    all.sort();
    all
}
fn migration(id: u32, outcome: Outcome) -> Option<Migration> {
    Some(Migration { id, outcome })
}
/// Converts a version 1 file holding `section` and returns the saved section.
fn converted(name: &str, section: &Value) -> (Fx, Value) {
    let f = fx();
    let mut file = json!({"schema_version": 1});
    file[name] = section.clone();
    put(&f, &file.to_string());
    assert_eq!(f.store.migrate(), Some(Ok(())));
    let saved = on_disk(&f);
    assert_eq!(saved["schema_version"], 2);
    let section = saved[name].clone();
    (f, section)
}

#[test]
fn startup_converts_version_1_once_after_an_exact_backup() {
    let f = fx();
    put(&f, OLD);
    assert_eq!(f.store.migrate(), Some(Ok(())));
    assert_eq!(
        on_disk(&f),
        json!({
            "schema_version": 2,
            "keybindings": {
                "activities.open": ["shift+command+y"],
                "ghost.action": ["Command+G"]
            },
            "writing": {"locale": "ko-KR"},
            "generation": {"count": 5},
            "status_line": {
                "generate_ready": true,
                "paragraph_review_ready": false,
                "chat_ready": true
            },
            "agent_progress": {"main": false}
        })
    );
    assert_eq!(backups(&f), [OLD]);
    let s = f.store.snapshot();
    assert_eq!(s.migration, migration(1, Outcome::Updated));
    assert!(!s.status_line.paragraph_review_ready);
    assert_eq!(
        s.effective_keybindings["activities.open"],
        json!(["Shift+Command+Y"])
    );
    let after = bytes(&f);
    let restarted = Store::new(f.dir.clone());
    assert_eq!(restarted.migrate(), None);
    assert_eq!(restarted.snapshot().migration, None);
    assert_eq!(bytes(&f), after);
    assert_eq!(backups(&f).len(), 1);
}

#[test]
fn startup_converts_files_with_either_name_or_neither() {
    for (before, after) in [
        (json!({}), json!({})),
        (
            json!({"keybindings": {"ai.activity.open": []}}),
            json!({"keybindings": {"activities.open": []}}),
        ),
        (
            json!({"status_line": {"generate_ready": false, "review_ready": true, "chat_ready": false}}),
            json!({"status_line": {"generate_ready": false, "paragraph_review_ready": true, "chat_ready": false}}),
        ),
    ] {
        let f = fx();
        let (mut before, mut after) = (before, after);
        before["schema_version"] = json!(1);
        after["schema_version"] = json!(2);
        put(&f, &before.to_string());
        assert_eq!(f.store.migrate(), Some(Ok(())));
        assert_eq!(on_disk(&f), after);
        assert_eq!(backups(&f), [before.to_string()]);
    }
}

#[test]
fn a_missing_file_is_not_created_by_startup() {
    let f = fx();
    assert_eq!(f.store.migrate(), None);
    assert!(!f.dir.exists());
    assert_eq!(f.store.snapshot().migration, None);
    f.store
        .update("missing", Change::Writing("en-US".into()))
        .unwrap();
    assert_eq!(on_disk(&f)["schema_version"], 2);
    assert!(backups(&f).is_empty());
}

#[test]
fn converting_shortcuts_keeps_saved_values_and_prefers_the_new_name() {
    for (before, after) in [
        (
            json!({"ai.activity.open": ["Command+J"], "activities.open": ["nope"]}),
            json!({"activities.open": ["nope"]}),
        ),
        (
            json!({"ai.activity.open": ["Command+J"], "activities.open": []}),
            json!({"activities.open": []}),
        ),
        (
            json!({"ai.activity.open": "nope"}),
            json!({"activities.open": "nope"}),
        ),
        (
            json!({"ai.activity.open": []}),
            json!({"activities.open": []}),
        ),
    ] {
        let (f, saved) = converted("keybindings", &before);
        assert_eq!(saved, after, "{before}");
        let issues = f.store.snapshot().keybinding_issues;
        assert!(issues.iter().all(|i| i.code != "unknown_action"));
        assert_eq!(
            issues.iter().any(|i| i.code == "invalid_shortcut"),
            after.to_string().contains("nope")
        );
    }
    let (f, saved) = converted("keybindings", &json!({"ai.activity.open": []}));
    assert_eq!(saved, json!({"activities.open": []}));
    let s = f.store.snapshot();
    assert_eq!(s.effective_keybindings["activities.open"], json!([]));
    let (f, saved) = converted("keybindings", &json!({"ghost.action": ["Command+G"]}));
    assert_eq!(saved, json!({"ghost.action": ["Command+G"]}));
    assert_eq!(
        f.store.snapshot().keybinding_issues[0].code,
        "unknown_action"
    );
}

#[test]
fn converting_keeps_other_status_lines_and_invalid_sections_unchanged() {
    let current =
        json!({"generate_ready": true, "paragraph_review_ready": false, "chat_ready": true});
    let (f, saved) = converted("status_line", &current);
    assert_eq!(saved, current);
    let s = f.store.snapshot();
    assert!(s.warnings.is_empty() && !s.status_line.paragraph_review_ready);

    let many: Map<String, Value> = (0..512)
        .map(|i| (format!("a{i}"), json!([])))
        .chain([("ai.activity.open".into(), json!([]))])
        .collect();
    for (name, section) in [
        (
            "status_line",
            json!({"generate_ready": true, "review_ready": false, "paragraph_review_ready": true, "chat_ready": true}),
        ),
        (
            "status_line",
            json!({"generate_ready": true, "review_ready": "no", "chat_ready": true}),
        ),
        ("status_line", json!({"review_ready": false})),
        ("status_line", json!(null)),
        ("keybindings", json!(["ai.activity.open"])),
        ("keybindings", Value::Object(many)),
        ("writing", json!({"locale": "???"})),
        ("generation", json!({"count": 9})),
        ("agent_progress", json!({"main": "bad"})),
    ] {
        let (f, saved) = converted(name, &section);
        assert_eq!(saved, section, "{name}");
        assert_eq!(codes(&f.store.snapshot()), [(name, "section_invalid")]);
    }
}

#[test]
fn old_names_in_a_version_2_file_are_kept_but_not_used() {
    let f = fx();
    let text = OLD.replace("\"schema_version\":1", "\"schema_version\":2");
    put(&f, &text);
    assert_eq!(f.store.migrate(), None);
    assert_eq!(bytes(&f), text.as_bytes());
    assert!(backups(&f).is_empty());
    let s = f.store.snapshot();
    assert_eq!(s.migration, None);
    assert_eq!(codes(&s), [("status_line", "section_invalid")]);
    assert_eq!(s.status_line, StatusLine::default());
    assert_eq!(
        s.effective_keybindings["activities.open"],
        json!(["Shift+Command+A"])
    );
    assert!(
        s.keybinding_issues
            .iter()
            .any(|i| i.id == "ai.activity.open" && i.code == "unknown_action")
    );
    f.store.update(&s.revision, Change::Generation(2)).unwrap();
    let saved = on_disk(&f);
    assert_eq!(saved["status_line"]["review_ready"], false);
    assert!(saved["keybindings"].get("ai.activity.open").is_some());
    assert!(backups(&f).is_empty());
}

#[test]
fn startup_leaves_invalid_newer_and_unsafe_files_untouched() {
    let oversized = format!(
        r#"{{"schema_version":1,"keybindings":{{"a":["{}"]}}}}"#,
        "x".repeat(MAX_BYTES)
    );
    for text in [
        "{broken",
        r#"{"schema_version":1,"surprise":{}}"#,
        r#"{"schema_version":1,"writing":null,"writing":null}"#,
        r#"{"schema_version":0}"#,
        r#"{"schema_version":3,"future":true}"#,
        r#"{"schema_version":4}"#,
        &oversized,
    ] {
        let f = fx();
        put(&f, text);
        assert_eq!(f.store.migrate(), None);
        assert_eq!(bytes(&f), text.as_bytes());
        assert!(backups(&f).is_empty());
        assert_eq!(f.store.snapshot().migration, None);
    }
    let f = fx();
    put(&f, OLD);
    fs::set_permissions(f.dir.join(FILE), fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(f.store.migrate(), None);
    assert_eq!(bytes(&f), OLD.as_bytes());
    assert!(backups(&f).is_empty());
}

#[test]
fn a_failed_startup_keeps_the_file_and_the_next_save_converts_it() {
    for (fault, kept) in [(Fault::Backup, 0), (Fault::BeforeRename, 1)] {
        let f = fx();
        put(&f, OLD);
        f.store.set_fault(fault);
        assert_eq!(f.store.migrate(), Some(Err(Error::Unavailable)));
        assert_eq!(bytes(&f), OLD.as_bytes());
        assert_eq!(backups(&f).len(), kept);
        assert!(!f.dir.join(TEMP).exists());
        let s = f.store.snapshot();
        assert_eq!(s.migration, migration(1, Outcome::Failed));
        assert!(!s.status_line.paragraph_review_ready && s.warnings.is_empty());
        assert_eq!(
            s.effective_keybindings["activities.open"],
            json!(["Shift+Command+Y"])
        );
        // Still failing: nothing is saved, and the save reports its own error.
        assert_eq!(
            f.store.update(&s.revision, Change::Generation(2)).err(),
            Some(Error::Unavailable)
        );
        assert_eq!(bytes(&f), OLD.as_bytes());
        assert_eq!(f.store.snapshot().migration, s.migration);

        f.store.set_fault(Fault::None);
        let before = backups(&f).len();
        let s = f.store.update(&s.revision, Change::Generation(2)).unwrap();
        assert_eq!(s.migration, migration(2, Outcome::Updated));
        let saved = on_disk(&f);
        assert_eq!(saved["schema_version"], 2);
        assert_eq!(saved["generation"], json!({"count": 2}));
        assert_eq!(saved["status_line"]["paragraph_review_ready"], false);
        assert_eq!(backups(&f), vec![OLD; before + 1]);
        // A version 2 file needs no further backup, and the result does not change.
        let s = f.store.update(&s.revision, Change::Generation(3)).unwrap();
        assert_eq!(s.migration, migration(2, Outcome::Updated));
        assert_eq!(backups(&f).len(), before + 1);
    }
}

#[test]
fn the_automatic_language_save_retries_a_failed_startup() {
    let text = r#"{"schema_version":1,"generation":{"count":5}}"#;
    let f = fx();
    put(&f, text);
    f.store.set_fault(Fault::Backup);
    f.store.migrate();
    let init = || Change::InitWriting(vec!["ko-KR".into()]);
    let revision = f.store.snapshot().revision;
    assert_eq!(
        f.store.update(&revision, init()).err(),
        Some(Error::Unavailable)
    );
    assert_eq!(bytes(&f), text.as_bytes());
    f.store.set_fault(Fault::None);
    let s = f.store.update(&revision, init()).unwrap();
    assert_eq!(s.migration, migration(2, Outcome::Updated));
    assert_eq!(
        on_disk(&f),
        json!({"schema_version": 2, "generation": {"count": 5}, "writing": {"locale": "ko-KR"}})
    );
    assert_eq!(backups(&f), [text]);
    // With a saved language nothing is written, but the result is still returned.
    let same = f.store.update(&s.revision, init()).unwrap();
    assert_eq!((same.revision, same.migration), (s.revision, s.migration));
}

#[test]
fn a_change_by_another_program_during_conversion_is_kept() {
    let f = fx();
    put(&f, OLD);
    f.store.set_fault(Fault::ExternalEdit(EXTERNAL));
    assert_eq!(f.store.migrate(), Some(Err(Error::Conflict)));
    assert_eq!(bytes(&f), EXTERNAL.as_bytes());
    assert_eq!(backups(&f), [OLD]);
    assert!(!f.dir.join(TEMP).exists());
    let s = f.store.snapshot();
    assert_eq!(s.migration, migration(1, Outcome::Failed));
    assert_eq!(s.writing_locale.as_deref(), Some("fr-FR"));

    put(&f, OLD);
    let revision = f.store.snapshot().revision;
    assert_eq!(
        f.store.update(&revision, Change::Generation(2)).err(),
        Some(Error::Conflict)
    );
    assert_eq!(bytes(&f), EXTERNAL.as_bytes());
    assert_eq!(backups(&f), [OLD, OLD]);
    assert_eq!(f.store.snapshot().migration, s.migration);
}

#[test]
fn an_active_writer_keeps_its_staged_file_when_another_store_tries_to_save() {
    let f = fx();
    put(&f, OLD);
    let other = Store::new(f.dir.clone());
    let revision = other.snapshot().revision;
    let dir = PrivateDir::open(&f.dir).unwrap();
    let lock = dir.lock(LOCK).unwrap();
    dir.create(TEMP).unwrap().write_all(b"staged").unwrap();

    assert_eq!(other.migrate(), Some(Err(Error::Conflict)));
    assert_eq!(
        other.update(&revision, Change::Generation(2)).err(),
        Some(Error::Conflict)
    );
    assert_eq!(fs::read(f.dir.join(TEMP)).unwrap(), b"staged");
    assert_eq!(bytes(&f), OLD.as_bytes());
    assert!(backups(&f).is_empty());

    drop(lock);
    assert_eq!(f.store.migrate(), Some(Ok(())));
    assert_eq!(backups(&f), [OLD]);
    assert_eq!(
        other.update(&revision, Change::Generation(2)).err(),
        Some(Error::Conflict)
    );
    assert_eq!(on_disk(&f)["schema_version"], 2);
}

#[test]
fn edits_after_staging_are_preserved_during_save_and_recovery() {
    for (original, change, expected_backups) in [
        (r#"{"schema_version":2}"#, Change::Generation(2), vec![]),
        ("{broken", Change::Recover, vec!["{broken"]),
    ] {
        let f = fx();
        put(&f, original);
        let revision = f.store.snapshot().revision;
        f.store.set_fault(Fault::ExternalEdit(EXTERNAL));
        assert_eq!(
            f.store.update(&revision, change).err(),
            Some(Error::Conflict)
        );
        assert_eq!(bytes(&f), EXTERNAL.as_bytes());
        assert_eq!(backups(&f), expected_backups);
        assert!(!f.dir.join(TEMP).exists());
    }
}

#[test]
fn an_uncertain_conversion_needs_a_reload_before_another_save() {
    let f = fx();
    put(&f, OLD);
    f.store.set_fault(Fault::AfterRename);
    assert_eq!(f.store.migrate(), Some(Err(Error::Uncertain)));
    f.store.set_fault(Fault::None);
    assert_eq!(backups(&f), [OLD]);
    let revision = super::revision(&bytes(&f));
    assert_eq!(
        f.store.update(&revision, Change::Generation(2)).err(),
        Some(Error::Uncertain)
    );
    let s = f.store.snapshot();
    assert_eq!(s.migration, migration(1, Outcome::Uncertain));
    f.store.update(&s.revision, Change::Generation(2)).unwrap();

    // A later save that converts a returning file can be uncertain too.
    put(&f, OLD);
    let s = f.store.snapshot();
    f.store.set_fault(Fault::AfterRename);
    assert_eq!(
        f.store.update(&s.revision, Change::Generation(4)).err(),
        Some(Error::Uncertain)
    );
    assert_eq!(
        f.store.snapshot().migration,
        migration(2, Outcome::Uncertain)
    );
}

#[test]
fn leftover_files_do_not_block_the_next_start() {
    let f = fx();
    put(&f, OLD);
    let private = |name: &str| {
        let path = f.dir.join(name);
        fs::write(&path, "partial").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    };
    private(TEMP);
    private("user_settings.json.tmp");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    for secs in now..now + 30 {
        private(&format!("{FILE}.bak-{secs}-0"));
    }
    assert_eq!(f.store.migrate(), Some(Ok(())));
    assert_eq!(on_disk(&f)["schema_version"], 2);
    assert!(!f.dir.join(TEMP).exists());
    assert_eq!(
        fs::read(f.dir.join("user_settings.json.tmp")).unwrap(),
        b"partial"
    );
    let all = backups(&f);
    assert_eq!(all.iter().filter(|text| *text == "partial").count(), 30);
    assert_eq!(all.iter().filter(|text| *text == OLD).count(), 1);
}

#[test]
fn a_restored_version_1_backup_is_converted_again() {
    let f = fx();
    put(&f, OLD);
    f.store.migrate();
    let first = bytes(&f);
    put(&f, &backups(&f)[0]);
    assert_eq!(bytes(&f), OLD.as_bytes());
    let restarted = Store::new(f.dir.clone());
    assert_eq!(restarted.migrate(), Some(Ok(())));
    assert_eq!(bytes(&f), first);
    assert_eq!(backups(&f), [OLD, OLD]);
    // The same session can also see a file return; its next save converts it.
    put(&f, OLD);
    let s = restarted.snapshot();
    assert_eq!(s.migration, migration(1, Outcome::Updated));
    let s = restarted
        .update(&s.revision, Change::Generation(1))
        .unwrap();
    assert_eq!(s.migration, migration(2, Outcome::Updated));
    assert_eq!(backups(&f).len(), 3);
}

#[test]
fn conversion_uses_compact_json_if_pretty_printing_would_exceed_the_limit() {
    // Pretty-printing expands many small entries beyond the limit.
    let many: Map<String, Value> = (0..512)
        .map(|i| (format!("a{i}"), json!(vec![0; 200])))
        .collect();
    let mut expected = json!({"schema_version": 1, "keybindings": many});
    let text = expected.to_string();
    assert!(text.len() <= MAX_BYTES);
    let f = fx();
    put(&f, &text);
    assert_eq!(f.store.migrate(), Some(Ok(())));
    expected["schema_version"] = json!(2);
    assert_eq!(on_disk(&f), expected);
    let snapshot = f.store.snapshot();
    assert_eq!(snapshot.migration, migration(1, Outcome::Updated));
    f.store
        .update(&snapshot.revision, Change::Generation(2))
        .unwrap();
    expected["generation"] = json!({"count": 2});
    assert_eq!(on_disk(&f), expected);
    assert_eq!(backups(&f), [text]);
}

#[test]
fn a_conversion_that_would_be_too_large_fails_without_a_backup() {
    let mut old = json!({
        "schema_version": 1,
        "generation": "",
        "status_line": {"generate_ready": true, "review_ready": false, "chat_ready": true},
    });
    old["generation"] = json!("x".repeat(MAX_BYTES - old.to_string().len()));
    let text = old.to_string();
    assert_eq!(text.len(), MAX_BYTES);
    let f = fx();
    put(&f, &text);
    assert_eq!(f.store.migrate(), Some(Err(Error::Invalid)));
    assert_eq!(bytes(&f), text.as_bytes());
    assert!(backups(&f).is_empty());
    assert_eq!(f.store.snapshot().migration, migration(1, Outcome::Failed));
}

#[test]
fn migration_results_and_logs_hold_no_path_or_settings_value() {
    use crate::commands::session::settings_record;
    use diary_logging::codec::{Header, render_line};
    let f = fx();
    put(&f, OLD);
    f.store.migrate();
    let response = serde_json::to_value(f.store.snapshot()).unwrap();
    assert_eq!(
        response["migration"],
        json!({"id": 1, "outcome": "updated"})
    );
    assert!(!response.to_string().contains(f.root.to_str().unwrap()));
    let header = Header {
        ts: "2026-01-01T00:00:00.000+00:00",
        role: diary_application::diagnostics::Role::Client,
        instance: None,
    };
    for (error, code) in [
        (None, "settings.saved"),
        (Some(Error::Unavailable), "settings.failed"),
        (Some(Error::Uncertain), "settings.failed"),
        (Some(Error::Conflict), "settings.failed"),
    ] {
        let line = render_line(&header, &settings_record(error)).unwrap();
        assert!(line.contains(code), "{line}");
        for private in [f.root.to_str().unwrap(), "ko-KR", "activit", "shift"] {
            assert!(!line.contains(private), "{line}");
        }
    }
}
