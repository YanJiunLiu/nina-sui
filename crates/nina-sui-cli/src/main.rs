pub mod antigravity;
pub mod calendar;
pub mod cli;
pub mod fs_browser;
pub mod gdrive_sync;
pub mod hooks_installer;
pub mod jira;
pub mod pikmin;
pub mod remote_sources;
pub mod server;
pub mod settings;
pub mod static_store;

use clap::Parser;
use cli::{Cli, Commands, HooksAction};
use std::env;
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Cli::parse();

    match args.command {
        Commands::Serve {
            port,
            export,
            repo,
            antigravity_home,
            static_dir,
        } => {
            let repo_root = resolve_repo_root(repo)?;
            if let Some(export_dir) = export {
                server::export_static_site(&repo_root, &export_dir)?;
            } else {
                server::start_web_server_with_options(
                    &repo_root,
                    port,
                    antigravity_home,
                    static_dir,
                )
                .await?;
            }
        }

        Commands::HookIngest { url, repo } => {
            run_hook_ingest(&url, repo).await;
        }

        Commands::Hooks { action } => match action {
            HooksAction::Install { project, url } => {
                let current_exe = env::current_exe()?;
                let project_root = if project {
                    Some(env::current_dir()?)
                } else {
                    None
                };
                let path = hooks_installer::install_antigravity_hooks(
                    &current_exe,
                    project_root.as_deref(),
                    Some(&url),
                )?;
                println!("✅ 已安裝 Antigravity 生命週期 Hooks：{}", path.display());
            }
            HooksAction::Uninstall { project } => {
                let project_root = if project {
                    Some(env::current_dir()?)
                } else {
                    None
                };
                let (path, removed) =
                    hooks_installer::uninstall_antigravity_hooks(project_root.as_deref())?;
                if removed {
                    println!("✅ 已自 {} 移除 nina-sui Hooks。", path.display());
                } else {
                    println!("ℹ️ {} 中未發現 nina-sui Hooks 設定。", path.display());
                }
            }
            HooksAction::Status { project } => {
                let project_root = if project {
                    Some(env::current_dir()?)
                } else {
                    None
                };
                let status = hooks_installer::antigravity_hooks_status(project_root.as_deref());
                let badge = if status.installed {
                    "🟢 已安裝"
                } else {
                    "⚪ 未安裝"
                };
                println!(
                    "Antigravity Hooks 狀態：{} ({} · {})",
                    badge, status.scope, status.config_path
                );
            }
        },
    }

    Ok(())
}

/// 讀取 Antigravity Hook stdin JSON 並以非阻塞超時方式轉送至本地 nina-sui Web Server。
/// 永遠確保輸出合法 JSON 並以 0 結束，絕不阻塞 Antigravity 主流程。
async fn run_hook_ingest(url: &str, _repo: Option<PathBuf>) {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);

    let payload: serde_json::Value =
        serde_json::from_str(input.trim()).unwrap_or_else(|_| serde_json::json!({}));

    let event_name = payload
        .get("hookEventName")
        .or_else(|| payload.get("hook_event_name"))
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let endpoint = format!("{}/api/live/hook", url.trim_end_matches('/'));
    if let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_millis(800))
        .build()
    {
        let _ = client.post(&endpoint).json(&payload).send().await;
    }

    if event_name == "PreToolUse" {
        println!(r#"{{"decision":"allow"}}"#);
    } else {
        println!("{{}}");
    }
}

fn resolve_repo_root(repo_arg: Option<PathBuf>) -> std::io::Result<PathBuf> {
    if let Some(path) = repo_arg {
        Ok(path.canonicalize()?)
    } else {
        Ok(env::current_dir()?)
    }
}
