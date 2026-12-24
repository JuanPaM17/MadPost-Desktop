/**
 * Login web.
 *
 * Reutiliza LoginFrame de AuthView.tsx para mantener la identidad visual de MadPost.
 * No tiene recuperacion de contrasena (no existe en el sistema).
 * No tiene registro de usuarios.
 *
 * Funciona en moviles, tablets y navegadores de escritorio.
 */

import { Badge, Box, Button, Flex, Heading, Image, Input, Stack, Text } from "@chakra-ui/react";
import { useEffect, useRef, useState } from "react";
import { webLogin, WebAuthError } from "./webAuth";
import type { WebLoginResult } from "./webAuth";

type Props = {
  serverName: string;
  onLogin: (result: WebLoginResult) => void;
};

export function WebLoginView({ serverName, onLogin }: Props) {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const usernameRef = useRef<HTMLInputElement>(null);

  useEffect(() => { usernameRef.current?.focus(); }, []);

  async function submit() {
    if (loading || !username.trim() || !password) return;
    setLoading(true);
    setError("");
    try {
      const result = await webLogin(username.trim(), password);
      onLogin(result);
    } catch (err) {
      if (err instanceof WebAuthError && err.kind === "network") {
        setError("No fue posible conectar con el servidor.");
      } else {
        // Mensaje del servidor: generico para auth, especifico para rate limit
        setError(err instanceof Error ? err.message : "No fue posible iniciar sesion.");
      }
    } finally {
      setLoading(false);
    }
  }

  return (
    <Flex minH="100vh" bg="white" direction={{ base: "column", md: "row" }}>
      {/* Panel lateral morado - oculto en mobile */}
      <Flex
        display={{ base: "none", md: "flex" }}
        w="310px"
        minH="100vh"
        p="10"
        color="white"
        direction="column"
        align="center"
        justify="center"
        textAlign="center"
        background="linear-gradient(to bottom, #4f46e5, #6366f1)"
        flexShrink={0}
      >
        <Stack align="center" gap="7">
          <Image src="/MadPost.png" alt="MadPost" w="220px" h="220px" objectFit="contain" borderRadius="md" />
          <Box>
            <Heading size="2xl">{serverName || "MadPost"}</Heading>
            <Text mt="2" color="whiteAlpha.800">Sistema de punto de venta</Text>
          </Box>
          <Flex gap="2" wrap="wrap" justify="center">
            <Badge colorPalette="gray" variant="solid">Sin internet</Badge>
            <Badge colorPalette="green" variant="solid">Rapido</Badge>
            <Badge colorPalette="purple" variant="solid" bg="whiteAlpha.300">Seguro</Badge>
          </Flex>
        </Stack>
      </Flex>

      {/* Formulario */}
      <Flex flex="1" minH="100vh" p={{ base: "8", md: "12" }} align="center" justify="center">
        <form
          onSubmit={(e) => { e.preventDefault(); void submit(); }}
          style={{ width: "100%", maxWidth: "430px" }}
        >
          <Stack gap="6">
            <Box>
              <Badge colorPalette="purple" mb="3">{serverName || "MadPost"}</Badge>
              <Heading size="2xl">Bienvenido de nuevo</Heading>
              <Text mt="2" color="gray.600">Ingresa tus credenciales para continuar.</Text>
            </Box>

            <Stack gap="2">
              <Text fontWeight="semibold">Usuario</Text>
              <Input
                ref={usernameRef}
                autoComplete="username"
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                disabled={loading}
              />
            </Stack>

            <Stack gap="2">
              <Text fontWeight="semibold">Contrasena</Text>
              <Flex gap="2">
                <Input
                  flex="1"
                  type={showPassword ? "text" : "password"}
                  autoComplete="current-password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  disabled={loading}
                />
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  px="3"
                  onClick={() => setShowPassword((v) => !v)}
                  tabIndex={-1}
                  flexShrink={0}
                >
                  {showPassword ? "Ocultar" : "Ver"}
                </Button>
              </Flex>
            </Stack>

            {error ? <Text color="red.600" fontSize="sm">{error}</Text> : null}

            <Button
              type="submit"
              colorPalette="purple"
              size="lg"
              disabled={loading || !username.trim() || !password}
              loading={loading}
              loadingText="Ingresando..."
            >
              Ingresar
            </Button>
          </Stack>
        </form>
      </Flex>
    </Flex>
  );
}
