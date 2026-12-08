import type React from 'react';

/**
 * 判斷目前是否處於中文／日文／韓文等輸入法（IME）組字階段。
 * 按下第一下 Enter 確認中文候選字時，`nativeEvent.isComposing` 為 true 或 `keyCode === 229`，
 * 必須忽略該次 Enter，待文字確認後按第二下 Enter 才執行送出／新增。
 */
export function isImeComposing(e: React.KeyboardEvent | KeyboardEvent): boolean {
  const native = 'nativeEvent' in e ? e.nativeEvent : e;
  return Boolean(native.isComposing) || native.keyCode === 229 || e.key === 'Process';
}

export function isPlainEnter(e: React.KeyboardEvent): boolean {
  return (
    e.key === 'Enter' &&
    !e.shiftKey &&
    !e.ctrlKey &&
    !e.metaKey &&
    !e.altKey &&
    !isImeComposing(e)
  );
}
