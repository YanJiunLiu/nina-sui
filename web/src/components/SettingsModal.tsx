import React, { useEffect, useState } from 'react';
import type {
  GoogleAuthStatusPublic,
  HooksInstallStatus,
  RemoteAgentScriptResponse,
  SettingsResponse,
  StaticTreeNode,
  VaultStatusPublic,
  WorkspaceSettings,
} from '../types/companion';
import { FolderPickerModal } from './FolderPickerModal';
import { RemoteSourcesTab } from './RemoteSourcesTab';
import {
  IconCheck,
  IconCloud,
  IconCopy,
  IconFolderOpen,
  IconGlobe,
  IconPlus,
  IconSave,
  IconSparkle,
  IconTrash,
  IconX,
} from './Icons';

export type SettingsTab = 'google' | 'antigravity' | 'remote';

interface SettingsModalProps {
  open: boolean;
  initialTab?: SettingsTab;
  roots: StaticTreeNode[];
  zdocGroups: string[];
  hooksStatus: HooksInstallStatus | null;
  antigravityAvailable?: boolean;
  googleAuth?: GoogleAuthStatusPublic | null;
  onGoogleAuthChanged?: (status: GoogleAuthStatusPublic) => void;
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
  initialTab = 'google',
  hooksStatus,
  googleAuth,
  onGoogleAuthChanged,
  onHooksStatusChange,
  onClose,
  onSaved,
  onRefreshTree,
}) => {
  const [activeTab, setActiveTab] = useState<SettingsTab>(initialTab);
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [hooksBusy, setHooksBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [copiedCmd, setCopiedCmd] = useState(false);

  // Google OAuth 2.0 state
  const [localGoogleAuth, setLocalGoogleAuth] = useState<GoogleAuthStatusPublic | null>(
    googleAuth ?? null
  );
  const [googleClientId, setGoogleClientId] = useState(googleAuth?.clientId ?? '');
  const [googleClientSecret, setGoogleClientSecret] = useState('');
  const [googleProjectId, setGoogleProjectId] = useState(googleAuth?.projectId ?? '');
  const [googleRedirectUri, setGoogleRedirectUri] = useState(
    googleAuth?.redirectUri || `${window.location.origin}/api/google/oauth/callback`
  );
  const [selectedScopes, setSelectedScopes] = useState<string[]>(
    googleAuth?.requestedScopes ?? []
  );
  const [googleBusy, setGoogleBusy] = useState(false);

  // Antigravity & remote agent state
  const [meta, setMeta] = useState<SettingsResponse | null>(null);
  const [draft, setDraft] = useState<WorkspaceSettings | null>(null);
  const [pickerTarget, setPickerTarget] = useState<PickerTarget | null>(null);
  const [remoteHubUrl, setRemoteHubUrl] = useState('http://127.0.0.1:4173');
  const [remoteScript, setRemoteScript] = useState<RemoteAgentScriptResponse | null>(null);
  const [copiedRemoteCmd, setCopiedRemoteCmd] = useState(false);

  // Unified Encrypted Privacy Vault state (integrated inside Google tab, keeping 3 tabs total)
  const [vaultStatus, setVaultStatus] = useState<VaultStatusPublic | null>(null);
  const [vaultPassphrase, setVaultPassphrase] = useState('');
  const [vaultBusy, setVaultBusy] = useState(false);
  const [revealedIds, setRevealedIds] = useState<Record<string, boolean>>({});
  const [newSecLabel, setNewSecLabel] = useState('');
  const [newSecUser, setNewSecUser] = useState('');
  const [newSecVal, setNewSecVal] = useState('');
  const [newSecNote, setNewSecNote] = useState('');

  const loadVaultStatus = async () => {
    try {
      const res = await fetch('/api/vault/status');
      if (res.ok) {
        setVaultStatus(await res.json());
      }
    } catch {
      // ignore
    }
  };

  const loadGoogleAuth = async () => {
    try {
      const res = await fetch('/api/google/auth/status');
      if (!res.ok) return;
      const st: GoogleAuthStatusPublic = await res.json();
      setLocalGoogleAuth(st);
      setGoogleClientId(st.clientId || '');
      setGoogleProjectId(st.projectId || '');
      setGoogleRedirectUri(st.redirectUri || `${window.location.origin}/api/google/oauth/callback`);
      setSelectedScopes(st.requestedScopes || []);
      onGoogleAuthChanged?.(st);
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    if (!open) return;
    setActiveTab(initialTab);
    setError(null);
    setNotice(null);
    setLoading(true);
    void loadGoogleAuth();
    void loadVaultStatus();
    fetch('/api/settings')
      .then((r) => (r.ok ? r.json() : Promise.reject(new Error(`HTTP ${r.status}`))))
      .then((data: SettingsResponse) => {
        setMeta(data);
        setDraft(structuredClone(data.settings));
      })
      .catch((err) => {
        setError(err instanceof Error ? err.message : '無法載入設定');
      })
      .finally(() => setLoading(false));
  }, [open, initialTab]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (googleAuth) {
      setLocalGoogleAuth(googleAuth);
      setSelectedScopes(googleAuth.requestedScopes || []);
    }
  }, [googleAuth]);

  useEffect(() => {
    if (!open || activeTab !== 'antigravity') return;
    const qs = remoteHubUrl.trim() ? `?hubUrl=${encodeURIComponent(remoteHubUrl.trim())}` : '';
    fetch(`/api/live/remote-agent-script${qs}`)
      .then((r) => (r.ok ? r.json() : null))
      .then((d: RemoteAgentScriptResponse | null) => d && setRemoteScript(d))
      .catch(() => {});
  }, [open, activeTab, remoteHubUrl]);

  if (!open) return null;

  const toggleScopeSelection = (uri: string, required: boolean) => {
    if (required) return;
    setSelectedScopes((prev) => {
      const has = prev.includes(uri);
      let next = has ? prev.filter((s) => s !== uri) : [...prev, uri];
      if (!has && uri === 'https://www.googleapis.com/auth/drive') {
        next = next.filter((s) => s !== 'https://www.googleapis.com/auth/drive.file');
      } else if (!has && uri === 'https://www.googleapis.com/auth/drive.file') {
        next = next.filter((s) => s !== 'https://www.googleapis.com/auth/drive');
      }
      return next;
    });
  };

  const handleSaveGoogleConfig = async (e?: React.FormEvent) => {
    e?.preventDefault();
    setGoogleBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await fetch('/api/google/auth/config', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          clientId: googleClientId.trim(),
          clientSecret: googleClientSecret.trim() || null,
          clearClientSecret: false,
          projectId: googleProjectId.trim() || null,
          clearProjectId: !googleProjectId.trim(),
          redirectUri:
            googleRedirectUri.trim() || `${window.location.origin}/api/google/oauth/callback`,
          requestedScopes: selectedScopes,
        }),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const updated: GoogleAuthStatusPublic = await res.json();
      setLocalGoogleAuth(updated);
      setGoogleClientSecret('');
      onGoogleAuthChanged?.(updated);
      setNotice('已儲存 Google 設定');
    } catch (err) {
      setError(err instanceof Error ? err.message : '儲存失敗');
    } finally {
      setGoogleBusy(false);
    }
  };

  const handleStartGoogleOAuth = async () => {
    setGoogleBusy(true);
    setError(null);
    setNotice(null);
    try {
      if (googleClientId.trim()) {
        const cfgRes = await fetch('/api/google/auth/config', {
          method: 'PUT',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            clientId: googleClientId.trim(),
            clientSecret: googleClientSecret.trim() || null,
            clearClientSecret: false,
            projectId: googleProjectId.trim() || null,
            clearProjectId: !googleProjectId.trim(),
            redirectUri:
              googleRedirectUri.trim() || `${window.location.origin}/api/google/oauth/callback`,
            requestedScopes: selectedScopes,
          }),
        });
        if (!cfgRes.ok) throw new Error(await readError(cfgRes, `HTTP ${cfgRes.status}`));
        setGoogleClientSecret('');
      }

      const startRes = await fetch('/api/google/oauth/start', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          scopes: selectedScopes,
          redirectUri:
            googleRedirectUri.trim() || `${window.location.origin}/api/google/oauth/callback`,
        }),
      });
      if (!startRes.ok) throw new Error(await readError(startRes, `HTTP ${startRes.status}`));
      const { authUrl } = (await startRes.json()) as { authUrl: string };
      window.open(authUrl, 'nina_google_oauth', 'width=540,height=680');
      setNotice('已開啟 Google 登入分頁');
    } catch (err) {
      setError(err instanceof Error ? err.message : '啟動 Google 登入失敗');
    } finally {
      setGoogleBusy(false);
    }
  };

  const handleLogoutGoogle = async () => {
    setGoogleBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await fetch('/api/google/auth/logout', { method: 'POST' });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const updated: GoogleAuthStatusPublic = await res.json();
      setLocalGoogleAuth(updated);
      onGoogleAuthChanged?.(updated);
      setNotice('已登出 Google 帳號');
    } catch (err) {
      setError(err instanceof Error ? err.message : '登出失敗');
    } finally {
      setGoogleBusy(false);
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
        body: JSON.stringify({ scope: 'user' }),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const updated: HooksInstallStatus = await res.json();
      onHooksStatusChange(updated);
      setNotice(install ? '已啟用 Hooks' : '已移除 Hooks');
    } catch (err) {
      setError(err instanceof Error ? err.message : '操作失敗');
    } finally {
      setHooksBusy(false);
    }
  };

  const handleVaultInitOrUnlock = async (e: React.FormEvent) => {
    e.preventDefault();
    const pass = vaultPassphrase.trim();
    if (pass.length < 4) {
      setError('主密碼至少需 4 個字元');
      return;
    }
    setVaultBusy(true);
    setError(null);
    setNotice(null);
    try {
      const isInit = !vaultStatus?.initialized;
      const res = await fetch(isInit ? '/api/vault/init' : '/api/vault/unlock', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(isInit ? { passphrase: pass, importExisting: true } : { passphrase: pass }),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const updated: VaultStatusPublic = await res.json();
      setVaultStatus(updated);
      setVaultPassphrase('');
      setNotice(
        isInit
          ? '已建立 AES-256-GCM 加密保險箱並匯入本機憑證（隨 Drive 同步上雲）'
          : '已解鎖加密保險箱並套用本機服務憑證'
      );
      void loadGoogleAuth();
    } catch (err) {
      setError(err instanceof Error ? err.message : '操作失敗');
    } finally {
      setVaultBusy(false);
    }
  };

  const handleVaultLock = async () => {
    setVaultBusy(true);
    try {
      const res = await fetch('/api/vault/lock', { method: 'POST' });
      if (res.ok) {
        setVaultStatus(await res.json());
        setRevealedIds({});
        setNotice('已上鎖加密保險箱');
      }
    } finally {
      setVaultBusy(false);
    }
  };

  const handleVaultImportLocal = async () => {
    setVaultBusy(true);
    setError(null);
    try {
      const res = await fetch('/api/vault/import-local', { method: 'POST' });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      setVaultStatus(await res.json());
      setNotice('已同步本機最新憑證至加密保險箱');
    } catch (err) {
      setError(err instanceof Error ? err.message : '匯入失敗');
    } finally {
      setVaultBusy(false);
    }
  };

  const handleVaultAddSecret = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newSecLabel.trim()) return;
    setVaultBusy(true);
    setError(null);
    try {
      const res = await fetch('/api/vault/secrets', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          label: newSecLabel.trim(),
          username: newSecUser.trim(),
          secret: newSecVal,
          note: newSecNote.trim(),
        }),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      setVaultStatus(await res.json());
      setNewSecLabel('');
      setNewSecUser('');
      setNewSecVal('');
      setNewSecNote('');
      setNotice('已加密儲存自訂金鑰');
    } catch (err) {
      setError(err instanceof Error ? err.message : '儲存失敗');
    } finally {
      setVaultBusy(false);
    }
  };

  const handleVaultDeleteSecret = async (id: string) => {
    setVaultBusy(true);
    try {
      const res = await fetch(`/api/vault/secrets/${encodeURIComponent(id)}`, {
        method: 'DELETE',
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      setVaultStatus(await res.json());
      setNotice('已刪除自訂金鑰');
    } catch (err) {
      setError(err instanceof Error ? err.message : '刪除失敗');
    } finally {
      setVaultBusy(false);
    }
  };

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
      const updated: SettingsResponse = await res.json();
      setMeta(updated);
      setDraft(structuredClone(updated.settings));
      onSaved(updated);
      setNotice('已儲存設定');
    } catch (err) {
      setError(err instanceof Error ? err.message : '儲存失敗');
    } finally {
      setSaving(false);
    }
  };

  const oauthReady = Boolean(localGoogleAuth?.configured || googleClientId.trim());

  return (
    <>
      <div className="modal-backdrop" onClick={onClose} role="dialog" aria-modal="true">
        <div className="modal-card settings-modal" onClick={(e) => e.stopPropagation()}>
          <header className="modal-head">
            <h2 className="modal-title">設定</h2>
            <button type="button" className="btn-icon" onClick={onClose} aria-label="關閉">
              <IconX size={16} />
            </button>
          </header>

          <nav className="modal-tabs" aria-label="設定分頁">
            <button
              type="button"
              className={`modal-tab ${activeTab === 'google' ? 'active' : ''}`}
              onClick={() => setActiveTab('google')}
            >
              <IconCloud size={14} />
              Google 帳號與權限
            </button>
            <button
              type="button"
              className={`modal-tab ${activeTab === 'antigravity' ? 'active' : ''}`}
              onClick={() => setActiveTab('antigravity')}
            >
              <IconSparkle size={14} />
              Antigravity
            </button>
            <button
              type="button"
              className={`modal-tab ${activeTab === 'remote' ? 'active' : ''}`}
              onClick={() => setActiveTab('remote')}
            >
              <IconGlobe size={14} />
              遠端知識目錄
            </button>
          </nav>

          <div className="modal-body">
            {loading || !draft ? (
              <div style={{ padding: 28, textAlign: 'center', color: 'var(--ink-3)' }}>
                載入中...
              </div>
            ) : (
              <>
                {error && <div className="set-alert err">{error}</div>}
                {notice && <div className="set-alert ok">{notice}</div>}

                {/* 1. Google 帳號與權限 */}
                {activeTab === 'google' && (
                  <>
                    <div className="set-card">
                      <div className="gauth-status-row">
                        <div className="gauth-user-info">
                          {localGoogleAuth?.picture ? (
                            <img
                              src={localGoogleAuth.picture}
                              alt={localGoogleAuth.name || 'Google'}
                              className="gauth-avatar"
                            />
                          ) : (
                            <span className="gauth-avatar-fallback">G</span>
                          )}
                          <div>
                            <strong>
                              {localGoogleAuth?.signedIn
                                ? localGoogleAuth.name || localGoogleAuth.email
                                : '尚未登入 Google'}
                            </strong>
                            <div className="mono" style={{ fontSize: 12, color: 'var(--ink-3)' }}>
                              {localGoogleAuth?.signedIn
                                ? `${localGoogleAuth.email} · ${localGoogleAuth.grantedScopes.length} 項權限`
                                : oauthReady
                                  ? '點右側按鈕直接開啟 Google 登入'
                                  : '請於下方展開設定 Client ID'}
                            </div>
                          </div>
                        </div>

                        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                          <button
                            type="button"
                            className="btn-primary btn-sm"
                            onClick={handleStartGoogleOAuth}
                            disabled={googleBusy || !oauthReady}
                          >
                            {localGoogleAuth?.signedIn ? '更新權限' : '登入 Google'}
                          </button>
                          {localGoogleAuth?.signedIn && (
                            <button
                              type="button"
                              className="btn-ghost btn-sm"
                              onClick={handleLogoutGoogle}
                              disabled={googleBusy}
                            >
                              登出
                            </button>
                          )}
                        </div>
                      </div>
                    </div>

                    <div className="set-card">
                      <div className="set-card-title">Google 官方權限（Scopes）</div>
                      <div className="gauth-scope-list">
                        {(localGoogleAuth?.scopeCatalog ?? []).map((sc) => {
                          const checked = sc.required || selectedScopes.includes(sc.uri);
                          return (
                            <label
                              key={sc.uri}
                              className={`gauth-scope-row ${sc.granted ? 'is-granted' : ''}`}
                            >
                              <input
                                type="checkbox"
                                checked={checked}
                                disabled={sc.required}
                                onChange={() => toggleScopeSelection(sc.uri, sc.required)}
                              />
                              <div className="gauth-scope-body">
                                <div className="gauth-scope-top">
                                  <strong>{sc.label}</strong>
                                  <span
                                    className={`gauth-scope-pill ${
                                      sc.granted ? 'is-ok' : sc.required ? 'is-req' : 'is-off'
                                    }`}
                                  >
                                    {sc.granted ? '已授權' : sc.required ? '必選' : '未授權'}
                                  </span>
                                </div>
                                <code className="gauth-scope-uri">{sc.uri}</code>
                              </div>
                            </label>
                          );
                        })}
                      </div>
                    </div>

                    {/* Unified Encrypted Privacy Vault (integrated in Google tab — keeps 3 tabs) */}
                    <div className="set-card">
                      <div
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'space-between',
                          gap: 8,
                          marginBottom: 8,
                        }}
                      >
                        <div className="set-card-title" style={{ marginBottom: 0 }}>
                          加密隱私保險箱（AES-256-GCM · 同步至 Drive）
                        </div>
                        <span
                          className={`gauth-scope-pill ${
                            vaultStatus?.unlocked ? 'is-ok' : vaultStatus?.initialized ? 'is-req' : 'is-off'
                          }`}
                        >
                          {vaultStatus?.unlocked
                            ? '🔓 已解鎖'
                            : vaultStatus?.initialized
                              ? '🔒 已加密上鎖'
                              : '尚未建立'}
                        </span>
                      </div>

                      {!vaultStatus?.unlocked ? (
                        <form onSubmit={handleVaultInitOrUnlock} className="set-path-picker-row">
                          <input
                            type="password"
                            className="ui-input sm"
                            value={vaultPassphrase}
                            onChange={(e) => setVaultPassphrase(e.target.value)}
                            placeholder={
                              vaultStatus?.initialized
                                ? '輸入主密碼解鎖（密碼僅存記憶體）'
                                : '設定主密碼建立保險箱（自動匯入本機金鑰）'
                            }
                          />
                          <button type="submit" className="btn-primary btn-sm" disabled={vaultBusy}>
                            {vaultBusy
                              ? '處理中...'
                              : vaultStatus?.initialized
                                ? '解鎖'
                                : '建立並加密'}
                          </button>
                        </form>
                      ) : (
                        <>
                          <div
                            style={{
                              display: 'flex',
                              flexWrap: 'wrap',
                              alignItems: 'center',
                              justifyContent: 'space-between',
                              gap: 8,
                              marginBottom: 10,
                            }}
                          >
                            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                              {vaultStatus.serviceSummary?.hasGoogleOauth && (
                                <span className="gauth-scope-pill is-ok">Google OAuth ✓</span>
                              )}
                              {vaultStatus.serviceSummary?.hasJira && (
                                <span className="gauth-scope-pill is-ok">Jira PAT ✓</span>
                              )}
                              {vaultStatus.serviceSummary?.hasGitlab && (
                                <span className="gauth-scope-pill is-ok">GitLab PAT ✓</span>
                              )}
                              {(vaultStatus.serviceSummary?.remoteHostCount ?? 0) > 0 && (
                                <span className="gauth-scope-pill is-ok">
                                  SSH ×{vaultStatus.serviceSummary?.remoteHostCount}
                                </span>
                              )}
                            </div>
                            <div style={{ display: 'flex', gap: 6 }}>
                              <button
                                type="button"
                                className="btn-secondary btn-sm"
                                onClick={handleVaultImportLocal}
                                disabled={vaultBusy}
                              >
                                同步本機憑證
                              </button>
                              <button
                                type="button"
                                className="btn-ghost btn-sm"
                                onClick={handleVaultLock}
                                disabled={vaultBusy}
                              >
                                上鎖
                              </button>
                            </div>
                          </div>

                          {vaultStatus.customSecrets.length > 0 && (
                            <div
                              style={{
                                display: 'flex',
                                flexDirection: 'column',
                                gap: 6,
                                marginBottom: 10,
                              }}
                            >
                              {vaultStatus.customSecrets.map((sec) => {
                                const shown = !!revealedIds[sec.id];
                                return (
                                  <div
                                    key={sec.id}
                                    className="set-hint-box"
                                    style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 6 }}
                                  >
                                    <div style={{ minWidth: 0, flex: 1 }}>
                                      <strong>{sec.label}</strong>
                                      {sec.username && (
                                        <span className="mono" style={{ marginLeft: 8, fontSize: 12 }}>
                                          {sec.username}
                                        </span>
                                      )}
                                      <div className="mono" style={{ fontSize: 12, color: 'var(--ink-3)' }}>
                                        {shown ? sec.secret : '••••••••••••'}
                                        {sec.note ? ` · ${sec.note}` : ''}
                                      </div>
                                    </div>
                                    <div style={{ display: 'flex', gap: 4 }}>
                                      <button
                                        type="button"
                                        className="btn-ghost btn-sm"
                                        onClick={() =>
                                          setRevealedIds((p) => ({ ...p, [sec.id]: !p[sec.id] }))
                                        }
                                      >
                                        {shown ? '隱藏' : '檢視'}
                                      </button>
                                      <button
                                        type="button"
                                        className="btn-ghost btn-sm"
                                        onClick={() => {
                                          void navigator.clipboard.writeText(sec.secret);
                                          setNotice(`已複製「${sec.label}」`);
                                        }}
                                      >
                                        <IconCopy size={12} />
                                      </button>
                                      <button
                                        type="button"
                                        className="btn-ghost btn-sm"
                                        onClick={() => void handleVaultDeleteSecret(sec.id)}
                                        disabled={vaultBusy}
                                      >
                                        <IconTrash size={12} />
                                      </button>
                                    </div>
                                  </div>
                                );
                              })}
                            </div>
                          )}

                          <form
                            onSubmit={handleVaultAddSecret}
                            style={{
                              display: 'grid',
                              gridTemplateColumns: '1fr 1fr 1fr auto',
                              gap: 6,
                            }}
                          >
                            <input
                              type="text"
                              className="ui-input sm"
                              placeholder="項目名稱 *"
                              value={newSecLabel}
                              onChange={(e) => setNewSecLabel(e.target.value)}
                              required
                            />
                            <input
                              type="text"
                              className="ui-input sm"
                              placeholder="帳號（選填）"
                              value={newSecUser}
                              onChange={(e) => setNewSecUser(e.target.value)}
                            />
                            <input
                              type="password"
                              className="ui-input sm"
                              placeholder="密碼 / Token"
                              value={newSecVal}
                              onChange={(e) => setNewSecVal(e.target.value)}
                            />
                            <button type="submit" className="btn-primary btn-sm" disabled={vaultBusy}>
                              <IconPlus size={12} />
                              新增
                            </button>
                          </form>
                        </>
                      )}
                    </div>

                    <details className="set-card" open={!oauthReady}>
                      <summary
                        className="set-card-title"
                        style={{ cursor: 'pointer', marginBottom: 0, userSelect: 'none' }}
                      >
                        進階：Google OAuth Client 設定
                        {localGoogleAuth?.configuredByEnv && (
                          <span className="gauth-scope-pill is-ok" style={{ marginLeft: 8 }}>
                            .env 已載入
                          </span>
                        )}
                      </summary>

                      <form onSubmit={handleSaveGoogleConfig} style={{ marginTop: 12 }}>
                        <div className="set-field">
                          <label className="set-label">Client ID</label>
                          <input
                            type="text"
                            className="ui-input mono"
                            value={googleClientId}
                            onChange={(e) => setGoogleClientId(e.target.value)}
                            placeholder="xxxxxx.apps.googleusercontent.com"
                          />
                        </div>

                        <div className="set-field">
                          <label className="set-label">
                            Client Secret（{localGoogleAuth?.hasClientSecret ? localGoogleAuth.maskedClientSecret : '未設定'}）
                          </label>
                          <input
                            type="password"
                            className="ui-input mono"
                            value={googleClientSecret}
                            onChange={(e) => setGoogleClientSecret(e.target.value)}
                            placeholder={localGoogleAuth?.hasClientSecret ? '留空維持原值' : 'GOCSPX-...'}
                          />
                        </div>

                        <div className="set-field">
                          <label className="set-label">GCP Project ID（選填）</label>
                          <input
                            type="text"
                            className="ui-input mono"
                            value={googleProjectId}
                            onChange={(e) => setGoogleProjectId(e.target.value)}
                            placeholder="選填"
                          />
                        </div>

                        <div className="set-field">
                          <label className="set-label">Redirect URI</label>
                          <div className="set-path-picker-row">
                            <input
                              type="text"
                              className="ui-input mono"
                              value={googleRedirectUri}
                              onChange={(e) => setGoogleRedirectUri(e.target.value)}
                            />
                            <button
                              type="button"
                              className="btn-secondary btn-sm"
                              onClick={() => {
                                void navigator.clipboard.writeText(googleRedirectUri);
                                setNotice('已複製 Redirect URI');
                              }}
                            >
                              <IconCopy size={12} />
                              複製
                            </button>
                          </div>
                        </div>

                        <div style={{ display: 'flex', gap: 8, marginTop: 10 }}>
                          <button type="submit" className="btn-secondary btn-sm" disabled={googleBusy}>
                            <IconSave size={12} />
                            儲存
                          </button>
                        </div>
                      </form>
                    </details>
                  </>
                )}

                {/* 2. Antigravity */}
                {activeTab === 'antigravity' && (
                  <>
                    <div className="set-card">
                      <div className="set-card-title">ANTIGRAVITY_HOME</div>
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
                          placeholder="自動偵測 ~/.gemini/antigravity"
                        />
                        <button
                          type="button"
                          className="btn-secondary"
                          onClick={() =>
                            setPickerTarget({
                              title: '選擇 Antigravity 目錄',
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
                          瀏覽
                        </button>
                      </div>
                      {meta && (
                        <div className="set-hint-box" style={{ marginTop: 8 }}>
                          <span
                            className={`status-dot ${meta.antigravityConnected ? 'done' : 'idle'}`}
                          />
                          <span className="full-path-text">
                            {meta.antigravityConnected
                              ? `已偵測：${meta.resolvedAntigravityHome}`
                              : '未偵測到本機 Antigravity（頂欄監控自動隱藏）'}
                          </span>
                        </div>
                      )}
                    </div>

                    <div className="set-card">
                      <div className="set-card-title">Lifecycle Hooks</div>
                      <div
                        className="set-hint-box"
                        style={{ justifyContent: 'space-between', flexWrap: 'wrap' }}
                      >
                        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, fontWeight: 600 }}>
                          <span
                            className={`status-dot ${hooksStatus?.installed ? 'done' : 'idle'}`}
                          />
                          {hooksStatus?.installed ? '已啟用' : '未啟用'}
                        </span>
                        <div style={{ display: 'flex', gap: 6 }}>
                          {hooksStatus?.installed ? (
                            <button
                              type="button"
                              className="btn-danger-outline"
                              onClick={() => handleToggleHooks(false)}
                              disabled={hooksBusy}
                            >
                              移除
                            </button>
                          ) : (
                            <button
                              type="button"
                              className="btn-primary btn-sm"
                              onClick={() => handleToggleHooks(true)}
                              disabled={hooksBusy}
                            >
                              啟用 Hooks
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
                          >
                            {copiedCmd ? <IconCheck size={12} /> : <IconCopy size={12} />}
                            {copiedCmd ? '已複製' : '指令'}
                          </button>
                        </div>
                      </div>
                    </div>

                    <div className="set-card">
                      <div className="set-card-title">遠端 HeartBeat 節點</div>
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
                          {copiedRemoteCmd ? '已複製' : '複製安裝指令'}
                        </button>
                      </div>
                    </div>
                  </>
                )}

                {/* 3. 遠端知識目錄 */}
                {activeTab === 'remote' && <RemoteSourcesTab onChanged={onRefreshTree} />}
              </>
            )}
          </div>

          <footer className="modal-foot">
            <div />
            <div className="modal-foot-actions">
              <button type="button" className="btn-ghost" onClick={onClose}>
                關閉
              </button>
              {activeTab === 'antigravity' && (
                <button
                  type="button"
                  className="btn-primary"
                  onClick={handleSave}
                  disabled={saving || loading || !draft}
                >
                  <IconSave size={14} />
                  {saving ? '儲存中...' : '儲存'}
                </button>
              )}
            </div>
          </footer>
        </div>
      </div>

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
