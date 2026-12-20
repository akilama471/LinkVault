import React from 'react';
import { SettingsView } from '../components/settings/SettingsView';

interface SettingsPageProps {
  hasPassword: boolean;
  showHiddenBookmarks: boolean;
  onSetPassword: (password: string) => Promise<boolean>;
  onRemovePassword?: () => Promise<boolean>;
  onToggleShowHiddenBookmarks: (show: boolean) => void;
  onRefreshAll: () => void;
}

export const SettingsPage: React.FC<SettingsPageProps> = ({
  hasPassword,
  showHiddenBookmarks,
  onSetPassword,
  onRemovePassword,
  onToggleShowHiddenBookmarks,
  onRefreshAll,
}) => {
  return (
    <div className="max-w-4xl mx-auto">
      <div className="mb-6">
        <h2 className="text-2xl font-bold text-slate-900 dark:text-slate-100 tracking-tight">
          Settings
        </h2>
        <p className="text-sm text-slate-500 dark:text-slate-400 mt-1">
          Manage appearance, security, browsers, backups, and storage.
        </p>
      </div>
      <SettingsView
        hasPassword={hasPassword}
        showHiddenBookmarks={showHiddenBookmarks}
        onSetPassword={onSetPassword}
        onRemovePassword={onRemovePassword}
        onToggleShowHiddenBookmarks={onToggleShowHiddenBookmarks}
        onRefreshAll={onRefreshAll}
      />
    </div>
  );
};
