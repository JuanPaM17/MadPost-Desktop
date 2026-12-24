/**
 * Shell principal de la interfaz web autenticada.
 *
 * Movil (< 768px):
 *   WebHeader (top) + contenido scrollable + WebNavBottom (fixed bottom)
 *
 * Tablet / Desktop (>= 768px):
 *   WebNavSidebar (sticky left) + contenido scrollable
 */

import { Box, Flex } from "@chakra-ui/react";
import type { ReactNode } from "react";
import type { WebRoute } from "../router/webRouter";
import { WebHeader } from "./WebHeader";
import { WebNavBottom } from "./WebNavBottom";
import { WebNavSidebar } from "./WebNavSidebar";

type Props = {
  current: WebRoute;
  onNavigate: (route: WebRoute) => void;
  children: ReactNode;
};

export function WebLayout({ current, onNavigate, children }: Props) {
  return (
    <>
      {/* Mobile layout */}
      <Flex
        direction="column"
        h="100dvh"
        display={{ base: "flex", md: "none" }}
        overflow="hidden"
      >
        <WebHeader />
        <Box flex="1" overflowY="auto" pb="56px">
          {children}
        </Box>
        <WebNavBottom current={current} onNavigate={onNavigate} />
      </Flex>

      {/* Tablet / Desktop layout */}
      <Flex
        h="100dvh"
        overflow="hidden"
        display={{ base: "none", md: "flex" }}
      >
        <WebNavSidebar current={current} onNavigate={onNavigate} />
        <Box flex="1" overflowY="auto" bg="gray.50">
          {children}
        </Box>
      </Flex>
    </>
  );
}
