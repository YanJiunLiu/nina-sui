export type WuXing = '木' | '火' | '土' | '金' | '水';

export interface DailyFortuneResult {
  dateKey: string;
  birthProfile: {
    solarDate: string;
    birthHourLabel: string;
    pillars: {
      year: string;
      month: string;
      day: string;
      hour: string;
    };
    dayMaster: string;
    zodiacSign: string;
    zodiacSymbol: string;
    natalWuXing: Record<WuXing, number>;
  };
  overallScore: number;
  overallLevel: string;
  bazi: {
    dayGanZhi: string;
    dayStem: string;
    dayBranch: string;
    dayStemElement: WuXing;
    dayBranchElement: WuXing;
    tenGod: string;
    tenGodMeaning: string;
    branchRelations: string[];
    score: number;
    summary: string;
    advice: string;
  };
  zodiac: {
    sign: string;
    rulerPlanet: string;
    dayPlanet: string;
    score: number;
    workScore: number;
    socialScore: number;
    summary: string;
    tip: string;
  };
  wuxing: {
    todayElements: WuXing[];
    combinedCounts: Record<WuXing, number>;
    favorableMatch: '大吉補運' | '平穩助力' | '調候提醒';
    score: number;
    analysis: string;
    luckyColor: string;
    luckyColorHex: string;
    luckyDirection: string;
    luckyNumber: string;
  };
}

const STEMS = ['甲', '乙', '丙', '丁', '戊', '己', '庚', '辛', '壬', '癸'] as const;
const BRANCHES = ['子', '丑', '寅', '卯', '辰', '巳', '午', '未', '申', '酉', '戌', '亥'] as const;

const STEM_ELEMENT: Record<string, WuXing> = {
  甲: '木',
  乙: '木',
  丙: '火',
  丁: '火',
  戊: '土',
  己: '土',
  庚: '金',
  辛: '金',
  壬: '水',
  癸: '水',
};

const BRANCH_ELEMENT: Record<string, WuXing> = {
  子: '水',
  丑: '土',
  寅: '木',
  卯: '木',
  辰: '土',
  巳: '火',
  午: '火',
  未: '土',
  申: '金',
  酉: '金',
  戌: '土',
  亥: '水',
};

// 相對日主「甲木」（陽木）的十神對照表
const TEN_GOD_FOR_JIA: Record<string, { name: string; meaning: string; scoreDelta: number; focus: string }> = {
  甲: {
    name: '比肩',
    meaning: '同氣相助、自主意識強，適合獨立推進核心任務',
    scoreDelta: 4,
    focus: '專注主線、與同儕平等協作，避免各持己見。',
  },
  乙: {
    name: '劫財',
    meaning: '行動力與社交活躍，但易有分心或額外開銷',
    scoreDelta: 0,
    focus: '先守住今日既定目標，重要決策與財務多留一步緩衝。',
  },
  丙: {
    name: '食神',
    meaning: '冬木見丙火暖局！靈感豐沛、表達流暢，調候極佳',
    scoreDelta: 12,
    focus: '最適合產出技術文件、簡報溝通、架構設計與創意發想。',
  },
  丁: {
    name: '傷官',
    meaning: '思維銳利、突破框架，具解難與創新能量',
    scoreDelta: 8,
    focus: '善用直覺排查難題，對外溝通保持柔和語氣即可事半功倍。',
  },
  戊: {
    name: '偏財',
    meaning: '務實落地、效率與成果導向，利推進實質產出',
    scoreDelta: 10,
    focus: '適合收尾高價值任務、評估資源配置與把握外部機會。',
  },
  己: {
    name: '正財',
    meaning: '甲己合土！穩健累積、執行力高且易得肯定',
    scoreDelta: 11,
    focus: '按部就班處理例行與重點工作，容易得到主管或夥伴信任。',
  },
  庚: {
    name: '七殺',
    meaning: '金來劈甲成材！原局明面缺金，今日補官殺魄力大增',
    scoreDelta: 10,
    focus: '適合攻克硬骨頭 bug、訂立規範與果斷拍板，注意適度減壓。',
  },
  辛: {
    name: '正官',
    meaning: '補齊本命缺金！條理分明、自律與責任感極強',
    scoreDelta: 12,
    focus: '利審查規格、對齊里程碑與跨團隊協調，表現穩重亮眼。',
  },
  壬: {
    name: '偏印',
    meaning: '思考深邃但冬水略寒，容易想太多或鑽牛角尖',
    scoreDelta: -2,
    focus: '適合深度研究與閱讀，實作時設好時間盒避免過度發散。',
  },
  癸: {
    name: '正印',
    meaning: '貴人與學習運佳，水生木但稍緩，宜先暖身再加速',
    scoreDelta: 3,
    focus: '適合整理筆記、吸收新知與請益前輩，切忌拖延起手。',
  },
};

// 1994/12/14 晚子時（23:00-24:00）本命地支：年戌、月子、日戌、時子
function evaluateBranchRelations(branch: string): { tags: string[]; delta: number; note: string } {
  const tags: string[] = [];
  let delta = 0;
  const notes: string[] = [];

  if (branch === '卯') {
    tags.push('卯戌六合');
    delta += 9;
    notes.push('日支六合化火，人際與合作順暢、暖局增運');
  }
  if (branch === '丑') {
    tags.push('子丑六合');
    delta += 7;
    notes.push('月時支六合化土，思緒沉穩、利於把想法落地');
  }
  if (branch === '寅') {
    tags.push('寅戌拱火');
    delta += 7;
    notes.push('半三合火局助暖，行動力與執行節奏流暢');
  }
  if (branch === '午') {
    tags.push('午戌半合火');
    tags.push('子午相沖');
    delta += 1;
    notes.push('火勢升溫帶來衝勁，但子午沖易有突發變動，行程多留彈性');
  }
  if (branch === '申') {
    tags.push('申子半合水');
    tags.push('補金調勢');
    delta += 6;
    notes.push('申金為本命所缺之金，利邏輯收斂與果斷執行');
  }
  if (branch === '酉') {
    tags.push('酉戌相害');
    tags.push('補金修枝');
    delta += 4;
    notes.push('辛金到位助細節把關，溝通時留意措辭避免小誤會');
  }
  if (branch === '辰') {
    tags.push('辰戌相沖');
    tags.push('申子辰庫');
    delta -= 5;
    notes.push('財庫逢沖變動較大，適合清理積案，避免臨時大改方向');
  }
  if (branch === '未') {
    tags.push('未戌相刑');
    delta -= 2;
    notes.push('土氣略燥易感煩悶，分段休息能保持高專注');
  }
  if (branch === '巳') {
    tags.push('巳火暖局');
    delta += 8;
    notes.push('暖火照拂冬木，工作效率與心情皆往上走');
  }
  if (branch === '亥') {
    tags.push('亥子水旺');
    delta -= 2;
    notes.push('水氣偏重容易思慮分散，宜先列出前三名待辦再動手');
  }
  if (branch === '子') {
    tags.push('子水伏吟');
    delta += 0;
    notes.push('內在直覺敏銳但偏保守，建議多起身活動提振陽氣');
  }
  if (branch === '戌') {
    tags.push('日支伏吟');
    delta += 3;
    notes.push('守成力量強，適合專心收斂手邊既有專案');
  }

  return {
    tags,
    delta,
    note: notes.join('；') || '地支平和無明顯刑沖，按既有步調推進即可。',
  };
}

function parseUtcDate(dateKey: string): Date {
  const [y, m, d] = dateKey.split('-').map(Number);
  return new Date(Date.UTC(y || 2026, (m || 1) - 1, d || 1));
}

function getSixtyJiaZiIndex(dateKey: string): number {
  // 驗證基準日：1949-10-01 為甲子日 (index 0)，2000-01-01 為戊午日 (index 54)
  const anchorUtc = Date.UTC(1949, 9, 1);
  const targetUtc = parseUtcDate(dateKey).getTime();
  const diffDays = Math.round((targetUtc - anchorUtc) / 86_400_000);
  return ((diffDays % 60) + 60) % 60;
}

function clampScore(v: number): number {
  return Math.max(58, Math.min(98, Math.round(v)));
}

const WEEKDAY_ZODIAC_THEMES: Array<{
  planet: string;
  delta: number;
  workDelta: number;
  socialDelta: number;
  summary: string;
  tip: string;
}> = [
  {
    planet: '太陽（火象共振）',
    delta: 9,
    workDelta: 6,
    socialDelta: 10,
    summary: '太陽能量與射手火象同頻，自信與視野開闊，適合規劃藍圖與充電。',
    tip: '把握陽光與戶外活動，靈感常在輕鬆對話中浮現。',
  },
  {
    planet: '月亮（情緒感知）',
    delta: 3,
    workDelta: 4,
    socialDelta: 6,
    summary: '直覺與共感力增強，射手座平常偏快節奏，今日放慢半拍更看得清細節。',
    tip: '先完成一件最需要靜心收尾的工作，建立一週好節奏。',
  },
  {
    planet: '火星（行動爆發）',
    delta: 7,
    workDelta: 10,
    socialDelta: 3,
    summary: '火象行動力拉滿！非常適合攻堅技術難題與快速推進待辦清單。',
    tip: '留意別一次開太多戰線，集中火力先拿下最關鍵任務。',
  },
  {
    planet: '水星（溝通思考）',
    delta: 6,
    workDelta: 9,
    socialDelta: 8,
    summary: '表達力與邏輯清晰度高，利於撰寫規格、技術討論與跨組協調。',
    tip: '把複雜結論條列化寫下來，能大幅減少反覆確認的成本。',
  },
  {
    planet: '木星（射手守護星 ★）',
    delta: 12,
    workDelta: 10,
    socialDelta: 11,
    summary: '守護星木星值日！幸運與貴人運同步升溫，嘗試新方法易獲正向回饋。',
    tip: '適合提出優化提案、主動聯繫關鍵夥伴或啟動重要里程碑。',
  },
  {
    planet: '金星（和諧收穫）',
    delta: 8,
    workDelta: 5,
    socialDelta: 11,
    summary: '人際氣氛融洽、合作阻力低，適合收斂本週成果與團隊交流。',
    tip: '給自己一個小獎勵或整理環境，順手為下週鋪路。',
  },
  {
    planet: '土星（沉澱結構）',
    delta: 4,
    workDelta: 8,
    socialDelta: 2,
    summary: '土星帶來難得的紀律感，能幫射手座把發散的點子落地成扎實成果。',
    tip: '適合整理知識庫、盤點進度與建立長期習慣。',
  },
];

export function calculateDailyFortune(dateKey: string): DailyFortuneResult {
  // 本命：1994/12/14 晚子時（23:00-24:00）→ 甲戌年・丙子月・甲戌日・丙子時
  const natalWuXing: Record<WuXing, number> = {
    木: 2,
    火: 2,
    土: 2,
    金: 0,
    水: 2,
  };

  const jiaziIdx = getSixtyJiaZiIndex(dateKey);
  const dayStem = STEMS[jiaziIdx % 10];
  const dayBranch = BRANCHES[jiaziIdx % 12];
  const dayGanZhi = `${dayStem}${dayBranch}`;
  const dayStemElement = STEM_ELEMENT[dayStem];
  const dayBranchElement = BRANCH_ELEMENT[dayBranch];

  // 1. 八字流日計算
  const tenGodInfo = TEN_GOD_FOR_JIA[dayStem];
  const branchRel = evaluateBranchRelations(dayBranch);
  const baziScore = clampScore(76 + tenGodInfo.scoreDelta + branchRel.delta);

  // 2. 五行生剋補缺計算（本命木2火2土2金0水2，冬月甲木最喜金補缺、火土調候生財）
  const combinedCounts: Record<WuXing, number> = { ...natalWuXing };
  combinedCounts[dayStemElement] += 1;
  combinedCounts[dayBranchElement] += 1;

  const todayElements: WuXing[] =
    dayStemElement === dayBranchElement
      ? [dayStemElement]
      : [dayStemElement, dayBranchElement];

  const hasMetal = todayElements.includes('金');
  const hasFire = todayElements.includes('火');
  const hasEarth = todayElements.includes('土');
  const heavyWater = dayStemElement === '水' && dayBranchElement === '水';

  let wuxingScore = 76;
  let favorableMatch: '大吉補運' | '平穩助力' | '調候提醒' = '平穩助力';
  let wuxingAnalysis = '';
  let luckyColor = '暖橘紅／金白色';
  let luckyColorHex = '#ea580c';
  let luckyDirection = '正西方・正南方';
  let luckyNumber = '4、9';

  if (hasMetal && (hasFire || hasEarth)) {
    wuxingScore = 94;
    favorableMatch = '大吉補運';
    wuxingAnalysis = `今日流日帶「${todayElements.join('＋')}」：既補齊原局明面所缺之「金」（增強決斷、規範與執行力），又兼得「${hasFire ? '火暖調候' : '土生金財'}」，五行氣場最為圓融！`;
    luckyColor = '香檳金・琥珀橘';
    luckyColorHex = '#d97706';
    luckyDirection = '正西方・東北方';
    luckyNumber = '4、7、9';
  } else if (hasMetal) {
    wuxingScore = 90;
    favorableMatch = '大吉補運';
    wuxingAnalysis = `原局四柱明面缺金（僅藏戌中辛金），今日流日逢「金」正好補齊官殺修枝之力，思路格外俐落，利於做決策、訂規格與收斂專案。`;
    luckyColor = '銀白色・暖杏色';
    luckyColorHex = '#64748b';
    luckyDirection = '正西方・西北方';
    luckyNumber = '4、9';
  } else if (hasFire || hasEarth) {
    wuxingScore = 87;
    favorableMatch = '大吉補運';
    wuxingAnalysis = `原局生於冬月（丙子月、晚子時），今日逢「${todayElements.join('、')}」助雙丙暖局並穩固財星，能量充沛、行動順手，適合主動推進高價值工作。`;
    luckyColor = '暖珊瑚紅・大地金';
    luckyColorHex = '#ea580c';
    luckyDirection = '正南方・西南方';
    luckyNumber = '2、5、7';
  } else if (heavyWater) {
    wuxingScore = 69;
    favorableMatch = '調候提醒';
    wuxingAnalysis = `今日雙水疊加原局二子水，寒濕之氣偏重，容易想得深但起手偏慢。建議穿戴暖色或金屬飾品補火金，喝熱飲提振陽氣，採小步快跑策略。`;
    luckyColor = '暖酒紅・琥珀黃（補火土）';
    luckyColorHex = '#dc2626';
    luckyDirection = '正南方';
    luckyNumber = '2、7';
  } else {
    wuxingScore = 79;
    favorableMatch = '平穩助力';
    wuxingAnalysis = `今日「${todayElements.join('、')}」與甲木日主同氣相生，基礎能量平穩；原局缺金可透過列出明確檢查清單（Checklist）補強紀律感。`;
    luckyColor = '米白色・淺金色（補金）';
    luckyColorHex = '#ca8a04';
    luckyDirection = '正西方';
    luckyNumber = '3、8、9';
  }

  // 3. 射手座（♐）當日星座運勢
  const dt = parseUtcDate(dateKey);
  const weekday = dt.getUTCDay();
  const dayOfMonth = dt.getUTCDate();
  const monthNum = dt.getUTCMonth() + 1;
  const wdTheme = WEEKDAY_ZODIAC_THEMES[weekday];
  // 射手月 (11/22–12/21) 太陽回歸主場加分
  const isSagSeason = (monthNum === 11 && dayOfMonth >= 22) || (monthNum === 12 && dayOfMonth <= 21);
  const cycleWave = ((dayOfMonth * 7 + monthNum * 3) % 9) - 4; // -4..+4 微幅日運波動
  const zodiacScore = clampScore(77 + wdTheme.delta + (isSagSeason ? 5 : 0) + cycleWave);
  const workScore = clampScore(75 + wdTheme.workDelta + (hasMetal || hasFire ? 4 : 0) + Math.round(cycleWave / 2));
  const socialScore = clampScore(76 + wdTheme.socialDelta + (branchRel.tags.some((t) => t.includes('合')) ? 5 : 0));

  const overallScore = clampScore(baziScore * 0.4 + wuxingScore * 0.35 + zodiacScore * 0.25);
  const overallLevel =
    overallScore >= 88
      ? '大吉 · 氣勢如虹'
      : overallScore >= 80
        ? '中吉 · 穩健順行'
        : overallScore >= 72
          ? '小吉 · 步步為營'
          : '平運 · 守中調候';

  return {
    dateKey,
    birthProfile: {
      solarDate: '1994/12/14',
      birthHourLabel: '晚子時（23:00–24:00）',
      pillars: {
        year: '甲戌',
        month: '丙子',
        day: '甲戌',
        hour: '丙子',
      },
      dayMaster: '甲木日主（冬月雙丙暖局）',
      zodiacSign: '射手座',
      zodiacSymbol: '♐',
      natalWuXing,
    },
    overallScore,
    overallLevel,
    bazi: {
      dayGanZhi,
      dayStem,
      dayBranch,
      dayStemElement,
      dayBranchElement,
      tenGod: tenGodInfo.name,
      tenGodMeaning: tenGodInfo.meaning,
      branchRelations: branchRel.tags,
      score: baziScore,
      summary: `流日「${dayGanZhi}」（${dayStemElement}${dayBranchElement}）見甲木日主為「${tenGodInfo.name}」：${tenGodInfo.meaning}。${branchRel.note}`,
      advice: tenGodInfo.focus,
    },
    zodiac: {
      sign: '射手座 ♐（火象）',
      rulerPlanet: '木星',
      dayPlanet: wdTheme.planet,
      score: zodiacScore,
      workScore,
      socialScore,
      summary: `${isSagSeason ? '【太陽回歸射手月主場加持】' : ''}${wdTheme.summary}`,
      tip: wdTheme.tip,
    },
    wuxing: {
      todayElements,
      combinedCounts,
      favorableMatch,
      score: wuxingScore,
      analysis: wuxingAnalysis,
      luckyColor,
      luckyColorHex,
      luckyDirection,
      luckyNumber,
    },
  };
}
