import React, { useEffect, useState } from 'react';
import { UnifiedPlanModal, type UnifiedModelChoice } from '../../shared/UnifiedPlanModal';

interface AntigravityRequestModalProps {
  open: boolean;
  openFiles: string[];
  activeFile?: string | null;
  quotaExhausted: boolean;
  quotaLabel?: string;
  onClose: () => void;
  onDispatched?: (message: string) => void;
  onNotify: (msg: string, isError?: boolean) => void;
}

export const AntigravityRequestModal: React.FC<AntigravityRequestModalProps> = ({
  open,
  openFiles,
  activeFile,
  quotaExhausted,
  quotaLabel,
  onClose,
  onDispatched,
  onNotify,
}) => {
  const [mode, setMode] = useState<'learn' | 'modify'>('learn');
  const [models, setModels] = useState<UnifiedModelChoice[]>([
    { id: 'inherit', displayName: 'Antigravity 預設模型（自動）', available: true },
  ]);
  const [selectedModel, setSelectedModel] = useState<string>('inherit');

  useEffect(() => {
    if (!open) return;
    fetch('/api/antigravity/models')
      .then((r) => (r.ok ? r.json() : null))
      .then((data: { models?: UnifiedModelChoice[] } | null) => {
        if (data?.models && data.models.length > 0) {
          setModels(data.models);
          setSelectedModel((prev) =>
            data.models!.some((m) => m.id === prev && m.available)
              ? prev
              : (data.models!.find((m) => m.available)?.id ?? 'inherit')
          );
        }
      })
      .catch(() => {
        // fallback to inherit
      });
  }, [open]);

  if (!open) return null;

  const targetFiles = openFiles.length > 0 ? openFiles : activeFile ? [activeFile] : [];

  return (
    <UnifiedPlanModal
      open={open}
      scope="code_antigravity"
      title="請求 Antigravity 工作台"
      subtitle={quotaLabel || (activeFile ? activeFile.split('/').pop() : undefined)}
      welcomeMessage={
        quotaExhausted
          ? '⚠️ Antigravity 額度已用盡，目前功能已鎖定，請等待額度重置後再使用。'
          : `已連線本機 Antigravity${targetFiles.length > 0 ? `（涵蓋 ${targetFiles.length} 個開啟檔案）` : ''}。\n請輸入您的任務需求並點「產生 Plan」，Antigravity 會先產出包含「預計執行內容」與「驗證方案」的 Implementation Plan，您可反覆重新整理微調，確認後再正式執行！`
      }
      inputPlaceholderFirst="輸入希望 Antigravity 協助學習、釐清架構或自動修改專案的需求…"
      inputPlaceholderRefine="輸入要補充或修改 Implementation Plan 的指示…"
      executeLabel="確認並執行 Plan（交辦 Antigravity）"
      models={models}
      selectedModel={selectedModel}
      onSelectModel={setSelectedModel}
      extraControls={
        <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', gap: 8 }}>
          <button
            type="button"
            className={`btn-sm ${mode === 'learn' ? 'btn-primary' : 'btn-secondary'}`}
            onClick={() => setMode('learn')}
          >
            協助學習與釐清專案（唯讀）
          </button>
          <button
            type="button"
            className={`btn-sm ${mode === 'modify' ? 'btn-primary' : 'btn-secondary'}`}
            onClick={() => setMode('modify')}
          >
            自動更改開啟的專案（Vibe Coding）
          </button>
          {targetFiles.length > 0 && (
            <span className="jgm-meta-chip">
              已帶入 {targetFiles.length} 檔：{targetFiles.map((f) => f.split('/').pop()).join(', ')}
            </span>
          )}
        </div>
      }
      onGenerateOrRefinePlan={async ({ inputText, currentPlan, model, signal }) => {
        if (quotaExhausted) {
          throw new Error('Antigravity 額度已用盡，功能已鎖定');
        }
        const res = await fetch('/api/antigravity/dispatch', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          signal,
          body: JSON.stringify({
            mode,
            prompt: inputText,
            openFiles: targetFiles,
            model,
            phase: 'plan',
            currentPlan,
          }),
        });
        const data = (await res.json().catch(() => ({}))) as {
          ok?: boolean;
          plan?: string;
          reply?: string;
          model?: string;
          error?: string;
        };
        if (!res.ok || !data.ok) {
          throw new Error(data.error || `HTTP ${res.status}`);
        }
        return {
          reply: data.reply || '已產生 Implementation Plan。',
          plan: data.plan || '',
          modelUsed: data.model || model,
        };
      }}
      onExecutePlan={async ({ plan, model, signal }) => {
        if (quotaExhausted) {
          throw new Error('Antigravity 額度已用盡，功能已鎖定');
        }
        const res = await fetch('/api/antigravity/dispatch', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          signal,
          body: JSON.stringify({
            mode,
            prompt: '請嚴格依照已確認之 Implementation Plan 執行並完成驗證方案。',
            openFiles: targetFiles,
            model,
            phase: 'execute',
            currentPlan: plan,
          }),
        });
        const data = (await res.json().catch(() => ({}))) as {
          ok?: boolean;
          message?: string;
          error?: string;
        };
        if (!res.ok || !data.ok) {
          throw new Error(data.error || `HTTP ${res.status}`);
        }
        const msg = data.message || '已交辦給 Antigravity 執行！';
        onDispatched?.(msg);
        return { message: msg };
      }}
      onClose={onClose}
      onNotify={onNotify}
    />
  );
};
