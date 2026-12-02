import { Box, Button, Input, Text } from "@chakra-ui/react";
import { Check, ChevronDown } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

export type ScrollableSelectOption = { value: string; label: string };

export function ScrollableSelect({ value, options, placeholder, onValueChange, disabled = false, placement = "top", showSearch = true }: { value: string; options: ScrollableSelectOption[]; placeholder: string; onValueChange: (value: string) => void; disabled?: boolean; placement?: "top" | "bottom"; showSearch?: boolean }) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [dropdownStyle, setDropdownStyle] = useState<React.CSSProperties>({});
  const rootRef = useRef<HTMLDivElement>(null);
  const dropdownRef = useRef<HTMLDivElement>(null);
  const selected = options.find((option) => option.value === value);
  const filteredOptions = options.filter((option) => option.label.toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()));

  useEffect(() => {
    const close = (event: MouseEvent) => {
      if (rootRef.current?.contains(event.target as Node)) return;
      if (dropdownRef.current?.contains(event.target as Node)) return;
      setOpen(false);
    };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, []);

  function handleOpen() {
    if (!rootRef.current) return;
    const rect = rootRef.current.getBoundingClientRect();
    const dropdownH = 240;
    const spaceBelow = window.innerHeight - rect.bottom;
    const spaceAbove = rect.top;
    const useBottom = placement === "bottom" || (placement === "top" && spaceAbove < dropdownH && spaceBelow >= dropdownH);
    if (useBottom) {
      setDropdownStyle({ position: "fixed", top: rect.bottom + 4, left: rect.left, width: rect.width, zIndex: 9999 });
    } else {
      setDropdownStyle({ position: "fixed", bottom: window.innerHeight - rect.top + 4, left: rect.left, width: rect.width, zIndex: 9999 });
    }
    setOpen((current) => !current);
    setQuery("");
  }

  const dropdown = open ? (
    <Box ref={dropdownRef} style={dropdownStyle} bg="white" borderWidth="1px" borderColor="gray.200" borderRadius="md" boxShadow="lg">
      {showSearch ? <Box p="2" borderBottomWidth="1px" borderColor="gray.100"><Input autoFocus size="sm" placeholder="Buscar..." value={query} onChange={(event) => setQuery(event.target.value)} onKeyDown={(event) => event.stopPropagation()} /></Box> : null}
      <Box maxH="200px" overflowY="auto">
        {filteredOptions.map((option) => <Button key={option.value} type="button" w="full" minH="32px" px="3" borderRadius="0" variant="ghost" justifyContent="space-between" fontWeight="normal" onClick={() => { onValueChange(option.value); setOpen(false); }}><Text truncate>{option.label}</Text>{option.value === value ? <Check size={16} color="#6366f1" /> : null}</Button>)}
        {!filteredOptions.length ? <Text px="3" py="3" color="gray.500" fontSize="sm">No hay resultados.</Text> : null}
      </Box>
    </Box>
  ) : null;

  return (
    <Box ref={rootRef} position="relative" w="full">
      <Button type="button" w="full" variant="outline" justifyContent="space-between" fontWeight="normal" disabled={disabled} onClick={handleOpen}>
        <Text truncate color={selected ? "gray.800" : "gray.500"}>{selected?.label ?? placeholder}</Text>
        <ChevronDown size={17} />
      </Button>
      {open ? createPortal(dropdown, document.body) : null}
    </Box>
  );
}
