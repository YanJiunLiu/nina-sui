use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeFlowStep {
    pub step_number: usize,
    pub id: String,
    pub title: String,
    /// "entry" | "struct" | "function" | "branch" | "io" | "export"
    pub kind: String,
    pub summary: String,
    pub start_line: usize,
    pub end_line: usize,
    #[serde(default)]
    pub calls: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeFlowAnalyzeRequest {
    pub path: String,
    pub content: String,
    #[serde(default)]
    pub use_gemini: bool,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeFlowAnalyzeResponse {
    pub path: String,
    pub language: String,
    pub total_lines: usize,
    /// "local_static" | "gemini_deep"
    pub mode: String,
    #[serde(default)]
    pub model_used: Option<String>,
    #[serde(default)]
    pub warning: Option<String>,
    pub summary: String,
    pub steps: Vec<CodeFlowStep>,
}

pub fn detect_code_language(path: &str) -> String {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "rs" => "Rust",
        "ts" => "TypeScript",
        "tsx" => "TypeScript (React)",
        "js" | "mjs" | "cjs" => "JavaScript",
        "jsx" => "JavaScript (React)",
        "py" => "Python",
        "go" => "Go",
        "c" | "h" => "C",
        "cc" | "cpp" | "cxx" | "hpp" => "C++",
        "java" => "Java",
        "kt" | "kts" => "Kotlin",
        "swift" => "Swift",
        "sh" | "bash" | "zsh" => "Shell",
        "sql" => "SQL",
        "yaml" | "yml" => "YAML",
        "toml" => "TOML",
        "json" => "JSON",
        "css" | "scss" => "CSS",
        "html" | "htm" => "HTML",
        "md" => "Markdown",
        _ => "Code",
    }
    .to_string()
}

fn find_block_end_brace(lines: &[&str], start_idx: usize) -> usize {
    let mut depth: i32 = 0;
    let mut opened = false;
    let limit = (start_idx + 180).min(lines.len());
    for (idx, line) in lines.iter().enumerate().take(limit).skip(start_idx) {
        for ch in line.chars() {
            if ch == '{' {
                depth += 1;
                opened = true;
            } else if ch == '}' {
                depth -= 1;
                if opened && depth <= 0 {
                    return idx + 1;
                }
            }
        }
    }
    (start_idx + 12).min(lines.len())
}

fn find_block_end_indent(lines: &[&str], start_idx: usize) -> usize {
    let base_indent = lines[start_idx]
        .chars()
        .take_while(|c| c.is_whitespace())
        .count();
    let mut last_non_empty = start_idx + 1;
    let limit = (start_idx + 140).min(lines.len());
    for (idx, line) in lines.iter().enumerate().take(limit).skip(start_idx + 1) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let ind = line.chars().take_while(|c| c.is_whitespace()).count();
        if ind <= base_indent {
            return last_non_empty;
        }
        last_non_empty = idx + 1;
    }
    last_non_empty
}

fn extract_ident_after(s: &str, kw: &str) -> Option<String> {
    let pos = s.find(kw)?;
    let rest = s[pos + kw.len()..].trim_start();
    let ident: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$')
        .collect();
    if ident.is_empty() {
        None
    } else {
        Some(ident)
    }
}

/// 0 毫秒本地靜態程式碼進程分析（支援 Rust / TS / JS / Python / Go / C / C++ / Java / Shell）
pub fn analyze_code_local(path: &str, content: &str) -> CodeFlowAnalyzeResponse {
    let language = detect_code_language(path);
    let lines: Vec<&str> = content.lines().collect();
    let total_lines = lines.len().max(1);
    let is_python = language == "Python";

    let mut steps: Vec<CodeFlowStep> = Vec::new();
    let mut i = 0usize;
    while i < lines.len() && steps.len() < 16 {
        let trimmed = lines[i].trim();
        if trimmed.is_empty()
            || trimmed.starts_with("//")
            || trimmed.starts_with('#')
            || trimmed.starts_with("/*")
            || trimmed.starts_with('*')
        {
            i += 1;
            continue;
        }

        let mut matched: Option<(String, String, String)> = None; // (title, kind, summary)

        // Rust / Go / TS / JS / Python / C / Java 結構與函式識別
        if let Some(name) = extract_ident_after(trimmed, "fn ") {
            let kind = if name == "main" || name.starts_with("start_") || name.starts_with("run_") {
                "entry"
            } else if trimmed.contains("async ") {
                "io"
            } else {
                "function"
            };
            let summary = if kind == "entry" {
                format!("程式／模組入口函式 `{name}`，負責啟動與串接主要流程。")
            } else if kind == "io" {
                format!("非同步函式 `{name}`，處理網路請求、檔案或系統 I/O 任務。")
            } else {
                format!("核心函式 `{name}`，封裝特定資料處理或邏輯運算。")
            };
            matched = Some((format!("函式 {name}()"), kind.to_string(), summary));
        } else if let Some(name) = extract_ident_after(trimmed, "struct ")
            .or_else(|| extract_ident_after(trimmed, "interface "))
            .or_else(|| extract_ident_after(trimmed, "class "))
            .or_else(|| extract_ident_after(trimmed, "enum "))
        {
            matched = Some((
                format!("結構定義 {name}"),
                "struct".to_string(),
                format!("定義資料模型／介面 `{name}`，作為後續流程傳遞與狀態管理的核心型別。"),
            ));
        } else if let Some(name) = extract_ident_after(trimmed, "def ") {
            let kind = if name == "main" || name == "__init__" {
                "entry"
            } else if trimmed.starts_with("async ") {
                "io"
            } else {
                "function"
            };
            matched = Some((
                format!("函式 {name}()"),
                kind.to_string(),
                format!("Python 函式 `{name}`，執行本段核心步驟邏輯。"),
            ));
        } else if let Some(name) = extract_ident_after(trimmed, "function ") {
            let kind = if trimmed.contains("export ") {
                "export"
            } else if trimmed.contains("async ") {
                "io"
            } else {
                "function"
            };
            matched = Some((
                format!("函式 {name}()"),
                kind.to_string(),
                format!("函式 `{name}`，處理前端互動或資料轉換流程。"),
            ));
        } else if (trimmed.starts_with("export const ") || trimmed.starts_with("const "))
            && (trimmed.contains("=>") || trimmed.contains("React.FC"))
        {
            if let Some(name) = extract_ident_after(trimmed, "const ") {
                let kind = if trimmed.contains("React.FC") {
                    "entry"
                } else if trimmed.contains("async ") {
                    "io"
                } else {
                    "function"
                };
                let summary = if kind == "entry" {
                    format!("React 元件 `{name}` 主體，負責狀態管理與畫面渲染。")
                } else {
                    format!("箭頭函式／處理器 `{name}`，負責事件回應或資料處理。")
                };
                matched = Some((format!("{name}"), kind.to_string(), summary));
            }
        } else if let Some(name) = extract_ident_after(trimmed, "func ") {
            let kind = if name == "main" { "entry" } else { "function" };
            matched = Some((
                format!("函式 {name}()"),
                kind.to_string(),
                format!("Go 函式 `{name}`，執行此階段業務邏輯。"),
            ));
        }

        if let Some((title, kind, summary)) = matched {
            let start_line = i + 1;
            let end_line = if is_python {
                find_block_end_indent(&lines, i)
            } else {
                find_block_end_brace(&lines, i)
            }
            .max(start_line)
            .min(total_lines);

            let step_num = steps.len() + 1;
            steps.push(CodeFlowStep {
                step_number: step_num,
                id: format!("step-{step_num}"),
                title,
                kind,
                summary,
                start_line,
                end_line,
                calls: Vec::new(),
            });
            // 跳過此區塊內部，避免把巢狀匿名閉包過度拆碎；但若整個檔案是一個大 React Component，允許掃描內部主要 handlers
            if end_line > start_line + 120 {
                i += 1;
            } else {
                i = end_line;
            }
            continue;
        }
        i += 1;
    }

    // 若為設定檔／短腳本無法抓出函式，按區塊切分為 1~4 個閱讀步驟
    if steps.is_empty() {
        let chunk = (total_lines / 3).max(20);
        let mut cur = 1usize;
        while cur <= total_lines && steps.len() < 4 {
            let end = (cur + chunk - 1).min(total_lines);
            let n = steps.len() + 1;
            steps.push(CodeFlowStep {
                step_number: n,
                id: format!("step-{n}"),
                title: format!("區塊 {n}（L{cur}–L{end}）"),
                kind: if n == 1 { "entry" } else { "function" }.to_string(),
                summary: format!("檢視第 {cur} 至第 {end} 行程式碼內容，可點上方「Gemini 深度解析進程」取得白話流程圖。"),
                start_line: cur,
                end_line: end,
                calls: Vec::new(),
            });
            cur = end + 1;
        }
    }

    let summary = format!(
        "本地靜態解析完成（{language} · 共 {total_lines} 行 · 擷取 {} 個關鍵步驟）。點選左側任一節點或按「▶ 播放進程」即可動畫追蹤對應程式碼。",
        steps.len()
    );

    CodeFlowAnalyzeResponse {
        path: path.to_string(),
        language,
        total_lines,
        mode: "local_static".to_string(),
        model_used: None,
        warning: None,
        summary,
        steps,
    }
}

/// 透過 Google AI Studio Gemini API 產生高可讀性繁體中文程式碼進程流程圖與行號對應
pub async fn analyze_code_with_gemini(
    repo_root: &Path,
    path: &str,
    content: &str,
    model: Option<&str>,
) -> CodeFlowAnalyzeResponse {
    let language = detect_code_language(path);
    let lines: Vec<&str> = content.lines().collect();
    let total_lines = lines.len().max(1);

    // 附帶行號送給 Gemini（超長檔案截斷前 450 行以兼顧精準度與速度）
    let numbered: String = lines
        .iter()
        .take(450)
        .enumerate()
        .map(|(idx, l)| format!("{:4} | {l}", idx + 1))
        .collect::<Vec<_>>()
        .join("\n");

    let system_prompt = "你是資深程式碼閱讀導師（繁體中文）。\
        請閱讀附帶行號的程式碼，整理出 4 到 10 個「由上而下、依執行進程排列」的關鍵步驟流程圖，幫助開發者最快看懂這個檔案在做什麼。\n\
        嚴格只回傳 JSON（不要有多餘前言）：\n\
        {\n\
          \"summary\": \"一句話總結這個檔案的核心職責與架構流程\",\n\
          \"steps\": [\n\
            {\n\
              \"title\": \"精簡步驟標題（4-12字）\",\n\
              \"kind\": \"entry\" | \"struct\" | \"function\" | \"branch\" | \"io\" | \"export\",\n\
              \"summary\": \"白話解說此步驟做什麼、資料如何流動（1-2句）\",\n\
              \"startLine\": 1,\n\
              \"endLine\": 20,\n\
              \"calls\": [\"呼叫到的關鍵函式或元件名稱\"]\n\
            }\n\
          ]\n\
        }";

    let user_msg = format!(
        "檔案路徑：{path}\n程式語言：{language}（總行數 {total_lines}）\n\n```\n{numbered}\n```"
    );

    let res = crate::google_auth::call_gemini_chat_with_model(
        repo_root,
        Some(system_prompt),
        &[("user".to_string(), user_msg)],
        model,
        true,
        false,
        65,
    )
    .await;

    match res {
        Ok(out) => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct RawStep {
                title: String,
                #[serde(default)]
                kind: Option<String>,
                #[serde(default)]
                summary: String,
                #[serde(default)]
                start_line: usize,
                #[serde(default)]
                end_line: usize,
                #[serde(default)]
                calls: Vec<String>,
            }
            #[derive(Deserialize)]
            struct RawResp {
                #[serde(default)]
                summary: String,
                #[serde(default)]
                steps: Vec<RawStep>,
            }

            let cleaned = out
                .text
                .trim()
                .trim_start_matches("```json")
                .trim_start_matches("```")
                .trim_end_matches("```")
                .trim();

            if let Ok(parsed) = serde_json::from_str::<RawResp>(cleaned) {
                if !parsed.steps.is_empty() {
                    let steps: Vec<CodeFlowStep> = parsed
                        .steps
                        .into_iter()
                        .enumerate()
                        .map(|(idx, s)| {
                            let sl = s.start_line.clamp(1, total_lines);
                            let el = s.end_line.clamp(sl, total_lines);
                            CodeFlowStep {
                                step_number: idx + 1,
                                id: format!("step-{}", idx + 1),
                                title: s.title,
                                kind: s.kind.unwrap_or_else(|| "function".to_string()),
                                summary: s.summary,
                                start_line: sl,
                                end_line: el,
                                calls: s.calls,
                            }
                        })
                        .collect();
                    return CodeFlowAnalyzeResponse {
                        path: path.to_string(),
                        language,
                        total_lines,
                        mode: "gemini_deep".to_string(),
                        model_used: Some(out.model_used),
                        warning: out.fallback_notice,
                        summary: if parsed.summary.trim().is_empty() {
                            format!("已完成 {path} 深度進程解析。")
                        } else {
                            parsed.summary
                        },
                        steps,
                    };
                }
            }
            let mut local = analyze_code_local(path, content);
            local.model_used = Some(out.model_used);
            local.warning = Some("Gemini 回應格式非預期 JSON，已保留本地靜態流程圖。".to_string());
            local
        }
        Err(err) => {
            let mut local = analyze_code_local(path, content);
            local.warning = Some(err.message().to_string());
            local
        }
    }
}
