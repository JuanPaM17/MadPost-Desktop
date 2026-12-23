import { useState, useEffect, useCallback } from "react";
import {
  Box,
  Button,
  Flex,
  Spinner,
  Text,
  Badge,
} from "@chakra-ui/react";
import { Wifi, WifiOff, RefreshCw } from "lucide-react";
import { serverAdapter } from "../core/adapters";
import type { ServerStatus } from "../core/adapters";

type ConnectionState = "checking" | "ok" | "error";

export function DiagnosticApp() {
  const [state, setState] = useState<ConnectionState>("checking");
  const [info, setInfo] = useState<ServerStatus | null>(null);
  const [checking, setChecking] = useState(false);

  const check = useCallback(async () => {
    setChecking(true);
    setState("checking");
    setInfo(null);
    const status = await serverAdapter.status();
    if (status.active) {
      setInfo(status);
      setState("ok");
    } else {
      setState("error");
    }
    setChecking(false);
  }, []);

  useEffect(() => { void check(); }, [check]);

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
        {/* Encabezado */}
        <Flex direction="column" align="center" gap="2" mb="6">
          <Box
            w="56px"
            h="56px"
            borderRadius="lg"
            overflow="hidden"
            flexShrink="0"
          >
            <img
              src="/logo.png"
              alt="MadPost"
              style={{ width: "100%", height: "100%", objectFit: "contain" }}
            />
          </Box>
          <Text fontWeight="bold" fontSize="xl" color="gray.800">
            MadPost
          </Text>
          <Text fontSize="sm" color="gray.500">
            Servidor web local
          </Text>
        </Flex>

        {/* Estado de conexion */}
        <Box
          borderWidth="1px"
          borderRadius="lg"
          p="4"
          mb="5"
          bg={state === "ok" ? "green.50" : state === "error" ? "red.50" : "gray.50"}
          borderColor={state === "ok" ? "green.200" : state === "error" ? "red.200" : "gray.200"}
        >
          <Flex align="center" gap="3">
            {state === "checking" ? (
              <Spinner size="sm" color="#6366f1" borderWidth="2px" />
            ) : state === "ok" ? (
              <Wifi size={18} color="#16a34a" />
            ) : (
              <WifiOff size={18} color="#dc2626" />
            )}
            <Box flex="1">
              <Text
                fontWeight="semibold"
                fontSize="sm"
                color={state === "ok" ? "green.700" : state === "error" ? "red.700" : "gray.600"}
              >
                {state === "checking"
                  ? "Verificando conexion..."
                  : state === "ok"
                  ? "Servidor activo"
                  : "Servidor no disponible"}
              </Text>
              {state === "error" && (
                <Text fontSize="xs" color="red.500" mt="0.5">
                  No fue posible conectar con el servidor.
                  Verifica que MadPost Desktop este abierto
                  y el servidor local este habilitado.
                </Text>
              )}
            </Box>
          </Flex>
        </Box>

        {/* Info del servidor */}
        {info && (
          <Flex direction="column" gap="2" mb="5">
            <Flex justify="space-between" align="center">
              <Text fontSize="xs" color="gray.500">Version del servidor</Text>
              <Badge colorPalette="purple" variant="subtle" fontSize="xs">
                v{info.version}
              </Badge>
            </Flex>
            <Flex justify="space-between" align="center">
              <Text fontSize="xs" color="gray.500">Puerto</Text>
              <Text fontSize="xs" fontWeight="medium" color="gray.700">
                {info.port}
              </Text>
            </Flex>
            {info.localIps.length > 0 && (
              <Box mt="1">
                <Text fontSize="xs" color="gray.500" mb="1.5">
                  Accede desde tu celular con:
                </Text>
                <Flex direction="column" gap="1">
                  {info.localIps.map((ip) => (
                    <Box
                      key={ip}
                      bg="gray.50"
                      borderRadius="md"
                      px="2.5"
                      py="1.5"
                      borderWidth="1px"
                      borderColor="gray.200"
                    >
                      <Text
                        fontSize="xs"
                        fontFamily="mono"
                        color="purple.700"
                        fontWeight="medium"
                      >
                        http://{ip}:{info.port}
                      </Text>
                    </Box>
                  ))}
                </Flex>
              </Box>
            )}
          </Flex>
        )}

        {/* Boton */}
        <Button
          w="full"
          colorPalette="purple"
          variant="outline"
          size="sm"
          onClick={() => void check()}
          loading={checking}
          loadingText="Verificando..."
        >
          <RefreshCw size={14} />
          Verificar conexion
        </Button>
      </Box>

      {/* Pie */}
      <Text fontSize="xs" color="gray.400" mt="6">
        MadPost v{__MADPOST_VERSION__}
      </Text>
    </Flex>
  );
}
