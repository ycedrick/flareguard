import { useEffect, useRef, useState } from "react";
import { Check, ChevronDown } from "lucide-react";

export interface BentoSelectOption<T extends string = string> {
  value: T;
  label: string;
  hint?: string;
}

interface BentoSelectProps<T extends string = string> {
  value: T;
  onChange: (value: T) => void;
  options: BentoSelectOption<T>[];
  size?: "sm" | "md";
  align?: "left" | "right";
  className?: string;
  ariaLabel?: string;
}

export function BentoSelect<T extends string = string>({
  value,
  onChange,
  options,
  size = "md",
  align = "left",
  className = "",
  ariaLabel,
}: BentoSelectProps<T>) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const handleClickOutside = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("mousedown", handleClickOutside);
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("mousedown", handleClickOutside);
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);

  const selected = options.find((o) => o.value === value) ?? options[0];

  return (
    <div ref={rootRef} className={`relative ${className}`}>
      <button
        type="button"
        aria-label={ariaLabel}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen((prev) => !prev)}
        style={
          open
            ? { boxShadow: "inset 0 0 0 1.5px var(--accent)" }
            : undefined
        }
        className={`w-full bento-input bento-interactive flex items-center justify-between gap-2 text-left cursor-pointer ${
          size === "sm"
            ? "px-3 py-1.5 text-xs font-semibold"
            : "px-3.5 py-2 text-sm font-medium"
        }`}
      >
        <span className="truncate">{selected?.label ?? value}</span>
        <ChevronDown
          style={{ color: "var(--text-muted)" }}
          className={`w-3.5 h-3.5 shrink-0 transition-transform duration-150 ${
            open ? "rotate-180" : ""
          }`}
        />
      </button>

      {open && (
        <div
          role="listbox"
          style={{
            backgroundColor: "var(--surface)",
            boxShadow:
              "0 14px 36px rgba(0, 0, 0, 0.32), inset 0 0 0 1px var(--border-subtle)",
          }}
          className={`absolute top-full mt-1.5 z-50 min-w-full w-max max-w-64 rounded-2xl p-1.5 max-h-64 overflow-y-auto space-y-0.5 ${
            align === "right" ? "right-0" : "left-0"
          }`}
        >
          {options.map((opt) => {
            const active = opt.value === value;
            return (
              <button
                key={opt.value}
                type="button"
                role="option"
                aria-selected={active}
                onClick={() => {
                  onChange(opt.value);
                  setOpen(false);
                }}
                style={
                  active
                    ? {
                        backgroundColor: "var(--accent-soft)",
                        color: "var(--accent)",
                      }
                    : { color: "var(--text-primary)" }
                }
                className={`w-full px-3 py-2 rounded-xl text-left flex items-center justify-between gap-3 cursor-pointer transition-colors ${
                  active ? "font-semibold" : "bento-interactive font-medium"
                } ${size === "sm" ? "text-xs" : "text-sm"}`}
              >
                <div className="min-w-0">
                  <div className="truncate">{opt.label}</div>
                  {opt.hint && (
                    <div
                      style={{ color: "var(--text-muted)" }}
                      className="text-[11px] truncate"
                    >
                      {opt.hint}
                    </div>
                  )}
                </div>
                {active && <Check className="w-3.5 h-3.5 shrink-0" />}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
