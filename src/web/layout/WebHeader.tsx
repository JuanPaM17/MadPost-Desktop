/**
 * Encabezado compacto - solo visible en moviles (< 768px).
 *
 * Muestra el nombre del servidor y el nombre del usuario.
 * En tablet/desktop el sidebar reemplaza esta funcion.
 */

import { Badge, Flex, Heading, IconButton, Text } from "@chakra-ui/react";
import { LogOut } from "lucide-react";
import { useWebSession } from "../context/WebSessionContext";

export function WebHeader() {
  const { user, serverName, logout } = useWebSession();

  return (
    <Flex
      as="header"
      align="center"
      justify="space-between"
      px="4"
      h="52px"
      shrink="0"
      background="linear-gradient(to right, #4f46e5, #6366f1)"
      color="white"
    >
      <Heading size="sm" fontWeight="semibold">
        {serverName || "MadPost"}
      </Heading>
      <Flex align="center" gap="2">
        <Text fontSize="xs" color="whiteAlpha.900" truncate maxW="100px">
          {user.displayName || user.username}
        </Text>
        <Badge bg="whiteAlpha.300" color="white" borderRadius="sm" fontSize="2xs">
          {roleLabel(user.role)}
        </Badge>
        <IconButton
          aria-label="Cerrar sesion"
          size="sm"
          variant="ghost"
          color="white"
          _hover={{ bg: "whiteAlpha.200" }}
          onClick={logout}
        >
          <LogOut size={16} />
        </IconButton>
      </Flex>
    </Flex>
  );
}

function roleLabel(role: string) {
  if (role === "ADMIN") return "Admin";
  if (role === "SELLER") return "Vendedor";
  return role;
}
