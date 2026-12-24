import { Box, Flex, Heading, Text } from "@chakra-ui/react";
import { History } from "lucide-react";

export function WebHistoryScreen() {
  return (
    <Box p="6">
      <Flex align="center" gap="3" mb="2">
        <History size={24} color="var(--chakra-colors-indigo-600)" />
        <Heading size="lg">Historial</Heading>
      </Flex>
      <Text color="gray.500">Historial de ventas - proximamente.</Text>
    </Box>
  );
}
