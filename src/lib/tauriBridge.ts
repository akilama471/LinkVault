import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { readText } from '@tauri-apps/plugin-clipboard-manager';

export function getAssetUrl(filename: string): string {
  if (typeof window !== 'undefined') {
    const win = window as unknown as { __TAURI_INTERNALS__?: unknown };
    if (win.__TAURI_INTERNALS__) {
      return `http://asset.localhost/${encodeURIComponent(filename)}`;
    }
  }
  return `asset://${filename}`;
}

async function safeInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    throw err instanceof Error ? err : new Error(typeof err === 'string' ? err : String(err));
  }
}

async function okData<T>(cmd: string, args?: Record<string, unknown>): Promise<{ success: true; data: T }> {
  const data = await safeInvoke<T>(cmd, args);
  return { success: true, data };
}

async function ok(cmd: string, args?: Record<string, unknown>): Promise<{ success: true }> {
  await safeInvoke(cmd, args);
  return { success: true };
}

function subscribeEvent<T = void>(eventName: string, callback: (payload: T) => void): () => void {
  let active = true;
  let unlisten: UnlistenFn | null = null;

  listen<T>(eventName, (event) => {
    if (active) {
      callback(event.payload);
    }
  }).then((fn) => {
    if (active) {
      unlisten = fn;
    } else {
      fn();
    }
  });

  return () => {
    active = false;
    if (unlisten) {
      unlisten();
      unlisten = null;
    }
  };
}

export function initTauriBridge(): void {
  if (typeof window === 'undefined') return;
  const win = window as unknown as { electronAPI?: unknown; __TAURI_INTERNALS__?: unknown };
  if (win.electronAPI && !win.__TAURI_INTERNALS__) return;

  win.electronAPI = {
    ping: () => invoke<string>('ping'),
    bookmarks: {
      add: (url: string) => okData('bookmarks_add', { url }),
      getAll: () => okData('bookmarks_get_all'),
      getDeleted: () => okData('bookmarks_get_deleted'),
      search: (query: string) => okData('bookmarks_search', { query }),
      update: (id: number, data: unknown) => okData('bookmarks_update', { id, data }),
      refetch: (id: number) => okData('bookmarks_refetch', { id }),
      delete: (id: number) => ok('bookmarks_delete', { id }),
      bulkDelete: async (ids: number[]) => {
        await invoke('bookmarks_bulk_delete', { ids });
        return { success: true, count: ids.length };
      },
      bulkUpdate: async (ids: number[], data: unknown) => {
        await invoke('bookmarks_bulk_update', { ids, data });
        return { success: true, count: ids.length };
      },
      restore: (id: number) => okData('bookmarks_restore', { id }),
      permanentDelete: (id: number) => ok('bookmarks_permanent_delete', { id }),
      emptyTrash: async () => {
        await invoke('bookmarks_empty_trash');
        return { success: true, count: 0 };
      },
    },
    domains: {
      getAll: () => okData('domains_get_all'),
      refetch: (id: number) => okData('domains_refetch', { id }),
      rename: (id: number, newName: string) => okData('domains_rename', { id, newName }),
      delete: (id: number, deleteBookmarks: boolean) =>
        ok('domains_delete', { id, deleteBookmarks }),
    },
    tags: {
      getAll: () => okData('tags_get_all'),
      create: (name: string) => okData('tags_create', { name }),
      rename: (id: number, newName: string) => okData('tags_rename', { id, newName }),
      delete: (id: number) => ok('tags_delete', { id }),
      getForBookmark: (bookmarkId: number) => okData('tags_get_for_bookmark', { bookmarkId }),
      setForBookmark: (bookmarkId: number, tagNames: string[]) =>
        okData('tags_set_for_bookmark', { bookmarkId, tagNames }),
      bulkAdd: (bookmarkIds: number[], tagNames: string[]) =>
        ok('tags_bulk_add', { bookmarkIds, tagNames }),
      bulkRemove: (bookmarkIds: number[], tagIds: number[]) =>
        ok('tags_bulk_remove', { bookmarkIds, tagIds }),
      getBookmarkIds: (tagId: number) => okData('tags_get_bookmark_ids', { tagId }),
    },
    collections: {
      getAll: () => okData('collections_get_all'),
      getDeleted: () => okData('collections_get_deleted'),
      create: (name: string, description?: string) =>
        okData('collections_create', { name, description }),
      rename: (id: number, newName: string, description?: string) =>
        okData('collections_rename', { id, newName, description }),
      refetch: (id: number) => okData('collections_refetch', { id }),
      delete: (id: number, deleteBookmarks = false) =>
        ok('collections_delete', { id, deleteBookmarks }),
      restore: (id: number) => okData('collections_restore', { id }),
      permanentDelete: (id: number) => ok('collections_permanent_delete', { id }),
      emptyTrash: async () => {
        await invoke('collections_empty_trash');
        return { success: true, count: 0 };
      },
      getForBookmark: (bookmarkId: number) =>
        okData('collections_get_for_bookmark', { bookmarkId }),
      setForBookmark: (bookmarkId: number, colNames: string[]) =>
        okData('collections_set_for_bookmark', { bookmarkId, colNames }),
      bulkAdd: (collectionId: number, bookmarkIds: number[]) =>
        ok('collections_bulk_add', { collectionId, bookmarkIds }),
      getBookmarkIds: (collectionId: number) =>
        okData('collections_get_bookmark_ids', { collectionId }),
    },
    auth: {
      hasPassword: () => invoke<boolean>('auth_has_password'),
      setPassword: (password: string) => ok('auth_set_password', { password }),
      removePassword: () => ok('auth_remove_password'),
      verifyPassword: async (password: string) => {
        const success = await invoke<boolean>('auth_verify_password', { password });
        return { success };
      },
      lock: () => ok('auth_lock'),
    },
    backup: {
      export: () => invoke('backup_export'),
      import: () => invoke('backup_import'),
      wipeData: () => invoke('backup_wipe_data'),
    },
    browserImport: {
      getProfiles: (browser: string) => okData('import_get_profiles', { browser }),
      extract: (browser: string, profilePath: string) =>
        okData('import_extract', { browser, profilePath }),
      execute: (bookmarks: { title: string; url: string }[]) =>
        okData('import_execute', { bookmarks }),
    },
    browser: {
      getDefault: () => okData<string>('settings_get_default_browser'),
      setDefault: (browser: string) => ok('settings_set_default_browser', { browser }),
      getStatuses: () => okData('settings_get_browser_statuses'),
      setCustomPath: (browser: string, customPath: string) =>
        ok('settings_set_custom_browser_path', { browser, customPath }),
      clearCustomPath: (browser: string) =>
        ok('settings_clear_custom_browser_path', { browser }),
      browseExecutable: (browser: string) =>
        invoke('settings_browse_browser_executable', { browser }),
      openUrl: (url: string, browserName?: string) =>
        invoke('browser_open_url', { url, browserName }),
    },
    settings: {
      getShowHiddenBookmarks: () => okData<boolean>('settings_get_show_hidden_bookmarks'),
      setShowHiddenBookmarks: (show: boolean) =>
        ok('settings_set_show_hidden_bookmarks', { show }),
      getSpaFallback: () => okData<boolean>('settings_get_spa_fallback'),
      setSpaFallback: (enabled: boolean) => ok('settings_set_spa_fallback', { enabled }),
    },
    assets: {
      getStorageStats: () => okData('assets_get_storage_stats'),
      vacuum: () => okData('assets_vacuum'),
    },
    database: {
      getStats: () => okData('database_get_stats'),
      optimize: () => okData('database_optimize'),
    },
    events: {
      onBookmarksUpdated: (cb: () => void) => subscribeEvent('bookmarks:updated', () => cb()),
      onShowHiddenUpdated: (cb: (show: boolean) => void) =>
        subscribeEvent<boolean>('settings:show-hidden-updated', cb),
      onSpaFallbackUpdated: (cb: (enabled: boolean) => void) =>
        subscribeEvent<boolean>('settings:spa-fallback-updated', cb),
      onDomainsUpdated: (cb: () => void) => subscribeEvent('domains:updated', () => cb()),
      onCollectionsUpdated: (cb: () => void) => subscribeEvent('collections:updated', () => cb()),
      onTagsUpdated: (cb: () => void) => subscribeEvent('tags:updated', () => cb()),
      onJobsUpdated: (cb: () => void) => subscribeEvent('jobs:logs-updated', () => cb()),
      onAuditorProgress: (cb: (progress: unknown) => void) =>
        subscribeEvent('auditor:progress', cb),
      onAuditorCompleted: (cb: (summary: unknown) => void) =>
        subscribeEvent('auditor:completed', cb),
      onAuditorUpdated: (cb: () => void) => subscribeEvent('auditor:updated', () => cb()),
      onAuthUnlocked: (cb: () => void) => subscribeEvent('auth:unlocked', () => cb()),
    },
    auditor: {
      startHealthCheck: (options?: { forceRecheck?: boolean; onlyFlagged?: boolean }) =>
        ok('auditor_start_health_check', { options }),
      stopHealthCheck: () => ok('auditor_stop_health_check'),
      getProgress: () => okData('auditor_get_progress'),
      checkBookmark: (id: number) => okData('auditor_check_bookmark', { id }),
      getSummary: () => okData('auditor_get_summary'),
      getDuplicates: () => okData('auditor_get_duplicates'),
      mergeDuplicates: (primaryId: number, duplicateIds: number[], moveToTrash = true) =>
        okData('auditor_merge_duplicates', { primaryId, duplicateIds, moveToTrash }),
    },
    exchange: {
      export: (options: unknown) => invoke('exchange_export', { options }),
      importHtml: () => invoke('exchange_import_html'),
      getMetadata: () => invoke('exchange_get_metadata'),
    },
    jobs: {
      getEnrichmentLogs: () => invoke('jobs_get_enrichment_logs'),
    },
    clipboard: {
      readText: () => readText(),
    },
  };
}
