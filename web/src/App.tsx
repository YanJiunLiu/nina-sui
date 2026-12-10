import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { BookOutline } from './core/BookOutline';
import { CalendarView } from './modules/calendar/CalendarView';
import { CodeReaderView, MAX_CODE_TABS } from './modules/code/CodeReaderView';
import { CustomTabView } from './modules/custom-tabs/CustomTabView';
import { FolderTree } from './core/FolderTree';
import { GDriveSyncModal } from './shared/GDriveSyncModal';
import { GitLabView } from './modules/gitlab/GitLabView';
import {
  IconAlert,
  IconBookOpen,
  IconBriefcase,
  IconCalendar,
  IconCloud,
  IconFileCode,
  IconGitLab,
  IconListTree,
  IconPlus,
  IconRefresh,
  IconSettings,
  IconSidebar,
  IconSparkle,
  IconSprout,
  IconUser,
  IconX,
} from './shared/Icons';
import { JiraView } from './modules/jira/JiraView';
import { LiveTaskPanel } from './shared/LiveTaskPanel';
import { PikminView } from './modules/pikmin/PikminView';
import { SettingsModal, type SettingsTab } from './shared/SettingsModal';
import { StaticViewer, type ChapterNavItem } from './core/StaticViewer';
import { TabBuilderModal } from './modules/custom-tabs/TabBuilderModal';
import { TokenQuotaPill } from './shared/TokenQuotaPill';
import type {
  BookChapter,
  BookOutlineResponse,
  BookSubChapter,
  CustomTabDetail,
  CustomTabManifest,
  GDriveSyncPlan,
  GoogleAuthStatusPublic,
  HooksInstallStatus,
  LiveCaptureSnapshot,
  StaticTreeNode,
  StaticTreeResponse,
  WorkspaceModulesState,
} from './types/companion';
import { evaluateGoogleFeature } from './utils/googleGuard';

type CenterTab =
  | 'outline'
  | 'reader'
  | 'code'
  | 'calendar'
  | 'gitlab'
  | 'jira'
  | 'pikmin'
  | `custom:${string}`;

function readSessionCache<T>(key: string): T | null {
  try {
    const raw = window.sessionStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : null;
  } catch {
    return null;
  }
}

function writeSessionCache(key: string, val: unknown): void {
  try {
    window.sessionStorage.setItem(key, JSON.stringify(val));
  } catch {
    // Ignore storage quota errors
  }
}

function flattenFiles(nodes: StaticTreeNode[]): ChapterNavItem[] {
  const out: ChapterNavItem[] = [];
  const walk = (list: StaticTreeNode[]) => {
    for (const n of list) {
      if (n.kind === 'file') out.push({ path: n.path, title: n.name });
      else if (n.children) walk(n.children);
    }
  };
  walk(nodes);
  return out;
}

function findMatchingRoot(
  roots: StaticTreeNode[],
  filePath: string
): StaticTreeNode | undefined {
  let best: StaticTreeNode | undefined;
  for (const r of roots) {
    if (r.path === filePath || filePath.startsWith(`${r.path}/`)) {
      if (!best || r.path.length > best.path.length) best = r;
    }
  }
  return best;
}

export const App: React.FC = () => {
  const [activeTab, setActiveTab] = useState<CenterTab>('outline');
  const [tree, setTree] = useState<StaticTreeResponse | null>(() =>
    readSessionCache<StaticTreeResponse>('nina_tree_cache')
  );
  const [outline, setOutline] = useState<BookOutlineResponse | null>(() =>
    readSessionCache<BookOutlineResponse>('nina_outline_cache')
  );
  const [hooksStatus, setHooksStatus] = useState<HooksInstallStatus | null>(null);
  const [gdrivePlan, setGdrivePlan] = useState<GDriveSyncPlan | null>(null);
  const [googleAuth, setGoogleAuth] = useState<GoogleAuthStatusPublic | null>(null);
  const [checkingGoogle, setCheckingGoogle] = useState(false);
  const [startingGoogleOAuth, setStartingGoogleOAuth] = useState(false);
  const [googleAlertDismissed, setGoogleAlertDismissed] = useState(false);
  const [googlePopoverOpen, setGooglePopoverOpen] = useState(false);
  const [loadingStatic, setLoadingStatic] = useState<boolean>(() => !readSessionCache('nina_tree_cache'));

  // Dynamic sandbox custom tabs ("＋" Gemini Builder) & Drive-synced optional modules
  const [enabledModules, setEnabledModules] = useState<string[]>([]);
  const [customTabs, setCustomTabs] = useState<CustomTabManifest[]>([]);
  const [tabBuilderOpen, setTabBuilderOpen] = useState(false);
  const [editingCustomTab, setEditingCustomTab] = useState<CustomTabDetail | null>(null);

  const [selectedFilePath, setSelectedFilePath] = useState<string | null>(null);
  const [codeOpenPaths, setCodeOpenPaths] = useState<string[]>([]);
  const [activeCodePath, setActiveCodePath] = useState<string | null>(null);
  const [selectedChapterId, setSelectedChapterId] = useState<string | null>(null);
  const [activeGroupFilter, setActiveGroupFilter] = useState<string>('all');

  // Focused 2-column default: left sidebar open, right live drawer collapsed by default
  const [leftOpen, setLeftOpen] = useState(true);
  const [liveOpen, setLiveOpen] = useState(false);
  const [livePinned, setLivePinned] = useState(false);
  const [liveSnapshot, setLiveSnapshot] = useState<LiveCaptureSnapshot | null>(null);

  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>('google');
  const [gdriveOpen, setGdriveOpen] = useState(false);
  const [focusJiraKey, setFocusJiraKey] = useState<string | null>(null);

  const handleOpenJiraIssue = useCallback((issueKey?: string | null) => {
    const clean = issueKey?.trim().toUpperCase() || null;
    setFocusJiraKey(clean);
    setActiveTab('jira');
  }, []);

  const [toast, setToast] = useState<{ text: string; isError?: boolean } | null>(null);

  const notify = useCallback((text: string, isError = false) => {
    setToast({ text, isError });
    window.setTimeout(() => {
      setToast((curr) => (curr?.text === text ? null : curr));
    }, 3600);
  }, []);

  const loadCustomTabs = useCallback(async () => {
    try {
      const [tabsRes, modRes] = await Promise.all([
        fetch('/api/custom-tabs'),
        fetch('/api/workspace/modules'),
      ]);
      if (tabsRes.ok) {
        setCustomTabs(await tabsRes.json());
      }
      if (modRes.ok) {
        const modData: WorkspaceModulesState = await modRes.json();
        setEnabledModules(modData.enabledModules ?? []);
      }
    } catch {
      // Ignore
    }
  }, []);

  // Split fast UI data (tree + outline + custom tabs) from slower background probes (account-status, gdrive plan, hooks)
  const fetchStaticData = useCallback(async () => {
    setLoadingStatic((prev) => prev && !readSessionCache('nina_tree_cache'));
    try {
      const [treeRes, outlineRes] = await Promise.all([
        fetch('/api/static/tree'),
        fetch('/api/static/outline'),
      ]);
      if (treeRes.ok) {
        const t: StaticTreeResponse = await treeRes.json();
        setTree(t);
        writeSessionCache('nina_tree_cache', t);
        if (t.antigravityConnected) {
          void fetch('/api/hooks/status')
            .then((r) => (r.ok ? r.json() : null))
            .then((v) => v && setHooksStatus(v))
            .catch(() => {});
        }
      }
      if (outlineRes.ok) {
        const o = await outlineRes.json();
        setOutline(o);
        writeSessionCache('nina_outline_cache', o);
      }
    } catch (err) {
      console.error('Failed to load workspace tree/outline:', err);
    } finally {
      setLoadingStatic(false);
    }

    // Background non-blocking status probes (never delay initial UI render!)
    void fetch('/api/gdrive/plan')
      .then((r) => (r.ok ? r.json() : null))
      .then((v) => v && setGdrivePlan(v))
      .catch(() => {});
    void fetch('/api/google/auth/status')
      .then((r) => (r.ok ? r.json() : null))
      .then((v: GoogleAuthStatusPublic | null) => {
        if (!v) return;
        setGoogleAuth(v);
        if (v.signedIn) {
          void fetch('/api/google/auth/check-apis', { method: 'POST' })
            .then((r2) => (r2.ok ? r2.json() : null))
            .then((v2: GoogleAuthStatusPublic | null) => v2 && setGoogleAuth(v2))
            .catch(() => {});
        }
      })
      .catch(() => {});
    void loadCustomTabs();
  }, [loadCustomTabs]);

  const handleRecheckGoogleAccount = useCallback(async () => {
    setCheckingGoogle(true);
    try {
      const res = await fetch('/api/google/auth/check-apis', { method: 'POST' });
      if (res.ok) {
        const status: GoogleAuthStatusPublic = await res.json();
        setGoogleAuth(status);
        if (status.signedIn) {
          setGoogleAlertDismissed(false);
          notify(`已檢查 Google 帳號與 API 狀態：${status.email}`);
        } else {
          notify('尚未登入 nina-sui Google 帳號，Google 相關功能已鎖定', true);
        }
      }
    } catch {
      notify('檢查 Google 帳號狀態失敗', true);
    } finally {
      setCheckingGoogle(false);
    }
  }, [notify]);

  // Listen for OAuth popup completion postMessage
  useEffect(() => {
    const onMsg = (ev: MessageEvent) => {
      if (ev.data && ev.data.type === 'nina-google-auth-updated') {
        void handleRecheckGoogleAccount();
      }
    };
    window.addEventListener('message', onMsg);
    return () => window.removeEventListener('message', onMsg);
  }, [handleRecheckGoogleAccount]);

  useEffect(() => {
    fetchStaticData();
  }, [fetchStaticData]);

  useEffect(() => {
    if (!googlePopoverOpen) return;
    const close = () => setGooglePopoverOpen(false);
    window.addEventListener('click', close);
    return () => window.removeEventListener('click', close);
  }, [googlePopoverOpen]);

  const handleOpenSettings = useCallback((tab: SettingsTab = 'google') => {
    setSettingsTab(tab);
    setSettingsOpen(true);
  }, []);

  /**
   * 一鍵彈窗登入 Google 帳號：
   * 點選「登入 Google」→ 直接彈出 Google 官方登入分頁 → 登入完成後透過 postMessage 自動關閉並解鎖全站功能。
   * 僅當本機尚未設定任何 OAuth Client ID（未設環境變數也未儲存設定）時，引導前往設定頁一次性填入。
   */
  const handleQuickGoogleLogin = useCallback(async () => {
    setGooglePopoverOpen(false);
    setStartingGoogleOAuth(true);
    try {
      const res = await fetch('/api/google/oauth/start', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          redirectUri: `${window.location.origin}/api/google/oauth/callback`,
        }),
      });
      if (!res.ok) {
        let msg = '尚未設定 Google OAuth Client ID，請於設定中完成一次性設定';
        try {
          const j = (await res.json()) as { error?: string };
          if (j?.error) msg = j.error;
        } catch {
          // ignore
        }
        notify(msg, true);
        handleOpenSettings('google');
        return;
      }
      const data = (await res.json()) as { authUrl: string };
      const popup = window.open(data.authUrl, 'nina_google_oauth', 'width=540,height=680');
      if (!popup) {
        notify('瀏覽器封鎖了彈出分頁，請允許此網站彈出視窗後再點一次「登入 Google」', true);
      } else {
        notify('已開啟 Google 登入分頁，請於新分頁完成登入授權');
      }
    } catch {
      notify('啟動 Google 登入分頁失敗，請確認本機服務是否運作中', true);
    } finally {
      setStartingGoogleOAuth(false);
    }
  }, [handleOpenSettings, notify]);

  const handleLogoutGoogleQuick = useCallback(async () => {
    setGooglePopoverOpen(false);
    try {
      const res = await fetch('/api/google/auth/logout', { method: 'POST' });
      if (res.ok) {
        const updated: GoogleAuthStatusPublic = await res.json();
        setGoogleAuth(updated);
        notify('已登出 Google 帳號，所有 Google 與 Gemini 功能已重新上鎖');
      }
    } catch {
      notify('登出 Google 帳號失敗', true);
    }
  }, [notify]);

  const chapterNavItems = useMemo<ChapterNavItem[]>(() => {
    if (!tree) return [];
    if (selectedFilePath) {
      const rootMatch = findMatchingRoot(tree.roots, selectedFilePath);
      if (rootMatch) {
        const chapterFiles = flattenFiles(rootMatch.children);
        if (chapterFiles.length > 0) return chapterFiles;
      }
    }
    return flattenFiles(tree.roots);
  }, [tree, selectedFilePath]);

  const openFileInCodeTab = useCallback(
    (path: string) => {
      setCodeOpenPaths((prev) => {
        if (prev.includes(path)) {
          return prev;
        }
        if (prev.length >= MAX_CODE_TABS) {
          const evicted = prev[0];
          const evictedName = evicted.split('/').pop() || evicted;
          notify(`程式碼分頁已達上限 ${MAX_CODE_TABS} 個，已自動關閉最舊分頁「${evictedName}」`);
          return [...prev.slice(1), path];
        }
        return [...prev, path];
      });
      setActiveCodePath(path);
    },
    [notify]
  );

  const handleCloseCodePath = useCallback((path: string) => {
    setCodeOpenPaths((prev) => {
      const idx = prev.indexOf(path);
      const next = prev.filter((p) => p !== path);
      setActiveCodePath((curr) => {
        if (curr !== path) return curr;
        if (next.length === 0) return null;
        return next[Math.min(idx, next.length - 1)] ?? next[0];
      });
      return next;
    });
  }, []);

  const handleCloseAllCodePaths = useCallback(() => {
    setCodeOpenPaths([]);
    setActiveCodePath(null);
  }, []);

  const handleOpenFile = useCallback(
    (path: string) => {
      const matched = tree ? findMatchingRoot(tree.roots, path) : undefined;
      if (matched) setSelectedChapterId(matched.id);
      if (activeTab === 'code') {
        openFileInCodeTab(path);
        return;
      }
      setSelectedFilePath(path);
      setActiveTab('reader');
    },
    [tree, activeTab, openFileInCodeTab]
  );

  const handleSelectChapter = useCallback((chapterId: string) => {
    setSelectedChapterId(chapterId);
    setActiveTab('outline');
  }, []);

  const handleOpenSubChapter = useCallback(
    (sub: BookSubChapter, chapter: BookChapter) => {
      setSelectedChapterId(chapter.id);
      if (sub.kind === 'file') {
        setSelectedFilePath(sub.path);
        setActiveTab('reader');
      } else if (tree) {
        const findFolder = (nodes: StaticTreeNode[]): StaticTreeNode | null => {
          for (const n of nodes) {
            if (n.path === sub.path) return n;
            if (n.children) {
              const found = findFolder(n.children);
              if (found) return found;
            }
          }
          return null;
        };
        const folderNode = findFolder(tree.roots);
        const files = folderNode ? flattenFiles(folderNode.children) : [];
        if (files.length > 0) {
          setSelectedFilePath(files[0].path);
          setActiveTab('reader');
        }
      }
    },
    [tree]
  );

  const handleRenamedPath = useCallback(
    (oldPath: string, newPath: string, kind: 'file' | 'folder') => {
      const rewrite = (p: string): string => {
        if (p === oldPath) return newPath;
        if (kind === 'folder' && p.startsWith(`${oldPath}/`)) {
          return p.replace(`${oldPath}/`, `${newPath}/`);
        }
        return p;
      };
      if (selectedFilePath) setSelectedFilePath(rewrite(selectedFilePath));
      setCodeOpenPaths((prev) => prev.map(rewrite));
      if (activeCodePath) setActiveCodePath(rewrite(activeCodePath));
      if (selectedChapterId === oldPath) {
        setSelectedChapterId(newPath);
      }
      fetchStaticData();
    },
    [selectedFilePath, activeCodePath, selectedChapterId, fetchStaticData]
  );

  const handleDeletedPath = useCallback(
    (deletedPath: string, kind: 'file' | 'folder') => {
      const isDeleted = (p: string): boolean =>
        p === deletedPath || (kind === 'folder' && p.startsWith(`${deletedPath}/`));
      if (selectedFilePath && isDeleted(selectedFilePath)) {
        setSelectedFilePath(null);
        if (activeTab === 'reader') setActiveTab('outline');
      }
      setCodeOpenPaths((prev) => {
        const next = prev.filter((p) => !isDeleted(p));
        setActiveCodePath((curr) => (curr && isDeleted(curr) ? (next[0] ?? null) : curr));
        return next;
      });
      if (selectedChapterId === deletedPath) {
        setSelectedChapterId(null);
      }
      fetchStaticData();
    },
    [selectedFilePath, activeTab, selectedChapterId, fetchStaticData]
  );

  const runningCount =
    liveSnapshot?.runningCount ??
    (liveSnapshot?.tasks ?? []).filter((t) => t.status === 'running').length;
  const liveStatus =
    runningCount > 0 ? 'running' : (liveSnapshot?.currentTask?.status ?? 'idle');
  const liveLabel =
    runningCount > 0 ? `Antigravity 即時動態 (${runningCount})` : 'Antigravity 即時動態';

  const antigravityAvailable = Boolean(tree?.antigravityConnected);
  const googleConnected = Boolean(googleAuth?.signedIn);
  const googleEmail = googleAuth?.email ?? null;
  const driveGuard = evaluateGoogleFeature(googleAuth, 'drive');
  const geminiGuard = evaluateGoogleFeature(googleAuth, 'gemini');
  const canUseGoogleDrive = driveGuard.allowed;
  const canUseGemini = geminiGuard.allowed;
  const googlePillText = startingGoogleOAuth
    ? '開啟登入頁...'
    : !googleAuth
      ? 'Google 檢查中'
      : googleConnected
        ? googleEmail || 'Google 已登入'
        : '登入 Google';

  const ensureGeminiReady = useCallback((): boolean => {
    const g = evaluateGoogleFeature(googleAuth, 'gemini');
    if (g.allowed) return true;
    if (g.layer === 'login') {
      void handleQuickGoogleLogin();
      return false;
    }
    notify(g.reason, true);
    handleOpenSettings('google');
    return false;
  }, [googleAuth, handleOpenSettings, handleQuickGoogleLogin, notify]);

  return (
    <div className="app-shell">
      {/* Minimalist Warm Editorial Topbar (48px) */}
      <header className="topbar">
        <div className="topbar-left">
          <button
            type="button"
            className={`btn-icon ${leftOpen ? 'active' : ''}`}
            onClick={() => setLeftOpen((v) => !v)}
            title={leftOpen ? '收合資料夾欄' : '展開資料夾欄'}
            aria-label="切換左側資料夾欄"
          >
            <IconSidebar size={16} />
          </button>

          <button
            type="button"
            className="brand-btn"
            onClick={() => setActiveTab('outline')}
          >
            <span className="brand-logo">
              <IconSparkle size={13} />
            </span>
            <span className="brand-title">nina-sui</span>
          </button>

          <span className="topbar-divider" />

          <nav className="topbar-nav" aria-label="主檢視模式">
            <button
              type="button"
              className={`nav-tab ${activeTab === 'outline' ? 'active' : ''}`}
              onClick={() => setActiveTab('outline')}
            >
              <IconListTree size={14} />
              書本目錄
            </button>
            <button
              type="button"
              className={`nav-tab ${activeTab === 'reader' ? 'active' : ''}`}
              onClick={() => {
                if (!selectedFilePath && chapterNavItems.length > 0) {
                  setSelectedFilePath(chapterNavItems[0].path);
                }
                setActiveTab('reader');
              }}
            >
              <IconBookOpen size={14} />
              閱讀器
            </button>
            <button
              type="button"
              className={`nav-tab ${activeTab === 'code' ? 'active' : ''}`}
              onClick={() => setActiveTab('code')}
              title="唯讀程式碼閱讀、動畫執行流程分析與請求 Antigravity"
            >
              <IconFileCode size={14} />
              程式碼
              {codeOpenPaths.length > 0 && (
                <span className="code-nav-count">{codeOpenPaths.length}</span>
              )}
            </button>
            {enabledModules.includes('calendar') && (
              <button
                type="button"
                className={`nav-tab ${activeTab === 'calendar' ? 'active' : ''}`}
                onClick={() => setActiveTab('calendar')}
              >
                <IconCalendar size={14} />
                月曆紀錄
              </button>
            )}
            {enabledModules.includes('gitlab') && (
              <button
                type="button"
                className={`nav-tab ${activeTab === 'gitlab' ? 'active' : ''}`}
                onClick={() => setActiveTab('gitlab')}
              >
                <IconGitLab size={14} />
                GitLab
              </button>
            )}
            {enabledModules.includes('jira') && (
              <button
                type="button"
                className={`nav-tab ${activeTab === 'jira' ? 'active' : ''}`}
                onClick={() => setActiveTab('jira')}
              >
                <IconBriefcase size={14} />
                Jira
              </button>
            )}
            {enabledModules.includes('pikmin') && (
              <button
                type="button"
                className={`nav-tab ${activeTab === 'pikmin' ? 'active' : ''}`}
                onClick={() => setActiveTab('pikmin')}
              >
                <IconSprout size={14} />
                皮克敏資訊
              </button>
            )}
            {customTabs.map((ct) => {
              const tabKey: CenterTab = `custom:${ct.id}`;
              return (
                <button
                  key={ct.id}
                  type="button"
                  className={`nav-tab ${activeTab === tabKey ? 'active' : ''}`}
                  onClick={() => setActiveTab(tabKey)}
                  title={ct.description || ct.title}
                >
                  <IconSparkle size={13} />
                  {ct.title}
                </button>
              );
            })}
            <button
              type="button"
              className={`nav-tab is-add-tab ${!canUseGemini ? 'is-google-locked' : ''}`}
              onClick={() => {
                if (!ensureGeminiReady()) return;
                setEditingCustomTab(null);
                setTabBuilderOpen(true);
              }}
              title={
                canUseGemini
                  ? '與 Gemini 對話建立新分頁（0 秒即時渲染）'
                  : '🔒 需先登入 Google 帳號並授權 Gemini AI 權限'
              }
              aria-label="新增自訂分頁"
            >
              {canUseGemini ? <IconPlus size={14} /> : <span style={{ fontSize: 12 }}>🔒+</span>}
            </button>
          </nav>
        </div>

        <div className="topbar-right">
          {/* 自動偵測：本機找得到 Antigravity 才顯示 Token 盈餘膠囊，找不到就不顯示 */}
          {antigravityAvailable && <TokenQuotaPill onNotify={notify} />}

          {/* Standalone Google Account Pill（未登入點選「登入 Google」直接彈出 Google 登入分頁） */}
          <div
            className="google-pill-wrap"
            onClick={(e) => e.stopPropagation()}
          >
            <button
              type="button"
              className={`google-account-pill ${
                !googleAuth ? 'checking' : googleConnected ? 'connected' : 'disconnected'
              }`}
              onClick={() => {
                if (!googleConnected) {
                  void handleQuickGoogleLogin();
                } else {
                  setGooglePopoverOpen((v) => !v);
                }
              }}
              disabled={startingGoogleOAuth}
              title={
                googleConnected
                  ? `已登入 Google：${googleEmail}（點擊檢視權限或登出）`
                  : '點選「登入 Google」直接彈出 Google 官方登入分頁'
              }
            >
              <span
                className={`status-dot ${
                  !googleAuth ? 'idle' : googleConnected ? 'done' : 'error'
                }`}
              />
              <IconUser size={13} />
              <span className="google-pill-label">{googlePillText}</span>
            </button>

            {googlePopoverOpen && googleConnected && (
              <div className="google-popover" role="dialog" aria-label="Google 帳號連線資訊">
                <div className="google-popover-head">
                  <span className="status-dot done" />
                  <strong>nina-sui Google 帳號已登入</strong>
                </div>

                <div className="google-popover-body">
                  {googleEmail && (
                    <div className="google-popover-row">
                      <span className="google-popover-k">登入帳號</span>
                      <span className="google-popover-v mono">{googleEmail}</span>
                    </div>
                  )}
                  <div className="google-popover-row">
                    <span className="google-popover-k">已授權權限</span>
                    <span className="google-popover-v ok">
                      {`${googleAuth?.grantedScopes.length ?? 0} 項官方 Scopes`}
                    </span>
                  </div>
                  <div className="google-popover-row">
                    <span className="google-popover-k">已解鎖功能</span>
                    <span className="google-popover-v">
                      {[
                        googleAuth?.capabilities.drive ? 'Drive' : null,
                        googleAuth?.capabilities.calendar ? 'Calendar' : null,
                        googleAuth?.capabilities.slides ? 'Slides' : null,
                        googleAuth?.capabilities.gemini ? 'Gemini AI' : null,
                      ]
                        .filter(Boolean)
                        .join(' · ') || '僅基本身分'}
                    </span>
                  </div>
                </div>

                <div className="google-popover-foot">
                  <button
                    type="button"
                    className="btn-secondary btn-sm"
                    onClick={handleRecheckGoogleAccount}
                    disabled={checkingGoogle}
                  >
                    <IconRefresh size={12} />
                    {checkingGoogle ? '檢查中...' : '重新檢查'}
                  </button>
                  <button
                    type="button"
                    className="btn-ghost btn-sm"
                    onClick={() => void handleLogoutGoogleQuick()}
                  >
                    登出
                  </button>
                  <button
                    type="button"
                    className="btn-primary btn-sm"
                    onClick={() => {
                      setGooglePopoverOpen(false);
                      handleOpenSettings('google');
                    }}
                  >
                    管理權限
                  </button>
                </div>
              </div>
            )}
          </div>

          {/* 自動偵測：本機找得到 Antigravity 才顯示即時動態按鈕，找不到就不顯示 */}
          {antigravityAvailable && (
            <button
              type="button"
              className={`live-pill ${liveStatus} ${liveOpen ? 'open' : ''}`}
              onClick={() => setLiveOpen((v) => !v)}
              title="開啟／收合 Antigravity 即時動態抽屜（支援多任務並行監控）"
            >
              <span className={`status-dot ${liveStatus}`} />
              <span>{liveLabel}</span>
            </button>
          )}

          <button
            type="button"
            className={`topbar-drive-btn ${
              !canUseGoogleDrive
                ? 'is-google-locked'
                : (gdrivePlan?.pendingCount ?? 0) > 0
                  ? 'has-pending'
                  : ''
            }`}
            onClick={() => {
              if (!googleConnected) {
                void handleQuickGoogleLogin();
                return;
              }
              if (!canUseGoogleDrive) {
                notify(
                  '尚未授權 Google Drive 權限，請於「設定 → Google 帳號與權限」勾選並更新權限',
                  true
                );
                handleOpenSettings('google');
                return;
              }
              setGdriveOpen(true);
            }}
            title={
              canUseGoogleDrive
                ? '統一同步至 Google Drive（nina-sui/ 下的 zdoc ＋ wiki-doc ＋ 骨幹 schema）'
                : '🔒 需先登入 Google 帳號並授權 Drive 權限'
            }
          >
            <IconCloud size={14} />
            <span>{canUseGoogleDrive ? 'Drive' : '🔒 Drive'}</span>
            {canUseGoogleDrive && (gdrivePlan?.pendingCount ?? 0) > 0 && (
              <span className="topbar-drive-badge">{gdrivePlan?.pendingCount}</span>
            )}
          </button>

          <button
            type="button"
            className="btn-icon"
            onClick={() => handleOpenSettings(antigravityAvailable ? 'antigravity' : 'google')}
            title={antigravityAvailable ? 'Antigravity、Google 與 zdoc 設定' : 'Google 帳號與系統設定'}
            aria-label="開啟設定"
          >
            <IconSettings size={16} />
          </button>
        </div>
      </header>

      {/* Google Account Lockout Banner when nina-sui is not signed in */}
      {googleAuth && !googleAuth.signedIn && !googleAlertDismissed && (
        <div className="google-auth-banner" role="alert">
          <div className="google-auth-banner-left">
            <IconAlert size={15} className="google-auth-ico" />
            <span className="google-auth-msg">
              <strong>尚未登入 Google 帳號：</strong>
              所有 Google 服務與「詢問 Gemini」功能（Drive 統一同步／還原、跨裝置 Wiki-Doc、Google 月曆、Google Slides、Jira／皮克敏／自訂分頁 Gemini）目前均已鎖定。
            </span>
          </div>
          <div className="google-auth-banner-actions">
            <button
              type="button"
              className="btn-primary btn-sm"
              onClick={() => void handleQuickGoogleLogin()}
              disabled={startingGoogleOAuth}
            >
              {startingGoogleOAuth ? '開啟登入分頁...' : '登入 Google'}
            </button>
            <button
              type="button"
              className="btn-ghost btn-sm"
              onClick={() => handleOpenSettings('google')}
            >
              權限與 OAuth 設定
            </button>
            <button
              type="button"
              className="btn-icon sm"
              onClick={() => setGoogleAlertDismissed(true)}
              aria-label="暫時隱藏提示"
              title="暫時隱藏此提示"
            >
              <IconX size={13} />
            </button>
          </div>
        </div>
      )}

      {/* Focused 2-Column Stage + Slide-over / Pinned Live Drawer */}
      <div className="workspace-body">
        {leftOpen && (
          <FolderTree
            tree={tree}
            gdrivePlan={gdrivePlan}
            loading={loadingStatic}
            selectedFilePath={activeTab === 'code' ? activeCodePath : selectedFilePath}
            selectedChapterId={selectedChapterId}
            activeGroupFilter={activeGroupFilter}
            onSelectGroupFilter={setActiveGroupFilter}
            onSelectFile={handleOpenFile}
            onSelectChapter={handleSelectChapter}
            onRefresh={fetchStaticData}
            onCreatedFile={(createdPath) => {
              fetchStaticData();
              handleOpenFile(createdPath);
            }}
            onRenamedPath={handleRenamedPath}
            onDeletedPath={handleDeletedPath}
            onOpenGDriveSync={() => {
              if (!canUseGoogleDrive) {
                notify('Google Drive 已鎖定：請先登入您的 Google 帳號', true);
                handleOpenSettings('google');
                return;
              }
              setGdriveOpen(true);
            }}
            onOpenSettings={handleOpenSettings}
            onNotify={notify}
          />
        )}

        <main className="center-stage">
          {activeTab === 'outline' ? (
            <BookOutline
              outline={outline}
              loading={loadingStatic}
              activeChapterId={selectedChapterId}
              activeGroupFilter={activeGroupFilter}
              onSelectGroupFilter={setActiveGroupFilter}
              onOpenSubChapter={handleOpenSubChapter}
              onRefresh={fetchStaticData}
              onOpenSettings={handleOpenSettings}
            />
          ) : activeTab === 'code' ? (
            <CodeReaderView
              openPaths={codeOpenPaths}
              activePath={activeCodePath}
              onSelectPath={setActiveCodePath}
              onClosePath={handleCloseCodePath}
              onCloseAll={handleCloseAllCodePaths}
              googleAuth={googleAuth}
              antigravityAvailable={antigravityAvailable}
              onOpenGoogleSettings={() => handleOpenSettings('google')}
              onQuickGoogleLogin={handleQuickGoogleLogin}
              onNotify={notify}
              onAntigravityDispatched={() => {
                if (antigravityAvailable) setLiveOpen(true);
              }}
            />
          ) : activeTab === 'calendar' ? (
            <CalendarView
              onNotify={notify}
              onOpenJiraIssue={handleOpenJiraIssue}
              googleAuth={googleAuth}
              onOpenGoogleSettings={() => handleOpenSettings('google')}
            />
          ) : activeTab === 'gitlab' ? (
            <GitLabView onNotify={notify} />
          ) : activeTab === 'pikmin' ? (
            <PikminView
              onNotify={notify}
              googleAuth={googleAuth}
              onQuickGoogleLogin={handleQuickGoogleLogin}
              onOpenGoogleSettings={() => handleOpenSettings('google')}
            />
          ) : activeTab === 'jira' ? (
            <JiraView
              onNotify={notify}
              focusIssueKey={focusJiraKey}
              onConsumedFocusKey={() => setFocusJiraKey(null)}
              googleAuth={googleAuth}
              onQuickGoogleLogin={handleQuickGoogleLogin}
              onOpenGoogleSettings={() => handleOpenSettings('google')}
            />
          ) : activeTab.startsWith('custom:') ? (
            <CustomTabView
              tabId={activeTab.slice('custom:'.length)}
              googleAuth={googleAuth}
              onQuickGoogleLogin={handleQuickGoogleLogin}
              onOpenGoogleSettings={() => handleOpenSettings('google')}
              onEditWithGemini={(tab) => {
                if (!ensureGeminiReady()) return;
                setEditingCustomTab(tab);
                setTabBuilderOpen(true);
              }}
              onDeleted={(deletedId) => {
                setCustomTabs((prev) => prev.filter((t) => t.id !== deletedId));
                setActiveTab('outline');
              }}
              onNotify={notify}
            />
          ) : (
            <StaticViewer
              filePath={selectedFilePath}
              chapterNavItems={chapterNavItems}
              onSelectFile={handleOpenFile}
              onSaved={fetchStaticData}
              onBackToOutline={() => setActiveTab('outline')}
              onNotify={notify}
            />
          )}
        </main>

        {/* 自動偵測：本機找得到 Antigravity 才掛載即時動態抽屜與 SSE 連線，找不到則完全隱藏 */}
        {antigravityAvailable && (
          <LiveTaskPanel
            open={liveOpen}
            pinned={livePinned}
            onClose={() => setLiveOpen(false)}
            onTogglePin={() => setLivePinned((p) => !p)}
            onOpenArtifact={handleOpenFile}
            onLiveSnapshotChange={setLiveSnapshot}
            onArtifactsUpdated={fetchStaticData}
          />
        )}
      </div>

      <SettingsModal
        open={settingsOpen}
        initialTab={settingsTab}
        roots={tree?.roots ?? []}
        zdocGroups={tree?.zdocGroups ?? []}
        hooksStatus={hooksStatus}
        antigravityAvailable={antigravityAvailable}
        googleAuth={googleAuth}
        onGoogleAuthChanged={setGoogleAuth}
        onHooksStatusChange={setHooksStatus}
        onRecheckGoogleAccount={handleRecheckGoogleAccount}
        onClose={() => setSettingsOpen(false)}
        onSaved={() => {
          fetchStaticData();
        }}
        onRefreshTree={fetchStaticData}
      />

      <GDriveSyncModal
        open={gdriveOpen}
        googleAuth={googleAuth}
        onOpenGoogleSettings={() => handleOpenSettings('google')}
        onClose={() => setGdriveOpen(false)}
        onPlanUpdated={setGdrivePlan}
        onSyncedOrRestored={() => {
          fetchStaticData();
          void loadCustomTabs();
        }}
        onNotify={notify}
      />

      {tabBuilderOpen && (
        <TabBuilderModal
          editingTab={editingCustomTab}
          googleSignedIn={googleConnected}
          onClose={() => {
            setTabBuilderOpen(false);
            setEditingCustomTab(null);
          }}
          onCreated={(tab) => {
            setCustomTabs((prev) => {
              const exists = prev.some((t) => t.id === tab.manifest.id);
              return exists
                ? prev.map((t) => (t.id === tab.manifest.id ? tab.manifest : t))
                : [...prev, tab.manifest];
            });
            setActiveTab(`custom:${tab.manifest.id}`);
          }}
          onNotify={notify}
        />
      )}

      {toast && (
        <div className={`app-toast ${toast.isError ? 'error' : ''}`} role="status">
          {toast.text}
        </div>
      )}
    </div>
  );
};
