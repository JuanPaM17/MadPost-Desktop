/**
 * Pantalla temporal post-login.
 *
 * Confirma que la sesion esta activa, muestra nombre y rol del usuario,
 * y ofrece cerrar sesion.
 *
 * Esta pantalla se reemplazara por HomeView en la Fase 4.
 *
 * # Deteccion de expiracion
 *
 * Realiza un poll periodico a /api/v1/auth/web-me para detectar si la sesion
 * expiro (por inactividad, cambio de contrasena, o desactivacion del usuario).
 * Si el servidor responde 401, regresa al login con mensaje apropiado.
 * Si hay error de red, NO regresa al login (sesion puede seguir activa).
 */

import { Badge, Box, Button, Flex, Spinner, Stack, Text } from "@chakra-ui/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { webLogout, webGetMe, canAccessModule } from "./webAuth";
import type { WebLoginResult } from "./webAuth";

type Props = {
  user: WebLoginResult;
  serverName: string;
  onLogout: () => void;
};

const ROLE_LABELS: Record<string, string> = {
  ADMIN: "Administrador",
  SELLER: "Vendedor",
};

// Intervalo de verificacion de sesion: cada 5 minutos.
// No es actividad del usuario; solo detecta expiracion/revocacion.
const SESSION_CHECK_INTERVAL_MS = 5 * 60 * 1000;

export function WebHomeStub({ user, serverName, onLogout }: Props) {
  const [loading, setLoading] = useState(false);
  const [logoutWarning, setLogoutWarning] = useState(false);
  const onLogoutRef = useRef(onLogout);
  onLogoutRef.current = onLogout;

  // Poll de sesion: detecta expiracion sin que el usuario haga una accion
  const checkSession = useCallback(async () => {
    const me = await webGetMe();
    if (me === null) {
      // 401: sesion expirada o revocada. Ir al login.
      onLogoutRef.current();
    }
    // Si me es un WebUser valido: sesion activa, no hacer nada.
    // Si lanza WebAuthError kind="network": ignorar (no cerrar sesion por desconexion).
  }, []);

  useEffect(() => {
    const id = setInterval(() => { void checkSession(); }, SESSION_CHECK_INTERVAL_MS);
    return () => clearInterval(id);
  }, [checkSession]);

  async function handleLogout() {
    setLoading(true);
    const confirmed = await webLogout();
    if (!confirmed) {
      // La revocacion en el servidor puede no haberse completado.
      // El frontend igual limpia el estado; informar al usuario.
      setLogoutWarning(true);
      await new Promise((r) => setTimeout(r, 1500));
    }
    onLogout();
  }

  const roleLabel = ROLE_LABELS[user.role] ?? user.role;

  return (
    <Flex minH="100vh" direction="column" align="center" justify="center" bg="gray.50" p="6">
      <Box
        maxW="400px"
        w="full"
        bg="white"
        borderRadius="xl"
        boxShadow="md"
        p="8"
      >
        <Stack gap="5">
          {/* Encabezado */}
          <Box textAlign="center">
            <Box
              w="56px"
              h="56px"
              borderRadius="lg"
              overflow="hidden"
              mx="auto"
              mb="3"
            >
              <img
                src="/MadPost.png"
                alt="MadPost"
                style={{ width: "100%", height: "100%", objectFit: "contain" }}
                onError={(e) => { (e.currentTarget as HTMLImageElement).style.display = "none"; }}
              />
            </Box>
            <Text fontWeight="bold" fontSize="xl" color="gray.800">MadPost</Text>
            <Text fontSize="sm" color="gray.500">{serverName}</Text>
          </Box>

          {/* Confirmacion de sesion */}
          <Box
            borderWidth="1px"
            borderRadius="lg"
            p="4"
            bg="green.50"
            borderColor="green.200"
          >
            <Text fontSize="sm" fontWeight="semibold" color="green.700" mb="1">
              Sesion iniciada
            </Text>
            <Text fontSize="sm" color="green.700">
              Hola, <strong>{user.displayName || user.username}</strong>
            </Text>
          </Box>

          {/* Datos del usuario */}
          <Stack gap="2">
            <Flex justify="space-between" align="center">
              <Text fontSize="sm" color="gray.500">Usuario</Text>
              <Text fontSize="sm" fontWeight="medium" color="gray.700">{user.username}</Text>
            </Flex>
            <Flex justify="space-between" align="center">
              <Text fontSize="sm" color="gray.500">Rol</Text>
              <Badge colorPalette="purple" variant="subtle">{roleLabel}</Badge>
            </Flex>
            <Flex justify="space-between" align="center">
              <Text fontSize="sm" color="gray.500">Permisos</Text>
              <Text fontSize="sm" fontWeight="medium" color="gray.700">{user.permissions.length}</Text>
            </Flex>
          </Stack>

          {/* Modulos disponibles segun permisos */}
          <Box>
            <Text fontSize="xs" fontWeight="semibold" color="gray.500" mb="2">
              Modulos disponibles
            </Text>
            <Flex gap="2" flexWrap="wrap">
              {canAccessModule(user.permissions, "pos") && (
                <Badge colorPalette="purple" variant="subtle">Punto de Venta</Badge>
              )}
              {canAccessModule(user.permissions, "tables") && (
                <Badge colorPalette="blue" variant="subtle">Mesas</Badge>
              )}
              {canAccessModule(user.permissions, "history") && (
                <Badge colorPalette="green" variant="subtle">Historial</Badge>
              )}
              {canAccessModule(user.permissions, "profile") && (
                <Badge colorPalette="gray" variant="subtle">Mi Perfil</Badge>
              )}
              {user.permissions.length === 0 && (
                <Text fontSize="xs" color="orange.600">Sin modulos asignados.</Text>
              )}
            </Flex>
          </Box>

          {logoutWarning && (
            <Text fontSize="xs" color="orange.600">
              La sesion se cerro localmente. Es posible que la revocacion en el servidor
              no se haya completado por falta de conexion.
            </Text>
          )}

          <Button
            w="full"
            colorPalette="gray"
            variant="outline"
            size="sm"
            onClick={() => void handleLogout()}
            disabled={loading}
          >
            {loading ? <Spinner size="xs" /> : null}
            Cerrar sesion
          </Button>
        </Stack>
      </Box>

      <Text fontSize="xs" color="gray.400" mt="6">
        MadPost v{__MADPOST_VERSION__}
      </Text>
    </Flex>
  );
}
