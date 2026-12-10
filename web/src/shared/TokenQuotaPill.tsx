import React, { useCallback, useEffect, useState } from 'react';
import type { GeminiTokenQuotaResponse } from '../types/companion';
import { IconClock, IconRefresh, IconSave, IconSettings, IconZap } from './Icons';

interface TokenQuotaPillProps {
  onNotify: (msg: string, isError?: boolean) => void;
}

function formatTokens(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return String(n);
}

function pad2(n: number): string {
  return String(Math.max(0, Math.floor(n))).padStart(2, '0');
}

function formatMmSs(totalSec: number): string {
  const s = Math.max(0, Math.floor(totalSec));
  const mm = Math.floor(s / 60);
  const ss = s % 60;
  return `${pad2(mm)}:${pad2(ss)}`;
}

function formatCountdownUntil(isoTarget: string | undefined, nowMs: number): string {
  if (!isoTarget) return '—';
  const targetMs = Date.parse(isoTarget);
  if (!Number.isFinite(targetMs)) return '—';
  const diffSec = Math.max(0, Math.floor((targetMs - nowMs) / 1000));
  const days = Math.floor(diffSec / 86400);
  const hours = Math.floor((diffSec % 86400) / 3600);
  const mins = Math.floor((diffSec % 3600) / 60);
  const secs = diffSec % 60;
  if (days > 0) {
    return `${days} 天 ${pad2(hours)}:${pad2(mins)}`;
  }
  return `${pad2(hours)}:${pad2(mins)}:${pad2(secs)}`;
}

export const TokenQuotaPill: React.FC<TokenQuotaPillProps> = ({ onNotify }) => {
  const [quota, setQuota] = useState<GeminiTokenQuotaResponse | null>(null);
  const [open, setOpen] = useState(false);
  const [loading, setLoading] = useState(false);
  const [editingLimits, setEditingLimits] = useState(false);
  const [fiveHourLimitInput, setFiveHourLimitInput] = useState('1000000');
  const [dailyLimitInput, setDailyLimitInput] = useState('2000000');
  const [monthlyLimitInput, setMonthlyLimitInput] = useState('50000000');
  const [refreshIntervalInput, setRefreshIntervalInput] = useState('60');
  const [calPercentInput, setCalPercentInput] = useState('');
  const [calResetHoursInput, setCalResetHoursInput] = useState('');
  const [calResetMinsInput, setCalResetMinsInput] = useState('');
  const [saving, setSaving] = useState(false);

  // Live 1-second countdown state
  const [refreshSecLeft, setRefreshSecLeft] = useState<number>(60);
  const [nowMs, setNowMs] = useState<number>(() => Date.now());

  const loadQuota = useCallback(async (force = false) => {
    setLoading(true);
    try {
      const url = force ? '/api/gemini/token-quota?force=1' : '/api/gemini/token-quota';
      const res = await fetch(url);
      if (res.ok) {
        const data: GeminiTokenQuotaResponse = await res.json();
        setQuota(data);
        setFiveHourLimitInput(String(data.config.fiveHourTokenLimit || 1_000_000));
        setDailyLimitInput(String(data.config.dailyTokenLimit));
        setMonthlyLimitInput(String(data.config.monthlyTokenLimit));
        const interval = Math.max(10, data.refreshIntervalSec || 60);
        setRefreshIntervalInput(String(interval));
        setRefreshSecLeft(interval);
        setNowMs(Date.now());
      }
    } catch {
      // ignore
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadQuota();
  }, [loadQuota]);

  // Live 1-second ticker for auto-refresh countdown & reset countdowns
  useEffect(() => {
    const tick = window.setInterval(() => {
      setNowMs(Date.now());
      setRefreshSecLeft((prev) => {
        if (prev <= 1) {
          void loadQuota();
          return Math.max(10, quota?.refreshIntervalSec ?? 60);
        }
        return prev - 1;
      });
    }, 1000);
    return () => window.clearInterval(tick);
  }, [loadQuota, quota?.refreshIntervalSec]);

  useEffect(() => {
    if (!open) return;
    const close = () => setOpen(false);
    window.addEventListener('click', close);
    return () => window.removeEventListener('click', close);
  }, [open]);

  const handleSaveLimits = async (e: React.FormEvent) => {
    e.preventDefault();
    const fiveHour = Math.max(10_000, Math.round(Number(fiveHourLimitInput) || 1_000_000));
    const daily = Math.max(10_000, Math.round(Number(dailyLimitInput) || 2_000_000));
    const monthly = Math.max(daily, Math.round(Number(monthlyLimitInput) || 50_000_000));
    const interval = Math.max(10, Math.min(3600, Math.round(Number(refreshIntervalInput) || 60)));

    let calibratedRemainingPercent: number | null = quota?.config.calibratedRemainingPercent ?? null;
    let calibratedAt: string | null = quota?.config.calibratedAt ?? null;
    let calibratedResetAt: string | null = quota?.config.calibratedResetAt ?? null;
    let effectiveFiveHourLimit = fiveHour;

    if (calPercentInput.trim() !== '') {
      const pct = Math.max(0, Math.min(100, Number(calPercentInput)));
      if (Number.isFinite(pct)) {
        calibratedRemainingPercent = pct;
        calibratedAt = new Date().toISOString();
        // 若已有 5 小時真實消耗紀錄且剩餘 < 99%，自動反推對應的 5 小時額度基數
        const used5h = quota?.fiveHour?.billedTokens ?? 0;
        if (used5h > 10_000 && pct < 99 && pct > 0) {
          effectiveFiveHourLimit = Math.max(
            50_000,
            Math.round(used5h / ((100 - pct) / 100))
          );
        }
        const h = Number(calResetHoursInput || 0);
        const m = Number(calResetMinsInput || 0);
        if (Number.isFinite(h) && Number.isFinite(m) && h * 60 + m > 0) {
          calibratedResetAt = new Date(Date.now() + (h * 60 + m) * 60_000).toISOString();
        } else {
          calibratedResetAt = quota?.nextFiveHourResetAt ?? new Date(Date.now() + 5 * 3600_000).toISOString();
        }
      }
    }

    setSaving(true);
    try {
      const res = await fetch('/api/gemini/token-quota/config', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          fiveHourTokenLimit: effectiveFiveHourLimit,
          dailyTokenLimit: daily,
          monthlyTokenLimit: monthly,
          contextWindowLimit: quota?.config.contextWindowLimit ?? 1_000_000,
          refreshIntervalSec: interval,
          calibratedRemainingPercent,
          calibratedAt,
          calibratedResetAt,
        }),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const updated: GeminiTokenQuotaResponse = await res.json();
      setQuota(updated);
      setFiveHourLimitInput(String(updated.config.fiveHourTokenLimit));
      setRefreshSecLeft(interval);
      setCalPercentInput('');
      setCalResetHoursInput('');
      setCalResetMinsInput('');
      setEditingLimits(false);
      onNotify('已對齊 Five Hour Limit Remaining 額度與倒數設定');
    } catch (err) {
      onNotify(err instanceof Error ? `儲存失敗：${err.message}` : '儲存失敗', true);
    } finally {
      setSaving(false);
    }
  };

  const isLive = quota?.source === 'antigravity_live' && (quota?.liveGroups?.length ?? 0) > 0;
  const statusCls = quota?.status ?? 'healthy';
  const pillPct = quota ? `${quota.fiveHourRemainingPercent.toFixed(0)}%` : '—';
  const fiveHourResetCountdown = quota?.fiveHourWindowActive
    ? formatCountdownUntil(quota.nextFiveHourResetAt, nowMs)
    : '05:00:00';
  const dailyResetCountdown = formatCountdownUntil(quota?.nextDailyResetAt, nowMs);
  const refreshCountdownText = formatMmSs(refreshSecLeft);

  return (
    <div className="token-pill-wrap" onClick={(e) => e.stopPropagation()}>
      <button
        type="button"
        className={`token-quota-pill ${statusCls}`}
        onClick={() => {
          setOpen((v) => !v);
          if (!open) void loadQuota(false);
        }}
        title={
          isLive
            ? 'Antigravity 官方即時 Five Hour Limit Remaining 與重置倒數'
            : 'Five Hour Limit Remaining（本地推估 · 連線 Antigravity Bridge 後自動切換為官方即時值）'
        }
      >
        <IconZap size={12} />
        <span>5h 盈餘 {pillPct}</span>
        <span className="token-pill-sep">·</span>
        <IconClock size={11} />
        <span>{fiveHourResetCountdown}</span>
      </button>

      {open && (
        <div className="token-popover" role="dialog" aria-label="Gemini Five Hour Limit 盈餘資訊">
          <div className="token-popover-head">
            <div className="token-popover-title">
              <IconZap size={14} />
              <strong>Five Hour Limit Remaining</strong>
              <span
                style={{
                  fontSize: 10,
                  padding: '1px 6px',
                  borderRadius: 999,
                  fontWeight: 600,
                  background: isLive ? 'rgba(22, 163, 74, 0.14)' : 'rgba(148, 163, 184, 0.18)',
                  color: isLive ? '#15803d' : 'var(--text-muted)',
                }}
              >
                {isLive ? 'Antigravity 即時' : '本地推估'}
              </span>
            </div>
            <div className="token-popover-actions">
              <button
                type="button"
                className="btn-icon sm"
                onClick={() => setEditingLimits((v) => !v)}
                title="對齊 Antigravity Settings 數值與設定額度"
                aria-label="對齊設定"
              >
                <IconSettings size={13} />
              </button>
              <button
                type="button"
                className="btn-icon sm"
                onClick={() => void loadQuota(true)}
                disabled={loading}
                aria-label="立即向 Antigravity 重新抓取"
                title="立即向 Antigravity 重新抓取最新配額"
              >
                <IconRefresh size={13} />
              </button>
            </div>
          </div>

          {!quota ? (
            <div className="token-popover-empty">統計中...</div>
          ) : (
            <div className="token-popover-body">
              {/* Countdown Strip */}
              <div className="token-countdown-grid">
                <div className="token-cd-item">
                  <span className="token-cd-label">5 小時額度重置</span>
                  <strong className="token-cd-val mono">{fiveHourResetCountdown}</strong>
                </div>
                <div className="token-cd-item">
                  <span className="token-cd-label">今日統計重置</span>
                  <strong className="token-cd-val mono">{dailyResetCountdown}</strong>
                </div>
                <div className="token-cd-item">
                  <span className="token-cd-label">背景統計刷新</span>
                  <strong className="token-cd-val mono">{refreshCountdownText}</strong>
                </div>
              </div>

              {/* Official Antigravity Settings Live Model Quotas */}
              {isLive && quota.liveGroups ? (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                  {quota.liveGroups.map((grp) => (
                    <div key={grp.name} className="token-bar-block" style={{ gap: 6 }}>
                      <div className="token-bar-head">
                        <strong style={{ fontSize: 12 }}>{grp.name}</strong>
                        <span style={{ fontSize: 10, color: 'var(--text-muted)' }}>
                          Antigravity Settings
                        </span>
                      </div>
                      {grp.buckets.map((b) => {
                        const pct = Math.min(100, Math.max(0, b.remainingPercent));
                        const bStatus = pct < 15 ? 'critical' : pct < 40 ? 'warning' : 'healthy';
                        const resetText = b.resetTime
                          ? `重置倒數 ${formatCountdownUntil(b.resetTime, nowMs)}`
                          : '尚未使用（100% 可用）';
                        return (
                          <div key={b.id || b.name} style={{ display: 'flex', flexDirection: 'column', gap: 3 }}>
                            <div className="token-bar-head" style={{ fontSize: 11 }}>
                              <span>{b.name}</span>
                              <strong className="mono">{pct.toFixed(1)}%</strong>
                            </div>
                            <div className="token-bar-track">
                              <div className={`token-bar-fill ${bStatus}`} style={{ width: `${pct}%` }} />
                            </div>
                            <div className="token-bar-sub" style={{ fontSize: 10 }}>
                              {resetText}
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  ))}
                </div>
              ) : (
                /* Local Fallback: 5-Hour Rolling Window Surplus */
                <div className="token-bar-block">
                  <div className="token-bar-head">
                    <span>5 小時剩餘額度（Five Hour Limit）</span>
                    <strong>
                      {quota.fiveHourRemainingPercent}%
                      {quota.config.calibratedRemainingPercent != null ? ' · 已校準' : ''}
                    </strong>
                  </div>
                  <div className="token-bar-track">
                    <div
                      className={`token-bar-fill ${statusCls}`}
                      style={{
                        width: `${Math.min(100, Math.max(0, quota.fiveHourRemainingPercent))}%`,
                      }}
                    />
                  </div>
                  <div className="token-bar-sub">
                    近 5 小時消耗 {formatTokens(quota.fiveHour.billedTokens)}（Input{' '}
                    {formatTokens(quota.fiveHour.inputTokens)} · Output{' '}
                    {formatTokens(quota.fiveHour.outputTokens)} · {quota.fiveHour.requestCount} 次請求）
                  </div>
                </div>
              )}

              {/* Today & Monthly Summary */}
              <div className="token-bar-block">
                <div className="token-bar-head">
                  <span>今日 / 本月累計</span>
                  <strong>
                    今日 {formatTokens(quota.today.billedTokens)} · 本月{' '}
                    {formatTokens(quota.month.billedTokens)}
                  </strong>
                </div>
                <div className="token-bar-sub">
                  快取命中率 {quota.cacheHitRatePercent}% · 已掃描 {quota.scannedSessions} 筆對話
                </div>
              </div>

              {/* Per-Model Breakdown */}
              {quota.byModel.length > 0 && (
                <div className="token-models-box">
                  <div className="token-models-title">各模型消耗明細</div>
                  {quota.byModel.slice(0, 5).map((m) => (
                    <div key={m.model} className="token-model-row">
                      <span className="token-model-name mono">{m.model}</span>
                      <span className="token-model-val mono">
                        {formatTokens(m.inputTokens + m.outputTokens)} ({m.requestCount} 次)
                      </span>
                    </div>
                  ))}
                </div>
              )}

              {/* Editable Quota & Antigravity Settings Five-Hour Calibration */}
              {editingLimits && (
                <form className="token-limit-form" onSubmit={handleSaveLimits}>
                  <div className="token-limit-row">
                    <label>對齊 Antigravity 剩餘 %</label>
                    <input
                      type="number"
                      min={0}
                      max={100}
                      step={1}
                      placeholder="例：80"
                      className="ui-input sm mono"
                      value={calPercentInput}
                      onChange={(e) => setCalPercentInput(e.target.value)}
                    />
                  </div>
                  <div className="token-limit-row">
                    <label>距重置剩餘（時 / 分）</label>
                    <div style={{ display: 'flex', gap: 4, width: 130 }}>
                      <input
                        type="number"
                        min={0}
                        max={5}
                        placeholder="時"
                        className="ui-input sm mono"
                        value={calResetHoursInput}
                        onChange={(e) => setCalResetHoursInput(e.target.value)}
                      />
                      <input
                        type="number"
                        min={0}
                        max={59}
                        placeholder="分"
                        className="ui-input sm mono"
                        value={calResetMinsInput}
                        onChange={(e) => setCalResetMinsInput(e.target.value)}
                      />
                    </div>
                  </div>
                  <div className="token-limit-row">
                    <label>5h Token 基數</label>
                    <input
                      type="number"
                      min={10000}
                      step={100000}
                      className="ui-input sm mono"
                      value={fiveHourLimitInput}
                      onChange={(e) => setFiveHourLimitInput(e.target.value)}
                    />
                  </div>
                  <div className="token-limit-row">
                    <label>自動刷新（秒）</label>
                    <input
                      type="number"
                      min={10}
                      max={3600}
                      step={10}
                      className="ui-input sm mono"
                      value={refreshIntervalInput}
                      onChange={(e) => setRefreshIntervalInput(e.target.value)}
                    />
                  </div>
                  <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
                    <button type="submit" className="btn-primary btn-sm" disabled={saving}>
                      <IconSave size={12} />
                      套用對齊
                    </button>
                  </div>
                </form>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
