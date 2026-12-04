import { Settings2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";

import type { DialectInfo } from "./engine";

interface Props {
  dialects: DialectInfo[];
  dialect: string;
  /** Features that differ from the dialect's defaults. */
  features: Record<string, boolean>;
  onChange(dialect: string, features: Record<string, boolean>): void;
}

/** The dialect of the session, and below it the dialect's feature flags. */
export function DialectMenu({ dialects, dialect, features, onChange }: Props) {
  const current = dialects.find((candidate) => candidate.name === dialect);
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button variant="outline" size="sm" disabled={!current} data-action="dialect">
          <Settings2 />
          {dialect}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="w-96 space-y-4">
        <div className="grid gap-1.5">
          <Label htmlFor="dialect">Dialect</Label>
          <Select
            value={dialect}
            // Flags belong to a dialect, so a new dialect starts from its defaults.
            onValueChange={(name) => onChange(name, {})}
          >
            <SelectTrigger id="dialect" className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {dialects.map((candidate) => (
                <SelectItem key={candidate.name} value={candidate.name}>
                  {candidate.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          {current && <p className="text-xs text-muted-foreground">{current.description}</p>}
        </div>
        <div className="space-y-3">
          <p className="text-sm font-medium">Features of {dialect}</p>
          {current?.features.length === 0 && (
            <p className="text-xs text-muted-foreground">This dialect has none.</p>
          )}
          {current?.features.map((feature) => {
            const enabled = features[feature.name] ?? feature.default;
            return (
              <div key={feature.name} className="flex items-start gap-3">
                <Switch
                  id={`feature-${feature.name}`}
                  checked={enabled}
                  onCheckedChange={(on) => {
                    const next = { ...features };
                    // Keep only what differs from the default.
                    if (on === feature.default) delete next[feature.name];
                    else next[feature.name] = on;
                    onChange(dialect, next);
                  }}
                  className="mt-0.5"
                />
                <div className="grid gap-1">
                  <Label htmlFor={`feature-${feature.name}`} className="font-mono">
                    {feature.name}
                  </Label>
                  <p className="text-xs text-muted-foreground">
                    {feature.description} Default: {feature.default ? "on" : "off"}.
                  </p>
                </div>
              </div>
            );
          })}
        </div>
      </PopoverContent>
    </Popover>
  );
}
