import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { BookOutline } from './components/BookOutline';
import { CalendarView } from './components/CalendarView';
import { CustomTabView } from './components/CustomTabView';
import { FolderTree } from './components/FolderTree';
import { GDriveSyncModal } from './components/GDriveSyncModal';
import { GitLabView } from './components/GitLabView';
import {
  IconAlert,
  IconBookOpen,
  IconBriefcase,
  IconCalendar,
  IconCloud,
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
} from './components/Icons';
import { JiraView } from './components/JiraView';
import { LiveTaskPanel } from './components/LiveTaskPanel';
import { PikminView } from './components/PikminView';
import { SettingsModal, type SettingsTab } from './components/SettingsModal';
import { StaticViewer, type ChapterNavItem } from './components/StaticViewer';
import { TabBuilderModal } from './components/TabBuilderModal';
import { TokenQuotaPill } from './components/TokenQuotaPill';
import type {
  BookChapter,
  BookOutlineResponse,
  BookSubChapter,
  CustomTabDetail,
  CustomTabManifest,
  GDriveSyncPlan,
  GoogleAccountStatus,
  HooksInstallStatus,
  LiveCaptureSnapshot,
  StaticTreeNode,
  StaticTreeResponse,
} from './types/companion';

type CenterTab =
  | 'outline'
  | 'reader'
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
  const [googleAccount, setGoogleAccount] = useState<GoogleAccountStatus | null>(null);
  const [checkingGoogle, setCheckingGoogle] = useState(false);
  const [googleAlertDismissed, setGoogleAlertDismissed] = useState(false);
  const [googlePopoverOpen, setGooglePopoverOpen] = useState(false);
  const [loadingStatic, setLoadingStatic] = useState<boolean>(() => !readSessionCache('nina_tree_cache'));

  // Dynamic sandbox custom tabs ("＋" Gemini Builder)
  const [customTabs, setCustomTabs] = useState<CustomTabManifest[]>([]);
  const [tabBuilderOpen, setTabBuilderOpen] = useState(false);
  const [editingCustomTab, setEditingCustomTab] = useState<CustomTabDetail | null>(null);

  const [selectedFilePath, setSelectedFilePath] = useState<string | null>(null);
  const [selectedChapterId, setSelectedChapterId] = useState<string | null>(null);
  const [activeGroupFilter, setActiveGroupFilter] = useState<string>('all');

  // Focused 2-column default: left sidebar open, right live drawer collapsed by default
  const [leftOpen, setLeftOpen] = useState(true);
  const [liveOpen, setLiveOpen] = useState(false);
  const [livePinned, setLivePinned] = useState(false);
  const [liveSnapshot, setLiveSnapshot] = useState<LiveCaptureSnapshot | null>(null);

  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>('antigravity');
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
      const res = await fetch('/api/custom-tabs');
      if (res.ok) {
        setCustomTabs(await res.json());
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
        const t = await treeRes.json();
        setTree(t);
        writeSessionCache('nina_tree_cache', t);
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
    void fetch('/api/hooks/status')
      .then((r) => (r.ok ? r.json() : null))
      .then((v) => v && setHooksStatus(v))
      .catch(() => {});
    void fetch('/api/gdrive/plan')
      .then((r) => (r.ok ? r.json() : null))
      .then((v) => v && setGdrivePlan(v))
      .catch(() => {});
    void fetch('/api/antigravity/account-status')
      .then((r) => (r.ok ? r.json() : null))
      .then((v) => v && setGoogleAccount(v))
      .catch(() => {});
    void loadCustomTabs();
  }, [loadCustomTabs]);

  const handleRecheckGoogleAccount = useCallback(async () => {
    setCheckingGoogle(true);
    try {
      const res = await fetch('/api/antigravity/account-status?force=1');
      if (res.ok) {
        const status: GoogleAccountStatus = await res.json();
        setGoogleAccount(status);
        if (status.connected) {
          setGoogleAlertDismissed(false);
          notify(status.message || 'Google 帳號已連線');
        } else {
          notify(status.message || '尚未偵測到 Antigravity Google 帳號連線', true);
        }
      }
    } catch {
      notify('檢查 Google 帳號連線失敗', true);
    } finally {
      setCheckingGoogle(false);
    }
  }, [notify]);

  useEffect(() => {
    const nextAcct = liveSnapshot?.googleAccount;
    if (!nextAcct) return;
    setGoogleAccount((prev) => {
      if (
        prev &&
        (prev.checkedSource === 'antigravity-agy' || prev.checkedSource === 'host-bridge')
      ) {
        return prev;
      }
      return nextAcct;
    });
  }, [liveSnapshot]);

  useEffect(() => {
    fetchStaticData();
  }, [fetchStaticData]);

  useEffect(() => {
    if (!googlePopoverOpen) return;
    const close = () => setGooglePopoverOpen(false);
    window.addEventListener('click', close);
    return () => window.removeEventListener('click', close);
  }, [googlePopoverOpen]);

  const handleOpenSettings = useCallback((tab: SettingsTab = 'antigravity') => {
    setSettingsTab(tab);
    setSettingsOpen(true);
  }, []);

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

  const handleOpenFile = useCallback(
    (path: string) => {
      setSelectedFilePath(path);
      const matched = tree ? findMatchingRoot(tree.roots, path) : undefined;
      if (matched) setSelectedChapterId(matched.id);
      setActiveTab('reader');
    },
    [tree]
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
      if (selectedFilePath === oldPath) {
        setSelectedFilePath(newPath);
      } else if (kind === 'folder' && selectedFilePath?.startsWith(`${oldPath}/`)) {
        setSelectedFilePath(selectedFilePath.replace(`${oldPath}/`, `${newPath}/`));
      }
      if (selectedChapterId === oldPath) {
        setSelectedChapterId(newPath);
      }
      fetchStaticData();
    },
    [selectedFilePath, selectedChapterId, fetchStaticData]
  );

  const handleDeletedPath = useCallback(
    (deletedPath: string, kind: 'file' | 'folder') => {
      if (
        selectedFilePath &&
        (selectedFilePath === deletedPath ||
          (kind === 'folder' && selectedFilePath.startsWith(`${deletedPath}/`)))
      ) {
        setSelectedFilePath(null);
        setActiveTab('outline');
      }
      if (selectedChapterId === deletedPath) {
        setSelectedChapterId(null);
      }
      fetchStaticData();
    },
    [selectedFilePath, selectedChapterId, fetchStaticData]
  );

  const runningCount =
    liveSnapshot?.runningCount ??
    (liveSnapshot?.tasks ?? []).filter((t) => t.status === 'running').length;
  const liveStatus =
    runningCount > 0 ? 'running' : (liveSnapshot?.currentTask?.status ?? 'idle');
  const liveLabel =
    runningCount > 0 ? `Antigravity 即時動態 (${runningCount})` : 'Antigravity 即時動態';

  const googleConnected = googleAccount?.connected ?? false;
  const googleEmail = googleAccount?.accountEmail ?? null;
  const googlePillText = !googleAccount
    ? 'Google 檢查中'
    : googleConnected
      ? googleEmail || 'Google 已連線'
      : 'Google 未登入';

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
              className={`nav-tab ${activeTab === 'calendar' ? 'active' : ''}`}
              onClick={() => setActiveTab('calendar')}
            >
              <IconCalendar size={14} />
              月曆紀錄
            </button>
            <button
              type="button"
              className={`nav-tab ${activeTab === 'gitlab' ? 'active' : ''}`}
              onClick={() => setActiveTab('gitlab')}
            >
              <IconGitLab size={14} />
              GitLab
            </button>
            <button
              type="button"
              className={`nav-tab ${activeTab === 'jira' ? 'active' : ''}`}
              onClick={() => setActiveTab('jira')}
            >
              <IconBriefcase size={14} />
              Jira
            </button>
            <button
              type="button"
              className={`nav-tab ${activeTab === 'pikmin' ? 'active' : ''}`}
              onClick={() => setActiveTab('pikmin')}
            >
              <IconSprout size={14} />
              皮克敏資訊
            </button>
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
              className="nav-tab is-add-tab"
              onClick={() => {
                setEditingCustomTab(null);
                setTabBuilderOpen(true);
              }}
              title="與 Gemini 對話建立新分頁（0 秒即時渲染）"
              aria-label="新增自訂分頁"
            >
              <IconPlus size={14} />
            </button>
          </nav>
        </div>

        <div className="topbar-right">
          {/* Always-visible Gemini Token Surplus Pill */}
          <TokenQuotaPill onNotify={notify} />

          {/* Always-visible Google Account Connection & Identity Pill */}
          <div
            className="google-pill-wrap"
            onClick={(e) => e.stopPropagation()}
          >
            <button
              type="button"
              className={`google-account-pill ${
                !googleAccount ? 'checking' : googleConnected ? 'connected' : 'disconnected'
              }`}
              onClick={() => setGooglePopoverOpen((v) => !v)}
              title={
                googleAccount
                  ? `${googleAccount.message}（來源：${googleAccount.checkedSource}）`
                  : '檢查 Antigravity Google 帳號連線狀態'
              }
            >
              <span
                className={`status-dot ${
                  !googleAccount ? 'idle' : googleConnected ? 'done' : 'error'
                }`}
              />
              <IconUser size={13} />
              <span className="google-pill-label">{googlePillText}</span>
            </button>

            {googlePopoverOpen && (
              <div className="google-popover" role="dialog" aria-label="Google 帳號連線資訊">
                <div className="google-popover-head">
                  <span
                    className={`status-dot ${googleConnected ? 'done' : 'error'}`}
                  />
                  <strong>
                    {googleConnected ? 'Antigravity Google 帳號已連線' : 'Antigravity 尚未登入 Google 帳號'}
                  </strong>
                </div>

                <div className="google-popover-body">
                  {googleEmail && (
                    <div className="google-popover-row">
                      <span className="google-popover-k">登入帳號</span>
                      <span className="google-popover-v mono">{googleEmail}</span>
                    </div>
                  )}
                  <div className="google-popover-row">
                    <span className="google-popover-k">連線狀態</span>
                    <span className={`google-popover-v ${googleConnected ? 'ok' : 'err'}`}>
                      {googleConnected ? '已登入連線' : '未偵測到登入憑證'}
                    </span>
                  </div>
                  {googleAccount?.checkedSource && (
                    <div className="google-popover-row">
                      <span className="google-popover-k">偵測來源</span>
                      <span className="google-popover-v mono">{googleAccount.checkedSource}</span>
                    </div>
                  )}
                  {!googleConnected && (
                    <p className="google-popover-note">
                      {googleAccount?.message || '請確認 Antigravity 已啟動並完成 Google 帳號登入。'}
                    </p>
                  )}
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
                    onClick={() => {
                      setGooglePopoverOpen(false);
                      handleOpenSettings('antigravity');
                    }}
                  >
                    開啟設定
                  </button>
                </div>
              </div>
            )}
          </div>

          <button
            type="button"
            className={`live-pill ${liveStatus} ${liveOpen ? 'open' : ''}`}
            onClick={() => setLiveOpen((v) => !v)}
            title="開啟／收合 Antigravity 即時動態抽屜（支援多任務並行監控）"
          >
            <span className={`status-dot ${liveStatus}`} />
            <span>{liveLabel}</span>
          </button>

          <button
            type="button"
            className={`topbar-drive-btn ${(gdrivePlan?.pendingCount ?? 0) > 0 ? 'has-pending' : ''}`}
            onClick={() => setGdriveOpen(true)}
            title="Google Drive 同步與跨電腦一鍵還原（zdoc ＋ 工作區資料）"
          >
            <IconCloud size={14} />
            <span>Drive</span>
            {(gdrivePlan?.pendingCount ?? 0) > 0 && (
              <span className="topbar-drive-badge">{gdrivePlan?.pendingCount}</span>
            )}
          </button>

          <button
            type="button"
            className="btn-icon"
            onClick={() => handleOpenSettings('antigravity')}
            title="Antigravity 與 zdoc 設定"
            aria-label="開啟設定"
          >
            <IconSettings size={16} />
          </button>
        </div>
      </header>

      {/* Google Account Connection Alert Banner when Antigravity is not signed in */}
      {googleAccount && !googleAccount.connected && !googleAlertDismissed && (
        <div className="google-auth-banner" role="alert">
          <div className="google-auth-banner-left">
            <IconAlert size={15} className="google-auth-ico" />
            <span className="google-auth-msg">
              <strong>Google 帳號連線提醒：</strong>
              {googleAccount.message}（請確認 Antigravity 的 Google 帳號是否已登入並連線）
            </span>
          </div>
          <div className="google-auth-banner-actions">
            <button
              type="button"
              className="btn-secondary btn-sm"
              onClick={handleRecheckGoogleAccount}
              disabled={checkingGoogle}
            >
              <IconRefresh size={12} />
              {checkingGoogle ? '檢查中...' : '重新檢查連線'}
            </button>
            <button
              type="button"
              className="btn-ghost btn-sm"
              onClick={() => handleOpenSettings('antigravity')}
            >
              檢查設定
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
            selectedFilePath={selectedFilePath}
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
            onOpenGDriveSync={() => setGdriveOpen(true)}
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
          ) : activeTab === 'calendar' ? (
            <CalendarView onNotify={notify} onOpenJiraIssue={handleOpenJiraIssue} />
          ) : activeTab === 'gitlab' ? (
            <GitLabView onNotify={notify} />
          ) : activeTab === 'pikmin' ? (
            <PikminView onNotify={notify} />
          ) : activeTab === 'jira' ? (
            <JiraView
              onNotify={notify}
              focusIssueKey={focusJiraKey}
              onConsumedFocusKey={() => setFocusJiraKey(null)}
            />
          ) : activeTab.startsWith('custom:') ? (
            <CustomTabView
              tabId={activeTab.slice('custom:'.length)}
              onEditWithGemini={(tab) => {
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

        {/* Always mounted to maintain SSE status for topbar pill; renders drawer only when open */}
        <LiveTaskPanel
          open={liveOpen}
          pinned={livePinned}
          onClose={() => setLiveOpen(false)}
          onTogglePin={() => setLivePinned((p) => !p)}
          onOpenArtifact={handleOpenFile}
          onLiveSnapshotChange={setLiveSnapshot}
          onArtifactsUpdated={fetchStaticData}
        />
      </div>

      <SettingsModal
        open={settingsOpen}
        initialTab={settingsTab}
        roots={tree?.roots ?? []}
        zdocGroups={tree?.zdocGroups ?? []}
        hooksStatus={hooksStatus}
        googleAccount={googleAccount}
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
        onClose={() => setGdriveOpen(false)}
        onPlanUpdated={setGdrivePlan}
        onNotify={notify}
      />

      {tabBuilderOpen && (
        <TabBuilderModal
          editingTab={editingCustomTab}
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
