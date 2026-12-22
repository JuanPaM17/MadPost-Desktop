import { Badge, Box, Button, Flex, Input, Spinner, Stack, Text } from "@chakra-ui/react";
import { ChevronDown, Database, Pencil, Plus, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { devDbInstanceService, type DevDbInstance } from "./DevDbInstanceService";

export function DevDbSelector() {
  const [instances, setInstances] = useState<DevDbInstance[]>([]);
  const [activeId, setActiveId] = useState("default");
  const [open, setOpen] = useState(false);
  const [showAdd, setShowAdd] = useState(false);
  const [showNewInline, setShowNewInline] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);
  const ref = useRef<HTMLDivElement>(null);

  function refresh() {
    setInstances(devDbInstanceService.getAll());
    setActiveId(devDbInstanceService.getActive().id);
  }

  useEffect(() => { refresh(); }, []);

  useEffect(() => {
    if (!open) return;
    function handler(e: MouseEvent) {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    }
    document.addEventListener("mousedown", handler);
    return () => document.removeEventListener("mousedown", handler);
  }, [open]);

  const active = instances.find((i) => i.id === activeId) ?? instances[0];

  async function select(id: string) {
    if (id === activeId) { setOpen(false); return; }
    setOpen(false);
    await devDbInstanceService.setActive(id);
  }

  async function remove(id: string) {
    await devDbInstanceService.removeInstance(id);
    refresh();
  }

  return (
    <Box position="absolute" top="3" left="3" zIndex="10" ref={ref}>
      {/* Trigger row */}
      <Flex align="center" gap="1">
        <Button
          size="xs"
          variant="ghost"
          color="whiteAlpha.900"
          _hover={{ bg: "whiteAlpha.200" }}
          onClick={() => { setOpen((v) => !v); setShowAdd(false); setShowNewInline(false); setEditingId(null); }}
          gap="1.5"
          px="2"
        >
          <Database size={13} />
          <Text fontSize="xs" maxW="110px" overflow="hidden" textOverflow="ellipsis" whiteSpace="nowrap">
            {active?.name ?? "Principal"}
          </Text>
          {activeId !== "default" && (
            <Badge size="xs" colorPalette="yellow" variant="solid" ml="1">DEV</Badge>
          )}
          <ChevronDown size={12} />
        </Button>
        <Button
          size="xs"
          variant="ghost"
          color="whiteAlpha.700"
          _hover={{ bg: "whiteAlpha.200", color: "whiteAlpha.900" }}
          p="1"
          minW="0"
          h="auto"
          title="Nueva DB vacia"
          onClick={() => { setShowNewInline((v) => !v); setOpen(false); }}
        >
          <Plus size={12} />
        </Button>
      </Flex>

      {/* Inline new DB form */}
      {showNewInline && (
        <NewEmptyDbForm
          onAdd={(inst) => {
            refresh();
            setShowNewInline(false);
            void devDbInstanceService.setActive(inst.id);
          }}
          onCancel={() => setShowNewInline(false)}
        />
      )}

      {/* Dropdown */}
      {open && (
        <Box
          position="absolute"
          top="calc(100% + 4px)"
          left="0"
          bg="white"
          color="gray.800"
          borderRadius="md"
          boxShadow="lg"
          borderWidth="1px"
          borderColor="gray.200"
          minW="240px"
          overflow="hidden"
          zIndex="popover"
        >
          <Stack gap="0" py="1">
            {instances.map((inst) => (
              <Box key={inst.id}>
                {editingId === inst.id ? (
                  <Box px="3" py="2" onClick={(e) => e.stopPropagation()}>
                    <EditInstanceForm
                      instance={inst}
                      onSave={async (name, fileBytes) => {
                        await devDbInstanceService.editInstance(inst.id, name, fileBytes);
                        refresh();
                        setEditingId(null);
                      }}
                      onCancel={() => setEditingId(null)}
                    />
                  </Box>
                ) : (
                  <Flex
                    align="center"
                    px="3"
                    py="2"
                    gap="2"
                    cursor="pointer"
                    bg={inst.id === activeId ? "purple.50" : "transparent"}
                    _hover={{ bg: inst.id === activeId ? "purple.50" : "gray.50" }}
                    onClick={() => void select(inst.id)}
                  >
                    <Database size={13} color={inst.id === activeId ? "#6366f1" : "#9ca3af"} />
                    <Text
                      flex="1"
                      fontSize="sm"
                      fontWeight={inst.id === activeId ? "semibold" : "normal"}
                      color={inst.id === activeId ? "purple.700" : "gray.700"}
                      overflow="hidden"
                      textOverflow="ellipsis"
                      whiteSpace="nowrap"
                    >
                      {inst.name}
                    </Text>
                    {inst.id === activeId && (
                      <Box w="6px" h="6px" borderRadius="full" bg="purple.500" flexShrink="0" />
                    )}
                    {inst.id !== "default" && (
                      <Flex gap="1" flexShrink="0">
                        <Button
                          size="xs"
                          variant="ghost"
                          color="gray.400"
                          _hover={{ bg: "gray.100", color: "gray.600" }}
                          p="0"
                          minW="0"
                          h="auto"
                          onClick={(e) => { e.stopPropagation(); setEditingId(inst.id); setShowAdd(false); }}
                        >
                          <Pencil size={12} />
                        </Button>
                        {inst.id !== activeId && (
                          <Button
                            size="xs"
                            variant="ghost"
                            color="red.400"
                            _hover={{ bg: "red.50" }}
                            p="0"
                            minW="0"
                            h="auto"
                            onClick={(e) => { e.stopPropagation(); void remove(inst.id); }}
                          >
                            <Trash2 size={12} />
                          </Button>
                        )}
                      </Flex>
                    )}
                  </Flex>
                )}
              </Box>
            ))}
          </Stack>

          <Box borderTopWidth="1px" borderColor="gray.100" px="3" py="2">
            {showAdd ? (
              <AddInstanceForm
                onAdd={(inst) => {
                  refresh();
                  setShowAdd(false);
                  setOpen(false);
                  void devDbInstanceService.setActive(inst.id);
                }}
                onCancel={() => setShowAdd(false)}
              />
            ) : (
              <Button
                size="xs"
                variant="ghost"
                color="gray.500"
                _hover={{ color: "purple.600", bg: "purple.50" }}
                gap="1.5"
                onClick={() => { setShowAdd(true); setEditingId(null); }}
              >
                <Plus size={13} />
                Agregar instancia
              </Button>
            )}
          </Box>
        </Box>
      )}
    </Box>
  );
}

function NewEmptyDbForm({
  onAdd,
  onCancel,
}: {
  onAdd: (inst: DevDbInstance) => void;
  onCancel: () => void;
}) {
  const [name, setName] = useState("");
  const [error, setError] = useState("");

  function submit() {
    if (!name.trim()) { setError("Nombre requerido."); return; }
    const inst = devDbInstanceService.addEmptyInstance(name);
    onAdd(inst);
  }

  return (
    <Box
      mt="1"
      bg="white"
      color="gray.800"
      borderRadius="md"
      boxShadow="lg"
      borderWidth="1px"
      borderColor="gray.200"
      p="3"
      minW="210px"
      onClick={(e) => e.stopPropagation()}
    >
      <Stack gap="2">
        <Input
          size="xs"
          placeholder="Nombre de la nueva DB"
          value={name}
          onChange={(e) => setName(e.target.value)}
          autoFocus
          onKeyDown={(e) => { if (e.key === "Enter") submit(); if (e.key === "Escape") onCancel(); }}
        />
        {error && <Text fontSize="xs" color="red.500">{error}</Text>}
        <Flex gap="2">
          <Button size="xs" colorPalette="purple" disabled={!name.trim()} onClick={submit} flex="1">Crear</Button>
          <Button size="xs" variant="outline" onClick={onCancel}>Cancelar</Button>
        </Flex>
      </Stack>
    </Box>
  );
}

function AddInstanceForm({
  onAdd,
  onCancel,
}: {
  onAdd: (inst: DevDbInstance) => void;
  onCancel: () => void;
}) {
  const [name, setName] = useState("");
  const [file, setFile] = useState<File | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const fileRef = useRef<HTMLInputElement>(null);

  async function submit() {
    if (!name.trim() || !file) { setError("Nombre y archivo requeridos."); return; }
    setLoading(true); setError("");
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      const inst = await devDbInstanceService.addInstance(name, bytes);
      onAdd(inst);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Error al cargar el archivo.");
    } finally {
      setLoading(false);
    }
  }

  return (
    <Stack gap="2" onClick={(e) => e.stopPropagation()}>
      <Input
        size="xs"
        placeholder="Nombre de la instancia"
        value={name}
        onChange={(e) => setName(e.target.value)}
        autoFocus
      />
      <FilePickerButton file={file} fileRef={fileRef} onChange={setFile} />
      {error && <Text fontSize="xs" color="red.500">{error}</Text>}
      <Flex gap="2">
        <Button size="xs" colorPalette="purple" disabled={loading || !name.trim() || !file} onClick={() => void submit()} flex="1">
          {loading ? <Spinner size="xs" /> : "Cargar"}
        </Button>
        <Button size="xs" variant="outline" onClick={onCancel} disabled={loading}>Cancelar</Button>
      </Flex>
    </Stack>
  );
}

function EditInstanceForm({
  instance,
  onSave,
  onCancel,
}: {
  instance: DevDbInstance;
  onSave: (name: string, fileBytes?: Uint8Array) => Promise<void>;
  onCancel: () => void;
}) {
  const [name, setName] = useState(instance.name);
  const [file, setFile] = useState<File | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const fileRef = useRef<HTMLInputElement>(null);

  async function submit() {
    if (!name.trim()) { setError("El nombre es requerido."); return; }
    setLoading(true); setError("");
    try {
      const bytes = file ? new Uint8Array(await file.arrayBuffer()) : undefined;
      await onSave(name, bytes);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Error al guardar.");
    } finally {
      setLoading(false);
    }
  }

  return (
    <Stack gap="2">
      <Input
        size="xs"
        placeholder="Nombre"
        value={name}
        onChange={(e) => setName(e.target.value)}
        autoFocus
      />
      <FilePickerButton file={file} fileRef={fileRef} onChange={setFile} placeholder="Reemplazar .db (opcional)" />
      {error && <Text fontSize="xs" color="red.500">{error}</Text>}
      <Flex gap="2">
        <Button size="xs" colorPalette="purple" disabled={loading || !name.trim()} onClick={() => void submit()} flex="1">
          {loading ? <Spinner size="xs" /> : "Guardar"}
        </Button>
        <Button size="xs" variant="outline" onClick={onCancel} disabled={loading}>Cancelar</Button>
      </Flex>
    </Stack>
  );
}

function FilePickerButton({
  file,
  fileRef,
  onChange,
  placeholder = "Seleccionar .db",
}: {
  file: File | null;
  fileRef: React.RefObject<HTMLInputElement | null>;
  onChange: (f: File) => void;
  placeholder?: string;
}) {
  return (
    <Flex align="center" gap="2">
      <Button
        size="xs"
        variant="outline"
        colorPalette="gray"
        onClick={() => fileRef.current?.click()}
        flex="1"
        justifyContent="start"
        overflow="hidden"
      >
        <Text overflow="hidden" textOverflow="ellipsis" whiteSpace="nowrap" fontSize="xs">
          {file ? file.name : placeholder}
        </Text>
      </Button>
      <input
        ref={fileRef}
        type="file"
        accept=".db"
        style={{ display: "none" }}
        onChange={(e) => { const f = e.target.files?.[0]; if (f) onChange(f); }}
      />
    </Flex>
  );
}
