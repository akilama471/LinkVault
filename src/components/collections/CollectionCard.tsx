import React, { useState, useRef, useEffect } from 'react';
import { Collection } from '../../types/models';
import { Folder, RotateCw, MoreVertical, Loader2, Globe } from 'lucide-react';
import clsx from 'clsx';

interface CollectionCardProps {
  collection: Collection;
  bookmarkCount: number;
  isRefetching?: boolean;
  isRenaming: boolean;
  onSelect: () => void;
  onStartRename: () => void;
  onFinishRename: (newName: string) => Promise<void>;
  onCancelRename: () => void;
  onContextMenu: (e: React.MouseEvent) => void;
  onOpenMenu: (e: React.MouseEvent) => void;
}

export const CollectionCard: React.FC<CollectionCardProps> = ({
  collection,
  bookmarkCount,
  isRefetching = false,
  isRenaming,
  onSelect,
  onStartRename,
  onFinishRename,
  onCancelRename,
  onContextMenu,
  onOpenMenu,
}) => {
  const [editValue, setEditValue] = useState(collection.name);
  const [isSaving, setIsSaving] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const isSubmittingRef = useRef(false);

  useEffect(() => {
    if (isRenaming) {
      isSubmittingRef.current = false;
      setEditValue(collection.name);
    }
  }, [isRenaming, collection.name]);

  useEffect(() => {
    if (isRenaming) {
      const focusAndSelect = () => {
        if (inputRef.current) {
          inputRef.current.focus();
          inputRef.current.select();
        }
      };
      focusAndSelect();
      const timer = setTimeout(focusAndSelect, 15);
      return () => clearTimeout(timer);
    }
  }, [isRenaming]);

  const handleSave = async () => {
    if (!isRenaming || isSubmittingRef.current) return;
    const trimmed = editValue.trim();
    if (!trimmed || trimmed === collection.name) {
      onCancelRename();
      return;
    }

    isSubmittingRef.current = true;
    setIsSaving(true);
    try {
      await onFinishRename(trimmed);
    } catch (e) {
      console.error(e);
    } finally {
      setIsSaving(false);
      isSubmittingRef.current = false;
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
      handleSave();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onCancelRename();
    }
  };

  const handleBlur = () => {
    if (!isSaving) {
      handleSave();
    }
  };

  return (
    <div
      onClick={() => {
        if (!isRenaming && !isRefetching) {
          onSelect();
        }
      }}
      onContextMenu={onContextMenu}
      className={clsx(
        'relative flex flex-col items-center justify-between p-4 bg-white/95 dark:bg-slate-900/90 rounded-2xl border transition-all duration-200 group select-none cursor-pointer',
        isRenaming
          ? 'border-indigo-500 ring-2 ring-indigo-500/20 shadow-md cursor-default'
          : 'border-slate-200/80 dark:border-slate-800 shadow-xs hover:shadow-xl hover:shadow-slate-900/5 dark:hover:shadow-black/40 hover:border-indigo-400/60 dark:hover:border-indigo-500/50 hover:-translate-y-0.5',
        isRefetching && 'opacity-90 pointer-events-none'
      )}
    >
      {/* Top Bar: Bookmark count & Context Menu button */}
      <div className="w-full flex items-center justify-between mb-1">
        <span className="text-[11px] font-medium text-slate-500 dark:text-slate-400 bg-slate-100/90 dark:bg-slate-800/80 px-2 py-0.5 rounded-full border border-slate-200/60 dark:border-slate-700/60 transition-colors group-hover:bg-indigo-50 dark:group-hover:bg-indigo-500/15 group-hover:text-indigo-600 dark:group-hover:text-indigo-400 group-hover:border-indigo-200/70 dark:group-hover:border-indigo-500/25">
          {bookmarkCount} {bookmarkCount === 1 ? 'link' : 'links'}
        </span>

        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            onOpenMenu(e);
          }}
          className="p-1.5 rounded-lg text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition-all opacity-0 group-hover:opacity-100 focus:opacity-100 cursor-pointer"
          title="More actions"
        >
          <MoreVertical className="w-4 h-4" />
        </button>
      </div>

      {/* Collection Icon Container */}
      <div className="relative w-14 h-14 rounded-2xl bg-gradient-to-b from-indigo-50/90 to-indigo-100/70 dark:from-indigo-500/20 dark:to-indigo-950/60 border border-indigo-200/70 dark:border-indigo-500/30 flex items-center justify-center my-3 overflow-hidden shadow-inner group-hover:scale-105 transition-transform duration-200">
        {isRefetching && (
          <div className="absolute inset-0 bg-white/85 dark:bg-slate-900/85 backdrop-blur-xs flex flex-col items-center justify-center z-10 animate-in fade-in duration-200">
            <Globe className="w-6 h-6 text-indigo-300/60 absolute" />
            <RotateCw className="w-5 h-5 text-indigo-600 dark:text-indigo-400 animate-spin relative" />
          </div>
        )}

        <Folder className="w-7 h-7 text-indigo-500 dark:text-indigo-400" />
      </div>

      {/* Collection Name & Description / Inline Renaming */}
      <div className="w-full flex flex-col items-center px-1 min-h-[42px] justify-center">
        {isRenaming ? (
          <div
            className="w-full flex flex-col items-center"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="relative w-full">
              <input
                ref={inputRef}
                type="text"
                value={editValue}
                onChange={(e) => setEditValue(e.target.value)}
                onKeyDown={handleKeyDown}
                onBlur={handleBlur}
                disabled={isSaving}
                className="w-full text-center font-semibold text-sm text-slate-900 dark:text-slate-100 bg-white dark:bg-slate-950 border border-indigo-500 rounded-lg px-2 py-1 shadow-xs outline-none focus:ring-2 focus:ring-indigo-500/20"
                placeholder="Collection name"
              />
              {isSaving && (
                <div className="absolute right-2 top-2">
                  <Loader2 className="w-3.5 h-3.5 animate-spin text-indigo-500" />
                </div>
              )}
            </div>
            <span className="text-[10px] text-slate-400 dark:text-slate-500 mt-1 select-none">
              Enter to save • Esc to cancel
            </span>
          </div>
        ) : (
          <>
            <h3
              onDoubleClick={(e) => {
                e.stopPropagation();
                onStartRename();
              }}
              className="font-semibold text-slate-800 dark:text-slate-100 text-sm truncate max-w-full text-center group-hover:text-indigo-600 dark:group-hover:text-indigo-400 transition-colors"
              title={`${collection.name} (Double-click or right-click to rename)`}
            >
              {collection.name}
            </h3>
            {collection.description && (
              <span
                className="text-[11px] text-slate-400 dark:text-slate-500 truncate max-w-full text-center mt-0.5"
                title={collection.description}
              >
                {collection.description}
              </span>
            )}
          </>
        )}
      </div>

      {/* Refetching Status Badge */}
      {isRefetching && (
        <div className="flex items-center gap-1.5 text-[11px] font-medium text-indigo-600 dark:text-indigo-400 mt-2 bg-indigo-50 dark:bg-indigo-500/15 border border-indigo-100 dark:border-indigo-500/25 px-2.5 py-0.5 rounded-full animate-pulse">
          <Loader2 className="w-3 h-3 animate-spin" />
          <span>Updating...</span>
        </div>
      )}
    </div>
  );
};
