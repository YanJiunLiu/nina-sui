import React, { useCallback, useEffect, useMemo, useState } from 'react';
import type {
  JiraAuthMode,
  JiraConfigPublic,
  JiraConnectionTestResult,
  JiraIssueDetail,
  JiraIssueDraft,
  JiraIssueSummary,
  JiraSearchResponse,
} from '../types/companion';
import {
  IconBriefcase,
  IconCheck,
  IconExternal,
  IconFileText,
  IconPlus,
  IconRefresh,
  IconSave,
  IconSearch,
  IconSend,
  IconSettings,
} from './Icons';

interface JiraViewProps {
  onNotify: (message: string, isError?: boolean) => void;
  onExportedToZdoc?: () => void;
}

type UploadTarget = 'comment' | 'append_description' | 'replace_description';
type DetailTab = 'compose' | 'view';

const JQL_PRESETS = [
  {
    id: 'my-open',
    label: '指派給我（未完成）',
    jql: 'assignee = currentUser() AND resolution = Unresolved ORDER BY updated DESC',
  },
  {
    id: 'my-all',
    label: '指派給我（全部）',
    jql: 'assignee = currentUser() ORDER BY updated DESC',
  },
  {
    id: 'recent',
    label: '最近更新',
    jql: 'updated >= -14d ORDER BY updated DESC',
  },
];

function pad2(n: number): string {
  return String(n).padStart(2, '0');
}

function getLocalTodayKey(): string {
  const d = new Date();
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
}

async function readApiError(res: Response, fallback: string): Promise<string> {
  const txt = await res.text();
  if (!txt) return fallback;
  try {
    const parsed = JSON.parse(txt) as { error?: string };
    if (parsed.error) return parsed.error;
  } catch {
    // ignore
  }
  return txt;
}

function formatDateShort(raw: string): string {
  if (!raw) return '';
  return raw.slice(0, 10);
}

export const JiraView: React.FC<JiraViewProps> = ({ onNotify, onExportedToZdoc }) => {
  const [config, setConfig] = useState<JiraConfigPublic | null>(null);
  const [configOpen, setConfigOpen] = useState(false);

  // Config form state
  const [baseUrl, setBaseUrl] = useState('');
  const [authMode, setAuthMode] = useState<JiraAuthMode>('pat');
  const [username, setUsername] = useState('');
  const [secretInput, setSecretInput] = useState('');
  const [ignoreTls, setIgnoreTls] = useState(false);
  const [apiVersion, setApiVersion] = useState('2');
  const [savingConfig, setSavingConfig] = useState(false);
  const [testingConn, setTestingConn] = useState(false);
  const [testResult, setTestResult] = useState<JiraConnectionTestResult | null>(null);

  // Issue list & search state
  const [jql, setJql] = useState(JQL_PRESETS[0].jql);
  const [issues, setIssues] = useState<JiraIssueSummary[]>([]);
  const [totalIssues, setTotalIssues] = useState(0);
  const [loadingIssues, setLoadingIssues] = useState(false);
  const [listError, setListError] = useState<string | null>(null);
  const [filterText, setFilterText] = useState('');
  const [directKeyInput, setDirectKeyInput] = useState('');

  // Selected issue & detail
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [issueDetail, setIssueDetail] = useState<JiraIssueDetail | null>(null);
  const [loadingDetail, setLoadingDetail] = useState(false);
  const [detailTab, setDetailTab] = useState<DetailTab>('compose');

  // Local drafts per issue key
  const [drafts, setDrafts] = useState<Record<string, JiraIssueDraft>>({});
  const [savingDraft, setSavingDraft] = useState(false);

  // Upload options
  const [uploadTarget, setUploadTarget] = useState<UploadTarget>('comment');
  const [convertMarkdown, setConvertMarkdown] = useState(true);
  const [uploading, setUploading] = useState(false);
  const [confirmReplace, setConfirmReplace] = useState(false);

  const loadConfigAndDrafts = useCallback(async () => {
    try {
      const [cfgRes, draftRes] = await Promise.all([
        fetch('/api/jira/config'),
        fetch('/api/jira/drafts'),
      ]);
      if (cfgRes.ok) {
        const cfg: JiraConfigPublic = await cfgRes.json();
        setConfig(cfg);
        setBaseUrl(cfg.baseUrl || '');
        setAuthMode((cfg.authMode as JiraAuthMode) || 'pat');
        setUsername(cfg.username || '');
        setIgnoreTls(Boolean(cfg.ignoreTlsErrors));
        setApiVersion(cfg.apiVersion || '2');
        if (cfg.defaultJql) setJql(cfg.defaultJql);
        if (!cfg.configured) {
          setConfigOpen(true);
        }
      }
      if (draftRes.ok) {
        const d = (await draftRes.json()) as { drafts?: Record<string, JiraIssueDraft> };
        setDrafts(d.drafts ?? {});
      }
    } catch (err) {
      onNotify(err instanceof Error ? `載入 Jira 設定失敗：${err.message}` : '載入設定失敗', true);
    }
  }, [onNotify]);

  const fetchIssues = useCallback(
    async (targetJql?: string) => {
      const activeJql = (targetJql ?? jql).trim();
      setLoadingIssues(true);
      setListError(null);
      try {
        const res = await fetch(
          `/api/jira/issues?jql=${encodeURIComponent(activeJql)}&maxResults=50`
        );
        if (!res.ok) {
          throw new Error(await readApiError(res, `HTTP ${res.status}`));
        }
        const data: JiraSearchResponse = await res.json();
        setIssues(data.issues);
        setTotalIssues(data.total);
      } catch (err) {
        const msg = err instanceof Error ? err.message : '拉取 Jira 卡片失敗';
        setListError(msg);
      } finally {
        setLoadingIssues(false);
      }
    },
    [jql]
  );

  const fetchIssueDetail = useCallback(
    async (issueKey: string) => {
      const key = issueKey.trim().toUpperCase();
      if (!key) return;
      setSelectedKey(key);
      setConfirmReplace(false);
      setLoadingDetail(true);
      try {
        const res = await fetch(`/api/jira/issues/${encodeURIComponent(key)}`);
        if (!res.ok) {
          throw new Error(await readApiError(res, `HTTP ${res.status}`));
        }
        const detail: JiraIssueDetail = await res.json();
        setIssueDetail(detail);
      } catch (err) {
        onNotify(err instanceof Error ? err.message : `讀取 ${key} 失敗`, true);
      } finally {
        setLoadingDetail(false);
      }
    },
    [onNotify]
  );

  useEffect(() => {
    loadConfigAndDrafts();
  }, [loadConfigAndDrafts]);

  useEffect(() => {
    if (config?.configured) {
      fetchIssues(config.defaultJql);
    }
  }, [config?.configured, config?.defaultJql, fetchIssues]);

  const handleSaveConfig = async (e: React.FormEvent) => {
    e.preventDefault();
    setSavingConfig(true);
    setTestResult(null);
    try {
      const res = await fetch('/api/jira/config', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          baseUrl: baseUrl.trim(),
          authMode,
          username: username.trim() || null,
          secret: secretInput.trim() || null,
          clearSecret: false,
          defaultJql: jql.trim() || null,
          ignoreTlsErrors: ignoreTls,
          apiVersion,
        }),
      });
      if (!res.ok) throw new Error(await readApiError(res, `HTTP ${res.status}`));
      const updated: JiraConfigPublic = await res.json();
      setConfig(updated);
      setSecretInput('');
      onNotify('已儲存 Jira 連線設定');
    } catch (err) {
      onNotify(err instanceof Error ? err.message : '儲存設定失敗', true);
    } finally {
      setSavingConfig(false);
    }
  };

  const handleTestConnection = async () => {
    setTestingConn(true);
    setTestResult(null);
    try {
      const res = await fetch('/api/jira/test', { method: 'POST' });
      const result: JiraConnectionTestResult = await res.json();
      setTestResult(result);
      if (result.ok) {
        onNotify(result.message);
        setConfigOpen(false);
        await fetchIssues();
      } else {
        onNotify(result.message, true);
      }
    } catch (err) {
      onNotify(err instanceof Error ? `測試連線失敗：${err.message}` : '測試連線失敗', true);
    } finally {
      setTestingConn(false);
    }
  };

  const currentDraftContent = selectedKey ? (drafts[selectedKey]?.content ?? '') : '';

  const setCurrentDraftContent = (content: string) => {
    if (!selectedKey) return;
    setDrafts((prev) => ({
      ...prev,
      [selectedKey]: {
        key: selectedKey,
        content,
        updatedAt: new Date().toISOString(),
      },
    }));
  };

  const handleSaveDraft = async () => {
    if (!selectedKey) return;
    setSavingDraft(true);
    try {
      const res = await fetch(`/api/jira/drafts/${encodeURIComponent(selectedKey)}`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ content: currentDraftContent }),
      });
      if (!res.ok) throw new Error(await readApiError(res, `HTTP ${res.status}`));
      onNotify(`已儲存 ${selectedKey} 本地草稿`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : '儲存草稿失敗', true);
    } finally {
      setSavingDraft(false);
    }
  };

  const handleUploadToJira = async () => {
    if (!selectedKey) return;
    const text = currentDraftContent.trim();
    if (!text) {
      onNotify('請先輸入要上傳的內容', true);
      return;
    }

    if (uploadTarget === 'replace_description' && !confirmReplace) {
      setConfirmReplace(true);
      return;
    }

    setUploading(true);
    try {
      // Also persist local draft before uploading
      await fetch(`/api/jira/drafts/${encodeURIComponent(selectedKey)}`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ content: currentDraftContent }),
      });

      if (uploadTarget === 'comment') {
        const res = await fetch(`/api/jira/issues/${encodeURIComponent(selectedKey)}/comment`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            body: text,
            convertMarkdown,
          }),
        });
        if (!res.ok) throw new Error(await readApiError(res, `HTTP ${res.status}`));
        onNotify(`已上傳留言至 ${selectedKey}`);
      } else {
        const mode = uploadTarget === 'replace_description' ? 'replace' : 'append';
        const res = await fetch(
          `/api/jira/issues/${encodeURIComponent(selectedKey)}/description`,
          {
            method: 'PUT',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              content: text,
              mode,
              convertMarkdown,
            }),
          }
        );
        if (!res.ok) throw new Error(await readApiError(res, `HTTP ${res.status}`));
        const updated: JiraIssueDetail = await res.json();
        setIssueDetail(updated);
        onNotify(
          mode === 'replace'
            ? `已覆寫更新 ${selectedKey} 描述`
            : `已附加內容至 ${selectedKey} 描述後方`
        );
      }
      setConfirmReplace(false);
      await fetchIssueDetail(selectedKey);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : '上傳至 Jira 失敗', true);
    } finally {
      setUploading(false);
    }
  };

  const handleExportToZdoc = async () => {
    if (!selectedKey) return;
    const content =
      currentDraftContent.trim() || issueDetail?.issue.description?.trim() || '（無內容）';
    try {
      const res = await fetch(`/api/jira/issues/${encodeURIComponent(selectedKey)}/export-zdoc`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          summary: issueDetail?.issue.summary ?? null,
          content,
        }),
      });
      if (!res.ok) throw new Error(await readApiError(res, `HTTP ${res.status}`));
      onNotify(`已匯出至 zdoc/jira/${selectedKey}.md`);
      onExportedToZdoc?.();
    } catch (err) {
      onNotify(err instanceof Error ? err.message : '匯出失敗', true);
    }
  };

  const handleAddToTodayWork = async () => {
    if (!issueDetail) return;
    const today = getLocalTodayKey();
    const month = today.slice(0, 7);
    try {
      const getRes = await fetch(`/api/calendar?month=${encodeURIComponent(month)}`);
      if (!getRes.ok) throw new Error(`HTTP ${getRes.status}`);
      const mData = await getRes.json();
      const rec = mData.records?.[today];
      const existingWorks = rec?.workTasks ?? [];
      if (existingWorks.some((w: { jiraKey?: string | null }) => w.jiraKey === issueDetail.issue.key)) {
        onNotify(`${issueDetail.issue.key} 已在今日工作清單中`);
        return;
      }
      const nextWork = [
        ...existingWorks,
        {
          id: `wk-jira-${Date.now().toString(36)}`,
          title: `[${issueDetail.issue.key}] ${issueDetail.issue.summary}`,
          done: false,
          priority: issueDetail.issue.priority.toLowerCase().includes('high') ? 'high' : 'medium',
          estimatedMinutes: null,
          definitionOfDone: `完成 ${issueDetail.issue.key} 並更新 Jira 進度`,
          subtasks: [],
          grillSummary: null,
          grillTranscript: [],
          jiraKey: issueDetail.issue.key,
          createdAt: new Date().toISOString(),
        },
      ];
      const putRes = await fetch(`/api/calendar/${encodeURIComponent(today)}`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          breakfast: rec?.breakfast ?? { items: [], time: null },
          lunch: rec?.lunch ?? { items: [], time: null },
          dinner: rec?.dinner ?? { items: [], time: null },
          snack: null,
          weightKg: rec?.weightKg ?? null,
          note: '',
          routineTasks: rec?.routineTasks ?? [],
          workTasks: nextWork,
        }),
      });
      if (!putRes.ok) throw new Error(await readApiError(putRes, `HTTP ${putRes.status}`));
      onNotify(`已加入 ${issueDetail.issue.key} 至今日（${today}）工作清單`);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : '加入工作清單失敗', true);
    }
  };

  const filteredIssues = useMemo(() => {
    const q = filterText.trim().toLowerCase();
    if (!q) return issues;
    return issues.filter(
      (i) =>
        i.key.toLowerCase().includes(q) ||
        i.summary.toLowerCase().includes(q) ||
        i.status.toLowerCase().includes(q)
    );
  }, [issues, filterText]);

  return (
    <div className="jira-stage">
      <div className="jira-container">
        {/* Top Action Bar */}
        <header className="jira-topbar">
          <div className="jira-topbar-left">
            <span className={`jira-status-pill ${config?.configured ? 'ok' : 'off'}`}>
              <span className={`status-dot ${config?.configured ? 'done' : 'idle'}`} />
              {config?.configured
                ? `Jira · ${config.baseUrl.replace(/^https?:\/\//, '')}`
                : '尚未連線 Jira'}
            </span>

            <div className="jira-presets">
              {JQL_PRESETS.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  className={`jira-preset-btn ${jql === p.jql ? 'active' : ''}`}
                  onClick={() => {
                    setJql(p.jql);
                    if (config?.configured) void fetchIssues(p.jql);
                  }}
                >
                  {p.label}
                </button>
              ))}
            </div>
          </div>

          <div className="jira-topbar-right">
            <div className="jira-jump-box">
              <input
                type="text"
                className="ui-input sm"
                placeholder="指定單號 (PROJ-123)"
                value={directKeyInput}
                onChange={(e) => setDirectKeyInput(e.target.value)}
              />
              <button
                type="button"
                className="btn-secondary btn-sm"
                onClick={() => fetchIssueDetail(directKeyInput)}
                disabled={!directKeyInput.trim() || !config?.configured}
              >
                開啟
              </button>
            </div>

            <button
              type="button"
              className={`btn-secondary btn-sm ${configOpen ? 'active' : ''}`}
              onClick={() => setConfigOpen((v) => !v)}
            >
              <IconSettings size={13} />
              連線設定
            </button>

            <button
              type="button"
              className="btn-icon sm"
              onClick={() => fetchIssues()}
              disabled={loadingIssues || !config?.configured}
              aria-label="重新拉取 Jira 卡片"
            >
              <IconRefresh size={14} />
            </button>
          </div>
        </header>

        {/* Corporate Self-Hosted Jira Connection Settings Panel */}
        {configOpen && (
          <form className="jira-config-card" onSubmit={handleSaveConfig}>
            <div className="jira-config-head">
              <strong>公司自架 Jira 連線設定</strong>
              <span className="jira-config-auth-note">
                公司若啟用手機 App 認證（2FA / SSO），請優先選用 Personal Access Token (PAT) 或瀏覽器 Cookie
              </span>
            </div>

            <div className="jira-config-grid">
              <div className="jira-field span-2">
                <label>Jira 網址</label>
                <input
                  type="url"
                  className="ui-input sm"
                  placeholder="https://jira.your-company.com"
                  value={baseUrl}
                  onChange={(e) => setBaseUrl(e.target.value)}
                  required
                />
              </div>

              <div className="jira-field">
                <label>認證方式</label>
                <select
                  className="ui-input sm"
                  value={authMode}
                  onChange={(e) => setAuthMode(e.target.value as JiraAuthMode)}
                >
                  <option value="pat">Personal Access Token（手機 App 2FA 推薦）</option>
                  <option value="cookie">瀏覽器 Session Cookie（無 PAT 時使用）</option>
                  <option value="basic">帳號密碼（Basic Auth）</option>
                </select>
              </div>

              <div className="jira-field">
                <label>REST API 版本</label>
                <select
                  className="ui-input sm"
                  value={apiVersion}
                  onChange={(e) => setApiVersion(e.target.value)}
                >
                  <option value="2">v2（公司自架 Server / Data Center 預設）</option>
                  <option value="3">v3（Atlassian Cloud）</option>
                </select>
              </div>

              {authMode === 'basic' && (
                <div className="jira-field">
                  <label>帳號（Username / Email）</label>
                  <input
                    type="text"
                    className="ui-input sm"
                    value={username}
                    onChange={(e) => setUsername(e.target.value)}
                    required
                  />
                </div>
              )}

              <div className={`jira-field ${authMode === 'basic' ? '' : 'span-2'}`}>
                <label>
                  {authMode === 'pat'
                    ? 'Personal Access Token (PAT)'
                    : authMode === 'cookie'
                      ? '瀏覽器 Cookie Header 字串'
                      : '密碼'}
                  {config?.hasSecret ? `（目前已存：${config.maskedSecret}，留空則沿用）` : ''}
                </label>
                <input
                  type="password"
                  className="ui-input sm"
                  placeholder={
                    authMode === 'pat'
                      ? '於 Jira 右上頭像 → Profile → Personal Access Tokens 建立'
                      : authMode === 'cookie'
                        ? '瀏覽器完成手機認證後，從 DevTools Network 複製 Cookie header'
                        : '輸入密碼'
                  }
                  value={secretInput}
                  onChange={(e) => setSecretInput(e.target.value)}
                />
              </div>

              <div className="jira-field span-2">
                <label>預設 JQL 查詢</label>
                <input
                  type="text"
                  className="ui-input sm mono"
                  value={jql}
                  onChange={(e) => setJql(e.target.value)}
                />
              </div>
            </div>

            <div className="jira-config-foot">
              <label className="jira-checkbox">
                <input
                  type="checkbox"
                  checked={ignoreTls}
                  onChange={(e) => setIgnoreTls(e.target.checked)}
                />
                <span>忽略公司內部自簽 TLS 憑證錯誤</span>
              </label>

              <div className="jira-config-btns">
                <button
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={handleTestConnection}
                  disabled={testingConn || savingConfig}
                >
                  {testingConn ? '測試中...' : '測試連線'}
                </button>
                <button type="submit" className="btn-primary btn-sm" disabled={savingConfig}>
                  <IconSave size={13} />
                  {savingConfig ? '儲存中...' : '儲存設定'}
                </button>
              </div>
            </div>

            {testResult && (
              <div className={`jira-test-banner ${testResult.ok ? 'ok' : 'err'}`}>
                {testResult.message}
              </div>
            )}
          </form>
        )}

        {/* Main 2-Column Workbench */}
        <div className="jira-workbench">
          {/* Left: Assigned Issues List */}
          <section className="jira-list-pane">
            <div className="jira-list-head">
              <div className="jira-search-box">
                <IconSearch size={13} />
                <input
                  type="text"
                  placeholder="篩選單號、標題或狀態"
                  value={filterText}
                  onChange={(e) => setFilterText(e.target.value)}
                />
              </div>
              <span className="jira-count-pill">{totalIssues}</span>
            </div>

            {listError && <div className="jira-error-box">{listError}</div>}

            <div className="jira-issue-list">
              {loadingIssues && issues.length === 0 ? (
                <div className="jira-empty">載入中...</div>
              ) : filteredIssues.length === 0 ? (
                <div className="jira-empty">
                  {config?.configured ? '無符合條件的卡片' : '請先完成上方 Jira 連線設定'}
                </div>
              ) : (
                filteredIssues.map((item) => {
                  const hasDraft = Boolean(drafts[item.key]?.content?.trim());
                  return (
                    <button
                      key={item.key}
                      type="button"
                      className={`jira-issue-row ${selectedKey === item.key ? 'active' : ''}`}
                      onClick={() => fetchIssueDetail(item.key)}
                    >
                      <div className="jira-row-top">
                        <span className="jira-key-badge">{item.key}</span>
                        <span className={`jira-status-tag ${item.statusCategory}`}>
                          {item.status}
                        </span>
                        {hasDraft && <span className="jira-draft-tag">草稿</span>}
                      </div>
                      <div className="jira-row-summary">{item.summary}</div>
                      <div className="jira-row-meta">
                        <span>{item.priority}</span>
                        <span>·</span>
                        <span>留言 {item.commentCount}</span>
                        <span>·</span>
                        <span>{formatDateShort(item.updated)}</span>
                      </div>
                    </button>
                  );
                })
              )}
            </div>
          </section>

          {/* Right: Issue Detail + Organize & Upload */}
          <section className="jira-detail-pane">
            {!selectedKey ? (
              <div className="jira-empty-detail">
                從左側選擇一張 Jira 卡片，或於右上角輸入單號開啟
              </div>
            ) : loadingDetail && !issueDetail ? (
              <div className="jira-empty-detail">正在載入 {selectedKey}...</div>
            ) : (
              <>
                <div className="jira-detail-head">
                  <div>
                    <div className="jira-detail-key-row">
                      <span className="jira-key-badge lg">{selectedKey}</span>
                      {issueDetail?.issue.status && (
                        <span className={`jira-status-tag ${issueDetail.issue.statusCategory}`}>
                          {issueDetail.issue.status}
                        </span>
                      )}
                      {issueDetail?.issue.priority && (
                        <span className="jira-prio-tag">{issueDetail.issue.priority}</span>
                      )}
                      {issueDetail?.issue.browseUrl && (
                        <a
                          href={issueDetail.issue.browseUrl}
                          target="_blank"
                          rel="noreferrer"
                          className="jira-ext-link"
                        >
                          開啟原卡 <IconExternal size={11} />
                        </a>
                      )}
                    </div>
                    <h2 className="jira-detail-title">
                      {issueDetail?.issue.summary || selectedKey}
                    </h2>
                  </div>

                  <div className="jira-detail-actions">
                    <button
                      type="button"
                      className="btn-secondary btn-sm"
                      onClick={handleAddToTodayWork}
                      disabled={!issueDetail}
                    >
                      <IconBriefcase size={12} />
                      加到今日工作
                    </button>
                    <button
                      type="button"
                      className="btn-secondary btn-sm"
                      onClick={handleExportToZdoc}
                    >
                      <IconFileText size={12} />
                      存成 zdoc
                    </button>
                  </div>
                </div>

                <div className="jira-detail-tabs">
                  <button
                    type="button"
                    className={`jira-dtab ${detailTab === 'compose' ? 'active' : ''}`}
                    onClick={() => setDetailTab('compose')}
                  >
                    整理與上傳
                  </button>
                  <button
                    type="button"
                    className={`jira-dtab ${detailTab === 'view' ? 'active' : ''}`}
                    onClick={() => setDetailTab('view')}
                  >
                    原描述與留言（{issueDetail?.comments.length ?? 0}）
                  </button>
                </div>

                {detailTab === 'compose' ? (
                  <div className="jira-compose-body">
                    <div className="jira-compose-toolbar">
                      <div className="jira-upload-modes">
                        <button
                          type="button"
                          className={`jira-mode-btn ${uploadTarget === 'comment' ? 'active' : ''}`}
                          onClick={() => {
                            setUploadTarget('comment');
                            setConfirmReplace(false);
                          }}
                        >
                          新增留言 (Comment)
                        </button>
                        <button
                          type="button"
                          className={`jira-mode-btn ${uploadTarget === 'append_description' ? 'active' : ''}`}
                          onClick={() => {
                            setUploadTarget('append_description');
                            setConfirmReplace(false);
                          }}
                        >
                          附加至描述 (Append)
                        </button>
                        <button
                          type="button"
                          className={`jira-mode-btn danger ${uploadTarget === 'replace_description' ? 'active' : ''}`}
                          onClick={() => {
                            setUploadTarget('replace_description');
                            setConfirmReplace(false);
                          }}
                        >
                          覆寫描述 (Replace)
                        </button>
                      </div>

                      {issueDetail?.issue.description && (
                        <button
                          type="button"
                          className="btn-ghost btn-sm"
                          onClick={() => setCurrentDraftContent(issueDetail.issue.description)}
                        >
                          <IconPlus size={12} />
                          帶入原描述
                        </button>
                      )}
                    </div>

                    <textarea
                      className="jira-compose-textarea"
                      placeholder="在此整理進度、分析紀錄或規格摘要（支援 Markdown）"
                      value={currentDraftContent}
                      onChange={(e) => {
                        setCurrentDraftContent(e.target.value);
                        setConfirmReplace(false);
                      }}
                    />

                    <div className="jira-compose-foot">
                      <label className="jira-checkbox">
                        <input
                          type="checkbox"
                          checked={convertMarkdown}
                          onChange={(e) => setConvertMarkdown(e.target.checked)}
                        />
                        <span>自動轉為 Jira Wiki 語法</span>
                      </label>

                      <div className="jira-compose-btns">
                        <button
                          type="button"
                          className="btn-secondary btn-sm"
                          onClick={handleSaveDraft}
                          disabled={savingDraft}
                        >
                          <IconSave size={12} />
                          {savingDraft ? '儲存中...' : '暫存草稿'}
                        </button>

                        <button
                          type="button"
                          className={`btn-primary ${confirmReplace ? 'jira-confirm-danger' : ''}`}
                          onClick={handleUploadToJira}
                          disabled={uploading || !currentDraftContent.trim()}
                        >
                          {confirmReplace ? <IconCheck size={13} /> : <IconSend size={13} />}
                          {uploading
                            ? '上傳中...'
                            : confirmReplace
                              ? `確認覆寫 ${selectedKey} 描述`
                              : uploadTarget === 'comment'
                                ? `上傳留言至 ${selectedKey}`
                                : uploadTarget === 'append_description'
                                  ? `附加至 ${selectedKey} 描述`
                                  : `覆寫 ${selectedKey} 描述`}
                        </button>
                      </div>
                    </div>
                  </div>
                ) : (
                  <div className="jira-view-body">
                    <div className="jira-section-box">
                      <div className="jira-section-title">Description</div>
                      <pre className="jira-pre">
                        {issueDetail?.issue.description?.trim() || '（無描述內容）'}
                      </pre>
                    </div>

                    <div className="jira-section-box">
                      <div className="jira-section-title">
                        Comments ({issueDetail?.comments.length ?? 0})
                      </div>
                      {!issueDetail || issueDetail.comments.length === 0 ? (
                        <div className="jira-empty sm">尚無留言</div>
                      ) : (
                        <div className="jira-comments-list">
                          {issueDetail.comments.map((c) => (
                            <div key={c.id} className="jira-comment-card">
                              <div className="jira-comment-head">
                                <strong>{c.author}</strong>
                                <span>{formatDateShort(c.created)}</span>
                              </div>
                              <pre className="jira-pre">{c.body}</pre>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  </div>
                )}
              </>
            )}
          </section>
        </div>
      </div>
    </div>
  );
};
