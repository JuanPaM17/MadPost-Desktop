import { Box, Button, Flex, Input } from "@chakra-ui/react";
import { X } from "lucide-react";
import { useRef } from "react";

const BILLS = [2_000, 5_000, 10_000, 20_000, 50_000, 100_000];

interface CashInputProps {
  value: string;
  onChange: (value: string) => void;
  onClear?: () => void;
  exact?: number;
  placeholder?: string;
}

export function CashInput({ value, onChange, onClear, exact, placeholder = "0" }: CashInputProps) {
  const inputRef = useRef<HTMLInputElement>(null);
  // true = el próximo clic de billete acumula; false = reemplaza
  const billAccumulating = useRef(false);

  function handleClear() {
    billAccumulating.current = false;
    if (onClear) {
      onClear();
    } else {
      onChange("");
    }
    requestAnimationFrame(() => inputRef.current?.focus());
  }

  function applyBill(bill: number) {
    if (billAccumulating.current) {
      const base = Number(value.replace(/\D/g, "")) || 0;
      onChange(String(base + bill));
    } else {
      onChange(String(bill));
      billAccumulating.current = true;
    }
    requestAnimationFrame(() => inputRef.current?.focus());
  }

  return (
    <Box>
      <Box position="relative">
        <Input
          ref={inputRef}
          value={value}
          onChange={(e) => { const v = e.target.value.replace(/\D/g, ""); billAccumulating.current = false; onChange(v); }}
          type="text"
          inputMode="numeric"
          placeholder={placeholder}
          pr={value ? "8" : "3"}
        />
        {value ? (
          <button
            type="button"
            onClick={handleClear}
            aria-label="Limpiar"
            style={{ position: "absolute", right: 6, top: "50%", transform: "translateY(-50%)", display: "flex", alignItems: "center", justifyContent: "center", width: 22, height: 22, borderRadius: 4, border: "none", background: "transparent", cursor: "pointer", color: "#f87171", padding: 0 }}
            onMouseEnter={(e) => { (e.currentTarget as HTMLButtonElement).style.background = "#fef2f2"; (e.currentTarget as HTMLButtonElement).style.color = "#dc2626"; }}
            onMouseLeave={(e) => { (e.currentTarget as HTMLButtonElement).style.background = "transparent"; (e.currentTarget as HTMLButtonElement).style.color = "#f87171"; }}
          >
            <X size={14} />
          </button>
        ) : null}
      </Box>
      <Flex mt="2" gap="2" flexWrap="wrap">
        {BILLS.map((b) => (
          <Button key={b} size="xs" variant="outline" colorPalette="gray" onClick={() => applyBill(b)}>
            ${(b / 1000).toFixed(0)}k
          </Button>
        ))}
        {exact !== undefined ? (
          <Button size="xs" variant="outline" colorPalette="gray" onClick={() => { onChange(String(exact)); onClear?.(); }}>
            Exacto
          </Button>
        ) : null}
      </Flex>
    </Box>
  );
}
