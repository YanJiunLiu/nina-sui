import type { JiraPlanSubtask } from '../types/companion';

export const MANDATORY_FINAL_MR_SUBTASK = '已提出 MR，並等待 Approve';

function parseJiraKeySortTuple(raw: string): [number, string, number] {
  const trimmed = (raw || '').trim().toUpperCase();
  const lb = trimmed.indexOf('[');
  const rb = trimmed.indexOf(']');
  const candidate = lb >= 0 && rb > lb + 1 ? trimmed.slice(lb + 1, rb).trim() : trimmed;
  const dashIdx = candidate.indexOf('-');
  if (dashIdx > 0) {
    const prefix = candidate.slice(0, dashIdx);
    const numMatch = candidate.slice(dashIdx + 1).match(/^\d+/);
    if (numMatch) {
      const num = Number(numMatch[0]);
      if (Number.isFinite(num)) {
        const tier = prefix === 'IEINBUIS' ? 0 : 1;
        return [tier, prefix, num];
      }
    }
  }
  return [2, trimmed, 0];
}

/** 依 IEINBUIS-* 編號由大到小排序（IEINBUIS- 優先、數字降冪；其餘單號依數字降冪） */
export function compareJiraKeysDesc(a: string, b: string): number {
  const [ta, pa, na] = parseJiraKeySortTuple(a);
  const [tb, pb, nb] = parseJiraKeySortTuple(b);
  if (ta !== tb) return ta - tb;
  if (pa !== pb) return pa.localeCompare(pb);
  if (na !== nb) return nb - na;
  return a.localeCompare(b);
}

/** 確保每張 Jira 卡片最後一步 Sub-task 必定為「已提出 MR，並等待 Approve」 */
export function ensureFinalMrSubtask(subtasks: JiraPlanSubtask[]): JiraPlanSubtask[] {
  let existingMr: JiraPlanSubtask | null = null;
  const others: JiraPlanSubtask[] = [];
  for (const s of subtasks) {
    const t = s.title.trim();
    const isMr =
      t === MANDATORY_FINAL_MR_SUBTASK ||
      (t.includes('MR') && /approve/i.test(t) && t.includes('提出'));
    if (isMr) {
      if (!existingMr) {
        existingMr = {
          title: MANDATORY_FINAL_MR_SUBTASK,
          done: Boolean(s.done),
          completedAt: s.completedAt ?? null,
        };
      }
    } else if (t.length > 0) {
      others.push({ ...s, title: t });
    }
  }
  others.push(
    existingMr ?? {
      title: MANDATORY_FINAL_MR_SUBTASK,
      done: false,
      completedAt: null,
    }
  );
  return others;
}
