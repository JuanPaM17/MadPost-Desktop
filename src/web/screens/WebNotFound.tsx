import { Box, Button, Heading, Text } from "@chakra-ui/react";

type Props = {
  onGoHome: () => void;
};

export function WebNotFound({ onGoHome }: Props) {
  return (
    <Box p="10" textAlign="center">
      <Heading size="xl" mb="2" color="gray.400">404</Heading>
      <Heading size="md" mb="2">Pagina no encontrada</Heading>
      <Text color="gray.500" mb="6">
        No tienes acceso a esta seccion o la ruta no existe.
      </Text>
      <Button colorPalette="indigo" onClick={onGoHome}>
        Ir al inicio
      </Button>
    </Box>
  );
}
