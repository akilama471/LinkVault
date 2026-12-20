import React, { useEffect, useRef, useState } from 'react';
import { Domain } from '../../types/models';
import { RotateCw, Edit3, Trash2, ChevronRight, Globe, AlertTriangle, EyeOff, Check } from 'lucide-react';
import clsx from 'clsx';
import { useShowHiddenBookmarks } from '../../context/PrivacyContext';

interface DomainContextMenuProps {
  x: number;
  y: number;
  domain: Domain;
  bookmarkCount: number;
  isRefetching: boolean;
  activeHideMode?: number;
  onClose: () => void;
  onRefetch: () => void;
  onRename: () => void;
  onOpenDeleteModal: () => void;
  onQuickDelete: (deleteBookmarks: boolean) => void;
  onUpdateHideMode?: (mode: number) => void;
}

export const DomainContextMenu: React.FC<DomainContextMenuProps> = ({
  x,
  y,
  domain,
  bookmarkCount,
  isRefetching,
  activeHideMode = 0,
  onClose,
  onRefetch,
  onRename,
  onOpenDeleteModal,
  onQuickDelete,
  onUpdateHideMode,
}) => {
  const menuRef = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState({ top: y, left: x });
  const [showDeleteSubmenu, setShowDeleteSubmenu] = useState(false);
  const [submenuSide, setSubmenuSide] = useState<'right' | 'left'>('right');

  useEffect(() => {
    if (!menuRef.current) return;
    const rect = menuRef.current.getBoundingClientRect();
    const padding = 10;

    let adjustedX = x;
    let adjustedY = y;

    if (x + rect.width > window.innerWidth - padding) {
      adjustedX = Math.max(padding, window.innerWidth - rect.width - padding);
      setSubmenuSide('left');
    } else {
      setSubmenuSide('right');
    }

    if (y + rect.height > window.innerHeight - padding) {
      adjustedY = Math.max(padding, window.innerHeight - rect.height - padding);
    }

    setPosition({ top: adjustedY, left: adjustedX });
  }, [x, y]);

  useEffect(() => {
    const handlePointerDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    const handleContextMenu = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        onClose();
      }
    };
    const handleCloseAll = () => onClose();

    document.addEventListener('mousedown', handlePointerDown);
    document.addEventListener('keydown', handleKeyDown);
    document.addEventListener('contextmenu', handleContextMenu);
    window.addEventListener('scroll', handleCloseAll, true);
    window.addEventListener('close-context-menus', handleCloseAll);

    return () => {
      document.removeEventListener('mousedown', handlePointerDown);
      document.removeEventListener('keydown', handleKeyDown);
      document.removeEventListener('contextmenu', handleContextMenu);
      window.removeEventListener('scroll', handleCloseAll, true);
      window.removeEventListener('close-context-menus', handleCloseAll);
    };
  }, [onClose]);

  const showHiddenBookmarks = useShowHiddenBookmarks();
  const displayName = domain.display_name || domain.domain;

  return (
    <div
      ref={menuRef}
      style={{ top: `${position.top}px`, left: `${position.left}px` }}
      className="fixed z-[9999] w-52 bg-white/95 dark:bg-slate-900/95 backdrop-blur-xl rounded-xl border border-slate-200/90 dark:border-slate-700/80 shadow-xl shadow-slate-900/15 dark:shadow-black/60 ring-1 ring-slate-900/5 dark:ring-white/10 p-1 text-[12.5px] select-none animate-in fade-in zoom-in-95 duration-100 text-slate-700 dark:text-slate-200"
      onClick={(e) => e.stopPropagation()}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      {/* Compact Header */}
      <div className="px-2.5 py-1.5 border-b border-slate-100 dark:border-slate-800 mb-1">
        <p
          className="font-semibold text-[12px] text-slate-900 dark:text-slate-100 truncate"
          title={displayName}
        >
          {displayName}
        </p>
        <p className="text-[10.5px] text-slate-400 dark:text-slate-500 truncate">
          {bookmarkCount} {bookmarkCount === 1 ? 'link' : 'links'}
        </p>
      </div>

      {/* Refetch */}
      <button
        type="button"
        onClick={() => {
          if (!isRefetching) {
            onRefetch();
            onClose();
          }
        }}
        disabled={isRefetching}
        className={clsx(
          'w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg text-left font-medium transition-colors cursor-pointer',
          isRefetching
            ? 'text-slate-400 dark:text-slate-500 cursor-not-allowed'
            : 'hover:bg-slate-100 dark:hover:bg-slate-800/80 hover:text-slate-900 dark:hover:text-white'
        )}
      >
        <RotateCw
          className={clsx(
            'w-3.5 h-3.5 shrink-0',
            isRefetching ? 'animate-spin text-blue-500' : 'text-blue-500 dark:text-blue-400'
          )}
        />
        <span>{isRefetching ? 'Refetching...' : 'Refetch Icon'}</span>
      </button>

      {/* Rename */}
      <button
        type="button"
        onClick={() => {
          onRename();
          onClose();
        }}
        className="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg text-left font-medium hover:bg-slate-100 dark:hover:bg-slate-800/80 hover:text-slate-900 dark:hover:text-white transition-colors cursor-pointer"
      >
        <Edit3 className="w-3.5 h-3.5 text-slate-500 dark:text-slate-400 shrink-0" />
        <span>Rename</span>
      </button>

      {onUpdateHideMode && (
        <>
          <div className="my-1 border-t border-slate-100 dark:border-slate-800" />

          {(showHiddenBookmarks || activeHideMode !== 1) && (
            <button
              type="button"
              onClick={() => {
                onUpdateHideMode(activeHideMode === 1 ? 0 : 1);
                onClose();
              }}
              className={clsx(
                'w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-left font-medium transition-colors cursor-pointer',
                activeHideMode === 1
                  ? 'bg-amber-50 dark:bg-amber-500/15 text-amber-700 dark:text-amber-300'
                  : 'hover:bg-slate-100 dark:hover:bg-slate-800/80 hover:text-slate-900 dark:hover:text-white'
              )}
            >
              <span className="flex items-center gap-2.5">
                <EyeOff
                  className={clsx(
                    'w-3.5 h-3.5 shrink-0',
                    activeHideMode === 1
                      ? 'text-amber-500 dark:text-amber-400'
                      : 'text-slate-500 dark:text-slate-400'
                  )}
                />
                <span>Hide (All Bookmarks)</span>
              </span>
              {activeHideMode === 1 && <Check className="w-3.5 h-3.5 shrink-0" />}
            </button>
          )}

          {(showHiddenBookmarks || activeHideMode !== 2) && (
            <button
              type="button"
              onClick={() => {
                onUpdateHideMode(activeHideMode === 2 ? 0 : 2);
                onClose();
              }}
              className={clsx(
                'w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-left font-medium transition-colors cursor-pointer',
                activeHideMode === 2
                  ? 'bg-purple-50 dark:bg-purple-500/15 text-purple-700 dark:text-purple-300'
                  : 'hover:bg-slate-100 dark:hover:bg-slate-800/80 hover:text-slate-900 dark:hover:text-white'
              )}
            >
              <span className="flex items-center gap-2.5">
                <EyeOff
                  className={clsx(
                    'w-3.5 h-3.5 shrink-0',
                    activeHideMode === 2
                      ? 'text-purple-500 dark:text-purple-400'
                      : 'text-slate-500 dark:text-slate-400'
                  )}
                />
                <span>Hide (Everywhere)</span>
              </span>
              {activeHideMode === 2 && <Check className="w-3.5 h-3.5 shrink-0" />}
            </button>
          )}
        </>
      )}

      <div className="my-1 border-t border-slate-100 dark:border-slate-800" />

      {/* Delete with Compact Flyout Submenu */}
      <div
        className="relative"
        onMouseEnter={() => setShowDeleteSubmenu(true)}
        onMouseLeave={() => setShowDeleteSubmenu(false)}
      >
        <button
          type="button"
          onClick={() => {
            onOpenDeleteModal();
            onClose();
          }}
          className="w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-left font-medium text-rose-600 dark:text-rose-400 hover:bg-rose-50 dark:hover:bg-rose-500/15 transition-colors cursor-pointer group"
        >
          <span className="flex items-center gap-2.5">
            <Trash2 className="w-3.5 h-3.5 shrink-0" />
            <span>Delete</span>
          </span>
          <ChevronRight className="w-3.5 h-3.5 opacity-70 group-hover:translate-x-0.5 transition-transform" />
        </button>

        {showDeleteSubmenu && (
          <div
            className={clsx(
              'absolute top-0 w-52 bg-white/95 dark:bg-slate-900/95 backdrop-blur-xl rounded-xl border border-slate-200/90 dark:border-slate-700/80 shadow-xl shadow-slate-900/15 dark:shadow-black/60 ring-1 ring-slate-900/5 dark:ring-white/10 p-1 z-[10000] text-[12.5px] animate-in fade-in duration-100',
              submenuSide === 'right' ? 'left-full ml-1' : 'right-full mr-1'
            )}
          >
            <button
              type="button"
              onClick={() => {
                onQuickDelete(false);
                onClose();
              }}
              className="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg text-left font-medium text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800/80 transition-colors cursor-pointer"
            >
              <Globe className="w-3.5 h-3.5 text-blue-500 dark:text-blue-400 shrink-0" />
              <span>Domain only</span>
            </button>

            <button
              type="button"
              onClick={() => {
                onQuickDelete(true);
                onClose();
              }}
              className="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg text-left font-medium text-rose-600 dark:text-rose-400 hover:bg-rose-50 dark:hover:bg-rose-500/15 transition-colors cursor-pointer"
            >
              <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
              <span>Domain &amp; {bookmarkCount} links</span>
            </button>
          </div>
        )}
      </div>
    </div>
  );
};
