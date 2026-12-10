import React, { useEffect, useRef, useState } from 'react';
import type {
  GoogleAuthStatusPublic,
  HooksInstallStatus,
  RemoteAgentScriptResponse,
  SettingsResponse,
  StaticTreeNode,
  VaultStatusPublic,
  WorkspaceSettings,
} from '../types/companion';
import { FolderPickerModal } from '../core/FolderPickerModal';
import { GoogleOAuthSetupWizard } from './GoogleOAuthSetupWizard';
import { RemoteSourcesTab } from '../core/RemoteSourcesTab';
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
  const [probingApis, setProbingApis] = useState(false);
  const [geminiApiKeyInput, setGeminiApiKeyInput] = useState('');
  const [geminiKeyBusy, setGeminiKeyBusy] = useState(false);
  const [hiddenCards, setHiddenCards] = useState<Record<string, boolean>>({});
  const [wizardOpen, setWizardOpen] = useState(!googleAuth?.configured);
  const [wizardStep, setWizardStep] = useState<number>(1);
  const wizardSectionRef = useRef<HTMLDivElement | null>(null);

  const toggleCardHidden = (key: string) => {
    setHiddenCards((prev) => ({ ...prev, [key]: !prev[key] }));
  };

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
      if (!st.configured && !st.clientId) {
        setWizardOpen(true);
      }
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

  const handleCheckGoogleApis = async () => {
    setProbingApis(true);
    setError(null);
    try {
      const res = await fetch('/api/google/auth/check-apis', { method: 'POST' });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const updated: GoogleAuthStatusPublic = await res.json();
      setLocalGoogleAuth(updated);
      onGoogleAuthChanged?.(updated);
      setNotice('已完成 Google API 啟用狀態檢查');
    } catch (err) {
      setError(err instanceof Error ? err.message : '檢查 API 失敗');
    } finally {
      setProbingApis(false);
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
      setSelectedScopes([]);
      onGoogleAuthChanged?.(updated);
      setNotice('已登出 Google 帳號');
    } catch (err) {
      setError(err instanceof Error ? err.message : '登出失敗');
    } finally {
      setGoogleBusy(false);
    }
  };

  const handleSaveGeminiKey = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = geminiApiKeyInput.trim();
    if (!trimmed) return;
    setGeminiKeyBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await fetch('/api/google/gemini-key', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ apiKey: trimmed }),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const updated: GoogleAuthStatusPublic = await res.json();
      setLocalGoogleAuth(updated);
      setGeminiApiKeyInput('');
      onGoogleAuthChanged?.(updated);
      setNotice('已儲存 Gemini API Key（免費方案 $0 起；進階模型受限時將自動降級免費 Flash 模型）');
    } catch (err) {
      setError(err instanceof Error ? err.message : '儲存 Gemini API Key 失敗');
    } finally {
      setGeminiKeyBusy(false);
    }
  };

  const handleClearGeminiKey = async () => {
    setGeminiKeyBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await fetch('/api/google/gemini-key', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ clearApiKey: true }),
      });
      if (!res.ok) throw new Error(await readError(res, `HTTP ${res.status}`));
      const updated: GoogleAuthStatusPublic = await res.json();
      setLocalGoogleAuth(updated);
      setGeminiApiKeyInput('');
      onGoogleAuthChanged?.(updated);
      setNotice('已清除 Gemini API Key');
    } catch (err) {
      setError(err instanceof Error ? err.message : '清除 Gemini API Key 失敗');
    } finally {
      setGeminiKeyBusy(false);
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
      setNotice(isInit ? '已建立加密設定' : '已解鎖加密設定');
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

  const openOAuthWizardAt = (stepNum: number) => {
    setWizardStep(stepNum);
    setWizardOpen(true);
    window.setTimeout(() => {
      wizardSectionRef.current?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }, 60);
  };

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
                      <button
                        type="button"
                        onClick={() => toggleCardHidden('google_account')}
                        aria-expanded={!hiddenCards.google_account}
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'space-between',
                          gap: 8,
                          width: '100%',
                          border: 'none',
                          background: 'transparent',
                          padding: 0,
                          cursor: 'pointer',
                          textAlign: 'left',
                        }}
                      >
                        <span className="set-card-title" style={{ marginBottom: 0, display: 'inline-flex', alignItems: 'center', gap: 7 }}>
                          <span style={{ fontSize: 11, color: 'var(--ink-3)', width: 12 }}>
                            {hiddenCards.google_account ? '▸' : '▾'}
                          </span>
                          Google 帳號
                        </span>
                        <span className={`gauth-scope-pill ${localGoogleAuth?.signedIn ? 'is-ok' : 'is-off'}`}>
                          {localGoogleAuth?.signedIn ? localGoogleAuth.email || '已登入' : '未登入'}
                        </span>
                      </button>

                      {!hiddenCards.google_account && (
                      <div className="gauth-status-row" style={{ marginTop: 8 }}>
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
                          <button
                            type="button"
                            className="btn-secondary btn-sm"
                            onClick={() => openOAuthWizardAt(oauthReady ? 2 : 1)}
                            title="開啟 5 步驟 Google OAuth 與 API 啟用引導精靈"
                          >
                            <IconSparkle size={12} />
                            {oauthReady ? 'API / 設定精靈' : '開啟設定精靈'}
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
                      )}
                    </div>

                    {/* Gemini API Key（Google AI Studio） */}
                    <div className="set-card">
                      <button
                        type="button"
                        onClick={() => toggleCardHidden('gemini_api_key')}
                        aria-expanded={!hiddenCards.gemini_api_key}
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'space-between',
                          gap: 8,
                          width: '100%',
                          border: 'none',
                          background: 'transparent',
                          padding: 0,
                          cursor: 'pointer',
                          textAlign: 'left',
                        }}
                      >
                        <span
                          className="set-card-title"
                          style={{ marginBottom: 0, display: 'inline-flex', alignItems: 'center', gap: 7 }}
                        >
                          <span style={{ fontSize: 11, color: 'var(--ink-3)', width: 12 }}>
                            {hiddenCards.gemini_api_key ? '▸' : '▾'}
                          </span>
                          Gemini API Key（詢問 Gemini 專用）
                        </span>
                        <span
                          className={`gauth-scope-pill ${
                            localGoogleAuth?.hasGeminiApiKey ? 'is-ok' : 'is-req'
                          }`}
                        >
                          {localGoogleAuth?.hasGeminiApiKey
                            ? `已設定 ${localGoogleAuth.maskedGeminiApiKey || ''}`
                            : '未設定'}
                        </span>
                      </button>

                      {!hiddenCards.gemini_api_key && (
                        <div style={{ marginTop: 10, display: 'flex', flexDirection: 'column', gap: 8 }}>
                          <div style={{ fontSize: 12.5, color: 'var(--ink-2)', lineHeight: 1.55 }}>
                            用於所有分頁的「詢問 Gemini」（Jira、皮克敏、自訂分頁、程式碼流程分析）。支援於對話當下自由切換模型，若進階模型受限將自動降級免費 Flash 模型。
                          </div>
                          <form onSubmit={handleSaveGeminiKey} className="set-path-picker-row">
                            <input
                              type="password"
                              className="ui-input sm mono"
                              value={geminiApiKeyInput}
                              onChange={(e) => setGeminiApiKeyInput(e.target.value)}
                              placeholder={
                                localGoogleAuth?.hasGeminiApiKey
                                  ? `目前：${localGoogleAuth.maskedGeminiApiKey || 'AIza...'}（輸入新金鑰以更新）`
                                  : '貼上 Google AI Studio API Key（AIza...）'
                              }
                            />
                            <button
                              type="submit"
                              className="btn-primary btn-sm"
                              disabled={geminiKeyBusy || !geminiApiKeyInput.trim()}
                            >
                              {geminiKeyBusy ? '儲存中...' : '儲存 Key'}
                            </button>
                            {localGoogleAuth?.hasGeminiApiKey && (
                              <button
                                type="button"
                                className="btn-ghost btn-sm"
                                onClick={() => void handleClearGeminiKey()}
                                disabled={geminiKeyBusy}
                              >
                                清除
                              </button>
                            )}
                          </form>
                          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', flexWrap: 'wrap', gap: 8 }}>
                            <a
                              href="https://aistudio.google.com/apikey"
                              target="_blank"
                              rel="noreferrer"
                              className="btn-secondary btn-sm"
                              style={{ textDecoration: 'none' }}
                            >
                              前往 Google AI Studio 免費取得 API Key ↗
                            </a>
                            <span style={{ fontSize: 11.5, color: 'var(--ink-3)' }}>
                              與 Antigravity 配額完全獨立；若已解鎖「加密設定」將自動同步加密保存
                            </span>
                          </div>
                        </div>
                      )}
                    </div>

                    <div className="set-card">
                      <div
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'space-between',
                          gap: 8,
                        }}
                      >
                        <button
                          type="button"
                          onClick={() => toggleCardHidden('google_scopes')}
                          aria-expanded={!hiddenCards.google_scopes}
                          style={{
                            display: 'inline-flex',
                            alignItems: 'center',
                            gap: 7,
                            border: 'none',
                            background: 'transparent',
                            padding: 0,
                            cursor: 'pointer',
                            textAlign: 'left',
                          }}
                        >
                          <span style={{ fontSize: 11, color: 'var(--ink-3)', width: 12 }}>
                            {hiddenCards.google_scopes ? '▸' : '▾'}
                          </span>
                          <span className="set-card-title" style={{ marginBottom: 0 }}>
                            Google 官方權限（Scopes）
                          </span>
                        </button>
                        {localGoogleAuth?.signedIn && (
                          <button
                            type="button"
                            className="btn-ghost btn-sm"
                            onClick={() => void handleCheckGoogleApis()}
                            disabled={probingApis}
                          >
                            {probingApis ? '檢查中...' : '檢查 API 狀態'}
                          </button>
                        )}
                      </div>

                      {!hiddenCards.google_scopes && (
                        !localGoogleAuth?.signedIn ? (
                          <div style={{ fontSize: 12.5, color: 'var(--ink-3)', padding: '6px 2px' }}>
                            尚未登入 Google
                          </div>
                        ) : (
                          <div className="gauth-scope-list">
                            {(localGoogleAuth?.scopeCatalog ?? []).map((sc) => {
                              const checked = sc.required || selectedScopes.includes(sc.uri);
                              const apiKey =
                                sc.feature === 'drive' ||
                                sc.feature === 'calendar' ||
                                sc.feature === 'slides' ||
                                sc.feature === 'gemini'
                                  ? sc.feature
                                  : null;
                              const apiProbe = apiKey ? localGoogleAuth?.apiHealth?.[apiKey] : null;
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
                                      <div style={{ display: 'inline-flex', gap: 5, alignItems: 'center', flexWrap: 'wrap' }}>
                                        <span
                                          className={`gauth-scope-pill ${
                                            sc.granted ? 'is-ok' : sc.required ? 'is-req' : 'is-off'
                                          }`}
                                        >
                                          {sc.granted ? '已授權' : sc.required ? '必選' : '未授權'}
                                        </span>
                                        {sc.granted && apiProbe && apiProbe.status === 'enabled' && (
                                          <span className="gauth-scope-pill is-ok">API 已開啟</span>
                                        )}
                                        {sc.granted && apiProbe && apiProbe.status === 'disabled' && (
                                          <a
                                            href={apiProbe.activationUrl || '#'}
                                            target="_blank"
                                            rel="noreferrer"
                                            className="gauth-scope-pill is-req"
                                            style={{ textDecoration: 'none' }}
                                            onClick={(e) => e.stopPropagation()}
                                            title={apiProbe.message || '前往 Google Cloud 啟用此 API'}
                                          >
                                            ⚠ 開啟 API ↗
                                          </a>
                                        )}
                                      </div>
                                    </div>
                                    <code className="gauth-scope-uri">{sc.uri}</code>
                                  </div>
                                </label>
                              );
                            })}
                          </div>
                        )
                      )}
                    </div>

                    {/* 加密設定（已移除 google_oauth，絕不覆蓋本機 Google Cloud Client ID） */}
                    <div className="set-card">
                      <button
                        type="button"
                        onClick={() => toggleCardHidden('vault')}
                        aria-expanded={!hiddenCards.vault}
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'space-between',
                          gap: 8,
                          width: '100%',
                          border: 'none',
                          background: 'transparent',
                          padding: 0,
                          cursor: 'pointer',
                          textAlign: 'left',
                        }}
                      >
                        <span className="set-card-title" style={{ marginBottom: 0, display: 'inline-flex', alignItems: 'center', gap: 7 }}>
                          <span style={{ fontSize: 11, color: 'var(--ink-3)', width: 12 }}>
                            {hiddenCards.vault ? '▸' : '▾'}
                          </span>
                          加密設定
                        </span>
                        <span
                          className={`gauth-scope-pill ${
                            vaultStatus?.unlocked ? 'is-ok' : vaultStatus?.initialized ? 'is-req' : 'is-off'
                          }`}
                        >
                          {vaultStatus?.unlocked
                            ? '🔓 已解鎖'
                            : vaultStatus?.initialized
                              ? '🔒 已上鎖'
                              : '未建立'}
                        </span>
                      </button>

                      {!hiddenCards.vault && (!vaultStatus?.unlocked ? (
                        <form onSubmit={handleVaultInitOrUnlock} className="set-path-picker-row">
                          <input
                            type="password"
                            className="ui-input sm"
                            value={vaultPassphrase}
                            onChange={(e) => setVaultPassphrase(e.target.value)}
                            placeholder={vaultStatus?.initialized ? '輸入主密碼' : '設定主密碼'}
                          />
                          <button type="submit" className="btn-primary btn-sm" disabled={vaultBusy}>
                            {vaultBusy
                              ? '處理中...'
                              : vaultStatus?.initialized
                                ? '解鎖'
                                : '建立'}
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
                      ))}
                    </div>

                    <div className="set-card" ref={wizardSectionRef}>
                      <button
                        type="button"
                        onClick={() => setWizardOpen((v) => !v)}
                        aria-expanded={wizardOpen}
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'space-between',
                          gap: 8,
                          width: '100%',
                          border: 'none',
                          background: 'transparent',
                          padding: 0,
                          cursor: 'pointer',
                          textAlign: 'left',
                        }}
                      >
                        <span
                          className="set-card-title"
                          style={{
                            marginBottom: 0,
                            display: 'inline-flex',
                            alignItems: 'center',
                            gap: 7,
                            flexWrap: 'wrap',
                          }}
                        >
                          <span style={{ fontSize: 11, color: 'var(--ink-3)', width: 12 }}>
                            {wizardOpen ? '▾' : '▸'}
                          </span>
                          進階：Google OAuth Client 設定
                          {localGoogleAuth?.configuredByEnv && (
                            <span className="gauth-scope-pill is-ok">.env 已載入</span>
                          )}
                        </span>
                        <span
                          className={`gauth-scope-pill ${oauthReady ? 'is-ok' : 'is-req'}`}
                          style={{ flexShrink: 0 }}
                        >
                          {oauthReady ? '已設定 · 展開精靈' : '5 步驟引導精靈'}
                        </span>
                      </button>

                      {wizardOpen && (
                        <GoogleOAuthSetupWizard
                          clientId={googleClientId}
                          onClientIdChange={setGoogleClientId}
                          clientSecret={googleClientSecret}
                          onClientSecretChange={setGoogleClientSecret}
                          hasClientSecret={Boolean(localGoogleAuth?.hasClientSecret)}
                          maskedClientSecret={localGoogleAuth?.maskedClientSecret}
                          projectId={googleProjectId}
                          onProjectIdChange={setGoogleProjectId}
                          redirectUri={googleRedirectUri}
                          onRedirectUriChange={setGoogleRedirectUri}
                          configuredByEnv={Boolean(localGoogleAuth?.configuredByEnv)}
                          signedIn={Boolean(localGoogleAuth?.signedIn)}
                          busy={googleBusy}
                          initialStep={wizardStep}
                          onSave={handleSaveGoogleConfig}
                          onSaveAndLogin={handleStartGoogleOAuth}
                          onNotify={(msg) => setNotice(msg)}
                        />
                      )}
                    </div>
                  </>
                )}

                {/* 2. Antigravity */}
                {activeTab === 'antigravity' && (
                  <>
                    <div className="set-card">
                      <button
                        type="button"
                        onClick={() => toggleCardHidden('agy_home')}
                        aria-expanded={!hiddenCards.agy_home}
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'space-between',
                          gap: 8,
                          width: '100%',
                          border: 'none',
                          background: 'transparent',
                          padding: 0,
                          cursor: 'pointer',
                          textAlign: 'left',
                        }}
                      >
                        <span className="set-card-title" style={{ marginBottom: 0, display: 'inline-flex', alignItems: 'center', gap: 7 }}>
                          <span style={{ fontSize: 11, color: 'var(--ink-3)', width: 12 }}>
                            {hiddenCards.agy_home ? '▸' : '▾'}
                          </span>
                          ANTIGRAVITY_HOME
                        </span>
                        <span className={`gauth-scope-pill ${meta?.antigravityConnected ? 'is-ok' : 'is-off'}`}>
                          {meta?.antigravityConnected ? '已偵測' : '未偵測'}
                        </span>
                      </button>
                      {!hiddenCards.agy_home && (
                        <>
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
                        </>
                      )}
                    </div>

                    <div className="set-card">
                      <button
                        type="button"
                        onClick={() => toggleCardHidden('agy_hooks')}
                        aria-expanded={!hiddenCards.agy_hooks}
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'space-between',
                          gap: 8,
                          width: '100%',
                          border: 'none',
                          background: 'transparent',
                          padding: 0,
                          cursor: 'pointer',
                          textAlign: 'left',
                        }}
                      >
                        <span className="set-card-title" style={{ marginBottom: 0, display: 'inline-flex', alignItems: 'center', gap: 7 }}>
                          <span style={{ fontSize: 11, color: 'var(--ink-3)', width: 12 }}>
                            {hiddenCards.agy_hooks ? '▸' : '▾'}
                          </span>
                          Lifecycle Hooks
                        </span>
                        <span className={`gauth-scope-pill ${hooksStatus?.installed ? 'is-ok' : 'is-off'}`}>
                          {hooksStatus?.installed ? '已啟用' : '未啟用'}
                        </span>
                      </button>
                      {!hiddenCards.agy_hooks && (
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
                      )}
                    </div>

                    <div className="set-card">
                      <button
                        type="button"
                        onClick={() => toggleCardHidden('agy_remote')}
                        aria-expanded={!hiddenCards.agy_remote}
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'space-between',
                          gap: 8,
                          width: '100%',
                          border: 'none',
                          background: 'transparent',
                          padding: 0,
                          cursor: 'pointer',
                          textAlign: 'left',
                        }}
                      >
                        <span className="set-card-title" style={{ marginBottom: 0, display: 'inline-flex', alignItems: 'center', gap: 7 }}>
                          <span style={{ fontSize: 11, color: 'var(--ink-3)', width: 12 }}>
                            {hiddenCards.agy_remote ? '▸' : '▾'}
                          </span>
                          遠端 HeartBeat 節點
                        </span>
                      </button>
                      {!hiddenCards.agy_remote && (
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
                      )}
                    </div>
                  </>
                )}

                {/* 3. 遠端知識目錄 */}
                {activeTab === 'remote' && (
                  <div className="set-card">
                    <button
                      type="button"
                      onClick={() => toggleCardHidden('remote_sources')}
                      aria-expanded={!hiddenCards.remote_sources}
                      style={{
                        display: 'flex',
                        alignItems: 'center',
                        justifyContent: 'space-between',
                        gap: 8,
                        width: '100%',
                        border: 'none',
                        background: 'transparent',
                        padding: 0,
                        cursor: 'pointer',
                        textAlign: 'left',
                      }}
                    >
                      <span className="set-card-title" style={{ marginBottom: 0, display: 'inline-flex', alignItems: 'center', gap: 7 }}>
                        <span style={{ fontSize: 11, color: 'var(--ink-3)', width: 12 }}>
                          {hiddenCards.remote_sources ? '▸' : '▾'}
                        </span>
                        SSH 遠端來源清單
                      </span>
                    </button>
                    {!hiddenCards.remote_sources && <RemoteSourcesTab onChanged={onRefreshTree} />}
                  </div>
                )}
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
