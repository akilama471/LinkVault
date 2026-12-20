import React, { useState, useRef, useEffect } from 'react';
import { Search, Plus, Loader2, ClipboardPaste, Keyboard, Sun, Moon } from 'lucide-react';
import { KeyboardShortcutsModal } from '../common/KeyboardShortcutsModal';
import { useTheme } from '../../context/ThemeContext';

interface TopHeaderProps {
  searchQuery: string;
  onSearchChange: (value: string) => void;
  newUrl: string;
  onUrlChange: (value: string) => void;
  onAddSubmit: (e?: React.FormEvent, urlOverride?: string) => void;
  isAdding: boolean;
}

const getClipboardText = async (): Promise<string> => {
  try {
    // 1. Electron native clipboard if available
    // @ts-ignore
    if (window.electronAPI?.clipboard?.readText) {
      // @ts-ignore
      const text = await window.electronAPI.clipboard.readText();
      if (text && typeof text === 'string') return text.trim();
    }
  } catch (err) {
    console.warn('Electron clipboard read error:', err);
  }

  try {
    // 2. Standard Web Clipboard API
    if (navigator?.clipboard?.readText) {
      const text = await navigator.clipboard.readText();
      if (text && typeof text === 'string') return text.trim();
    }
  } catch (err) {
    console.warn('Navigator clipboard read error:', err);
  }

  return '';
};

const normalizeUrl = (rawText: string): string | null => {
  const text = rawText.trim();
  if (!text) return null;

  // If already starts with http:// or https://
  if (/^https?:\/\//i.test(text)) {
    try {
      new URL(text);
      return text;
    } catch {
      return null;
    }
  }

  // Domain-like string (e.g. github.com, sub.domain.com/path, localhost:3000)
  if (
    /^([a-zA-Z0-9]([a-zA-Z0-9-]*[a-zA-Z0-9])?\.)+[a-zA-Z]{2,}(\/.*)?$/i.test(text) ||
    /^localhost(:[0-9]+)?(\/.*)?$/i.test(text)
  ) {
    const withHttps = `https://${text}`;
    try {
      new URL(withHttps);
      return withHttps;
    } catch {
      return null;
    }
  }

  return null;
};

export const TopHeader: React.FC<TopHeaderProps> = ({
  searchQuery,
  onSearchChange,
  newUrl,
  onUrlChange,
  onAddSubmit,
  isAdding
}) => {
  const [feedback, setFeedback] = useState<string | null>(null);
  const [showShortcuts, setShowShortcuts] = useState(false);
  const { resolvedTheme, toggleTheme } = useTheme();

  const searchInputRef = useRef<HTMLInputElement>(null);
  const urlInputRef = useRef<HTMLInputElement>(null);

  // Global shortcuts for Ctrl+K and Ctrl+N
  useEffect(() => {
    const handleFocusSearch = () => {
      if (searchInputRef.current) {
        searchInputRef.current.focus();
        searchInputRef.current.select();
      }
    };

    const handleFocusAddUrl = () => {
      if (urlInputRef.current) {
        urlInputRef.current.focus();
        urlInputRef.current.select();
      }
    };

    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        handleFocusSearch();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'n') {
        e.preventDefault();
        handleFocusAddUrl();
      }
    };

    window.addEventListener('linkvault:focus-search', handleFocusSearch);
    window.addEventListener('linkvault:focus-add-url', handleFocusAddUrl);
    window.addEventListener('keydown', handleKeyDown);

    return () => {
      window.removeEventListener('linkvault:focus-search', handleFocusSearch);
      window.removeEventListener('linkvault:focus-add-url', handleFocusAddUrl);
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, []);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (isAdding) return;

    let targetUrl = newUrl.trim();

    if (!targetUrl) {
      // User didn't type/paste a link: detect URL from clipboard
      const clipText = await getClipboardText();

      if (!clipText) {
        setFeedback('Clipboard is empty');
        setTimeout(() => setFeedback(null), 2500);
        return;
      }

      const validUrl = normalizeUrl(clipText);
      if (!validUrl) {
        setFeedback('No valid URL in clipboard');
        setTimeout(() => setFeedback(null), 2500);
        return;
      }

      targetUrl = validUrl;
      onUrlChange(validUrl);
    } else {
      const formatted = normalizeUrl(targetUrl);
      if (formatted) {
        targetUrl = formatted;
        onUrlChange(formatted);
      }
    }

    onAddSubmit(e, targetUrl);
  };

  return (
    <>
      <header className="bg-white/85 dark:bg-slate-900/80 backdrop-blur-md border-b border-slate-200/80 dark:border-slate-800/80 px-4 sm:px-6 lg:px-8 py-3.5 flex flex-wrap lg:flex-nowrap items-center justify-between gap-3 shrink-0 transition-colors duration-200">
        <div className="relative flex-1 min-w-[180px] max-w-md">
          <Search className="absolute left-3 top-1/2 -translate-y-1/2 text-slate-400 dark:text-slate-500 w-4 h-4" />
          <input 
            ref={searchInputRef}
            type="text" 
            placeholder="Search bookmarks..." 
            value={searchQuery}
            onChange={(e) => onSearchChange(e.target.value)}
            className="w-full pl-10 pr-4 md:pr-16 py-2 bg-slate-100 dark:bg-slate-800/90 border border-transparent dark:border-slate-700/60 rounded-xl focus:bg-white dark:focus:bg-slate-900 focus:ring-2 focus:ring-blue-500 focus:border-transparent outline-none transition-all text-sm text-slate-900 dark:text-slate-100"
          />
          <kbd className="hidden md:inline-flex absolute right-3 top-1/2 -translate-y-1/2 text-[10px] font-semibold text-slate-400 dark:text-slate-400 bg-white/80 dark:bg-slate-700/70 border border-slate-300/80 dark:border-slate-600 px-1.5 py-0.5 rounded shadow-2xs pointer-events-none select-none">
            Ctrl K
          </kbd>
        </div>
        
        <div className="flex items-center gap-2 sm:gap-3 flex-1 lg:flex-initial justify-end min-w-0">
          <form onSubmit={handleSubmit} className="flex items-center gap-2 flex-1 sm:flex-initial min-w-0">
            <div className="relative flex-1 sm:w-52 md:w-60 lg:w-64 min-w-[140px]">
              <input 
                ref={urlInputRef}
                type="text" 
                placeholder={feedback || "https://example.com"} 
                value={newUrl}
                onChange={(e) => {
                  if (feedback) setFeedback(null);
                  onUrlChange(e.target.value);
                }}
                className={`w-full pl-3.5 pr-3.5 md:pr-16 py-2 border rounded-xl focus:ring-2 focus:ring-blue-500 outline-none text-sm transition-all ${
                  feedback 
                    ? 'border-amber-400 bg-amber-50 dark:bg-amber-500/15 placeholder-amber-600 dark:placeholder-amber-400 text-amber-900 dark:text-amber-200' 
                    : 'border-slate-300 dark:border-slate-700 bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100'
                }`}
              />
              {!feedback && !newUrl && (
                <kbd className="hidden md:inline-flex absolute right-3 top-1/2 -translate-y-1/2 text-[10px] font-semibold text-slate-400 bg-slate-100 dark:bg-slate-800 border border-slate-300 dark:border-slate-700 px-1.5 py-0.5 rounded shadow-2xs pointer-events-none select-none">
                  Ctrl N
                </kbd>
              )}
            </div>
            <button 
              type="submit" 
              disabled={isAdding}
              title={newUrl.trim() ? "Add URL" : "Paste from clipboard and add bookmark"}
              className="flex items-center gap-2 bg-blue-600 text-white px-3 sm:px-4 py-2 rounded-xl font-medium hover:bg-blue-700 disabled:opacity-70 transition-colors text-sm shadow-sm active:scale-95 cursor-pointer shrink-0"
            >
              {isAdding ? (
                <Loader2 className="w-5 h-5 animate-spin" />
              ) : !newUrl.trim() ? (
                <ClipboardPaste className="w-5 h-5" />
              ) : (
                <Plus className="w-5 h-5" />
              )}
              <span className="hidden lg:inline">Add URL</span>
            </button>
          </form>

          {/* Quick theme toggle (lg+ only) */}
          <button
            type="button"
            onClick={toggleTheme}
            title={resolvedTheme === 'dark' ? 'Switch to Light theme' : 'Switch to Dark theme'}
            className="hidden lg:inline-flex p-2 text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-100 hover:bg-slate-100 dark:hover:bg-slate-800 rounded-xl transition-colors cursor-pointer"
            aria-label="Toggle theme"
          >
            {resolvedTheme === 'dark' ? <Sun className="w-5 h-5 text-amber-400" /> : <Moon className="w-5 h-5" />}
          </button>

          {/* Quick shortcuts modal trigger (lg+ only) */}
          <button
            type="button"
            onClick={() => setShowShortcuts(true)}
            title="Keyboard shortcuts (?)"
            className="hidden lg:inline-flex p-2 text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-100 hover:bg-slate-100 dark:hover:bg-slate-800 rounded-xl transition-colors cursor-pointer"
            aria-label="Keyboard shortcuts"
          >
            <Keyboard className="w-5 h-5" />
          </button>
        </div>
      </header>

      <KeyboardShortcutsModal
        isOpen={showShortcuts}
        onClose={() => setShowShortcuts(false)}
      />
    </>
  );
};
