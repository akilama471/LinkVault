import React from 'react';
import {
  Star,
  Flag,
  Hash,
  Folder,
  EyeOff,
  Trash2,
  X,
  CheckSquare,
  Square,
} from 'lucide-react';
import clsx from 'clsx';

interface BulkActionBarProps {
  selectedCount: number;
  totalVisibleCount: number;
  isAllVisibleSelected: boolean;
  isAllSelectedFavorite?: boolean;
  isAllSelectedImportant?: boolean;
  onToggleSelectAllVisible: () => void;
  onOpenBulkTag: () => void;
  onOpenBulkCollection: () => void;
  onOpenBulkHideMode: () => void;
  onOpenBulkDelete: () => void;
  onBulkFavorite: (isFavorite: boolean) => void;
  onBulkImportant: (isImportant: boolean) => void;
  onClearSelection: () => void;
}

export const BulkActionBar: React.FC<BulkActionBarProps> = ({
  selectedCount,
  totalVisibleCount,
  isAllVisibleSelected,
  isAllSelectedFavorite = false,
  isAllSelectedImportant = false,
  onToggleSelectAllVisible,
  onOpenBulkTag,
  onOpenBulkCollection,
  onOpenBulkHideMode,
  onOpenBulkDelete,
  onBulkFavorite,
  onBulkImportant,
  onClearSelection,
}) => {
  if (selectedCount === 0) return null;

  return (
    <div
      className="sticky bottom-4 z-40 flex justify-center w-full mt-4 pointer-events-none animate-in slide-in-from-bottom-6 fade-in duration-200"
      role="toolbar"
      aria-label="Bulk actions toolbar"
    >
      <div className="pointer-events-auto max-w-full bg-white/95 dark:bg-slate-900/95 text-slate-800 dark:text-slate-100 backdrop-blur-xl px-2.5 py-2 lg:px-4 lg:py-2.5 rounded-2xl shadow-2xl shadow-slate-900/15 dark:shadow-black/60 border border-slate-200/90 dark:border-slate-700/80 ring-1 ring-slate-900/5 dark:ring-white/10 flex items-center gap-1.5 lg:gap-2.5">
        {/* Select all visible toggle */}
        <button
          type="button"
          onClick={onToggleSelectAllVisible}
          className="flex items-center gap-1.5 p-2 lg:px-2.5 lg:py-1.5 rounded-xl text-xs font-medium text-slate-600 dark:text-slate-300 hover:text-slate-900 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors cursor-pointer shrink-0"
          title={
            isAllVisibleSelected
              ? 'Deselect all visible'
              : `Select all ${totalVisibleCount} on this page (Ctrl+A)`
          }
        >
          {isAllVisibleSelected ? (
            <CheckSquare className="w-4 h-4 text-blue-600 dark:text-blue-400" />
          ) : (
            <Square className="w-4 h-4 text-slate-400 dark:text-slate-400" />
          )}
          <span className="hidden lg:inline">
            {isAllVisibleSelected ? 'Deselect Page' : 'Select Page'}
          </span>
        </button>

        {/* Selected count pill */}
        <div className="flex items-center gap-1 px-2.5 py-1 rounded-full bg-blue-600 text-white text-xs font-bold shadow-xs shrink-0">
          <span>{selectedCount}</span>
          <span className="font-medium text-blue-100 hidden lg:inline">selected</span>
        </div>

        <div className="h-5 w-px bg-slate-200 dark:bg-slate-700/80 shrink-0" />

        {/* Actions group (no horizontal scrollbar; icons on compact screens, labels on lg+) */}
        <div className="flex items-center gap-1 lg:gap-1.5">
          {/* Add / Remove Tags */}
          <button
            type="button"
            onClick={onOpenBulkTag}
            className="flex items-center gap-1.5 p-2 lg:px-2.5 lg:py-1.5 rounded-xl text-xs font-medium text-slate-700 dark:text-slate-200 hover:text-slate-900 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors cursor-pointer shrink-0"
            title="Add or remove tags for selected bookmarks"
          >
            <Hash className="w-4 h-4 text-emerald-500 dark:text-emerald-400" />
            <span className="hidden lg:inline">Tags</span>
          </button>

          {/* Add to Collection */}
          <button
            type="button"
            onClick={onOpenBulkCollection}
            className="flex items-center gap-1.5 p-2 lg:px-2.5 lg:py-1.5 rounded-xl text-xs font-medium text-slate-700 dark:text-slate-200 hover:text-slate-900 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors cursor-pointer shrink-0"
            title="Add selected bookmarks to collection"
          >
            <Folder className="w-4 h-4 text-indigo-500 dark:text-indigo-400" />
            <span className="hidden lg:inline">Collection</span>
          </button>

          {/* Change Hide Mode */}
          <button
            type="button"
            onClick={onOpenBulkHideMode}
            className="flex items-center gap-1.5 p-2 lg:px-2.5 lg:py-1.5 rounded-xl text-xs font-medium text-slate-700 dark:text-slate-200 hover:text-slate-900 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors cursor-pointer shrink-0"
            title="Change Hide Mode (Method 1 / Method 2 / Visible)"
          >
            <EyeOff className="w-4 h-4 text-purple-500 dark:text-purple-400" />
            <span className="hidden lg:inline">Visibility</span>
          </button>

          {/* Favorite toggle */}
          <button
            type="button"
            onClick={() => onBulkFavorite(!isAllSelectedFavorite)}
            className={clsx(
              'p-2 rounded-xl transition-colors cursor-pointer shrink-0',
              isAllSelectedFavorite
                ? 'text-amber-500 dark:text-amber-400 bg-amber-50 dark:bg-amber-500/15'
                : 'text-slate-500 dark:text-slate-300 hover:text-amber-500 dark:hover:text-amber-400 hover:bg-slate-100 dark:hover:bg-slate-800'
            )}
            title={
              isAllSelectedFavorite
                ? `Remove from favorites (${selectedCount})`
                : `Star all selected (${selectedCount})`
            }
          >
            <Star className="w-4 h-4" fill={isAllSelectedFavorite ? 'currentColor' : 'none'} />
          </button>

          {/* Important toggle */}
          <button
            type="button"
            onClick={() => onBulkImportant(!isAllSelectedImportant)}
            className={clsx(
              'p-2 rounded-xl transition-colors cursor-pointer shrink-0',
              isAllSelectedImportant
                ? 'text-rose-500 dark:text-rose-400 bg-rose-50 dark:bg-rose-500/15'
                : 'text-slate-500 dark:text-slate-300 hover:text-rose-500 dark:hover:text-rose-400 hover:bg-slate-100 dark:hover:bg-slate-800'
            )}
            title={
              isAllSelectedImportant
                ? `Remove priority flag (${selectedCount})`
                : `Mark all as important (${selectedCount})`
            }
          >
            <Flag className="w-4 h-4" fill={isAllSelectedImportant ? 'currentColor' : 'none'} />
          </button>

          <div className="h-5 w-px bg-slate-200 dark:bg-slate-700/80 mx-0.5 shrink-0" />

          {/* Move to Recycle Bin */}
          <button
            type="button"
            onClick={onOpenBulkDelete}
            className="flex items-center gap-1.5 p-2 lg:px-2.5 lg:py-1.5 rounded-xl text-xs font-medium text-rose-600 dark:text-rose-300 hover:text-white hover:bg-rose-600 transition-colors cursor-pointer shrink-0"
            title="Move selected bookmarks to Recycle Bin (Del)"
          >
            <Trash2 className="w-4 h-4" />
            <span className="hidden lg:inline">Recycle Bin</span>
          </button>
        </div>

        <div className="h-5 w-px bg-slate-200 dark:bg-slate-700/80 shrink-0" />

        {/* Clear selection */}
        <button
          type="button"
          onClick={onClearSelection}
          className="p-1.5 text-slate-400 hover:text-slate-800 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-slate-800 rounded-xl transition-colors cursor-pointer shrink-0"
          title="Clear selection (Esc)"
          aria-label="Clear selection"
        >
          <X className="w-4 h-4" />
        </button>
      </div>
    </div>
  );
};
