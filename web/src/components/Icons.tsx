import React from 'react';
import type { StaticFileType } from '../types/companion';

export interface IconProps extends React.SVGProps<SVGSVGElement> {
  size?: number;
}

const BaseIcon: React.FC<IconProps & { children: React.ReactNode }> = ({
  size = 16,
  className = '',
  children,
  ...rest
}) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth={1.75}
    strokeLinecap="round"
    strokeLinejoin="round"
    className={`ui-icon ${className}`.trim()}
    aria-hidden="true"
    {...rest}
  >
    {children}
  </svg>
);

export const IconSidebar: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <rect x="3" y="4" width="18" height="16" rx="2" />
    <line x1="9" y1="4" x2="9" y2="20" />
  </BaseIcon>
);

export const IconBookOpen: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M2 6a2 2 0 0 1 2-2h6a3 3 0 0 1 2 1 3 3 0 0 1 2-1h6a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-6a2 2 0 0 0-2 1 2 2 0 0 0-2-1H4a2 2 0 0 1-2-2V6z" />
    <line x1="12" y1="5" x2="12" y2="21" />
  </BaseIcon>
);

export const IconListTree: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M21 6H10" />
    <path d="M21 12H10" />
    <path d="M21 18H10" />
    <path d="M3 6h2" />
    <path d="M3 12h2" />
    <path d="M3 18h2" />
  </BaseIcon>
);

export const IconSearch: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <circle cx="11" cy="11" r="7" />
    <path d="m20 20-3.5-3.5" />
  </BaseIcon>
);

export const IconSettings: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <circle cx="12" cy="12" r="3" />
    <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.08a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.08a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
  </BaseIcon>
);

export const IconPlus: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M12 5v14" />
    <path d="M5 12h14" />
  </BaseIcon>
);

export const IconFolder: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M3 6a2 2 0 0 1 2-2h4.6a2 2 0 0 1 1.6.8l1.2 1.6a2 2 0 0 0 1.6.8H19a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z" />
  </BaseIcon>
);

export const IconFolderOpen: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M3 6a2 2 0 0 1 2-2h4.5a2 2 0 0 1 1.6.8L12.3 6H19a2 2 0 0 1 2 2v2" />
    <path d="M3 10h18l-1.6 8a2 2 0 0 1-2 1.6H6.6a2 2 0 0 1-2-1.6L3 10z" />
  </BaseIcon>
);

export const IconFileText: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" />
    <path d="M14 2v6h6" />
    <line x1="8" y1="13" x2="16" y2="13" />
    <line x1="8" y1="17" x2="13" y2="17" />
  </BaseIcon>
);

export const IconFileCode: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" />
    <path d="M14 2v6h6" />
    <path d="m10 13-2 2 2 2" />
    <path d="m14 13 2 2-2 2" />
  </BaseIcon>
);

export const IconFileJson: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M8 4a2 2 0 0 0-2 2v3a2 2 0 0 1-2 2 2 2 0 0 1 2 2v3a2 2 0 0 0 2 2" />
    <path d="M16 4a2 2 0 0 1 2 2v3a2 2 0 0 0 2 2 2 2 0 0 0-2 2v3a2 2 0 0 1-2 2" />
  </BaseIcon>
);

export const IconImage: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <rect x="3" y="4" width="18" height="16" rx="2" />
    <circle cx="8.5" cy="9.5" r="1.5" />
    <path d="m21 16-5-5-6 6-2.5-2.5L3 19" />
  </BaseIcon>
);

export const IconTable: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <rect x="3" y="4" width="18" height="16" rx="2" />
    <line x1="3" y1="10" x2="21" y2="10" />
    <line x1="9" y1="10" x2="9" y2="20" />
  </BaseIcon>
);

export const IconGlobe: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <circle cx="12" cy="12" r="9" />
    <line x1="3" y1="12" x2="21" y2="12" />
    <path d="M12 3a14 14 0 0 1 0 18 14 14 0 0 1 0-18z" />
  </BaseIcon>
);

export const IconChevronRight: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="m9 6 6 6-6 6" />
  </BaseIcon>
);

export const IconChevronDown: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="m6 9 6 6 6-6" />
  </BaseIcon>
);

export const IconArrowLeft: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M19 12H5" />
    <path d="m11 18-6-6 6-6" />
  </BaseIcon>
);

export const IconArrowRight: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M5 12h14" />
    <path d="m13 6 6 6-6 6" />
  </BaseIcon>
);

export const IconMore: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <circle cx="5" cy="12" r="1.4" fill="currentColor" stroke="none" />
    <circle cx="12" cy="12" r="1.4" fill="currentColor" stroke="none" />
    <circle cx="19" cy="12" r="1.4" fill="currentColor" stroke="none" />
  </BaseIcon>
);

export const IconEdit: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M12 20h9" />
    <path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z" />
  </BaseIcon>
);

export const IconTrash: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M3 6h18" />
    <path d="M8 6V4a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v2" />
    <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6" />
    <line x1="10" y1="11" x2="10" y2="17" />
    <line x1="14" y1="11" x2="14" y2="17" />
  </BaseIcon>
);

export const IconTag: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M12 2H5a2 2 0 0 0-2 2v7l8.6 8.6a2 2 0 0 0 2.8 0l5.2-5.2a2 2 0 0 0 0-2.8Z" />
    <circle cx="7.5" cy="7.5" r="1.2" fill="currentColor" stroke="none" />
  </BaseIcon>
);

export const IconZap: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M13 2 4 14h7l-1 8 9-12h-7l1-8z" />
  </BaseIcon>
);

export const IconActivity: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <polyline points="22 12 18 12 15 21 9 3 6 12 2 12" />
  </BaseIcon>
);

export const IconRefresh: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M21 12a9 9 0 1 1-2.64-6.36" />
    <path d="M21 3v6h-6" />
  </BaseIcon>
);

export const IconDownload: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M12 3v12" />
    <path d="m7 10 5 5 5-5" />
    <path d="M5 20h14" />
  </BaseIcon>
);

export const IconCopy: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <rect x="9" y="9" width="11" height="11" rx="2" />
    <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
  </BaseIcon>
);

export const IconCheck: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M20 6 9 17l-5-5" />
  </BaseIcon>
);

export const IconX: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M18 6 6 18" />
    <path d="m6 6 12 12" />
  </BaseIcon>
);

export const IconPin: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M12 17v5" />
    <path d="M8 3h8l-1 6 3 3v2H6v-2l3-3-1-6z" />
  </BaseIcon>
);

export const IconPlay: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <polygon points="6 4 20 12 6 20 6 4" fill="currentColor" stroke="none" />
  </BaseIcon>
);

export const IconPause: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <rect x="6" y="4" width="4" height="16" rx="1" fill="currentColor" stroke="none" />
    <rect x="14" y="4" width="4" height="16" rx="1" fill="currentColor" stroke="none" />
  </BaseIcon>
);

export const IconSave: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z" />
    <polyline points="17 21 17 13 7 13 7 21" />
    <polyline points="7 3 7 8 15 8" />
  </BaseIcon>
);

export const IconColumns: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <rect x="3" y="4" width="18" height="16" rx="2" />
    <line x1="12" y1="4" x2="12" y2="20" />
  </BaseIcon>
);

export const IconSparkle: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="m12 3 1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3z" />
  </BaseIcon>
);

export const IconExternal: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M14 3h7v7" />
    <path d="M10 14 21 3" />
    <path d="M19 14v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h5" />
  </BaseIcon>
);

export const IconAlert: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <circle cx="12" cy="12" r="9" />
    <line x1="12" y1="8" x2="12" y2="12" />
    <circle cx="12" cy="16" r="0.8" fill="currentColor" stroke="none" />
  </BaseIcon>
);

export const IconCloud: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M17.5 19H7a4 4 0 0 1-.5-7.97A5.5 5.5 0 0 1 17.2 9.5a3.5 3.5 0 0 1 .3 9.5Z" />
    <path d="M12 16v-5" />
    <path d="m9.5 13.5 2.5-2.5 2.5 2.5" />
  </BaseIcon>
);

export const IconMessage: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M21 12a8.5 8.5 0 0 1-8.5 8.5c-1.4 0-2.7-.3-3.9-.9L3 21l1.4-5.1A8.5 8.5 0 1 1 21 12Z" />
  </BaseIcon>
);

export const IconClock: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <circle cx="12" cy="12" r="9" />
    <polyline points="12 7 12 12 15 14" />
  </BaseIcon>
);

export const IconCalendar: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <rect x="3" y="5" width="18" height="16" rx="2" />
    <line x1="16" y1="3" x2="16" y2="7" />
    <line x1="8" y1="3" x2="8" y2="7" />
    <line x1="3" y1="10" x2="21" y2="10" />
  </BaseIcon>
);

export const IconUpload: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M12 15V3" />
    <path d="m7 8 5-5 5 5" />
    <path d="M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2" />
  </BaseIcon>
);

export const IconUser: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <circle cx="12" cy="8" r="4" />
    <path d="M4 20a8 8 0 0 1 16 0" />
  </BaseIcon>
);

export const IconSprout: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M7 20h10" />
    <path d="M12 20v-9" />
    <path d="M12 11C12 6.5 8 4 4 4c0 4 2.5 7 8 7z" />
    <path d="M12 11c0-4.5 4-7 8-7 0 4-2.5 7-8 7z" />
  </BaseIcon>
);

export const IconCheckSquare: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <rect x="3" y="3" width="18" height="18" rx="3" />
    <path d="m8.5 12 2.5 2.5 5-5.5" />
  </BaseIcon>
);

export const IconBriefcase: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <rect x="3" y="7" width="18" height="13" rx="2" />
    <path d="M8 7V5a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
    <path d="M3 12h18" />
  </BaseIcon>
);

export const IconSend: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M22 2 11 13" />
    <path d="M22 2 15 22l-4-9-9-4 20-7z" />
  </BaseIcon>
);

export const IconTrophy: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M6 9H4a2 2 0 0 1-2-2V5h4" />
    <path d="M18 9h2a2 2 0 0 0 2-2V5h-4" />
    <path d="M6 4h12v6a6 6 0 0 1-12 0V4z" />
    <path d="M12 16v4" />
    <path d="M8 20h8" />
  </BaseIcon>
);

export const IconEye: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z" />
    <circle cx="12" cy="12" r="3" />
  </BaseIcon>
);

export const IconEyeOff: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M9.88 9.88a3 3 0 1 0 4.24 4.24" />
    <path d="M10.73 5.08A10.43 10.43 0 0 1 12 5c6.5 0 10 7 10 7a13.16 13.16 0 0 1-1.67 2.68" />
    <path d="M6.61 6.61A13.53 13.53 0 0 0 2 12s3.5 7 10 7a9.74 9.74 0 0 0 5.39-1.61" />
    <line x1="2" y1="2" x2="22" y2="22" />
  </BaseIcon>
);

export const IconGitLab: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <path d="M22.65 14.39L12 22.13 1.35 14.39a.84.84 0 0 1-.3-.94l1.22-3.78 2.44-7.51A.42.42 0 0 1 4.82 2a.43.43 0 0 1 .58 0 .42.42 0 0 1 .11.18l2.44 7.49h8.1l2.44-7.51A.42.42 0 0 1 18.6 2a.43.43 0 0 1 .58 0 .42.42 0 0 1 .11.18l2.44 7.51L23 13.45a.84.84 0 0 1-.35.94z" />
  </BaseIcon>
);

export const IconPresentation: React.FC<IconProps> = (p) => (
  <BaseIcon {...p}>
    <rect x="2" y="3" width="20" height="14" rx="2" />
    <line x1="8" y1="21" x2="16" y2="21" />
    <line x1="12" y1="17" x2="12" y2="21" />
    <path d="M7 11l3-3 2 2 5-5" />
  </BaseIcon>
);

export const FileTypeIcon: React.FC<{ fileType: StaticFileType | null; size?: number }> = ({
  fileType,
  size = 15,
}) => {
  switch (fileType) {
    case 'markdown':
      return <IconBookOpen size={size} />;
    case 'json':
      return <IconFileJson size={size} />;
    case 'code':
      return <IconFileCode size={size} />;
    case 'image':
      return <IconImage size={size} />;
    case 'csv':
      return <IconTable size={size} />;
    case 'html':
      return <IconGlobe size={size} />;
    default:
      return <IconFileText size={size} />;
  }
};
