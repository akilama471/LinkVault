import React, { useState, useRef, useEffect } from 'react';
import { Tag } from '../../types/models';
import { Hash, MoreVertical, Loader2 } from 'lucide-react';
import clsx from 'clsx';

interface TagCardProps {
  tag: Tag;
  bookmarkCount: number;
  isRenaming: boolean;
  onSelect: () => void;
  onStartRename: () => void;
  onFinishRename: (newName: string) => Promise<void>;
  onCancelRename: () => void;
  onContextMenu: (e: React.MouseEvent) => void;
  onOpenMenu: (e: React.MouseEvent) => void;
}

export const TagCard: React.FC<TagCardProps> = ({
  tag,
  bookmarkCount,
  isRenaming,
  onSelect,
  onStartRename,
  onFinishRename,
  onCancelRename,
  onContextMenu,
  onOpenMenu,
}) => {
  const [editValue, setEditValue] = useState(tag.name);
  const [isSaving, setIsSaving] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const isSubmittingRef = useRef(false);

  useEffect(() => {
    if (isRenaming) {
      isSubmittingRef.current = false;
      setEditValue(tag.name);
    }
  }, [isRenaming, tag.name]);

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
    const trimmed = editValue.trim().replace(/^#+/, '');
    if (!trimmed || trimmed === tag.name) {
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
        if (!isRenaming) {
          onSelect();
        }
      }}
      onContextMenu={onContextMenu}
      className={clsx(
        'relative flex flex-col items-center justify-between p-4 bg-white/95 dark:bg-slate-900/90 rounded-2xl border transition-all duration-200 group select-none cursor-pointer',
        isRenaming
          ? 'border-emerald-500 ring-2 ring-emerald-500/20 shadow-md cursor-default'
          : 'border-slate-200/80 dark:border-slate-800 shadow-xs hover:shadow-xl hover:shadow-slate-900/5 dark:hover:shadow-black/40 hover:border-emerald-400/60 dark:hover:border-emerald-500/50 hover:-translate-y-0.5'
      )}
    >
      {/* Top Bar: Bookmark count & Context Menu button */}
      <div className="w-full flex items-center justify-between mb-1">
        <span className="text-[11px] font-medium text-slate-500 dark:text-slate-400 bg-slate-100/90 dark:bg-slate-800/80 px-2 py-0.5 rounded-full border border-slate-200/60 dark:border-slate-700/60 transition-colors group-hover:bg-emerald-50 dark:group-hover:bg-emerald-500/15 group-hover:text-emerald-700 dark:group-hover:text-emerald-400 group-hover:border-emerald-200/70 dark:group-hover:border-emerald-500/25">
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

      {/* Tag Icon Container */}
      <div className="relative w-14 h-14 rounded-2xl bg-gradient-to-b from-emerald-50/90 to-teal-100/70 dark:from-emerald-500/20 dark:to-emerald-950/60 border border-emerald-200/70 dark:border-emerald-500/30 flex items-center justify-center my-3 overflow-hidden shadow-inner group-hover:scale-105 transition-transform duration-200">
        <Hash className="w-7 h-7 text-emerald-600 dark:text-emerald-400" />
      </div>

      {/* Tag Name / Inline Renaming */}
      <div className="w-full flex flex-col items-center px-1 min-h-[40px] justify-center">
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
                className="w-full text-center font-semibold text-sm text-slate-900 dark:text-slate-100 bg-white dark:bg-slate-950 border border-emerald-500 rounded-lg px-2 py-1 shadow-xs outline-none focus:ring-2 focus:ring-emerald-500/20"
                placeholder="Tag name"
              />
              {isSaving && (
                <div className="absolute right-2 top-2">
                  <Loader2 className="w-3.5 h-3.5 animate-spin text-emerald-500" />
                </div>
              )}
            </div>
            <span className="text-[10px] text-slate-400 dark:text-slate-500 mt-1 select-none">
              Enter to save • Esc to cancel
            </span>
          </div>
        ) : (
          <h3
            onDoubleClick={(e) => {
              e.stopPropagation();
              onStartRename();
            }}
            className="font-semibold text-slate-800 dark:text-slate-100 text-sm truncate max-w-full text-center group-hover:text-emerald-600 dark:group-hover:text-emerald-400 transition-colors"
            title={`#${tag.name} (Double-click or right-click to rename)`}
          >
            #{tag.name}
          </h3>
        )}
      </div>
    </div>
  );
};
