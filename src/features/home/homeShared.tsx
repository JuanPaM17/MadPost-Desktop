/**
 * Subcomponentes visuales compartidos entre HomeView (Desktop) y WebHomeScreen (Web).
 *
 * No contiene logica de datos ni dependencias nativas.
 * Solo presentacion: StatCard, QuickButton, money.
 */

import { Box, Button, Flex, Text } from "@chakra-ui/react";

// ---------------------------------------------------------------------------
// StatCard
// ---------------------------------------------------------------------------
export function StatCard({ icon, color, title, value, subtitle, action, onAction }: {
  icon: React.ReactNode;
  color: string;
  title: string;
  value: string;
  subtitle: string;
  action?: string;
  onAction: () => void;
}) {
  const colors: Record<string, { bg: string; iconBg: string; iconColor: string }> = {
    green:  { bg: "green.50",  iconBg: "green.100",  iconColor: "#16a34a" },
    orange: { bg: "orange.50", iconBg: "orange.100", iconColor: "#ea580c" },
    purple: { bg: "purple.50", iconBg: "purple.100", iconColor: "#7c3aed" },
    blue:   { bg: "blue.50",   iconBg: "blue.100",   iconColor: "#2563eb" },
    red:    { bg: "red.50",    iconBg: "red.100",    iconColor: "#dc2626" },
    teal:   { bg: "teal.50",   iconBg: "teal.100",   iconColor: "#0f766e" },
  };
  const c = colors[color] ?? colors.blue;
  return (
    <Box bg={c.bg} borderRadius="md" p="4" borderWidth="1px" borderColor="gray.200">
      <Flex align="center" justify="space-between" mb="2">
        <Flex align="center" gap="2">
          <Flex w="28px" h="28px" align="center" justify="center" borderRadius="md" bg={c.iconBg} color={c.iconColor}>
            {icon}
          </Flex>
          <Text fontWeight="semibold" color="gray.500" fontSize="xs">{title}</Text>
        </Flex>
        {action ? (
          <Button size="xs" variant="ghost" colorPalette="gray" onClick={onAction}>{action}</Button>
        ) : null}
      </Flex>
      <Text fontWeight="bold" fontSize="lg" lineHeight="1.2">{value}</Text>
      <Text color="gray.400" fontSize="xs" mt="0.5">{subtitle}</Text>
    </Box>
  );
}

// ---------------------------------------------------------------------------
// QuickButton
// ---------------------------------------------------------------------------
export function QuickButton({ icon, label, onClick, colorPalette }: {
  icon: React.ReactNode;
  label: string;
  onClick: () => void;
  colorPalette: string;
}) {
  return (
    <Button variant="outline" colorPalette={colorPalette} size="sm" onClick={onClick}>
      {icon}{label}
    </Button>
  );
}

// ---------------------------------------------------------------------------
// money
// ---------------------------------------------------------------------------
export function money(value: number) {
  return new Intl.NumberFormat("es-CO", {
    style: "currency",
    currency: "COP",
    maximumFractionDigits: 0,
  }).format(value);
}
