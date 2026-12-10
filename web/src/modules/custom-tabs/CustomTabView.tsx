import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { CustomTabDetail, GoogleAuthStatusPublic } from '../../types/companion';
import { IconRefresh, IconSparkle, IconTrash } from '../../shared/Icons';

interface CustomTabViewProps {
  tabId: string;
  googleAuth?: GoogleAuthStatusPublic | null;
  onQuickGoogleLogin?: () => void;
  onOpenGoogleSettings?: () => void;
  onEditWithGemini: (tab: CustomTabDetail) => void;
  onDeleted: (tabId: string) => void;
  onNotify: (message: string, isError?: boolean) => void;
}

const ALLOWED_API_PREFIXES = [
  '/api/calendar',
  '/api/gcal',
  '/api/jira/issues',
  '/api/gitlab/',
  '/api/pikmin',
  '/api/static/',
  '/api/custom-tabs',
];

function injectBridgeSdk(rawHtml: string, tabId: string): string {
  const sdkScript = `<script>
(function(){
  const TAB_ID = ${JSON.stringify(tabId)};
  const pending = new Map();
  let seq = 1;
  window.addEventListener('message', function(ev){
    const msg = ev.data;
    if (!msg || msg.__ninaTabResp !== true || !pending.has(msg.reqId)) return;
    const { resolve, reject } = pending.get(msg.reqId);
    pending.delete(msg.reqId);
    if (msg.ok) resolve(msg.payload);
    else reject(new Error(msg.error || 'Bridge error'));
  });
  function callHost(action, payload) {
    return new Promise(function(resolve, reject){
      const reqId = 'r-' + (++seq) + '-' + Date.now();
      pending.set(reqId, { resolve, reject });
      window.parent.postMessage({ __ninaTabReq: true, tabId: TAB_ID, reqId, action, payload }, '*');
    });
  }
  window.ninaTab = {
    id: TAB_ID,
    loadData: function(){ return callHost('loadData', null); },
    saveData: function(data){ return callHost('saveData', data); },
    notify: function(message, isError){ return callHost('notify', { message: String(message || ''), isError: Boolean(isError) }); },
    fetchApi: function(path){ return callHost('fetchApi', { path: String(path || '') }); }
  };
})();
</script>`;

  if (rawHtml.includes('<head>')) {
    return rawHtml.replace('<head>', `<head>\n${sdkScript}`);
  }
  if (rawHtml.includes('<html')) {
    return rawHtml.replace(/<html[^>]*>/, (m) => `${m}\n<head>${sdkScript}</head>`);
  }
  return `<!DOCTYPE html><html><head>${sdkScript}</head><body>${rawHtml}</body></html>`;
}

export const CustomTabView: React.FC<CustomTabViewProps> = ({
  tabId,
  googleAuth,
  onQuickGoogleLogin,
  onOpenGoogleSettings,
  onEditWithGemini,
  onDeleted,
  onNotify,
}) => {
  const canUseGemini = Boolean(googleAuth?.signedIn && googleAuth?.capabilities.gemini);
  const [detail, setDetail] = useState<CustomTabDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [deleting, setDeleting] = useState(false);
  const [reloadNonce, setReloadNonce] = useState(0);
  const iframeRef = useRef<HTMLIFrameElement | null>(null);

  const loadTab = useCallback(async () => {
    setLoading(true);
    try {
      const res = await fetch(`/api/custom-tabs/${encodeURIComponent(tabId)}`);
      if (!res.ok) throw new Error(await res.text());
      const data: CustomTabDetail = await res.json();
      setDetail(data);
    } catch (err) {
      onNotify(err instanceof Error ? `載入自訂分頁失敗：${err.message}` : '載入失敗', true);
    } finally {
      setLoading(false);
    }
  }, [tabId, onNotify]);

  useEffect(() => {
    void loadTab();
  }, [loadTab]);

  // Secure postMessage Bridge handler for sandboxed iframe
  useEffect(() => {
    const onMessage = async (ev: MessageEvent) => {
      if (!iframeRef.current || ev.source !== iframeRef.current.contentWindow) return;
      const msg = ev.data;
      if (!msg || msg.__ninaTabReq !== true || msg.tabId !== tabId) return;

      const reply = (ok: boolean, payload: unknown, error?: string) => {
        iframeRef.current?.contentWindow?.postMessage(
          { __ninaTabResp: true, reqId: msg.reqId, ok, payload, error },
          '*'
        );
      };

      try {
        if (msg.action === 'loadData') {
          const res = await fetch(`/api/custom-tabs/${encodeURIComponent(tabId)}/data`);
          if (!res.ok) throw new Error(`HTTP ${res.status}`);
          reply(true, await res.json());
        } else if (msg.action === 'saveData') {
          const res = await fetch(`/api/custom-tabs/${encodeURIComponent(tabId)}/data`, {
            method: 'PUT',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify(msg.payload ?? {}),
          });
          if (!res.ok) throw new Error(`HTTP ${res.status}`);
          reply(true, await res.json());
        } else if (msg.action === 'notify') {
          onNotify(msg.payload?.message || '', Boolean(msg.payload?.isError));
          reply(true, { ok: true });
        } else if (msg.action === 'fetchApi') {
          const path = String(msg.payload?.path || '');
          const allowed = ALLOWED_API_PREFIXES.some((p) => path.startsWith(p));
          if (!allowed) {
            throw new Error(`此 API 路徑不在沙盒允許清單內：${path}`);
          }
          const res = await fetch(path);
          if (!res.ok) throw new Error(`HTTP ${res.status}`);
          reply(true, await res.json());
        } else {
          reply(false, null, `未知動作：${msg.action}`);
        }
      } catch (err) {
        reply(false, null, err instanceof Error ? err.message : '操作失敗');
      }
    };

    window.addEventListener('message', onMessage);
    return () => window.removeEventListener('message', onMessage);
  }, [tabId, onNotify]);

  const handleDelete = async () => {
    if (!detail || deleting) return;
    if (!window.confirm(`確定要刪除自訂分頁「${detail.manifest.title}」嗎？`)) return;
    setDeleting(true);
    try {
      const res = await fetch(`/api/custom-tabs/${encodeURIComponent(tabId)}`, {
        method: 'DELETE',
      });
      if (!res.ok) throw new Error(await res.text());
      onNotify(`已刪除自訂分頁「${detail.manifest.title}」`);
      onDeleted(tabId);
    } catch (err) {
      onNotify(err instanceof Error ? `刪除分頁失敗：${err.message}` : '刪除失敗', true);
    } finally {
      setDeleting(false);
    }
  };

  const sandboxSrcDoc = useMemo(() => {
    if (!detail) return '';
    return injectBridgeSdk(detail.html, detail.manifest.id);
  }, [detail]);

  if (loading && !detail) {
    return <div className="custom-tab-loading">載入自訂分頁中...</div>;
  }

  if (!detail) {
    return <div className="custom-tab-loading">找不到此自訂分頁</div>;
  }

  return (
    <div className="custom-tab-stage">
      <div className="custom-tab-toolbar">
        <div className="custom-tab-meta">
          <IconSparkle size={15} />
          <strong>{detail.manifest.title}</strong>
          <span
            className={`custom-tab-backup-pill ${
              detail.manifest.backupToGdrive === false ? 'is-local' : 'is-cloud'
            }`}
            title={
              detail.manifest.backupToGdrive === false
                ? '此分頁僅留存本機，不上傳至 Google Drive'
                : '已啟用 Google Drive 備份（納入 schema/custom_tabs/）'
            }
          >
            {detail.manifest.backupToGdrive === false ? '僅存本機' : '☁️ Drive 備份'}
          </span>
          {detail.manifest.description && (
            <span className="custom-tab-desc">{detail.manifest.description}</span>
          )}
        </div>
        <div className="custom-tab-actions">
          <button
            type="button"
            className={`btn-secondary btn-sm ${!canUseGemini ? 'is-google-locked' : ''}`}
            onClick={() => {
              if (!googleAuth?.signedIn) {
                onQuickGoogleLogin?.();
                return;
              }
              if (!googleAuth.capabilities.gemini) {
                onNotify('尚未授權 Gemini AI 權限，請於「設定 → Google 帳號與權限」勾選並更新權限', true);
                onOpenGoogleSettings?.();
                return;
              }
              onEditWithGemini(detail);
            }}
            title={
              canUseGemini
                ? '使用 Google Gemini 修改此分頁'
                : '🔒 需先登入 Google 帳號並授權 Gemini AI 權限'
            }
          >
            <IconSparkle size={12} />
            {canUseGemini ? '用 Gemini 修改此分頁' : '🔒 用 Gemini 修改此分頁'}
          </button>
          <button
            type="button"
            className="btn-ghost btn-sm"
            onClick={() => {
              setReloadNonce((n) => n + 1);
              void loadTab();
            }}
          >
            <IconRefresh size={12} />
            重新整理
          </button>
          <button
            type="button"
            className="btn-ghost btn-sm"
            onClick={handleDelete}
            disabled={deleting}
          >
            <IconTrash size={12} />
            刪除
          </button>
        </div>
      </div>

      <iframe
        key={`${detail.manifest.id}-${detail.manifest.updatedAt}-${reloadNonce}`}
        ref={iframeRef}
        title={detail.manifest.title}
        className="custom-tab-frame"
        sandbox="allow-scripts allow-forms allow-downloads"
        srcDoc={sandboxSrcDoc}
      />
    </div>
  );
};
