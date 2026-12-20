import React, { useState } from 'react';
import { Lock, AlertCircle, Loader2, Sun, Moon } from 'lucide-react';
import { useTheme } from '../context/ThemeContext';

interface LoginPageProps {
  onVerify: (password: string) => Promise<boolean>;
}

export const LoginPage: React.FC<LoginPageProps> = ({ onVerify }) => {
  const [password, setPassword] = useState('');
  const [error, setError] = useState(false);
  const [loading, setLoading] = useState(false);
  const { resolvedTheme, toggleTheme } = useTheme();

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!password) return;

    setLoading(true);
    setError(false);

    const success = await onVerify(password);
    if (!success) {
      setError(true);
      setPassword('');
    }
    setLoading(false);
  };

  return (
    <div className="relative flex h-screen bg-slate-50 dark:bg-[#0b0f17] items-center justify-center font-sans transition-colors duration-200 overflow-hidden">
      <div className="pointer-events-none absolute -top-32 left-1/2 -translate-x-1/2 w-[540px] h-[320px] rounded-full bg-blue-500/10 dark:bg-blue-500/15 blur-3xl" />

      <button
        type="button"
        onClick={toggleTheme}
        title={resolvedTheme === 'dark' ? 'Switch to Light theme' : 'Switch to Dark theme'}
        className="absolute top-6 right-6 p-2.5 rounded-xl bg-white/80 dark:bg-slate-900/80 border border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors cursor-pointer shadow-xs"
      >
        {resolvedTheme === 'dark' ? <Sun className="w-5 h-5 text-amber-400" /> : <Moon className="w-5 h-5" />}
      </button>

      <div className="relative bg-white/95 dark:bg-slate-900/95 backdrop-blur-md p-8 rounded-2xl shadow-xl shadow-slate-200/60 dark:shadow-black/50 border border-slate-200/80 dark:border-slate-800 max-w-md w-full mx-4">
        <div className="flex flex-col items-center mb-6">
          <div className="w-16 h-16 bg-gradient-to-br from-blue-500/15 to-indigo-500/15 dark:from-blue-500/20 dark:to-indigo-500/20 text-blue-600 dark:text-blue-400 rounded-2xl flex items-center justify-center mb-4 border border-blue-500/20">
            <Lock className="w-8 h-8" />
          </div>
          <h2 className="text-2xl font-bold text-slate-900 dark:text-white">Vault Locked</h2>
          <p className="text-slate-500 dark:text-slate-400 text-center mt-2 text-sm">
            Enter your master password or PIN to unlock LinkVault.
          </p>
        </div>

        <form onSubmit={handleSubmit} className="space-y-4">
          <div>
            <input
              type="password"
              autoFocus
              value={password}
              onChange={(e) => {
                setPassword(e.target.value);
                setError(false);
              }}
              placeholder="Password or PIN"
              className="w-full px-4 py-3 bg-slate-50 dark:bg-slate-950/70 border border-slate-300 dark:border-slate-700 rounded-xl focus:ring-2 focus:ring-blue-500 focus:border-transparent outline-none text-center text-lg tracking-widest text-slate-900 dark:text-white transition-all"
            />
          </div>

          {error && (
            <div className="flex items-center gap-2 text-rose-600 dark:text-rose-400 justify-center text-sm">
              <AlertCircle className="w-4 h-4" />
              <span>Incorrect password or PIN.</span>
            </div>
          )}

          <button
            type="submit"
            disabled={!password || loading}
            className="w-full bg-gradient-to-r from-blue-600 to-indigo-600 text-white font-semibold py-3 rounded-xl hover:from-blue-700 hover:to-indigo-700 transition-all shadow-md shadow-blue-600/20 disabled:opacity-60 flex items-center justify-center cursor-pointer"
          >
            {loading ? <Loader2 className="w-5 h-5 animate-spin" /> : 'Unlock'}
          </button>
        </form>
      </div>
    </div>
  );
};
