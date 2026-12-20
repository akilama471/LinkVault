import React from 'react';
import ReactDOM from 'react-dom/client';
import { initTauriBridge } from './lib/tauriBridge';
import App from './App';
import { ToastProvider } from './context/ToastContext';
import { BookmarkOpenerProvider } from './context/BookmarkOpenerContext';
import { ThemeProvider } from './context/ThemeContext';
import './styles/global.css';

initTauriBridge();

ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    <ThemeProvider>
      <ToastProvider>
        <BookmarkOpenerProvider>
          <App />
        </BookmarkOpenerProvider>
      </ToastProvider>
    </ThemeProvider>
  </React.StrictMode>
);
