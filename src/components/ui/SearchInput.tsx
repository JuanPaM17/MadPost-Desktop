import { Box, Input } from "@chakra-ui/react";
import { X, Search } from "lucide-react";
import { useRef } from "react";

interface SearchInputProps {
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  size?: "sm" | "md" | "lg";
  flex?: string | number;
  minW?: string | Record<string, string>;
  maxW?: string | Record<string, string>;
  w?: string | Record<string, string>;
}

export function SearchInput({ value, onChange, placeholder, size = "md", flex, minW, maxW, w }: SearchInputProps) {
  const iconTop = size === "sm" ? 9 : 11;
  const inputRef = useRef<HTMLInputElement>(null);

  return (
    <Box position="relative" flex={flex} minW={minW} maxW={maxW} w={w}>
      <Search size={size === "sm" ? 15 : 17} color="#6b7280" style={{ position: "absolute", left: 12, top: iconTop, zIndex: 1 }} />
      <Input
        ref={inputRef}
        pl="10"
        pr={value ? "8" : "3"}
        size={size}
        placeholder={placeholder}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => { if (e.key === "Escape") onChange(""); }}
      />
      {value ? (
        <button
          type="button"
          onClick={() => { onChange(""); requestAnimationFrame(() => inputRef.current?.focus()); }}
          aria-label="Limpiar busqueda"
          style={{ position: "absolute", right: 6, top: "50%", transform: "translateY(-50%)", display: "flex", alignItems: "center", justifyContent: "center", width: 22, height: 22, borderRadius: 4, border: "none", background: "transparent", cursor: "pointer", color: "#f87171", padding: 0 }}
          onMouseEnter={(e) => { (e.currentTarget as HTMLButtonElement).style.background = "#fef2f2"; (e.currentTarget as HTMLButtonElement).style.color = "#dc2626"; }}
          onMouseLeave={(e) => { (e.currentTarget as HTMLButtonElement).style.background = "transparent"; (e.currentTarget as HTMLButtonElement).style.color = "#f87171"; }}
        >
          <X size={14} />
        </button>
      ) : null}
    </Box>
  );
}
