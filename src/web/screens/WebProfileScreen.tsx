/**
 * Pantalla Mi Perfil - modo Web.
 *
 * Reutiliza la estructura visual y validaciones de ProfileView (Desktop).
 * Los datos se obtienen del contexto de sesion Web (ya disponibles tras login).
 * Las modificaciones van a PATCH /api/v1/auth/profile.
 *
 * Funcionalidades equivalentes a ProfileView Desktop:
 * - Consulta de username, nombre visible y rol.
 * - Edicion de username y nombre visible.
 * - Cambio de contrasena (con verificacion de actual + confirmacion).
 *
 * Si la contrasena cambia, el servidor revoca todas las sesiones web
 * del usuario y el frontend detecta el 401 en la proxima peticion.
 */

import {
  Badge, Box, Button, Flex, Heading, Input,
  Spinner, Stack, Text,
} from "@chakra-ui/react";
import { Check, Pencil, Save, ShieldCheck, X } from "lucide-react";
import { useState } from "react";
import { apiFetch } from "../../infrastructure/http/httpClient";
import { isApiError } from "../../core/contracts/ServerContract";
import { useWebSession } from "../context/WebSessionContext";

export function WebProfileScreen() {
  const { user, updateUser, logout } = useWebSession();

  const [editing, setEditing] = useState(false);
  const [username, setUsername] = useState(user.username);
  const [displayName, setDisplayName] = useState(user.displayName || "");
  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");

  const avatarLetter = (user.displayName || user.username).charAt(0).toUpperCase();

  function cancel() {
    setUsername(user.username);
    setDisplayName(user.displayName || "");
    setCurrentPassword("");
    setNewPassword("");
    setConfirmation("");
    setError("");
    setEditing(false);
  }

  async function save() {
    setMessage("");
    setError("");

    if (!username.trim()) { setError("El nombre de usuario es obligatorio."); return; }
    if (!displayName.trim()) { setError("El nombre para mostrar es obligatorio."); return; }
    if (newPassword && newPassword.length < 4) { setError("La contrasena debe tener al menos 4 caracteres."); return; }
    if (newPassword && newPassword !== confirmation) { setError("Las contrasenas no coinciden."); return; }
    if (newPassword && !currentPassword) { setError("Debes ingresar tu contrasena actual para cambiarla."); return; }

    setSaving(true);
    try {
      const body: Record<string, string> = {
        username: username.trim(),
        displayName: displayName.trim(),
      };
      if (newPassword) {
        body.currentPassword = currentPassword;
        body.newPassword = newPassword;
      }

      const result = await apiFetch<{
        username: string;
        displayName: string | null;
        passwordChanged: boolean;
      }>("/api/v1/auth/profile", { method: "PATCH", body });

      if (result.passwordChanged) {
        // El servidor revoco todas las sesiones - forzar logout local
        logout();
        return;
      }

      // Actualizar contexto para reflejar cambios en header/sidebar sin recargar
      updateUser({
        username: result.username,
        displayName: result.displayName ?? result.username,
      });

      setCurrentPassword("");
      setNewPassword("");
      setConfirmation("");
      setMessage("Perfil actualizado.");
      setEditing(false);
    } catch (err) {
      if (isApiError(err)) {
        if (err.code === "unauthorized") {
          logout();
          return;
        }
        setError(err.message);
      } else {
        setError(err instanceof Error ? err.message : "No fue posible actualizar el perfil.");
      }
    } finally {
      setSaving(false);
    }
  }

  return (
    <Box p={{ base: "4", md: "6" }} w="full" maxW="1100px" mx="auto">
      {/* Encabezado con avatar */}
      <Flex align="center" gap="4" mb="8" flexWrap="wrap">
        <Flex
          w="76px" h="76px" borderRadius="full"
          bg="#6366f1" color="white"
          align="center" justify="center"
          fontSize="28px" fontWeight="bold"
          flexShrink={0}
        >
          {avatarLetter}
        </Flex>
        <Box flex="1" minW="0">
          <Heading size="lg" truncate>{user.displayName || user.username}</Heading>
          <Text color="gray.500">@{user.username}</Text>
          <RoleBadge role={user.role} />
        </Box>
        <Box textAlign="right">
          {message && (
            <Flex color="#10b981" gap="2" align="center" justify="end" fontWeight="semibold" mb="2">
              <Check size={18} />{message}
            </Flex>
          )}
          {error && (
            <Text color="#ef4444" fontWeight="semibold" mb="2" maxW="280px" textAlign="right">
              {error}
            </Text>
          )}
          <Button
            variant={editing ? "outline" : "solid"}
            colorPalette="purple"
            onClick={() => editing ? cancel() : setEditing(true)}
            disabled={saving}
          >
            {editing ? <><X size={17} />Cancelar</> : <><Pencil size={17} />Editar perfil</>}
          </Button>
        </Box>
      </Flex>

      {/* Contenido */}
      <Flex gap="6" direction={{ base: "column", lg: "row" }}>
        {/* Informacion personal */}
        <Box flex="1" bg="white" borderWidth="1px" borderColor="gray.200" borderRadius="md" p="6">
          <Heading size="md">Informacion personal</Heading>
          <Stack gap="5" mt="6">
            {editing ? (
              <Box>
                <Text mb="2" fontWeight="semibold" fontSize="sm">Usuario</Text>
                <Input
                  value={username}
                  placeholder="Nombre de usuario"
                  onChange={(e) => setUsername(e.target.value)}
                  autoCapitalize="none"
                  autoCorrect="off"
                />
              </Box>
            ) : (
              <ReadOnly label="Usuario" value={user.username} />
            )}
            {editing ? (
              <Box>
                <Text mb="2" fontWeight="semibold" fontSize="sm">Nombre para mostrar</Text>
                <Input
                  value={displayName}
                  placeholder="Tu nombre completo"
                  onChange={(e) => setDisplayName(e.target.value)}
                />
              </Box>
            ) : (
              <ReadOnly label="Nombre para mostrar" value={user.displayName || user.username} />
            )}
            <ReadOnly label="Rol" value={roleLabel(user.role)} />
          </Stack>
        </Box>

        {/* Seguridad */}
        <Box flex="1" bg="white" borderWidth="1px" borderColor="gray.200" borderRadius="md" p="6">
          <Flex align="center" gap="2">
            <ShieldCheck size={19} color="#6366f1" />
            <Heading size="md">Seguridad</Heading>
          </Flex>
          {editing ? (
            <>
              <Text mt="2" color="gray.500" fontSize="sm">
                Deja en blanco si no deseas cambiar la contrasena.
              </Text>
              <Stack gap="5" mt="6">
                <Box>
                  <Text mb="2" fontWeight="semibold" fontSize="sm">Contrasena actual</Text>
                  <Input
                    type="password"
                    value={currentPassword}
                    placeholder="Contrasena actual"
                    onChange={(e) => setCurrentPassword(e.target.value)}
                  />
                </Box>
                <Box>
                  <Text mb="2" fontWeight="semibold" fontSize="sm">Nueva contrasena</Text>
                  <Input
                    type="password"
                    value={newPassword}
                    placeholder="Nueva contrasena (min. 4 caracteres)"
                    onChange={(e) => setNewPassword(e.target.value)}
                  />
                </Box>
                <Box>
                  <Text mb="2" fontWeight="semibold" fontSize="sm">Confirmar contrasena</Text>
                  <Input
                    type="password"
                    value={confirmation}
                    placeholder="Confirmar nueva contrasena"
                    onChange={(e) => setConfirmation(e.target.value)}
                  />
                </Box>
              </Stack>
            </>
          ) : (
            <Stack gap="5" mt="6">
              <ReadOnly label="Contrasena" value="Configurada" />
              <Text color="gray.500" fontSize="sm">
                Puedes actualizarla desde Editar perfil.
              </Text>
            </Stack>
          )}
        </Box>
      </Flex>

      {editing && (
        <Flex justify="end" mt="6">
          <Button
            colorPalette="purple"
            disabled={saving}
            onClick={() => void save()}
          >
            {saving ? <><Spinner size="sm" />&nbsp;Guardando...</> : <><Save size={18} />Guardar cambios</>}
          </Button>
        </Flex>
      )}
    </Box>
  );
}

// ---------------------------------------------------------------------------
// Sub-components (mirror de ProfileView Desktop)
// ---------------------------------------------------------------------------
function ReadOnly({ label, value }: { label: string; value: string }) {
  return (
    <Box>
      <Text color="gray.500" fontSize="xs" fontWeight="bold">{label.toUpperCase()}</Text>
      <Text mt="1" fontWeight="semibold">{value}</Text>
    </Box>
  );
}

function RoleBadge({ role }: { role: string }) {
  return (
    <Badge mt="2" colorPalette={role === "SELLER" ? "green" : "purple"}>
      {roleLabel(role)}
    </Badge>
  );
}

function roleLabel(role: string) {
  if (role === "ADMIN") return "Administrador";
  if (role === "SELLER") return "Vendedor";
  return role;
}
