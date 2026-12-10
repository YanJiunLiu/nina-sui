import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { isPlainEnter } from '../../utils/ime';
import type {
  GitLabBlobContent,
  GitLabBranchSummary,
  GitLabCommitSummary,
  GitLabConfigPublic,
  GitLabConnectionTestResult,
  GitLabGroupSummary,
  GitLabJobSummary,
  GitLabMergeRequestSummary,
  GitLabMrDetail,
  GitLabPipelineSummary,
  GitLabProjectSummary,
  GitLabTreeEntry,
  GitLabWikiSelectedProject,
  GitLabWikiStatusResponse,
  WikiBuildProgress,
} from '../../types/companion';
import {
  IconCheck,
  IconExternal,
  IconGitLab,
  IconRefresh,
  IconSave,
  IconSearch,
  IconSend,
  IconSettings,
  IconSparkle,
  IconX,
} from '../../shared/Icons';

interface GitLabViewProps {
  onNotify: (message: string, isError?: boolean) => void;
}

type GitLabSection = 'wiki' | 'mrs' | 'browse';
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

function formatRelativeTime(iso: string | null | undefined): string {
  if (!iso) return '尚未更新';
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

  // Simplified 3-Tab Navigation（預設為「程式瀏覽」）
  const [section, setSection] = useState<GitLabSection>('browse');
  const [searchText, setSearchText] = useState('');
  const [loading, setLoading] = useState(false);

  // 1. Projects & GitLab Wiki-Doc Hub
  const [groups, setGroups] = useState<GitLabGroupSummary[]>([]);
  const [projectFilter, setProjectFilter] = useState<'all' | 'starred' | number>('all');
  const [projects, setProjects] = useState<GitLabProjectSummary[]>([]);
  const [wikiStatus, setWikiStatus] = useState<GitLabWikiStatusResponse | null>(null);
  const [savingSelection, setSavingSelection] = useState(false);
  const [buildingWiki, setBuildingWiki] = useState(false);
  const [wikiProgress, setWikiProgress] = useState<WikiBuildProgress | null>(null);
  const [previewDoc, setPreviewDoc] = useState<{ title: string; content: string } | null>(null);
  const pollTimerRef = useRef<number | null>(null);

  // 2. Merge Requests + Detail Drawer
  const [mrScope, setMrScope] = useState<MrScope>('all');
  const [mrState, setMrState] = useState<'opened' | 'merged' | 'all'>('opened');
  const [mrs, setMrs] = useState<GitLabMergeRequestSummary[]>([]);
  const [selectedMrDetail, setSelectedMrDetail] = useState<GitLabMrDetail | null>(null);
  const [loadingMrDetail, setLoadingMrDetail] = useState(false);
  const [mrDrawerTab, setMrDrawerTab] = useState<'overview' | 'changes' | 'notes'>('overview');
  const [mrNoteInput, setMrNoteInput] = useState('');
  const [postingMrNote, setPostingMrNote] = useState(false);

  // 3. Code Browser Workbench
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

  const loadWikiStatus = useCallback(async () => {
    try {
      const res = await fetch('/api/wiki/gitlab/status');
      if (!res.ok) return;
      const st: GitLabWikiStatusResponse = await res.json();
      setWikiStatus(st);
      if (st.progress?.running) {
        setBuildingWiki(true);
        setWikiProgress(st.progress);
      }
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    void loadConfig();
    void loadWikiStatus();
  }, [loadConfig, loadWikiStatus]);

  // Real-time Wiki progress polling while building
  useEffect(() => {
    if (!buildingWiki) {
      if (pollTimerRef.current) {
        window.clearInterval(pollTimerRef.current);
        pollTimerRef.current = null;
      }
      return;
    }
    const poll = async () => {
      try {
        const res = await fetch('/api/wiki/gitlab/progress');
        if (res.ok) {
          const prog: WikiBuildProgress = await res.json();
          setWikiProgress(prog);
        }
      } catch {
        // ignore
      }
    };
    void poll();
    pollTimerRef.current = window.setInterval(() => {
      void poll();
    }, 350);
    return () => {
      if (pollTimerRef.current) {
        window.clearInterval(pollTimerRef.current);
        pollTimerRef.current = null;
      }
    };
  }, [buildingWiki]);

  const loadProjectsAndGroups = useCallback(
    async (qText?: string) => {
      if (!config?.configured) return;
      setLoading(true);
      setLoadError(null);
      try {
        const q = (qText ?? searchText).trim();
        const params = new URLSearchParams({ perPage: '50' });
        if (q) params.set('search', q);
        if (projectFilter === 'starred') {
          params.set('starred', 'true');
        } else if (typeof projectFilter === 'number') {
          params.set('group_id', String(projectFilter));
        }
        const [projRes, grpRes, mrRes] = await Promise.all([
          fetch(`/api/gitlab/projects?${params.toString()}`),
          groups.length === 0 ? fetch('/api/gitlab/groups') : Promise.resolve(null),
          mrs.length === 0
            ? fetch('/api/gitlab/merge-requests?scope=all&state=opened')
            : Promise.resolve(null),
        ]);
        if (!projRes.ok) throw new Error(await readErrorText(projRes));
        const list: GitLabProjectSummary[] = await projRes.json();
        setProjects(list);
        if (grpRes && grpRes.ok) {
          setGroups(await grpRes.json());
        }
        if (mrRes && mrRes.ok) {
          setMrs(await mrRes.json());
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : '載入失敗';
        setLoadError(msg);
        onNotify(`載入 GitLab 專案失敗：${msg}`, true);
      } finally {
        setLoading(false);
      }
    },
    [config?.configured, searchText, projectFilter, groups.length, mrs.length, onNotify]
  );

  const loadMrs = useCallback(async () => {
    if (!config?.configured) return;
    setLoading(true);
    setLoadError(null);
    try {
      const params = new URLSearchParams({ scope: mrScope, state: mrState });
      if (searchText.trim()) params.set('search', searchText.trim());
      const res = await fetch(`/api/gitlab/merge-requests?${params.toString()}`);
      if (!res.ok) throw new Error(await readErrorText(res));
      setMrs(await res.json());
    } catch (err) {
      const msg = err instanceof Error ? err.message : '載入 MR 失敗';
      setLoadError(msg);
      onNotify(`載入 MR 失敗：${msg}`, true);
    } finally {
      setLoading(false);
    }
  }, [config?.configured, mrScope, mrState, searchText, onNotify]);

  useEffect(() => {
    if (!config?.configured) return;
    if (section === 'mrs') {
      void loadMrs();
    } else {
      void loadProjectsAndGroups();
    }
  }, [config?.configured, section, projectFilter, mrScope, mrState]);

  // Code browser workbench loader
  const loadWorkbench = useCallback(
    async (proj: GitLabProjectSummary, sub: ProjectSubTab, refBranch: string, pathStr: string) => {
      setLoadingWorkbench(true);
      try {
        const refParam = refBranch ? `&ref=${encodeURIComponent(refBranch)}` : '';
        if (sub === 'files') {
          const pathParam = pathStr ? `&path=${encodeURIComponent(pathStr)}` : '';
          const [treeRes, brRes] = await Promise.all([
            fetch(`/api/gitlab/projects/${proj.id}/tree?perPage=100${refParam}${pathParam}`),
            branches.length === 0
              ? fetch(`/api/gitlab/projects/${proj.id}/branches`)
              : Promise.resolve(null),
          ]);
          if (treeRes.ok) setTreeEntries(await treeRes.json());
          if (brRes && brRes.ok) setBranches(await brRes.json());
        } else if (sub === 'commits') {
          const res = await fetch(`/api/gitlab/projects/${proj.id}/commits?perPage=30${refParam}`);
          if (res.ok) setCommits(await res.json());
        } else if (sub === 'branches') {
          const res = await fetch(`/api/gitlab/projects/${proj.id}/branches`);
          if (res.ok) setBranches(await res.json());
        } else if (sub === 'pipelines') {
          const res = await fetch(`/api/gitlab/projects/${proj.id}/pipelines?perPage=20`);
          if (res.ok) setPipelines(await res.json());
        }
      } catch (err) {
        onNotify(err instanceof Error ? err.message : '載入專案內容失敗', true);
      } finally {
        setLoadingWorkbench(false);
      }
    },
    [branches.length, onNotify]
  );

  useEffect(() => {
    if (section !== 'browse' || !selectedProject) return;
    const branchToUse = selectedBranch || selectedProject.defaultBranch || 'main';
    void loadWorkbench(selectedProject, projectSubTab, branchToUse, treePath);
  }, [section, selectedProject, projectSubTab, selectedBranch, treePath, loadWorkbench]);

  const handleSaveConfig = async (e: React.FormEvent) => {
    e.preventDefault();
    setSavingConfig(true);
    setTestResult(null);
    try {
      const res = await fetch('/api/gitlab/config', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          baseUrl: baseUrlInput.trim() || DEFAULT_GITLAB_URL,
          token: tokenInput.trim() || null,
          clearToken: false,
          ignoreTlsErrors: ignoreTls,
          defaultGroup: defaultGroupInput.trim() || null,
        }),
      });
      if (!res.ok) throw new Error(await readErrorText(res));
      const updated: GitLabConfigPublic = await res.json();
      setConfig(updated);
      setTokenInput('');
      onNotify('已儲存 GitLab 連線設定');
      if (updated.configured) {
        setSettingsOpen(false);
        void loadProjectsAndGroups();
      }
    } catch (err) {
      onNotify(err instanceof Error ? err.message : '儲存 GitLab 設定失敗', true);
    } finally {
      setSavingConfig(false);
    }
  };

  const handleTestConnection = async () => {
    setTestingConn(true);
    setTestResult(null);
    try {
      const res = await fetch('/api/gitlab/test', { method: 'POST' });
      const data: GitLabConnectionTestResult = await res.json();
      setTestResult(data);
      onNotify(data.message, !data.ok);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : '連線測試失敗', true);
    } finally {
      setTestingConn(false);
    }
  };

  // Toggle project in selection (persisted to .nina-sui/wiki/manifest.json)
  const selectedIds = useMemo(
    () => new Set((wikiStatus?.selectedProjects ?? []).map((p) => p.id)),
    [wikiStatus?.selectedProjects]
  );

  // 「程式瀏覽」與「Merge Requests」僅顯示在「所有專案」中已勾選的專案
  const selectedBrowseProjects = useMemo<GitLabProjectSummary[]>(() => {
    const byId = new Map(projects.map((p) => [p.id, p]));
    return (wikiStatus?.selectedProjects ?? []).map((sp) => {
      const full = byId.get(sp.id);
      if (full) return full;
      return {
        id: sp.id,
        name: sp.name,
        pathWithNamespace: sp.pathWithNamespace,
        description: sp.description ?? '',
        defaultBranch: sp.defaultBranch || 'main',
        webUrl: sp.webUrl,
        lastActivityAt: '',
        visibility: 'private',
        openIssuesCount: 0,
      };
    });
  }, [wikiStatus?.selectedProjects, projects]);

  const filteredMrs = useMemo(
    () => mrs.filter((mr) => selectedIds.has(mr.projectId)),
    [mrs, selectedIds]
  );

  useEffect(() => {
    setSelectedProject((prev) => {
      if (prev && selectedBrowseProjects.some((p) => p.id === prev.id)) {
        return selectedBrowseProjects.find((p) => p.id === prev.id) ?? prev;
      }
      const next = selectedBrowseProjects.length > 0 ? selectedBrowseProjects[0] : null;
      if (next?.id !== prev?.id) {
        setSelectedBranch(next?.defaultBranch || 'main');
        setBranches([]);
        setTreePath('');
        setBlobPreview(null);
      }
      return next;
    });
  }, [selectedBrowseProjects]);

  const generatedDocMap = useMemo(() => {
    const m = new Map<number, GitLabWikiStatusResponse['generatedDocs'][number]>();
    for (const d of wikiStatus?.generatedDocs ?? []) {
      m.set(d.id, d);
    }
    return m;
  }, [wikiStatus?.generatedDocs]);

  const saveSelectionList = async (nextList: GitLabWikiSelectedProject[]) => {
    setSavingSelection(true);
    try {
      const res = await fetch('/api/wiki/gitlab/selection', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ projects: nextList }),
      });
      if (!res.ok) throw new Error(await readErrorText(res));
      const updated: GitLabWikiStatusResponse = await res.json();
      setWikiStatus(updated);
    } catch (err) {
      onNotify(err instanceof Error ? `更新 Wiki 專案清單失敗：${err.message}` : '更新清單失敗', true);
    } finally {
      setSavingSelection(false);
    }
  };

  const toggleProjectForWiki = (proj: GitLabProjectSummary) => {
    const current = wikiStatus?.selectedProjects ?? [];
    const exists = current.some((p) => p.id === proj.id);
    const next = exists
      ? current.filter((p) => p.id !== proj.id)
      : [
          ...current,
          {
            id: proj.id,
            name: proj.name,
            pathWithNamespace: proj.pathWithNamespace,
            description: proj.description,
            defaultBranch: proj.defaultBranch,
            webUrl: proj.webUrl,
          },
        ];
    void saveSelectionList(next);
  };

  const removeSelectedProject = (projId: number) => {
    const next = (wikiStatus?.selectedProjects ?? []).filter((p) => p.id !== projId);
    void saveSelectionList(next);
  };

  // Single Manual Action Button: 「立即更新Wiki」 with real-time progress bar
  const handleBuildWikiNow = async () => {
    if (buildingWiki) return;
    if ((wikiStatus?.selectedProjects.length ?? 0) === 0) {
      onNotify('請先在下方搜尋並勾選至少 1 個「納入 Wiki」的專案', true);
      return;
    }
    setBuildingWiki(true);
    setWikiProgress({
      domain: 'gitlab',
      running: true,
      percent: 6,
      stage: '啟動掃描已選取的 GitLab 專案…',
      currentItem: '',
      completedCount: 0,
      totalCount: wikiStatus?.selectedProjects.length ?? 1,
      startedAt: new Date().toISOString(),
      finishedAt: null,
      elapsedSecs: 0,
      message: null,
      error: null,
    });
    try {
      const res = await fetch('/api/wiki/gitlab/build', { method: 'POST' });
      if (!res.ok) throw new Error(await readErrorText(res));
      const updated: GitLabWikiStatusResponse = await res.json();
      setWikiStatus(updated);
      setWikiProgress(updated.progress);
      onNotify(
        updated.progress.message ||
          `已完成更新 ${updated.generatedDocs.length} 個專案的 GitLab Wiki-Doc`
      );
    } catch (err) {
      onNotify(err instanceof Error ? `更新 Wiki 失敗：${err.message}` : '更新 Wiki 失敗', true);
    } finally {
      setBuildingWiki(false);
    }
  };

  const handleOpenDocPreview = async (slug: string, title: string) => {
    try {
      const res = await fetch(`/api/wiki/gitlab/doc/${encodeURIComponent(slug)}`);
      if (!res.ok) throw new Error(await readErrorText(res));
      const payload = (await res.json()) as { content: string };
      setPreviewDoc({ title, content: payload.content });
    } catch (err) {
      onNotify(err instanceof Error ? err.message : '讀取 Wiki 預覽失敗', true);
    }
  };

  const openMrDetail = async (mr: GitLabMergeRequestSummary) => {
    setLoadingMrDetail(true);
    setMrDrawerTab('overview');
    try {
      const res = await fetch(`/api/gitlab/projects/${mr.projectId}/merge-requests/${mr.iid}`);
      if (!res.ok) throw new Error(await readErrorText(res));
      setSelectedMrDetail(await res.json());
    } catch (err) {
      onNotify(err instanceof Error ? err.message : '讀取 MR 詳情失敗', true);
    } finally {
      setLoadingMrDetail(false);
    }
  };

  const handlePostMrNote = async (e: React.FormEvent) => {
    e.preventDefault();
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
      setMrNoteInput('');
      await openMrDetail(selectedMrDetail.summary);
      onNotify('已送出 MR 留言');
    } catch (err) {
      onNotify(err instanceof Error ? err.message : '送出留言失敗', true);
    } finally {
      setPostingMrNote(false);
    }
  };

  const openBlobFile = async (entry: GitLabTreeEntry) => {
    if (!selectedProject) return;
    if (entry.entryType === 'tree') {
      setTreePath(entry.path);
      setBlobPreview(null);
      return;
    }
    try {
      const refBranch = selectedBranch || selectedProject.defaultBranch || 'main';
      const res = await fetch(
        `/api/gitlab/projects/${selectedProject.id}/blob?path=${encodeURIComponent(entry.path)}&ref=${encodeURIComponent(refBranch)}`
      );
      if (!res.ok) throw new Error(await readErrorText(res));
      setBlobPreview(await res.json());
    } catch (err) {
      onNotify(err instanceof Error ? err.message : '讀取檔案失敗', true);
    }
  };

  const togglePipelineJobs = async (pipelineId: number) => {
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
      if (res.ok) {
        const jobs: GitLabJobSummary[] = await res.json();
        setPipelineJobs((prev) => ({ ...prev, [pipelineId]: jobs }));
      }
    } catch {
      // ignore
    }
  };

  const selectedCount = wikiStatus?.selectedProjects.length ?? 0;
  const generatedCount = wikiStatus?.generatedDocs.length ?? 0;

  return (
    <div className="gl-stage gl-clean-shell">
      <div className="gl-container">
        {/* Compact Top Bar: 左側連線狀態標籤 ＋ 右側三個按鈕同一排；下方為分頁列 */}
        <header
          className="gl-clean-header"
          style={{
            padding: '10px 0 8px',
            alignItems: 'center',
            justifyContent: 'space-between',
            flexWrap: 'wrap',
            gap: 10,
          }}
        >
          <div style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
            <IconGitLab size={16} />
            <span className={`gl-conn-pill ${config?.configured ? 'is-ok' : 'is-off'}`}>
              <span className={`status-dot ${config?.configured ? 'done' : 'idle'}`} />
              {config?.configured
                ? config.baseUrl.replace(/^https?:\/\//, '')
                : '尚未連線 GitLab'}
            </span>
          </div>

          <div className="gl-clean-actions">
            <button
              type="button"
              className="btn-primary btn-sm"
              onClick={handleBuildWikiNow}
              disabled={buildingWiki || !config?.configured || selectedCount === 0}
              title="手動掃描已勾選的 GitLab 專案並更新本機 GitLab Wiki-Doc"
            >
              <IconSparkle size={13} />
              {buildingWiki
                ? `更新 Wiki 中 ${wikiProgress?.percent ?? 0}%`
                : '立即更新Wiki'}
            </button>

            <button
              type="button"
              className={`btn-secondary btn-sm ${settingsOpen ? 'active' : ''}`}
              onClick={() => setSettingsOpen((v) => !v)}
            >
              <IconSettings size={13} />
              連線設定
            </button>

            <button
              type="button"
              className="btn-icon sm"
              onClick={() => (section === 'mrs' ? void loadMrs() : void loadProjectsAndGroups())}
              disabled={loading || !config?.configured}
              title="重新整理 GitLab 清單"
            >
              <IconRefresh size={14} />
            </button>
          </div>
        </header>

        {/* Live Progress Bar for 「立即更新Wiki」 */}
        {buildingWiki && wikiProgress && (
          <div className="nina-live-progress-card" role="status" aria-live="polite">
            <div className="nina-live-progress-head">
              <strong>
                {wikiProgress.stage || '正在更新 GitLab Wiki-Doc…'}
                {wikiProgress.currentItem ? ` · ${wikiProgress.currentItem}` : ''}
              </strong>
              <span className="mono">
                {wikiProgress.percent}% · {wikiProgress.completedCount}/{wikiProgress.totalCount}{' '}
                專案（已耗時 {wikiProgress.elapsedSecs}s）
              </span>
            </div>
            <div className="nina-live-progress-track">
              <div
                className="nina-live-progress-fill"
                style={{ width: `${Math.max(6, wikiProgress.percent)}%` }}
              />
            </div>
          </div>
        )}

        {/* Settings Drawer */}
        {settingsOpen && (
          <form className="gl-settings-card" onSubmit={handleSaveConfig}>
            <div className="gl-settings-head">
              <strong>公司自架 GitLab 連線設定</strong>
              <span>PAT 僅加密留存本機，絕不寫入 Wiki-Doc 或上傳 Google Drive</span>
            </div>
            <div className="gl-settings-grid">
              <div className="gl-field">
                <label>GitLab 伺服器網址</label>
                <input
                  type="url"
                  className="ui-input sm"
                  value={baseUrlInput}
                  onChange={(e) => setBaseUrlInput(e.target.value)}
                  placeholder={DEFAULT_GITLAB_URL}
                  required
                />
              </div>
              <div className="gl-field">
                <label>
                  Personal Access Token（{config?.hasToken ? `已儲存 ${config.maskedToken}` : '尚未設定'}）
                </label>
                <input
                  type="password"
                  className="ui-input sm mono"
                  value={tokenInput}
                  onChange={(e) => setTokenInput(e.target.value)}
                  placeholder={config?.hasToken ? '留空維持原 Token，或輸入新 PAT' : 'glpat-...'}
                />
              </div>
              <div className="gl-field">
                <label>預設群組篩選（選填）</label>
                <input
                  type="text"
                  className="ui-input sm"
                  value={defaultGroupInput}
                  onChange={(e) => setDefaultGroupInput(e.target.value)}
                  placeholder="例：ieisw"
                />
              </div>
              <div className="gl-field gl-field-check">
                <label className="gl-checkbox-label">
                  <input
                    type="checkbox"
                    checked={ignoreTls}
                    onChange={(e) => setIgnoreTls(e.target.checked)}
                  />
                  <span>略過公司內網自簽 TLS 憑證檢查</span>
                </label>
              </div>
            </div>
            <div className="gl-settings-foot">
              <button
                type="button"
                className="btn-secondary btn-sm"
                onClick={handleTestConnection}
                disabled={testingConn || !config?.configured}
              >
                {testingConn ? '測試連線中…' : '測試連線'}
              </button>
              <button type="submit" className="btn-primary btn-sm" disabled={savingConfig}>
                <IconSave size={12} />
                {savingConfig ? '儲存中…' : '儲存設定'}
              </button>
              {testResult && (
                <span className={`gl-test-msg ${testResult.ok ? 'ok' : 'err'}`}>
                  {testResult.ok ? '✓ ' : '✕ '}
                  {testResult.message}
                </span>
              )}
            </div>
          </form>
        )}

        {/* Simplified 3-Tab Navigation（預設「程式瀏覽」） */}
        <nav className="gl-clean-tabs" role="tablist" aria-label="GitLab 功能分頁">
          <button
            type="button"
            role="tab"
            aria-selected={section === 'browse'}
            className={`gl-clean-tab ${section === 'browse' ? 'active' : ''}`}
            onClick={() => setSection('browse')}
          >
            <span>程式瀏覽</span>
            <span className="gl-tab-pill">{selectedBrowseProjects.length}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={section === 'mrs'}
            className={`gl-clean-tab ${section === 'mrs' ? 'active' : ''}`}
            onClick={() => setSection('mrs')}
          >
            <span>Merge Requests</span>
            <span className="gl-tab-pill">{filteredMrs.length}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={section === 'wiki'}
            className={`gl-clean-tab ${section === 'wiki' ? 'active' : ''}`}
            onClick={() => setSection('wiki')}
          >
            <span>所有專案</span>
            <span className="gl-tab-pill">{selectedCount} 已選</span>
          </button>
        </nav>

        {loadError && <div className="gl-error-banner">{loadError}</div>}

        {/* ================= TAB 1: 專案與 Wiki 知識庫（搜尋勾選 + 精簡美化卡片） ================= */}
        {section === 'wiki' && (
          <section className="gl-wiki-workspace">
            {/* Compact KPI Strip */}
            <div className="gl-kpi-strip">
              <div className="gl-kpi-card">
                <span className="gl-kpi-label">已納入 Wiki 專案</span>
                <strong className="gl-kpi-val">{selectedCount}</strong>
              </div>
              <div className="gl-kpi-card">
                <span className="gl-kpi-label">已產生知識文件</span>
                <strong className="gl-kpi-val">{generatedCount}</strong>
              </div>
              <div className="gl-kpi-card">
                <span className="gl-kpi-label">開啟中 MR（已選）</span>
                <strong className="gl-kpi-val">{filteredMrs.length}</strong>
              </div>
              <div className="gl-kpi-card">
                <span className="gl-kpi-label">上次更新 Wiki</span>
                <strong className="gl-kpi-val sm">
                  {formatRelativeTime(wikiStatus?.lastUpdatedAt)}
                </strong>
              </div>
            </div>

            {/* Selected Wiki Projects Pill Bar */}
            <div className="gl-selected-panel">
              <div className="gl-selected-head">
                <strong>已勾選納入 GitLab Wiki-Doc 的專案（{selectedCount}）</strong>
                {wikiStatus?.indexMarkdown && (
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={() =>
                      setPreviewDoc({
                        title: '00-GITLAB-INDEX.md（總索引）',
                        content: wikiStatus.indexMarkdown,
                      })
                    }
                  >
                    預覽總索引 Markdown
                  </button>
                )}
              </div>
              {selectedCount === 0 ? (
                <div className="gl-selected-empty">
                  尚未勾選任何專案。請在下方透過關鍵字搜尋公司 GitLab 專案，勾選「納入 Wiki」後按上方「立即更新Wiki」。
                </div>
              ) : (
                <div className="gl-selected-chips">
                  {(wikiStatus?.selectedProjects ?? []).map((sp) => {
                    const doc = generatedDocMap.get(sp.id);
                    return (
                      <div key={sp.id} className="gl-selected-chip">
                        <span className="gl-selected-chip-path">{sp.pathWithNamespace}</span>
                        {doc && (
                          <button
                            type="button"
                            className="gl-chip-preview-btn"
                            onClick={() => void handleOpenDocPreview(doc.slug, sp.pathWithNamespace)}
                            title="預覽此專案產出的 Wiki-Doc"
                          >
                            預覽
                          </button>
                        )}
                        <button
                          type="button"
                          className="gl-chip-remove-btn"
                          onClick={() => removeSelectedProject(sp.id)}
                          disabled={savingSelection}
                          aria-label={`從 Wiki 移除 ${sp.name}`}
                        >
                          <IconX size={11} />
                        </button>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>

            {/* Search & Group Filter Toolbar */}
            <div className="gl-search-toolbar">
              <form
                className="gl-search-form"
                onSubmit={(e) => {
                  e.preventDefault();
                  void loadProjectsAndGroups(searchText);
                }}
              >
                <IconSearch size={14} />
                <input
                  type="text"
                  className="gl-search-input"
                  placeholder="輸入專案名稱或群組關鍵字搜尋並勾選要納入 Wiki 的 Project（Enter 搜尋）…"
                  value={searchText}
                  onChange={(e) => setSearchText(e.target.value)}
                />
                <button type="submit" className="btn-secondary btn-sm" disabled={loading}>
                  搜尋
                </button>
              </form>

              <div className="gl-group-pills">
                <button
                  type="button"
                  className={`gl-pill-btn ${projectFilter === 'all' ? 'active' : ''}`}
                  onClick={() => setProjectFilter('all')}
                >
                  全部專案
                </button>
                <button
                  type="button"
                  className={`gl-pill-btn ${projectFilter === 'starred' ? 'active' : ''}`}
                  onClick={() => setProjectFilter('starred')}
                >
                  ★ 星號專案
                </button>
                {groups.slice(0, 8).map((g) => (
                  <button
                    key={g.id}
                    type="button"
                    className={`gl-pill-btn ${projectFilter === g.id ? 'active' : ''}`}
                    onClick={() => setProjectFilter(g.id)}
                  >
                    {g.fullPath}
                  </button>
                ))}
              </div>
            </div>

            {/* Clean Project Cards Grid */}
            {loading && projects.length === 0 ? (
              <div className="gl-empty-state">正在載入 GitLab 專案列表…</div>
            ) : projects.length === 0 ? (
              <div className="gl-empty-state">
                {config?.configured
                  ? '查無符合條件的 GitLab 專案，請嘗試更換搜尋關鍵字。'
                  : '請先點擊上方「連線設定」完成 GitLab 網址與 PAT 認證。'}
              </div>
            ) : (
              <div className="gl-proj-card-grid">
                {projects.map((p) => {
                  const isPicked = selectedIds.has(p.id);
                  const doc = generatedDocMap.get(p.id);
                  return (
                    <article
                      key={p.id}
                      className={`gl-proj-card ${isPicked ? 'is-picked' : ''}`}
                    >
                      <div className="gl-proj-card-top">
                        <div className="gl-proj-card-titles">
                          <span className="gl-proj-ns">{p.pathWithNamespace}</span>
                          <h3>{p.name}</h3>
                        </div>

                        <label className={`gl-wiki-toggle ${isPicked ? 'is-on' : ''}`}>
                          <input
                            type="checkbox"
                            checked={isPicked}
                            disabled={savingSelection}
                            onChange={() => toggleProjectForWiki(p)}
                          />
                          <span>{isPicked ? '已納入 Wiki' : '納入 Wiki'}</span>
                        </label>
                      </div>

                      {p.description && <p className="gl-proj-desc">{p.description}</p>}

                      <div className="gl-proj-meta-row">
                        <span className="gl-tag mono">{p.defaultBranch || 'main'}</span>
                        {doc?.techStack.map((t) => (
                          <span key={t} className="gl-tag is-tech">
                            {t}
                          </span>
                        ))}
                        {doc && (
                          <span className="gl-tag is-wiki-ready">
                            <IconCheck size={10} /> Wiki 已產生
                          </span>
                        )}
                        <span className="gl-proj-time">{formatRelativeTime(p.lastActivityAt)}</span>
                      </div>

                      <div className="gl-proj-card-foot">
                        {isPicked && (
                          <button
                            type="button"
                            className="btn-ghost btn-sm"
                            onClick={() => {
                              setSelectedProject(p);
                              setSelectedBranch(p.defaultBranch || 'main');
                              setBranches([]);
                              setTreePath('');
                              setBlobPreview(null);
                              setProjectSubTab('files');
                              setSection('browse');
                            }}
                          >
                            瀏覽程式碼
                          </button>
                        )}
                        {doc && (
                          <button
                            type="button"
                            className="btn-ghost btn-sm"
                            onClick={() => void handleOpenDocPreview(doc.slug, p.pathWithNamespace)}
                          >
                            檢視 Wiki
                          </button>
                        )}
                        <a
                          href={p.webUrl}
                          target="_blank"
                          rel="noreferrer"
                          className="btn-ghost btn-sm"
                        >
                          開啟 <IconExternal size={11} />
                        </a>
                      </div>
                    </article>
                  );
                })}
              </div>
            )}
          </section>
        )}

        {/* ================= TAB 2: MERGE REQUESTS ================= */}
        {section === 'mrs' && (
          <section className="gl-mr-section">
            <div className="gl-mr-toolbar">
              <div className="gl-group-pills">
                {(
                  [
                    ['all', '全部範圍'],
                    ['created_by_me', '我建立的'],
                    ['assigned_to_me', '指派給我'],
                    ['reviewer', '待我審查'],
                  ] as Array<[MrScope, string]>
                ).map(([s, label]) => (
                  <button
                    key={s}
                    type="button"
                    className={`gl-pill-btn ${mrScope === s ? 'active' : ''}`}
                    onClick={() => setMrScope(s)}
                  >
                    {label}
                  </button>
                ))}
              </div>
              <div className="gl-group-pills">
                {(
                  [
                    ['opened', '開啟中'],
                    ['merged', '已合併'],
                    ['all', '全部狀態'],
                  ] as const
                ).map(([st, label]) => (
                  <button
                    key={st}
                    type="button"
                    className={`gl-pill-btn ${mrState === st ? 'active' : ''}`}
                    onClick={() => setMrState(st)}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            {selectedCount === 0 ? (
              <div className="gl-empty-state">
                <p style={{ margin: '0 0 10px' }}>
                  尚未在「所有專案」勾選專案，Merge Requests 僅顯示已勾選的專案。
                </p>
                <button
                  type="button"
                  className="btn-primary btn-sm"
                  onClick={() => setSection('wiki')}
                >
                  前往「所有專案」勾選
                </button>
              </div>
            ) : loading && filteredMrs.length === 0 ? (
              <div className="gl-empty-state">正在載入 Merge Requests…</div>
            ) : filteredMrs.length === 0 ? (
              <div className="gl-empty-state">已勾選專案目前沒有符合條件的 Merge Request。</div>
            ) : (
              <div className="gl-mr-list">
                {filteredMrs.map((mr) => (
                  <article
                    key={`${mr.projectId}-${mr.iid}`}
                    className="gl-mr-card"
                    onClick={() => void openMrDetail(mr)}
                  >
                    <div className="gl-mr-card-top">
                      <span className="gl-tag mono">!{mr.iid}</span>
                      <span className="gl-proj-ns">{mr.projectName}</span>
                      {mr.pipelineStatus && (
                        <span className={`gl-pipe-badge ${pipelineBadgeClass(mr.pipelineStatus)}`}>
                          CI: {mr.pipelineStatus}
                        </span>
                      )}
                      {mr.hasConflicts && <span className="gl-pipe-badge is-failed">衝突</span>}
                      <span className="gl-proj-time">{formatRelativeTime(mr.updatedAt)}</span>
                    </div>
                    <h4>{mr.title}</h4>
                    <div className="gl-mr-card-foot">
                      <span className="mono">
                        {mr.sourceBranch} → {mr.targetBranch}
                      </span>
                      <span>作者：{mr.authorName}</span>
                      <a
                        href={mr.webUrl}
                        target="_blank"
                        rel="noreferrer"
                        className="btn-ghost btn-sm"
                        onClick={(e) => e.stopPropagation()}
                      >
                        開啟 GitLab <IconExternal size={11} />
                      </a>
                    </div>
                  </article>
                ))}
              </div>
            )}
          </section>
        )}

        {/* ================= TAB 3: CODE BROWSER ================= */}
        {section === 'browse' && (
          <section className="gl-browse-section">
            {selectedBrowseProjects.length === 0 ? (
              <div className="gl-empty-state">
                <p style={{ margin: '0 0 10px' }}>
                  {config?.configured
                    ? '尚未在「所有專案」勾選專案，程式瀏覽僅顯示已勾選的專案。'
                    : '請先點擊上方「連線設定」完成 GitLab 認證，再到「所有專案」勾選專案。'}
                </p>
                {config?.configured && (
                  <button
                    type="button"
                    className="btn-primary btn-sm"
                    onClick={() => setSection('wiki')}
                  >
                    前往「所有專案」勾選
                  </button>
                )}
              </div>
            ) : (
              <>
            <div className="gl-browse-bar">
              <select
                className="ui-input sm"
                value={selectedProject?.id ?? ''}
                onChange={(e) => {
                  const p =
                    selectedBrowseProjects.find((x) => x.id === Number(e.target.value)) || null;
                  setSelectedProject(p);
                  setSelectedBranch(p?.defaultBranch || 'main');
                  setBranches([]);
                  setTreePath('');
                  setBlobPreview(null);
                }}
              >
                {selectedBrowseProjects.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.pathWithNamespace}
                  </option>
                ))}
              </select>

              {branches.length > 0 && (
                <select
                  className="ui-input sm mono"
                  value={selectedBranch}
                  onChange={(e) => {
                    setSelectedBranch(e.target.value);
                    setTreePath('');
                    setBlobPreview(null);
                  }}
                >
                  {branches.map((b) => (
                    <option key={b.name} value={b.name}>
                      {b.name}
                    </option>
                  ))}
                </select>
              )}

              <div className="gl-group-pills">
                {(
                  [
                    ['files', '檔案目錄'],
                    ['commits', 'Commits'],
                    ['branches', '分支'],
                    ['pipelines', 'CI Pipelines'],
                  ] as Array<[ProjectSubTab, string]>
                ).map(([t, label]) => (
                  <button
                    key={t}
                    type="button"
                    className={`gl-pill-btn ${projectSubTab === t ? 'active' : ''}`}
                    onClick={() => setProjectSubTab(t)}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            {!selectedProject ? (
              <div className="gl-empty-state">請先於上方選擇一個 GitLab 專案。</div>
            ) : loadingWorkbench ? (
              <div className="gl-empty-state">載入中…</div>
            ) : projectSubTab === 'files' ? (
              <div className="gl-files-split">
                <div className="gl-tree-card">
                  {treePath && (
                    <button
                      type="button"
                      className="gl-tree-row is-up"
                      onClick={() => {
                        const parts = treePath.split('/');
                        parts.pop();
                        setTreePath(parts.join('/'));
                        setBlobPreview(null);
                      }}
                    >
                      ↩ 返回上層（{treePath}）
                    </button>
                  )}
                  {treeEntries.map((entry) => (
                    <button
                      key={entry.path}
                      type="button"
                      className="gl-tree-row"
                      onClick={() => void openBlobFile(entry)}
                    >
                      <span>{entry.entryType === 'tree' ? '📁' : '📄'}</span>
                      <span className="mono">{entry.name}</span>
                    </button>
                  ))}
                </div>
                <div className="gl-blob-card">
                  {blobPreview ? (
                    <>
                      <div className="gl-blob-head">
                        <strong className="mono">{blobPreview.path}</strong>
                        <span className="mono">{blobPreview.refName}</span>
                      </div>
                      <pre className="gl-blob-pre">{blobPreview.content}</pre>
                    </>
                  ) : (
                    <div className="gl-empty-state">點選左側檔案以預覽內容</div>
                  )}
                </div>
              </div>
            ) : projectSubTab === 'commits' ? (
              <div className="gl-mr-list">
                {commits.map((c) => (
                  <div key={c.id} className="gl-mr-card">
                    <div className="gl-mr-card-top">
                      <span className="gl-tag mono">{c.shortId}</span>
                      <span>{c.authorName}</span>
                      <span className="gl-proj-time">{formatRelativeTime(c.authoredDate)}</span>
                    </div>
                    <h4>{c.title}</h4>
                  </div>
                ))}
              </div>
            ) : projectSubTab === 'branches' ? (
              <div className="gl-mr-list">
                {branches.map((b) => (
                  <div key={b.name} className="gl-mr-card">
                    <div className="gl-mr-card-top">
                      <strong className="mono">{b.name}</strong>
                      {b.default && <span className="gl-tag is-wiki-ready">default</span>}
                      {b.protected && <span className="gl-tag">protected</span>}
                      <span className="gl-proj-time">{formatRelativeTime(b.committedDate)}</span>
                    </div>
                    <p className="gl-proj-desc">{b.commitTitle}</p>
                  </div>
                ))}
              </div>
            ) : (
              <div className="gl-mr-list">
                {pipelines.map((pl) => (
                  <div
                    key={pl.id}
                    className="gl-mr-card"
                    onClick={() => void togglePipelineJobs(pl.id)}
                  >
                    <div className="gl-mr-card-top">
                      <span className={`gl-pipe-badge ${pipelineBadgeClass(pl.status)}`}>
                        {pl.status}
                      </span>
                      <span className="gl-tag mono">#{pl.id}</span>
                      <span className="mono">{pl.refName}</span>
                      <span className="gl-proj-time">{formatRelativeTime(pl.updatedAt)}</span>
                    </div>
                    {expandedPipelineId === pl.id && pipelineJobs[pl.id] && (
                      <div className="gl-jobs-strip">
                        {pipelineJobs[pl.id].map((j) => (
                          <span key={j.id} className={`gl-pipe-badge ${pipelineBadgeClass(j.status)}`}>
                            {j.stage}: {j.name} ({j.status})
                          </span>
                        ))}
                      </div>
                    )}
                  </div>
                ))}
              </div>
            )}
              </>
            )}
          </section>
        )}
      </div>

      {/* Wiki-Doc Markdown Preview Modal */}
      {previewDoc && (
        <div className="modal-backdrop" onClick={() => setPreviewDoc(null)}>
          <div
            className="modal-card"
            style={{ width: 'min(820px, 92vw)', maxHeight: '84vh', display: 'flex', flexDirection: 'column' }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="modal-header">
              <strong>GitLab Wiki-Doc 預覽 · {previewDoc.title}</strong>
              <button type="button" className="btn-icon sm" onClick={() => setPreviewDoc(null)}>
                <IconX size={15} />
              </button>
            </div>
            <pre className="gl-blob-pre" style={{ flex: 1, overflow: 'auto', margin: 0, padding: 18 }}>
              {previewDoc.content}
            </pre>
          </div>
        </div>
      )}

      {/* MR Detail Drawer Modal */}
      {(selectedMrDetail || loadingMrDetail) && (
        <div className="modal-backdrop" onClick={() => setSelectedMrDetail(null)}>
          <div
            className="modal-card"
            style={{ width: 'min(880px, 94vw)', maxHeight: '86vh', display: 'flex', flexDirection: 'column' }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="modal-header">
              <strong>
                {selectedMrDetail
                  ? `!${selectedMrDetail.summary.iid} · ${selectedMrDetail.summary.title}`
                  : '載入 MR 詳情…'}
              </strong>
              <button
                type="button"
                className="btn-icon sm"
                onClick={() => setSelectedMrDetail(null)}
              >
                <IconX size={15} />
              </button>
            </div>
            {selectedMrDetail && (
              <div style={{ padding: 18, overflow: 'auto', display: 'flex', flexDirection: 'column', gap: 14 }}>
                <div className="gl-group-pills">
                  <button
                    type="button"
                    className={`gl-pill-btn ${mrDrawerTab === 'overview' ? 'active' : ''}`}
                    onClick={() => setMrDrawerTab('overview')}
                  >
                    說明
                  </button>
                  <button
                    type="button"
                    className={`gl-pill-btn ${mrDrawerTab === 'changes' ? 'active' : ''}`}
                    onClick={() => setMrDrawerTab('changes')}
                  >
                    變更檔案 ({selectedMrDetail.changes.length})
                  </button>
                  <button
                    type="button"
                    className={`gl-pill-btn ${mrDrawerTab === 'notes' ? 'active' : ''}`}
                    onClick={() => setMrDrawerTab('notes')}
                  >
                    留言 ({selectedMrDetail.notes.length})
                  </button>
                </div>

                {mrDrawerTab === 'overview' && (
                  <pre className="gl-blob-pre">
                    {selectedMrDetail.description || '（此 MR 尚無描述）'}
                  </pre>
                )}

                {mrDrawerTab === 'changes' && (
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                    {selectedMrDetail.changes.map((ch) => (
                      <div key={ch.newPath} className="gl-tree-card">
                        <div className="gl-blob-head">
                          <strong className="mono">{ch.newPath}</strong>
                        </div>
                        <pre className="gl-blob-pre">{ch.diff}</pre>
                      </div>
                    ))}
                  </div>
                )}

                {mrDrawerTab === 'notes' && (
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                    {selectedMrDetail.notes.map((n) => (
                      <div key={n.id} className="gl-mr-card">
                        <div className="gl-mr-card-top">
                          <strong>{n.authorName}</strong>
                          <span className="gl-proj-time">{formatRelativeTime(n.createdAt)}</span>
                        </div>
                        <p className="gl-proj-desc">{n.body}</p>
                      </div>
                    ))}
                    <form onSubmit={handlePostMrNote} style={{ display: 'flex', gap: 8 }}>
                      <input
                        type="text"
                        className="ui-input sm"
                        style={{ flex: 1 }}
                        placeholder="新增 Review 留言（Enter 送出）…"
                        value={mrNoteInput}
                        onChange={(e) => setMrNoteInput(e.target.value)}
                        onKeyDown={(e) => {
                          if (isPlainEnter(e)) {
                            e.preventDefault();
                            void handlePostMrNote(e);
                          }
                        }}
                      />
                      <button
                        type="submit"
                        className="btn-primary btn-sm"
                        disabled={postingMrNote || !mrNoteInput.trim()}
                      >
                        <IconSend size={12} />
                        送出
                      </button>
                    </form>
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
};
