/**
 * Barra de navegacion inferior - moviles (< 768px).
 *
 * Iconos + etiquetas, areas tactiles amplias (min-h 56px),
 * fondo solido con borde superior sutil.
 */

import { Box, Flex, Text } from "@chakra-ui/react";
import {
  History, LayoutDashboard, ShoppingCart, Table2, UserRound,
} from "lucide-react";
import { useWebSession } from "../context/WebSessionContext";
import type { WebRoute } from "../router/webRouter";

type NavItem = {
  route: WebRoute;
  label: string;
  icon: React.ElementType;
  permission: Parameters<typeof import("../webAuth")["canAccessModule"]>[1];
};

const NAV_ITEMS: NavItem[] = [
  { route: "home",    label: "Inicio",   icon: LayoutDashboard, permission: "home" },
  { route: "pos",     label: "Venta",    icon: ShoppingCart,    permission: "pos" },
  { route: "tables",  label: "Mesas",    icon: Table2,          permission: "tables" },
  { route: "history", label: "Historial",icon: History,         permission: "history" },
  { route: "profile", label: "Perfil",   icon: UserRound,       permission: "profile" },
];

type Props = {
  current: WebRoute;
  onNavigate: (route: WebRoute) => void;
};

export function WebNavBottom({ current, onNavigate }: Props) {
  const { canAccess } = useWebSession();
  const visibleItems = NAV_ITEMS.filter((item) => canAccess(item.permission));

  return (
    <Flex
      as="nav"
      position="fixed"
      bottom="0"
      left="0"
      right="0"
      zIndex="10"
      bg="white"
      borderTop="1px solid"
      borderColor="gray.200"
      h="56px"
      align="stretch"
    >
      {visibleItems.map((item) => (
        <BottomNavItem
          key={item.route}
          icon={item.icon}
          label={item.label}
          active={current === item.route}
          onClick={() => onNavigate(item.route)}
          flex={1 / visibleItems.length}
        />
      ))}
    </Flex>
  );
}

function BottomNavItem({
  icon: Icon,
  label,
  active,
  onClick,
  flex,
}: {
  icon: React.ElementType;
  label: string;
  active: boolean;
  onClick: () => void;
  flex: number;
}) {
  return (
    <Flex
      direction="column"
      align="center"
      justify="center"
      gap="0.5"
      flex={flex}
      minH="56px"
      cursor="pointer"
      color={active ? "indigo.600" : "gray.500"}
      bg={active ? "indigo.50" : "transparent"}
      _active={{ bg: "gray.100" }}
      onClick={onClick}
      userSelect="none"
    >
      <Icon size={20} />
      <Text fontSize="2xs" fontWeight={active ? "semibold" : "normal"} lineHeight="1">
        {label}
      </Text>
    </Flex>
  );
}
