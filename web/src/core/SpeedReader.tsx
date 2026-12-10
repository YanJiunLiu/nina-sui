import React, { useEffect, useMemo, useState } from 'react';
import type { SpeedReadConfig } from '../types/companion';
import { extractRsvpChunks } from '../utils/markdown';
import {
  IconArrowLeft,
  IconArrowRight,
  IconPause,
  IconPlay,
  IconRefresh,
  IconX,
} from '../shared/Icons';

interface SpeedReaderProps {
  config: SpeedReadConfig;
  onChange: (updater: (prev: SpeedReadConfig) => SpeedReadConfig) => void;
  totalBlocks: number;
  blockWordCounts: number[];
  rawContent: string;
}

export const SpeedReader: React.FC<SpeedReaderProps> = ({
  config,
  onChange,
  totalBlocks,
  blockWordCounts,
  rawContent,
}) => {
  const [rsvpPlaying, setRsvpPlaying] = useState(false);
  const [rsvpIdx, setRsvpIdx] = useState(0);

  const rsvpChunks = useMemo(() => extractRsvpChunks(rawContent), [rawContent]);

  useEffect(() => {
    setRsvpIdx(0);
    setRsvpPlaying(false);
  }, [rawContent]);

  useEffect(() => {
    if (!config.enabled || !config.pacer || !config.pacerPlaying || totalBlocks === 0) return;
    const wordsInBlock = Math.max(6, blockWordCounts[config.pacerIndex] ?? 18);
    const ms = Math.max(550, Math.min(12000, Math.round((wordsInBlock / config.wpm) * 60000)));
    const timer = window.setTimeout(() => {
      onChange((prev) => {
        if (prev.pacerIndex + 1 >= totalBlocks) return { ...prev, pacerPlaying: false };
        return { ...prev, pacerIndex: prev.pacerIndex + 1 };
      });
    }, ms);
    return () => window.clearTimeout(timer);
  }, [
    config.enabled,
    config.pacer,
    config.pacerPlaying,
    config.pacerIndex,
    config.wpm,
    totalBlocks,
    blockWordCounts,
    onChange,
  ]);

  useEffect(() => {
    if (!config.enabled || !config.rsvpOpen || !rsvpPlaying || rsvpChunks.length === 0) return;
    const chunk = rsvpChunks[rsvpIdx];
    const baseMs = 60000 / Math.max(120, config.wpm);
    const delay = Math.max(70, Math.round(baseMs * (chunk?.weight ?? 1)));
    const timer = window.setTimeout(() => {
      setRsvpIdx((prev) => {
        if (prev + 1 >= rsvpChunks.length) {
          setRsvpPlaying(false);
          return prev;
        }
        return prev + 1;
      });
    }, delay);
    return () => window.clearTimeout(timer);
  }, [config.enabled, config.rsvpOpen, config.wpm, rsvpPlaying, rsvpIdx, rsvpChunks]);

  if (!config.enabled) return null;

  const activeChunk = rsvpChunks[rsvpIdx] ?? null;
  const rsvpPercent =
    rsvpChunks.length > 0 ? Math.round(((rsvpIdx + 1) / rsvpChunks.length) * 100) : 0;

  return (
    <div className="speed-bar">
      <div className="speed-bar-main">
        <div className="speed-modes">
          <button
            type="button"
            className={`speed-chip ${config.bionic ? 'active' : ''}`}
            onClick={() => onChange((p) => ({ ...p, bionic: !p.bionic }))}
            title="加粗詞首與語意錨點，加速視線掃描"
          >
            詞首聚焦
          </button>
          <button
            type="button"
            className={`speed-chip ${config.pacer ? 'active' : ''}`}
            onClick={() =>
              onChange((p) => ({
                ...p,
                pacer: !p.pacer,
                pacerPlaying: !p.pacer ? p.pacerPlaying : false,
              }))
            }
            title="逐段點亮並自動捲動引導，點擊段落即可跳轉"
          >
            行間光尺
          </button>
          <button
            type="button"
            className={`speed-chip ${config.rsvpOpen ? 'active' : ''}`}
            onClick={() => {
              onChange((p) => ({ ...p, rsvpOpen: !p.rsvpOpen }));
              setRsvpPlaying(false);
            }}
            title="單一視點依序閃現詞組，減少眼球移動"
          >
            單詞閃讀
          </button>
        </div>

        <div className="speed-controls">
          <label className="speed-wpm">
            <span>{config.wpm} 字/分</span>
            <input
              type="range"
              min={150}
              max={650}
              step={10}
              value={config.wpm}
              onChange={(e) => onChange((p) => ({ ...p, wpm: Number(e.target.value) }))}
            />
          </label>

          {config.pacer && (
            <>
              <button
                type="button"
                className="btn-primary btn-sm"
                onClick={() =>
                  onChange((p) => ({
                    ...p,
                    pacerPlaying: !p.pacerPlaying,
                    pacerIndex:
                      !p.pacerPlaying && p.pacerIndex >= totalBlocks - 1 ? 0 : p.pacerIndex,
                  }))
                }
                disabled={totalBlocks === 0}
              >
                {config.pacerPlaying ? <IconPause size={12} /> : <IconPlay size={12} />}
                {config.pacerPlaying ? '暫停' : '開始引導'}
              </button>
              <button
                type="button"
                className="btn-icon sm"
                onClick={() => onChange((p) => ({ ...p, pacerIndex: Math.max(0, p.pacerIndex - 1) }))}
                disabled={config.pacerIndex <= 0}
                title="上一段"
              >
                <IconArrowLeft size={14} />
              </button>
              <span style={{ fontSize: 11.5, color: 'var(--ink-3)', fontFamily: 'var(--font-mono)' }}>
                {totalBlocks > 0 ? `${config.pacerIndex + 1}/${totalBlocks}` : '0/0'}
              </span>
              <button
                type="button"
                className="btn-icon sm"
                onClick={() =>
                  onChange((p) => ({
                    ...p,
                    pacerIndex: Math.min(Math.max(0, totalBlocks - 1), p.pacerIndex + 1),
                  }))
                }
                disabled={config.pacerIndex >= totalBlocks - 1}
                title="下一段"
              >
                <IconArrowRight size={14} />
              </button>
              <button
                type="button"
                className="btn-icon sm"
                onClick={() => onChange((p) => ({ ...p, pacerPlaying: false, pacerIndex: 0 }))}
                title="重設光尺"
              >
                <IconRefresh size={13} />
              </button>
            </>
          )}
        </div>
      </div>

      {config.rsvpOpen && (
        <div className="rsvp-box">
          <div className="rsvp-top">
            <span>單詞閃讀視窗（點擊畫面可暫停／繼續）</span>
            <span style={{ fontFamily: 'var(--font-mono)' }}>
              {rsvpChunks.length > 0 ? `${rsvpIdx + 1}/${rsvpChunks.length} (${rsvpPercent}%)` : '無文字'}
            </span>
            <button
              type="button"
              className="btn-icon sm"
              onClick={() => {
                setRsvpPlaying(false);
                onChange((p) => ({ ...p, rsvpOpen: false }));
              }}
              aria-label="關閉閃讀"
            >
              <IconX size={14} />
            </button>
          </div>

          <div className="rsvp-window" onClick={() => setRsvpPlaying((v) => !v)}>
            {activeChunk ? (
              <>
                <span>{activeChunk.text.slice(0, activeChunk.orpIndex)}</span>
                <span className="rsvp-orp">{activeChunk.text.charAt(activeChunk.orpIndex)}</span>
                <span>{activeChunk.text.slice(activeChunk.orpIndex + 1)}</span>
              </>
            ) : (
              <span style={{ fontSize: 14, color: 'var(--ink-3)' }}>無可閃讀內容</span>
            )}
          </div>

          <div className="rsvp-foot">
            <button
              type="button"
              className="btn-primary btn-sm"
              onClick={() => {
                if (!rsvpPlaying && rsvpIdx >= rsvpChunks.length - 1) setRsvpIdx(0);
                setRsvpPlaying((v) => !v);
              }}
              disabled={rsvpChunks.length === 0}
            >
              {rsvpPlaying ? <IconPause size={12} /> : <IconPlay size={12} />}
              {rsvpPlaying ? '暫停' : '開始'}
            </button>
            <button
              type="button"
              className="btn-ghost btn-sm"
              onClick={() => setRsvpIdx(0)}
            >
              重頭開始
            </button>
            <input
              type="range"
              min={0}
              max={Math.max(0, rsvpChunks.length - 1)}
              value={rsvpIdx}
              onChange={(e) => setRsvpIdx(Number(e.target.value))}
              className="rsvp-scrubber"
              aria-label="閃讀進度"
            />
          </div>
        </div>
      )}
    </div>
  );
};
