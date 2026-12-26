"use client";

import type { ReactNode } from "react";
import { DashboardProvider } from "./context";
import { Sidebar } from "./sidebar";
import { TopBar } from "./topbar";

export function DashboardShell({ children }: { children: ReactNode }) {
  // The rail on the left is always there (it only folds away on a narrow screen, where it opens over the page).
  // The scan panel on the right is the collapsible side.
  return (
    <DashboardProvider initialRailOpen={true}>
      <div className="flex min-h-svh bg-paper font-sans text-ink" data-testid="dashboard-layout-grid">
        <Sidebar />
        <div className="flex h-svh min-w-0 flex-1 flex-col overflow-hidden bg-paper">
          <TopBar />
          <main className="min-h-0 flex-1 overflow-y-auto overflow-x-hidden">{children}</main>
        </div>
      </div>
    </DashboardProvider>
  );
}
