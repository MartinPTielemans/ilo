import type { ReactNode } from "react";

export function Side({ label, children }: { label: string; children: ReactNode }) {
  return (
    <nav className="side" aria-label={label}>
      <div>{children}</div>
    </nav>
  );
}
