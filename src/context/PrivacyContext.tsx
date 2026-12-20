import React, { createContext, useContext } from 'react';

const PrivacyContext = createContext<boolean>(false);

export const PrivacyProvider: React.FC<{
  showHiddenBookmarks: boolean;
  children: React.ReactNode;
}> = ({ showHiddenBookmarks, children }) => (
  <PrivacyContext.Provider value={showHiddenBookmarks}>{children}</PrivacyContext.Provider>
);

export function useShowHiddenBookmarks(): boolean {
  return useContext(PrivacyContext);
}
