import type {
  AssetStorageStats,
  AuditSummary,
  Bookmark,
  Collection,
  DatabaseOptimizationResult,
  DatabaseStorageStats,
  Domain,
  DuplicateGroup,
  ExportFilterOptions,
  HealthCheckProgress,
  HtmlImportResult,
  Tag,
  VacuumResult,
} from './models';
import type { BrowserStatusInfo } from './browser';

export interface IpcResponse<T = unknown> {
  success: boolean;
  data?: T;
  error?: string;
  count?: number;
  canceled?: boolean;
  total?: number;
  filePath?: string;
  path?: string;
  notFound?: boolean;
  browser?: string;
}

export interface JobLogEntry {
  id: number;
  timestamp: string;
  bookmarkId: number;
  url: string;
  status: 'processing' | 'success' | 'error';
  message: string;
}

export interface BrowserProfileInfo {
  id: string;
  name: string;
  path: string;
}

export interface ElectronAPI {
  ping: () => Promise<string>;
  bookmarks: {
    add: (url: string) => Promise<IpcResponse<Bookmark>>;
    getAll: () => Promise<IpcResponse<Bookmark[]>>;
    getDeleted: () => Promise<IpcResponse<Bookmark[]>>;
    search: (query: string) => Promise<IpcResponse<Bookmark[]>>;
    update: (id: number, data: Partial<Bookmark>) => Promise<IpcResponse<Bookmark>>;
    refetch: (id: number) => Promise<IpcResponse<Bookmark>>;
    delete: (id: number) => Promise<IpcResponse>;
    bulkDelete: (ids: number[]) => Promise<IpcResponse>;
    bulkUpdate: (ids: number[], data: Partial<Bookmark>) => Promise<IpcResponse>;
    restore: (id: number) => Promise<IpcResponse<Bookmark>>;
    permanentDelete: (id: number) => Promise<IpcResponse>;
    emptyTrash: () => Promise<IpcResponse>;
  };
  domains: {
    getAll: () => Promise<IpcResponse<Domain[]>>;
    refetch: (id: number) => Promise<IpcResponse<Domain>>;
    rename: (id: number, newName: string) => Promise<IpcResponse<Domain>>;
    delete: (id: number, deleteBookmarks: boolean) => Promise<IpcResponse>;
  };
  tags: {
    getAll: () => Promise<IpcResponse<Tag[]>>;
    create: (name: string) => Promise<IpcResponse<Tag>>;
    rename: (id: number, newName: string) => Promise<IpcResponse<Tag>>;
    delete: (id: number) => Promise<IpcResponse>;
    getForBookmark: (bookmarkId: number) => Promise<IpcResponse<Tag[]>>;
    setForBookmark: (bookmarkId: number, tagNames: string[]) => Promise<IpcResponse<Tag[]>>;
    bulkAdd: (bookmarkIds: number[], tagNames: string[]) => Promise<IpcResponse>;
    bulkRemove: (bookmarkIds: number[], tagIds: number[]) => Promise<IpcResponse>;
    getBookmarkIds: (tagId: number) => Promise<IpcResponse<number[]>>;
  };
  collections: {
    getAll: () => Promise<IpcResponse<Collection[]>>;
    getDeleted: () => Promise<IpcResponse<Collection[]>>;
    create: (name: string, description?: string) => Promise<IpcResponse<Collection>>;
    rename: (id: number, newName: string, description?: string) => Promise<IpcResponse<Collection>>;
    refetch: (id: number) => Promise<IpcResponse>;
    delete: (id: number, deleteBookmarks?: boolean) => Promise<IpcResponse>;
    restore: (id: number) => Promise<IpcResponse<Collection>>;
    permanentDelete: (id: number) => Promise<IpcResponse>;
    emptyTrash: () => Promise<IpcResponse>;
    getForBookmark: (bookmarkId: number) => Promise<IpcResponse<Collection[]>>;
    setForBookmark: (bookmarkId: number, colNames: string[]) => Promise<IpcResponse<Collection[]>>;
    bulkAdd: (collectionId: number, bookmarkIds: number[]) => Promise<IpcResponse>;
    getBookmarkIds: (collectionId: number) => Promise<IpcResponse<number[]>>;
  };
  auth: {
    hasPassword: () => Promise<boolean>;
    setPassword: (password: string) => Promise<IpcResponse>;
    removePassword: () => Promise<IpcResponse>;
    verifyPassword: (password: string) => Promise<IpcResponse>;
    lock: () => Promise<IpcResponse>;
  };
  backup: {
    export: () => Promise<IpcResponse>;
    import: () => Promise<IpcResponse>;
    wipeData: () => Promise<IpcResponse>;
  };
  browserImport: {
    getProfiles: (browser: string) => Promise<IpcResponse<BrowserProfileInfo[]>>;
    extract: (browser: string, profilePath: string) => Promise<IpcResponse<{ title: string; url: string }[]>>;
    execute: (
      bookmarks: { title: string; url: string }[]
    ) => Promise<IpcResponse<number | { imported: number; duplicates: number; total: number }>>;
  };
  browser: {
    getDefault: () => Promise<IpcResponse<string>>;
    setDefault: (browser: string) => Promise<IpcResponse>;
    getStatuses: () => Promise<IpcResponse<Record<string, BrowserStatusInfo>>>;
    setCustomPath: (browser: string, customPath: string) => Promise<IpcResponse>;
    clearCustomPath: (browser: string) => Promise<IpcResponse>;
    browseExecutable: (browser: string) => Promise<IpcResponse>;
    openUrl: (url: string, browserName?: string) => Promise<IpcResponse>;
  };
  settings: {
    getShowHiddenBookmarks: () => Promise<IpcResponse<boolean>>;
    setShowHiddenBookmarks: (show: boolean) => Promise<IpcResponse>;
    getSpaFallback: () => Promise<IpcResponse<boolean>>;
    setSpaFallback: (enabled: boolean) => Promise<IpcResponse>;
  };
  assets: {
    getStorageStats: () => Promise<IpcResponse<AssetStorageStats>>;
    vacuum: () => Promise<IpcResponse<VacuumResult>>;
  };
  database: {
    getStats: () => Promise<IpcResponse<DatabaseStorageStats>>;
    optimize: () => Promise<IpcResponse<DatabaseOptimizationResult>>;
  };
  events: {
    onBookmarksUpdated: (cb: () => void) => () => void;
    onShowHiddenUpdated: (cb: (show: boolean) => void) => () => void;
    onSpaFallbackUpdated: (cb: (enabled: boolean) => void) => () => void;
    onDomainsUpdated: (cb: () => void) => () => void;
    onCollectionsUpdated: (cb: () => void) => () => void;
    onTagsUpdated: (cb: () => void) => () => void;
    onJobsUpdated: (cb: () => void) => () => void;
    onAuditorProgress: (cb: (progress: HealthCheckProgress) => void) => () => void;
    onAuditorCompleted: (cb: (summary: AuditSummary) => void) => () => void;
    onAuditorUpdated: (cb: () => void) => () => void;
    onAuthUnlocked: (cb: () => void) => () => void;
  };
  auditor: {
    startHealthCheck: (options?: { forceRecheck?: boolean; onlyFlagged?: boolean }) => Promise<IpcResponse>;
    stopHealthCheck: () => Promise<IpcResponse>;
    getProgress: () => Promise<IpcResponse<HealthCheckProgress>>;
    checkBookmark: (id: number) => Promise<IpcResponse<Bookmark>>;
    getSummary: () => Promise<IpcResponse<AuditSummary>>;
    getDuplicates: () => Promise<IpcResponse<DuplicateGroup[]>>;
    mergeDuplicates: (
      primaryId: number,
      duplicateIds: number[],
      moveToTrash?: boolean
    ) => Promise<IpcResponse<boolean>>;
  };
  exchange: {
    export: (options: ExportFilterOptions) => Promise<IpcResponse>;
    importHtml: () => Promise<IpcResponse<HtmlImportResult>>;
    getMetadata: () => Promise<
      IpcResponse<{
        totalBookmarks: number;
        collections: { id: number; name: string }[];
        tags: { id: number; name: string }[];
      }>
    >;
  };
  jobs: {
    getEnrichmentLogs: () => Promise<JobLogEntry[]>;
  };
  clipboard: {
    readText: () => Promise<string> | string;
  };
}

declare global {
  interface Window {
    electronAPI: ElectronAPI;
  }
}
