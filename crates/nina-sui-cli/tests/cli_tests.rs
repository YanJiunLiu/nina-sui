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

    let store = StaticStore::new(root.to_path_buf(), Some(agy_home), None);

    let tree = store.build_tree();
    assert!(tree.antigravity_connected);
    assert_eq!(tree.zdoc_groups, vec!["zdoc/A", "zdoc/B"]);
    assert_eq!(tree.groups[0].id, "conversations");
    assert_eq!(tree.groups[1].id, "brain");
    assert_eq!(tree.groups[2].id, "zdoc/A");
    assert_eq!(tree.groups[3].id, "zdoc/B");

    // 驗證 brain 完整列出兩個資料夾，且名稱為真實資料夾 UUID（不與 conversations 重複）
    let brain_nodes: Vec<_> = tree
        .roots
        .iter()
        .filter(|r| r.group_id.as_deref() == Some("brain"))
        .collect();
    assert_eq!(brain_nodes.len(), 2);
    assert!(brain_nodes
        .iter()
        .any(|n| n.name == "33564c02-1111-2222-3333-444444444444" && n.deletable));
    assert!(brain_nodes
        .iter()
        .any(|n| n.name == "99990000-eeee-ffff-0000-111111111111" && n.deletable));

    // 驗證 conversations 虛擬文件可直接讀取且可刪除
    let conv_node = tree
        .roots
        .iter()
        .find(|r| r.group_id.as_deref() == Some("conversations"))
        .unwrap();
    assert!(conv_node.deletable);

    let conv_doc = store.read_file("conversations/33564c02.md").unwrap();
    assert_eq!(conv_doc.source, "conversation");
    assert_eq!(conv_doc.file_type, "markdown");
    assert!(!conv_doc.editable);
    assert!(conv_doc.content.unwrap().contains("分析 Rust 記憶體所有權模型"));

    // 驗證 brain 產出檔可讀取（且相容舊版 antigravity-brain/ 前綴）
    let brain_doc = store.read_file("brain/33564c02/plan.md").unwrap();
    assert_eq!(brain_doc.source, "antigravity");
    let legacy_doc = store.read_file("antigravity-brain/33564c02/plan.md").unwrap();
    assert_eq!(legacy_doc.name, "plan.md");

    // 驗證書本目錄（章順序：conversations -> brain (2個) -> zdoc/A -> zdoc/B）
    let outline = store.build_outline();
    assert_eq!(outline.chapters.len(), 5);
    assert_eq!(outline.chapters[0].group_id, "conversations");
    assert_eq!(outline.chapters[1].group_id, "brain");
    assert_eq!(outline.chapters[2].group_id, "brain");
    assert_eq!(outline.chapters[3].group_id, "zdoc/A");
    assert_eq!(outline.chapters[4].group_id, "zdoc/B");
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
    assert!(agy_home.join("zdoc/A").is_dir());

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

    // 4. 從 brain 與 conversations 複製歸檔至 zdoc/B
    let copied_brain = store
        .copy_to_zdoc("brain/abcd1234/report.md", "zdoc/B", None)
        .unwrap();
    assert_eq!(copied_brain.target_path, "zdoc/B/report.md");
    assert!(agy_home.join("zdoc/B/report.md").is_file());

    let copied_conv = store
        .copy_to_zdoc("conversations/abcd1234.md", "zdoc/B", Some("chat-log.md"))
        .unwrap();
    assert_eq!(copied_conv.target_path, "zdoc/B/chat-log.md");
    assert!(agy_home.join("zdoc/B/chat-log.md").is_file());

    // 5. 刪除 conversations 對話紀錄（應保留 brain 產出檔 report.md）
    fs::create_dir_all(agy_home.join("conversations")).unwrap();
    let pb_file = agy_home.join("conversations/abcd1234-ef00-1111-2222-333333333333.pb");
    fs::write(&pb_file, b"pb-bytes").unwrap();
    let del_conv = store.delete_entry("conversations/abcd1234.md").unwrap();
    assert!(del_conv.ok);
    assert!(!pb_file.exists());
    assert!(!conv_dir.join(".system_generated").exists());
    assert!(conv_dir.join("report.md").is_file());

    // 6. 刪除 brain 資料夾（應移除整個 brain/<conv_id> 目錄）
    let del_brain = store.delete_entry("brain/abcd1234").unwrap();
    assert!(del_brain.ok);
    assert!(!conv_dir.exists());

    // 7. 刪除 zdoc 檔案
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
    let plan_cfg = update_sync_config(root, &zdoc_root, "my-zdoc", Some("folder-xyz")).unwrap();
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
                }],
                grill_summary: Some("經 Grill-Me 釐清".to_string()),
                grill_transcript: vec![],
                jira_key: None,
                created_at: String::new(),
            }],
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
fn test_pikmin_hub_events_mushrooms_and_five_layers() {
    use nina_sui_cli::pikmin::{load_pikmin_data, reset_pikmin_data, save_pikmin_data};

    let temp = TempDir::new().unwrap();
    let root = temp.path();

    let mut data = load_pikmin_data(root);
    assert_eq!(data.month, "2026-12");
    assert_eq!(data.decor_layers.len(), 5);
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

    // 4. 並行掃描多台 SSH 主機目錄
    let bundle = mgr.fetch_tree_bundle(true).await;
    assert_eq!(bundle.groups.len(), 2);
    assert_eq!(bundle.roots.len(), 2);
    assert_eq!(bundle.total_files, 3); // 2 from Alpha + 1 from Beta
    assert!(bundle.sources.iter().all(|s| s.connected));

    // 5. 讀取遠端 Markdown（含空白檔名）與遠端 PNG 二進位圖片
    let f_md = mgr
        .read_file(&format!("remote/{}/guides/intro.md", s1.id))
        .await
        .unwrap();
    assert!(!f_md.editable);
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

    // 6. 驗證路徑穿越阻擋、搜尋快取與刪除
    assert!(mgr
        .read_file(&format!("remote/{}/../etc/passwd", s1.id))
        .await
        .is_err());

    let hits = mgr.search_cached("intro", 10);
    assert_eq!(hits.len(), 1);

    assert!(mgr.delete_source(&s2.id).unwrap());
    assert_eq!(mgr.list_public().len(), 1);
}
