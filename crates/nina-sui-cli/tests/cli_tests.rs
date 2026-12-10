use chrono::Utc;
use clap::Parser;
use nina_sui_cli::antigravity::{parse_transcript_jsonl, LiveCaptureManager};
use nina_sui_cli::cli::{Cli, Commands, HooksAction};
use nina_sui_cli::fs_browser::{browse_directory, create_directory_at};
use nina_sui_cli::gdrive_sync::{build_sync_plan, mark_synced, update_sync_config};
use nina_sui_cli::hooks_installer::{
    is_hook_installed_in, remove_hooks_entry, update_hooks_config_file, ANTIGRAVITY_HOOK_KEY,
};
use nina_sui_cli::server::export_static_site;
use nina_sui_cli::static_store::{StaticStore, StaticStoreError};
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

/// 測試 1：驗證 CLI 子命令解析（serve、visualize 別名、hook-ingest、hooks）
#[test]
fn test_cli_parsing() {
    let args1 = Cli::parse_from([
        "nina-sui",
        "serve",
        "--port",
        "4174",
        "--antigravity-home",
        "/tmp/agy",
        "--static-dir",
        "/tmp/outputs",
    ]);
    if let Commands::Serve {
        port,
        antigravity_home,
        static_dir,
        export,
        ..
    } = args1.command
    {
        assert_eq!(port, 4174);
        assert!(export.is_none());
        assert_eq!(antigravity_home, Some(PathBuf::from("/tmp/agy")));
        assert_eq!(static_dir, Some(PathBuf::from("/tmp/outputs")));
    } else {
        panic!("應解析為 Serve 子命令");
    }

    let args2 = Cli::parse_from(["nina-sui", "visualize", "--port", "8080"]);
    if let Commands::Serve { port, .. } = args2.command {
        assert_eq!(port, 8080);
    } else {
        panic!("visualize 應相容映射至 Serve");
    }

    let args3 = Cli::parse_from([
        "nina-sui",
        "hook-ingest",
        "--url",
        "http://127.0.0.1:9000",
        "--repo",
        "/tmp/demo",
    ]);
    if let Commands::HookIngest { url, repo } = args3.command {
        assert_eq!(url, "http://127.0.0.1:9000");
        assert_eq!(repo, Some(PathBuf::from("/tmp/demo")));
    } else {
        panic!("應解析為 HookIngest 子命令");
    }

    let args4 = Cli::parse_from(["nina-sui", "hooks", "install", "--project"]);
    if let Commands::Hooks {
        action: HooksAction::Install { project, .. },
    } = args4.command
    {
        assert!(project);
    } else {
        panic!("應解析為 HooksAction::Install");
    }
}

/// 測試 2：驗證純靜態網站匯出
#[test]
fn test_export_static_site() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();

    let export_dir = root.join("static_export");
    export_static_site(root, &export_dir).unwrap();

    assert!(export_dir.join("index.html").is_file());
    assert!(export_dir.join("api/static/tree").is_file());
    assert!(export_dir.join("api/static/outline").is_file());
}

/// 測試 3：固定類群架構（conversations / brain / zdoc/A / zdoc/B）與書本目錄大綱
#[test]
fn test_fixed_groups_conversations_brain_and_zdoc() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let agy_home = root.join("mock_agy");

    // 1. 建立 Antigravity brain 與 transcript.jsonl（供 conversations + brain 兩個固定類群讀取）
    let conv_dir = agy_home.join("brain/33564c02-1111-2222-3333-444444444444");
    fs::create_dir_all(conv_dir.join(".system_generated/logs")).unwrap();
    fs::create_dir_all(conv_dir.join("browser_sandbox")).unwrap();
    let transcript = format!(
        "{}\n{}\n",
        json!({
            "type": "USER_INPUT",
            "status": "DONE",
            "created_at": Utc::now().to_rfc3339(),
            "content": "<USER_REQUEST>\n分析 Rust 記憶體所有權模型\n</USER_REQUEST>"
        }),
        json!({
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "model": "gemini-4-neon-high",
            "created_at": Utc::now().to_rfc3339(),
            "response": "所有權規則包含單一擁有者、借用檢查與生命週期。"
        })
    );
    fs::write(conv_dir.join(".system_generated/logs/transcript.jsonl"), transcript).unwrap();
    fs::write(conv_dir.join("browser_sandbox/tmp.png"), [1, 2, 3]).unwrap();
    fs::write(
        conv_dir.join("plan.md"),
        "# 升級計畫\n\n本文件規劃後端靜態與即時捕捉介面。",
    )
    .unwrap();

    // 2. 也建立一個尚無產出檔的空 brain 資料夾，驗證 brain 會完整列出全部資料夾且使用真實資料夾名
    let empty_brain_dir = agy_home.join("brain/99990000-eeee-ffff-0000-111111111111");
    fs::create_dir_all(&empty_brain_dir).unwrap();

    // 3. 建立 zdoc/A 與 zdoc/B 類群
    let zdoc_a = agy_home.join("zdoc/A");
    let zdoc_b = agy_home.join("zdoc/B");
    fs::create_dir_all(zdoc_a.join("sub")).unwrap();
    fs::create_dir_all(&zdoc_b).unwrap();
    fs::write(
        zdoc_a.join("quickstart.md"),
        "---\ntitle: 快速上手指引\ndescription: 五分鐘內上手 nina-sui。\n---\n# 快速上手\n## 安裝\n完成。\n",
    )
    .unwrap();
    fs::write(zdoc_a.join("sub/intro.md"), "# 導論\n子資料夾內容").unwrap();
    fs::write(zdoc_b.join("metrics.json"), r#"{"ok": true}"#).unwrap();

    // 4. 建立 wiki-doc（模擬 Google Drive 同步下來的共享知識庫）
    let wiki_dir = root.join(".nina-sui/wiki/gitlab");
    fs::create_dir_all(&wiki_dir).unwrap();
    fs::write(wiki_dir.join("00-GITLAB-INDEX.md"), "# GitLab Wiki").unwrap();

    let store = StaticStore::new(root.to_path_buf(), Some(agy_home), None);

    let tree = store.build_tree();
    assert!(tree.antigravity_connected);
    assert_eq!(tree.zdoc_groups, vec!["zdoc/A", "zdoc/B"]);
    // conversations 與 brain 已從 local 目錄移除，改為直接顯示 Google Drive 同步的 zdoc 與 wiki-doc
    assert!(!tree.groups.iter().any(|g| g.id == "conversations" || g.id == "brain"));
    assert_eq!(tree.groups[0].id, "zdoc/A");
    assert_eq!(tree.groups[1].id, "zdoc/B");
    assert!(tree.groups.iter().any(|g| g.id == "wiki-doc"));

    let wiki_doc = store.read_file("wiki-doc/gitlab/00-GITLAB-INDEX.md").unwrap();
    assert_eq!(wiki_doc.name, "00-GITLAB-INDEX.md");
    assert!(wiki_doc.content.unwrap().contains("GitLab Wiki"));

    // 驗證書本目錄（不再含 conversations / brain，依序顯示 zdoc/A -> zdoc/B -> wiki-doc）
    let outline = store.build_outline();
    assert_eq!(outline.chapters.len(), 3);
    assert_eq!(outline.chapters[0].group_id, "zdoc/A");
    assert_eq!(outline.chapters[1].group_id, "zdoc/B");
    assert_eq!(outline.chapters[2].group_id, "wiki-doc");
}

/// 測試 4：zdoc 類群建立、讀寫、重命名、刪除、歸檔 copy_to_zdoc 與路徑安全防護
#[test]
fn test_zdoc_crud_copy_and_security() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let agy_home = root.join("agy");

    let conv_dir = agy_home.join("brain/abcd1234-ef00-1111-2222-333333333333");
    fs::create_dir_all(conv_dir.join(".system_generated/logs")).unwrap();
    fs::write(
        conv_dir.join(".system_generated/logs/transcript.jsonl"),
        format!(
            "{}\n",
            json!({
                "type": "USER_INPUT",
                "status": "DONE",
                "created_at": Utc::now().to_rfc3339(),
                "content": "整理架構筆記"
            })
        ),
    )
    .unwrap();
    fs::write(conv_dir.join("report.md"), "# 任務報告\n完成。").unwrap();
    fs::write(root.join("secret.txt"), "TOP SECRET").unwrap();

    let store = StaticStore::new(root.to_path_buf(), Some(agy_home.clone()), None);

    // 1. 保持乾淨的 zdoc 初始狀態應無子類群
    assert!(store.build_tree().zdoc_groups.is_empty());

    // 2. 手動建立 zdoc/A 類群與檔案
    let created_grp = store.create_folder("A", Some("zdoc"), None).unwrap();
    assert_eq!(created_grp.path, "zdoc/A");
    assert!(store.zdoc_root().join("A").is_dir());

    let create_file = store
        .create_file("zdoc/A/rust.md", "# Rust 記憶體模型\n\nOwnership 與 Borrowing。\n")
        .unwrap();
    assert!(create_file.ok);

    // 重複建立應報 AlreadyExists
    assert!(matches!(
        store.create_file("zdoc/A/rust.md", "dup"),
        Err(StaticStoreError::AlreadyExists(_))
    ));

    // 3. 讀取、修改、搜尋、重命名、刪除
    let file = store.read_file("zdoc/A/rust.md").unwrap();
    assert_eq!(file.title.as_deref(), Some("Rust 記憶體模型"));
    store
        .write_file("zdoc/A/rust.md", "# Rust Ownership\n\nLifetimes 核心。\n")
        .unwrap();

    let search = store.search_entries("Lifetimes", 10);
    assert_eq!(search.hits.len(), 1);
    assert_eq!(search.hits[0].match_type, "content");

    let rn = store.rename_entry("zdoc/A/rust.md", "ownership.md").unwrap();
    assert_eq!(rn.new_path, "zdoc/A/ownership.md");

    // 4. 從 zdoc/A 複製歸檔至 zdoc/B
    let copied_zdoc = store
        .copy_to_zdoc("zdoc/A/ownership.md", "zdoc/B", Some("copied-ownership.md"))
        .unwrap();
    assert_eq!(copied_zdoc.target_path, "zdoc/B/copied-ownership.md");
    assert!(store.zdoc_root().join("B/copied-ownership.md").is_file());

    // 5. 刪除 zdoc 檔案
    let del = store.delete_entry("zdoc/A/ownership.md").unwrap();
    assert!(del.ok);

    // 7. 路徑穿越與非法字元防護
    for bad in [
        "../secret.txt",
        "zdoc/A/../../secret.txt",
        "/etc/passwd",
        "zdoc/A/.hidden.md",
        "zdoc\\A\\rust.md",
        "zdoc/A/bad\0.md",
    ] {
        assert!(store.read_file(bad).is_err(), "危險路徑應被拒絕: {bad}");
        assert!(store.write_file(bad, "hack").is_err(), "危險寫入應被拒絕: {bad}");
    }
}

/// 測試 5：Google Drive 手動同步變更追蹤與 Antigravity 官方外掛指令生成
#[test]
fn test_gdrive_zdoc_sync_plan_and_mark_synced() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let zdoc_root = root.join("mock_agy/zdoc");

    fs::create_dir_all(zdoc_root.join("A")).unwrap();
    fs::create_dir_all(zdoc_root.join("B")).unwrap();
    fs::write(zdoc_root.join("A/note.md"), "# Note A").unwrap();
    fs::write(zdoc_root.join("B/spec.md"), "# Spec B").unwrap();

    // 1. 初始計畫應標記兩檔皆為 new
    let plan1 = build_sync_plan(root, &zdoc_root, None);
    assert_eq!(plan1.total_files, 2);
    assert_eq!(plan1.new_count, 2);
    assert_eq!(plan1.pending_count, 2);
    assert!(plan1.antigravity_prompt.contains("A/note.md"));
    assert!(plan1.antigravity_prompt.contains("Google Drive"));

    // 2. 更新目標資料夾名稱與 Folder ID
    let plan_cfg = update_sync_config(root, &zdoc_root, "my-zdoc", Some("folder-xyz"), None).unwrap();
    assert_eq!(plan_cfg.remote_folder_name, "my-zdoc");
    assert_eq!(plan_cfg.remote_folder_id.as_deref(), Some("folder-xyz"));
    assert!(plan_cfg.antigravity_prompt.contains("folder-xyz"));

    // 3. 僅標記 zdoc/A 為已同步
    let plan_a = mark_synced(root, &zdoc_root, Some(&["zdoc/A".to_string()]), None).unwrap();
    assert_eq!(plan_a.synced_count, 1);
    assert_eq!(plan_a.pending_count, 1);

    // 4. 修改 zdoc/A/note.md 後應轉為 modified
    fs::write(zdoc_root.join("A/note.md"), "# Note A updated content!").unwrap();
    let plan_mod = build_sync_plan(root, &zdoc_root, None);
    assert_eq!(plan_mod.modified_count, 1);
    assert_eq!(plan_mod.new_count, 1);
    assert_eq!(plan_mod.pending_count, 2);
}

/// 測試 6：Antigravity hooks.json 安裝與移除
#[test]
fn test_antigravity_hooks_installer() {
    let temp = TempDir::new().unwrap();
    let hooks_file = temp.path().join(".agents/hooks.json");

    fs::create_dir_all(hooks_file.parent().unwrap()).unwrap();
    fs::write(&hooks_file, r#"{"other-hook": {"enabled": true}}"#).unwrap();

    update_hooks_config_file(
        &hooks_file,
        ANTIGRAVITY_HOOK_KEY,
        &PathBuf::from("/usr/local/bin/nina-sui"),
        "http://127.0.0.1:4173",
    )
    .unwrap();

    assert!(is_hook_installed_in(&hooks_file, ANTIGRAVITY_HOOK_KEY));
    let raw = fs::read_to_string(&hooks_file).unwrap();
    assert!(raw.contains("other-hook"));
    assert!(raw.contains("hook-ingest"));

    assert!(remove_hooks_entry(&hooks_file, ANTIGRAVITY_HOOK_KEY).unwrap());
    assert!(!is_hook_installed_in(&hooks_file, ANTIGRAVITY_HOOK_KEY));
    assert!(fs::read_to_string(&hooks_file)
        .unwrap()
        .contains("other-hook"));
}

/// 測試 7：Antigravity transcript.jsonl 解析 — 驗證事件歷程已整合至任務步驟中
#[test]
fn test_antigravity_transcript_nested_step_events() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let conv_id = "33564c02-aaaa-bbbb-cccc-111122223333";
    let conv_dir = root.join("brain").join(conv_id);
    fs::create_dir_all(&conv_dir).unwrap();
    let artifact_path = conv_dir.join("report.md");
    fs::write(&artifact_path, "# Report\nOK").unwrap();

    let now = Utc::now();
    let ts1 = (now - chrono::Duration::seconds(5)).to_rfc3339();
    let ts2 = now.to_rfc3339();
    let steps_arg = serde_json::to_string(&json!([
        {"title": "分析專案結構", "status": "done"},
        {"title": "撰寫分析報告", "status": "in_progress"}
    ]))
    .unwrap();

    let jsonl = format!(
        "{}\n{}\n{}\n",
        json!({
            "step_index": 0,
            "type": "USER_INPUT",
            "status": "DONE",
            "created_at": ts1,
            "content": "<USER_REQUEST>\n分析 nina-sui 後端架構並產出報告\n</USER_REQUEST>"
        }),
        json!({
            "step_index": 1,
            "type": "PLANNER_RESPONSE",
            "status": "DONE",
            "created_at": ts2,
            "model": "gemini-4-neon-high",
            "thinking": "先更新進度焦點，再寫入報告檔案。",
            "tool_calls": [
                { "name": "update_focus", "args": { "focus": "\"撰寫架構報告中\"" } },
                { "name": "update_steps", "args": { "steps": steps_arg } },
                { "name": "write_file", "args": { "Path": format!("\"{}\"", artifact_path.display()) } }
            ]
        }),
        r#"{"partial_line_still_writing": true"#
    );

    let parsed = parse_transcript_jsonl(conv_id, Some(&conv_dir), &jsonl, now, Some(now), root);
    assert_eq!(parsed.summary.short_id, "33564c02");
    assert_eq!(parsed.summary.model, "Gemini 4 Neon");
    assert_eq!(parsed.detail.current_focus, "撰寫架構報告中");
    assert_eq!(parsed.detail.progress_percent, 75);
    assert_eq!(parsed.detail.captured_artifacts.len(), 1);
    assert_eq!(parsed.detail.captured_artifacts[0].path, "brain/33564c02/report.md");

    // 驗證事件歷程已整合掛載於各步驟底下
    assert_eq!(parsed.detail.steps.len(), 2);
    assert!(!parsed.detail.steps[0].events.is_empty());
    assert!(!parsed.detail.steps[1].events.is_empty());
    assert!(parsed.detail.steps[1].artifact_count >= 1);

    // LiveCaptureManager Hook + Demo
    let manager = LiveCaptureManager::new(root.to_path_buf(), Some(root.to_path_buf()));
    let mut rx = manager.subscribe();

    let s1 = manager.ingest_hook(json!({
        "hookEventName": "SessionStart",
        "conversationId": "conv-99887766-1111",
        "modelName": "gemini-4-neon-high",
        "lastUserInput": "整理靜態產出"
    }));
    assert!(s1.connected);
    assert!(rx.try_recv().is_ok());

    let demo = manager.trigger_demo();
    assert_eq!(demo.source, "demo");
    let demo_task = demo.current_task.unwrap();
    assert!(demo_task.steps.iter().any(|s| !s.events.is_empty()));
}

/// 測試 8：視窗化檔案系統目錄瀏覽與新建資料夾
#[test]
fn test_fs_browser_and_mkdir() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();

    fs::create_dir_all(root.join("alpha")).unwrap();
    fs::create_dir_all(root.join(".hidden_agy")).unwrap();
    fs::write(root.join("readme.txt"), "hi").unwrap();

    let zdoc_dir = root.join("alpha");
    let res_no_hidden = browse_directory(root, &zdoc_dir, None, None, false).unwrap();
    assert!(std::path::Path::new(&res_no_hidden.current_path).is_absolute());
    assert_eq!(res_no_hidden.entries.len(), 1);
    assert_eq!(res_no_hidden.entries[0].name, "alpha");

    let res_with_hidden = browse_directory(root, &zdoc_dir, None, None, true).unwrap();
    assert_eq!(res_with_hidden.entries.len(), 2);
    assert!(res_with_hidden
        .entries
        .iter()
        .any(|e| e.name == ".hidden_agy" && e.is_hidden));

    let mk = create_directory_at(&res_no_hidden.current_path, "irm_notes").unwrap();
    assert!(mk.ok);
    assert!(root.join("irm_notes").is_dir());

    assert!(create_directory_at(&res_no_hidden.current_path, "../escape").is_err());
}


/// 測試 9：zdoc 圖片與任意二進位檔案上傳、同名自動遞增與路徑安全防護
#[test]
fn test_zdoc_binary_image_upload_and_dedup() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let mock_agy = root.join("mock_agy");
    fs::create_dir_all(mock_agy.join("zdoc/A")).unwrap();

    let store = StaticStore::new(root.to_path_buf(), Some(mock_agy), None);
    let png_bytes: &[u8] = b"\x89PNG\r\n\x1a\nfake-png-body";

    let up1 = store
        .upload_binary_file("zdoc/A", "cover.png", png_bytes, false)
        .unwrap();
    assert_eq!(up1.path, "zdoc/A/cover.png");
    assert_eq!(up1.size, png_bytes.len() as u64);

    // 同名上傳自動順延為 cover-2.png
    let up2 = store
        .upload_binary_file("zdoc/A", "cover.png", png_bytes, false)
        .unwrap();
    assert_eq!(up2.path, "zdoc/A/cover-2.png");

    // 驗證可原樣讀回圖片位元組與正確 MIME
    let (raw, mime) = store.read_raw_file("zdoc/A/cover.png").unwrap();
    assert_eq!(raw, png_bytes);
    assert_eq!(mime, "image/png");

    // 驗證路徑穿越阻擋
    assert!(store
        .upload_binary_file("zdoc/A", "../evil.png", png_bytes, false)
        .is_err());
    assert!(store
        .upload_binary_file("zdoc", "root.png", png_bytes, false)
        .is_err());
}

/// 測試 10：Antigravity Google 帳號連線狀態偵測（未登入 / 空 active / 已登入）
#[test]
fn test_google_account_status_detection() {
    use nina_sui_cli::antigravity::check_google_account_status;

    // 1. 無 Antigravity 目錄
    let missing = check_google_account_status(None, false);
    assert!(!missing.connected);
    assert_eq!(missing.status, "antigravity_missing");

    // 2. 目錄存在但尚未登入任何 Google 帳號
    let temp = TempDir::new().unwrap();
    let agy = temp.path().join("antigravity");
    fs::create_dir_all(&agy).unwrap();

    let not_signed = check_google_account_status(Some(&agy), false);
    assert!(!not_signed.connected);
    assert_eq!(not_signed.status, "not_signed_in");

    // 3. google_accounts.json 明確 active 為空 -> 未登入
    fs::write(
        temp.path().join("google_accounts.json"),
        r#"{"active": "", "old": []}"#,
    )
    .unwrap();
    let empty_active = check_google_account_status(Some(&agy), false);
    assert!(!empty_active.connected);
    assert_eq!(empty_active.status, "not_signed_in");

    // 4. google_accounts.json 含有效帳號 -> 已連線
    fs::write(
        temp.path().join("google_accounts.json"),
        r#"{"active": "yan@example.com", "old": []}"#,
    )
    .unwrap();
    let connected = check_google_account_status(Some(&agy), false);
    assert!(connected.connected);
    assert_eq!(connected.status, "connected");
    assert_eq!(connected.account_email.as_deref(), Some("yan@example.com"));

    // 5. 無 google_accounts.json 但 user_settings.pb 含登入帳號 -> 仍可辨識 Email
    let temp2 = TempDir::new().unwrap();
    let agy2 = temp2.path().join("antigravity");
    fs::create_dir_all(&agy2).unwrap();
    fs::write(
        agy2.join("user_settings.pb"),
        b"\x0a\x12yan.dev@gmail.com\x12\x04test",
    )
    .unwrap();
    let from_pb = check_google_account_status(Some(&agy2), false);
    assert!(from_pb.connected);
    assert_eq!(from_pb.account_email.as_deref(), Some("yan.dev@gmail.com"));
    assert_eq!(from_pb.checked_source, "user_settings.pb");

    // 6. 驗證多任務並行 LiveCaptureSnapshot 支援同時追蹤多個 running 任務
    let live = nina_sui_cli::antigravity::LiveCaptureManager::new(
        temp2.path().to_path_buf(),
        Some(agy2),
    );
    let demo_snap = live.trigger_demo();
    assert_eq!(demo_snap.running_count, 2);
    assert_eq!(demo_snap.tasks.len(), 2);
}

/// 測試 11：通用月曆紀錄（三餐食物物件與 kcal、體重、固定任務進度、工作清單）與向後相容
#[test]
fn test_calendar_meals_and_weight_records() {
    use nina_sui_cli::calendar::{
        delete_day_record, get_month_records, upsert_day_record, FoodItem, MealEntry,
        RoutineTaskItem, UpsertDayRecordRequest, WorkSubtask, WorkTaskItem,
    };

    let temp = TempDir::new().unwrap();
    let root = temp.path();

    let saved = upsert_day_record(
        root,
        "2026-12-01",
        UpsertDayRecordRequest {
            breakfast: MealEntry {
                items: vec![
                    FoodItem {
                        id: "b1".to_string(),
                        name: "無糖豆漿".to_string(),
                        calories: Some(140),
                        note: None,
                    },
                    FoodItem {
                        id: "b2".to_string(),
                        name: "地瓜".to_string(),
                        calories: Some(160),
                        note: None,
                    },
                ],
                time: Some("08:00".to_string()),
                ..Default::default()
            },
            lunch: MealEntry {
                content: "雞胸便當".to_string(),
                calories: Some(550),
                time: Some("12:15".to_string()),
                items: vec![],
            },
            dinner: MealEntry {
                items: vec![FoodItem {
                    id: "d1".to_string(),
                    name: "烤魚沙拉".to_string(),
                    calories: Some(480),
                    note: None,
                }],
                time: Some("18:45".to_string()),
                ..Default::default()
            },
            snack: Some("黑咖啡".to_string()),
            weight_kg: Some(65.0),
            note: "散步 30 分鐘".to_string(),
            routine_tasks: vec![
                RoutineTaskItem {
                    id: "rt-1".to_string(),
                    template_id: Some("routine-water".to_string()),
                    title: "喝水 2000ml".to_string(),
                    category: Some("健康".to_string()),
                    done: true,
                },
                RoutineTaskItem {
                    id: "rt-2".to_string(),
                    template_id: None,
                    title: "伸展".to_string(),
                    category: None,
                    done: false,
                },
            ],
            work_tasks: vec![WorkTaskItem {
                id: "wk-1".to_string(),
                title: "完成通用月曆改造".to_string(),
                done: true,
                priority: "high".to_string(),
                estimated_minutes: Some(90),
                definition_of_done: "前後端建置與測試通過".to_string(),
                subtasks: vec![WorkSubtask {
                    id: "s1".to_string(),
                    title: "新增 FoodItem 物件".to_string(),
                    done: true,
                    completed_at: Some("2026-12-01".to_string()),
                }],
                grill_summary: Some("經 Grill-Me 釐清".to_string()),
                grill_transcript: vec![],
                jira_key: None,
                jira_status: None,
                relations: vec![],
                created_at: String::new(),
            }],
            work_relation: String::new(),
        },
    )
    .unwrap();
    assert_eq!(saved.breakfast.items.len(), 2);
    assert_eq!(saved.lunch.items.len(), 1); // legacy content migrated
    assert_eq!(saved.total_calories(), 1330);

    // 不合法日期與體重應回傳錯誤
    assert!(upsert_day_record(
        root,
        "2026-99-99",
        UpsertDayRecordRequest {
            weight_kg: Some(64.0),
            ..Default::default()
        }
    )
    .is_err());

    let month = get_month_records(root, Some("2026-12")).unwrap();
    assert_eq!(month.summary.recorded_days, 1);
    assert_eq!(month.summary.complete_meal_days, 1);
    assert_eq!(month.summary.latest_weight_kg, Some(65.0));
    assert_eq!(month.summary.routine_completion_rate, Some(50.0));
    assert_eq!(month.summary.work_completion_rate, Some(100.0));

    assert!(delete_day_record(root, "2026-12-01").unwrap());
    let after = get_month_records(root, Some("2026-12")).unwrap();
    assert_eq!(after.summary.recorded_days, 0);
}

/// 測試 11b：皮克敏最新資訊（當月活動、活動香菇、5 Layer 飾品排行）載入與儲存
#[test]
fn test_pikmin_hub_events_mushrooms_and_layer1_top10() {
    use nina_sui_cli::pikmin::{load_pikmin_data, reset_pikmin_data, save_pikmin_data};

    let temp = TempDir::new().unwrap();
    let root = temp.path();

    let mut data = load_pikmin_data(root);
    assert_eq!(data.month, "2026-12");
    assert_eq!(data.decor_layers.len(), 1);
    assert_eq!(data.decor_layers[0].layer, 1);
    assert_eq!(data.decor_layers[0].items.len(), 10);
    assert!(!data.monthly_boost_pikmin.is_empty());
    assert!(!data.events.is_empty());
    assert!(!data.event_mushrooms.is_empty());

    data.decor_layers[0].items[0].owned = true;
    let saved = save_pikmin_data(root, data).unwrap();
    assert!(saved.decor_layers[0].items[0].owned);

    let reset = reset_pikmin_data(root).unwrap();
    assert!(!reset.decor_layers[0].items[0].owned);
}

/// 測試 11c：真實 Axum Router 驗證（PUT /api/calendar/:date、Jira config/drafts、404 API）
#[tokio::test]
async fn test_http_router_calendar_save_and_jira_endpoints() {
    use axum::body::Body;
    use axum::http::{Method, Request};
    use http_body_util::BodyExt;
    use nina_sui_cli::server::build_router;
    use serde_json::{json, Value};
    use tower_service::Service;

    async fn send_json(
        app: &mut axum::Router,
        method: Method,
        uri: &str,
        body: Option<Value>,
    ) -> (u16, Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        let req = if let Some(payload) = body {
            builder = builder.header("content-type", "application/json");
            builder
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap()
        } else {
            builder.body(Body::empty()).unwrap()
        };
        let resp = app.call(req).await.unwrap();
        let status = resp.status().as_u16();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let val = serde_json::from_slice::<Value>(&bytes).unwrap_or(json!({}));
        (status, val)
    }

    let temp = TempDir::new().unwrap();
    let root = temp.path();
    std::env::set_var("NINA_SUI_DISABLE_AGY", "1");
    let (mut app, _state) = build_router(root, None, None, false);

    // 1. PUT /api/calendar/2026-12-02 必須真正寫入 calendar.json 並回傳 JSON
    let (status, saved) = send_json(
        &mut app,
        Method::PUT,
        "/api/calendar/2026-12-02",
        Some(json!({
            "breakfast": {
                "items": [{ "id": "f1", "name": "水煮蛋", "calories": 140 }],
                "time": "08:30"
            },
            "lunch": { "items": [], "time": null },
            "dinner": { "items": [], "time": null },
            "snack": null,
            "weightKg": 64.2,
            "note": "",
            "routineTasks": [{ "id": "rt1", "title": "喝水", "done": true }],
            "workTasks": []
        })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(saved["date"], "2026-12-02");
    assert_eq!(saved["weightKg"], 64.2);
    assert!(root.join(".nina-sui/calendar.json").is_file());

    // 2. GET /api/calendar?month=2026-12 可讀回剛剛儲存的紀錄
    let (status, month) = send_json(&mut app, Method::GET, "/api/calendar?month=2026-12", None).await;
    assert_eq!(status, 200);
    assert_eq!(month["records"]["2026-12-02"]["breakfast"]["items"][0]["name"], "水煮蛋");

    // 3. DELETE /api/calendar/2026-12-02 可刪除
    let (status, del_json) = send_json(&mut app, Method::DELETE, "/api/calendar/2026-12-02", None).await;
    assert_eq!(status, 200);
    assert_eq!(del_json["deleted"], true);

    // 4. Jira 設定與草稿 HTTP 路由端對端驗證
    let (status, jira_cfg_val) = send_json(
        &mut app,
        Method::PUT,
        "/api/jira/config",
        Some(json!({
            "baseUrl": "https://jira.company.local",
            "authMode": "pat",
            "secret": "pat-test-9999",
            "ignoreTlsErrors": true,
            "apiVersion": "2"
        })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(jira_cfg_val["configured"], true);
    assert_eq!(jira_cfg_val["hasSecret"], true);

    let (status, draft_val) = send_json(
        &mut app,
        Method::PUT,
        "/api/jira/drafts/ENG-108",
        Some(json!({ "content": "## 今日進度\n- 已驗證 API" })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(draft_val["key"], "ENG-108");

    // 5. 未匹配的 /api/* 必須回傳 404 JSON，不可靜默回傳 index.html
    let (status, _) = send_json(&mut app, Method::GET, "/api/does-not-exist", None).await;
    assert_eq!(status, 404);
}

/// 測試 11d：Google Calendar 整合／待同步與回寫、brain & conversations 批量刪除、MCP 狀態、Gemini Token 倒數與盈餘 API
#[tokio::test]
async fn test_gcal_batch_delete_gdrive_auth_and_token_quota_http() {
    use axum::body::Body;
    use axum::http::{Method, Request};
    use http_body_util::BodyExt;
    use nina_sui_cli::server::build_router;
    use serde_json::{json, Value};
    use tower_service::Service;

    async fn send_json(
        app: &mut axum::Router,
        method: Method,
        uri: &str,
        body: Option<Value>,
    ) -> (u16, Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        let req = if let Some(payload) = body {
            builder = builder.header("content-type", "application/json");
            builder
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap()
        } else {
            builder.body(Body::empty()).unwrap()
        };
        let resp = app.call(req).await.unwrap();
        let status = resp.status().as_u16();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let val = serde_json::from_slice::<Value>(&bytes).unwrap_or(json!({}));
        (status, val)
    }

    let temp = TempDir::new().unwrap();
    let root = temp.path();
    let agy = root.join("mock_antigravity");
    fs::create_dir_all(agy.join("brain/conv-a/.system_generated/logs")).unwrap();
    fs::create_dir_all(agy.join("brain/conv-b")).unwrap();
    fs::create_dir_all(agy.join("conversations")).unwrap();
    fs::write(agy.join("brain/conv-a/report.md"), "# Report A").unwrap();
    fs::write(agy.join("brain/conv-b/notes.md"), "# Notes B").unwrap();
    fs::write(agy.join("conversations/conv-a.pb"), b"dummy").unwrap();

    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    fs::write(
        agy.join("brain/conv-a/.system_generated/logs/transcript.jsonl"),
        format!(
            "{{\"created_at\":\"{today}T03:00:00Z\",\"model\":\"gemini-2.5-pro\",\"input_tokens\":50000,\"cache_read_tokens\":25000,\"output_tokens\":10000}}\n"
        ),
    )
    .unwrap();

    let (mut app, _state) = build_router(root, Some(agy.clone()), None, false);

    // 1. Gemini Token 盈餘統計、倒數欄位與上限／刷新週期設定
    let (status, quota) = send_json(&mut app, Method::GET, "/api/gemini/token-quota", None).await;
    assert_eq!(status, 200);
    assert_eq!(quota["scannedSessions"], 1);
    assert_eq!(quota["today"]["billedTokens"], 60_000);
    assert_eq!(quota["config"]["refreshIntervalSec"], 60);
    assert!(quota["nextDailyResetAt"].as_str().unwrap().contains('T'));
    assert!(quota["nextMonthlyResetAt"].as_str().unwrap().contains('T'));

    let (status, updated_quota) = send_json(
        &mut app,
        Method::PUT,
        "/api/gemini/token-quota/config",
        Some(json!({
            "dailyTokenLimit": 100000,
            "monthlyTokenLimit": 1000000,
            "contextWindowLimit": 1000000,
            "refreshIntervalSec": 45
        })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(updated_quota["dailyRemainingTokens"], 40_000);
    assert_eq!(updated_quota["dailyRemainingPercent"], 40.0);
    assert_eq!(updated_quota["config"]["refreshIntervalSec"], 45);

    // 2. Google Calendar 專屬 3 分類 + 新增行程 + 待同步清單與遠端回寫
    let (status, _) = send_json(
        &mut app,
        Method::PUT,
        "/api/calendar/2026-12-02",
        Some(json!({
            "breakfast": {
                "items": [{ "id": "f1", "name": "黑咖啡", "calories": 10 }],
                "time": "08:00"
            },
            "lunch": { "items": [], "time": null },
            "dinner": { "items": [], "time": null },
            "weightKg": 64.5,
            "routineTasks": [{ "id": "rt1", "title": "喝水", "done": true }],
            "workTasks": [{ "id": "wk1", "title": "整合 MCP", "done": false, "priority": "high" }]
        })),
    )
    .await;
    assert_eq!(status, 200);

    let (status, pending) =
        send_json(&mut app, Method::GET, "/api/gcal/pending?month=2026-12", None).await;
    assert_eq!(status, 200);
    assert_eq!(pending["pendingDayCount"], 1);
    assert_eq!(pending["pendingDailyEvents"].as_array().unwrap().len(), 3);
    assert!(pending["categories"].as_array().unwrap().len() >= 3);

    let (status, cat_res) = send_json(
        &mut app,
        Method::POST,
        "/api/gcal/categories",
        Some(json!({
            "summary": "運動計畫",
            "color": "#0b8043",
            "visible": true
        })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(cat_res["ok"], true);

    let (status, ev_res) = send_json(
        &mut app,
        Method::POST,
        "/api/gcal/events",
        Some(json!({
            "calendarId": "nina-work",
            "summary": "Sprint Planning",
            "date": "2026-12-02",
            "startTime": "10:00",
            "endTime": "11:00",
            "allDay": false
        })),
    )
    .await;
    assert_eq!(status, 201);
    let ev_id = ev_res["id"].as_str().unwrap().to_string();

    let (status, gcal_month) =
        send_json(&mut app, Method::GET, "/api/gcal?month=2026-12", None).await;
    assert_eq!(status, 200);
    // 自動建立的 nina-routine + nina-work 兩筆單日事件 + 1 筆手動事件 = 3 筆
    assert_eq!(gcal_month["events"].as_array().unwrap().len(), 3);

    let (status, applied) = send_json(
        &mut app,
        Method::POST,
        "/api/gcal/apply-sync",
        Some(json!({
            "syncedAccount": "yan@example.com",
            "syncedDates": ["2026-12-02"],
            "events": [{
                "id": "g-ev-100",
                "remoteEventId": "g-ev-100",
                "calendarId": "primary",
                "summary": "遠端行事曆測試",
                "date": "2026-12-03",
                "allDay": true,
                "source": "gcal_plugin",
                "synced": true
            }]
        })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(applied["ok"], true);
    assert_eq!(applied["markedDates"], 1);
    assert!(applied["eventsStored"].as_u64().unwrap() >= 1);

    let (status, del_ev) = send_json(
        &mut app,
        Method::DELETE,
        &format!("/api/gcal/events/{ev_id}"),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(del_ev["deleted"], true);

    // 3. MCP 狀態端點存在，且舊的手動直連 OAuth 端點已移除（404）
    let (status, mcp_status) = send_json(&mut app, Method::GET, "/api/mcp/status", None).await;
    assert_eq!(status, 200);
    assert_eq!(mcp_status["serverName"], "nina-sui");

    let (status, _) = send_json(
        &mut app,
        Method::PUT,
        "/api/gdrive/auth",
        Some(json!({ "accessToken": "should-not-exist" })),
    )
    .await;
    assert_eq!(status, 404);

    // 4. 透過 /api/static/tree 驗證不再出現 brain 與 conversations，且 batch-delete 禁止刪除 zdoc
    let (status, tree) = send_json(&mut app, Method::GET, "/api/static/tree", None).await;
    assert_eq!(status, 200);
    let roots = tree["roots"].as_array().unwrap();
    assert!(!roots.iter().any(|n| n["groupId"] == "brain" || n["groupId"] == "conversations"));

    let (status, batch_res) = send_json(
        &mut app,
        Method::POST,
        "/api/static/batch-delete",
        Some(json!({
            "paths": [
                "zdoc/should-be-blocked"
            ]
        })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(batch_res["deletedCount"], 0);
    assert_eq!(batch_res["failedCount"], 1);
}


/// 測試 12：多主機 SSH 遠端知識目錄連線、命令注入防護、目錄掃描、Markdown 與二進位圖片讀取
#[tokio::test]
async fn test_ssh_remote_sources_end_to_end() {
    use nina_sui_cli::remote_sources::{
        posix_shell_escape, remote_dir_shell_expr, RemoteSourceInput, RemoteSourceManager,
    };
    use std::os::unix::fs::PermissionsExt;

    let temp = TempDir::new().unwrap();
    let root = temp.path();

    // 建立兩台模擬遠端電腦的知識目錄
    let remote_host_a = root.join("remote_host_a/docs");
    let remote_host_b = root.join("remote_host_b/kb");
    fs::create_dir_all(remote_host_a.join("guides")).unwrap();
    fs::create_dir_all(remote_host_a.join(".git")).unwrap();
    fs::create_dir_all(&remote_host_b).unwrap();

    fs::write(
        remote_host_a.join("guides/intro.md"),
        "# Remote Intro\nHello over SSH!",
    )
    .unwrap();
    let png_bytes: &[u8] = b"\x89PNG\r\n\x1a\nssh-image-bytes";
    fs::write(remote_host_a.join("guides/arch.png"), png_bytes).unwrap();
    fs::write(remote_host_a.join(".git/config"), "[core]\n").unwrap(); // 隱藏目錄必須被略過
    fs::write(remote_host_b.join("ops note.md"), "# Ops Note\nServer B").unwrap();

    // 建立可執行模擬 ssh 腳本：驗證 -- <dest> <remote_cmd> 介面並在本地執行該遠端 shell 命令
    let mock_ssh = root.join("mock_ssh.sh");
    fs::write(
        &mock_ssh,
        "#!/bin/sh\n\
         while [ \"$#\" -gt 0 ]; do\n\
           if [ \"$1\" = \"--\" ]; then shift; break; fi\n\
           shift\n\
         done\n\
         DEST=\"$1\"\n\
         shift\n\
         CMD=\"$1\"\n\
         exec /bin/sh -c \"$CMD\"\n",
    )
    .unwrap();
    let mut perms = fs::metadata(&mock_ssh).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&mock_ssh, perms).unwrap();

    // 驗證 POSIX shell 跳脫與 ~ 展開
    assert_eq!(posix_shell_escape("a'b"), "'a'\\''b'");
    assert_eq!(remote_dir_shell_expr("~/zdoc"), "\"$HOME\"/'zdoc'");

    let mgr = RemoteSourceManager::with_ssh_binary(root.to_path_buf(), mock_ssh);

    // 1. 驗證防命令注入：不合法的主機與帳號必須被拒絕
    assert!(mgr
        .add_source(RemoteSourceInput {
            id: None,
            name: "Bad Host".to_string(),
            host: "127.0.0.1; rm -rf /".to_string(),
            port: 22,
            username: None,
            remote_path: "/tmp".to_string(),
            identity_file: None,
            enabled: true,
        })
        .is_err());
    assert!(mgr
        .add_source(RemoteSourceInput {
            id: None,
            name: "Option Inject".to_string(),
            host: "-oProxyCommand=evil".to_string(),
            port: 22,
            username: None,
            remote_path: "/tmp".to_string(),
            identity_file: None,
            enabled: true,
        })
        .is_err());

    // 2. 加入兩台獨立 SSH 遠端主機
    let s1 = mgr
        .add_source(RemoteSourceInput {
            id: None,
            name: "Server Alpha".to_string(),
            host: "alpha.internal".to_string(),
            port: 2222,
            username: Some("yan".to_string()),
            remote_path: remote_host_a.to_string_lossy().to_string(),
            identity_file: None,
            enabled: true,
        })
        .unwrap();
    assert_eq!(s1.kind, "ssh");
    assert_eq!(s1.port, 2222);

    let s2 = mgr
        .add_source(RemoteSourceInput {
            id: None,
            name: "Server Beta".to_string(),
            host: "beta.internal".to_string(),
            port: 22,
            username: None,
            remote_path: remote_host_b.to_string_lossy().to_string(),
            identity_file: None,
            enabled: true,
        })
        .unwrap();

    // 3. 測試連線驗證
    let test_ok = mgr
        .test_connection(RemoteSourceInput {
            id: Some(s1.id.clone()),
            name: "Server Alpha".to_string(),
            host: "alpha.internal".to_string(),
            port: 2222,
            username: Some("yan".to_string()),
            remote_path: remote_host_a.to_string_lossy().to_string(),
            identity_file: None,
            enabled: true,
        })
        .await;
    assert!(test_ok.ok, "SSH test failed: {}", test_ok.message);
    assert_eq!(test_ok.file_count, 2); // intro.md + arch.png (.git/config excluded)

    // 4. 並行掃描多台 SSH 主機目錄（純粹呈現使用者選定的目錄層級，不再出現 conversations / brain）
    let bundle = mgr.fetch_tree_bundle(true).await;
    assert_eq!(bundle.groups.len(), 2);
    assert_eq!(bundle.roots.len(), 2);
    assert_eq!(bundle.total_files, 3); // 2 from Alpha + 1 from Beta
    assert!(bundle.sources.iter().all(|s| s.connected));
    let alpha_root = &bundle.roots[0];
    assert!(!alpha_root.children.iter().any(|c| c.name == "conversations" || c.name == "brain"));
    assert!(alpha_root.children.iter().any(|c| c.name == "guides"));

    // 4b. 驗證 SSH 遠端目錄視窗化瀏覽 browse_remote_dir
    let browsed = mgr
        .browse_remote_dir(nina_sui_cli::remote_sources::RemoteBrowseRequest {
            source_id: Some(s1.id.clone()),
            host: None,
            port: 22,
            username: None,
            identity_file: None,
            path: None,
            show_hidden: false,
        })
        .await
        .unwrap();
    assert!(browsed.entries.iter().any(|e| e.name == "guides"));
    assert!(!browsed.entries.iter().any(|e| e.name == "conversations" || e.name == "brain"));

    // 5. 讀取遠端 Markdown（含空白檔名）與遠端 PNG 二進位圖片（支援可編輯）
    let f_md = mgr
        .read_file(&format!("remote/{}/guides/intro.md", s1.id))
        .await
        .unwrap();
    assert!(f_md.editable);
    assert_eq!(f_md.title.as_deref(), Some("Remote Intro"));
    assert!(f_md.content.unwrap().contains("Hello over SSH!"));

    let f_space = mgr
        .read_file(&format!("remote/{}/ops note.md", s2.id))
        .await
        .unwrap();
    assert_eq!(f_space.title.as_deref(), Some("Ops Note"));

    let (raw_img, mime, fname) = mgr
        .read_raw(&format!("remote/{}/guides/arch.png", s1.id))
        .await
        .unwrap();
    assert_eq!(raw_img, png_bytes);
    assert_eq!(mime, "image/png");
    assert_eq!(fname, "arch.png");

    // 5b. 遠端 SSH 完整新增／編輯／上傳／重命名／刪除（在選定目錄底下操作）
    fs::create_dir_all(remote_host_a.join("zdoc")).unwrap();
    let created_dir = mgr
        .create_folder("notes", &format!("remote/{}/zdoc", s1.id))
        .await
        .unwrap();
    assert_eq!(created_dir.path, format!("remote/{}/zdoc/notes", s1.id));
    assert!(remote_host_a.join("zdoc/notes").is_dir());

    let created_f = mgr
        .create_file(
            &format!("remote/{}/zdoc/notes/hello.md", s1.id),
            "# Hello Remote",
        )
        .await
        .unwrap();
    assert!(created_f.ok);
    assert_eq!(
        fs::read_to_string(remote_host_a.join("zdoc/notes/hello.md")).unwrap(),
        "# Hello Remote"
    );

    mgr.write_file(
        &format!("remote/{}/zdoc/notes/hello.md", s1.id),
        "# Updated Remote",
    )
    .await
    .unwrap();
    assert_eq!(
        fs::read_to_string(remote_host_a.join("zdoc/notes/hello.md")).unwrap(),
        "# Updated Remote"
    );

    let up_bin = mgr
        .upload_binary_file(
            &format!("remote/{}/zdoc/notes", s1.id),
            "pic.png",
            png_bytes,
            false,
        )
        .await
        .unwrap();
    assert_eq!(up_bin.path, format!("remote/{}/zdoc/notes/pic.png", s1.id));
    assert_eq!(fs::read(remote_host_a.join("zdoc/notes/pic.png")).unwrap(), png_bytes);

    let renamed = mgr
        .rename_entry(
            &format!("remote/{}/zdoc/notes/hello.md", s1.id),
            "hello-v2.md",
        )
        .await
        .unwrap();
    assert_eq!(renamed.name, "hello-v2.md");
    assert!(remote_host_a.join("zdoc/notes/hello-v2.md").is_file());

    mgr.delete_entry(&format!("remote/{}/zdoc/notes/hello-v2.md", s1.id))
        .await
        .unwrap();
    assert!(!remote_host_a.join("zdoc/notes/hello-v2.md").exists());

    // 禁止刪除頂層 zdoc 根目錄本身
    assert!(mgr
        .delete_entry(&format!("remote/{}/zdoc", s1.id))
        .await
        .is_err());

    // 批量刪除遠端 brain 與 conversations 子項目
    fs::create_dir_all(remote_host_a.join("brain/sess-1")).unwrap();
    fs::write(remote_host_a.join("brain/sess-1/out.md"), "ok").unwrap();
    fs::create_dir_all(remote_host_a.join("conversations")).unwrap();
    fs::write(remote_host_a.join("conversations/c1.pb"), b"conv").unwrap();

    let batch = mgr
        .batch_delete_entries(&[
            format!("remote/{}/brain/sess-1", s1.id),
            format!("remote/{}/conversations/c1.pb", s1.id),
            format!("remote/{}/zdoc/notes", s1.id),
        ])
        .await;
    assert_eq!(batch.deleted_count, 2);
    assert_eq!(batch.failed_count, 1);
    assert!(!remote_host_a.join("brain/sess-1").exists());
    assert!(!remote_host_a.join("conversations/c1.pb").exists());
    assert!(remote_host_a.join("zdoc/notes").is_dir());

    // 6. 驗證路徑穿越阻擋、搜尋快取與刪除
    assert!(mgr
        .read_file(&format!("remote/{}/../etc/passwd", s1.id))
        .await
        .is_err());

    let _ = mgr.fetch_tree_bundle(true).await;
    let hits = mgr.search_cached("intro", 10);
    assert_eq!(hits.len(), 1);

    assert!(mgr.delete_source(&s2.id).unwrap());
    assert_eq!(mgr.list_public().len(), 1);
}

#[cfg(unix)]
#[tokio::test]
async fn test_remote_zdoc_not_truncated_by_brain_and_expanded_in_outline() {
    use nina_sui_cli::remote_sources::{RemoteSourceInput, RemoteSourceManager};
    use std::os::unix::fs::PermissionsExt;

    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let repo_root = root.join("repo");
    fs::create_dir_all(&repo_root).unwrap();

    // 模擬遠端 ~/.gemini/antigravity：brain/ 有 460 檔 + code_tracker 雜項 + zdoc/alpha & zdoc/beta
    let remote_agy = root.join("remote_agy");
    fs::create_dir_all(remote_agy.join("brain/session-huge")).unwrap();
    for idx in 0..460 {
        fs::write(
            remote_agy.join(format!("brain/session-huge/file_{idx:04}.md")),
            "brain artifact",
        )
        .unwrap();
    }
    fs::create_dir_all(remote_agy.join("code_tracker/noisy")).unwrap();
    fs::write(remote_agy.join("code_tracker/noisy/junk.txt"), "ignore me").unwrap();
    fs::create_dir_all(remote_agy.join("skills/custom-skill")).unwrap();
    fs::write(remote_agy.join("skills/custom-skill/SKILL.md"), "outside zdoc").unwrap();
    fs::write(remote_agy.join("mcp_config.json"), "{}").unwrap();
    fs::write(remote_agy.join("user_settings.pb"), "binary").unwrap();

    fs::create_dir_all(remote_agy.join("zdoc/alpha")).unwrap();
    fs::create_dir_all(remote_agy.join("zdoc/beta")).unwrap();
    fs::write(remote_agy.join("zdoc/alpha/spec.md"), "# Alpha Spec\nContent").unwrap();
    fs::write(remote_agy.join("zdoc/beta/notes.md"), "# Beta Notes\nContent").unwrap();

    let mock_ssh = root.join("mock-ssh-zdoc.sh");
    let script = r#"#!/bin/sh
while [ "$#" -gt 0 ]; do
  if [ "$1" = "--" ]; then
    shift
    break
  fi
  shift
done
DEST="$1"
CMD="$2"
/bin/sh -c "$CMD"
"#;
    fs::write(&mock_ssh, script).unwrap();
    fs::set_permissions(&mock_ssh, fs::Permissions::from_mode(0o755)).unwrap();

    let mgr = RemoteSourceManager::with_ssh_binary(repo_root, mock_ssh);
    let src = mgr
        .add_source(RemoteSourceInput {
            id: None,
            name: "150server".to_string(),
            host: "10.10.41.150".to_string(),
            port: 22,
            username: Some("andyliu".to_string()),
            remote_path: remote_agy.to_string_lossy().to_string(),
            identity_file: None,
            enabled: true,
        })
        .unwrap();

    let bundle = mgr.fetch_tree_bundle(true).await;
    assert_eq!(bundle.roots.len(), 1);
    let r = &bundle.roots[0];
    // 遠端已徹底移除 conversations 與 brain，保留使用者選定目錄下的一般資料夾（如 zdoc）且不被 460 個 brain 檔截斷
    assert!(!r.children.iter().any(|c| c.name == "conversations" || c.name == "brain"));
    let r_zdoc = r
        .children
        .iter()
        .find(|c| c.name == "zdoc")
        .expect("must have zdoc folder");
    assert_eq!(r_zdoc.file_count, 2, "zdoc files must NOT be truncated by 460 brain files");
    assert!(
        !r.children.iter().any(|c| c.name == "code_tracker"),
        "Antigravity internal code_tracker must be pruned"
    );

    // 驗證書本目錄大綱呈現遠端 zdoc 章節且無 conversations/brain
    let (_groups, chapters) = mgr.build_outline_chapters(1).await;
    assert!(!chapters.iter().any(|ch| ch.title.contains("conversations") || ch.title.contains("brain")));
    let zdoc_ch = chapters
        .iter()
        .find(|ch| ch.title == "zdoc")
        .expect("must have remote zdoc chapter");
    assert_eq!(zdoc_ch.id, format!("remote-dir-remote/{}/zdoc", src.id));
    assert_eq!(zdoc_ch.sub_chapters.len(), 2);
}

/// 測試 14：工作清單嚴格同步（僅保留 IEINBUIS-* 且 In Progress，濾除非目標前綴與 Done）
#[test]
fn test_jira_work_sync_and_done_completion() {
    use nina_sui_cli::calendar::{get_month_records, sync_jira_issues_to_day};
    use nina_sui_cli::jira::{JiraIssueSummary, JiraRelatedIssue, JiraSubtaskItem};

    let temp = TempDir::new().unwrap();
    let root = temp.path();

    let in_progress_card = JiraIssueSummary {
        key: "IEINBUIS-2099".to_string(),
        summary: "[Feature] 加強 Error handle 機制".to_string(),
        status: "In Progress".to_string(),
        status_category: "indeterminate".to_string(),
        priority: "High".to_string(),
        issue_type: "Task".to_string(),
        assignee: Some("Yan".to_string()),
        reporter: Some("Yan".to_string()),
        labels: vec!["linux".to_string()],
        updated: "2026-12-07T08:00:00Z".to_string(),
        created: "2026-12-07T07:00:00Z".to_string(),
        description: "詳細說明".to_string(),
        comment_count: 0,
        browse_url: "https://jira.example.com/browse/IEINBUIS-2099".to_string(),
        related_issues: vec![JiraRelatedIssue {
            key: "IEINBUIS-1171".to_string(),
            summary: "[Feature] Linux iSMM+".to_string(),
            link_type: "Parent".to_string(),
        }],
        subtasks: vec![
            JiraSubtaskItem {
                id: "sub-desc-1".to_string(),
                title: "設計錯誤碼對照表".to_string(),
                done: true,
                source: "description".to_string(),
                key: None,
                completed_at: Some("2026-12-07".to_string()),
            },
            JiraSubtaskItem {
                id: "sub-desc-2".to_string(),
                title: "撰寫單元測試".to_string(),
                done: false,
                source: "description".to_string(),
                key: None,
                completed_at: None,
            },
        ],
    };

    let other_proj_card = JiraIssueSummary {
        key: "OTHER-88".to_string(),
        summary: "其他專案進行中卡片".to_string(),
        status: "In Progress".to_string(),
        status_category: "indeterminate".to_string(),
        priority: "Medium".to_string(),
        issue_type: "Task".to_string(),
        assignee: Some("Yan".to_string()),
        reporter: None,
        labels: vec![],
        updated: "2026-12-07T08:00:00Z".to_string(),
        created: "2026-12-07T07:00:00Z".to_string(),
        description: String::new(),
        comment_count: 0,
        browse_url: "https://jira.example.com/browse/OTHER-88".to_string(),
        related_issues: vec![],
        subtasks: vec![],
    };

    let todo_card = JiraIssueSummary {
        key: "IEINBUIS-2100".to_string(),
        summary: "尚未開始的待辦卡".to_string(),
        status: "To Do".to_string(),
        status_category: "new".to_string(),
        priority: "Medium".to_string(),
        issue_type: "Task".to_string(),
        assignee: Some("Yan".to_string()),
        reporter: None,
        labels: vec![],
        updated: "2026-12-07T08:00:00Z".to_string(),
        created: "2026-12-07T07:00:00Z".to_string(),
        description: String::new(),
        comment_count: 0,
        browse_url: "https://jira.example.com/browse/IEINBUIS-2100".to_string(),
        related_issues: vec![],
        subtasks: vec![],
    };

    let res1 = sync_jira_issues_to_day(
        root,
        "2026-12-07",
        &[in_progress_card.clone(), other_proj_card, todo_card],
    )
    .unwrap();
    assert!(res1.synced);
    assert_eq!(res1.added_count, 1, "僅 IEINBUIS-* 且 In Progress 卡應加入每日工作清單");
    assert_eq!(res1.in_progress_total, 1);

    let month1 = get_month_records(root, Some("2026-12")).unwrap();
    let rec1 = month1.records.get("2026-12-07").unwrap();
    assert_eq!(rec1.work_tasks.len(), 1);
    assert_eq!(
        rec1.work_tasks[0].jira_key.as_deref(),
        Some("IEINBUIS-2099")
    );
    assert!(!rec1.work_tasks[0].done);
    assert_eq!(rec1.work_tasks[0].subtasks.len(), 2, "Jira Sub-tasks（含已完成項目）仍保留於資料模型");
    assert!(rec1.work_tasks[0].subtasks[0].done);
    // 算法 A（二元狀態判定，不計子任務權重）：進行中 = 0%
    assert_eq!(month1.summary.work_completion_rate, Some(0.0));
    assert!(
        rec1.work_relation.contains("[IEINBUIS-1171]"),
        "Jira 關聯卡應自動帶入 work_relation: {}",
        rec1.work_relation
    );

    // 卡片狀態改為 Done 後再次同步，應保留於當日快照並標記 done=true（供區間進度報告使用）
    let mut done_card = in_progress_card;
    done_card.status = "Done".to_string();
    done_card.status_category = "done".to_string();

    let res2 = sync_jira_issues_to_day(root, "2026-12-07", &[done_card]).unwrap();
    assert_eq!(res2.added_count, 0);
    assert_eq!(res2.completed_count, 1);

    let month2 = get_month_records(root, Some("2026-12")).unwrap();
    let rec2 = month2.records.get("2026-12-07").unwrap();
    assert_eq!(
        rec2.work_tasks.len(),
        1,
        "當日已完成的 IEINBUIS-* 卡片應保留於當日快照中"
    );
    assert!(rec2.work_tasks[0].done);
    assert_eq!(rec2.work_tasks[0].jira_status.as_deref(), Some("Done"));
    assert_eq!(month2.summary.work_completion_rate, Some(100.0));

    // 驗證自動建立單日事件（nina-sui · 工作清單）與區間進度報告彙整
    let gcal = nina_sui_cli::gcal::get_gcal_month(root, Some("2026-12"));
    assert!(
        gcal.events.iter().any(|e| e.id == "nina-work-2026-12-07"),
        "同步工作清單後應自動建立單日 nina-sui 工作清單事件"
    );
    let report = nina_sui_cli::calendar::build_calendar_interval_report(
        root,
        "2026-12-01",
        "2026-12-31",
    )
    .unwrap();
    assert_eq!(report.completed_tasks.len(), 1);
    assert_eq!(report.completed_tasks[0].key, "IEINBUIS-2099");
    assert!(report.markdown.contains("IEINBUIS-2099"));
}

/// 測試 15：月曆標籤可新增與刪除（且一鍵更新 Google 月曆同步後已刪除標籤如 123／家庭絕不復活）
#[test]
fn test_gcal_category_add_and_delete_persistence() {
    use nina_sui_cli::gcal::{
        apply_remote_calendar_sync, delete_gcal_category, get_gcal_month, upsert_gcal_category,
        ApplyRemoteGCalSyncRequest, GCalCategory, GCalEvent, UpsertGCalCategoryRequest,
        CAT_NINA_BASIC, CAT_NINA_ROUTINE, CAT_NINA_WORK,
    };

    let temp = TempDir::new().unwrap();
    let root = temp.path();

    let initial = get_gcal_month(root, Some("2026-12")).categories;
    assert!(initial.iter().any(|c| c.id == "primary"));
    assert!(initial.iter().any(|c| c.id == CAT_NINA_ROUTINE));
    assert!(initial.iter().any(|c| c.id == CAT_NINA_WORK));
    assert!(!initial.iter().any(|c| c.id == CAT_NINA_BASIC));

    // 先透過遠端同步匯入「123」與「家庭」標籤
    apply_remote_calendar_sync(
        root,
        ApplyRemoteGCalSyncRequest {
            month: Some("2026-12".to_string()),
            synced_account: Some("tester@gmail.com".to_string()),
            categories: vec![
                GCalCategory {
                    id: "classroom123@group.calendar.google.com".to_string(),
                    summary: "123".to_string(),
                    color: "#c26401".to_string(),
                    primary: false,
                    visible: true,
                    ics_url: None,
                    remote_calendar_id: Some("classroom123@group.calendar.google.com".to_string()),
                    role: "general".to_string(),
                },
                GCalCategory {
                    id: "family999@group.calendar.google.com".to_string(),
                    summary: "家庭".to_string(),
                    color: "#fa573c".to_string(),
                    primary: false,
                    visible: true,
                    ics_url: None,
                    remote_calendar_id: Some("family999@group.calendar.google.com".to_string()),
                    role: "general".to_string(),
                },
            ],
            events: vec![],
            synced_dates: vec![],
            replace_remote_events_for_month: false,
        },
    )
    .unwrap();

    // 刪除遠端標籤「123」與「家庭」以及內建「nina-basic」
    delete_gcal_category(root, "classroom123@group.calendar.google.com").unwrap();
    delete_gcal_category(root, "family999@group.calendar.google.com").unwrap();
    delete_gcal_category(root, CAT_NINA_BASIC).unwrap();
    assert!(delete_gcal_category(root, "primary").is_err());

    // 新增自訂標籤再刪除
    let after_add = upsert_gcal_category(
        root,
        UpsertGCalCategoryRequest {
            id: None,
            summary: "運動健身".to_string(),
            color: "#ea580c".to_string(),
            visible: true,
            ics_url: None,
            remote_calendar_id: None,
        },
    )
    .unwrap();
    let custom_id = after_add
        .iter()
        .find(|c| c.summary == "運動健身")
        .expect("應新增運動健身標籤")
        .id
        .clone();
    delete_gcal_category(root, &custom_id).unwrap();

    // 再次執行「一鍵更新 Google 月曆」，遠端又帶回「123」與「家庭」與事件 → 必須完全略過不復活！
    apply_remote_calendar_sync(
        root,
        ApplyRemoteGCalSyncRequest {
            month: Some("2026-12".to_string()),
            synced_account: Some("tester@gmail.com".to_string()),
            categories: vec![
                GCalCategory {
                    id: "classroom123@group.calendar.google.com".to_string(),
                    summary: "123".to_string(),
                    color: "#c26401".to_string(),
                    primary: false,
                    visible: true,
                    ics_url: None,
                    remote_calendar_id: Some("classroom123@group.calendar.google.com".to_string()),
                    role: "general".to_string(),
                },
                GCalCategory {
                    id: "family999@group.calendar.google.com".to_string(),
                    summary: "家庭".to_string(),
                    color: "#fa573c".to_string(),
                    primary: false,
                    visible: true,
                    ics_url: None,
                    remote_calendar_id: Some("family999@group.calendar.google.com".to_string()),
                    role: "general".to_string(),
                },
            ],
            events: vec![GCalEvent {
                id: "ev-fam-1".to_string(),
                calendar_id: "family999@group.calendar.google.com".to_string(),
                summary: "家庭聚餐".to_string(),
                date: "2026-12-14".to_string(),
                end_date: None,
                start_time: None,
                end_time: None,
                all_day: true,
                location: None,
                description: None,
                source: "gcal_plugin".to_string(),
                html_link: None,
                remote_event_id: Some("rem-fam-1".to_string()),
                synced: true,
            }],
            synced_dates: vec![],
            replace_remote_events_for_month: false,
        },
    )
    .unwrap();

    let reloaded = get_gcal_month(root, Some("2026-12"));
    assert!(
        !reloaded
            .categories
            .iter()
            .any(|c| c.summary == "123" || c.summary == "家庭" || c.id == CAT_NINA_BASIC),
        "一鍵更新 Google 月曆後，已刪除的 123 與家庭標籤不可復活"
    );
    assert!(
        !reloaded.events.iter().any(|e| e.id == "ev-fam-1"),
        "屬於已刪除標籤的事件也不可被重新匯入"
    );
    assert!(reloaded.categories.iter().any(|c| c.id == "primary"));
}

/// 測試 16：Jira 全能「詢問 Gemini」支援多卡拆分建立、單卡分析與整理存成 zdoc
#[tokio::test]
async fn test_jira_gemini_discuss_guided_fallback() {
    use nina_sui_cli::calendar::GrillMessage;
    use nina_sui_cli::jira::{
        run_jira_gemini_discuss, JiraCommentItem, JiraGeminiDiscussRequest, JiraIssueDetail,
        JiraIssueSummary,
    };

    let temp = TempDir::new().unwrap();
    let root = temp.path();

    // 1. 多行條列工作清單 → 產出包含多張 create_issue 與 Sub-tasks 的 Implementation Plan
    let resp_multi = run_jira_gemini_discuss(
        root,
        JiraGeminiDiscussRequest {
            messages: vec![GrillMessage {
                role: "user".to_string(),
                content: "關聯 IEINBUIS-1171，請幫我建立兩張卡：\n- 加強 Linux Error handle 機制\n- 研究 DKMS 編譯整合流程".to_string(),
                timestamp: None,
            }],
            existing_project_keys: vec!["IEINBUIS".to_string()],
            existing_issues: vec![],
            selected_issue_detail: None,
            selected_gitlab_project_ids: vec![],
            current_plan: None,
            force_plan: true,
            prefer_local_only: true,
            conversation_id: None,
            model: None,
        },
    )
    .await;

    assert_eq!(resp_multi.phase, "plan_ready");
    let plan_multi = resp_multi.plan.expect("多行工作清單應產出 Implementation Plan");
    assert!(
        plan_multi.actions.len() >= 2,
        "應包含多張建卡動作，實際：{}",
        plan_multi.actions.len()
    );
    assert_eq!(plan_multi.actions[0].kind, "create_issue");
    assert_eq!(plan_multi.actions[0].project_key.as_deref(), Some("IEINBUIS"));
    assert_eq!(
        plan_multi.actions[0].link_issue_key.as_deref(),
        Some("IEINBUIS-1171")
    );
    assert!(
        !plan_multi.actions[0].subtasks.is_empty(),
        "每張計畫卡片都必須列出 Sub-tasks"
    );

    // 2. 指定單號修改卡片 → 產出 update_issue Plan 且保留既有已完成 Sub-tasks
    let sample_detail = JiraIssueDetail {
        issue: JiraIssueSummary {
            key: "IEINBUIS-1973".to_string(),
            summary: "[Documentation] iSMM+ 規格書".to_string(),
            status: "In Progress".to_string(),
            status_category: "indeterminate".to_string(),
            priority: "High".to_string(),
            issue_type: "Task".to_string(),
            assignee: Some("Yan".to_string()),
            reporter: None,
            labels: vec![],
            updated: "2026-12-07T08:00:00Z".to_string(),
            created: "2026-12-01T08:00:00Z".to_string(),
            description: "撰寫 iSMM+ 規格文件".to_string(),
            comment_count: 1,
            browse_url: "https://jira.example.com/browse/IEINBUIS-1973".to_string(),
            related_issues: vec![],
            subtasks: vec![nina_sui_cli::jira::JiraSubtaskItem {
                id: "sub-desc-1".to_string(),
                title: "完成初稿章節".to_string(),
                done: true,
                source: "description".to_string(),
                key: None,
                completed_at: Some("2026-12-06".to_string()),
            }],
        },
        comments: vec![JiraCommentItem {
            id: "10088".to_string(),
            author: "Yan".to_string(),
            body: "已完成 60% 章節".to_string(),
            created: "2026-12-06T09:00:00Z".to_string(),
            updated: "2026-12-06T09:00:00Z".to_string(),
        }],
    };

    let resp_update = run_jira_gemini_discuss(
        root,
        JiraGeminiDiscussRequest {
            messages: vec![GrillMessage {
                role: "user".to_string(),
                content: "請修改 IEINBUIS-1973，補充子任務：\n- 補上硬體相容性附錄".to_string(),
                timestamp: None,
            }],
            existing_project_keys: vec!["IEINBUIS".to_string()],
            existing_issues: vec![sample_detail.issue.clone()],
            selected_issue_detail: Some(sample_detail),
            selected_gitlab_project_ids: vec![],
            current_plan: None,
            force_plan: true,
            prefer_local_only: true,
            conversation_id: None,
            model: None,
        },
    )
    .await;
    assert_eq!(resp_update.phase, "plan_ready");
    let plan_upd = resp_update.plan.expect("修改單卡應產出 update_issue Plan");
    assert_eq!(plan_upd.actions[0].kind, "update_issue");
    assert_eq!(
        plan_upd.actions[0].issue_key.as_deref(),
        Some("IEINBUIS-1973")
    );
    assert!(
        plan_upd.actions[0]
            .subtasks
            .iter()
            .any(|s| s.title == "完成初稿章節" && s.done),
        "修改 Plan 時應保留既有的已完成 Sub-task"
    );
    assert!(
        plan_upd.actions[0]
            .subtasks
            .iter()
            .any(|s| s.title.contains("硬體相容性附錄")),
        "修改 Plan 時應加入新的 Sub-task"
    );
}


/// 測試 20：整合驗證新端點（區間進度報告、Google Slides 固定模板設定、自架 GitLab 設定遮罩、動態沙盒分頁 CRUD）
#[tokio::test]
async fn test_new_report_slides_gitlab_and_custom_tabs_http() {
    use axum::body::Body;
    use axum::http::{Method, Request};
    use http_body_util::BodyExt;
    use nina_sui_cli::server::build_router;
    use serde_json::{json, Value};
    use tower_service::Service;

    async fn send_json(
        app: &mut axum::Router,
        method: Method,
        uri: &str,
        body: Option<Value>,
    ) -> (u16, Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        let req = if let Some(payload) = body {
            builder = builder.header("content-type", "application/json");
            builder
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap()
        } else {
            builder.body(Body::empty()).unwrap()
        };
        let resp = app.call(req).await.unwrap();
        let status = resp.status().as_u16();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let val = serde_json::from_slice::<Value>(&bytes).unwrap_or(json!({}));
        (status, val)
    }

    let temp = TempDir::new().unwrap();
    let root = temp.path();
    std::env::set_var("NINA_SUI_DISABLE_AGY", "1");
    let (mut app, _state) = build_router(root, None, None, false);

    // 1. 建立一天紀錄 → 驗證自動產生固定任務 + 工作清單兩筆單日事件
    let (status, _) = send_json(
        &mut app,
        Method::PUT,
        "/api/calendar/2026-12-08",
        Some(json!({
            "breakfast": { "items": [], "time": null },
            "lunch": { "items": [], "time": null },
            "dinner": { "items": [], "time": null },
            "routineTasks": [{ "id": "r1", "title": "每日站會", "done": true }],
            "workTasks": [{
                "id": "w1",
                "title": "[IEINBUIS-3001] 實作 GitLab 管理分頁",
                "done": false,
                "priority": "high",
                "jiraKey": "IEINBUIS-3001",
                "jiraStatus": "In Progress",
                "subtasks": [
                    { "id": "s1", "title": "區間前已完成的舊子任務", "done": true, "completedAt": "2026-11-28" },
                    { "id": "s2", "title": "串接 GitLab MR API", "done": true, "completedAt": "2026-12-08" },
                    { "id": "s3", "title": "撰寫端對端測試", "done": false }
                ]
            }]
        })),
    )
    .await;
    assert_eq!(status, 200);

    let (status, gcal) =
        send_json(&mut app, Method::GET, "/api/gcal?month=2026-12", None).await;
    assert_eq!(status, 200);
    let events = gcal["events"].as_array().unwrap();
    assert!(events.iter().any(|e| e["id"] == "nina-routine-2026-12-08"));
    assert!(events.iter().any(|e| e["id"] == "nina-work-2026-12-08"));

    // 2. 驗證區間進度報告（主任務完成率 67% + 僅列出落在 12/01~12/10 區間內的完成子任務）
    let (status, report) = send_json(
        &mut app,
        Method::GET,
        "/api/calendar/report?start=2026-12-01&end=2026-12-10",
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(report["recordedDays"], 1);
    assert_eq!(report["inProgressTasks"].as_array().unwrap().len(), 1);
    let task0 = &report["inProgressTasks"][0];
    assert_eq!(task0["key"], "IEINBUIS-3001");
    assert_eq!(task0["completionPercent"], 67);
    let in_range_subs = task0["completedSubtasksInRange"].as_array().unwrap();
    assert_eq!(in_range_subs.len(), 1, "僅應包含完成日期落在區間內的 Sub-task");
    assert_eq!(in_range_subs[0]["title"], "串接 GitLab MR API");
    assert!(report["copyText"].as_str().unwrap().contains("(67%)"));
    assert!(report["copyText"].as_str().unwrap().contains("串接 GitLab MR API"));
    assert!(!report["copyText"].as_str().unwrap().contains("區間前已完成的舊子任務"));

    // 3. 驗證 Google Slides 固定模板設定與 ID 解析
    let (status, slides_cfg) = send_json(
        &mut app,
        Method::PUT,
        "/api/calendar/slides-config",
        Some(json!({
            "templateUrl": "https://docs.google.com/presentation/d/1AbCdEfGhIjKlMnOpQrStUvWxYz123456/edit#slide=id.p",
            "targetFolderName": "WeeklyReports"
        })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        slides_cfg["templateId"],
        "1AbCdEfGhIjKlMnOpQrStUvWxYz123456"
    );

    // 4. 驗證自架 GitLab 設定與 PAT 遮罩
    let (status, gl_cfg) = send_json(
        &mut app,
        Method::PUT,
        "/api/gitlab/config",
        Some(json!({
            "baseUrl": "https://gitlab.company.local",
            "token": "glpat-secret-value-4321",
            "ignoreTlsErrors": true,
            "defaultGroup": "ieinbuis"
        })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(gl_cfg["configured"], true);
    assert_eq!(gl_cfg["maskedToken"], "glpa••••4321");

    // 5. 驗證動態沙盒分頁（「＋」Gemini Plan 未登入須鎖定 → 登入並授權 Gemini 後 Execute → Data CRUD → Delete）
    let (status_locked, locked_body) = send_json(
        &mut app,
        Method::POST,
        "/api/custom-tabs/gemini-discuss",
        Some(json!({
            "messages": [{ "role": "user", "content": "建立發版檢查清單分頁" }],
            "requestPlan": true
        })),
    )
    .await;
    assert_eq!(status_locked, 401);
    assert_eq!(locked_body["code"], "GOOGLE_AUTH_REQUIRED");

    // 模擬登入 Google 帳號並授予官方 generative-language 權限
    {
        use nina_sui_cli::google_auth::{
            load_secret_store, save_secret_store, SCOPE_GENERATIVE_LANGUAGE, SCOPE_OPENID,
            SCOPE_USERINFO_EMAIL,
        };
        let mut gstore = load_secret_store(temp.path());
        gstore.client_id = "test-client.apps.googleusercontent.com".to_string();
        gstore.access_token = Some("ya29.mock-token".to_string());
        gstore.expires_at_epoch = Some(chrono::Utc::now().timestamp() + 3600);
        gstore.email = Some("dev@example.com".to_string());
        gstore.granted_scopes = vec![
            SCOPE_OPENID.to_string(),
            SCOPE_USERINFO_EMAIL.to_string(),
            SCOPE_GENERATIVE_LANGUAGE.to_string(),
        ];
        save_secret_store(temp.path(), &gstore).unwrap();
    }

    let (status, discuss) = send_json(
        &mut app,
        Method::POST,
        "/api/custom-tabs/gemini-discuss",
        Some(json!({
            "messages": [{ "role": "user", "content": "建立發版檢查清單分頁" }],
            "requestPlan": true
        })),
    )
    .await;
    assert_eq!(status, 200);
    // 測試環境無真實 Google 網路連線，嚴格回報 error（不靜默降級成假本地模板）
    assert_eq!(discuss["phase"], "error");
    assert!(discuss["plan"].is_null());

    let plan = json!({
        "title": "發版檢查清單",
        "description": "發版前檢查項目",
        "icon": "checklist",
        "layout": "checklist",
        "dataFields": ["title", "done"],
        "features": ["新增項目", "勾選完成"],
        "apiEndpoints": [],
        "previewHtml": "<!DOCTYPE html><html><body><h1>發版檢查清單</h1></body></html>",
        "backupToGdrive": true
    });

    let (status, exec) = send_json(
        &mut app,
        Method::POST,
        "/api/custom-tabs/plan/execute",
        Some(json!({ "plan": plan })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(exec["ok"], true);
    let tab_id = exec["tab"]["manifest"]["id"].as_str().unwrap().to_string();

    let (status, tabs) = send_json(&mut app, Method::GET, "/api/custom-tabs", None).await;
    assert_eq!(status, 200);
    assert_eq!(tabs.as_array().unwrap().len(), 1);

    let (status, saved_data) = send_json(
        &mut app,
        Method::PUT,
        &format!("/api/custom-tabs/{tab_id}/data"),
        Some(json!({ "items": [{ "title": "確認 Docker 映像" }] })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(saved_data["items"][0]["title"], "確認 Docker 映像");

    let (status, del) = send_json(
        &mut app,
        Method::DELETE,
        &format!("/api/custom-tabs/{tab_id}"),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(del["deleted"], true);
}

#[tokio::test]
async fn wiki_templates_and_remote_heartbeat_auth_endpoints_work() {
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use http_body_util::BodyExt;
    use nina_sui_cli::server::build_router;
    use serde_json::{json, Value};
    use tower_service::Service;

    async fn send_json(
        app: &mut axum::Router,
        method: Method,
        uri: &str,
        body: Option<Value>,
        token_hdr: Option<&str>,
    ) -> (u16, Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(tok) = token_hdr {
            builder = builder.header("x-nina-live-token", tok);
        }
        let req = if let Some(payload) = body {
            builder = builder.header("content-type", "application/json");
            builder
                .body(Body::from(serde_json::to_vec(&payload).unwrap()))
                .unwrap()
        } else {
            builder.body(Body::empty()).unwrap()
        };
        let resp = app.call(req).await.unwrap();
        let status = resp.status().as_u16();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let val = serde_json::from_slice::<Value>(&bytes).unwrap_or(json!({}));
        (status, val)
    }

    let dir = TempDir::new().unwrap();
    let (mut app, _state) = build_router(dir.path(), None, None, false);

    // 1. Wiki templates
    let (status, tpl) = send_json(&mut app, Method::GET, "/api/wiki/templates", None, None).await;
    assert_eq!(status, 200);
    assert_eq!(tpl["wikiFolderName"], "nina-sui-wiki");
    assert!(tpl["gemInstructions"].as_str().unwrap().contains("00-MASTER-WIKI.md"));
    assert!(tpl["remoteSkillMd"].as_str().unwrap().contains("04-INBOX-UPDATES"));

    // 2. Remote script returns token & installer
    let (status, script) = send_json(
        &mut app,
        Method::GET,
        "/api/live/remote-script?hubUrl=http://127.0.0.1:4173",
        None,
        None,
    )
    .await;
    assert_eq!(status, 200);
    let token = script["token"].as_str().unwrap().to_string();
    assert!(token.starts_with("nina_"));
    assert!(script["installCommand"].as_str().unwrap().contains("nina-remote-agent.sh"));

    // 3. HeartBeat without token -> 401
    let (status, _) = send_json(
        &mut app,
        Method::POST,
        "/api/live/heartbeat",
        Some(json!({ "nodeId": "remote-a", "status": "running" })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED.as_u16());

    // 4. HeartBeat with valid X-Nina-Live-Token -> 200 and visible in /api/live/nodes
    let (status, _) = send_json(
        &mut app,
        Method::POST,
        "/api/live/heartbeat",
        Some(json!({
            "nodeId": "remote-a",
            "hostName": "build-server-01",
            "status": "running",
            "currentTask": "部署測試環境",
            "lastTool": "run_command",
            "eventType": "PreToolUse"
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK.as_u16());

    let (status, nodes) = send_json(&mut app, Method::GET, "/api/live/nodes", None, None).await;
    assert_eq!(status, 200);
    let arr = nodes.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["hostName"], "build-server-01");
    assert_eq!(arr[0]["health"], "online");
}

#[tokio::test]
async fn standalone_google_auth_lockout_wiki_hub_backup_filter_and_ieinbuis_sorting_work() {
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use http_body_util::BodyExt;
    use nina_sui_cli::calendar::DailyRecord;
    use nina_sui_cli::gdrive_sync::{export_portable_workspace_bundle, PortableWorkspaceBundle};
    use nina_sui_cli::jira::{
        compare_jira_keys_desc, ensure_final_mr_subtask, JiraPlanSubtask, MANDATORY_FINAL_MR_SUBTASK,
    };
    use nina_sui_cli::server::build_router;
    use serde_json::{json, Value};
    use tower_service::Service;

    let temp = TempDir::new().unwrap();
    let root = temp.path().to_path_buf();
    let (mut app, _state) = build_router(&root, None, None, false);

    async fn call_json(
        app: &mut axum::Router,
        method: Method,
        uri: &str,
        body: Option<Value>,
    ) -> (u16, Value) {
        let mut req = Request::builder().method(method).uri(uri);
        let req_body = if let Some(v) = body {
            req = req.header("content-type", "application/json");
            Body::from(v.to_string())
        } else {
            Body::empty()
        };
        let resp = app.call(req.body(req_body).unwrap()).await.unwrap();
        let st = resp.status().as_u16();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let val = serde_json::from_slice(&bytes).unwrap_or(json!({}));
        (st, val)
    }

    // 1. Standalone Google Auth starts signed out => ALL Google sync APIs strictly locked (401 GOOGLE_AUTH_REQUIRED)
    let (st, auth) = call_json(&mut app, Method::GET, "/api/google/auth/status", None).await;
    assert_eq!(st, 200);
    assert_eq!(auth["signedIn"], false);
    assert_eq!(auth["scopeCatalog"].as_array().unwrap().len(), 8);

    let (st_drive, drive_err) = call_json(&mut app, Method::POST, "/api/mcp/sync/gdrive", Some(json!({}))).await;
    assert_eq!(st_drive, StatusCode::UNAUTHORIZED.as_u16());
    assert_eq!(drive_err["code"], "GOOGLE_AUTH_REQUIRED");

    let (st_cal, cal_err) = call_json(&mut app, Method::POST, "/api/mcp/sync/calendar", Some(json!({}))).await;
    assert_eq!(st_cal, StatusCode::UNAUTHORIZED.as_u16());
    assert_eq!(cal_err["code"], "GOOGLE_AUTH_REQUIRED");

    let (st_slides, slides_err) = call_json(
        &mut app,
        Method::POST,
        "/api/calendar/report/slides",
        Some(json!({ "mode": "create_from_template", "startDate": "2026-12-01", "endDate": "2026-12-09" })),
    )
    .await;
    assert_eq!(st_slides, StatusCode::UNAUTHORIZED.as_u16());
    assert_eq!(slides_err["code"], "GOOGLE_AUTH_REQUIRED");

    // 2. GitLab Wiki selection & progress endpoints
    let (st_sel, sel_resp) = call_json(
        &mut app,
        Method::PUT,
        "/api/wiki/gitlab/selection",
        Some(json!({
            "projects": [{
                "id": 99,
                "name": "firmware-core",
                "pathWithNamespace": "ieisw/firmware-core",
                "description": "Core FW",
                "defaultBranch": "main",
                "webUrl": "https://gitlab.ieisw3.com:8000/ieisw/firmware-core"
            }]
        })),
    )
    .await;
    assert_eq!(st_sel, 200);
    assert_eq!(sel_resp["selectedProjects"].as_array().unwrap().len(), 1);

    let (st_prog, prog) = call_json(&mut app, Method::GET, "/api/wiki/gitlab/progress", None).await;
    assert_eq!(st_prog, 200);
    assert_eq!(prog["running"], false);

    // 3. Custom Tabs backup_to_gdrive filtering in Google Drive schema bundle
    let ct_root = root.join(".nina-sui/custom_tabs");
    fs::create_dir_all(ct_root.join("tab-cloud")).unwrap();
    fs::create_dir_all(ct_root.join("tab-local")).unwrap();
    fs::write(
        ct_root.join("tab-cloud/manifest.json"),
        r#"{"id":"tab-cloud","title":"Cloud Tab","icon":"sparkle","description":"","backupToGdrive":true,"createdAt":"2026-12-09T00:00:00Z","updatedAt":"2026-12-09T00:00:00Z"}"#,
    )
    .unwrap();
    fs::write(
        ct_root.join("tab-local/manifest.json"),
        r#"{"id":"tab-local","title":"Local Tab","icon":"sparkle","description":"","backupToGdrive":false,"createdAt":"2026-12-09T00:00:00Z","updatedAt":"2026-12-09T00:00:00Z"}"#,
    )
    .unwrap();
    let (bundle_raw, _, _) = export_portable_workspace_bundle(&root).unwrap();
    let bundle: PortableWorkspaceBundle = serde_json::from_str(&bundle_raw).unwrap();
    assert!(bundle.custom_tabs.contains_key("tab-cloud/manifest.json"));
    assert!(!bundle.custom_tabs.contains_key("tab-local/manifest.json"));
    assert!(bundle.files.contains_key("wiki/manifest.json"));

    // 4. IEINBUIS-* descending sorting (Jira & Calendar) + Mandatory final MR Sub-task
    let mut keys = vec!["IEINBUIS-999", "IEINBUIS-2010", "OTHER-50", "IEINBUIS-1973"];
    keys.sort_by(|a, b| compare_jira_keys_desc(a, b));
    assert_eq!(keys, vec!["IEINBUIS-2010", "IEINBUIS-1973", "IEINBUIS-999", "OTHER-50"]);

    let mut rec: DailyRecord = serde_json::from_value(json!({
        "date": "2026-12-09",
        "breakfast": { "items": [] },
        "lunch": { "items": [] },
        "dinner": { "items": [] },
        "workTasks": [
            { "id": "w1", "title": "[IEINBUIS-999] Old", "jiraKey": "IEINBUIS-999" },
            { "id": "w2", "title": "[IEINBUIS-2010] New", "jiraKey": "IEINBUIS-2010" },
            { "id": "w3", "title": "[IEINBUIS-1973] Mid", "jiraKey": "IEINBUIS-1973" }
        ]
    }))
    .unwrap();
    rec.normalize();
    let sorted_keys: Vec<&str> = rec
        .work_tasks
        .iter()
        .map(|w| w.jira_key.as_deref().unwrap())
        .collect();
    assert_eq!(sorted_keys, vec!["IEINBUIS-2010", "IEINBUIS-1973", "IEINBUIS-999"]);

    let mut subs = vec![JiraPlanSubtask {
        title: "實作 API".to_string(),
        done: false,
        completed_at: None,
    }];
    ensure_final_mr_subtask(&mut subs);
    assert_eq!(subs.last().unwrap().title, MANDATORY_FINAL_MR_SUBTASK);
}

#[tokio::test]
async fn gemini_oauth_guard_and_antigravity_autodetect_hide_when_missing() {
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use http_body_util::BodyExt;
    use nina_sui_cli::google_auth::{
        load_secret_store, save_secret_store, SCOPE_DRIVE, SCOPE_OPENID, SCOPE_USERINFO_EMAIL,
    };
    use nina_sui_cli::server::build_router;
    use nina_sui_cli::static_store::StaticStore;
    use serde_json::json;
    use tower_service::Service;

    let temp = TempDir::new().unwrap();
    let root = temp.path().to_path_buf();
    let (mut app, _state) = build_router(&root, None, None, false);

    async fn post_json(app: &mut axum::Router, uri: &str, body: serde_json::Value) -> (u16, serde_json::Value) {
        let req = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let resp = app.call(req).await.unwrap();
        let status = resp.status().as_u16();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let parsed = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
        (status, parsed)
    }

    // 1. 未登入 Google 時，所有「詢問 Gemini」路由一律鎖定（401 GOOGLE_AUTH_REQUIRED）
    for (uri, payload) in [
        ("/api/jira/gemini-discuss", json!({ "messages": [{ "role": "user", "content": "建卡" }] })),
        ("/api/pikmin/gemini-discuss", json!({ "messages": [{ "role": "user", "content": "更新攻略" }] })),
        ("/api/custom-tabs/gemini-discuss", json!({ "messages": [{ "role": "user", "content": "新增分頁" }] })),
        ("/api/calendar/grill", json!({ "date": "2026-12-09", "messages": [{ "role": "user", "content": "整理工作" }] })),
    ] {
        let (st, body) = post_json(&mut app, uri, payload).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED.as_u16(), "expected 401 for {uri}");
        assert_eq!(body["code"], "GOOGLE_AUTH_REQUIRED");
    }

    // 2. 已登入但未授權 generative-language 時，回傳 403 GOOGLE_SCOPE_MISSING
    let mut store = load_secret_store(&root);
    store.client_id = "test.apps.googleusercontent.com".to_string();
    store.access_token = Some("ya29.mock".to_string());
    store.email = Some("user@example.com".to_string());
    store.granted_scopes = vec![
        SCOPE_OPENID.to_string(),
        SCOPE_USERINFO_EMAIL.to_string(),
        SCOPE_DRIVE.to_string(),
    ];
    save_secret_store(&root, &store).unwrap();

    let (st_scope, body_scope) = post_json(
        &mut app,
        "/api/jira/gemini-discuss",
        json!({ "messages": [{ "role": "user", "content": "建卡" }] }),
    )
    .await;
    assert_eq!(st_scope, StatusCode::FORBIDDEN.as_u16());
    assert_eq!(body_scope["code"], "GOOGLE_SCOPE_MISSING");

    // 3. 找不到 Antigravity（目錄不存在或僅有 zdoc 無 brain/conversations）→ 自動隱藏 Antigravity 類群
    let fake_no_agy = root.join("no-antigravity-here");
    fs::create_dir_all(fake_no_agy.join("zdoc/notes")).unwrap();
    let store_no_agy = StaticStore::new(root.clone(), Some(fake_no_agy.clone()), None);
    let tree_no_agy = store_no_agy.build_tree();
    assert!(!tree_no_agy.antigravity_connected);
    assert!(!tree_no_agy.groups.iter().any(|g| g.id == "conversations" || g.id == "brain"));

    // 4. 找得到 Antigravity（存在 brain/）→ antigravity_connected == true（但目錄樹依然不顯示 conversations/brain）
    fs::create_dir_all(fake_no_agy.join("brain")).unwrap();
    let store_with_agy = StaticStore::new(root.clone(), Some(fake_no_agy), None);
    let tree_with_agy = store_with_agy.build_tree();
    assert!(tree_with_agy.antigravity_connected);
    assert!(!tree_with_agy.groups.iter().any(|g| g.id == "conversations" || g.id == "brain"));

    // 5. 驗證 .env 自動載入 NINA_GOOGLE_CLIENT_ID 與 NINA_GOOGLE_CLIENT_SECRET（實現免填一鍵登入）
    let dotenv_root = TempDir::new().unwrap();
    fs::write(
        dotenv_root.path().join(".env"),
        "NINA_GOOGLE_CLIENT_ID=env-client.apps.googleusercontent.com\nNINA_GOOGLE_CLIENT_SECRET=GOCSPX-from-dotenv\n",
    )
    .unwrap();
    let env_status = nina_sui_cli::google_auth::get_google_auth_status_public(dotenv_root.path());
    assert!(env_status.configured);
    assert!(env_status.configured_by_env);
    assert_eq!(env_status.client_id, "env-client.apps.googleusercontent.com");
    assert!(env_status.has_client_secret);

    // 6. 驗證遠端目錄瀏覽解析器 parse_remote_browse_output 排除 conversations/brain 與隱藏檔
    let parsed_browse = nina_sui_cli::remote_sources::parse_remote_browse_output(
        "HOME\t/home/yan\nPWD\t/home/yan/work\nD\tdocs\nD\tconversations\nD\tbrain\nD\t.hidden\n",
        false,
    );
    assert_eq!(parsed_browse.current_path, "/home/yan/work");
    assert_eq!(parsed_browse.parent_path.as_deref(), Some("/home/yan"));
    assert_eq!(parsed_browse.entries.len(), 1);
    assert_eq!(parsed_browse.entries[0].name, "docs");
    assert_eq!(parsed_browse.entries[0].path, "/home/yan/work/docs");
}

#[tokio::test]
async fn unified_data_layout_encrypted_vault_http_and_etag_304_work() {
    use axum::body::Body;
    use axum::http::{header, Method, Request, StatusCode};
    use http_body_util::BodyExt;
    use nina_sui_cli::server::build_router;
    use nina_sui_cli::settings::{
        ensure_unified_data_layout, unified_data_root, unified_schema_dir, unified_vault_dir,
        unified_wiki_dir, unified_zdoc_dir,
    };
    use serde_json::{json, Value};
    use tower_service::Service;

    let temp = TempDir::new().unwrap();
    let root = temp.path().to_path_buf();

    // 1. 驗證舊位置自動無痛遷移至統一目錄 `<repo_root>/nina-sui-data/{zdoc,wiki-doc,schema,vault}`
    fs::create_dir_all(root.join(".nina-sui/wiki/gitlab")).unwrap();
    fs::write(root.join(".nina-sui/wiki/gitlab/00-GITLAB-INDEX.md"), "# Legacy Wiki").unwrap();
    fs::create_dir_all(root.join("zdoc/notes")).unwrap();
    fs::write(root.join("zdoc/notes/a.md"), "# Legacy Zdoc").unwrap();
    ensure_unified_data_layout(&root);
    assert!(unified_data_root(&root).is_dir());
    assert!(unified_zdoc_dir(&root).join("notes/a.md").is_file());
    assert!(unified_wiki_dir(&root).join("gitlab/00-GITLAB-INDEX.md").is_file());
    // 零空資料夾原則：尚未建立 schema 或加密保險箱前，不應預先建立空目錄
    assert!(!unified_schema_dir(&root).exists());
    assert!(!unified_vault_dir(&root).exists());

    let (mut app, _state) = build_router(&root, None, None, false);

    async fn call_json(
        app: &mut axum::Router,
        method: Method,
        uri: &str,
        body: Option<Value>,
    ) -> (u16, Value) {
        let mut req = Request::builder().method(method).uri(uri);
        let req_body = if let Some(v) = body {
            req = req.header("content-type", "application/json");
            Body::from(v.to_string())
        } else {
            Body::empty()
        };
        let resp = app.call(req.body(req_body).unwrap()).await.unwrap();
        let st = resp.status().as_u16();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let val = serde_json::from_slice(&bytes).unwrap_or(json!({}));
        (st, val)
    }

    // 2. 驗證統一加密保險箱 API（init -> custom secret -> lock -> 401 wrong pass -> 200 unlock）
    let (st_init, init_resp) = call_json(
        &mut app,
        Method::POST,
        "/api/vault/init",
        Some(json!({ "passphrase": "vault-master-2026", "importExisting": true })),
    )
    .await;
    assert_eq!(st_init, 200);
    assert_eq!(init_resp["initialized"], true);
    assert_eq!(init_resp["unlocked"], true);

    let (st_add, add_resp) = call_json(
        &mut app,
        Method::POST,
        "/api/vault/secrets",
        Some(json!({
            "label": "Prod DB",
            "username": "admin",
            "secret": "TopSecret999!",
            "note": "Read only"
        })),
    )
    .await;
    assert_eq!(st_add, 200);
    assert_eq!(add_resp["customSecretsCount"], 1);

    // 確認磁碟加密檔中絕無明文密碼
    let vault_disk = fs::read_to_string(unified_vault_dir(&root).join("secrets.vault.enc")).unwrap();
    assert!(!vault_disk.contains("TopSecret999!"));
    assert!(vault_disk.contains("AES-256-GCM"));

    let (st_lock, lock_resp) = call_json(&mut app, Method::POST, "/api/vault/lock", None).await;
    assert_eq!(st_lock, 200);
    assert_eq!(lock_resp["unlocked"], false);

    let (st_bad, _) = call_json(
        &mut app,
        Method::POST,
        "/api/vault/unlock",
        Some(json!({ "passphrase": "wrong-password" })),
    )
    .await;
    assert_eq!(st_bad, StatusCode::UNAUTHORIZED.as_u16());

    let (st_ok, ok_resp) = call_json(
        &mut app,
        Method::POST,
        "/api/vault/unlock",
        Some(json!({ "passphrase": "vault-master-2026" })),
    )
    .await;
    assert_eq!(st_ok, 200);
    assert_eq!(ok_resp["unlocked"], true);
    assert_eq!(ok_resp["customSecrets"][0]["secret"], "TopSecret999!");

    // 3. 驗證 HTTP ETag / 304 Not Modified 節省靜態資料傳輸
    let resp1 = app
        .call(Request::builder().method(Method::GET).uri("/api/pikmin").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp1.status(), StatusCode::OK);
    let etag = resp1
        .headers()
        .get(header::ETAG)
        .expect("must return ETag header")
        .to_str()
        .unwrap()
        .to_string();

    let resp2 = app
        .call(
            Request::builder()
                .method(Method::GET)
                .uri("/api/pikmin")
                .header(header::IF_NONE_MATCH, &etag)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp2.status(), StatusCode::NOT_MODIFIED);
}
