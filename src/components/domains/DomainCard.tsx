import React, { useState, useRef, useEffect } from 'react';
import { Domain } from '../../types/models';
import { Globe, RotateCw, MoreVertical, Loader2 } from 'lucide-react';
import clsx from 'clsx';
import { getAssetUrl } from '../../lib/tauriBridge';

interface DomainCardProps {
  domain: Domain;
  bookmarkCount: number;
  isRefetching: boolean;
  isRenaming: boolean;
  onSelect: () => void;
  onStartRename: () => void;
  onFinishRename: (newName: string) => Promise<void>;
  onCancelRename: () => void;
  onContextMenu: (e: React.MouseEvent) => void;
  onOpenMenu: (e: React.MouseEvent) => void;
}

export const DomainCard: React.FC<DomainCardProps> = ({
  domain,
  bookmarkCount,
  isRefetching,
  isRenaming,
  onSelect,
  onStartRename,
  onFinishRename,
  onCancelRename,
  onContextMenu,
  onOpenMenu,
}) => {
  const displayName = domain.display_name || domain.domain;
  const [editValue, setEditValue] = useState(displayName);
  const [isSaving, setIsSaving] = useState(false);
  const [imgError, setImgError] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (isRenaming) {
      setEditValue(displayName);
    }
  }, [isRenaming, displayName]);

  useEffect(() => {
    if (isRenaming && inputRef.current) {
      inputRef.current.focus();
      inputRef.current.select();
    }
  }, [isRenaming]);

  useEffect(() => {
    setImgError(false);
  }, [domain.favicon_path]);

  const handleSave = async () => {
    const trimmed = editValue.trim();
    if (!trimmed || trimmed === displayName) {
      onCancelRename();
      return;
    }

    setIsSaving(true);
    try {
      await onFinishRename(trimmed);
    } catch (e) {
      console.error(e);
    } finally {
      setIsSaving(false);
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

  const iconUrl =
    !imgError && domain.favicon_path
      ? getAssetUrl(domain.favicon_path)
      : !imgError
      ? `https://www.google.com/s2/favicons?domain=${domain.domain}&sz=64`
      : null;

  const handleContextMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    window.dispatchEvent(new CustomEvent('close-context-menus'));
    onContextMenu(e);
  };

  return (
    <div
      onClick={() => {
        if (!isRenaming && !isRefetching) {
          onSelect();
        }
      }}
      onContextMenu={handleContextMenu}
      className={clsx(
        'relative flex flex-col items-center justify-between p-4 bg-white/95 dark:bg-slate-900/90 rounded-2xl border transition-all duration-200 group select-none cursor-pointer',
        isRenaming
          ? 'border-blue-500 ring-2 ring-blue-500/20 shadow-md cursor-default'
          : 'border-slate-200/80 dark:border-slate-800 shadow-xs hover:shadow-xl hover:shadow-slate-900/5 dark:hover:shadow-black/40 hover:border-blue-400/60 dark:hover:border-blue-500/50 hover:-translate-y-0.5',
        isRefetching && 'opacity-90'
      )}
    >
      {/* Top Bar: Bookmark count & Context Menu button */}
      <div className="w-full flex items-center justify-between mb-1">
        <span className="text-[11px] font-medium text-slate-500 dark:text-slate-400 bg-slate-100/90 dark:bg-slate-800/80 px-2 py-0.5 rounded-full border border-slate-200/60 dark:border-slate-700/60 transition-colors group-hover:bg-blue-50 dark:group-hover:bg-blue-500/15 group-hover:text-blue-600 dark:group-hover:text-blue-400 group-hover:border-blue-200/70 dark:group-hover:border-blue-500/25">
          {bookmarkCount} {bookmarkCount === 1 ? 'link' : 'links'}
        </span>

        <button
          type="button"
          onClick={(e) => {
            e.preventDefault();
            e.stopPropagation();
            window.dispatchEvent(new CustomEvent('close-context-menus'));
            onOpenMenu(e);
          }}
          className="p-1.5 rounded-lg text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition-all opacity-0 group-hover:opacity-100 focus:opacity-100 cursor-pointer"
          title="More actions"
        >
          <MoreVertical className="w-4 h-4" />
        </button>
      </div>

      {/* Website Icon Container */}
      <div className="relative w-14 h-14 rounded-2xl bg-gradient-to-b from-slate-50 to-slate-100/90 dark:from-slate-800/90 dark:to-slate-900 border border-slate-200/70 dark:border-slate-700/70 flex items-center justify-center my-3 overflow-hidden shadow-inner group-hover:scale-105 transition-transform duration-200">
        {isRefetching && (
          <div className="absolute inset-0 bg-white/85 dark:bg-slate-900/85 backdrop-blur-xs flex items-center justify-center z-10 animate-in fade-in duration-200">
            <RotateCw className="w-5 h-5 text-blue-600 dark:text-blue-400 animate-spin" />
          </div>
        )}

        {iconUrl ? (
          <img
            src={iconUrl}
            alt={displayName}
            onError={() => setImgError(true)}
            className="w-8 h-8 object-contain drop-shadow-xs"
          />
        ) : (
          <Globe className="w-7 h-7 text-slate-400 dark:text-slate-500" />
        )}
      </div>

      {/* Domain Name & Subtitle / Inline Renaming */}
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
                className="w-full text-center font-semibold text-sm text-slate-900 dark:text-slate-100 bg-white dark:bg-slate-950 border border-blue-500 rounded-lg px-2 py-1 shadow-xs outline-none focus:ring-2 focus:ring-blue-500/20"
                placeholder="Domain name"
              />
              {isSaving && (
                <div className="absolute right-2 top-2">
                  <Loader2 className="w-3.5 h-3.5 animate-spin text-blue-500" />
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
              className="font-semibold text-slate-800 dark:text-slate-100 text-sm truncate max-w-full text-center group-hover:text-blue-600 dark:group-hover:text-blue-400 transition-colors"
              title={`${displayName} (Double-click or right-click to rename)`}
            >
              {displayName}
            </h3>
            {domain.display_name && domain.display_name !== domain.domain && (
              <span
                className="text-[11px] text-slate-400 dark:text-slate-500 truncate max-w-full text-center mt-0.5"
                title={domain.domain}
              >
                {domain.domain}
              </span>
            )}
          </>
        )}
      </div>

      {/* Refetching Status Badge */}
      {isRefetching && (
        <div className="flex items-center gap-1.5 text-[11px] font-medium text-blue-600 dark:text-blue-400 mt-2 bg-blue-50 dark:bg-blue-500/15 border border-blue-100 dark:border-blue-500/25 px-2.5 py-0.5 rounded-full animate-pulse">
          <Loader2 className="w-3 h-3 animate-spin" />
          <span>Updating...</span>
        </div>
      )}
    </div>
  );
};
