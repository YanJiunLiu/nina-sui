import React, { useEffect, useMemo, useState } from 'react';
import oauthHeroImg from '../assets/oauth/oauth-hero.jpg';
import {
  Step1ProjectVisual,
  Step2ApisVisual,
  Step3ConsentVisual,
  Step4ClientVisual,
  Step5ConnectVisual,
} from './GoogleOAuthVisuals';
import { IconCheck, IconCopy, IconSave, IconSparkle } from './Icons';

export interface GoogleOAuthSetupWizardProps {
  clientId: string;
  onClientIdChange: (v: string) => void;
  clientSecret: string;
  onClientSecretChange: (v: string) => void;
  hasClientSecret: boolean;
  maskedClientSecret?: string | null;
  projectId: string;
  onProjectIdChange: (v: string) => void;
  redirectUri: string;
  onRedirectUriChange: (v: string) => void;
  configuredByEnv?: boolean;
  signedIn?: boolean;
  busy?: boolean;
  initialStep?: number;
  onSave: (e?: React.FormEvent) => Promise<void> | void;
  onSaveAndLogin: () => Promise<void> | void;
  onNotify?: (msg: string) => void;
}

const API_STORAGE_KEY = 'nina_oauth_wizard_apis_v1';

const STEP_META = [
  { id: 1, short: '建立專案', title: '建立免費 GCP 專案' },
  { id: 2, short: '啟用 API', title: '一鍵啟用 4 個免費 API' },
  { id: 3, short: '同意畫面', title: 'OAuth 同意畫面與測試帳號' },
  { id: 4, short: '用戶端 ID', title: '建立 OAuth 2.0 用戶端 ID' },
  { id: 5, short: '貼上登入', title: '貼上憑證並立即測試登入' },
] as const;

interface RequiredApiDef {
  key: 'drive' | 'calendar' | 'slides' | 'gemini';
  name: string;
  apiId: string;
  desc: string;
  iconBg: string;
  iconColor: string;
  badge: string;
}

const REQUIRED_APIS: RequiredApiDef[] = [
  {
    key: 'drive',
    name: 'Google Drive API',
    apiId: 'drive.googleapis.com',
    desc: '雲端知識庫同步、ZDOC、Wiki 與保險箱備份',
    iconBg: '#EFF6FF',
    iconColor: '#2563EB',
    badge: '必備',
  },
  {
    key: 'calendar',
    name: 'Google Calendar API',
    apiId: 'calendar-json.googleapis.com',
    desc: '月曆工作紀錄雙向同步（避免 403 錯誤）',
    iconBg: '#ECFDF5',
    iconColor: '#059669',
    badge: '必備',
  },
  {
    key: 'slides',
    name: 'Google Slides API',
    apiId: 'slides.googleapis.com',
    desc: '一鍵匯出工作週報／進度簡報',
    iconBg: '#FFFBEB',
    iconColor: '#D97706',
    badge: '推薦',
  },
  {
    key: 'gemini',
    name: 'Generative Language API',
    apiId: 'generativelanguage.googleapis.com',
    desc: 'Jira／皮克敏／自訂分頁「詢問 Gemini」',
    iconBg: '#F5F3FF',
    iconColor: '#7C3AED',
    badge: '推薦',
  },
];

const ExtLinkIcon: React.FC = () => (
  <svg
    width="12"
    height="12"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="2.1"
    strokeLinecap="round"
    strokeLinejoin="round"
    aria-hidden="true"
  >
    <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" />
    <polyline points="15 3 21 3 21 9" />
    <line x1="10" y1="14" x2="21" y2="3" />
  </svg>
);

const ServiceIcon: React.FC<{ kind: RequiredApiDef['key']; color: string }> = ({ kind, color }) => {
  if (kind === 'drive') {
    return (
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
        <path d="M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z" />
      </svg>
    );
  }
  if (kind === 'calendar') {
    return (
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
        <rect x="3" y="4" width="18" height="18" rx="2" />
        <line x1="16" y1="2" x2="16" y2="6" />
        <line x1="8" y1="2" x2="8" y2="6" />
        <line x1="3" y1="10" x2="21" y2="10" />
      </svg>
    );
  }
  if (kind === 'slides') {
    return (
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
        <rect x="2" y="3" width="20" height="14" rx="2" />
        <line x1="8" y1="21" x2="16" y2="21" />
        <line x1="12" y1="17" x2="12" y2="21" />
      </svg>
    );
  }
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <path d="M12 3l2.2 6.8L21 12l-6.8 2.2L12 21l-2.2-6.8L3 12l6.8-2.2z" />
    </svg>
  );
};

function extractProjectNumber(clientId: string): string | null {
  const m = clientId.trim().match(/^(\d{6,20})-[^.\s]+\.apps\.googleusercontent\.com$/);
  return m ? m[1] : null;
}

function isValidClientId(clientId: string): boolean {
  const trimmed = clientId.trim();
  return /^[\w-]+\.apps\.googleusercontent\.com$/.test(trimmed);
}

function buildGcpUrl(base: string, project: string): string {
  const p = project.trim();
  if (!p) return base;
  const sep = base.includes('?') ? '&' : '?';
  return `${base}${sep}project=${encodeURIComponent(p)}`;
}

function loadApiChecklist(): Record<string, boolean> {
  try {
    const raw = window.localStorage.getItem(API_STORAGE_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, boolean>;
    return parsed && typeof parsed === 'object' ? parsed : {};
  } catch {
    return {};
  }
}

export const GoogleOAuthSetupWizard: React.FC<GoogleOAuthSetupWizardProps> = ({
  clientId,
  onClientIdChange,
  clientSecret,
  onClientSecretChange,
  hasClientSecret,
  maskedClientSecret,
  projectId,
  onProjectIdChange,
  redirectUri,
  onRedirectUriChange,
  configuredByEnv,
  signedIn,
  busy,
  initialStep,
  onSave,
  onSaveAndLogin,
  onNotify,
}) => {
  const [mode, setMode] = useState<'wizard' | 'quick'>('wizard');
  const [step, setStep] = useState<number>(initialStep && initialStep >= 1 && initialStep <= 5 ? initialStep : 1);
  const [apiDone, setApiDone] = useState<Record<string, boolean>>(() => loadApiChecklist());
  const [copiedUriKey, setCopiedUriKey] = useState<string | null>(null);

  useEffect(() => {
    if (initialStep && initialStep >= 1 && initialStep <= 5) {
      setStep(initialStep);
      setMode('wizard');
    }
  }, [initialStep]);

  const extractedProjNum = useMemo(() => extractProjectNumber(clientId), [clientId]);
  const effectiveProject = projectId.trim() || extractedProjNum || '';
  const clientIdValid = useMemo(() => isValidClientId(clientId), [clientId]);

  const enabledApiCount = useMemo(
    () => REQUIRED_APIS.filter((a) => apiDone[a.key]).length,
    [apiDone]
  );

  const toggleApiDone = (key: string) => {
    setApiDone((prev) => {
      const next = { ...prev, [key]: !prev[key] };
      try {
        window.localStorage.setItem(API_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // ignore
      }
      return next;
    });
  };

  const markAllApisDone = () => {
    const next: Record<string, boolean> = {
      drive: true,
      calendar: true,
      slides: true,
      gemini: true,
    };
    setApiDone(next);
    try {
      window.localStorage.setItem(API_STORAGE_KEY, JSON.stringify(next));
    } catch {
      // ignore
    }
    onNotify?.('已標記全部 4 個 API 為已啟用');
  };

  const copyText = (key: string, text: string, label: string) => {
    navigator.clipboard?.writeText(text).catch(() => {});
    setCopiedUriKey(key);
    onNotify?.(`已複製 ${label}`);
    window.setTimeout(() => {
      setCopiedUriKey((curr) => (curr === key ? null : curr));
    }, 1800);
  };

  // Compute alternate loopback redirect URI (localhost <-> 127.0.0.1)
  const alternateRedirectUri = useMemo(() => {
    if (redirectUri.includes('localhost')) {
      return redirectUri.replace('localhost', '127.0.0.1');
    }
    if (redirectUri.includes('127.0.0.1')) {
      return redirectUri.replace('127.0.0.1', 'localhost');
    }
    return 'http://127.0.0.1:4173/api/google/oauth/callback';
  }, [redirectUri]);

  const stepDoneMap: Record<number, boolean> = {
    1: Boolean(effectiveProject),
    2: enabledApiCount === REQUIRED_APIS.length,
    3: Boolean(signedIn),
    4: clientIdValid,
    5: Boolean(signedIn && clientIdValid),
  };

  const railPercent = ((step - 1) / (STEP_META.length - 1)) * 100;

  return (
    <div className="ow-root">
      {/* Top mode switcher + detected GCP Project badge */}
      <div className="ow-mode-bar">
        <div className="ow-mode-seg" role="tablist" aria-label="設定檢視模式">
          <button
            type="button"
            role="tab"
            aria-selected={mode === 'wizard'}
            className={`ow-mode-btn ${mode === 'wizard' ? 'active' : ''}`}
            onClick={() => setMode('wizard')}
          >
            5 步驟引導精靈
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mode === 'quick'}
            className={`ow-mode-btn ${mode === 'quick' ? 'active' : ''}`}
            onClick={() => setMode('quick')}
          >
            快速表單
          </button>
        </div>

        <span className={`ow-proj-chip ${effectiveProject ? '' : 'is-empty'}`}>
          {effectiveProject ? `GCP 專案：${effectiveProject}` : '尚未指定 GCP 專案'}
        </span>
      </div>

      {/* Quick Form Mode (compact fallback for power users) */}
      {mode === 'quick' ? (
        <form onSubmit={onSave} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <div className="set-field">
            <label className="set-label">Client ID</label>
            <input
              type="text"
              className="ui-input mono"
              value={clientId}
              onChange={(e) => onClientIdChange(e.target.value)}
              placeholder="xxxxxx.apps.googleusercontent.com"
            />
          </div>

          <div className="set-field">
            <label className="set-label">
              Client Secret（{hasClientSecret ? maskedClientSecret || '已儲存' : '未設定'}）
            </label>
            <input
              type="password"
              className="ui-input mono"
              value={clientSecret}
              onChange={(e) => onClientSecretChange(e.target.value)}
              placeholder={hasClientSecret ? '留空維持原值' : 'GOCSPX-...'}
            />
          </div>

          <div className="set-field">
            <label className="set-label">GCP Project ID（選填，留空則自動從 Client ID 辨識）</label>
            <input
              type="text"
              className="ui-input mono"
              value={projectId}
              onChange={(e) => onProjectIdChange(e.target.value)}
              placeholder={extractedProjNum ? `自動偵測：${extractedProjNum}` : '例如 nina-sui-personal'}
            />
          </div>

          <div className="set-field">
            <label className="set-label">Redirect URI</label>
            <div className="set-path-picker-row">
              <input
                type="text"
                className="ui-input mono"
                value={redirectUri}
                onChange={(e) => onRedirectUriChange(e.target.value)}
              />
              <button
                type="button"
                className="btn-secondary btn-sm"
                onClick={() => copyText('quick', redirectUri, 'Redirect URI')}
              >
                {copiedUriKey === 'quick' ? <IconCheck size={12} /> : <IconCopy size={12} />}
                {copiedUriKey === 'quick' ? '已複製' : '複製'}
              </button>
            </div>
          </div>

          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', marginTop: 4 }}>
            <button type="submit" className="btn-secondary btn-sm" disabled={busy}>
              <IconSave size={12} />
              儲存設定
            </button>
            <button
              type="button"
              className="btn-primary btn-sm"
              onClick={onSaveAndLogin}
              disabled={busy || !clientId.trim()}
            >
              儲存並彈窗登入 Google
            </button>
          </div>
        </form>
      ) : (
        <>
          {/* Editorial Hero Banner with custom illustration */}
          <div className="ow-hero">
            <div className="ow-hero-copy">
              <div className="ow-hero-title">3 分鐘完成自己的免費 Google OAuth 通行證</div>
              <div className="ow-hero-sub">
                nina-sui 不代管您的憑證。一次建立專屬免費專案後，日後登入任何 Gmail 帳號都免重設，憑證與資料 100% 掌握在自己手中。
              </div>
              <div className="ow-hero-badges">
                <span className="ow-badge ok">$0 免費額度</span>
                <span className="ow-badge brand">免綁信用卡</span>
                <span className="ow-badge">換帳號免重來</span>
                {configuredByEnv && <span className="ow-badge ok">.env 已載入</span>}
              </div>
            </div>
            <div className="ow-hero-art">
              <img src={oauthHeroImg} alt="nina-sui 透過加密 OAuth 2.0 連接 Drive、Calendar、Slides 與 Gemini" />
            </div>
          </div>

          {/* 5-Step Clickable Horizontal Stepper */}
          <div className="ow-stepper" role="tablist" aria-label="Google OAuth 設定步驟">
            <div className="ow-stepper-rail" aria-hidden="true">
              <div className="ow-stepper-rail-fill" style={{ width: `${railPercent}%` }} />
            </div>
            {STEP_META.map((s) => {
              const isActive = step === s.id;
              const isDone = stepDoneMap[s.id] && !isActive;
              return (
                <button
                  key={s.id}
                  type="button"
                  role="tab"
                  aria-selected={isActive}
                  className={`ow-step-btn ${isActive ? 'is-active' : ''} ${isDone ? 'is-done' : ''}`}
                  onClick={() => setStep(s.id)}
                >
                  <span className="ow-step-dot">{isDone ? '✓' : s.id}</span>
                  <span className="ow-step-label">{s.short}</span>
                </button>
              );
            })}
          </div>

          {/* Active Step Stage */}
          <div className="ow-stage-card" key={step}>
            {/* STEP 1 */}
            {step === 1 && (
              <>
                <div className="ow-stage-head">
                  <div>
                    <div className="ow-stage-kicker">STEP 1 / 5 · 免費容器</div>
                    <div className="ow-stage-title">建立 1 個免費 Google Cloud 專案（免綁信用卡）</div>
                    <div className="ow-stage-desc">
                      專案就像您的專屬免費外殼，只需要建立這一次；已經建過專案的話，可直接填上 Project ID 並前往下一步。
                    </div>
                  </div>
                </div>

                <Step1ProjectVisual projectLabel={effectiveProject || 'nina-sui'} />

                <div className="ow-links-row">
                  <a
                    href="https://console.cloud.google.com/projectcreate"
                    target="_blank"
                    rel="noreferrer"
                    className="ow-ext-btn primary"
                  >
                    前往建立新專案 <ExtLinkIcon />
                  </a>
                  <a
                    href="https://console.cloud.google.com/cloud-resource-manager"
                    target="_blank"
                    rel="noreferrer"
                    className="ow-ext-btn secondary"
                  >
                    查看現有專案清單 <ExtLinkIcon />
                  </a>
                </div>

                <div className="set-field" style={{ marginBottom: 0 }}>
                  <label className="set-label">
                    GCP Project ID 或 Project Number（選填 · 填入後第 2～4 步超連結會自動帶入此專案）
                  </label>
                  <input
                    type="text"
                    className="ui-input mono"
                    value={projectId}
                    onChange={(e) => onProjectIdChange(e.target.value)}
                    placeholder={
                      extractedProjNum
                        ? `已自動從 Client ID 偵測：${extractedProjNum}（可直接留空）`
                        : '例如 nina-sui-app 或 334876154921'
                    }
                  />
                </div>
              </>
            )}

            {/* STEP 2 */}
            {step === 2 && (
              <>
                <div className="ow-stage-head">
                  <div>
                    <div className="ow-stage-kicker">STEP 2 / 5 · 關鍵防踩雷</div>
                    <div className="ow-stage-title">一鍵啟用 4 個免費 Google API</div>
                    <div className="ow-stage-desc">
                      必須先在專案開關啟用這些 API，才不會遇到 <code className="mono">403 SERVICE_DISABLED</code>。
                      {effectiveProject ? (
                        <>
                          {' '}
                          以下連結已自動鎖定專案 <code className="mono">{effectiveProject}</code>！
                        </>
                      ) : (
                        ' 開啟連結後請先確認左上角選中剛建立的專案，再點藍色「啟用」。'
                      )}
                    </div>
                  </div>
                </div>

                <Step2ApisVisual enabledMap={apiDone} />

                <div className="ow-api-progress">
                  <strong style={{ color: 'var(--ink-1)' }}>
                    進度 {enabledApiCount} / {REQUIRED_APIS.length}
                  </strong>
                  <div className="ow-api-bar">
                    <div
                      className="ow-api-bar-fill"
                      style={{ width: `${(enabledApiCount / REQUIRED_APIS.length) * 100}%` }}
                    />
                  </div>
                  {enabledApiCount < REQUIRED_APIS.length && (
                    <button
                      type="button"
                      className="btn-ghost btn-sm"
                      onClick={markAllApisDone}
                      style={{ fontSize: 11 }}
                    >
                      全部標記已啟用
                    </button>
                  )}
                </div>

                <div className="ow-api-grid">
                  {REQUIRED_APIS.map((api) => {
                    const enabled = Boolean(apiDone[api.key]);
                    const href = buildGcpUrl(
                      `https://console.cloud.google.com/apis/library/${api.apiId}`,
                      effectiveProject
                    );
                    return (
                      <div key={api.key} className={`ow-api-card ${enabled ? 'is-enabled' : ''}`}>
                        <div className="ow-api-top">
                          <div
                            className="ow-api-icon-wrap"
                            style={{ background: api.iconBg, color: api.iconColor }}
                          >
                            <ServiceIcon kind={api.key} color={api.iconColor} />
                          </div>
                          <div className="ow-api-meta">
                            <div className="ow-api-name">
                              <span>{api.name}</span>
                              <span className={`ow-badge ${api.badge === '必備' ? 'brand' : ''}`}>
                                {api.badge}
                              </span>
                            </div>
                            <div className="ow-api-desc">{api.desc}</div>
                          </div>
                        </div>

                        <div className="ow-api-actions">
                          <a href={href} target="_blank" rel="noreferrer" className="ow-api-link">
                            前往啟用 <ExtLinkIcon />
                          </a>
                          <label className="ow-api-check">
                            <input
                              type="checkbox"
                              checked={enabled}
                              onChange={() => toggleApiDone(api.key)}
                            />
                            {enabled ? '已啟用 ✓' : '我已啟用'}
                          </label>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </>
            )}

            {/* STEP 3 */}
            {step === 3 && (
              <>
                <div className="ow-stage-head">
                  <div>
                    <div className="ow-stage-kicker">STEP 3 / 5 · 授權通行名單</div>
                    <div className="ow-stage-title">設定 OAuth 同意畫面與目標對象</div>
                    <div className="ow-stage-desc">
                      Google 新版介面稱為 <strong>Google Auth Platform</strong>：先填應用程式名稱，再到 Audience 選「外部（External）」並加入自己的 Gmail。
                    </div>
                  </div>
                </div>

                <Step3ConsentVisual />

                <div className="ow-links-row">
                  <a
                    href={buildGcpUrl('https://console.cloud.google.com/auth/branding', effectiveProject)}
                    target="_blank"
                    rel="noreferrer"
                    className="ow-ext-btn primary"
                  >
                    1. 品牌設定 Branding <ExtLinkIcon />
                  </a>
                  <a
                    href={buildGcpUrl('https://console.cloud.google.com/auth/audience', effectiveProject)}
                    target="_blank"
                    rel="noreferrer"
                    className="ow-ext-btn secondary"
                  >
                    2. 目標對象 Audience <ExtLinkIcon />
                  </a>
                </div>

                <div className="ow-compare-grid">
                  <div className="ow-compare-card">
                    <div className="ow-compare-title">
                      <span>測試中（Testing）</span>
                      <span className="ow-badge warn">最快開始</span>
                    </div>
                    在 <strong>Test users</strong> 點 <code>+ ADD USERS</code> 加入要登入的 Gmail 即可立刻使用；缺點是每 7 天需重新按一次「登入 Google」。
                  </div>
                  <div className="ow-compare-card rec">
                    <div className="ow-compare-title">
                      <span>已發布（Published）</span>
                      <span className="ow-badge ok">推薦長效</span>
                    </div>
                    點 <strong>PUBLISH APP</strong>（免送審！）：Token 永久自動續期、換別的 Gmail 也不用加白名單。登入若跳提醒，按「進階 → 前往 nina-sui」即可。
                  </div>
                </div>
              </>
            )}

            {/* STEP 4 */}
            {step === 4 && (
              <>
                <div className="ow-stage-head">
                  <div>
                    <div className="ow-stage-kicker">STEP 4 / 5 · 產生金鑰</div>
                    <div className="ow-stage-title">建立 OAuth 2.0 網頁應用程式用戶端</div>
                    <div className="ow-stage-desc">
                      應用程式類型選 <strong>網頁應用程式（Web application）</strong>，將下方本機回呼網址貼進「已授權的重新導向 URI」後按建立，即可取得 Client ID 與 Client Secret。
                    </div>
                  </div>
                </div>

                <Step4ClientVisual redirectUri={redirectUri} />

                <div className="ow-links-row">
                  <a
                    href={buildGcpUrl(
                      'https://console.cloud.google.com/apis/credentials/oauthclient',
                      effectiveProject
                    )}
                    target="_blank"
                    rel="noreferrer"
                    className="ow-ext-btn primary"
                  >
                    前往建立 OAuth 用戶端 ID <ExtLinkIcon />
                  </a>
                  <a
                    href={buildGcpUrl(
                      'https://console.cloud.google.com/apis/credentials',
                      effectiveProject
                    )}
                    target="_blank"
                    rel="noreferrer"
                    className="ow-ext-btn secondary"
                  >
                    查看現有憑證 <ExtLinkIcon />
                  </a>
                </div>

                <div className="ow-uri-box">
                  <div style={{ fontSize: 11.5, fontWeight: 700, color: 'var(--ink-2)' }}>
                    一鍵複製「已授權的重新導向 URI」（建議兩條都加入，localhost / 127.0.0.1 皆暢通）：
                  </div>
                  <div className="ow-uri-row">
                    <code className="ow-uri-code">{redirectUri}</code>
                    <button
                      type="button"
                      className={`ow-copy-btn ${copiedUriKey === 'primary' ? 'copied' : ''}`}
                      onClick={() => copyText('primary', redirectUri, '主要 Redirect URI')}
                    >
                      {copiedUriKey === 'primary' ? <IconCheck size={12} /> : <IconCopy size={12} />}
                      {copiedUriKey === 'primary' ? '已複製 ✓' : '複製主要 URI'}
                    </button>
                  </div>
                  <div className="ow-uri-row">
                    <code className="ow-uri-code">{alternateRedirectUri}</code>
                    <button
                      type="button"
                      className={`ow-copy-btn ${copiedUriKey === 'alt' ? 'copied' : ''}`}
                      onClick={() => copyText('alt', alternateRedirectUri, '備用 Redirect URI')}
                    >
                      {copiedUriKey === 'alt' ? <IconCheck size={12} /> : <IconCopy size={12} />}
                      {copiedUriKey === 'alt' ? '已複製 ✓' : '複製備用 URI'}
                    </button>
                  </div>
                </div>
              </>
            )}

            {/* STEP 5 */}
            {step === 5 && (
              <form onSubmit={onSave} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                <div className="ow-stage-head">
                  <div>
                    <div className="ow-stage-kicker">STEP 5 / 5 · 完成串接</div>
                    <div className="ow-stage-title">貼上憑證並立即測試一鍵彈窗登入</div>
                    <div className="ow-stage-desc">
                      憑證會安全寫入本機設定（也可同步進 AES-256-GCM 加密保險箱），儲存後立刻體驗一鍵登入 Google！
                    </div>
                  </div>
                </div>

                <Step5ConnectVisual
                  clientIdValid={clientIdValid}
                  signedIn={Boolean(signedIn)}
                  projectNumber={extractedProjNum}
                />

                <div className="set-field" style={{ marginBottom: 0 }}>
                  <label className="set-label">用戶端 ID（Client ID）*</label>
                  <input
                    type="text"
                    className="ui-input mono"
                    value={clientId}
                    onChange={(e) => onClientIdChange(e.target.value)}
                    placeholder="334876154921-xxxxxxxx.apps.googleusercontent.com"
                  />
                  {clientId.trim() && (
                    <div className={`ow-valid-hint ${clientIdValid ? 'ok' : 'warn'}`}>
                      {clientIdValid ? (
                        <>
                          ✓ 格式正確
                          {extractedProjNum ? ` · 已自動識別專案編號 #${extractedProjNum}` : ''}
                        </>
                      ) : (
                        '⚠ 應以 .apps.googleusercontent.com 結尾'
                      )}
                    </div>
                  )}
                </div>

                <div className="set-field" style={{ marginBottom: 0 }}>
                  <label className="set-label">
                    用戶端密碼（Client Secret ·{' '}
                    {hasClientSecret ? `已儲存 ${maskedClientSecret || ''}` : '尚未設定'}）
                  </label>
                  <input
                    type="password"
                    className="ui-input mono"
                    value={clientSecret}
                    onChange={(e) => onClientSecretChange(e.target.value)}
                    placeholder={hasClientSecret ? '留空維持目前已儲存的密碼' : 'GOCSPX-...'}
                  />
                </div>

                <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8 }}>
                  <div className="set-field" style={{ marginBottom: 0 }}>
                    <label className="set-label">GCP Project ID（選填）</label>
                    <input
                      type="text"
                      className="ui-input mono"
                      value={projectId}
                      onChange={(e) => onProjectIdChange(e.target.value)}
                      placeholder={extractedProjNum ? `自動：${extractedProjNum}` : '選填'}
                    />
                  </div>
                  <div className="set-field" style={{ marginBottom: 0 }}>
                    <label className="set-label">Redirect URI</label>
                    <input
                      type="text"
                      className="ui-input mono"
                      value={redirectUri}
                      onChange={(e) => onRedirectUriChange(e.target.value)}
                    />
                  </div>
                </div>

                <div
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    flexWrap: 'wrap',
                    gap: 8,
                    marginTop: 4,
                  }}
                >
                  <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                    <button type="submit" className="btn-secondary btn-sm" disabled={busy}>
                      <IconSave size={12} />
                      儲存設定
                    </button>
                    <button
                      type="button"
                      className="btn-primary btn-sm"
                      onClick={onSaveAndLogin}
                      disabled={busy || !clientId.trim()}
                    >
                      <IconSparkle size={12} />
                      儲存並立即彈窗登入 Google
                    </button>
                  </div>

                  <a
                    href="https://myaccount.google.com/permissions"
                    target="_blank"
                    rel="noreferrer"
                    className="ow-ext-btn secondary"
                    style={{ fontSize: 11.5, padding: '5px 9px' }}
                  >
                    管理已授權 App <ExtLinkIcon />
                  </a>
                </div>
              </form>
            )}

            {/* Step Footer Prev / Next Navigation */}
            <div className="ow-nav-foot">
              <button
                type="button"
                className="btn-ghost btn-sm"
                disabled={step <= 1}
                onClick={() => setStep((s) => Math.max(1, s - 1))}
              >
                ← 上一步
              </button>
              <span className="ow-nav-hint">
                第 {step} / 5 步 · 點上方圓點可自由跳轉
              </span>
              {step < 5 ? (
                <button
                  type="button"
                  className="btn-primary btn-sm"
                  onClick={() => setStep((s) => Math.min(5, s + 1))}
                >
                  下一步：{STEP_META[step].short} →
                </button>
              ) : (
                <button
                  type="button"
                  className="btn-ghost btn-sm"
                  onClick={() => setStep(2)}
                  title="回到步驟 2 檢查 4 個 API 是否都已啟用"
                >
                  檢查 API 開關
                </button>
              )}
            </div>
          </div>
        </>
      )}
    </div>
  );
};
