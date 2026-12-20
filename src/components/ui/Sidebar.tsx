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
  PanelLeftClose,
  PanelLeftOpen,
} from 'lucide-react';
import clsx from 'clsx';
import { useTheme, ThemeMode } from '../../context/ThemeContext';
import { useSidebar } from '../../context/SidebarContext';

interface SidebarProps {
  currentTab: string;
  onTabChange: (tab: string) => void;
  hasPassword?: boolean;
  onLock?: () => void;
  trashCount?: number;
  auditorCount?: number;
}

interface NavItem {
  id: string;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
  badge?: number;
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
  const { collapsed, toggleCollapsed } = useSidebar();

  const navSections: Array<{ title: string; items: NavItem[] }> = [
    {
      title: 'Library',
      items: [
        { id: 'all', label: 'All Bookmarks', icon: LayoutGrid },
        { id: 'favorites', label: 'Favorites', icon: Star },
      ],
    },
    {
      title: 'Organize',
      items: [
        { id: 'domains', label: 'Websites', icon: Globe },
        { id: 'collections', label: 'Collections', icon: Folder },
        { id: 'tags', label: 'Tags', icon: Hash },
      ],
    },
    {
      title: 'System',
      items: [
        { id: 'auditor', label: 'Link Auditor', icon: ShieldAlert, badge: auditorCount },
        { id: 'trash', label: 'Recycle Bin', icon: Trash2, badge: trashCount },
        { id: 'jobs', label: 'Background Jobs', icon: Activity },
        { id: 'settings', label: 'Settings', icon: Settings },
      ],
    },
  ];

  const themeButtons: Array<{
    mode: ThemeMode;
    icon: React.ComponentType<{ className?: string }>;
    label: string;
  }> = [
    { mode: 'light', icon: Sun, label: 'Light' },
    { mode: 'dark', icon: Moon, label: 'Dark' },
    { mode: 'system', icon: Monitor, label: 'System' },
  ];

  const cycleTheme = () => {
    const order: ThemeMode[] = ['light', 'dark', 'system'];
    const next = order[(order.indexOf(theme) + 1) % order.length];
    setTheme(next);
  };

  const ActiveThemeIcon =
    theme === 'light' ? Sun : theme === 'dark' ? Moon : Monitor;

  return (
    <aside
      className={clsx(
        'bg-white/95 dark:bg-[#0d1320]/95 backdrop-blur-xl border-r border-slate-200/80 dark:border-slate-800/80 text-slate-800 dark:text-slate-100 h-screen flex flex-col transition-all duration-200 select-none shrink-0',
        collapsed ? 'w-[76px]' : 'w-64'
      )}
    >
      {/* Brand Header */}
      <div
        className={clsx(
          'px-4 pt-5 pb-4 flex items-center',
          collapsed ? 'justify-center' : 'justify-between'
        )}
      >
        {!collapsed && (
          <div className="flex items-center gap-3 min-w-0">
            <div className="relative w-9 h-9 rounded-xl bg-gradient-to-br from-blue-500 via-blue-600 to-indigo-600 text-white flex items-center justify-center shadow-md shadow-blue-500/25 shrink-0">
              <Bookmark className="w-[18px] h-[18px]" />
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-1.5">
                <h1 className="text-base font-bold tracking-tight text-slate-900 dark:text-white leading-none truncate">
                  LinkVault
                </h1>
                <span className="text-[9px] font-semibold px-1.5 py-0.5 rounded-md bg-blue-50 dark:bg-blue-500/15 text-blue-600 dark:text-blue-400 border border-blue-200/70 dark:border-blue-500/25">
                  v2
                </span>
              </div>
              <span className="text-[10px] font-medium text-slate-400 dark:text-slate-500 tracking-wide">
                Offline Vault
              </span>
            </div>
          </div>
        )}

        <button
          type="button"
          onClick={toggleCollapsed}
          title={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
          className="p-2 rounded-xl text-slate-400 hover:text-slate-700 dark:hover:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800/70 transition-colors cursor-pointer"
        >
          {collapsed ? (
            <PanelLeftOpen className="w-4 h-4" />
          ) : (
            <PanelLeftClose className="w-4 h-4" />
          )}
        </button>
      </div>

      {/* Grouped Navigation */}
      <nav className="flex-1 px-3 py-1 space-y-5 overflow-y-auto">
        {navSections.map((section) => (
          <div key={section.title}>
            {!collapsed && (
              <p className="px-3 mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-slate-400 dark:text-slate-500">
                {section.title}
              </p>
            )}
            <div className="space-y-1">
              {section.items.map((item) => {
                const isActive = currentTab === item.id;
                return (
                  <button
                    key={item.id}
                    onClick={() => onTabChange(item.id)}
                    title={collapsed ? item.label : undefined}
                    className={clsx(
                      'group relative w-full flex items-center rounded-xl text-[13.5px] font-medium transition-all duration-150 cursor-pointer',
                      collapsed ? 'justify-center p-2.5' : 'justify-between px-3 py-2.5',
                      isActive
                        ? 'bg-gradient-to-r from-blue-600/12 to-indigo-600/8 dark:from-blue-500/20 dark:to-indigo-500/10 text-blue-600 dark:text-blue-400 ring-1 ring-blue-500/20 dark:ring-blue-400/25 shadow-2xs'
                        : 'text-slate-600 dark:text-slate-400 hover:bg-slate-100/90 dark:hover:bg-slate-800/60 hover:text-slate-900 dark:hover:text-slate-100'
                    )}
                  >
                    {/* Active left accent bar */}
                    {isActive && !collapsed && (
                      <span className="absolute left-0 top-2 bottom-2 w-1 rounded-r-full bg-blue-600 dark:bg-blue-400" />
                    )}

                    <div className={clsx('flex items-center', collapsed ? '' : 'gap-3')}>
                      <item.icon
                        className={clsx(
                          'w-[18px] h-[18px] transition-transform duration-150 group-hover:scale-105',
                          isActive
                            ? 'text-blue-600 dark:text-blue-400'
                            : 'text-slate-400 dark:text-slate-500 group-hover:text-slate-700 dark:group-hover:text-slate-300'
                        )}
                      />
                      {!collapsed && <span>{item.label}</span>}
                    </div>

                    {!collapsed && item.badge !== undefined && item.badge > 0 && (
                      <span
                        className={clsx(
                          'text-[11px] font-semibold px-2 py-0.5 rounded-full',
                          item.id === 'auditor'
                            ? 'bg-rose-50 dark:bg-rose-500/15 text-rose-600 dark:text-rose-300 border border-rose-200/80 dark:border-rose-500/30'
                            : isActive
                            ? 'bg-blue-600 text-white'
                            : 'bg-slate-100 dark:bg-slate-800 text-slate-600 dark:text-slate-300'
                        )}
                      >
                        {item.badge}
                      </span>
                    )}

                    {collapsed && item.badge !== undefined && item.badge > 0 && (
                      <span
                        className={clsx(
                          'absolute top-1.5 right-1.5 w-2 h-2 rounded-full',
                          item.id === 'auditor' ? 'bg-rose-500' : 'bg-blue-500'
                        )}
                      />
                    )}
                  </button>
                );
              })}
            </div>
          </div>
        ))}
      </nav>

      {/* Footer Controls */}
      <div className="p-3 border-t border-slate-200/80 dark:border-slate-800/80 space-y-2">
        {collapsed ? (
          <button
            type="button"
            onClick={cycleTheme}
            title={`Theme: ${theme} (click to switch)`}
            className="w-full flex items-center justify-center p-2.5 rounded-xl bg-slate-100 dark:bg-slate-900 border border-slate-200/70 dark:border-slate-800 text-slate-600 dark:text-slate-300 hover:text-slate-900 dark:hover:text-white transition-colors cursor-pointer"
          >
            <ActiveThemeIcon className="w-4 h-4" />
          </button>
        ) : (
          <div className="flex items-center justify-between bg-slate-100/90 dark:bg-slate-900/90 p-1 rounded-xl border border-slate-200/70 dark:border-slate-800">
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
                      ? 'bg-white dark:bg-slate-800 text-slate-900 dark:text-white shadow-xs ring-1 ring-slate-200/80 dark:ring-slate-700'
                      : 'text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-200'
                  )}
                >
                  <Icon className="w-3.5 h-3.5" />
                  <span>{label}</span>
                </button>
              );
            })}
          </div>
        )}

        {hasPassword && onLock && (
          <button
            onClick={onLock}
            title={collapsed ? 'Lock App' : undefined}
            className={clsx(
              'w-full flex items-center rounded-xl text-[13px] font-medium text-slate-600 dark:text-slate-400 hover:text-rose-600 dark:hover:text-rose-400 hover:bg-rose-50/70 dark:hover:bg-rose-500/10 transition-colors cursor-pointer',
              collapsed ? 'justify-center p-2.5' : 'gap-3 px-3 py-2'
            )}
          >
            <Lock className="w-4 h-4 shrink-0" />
            {!collapsed && <span>Lock Vault</span>}
          </button>
        )}
      </div>
    </aside>
  );
};
