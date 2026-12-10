import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { isPlainEnter } from '../../utils/ime';
import { compareJiraKeysDesc } from '../../utils/jiraSort';
import { evaluateGoogleFeature } from '../../utils/googleGuard';
import type {
  ExecuteJiraPlanResponse,
  JiraAuthMode,
  JiraConfigPublic,
  JiraConnectionTestResult,
  JiraIssueDetail,
  JiraIssueDraft,
  JiraIssueSummary,
  JiraPlanSubtask,
  JiraSearchResponse,
  JiraWorkSyncResult,
} from '../../types/companion';
import { JiraGeminiModal } from './JiraGeminiModal';
import {
  IconBriefcase,
  IconCheck,
  IconExternal,
  IconPlus,
  IconRefresh,
  IconSave,
  IconSearch,
  IconSend,
  IconSettings,
  IconSparkle,
  IconTrash,
} from '../../shared/Icons';

interface JiraViewProps {
  onNotify: (message: string, isError?: boolean) => void;
  focusIssueKey?: string | null;
  onConsumedFocusKey?: () => void;
  googleAuth?: import('../../types/companion').GoogleAuthStatusPublic | null;
  onQuickGoogleLogin?: () => void;
  onOpenGoogleSettings?: () => void;
}

type UploadTarget = 'comment' | 'append_description' | 'replace_description';
type DetailTab = 'view' | 'compose';

const ASSIGNED_OPEN_JQL =
  'assignee = currentUser() AND resolution = Unresolved ORDER BY updated DESC';

// Module-level SWR cache so switching back to Jira tab renders instantaneously (0ms)
let cachedJiraConfig: JiraConfigPublic | null = null;
let cachedJiraDrafts: Record<string, JiraIssueDraft> | null = null;
let cachedJiraIssues: { issues: JiraIssueSummary[]; total: number } | null = null;
const cachedJiraDetails = new Map<string, JiraIssueDetail>();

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

export const JiraView: React.FC<JiraViewProps> = ({
  onNotify,
  focusIssueKey,
  onConsumedFocusKey,
  googleAuth,
  onQuickGoogleLogin,
  onOpenGoogleSettings,
}) => {
  const geminiGuard = evaluateGoogleFeature(googleAuth, 'gemini');
  const canUseGemini = geminiGuard.allowed;
  const [config, setConfig] = useState<JiraConfigPublic | null>(() => cachedJiraConfig);
  const [configOpen, setConfigOpen] = useState(false);

  // Config form state
  const [baseUrl, setBaseUrl] = useState(() => cachedJiraConfig?.baseUrl || '');
  const [authMode, setAuthMode] = useState<JiraAuthMode>(
    () => (cachedJiraConfig?.authMode as JiraAuthMode) || 'pat'
  );
  const [username, setUsername] = useState(() => cachedJiraConfig?.username || '');
  const [secretInput, setSecretInput] = useState('');
  const [ignoreTls, setIgnoreTls] = useState(() => Boolean(cachedJiraConfig?.ignoreTlsErrors));
  const [apiVersion, setApiVersion] = useState(() => cachedJiraConfig?.apiVersion || '2');
  const [savingConfig, setSavingConfig] = useState(false);
  const [testingConn, setTestingConn] = useState(false);
  const [testResult, setTestResult] = useState<JiraConnectionTestResult | null>(null);

  // Issue list & search state（固定僅顯示指派給我的未完成卡片，切換分頁 0ms 秒開快取）
  const [issues, setIssues] = useState<JiraIssueSummary[]>(() => cachedJiraIssues?.issues ?? []);
  const [totalIssues, setTotalIssues] = useState(() => cachedJiraIssues?.total ?? 0);
  const [loadingIssues, setLoadingIssues] = useState(false);
  const [listError, setListError] = useState<string | null>(null);
  const [filterText, setFilterText] = useState('');

  // Selected issue & detail (預設先看「原描述與留言」，再切右側「整理與上傳」)
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [issueDetail, setIssueDetail] = useState<JiraIssueDetail | null>(null);
  const [loadingDetail, setLoadingDetail] = useState(false);
  const [detailTab, setDetailTab] = useState<DetailTab>('view');
  const [geminiModalOpen, setGeminiModalOpen] = useState(false);
  const [syncingWork, setSyncingWork] = useState(false);
  const [lastWorkSyncMsg, setLastWorkSyncMsg] = useState<string | null>(null);

  // Local drafts per issue key
  const [drafts, setDrafts] = useState<Record<string, JiraIssueDraft>>(
    () => cachedJiraDrafts ?? {}
  );
  const [savingDraft, setSavingDraft] = useState(false);

  // Upload options
  const [uploadTarget, setUploadTarget] = useState<UploadTarget>('comment');
  const [convertMarkdown, setConvertMarkdown] = useState(true);
  const [uploading, setUploading] = useState(false);
  const [confirmReplace, setConfirmReplace] = useState(false);

  // Direct Sub-tasks editor state for the selected Jira card (Plan A: writes back to Jira Description & syncs Calendar)
  const [editableSubtasks, setEditableSubtasks] = useState<JiraPlanSubtask[]>([]);
  const [subtasksDirty, setSubtasksDirty] = useState(false);
  const [newSubtaskInput, setNewSubtaskInput] = useState('');
  const [savingSubtasks, setSavingSubtasks] = useState(false);
  const [dragSubIdx, setDragSubIdx] = useState<number | null>(null);
  const [dragOverSubIdx, setDragOverSubIdx] = useState<number | null>(null);

  const reorderSubtasks = (fromIdx: number, toIdx: number) => {
    if (fromIdx === toIdx || fromIdx < 0 || toIdx < 0) return;
    setEditableSubtasks((prev) => {
      if (fromIdx >= prev.length || toIdx >= prev.length) return prev;
      const next = [...prev];
      const [moved] = next.splice(fromIdx, 1);
      next.splice(toIdx, 0, moved);
      return next;
    });
    setSubtasksDirty(true);
  };

  const loadConfigAndDrafts = useCallback(async () => {
    try {
      const [cfgRes, draftRes] = await Promise.all([
        fetch('/api/jira/config'),
        fetch('/api/jira/drafts'),
      ]);
      if (cfgRes.ok) {
        const cfg: JiraConfigPublic = await cfgRes.json();
        cachedJiraConfig = cfg;
        setConfig(cfg);
        setBaseUrl(cfg.baseUrl || '');
        setAuthMode((cfg.authMode as JiraAuthMode) || 'pat');
        setUsername(cfg.username || '');
        setIgnoreTls(Boolean(cfg.ignoreTlsErrors));
        setApiVersion(cfg.apiVersion || '2');
        if (!cfg.configured) {
          setConfigOpen(true);
        }
      }
      if (draftRes.ok) {
        const d = (await draftRes.json()) as { drafts?: Record<string, JiraIssueDraft> };
        const nextDrafts = d.drafts ?? {};
        cachedJiraDrafts = nextDrafts;
        setDrafts(nextDrafts);
      }
    } catch (err) {
      onNotify(err instanceof Error ? `載入 Jira 設定失敗：${err.message}` : '載入設定失敗', true);
    }
  }, [onNotify]);

  const syncIssuesToTodayWork = useCallback(
    async (fetchedIssues: JiraIssueSummary[], showToast = false) => {
      if (fetchedIssues.length === 0) return;
      setSyncingWork(true);
      try {
        const res = await fetch('/api/calendar/sync-jira', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            date: getLocalTodayKey(),
            issues: fetchedIssues,
          }),
        });
        if (!res.ok) return;
        const result: JiraWorkSyncResult = await res.json();
        if (result.synced) {
          setLastWorkSyncMsg(result.message);
          if (showToast || result.addedCount > 0 || result.completedCount > 0) {
            onNotify(result.message);
          }
        }
      } catch {
        // silent background sync failure
      } finally {
        setSyncingWork(false);
      }
    },
    [onNotify]
  );

  const fetchIssues = useCallback(
    async (force = false) => {
      setLoadingIssues(true);
      setListError(null);
      try {
        const forceParam = force ? '&force=1' : '';
        const res = await fetch(
          `/api/jira/issues?jql=${encodeURIComponent(ASSIGNED_OPEN_JQL)}&maxResults=60${forceParam}`
        );
        if (!res.ok) {
          throw new Error(await readApiError(res, `HTTP ${res.status}`));
        }
        const data: JiraSearchResponse = await res.json();
        cachedJiraIssues = { issues: data.issues, total: data.total };
        setIssues(data.issues);
        setTotalIssues(data.total);
        // 自動嚴格同步 IEINBUIS-* 且 In Progress 至今日工作清單
        void syncIssuesToTodayWork(data.issues, false);
      } catch (err) {
        const msg = err instanceof Error ? err.message : '拉取 Jira 卡片失敗';
        setListError(msg);
      } finally {
        setLoadingIssues(false);
      }
    },
    [syncIssuesToTodayWork]
  );

  const fetchIssueDetail = useCallback(
    async (issueKey: string) => {
      const key = issueKey.trim().toUpperCase();
      if (!key) return;
      setSelectedKey(key);
      setConfirmReplace(false);

      // 0ms 即時預渲染：先用快取或列表既有資料顯示卡片描述與 Sub-tasks，背景補載最新留言
      const cachedDetail = cachedJiraDetails.get(key);
      const fromList = (cachedJiraIssues?.issues ?? []).find(
        (i) => i.key.toUpperCase() === key
      );
      if (cachedDetail) {
        setIssueDetail(cachedDetail);
        setEditableSubtasks(
          (cachedDetail.issue.subtasks ?? []).map((s) => ({
            title: s.title,
            done: s.done,
            completedAt: s.completedAt ?? null,
          }))
        );
        setSubtasksDirty(false);
      } else if (fromList) {
        setIssueDetail({ issue: fromList, comments: [] });
        setEditableSubtasks(
          (fromList.subtasks ?? []).map((s) => ({
            title: s.title,
            done: s.done,
            completedAt: s.completedAt ?? null,
          }))
        );
        setSubtasksDirty(false);
      }

      setLoadingDetail(true);
      try {
        const res = await fetch(`/api/jira/issues/${encodeURIComponent(key)}`);
        if (!res.ok) {
          throw new Error(await readApiError(res, `HTTP ${res.status}`));
        }
        const detail: JiraIssueDetail = await res.json();
        cachedJiraDetails.set(key, detail);
        setIssueDetail(detail);
        setEditableSubtasks(
          (detail.issue.subtasks ?? []).map((s) => ({
            title: s.title,
            done: s.done,
            completedAt: s.completedAt ?? null,
          }))
        );
        setSubtasksDirty(false);
        setNewSubtaskInput('');
      } catch (err) {
        onNotify(err instanceof Error ? err.message : `讀取 ${key} 失敗`, true);
      } finally {
        setLoadingDetail(false);
      }
    },
    [onNotify]
  );

  // 並行發送設定、草稿與清單查詢（消除兩段瀑布等待）
  useEffect(() => {
    void loadConfigAndDrafts();
    if (!cachedJiraConfig || cachedJiraConfig.configured) {
      void fetchIssues(false);
    }
  }, [loadConfigAndDrafts, fetchIssues]);

  // 從「月曆紀錄 → 工作清單」點擊「前往 Jira 編輯」跳轉時，自動鎖定開啟該單卡
  useEffect(() => {
    if (!focusIssueKey || !config?.configured) return;
    setDetailTab('view');
    void fetchIssueDetail(focusIssueKey);
    onConsumedFocusKey?.();
  }, [focusIssueKey, config?.configured, fetchIssueDetail, onConsumedFocusKey]);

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
          defaultJql: ASSIGNED_OPEN_JQL,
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

  const existingProjectKeys = useMemo(() => {
    const keys = new Set<string>(['IEINBUIS']);
    for (const i of issues) {
      const p = i.key.split('-')[0];
      if (p) keys.add(p.toUpperCase());
    }
    return Array.from(keys);
  }, [issues]);

  const handleAddSubtaskLocal = () => {
    const title = newSubtaskInput.trim();
    if (!title) return;
    setEditableSubtasks((prev) => [...prev, { title, done: false }]);
    setNewSubtaskInput('');
    setSubtasksDirty(true);
  };

  const handleSaveSubtasksToJira = async () => {
    if (!selectedKey) return;
    setSavingSubtasks(true);
    try {
      const cleaned = editableSubtasks
        .map((s) => ({
          title: s.title.trim(),
          done: s.done,
          completedAt: s.done ? s.completedAt || getLocalTodayKey() : null,
        }))
        .filter((s) => s.title.length > 0);
      const res = await fetch(`/api/jira/issues/${encodeURIComponent(selectedKey)}/subtasks`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          subtasks: cleaned,
          syncDate: getLocalTodayKey(),
        }),
      });
      if (!res.ok) throw new Error(await readApiError(res, `HTTP ${res.status}`));
      const updated: JiraIssueDetail = await res.json();
      cachedJiraDetails.set(selectedKey, updated);
      setIssueDetail(updated);
      setEditableSubtasks(
        (updated.issue.subtasks ?? []).map((s) => ({
          title: s.title,
          done: s.done,
          completedAt: s.completedAt ?? null,
        }))
      );
      setSubtasksDirty(false);
      // 原地更新本地列表快取，免重撈全部 60 張卡
      setIssues((prev) => {
        const next = prev.map((it) => (it.key === updated.issue.key ? updated.issue : it));
        if (cachedJiraIssues) {
          cachedJiraIssues = { ...cachedJiraIssues, issues: next };
        }
        return next;
      });
      onNotify(`已更新 ${selectedKey} 的 Sub-tasks 與完成日期，並同步至月曆工作清單`);
    } catch (err) {
      onNotify(err instanceof Error ? `寫回 Sub-tasks 失敗：${err.message}` : '寫回失敗', true);
    } finally {
      setSavingSubtasks(false);
    }
  };

  const handlePlanExecutedFromGemini = async (resp: ExecuteJiraPlanResponse) => {
    const firstKey = resp.results.find((r) => r.ok && r.issueKey)?.issueKey ?? null;
    const calPart = resp.syncedToCalendar ? '，已同步至月曆工作清單' : '';
    const failPart = resp.failedCount > 0 ? `（${resp.failedCount} 項失敗）` : '';
    onNotify(
      resp.succeededCount > 0
        ? `Implementation Plan 已執行完成：成功 ${resp.succeededCount} 項${failPart}${calPart}`
        : `Plan 執行失敗：${resp.results[0]?.message || '請檢查 Jira 連線與權限'}`,
      resp.succeededCount === 0
    );
    await fetchIssues();
    if (firstKey) {
      await fetchIssueDetail(firstKey);
    } else if (selectedKey) {
      await fetchIssueDetail(selectedKey);
    }
  };

  const filteredIssues = useMemo(() => {
    const q = filterText.trim().toLowerCase();
    const matched = !q
      ? issues
      : issues.filter(
          (i) =>
            i.key.toLowerCase().includes(q) ||
            i.summary.toLowerCase().includes(q) ||
            i.status.toLowerCase().includes(q)
        );
    // Main task 統一依 IEINBUIS-* 編號由大到小排序
    return [...matched].sort((a, b) => compareJiraKeysDesc(a.key, b.key));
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

            <span className="jira-scope-badge">指派給我（未完成）</span>
          </div>

          <div className="jira-topbar-right">
            <button
              type="button"
              className={`btn-primary btn-sm ${!canUseGemini ? 'is-google-locked' : ''}`}
              onClick={() => {
                if (!geminiGuard.allowed) {
                  if (geminiGuard.layer === 'login') {
                    onQuickGoogleLogin?.();
                    return;
                  }
                  onNotify(geminiGuard.reason, true);
                  onOpenGoogleSettings?.();
                  return;
                }
                setGeminiModalOpen(true);
              }}
              title={
                canUseGemini
                  ? '先與 Google Gemini 多輪討論釐清 → 再產生 Implementation Plan → 確認後執行 Jira 建卡／改卡'
                  : geminiGuard.reason
              }
            >
              <IconSparkle size={13} />
              {canUseGemini ? '詢問 Gemini' : '🔒 詢問 Gemini'}
            </button>

            <button
              type="button"
              className="btn-secondary btn-sm"
              onClick={() => void syncIssuesToTodayWork(issues, true)}
              disabled={syncingWork || issues.length === 0}
              title={lastWorkSyncMsg || '將指派給我的 IEINBUIS-* 進行中卡片同步至今日工作清單'}
            >
              <IconBriefcase size={12} />
              {syncingWork ? '同步中...' : '同步工作清單'}
            </button>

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
              onClick={() => fetchIssues(true)}
              disabled={loadingIssues || !config?.configured}
              aria-label="強制重新拉取 Jira 卡片"
              title="強制向公司 Jira 重新整理最新卡片"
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
                      onClick={() => {
                        if (selectedKey === item.key) {
                          setSelectedKey(null);
                          setIssueDetail(null);
                        } else {
                          void fetchIssueDetail(item.key);
                        }
                      }}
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
              <div className="jira-empty-detail">從左側選擇一張指派給我的未完成 Jira 卡片</div>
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
                </div>

                <div className="jira-detail-tabs">
                  <button
                    type="button"
                    className={`jira-dtab ${detailTab === 'view' ? 'active' : ''}`}
                    onClick={() => setDetailTab('view')}
                  >
                    原描述與留言（{issueDetail?.comments.length ?? 0}）
                  </button>
                  <button
                    type="button"
                    className={`jira-dtab ${detailTab === 'compose' ? 'active' : ''}`}
                    onClick={() => setDetailTab('compose')}
                  >
                    整理與上傳
                  </button>
                </div>

                {detailTab === 'view' ? (
                  <div className="jira-view-body">
                    {issueDetail?.issue.relatedIssues && issueDetail.issue.relatedIssues.length > 0 && (
                      <div className="jira-section-box">
                        <div className="jira-section-title">
                          關聯卡片（{issueDetail.issue.relatedIssues.length}）
                        </div>
                        <div className="jira-related-list">
                          {issueDetail.issue.relatedIssues.map((rel) => (
                            <button
                              key={`${rel.linkType}-${rel.key}`}
                              type="button"
                              className="jira-related-chip"
                              onClick={() => fetchIssueDetail(rel.key)}
                            >
                              <span className="jira-related-type">{rel.linkType}</span>
                              <strong>[{rel.key}]</strong>
                              <span>{rel.summary}</span>
                            </button>
                          ))}
                        </div>
                      </div>
                    )}

                    {/* Sub-tasks Direct Editor (Writes to Jira Description & Syncs Calendar Work List) */}
                    <div className="jira-section-box jira-subtasks-box">
                      <div className="jira-subtasks-head">
                        <div className="jira-section-title" style={{ margin: 0 }}>
                          Sub-tasks（
                          {editableSubtasks.filter((s) => s.done).length} /{' '}
                          {editableSubtasks.length}
                          {editableSubtasks.length > 0
                            ? ` · ${Math.round(
                                (editableSubtasks.filter((s) => s.done).length /
                                  editableSubtasks.length) *
                                  100
                              )}%`
                            : ''}
                          ）
                        </div>
                        <button
                          type="button"
                          className="btn-primary btn-sm"
                          onClick={handleSaveSubtasksToJira}
                          disabled={savingSubtasks || !subtasksDirty}
                        >
                          <IconSave size={12} />
                          {savingSubtasks ? '寫回 Jira 中...' : subtasksDirty ? '同步寫回 Jira' : '已與 Jira 一致'}
                        </button>
                      </div>

                      {editableSubtasks.length === 0 ? (
                        <div className="jira-empty sm" style={{ padding: '6px 0' }}>
                          此卡片尚無 Sub-tasks，可在下方新增或透過「詢問 Gemini」產生 Implementation Plan。
                        </div>
                      ) : (
                        <div className="jira-subtask-list">
                          {editableSubtasks.map((sub, idx) => (
                            <div
                              key={`${selectedKey}-sub-${idx}`}
                              className={`jira-subtask-row ${sub.done ? 'is-done' : ''} ${
                                dragSubIdx === idx ? 'is-dragging' : ''
                              } ${dragOverSubIdx === idx && dragSubIdx !== idx ? 'is-drag-over' : ''}`}
                              onDragOver={(e) => {
                                if (dragSubIdx === null) return;
                                e.preventDefault();
                                e.dataTransfer.dropEffect = 'move';
                                if (dragOverSubIdx !== idx) setDragOverSubIdx(idx);
                              }}
                              onDragLeave={() => {
                                if (dragOverSubIdx === idx) setDragOverSubIdx(null);
                              }}
                              onDrop={(e) => {
                                e.preventDefault();
                                if (dragSubIdx !== null && dragSubIdx !== idx) {
                                  reorderSubtasks(dragSubIdx, idx);
                                }
                                setDragSubIdx(null);
                                setDragOverSubIdx(null);
                              }}
                            >
                              <span
                                className="jira-subtask-drag-handle"
                                draggable
                                title="按住上下拖曳調整 Sub-task 順序"
                                aria-label="拖曳排序"
                                onDragStart={(e) => {
                                  setDragSubIdx(idx);
                                  e.dataTransfer.effectAllowed = 'move';
                                  e.dataTransfer.setData('text/plain', String(idx));
                                }}
                                onDragEnd={() => {
                                  setDragSubIdx(null);
                                  setDragOverSubIdx(null);
                                }}
                              >
                                ⠿
                              </span>
                              <input
                                type="checkbox"
                                checked={sub.done}
                                onChange={(e) => {
                                  const checked = e.target.checked;
                                  const today = getLocalTodayKey();
                                  setEditableSubtasks((prev) =>
                                    prev.map((item, i) =>
                                      i === idx
                                        ? {
                                            ...item,
                                            done: checked,
                                            completedAt: checked
                                              ? item.completedAt || today
                                              : null,
                                          }
                                        : item
                                    )
                                  );
                                  setSubtasksDirty(true);
                                }}
                              />
                              <span
                                className={`jira-subtask-badge ${sub.done ? 'done' : 'doing'}`}
                              >
                                {sub.done ? '[已完成]' : '[進行中]'}
                              </span>
                              <input
                                type="text"
                                className="jira-subtask-input"
                                value={sub.title}
                                placeholder="輸入 Sub-task 內容（直接編輯）"
                                onChange={(e) => {
                                  const val = e.target.value;
                                  setEditableSubtasks((prev) =>
                                    prev.map((item, i) =>
                                      i === idx ? { ...item, title: val } : item
                                    )
                                  );
                                  setSubtasksDirty(true);
                                }}
                              />
                              {sub.done && (
                                <input
                                  type="date"
                                  className="jira-subtask-date"
                                  value={sub.completedAt || getLocalTodayKey()}
                                  title="Sub-task 完成日期（寫入 Jira 並用於區間進度報告）"
                                  onChange={(e) => {
                                    const val = e.target.value || getLocalTodayKey();
                                    setEditableSubtasks((prev) =>
                                      prev.map((item, i) =>
                                        i === idx ? { ...item, completedAt: val } : item
                                      )
                                    );
                                    setSubtasksDirty(true);
                                  }}
                                />
                              )}
                              <button
                                type="button"
                                className="btn-icon sm"
                                onClick={() => {
                                  setEditableSubtasks((prev) => prev.filter((_, i) => i !== idx));
                                  setSubtasksDirty(true);
                                }}
                                aria-label="刪除此子任務"
                                title="刪除此子任務"
                              >
                                <IconTrash size={11} />
                              </button>
                            </div>
                          ))}
                        </div>
                      )}

                      <div className="jira-subtask-add-row">
                        <input
                          type="text"
                          className="ui-input sm"
                          placeholder="新增 Sub-task（Enter 加入，完成後點「同步寫回 Jira」）"
                          value={newSubtaskInput}
                          onChange={(e) => setNewSubtaskInput(e.target.value)}
                          onKeyDown={(e) => {
                            if (isPlainEnter(e)) {
                              e.preventDefault();
                              handleAddSubtaskLocal();
                            }
                          }}
                        />
                        <button
                          type="button"
                          className="btn-secondary btn-sm"
                          onClick={handleAddSubtaskLocal}
                          disabled={!newSubtaskInput.trim()}
                        >
                          <IconPlus size={12} />
                          新增
                        </button>
                      </div>
                    </div>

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
                ) : (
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
                )}
              </>
            )}
          </section>
        </div>
      </div>

      <JiraGeminiModal
        open={geminiModalOpen}
        existingProjectKeys={existingProjectKeys}
        existingIssues={issues}
        selectedIssueDetail={issueDetail}
        jiraConfigured={Boolean(config?.configured)}
        onClose={() => setGeminiModalOpen(false)}
        onPlanExecuted={handlePlanExecutedFromGemini}
        onNotify={onNotify}
      />
    </div>
  );
};
