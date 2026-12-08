import React, { useCallback, useEffect, useState } from 'react';
import { isPlainEnter } from '../utils/ime';
import type {
  GitLabBlobContent,
  GitLabBranchSummary,
  GitLabCommitSummary,
  GitLabConfigPublic,
  GitLabConnectionTestResult,
  GitLabDashboardSummary,
  GitLabGroupSummary,
  GitLabIssueSummary,
  GitLabJobSummary,
  GitLabMergeRequestSummary,
  GitLabMrDetail,
  GitLabPipelineSummary,
  GitLabProjectSummary,
  GitLabSnippetSummary,
  GitLabTodoItem,
  GitLabTreeEntry,
} from '../types/companion';
import {
  IconCheck,
  IconExternal,
  IconGitLab,
  IconRefresh,
  IconSave,
  IconSearch,
  IconSend,
  IconSettings,
  IconX,
} from './Icons';

interface GitLabViewProps {
  onNotify: (message: string, isError?: boolean) => void;
}

type GitLabSection = 'overview' | 'projects' | 'mrs' | 'issues' | 'todos' | 'snippets';
type MrScope = 'assigned_to_me' | 'created_by_me' | 'reviewer' | 'all';
type ProjectSubTab = 'files' | 'commits' | 'branches' | 'pipelines';

const DEFAULT_GITLAB_URL = 'https://gitlab.ieisw3.com:8000';

async function readErrorText(res: Response): Promise<string> {
  const txt = await res.text();
  if (!txt) return `HTTP ${res.status}`;
  try {
    const parsed = JSON.parse(txt) as { error?: string; message?: string };
    return parsed.error || parsed.message || txt;
  } catch {
    return txt;
  }
}

function formatRelativeTime(iso: string): string {
  if (!iso) return '—';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso.slice(0, 10);
  const diffMin = Math.floor((Date.now() - d.getTime()) / 60000);
  if (diffMin < 1) return '剛剛';
  if (diffMin < 60) return `${diffMin} 分前`;
  const diffHr = Math.floor(diffMin / 60);
  if (diffHr < 24) return `${diffHr} 小時前`;
  const diffDay = Math.floor(diffHr / 24);
  if (diffDay < 30) return `${diffDay} 天前`;
  return iso.slice(0, 10);
}

function pipelineBadgeClass(status: string | null): string {
  switch ((status ?? '').toLowerCase()) {
    case 'success':
      return 'is-success';
    case 'failed':
      return 'is-failed';
    case 'running':
    case 'pending':
    case 'created':
      return 'is-running';
    case 'canceled':
    case 'skipped':
      return 'is-muted';
    default:
      return '';
  }
}

export const GitLabView: React.FC<GitLabViewProps> = ({ onNotify }) => {
  const [config, setConfig] = useState<GitLabConfigPublic | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);

  // Settings form state
  const [baseUrlInput, setBaseUrlInput] = useState(DEFAULT_GITLAB_URL);
  const [tokenInput, setTokenInput] = useState('');
  const [ignoreTls, setIgnoreTls] = useState(true);
  const [defaultGroupInput, setDefaultGroupInput] = useState('');
  const [savingConfig, setSavingConfig] = useState(false);
  const [testingConn, setTestingConn] = useState(false);
  const [testResult, setTestResult] = useState<GitLabConnectionTestResult | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  // Dashboard Navigation
  const [section, setSection] = useState<GitLabSection>('overview');
  const [searchText, setSearchText] = useState('');
  const [loading, setLoading] = useState(false);

  // 1. Overview
  const [dashboard, setDashboard] = useState<GitLabDashboardSummary | null>(null);

  // 2. Projects & Groups Workbench
  const [groups, setGroups] = useState<GitLabGroupSummary[]>([]);
  const [projectFilter, setProjectFilter] = useState<'all' | 'starred' | number>('all');
  const [projects, setProjects] = useState<GitLabProjectSummary[]>([]);
  const [selectedProject, setSelectedProject] = useState<GitLabProjectSummary | null>(null);
  const [projectSubTab, setProjectSubTab] = useState<ProjectSubTab>('files');
  const [selectedBranch, setSelectedBranch] = useState<string>('');
  const [branches, setBranches] = useState<GitLabBranchSummary[]>([]);
  const [treePath, setTreePath] = useState<string>('');
  const [treeEntries, setTreeEntries] = useState<GitLabTreeEntry[]>([]);
  const [blobPreview, setBlobPreview] = useState<GitLabBlobContent | null>(null);
  const [commits, setCommits] = useState<GitLabCommitSummary[]>([]);
  const [pipelines, setPipelines] = useState<GitLabPipelineSummary[]>([]);
  const [expandedPipelineId, setExpandedPipelineId] = useState<number | null>(null);
  const [pipelineJobs, setPipelineJobs] = useState<Record<number, GitLabJobSummary[]>>({});
  const [loadingWorkbench, setLoadingWorkbench] = useState(false);

  // 3. Merge Requests + Detail Drawer
  const [mrScope, setMrScope] = useState<MrScope>('all');
  const [mrState, setMrState] = useState<'opened' | 'merged' | 'all'>('opened');
  const [mrs, setMrs] = useState<GitLabMergeRequestSummary[]>([]);
  const [selectedMrDetail, setSelectedMrDetail] = useState<GitLabMrDetail | null>(null);
  const [loadingMrDetail, setLoadingMrDetail] = useState(false);
  const [mrDrawerTab, setMrDrawerTab] = useState<'overview' | 'changes' | 'notes'>('overview');
  const [mrNoteInput, setMrNoteInput] = useState('');
  const [postingMrNote, setPostingMrNote] = useState(false);

  // 4. Issues
  const [issueScope, setIssueScope] = useState<'assigned_to_me' | 'created_by_me' | 'all'>(
    'assigned_to_me'
  );
  const [issueState, setIssueState] = useState<'opened' | 'closed' | 'all'>('opened');
  const [issues, setIssues] = useState<GitLabIssueSummary[]>([]);

  // 5. To-Do List
  const [todoState, setTodoState] = useState<'pending' | 'done'>('pending');
  const [todos, setTodos] = useState<GitLabTodoItem[]>([]);

  // 6. Snippets
  const [snippets, setSnippets] = useState<GitLabSnippetSummary[]>([]);

  const loadConfig = useCallback(async () => {
    try {
      const res = await fetch('/api/gitlab/config');
      if (!res.ok) return;
      const cfg: GitLabConfigPublic = await res.json();
      setConfig(cfg);
      setBaseUrlInput(cfg.baseUrl || DEFAULT_GITLAB_URL);
      setIgnoreTls(cfg.ignoreTlsErrors ?? true);
      setDefaultGroupInput(cfg.defaultGroup || '');
      if (!cfg.configured) {
        setSettingsOpen(true);
      }
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    void loadConfig();
  }, [loadConfig]);

  const loadSectionData = useCallback(async () => {
    if (!config?.configured) return;
    setLoading(true);
    setLoadError(null);
    try {
      const q = searchText.trim();
      if (section === 'overview') {
        const res = await fetch('/api/gitlab/dashboard');
        if (!res.ok) throw new Error(await readErrorText(res));
        const data: GitLabDashboardSummary = await res.json();
        setDashboard(data);
        setGroups(data.groups);
      } else if (section === 'projects') {
        const params = new URLSearchParams({ perPage: '50' });
        if (q) params.set('search', q);
        if (projectFilter === 'starred') {
          params.set('starred', 'true');
        } else if (typeof projectFilter === 'number') {
          params.set('group_id', String(projectFilter));
        }
        const [projRes, grpRes] = await Promise.all([
          fetch(`/api/gitlab/projects?${params.toString()}`),
          groups.length === 0 ? fetch('/api/gitlab/groups') : Promise.resolve(null),
        ]);
        if (!projRes.ok) throw new Error(await readErrorText(projRes));
        const list: GitLabProjectSummary[] = await projRes.json();
        setProjects(list);
        if (grpRes && grpRes.ok) {
          setGroups(await grpRes.json());
        }
        setSelectedProject((prev) => {
          if (prev && list.some((p) => p.id === prev.id)) return prev;
          return list.length > 0 ? list[0] : null;
        });
      } else if (section === 'mrs') {
        const params = new URLSearchParams({ scope: mrScope, state: mrState });
        if (q) params.set('search', q);
        const res = await fetch(`/api/gitlab/merge-requests?${params.toString()}`);
        if (!res.ok) throw new Error(await readErrorText(res));
        setMrs(await res.json());
      } else if (section === 'issues') {
        const params = new URLSearchParams({ scope: issueScope, state: issueState });
        if (q) params.set('search', q);
        const res = await fetch(`/api/gitlab/issues?${params.toString()}`);
        if (!res.ok) throw new Error(await readErrorText(res));
        setIssues(await res.json());
      } else if (section === 'todos') {
        const res = await fetch(`/api/gitlab/todos?state=${todoState}`);
        if (!res.ok) throw new Error(await readErrorText(res));
        setTodos(await res.json());
      } else if (section === 'snippets') {
        const res = await fetch('/api/gitlab/snippets');
        if (!res.ok) throw new Error(await readErrorText(res));
        setSnippets(await res.json());
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : '載入失敗';
      setLoadError(msg);
      onNotify(`載入 GitLab 資料失敗：${msg}`, true);
    } finally {
      setLoading(false);
    }
  }, [
    config?.configured,
    section,
    searchText,
    projectFilter,
    groups.length,
    mrScope,
    mrState,
    issueScope,
    issueState,
    todoState,
    onNotify,
  ]);

  useEffect(() => {
    void loadSectionData();
  }, [loadSectionData]);

  // Reset project workbench state when selecting a different project
  useEffect(() => {
    if (!selectedProject) return;
    setSelectedBranch(selectedProject.defaultBranch || 'main');
    setTreePath('');
    setBlobPreview(null);
    setExpandedPipelineId(null);
    setPipelineJobs({});
  }, [selectedProject]);

  // Load project workbench tab data
  const loadProjectWorkbench = useCallback(async () => {
    if (section !== 'projects' || !selectedProject || !config?.configured) return;
    const refParam = selectedBranch || selectedProject.defaultBranch || 'main';
    setLoadingWorkbench(true);
    try {
      if (projectSubTab === 'files') {
        const params = new URLSearchParams({ ref: refParam });
        if (treePath) params.set('path', treePath);
        const [treeRes, brRes] = await Promise.all([
          fetch(`/api/gitlab/projects/${selectedProject.id}/tree?${params.toString()}`),
          branches.length === 0
            ? fetch(`/api/gitlab/projects/${selectedProject.id}/branches`)
            : Promise.resolve(null),
        ]);
        if (treeRes.ok) setTreeEntries(await treeRes.json());
        if (brRes && brRes.ok) setBranches(await brRes.json());
      } else if (projectSubTab === 'commits') {
        const res = await fetch(
          `/api/gitlab/projects/${selectedProject.id}/commits?ref=${encodeURIComponent(refParam)}&perPage=25`
        );
        if (res.ok) setCommits(await res.json());
      } else if (projectSubTab === 'branches') {
        const res = await fetch(`/api/gitlab/projects/${selectedProject.id}/branches`);
        if (res.ok) setBranches(await res.json());
      } else if (projectSubTab === 'pipelines') {
        const res = await fetch(`/api/gitlab/projects/${selectedProject.id}/pipelines?perPage=20`);
        if (res.ok) setPipelines(await res.json());
      }
    } catch (err) {
      onNotify(err instanceof Error ? `載入專案內容失敗：${err.message}` : '載入失敗', true);
    } finally {
      setLoadingWorkbench(false);
    }
  }, [section, selectedProject, config?.configured, projectSubTab, selectedBranch, treePath, branches.length, onNotify]);

  useEffect(() => {
    setBranches([]);
  }, [selectedProject?.id]);

  useEffect(() => {
    void loadProjectWorkbench();
  }, [loadProjectWorkbench]);

  const handleOpenBlob = async (entry: GitLabTreeEntry) => {
    if (!selectedProject) return;
    if (entry.entryType === 'tree') {
      setTreePath(entry.path);
      setBlobPreview(null);
      return;
    }
    const refParam = selectedBranch || selectedProject.defaultBranch || 'main';
    try {
      const params = new URLSearchParams({ path: entry.path, ref: refParam });
      const res = await fetch(`/api/gitlab/projects/${selectedProject.id}/blob?${params.toString()}`);
      if (!res.ok) throw new Error(await readErrorText(res));
      setBlobPreview(await res.json());
    } catch (err) {
      onNotify(err instanceof Error ? `預覽檔案失敗：${err.message}` : '預覽失敗', true);
    }
  };

  const handleTogglePipelineJobs = async (pipelineId: number) => {
    if (!selectedProject) return;
    if (expandedPipelineId === pipelineId) {
      setExpandedPipelineId(null);
      return;
    }
    setExpandedPipelineId(pipelineId);
    if (pipelineJobs[pipelineId]) return;
    try {
      const res = await fetch(
        `/api/gitlab/projects/${selectedProject.id}/pipelines/${pipelineId}/jobs`
      );
      if (!res.ok) throw new Error(await readErrorText(res));
      const jobs: GitLabJobSummary[] = await res.json();
      setPipelineJobs((prev) => ({ ...prev, [pipelineId]: jobs }));
    } catch (err) {
      onNotify(err instanceof Error ? `讀取 Jobs 失敗：${err.message}` : '讀取失敗', true);
    }
  };

  const handleOpenMrDetail = async (mr: GitLabMergeRequestSummary) => {
    setLoadingMrDetail(true);
    setMrDrawerTab('overview');
    setMrNoteInput('');
    try {
      const res = await fetch(`/api/gitlab/projects/${mr.projectId}/merge-requests/${mr.iid}`);
      if (!res.ok) throw new Error(await readErrorText(res));
      setSelectedMrDetail(await res.json());
    } catch (err) {
      onNotify(err instanceof Error ? `讀取 MR 詳情失敗：${err.message}` : '讀取失敗', true);
    } finally {
      setLoadingMrDetail(false);
    }
  };

  const handlePostMrNote = async () => {
    if (!selectedMrDetail || !mrNoteInput.trim() || postingMrNote) return;
    setPostingMrNote(true);
    try {
      const { projectId, iid } = selectedMrDetail.summary;
      const res = await fetch(`/api/gitlab/projects/${projectId}/merge-requests/${iid}/notes`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ body: mrNoteInput.trim() }),
      });
      if (!res.ok) throw new Error(await readErrorText(res));
      const note = await res.json();
      setSelectedMrDetail((prev) =>
        prev ? { ...prev, notes: [...prev.notes, note] } : prev
      );
      setMrNoteInput('');
      onNotify('已送出 MR 討論留言');
    } catch (err) {
      onNotify(
        err instanceof Error
          ? `送出留言失敗（若 PAT 僅為 read_api 請改發含 api 權限之 PAT）：${err.message}`
          : '送出留言失敗',
        true
      );
    } finally {
      setPostingMrNote(false);
    }
  };

  const handleMarkTodoDone = async (todoId: number) => {
    try {
      const res = await fetch(`/api/gitlab/todos/${todoId}/done`, { method: 'POST' });
      if (!res.ok) throw new Error(await readErrorText(res));
      setTodos((prev) => prev.filter((t) => t.id !== todoId));
      setDashboard((prev) =>
        prev
          ? {
              ...prev,
              pendingTodosCount: Math.max(0, prev.pendingTodosCount - 1),
              todos: prev.todos.filter((t) => t.id !== todoId),
            }
          : prev
      );
      onNotify('已標記 To-Do 為完成');
    } catch (err) {
      onNotify(
        err instanceof Error
          ? `無法標記完成（PAT 需具備 api 權限）：${err.message}`
          : '操作失敗',
        true
      );
    }
  };

  // Settings handlers
  const saveConfigInternal = async (): Promise<GitLabConfigPublic | null> => {
    const res = await fetch('/api/gitlab/config', {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        baseUrl: baseUrlInput.trim() || DEFAULT_GITLAB_URL,
        token: tokenInput.trim() || null,
        clearToken: false,
        ignoreTlsErrors: ignoreTls,
        defaultGroup: defaultGroupInput.trim(),
      }),
    });
    if (!res.ok) throw new Error(await readErrorText(res));
    const updated: GitLabConfigPublic = await res.json();
    setConfig(updated);
    setBaseUrlInput(updated.baseUrl || DEFAULT_GITLAB_URL);
    setTokenInput('');
    return updated;
  };

  const runTestInternal = async (): Promise<GitLabConnectionTestResult> => {
    const res = await fetch('/api/gitlab/test', { method: 'POST' });
    const data: GitLabConnectionTestResult = await res.json();
    setTestResult(data);
    return data;
  };

  const handleSaveConfig = async (e: React.FormEvent) => {
    e.preventDefault();
    setSavingConfig(true);
    setTestResult(null);
    setLoadError(null);
    try {
      const updated = await saveConfigInternal();
      if (updated?.configured) {
        const tested = await runTestInternal();
        onNotify(tested.message, !tested.ok);
        if (tested.ok) setSettingsOpen(false);
      } else {
        onNotify('已儲存設定，請再填入 glpat-... Personal Access Token', true);
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : '儲存失敗';
      setTestResult({ ok: false, username: null, name: null, email: null, message: msg });
      onNotify(msg, true);
    } finally {
      setSavingConfig(false);
    }
  };

  const handleTestConnection = async () => {
    setTestingConn(true);
    setTestResult(null);
    try {
      if (
        tokenInput.trim() ||
        baseUrlInput.trim() !== (config?.baseUrl || '') ||
        ignoreTls !== (config?.ignoreTlsErrors ?? true)
      ) {
        await saveConfigInternal();
      }
      const data = await runTestInternal();
      onNotify(data.message, !data.ok);
    } catch (err) {
      const msg = err instanceof Error ? err.message : '測試失敗';
      setTestResult({ ok: false, username: null, name: null, email: null, message: msg });
      onNotify(`測試連線失敗：${msg}`, true);
    } finally {
      setTestingConn(false);
    }
  };

  const pathBreadcrumbs = treePath ? treePath.split('/').filter(Boolean) : [];

  return (
    <div className="gitlab-stage">
      {/* Top Toolbar */}
      <div className="gitlab-topbar">
        <div className="gitlab-topbar-left">
          <div className="gitlab-brand">
            <IconGitLab size={18} />
            <h2>GitLab Dashboard</h2>
            {config?.configured && (
              <span className="gitlab-host-pill">{config.baseUrl.replace(/^https?:\/\//, '')}</span>
            )}
          </div>

          <div className="gitlab-subtabs" role="tablist">
            {(
              [
                ['overview', '總覽'],
                ['projects', '專案與群組'],
                ['mrs', 'Merge Requests'],
                ['issues', 'Issues'],
                ['todos', `To-Do${dashboard?.pendingTodosCount ? ` (${dashboard.pendingTodosCount})` : ''}`],
                ['snippets', 'Snippets'],
              ] as Array<[GitLabSection, string]>
            ).map(([key, label]) => (
              <button
                key={key}
                type="button"
                role="tab"
                aria-selected={section === key}
                className={`gitlab-subtab ${section === key ? 'active' : ''}`}
                onClick={() => setSection(key)}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        <div className="gitlab-topbar-right">
          {section !== 'overview' && section !== 'todos' && section !== 'snippets' && (
            <div className="gitlab-search-wrap">
              <IconSearch size={13} />
              <input
                type="search"
                className="ui-input sm"
                placeholder="篩選標題或專案..."
                value={searchText}
                onChange={(e) => setSearchText(e.target.value)}
              />
            </div>
          )}
          <button
            type="button"
            className="btn-secondary btn-sm"
            onClick={() => void loadSectionData()}
            disabled={loading || !config?.configured}
          >
            <IconRefresh size={12} />
            {loading ? '載入中...' : '重新整理'}
          </button>
          <button
            type="button"
            className={`btn-sm ${settingsOpen ? 'btn-primary' : 'btn-ghost'}`}
            onClick={() => setSettingsOpen((v) => !v)}
          >
            <IconSettings size={13} />
            連線設定
          </button>
        </div>
      </div>

      {/* Settings Drawer */}
      {settingsOpen && (
        <form className="gitlab-settings-card" onSubmit={handleSaveConfig}>
          <div className="gitlab-settings-head">
            <strong>公司自架 GitLab 連線參數</strong>
            <span className="gitlab-settings-hint">
              PAT 僅保存在本機 <code>.nina-sui/gitlab_config.json</code>，絕不上傳至 Google Drive
            </span>
          </div>

          <div className="gitlab-settings-grid">
            <label className="gitlab-field">
              <span>GitLab 伺服器網址</span>
              <input
                type="url"
                className="ui-input sm"
                placeholder={DEFAULT_GITLAB_URL}
                value={baseUrlInput}
                onChange={(e) => setBaseUrlInput(e.target.value)}
                required
              />
            </label>

            <label className="gitlab-field">
              <span>
                Personal Access Token（PAT，<code>read_api</code> 可完整瀏覽；<code>api</code> 可留言與標記 To-Do）
                {config?.hasToken && (
                  <small className="gitlab-masked-hint"> 目前：{config.maskedToken}</small>
                )}
              </span>
              <input
                type="password"
                className="ui-input sm"
                placeholder={config?.hasToken ? '留空則沿用既有 PAT' : 'glpat-xxxxxxxxxxxx'}
                value={tokenInput}
                onChange={(e) => setTokenInput(e.target.value)}
              />
            </label>

            <label className="gitlab-field">
              <span>預設 Group 篩選（選填）</span>
              <input
                type="text"
                className="ui-input sm"
                placeholder="例如：ieinbuis 或留空顯示全部"
                value={defaultGroupInput}
                onChange={(e) => setDefaultGroupInput(e.target.value)}
              />
            </label>

            <label className="gitlab-checkbox-field">
              <input
                type="checkbox"
                checked={ignoreTls}
                onChange={(e) => setIgnoreTls(e.target.checked)}
              />
              <span>允許內網自簽 TLS 憑證（ignoreTlsErrors）</span>
            </label>
          </div>

          <div className="gitlab-settings-actions">
            <button type="submit" className="btn-primary btn-sm" disabled={savingConfig || testingConn}>
              <IconSave size={12} />
              {savingConfig ? '儲存並驗證中...' : '儲存並驗證連線'}
            </button>
            <button
              type="button"
              className="btn-secondary btn-sm"
              onClick={handleTestConnection}
              disabled={testingConn || savingConfig || (!config?.hasToken && !tokenInput.trim())}
            >
              <IconCheck size={12} />
              {testingConn ? '測試中...' : '測試連線'}
            </button>
            {testResult && (
              <span className={`gitlab-test-msg ${testResult.ok ? 'is-ok' : 'is-err'}`}>
                {testResult.message}
              </span>
            )}
          </div>
        </form>
      )}

      {loadError && !settingsOpen && (
        <div
          className="set-alert err"
          style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10 }}
        >
          <span>GitLab 連線錯誤：{loadError}</span>
          <button type="button" className="btn-secondary btn-sm" onClick={() => setSettingsOpen(true)}>
            開啟連線設定
          </button>
        </div>
      )}

      {!config?.configured ? (
        <div className="gitlab-empty-state">
          <IconGitLab size={32} />
          <h3>尚未連接公司自架 GitLab</h3>
          <p>請在上方填入 GitLab 伺服器網址與 Personal Access Token，儲存後即可開啟完整 GitLab Dashboard。</p>
        </div>
      ) : section === 'overview' ? (
        /* ── Section 1: Overview Dashboard ───────────────────────── */
        <section className="gitlab-panel">
          <div className="gitlab-kpi-grid">
            <button type="button" className="gitlab-kpi-card" onClick={() => setSection('mrs')}>
              <span className="gitlab-kpi-label">開啟中 Merge Requests</span>
              <strong className="gitlab-kpi-value">{dashboard?.openMrsCount ?? '—'}</strong>
            </button>
            <button type="button" className="gitlab-kpi-card" onClick={() => setSection('todos')}>
              <span className="gitlab-kpi-label">待處理 To-Do</span>
              <strong className="gitlab-kpi-value">{dashboard?.pendingTodosCount ?? '—'}</strong>
            </button>
            <button type="button" className="gitlab-kpi-card" onClick={() => setSection('issues')}>
              <span className="gitlab-kpi-label">指派給我的 Issues</span>
              <strong className="gitlab-kpi-value">{dashboard?.openIssuesCount ?? '—'}</strong>
            </button>
            <button type="button" className="gitlab-kpi-card" onClick={() => setSection('projects')}>
              <span className="gitlab-kpi-label">專案 / 群組</span>
              <strong className="gitlab-kpi-value">
                {dashboard ? `${dashboard.projectsCount} / ${dashboard.groupsCount}` : '—'}
              </strong>
            </button>
          </div>

          <div className="gitlab-overview-grid">
            <div className="gitlab-overview-col">
              <div className="gitlab-box-head">
                <h3>待處理 To-Do（{dashboard?.todos.length ?? 0}）</h3>
                <button type="button" className="btn-ghost btn-sm" onClick={() => setSection('todos')}>
                  全部
                </button>
              </div>
              {!dashboard || dashboard.todos.length === 0 ? (
                <div className="gitlab-empty-inline">
                  {loading ? '載入中...' : '目前沒有待處理 To-Do'}
                </div>
              ) : (
                <div className="gitlab-compact-list">
                  {dashboard.todos.slice(0, 6).map((td) => (
                    <div key={td.id} className="gitlab-compact-row">
                      <div className="gitlab-compact-main">
                        <div className="gitlab-card-top">
                          <span className="gitlab-badge">{td.actionName}</span>
                          <span className="gitlab-key">{td.projectName}</span>
                        </div>
                        <a
                          href={td.targetUrl}
                          target="_blank"
                          rel="noopener noreferrer"
                          className="gitlab-compact-title"
                        >
                          {td.targetTitle || td.body}
                        </a>
                        <div className="gitlab-card-meta">
                          <span>{td.authorName}</span>
                          <span>{formatRelativeTime(td.createdAt)}</span>
                        </div>
                      </div>
                      <button
                        type="button"
                        className="btn-ghost btn-sm"
                        onClick={() => void handleMarkTodoDone(td.id)}
                        title="標記為完成"
                      >
                        <IconCheck size={12} />
                      </button>
                    </div>
                  ))}
                </div>
              )}

              <div className="gitlab-box-head" style={{ marginTop: 14 }}>
                <h3>近期 Merge Requests（{dashboard?.recentMrs.length ?? 0}）</h3>
                <button type="button" className="btn-ghost btn-sm" onClick={() => setSection('mrs')}>
                  全部
                </button>
              </div>
              {!dashboard || dashboard.recentMrs.length === 0 ? (
                <div className="gitlab-empty-inline">目前沒有開啟中的 Merge Requests</div>
              ) : (
                <div className="gitlab-compact-list">
                  {dashboard.recentMrs.slice(0, 5).map((mr) => (
                    <div
                      key={`${mr.projectId}-${mr.iid}`}
                      className="gitlab-compact-row is-clickable"
                      onClick={() => void handleOpenMrDetail(mr)}
                    >
                      <div className="gitlab-compact-main">
                        <div className="gitlab-card-top">
                          <span className="gitlab-key">
                            {mr.projectName}!{mr.iid}
                          </span>
                          {mr.pipelineStatus && (
                            <span className={`gitlab-badge ${pipelineBadgeClass(mr.pipelineStatus)}`}>
                              CI: {mr.pipelineStatus}
                            </span>
                          )}
                        </div>
                        <span className="gitlab-compact-title">{mr.title}</span>
                        <div className="gitlab-card-meta">
                          <span>
                            <code>{mr.sourceBranch}</code> → <code>{mr.targetBranch}</code>
                          </span>
                          <span>{formatRelativeTime(mr.updatedAt)}</span>
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="gitlab-overview-col">
              <div className="gitlab-box-head">
                <h3>近期活動時間軸 (Activity Events)</h3>
              </div>
              {!dashboard || dashboard.events.length === 0 ? (
                <div className="gitlab-empty-inline">
                  {loading ? '載入活動紀錄中...' : '尚無近期活動紀錄'}
                </div>
              ) : (
                <div className="gitlab-timeline">
                  {dashboard.events.slice(0, 14).map((ev) => (
                    <div key={ev.id} className="gitlab-timeline-row">
                      <div className="gitlab-timeline-dot" />
                      <div className="gitlab-timeline-body">
                        <div className="gitlab-timeline-head">
                          <strong>{ev.authorName || '你'}</strong>
                          <span className="gitlab-badge">{ev.actionName}</span>
                          {ev.pushRef && <code className="gitlab-key">{ev.pushRef}</code>}
                          <span className="gitlab-timeline-time">
                            {formatRelativeTime(ev.createdAt)}
                          </span>
                        </div>
                        {(ev.targetTitle || ev.pushCommitTitle) && (
                          <div className="gitlab-timeline-text">
                            {ev.pushCommitTitle || ev.targetTitle}
                            {ev.pushCommitCount && ev.pushCommitCount > 1
                              ? `（共 ${ev.pushCommitCount} 筆 commits）`
                              : ''}
                          </div>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        </section>
      ) : section === 'projects' ? (
        /* ── Section 2: Projects & Groups + 4-Tab Workbench ─────── */
        <section className="gitlab-panel">
          <div className="gitlab-filter-bar">
            <div className="gitlab-pill-group">
              <button
                type="button"
                className={`gitlab-filter-pill ${projectFilter === 'all' ? 'active' : ''}`}
                onClick={() => setProjectFilter('all')}
              >
                全部專案
              </button>
              <button
                type="button"
                className={`gitlab-filter-pill ${projectFilter === 'starred' ? 'active' : ''}`}
                onClick={() => setProjectFilter('starred')}
              >
                Starred
              </button>
              {groups.map((g) => (
                <button
                  key={g.id}
                  type="button"
                  className={`gitlab-filter-pill ${projectFilter === g.id ? 'active' : ''}`}
                  onClick={() => setProjectFilter(g.id)}
                >
                  Group: {g.fullPath}
                </button>
              ))}
            </div>
          </div>

          <div className="gitlab-projects-split">
            <div className="gitlab-projects-col">
              <h3 className="gitlab-col-title">專案清單（{projects.length}）</h3>
              {projects.length === 0 ? (
                <div className="gitlab-empty-inline">
                  {loading ? '正在載入專案...' : '找不到符合條件的專案'}
                </div>
              ) : (
                <div className="gitlab-project-list">
                  {projects.map((p) => (
                    <button
                      key={p.id}
                      type="button"
                      className={`gitlab-project-item ${selectedProject?.id === p.id ? 'active' : ''}`}
                      onClick={() => setSelectedProject(p)}
                    >
                      <div className="gitlab-project-item-head">
                        <strong>{p.pathWithNamespace}</strong>
                        <span className="gitlab-project-branch">{p.defaultBranch}</span>
                      </div>
                      {p.description && <p className="gitlab-project-desc">{p.description}</p>}
                      <div className="gitlab-project-meta">
                        <span>活躍：{formatRelativeTime(p.lastActivityAt)}</span>
                        <span>Issues：{p.openIssuesCount}</span>
                      </div>
                    </button>
                  ))}
                </div>
              )}
            </div>

            <div className="gitlab-pipelines-col">
              <div className="gitlab-pipelines-head">
                <div className="gitlab-pipelines-title">
                  <h3>
                    {selectedProject ? selectedProject.pathWithNamespace : '選擇專案檢視詳情'}
                  </h3>
                </div>
                {selectedProject && (
                  <div className="gitlab-wb-controls">
                    <select
                      className="ui-input sm mono"
                      value={selectedBranch || selectedProject.defaultBranch}
                      onChange={(e) => {
                        setSelectedBranch(e.target.value);
                        setTreePath('');
                        setBlobPreview(null);
                      }}
                    >
                      {(branches.length > 0
                        ? branches.map((b) => b.name)
                        : [selectedProject.defaultBranch]
                      ).map((br) => (
                        <option key={br} value={br}>
                          {br}
                        </option>
                      ))}
                    </select>
                    <a
                      href={selectedProject.webUrl}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="btn-ghost btn-sm"
                    >
                      <IconExternal size={12} />
                      GitLab 開啟
                    </a>
                  </div>
                )}
              </div>

              {selectedProject && (
                <div className="gitlab-pill-group">
                  {(
                    [
                      ['files', '檔案瀏覽 (Files)'],
                      ['commits', 'Commits'],
                      ['branches', 'Branches'],
                      ['pipelines', 'CI/CD Pipelines & Jobs'],
                    ] as Array<[ProjectSubTab, string]>
                  ).map(([t, label]) => (
                    <button
                      key={t}
                      type="button"
                      className={`gitlab-filter-pill ${projectSubTab === t ? 'active' : ''}`}
                      onClick={() => setProjectSubTab(t)}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              )}

              {!selectedProject ? (
                <div className="gitlab-empty-inline">請從左側選擇任一專案</div>
              ) : loadingWorkbench ? (
                <div className="gitlab-empty-inline">載入中...</div>
              ) : projectSubTab === 'files' ? (
                <div className="gitlab-files-wb">
                  <div className="gitlab-breadcrumbs">
                    <button
                      type="button"
                      className="gitlab-crumb"
                      onClick={() => {
                        setTreePath('');
                        setBlobPreview(null);
                      }}
                    >
                      /
                    </button>
                    {pathBreadcrumbs.map((seg, i) => {
                      const partial = pathBreadcrumbs.slice(0, i + 1).join('/');
                      return (
                        <React.Fragment key={partial}>
                          <span>/</span>
                          <button
                            type="button"
                            className="gitlab-crumb"
                            onClick={() => {
                              setTreePath(partial);
                              setBlobPreview(null);
                            }}
                          >
                            {seg}
                          </button>
                        </React.Fragment>
                      );
                    })}
                  </div>

                  {blobPreview ? (
                    <div className="gitlab-blob-viewer">
                      <div className="gitlab-blob-head">
                        <span className="mono">{blobPreview.path}</span>
                        <button
                          type="button"
                          className="btn-ghost btn-sm"
                          onClick={() => setBlobPreview(null)}
                        >
                          返回目錄
                        </button>
                      </div>
                      {blobPreview.truncated && (
                        <div className="gitlab-settings-hint">（檔案過大，僅顯示前 120,000 字元）</div>
                      )}
                      <pre className="gitlab-code-pre">{blobPreview.content}</pre>
                    </div>
                  ) : treeEntries.length === 0 ? (
                    <div className="gitlab-empty-inline">此目錄沒有檔案</div>
                  ) : (
                    <div className="gitlab-tree-list">
                      {treeEntries.map((ent) => (
                        <button
                          key={ent.path}
                          type="button"
                          className="gitlab-tree-row"
                          onClick={() => void handleOpenBlob(ent)}
                        >
                          <span className="gitlab-tree-icon">
                            {ent.entryType === 'tree' ? '📁' : '📄'}
                          </span>
                          <span className="gitlab-tree-name">{ent.name}</span>
                          <span className="gitlab-tree-mode mono">{ent.entryType}</span>
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              ) : projectSubTab === 'commits' ? (
                commits.length === 0 ? (
                  <div className="gitlab-empty-inline">無 Commit 紀錄</div>
                ) : (
                  <div className="gitlab-compact-list">
                    {commits.map((c) => (
                      <a
                        key={c.id}
                        href={c.webUrl}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="gitlab-compact-row"
                      >
                        <div className="gitlab-compact-main">
                          <div className="gitlab-card-top">
                            <code className="gitlab-key">{c.shortId}</code>
                            <span className="gitlab-compact-title">{c.title}</span>
                          </div>
                          <div className="gitlab-card-meta">
                            <span>{c.authorName}</span>
                            <span>{formatRelativeTime(c.authoredDate)}</span>
                          </div>
                        </div>
                      </a>
                    ))}
                  </div>
                )
              ) : projectSubTab === 'branches' ? (
                branches.length === 0 ? (
                  <div className="gitlab-empty-inline">無分支資料</div>
                ) : (
                  <div className="gitlab-compact-list">
                    {branches.map((b) => (
                      <div key={b.name} className="gitlab-compact-row">
                        <div className="gitlab-compact-main">
                          <div className="gitlab-card-top">
                            <code className="gitlab-key">{b.name}</code>
                            {b.default && <span className="gitlab-badge is-success">default</span>}
                            {b.protected && <span className="gitlab-badge is-running">protected</span>}
                            {b.merged && <span className="gitlab-badge">merged</span>}
                          </div>
                          <div className="gitlab-card-meta">
                            <span>
                              <code>{b.commitShortId}</code> {b.commitTitle}
                            </span>
                            <span>{formatRelativeTime(b.committedDate)}</span>
                          </div>
                        </div>
                        <button
                          type="button"
                          className="btn-secondary btn-sm"
                          onClick={() => {
                            setSelectedBranch(b.name);
                            setProjectSubTab('files');
                          }}
                        >
                          看檔案
                        </button>
                      </div>
                    ))}
                  </div>
                )
              ) : pipelines.length === 0 ? (
                <div className="gitlab-empty-inline">此專案近期無 CI/CD Pipeline 紀錄</div>
              ) : (
                <div className="gitlab-pipeline-list">
                  {pipelines.map((pl) => {
                    const isExpanded = expandedPipelineId === pl.id;
                    const jobs = pipelineJobs[pl.id] ?? [];
                    return (
                      <div key={pl.id} className="gitlab-pipeline-wrap">
                        <div
                          className="gitlab-pipeline-row is-clickable"
                          onClick={() => void handleTogglePipelineJobs(pl.id)}
                        >
                          <span className={`gitlab-badge ${pipelineBadgeClass(pl.status)}`}>
                            {pl.status}
                          </span>
                          <span className="gitlab-pipeline-id mono">#{pl.id}</span>
                          <span className="gitlab-pipeline-ref mono">{pl.refName}</span>
                          <span className="gitlab-pipeline-sha mono">{pl.sha}</span>
                          <span className="gitlab-pipeline-source">{pl.source || 'push'}</span>
                          <span className="gitlab-pipeline-time">
                            {formatRelativeTime(pl.updatedAt)}
                          </span>
                        </div>
                        {isExpanded && (
                          <div className="gitlab-jobs-panel">
                            {jobs.length === 0 ? (
                              <span className="gitlab-settings-hint">載入 Jobs 或無 Job 資料...</span>
                            ) : (
                              jobs.map((j) => (
                                <a
                                  key={j.id}
                                  href={j.webUrl}
                                  target="_blank"
                                  rel="noopener noreferrer"
                                  className="gitlab-job-chip"
                                >
                                  <span className={`gitlab-badge ${pipelineBadgeClass(j.status)}`}>
                                    {j.status}
                                  </span>
                                  <span>
                                    {j.stage} / <strong>{j.name}</strong>
                                  </span>
                                  {j.duration != null && (
                                    <span className="mono">{Math.round(j.duration)}s</span>
                                  )}
                                </a>
                              ))
                            )}
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          </div>
        </section>
      ) : section === 'mrs' ? (
        /* ── Section 3: Merge Requests ───────────────────────────── */
        <section className="gitlab-panel">
          <div className="gitlab-filter-bar">
            <div className="gitlab-pill-group">
              {(
                [
                  ['assigned_to_me', '指派給我'],
                  ['created_by_me', '我建立的'],
                  ['reviewer', '請我 Review'],
                  ['all', '全部'],
                ] as Array<[MrScope, string]>
              ).map(([val, label]) => (
                <button
                  key={val}
                  type="button"
                  className={`gitlab-filter-pill ${mrScope === val ? 'active' : ''}`}
                  onClick={() => setMrScope(val)}
                >
                  {label}
                </button>
              ))}
            </div>
            <div className="gitlab-pill-group">
              {(
                [
                  ['opened', '開啟中'],
                  ['merged', '已合併'],
                  ['all', '全部狀態'],
                ] as Array<['opened' | 'merged' | 'all', string]>
              ).map(([val, label]) => (
                <button
                  key={val}
                  type="button"
                  className={`gitlab-filter-pill ${mrState === val ? 'active' : ''}`}
                  onClick={() => setMrState(val)}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          {mrs.length === 0 ? (
            <div className="gitlab-empty-inline">
              {loading ? '正在查詢 Merge Requests...' : '目前篩選條件下沒有 Merge Requests'}
            </div>
          ) : (
            <div className="gitlab-list">
              {mrs.map((mr) => (
                <div key={`${mr.projectId}-${mr.iid}`} className="gitlab-card">
                  <div className="gitlab-card-main">
                    <div className="gitlab-card-top">
                      <span className="gitlab-key">
                        {mr.projectName ? `${mr.projectName}!${mr.iid}` : `!${mr.iid}`}
                      </span>
                      {mr.draft && <span className="gitlab-badge is-muted">Draft</span>}
                      {mr.hasConflicts && <span className="gitlab-badge is-failed">有衝突</span>}
                      {mr.pipelineStatus && (
                        <span className={`gitlab-badge ${pipelineBadgeClass(mr.pipelineStatus)}`}>
                          CI: {mr.pipelineStatus}
                        </span>
                      )}
                      {mr.labels.slice(0, 3).map((lb) => (
                        <span key={lb} className="gitlab-label-chip">
                          {lb}
                        </span>
                      ))}
                    </div>
                    <button
                      type="button"
                      className="gitlab-card-title-btn"
                      onClick={() => void handleOpenMrDetail(mr)}
                    >
                      {mr.title}
                    </button>
                    <div className="gitlab-card-meta">
                      <span>
                        <code>{mr.sourceBranch}</code> → <code>{mr.targetBranch}</code>
                      </span>
                      <span>作者：{mr.authorName || '—'}</span>
                      <span>更新：{formatRelativeTime(mr.updatedAt)}</span>
                    </div>
                  </div>
                  <div className="gitlab-card-actions">
                    <button
                      type="button"
                      className="btn-secondary btn-sm"
                      onClick={() => void handleOpenMrDetail(mr)}
                    >
                      檢視 Diff 與討論
                    </button>
                    <a
                      href={mr.webUrl}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="btn-ghost btn-sm"
                    >
                      <IconExternal size={12} />
                      GitLab
                    </a>
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>
      ) : section === 'issues' ? (
        /* ── Section 4: Issues ───────────────────────────────────── */
        <section className="gitlab-panel">
          <div className="gitlab-filter-bar">
            <div className="gitlab-pill-group">
              {(
                [
                  ['assigned_to_me', '指派給我'],
                  ['created_by_me', '我建立的'],
                  ['all', '全部'],
                ] as Array<['assigned_to_me' | 'created_by_me' | 'all', string]>
              ).map(([val, label]) => (
                <button
                  key={val}
                  type="button"
                  className={`gitlab-filter-pill ${issueScope === val ? 'active' : ''}`}
                  onClick={() => setIssueScope(val)}
                >
                  {label}
                </button>
              ))}
            </div>
            <div className="gitlab-pill-group">
              {(
                [
                  ['opened', '開啟中'],
                  ['closed', '已關閉'],
                  ['all', '全部'],
                ] as Array<['opened' | 'closed' | 'all', string]>
              ).map(([val, label]) => (
                <button
                  key={val}
                  type="button"
                  className={`gitlab-filter-pill ${issueState === val ? 'active' : ''}`}
                  onClick={() => setIssueState(val)}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          {issues.length === 0 ? (
            <div className="gitlab-empty-inline">
              {loading ? '正在查詢 Issues...' : '目前篩選條件下沒有 GitLab Issues'}
            </div>
          ) : (
            <div className="gitlab-list">
              {issues.map((it) => (
                <div key={`${it.projectId}-${it.iid}`} className="gitlab-card">
                  <div className="gitlab-card-main">
                    <div className="gitlab-card-top">
                      <span className="gitlab-key">
                        {it.projectName ? `${it.projectName}#${it.iid}` : `#${it.iid}`}
                      </span>
                      <span className={`gitlab-badge ${it.state === 'opened' ? 'is-running' : ''}`}>
                        {it.state}
                      </span>
                      {it.labels.slice(0, 3).map((lb) => (
                        <span key={lb} className="gitlab-label-chip">
                          {lb}
                        </span>
                      ))}
                    </div>
                    <a
                      href={it.webUrl}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="gitlab-card-title"
                    >
                      {it.title}
                    </a>
                    <div className="gitlab-card-meta">
                      <span>作者：{it.authorName || '—'}</span>
                      <span>更新：{formatRelativeTime(it.updatedAt)}</span>
                    </div>
                  </div>
                  <a
                    href={it.webUrl}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="btn-ghost btn-sm"
                  >
                    <IconExternal size={12} />
                    開啟
                  </a>
                </div>
              ))}
            </div>
          )}
        </section>
      ) : section === 'todos' ? (
        /* ── Section 5: To-Do List ───────────────────────────────── */
        <section className="gitlab-panel">
          <div className="gitlab-filter-bar">
            <div className="gitlab-pill-group">
              <button
                type="button"
                className={`gitlab-filter-pill ${todoState === 'pending' ? 'active' : ''}`}
                onClick={() => setTodoState('pending')}
              >
                待處理 (Pending)
              </button>
              <button
                type="button"
                className={`gitlab-filter-pill ${todoState === 'done' ? 'active' : ''}`}
                onClick={() => setTodoState('done')}
              >
                已完成 (Done)
              </button>
            </div>
          </div>

          {todos.length === 0 ? (
            <div className="gitlab-empty-inline">
              {loading ? '正在查詢 To-Do 清單...' : '目前沒有符合條件的 To-Do 項目'}
            </div>
          ) : (
            <div className="gitlab-list">
              {todos.map((td) => (
                <div key={td.id} className="gitlab-card">
                  <div className="gitlab-card-main">
                    <div className="gitlab-card-top">
                      <span className="gitlab-badge is-running">{td.actionName}</span>
                      <span className="gitlab-badge">{td.targetType}</span>
                      <span className="gitlab-key">{td.projectName}</span>
                    </div>
                    <a
                      href={td.targetUrl}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="gitlab-card-title"
                    >
                      {td.targetTitle || td.body}
                    </a>
                    {td.body && td.body !== td.targetTitle && (
                      <p className="gitlab-project-desc">{td.body}</p>
                    )}
                    <div className="gitlab-card-meta">
                      <span>發起人：{td.authorName}</span>
                      <span>時間：{formatRelativeTime(td.createdAt)}</span>
                    </div>
                  </div>
                  <div className="gitlab-card-actions">
                    {td.state === 'pending' && (
                      <button
                        type="button"
                        className="btn-secondary btn-sm"
                        onClick={() => void handleMarkTodoDone(td.id)}
                      >
                        <IconCheck size={12} />
                        標記完成
                      </button>
                    )}
                    <a
                      href={td.targetUrl}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="btn-ghost btn-sm"
                    >
                      <IconExternal size={12} />
                      前往
                    </a>
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>
      ) : (
        /* ── Section 6: Snippets ─────────────────────────────────── */
        <section className="gitlab-panel">
          {snippets.length === 0 ? (
            <div className="gitlab-empty-inline">
              {loading ? '正在查詢 Snippets...' : '目前沒有任何 GitLab Snippets'}
            </div>
          ) : (
            <div className="gitlab-list">
              {snippets.map((sn) => (
                <div key={sn.id} className="gitlab-card">
                  <div className="gitlab-card-main">
                    <div className="gitlab-card-top">
                      <span className="gitlab-key">#{sn.id}</span>
                      <span className="gitlab-badge">{sn.visibility}</span>
                      {sn.fileName && <code className="gitlab-key">{sn.fileName}</code>}
                    </div>
                    <a
                      href={sn.webUrl}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="gitlab-card-title"
                    >
                      {sn.title}
                    </a>
                    {sn.description && <p className="gitlab-project-desc">{sn.description}</p>}
                    <div className="gitlab-card-meta">
                      <span>作者：{sn.authorName}</span>
                      <span>更新：{formatRelativeTime(sn.updatedAt)}</span>
                    </div>
                  </div>
                  <a
                    href={sn.webUrl}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="btn-ghost btn-sm"
                  >
                    <IconExternal size={12} />
                    檢視
                  </a>
                </div>
              ))}
            </div>
          )}
        </section>
      )}

      {/* Slide-over MR Detail Drawer */}
      {(selectedMrDetail || loadingMrDetail) && (
        <div
          className="gitlab-drawer-backdrop"
          onClick={() => setSelectedMrDetail(null)}
          role="dialog"
          aria-modal="true"
        >
          <div className="gitlab-drawer" onClick={(e) => e.stopPropagation()}>
            {loadingMrDetail || !selectedMrDetail ? (
              <div className="gitlab-empty-inline">正在讀取 Merge Request 詳情與 Diff...</div>
            ) : (
              <>
                <header className="gitlab-drawer-head">
                  <div>
                    <div className="gitlab-card-top">
                      <span className="gitlab-key">
                        {selectedMrDetail.summary.projectName}!{selectedMrDetail.summary.iid}
                      </span>
                      <span className="gitlab-badge is-running">
                        {selectedMrDetail.summary.state}
                      </span>
                      {selectedMrDetail.mergeStatus && (
                        <span className="gitlab-badge">{selectedMrDetail.mergeStatus}</span>
                      )}
                      {selectedMrDetail.summary.pipelineStatus && (
                        <span
                          className={`gitlab-badge ${pipelineBadgeClass(selectedMrDetail.summary.pipelineStatus)}`}
                        >
                          CI: {selectedMrDetail.summary.pipelineStatus}
                        </span>
                      )}
                    </div>
                    <h3>{selectedMrDetail.summary.title}</h3>
                    <div className="gitlab-card-meta">
                      <code>{selectedMrDetail.summary.sourceBranch}</code> →{' '}
                      <code>{selectedMrDetail.summary.targetBranch}</code> ·{' '}
                      {selectedMrDetail.summary.authorName}
                    </div>
                  </div>
                  <div className="gitlab-card-actions">
                    <a
                      href={selectedMrDetail.summary.webUrl}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="btn-secondary btn-sm"
                    >
                      <IconExternal size={12} />
                      GitLab 開啟
                    </a>
                    <button
                      type="button"
                      className="btn-icon sm"
                      onClick={() => setSelectedMrDetail(null)}
                      aria-label="關閉"
                    >
                      <IconX size={15} />
                    </button>
                  </div>
                </header>

                <div className="gitlab-drawer-tabs">
                  <button
                    type="button"
                    className={`gitlab-filter-pill ${mrDrawerTab === 'overview' ? 'active' : ''}`}
                    onClick={() => setMrDrawerTab('overview')}
                  >
                    說明 (Description)
                  </button>
                  <button
                    type="button"
                    className={`gitlab-filter-pill ${mrDrawerTab === 'changes' ? 'active' : ''}`}
                    onClick={() => setMrDrawerTab('changes')}
                  >
                    檔案變更 ({selectedMrDetail.changes.length})
                  </button>
                  <button
                    type="button"
                    className={`gitlab-filter-pill ${mrDrawerTab === 'notes' ? 'active' : ''}`}
                    onClick={() => setMrDrawerTab('notes')}
                  >
                    討論留言 ({selectedMrDetail.notes.filter((n) => !n.system).length})
                  </button>
                </div>

                <div className="gitlab-drawer-body">
                  {mrDrawerTab === 'overview' ? (
                    <pre className="gitlab-desc-pre">
                      {selectedMrDetail.description || '（無 MR 描述）'}
                    </pre>
                  ) : mrDrawerTab === 'changes' ? (
                    selectedMrDetail.changes.length === 0 ? (
                      <div className="gitlab-empty-inline">無檔案變更紀錄</div>
                    ) : (
                      <div className="gitlab-diff-list">
                        {selectedMrDetail.changes.map((ch) => (
                          <details key={ch.newPath} className="gitlab-diff-card" open>
                            <summary className="gitlab-diff-head mono">
                              <span>{ch.newPath}</span>
                              {ch.newFile && <span className="gitlab-badge is-success">NEW</span>}
                              {ch.deletedFile && (
                                <span className="gitlab-badge is-failed">DELETED</span>
                              )}
                              {ch.renamedFile && <span className="gitlab-badge">RENAMED</span>}
                            </summary>
                            <pre className="gitlab-code-pre">{ch.diff}</pre>
                          </details>
                        ))}
                      </div>
                    )
                  ) : (
                    <div className="gitlab-notes-pane">
                      <div className="gitlab-notes-list">
                        {selectedMrDetail.notes.filter((n) => !n.system).length === 0 ? (
                          <div className="gitlab-empty-inline">尚無人工討論留言</div>
                        ) : (
                          selectedMrDetail.notes
                            .filter((n) => !n.system)
                            .map((n) => (
                              <div key={n.id} className="gitlab-note-item">
                                <div className="gitlab-card-meta">
                                  <strong>{n.authorName || n.authorUsername}</strong>
                                  <span>{formatRelativeTime(n.createdAt)}</span>
                                </div>
                                <div className="gitlab-note-body">{n.body}</div>
                              </div>
                            ))
                        )}
                      </div>
                      <div className="gitlab-note-composer">
                        <input
                          type="text"
                          className="ui-input sm"
                          placeholder="輸入留言（Enter 送出；需具備 api 權限 PAT）"
                          value={mrNoteInput}
                          onChange={(e) => setMrNoteInput(e.target.value)}
                          onKeyDown={(e) => {
                            if (isPlainEnter(e)) {
                              e.preventDefault();
                              void handlePostMrNote();
                            }
                          }}
                          disabled={postingMrNote}
                        />
                        <button
                          type="button"
                          className="btn-primary btn-sm"
                          onClick={() => void handlePostMrNote()}
                          disabled={postingMrNote || !mrNoteInput.trim()}
                        >
                          <IconSend size={12} />
                          送出
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
};
