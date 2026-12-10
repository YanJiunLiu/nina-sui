import React from 'react';

/**
 * Animated inline-SVG visual guides that mirror the real Google Cloud Console UI
 * for each step of the 5-step Google OAuth setup wizard.
 * 100% offline/intranet-safe with zero external dependencies.
 */

export const Step1ProjectVisual: React.FC<{ projectLabel: string }> = ({ projectLabel }) => {
  const displayName = projectLabel.trim() || 'nina-sui';
  return (
    <div className="ow-viz-stage">
      <svg
        className="ow-viz-svg"
        viewBox="0 0 560 148"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        role="img"
        aria-label="Google Cloud Console 建立專案動畫示意圖"
      >
        {/* Browser Frame */}
        <rect x="6" y="6" width="548" height="136" rx="10" fill="#FFFFFF" stroke="#DFD8CC" strokeWidth="1.2" />
        {/* GCP Console Topbar */}
        <rect x="6" y="6" width="548" height="30" rx="10" fill="#F8FAFC" />
        <rect x="6" y="26" width="548" height="10" fill="#F8FAFC" />
        <line x1="6" y1="36" x2="554" y2="36" stroke="#E2E8F0" strokeWidth="1" />

        {/* Google Cloud Logo Dots */}
        <circle cx="24" cy="21" r="4" fill="#EA4335" />
        <circle cx="34" cy="21" r="4" fill="#FBBC04" />
        <circle cx="44" cy="21" r="4" fill="#34A853" />
        <text x="56" y="25" fill="#334155" fontSize="10.5" fontWeight="700" fontFamily="sans-serif">
          Google Cloud
        </text>

        {/* Project Picker Dropdown Button */}
        <rect x="136" y="12" width="114" height="19" rx="5" fill="#EFF6FF" stroke="#93C5FD" strokeWidth="1.2" />
        <text x="145" y="24.5" fill="#1D4ED8" fontSize="9.5" fontWeight="600" fontFamily="sans-serif">
          選擇專案 ▾
        </text>

        {/* Left Free Info Pill */}
        <rect x="20" y="50" width="166" height="78" rx="8" fill="#FAF7F2" stroke="#E5E0D5" />
        <text x="32" y="70" fill="#A04A2A" fontSize="9.5" fontWeight="700" fontFamily="sans-serif">
          一次性專屬容器
        </text>
        <text x="32" y="88" fill="#1C1917" fontSize="11.5" fontWeight="700" fontFamily="sans-serif">
          $0 免費 · 免綁信用卡
        </text>
        <text x="32" y="105" fill="#57534E" fontSize="9.5" fontFamily="sans-serif">
          日後切換 Gmail 帳號
        </text>
        <text x="32" y="118" fill="#059669" fontSize="9.5" fontWeight="700" fontFamily="sans-serif">
          ✓ 完全免重建專案
        </text>

        {/* Animated "New Project" Dialog */}
        <g className="ow-s1-dialog">
          <rect x="204" y="44" width="334" height="88" rx="8" fill="#FFFFFF" stroke="#BFDBFE" strokeWidth="1.3" />
          <text x="218" y="62" fill="#1E293B" fontSize="10.5" fontWeight="700" fontFamily="sans-serif">
            新增專案 (New Project)
          </text>
          <text x="218" y="77" fill="#64748B" fontSize="8.8" fontFamily="sans-serif">
            專案名稱 *
          </text>
          <rect x="218" y="82" width="212" height="24" rx="5" fill="#F8FAFC" stroke="#2563EB" strokeWidth="1.3" />
          <text
            x="228"
            y="98"
            fill="#0F172A"
            fontSize="10.5"
            fontWeight="600"
            fontFamily="monospace"
            className="ow-s1-typing"
          >
            {displayName.slice(0, 24)}
          </text>

          {/* Create Button */}
          <rect x="442" y="82" width="82" height="24" rx="5" fill="#1A73E8" />
          <text x="483" y="97.5" textAnchor="middle" fill="#FFFFFF" fontSize="10" fontWeight="700" fontFamily="sans-serif">
            建立 CREATE
          </text>

          <text x="218" y="121" fill="#64748B" fontSize="8.5" fontFamily="sans-serif">
            機構 / 位置：維持「無機構 (No organization)」即可
          </text>
        </g>

        {/* Animated Click Ripple & Cursor */}
        <circle cx="192" cy="21" r="10" fill="none" stroke="#2563EB" strokeWidth="2" className="ow-s1-ripple" />
        <g className="ow-s1-cursor">
          <path
            d="M148 52 L148 68 L153 63.5 L157 70 L160 68.5 L156 62 L162 62 Z"
            fill="#1C1917"
            stroke="#FFFFFF"
            strokeWidth="1.2"
          />
        </g>
      </svg>
      <div className="ow-viz-caption">
        <span>
          <span className="ow-viz-live-dot" />
          點下方按鈕直達建立頁 → 命名 <code className="mono">{displayName}</code> → 按藍色「建立」
        </span>
        <span>約 20 秒</span>
      </div>
    </div>
  );
};

export const Step2ApisVisual: React.FC<{
  enabledMap: Record<string, boolean>;
}> = ({ enabledMap }) => {
  const items = [
    { key: 'drive', label: 'Drive', color: '#2563EB' },
    { key: 'calendar', label: 'Calendar', color: '#059669' },
    { key: 'slides', label: 'Slides', color: '#D97706' },
    { key: 'gemini', label: 'Gemini', color: '#7C3AED' },
  ];
  const doneCount = items.filter((i) => enabledMap[i.key]).length;

  return (
    <div className="ow-viz-stage">
      <svg
        className="ow-viz-svg"
        viewBox="0 0 560 132"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        role="img"
        aria-label="Google API Library 一鍵啟用 4 個 API 動畫示意圖"
      >
        <rect x="6" y="6" width="548" height="120" rx="10" fill="#FFFFFF" stroke="#DFD8CC" strokeWidth="1.2" />

        {/* Left: API Library Mockup */}
        <text x="24" y="30" fill="#64748B" fontSize="9" fontWeight="600" fontFamily="sans-serif">
          Google Cloud · API 與服務程式庫
        </text>
        <text x="24" y="50" fill="#0F172A" fontSize="13" fontWeight="700" fontFamily="sans-serif">
          Google Calendar / Drive API
        </text>
        <text x="24" y="66" fill="#64748B" fontSize="9.5" fontFamily="sans-serif">
          防止出現 403 SERVICE_DISABLED 錯誤
        </text>

        {/* Animated Blue ENABLE Button */}
        <g className="ow-s2-enable-btn">
          <rect x="24" y="79" width="108" height="28" rx="6" fill="#1A73E8" />
          <text x="78" y="97" textAnchor="middle" fill="#FFFFFF" fontSize="11" fontWeight="700" fontFamily="sans-serif">
            啟用 ENABLE
          </text>
        </g>

        {/* Click Ripple & Cursor */}
        <circle cx="96" cy="93" r="12" fill="none" stroke="#1A73E8" strokeWidth="2" className="ow-s2-ring" />
        <g className="ow-s2-cursor">
          <path
            d="M96 93 L96 109 L101 104.5 L105 111 L108 109.5 L104 103 L110 103 Z"
            fill="#1C1917"
            stroke="#FFFFFF"
            strokeWidth="1.2"
          />
        </g>

        {/* Divider */}
        <line x1="258" y1="20" x2="258" y2="112" stroke="#E5E0D5" strokeDasharray="3 3" />

        {/* Right: Live 4-API Status Matrix */}
        <text x="276" y="30" fill="#57534E" fontSize="9.5" fontWeight="700" fontFamily="sans-serif">
          本專案已啟用進度 ({doneCount}/4)
        </text>
        {items.map((it, idx) => {
          const col = idx % 2;
          const row = Math.floor(idx / 2);
          const x = 276 + col * 134;
          const y = 42 + row * 39;
          const on = Boolean(enabledMap[it.key]);
          return (
            <g key={it.key}>
              <rect
                x={x}
                y={y}
                width="124"
                height="31"
                rx="7"
                fill={on ? '#ECFDF5' : '#FAF7F2'}
                stroke={on ? '#A7F3D0' : '#E5E0D5'}
                strokeWidth="1.2"
              />
              <circle cx={x + 15} cy={y + 15.5} r="5" fill={on ? '#059669' : it.color} opacity={on ? 1 : 0.45} />
              <text x={x + 27} y={y + 19} fill="#1C1917" fontSize="10.5" fontWeight="700" fontFamily="sans-serif">
                {it.label}
              </text>
              <text
                x={x + 114}
                y={y + 19}
                textAnchor="end"
                fill={on ? '#059669' : '#8C857B'}
                fontSize="9.5"
                fontWeight="700"
                fontFamily="sans-serif"
              >
                {on ? '已啟用 ✓' : '待啟用'}
              </text>
            </g>
          );
        })}
      </svg>
      <div className="ow-viz-caption">
        <span>
          <span className="ow-viz-live-dot" />
          逐一點擊下方 4 張卡片的直達連結 → 進入後點藍色「啟用」→ 回來勾選完成
        </span>
        <span>全部免費額度</span>
      </div>
    </div>
  );
};

export const Step3ConsentVisual: React.FC = () => {
  return (
    <div className="ow-viz-stage">
      <svg
        className="ow-viz-svg"
        viewBox="0 0 560 128"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        role="img"
        aria-label="Google Auth Platform 品牌設定、目標對象與測試使用者 3 步動畫示意圖"
      >
        <rect x="6" y="6" width="548" height="116" rx="10" fill="#FFFFFF" stroke="#DFD8CC" strokeWidth="1.2" />

        {/* Step A: Branding */}
        <g className="ow-s3-beat1">
          <rect x="20" y="20" width="160" height="88" rx="8" fill="#FAF7F2" stroke="#A04A2A" strokeWidth="1.6" />
          <rect x="30" y="30" width="52" height="16" rx="4" fill="#A04A2A" />
          <text x="56" y="41" textAnchor="middle" fill="#FFFFFF" fontSize="8.8" fontWeight="700" fontFamily="sans-serif">
            1. 品牌設定
          </text>
          <text x="30" y="63" fill="#1C1917" fontSize="10.5" fontWeight="700" fontFamily="sans-serif">
            應用程式名稱
          </text>
          <rect x="30" y="70" width="140" height="24" rx="5" fill="#FFFFFF" stroke="#D4CDC0" />
          <text x="39" y="85.5" fill="#1C1917" fontSize="10" fontWeight="600" fontFamily="monospace">
            nina-sui
          </text>
        </g>

        {/* Arrow 1 */}
        <path d="M185 64 L196 64" stroke="#A04A2A" strokeWidth="1.8" strokeLinecap="round" />
        <path d="M193 60 L198 64 L193 68" stroke="#A04A2A" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />

        {/* Step B: Audience External */}
        <g className="ow-s3-beat2">
          <rect x="202" y="20" width="160" height="88" rx="8" fill="#EFF6FF" stroke="#2563EB" strokeWidth="1.6" />
          <rect x="212" y="30" width="60" height="16" rx="4" fill="#2563EB" />
          <text x="242" y="41" textAnchor="middle" fill="#FFFFFF" fontSize="8.8" fontWeight="700" fontFamily="sans-serif">
            2. 目標對象
          </text>
          <text x="212" y="63" fill="#0F172A" fontSize="10.5" fontWeight="700" fontFamily="sans-serif">
            選擇 External（外部）
          </text>
          <circle cx="220" cy="82" r="5" fill="#2563EB" />
          <circle cx="220" cy="82" r="2" fill="#FFFFFF" />
          <text x="231" y="85.5" fill="#1E40AF" fontSize="9.8" fontWeight="600" fontFamily="sans-serif">
            任何個人 Gmail 皆可登入
          </text>
        </g>

        {/* Arrow 2 */}
        <path d="M367 64 L378 64" stroke="#2563EB" strokeWidth="1.8" strokeLinecap="round" />
        <path d="M375 60 L380 64 L375 68" stroke="#2563EB" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />

        {/* Step C: Test Users / Publish */}
        <g className="ow-s3-beat3">
          <rect x="384" y="20" width="156" height="88" rx="8" fill="#ECFDF5" stroke="#059669" strokeWidth="1.6" />
          <rect x="394" y="30" width="68" height="16" rx="4" fill="#059669" />
          <text x="428" y="41" textAnchor="middle" fill="#FFFFFF" fontSize="8.8" fontWeight="700" fontFamily="sans-serif">
            3. 測試使用者
          </text>
          <text x="394" y="63" fill="#064E3B" fontSize="10.5" fontWeight="700" fontFamily="sans-serif">
            + ADD USERS
          </text>
          <rect x="394" y="70" width="136" height="24" rx="5" fill="#FFFFFF" stroke="#A7F3D0" />
          <text x="402" y="85.5" fill="#059669" fontSize="9.2" fontWeight="600" fontFamily="monospace">
            your@gmail.com
          </text>
        </g>
      </svg>
      <div className="ow-viz-caption">
        <span>
          <span className="ow-viz-live-dot" />
          三拍重點：Branding 填名稱 → Audience 選「外部」→ 加入自己的 Gmail（或發布）
        </span>
        <span>避開 403 access_denied</span>
      </div>
    </div>
  );
};

export const Step4ClientVisual: React.FC<{ redirectUri: string }> = ({ redirectUri }) => {
  const shownUri =
    redirectUri.length > 46 ? `${redirectUri.slice(0, 43)}...` : redirectUri;
  return (
    <div className="ow-viz-stage">
      <svg
        className="ow-viz-svg"
        viewBox="0 0 560 138"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        role="img"
        aria-label="建立 OAuth 2.0 網頁應用程式並貼上 Redirect URI 動畫示意圖"
      >
        <rect x="6" y="6" width="548" height="126" rx="10" fill="#FFFFFF" stroke="#DFD8CC" strokeWidth="1.2" />

        {/* Left: Application Type */}
        <text x="22" y="28" fill="#64748B" fontSize="9" fontWeight="700" fontFamily="sans-serif">
          建立 OAuth 用戶端 ID
        </text>
        <text x="22" y="46" fill="#475569" fontSize="8.8" fontFamily="sans-serif">
          應用程式類型 *
        </text>
        <rect x="22" y="52" width="156" height="26" rx="5" fill="#F8FAFC" stroke="#CBD5E1" />
        <text x="32" y="68.5" fill="#0F172A" fontSize="10" fontWeight="700" fontFamily="sans-serif">
          網頁應用程式 (Web) ▾
        </text>

        <text x="22" y="94" fill="#475569" fontSize="8.8" fontFamily="sans-serif">
          名稱
        </text>
        <rect x="22" y="100" width="156" height="22" rx="5" fill="#F8FAFC" stroke="#CBD5E1" />
        <text x="32" y="114.5" fill="#334155" fontSize="9.5" fontFamily="monospace">
          nina-sui-local
        </text>

        {/* Animated dashed connector */}
        <path d="M184 65 L212 65" stroke="#2563EB" strokeWidth="1.8" className="ow-s4-flow" />

        {/* Right: Authorized Redirect URIs Live Preview */}
        <rect x="216" y="18" width="324" height="104" rx="8" fill="#FAF7F2" stroke="#BFDBFE" strokeWidth="1.3" />
        <text x="230" y="37" fill="#1D4ED8" fontSize="10" fontWeight="700" fontFamily="sans-serif">
          已授權的重新導向 URI (Authorized redirect URIs)
        </text>
        <text x="230" y="51" fill="#64748B" fontSize="8.8" fontFamily="sans-serif">
          點「+ 新增 URI」並逐字貼上您目前的本機網址：
        </text>

        {/* Live Glowing Input showing user's exact Redirect URI */}
        <rect x="230" y="60" width="296" height="28" rx="6" strokeWidth="1.6" className="ow-s4-paste-glow" />
        <text x="240" y="77.5" fill="#1E3A8A" fontSize="9.5" fontWeight="700" fontFamily="monospace">
          {shownUri}
        </text>

        {/* Create Pill */}
        <rect x="444" y="96" width="82" height="20" rx="5" fill="#1A73E8" />
        <text x="485" y="109.5" textAnchor="middle" fill="#FFFFFF" fontSize="9.5" fontWeight="700" fontFamily="sans-serif">
          建立 → 複製憑證
        </text>
        <text x="230" y="109.5" fill="#059669" fontSize="9" fontWeight="600" fontFamily="sans-serif">
          ✓ 不可多餘斜線或空格
        </text>
      </svg>
      <div className="ow-viz-caption">
        <span>
          <span className="ow-viz-live-dot" />
          上圖已即時同步您本機的 Callback 網址，直接用下方按鈕一鍵複製貼上
        </span>
        <span>避開 400 redirect_uri_mismatch</span>
      </div>
    </div>
  );
};

export const Step5ConnectVisual: React.FC<{
  clientIdValid: boolean;
  signedIn: boolean;
  projectNumber: string | null;
}> = ({ clientIdValid, signedIn, projectNumber }) => {
  const flowColor = signedIn ? '#059669' : clientIdValid ? '#2563EB' : '#A04A2A';
  const statusText = signedIn
    ? '已連線授權 ✓'
    : clientIdValid
      ? '憑證格式正確 · 可登入'
      : '等待貼上 Client ID';

  return (
    <div className="ow-viz-stage">
      <svg
        className="ow-viz-svg"
        viewBox="0 0 560 106"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        role="img"
        aria-label="nina-sui 與 Google OAuth 2.0 PKCE 加密連線狀態圖"
      >
        <rect x="6" y="6" width="548" height="94" rx="10" fill="#FFFFFF" stroke="#DFD8CC" strokeWidth="1.2" />

        {/* Left Node: nina-sui local */}
        <rect x="22" y="22" width="132" height="62" rx="9" fill="#FAF7F2" stroke="#D4CDC0" strokeWidth="1.3" />
        <text x="88" y="47" textAnchor="middle" fill="#1C1917" fontSize="11.5" fontWeight="700" fontFamily="sans-serif">
          nina-sui 本機
        </text>
        <text x="88" y="65" textAnchor="middle" fill="#8C857B" fontSize="9" fontFamily="monospace">
          localhost:4173
        </text>

        {/* Flow Line Left -> Center */}
        <line x1="158" y1="47" x2="232" y2="47" stroke={flowColor} strokeWidth="2.2" className="ow-s5-flow" />
        <line x1="158" y1="59" x2="232" y2="59" stroke={flowColor} strokeWidth="1.6" opacity="0.55" className="ow-s5-flow-rev" />

        {/* Center Shield: PKCE S256 */}
        <g className="ow-s5-shield">
          <rect
            x="236"
            y="24"
            width="88"
            height="58"
            rx="10"
            fill={signedIn ? '#ECFDF5' : clientIdValid ? '#EFF6FF' : '#FFFBEB'}
            stroke={flowColor}
            strokeWidth="1.6"
          />
          <text x="280" y="48" textAnchor="middle" fill={flowColor} fontSize="10.5" fontWeight="700" fontFamily="sans-serif">
            PKCE S256
          </text>
          <text x="280" y="65" textAnchor="middle" fill="#57534E" fontSize="8.8" fontFamily="sans-serif">
            {projectNumber ? `#${projectNumber}` : 'OAuth 2.0'}
          </text>
        </g>

        {/* Flow Line Center -> Right */}
        <line x1="328" y1="47" x2="402" y2="47" stroke={flowColor} strokeWidth="2.2" className="ow-s5-flow" />
        <line x1="328" y1="59" x2="402" y2="59" stroke={flowColor} strokeWidth="1.6" opacity="0.55" className="ow-s5-flow-rev" />

        {/* Right Node: Google Account */}
        <rect
          x="406"
          y="22"
          width="132"
          height="62"
          rx="9"
          fill={signedIn ? '#ECFDF5' : '#F8FAFC'}
          stroke={signedIn ? '#A7F3D0' : '#CBD5E1'}
          strokeWidth="1.3"
        />
        <text x="472" y="47" textAnchor="middle" fill="#0F172A" fontSize="11.5" fontWeight="700" fontFamily="sans-serif">
          Google OAuth
        </text>
        <text x="472" y="65" textAnchor="middle" fill={flowColor} fontSize="9.2" fontWeight="700" fontFamily="sans-serif">
          {statusText}
        </text>
      </svg>
    </div>
  );
};
