import React, { useEffect, useState } from 'react';
import type {
  GoogleAccountStatus,
  HooksInstallStatus,
  RemoteAgentScriptResponse,
  SettingsResponse,
  StaticDirConfig,
  StaticTreeNode,
  WorkspaceSettings,
} from '../types/companion';
import { FolderPickerModal } from './FolderPickerModal';
import { RemoteSourcesTab } from './RemoteSourcesTab';
import {
  IconCheck,
  IconCopy,
  IconFolder,
  IconFolderOpen,
  IconGlobe,
  IconPlus,
  IconRefresh,
  IconSave,
  IconSparkle,
  IconTag,
  IconTrash,
  IconX,
} from './Icons';

export type SettingsTab = 'antigravity' | 'remote' | 'groups' | 'folders';

interface SettingsModalProps {
  open: boolean;
  initialTab?: SettingsTab;
  roots: StaticTreeNode[];
  zdocGroups: string[];
  hooksStatus: HooksInstallStatus | null;
  googleAccount: GoogleAccountStatus | null;
  onHooksStatusChange: (status: HooksInstallStatus) => void;
  onRecheckGoogleAccount: () => void;
  onClose: () => void;
  onSaved: (resp: SettingsResponse) => void;
  onRefreshTree?: () => void;
}

interface PickerTarget {
  title: string;
  initialPath: string | null;
  showHidden?: boolean;
  onApply: (fullPath: string) => void;
}

async function readError(res: Response, fallback: string): Promise<string> {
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

export const SettingsModal: React.FC<SettingsModalProps> = ({
  open,
  initialTab = 'antigravity',
  zdocGroups,
  hooksStatus,
  googleAccount,
  onHooksStatusChange,
  onRecheckGoogleAccount,
  onClose,
  onSaved,
  onRefreshTree,
}) => {
  const [activeTab, setActiveTab] = useState<SettingsTab>(initialTab);
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [hooksBusy, setHooksBusy] = useState(false);
  const [creatingZdoc, setCreatingZdoc] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [copiedCmd, setCopiedCmd] = useState(false);

  const [meta, setMeta] = useState<SettingsResponse | null>(null);
  const [draft, setDraft] = useState<WorkspaceSettings | null>(null);
  const [pickerTarget, setPickerTarget] = useState<PickerTarget | null>(null);

  const [newDirLabel, setNewDirLabel] = useState('');
  const [newDirPath, setNewDirPath] = useState('');
  const [newZdocGroupName, setNewZdocGroupName] = useState('');
  const [remoteHubUrl, setRemoteHubUrl] = useState('http://127.0.0.1:4173');
  const [remoteScript, setRemoteScript] = useState<RemoteAgentScriptResponse | null>(null);
  const [copiedRemoteCmd, setCopiedRemoteCmd] = useState(false);

  const loadRemoteScript = async (hubUrl: string) => {
    try {
      const res = await fetch(`/api/live/remote-script?hubUrl=${encodeURIComponent(hubUrl)}`);
      if (res.ok) {
        setRemoteScript(await res.json());
      }
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    if (!open) return;
    void loadRemoteScript(remoteHubUrl);
  }, [open, remoteHubUrl]);

  useEffect(() => {
    if (!open) return;
    setActiveTab(initialTab);
    setError(null);
    setNotice(null);
    setPickerTarget(null);
    setLoading(true);

    fetch('/api/settings')
      .then(async (res) => {
        if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
        return res.json() as Promise<SettingsResponse>;
      })
      .then((data) => {
        setMeta(data);
        const cloned = structuredClone(data.settings);
        cloned.staticDirs = cloned.staticDirs.map((d, idx) => ({
          ...d,
          path: data.resolvedStaticDirPaths[idx] || d.path,
        }));
        setDraft(cloned);
      })
      .catch((err) => setError(err instanceof Error ? err.message : '載入設定失敗'))
      .finally(() => setLoading(false));
  }, [open, initialTab]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !pickerTarget) onClose();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, pickerTarget, onClose]);

  if (!open) return null;

  const handleSave = async () => {
    if (!draft) return;
    setSaving(true);
    setError(null);
    setNotice(null);
    try {
      const res = await fetch('/api/settings', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(draft),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const saved: SettingsResponse = await res.json();
      setMeta(saved);
      const cloned = structuredClone(saved.settings);
      cloned.staticDirs = cloned.staticDirs.map((d, idx) => ({
        ...d,
        path: saved.resolvedStaticDirPaths[idx] || d.path,
      }));
      setDraft(cloned);
      setNotice('已儲存設定並即時套用。');
      onSaved(saved);
    } catch (err) {
      setError(err instanceof Error ? err.message : '儲存設定失敗');
    } finally {
      setSaving(false);
    }
  };

  const handleToggleHooks = async (install: boolean) => {
    setHooksBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await fetch(install ? '/api/hooks/install' : '/api/hooks/uninstall', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ project: false }),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const status: HooksInstallStatus = await res.json();
      onHooksStatusChange(status);
      setNotice(
        install
          ? `已安裝 Antigravity Hooks 至 ${status.configPath}`
          : '已移除 Antigravity Hooks（仍維持背景自動輪詢）'
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : '更新 Hooks 設定失敗');
    } finally {
      setHooksBusy(false);
    }
  };

  const handleAddStaticDir = (e: React.FormEvent) => {
    e.preventDefault();
    if (!draft) return;
    const path = newDirPath.trim();
    if (!path) {
      setError('請先點擊「瀏覽選擇」挑選資料夾路徑');
      return;
    }
    const label =
      newDirLabel.trim() ||
      path.replace(/\/+$/, '').split('/').pop() ||
      '自訂資料夾';
    const next: StaticDirConfig = {
      id: '',
      label,
      path,
      enabled: true,
      groupId: null,
    };
    setDraft({ ...draft, staticDirs: [...draft.staticDirs, next] });
    setNewDirLabel('');
    setNewDirPath('');
    setError(null);
  };

  const handleCreateZdocGroup = async (e: React.FormEvent) => {
    e.preventDefault();
    const cleaned = newZdocGroupName.trim().replace(/^zdoc\//i, '');
    if (!cleaned) {
      setError('請輸入 zdoc 類群名稱（例如：A、B、學習筆記、irm_project）');
      return;
    }
    setCreatingZdoc(true);
    setError(null);
    setNotice(null);
    try {
      const res = await fetch('/api/static/folder', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ name: cleaned, parentPath: 'zdoc' }),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      setNewZdocGroupName('');
      setNotice(`已建立 zdoc 類群「zdoc/${cleaned}」`);
      onRefreshTree?.();
    } catch (err) {
      setError(err instanceof Error ? err.message : '建立 zdoc 類群失敗');
    } finally {
      setCreatingZdoc(false);
    }
  };

  return (
    <>
      <div className="modal-backdrop" onClick={onClose} role="dialog" aria-modal="true">
        <div className="modal-card settings-modal" onClick={(e) => e.stopPropagation()}>
          <header className="modal-head">
            <div>
              <h2 className="modal-title">Antigravity 與工作區設定</h2>
              <p className="modal-sub">
                直連 ~/.gemini/antigravity（conversations / brain / zdoc），並透過視窗管理完整路徑
              </p>
            </div>
            <button type="button" className="btn-icon" onClick={onClose} aria-label="關閉">
              <IconX size={16} />
            </button>
          </header>

          <nav className="modal-tabs" aria-label="設定分頁">
            <button
              type="button"
              className={`modal-tab ${activeTab === 'antigravity' ? 'active' : ''}`}
              onClick={() => setActiveTab('antigravity')}
            >
              <IconSparkle size={14} />
              Antigravity 與 zdoc
            </button>
            <button
              type="button"
              className={`modal-tab ${activeTab === 'remote' ? 'active' : ''}`}
              onClick={() => setActiveTab('remote')}
            >
              <IconGlobe size={14} />
              遠端知識目錄
            </button>
            <button
              type="button"
              className={`modal-tab ${activeTab === 'groups' ? 'active' : ''}`}
              onClick={() => setActiveTab('groups')}
            >
              <IconTag size={14} />
              固定類群與 zdoc
            </button>
            <button
              type="button"
              className={`modal-tab ${activeTab === 'folders' ? 'active' : ''}`}
              onClick={() => setActiveTab('folders')}
            >
              <IconFolder size={14} />
              顯示與額外資料夾
            </button>
          </nav>

          <div className="modal-body">
            {loading || !draft ? (
              <div style={{ padding: 32, textAlign: 'center', color: 'var(--ink-3)' }}>
                載入設定中...
              </div>
            ) : (
              <>
                {error && <div className="set-alert err">{error}</div>}
                {notice && <div className="set-alert ok">{notice}</div>}

                {/* TAB 1: Antigravity 與 zdoc 目錄 */}
                {activeTab === 'antigravity' && (
                  <>
                    <div className="set-card">
                      <div className="set-card-title">Antigravity 系統主目錄 (ANTIGRAVITY_HOME)</div>
                      <p className="set-help">
                        統一串聯 Antigravity 的 <code>conversations</code>（對話紀錄）、<code>brain</code>（產出文件）與即時任務進度；留空將自動偵測 <code>~/.gemini/antigravity</code>。
                      </p>

                      <div className="set-field">
                        <label className="set-label">ANTIGRAVITY_HOME 完整路徑</label>
                        <div className="set-path-picker-row">
                          <input
                            type="text"
                            className="ui-input mono"
                            value={draft.antigravityHome ?? meta?.resolvedAntigravityHome ?? ''}
                            onChange={(e) =>
                              setDraft({
                                ...draft,
                                antigravityHome: e.target.value.trim() ? e.target.value : null,
                              })
                            }
                            placeholder="點擊右側瀏覽選擇（預設自動偵測 ~/.gemini/antigravity）"
                            title={draft.antigravityHome ?? meta?.resolvedAntigravityHome ?? ''}
                          />
                          <button
                            type="button"
                            className="btn-secondary"
                            onClick={() =>
                              setPickerTarget({
                                title: '選擇 Antigravity 主目錄（如 ~/.gemini/antigravity）',
                                initialPath:
                                  draft.antigravityHome ||
                                  meta?.resolvedAntigravityHome ||
                                  '~/.gemini',
                                showHidden: true,
                                onApply: (picked) =>
                                  setDraft((curr) =>
                                    curr ? { ...curr, antigravityHome: picked } : curr
                                  ),
                              })
                            }
                          >
                            <IconFolderOpen size={14} />
                            瀏覽選擇
                          </button>
                          {draft.antigravityHome && (
                            <button
                              type="button"
                              className="btn-ghost btn-sm"
                              onClick={() => setDraft({ ...draft, antigravityHome: null })}
                            >
                              自動偵測
                            </button>
                          )}
                        </div>
                      </div>

                      {meta && (
                        <div className="set-hint-box">
                          <span
                            className={`status-dot ${meta.antigravityConnected ? 'done' : 'idle'}`}
                          />
                          <span className="full-path-text">
                            {meta.antigravityConnected
                              ? `已連線串聯：${meta.resolvedAntigravityHome}`
                              : '尚未偵測到有效的 Antigravity brain 目錄'}
                          </span>
                        </div>
                      )}
                    </div>

                    <div className="set-card">
                      <div className="set-card-title">zdoc 個人文件庫根目錄</div>
                      <p className="set-help">
                        預設位於 <code>~/.gemini/antigravity/zdoc</code>。此目錄下的每個第一層子資料夾（如 <code>zdoc/A</code>、<code>zdoc/B</code>）會自動成為左側 Sidebar 類群，並可手動同步至 Google Drive。
                      </p>

                      <div className="set-field">
                        <label className="set-label">zdoc 根目錄完整路徑</label>
                        <div className="set-path-picker-row">
                          <input
                            type="text"
                            className="ui-input mono"
                            value={draft.zdocRoot ?? meta?.resolvedZdocRoot ?? ''}
                            onChange={(e) =>
                              setDraft({
                                ...draft,
                                zdocRoot: e.target.value.trim() ? e.target.value : null,
                              })
                            }
                            placeholder="預設跟隨 <ANTIGRAVITY_HOME>/zdoc"
                            title={draft.zdocRoot ?? meta?.resolvedZdocRoot ?? ''}
                          />
                          <button
                            type="button"
                            className="btn-secondary"
                            onClick={() =>
                              setPickerTarget({
                                title: '選擇 zdoc 根目錄',
                                initialPath:
                                  draft.zdocRoot ||
                                  meta?.resolvedZdocRoot ||
                                  meta?.resolvedAntigravityHome ||
                                  null,
                                showHidden: true,
                                onApply: (picked) =>
                                  setDraft((curr) =>
                                    curr ? { ...curr, zdocRoot: picked } : curr
                                  ),
                              })
                            }
                          >
                            <IconFolderOpen size={14} />
                            瀏覽選擇
                          </button>
                          {draft.zdocRoot && (
                            <button
                              type="button"
                              className="btn-ghost btn-sm"
                              onClick={() => setDraft({ ...draft, zdocRoot: null })}
                            >
                              重設預設
                            </button>
                          )}
                        </div>
                      </div>
                    </div>

                    <div className="set-card">
                      <div className="set-card-title">Google 帳號連線狀態（Antigravity）</div>
                      <p className="set-help">
                        nina-sui 會自動檢查本機 Antigravity 的 Google 帳號連線狀態；尚未登入時將於畫面上方主動提醒。
                      </p>
                      <div
                        className="set-hint-box"
                        style={{ justifyContent: 'space-between', flexWrap: 'wrap' }}
                      >
                        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                          <span
                            className={`status-dot ${googleAccount?.connected ? 'done' : 'error'}`}
                          />
                          <strong>
                            {googleAccount?.connected
                              ? googleAccount.accountEmail
                                ? `已連線：${googleAccount.accountEmail}`
                                : '已偵測到 Google 帳號連線'
                              : googleAccount?.message || '尚未偵測到 Antigravity 登入 Google 帳號'}
                          </strong>
                        </span>
                        <button
                          type="button"
                          className="btn-secondary btn-sm"
                          onClick={onRecheckGoogleAccount}
                        >
                          <IconRefresh size={13} />
                          重新檢查連線
                        </button>
                      </div>
                    </div>

                    <div className="set-card">
                      <div className="set-card-title">自動主動推送（啟動自動掛鉤 · Lifecycle Hooks）</div>
                      <p className="set-help">
                        <strong>自動掛鉤機制：</strong>只要 nina-sui 與 Antigravity 皆已啟動，系統會自動安裝並更新全域 Hooks，零延遲將任務進度與產出推送至動態任務流程。
                      </p>

                      <div
                        className="set-hint-box"
                        style={{ justifyContent: 'space-between', flexWrap: 'wrap' }}
                      >
                        <div
                          style={{
                            display: 'flex',
                            flexDirection: 'column',
                            gap: 3,
                            minWidth: 0,
                            flex: 1,
                          }}
                        >
                          <span
                            style={{
                              display: 'inline-flex',
                              alignItems: 'center',
                              gap: 6,
                              fontWeight: 600,
                            }}
                          >
                            <span
                              className={`status-dot ${hooksStatus?.installed ? 'done' : 'idle'}`}
                            />
                            {hooksStatus?.installed
                              ? `已啟用主動推送（${hooksStatus.scope === 'project' ? '專案範圍' : '全域設定'}）`
                              : '尚未啟用（目前使用背景自動輪詢）'}
                          </span>
                          {hooksStatus?.configPath && (
                            <code className="full-path-text">{hooksStatus.configPath}</code>
                          )}
                        </div>

                        <div style={{ display: 'flex', gap: 6, flexShrink: 0 }}>
                          {hooksStatus?.installed ? (
                            <button
                              type="button"
                              className="btn-danger-outline"
                              onClick={() => handleToggleHooks(false)}
                              disabled={hooksBusy}
                            >
                              {hooksBusy ? '處理中...' : '停用移除'}
                            </button>
                          ) : (
                            <button
                              type="button"
                              className="btn-primary btn-sm"
                              onClick={() => handleToggleHooks(true)}
                              disabled={hooksBusy}
                            >
                              {hooksBusy ? '安裝中...' : '一鍵啟用 Hooks'}
                            </button>
                          )}
                          <button
                            type="button"
                            className="btn-ghost btn-sm"
                            onClick={() => {
                              navigator.clipboard?.writeText('nina-sui hooks install').catch(() => {});
                              setCopiedCmd(true);
                              window.setTimeout(() => setCopiedCmd(false), 1600);
                            }}
                            title="複製終端機安裝指令"
                          >
                            {copiedCmd ? <IconCheck size={12} /> : <IconCopy size={12} />}
                            {copiedCmd ? '已複製' : '複製指令'}
                          </button>
                        </div>
                      </div>
                    </div>

                    <div className="set-card">
                      <div className="set-card-title">遠端 Server 即時動態節點（HeartBeat）</div>
                      <p className="set-help">
                        在其他有安裝 Antigravity 的遠端 Server 貼上單行安裝指令（免裝 nina-sui / Docker），即可透過標準公司內網或 <code>ssh -R 4173:127.0.0.1:4173</code> 將各台遠端機器的即時任務狀態推送回本機動態面板（TTL 自動管理離線節點）。
                      </p>
                      <div className="set-field" style={{ marginBottom: 8 }}>
                        <label className="set-label">
                          Hub 接收位址（SSH 反向通道填 <code>http://127.0.0.1:4173</code>，內網直連填主機位址）
                        </label>
                        <div className="set-path-picker-row">
                          <input
                            type="url"
                            className="ui-input sm mono"
                            value={remoteHubUrl}
                            onChange={(e) => setRemoteHubUrl(e.target.value)}
                            placeholder="http://127.0.0.1:4173"
                          />
                          <button
                            type="button"
                            className="btn-primary btn-sm"
                            onClick={() => {
                              if (!remoteScript) return;
                              navigator.clipboard
                                ?.writeText(remoteScript.installCommand)
                                .catch(() => {});
                              setCopiedRemoteCmd(true);
                              window.setTimeout(() => setCopiedRemoteCmd(false), 1800);
                            }}
                            disabled={!remoteScript}
                          >
                            {copiedRemoteCmd ? <IconCheck size={12} /> : <IconCopy size={12} />}
                            {copiedRemoteCmd ? '已複製遠端安裝指令' : '複製遠端安裝指令'}
                          </button>
                        </div>
                      </div>
                      {remoteScript && (
                        <div className="set-hint-box" style={{ justifyContent: 'space-between' }}>
                          <span className="mono" style={{ fontSize: 11.5 }}>
                            安全權杖 X-Nina-Live-Token：{remoteScript.maskedToken}
                          </span>
                          <span style={{ fontSize: 11, color: 'var(--ink-3)' }}>
                            TTL：≤30s 線上 · 31~90s 延遲 · &gt;90s 離線
                          </span>
                        </div>
                      )}
                    </div>
                  </>
                )}

                {/* TAB: 遠端多來源知識目錄 */}
                {activeTab === 'remote' && <RemoteSourcesTab onChanged={onRefreshTree} />}

                {/* TAB 2: 固定類群與 zdoc */}
                {activeTab === 'groups' && (
                  <>
                    <div className="set-card">
                      <div className="set-card-title">Sidebar 固定類群架構</div>
                      <p className="set-help">
                        左側欄固定依序呈現 <code>conversations</code>（對話紀錄）、<code>brain</code>（產出文件），以及你在 <code>zdoc/</code> 建立的各個主題類群。
                      </p>

                      <div className="set-fixed-group-list">
                        <div className="set-fixed-group-row">
                          <span className="group-dot" style={{ backgroundColor: '#0891b2' }} />
                          <strong>conversations（對話紀錄）</strong>
                          <span className="set-badge-fixed">系統固定</span>
                        </div>
                        <div className="set-fixed-group-row">
                          <span className="group-dot" style={{ backgroundColor: '#7c3aed' }} />
                          <strong>brain（產出文件）</strong>
                          <span className="set-badge-fixed">系統固定</span>
                        </div>
                      </div>
                    </div>

                    <div className="set-card">
                      <div className="set-card-title">
                        已建立的 zdoc 類群 ({zdocGroups.length})
                      </div>
                      <p className="set-help">
                        每個 <code>zdoc/&lt;名稱&gt;</code> 對應實體資料夾 <code>{meta?.resolvedZdocRoot || '~/.gemini/antigravity/zdoc'}/&lt;名稱&gt;</code>，可直接在左側建立檔案或手動同步至 Google Drive。
                      </p>

                      {zdocGroups.length === 0 ? (
                        <div className="set-help" style={{ padding: '4px 0 8px' }}>
                          目前 <code>zdoc</code> 保持乾淨，尚未建立類群。請於下方新增你的第一個類群（例如 <code>A</code>、<code>B</code>）。
                        </div>
                      ) : (
                        <div className="set-fixed-group-list" style={{ marginBottom: 10 }}>
                          {zdocGroups.map((gid) => (
                            <div key={gid} className="set-fixed-group-row">
                              <span className="group-dot" style={{ backgroundColor: '#2563eb' }} />
                              <code>{gid}</code>
                            </div>
                          ))}
                        </div>
                      )}

                      <form onSubmit={handleCreateZdocGroup} className="set-inline-row">
                        <input
                          type="text"
                          className="ui-input sm"
                          placeholder="輸入新 zdoc 類群名稱（如 A、B、學習筆記、irm_project）"
                          value={newZdocGroupName}
                          onChange={(e) => setNewZdocGroupName(e.target.value)}
                        />
                        <button
                          type="submit"
                          className="btn-primary btn-sm"
                          disabled={creatingZdoc}
                        >
                          <IconPlus size={13} />
                          {creatingZdoc ? '建立中...' : '新增 zdoc 類群'}
                        </button>
                      </form>
                    </div>
                  </>
                )}

                {/* TAB 3: 顯示與額外資料夾 */}
                {activeTab === 'folders' && (
                  <>
                    <div className="set-card">
                      <div className="set-card-title">顯示選項</div>
                      <label className="set-switch">
                        <input
                          type="checkbox"
                          checked={draft.showAntigravityConversations}
                          onChange={(e) =>
                            setDraft({
                              ...draft,
                              showAntigravityConversations: e.target.checked,
                            })
                          }
                        />
                        <div>
                          <div className="set-switch-title">顯示 conversations（對話紀錄）</div>
                          <div className="set-switch-desc">
                            自動列出 ~/.gemini/antigravity 最近 25 筆對話紀錄並轉換為易讀書本格式
                          </div>
                        </div>
                      </label>

                      <label className="set-switch">
                        <input
                          type="checkbox"
                          checked={draft.showAntigravityBrain}
                          onChange={(e) =>
                            setDraft({ ...draft, showAntigravityBrain: e.target.checked })
                          }
                        />
                        <div>
                          <div className="set-switch-title">顯示 brain（產出文件）</div>
                          <div className="set-switch-desc">
                            自動列出最近 20 個含靜態產出的 Antigravity 對話目錄，支援閱讀、編輯與歸檔至 zdoc
                          </div>
                        </div>
                      </label>
                    </div>

                    <div className="set-card">
                      <div className="set-card-title">
                        額外掛載的自訂資料夾 ({draft.staticDirs.length})
                      </div>
                      <p className="set-help">
                        若除 <code>conversations</code>、<code>brain</code> 與 <code>zdoc</code> 外，還想掛載其他本機資料夾，可點擊「瀏覽選擇」加入。
                      </p>

                      {draft.staticDirs.map((dir, idx) => (
                        <div key={`${dir.id}-${idx}`} className="set-dir-card">
                          <div className="set-dir-card-top">
                            <input
                              type="checkbox"
                              checked={dir.enabled}
                              onChange={(e) =>
                                setDraft({
                                  ...draft,
                                  staticDirs: draft.staticDirs.map((d, i) =>
                                    i === idx ? { ...d, enabled: e.target.checked } : d
                                  ),
                                })
                              }
                            />
                            <input
                              type="text"
                              className="ui-input sm"
                              style={{ width: 160 }}
                              value={dir.label}
                              onChange={(e) =>
                                setDraft({
                                  ...draft,
                                  staticDirs: draft.staticDirs.map((d, i) =>
                                    i === idx ? { ...d, label: e.target.value } : d
                                  ),
                                })
                              }
                              placeholder="顯示名稱"
                            />
                            <div style={{ flex: 1 }} />
                            <button
                              type="button"
                              className="btn-icon sm"
                              onClick={() =>
                                setDraft({
                                  ...draft,
                                  staticDirs: draft.staticDirs.filter((_, i) => i !== idx),
                                })
                              }
                              title="移除此資料夾"
                            >
                              <IconTrash size={14} />
                            </button>
                          </div>

                          <div className="set-path-picker-row">
                            <input
                              type="text"
                              className="ui-input sm mono"
                              value={dir.path}
                              onChange={(e) =>
                                setDraft({
                                  ...draft,
                                  staticDirs: draft.staticDirs.map((d, i) =>
                                    i === idx ? { ...d, path: e.target.value } : d
                                  ),
                                })
                              }
                              title={dir.path}
                            />
                            <button
                              type="button"
                              className="btn-secondary btn-sm"
                              onClick={() =>
                                setPickerTarget({
                                  title: `更換「${dir.label || '自訂資料夾'}」路徑`,
                                  initialPath: dir.path || meta?.resolvedZdocRoot || null,
                                  onApply: (picked) =>
                                    setDraft((curr) =>
                                      curr
                                        ? {
                                            ...curr,
                                            staticDirs: curr.staticDirs.map((d, i) =>
                                              i === idx ? { ...d, path: picked } : d
                                            ),
                                          }
                                        : curr
                                    ),
                                })
                              }
                            >
                              <IconFolderOpen size={13} />
                              瀏覽選擇
                            </button>
                          </div>
                        </div>
                      ))}

                      <form className="set-add-dir-box" onSubmit={handleAddStaticDir}>
                        <div className="set-dir-card-top">
                          <input
                            type="text"
                            className="ui-input sm"
                            style={{ flex: 1 }}
                            placeholder="顯示名稱（選填，預設為資料夾名）"
                            value={newDirLabel}
                            onChange={(e) => setNewDirLabel(e.target.value)}
                          />
                        </div>

                        <div className="set-path-picker-row">
                          <input
                            type="text"
                            className="ui-input sm mono"
                            placeholder="點擊右側「瀏覽選擇」挑選完整資料夾路徑..."
                            value={newDirPath}
                            onChange={(e) => setNewDirPath(e.target.value)}
                            title={newDirPath}
                          />
                          <button
                            type="button"
                            className="btn-secondary btn-sm"
                            onClick={() =>
                              setPickerTarget({
                                title: '選擇要額外掛載的資料夾',
                                initialPath:
                                  newDirPath ||
                                  meta?.resolvedZdocRoot ||
                                  meta?.repoRootPath ||
                                  null,
                                onApply: (picked) => {
                                  setNewDirPath(picked);
                                  if (!newDirLabel.trim()) {
                                    const base = picked.replace(/\/+$/, '').split('/').pop() || '';
                                    if (base) setNewDirLabel(base);
                                  }
                                },
                              })
                            }
                          >
                            <IconFolderOpen size={13} />
                            瀏覽選擇
                          </button>
                          <button type="submit" className="btn-primary btn-sm">
                            <IconPlus size={13} />
                            加入清單
                          </button>
                        </div>
                      </form>
                    </div>
                  </>
                )}
              </>
            )}
          </div>

          <footer className="modal-foot">
            <div className="modal-foot-meta" title={meta?.settingsFilePath}>
              {meta?.settingsFilePath}
            </div>
            <div className="modal-foot-actions">
              <button type="button" className="btn-ghost" onClick={onClose}>
                關閉
              </button>
              <button
                type="button"
                className="btn-primary"
                onClick={handleSave}
                disabled={saving || loading || !draft}
              >
                <IconSave size={14} />
                {saving ? '儲存中...' : '儲存並套用'}
              </button>
            </div>
          </footer>
        </div>
      </div>

      {/* Windowed Directory Browser Modal */}
      <FolderPickerModal
        open={pickerTarget !== null}
        title={pickerTarget?.title || '選擇資料夾'}
        initialPath={pickerTarget?.initialPath}
        initialShowHidden={pickerTarget?.showHidden}
        onCancel={() => setPickerTarget(null)}
        onSelect={(pickedPath) => {
          pickerTarget?.onApply(pickedPath);
          setPickerTarget(null);
        }}
      />
    </>
  );
};
