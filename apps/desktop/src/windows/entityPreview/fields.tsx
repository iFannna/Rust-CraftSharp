import type { ReactNode } from "react";
import { Checkbox } from "@/ui/components/checkbox";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue
} from "@/ui/components/select";

interface PreviewSelectProps<T extends string> {
  value: T;
  options: { value: T; label: string }[];
  onChange: (next: T) => void;
  ariaLabel: string;
}

export function PreviewSelect<T extends string>({ value, options, onChange, ariaLabel }: PreviewSelectProps<T>) {
  return (
    <Select value={value} onValueChange={(next) => onChange(next as T)}>
      <SelectTrigger aria-label={ariaLabel} className="h-9 w-auto min-w-0 flex-1">
        <SelectValue />
      </SelectTrigger>
      <SelectContent position="popper" className="max-h-72 min-w-[var(--radix-select-trigger-width)]">
        {options.map((option) => (
          <SelectItem key={option.value} value={option.value}>
            {option.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

export function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="rounded-lg border bg-card p-3 text-card-foreground">
      <h3 className="mb-2.5 text-xs font-medium uppercase tracking-wider text-muted-foreground">{title}</h3>
      <div className="space-y-2">{children}</div>
    </section>
  );
}

export function PreviewRow({ label, children }: { label?: string; children: ReactNode }) {
  return (
    <div className="flex items-center gap-2">
      {label ? (
        <span className="w-[52px] flex-none text-[calc(var(--ui-font)_-_1px)] text-muted-foreground">{label}</span>
      ) : null}
      {children}
    </div>
  );
}

export function CheckField({
  checked,
  onChange,
  label
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  label: string;
}) {
  return (
    <label className="flex cursor-pointer items-center gap-2 text-sm">
      <Checkbox checked={checked} onCheckedChange={(next) => onChange(next === true)} />
      <span>{label}</span>
    </label>
  );
}
