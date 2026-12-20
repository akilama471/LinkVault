import React, { useState } from 'react';
import { Sliders, Shield, Compass, ArrowLeftRight, HardDrive } from 'lucide-react';
import clsx from 'clsx';
import { AppearanceSettings } from './AppearanceSettings';
import { SecuritySettings } from './SecuritySettings';
import { PrivacySettings } from './PrivacySettings';
import { BrowserSettings } from './BrowserSettings';
import { BrowserImportSettings } from './BrowserImportSettings';
import { BookmarkExchangeSettings } from './BookmarkExchangeSettings';
import { ScrapingSettings } from './ScrapingSettings';
import { AssetStorageSettings } from './AssetStorageSettings';
import { DatabaseSettings } from './DatabaseSettings';
import { BackupSettings } from './BackupSettings';
import { DangerZoneSettings } from './DangerZoneSettings';

interface SettingsViewProps {
  hasPassword: boolean;
  showHiddenBookmarks: boolean;
  onSetPassword: (password: string) => Promise<boolean>;
  onRemovePassword?: () => Promise<boolean>;
  onToggleShowHiddenBookmarks: (show: boolean) => void;
  onRefreshAll: () => void;
}

type SettingsTabId = 'general' | 'security' | 'browsers' | 'data' | 'storage';

const SETTINGS_TABS: Array<{
  id: SettingsTabId;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
}> = [
  { id: 'general', label: 'General & Privacy', icon: Sliders },
  { id: 'security', label: 'Security', icon: Shield },
  { id: 'browsers', label: 'Browsers', icon: Compass },
  { id: 'data', label: 'Import & Backup', icon: ArrowLeftRight },
  { id: 'storage', label: 'Storage & DB', icon: HardDrive },
];

export const SettingsView: React.FC<SettingsViewProps> = ({
  hasPassword,
  showHiddenBookmarks,
  onSetPassword,
  onRemovePassword,
  onToggleShowHiddenBookmarks,
  onRefreshAll,
}) => {
  const [activeTab, setActiveTab] = useState<SettingsTabId>('general');

  return (
    <div className="space-y-6">
      {/* Tab Navigation */}
      <div
        className="flex flex-wrap items-center gap-1.5 p-1.5 rounded-2xl bg-slate-100/90 dark:bg-slate-900/90 border border-slate-200/80 dark:border-slate-800 w-fit max-w-full"
        role="tablist"
        aria-label="Settings sections"
      >
        {SETTINGS_TABS.map((tab) => {
          const isActive = activeTab === tab.id;
          const Icon = tab.icon;
          return (
            <button
              key={tab.id}
              type="button"
              role="tab"
              aria-selected={isActive}
              onClick={() => setActiveTab(tab.id)}
              className={clsx(
                'flex items-center gap-2 px-3.5 py-2 rounded-xl text-xs sm:text-sm font-medium transition-all cursor-pointer',
                isActive
                  ? 'bg-white dark:bg-slate-800 text-blue-600 dark:text-blue-400 shadow-xs ring-1 ring-slate-200/80 dark:ring-slate-700'
                  : 'text-slate-600 dark:text-slate-400 hover:text-slate-900 dark:hover:text-slate-200 hover:bg-white/50 dark:hover:bg-slate-800/50'
              )}
            >
              <Icon className="w-4 h-4 shrink-0" />
              <span>{tab.label}</span>
            </button>
          );
        })}
      </div>

      {/* Active Tab Content (lazy-mounted per tab for performance) */}
      <div className="max-w-3xl space-y-6 animate-in fade-in duration-150">
        {activeTab === 'general' && (
          <>
            <AppearanceSettings />
            <PrivacySettings
              showHiddenBookmarks={showHiddenBookmarks}
              onToggleShowHiddenBookmarks={onToggleShowHiddenBookmarks}
            />
            <ScrapingSettings />
          </>
        )}

        {activeTab === 'security' && (
          <>
            <SecuritySettings
              hasPassword={hasPassword}
              onSetPassword={onSetPassword}
              onRemovePassword={onRemovePassword}
            />
            <DangerZoneSettings onRefreshAll={onRefreshAll} />
          </>
        )}

        {activeTab === 'browsers' && (
          <>
            <BrowserSettings />
            <BrowserImportSettings onRefreshAll={onRefreshAll} />
          </>
        )}

        {activeTab === 'data' && (
          <>
            <BookmarkExchangeSettings onRefreshAll={onRefreshAll} />
            <BackupSettings />
          </>
        )}

        {activeTab === 'storage' && (
          <>
            <AssetStorageSettings />
            <DatabaseSettings onRefreshAll={onRefreshAll} />
          </>
        )}
      </div>
    </div>
  );
};
