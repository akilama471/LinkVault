import React from 'react';
import {
  Bookmark,
  Star,
  LayoutGrid,
  Hash,
  Folder,
  Settings,
  Globe,
  Activity,
  Lock,
  Trash2,
  ShieldAlert,
  Sun,
  Moon,
  Monitor,
} from 'lucide-react';
import clsx from 'clsx';
import { useTheme, ThemeMode } from '../../context/ThemeContext';

interface SidebarProps {
  currentTab: string;
  onTabChange: (tab: string) => void;
  hasPassword?: boolean;
  onLock?: () => void;
  trashCount?: number;
  auditorCount?: number;
}

export const Sidebar: React.FC<SidebarProps> = ({
  currentTab,
  onTabChange,
  hasPassword,
  onLock,
  trashCount = 0,
  auditorCount = 0,
}) => {
  const { theme, setTheme } = useTheme();

  const navItems = [
    { id: 'all', label: 'All Bookmarks', icon: LayoutGrid },
    { id: 'favorites', label: 'Favorites', icon: Star },
    { id: 'domains', label: 'Websites', icon: Globe },
    { id: 'collections', label: 'Collections', icon: Folder },
    { id: 'tags', label: 'Tags', icon: Hash },
    { id: 'auditor', label: 'Link Auditor', icon: ShieldAlert, badge: auditorCount },
    { id: 'trash', label: 'Recycle Bin', icon: Trash2, badge: trashCount },
    { id: 'jobs', label: 'Background Jobs', icon: Activity },
    { id: 'settings', label: 'Settings', icon: Settings },
  ];

  const themeButtons: Array<{ mode: ThemeMode; icon: React.ComponentType<{ className?: string }>; label: string }> = [
    { mode: 'light', icon: Sun, label: 'Light' },
    { mode: 'dark', icon: Moon, label: 'Dark' },
    { mode: 'system', icon: Monitor, label: 'System' },
  ];

  return (
    <aside className="w-64 bg-white dark:bg-[#0d1320] border-r border-slate-200/80 dark:border-slate-800/80 text-slate-800 dark:text-slate-100 h-screen flex flex-col transition-colors duration-200 select-none">
      <div className="px-5 py-6 flex items-center gap-3">
        <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-blue-500 to-indigo-600 text-white flex items-center justify-center shadow-md shadow-blue-500/20">
          <Bookmark className="w-5 h-5" />
        </div>
        <div>
          <h1 className="text-lg font-bold tracking-tight text-slate-900 dark:text-white leading-none">
            LinkVault
          </h1>
          <span className="text-[10px] font-medium text-slate-400 dark:text-slate-500 uppercase tracking-wider">
            Offline Vault
          </span>
        </div>
      </div>

      <nav className="flex-1 px-3 space-y-1 overflow-y-auto">
        {navItems.map((item) => {
          const isActive = currentTab === item.id;
          return (
            <button
              key={item.id}
              onClick={() => onTabChange(item.id)}
              className={clsx(
                'w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-sm font-medium transition-all cursor-pointer',
                isActive
                  ? 'bg-blue-600 text-white shadow-sm shadow-blue-600/25'
                  : 'text-slate-600 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800/70 hover:text-slate-900 dark:hover:text-slate-100'
              )}
            >
              <div className="flex items-center gap-3">
                <item.icon
                  className={clsx(
                    'w-[18px] h-[18px]',
                    isActive ? 'text-white' : 'text-slate-400 dark:text-slate-500'
                  )}
                />
                <span>{item.label}</span>
              </div>
              {item.badge !== undefined && item.badge > 0 && (
                <span
                  className={clsx(
                    'text-[11px] font-semibold px-2 py-0.5 rounded-full',
                    isActive
                      ? 'bg-white/20 text-white'
                      : item.id === 'auditor'
                      ? 'bg-rose-50 dark:bg-rose-500/15 text-rose-600 dark:text-rose-300 border border-rose-200 dark:border-rose-500/30'
                      : 'bg-slate-100 dark:bg-slate-800 text-slate-600 dark:text-slate-300'
                  )}
                >
                  {item.badge}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="p-3 border-t border-slate-200/80 dark:border-slate-800/80 space-y-2">
        <div className="flex items-center justify-between bg-slate-100 dark:bg-slate-900/90 p-1 rounded-xl border border-slate-200/70 dark:border-slate-800">
          {themeButtons.map(({ mode, icon: Icon, label }) => {
            const active = theme === mode;
            return (
              <button
                key={mode}
                type="button"
                onClick={() => setTheme(mode)}
                title={`${label} theme`}
                className={clsx(
                  'flex-1 flex items-center justify-center gap-1 py-1.5 rounded-lg text-[11px] font-medium transition-all cursor-pointer',
                  active
                    ? 'bg-white dark:bg-slate-800 text-slate-900 dark:text-white shadow-xs'
                    : 'text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-200'
                )}
              >
                <Icon className="w-3.5 h-3.5" />
                <span>{label}</span>
              </button>
            );
          })}
        </div>

        {hasPassword && onLock && (
          <button
            onClick={onLock}
            className="w-full flex items-center gap-3 px-3 py-2 rounded-xl text-sm font-medium text-slate-600 dark:text-slate-400 hover:text-slate-900 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-slate-800/70 transition-colors cursor-pointer"
          >
            <Lock className="w-4 h-4 text-slate-400 dark:text-slate-500" />
            Lock App
          </button>
        )}
      </div>
    </aside>
  );
};
