/**
 * Adaptador Web para ServerContract.
 *
 * Consulta GET /madpost-discovery usando URL relativa.
 * No depende de @tauri-apps ni de plugin-sql.
 * Compatible con el bundle web servido por Axum.
 */

import { apiFetch } from "../../infrastructure/http/httpClient";
import type { ServerContract, ServerStatus } from "../contracts/ServerContract";

interface DiscoveryResponse {
  version: string;
  port: number;
  localIps?: string[];
  tenantId?: string;
}

class WebServerAdapterImpl implements ServerContract {
  async status(): Promise<ServerStatus> {
    try {
      const data = await apiFetch<DiscoveryResponse>("/madpost-discovery");
      const ips = data.localIps ?? [];
      return {
        active: true,
        version: data.version,
        port: data.port,
        primaryIp: ips[0] ?? null,
        localIps: ips,
      };
    } catch {
      return { active: false, version: "", port: 8765, primaryIp: null, localIps: [] };
    }
  }
}

export const webServerAdapter: ServerContract = new WebServerAdapterImpl();
