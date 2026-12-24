import { Box, Flex, Heading, Text } from "@chakra-ui/react";
import { Table2 } from "lucide-react";

export function WebTablesScreen() {
  return (
    <Box p="6">
      <Flex align="center" gap="3" mb="2">
        <Table2 size={24} color="var(--chakra-colors-indigo-600)" />
        <Heading size="lg">Mesas</Heading>
      </Flex>
      <Text color="gray.500">Modulo de mesas - proximamente.</Text>
    </Box>
  );
}
