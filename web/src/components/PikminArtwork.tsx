import React, { useEffect, useState } from 'react';
import eventSecretCavesImg from '../assets/pikmin/event-secret-caves.jpg';
import flowerWoodSorrelImg from '../assets/pikmin/flower-wood-sorrel.jpg';
import mushroomBizarreImg from '../assets/pikmin/mushroom-bizarre.jpg';
import pikminHandbellImg from '../assets/pikmin/pikmin-handbell.jpg';
import pikminOrnamentsImg from '../assets/pikmin/pikmin-ornaments.jpg';
import pikminSquadImg from '../assets/pikmin/pikmin-squad.jpg';

/* =========================================================
   0. Bundled Pikmin Image Resolver (Immune to missing public/)
   ========================================================= */
export const PIKMIN_BUNDLED_IMAGES: Record<string, string> = {
  'event-secret-caves.jpg': eventSecretCavesImg,
  'flower-wood-sorrel.jpg': flowerWoodSorrelImg,
  'mushroom-bizarre.jpg': mushroomBizarreImg,
  'pikmin-handbell.jpg': pikminHandbellImg,
  'pikmin-ornaments.jpg': pikminOrnamentsImg,
  'pikmin-squad.jpg': pikminSquadImg,
};

export function resolvePikminImage(rawUrl?: string | null): string | undefined {
  if (!rawUrl) return undefined;
  const trimmed = rawUrl.trim();
  if (!trimmed) return undefined;
  if (/^(https?:|data:|blob:)/i.test(trimmed)) return trimmed;
  const normalized = trimmed.replace(/^\/+/, '').replace(/^pikmin\//, '');
  if (PIKMIN_BUNDLED_IMAGES[normalized]) {
    return PIKMIN_BUNDLED_IMAGES[normalized];
  }
  return trimmed;
}

/* =========================================================
   1. Seasonal Flower Botanical SVG Artwork (6 Flowers)
   ========================================================= */
export const SeasonalFlowerArt: React.FC<{ artKey: string; size?: number }> = ({
  artKey,
  size = 44,
}) => {
  switch (artKey) {
    case 'wood-sorrel':
      return (
        <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
          <rect width="64" height="64" rx="14" fill="#ecfdf5" />
          {/* Shamrock leaves */}
          <circle cx="24" cy="44" r="9" fill="#4ade80" />
          <circle cx="40" cy="44" r="9" fill="#22c55e" />
          <circle cx="32" cy="50" r="8" fill="#16a34a" />
          {/* 5-petal Wood Sorrel */}
          <g transform="translate(32 28)">
            <ellipse cx="0" cy="-12" rx="6.5" ry="9" fill="#ffffff" stroke="#e2e8f0" strokeWidth="1" />
            <ellipse cx="11.4" cy="-3.7" rx="6.5" ry="9" transform="rotate(72 11.4 -3.7)" fill="#fde047" />
            <ellipse cx="7" cy="9.7" rx="6.5" ry="9" transform="rotate(144 7 9.7)" fill="#fb7185" />
            <ellipse cx="-7" cy="9.7" rx="6.5" ry="9" transform="rotate(216 -7 9.7)" fill="#60a5fa" />
            <ellipse cx="-11.4" cy="-3.7" rx="6.5" ry="9" transform="rotate(288 -11.4 -3.7)" fill="#f8fafc" stroke="#e2e8f0" strokeWidth="1" />
            <circle cx="0" cy="0" r="5" fill="#facc15" />
          </g>
        </svg>
      );
    case 'poinsettia':
      return (
        <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
          <rect width="64" height="64" rx="14" fill="#fef2f2" />
          <g transform="translate(32 32)">
            {[0, 60, 120, 180, 240, 300].map((deg) => (
              <path
                key={deg}
                d="M0 -4 Q8 -12 0 -24 Q-8 -12 0 -4 Z"
                fill={deg % 120 === 0 ? '#dc2626' : '#ef4444'}
                transform={`rotate(${deg})`}
              />
            ))}
            {[30, 90, 150, 210, 270, 330].map((deg) => (
              <path
                key={deg}
                d="M0 -4 Q5 -10 0 -17 Q-5 -10 0 -4 Z"
                fill="#16a34a"
                opacity="0.7"
                transform={`rotate(${deg})`}
              />
            ))}
            <circle cx="0" cy="0" r="4.5" fill="#facc15" />
            <circle cx="-2" cy="-1.5" r="1.4" fill="#ca8a04" />
            <circle cx="2" cy="1.2" r="1.4" fill="#ca8a04" />
          </g>
        </svg>
      );
    case 'snowdrop':
      return (
        <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
          <rect width="64" height="64" rx="14" fill="#f0f9ff" />
          <path d="M22 52 Q24 22 36 18 Q42 16 40 26" fill="none" stroke="#16a34a" strokeWidth="3" strokeLinecap="round" />
          <path d="M26 52 Q36 44 46 48" fill="none" stroke="#22c55e" strokeWidth="3" strokeLinecap="round" />
          <ellipse cx="40" cy="27" rx="4" ry="3" fill="#15803d" />
          {/* Drooping white petals */}
          <path d="M40 29 C32 33 28 42 33 48 C37 45 39 38 40 31 Z" fill="#ffffff" stroke="#cbd5e1" strokeWidth="1" />
          <path d="M40 29 C48 33 51 42 46 48 C42 45 41 38 40 31 Z" fill="#ffffff" stroke="#cbd5e1" strokeWidth="1" />
          <path d="M40 30 C36 37 36 44 40 46 C44 44 44 37 40 30 Z" fill="#f8fafc" stroke="#cbd5e1" strokeWidth="1" />
          <path d="M38 42 Q40 45 42 42" fill="none" stroke="#22c55e" strokeWidth="2" strokeLinecap="round" />
        </svg>
      );
    case 'salvia':
      return (
        <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
          <rect width="64" height="64" rx="14" fill="#f5f3ff" />
          <path d="M32 54 L32 14" stroke="#15803d" strokeWidth="3" strokeLinecap="round" />
          {[16, 23, 30, 37, 44].map((y, idx) => (
            <g key={y}>
              <ellipse cx={26 - (idx % 2)} cy={y} rx="5.5" ry="3.6" fill="#7c3aed" transform={`rotate(-18 26 ${y})`} />
              <ellipse cx={38 + (idx % 2)} cy={y + 2} rx="5.5" ry="3.6" fill="#8b5cf6" transform={`rotate(18 38 ${y + 2})`} />
            </g>
          ))}
          <ellipse cx="32" cy="12" rx="4" ry="5" fill="#6d28d9" />
        </svg>
      );
    case 'primrose':
      return (
        <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
          <rect width="64" height="64" rx="14" fill="#fdf2f8" />
          <g transform="translate(32 32)">
            {[0, 72, 144, 216, 288].map((deg) => (
              <path
                key={deg}
                d="M0 -4 C9 -8 12 -20 3 -21 C0 -18 0 -18 -3 -21 C-12 -20 -9 -8 0 -4 Z"
                fill="#f472b6"
                transform={`rotate(${deg})`}
              />
            ))}
            <circle cx="0" cy="0" r="7" fill="#fde047" />
            <circle cx="0" cy="0" r="3" fill="#f59e0b" />
          </g>
        </svg>
      );
    case 'geranium':
    default:
      return (
        <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
          <rect width="64" height="64" rx="14" fill="#fff1f2" />
          <path d="M32 54 L32 34" stroke="#16a34a" strokeWidth="3.2" strokeLinecap="round" />
          <circle cx="24" cy="46" r="7" fill="#22c55e" />
          <circle cx="40" cy="47" r="6.5" fill="#4ade80" />
          {[
            [32, 22, '#e11d48'],
            [23, 27, '#fb7185'],
            [41, 27, '#f43f5e'],
            [27, 34, '#e11d48'],
            [37, 34, '#fb7185'],
            [32, 29, '#fda4af'],
          ].map(([cx, cy, fill], i) => (
            <g key={i}>
              <circle cx={cx as number} cy={cy as number} r="7.5" fill={fill as string} />
              <circle cx={cx as number} cy={cy as number} r="2" fill="#fef08a" />
            </g>
          ))}
        </svg>
      );
  }
};

/* =========================================================
   2. 8 Pikmin Color Type SVG Icons (For Base Attack Power)
   ========================================================= */
export type PikminTypeKey =
  | 'purple'
  | 'rock'
  | 'red'
  | 'yellow'
  | 'blue'
  | 'white'
  | 'winged'
  | 'ice';

export const PikminColorArt: React.FC<{ kind: PikminTypeKey; size?: number }> = ({
  kind,
  size = 42,
}) => {
  const palette: Record<PikminTypeKey, { bg: string; body: string; stroke: string; flower: string }> = {
    purple: { bg: '#f5f3ff', body: '#7c3aed', stroke: '#5b21b6', flower: '#f472b6' },
    rock: { bg: '#f1f5f9', body: '#475569', stroke: '#334155', flower: '#a78bfa' },
    red: { bg: '#fef2f2', body: '#ef4444', stroke: '#b91c1c', flower: '#ffffff' },
    yellow: { bg: '#fefce8', body: '#facc15', stroke: '#ca8a04', flower: '#ffffff' },
    blue: { bg: '#eff6ff', body: '#3b82f6', stroke: '#1d4ed8', flower: '#ffffff' },
    white: { bg: '#f8fafc', body: '#ffffff', stroke: '#94a3b8', flower: '#f472b6' },
    winged: { bg: '#fdf2f8', body: '#f472b6', stroke: '#db2777', flower: '#fef08a' },
    ice: { bg: '#ecfeff', body: '#38bdf8', stroke: '#0284c7', flower: '#fde047' },
  };
  const c = palette[kind];

  return (
    <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      <rect width="64" height="64" rx="14" fill={c.bg} />
      {/* Stem + mini blossom */}
      <path d="M32 24 C32 14 37 11 41 12" fill="none" stroke="#16a34a" strokeWidth="2.6" strokeLinecap="round" />
      <circle cx="43" cy="12" r="4.5" fill={c.flower} stroke="#e2e8f0" strokeWidth="1" />
      <circle cx="43" cy="12" r="1.8" fill="#facc15" />

      {/* Yellow big ears */}
      {kind === 'yellow' && (
        <>
          <polygon points="22,30 13,22 18,36" fill={c.body} stroke={c.stroke} strokeWidth="1.4" />
          <polygon points="42,30 51,22 46,36" fill={c.body} stroke={c.stroke} strokeWidth="1.4" />
        </>
      )}
      {/* Winged wings */}
      {kind === 'winged' && (
        <>
          <ellipse cx="18" cy="34" rx="8" ry="4.5" fill="#bae6fd" opacity="0.85" transform="rotate(-24 18 34)" />
          <ellipse cx="46" cy="34" rx="8" ry="4.5" fill="#bae6fd" opacity="0.85" transform="rotate(24 46 34)" />
        </>
      )}
      {/* Purple whiskers */}
      {kind === 'purple' && (
        <>
          <path d="M24 25 L19 19 M27 24 L24 17 M37 24 L40 17 M40 25 L45 19" stroke="#4c1d95" strokeWidth="1.8" strokeLinecap="round" />
        </>
      )}

      {/* Body silhouette */}
      {kind === 'rock' ? (
        <polygon
          points="32,22 47,29 45,48 32,54 19,48 17,29"
          fill={c.body}
          stroke={c.stroke}
          strokeWidth="1.8"
        />
      ) : kind === 'ice' ? (
        <polygon
          points="32,22 45,30 43,48 32,53 21,48 19,30"
          fill={c.body}
          stroke={c.stroke}
          strokeWidth="1.8"
        />
      ) : kind === 'purple' ? (
        <ellipse cx="32" cy="40" rx="15" ry="15" fill={c.body} stroke={c.stroke} strokeWidth="1.6" />
      ) : kind === 'white' ? (
        <ellipse cx="32" cy="40" rx="10" ry="12" fill={c.body} stroke={c.stroke} strokeWidth="1.6" />
      ) : (
        <ellipse cx="32" cy="40" rx="12" ry="14" fill={c.body} stroke={c.stroke} strokeWidth="1.5" />
      )}

      {/* Eyes */}
      <circle cx="27" cy="35" r={kind === 'white' ? 3.5 : 3.2} fill={kind === 'white' ? '#ef4444' : '#ffffff'} />
      <circle cx="37" cy="35" r={kind === 'white' ? 3.5 : 3.2} fill={kind === 'white' ? '#ef4444' : '#ffffff'} />
      {kind !== 'white' && (
        <>
          <circle cx="27.5" cy="35" r="1.5" fill={kind === 'winged' ? '#0284c7' : '#0f172a'} />
          <circle cx="37.5" cy="35" r="1.5" fill={kind === 'winged' ? '#0284c7' : '#0f172a'} />
        </>
      )}
      {/* Red nose / Blue smile */}
      {kind === 'red' && <polygon points="32,37 32,42 39,40" fill="#dc2626" />}
      {kind === 'blue' && (
        <path d="M28 42 Q32 46 36 42" fill="none" stroke="#eff6ff" strokeWidth="2" strokeLinecap="round" />
      )}
    </svg>
  );
};

/* =========================================================
   3. Top 10 Permanent Decor & Monthly Boost SVG Badges
   ========================================================= */
export const DecorBadgeArt: React.FC<{
  artKey?: string;
  imageUrl?: string | null;
  alt: string;
  size?: number;
}> = ({ artKey = 'christmas', imageUrl, alt, size = 52 }) => {
  const [imgFailed, setImgFailed] = useState(false);
  const resolved = resolvePikminImage(imageUrl);

  useEffect(() => {
    setImgFailed(false);
  }, [resolved]);

  if (resolved && !imgFailed) {
    return (
      <img
        src={resolved}
        alt={alt}
        className="pikmin-decor-thumb-img"
        style={{ width: size, height: size }}
        loading="lazy"
        onError={() => setImgFailed(true)}
      />
    );
  }

  const renderSvg = () => {
    switch (artKey) {
      case 'halloween':
        return (
          <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
            <rect width="64" height="64" rx="14" fill="#fff7ed" />
            <path d="M32 14 L35 21 L29 21 Z" fill="#15803d" />
            <ellipse cx="32" cy="37" rx="19" ry="15" fill="#f97316" />
            <ellipse cx="32" cy="37" rx="10" ry="15" fill="#fb923c" />
            <polygon points="23,34 27,31 28,36" fill="#fef08a" />
            <polygon points="41,34 37,31 36,36" fill="#fef08a" />
            <path d="M23 42 Q32 48 41 42 L38 45 L35 43 L32 46 L29 43 L26 45 Z" fill="#fef08a" />
          </svg>
        );
      case 'lunar-new-year':
        return (
          <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
            <rect width="64" height="64" rx="14" fill="#fef2f2" />
            <line x1="32" y1="10" x2="32" y2="17" stroke="#ca8a04" strokeWidth="2.5" />
            <rect x="25" y="16" width="14" height="4" rx="2" fill="#eab308" />
            <ellipse cx="32" cy="33" rx="16" ry="14" fill="#dc2626" />
            <ellipse cx="32" cy="33" rx="8" ry="14" fill="none" stroke="#facc15" strokeWidth="1.6" />
            <rect x="25" y="46" width="14" height="4" rx="2" fill="#eab308" />
            <path d="M29 50 L28 57 M32 50 L32 58 M35 50 L36 57" stroke="#ef4444" strokeWidth="2" strokeLinecap="round" />
          </svg>
        );
      case 'anniversary':
        return (
          <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
            <rect width="64" height="64" rx="14" fill="#fdf2f8" />
            <polygon points="20,38 44,38 40,54 24,54" fill="#f59e0b" />
            <path d="M18 38 C18 26 46 26 46 38 Z" fill="#f472b6" />
            <circle cx="26" cy="31" r="2.2" fill="#fef08a" />
            <circle cx="38" cy="32" r="2.2" fill="#93c5fd" />
            <rect x="30" y="18" width="4" height="10" rx="1" fill="#ffffff" stroke="#e2e8f0" />
            <path d="M32 10 Q36 15 32 18 Q28 15 32 10 Z" fill="#f97316" />
          </svg>
        );
      case 'hanafuda':
        return (
          <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
            <rect width="64" height="64" rx="14" fill="#fffbeb" />
            <rect x="17" y="10" width="30" height="44" rx="4" fill="#1e293b" />
            <rect x="20" y="13" width="24" height="38" rx="2" fill="#fef3c7" />
            <circle cx="32" cy="24" r="7" fill="#dc2626" />
            <path d="M20 42 Q32 32 44 42 L44 51 L20 51 Z" fill="#15803d" />
            <circle cx="27" cy="44" r="2" fill="#f472b6" />
            <circle cx="36" cy="45" r="2" fill="#f472b6" />
          </svg>
        );
      case 'mahjong':
        return (
          <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
            <rect width="64" height="64" rx="14" fill="#ecfdf5" />
            <rect x="17" y="10" width="30" height="44" rx="6" fill="#059669" />
            <rect x="17" y="10" width="26" height="41" rx="5" fill="#ffffff" stroke="#cbd5e1" strokeWidth="1.5" />
            <circle cx="30" cy="24" r="5" fill="#dc2626" />
            <circle cx="30" cy="24" r="2" fill="#fef08a" />
            <circle cx="25" cy="38" r="3.5" fill="#2563eb" />
            <circle cx="35" cy="38" r="3.5" fill="#16a34a" />
          </svg>
        );
      case 'easter':
        return (
          <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
            <rect width="64" height="64" rx="14" fill="#faf5ff" />
            <ellipse cx="26" cy="18" rx="4.5" ry="10" fill="#f472b6" transform="rotate(-14 26 18)" />
            <ellipse cx="38" cy="18" rx="4.5" ry="10" fill="#f472b6" transform="rotate(14 38 18)" />
            <ellipse cx="32" cy="39" rx="14" ry="17" fill="#fde047" />
            <path d="M19 36 L24 32 L29 36 L35 32 L40 36 L45 32" fill="none" stroke="#a855f7" strokeWidth="3" strokeLinecap="round" />
            <circle cx="27" cy="45" r="2.5" fill="#38bdf8" />
            <circle cx="37" cy="45" r="2.5" fill="#fb7185" />
          </svg>
        );
      case 'ice-cream':
        return (
          <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
            <rect width="64" height="64" rx="14" fill="#eff6ff" />
            <polygon points="22,34 42,34 32,55" fill="#d97706" />
            <circle cx="26" cy="28" r="9" fill="#fb7185" />
            <circle cx="38" cy="28" r="9" fill="#67e8f9" />
            <circle cx="32" cy="20" r="9" fill="#fef08a" />
            <circle cx="32" cy="11" r="3.2" fill="#dc2626" />
          </svg>
        );
      case 'puzzle':
        return (
          <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
            <rect width="64" height="64" rx="14" fill="#f0fdf4" />
            <path
              d="M18 22 H27 C27 16 37 16 37 22 H46 V31 C52 31 52 41 46 41 V48 H18 V41 C24 41 24 31 18 31 Z"
              fill="#3b82f6"
            />
            <circle cx="32" cy="35" r="5" fill="#fde047" />
          </svg>
        );
      case 'rotation':
        return (
          <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
            <rect width="64" height="64" rx="14" fill="#f8fafc" />
            {/* Chess crown / sneaker star */}
            <path d="M18 44 L22 24 L32 32 L42 24 L46 44 Z" fill="#6366f1" />
            <rect x="18" y="45" width="28" height="6" rx="3" fill="#4f46e5" />
            <circle cx="22" cy="21" r="3" fill="#facc15" />
            <circle cx="32" cy="18" r="3.5" fill="#facc15" />
            <circle cx="42" cy="21" r="3" fill="#facc15" />
          </svg>
        );
      case 'handbell':
        return (
          <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
            <rect width="64" height="64" rx="14" fill="#fefce8" />
            <rect x="29" y="11" width="6" height="12" rx="3" fill="#dc2626" />
            <path d="M22 44 C22 26 26 22 32 22 C38 22 42 26 42 44 L47 48 H17 Z" fill="#facc15" stroke="#ca8a04" strokeWidth="1.5" />
            <circle cx="32" cy="50" r="4" fill="#ca8a04" />
          </svg>
        );
      case 'christmas':
      case 'ball-ornament':
      default:
        return (
          <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
            <rect width="64" height="64" rx="14" fill="#fef2f2" />
            <rect x="27" y="13" width="10" height="6" rx="2" fill="#eab308" />
            <circle cx="32" cy="36" r="17" fill="#dc2626" />
            <path d="M16 36 Q32 28 48 36" fill="none" stroke="#fde047" strokeWidth="3.5" />
            <circle cx="25" cy="28" r="3" fill="#ffffff" opacity="0.55" />
          </svg>
        );
    }
  };

  return <div className="pikmin-decor-svg-wrap">{renderSvg()}</div>;
};

/* =========================================================
   4. Beginner-Friendly 6-Stage Pikmin Head Flower Guide
   ========================================================= */
const HEAD_STAGES = [
  {
    id: 'bare',
    step: '1',
    name: '光頭',
    power: '+0',
    desc: '連採 6 次花瓣後變光頭，無法再餵花蜜（等隔天或走路復原）',
    accent: '#94a3b8',
  },
  {
    id: 'leaf',
    step: '2',
    name: '葉子',
    power: '+1',
    desc: '每天預設狀態，打蘑菇加成最低',
    accent: '#22c55e',
  },
  {
    id: 'bud',
    step: '3',
    name: '花苞',
    power: '+2',
    desc: '走 1500 步或餵 1 顆白花蜜變花苞；此時餵稀花拿 2 倍花瓣！',
    accent: '#84cc16',
  },
  {
    id: 'basic',
    step: '4',
    name: '普通花',
    power: '+3',
    desc: '餵食紅／黃／藍／白一般花蜜開出的基本小花',
    accent: '#3b82f6',
  },
  {
    id: 'seasonal',
    step: '5',
    name: '季節花',
    power: '+4',
    desc: '餵食當季花蜜（聖誕紅、雪花蓮、報春花等）',
    accent: '#8b5cf6',
  },
  {
    id: 'monthly',
    step: '6',
    name: '本月主花（酢漿草）',
    power: '+5 MAX',
    desc: '出征前先餵 1 顆酢漿草花蜜，全隊 40 隻最高多 +200！',
    accent: '#dc2626',
    highlight: true,
  },
] as const;

const HeadStageIcon: React.FC<{ id: (typeof HEAD_STAGES)[number]['id'] }> = ({ id }) => (
  <svg width="52" height="52" viewBox="0 0 56 56" aria-hidden="true">
    <rect width="56" height="56" rx="12" fill={id === 'monthly' ? '#fef2f2' : '#f8fafc'} />
    {/* Cute Pikmin head silhouette */}
    <ellipse cx="28" cy="43" rx="11" ry="9" fill="#ef4444" />
    <circle cx="24" cy="42" r="2.3" fill="#ffffff" />
    <circle cx="32" cy="42" r="2.3" fill="#ffffff" />
    <circle cx="24.4" cy="42" r="1.1" fill="#0f172a" />
    <circle cx="32.4" cy="42" r="1.1" fill="#0f172a" />
    {/* Stem */}
    <path d="M28 34 C28 24 28 20 31 16" fill="none" stroke="#16a34a" strokeWidth="2.6" strokeLinecap="round" />
    {id === 'bare' && <circle cx="31" cy="16" r="2" fill="#94a3b8" />}
    {id === 'leaf' && (
      <path d="M31 16 Q41 10 43 18 Q35 23 31 16 Z" fill="#22c55e" />
    )}
    {id === 'bud' && (
      <g>
        <ellipse cx="33" cy="14" rx="5.5" ry="7" fill="#ffffff" stroke="#84cc16" strokeWidth="1.5" transform="rotate(18 33 14)" />
        <path d="M29 19 Q33 16 37 19" fill="none" stroke="#16a34a" strokeWidth="2" />
      </g>
    )}
    {id === 'basic' && (
      <g transform="translate(32 14)">
        {[0, 72, 144, 216, 288].map((d) => (
          <circle key={d} cx="0" cy="-6" r="4" fill="#ffffff" stroke="#cbd5e1" transform={`rotate(${d})`} />
        ))}
        <circle cx="0" cy="0" r="3" fill="#facc15" />
      </g>
    )}
    {id === 'seasonal' && (
      <g transform="translate(32 14)">
        {[0, 60, 120, 180, 240, 300].map((d) => (
          <ellipse key={d} cx="0" cy="-6.5" rx="3" ry="5" fill="#a855f7" transform={`rotate(${d})`} />
        ))}
        <circle cx="0" cy="0" r="3" fill="#fde047" />
      </g>
    )}
    {id === 'monthly' && (
      <g transform="translate(32 14)">
        {[0, 72, 144, 216, 288].map((d, idx) => (
          <ellipse
            key={d}
            cx="0"
            cy="-7"
            rx="3.8"
            ry="5.5"
            fill={idx % 2 === 0 ? '#fb7185' : '#fde047'}
            transform={`rotate(${d})`}
          />
        ))}
        <circle cx="0" cy="0" r="3.4" fill="#f59e0b" />
        <circle cx="11" cy="-8" r="2" fill="#f59e0b" />
        <circle cx="-11" cy="-6" r="1.6" fill="#dc2626" />
      </g>
    )}
  </svg>
);

export const HeadFlowerStageGuide: React.FC = () => (
  <div className="pikmin-head-guide">
    <div className="pikmin-head-guide-intro">
      <strong>什麼是「頭頂花朵狀態」？</strong>
      <span>
        每隻皮克敏頭頂的小莖會隨走路與餵花蜜進化。派去打蘑菇的那一瞬間，頭頂開著什麼花就會直接加攻擊力——
        <strong>出征前先餵「本月主花（酢漿草）」最划算！</strong>
      </span>
    </div>
    <div className="pikmin-head-stages-grid">
      {HEAD_STAGES.map((st) => (
        <div
          key={st.id}
          className={`pikmin-head-stage-card ${'highlight' in st && st.highlight ? 'is-best' : ''}`}
        >
          <div className="pikmin-head-stage-top">
            <span className="pikmin-head-step">#{st.step}</span>
            <span
              className="pikmin-head-power"
              style={{ color: st.accent, borderColor: `${st.accent}44`, background: `${st.accent}14` }}
            >
              {st.power}
            </span>
          </div>
          <HeadStageIcon id={st.id} />
          <strong className="pikmin-head-name">{st.name}</strong>
          <p className="pikmin-head-desc">{st.desc}</p>
        </div>
      ))}
    </div>
  </div>
);

/* =========================================================
   5. Interactive Animated Flower Planting Simulators (3)
   ========================================================= */
export const FlowerPlantingAnimator: React.FC = () => {
  const [playing, setPlaying] = useState(true);
  const [tick, setTick] = useState(0);
  const [squadMode, setSquadMode] = useState<'40' | '10'>('40');
  const [speedMode, setSpeedMode] = useState<'walk' | 'bike' | 'car'>('bike');

  useEffect(() => {
    if (!playing) return;
    const id = window.setInterval(() => {
      setTick((t) => (t + 1) % 12);
    }, 650);
    return () => window.clearInterval(id);
  }, [playing]);

  // Straight / wide loop path across 6x4 grid
  const goodPath: Array<[number, number]> = [
    [0, 1],
    [1, 1],
    [2, 1],
    [3, 1],
    [4, 1],
    [5, 1],
    [5, 2],
    [4, 2],
    [3, 2],
    [2, 2],
    [1, 2],
    [0, 2],
  ];
  // Tight pacing loop overlapping the same 2 cells
  const badPath: Array<[number, number]> = [
    [2, 1],
    [3, 1],
    [2, 1],
    [3, 1],
    [2, 1],
    [3, 1],
    [2, 1],
    [3, 1],
    [2, 1],
    [3, 1],
    [2, 1],
    [3, 1],
  ];

  const goodPos = goodPath[tick];
  const badPos = badPath[tick];

  const goodVisited = new Set<string>();
  for (let i = 0; i <= tick; i++) {
    const [gx, gy] = goodPath[i];
    goodVisited.add(`${gx},${gy}`);
    if (squadMode === '40') {
      if (gy - 1 >= 0) goodVisited.add(`${gx},${gy - 1}`);
      if (gy + 1 < 4) goodVisited.add(`${gx},${gy + 1}`);
    }
  }

  const badVisited = new Set<string>(['2,1', '3,1']);
  if (squadMode === '40') {
    badVisited.add('2,0');
    badVisited.add('3,0');
    badVisited.add('2,2');
    badVisited.add('3,2');
  }
  const badFlowers = squadMode === '40' ? 6 : 2;
  const goodFlowers = goodVisited.size;
  const petalsSpent = (tick + 1) * 2;

  const speedInfo = {
    walk: {
      label: '步行 5 km/h',
      kmh: 5,
      angle: -55,
      status: '穩定種花中',
      ok: true,
      note: '適合日常通勤與大花外圈微調',
    },
    bike: {
      label: '慢跑／單車 13 km/h',
      kmh: 13,
      angle: 0,
      status: '效率最高！',
      ok: true,
      note: '壓在 15–20 km/h 上限內，每分鐘跨最多新格子',
    },
    car: {
      label: '搭車 28 km/h',
      kmh: 28,
      angle: 62,
      status: '超速自動停種 ⛔',
      ok: false,
      note: '超過 ~20 km/h 速度上限會直接鎖定不種花',
    },
  }[speedMode];

  // 5-min desk cycle step (0..11)
  const deskPhase = tick < 2 ? 'burst' : tick < 4 ? 'stop' : 'wait';

  return (
    <div className="pikmin-anim-suite">
      {/* Animator 1: Straight vs Tight Loop Grid */}
      <div className="pikmin-anim-card wide">
        <div className="pikmin-anim-head">
          <div>
            <strong>動畫 1：5m 格子與 5 分鐘冷卻（直線大圈 vs 原地折返）</strong>
            <span className="pikmin-anim-sub">
              觀察相同花瓣消耗下，走新格子與踩到冷卻格子的花朵產量差距
            </span>
          </div>
          <div className="pikmin-anim-controls">
            <button
              type="button"
              className={`pikmin-mini-toggle ${squadMode === '40' ? 'active' : ''}`}
              onClick={() => setSquadMode('40')}
            >
              40 隻滿編
            </button>
            <button
              type="button"
              className={`pikmin-mini-toggle ${squadMode === '10' ? 'active' : ''}`}
              onClick={() => setSquadMode('10')}
            >
              10 隻隊伍
            </button>
            <button
              type="button"
              className="pikmin-mini-toggle"
              onClick={() => setPlaying((p) => !p)}
            >
              {playing ? '暫停' : '播放'}
            </button>
          </div>
        </div>

        <div className="pikmin-sim-compare">
          {/* GOOD: Straight / Wide Loop */}
          <div className="pikmin-sim-box good">
            <div className="pikmin-sim-label">
              <span>✅ 直線／大圈移動（推薦）</span>
              <span className="pikmin-sim-stat">
                花瓣 -{petalsSpent} → 種出 <strong>{goodFlowers * 12}</strong> 朵
              </span>
            </div>
            <svg viewBox="0 0 240 128" className="pikmin-grid-svg" role="img" aria-label="直線移動種花模擬">
              {Array.from({ length: 4 }).map((_, r) =>
                Array.from({ length: 6 }).map((__, c) => {
                  const planted = goodVisited.has(`${c},${r}`);
                  const isCurr =
                    c === goodPos[0] &&
                    (r === goodPos[1] || (squadMode === '40' && Math.abs(r - goodPos[1]) <= 1));
                  return (
                    <g key={`${c}-${r}`} transform={`translate(${c * 38 + 8}, ${r * 29 + 6})`}>
                      <rect
                        width="34"
                        height="25"
                        rx="5"
                        fill={planted ? '#dcfce7' : '#f8fafc'}
                        stroke={isCurr ? '#16a34a' : '#e2e8f0'}
                        strokeWidth={isCurr ? 2 : 1}
                      />
                      {planted && (
                        <>
                          <circle cx="12" cy="12" r="3.6" fill="#fb7185" />
                          <circle cx="22" cy="14" r="3.4" fill="#facc15" />
                          <circle cx="17" cy="9" r="2.6" fill="#60a5fa" />
                        </>
                      )}
                    </g>
                  );
                })
              )}
              {/* Moving player marker */}
              <g
                className="pikmin-sim-walker"
                style={{
                  transform: `translate(${goodPos[0] * 38 + 25}px, ${goodPos[1] * 29 + 18}px)`,
                }}
              >
                <circle r="8" fill="#16a34a" stroke="#ffffff" strokeWidth="2.2" />
                <circle r="3" fill="#fef08a" />
              </g>
            </svg>
          </div>

          {/* BAD: Pacing in place */}
          <div className="pikmin-sim-box bad">
            <div className="pikmin-sim-label">
              <span>❌ 原地徘徊／繞小圈（NG）</span>
              <span className="pikmin-sim-stat">
                花瓣 -{petalsSpent} → 卡在 <strong>{badFlowers * 12}</strong> 朵
              </span>
            </div>
            <svg viewBox="0 0 240 128" className="pikmin-grid-svg" role="img" aria-label="原地繞圈空燒花瓣模擬">
              {Array.from({ length: 4 }).map((_, r) =>
                Array.from({ length: 6 }).map((__, c) => {
                  const locked = badVisited.has(`${c},${r}`);
                  const isCurr = c === badPos[0] && r === badPos[1];
                  return (
                    <g key={`${c}-${r}`} transform={`translate(${c * 38 + 8}, ${r * 29 + 6})`}>
                      <rect
                        width="34"
                        height="25"
                        rx="5"
                        fill={locked ? '#fee2e2' : '#f8fafc'}
                        stroke={isCurr ? '#dc2626' : '#e2e8f0'}
                        strokeWidth={isCurr ? 2 : 1}
                      />
                      {locked && (
                        <text
                          x="17"
                          y="16"
                          textAnchor="middle"
                          fontSize="8.5"
                          fontWeight="700"
                          fill="#b91c1c"
                        >
                          5m鎖
                        </text>
                      )}
                    </g>
                  );
                })
              )}
              <g
                className="pikmin-sim-walker"
                style={{
                  transform: `translate(${badPos[0] * 38 + 25}px, ${badPos[1] * 29 + 18}px)`,
                }}
              >
                <circle r="8" fill="#dc2626" stroke="#ffffff" strokeWidth="2.2" />
                <text x="0" y="3" textAnchor="middle" fontSize="9" fill="#ffffff" fontWeight="800">
                  !
                </text>
              </g>
            </svg>
          </div>
        </div>
      </div>

      {/* Animator 2: Speed Limit Gauge */}
      <div className="pikmin-anim-card">
        <div className="pikmin-anim-head">
          <strong>動畫 2：移動速度上限（≤ 15–20 km/h）</strong>
        </div>
        <div className="pikmin-speed-tabs">
          {(['walk', 'bike', 'car'] as const).map((m) => (
            <button
              key={m}
              type="button"
              className={`pikmin-mini-toggle ${speedMode === m ? 'active' : ''}`}
              onClick={() => setSpeedMode(m)}
            >
              {m === 'walk' ? '步行 5' : m === 'bike' ? '單車 13' : '搭車 28'}
            </button>
          ))}
        </div>
        <div className="pikmin-gauge-wrap">
          <svg viewBox="0 0 180 100" className="pikmin-gauge-svg" aria-hidden="true">
            <path d="M22 84 A68 68 0 0 1 124 26" fill="none" stroke="#22c55e" strokeWidth="10" strokeLinecap="round" />
            <path d="M128 29 A68 68 0 0 1 158 84" fill="none" stroke="#ef4444" strokeWidth="10" strokeLinecap="round" />
            <g
              className="pikmin-gauge-needle"
              style={{ transform: `rotate(${speedInfo.angle}deg)`, transformOrigin: '90px 84px' }}
            >
              <line x1="90" y1="84" x2="90" y2="28" stroke="#0f172a" strokeWidth="3.2" strokeLinecap="round" />
              <circle cx="90" cy="84" r="6" fill="#0f172a" />
            </g>
            <text x="90" y="72" textAnchor="middle" fontSize="11" fontWeight="700" fill="#475569">
              {speedInfo.kmh} km/h
            </text>
          </svg>
          <div className={`pikmin-speed-badge ${speedInfo.ok ? 'ok' : 'err'}`}>
            {speedInfo.status}
          </div>
          <p className="pikmin-anim-note">{speedInfo.note}</p>
        </div>
      </div>

      {/* Animator 3: 5-Minute Desk Trick Loop */}
      <div className="pikmin-anim-card">
        <div className="pikmin-anim-head">
          <strong>動畫 3：室內定點 5 分鐘省瓣法</strong>
        </div>
        <div className="pikmin-desk-loop">
          <div className={`pikmin-desk-step ${deskPhase === 'burst' ? 'active' : ''}`}>
            <span className="pikmin-desk-num">1</span>
            <div>
              <strong>開啟種花</strong>
              <span>立刻爆種一圈（~30 朵）</span>
            </div>
          </div>
          <div className={`pikmin-desk-step ${deskPhase === 'stop' ? 'active' : ''}`}>
            <span className="pikmin-desk-num">2</span>
            <div>
              <strong>馬上關閉</strong>
              <span>不讓花瓣繼續空扣</span>
            </div>
          </div>
          <div className={`pikmin-desk-step ${deskPhase === 'wait' ? 'active' : ''}`}>
            <span className="pikmin-desk-num">3</span>
            <div>
              <strong>等待 5 分鐘</strong>
              <span>同格冷卻解除後再重複</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
