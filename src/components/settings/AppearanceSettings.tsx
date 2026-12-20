import React from 'react';
import { Sun, Moon, Monitor, Palette } from 'lucide-react';
import clsx from 'clsx';
import { useTheme, ThemeMode } from '../../context/ThemeContext';

const THEME_OPTIONS: Array<{
  id: ThemeMode;
  label: string;
  description: string;
  icon: React.ComponentType<{ className?: string }>;
  previewBg: string;
  previewCard: string;
}> = [
  {
    id: 'light',
    label: 'Light',
    description: 'Crisp, bright daylight workspace',
    icon: Sun,
    previewBg: 'bg-slate-100 border-slate-200',
    previewCard: 'bg-white border-slate-200',
  },
  {
    id: 'dark',
    label: 'Dark',
    description: 'Deep slate for low-light focus',
    icon: Moon,
    previewBg: 'bg-slate-950 border-slate-800',
    previewCard: 'bg-slate-900 border-slate-700',
  },
  {
    id: 'system',
    label: 'System',
    description: 'Sync with your OS theme',
    icon: Monitor,
    previewBg: 'bg-gradient-to-br from-slate-100 via-slate-200 to-slate-900 border-slate-300',
    previewCard: 'bg-white/80 border-slate-300',
  },
];

export const AppearanceSettings: React.FC = () => {
  const { theme, setTheme } = useTheme();

  return (
    <div className="bg-white dark:bg-slate-900 p-8 rounded-2xl shadow-sm border border-slate-200 dark:border-slate-800 transition-colors">
      <div className="flex items-center gap-3 mb-6">
        <div className="p-3 bg-indigo-50 dark:bg-indigo-500/15 text-indigo-600 dark:text-indigo-400 rounded-xl">
          <Palette className="w-6 h-6" />
        </div>
        <div>
          <h2 className="text-xl font-bold text-slate-900 dark:text-slate-100">Appearance</h2>
          <p className="text-slate-500 dark:text-slate-400 text-sm">
            Choose between Light, Dark, or automatic System theme.
          </p>
        </div>
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-3 gap-3.5">
        {THEME_OPTIONS.map((opt) => {
          const isActive = theme === opt.id;
          const Icon = opt.icon;
          return (
            <button
              key={opt.id}
              type="button"
              onClick={() => setTheme(opt.id)}
              className={clsx(
                'group text-left p-3.5 rounded-xl border-2 transition-all cursor-pointer',
                isActive
                  ? 'border-blue-500 bg-blue-50/50 dark:bg-blue-500/10 shadow-sm'
                  : 'border-slate-200 dark:border-slate-800 hover:border-slate-300 dark:hover:border-slate-700'
              )}
            >
              <div className={clsx('h-14 rounded-lg border p-2 mb-3 flex flex-col justify-between', opt.previewBg)}>
                <div className="flex items-center gap-1">
                  <span className="w-1.5 h-1.5 rounded-full bg-rose-400" />
                  <span className="w-1.5 h-1.5 rounded-full bg-amber-400" />
                  <span className="w-1.5 h-1.5 rounded-full bg-emerald-400" />
                </div>
                <div className={clsx('h-5 rounded border', opt.previewCard)} />
              </div>

              <div className="flex items-center justify-between">
                <span className="font-semibold text-sm text-slate-900 dark:text-slate-100 flex items-center gap-1.5">
                  <Icon className="w-4 h-4 text-blue-500" />
                  {opt.label}
                </span>
                {isActive && (
                  <span className="w-2 h-2 rounded-full bg-blue-500" />
                )}
              </div>
              <p className="text-[11px] text-slate-500 dark:text-slate-400 mt-1">
                {opt.description}
              </p>
            </button>
          );
        })}
      </div>
    </div>
  );
};
