/**
 * Sidebar de navegacion - tablets y escritorio (>= 768px).
 *
 * Reutiliza la identidad visual del sidebar Desktop (gradiente indigo,
 * iconos Lucide, espaciados) sin importar dependencias exclusivas de Tauri.
 * El patron de items activos y colapsado es identico al de MainView.
 */

import { Badge, Box, Button, Flex, Heading, Separator, Text } from "@chakra-ui/react";
import {
  History, LayoutDashboard, LogOut, PanelLeftClose, PanelLeftOpen,
  ShoppingCart, Table2, UserRound,
} from "lucide-react";
import { useState } from "react";
import { useWebSession } from "../context/WebSessionContext";
import type { WebRoute } from "../router/webRouter";

type NavItem = {
  route: WebRoute;
  label: string;
  icon: React.ElementType;
  permission: Parameters<typeof import("../webAuth")["canAccessModule"]>[1];
};

const NAV_ITEMS: NavItem[] = [
  { route: "home",    label: "Inicio",          icon: LayoutDashboard, permission: "home" },
  { route: "pos",     label: "Punto de Venta",  icon: ShoppingCart,    permission: "pos" },
  { route: "tables",  label: "Mesas",           icon: Table2,          permission: "tables" },
  { route: "history", label: "Historial",       icon: History,         permission: "history" },
  { route: "profile", label: "Mi Perfil",       icon: UserRound,       permission: "profile" },
];

type Props = {
  current: WebRoute;
  onNavigate: (route: WebRoute) => void;
};

export function WebNavSidebar({ current, onNavigate }: Props) {
  const { user, serverName, canAccess, logout } = useWebSession();
  const [collapsed, setCollapsed] = useState(false);

  const visibleItems = NAV_ITEMS.filter((item) => canAccess(item.permission));

  return (
    <Flex
      w={collapsed ? "72px" : "240px"}
      shrink="0"
      direction="column"
      color="white"
      background="linear-gradient(to bottom, #4f46e5, #6366f1)"
      transition="width 0.18s ease"
      overflow="hidden"
      h="100dvh"
      position="sticky"
      top="0"
    >
      {/* Encabezado */}
      <Flex
        px={collapsed ? "3" : "5"}
        pt="5"
        pb="4"
        align="center"
        justify={collapsed ? "center" : "space-between"}
      >
        <Box display={collapsed ? "none" : "block"}>
          <Heading size="md">{serverName || "MadPost"}</Heading>
          <Text mt="0.5" color="whiteAlpha.800" fontSize="xs">
            Punto de venta
          </Text>
        </Box>
        <Button
          aria-label={collapsed ? "Expandir menu" : "Colapsar menu"}
          size="sm"
          variant="ghost"
          color="white"
          _hover={{ bg: "whiteAlpha.200" }}
          onClick={() => setCollapsed((v) => !v)}
        >
          {collapsed ? <PanelLeftOpen size={18} /> : <PanelLeftClose size={18} />}
        </Button>
      </Flex>

      {/* Usuario */}
      {!collapsed && (
        <Box px="5" pb="4">
          <Text fontWeight="semibold" fontSize="sm" truncate>
            {user.displayName || user.username}
          </Text>
          <Badge mt="1" bg="whiteAlpha.300" color="white" borderRadius="sm" fontSize="xs">
            {roleLabel(user.role)}
          </Badge>
        </Box>
      )}

      <Separator borderColor="whiteAlpha.300" mx="3" />

      {/* Items de navegacion */}
      <Box flex="1" overflowY="auto" px="3" pt="3" pb="2" className="sidebar-scroll">
        {visibleItems.map((item) => (
          <SidebarButton
            key={item.route}
            icon={item.icon}
            label={item.label}
            active={current === item.route}
            collapsed={collapsed}
            onClick={() => onNavigate(item.route)}
          />
        ))}
      </Box>

      {/* Footer */}
      <Box px="3" pb="4">
        <Separator borderColor="whiteAlpha.300" mb="3" />
        <SidebarButton
          icon={LogOut}
          label="Cerrar sesion"
          active={false}
          collapsed={collapsed}
          onClick={logout}
        />
      </Box>
    </Flex>
  );
}

function SidebarButton({
  icon: Icon,
  label,
  active,
  collapsed,
  onClick,
}: {
  icon: React.ElementType;
  label: string;
  active: boolean;
  collapsed: boolean;
  onClick: () => void;
}) {
  return (
    <Button
      w="full"
      justifyContent={collapsed ? "center" : "start"}
      variant="ghost"
      color="white"
      bg={active ? "whiteAlpha.300" : "transparent"}
      _hover={{ bg: "whiteAlpha.200" }}
      mb="1"
      title={collapsed ? label : undefined}
      onClick={onClick}
    >
      <Icon size={18} />
      {!collapsed && label}
    </Button>
  );
}

function roleLabel(role: string) {
  if (role === "ADMIN") return "Administrador";
  if (role === "SELLER") return "Vendedor";
  return role;
}
