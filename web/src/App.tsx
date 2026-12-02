import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { BookOutline } from './components/BookOutline';
import { CalendarView } from './components/CalendarView';
import { CommandPalette, type PaletteAction } from './components/CommandPalette';
import { FolderTree } from './components/FolderTree';
import { GDriveSyncModal } from './components/GDriveSyncModal';
import {
  IconAlert,
  IconBookOpen,
  IconBriefcase,
  IconCalendar,
  IconCloud,
  IconListTree,
  IconRefresh,
  IconSearch,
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
import type {
  BookChapter,
  BookOutlineResponse,
  BookSubChapter,
  GDriveSyncPlan,
  GoogleAccountStatus,
  HooksInstallStatus,
  LiveCaptureSnapshot,
  StaticTreeNode,
  StaticTreeResponse,
} from './types/companion';

type CenterTab = 'outline' | 'reader' | 'calendar' | 'pikmin' | 'jira';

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
  const [tree, setTree] = useState<StaticTreeResponse | null>(null);
  const [outline, setOutline] = useState<BookOutlineResponse | null>(null);
  const [hooksStatus, setHooksStatus] = useState<HooksInstallStatus | null>(null);
  const [gdrivePlan, setGdrivePlan] = useState<GDriveSyncPlan | null>(null);
  const [googleAccount, setGoogleAccount] = useState<GoogleAccountStatus | null>(null);
  const [checkingGoogle, setCheckingGoogle] = useState(false);
  const [googleAlertDismissed, setGoogleAlertDismissed] = useState(false);
  const [googlePopoverOpen, setGooglePopoverOpen] = useState(false);
  const [loadingStatic, setLoadingStatic] = useState(true);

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
  const [cmdkOpen, setCmdkOpen] = useState(false);

  const [toast, setToast] = useState<{ text: string; isError?: boolean } | null>(null);

  const notify = useCallback((text: string, isError = false) => {
    setToast({ text, isError });
    window.setTimeout(() => {
      setToast((curr) => (curr?.text === text ? null : curr));
    }, 3600);
  }, []);

  const fetchStaticData = useCallback(async () => {
    setLoadingStatic(true);
    try {
      const [treeRes, outlineRes, hooksRes, gdRes, acctRes] = await Promise.all([
        fetch('/api/static/tree'),
        fetch('/api/static/outline'),
        fetch('/api/hooks/status'),
        fetch('/api/gdrive/plan'),
        fetch('/api/antigravity/account-status'),
      ]);
      if (treeRes.ok) setTree(await treeRes.json());
      if (outlineRes.ok) setOutline(await outlineRes.json());
      if (hooksRes.ok) setHooksStatus(await hooksRes.json());
      if (gdRes.ok) setGdrivePlan(await gdRes.json());
      if (acctRes.ok) setGoogleAccount(await acctRes.json());
    } catch (err) {
      console.error('Failed to load workspace data:', err);
    } finally {
      setLoadingStatic(false);
    }
  }, []);

  const handleRecheckGoogleAccount = useCallback(async () => {
    setCheckingGoogle(true);
    try {
      const res = await fetch('/api/antigravity/account-status');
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
    if (liveSnapshot?.googleAccount) {
      setGoogleAccount(liveSnapshot.googleAccount);
    }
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

  // Global Cmd+K / Ctrl+K shortcut for Command Palette
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setCmdkOpen((v) => !v);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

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

  const paletteActions = useMemo<PaletteAction[]>(
    () => [
      {
        id: 'go-outline',
        label: '前往書本目錄',
        description: '檢視所有靜態主資料夾章節與子章節摘要',
        icon: 'outline',
        onRun: () => setActiveTab('outline'),
      },
      {
        id: 'open-calendar',
        label: '開啟月曆紀錄',
        description: '每日基本資訊、固定任務與工作清單',
        icon: 'folder',
        onRun: () => setActiveTab('calendar'),
      },
      {
        id: 'open-pikmin',
        label: '開啟皮克敏最新資訊',
        description: '當月活動、活動香菇與 5 Layer 飾品排行',
        icon: 'live',
        onRun: () => setActiveTab('pikmin'),
      },
      {
        id: 'open-jira',
        label: '開啟 Jira 工作台',
        description: '拉取指派的 Jira 卡片、整理並上傳留言或更新描述',
        icon: 'sync',
        onRun: () => setActiveTab('jira'),
      },
      {
        id: 'toggle-live',
        label: liveOpen ? '收合 Antigravity 即時動態抽屜' : '開啟 Antigravity 即時動態抽屜',
        description: '檢視動態任務流程、內嵌事件歷程與最新產出文件',
        icon: 'live',
        onRun: () => setLiveOpen((v) => !v),
      },
      {
        id: 'gdrive-sync',
        label: '手動更新 zdoc 至 Google Drive',
        description: `檢查 zdoc 變更檔並生成 Antigravity 官方 Google Drive 外掛同步指令（待同步 ${gdrivePlan?.pendingCount ?? 0} 檔）`,
        icon: 'sync',
        onRun: () => setGdriveOpen(true),
      },
      {
        id: 'open-remote',
        label: '管理 SSH 遠端目錄連線',
        description: '透過 SSH 連接多台遠端電腦的知識目錄（支援 ~/.ssh/config 與金鑰）',
        icon: 'sync',
        onRun: () => handleOpenSettings('remote'),
      },
      {
        id: 'open-settings',
        label: '開啟 Antigravity 與 zdoc 設定',
        description: '更換 ANTIGRAVITY_HOME、zdoc 路徑或啟用 Lifecycle Hooks',
        icon: 'settings',
        onRun: () => handleOpenSettings('antigravity'),
      },
      {
        id: 'open-groups',
        label: '管理固定類群與新增 zdoc 類群',
        description: '檢視 conversations / brain 並新增 zdoc/A、zdoc/B 等主題類群',
        icon: 'folder',
        onRun: () => handleOpenSettings('groups'),
      },
    ],
    [liveOpen, gdrivePlan?.pendingCount, handleOpenSettings]
  );

  const runningCount =
    liveSnapshot?.runningCount ??
    (liveSnapshot?.tasks ?? []).filter((t) => t.status === 'running').length;
  const liveStatus =
    runningCount > 0 ? 'running' : (liveSnapshot?.currentTask?.status ?? 'idle');
  const liveLabel =
    runningCount > 1
      ? `${runningCount} 個任務執行中`
      : runningCount === 1
        ? 'Antigravity 執行中'
        : liveStatus === 'done'
          ? 'Antigravity 已完成'
          : liveStatus === 'error'
            ? 'Antigravity 異常'
            : 'Antigravity 動態';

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
              className={`nav-tab ${activeTab === 'pikmin' ? 'active' : ''}`}
              onClick={() => setActiveTab('pikmin')}
            >
              <IconSprout size={14} />
              皮克敏資訊
            </button>
            <button
              type="button"
              className={`nav-tab ${activeTab === 'jira' ? 'active' : ''}`}
              onClick={() => setActiveTab('jira')}
            >
              <IconBriefcase size={14} />
              Jira
            </button>
          </nav>
        </div>

        <div className="topbar-right">
          <button
            type="button"
            className="cmdk-trigger"
            onClick={() => setCmdkOpen(true)}
            title="全域搜尋與快速指令 (Cmd/Ctrl + K)"
          >
            <span className="cmdk-trigger-left">
              <IconSearch size={13} />
              <span className="cmdk-label">搜尋或指令...</span>
            </span>
            <span className="kbd-hint">⌘K</span>
          </button>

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
                  <div className="google-popover-row">
                    <span className="google-popover-k">登入帳號</span>
                    <span className="google-popover-v mono">
                      {googleEmail || (googleConnected ? '已連線（未揭露 Email）' : '未登入')}
                    </span>
                  </div>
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
                  <p className="google-popover-note">
                    {googleAccount?.message || '請確認 Antigravity 已啟動並完成 Google 帳號登入。'}
                  </p>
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
            className={`gdrive-topbar-btn ${(gdrivePlan?.pendingCount ?? 0) > 0 ? 'has-pending' : ''}`}
            onClick={() => setGdriveOpen(true)}
            title="手動更新 zdoc 至 Google Drive（官方外掛）"
          >
            <IconCloud size={14} />
            <span>Drive</span>
            {(gdrivePlan?.pendingCount ?? 0) > 0 && (
              <span className="gdrive-topbar-cnt">{gdrivePlan?.pendingCount}</span>
            )}
          </button>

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
            <CalendarView onNotify={notify} />
          ) : activeTab === 'pikmin' ? (
            <PikminView onNotify={notify} />
          ) : activeTab === 'jira' ? (
            <JiraView onNotify={notify} onExportedToZdoc={fetchStaticData} />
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

      <CommandPalette
        open={cmdkOpen}
        actions={paletteActions}
        onClose={() => setCmdkOpen(false)}
        onSelectFile={handleOpenFile}
      />

      {toast && (
        <div className={`app-toast ${toast.isError ? 'error' : ''}`} role="status">
          {toast.text}
        </div>
      )}
    </div>
  );
};
