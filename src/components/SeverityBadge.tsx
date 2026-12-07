import type { Severity } from "../types/flareguard";

const VARS: Record<Severity, { bg: string; fg: string; label: string }> = {
  critical: {
    bg: "var(--sev-critical-bg)",
    fg: "var(--sev-critical-fg)",
    label: "Critical",
  },
  high: {
    bg: "var(--sev-high-bg)",
    fg: "var(--sev-high-fg)",
    label: "High",
  },
  medium: {
    bg: "var(--sev-medium-bg)",
    fg: "var(--sev-medium-fg)",
    label: "Medium",
  },
  warning: {
    bg: "var(--sev-warning-bg)",
    fg: "var(--sev-warning-fg)",
    label: "Warning",
  },
};

export function SeverityBadge({ severity }: { severity: Severity }) {
  const token = VARS[severity];
  return (
    <span
      style={{ backgroundColor: token.bg, color: token.fg }}
      className="inline-flex items-center px-2.5 py-0.5 rounded-full text-xs font-semibold tracking-tight"
    >
      {token.label}
    </span>
  );
}
