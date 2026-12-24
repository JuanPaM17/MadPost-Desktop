/**
 * Pantalla Inicio - modo Web.
 *
 * Reutiliza StatCard, QuickButton y money de homeShared.tsx.
 * Los datos provienen de GET /api/v1/dashboard/summary via useDashboard.
 * No hay dependencias nativas (SQLite, Tauri, invoke).
 *
 * Accesos rapidos: solo modulos disponibles en Web (pos, tables, history, profile).
 * Los accesos personalizados del Desktop (user_quick_links) se ignoran aqui;
 * se integran cuando el endpoint de perfil los exponga (lote posterior).
 */

import { Alert, Box, Button, Flex, Grid, Heading, Spinner, Text } from "@chakra-ui/react";
import {
  History, Package, RefreshCw,
  ShoppingCart, Table2, WalletCards, WifiOff,
} from "lucide-react";
import { QuickButton, StatCard } from "../../features/home/homeShared";
import { useWebSession } from "../context/WebSessionContext";
import { useDashboard } from "../hooks/useDashboard";
import type { WebRoute } from "../router/webRouter";

type Props = {
  onNavigate: (route: WebRoute) => void;
};

export function WebHomeScreen({ onNavigate }: Props) {
  const { user } = useWebSession();
  const { state, refresh } = useDashboard();

  const perm = (code: string) => user.permissions.includes(code);
  const userName = user.displayName || user.username;

  return (
    <Box p={{ base: "4", md: "6" }} maxW="960px" mx="auto">
      <Heading size="lg" mb="1">Bienvenido, {userName}</Heading>
      <Text color="gray.500" mb="6" fontSize="sm">Resumen del estado actual del sistema.</Text>

      {/* Barra de error no bloqueante (mantiene datos previos visibles) */}
      {state.status === "error" && (
        <Flex
          mb="4" p="3" bg="red.50" borderWidth="1px" borderColor="red.200"
          borderRadius="md" align="center" justify="space-between" gap="3"
        >
          <Flex align="center" gap="2">
            <WifiOff size={16} color="#dc2626" />
            <Text fontSize="sm" color="red.700">
              {state.kind === "network"
                ? "Sin conexion con el servidor."
                : state.kind === "auth"
                ? "Tu sesion expiro. Recarga la pagina para volver a iniciar sesion."
                : "Error al obtener la informacion. Intenta de nuevo."}
            </Text>
          </Flex>
          {state.kind !== "auth" && (
            <Button size="xs" variant="outline" colorPalette="red" onClick={() => void refresh()}>
              <RefreshCw size={13} />Reintentar
            </Button>
          )}
        </Flex>
      )}

      {/* Loading inicial (sin datos previos) */}
      {state.status === "loading" && state.data === null ? (
        <Flex justify="center" py="16">
          <Spinner color="#6366f1" />
        </Flex>
      ) : (
        <>
          {/* Stats */}
          <Grid
            templateColumns={{ base: "1fr", sm: "repeat(2, 1fr)", lg: "repeat(3, 1fr)" }}
            gap="4"
            mb="8"
          >
            {/* Caja */}
            <StatCard
              icon={<WalletCards size={16} />}
              color={state.data?.cash.open ? "green" : "orange"}
              title="Caja"
              value={state.data?.cash.open ? `Caja #${state.data.cash.sessionNumber}` : "Cerrada"}
              subtitle={
                state.data?.cash.open
                  ? `Abierta por ${state.data.cash.openedBy}`
                  : "No hay caja abierta"
              }
              onAction={() => {}}
            />

            {/* Productos activos */}
            <StatCard
              icon={<Package size={16} />}
              color="blue"
              title="Productos"
              value={`${state.data?.activeProducts ?? 0} activos`}
              subtitle="Productos disponibles para venta"
              onAction={() => {}}
            />

            {/* Mesas - solo con tables.use */}
            {perm("tables.use") && (
              <StatCard
                icon={<Table2 size={16} />}
                color="teal"
                title="Mesas"
                value={`${state.data?.totalTables ?? 0} mesas`}
                subtitle={
                  state.data?.tablesWithOpenOrders
                    ? `${state.data.tablesWithOpenOrders} con orden abierta`
                    : "Sin ordenes activas"
                }
                action="Ver Mesas"
                onAction={() => onNavigate("tables")}
              />
            )}

          </Grid>

          {/* Accesos rapidos - solo en tablet/desktop (mobile tiene nav inferior) */}
          <Box display={{ base: "none", md: "block" }}>
            <Text fontWeight="semibold" color="gray.600" fontSize="sm" mb="3">
              ACCESOS RAPIDOS
            </Text>
            <Flex gap="3" flexWrap="wrap">
              {perm("pos.use") && (
                <QuickButton
                  icon={<ShoppingCart size={16} />}
                  label="Punto de Venta"
                  onClick={() => onNavigate("pos")}
                  colorPalette="purple"
                />
              )}
              {perm("tables.use") && (
                <QuickButton
                  icon={<Table2 size={16} />}
                  label="Mesas"
                  onClick={() => onNavigate("tables")}
                  colorPalette="teal"
                />
              )}
              {perm("history.view") && (
                <QuickButton
                  icon={<History size={16} />}
                  label="Historial"
                  onClick={() => onNavigate("history")}
                  colorPalette="gray"
                />
              )}
            </Flex>
          </Box>
        </>
      )}
    </Box>
  );
}
