use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTabManifest {
    pub id: String,
    pub title: String,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_true")]
    pub backup_to_gdrive: bool,
    pub created_at: String,
    pub updated_at: String,
}

fn default_icon() -> String {
    "sparkle".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTabDetail {
    pub manifest: CustomTabManifest,
    pub html: String,
    pub data: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTabPlan {
    #[serde(default)]
    pub id: Option<String>,
    pub title: String,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub layout: String,
    #[serde(default)]
    pub data_fields: Vec<String>,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub api_endpoints: Vec<String>,
    #[serde(default)]
    pub preview_html: String,
    #[serde(default = "default_true")]
    pub backup_to_gdrive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTabChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTabGeminiDiscussRequest {
    #[serde(default)]
    pub messages: Vec<CustomTabChatMessage>,
    #[serde(default)]
    pub current_plan: Option<CustomTabPlan>,
    #[serde(default)]
    pub editing_tab_id: Option<String>,
    #[serde(default)]
    pub request_plan: bool,
    #[serde(default)]
    pub conversation_id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTabGeminiDiscussResponse {
    pub mode: String,
    pub model: String,
    pub reply: String,
    pub phase: String,
    pub plan: Option<CustomTabPlan>,
    pub conversation_id: Option<String>,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteCustomTabPlanRequest {
    pub plan: CustomTabPlan,
    #[serde(default)]
    pub conversation_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteCustomTabPlanResponse {
    pub ok: bool,
    pub tab: CustomTabDetail,
    pub mode: String,
    pub message: String,
}

pub fn custom_tabs_root(repo_root: &Path) -> PathBuf {
    repo_root.join(".nina-sui").join("custom_tabs")
}

pub fn sanitize_tab_id(raw: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    let trimmed = slug.trim_matches('-').to_string();
    if trimmed.len() >= 2 {
        trimmed.chars().take(40).collect()
    } else {
        format!("tab-{}", Utc::now().timestamp_millis() % 1_000_000)
    }
}

fn validate_tab_id(id: &str) -> Result<String, String> {
    let clean = id.trim();
    if clean.is_empty()
        || clean.contains("..")
        || clean.contains('/')
        || clean.contains('\\')
        || !clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!("無效的自訂分頁 ID：{id}"));
    }
    Ok(clean.to_string())
}

fn tab_dir(repo_root: &Path, id: &str) -> Result<PathBuf, String> {
    let valid = validate_tab_id(id)?;
    Ok(custom_tabs_root(repo_root).join(valid))
}

pub fn list_custom_tabs(repo_root: &Path) -> Vec<CustomTabManifest> {
    let root = custom_tabs_root(repo_root);
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut tabs = Vec::new();
    for entry in entries.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        let manifest_path = entry.path().join("manifest.json");
        if let Ok(raw) = fs::read_to_string(&manifest_path) {
            if let Ok(m) = serde_json::from_str::<CustomTabManifest>(&raw) {
                tabs.push(m);
            }
        }
    }
    tabs.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    tabs
}

pub fn get_custom_tab(repo_root: &Path, id: &str) -> Result<CustomTabDetail, String> {
    let dir = tab_dir(repo_root, id)?;
    let manifest_raw = fs::read_to_string(dir.join("manifest.json"))
        .map_err(|_| format!("找不到自訂分頁：{id}"))?;
    let manifest: CustomTabManifest =
        serde_json::from_str(&manifest_raw).map_err(|e| format!("解析分頁設定失敗：{e}"))?;
    let html = fs::read_to_string(dir.join("app.html")).unwrap_or_default();
    let data = fs::read_to_string(dir.join("data.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or_else(|| json!({}));
    Ok(CustomTabDetail {
        manifest,
        html,
        data,
    })
}

pub fn delete_custom_tab(repo_root: &Path, id: &str) -> Result<bool, String> {
    let dir = tab_dir(repo_root, id)?;
    if !dir.exists() {
        return Ok(false);
    }
    fs::remove_dir_all(&dir).map_err(|e| format!("刪除自訂分頁失敗：{e}"))?;
    Ok(true)
}

pub fn get_custom_tab_data(repo_root: &Path, id: &str) -> Result<Value, String> {
    let dir = tab_dir(repo_root, id)?;
    if !dir.join("manifest.json").exists() {
        return Err(format!("找不到自訂分頁：{id}"));
    }
    let val = fs::read_to_string(dir.join("data.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or_else(|| json!({}));
    Ok(val)
}

pub fn save_custom_tab_data(repo_root: &Path, id: &str, data: Value) -> Result<Value, String> {
    let dir = tab_dir(repo_root, id)?;
    if !dir.join("manifest.json").exists() {
        return Err(format!("找不到自訂分頁：{id}"));
    }
    let serialized = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
    fs::write(dir.join("data.json"), serialized).map_err(|e| format!("儲存分頁資料失敗：{e}"))?;
    Ok(data)
}

fn extract_json_object(raw: &str) -> Option<Value> {
    let trimmed = raw.trim();
    if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
        if v.is_object() {
            return Some(v);
        }
    }
    for fence in ["```json", "```JSON", "```"] {
        if let Some(start) = trimmed.find(fence) {
            let after = &trimmed[start + fence.len()..];
            if let Some(end) = after.find("```") {
                let candidate = after[..end].trim();
                if let Ok(v) = serde_json::from_str::<Value>(candidate) {
                    if v.is_object() {
                        return Some(v);
                    }
                }
            }
        }
    }
    if let (Some(s), Some(e)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if e > s {
            if let Ok(v) = serde_json::from_str::<Value>(&trimmed[s..=e]) {
                if v.is_object() {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn extract_html_document(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    for fence in ["```html", "```HTML", "```"] {
        if let Some(start) = trimmed.find(fence) {
            let after = &trimmed[start + fence.len()..];
            if let Some(end) = after.rfind("```") {
                let candidate = after[..end].trim();
                if candidate.contains("<html") || candidate.contains("<!DOCTYPE") || candidate.contains("<body") || candidate.contains("<div") {
                    return Some(candidate.to_string());
                }
            }
        }
    }
    if let Some(idx) = trimmed.find("<!DOCTYPE") {
        return Some(trimmed[idx..].trim().to_string());
    }
    if let Some(idx) = trimmed.find("<html") {
        return Some(trimmed[idx..].trim().to_string());
    }
    None
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn build_fallback_preview_html(plan: &CustomTabPlan) -> String {
    let features_li = if plan.features.is_empty() {
        "<li>互動式卡片清單與快速新增</li><li>自動持久化至本機並隨 Google Drive 同步</li>".to_string()
    } else {
        plan.features
            .iter()
            .map(|f| format!("<li>{}</li>", html_escape(f)))
            .collect::<Vec<_>>()
            .join("")
    };
    let fields_chips = plan
        .data_fields
        .iter()
        .map(|f| format!("<span class=\"chip\">{}</span>", html_escape(f)))
        .collect::<Vec<_>>()
        .join("");

    format!(
        r#"<!DOCTYPE html>
<html lang="zh-Hant">
<head>
<meta charset="utf-8" />
<style>
  body {{ margin:0; font-family:-apple-system,BlinkMacSystemFont,"Noto Sans TC",sans-serif; background:#faf7f2; color:#2b2622; padding:18px; }}
  .card {{ background:#fff; border:1px solid #e6dfd5; border-radius:14px; padding:16px 18px; margin-bottom:12px; box-shadow:0 2px 8px rgba(0,0,0,0.03); }}
  h1 {{ margin:0 0 6px; font-size:18px; }}
  p {{ margin:0; font-size:13px; color:#6b625a; }}
  .badge {{ display:inline-block; font-size:11px; padding:2px 8px; border-radius:999px; background:#f3e5dc; color:#9a4424; font-weight:600; margin-bottom:8px; }}
  ul {{ margin:8px 0 0; padding-left:18px; font-size:13px; line-height:1.65; }}
  .chips {{ display:flex; flex-wrap:wrap; gap:6px; margin-top:10px; }}
  .chip {{ font-size:11.5px; padding:3px 9px; border-radius:999px; border:1px solid #e0d6c8; background:#fdfbf7; }}
</style>
</head>
<body>
  <div class="card">
    <span class="badge">草圖即時預覽</span>
    <h1>{title}</h1>
    <p>{desc}</p>
    <div class="chips">{fields_chips}</div>
  </div>
  <div class="card">
    <strong>預計包含功能（{layout}）</strong>
    <ul>{features_li}</ul>
  </div>
</body>
</html>"#,
        title = html_escape(&plan.title),
        desc = html_escape(&plan.description),
        layout = html_escape(if plan.layout.is_empty() {
            "單頁工作台"
        } else {
            &plan.layout
        }),
    )
}

fn build_fallback_app_html(plan: &CustomTabPlan) -> String {
    let title = html_escape(&plan.title);
    let desc = html_escape(&plan.description);
    let features_json = serde_json::to_string(&plan.features).unwrap_or_else(|_| "[]".to_string());
    let fields_json = serde_json::to_string(&plan.data_fields).unwrap_or_else(|_| "[]".to_string());

    format!(
        r#"<!DOCTYPE html>
<html lang="zh-Hant">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>{title}</title>
<style>
  :root {{ --bg:#faf7f2; --card:#ffffff; --line:#e6dfd5; --ink:#26211d; --muted:#6f665e; --accent:#a04a2a; }}
  * {{ box-sizing:border-box; }}
  body {{ margin:0; font-family:-apple-system,BlinkMacSystemFont,"Noto Sans TC",sans-serif; background:var(--bg); color:var(--ink); padding:22px; }}
  .wrap {{ max-width:980px; margin:0 auto; display:flex; flex-direction:column; gap:16px; }}
  .hero {{ background:var(--card); border:1px solid var(--line); border-radius:14px; padding:18px 20px; display:flex; justify-content:space-between; align-items:center; gap:12px; flex-wrap:wrap; }}
  .hero h1 {{ margin:0 0 4px; font-size:20px; }}
  .hero p {{ margin:0; color:var(--muted); font-size:13px; }}
  .grid {{ display:grid; grid-template-columns:1fr 2fr; gap:16px; }}
  @media (max-width:760px) {{ .grid {{ grid-template-columns:1fr; }} }}
  .panel {{ background:var(--card); border:1px solid var(--line); border-radius:14px; padding:16px; }}
  .panel h2 {{ margin:0 0 12px; font-size:14.5px; }}
  .field {{ display:flex; flex-direction:column; gap:5px; margin-bottom:10px; font-size:12.5px; }}
  input, textarea, select {{ width:100%; padding:8px 10px; border:1px solid var(--line); border-radius:8px; font:inherit; background:#fff; }}
  button {{ border:none; border-radius:8px; padding:8px 14px; font:inherit; font-size:12.5px; font-weight:600; cursor:pointer; }}
  .btn-primary {{ background:var(--accent); color:#fff; }}
  .btn-ghost {{ background:transparent; color:var(--muted); border:1px solid var(--line); }}
  .item {{ border:1px solid var(--line); border-radius:10px; padding:12px; margin-bottom:8px; display:flex; justify-content:space-between; gap:10px; align-items:flex-start; }}
  .item.done {{ opacity:0.65; text-decoration:line-through; }}
  .meta {{ font-size:11.5px; color:var(--muted); margin-top:4px; }}
  .tags {{ display:flex; flex-wrap:wrap; gap:6px; margin-top:8px; }}
  .tag {{ font-size:11px; padding:2px 8px; border-radius:999px; background:#f3ebe2; color:#5a4f46; }}
</style>
</head>
<body>
<div class="wrap">
  <div class="hero">
    <div>
      <h1>{title}</h1>
      <p>{desc}</p>
      <div class="tags" id="feature-tags"></div>
    </div>
    <div style="font-size:12px;color:var(--muted);" id="counter">載入中...</div>
  </div>
  <div class="grid">
    <div class="panel">
      <h2>新增項目</h2>
      <form id="add-form">
        <div class="field"><label>標題</label><input id="f-title" required placeholder="輸入項目名稱..." /></div>
        <div class="field"><label>分類 / 標籤</label><input id="f-tag" placeholder="選填" /></div>
        <div class="field"><label>備註</label><textarea id="f-note" rows="3" placeholder="補充說明..."></textarea></div>
        <button type="submit" class="btn-primary">加入清單</button>
      </form>
    </div>
    <div class="panel">
      <h2>清單項目</h2>
      <div id="items-list"></div>
    </div>
  </div>
</div>
<script>
const FEATURES = {features_json};
const FIELDS = {fields_json};
let state = {{ items: [] }};

function render() {{
  const tagsEl = document.getElementById('feature-tags');
  tagsEl.innerHTML = FEATURES.slice(0, 6).map(f => `<span class="tag">${{escapeHtml(f)}}</span>`).join('');
  const doneCount = state.items.filter(x => x.done).length;
  document.getElementById('counter').textContent = `共 ${{state.items.length}} 項・已完成 ${{doneCount}} 項`;
  const listEl = document.getElementById('items-list');
  if (!state.items.length) {{
    listEl.innerHTML = '<div style="color:var(--muted);font-size:13px;padding:18px 0;text-align:center;">尚無資料，請由左側表單新增第一筆項目。</div>';
    return;
  }}
  listEl.innerHTML = state.items.map(item => `
    <div class="item ${{item.done ? 'done' : ''}}">
      <div>
        <label style="display:flex;align-items:center;gap:8px;cursor:pointer;">
          <input type="checkbox" ${{item.done ? 'checked' : ''}} onchange="toggleItem('${{item.id}}')" />
          <strong>${{escapeHtml(item.title)}}</strong>
          ${{item.tag ? `<span class="tag">${{escapeHtml(item.tag)}}</span>` : ''}}
        </label>
        ${{item.note ? `<div class="meta">${{escapeHtml(item.note)}}</div>` : ''}}
      </div>
      <button type="button" class="btn-ghost" onclick="removeItem('${{item.id}}')">刪除</button>
    </div>
  `).join('');
}}

function escapeHtml(s) {{
  return String(s || '').replace(/[&<>"']/g, c => ({{'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}}[c]));
}}

async function persist() {{
  if (window.ninaTab && window.ninaTab.saveData) {{
    await window.ninaTab.saveData(state);
  }}
}}

window.toggleItem = async (id) => {{
  state.items = state.items.map(x => x.id === id ? {{ ...x, done: !x.done }} : x);
  render();
  await persist();
}};

window.removeItem = async (id) => {{
  state.items = state.items.filter(x => x.id !== id);
  render();
  await persist();
}};

document.getElementById('add-form').addEventListener('submit', async (e) => {{
  e.preventDefault();
  const title = document.getElementById('f-title').value.trim();
  if (!title) return;
  const tag = document.getElementById('f-tag').value.trim();
  const note = document.getElementById('f-note').value.trim();
  state.items.unshift({{ id: 'it-' + Date.now(), title, tag, note, done: false, createdAt: new Date().toISOString() }});
  document.getElementById('f-title').value = '';
  document.getElementById('f-tag').value = '';
  document.getElementById('f-note').value = '';
  render();
  await persist();
  window.ninaTab?.notify('已儲存新項目');
}});

(async () => {{
  try {{
    const loaded = await window.ninaTab?.loadData();
    if (loaded && Array.isArray(loaded.items)) state = loaded;
  }} catch (e) {{}}
  render();
}})();
</script>
</body>
</html>"#
    )
}

#[allow(dead_code)]
fn guided_local_discuss(req: &CustomTabGeminiDiscussRequest, warning: Option<String>) -> CustomTabGeminiDiscussResponse {
    let last_user = req
        .messages
        .iter()
        .rev()
        .find(|m| m.role == "user")
        .map(|m| m.content.trim())
        .unwrap_or("自訂工作台");

    let should_plan = req.request_plan || req.current_plan.is_some() || req.messages.len() >= 2;
    if !should_plan {
        return CustomTabGeminiDiscussResponse {
            mode: "guided_local".to_string(),
            model: "local-guided".to_string(),
            reply: format!(
                "了解！您想打造與「{last_user}」相關的新分頁。\n\n在建立 Implementation Plan 前，請確認以下 2 件事：\n1. 此分頁需要記錄哪些欄位或清單？（例如：標題、狀態、連結、備註）\n2. 是否需要串接 nina-sui 現有資料（如月曆、Jira 或 GitLab）？\n\n也可以直接點擊「產生 Implementation Plan」立即看到即時預覽草圖！"
            ),
            phase: "discuss".to_string(),
            plan: None,
            conversation_id: req.conversation_id.clone(),
            warning,
        };
    }

    let mut plan = req.current_plan.clone().unwrap_or_else(|| {
        let title_short: String = last_user.chars().take(18).collect();
        CustomTabPlan {
            id: req.editing_tab_id.clone(),
            title: if title_short.is_empty() {
                "自訂工作台".to_string()
            } else {
                title_short
            },
            icon: "sparkle".to_string(),
            description: last_user.to_string(),
            layout: "左表單新增 + 右側互動清單與統計".to_string(),
            data_fields: vec!["標題".into(), "分類標籤".into(), "備註".into(), "完成狀態".into()],
            features: vec![
                "快速新增、勾選完成與刪除項目".into(),
                "自動儲存至 .nina-sui/custom_tabs/<id>/data.json".into(),
                "跨電腦隨 Google Drive 自動備份還原".into(),
            ],
            api_endpoints: vec![],
            preview_html: String::new(),
            backup_to_gdrive: true,
        }
    });

    if req.current_plan.is_some() && !last_user.is_empty() {
        plan.features.push(format!("補充調整：{last_user}"));
    }
    plan.preview_html = build_fallback_preview_html(&plan);

    CustomTabGeminiDiscussResponse {
        mode: "guided_local".to_string(),
        model: "local-guided".to_string(),
        reply: format!(
            "已為您整理「{}」的 Implementation Plan 並於右側渲染即時預覽！\n您可以繼續留言要求微調版面或功能，確認無誤後點選「確認執行並建立分頁」即可 0 秒啟用。",
            plan.title
        ),
        phase: "plan_ready".to_string(),
        plan: Some(plan),
        conversation_id: req.conversation_id.clone(),
        warning,
    }
}

/// 動態新增分頁 — Gemini 4 階段互動（詢問討論 → 建立含即時預覽的 Plan → 修改 Plan）
pub async fn run_custom_tab_gemini_discuss(
    repo_root: &Path,
    req: CustomTabGeminiDiscussRequest,
) -> CustomTabGeminiDiscussResponse {
    let existing_ctx = req
        .editing_tab_id
        .as_deref()
        .and_then(|id| get_custom_tab(repo_root, id).ok())
        .map(|t| {
            format!(
                "\n【目前正在修改的既有分頁】\nID: {}\n標題: {}\n說明: {}\n",
                t.manifest.id, t.manifest.title, t.manifest.description
            )
        })
        .unwrap_or_default();

    let plan_ctx = req
        .current_plan
        .as_ref()
        .and_then(|p| serde_json::to_string_pretty(p).ok())
        .map(|s| format!("\n【目前的 Implementation Plan】\n{s}\n"))
        .unwrap_or_default();

    let transcript = req
        .messages
        .iter()
        .map(|m| {
            let role = if m.role == "user" { "使用者" } else { "Gemini" };
            format!("{role}：{}", m.content.trim())
        })
        .collect::<Vec<_>>()
        .join("\n\n");

    let mode_hint = if req.request_plan || req.current_plan.is_some() {
        "請務必直接產出或更新完整的 Implementation Plan，設定 `phase: \"plan_ready\"`，並在 `plan.previewHtml` 提供一份精簡可即時渲染的 HTML 預覽（暖紙色 #faf7f2 風格、含模擬資料與真實版面配置，讓人一眼看懂完成後的樣子）。"
    } else {
        "若使用者需求還不夠清楚，請先以 `phase: \"discuss\"` 提出 2~3 個關鍵設計問題；若需求已明確，可直接進入 `phase: \"plan_ready\"` 並附上 `plan`（含 `previewHtml`）。"
    };

    let prompt = format!(
        "你是 nina-sui 的前端互動分頁架構師。使用者按下頂部「＋」按鈕，想透過與你對話自動建立一個可直接內嵌在 nina-sui 的動態沙盒分頁（免重啟 Docker，0 秒即時渲染）。\n\
        可用資料 API（只讀，由分頁透過 `window.ninaTab.fetchApi(path)` 呼叫）：`/api/calendar?month=YYYY-MM`、`/api/gcal?month=YYYY-MM`、`/api/jira/issues`、`/api/gitlab/merge-requests`、`/api/gitlab/projects`、`/api/pikmin`。\n\
        分頁自有資料持久化：`window.ninaTab.loadData()` 與 `window.ninaTab.saveData(obj)`。\n\
        {existing_ctx}{plan_ctx}\n\
        【對話紀錄】\n{transcript}\n\n\
        【指示】\n{mode_hint}\n\
        請嚴格只回傳一個合法 JSON 物件（不要多餘前言），格式如下：\n\
        {{\n\
          \"reply\": \"繁體中文回覆說明\",\n\
          \"phase\": \"discuss\" 或 \"plan_ready\",\n\
          \"plan\": null 或 {{\n\
            \"id\": null 或既有分頁ID,\n\
            \"title\": \"分頁短標題（2~8字）\",\n\
            \"icon\": \"sparkle\" | \"briefcase\" | \"calendar\" | \"activity\" | \"table\" | \"globe\",\n\
            \"description\": \"一句話描述用途\",\n\
            \"layout\": \"版面配置說明\",\n\
            \"dataFields\": [\"欄位1\", \"欄位2\"],\n\
            \"features\": [\"功能1\", \"功能2\"],\n\
            \"apiEndpoints\": [\"選填 /api/...\"],\n\
            \"previewHtml\": \"<!DOCTYPE html>...完整的精簡即時預覽 HTML...\"\n\
          }}\n\
        }}"
    );

    let gemini_res = crate::google_auth::call_gemini_chat_with_model(
        repo_root,
        None,
        &[("user".to_string(), prompt)],
        req.model.as_deref(),
        false,
        false,
        65,
    )
    .await;

    match gemini_res {
        Ok(out) => {
            let text = out.text;
            if let Some(val) = extract_json_object(&text) {
                let reply = val
                    .get("reply")
                    .and_then(|v| v.as_str())
                    .unwrap_or("已更新分頁設計規劃。")
                    .to_string();
                let phase = val
                    .get("phase")
                    .and_then(|v| v.as_str())
                    .unwrap_or(if val.get("plan").map(|p| p.is_object()).unwrap_or(false) {
                        "plan_ready"
                    } else {
                        "discuss"
                    })
                    .to_string();
                let mut plan: Option<CustomTabPlan> = if !req.request_plan && req.current_plan.is_none() {
                    None
                } else {
                    val.get("plan")
                        .filter(|v| v.is_object())
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                };
                if let Some(ref mut p) = plan {
                    if p.id.is_none() {
                        p.id = req.editing_tab_id.clone();
                    }
                    if p.preview_html.trim().is_empty() {
                        p.preview_html = build_fallback_preview_html(p);
                    }
                }
                let final_phase = if plan.is_some() {
                    "plan_ready".to_string()
                } else {
                    phase
                };
                return CustomTabGeminiDiscussResponse {
                    mode: "google_oauth_gemini".to_string(),
                    model: format!("Google Gemini · {}", out.model_used),
                    reply,
                    phase: final_phase,
                    plan,
                    conversation_id: req.conversation_id.clone(),
                    warning: out.fallback_notice,
                };
            }
            CustomTabGeminiDiscussResponse {
                mode: "google_oauth_gemini".to_string(),
                model: format!("Google Gemini · {}", out.model_used),
                reply: text,
                phase: "discuss".to_string(),
                plan: req.current_plan,
                conversation_id: req.conversation_id.clone(),
                warning: out.fallback_notice,
            }
        }
        Err(err) => {
            let msg = err.message().to_string();
            CustomTabGeminiDiscussResponse {
                mode: "error".to_string(),
                model: "Google Gemini".to_string(),
                reply: format!("⚠️ 無法連線 Google Gemini：{msg}"),
                phase: "error".to_string(),
                plan: req.current_plan,
                conversation_id: req.conversation_id.clone(),
                warning: Some(msg),
            }
        }
    }
}

/// 階段 4：確認 Implementation Plan 後，生成完整互動式 `app.html` 並永久寫入 `.nina-sui/custom_tabs/<id>/`（0 秒即時渲染）
pub async fn execute_custom_tab_plan(
    repo_root: &Path,
    req: ExecuteCustomTabPlanRequest,
) -> Result<ExecuteCustomTabPlanResponse, String> {
    let title = req.plan.title.trim();
    if title.is_empty() {
        return Err("分頁標題不可為空".to_string());
    }

    let id = req
        .plan
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(validate_tab_id)
        .transpose()?
        .unwrap_or_else(|| sanitize_tab_id(title));

    let dir = custom_tabs_root(repo_root).join(&id);
    fs::create_dir_all(&dir).map_err(|e| format!("建立自訂分頁目錄失敗：{e}"))?;

    let plan_json = serde_json::to_string_pretty(&req.plan).unwrap_or_default();
    let build_prompt = format!(
        "請根據下方已確認的 Implementation Plan，產生一份完整、美觀、可直接互動使用的單檔 HTML 應用程式（<!DOCTYPE html>...</html>），內嵌於 nina-sui 沙盒分頁中。\n\n\
        【嚴格技術規範】\n\
        1. 單一完整 HTML 檔案（inline CSS + inline vanilla JavaScript，不可依賴外部 CDN 或外部字型，確保內網離線可秒開）。\n\
        2. 視覺風格請與 nina-sui 一致：暖紙色背景 `#faf7f2`、純白卡片 `#ffffff`、細緻邊框 `#e6dfd5`、深墨文字 `#26211d`、強調赤陶橘 `#a04a2a`、圓角 12px。\n\
        3. 持久化儲存請使用主視窗注入的 `window.ninaTab` SDK：\n\
           - `const data = await window.ninaTab.loadData();`\n\
           - `await window.ninaTab.saveData(data);`\n\
           - `window.ninaTab.notify('提示訊息');`\n\
           - 若需讀取 nina-sui API：`const res = await window.ninaTab.fetchApi('/api/...');`\n\
        4. 請完整實作所有互動功能（新增、篩選、編輯、刪除、統計卡片等），不可只是靜態頁面。\n\
        5. 請只輸出完整 HTML 程式碼，不要加多餘解釋。\n\n\
        【已確認的 Implementation Plan】\n{plan_json}"
    );

    let gemini_res = crate::google_auth::call_gemini_chat_with_model(
        repo_root,
        None,
        &[("user".to_string(), build_prompt)],
        None,
        false,
        false,
        75,
    )
    .await;

    let (html, mode) = match gemini_res {
        Ok(out) => {
            if let Some(extracted) = extract_html_document(&out.text) {
                (extracted, "gemini_api".to_string())
            } else {
                (build_fallback_app_html(&req.plan), "local_template".to_string())
            }
        }
        Err(_) => (build_fallback_app_html(&req.plan), "local_template".to_string()),
    };

    let now = Utc::now().to_rfc3339();
    let created_at = fs::read_to_string(dir.join("manifest.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<CustomTabManifest>(&s).ok())
        .map(|m| m.created_at)
        .unwrap_or_else(|| now.clone());

    let manifest = CustomTabManifest {
        id: id.clone(),
        title: title.to_string(),
        icon: if req.plan.icon.trim().is_empty() {
            "sparkle".to_string()
        } else {
            req.plan.icon.trim().to_string()
        },
        description: req.plan.description.trim().to_string(),
        backup_to_gdrive: req.plan.backup_to_gdrive,
        created_at,
        updated_at: now,
    };

    fs::write(
        dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("寫入 manifest.json 失敗：{e}"))?;
    fs::write(dir.join("app.html"), &html).map_err(|e| format!("寫入 app.html 失敗：{e}"))?;
    if !dir.join("data.json").exists() {
        fs::write(dir.join("data.json"), "{}\n").map_err(|e| format!("建立 data.json 失敗：{e}"))?;
    }

    let detail = get_custom_tab(repo_root, &id)?;
    let _ = crate::gdrive_sync::export_portable_workspace_bundle(repo_root);
    Ok(ExecuteCustomTabPlanResponse {
        ok: true,
        tab: detail,
        mode,
        message: format!("已建立並即時啟用分頁「{}」", manifest.title),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn custom_tab_plan_execute_and_data_crud_works() {
        let dir = tempdir().unwrap();

        // 未登入 Google 時嚴格回傳 error，絕不靜默降級成假本地模板偷跑 Plan
        let discuss = run_custom_tab_gemini_discuss(
            dir.path(),
            CustomTabGeminiDiscussRequest {
                messages: vec![CustomTabChatMessage {
                    role: "user".to_string(),
                    content: "建立一個 API 壓測紀錄儀表板".to_string(),
                }],
                current_plan: None,
                editing_tab_id: None,
                request_plan: true,
                conversation_id: None,
                model: None,
            },
        )
        .await;
        assert_eq!(discuss.phase, "error");
        assert!(discuss.plan.is_none());

        // 驗證 execute_custom_tab_plan 與資料 CRUD 正常運作
        let local_plan = guided_local_discuss(
            &CustomTabGeminiDiscussRequest {
                messages: vec![CustomTabChatMessage {
                    role: "user".to_string(),
                    content: "建立一個 API 壓測紀錄儀表板".to_string(),
                }],
                current_plan: None,
                editing_tab_id: None,
                request_plan: true,
                conversation_id: None,
                model: None,
            },
            None,
        )
        .plan
        .unwrap();
        assert!(local_plan.preview_html.contains("<!DOCTYPE html>"));
        let plan = local_plan;

        let exec = execute_custom_tab_plan(
            dir.path(),
            ExecuteCustomTabPlanRequest {
                plan,
                conversation_id: None,
            },
        )
        .await
        .unwrap();
        assert!(exec.ok);
        let tab_id = exec.tab.manifest.id.clone();

        let listed = list_custom_tabs(dir.path());
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, tab_id);

        let saved_data = save_custom_tab_data(
            dir.path(),
            &tab_id,
            json!({ "items": [{ "title": "P99 < 120ms" }] }),
        )
        .unwrap();
        assert_eq!(saved_data["items"][0]["title"], "P99 < 120ms");
        let loaded = get_custom_tab_data(dir.path(), &tab_id).unwrap();
        assert_eq!(loaded["items"][0]["title"], "P99 < 120ms");

        assert!(delete_custom_tab(dir.path(), &tab_id).unwrap());
        assert!(list_custom_tabs(dir.path()).is_empty());
    }
}
