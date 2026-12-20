import React from 'react';
import { Sidebar } from '../ui/Sidebar';
import { TopHeader } from './TopHeader';

interface MainLayoutProps {
  currentTab: string;
  onTabChange: (tab: string) => void;
  searchQuery: string;
  onSearchChange: (value: string) => void;
  newUrl: string;
  onUrlChange: (value: string) => void;
  onAddSubmit: (e?: React.FormEvent, urlOverride?: string) => void;
  isAdding: boolean;
  hasPassword?: boolean;
  onLock?: () => void;
  trashCount?: number;
  auditorCount?: number;
  children: React.ReactNode;
}

export const MainLayout: React.FC<MainLayoutProps> = ({
  currentTab,
  onTabChange,
  searchQuery,
  onSearchChange,
  newUrl,
  onUrlChange,
  onAddSubmit,
  isAdding,
  hasPassword,
  onLock,
  trashCount,
  auditorCount,
  children
}) => {
  return (
    <div className="flex h-screen bg-slate-50 dark:bg-[#0b0f17] text-slate-900 dark:text-slate-100 overflow-hidden font-sans transition-colors duration-200">
      <Sidebar 
        currentTab={currentTab} 
        onTabChange={onTabChange} 
        hasPassword={hasPassword}
        onLock={onLock}
        trashCount={trashCount}
        auditorCount={auditorCount}
      />
      
      <main className="flex-1 flex flex-col h-full overflow-hidden">
        <TopHeader 
          searchQuery={searchQuery}
          onSearchChange={onSearchChange}
          newUrl={newUrl}
          onUrlChange={onUrlChange}
          onAddSubmit={onAddSubmit}
          isAdding={isAdding}
        />
        <div className="flex-1 overflow-y-auto p-8">
          {children}
        </div>
      </main>
    </div>
  );
};
