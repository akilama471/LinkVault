import React from 'react';
import ReactDOM from 'react-dom/client';
import { initTauriBridge } from './lib/tauriBridge';
import App from './App';
import { ToastProvider } from './context/ToastContext';
import { BookmarkOpenerProvider } from './context/BookmarkOpenerContext';
import { ThemeProvider } from './context/ThemeContext';
import { SidebarProvider } from './context/SidebarContext';
import './styles/global.css';

initTauriBridge();

ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    <ThemeProvider>
      <SidebarProvider>
        <ToastProvider>
          <BookmarkOpenerProvider>
            <App />
          </BookmarkOpenerProvider>
        </ToastProvider>
      </SidebarProvider>
    </ThemeProvider>
  </React.StrictMode>
);
