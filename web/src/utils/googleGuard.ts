import type { GoogleAuthStatusPublic } from '../types/companion';

export type GoogleFeatureKey = 'drive' | 'calendar' | 'slides' | 'gemini';

export interface GoogleGuardResult {
  allowed: boolean;
  layer: 'ok' | 'login' | 'scope' | 'api_disabled';
  title: string;
  reason: string;
  activationUrl: string | null;
}

const FEATURE_META: Record<
  GoogleFeatureKey,
  { label: string; scopeLabel: string; apiName: string }
> = {
  drive: {
    label: 'Google Drive',
    scopeLabel: 'Google Drive 讀寫權限',
    apiName: 'Google Drive API',
  },
  calendar: {
    label: 'Google Calendar',
    scopeLabel: 'Google Calendar 行事曆讀寫權限',
    apiName: 'Google Calendar API',
  },
  slides: {
    label: 'Google Slides',
    scopeLabel: 'Google Slides 與 Drive 權限',
    apiName: 'Google Slides API',
  },
  gemini: {
    label: 'Google Gemini AI',
    scopeLabel: 'Gemini AI（cloud-platform）權限',
    apiName: 'Generative Language API',
  },
};

/**
 * 全站統一 3 層嚴格檢查：
 * 1. 是否已登入 Google
 * 2. 是否已授權對應官方 Scope
 * 3. GCP 專案是否已啟用對應 API
 */
export function evaluateGoogleFeature(
  auth: GoogleAuthStatusPublic | null | undefined,
  feature: GoogleFeatureKey
): GoogleGuardResult {
  const meta = FEATURE_META[feature];
  if (!auth?.signedIn) {
    return {
      allowed: false,
      layer: 'login',
      title: `🔒 需先登入 Google 帳號`,
      reason: `使用 ${meta.label} 前，請先登入您的 Google 帳號。`,
      activationUrl: null,
    };
  }
  if (feature === 'gemini') {
    if (!auth.hasGeminiApiKey) {
      return {
        allowed: false,
        layer: 'api_disabled',
        title: '🔒 尚未設定 Gemini API Key',
        reason: '請前往「設定 → Google 帳號與權限 → Gemini API Key」填入免費 AI Studio 金鑰（AIza...）。',
        activationUrl: 'https://aistudio.google.com/apikey',
      };
    }
    const probe = auth.apiHealth?.gemini;
    if (probe && probe.status === 'disabled') {
      return {
        allowed: false,
        layer: 'api_disabled',
        title: `🔒 ${meta.apiName} 無法連線`,
        reason: probe.message || '請檢查 Gemini API Key 是否正確。',
        activationUrl: probe.activationUrl ?? 'https://aistudio.google.com/apikey',
      };
    }
    return {
      allowed: true,
      layer: 'ok',
      title: '',
      reason: '',
      activationUrl: null,
    };
  }
  const hasScope = Boolean(auth.capabilities?.[feature]);
  if (!hasScope) {
    return {
      allowed: false,
      layer: 'scope',
      title: `🔒 尚未授權 ${meta.scopeLabel}`,
      reason: `請前往「設定 → Google 帳號與權限」勾選 ${meta.scopeLabel} 並更新授權。`,
      activationUrl: null,
    };
  }
  const probe = auth.apiHealth?.[feature];
  if (probe && probe.status === 'disabled') {
    return {
      allowed: false,
      layer: 'api_disabled',
      title: `🔒 GCP 專案尚未開啟 ${meta.apiName}`,
      reason:
        probe.message ||
        `請前往 Google Cloud Console 啟用 ${meta.apiName}，再點擊「重新檢查」。`,
      activationUrl: probe.activationUrl ?? null,
    };
  }
  return {
    allowed: true,
    layer: 'ok',
    title: '',
    reason: '',
    activationUrl: probe?.activationUrl ?? null,
  };
}
